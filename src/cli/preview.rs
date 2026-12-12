//! Strictly read-only `preview` CLI subcommand (`--scenario`, `--payload`, `--stdin`, `--preset`, `--width`, `--title`, `--plain`).

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;
use std::time::Duration;

use clap::{ArgGroup, Args};

use crate::config::{
    ColorLevel, Config, PathResolutionError, PresetApplyOptions, PresetApplyScope, apply_preset,
    list_presets, presets_dir_for_config,
};
use crate::ingest::{DEFAULT_GIT_TIMEOUT_MS, IngestOptions, RenderTarget, ingest_from_bytes};
use crate::render::RenderEngine;
use crate::widgets::MockScenario;

use super::piped::{StdinReadOutcome, inject_degraded_badge, read_bounded_stdin};
use super::{CliEnv, ReadOnlyConfigStatus, inspect_config_read_only};

/// Maximum JSON payload size accepted by `preview --stdin` (4 MiB).
pub const MAX_PREVIEW_STDIN_BYTES: usize = 4 * 1024 * 1024;

/// CLI arguments for `agy-statusline preview`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
#[command(group(
    ArgGroup::new("input_source")
        .multiple(false)
        .required(false)
))]
pub struct PreviewArgs {
    /// Built-in deterministic mock scenario (`idle`, `working`, `tool_confirm`, `high_context`, `error`).
    #[arg(long, value_name = "NAME", group = "input_source")]
    pub scenario: Option<String>,

    /// Path to a JSON payload file to ingest and render.
    #[arg(long, value_name = "PATH", group = "input_source")]
    pub payload: Option<PathBuf>,

    /// Read a JSON payload from `stdin` (capped at 4 MiB).
    #[arg(long, group = "input_source")]
    pub stdin: bool,

    /// Override terminal column width for layout and truncation.
    #[arg(long, value_name = "COLS")]
    pub width: Option<usize>,

    /// Render single-line plain-text window title instead of multi-line status line.
    #[arg(long)]
    pub title: bool,

    /// Apply a built-in or user preset by ID purely in memory.
    #[arg(long, value_name = "ID")]
    pub preset: Option<String>,

    /// Emit escape-free plain text (strip ANSI SGR and OSC 8 sequences).
    #[arg(long)]
    pub plain: bool,
}

/// Executes `agy-statusline preview` strictly read-only without mutating files on disk.
pub fn run_preview<R: Read, W: Write, E: Write>(
    args: &PreviewArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    let config = match resolve_preview_config(args, cli_config, env, stderr) {
        Ok(cfg) => cfg,
        Err(code) => return code,
    };

    let target = if args.title {
        RenderTarget::Title
    } else {
        RenderTarget::StatusLine
    };

    let ctx = match build_preview_context(args, &config, target, env, stdin, stderr) {
        Ok(ctx) => ctx,
        Err(code) => return code,
    };

    let mut render_options = env.to_render_options();
    render_options.terminal_width_override = args.width;
    if args.plain {
        render_options.color_level_override = Some(ColorLevel::None);
    }

    let engine = RenderEngine::with_builtins();
    let rendered_output = if args.title {
        let title = engine.render_title(&config, &ctx, &render_options);
        if title.text.is_empty() {
            String::new()
        } else {
            format!("{}\n", title.text)
        }
    } else {
        let status = engine.render_status_line(&config, &ctx, &render_options);
        let mut text = if args.plain {
            status.to_plain_string()
        } else {
            status.to_ansi_string()
        };
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text
    };

    if !rendered_output.is_empty()
        && let Err(err) = stdout.write_all(rendered_output.as_bytes())
    {
        let _ = writeln!(stderr, "error: failed to write preview output: {err}");
        return ExitCode::from(1);
    }

    ExitCode::SUCCESS
}

