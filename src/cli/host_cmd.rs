//! Non-interactive `install` and `uninstall` CLI subcommands backed by Wave 4 (`src/host/`).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, ValueEnum};

use crate::host::{
    CommandEnv, CommandFormatOptions, CommandStrategy, HookError, HookKind, HookMutationOutcome,
    HookState, InstallHookRequest, StatusLineOptions, TitleOptions, UninstallHookRequest,
    displaced_hooks_sidecar_path, format_hook_command, inspect_hooks, install_hook, uninstall_hook,
};

use super::CliEnv;

/// Command formatting strategy exposed by `agy-statusline install --command-strategy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub enum CliCommandStrategy {
    /// Use bare `agy-statusline` if resolvable on `PATH`; otherwise fall back to absolute exe path.
    #[default]
    Auto,
    /// Always emit bare `agy-statusline`.
    Bare,
    /// Always emit the shell-quoted absolute path to the current executable.
    Absolute,
}

/// CLI arguments for `agy-statusline install`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct InstallArgs {
    /// Install or update the `statusLine` hook (default when no hook flag is specified).
    #[arg(long)]
    pub status_line: bool,

    /// Install or update the `title` hook.
    #[arg(long)]
    pub title: bool,

    /// Install or update both `statusLine` and `title` hooks.
    #[arg(long)]
    pub all: bool,

    /// Vertical padding around the `statusLine` hook output.
    #[arg(long, value_name = "N")]
    pub padding: Option<u32>,

    /// Stack `agy-statusline` with Antigravity CLI's default status line.
    #[arg(long)]
    pub stack_with_default: bool,

    /// Install or update the target hook(s) with `enabled: false`.
    #[arg(long)]
    pub disabled: bool,

    /// Strategy used to format the executable command written to `settings.json`.
    #[arg(long, value_enum, default_value_t = CliCommandStrategy::Auto)]
    pub command_strategy: CliCommandStrategy,

    /// Embed `--config <path>` in the installed hook command(s).
    #[arg(long)]
    pub forward_config: bool,

    /// Overwrite existing external or command-bearing malformed hooks (saving a sidecar snapshot).
    #[arg(long)]
    pub force: bool,

    /// Override path to Antigravity CLI's `settings.json`.
    #[arg(long, value_name = "PATH")]
    pub agy_settings: Option<PathBuf>,
}

/// CLI arguments for `agy-statusline uninstall`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct UninstallArgs {
    /// Uninstall the `statusLine` hook (default when no hook flag is specified).
    #[arg(long)]
    pub status_line: bool,

    /// Uninstall the `title` hook.
    #[arg(long)]
    pub title: bool,

    /// Uninstall both `statusLine` and `title` hooks.
    #[arg(long)]
    pub all: bool,

    /// Allow removing an external or command-bearing malformed hook.
    #[arg(long)]
    pub force: bool,

    /// Restore a previously displaced hook block from the sidecar store.
    #[arg(long)]
    pub restore_previous: bool,

    /// Override path to Antigravity CLI's `settings.json`.
    #[arg(long, value_name = "PATH")]
    pub agy_settings: Option<PathBuf>,
}

/// Executes `agy-statusline install` using Wave 4 host integration.
pub fn run_install<W: Write, E: Write>(
    args: &InstallArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    let settings_path = match env.resolve_host_settings_path(args.agy_settings.as_deref()) {
        Ok(path) => path,
        Err(err) => {
            let _ = writeln!(stderr, "error: {err}");
            return ExitCode::from(1);
        }
    };

    let sidecar_path = match resolve_sidecar_path(cli_config, env) {
        Ok(path) => path,
        Err(msg) => {
            let _ = writeln!(stderr, "error: {msg}");
            return ExitCode::from(1);
        }
    };

    let (format_options, cmd_env) = match build_command_format_options(args, cli_config, env) {
        Ok(pair) => pair,
        Err(msg) => {
            let _ = writeln!(stderr, "error: {msg}");
            return ExitCode::from(1);
        }
    };

    let targets = resolve_target_hooks(args.status_line, args.title, args.all);

    // Format all target commands before mutating disk to avoid partial failures under --all.
    let mut prepared = Vec::with_capacity(targets.len());
    for hook in targets {
        match format_hook_command(hook, &format_options, &cmd_env) {
            Ok(command) => prepared.push((hook, command)),
            Err(err) => {
                let _ = writeln!(stderr, "error: failed to format {hook} hook command: {err}");
                return ExitCode::from(1);
            }
        }
    }

    let inspection = match inspect_hooks(&settings_path, &sidecar_path) {
        Ok(inspection) => inspection,
        Err(err) => {
            write_hook_error(stderr, &err);
            return ExitCode::from(1);
        }
    };

    if !args.force {
        for &(hook, _) in &prepared {
            let state = hook_state_for(&inspection, hook);
            if let Some(reason) = conflict_reason(state) {
                let _ = writeln!(
                    stderr,
                    "error: refusing to overwrite {hook} hook ({reason}); re-run with --force to snapshot and replace it"
                );
                return ExitCode::from(1);
            }
        }
    }

    let mut outcomes = Vec::with_capacity(prepared.len());
    for (hook, command) in prepared {
        let request = match hook {
            HookKind::StatusLine => {
                let status_opts = build_status_line_options(args, &inspection.status_line.state);
                InstallHookRequest::status_line(command, status_opts, args.force)
            }
            HookKind::Title => {
                let title_opts = args.disabled.then_some(TitleOptions { enabled: false });
                InstallHookRequest::title(command, title_opts, args.force)
            }
        };

        match install_hook(&settings_path, &sidecar_path, request) {
            Ok(outcome) => outcomes.push(outcome),
            Err(err) => {
                write_hook_error(stderr, &err);
                return ExitCode::from(1);
            }
        }
    }

    for outcome in &outcomes {
        write_install_summary(stdout, outcome, &sidecar_path);
    }
    let _ = writeln!(stdout, "settings: {}", settings_path.display());
    ExitCode::SUCCESS
}