fn resolve_preview_config<E: Write>(
    args: &PreviewArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stderr: &mut E,
) -> Result<Config, ExitCode> {
    let (resolved_path, inspection) = match env.resolve_config_path(cli_config) {
        Ok(path) => (Some(path.clone()), Some(inspect_config_read_only(&path))),
        Err(PathResolutionError::EmptyCliOverride) => {
            let _ = writeln!(stderr, "error: {}", PathResolutionError::EmptyCliOverride);
            return Err(ExitCode::from(1));
        }
        Err(PathResolutionError::MissingHomeDir | PathResolutionError::MissingAppDataDir) => {
            (None, None)
        }
    };

    if let Some(preset_id) = &args.preset {
        let presets_dir = resolved_path.as_deref().map(presets_dir_for_config);
        let catalog = list_presets(presets_dir.as_deref());
        let Some(preset) = catalog.get(preset_id) else {
            let available: Vec<&str> = catalog.presets.iter().map(|p| p.id.as_str()).collect();
            let _ = writeln!(
                stderr,
                "error: unknown preset {preset_id:?}; available presets: {}",
                available.join(", ")
            );
            return Err(ExitCode::from(1));
        };

        let base_config = match inspection {
            Some(ins) if !ins.status.is_degraded() => ins.config,
            _ => Config::default(),
        };

        return Ok(apply_preset(
            &base_config,
            preset,
            PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: args.title,
            },
        )
        .config);
    }

    let Some(ins) = inspection else {
        return Ok(Config::default());
    };

    match &ins.status {
        ReadOnlyConfigStatus::Degraded { message, .. } => {
            let _ = writeln!(
                stderr,
                "warning: config {} is degraded ({message}); rendering defaults",
                ins.path.display()
            );
            let mut fallback = Config::default();
            if !args.title {
                inject_degraded_badge(&mut fallback);
            }
            Ok(fallback)
        }
        ReadOnlyConfigStatus::Healthy
        | ReadOnlyConfigStatus::DefaultNewFile
        | ReadOnlyConfigStatus::LegacyNeedsMigration { .. } => Ok(ins.config),
    }
}

fn build_preview_context<R: Read, E: Write>(
    args: &PreviewArgs,
    config: &Config,
    target: RenderTarget,
    env: &CliEnv,
    stdin: &mut R,
    stderr: &mut E,
) -> Result<crate::ingest::RenderContext, ExitCode> {
    if let Some(scenario_name) = &args.scenario {
        let scenario = MockScenario::from_str(scenario_name).map_err(|_| {
            let available: Vec<&str> = MockScenario::ALL.iter().map(|s| s.id()).collect();
            let _ = writeln!(
                stderr,
                "error: unknown scenario {scenario_name:?}; expected one of: {}",
                available.join(", ")
            );
            ExitCode::from(1)
        })?;
        return Ok(scenario.build_context());
    }

    if let Some(payload_path) = &args.payload {
        if payload_path
            .as_os_str()
            .to_str()
            .is_some_and(|s| s.trim().is_empty())
        {
            let _ = writeln!(stderr, "error: --payload path must not be empty");
            return Err(ExitCode::from(1));
        }

        let bytes = fs::read(payload_path).map_err(|err| {
            let _ = writeln!(
                stderr,
                "error: failed to read payload file {}: {err}",
                payload_path.display()
            );
            ExitCode::from(1)
        })?;

        return Ok(ingest_preview_bytes(&bytes, config, target, env));
    }

    if args.stdin {
        let bytes = match read_bounded_stdin(stdin, MAX_PREVIEW_STDIN_BYTES) {
            StdinReadOutcome::Bytes(bytes) => bytes,
            StdinReadOutcome::Oversized => {
                let _ = writeln!(
                    stderr,
                    "error: stdin preview payload exceeds maximum size of {MAX_PREVIEW_STDIN_BYTES} bytes"
                );
                return Err(ExitCode::from(1));
            }
            StdinReadOutcome::IoError => {
                let _ = writeln!(stderr, "error: failed to read preview payload from stdin");
                return Err(ExitCode::from(1));
            }
        };
        return Ok(ingest_preview_bytes(&bytes, config, target, env));
    }

    Ok(MockScenario::Working.build_context())
}

fn ingest_preview_bytes(
    bytes: &[u8],
    config: &Config,
    target: RenderTarget,
    env: &CliEnv,
) -> crate::ingest::RenderContext {
    let options = IngestOptions {
        cache_dir: Some(env.resolve_cache_dir()),
        git_timeout: Duration::from_millis(DEFAULT_GIT_TIMEOUT_MS),
        now_epoch_ms: env.now_epoch_ms,
        read_only_cache: true,
        ..IngestOptions::default()
    };
    ingest_from_bytes(bytes, config, target, &options)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::atomic::{AtomicU64, Ordering};

    use clap::Parser;
    use serde_json::json;

    use super::*;
    use crate::cli::{Cli, run_with_env};
    use crate::config::DEGRADED_CONFIG_BADGE;
    use crate::render::display_width_plain;

    static PREVIEW_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let seq = PREVIEW_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-preview-test-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create preview test dir");
        dir
    }

    fn isolated_env(dir: &Path) -> CliEnv {
        CliEnv::default()
            .with_tty(false, false)
            .with_cache_dir(dir.join("cache"))
            .with_var("HOME", dir.as_os_str())
            .with_var("COLORTERM", "truecolor")
            .with_var("TERM", "xterm-256color")
            .with_now_epoch_ms(1_700_000_000_000)
    }

    #[test]
    fn preview_default_and_all_mock_scenarios_render_without_mutating_disk() {
        let dir = unique_temp_dir("scenarios");
        let cfg_path = dir.join("legacy-v0.json");
        let legacy_bytes =
            br#"{"lines":[[{"type":"agent_state","fg":"cyan"},{"type":"context_window"}]]}"#;
        fs::write(&cfg_path, legacy_bytes).unwrap();
        let env = isolated_env(&dir);

        // Default (no input flag) renders `working` scenario without touching legacy v0 file.
        let mut default_out = Vec::new();
        let mut default_err = Vec::new();
        let default_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "preview",
            ],
            &env,
            &mut std::io::empty(),
            &mut default_out,
            &mut default_err,
        );
        assert_eq!(default_code, ExitCode::SUCCESS);
        assert!(default_err.is_empty());
        let default_str = String::from_utf8(default_out).unwrap();
        assert!(default_str.contains("WORKING"));
        assert!(default_str.contains('\x1b'));
        assert_eq!(fs::read(&cfg_path).unwrap(), legacy_bytes);

        // Explicit scenarios with --plain emit escape-free output.
        for (scenario, expected_token) in [
            ("idle", "IDLE"),
            ("working", "WORKING"),
            ("tool_confirm", "CONFIRM"),
            ("high_context", "WORKING"),
            ("error", "ERROR"),
        ] {
            let mut out = Vec::new();
            let mut err = Vec::new();
            let code = run_with_env(
                [
                    "agy-statusline",
                    "--config",
                    cfg_path.to_str().unwrap(),
                    "preview",
                    "--scenario",
                    scenario,
                    "--plain",
                ],
                &env,
                &mut std::io::empty(),
                &mut out,
                &mut err,
            );
            assert_eq!(code, ExitCode::SUCCESS);
            assert!(err.is_empty());
            let text = String::from_utf8(out).unwrap();
            assert!(
                !text.contains('\x1b'),
                "plain output must have no ESC: {text:?}"
            );
            assert!(
                text.contains(expected_token),
                "scenario {scenario} output missing {expected_token}: {text:?}"
            );
        }

        assert_eq!(fs::read(&cfg_path).unwrap(), legacy_bytes);
        assert!(!dir.join("cache").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_supports_preset_width_title_and_plain_overrides() {
        let dir = unique_temp_dir("preset-width");
        let cfg_path = dir.join("settings.json");
        let presets_dir = dir.join("presets");
        fs::create_dir_all(&presets_dir).unwrap();
        fs::write(
            presets_dir.join("custom-team.json"),
            serde_json::to_vec_pretty(&json!({
                "id": "custom-team",
                "lines": [{ "widgets": [{ "type": "custom_text", "options": { "text": "TEAM" } }, { "type": "agent_state" }] }],
                "title": { "widgets": [{ "type": "custom_text", "options": { "text": "TEAM_TITLE" } }, { "type": "agent_state" }], "separator": " :: " }
            }))
            .unwrap(),
        )
        .unwrap();

        let env = isolated_env(&dir);

        // Built-in `compact` preset on `high_context` at width 80 with --plain.
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "preview",
                "--scenario",
                "high_context",
                "--preset",
                "compact",
                "--width",
                "80",
                "--plain",
            ],
            &env,
            &mut std::io::empty(),
            &mut out,
            &mut err,
        );
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(err.is_empty());
        let text = String::from_utf8(out).unwrap();
        assert!(!text.contains('\x1b'));
        for line in text.lines() {
            assert!(
                display_width_plain(line) <= 80,
                "line exceeded 80 columns: {line:?}"
            );
        }
        assert!(!cfg_path.exists());

        // User preset with --title applies paired title strip purely in memory.
        let mut title_out = Vec::new();
        let mut title_err = Vec::new();
        let title_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "preview",
                "--scenario",
                "working",
                "--preset",
                "custom-team",
                "--title",
            ],
            &env,
            &mut std::io::empty(),
            &mut title_out,
            &mut title_err,
        );
        assert_eq!(title_code, ExitCode::SUCCESS);
        assert!(title_err.is_empty());
        let title_text = String::from_utf8(title_out).unwrap();
        assert_eq!(title_text, "TEAM_TITLE :: > WORKING\n");
        assert!(!title_text.contains('\x1b'));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_supports_payload_file_and_stdin_without_creating_cache_files() {
        let dir = unique_temp_dir("payload-stdin");
        let cfg_path = dir.join("missing.json");
        let payload_path = dir.join("payload.json");
        let payload_bytes = serde_json::to_vec(&json!({
            "agent_state": "TOOL_USE",
            "conversation_title": "Preview Task",
            "cwd": env!("CARGO_MANIFEST_DIR"),
            "vcs": { "type": "git" },
            "terminal_width": 90
        }))
        .unwrap();
        fs::write(&payload_path, &payload_bytes).unwrap();

        let env = isolated_env(&dir);

        // --payload with --title
        let mut p_out = Vec::new();
        let mut p_err = Vec::new();
        let p_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "preview",
                "--payload",
                payload_path.to_str().unwrap(),
                "--title",
            ],
            &env,
            &mut std::io::empty(),
            &mut p_out,
            &mut p_err,
        );
        assert_eq!(p_code, ExitCode::SUCCESS);
        assert!(p_err.is_empty());
        let p_str = String::from_utf8(p_out).unwrap();
        assert!(!p_str.contains('\x1b'));
        assert!(p_str.contains("TOOL_USE"));

        // --stdin in statusLine mode
        let mut s_out = Vec::new();
        let mut s_err = Vec::new();
        let s_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "preview",
                "--stdin",
                "--plain",
            ],
            &env,
            &mut Cursor::new(payload_bytes),
            &mut s_out,
            &mut s_err,
        );
        assert_eq!(s_code, ExitCode::SUCCESS);
        assert!(s_err.is_empty());
        let s_str = String::from_utf8(s_out).unwrap();
        assert!(!s_str.contains('\x1b'));
        assert!(s_str.contains("TOOL_USE"));
        assert!(!dir.join("cache").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_degraded_config_warns_and_shows_badge_unless_preset_replaces_it() {
        let dir = unique_temp_dir("degraded");
        let cfg_path = dir.join("corrupt.json");
        let corrupt_bytes = b"{not-json";
        fs::write(&cfg_path, corrupt_bytes).unwrap();
        let env = isolated_env(&dir);

        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "preview",
                "--plain",
            ],
            &env,
            &mut std::io::empty(),
            &mut out,
            &mut err,
        );
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(String::from_utf8(err).unwrap().contains("warning:"));
        assert!(
            String::from_utf8(out)
                .unwrap()
                .contains(DEGRADED_CONFIG_BADGE)
        );
        assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);

        let mut preset_out = Vec::new();
        let mut preset_err = Vec::new();
        let preset_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "preview",
                "--preset",
                "minimal",
                "--plain",
            ],
            &env,
            &mut std::io::empty(),
            &mut preset_out,
            &mut preset_err,
        );
        assert_eq!(preset_code, ExitCode::SUCCESS);
        assert!(preset_err.is_empty());
        assert!(
            !String::from_utf8(preset_out)
                .unwrap()
                .contains(DEGRADED_CONFIG_BADGE)
        );
        assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_rejects_unknown_scenario_unknown_preset_unreadable_payload_and_conflicting_flags() {
        let dir = unique_temp_dir("errors");
        let env = isolated_env(&dir);

        // Unknown scenario -> exit 1
        let mut err1 = Vec::new();
        let code1 = run_with_env(
            ["agy-statusline", "preview", "--scenario", "bogus"],
            &env,
            &mut std::io::empty(),
            &mut Vec::new(),
            &mut err1,
        );
        assert_eq!(code1, ExitCode::from(1));
        assert!(
            String::from_utf8(err1)
                .unwrap()
                .contains("unknown scenario")
        );

        // Unknown preset -> exit 1 listing available presets
        let mut err2 = Vec::new();
        let code2 = run_with_env(
            ["agy-statusline", "preview", "--preset", "nope"],
            &env,
            &mut std::io::empty(),
            &mut Vec::new(),
            &mut err2,
        );
        assert_eq!(code2, ExitCode::from(1));
        let err2_str = String::from_utf8(err2).unwrap();
        assert!(err2_str.contains("unknown preset"));
        assert!(err2_str.contains("compact"));

        // Missing payload file -> exit 1
        let mut err3 = Vec::new();
        let code3 = run_with_env(
            [
                "agy-statusline",
                "preview",
                "--payload",
                dir.join("missing.json").to_str().unwrap(),
            ],
            &env,
            &mut std::io::empty(),
            &mut Vec::new(),
            &mut err3,
        );
        assert_eq!(code3, ExitCode::from(1));
        assert!(
            String::from_utf8(err3)
                .unwrap()
                .contains("failed to read payload")
        );

        // Oversized stdin -> exit 1
        let oversized = vec![b' '; MAX_PREVIEW_STDIN_BYTES + 1];
        let mut err4 = Vec::new();
        let code4 = run_with_env(
            ["agy-statusline", "preview", "--stdin"],
            &env,
            &mut Cursor::new(oversized),
            &mut Vec::new(),
            &mut err4,
        );
        assert_eq!(code4, ExitCode::from(1));
        assert!(
            String::from_utf8(err4)
                .unwrap()
                .contains("exceeds maximum size")
        );

        // Conflicting input_source flags -> clap exit 2
        for argv in [
            vec!["agy-statusline", "preview", "--scenario", "idle", "--stdin"],
            vec![
                "agy-statusline",
                "preview",
                "--scenario",
                "idle",
                "--payload",
                "/tmp/a.json",
            ],
            vec![
                "agy-statusline",
                "preview",
                "--payload",
                "/tmp/a.json",
                "--stdin",
            ],
        ] {
            assert!(
                Cli::try_parse_from(&argv).is_err(),
                "expected clap conflict for {argv:?}"
            );
            let mut err_conflict = Vec::new();
            let code_conflict = run_with_env(
                argv,
                &env,
                &mut std::io::empty(),
                &mut Vec::new(),
                &mut err_conflict,
            );
            assert_eq!(code_conflict, ExitCode::from(2));
            assert!(!err_conflict.is_empty());
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