/// Executes `agy-statusline uninstall` using Wave 4 host integration.
pub fn run_uninstall<W: Write, E: Write>(
    args: &UninstallArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    let settings_path = match env.resolve_host_settings_path(args.agy_settings.as_deref()) {
        Ok(path) => path,
        Err(err) => {
            let _ = writeln!(stderr, "error: {err}");
            return ExitCode::from(1);
        }
    };

    let sidecar_path = match resolve_sidecar_path(cli_config, env) {
        Ok(path) => path,
        Err(msg) => {
            let _ = writeln!(stderr, "error: {msg}");
            return ExitCode::from(1);
        }
    };

    let targets = resolve_target_hooks(args.status_line, args.title, args.all);

    let inspection = match inspect_hooks(&settings_path, &sidecar_path) {
        Ok(inspection) => inspection,
        Err(err) => {
            write_hook_error(stderr, &err);
            return ExitCode::from(1);
        }
    };

    for &hook in &targets {
        let hook_inspection = match hook {
            HookKind::StatusLine => &inspection.status_line,
            HookKind::Title => &inspection.title,
        };
        if !args.force
            && let Some(reason) = conflict_reason(&hook_inspection.state)
        {
            let _ = writeln!(
                stderr,
                "error: refusing to modify {hook} hook ({reason}); re-run with --force to override"
            );
            return ExitCode::from(1);
        }
        if args.restore_previous && !hook_inspection.has_displaced_snapshot {
            let _ = writeln!(
                stderr,
                "error: no displaced {hook} hook snapshot found to restore in {}",
                sidecar_path.display()
            );
            return ExitCode::from(1);
        }
    }

    let mut outcomes = Vec::with_capacity(targets.len());
    for hook in targets {
        let request = UninstallHookRequest {
            hook,
            force: args.force,
            restore_previous: args.restore_previous,
        };
        match uninstall_hook(&settings_path, &sidecar_path, request) {
            Ok(outcome) => outcomes.push(outcome),
            Err(err) => {
                write_hook_error(stderr, &err);
                return ExitCode::from(1);
            }
        }
    }

    for outcome in &outcomes {
        write_uninstall_summary(stdout, outcome);
    }
    let _ = writeln!(stdout, "settings: {}", settings_path.display());
    ExitCode::SUCCESS
}

fn resolve_target_hooks(status_line: bool, title: bool, all: bool) -> Vec<HookKind> {
    if all || (status_line && title) {
        vec![HookKind::StatusLine, HookKind::Title]
    } else if title {
        vec![HookKind::Title]
    } else {
        vec![HookKind::StatusLine]
    }
}

fn resolve_sidecar_path(cli_config: Option<&Path>, env: &CliEnv) -> Result<PathBuf, String> {
    let config_path = env.resolve_config_path(cli_config).map_err(|err| {
        format!("failed to resolve agy-statusline config directory for sidecar: {err}")
    })?;
    let config_dir = config_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    Ok(displaced_hooks_sidecar_path(config_dir))
}

fn build_command_format_options(
    args: &InstallArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
) -> Result<(CommandFormatOptions, CommandEnv), String> {
    let cmd_env = env.to_command_env();
    let strategy = match args.command_strategy {
        CliCommandStrategy::Auto => CommandStrategy::Auto,
        CliCommandStrategy::Bare => CommandStrategy::BareName,
        CliCommandStrategy::Absolute => {
            let exe = cmd_env.current_exe.clone().ok_or_else(|| {
                String::from(
                    "could not determine current executable path for --command-strategy absolute",
                )
            })?;
            CommandStrategy::AbsolutePath(exe)
        }
    };

    let config_path = if args.forward_config {
        let resolved = env.resolve_config_path(cli_config).map_err(|err| {
            format!("failed to resolve --config path for --forward-config: {err}")
        })?;
        Some(resolved)
    } else {
        None
    };

    Ok((
        CommandFormatOptions {
            strategy,
            config_path,
        },
        cmd_env,
    ))
}

fn build_status_line_options(
    args: &InstallArgs,
    existing_state: &HookState,
) -> Option<StatusLineOptions> {
    let any_option_flag = args.padding.is_some() || args.stack_with_default || args.disabled;
    if !any_option_flag {
        return None;
    }

    let (base_enabled, base_padding, base_stack) = match existing_state {
        HookState::Installed(installed) | HookState::InstalledDisabled(installed) => (
            installed.enabled,
            installed.padding.unwrap_or(0),
            installed.stack_with_default.unwrap_or(false),
        ),
        _ => (true, 0, false),
    };

    Some(StatusLineOptions {
        enabled: if args.disabled { false } else { base_enabled },
        padding: args.padding.unwrap_or(base_padding),
        stack_with_default: if args.stack_with_default {
            true
        } else {
            base_stack
        },
    })
}

const fn hook_state_for(
    inspection: &crate::host::HostHooksInspection,
    hook: HookKind,
) -> &HookState {
    match hook {
        HookKind::StatusLine => &inspection.status_line.state,
        HookKind::Title => &inspection.title.state,
    }
}

fn conflict_reason(state: &HookState) -> Option<String> {
    match state {
        HookState::ExternalCommand { command, .. } => {
            Some(format!("existing external command \"{command}\""))
        }
        HookState::InvalidShape {
            has_command: true,
            reason,
            ..
        } => Some(format!("command-bearing malformed object ({reason})")),
        HookState::NotInstalled
        | HookState::Installed(_)
        | HookState::InstalledDisabled(_)
        | HookState::InvalidShape {
            has_command: false, ..
        } => None,
    }
}

fn write_hook_error<E: Write>(stderr: &mut E, err: &HookError) {
    match err {
        HookError::ExternalCommandConflict { hook, reason } => {
            let _ = writeln!(
                stderr,
                "error: refusing to modify {hook} hook ({reason}); re-run with --force to override"
            );
        }
        other => {
            let _ = writeln!(stderr, "error: {other}");
        }
    }
}

fn write_install_summary<W: Write>(
    stdout: &mut W,
    outcome: &HookMutationOutcome,
    sidecar_path: &Path,
) {
    let verb = if !outcome.changed {
        "unchanged"
    } else if matches!(
        outcome.state_before,
        HookState::Installed(_) | HookState::InstalledDisabled(_)
    ) {
        "updated"
    } else {
        "installed"
    };

    let command_note = match &outcome.state_after {
        HookState::Installed(h) | HookState::InstalledDisabled(h) => {
            format!(" (command: {})", h.command)
        }
        _ => String::new(),
    };

    let _ = writeln!(stdout, "{}: {verb}{command_note}", outcome.hook);
    if outcome.displaced_snapshot_saved {
        let _ = writeln!(
            stdout,
            "  displaced hook snapshot saved to {}",
            sidecar_path.display()
        );
    }
    if let Some(backup) = outcome
        .write_outcome
        .as_ref()
        .and_then(|write| write.backup_path.as_ref())
    {
        let _ = writeln!(stdout, "  backup: {}", backup.display());
    }
}

fn write_uninstall_summary<W: Write>(stdout: &mut W, outcome: &HookMutationOutcome) {
    let verb = if !outcome.changed {
        "unchanged (not installed)"
    } else if outcome.restored_from_sidecar {
        "restored from sidecar"
    } else {
        "uninstalled"
    };

    let _ = writeln!(stdout, "{}: {verb}", outcome.hook);
    if let Some(backup) = outcome
        .write_outcome
        .as_ref()
        .and_then(|write| write.backup_path.as_ref())
    {
        let _ = writeln!(stdout, "  backup: {}", backup.display());
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::{Value, json};

    use super::*;
    use crate::cli::{Cli, Command, run_with_env};

    static HOST_CMD_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let seq = HOST_CMD_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-host-cmd-test-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn read_json(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).expect("read json")).expect("parse json")
    }

    #[test]
    fn target_selection_defaults_to_status_line_and_handles_title_and_all() {
        assert_eq!(
            resolve_target_hooks(false, false, false),
            vec![HookKind::StatusLine]
        );
        assert_eq!(
            resolve_target_hooks(true, false, false),
            vec![HookKind::StatusLine]
        );
        assert_eq!(
            resolve_target_hooks(false, true, false),
            vec![HookKind::Title]
        );
        assert_eq!(
            resolve_target_hooks(true, true, false),
            vec![HookKind::StatusLine, HookKind::Title]
        );
        assert_eq!(
            resolve_target_hooks(false, false, true),
            vec![HookKind::StatusLine, HookKind::Title]
        );
    }

    #[test]
    fn install_all_and_partial_status_line_update_preserve_untouched_options() {
        let dir = unique_temp_dir("install_partial_preserve");
        let agy_settings = dir.join("agy/settings.json");
        let statusline_cfg = dir.join("cfg/settings.json");
        let exe_path = dir.join("bin/agy-statusline");

        let env = CliEnv::default()
            .with_tty(false, false)
            .with_var("HOME", dir.as_os_str())
            .with_var("PATH", "")
            .with_current_exe(&exe_path);

        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run_with_env(
            [
                "agy-statusline",
                "--config",
                statusline_cfg.to_str().unwrap(),
                "install",
                "--all",
                "--padding",
                "1",
                "--stack-with-default",
                "--command-strategy",
                "bare",
                "--forward-config",
                "--agy-settings",
                agy_settings.to_str().unwrap(),
            ],
            &env,
            &mut io::empty(),
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(stderr.is_empty());

        let out = String::from_utf8(stdout).unwrap();
        assert!(out.contains("statusLine: installed"));
        assert!(out.contains("title: installed"));

        let initial = read_json(&agy_settings);
        let cmd_env = env.to_command_env();
        let expected_status_cmd = format_hook_command(
            HookKind::StatusLine,
            &CommandFormatOptions {
                strategy: CommandStrategy::BareName,
                config_path: Some(statusline_cfg.clone()),
            },
            &cmd_env,
        )
        .unwrap();
        let expected_title_cmd = format_hook_command(
            HookKind::Title,
            &CommandFormatOptions {
                strategy: CommandStrategy::BareName,
                config_path: Some(statusline_cfg.clone()),
            },
            &cmd_env,
        )
        .unwrap();
        assert_eq!(
            initial["statusLine"],
            json!({
                "type": "command",
                "command": expected_status_cmd,
                "enabled": true,
                "padding": 1,
                "stack_with_default": true
            })
        );
        assert_eq!(
            initial["title"],
            json!({
                "type": "command",
                "command": expected_title_cmd,
                "enabled": true
            })
        );

        // Partial update with only --padding 2 must preserve stack_with_default: true.
        let mut stdout2 = Vec::new();
        let mut stderr2 = Vec::new();
        let code2 = run_with_env(
            [
                "agy-statusline",
                "--config",
                statusline_cfg.to_str().unwrap(),
                "install",
                "--status-line",
                "--padding",
                "2",
                "--command-strategy",
                "bare",
                "--agy-settings",
                agy_settings.to_str().unwrap(),
            ],
            &env,
            &mut io::empty(),
            &mut stdout2,
            &mut stderr2,
        );
        assert_eq!(code2, ExitCode::SUCCESS);
        assert!(stderr2.is_empty());

        let updated = read_json(&agy_settings);
        assert_eq!(
            updated["statusLine"],
            json!({
                "type": "command",
                "command": "agy-statusline",
                "enabled": true,
                "padding": 2,
                "stack_with_default": true
            })
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_validates_command_formatting_for_all_targets_before_mutating_disk() {
        let dir = unique_temp_dir("validate_before_mutate");
        let agy_settings = dir.join("agy/settings.json");
        let statusline_cfg = dir.join("cfg/settings.json");
        fs::create_dir_all(agy_settings.parent().unwrap()).unwrap();
        let seed = br#"{"theme":"nord"}"#;
        fs::write(&agy_settings, seed).unwrap();

        // Strategy `absolute` with `current_exe: None` must fail before writing anything.
        let env = CliEnv::default()
            .with_tty(false, false)
            .with_var("HOME", dir.as_os_str());
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run_with_env(
            [
                "agy-statusline",
                "--config",
                statusline_cfg.to_str().unwrap(),
                "install",
                "--all",
                "--command-strategy",
                "absolute",
                "--agy-settings",
                agy_settings.to_str().unwrap(),
            ],
            &env,
            &mut io::empty(),
            &mut stdout,
            &mut stderr,
        );

        assert_eq!(code, ExitCode::from(1));
        assert!(stdout.is_empty());
        let err = String::from_utf8(stderr).unwrap();
        assert!(err.contains("current executable path"));
        assert_eq!(fs::read(&agy_settings).unwrap(), seed);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn external_conflict_requires_force_and_uninstall_restore_recovers_sidecar() {
        let dir = unique_temp_dir("conflict_and_restore");
        let agy_settings = dir.join("agy/settings.json");
        let statusline_cfg = dir.join("cfg/settings.json");
        fs::create_dir_all(agy_settings.parent().unwrap()).unwrap();

        let external_block = json!({
            "type": "command",
            "command": "node /tmp/external-status.js",
            "enabled": true,
            "customMeta": "keep-me"
        });
        let initial_bytes = serde_json::to_vec_pretty(&json!({
            "theme": "dark",
            "statusLine": external_block.clone(),
            "title": {
                "type": "command",
                "command": "agy-statusline --title",
                "enabled": true
            }
        }))
        .unwrap();
        fs::write(&agy_settings, &initial_bytes).unwrap();

        let env = CliEnv::default()
            .with_tty(false, false)
            .with_var("HOME", dir.as_os_str())
            .with_var("AGY_SETTINGS_PATH", agy_settings.as_os_str())
            .with_current_exe("/usr/local/bin/agy-statusline");

        // Unforced install fails with exit 1 and advises --force without mutating settings.json.
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let unforced = run_with_env(
            [
                "agy-statusline",
                "--config",
                statusline_cfg.to_str().unwrap(),
                "install",
                "--command-strategy",
                "bare",
            ],
            &env,
            &mut io::empty(),
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(unforced, ExitCode::from(1));
        let err = String::from_utf8(stderr).unwrap();
        assert!(err.contains("--force"));
        assert_eq!(fs::read(&agy_settings).unwrap(), initial_bytes);

        // Unforced uninstall of external statusLine also fails advising --force.
        let mut un_err = Vec::new();
        let unforced_uninstall = run_with_env(
            [
                "agy-statusline",
                "--config",
                statusline_cfg.to_str().unwrap(),
                "uninstall",
            ],
            &env,
            &mut io::empty(),
            &mut Vec::new(),
            &mut un_err,
        );
        assert_eq!(unforced_uninstall, ExitCode::from(1));
        assert!(String::from_utf8(un_err).unwrap().contains("--force"));

        // Forced install snapshots displaced hook and installs agy-statusline.
        let mut forced_out = Vec::new();
        let mut forced_err = Vec::new();
        let forced = run_with_env(
            [
                "agy-statusline",
                "--config",
                statusline_cfg.to_str().unwrap(),
                "install",
                "--force",
                "--command-strategy",
                "bare",
            ],
            &env,
            &mut io::empty(),
            &mut forced_out,
            &mut forced_err,
        );
        assert_eq!(forced, ExitCode::SUCCESS);
        assert!(forced_err.is_empty());
        assert!(
            String::from_utf8(forced_out)
                .unwrap()
                .contains("displaced hook snapshot saved")
        );

        // Uninstall with --restore-previous recovers exact external block and preserves sibling title.
        let mut restore_out = Vec::new();
        let mut restore_err = Vec::new();
        let restored = run_with_env(
            [
                "agy-statusline",
                "--config",
                statusline_cfg.to_str().unwrap(),
                "uninstall",
                "--restore-previous",
            ],
            &env,
            &mut io::empty(),
            &mut restore_out,
            &mut restore_err,
        );
        assert_eq!(restored, ExitCode::SUCCESS);
        assert!(restore_err.is_empty());
        assert!(
            String::from_utf8(restore_out)
                .unwrap()
                .contains("restored from sidecar")
        );

        let final_json = read_json(&agy_settings);
        assert_eq!(final_json["statusLine"], external_block);
        assert_eq!(
            final_json["title"],
            json!({
                "type": "command",
                "command": "agy-statusline --title",
                "enabled": true
            })
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_install_and_uninstall_flags_cleanly() {
        use clap::Parser;
        let parsed = Cli::try_parse_from([
            "agy-statusline",
            "install",
            "--all",
            "--padding",
            "3",
            "--stack-with-default",
            "--disabled",
            "--command-strategy",
            "absolute",
            "--forward-config",
            "--force",
            "--agy-settings",
            "/tmp/agy.json",
        ])
        .expect("parse install");
        assert!(matches!(parsed.command, Some(Command::Install(_))));
    }
}
