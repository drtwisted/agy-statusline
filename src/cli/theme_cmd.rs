//! Non-interactive `theme export` and `theme import` CLI subcommands.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand, ValueEnum};

use crate::config::{
    ConfigStatus, LOCAL_METADATA_KEY, PresetApplyOptions, PresetApplyScope, PresetSource,
    SaveOptions, ShareableTheme, THEME_SHARE_PREFIX, ThemeExportOptions, ThemeKind,
    ThemeShareError, apply_preset, decode_theme, encode_theme_share, export_theme_json,
    list_presets, load_config, presets_dir_for_config, save_config, save_theme_preset,
    validate_theme_id,
};

use super::CliEnv;
use super::transfer_cmd::MAX_IMPORT_STDIN_BYTES;

/// CLI arguments for `agy-statusline theme`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ThemeArgs {
    /// Theme subcommand (`export` or `import`).
    #[command(subcommand)]
    pub command: ThemeSubcommand,
}

/// Subcommands under `agy-statusline theme`.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum ThemeSubcommand {
    /// Export the active configuration or a catalog preset as `.json` or an `agyt1z:` share string.
    Export(ThemeExportArgs),
    /// Import a theme from a file, `stdin` (`-`), or direct `agyt1z:` share string.
    Import(ThemeImportArgs),
}

/// CLI theme kind selector for `theme export`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ThemeKindArg {
    /// Export both widget lines and visual/color globals.
    Compound,
    /// Export widget lines and structural layout globals.
    Layout,
    /// Export only palette and color globals (omits lines and title).
    Color,
}

impl ThemeKindArg {
    const fn into_theme_kind(self) -> ThemeKind {
        match self {
            Self::Compound => ThemeKind::Compound,
            Self::Layout => ThemeKind::Layout,
            Self::Color => ThemeKind::Color,
        }
    }
}

/// Output wire format selector for `theme export`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub enum ThemeFormatArg {
    /// Pretty-printed `.json` compatible with `<config-dir>/presets/*.json`.
    #[default]
    Json,
    /// Compact single-line `agyt1z:` share string.
    Share,
}

/// Preset apply scope selector for `theme import --apply`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub enum ApplyScopeArg {
    /// Replace kind-relevant lines and visual globals while preserving environment preferences.
    #[default]
    LayoutAndVisual,
    /// Update only kind-relevant visual globals while preserving existing lines.
    VisualOnly,
    /// Reset lines and all globals to schema defaults plus the imported theme.
    FullReset,
}

impl ApplyScopeArg {
    const fn into_preset_apply_scope(self) -> PresetApplyScope {
        match self {
            Self::LayoutAndVisual => PresetApplyScope::LayoutAndVisual,
            Self::VisualOnly => PresetApplyScope::VisualOnly,
            Self::FullReset => PresetApplyScope::FullReset,
        }
    }
}

/// CLI arguments for `agy-statusline theme export`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ThemeExportArgs {
    /// Export an existing built-in or user catalog preset by ID instead of the active config.
    #[arg(long, value_name = "ID")]
    pub preset: Option<String>,

    /// Theme kind to export (`compound`, `layout`, or `color`).
    #[arg(long, value_enum, value_name = "KIND")]
    pub kind: Option<ThemeKindArg>,

    /// Theme ID (defaults to `custom-theme` when exporting the active config).
    #[arg(long, value_name = "ID")]
    pub id: Option<String>,

    /// Human-readable theme name (defaults to `Custom Theme` when exporting the active config).
    #[arg(long, value_name = "NAME")]
    pub name: Option<String>,

    /// Short description for the exported theme.
    #[arg(long, value_name = "TEXT")]
    pub description: Option<String>,

    /// Classification tag (repeatable).
    #[arg(long = "tag", value_name = "TAG")]
    pub tags: Vec<String>,

    /// Include the active configuration's `--title` strip (ignored for `color` themes).
    #[arg(long)]
    pub include_title: bool,

    /// Output format (`json` or `share`).
    #[arg(long, value_enum, default_value_t = ThemeFormatArg::Json)]
    pub format: ThemeFormatArg,

    /// Write output to `<PATH>` instead of `stdout`.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<PathBuf>,
}

/// CLI arguments for `agy-statusline theme import`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ThemeImportArgs {
    /// Theme `.json` file path, `-` for `stdin`, or a direct `agyt1z:` share string.
    #[arg(value_name = "SOURCE|-")]
    pub source: String,

    /// Override the imported theme ID before saving to `<config-dir>/presets/<id>.json`.
    #[arg(long, value_name = "ID")]
    pub id: Option<String>,

    /// Overwrite an existing `<config-dir>/presets/<id>.json` file.
    #[arg(long)]
    pub force: bool,

    /// Permit importing themes containing v2 `custom_command` entries.
    #[arg(long)]
    pub allow_custom_commands: bool,

    /// Apply the imported theme to the active configuration after saving it.
    #[arg(long)]
    pub apply: bool,

    /// Scope used when `--apply` updates the active configuration.
    #[arg(long, value_enum, default_value_t = ApplyScopeArg::LayoutAndVisual)]
    pub apply_scope: ApplyScopeArg,

    /// Also apply the theme's paired window `title` strip when `--apply` is set.
    #[arg(long)]
    pub include_title: bool,
}

/// Dispatches `agy-statusline theme <export|import>`.
pub fn run_theme<R: Read, W: Write, E: Write>(
    args: &ThemeArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    match &args.command {
        ThemeSubcommand::Export(export_args) => {
            run_theme_export(export_args, cli_config, env, stdout, stderr)
        }
        ThemeSubcommand::Import(import_args) => {
            run_theme_import(import_args, cli_config, env, stdin, stdout, stderr)
        }
    }
}

/// Executes `agy-statusline theme export`.
pub fn run_theme_export<W: Write, E: Write>(
    args: &ThemeExportArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    let config_path = match env.resolve_config_path(cli_config) {
        Ok(path) => path,
        Err(err) => {
            let _ = writeln!(stderr, "error: {err}");
            return ExitCode::from(1);
        }
    };
    let presets_dir = presets_dir_for_config(&config_path);

    let theme = if let Some(preset_id) = &args.preset {
        let trimmed_id = preset_id.trim();
        let catalog = list_presets(Some(&presets_dir));
        let Some(preset) = catalog.get(trimmed_id) else {
            let _ = writeln!(stderr, "error: preset '{trimmed_id}' not found");
            return ExitCode::from(1);
        };
        let mut theme = ShareableTheme::from_preset(preset);
        apply_export_overrides(&mut theme, args);
        theme
    } else {
        let loaded = load_config(&config_path);
        if let ConfigStatus::Degraded(diag) = &loaded.status {
            let _ = writeln!(
                stderr,
                "error: refusing to export theme from degraded configuration: {diag}"
            );
            return ExitCode::from(1);
        }
        let options = ThemeExportOptions {
            id: args.id.clone(),
            name: args.name.clone(),
            description: args.description.clone(),
            tags: args.tags.clone(),
            kind: args
                .kind
                .map_or(ThemeKind::Compound, ThemeKindArg::into_theme_kind),
            include_title: args.include_title,
        };
        ShareableTheme::from_config(&loaded.config, &options)
    };

    let encoded = match args.format {
        ThemeFormatArg::Json => match export_theme_json(&theme) {
            Ok(json) => json,
            Err(err) => {
                let _ = writeln!(stderr, "error: failed to export theme: {err}");
                return ExitCode::from(1);
            }
        },
        ThemeFormatArg::Share => match encode_theme_share(&theme) {
            Ok(mut share) => {
                share.push('\n');
                share
            }
            Err(err) => {
                let _ = writeln!(stderr, "error: failed to encode theme share string: {err}");
                return ExitCode::from(1);
            }
        },
    };

    if let Some(output_path) = &args.output {
        if output_path
            .as_os_str()
            .to_str()
            .is_some_and(|s| s.trim().is_empty())
        {
            let _ = writeln!(stderr, "error: --output path must not be empty");
            return ExitCode::from(1);
        }
        if let Some(parent) = output_path.parent()
            && !parent.as_os_str().is_empty()
            && let Err(err) = fs::create_dir_all(parent)
        {
            let _ = writeln!(
                stderr,
                "error: failed to create output directory {}: {err}",
                parent.display()
            );
            return ExitCode::from(1);
        }
        if let Err(err) = fs::write(output_path, encoded.as_bytes()) {
            let _ = writeln!(
                stderr,
                "error: failed to write exported theme to {}: {err}",
                output_path.display()
            );
            return ExitCode::from(1);
        }
        let format_label = match args.format {
            ThemeFormatArg::Json => "JSON",
            ThemeFormatArg::Share => "share string",
        };
        let _ = writeln!(
            stdout,
            "Exported theme '{}' ({format_label}) to {}",
            theme.id,
            output_path.display()
        );
        return ExitCode::SUCCESS;
    }

    if let Err(err) = stdout.write_all(encoded.as_bytes()) {
        let _ = writeln!(stderr, "error: failed to write theme export output: {err}");
        return ExitCode::from(1);
    }

    ExitCode::SUCCESS
}

/// Executes `agy-statusline theme import`.
pub fn run_theme_import<R: Read, W: Write, E: Write>(
    args: &ThemeImportArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    let raw_input = match read_theme_import_source(&args.source, stdin) {
        Ok(text) => text,
        Err(msg) => {
            let _ = writeln!(stderr, "error: {msg}");
            return ExitCode::from(1);
        }
    };

    let config_path = match env.resolve_config_path(cli_config) {
        Ok(path) => path,
        Err(err) => {
            let _ = writeln!(stderr, "error: {err}");
            return ExitCode::from(1);
        }
    };
    let presets_dir = presets_dir_for_config(&config_path);

    let mut decoded = match decode_theme(&raw_input) {
        Ok(decoded) => decoded,
        Err(err) => {
            let _ = writeln!(stderr, "error: failed to decode theme: {err}");
            return ExitCode::from(1);
        }
    };

    if let Some(override_id) = &args.id {
        let trimmed = override_id.trim();
        if let Err(err) = validate_theme_id(trimmed) {
            let _ = writeln!(stderr, "error: {err}");
            return ExitCode::from(1);
        }
        decoded.theme.id = trimmed.to_owned();
    }

    if !decoded.safety_warnings.is_empty() && !args.allow_custom_commands {
        let _ = writeln!(
            stderr,
            "error: imported theme '{}' contains {} v2 custom_command definition(s) requiring confirmation:",
            decoded.theme.id,
            decoded.safety_warnings.len()
        );
        for warning in &decoded.safety_warnings {
            let _ = writeln!(stderr, "  - {warning}");
        }
        let _ = writeln!(
            stderr,
            "re-run with --allow-custom-commands to allow importing these definitions"
        );
        return ExitCode::from(1);
    }

    let save_outcome = match save_theme_preset(&presets_dir, &decoded.theme, args.force) {
        Ok(outcome) => outcome,
        Err(ThemeShareError::Collision { id, path }) => {
            let _ = writeln!(
                stderr,
                "error: user preset '{id}' already exists at {}; re-run with --force to overwrite or --id <new-id> to save under a different ID",
                path.display()
            );
            return ExitCode::from(1);
        }
        Err(err) => {
            let _ = writeln!(stderr, "error: failed to save imported theme: {err}");
            return ExitCode::from(1);
        }
    };

    let action_verb = if save_outcome.overwrote_existing {
        "Overwrote"
    } else {
        "Imported"
    };
    let _ = writeln!(
        stdout,
        "{action_verb} theme '{}' to {}",
        decoded.theme.id,
        save_outcome.path.display()
    );
    if save_outcome.overrides_builtin {
        let _ = writeln!(
            stdout,
            "  note: user preset '{}' overrides the built-in preset with the same ID",
            decoded.theme.id
        );
    }

    if args.apply {
        let loaded = load_config(&config_path);
        if let ConfigStatus::Degraded(diag) = &loaded.status {
            let _ = writeln!(
                stderr,
                "error: theme was saved to {}, but refusing to apply onto degraded configuration: {diag}",
                save_outcome.path.display()
            );
            return ExitCode::from(1);
        }

        let preserved_local = loaded.config.extra.get(LOCAL_METADATA_KEY).cloned();
        let preset = decoded.theme.to_preset(PresetSource::User {
            path: save_outcome.path.clone(),
        });
        let mut applied = apply_preset(
            &loaded.config,
            &preset,
            PresetApplyOptions {
                scope: args.apply_scope.into_preset_apply_scope(),
                include_title: args.include_title,
            },
        );
        if let Some(local_meta) = preserved_local {
            applied
                .config
                .extra
                .insert(LOCAL_METADATA_KEY.to_owned(), local_meta);
        }

        match save_config(&config_path, &applied.config, SaveOptions::default()) {
            Ok(outcome) => {
                let _ = writeln!(
                    stdout,
                    "Applied theme '{}' to {}",
                    decoded.theme.id,
                    outcome.path.display()
                );
                for notice in &applied.notices {
                    let _ = writeln!(stdout, "  note: {notice}");
                }
            }
            Err(err) => {
                let _ = writeln!(
                    stderr,
                    "error: theme was saved to {}, but failed to save applied configuration: {err}",
                    save_outcome.path.display()
                );
                return ExitCode::from(1);
            }
        }
    }

    ExitCode::SUCCESS
}

fn apply_export_overrides(theme: &mut ShareableTheme, args: &ThemeExportArgs) {
    if let Some(id) = args.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        theme.id = id.to_owned();
    }
    if let Some(name) = args
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        theme.name = name.to_owned();
    }
    if let Some(description) = args
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        theme.description = description.to_owned();
    }
    if !args.tags.is_empty() {
        theme.tags = args
            .tags
            .iter()
            .map(|tag| tag.trim().to_owned())
            .filter(|tag| !tag.is_empty())
            .collect();
    }
    if let Some(kind) = args.kind {
        theme.kind = kind.into_theme_kind();
        if theme.kind == ThemeKind::Color {
            theme.lines.clear();
            theme.title = None;
        }
    }
}

fn read_theme_import_source<R: Read>(source: &str, stdin: &mut R) -> Result<String, String> {
    if source == "-" {
        let mut buf = Vec::new();
        stdin
            .take(MAX_IMPORT_STDIN_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|err| format!("failed to read theme from stdin: {err}"))?;
        if (buf.len() as u64) > MAX_IMPORT_STDIN_BYTES {
            return Err(format!(
                "stdin theme payload exceeds maximum size of {MAX_IMPORT_STDIN_BYTES} bytes"
            ));
        }
        return String::from_utf8(buf)
            .map_err(|err| format!("stdin theme payload is not valid UTF-8: {err}"));
    }

    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(String::from("theme import source must not be empty"));
    }

    if trimmed.starts_with(THEME_SHARE_PREFIX) {
        return Ok(trimmed.to_owned());
    }

    fs::read_to_string(source).map_err(|err| format!("failed to read {source}: {err}"))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::{Value, json};

    use super::*;
    use crate::cli::run_with_env;
    use crate::config::{CURRENT_SCHEMA_VERSION, CenterMode, DEFAULT_EXPORT_THEME_ID};

    static THEME_CMD_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let seq = THEME_CMD_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-theme-cmd-test-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn theme_export_supports_active_config_defaults_custom_metadata_presets_formats_and_degraded_refusal()
     {
        let dir = unique_temp_dir("export");
        let cfg_path = dir.join("settings.json");
        let out_file = dir.join("exports/my-pill.json");

        fs::write(
            &cfg_path,
            serde_json::to_vec_pretty(&json!({
                "schemaVersion": CURRENT_SCHEMA_VERSION,
                "_local": { "host": "workstation" },
                "globals": {
                    "start_cap": "\u{e0b6}",
                    "end_cap": "\u{e0b4}",
                    "center_mode": "mirror"
                },
                "lines": [
                    { "widgets": [{ "type": "agent_state" }, { "type": "cwd" }] }
                ]
            }))
            .unwrap(),
        )
        .unwrap();

        let env = CliEnv::default()
            .with_tty(false, false)
            .with_var("HOME", dir.as_os_str());

        // Default active-config share export uses custom-theme / Custom Theme.
        let mut share_out = Vec::new();
        let mut share_err = Vec::new();
        let share_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "export",
                "--format",
                "share",
            ],
            &env,
            &mut std::io::empty(),
            &mut share_out,
            &mut share_err,
        );
        assert_eq!(share_code, ExitCode::SUCCESS);
        assert!(share_err.is_empty());
        let share_token = String::from_utf8(share_out).unwrap();
        assert!(share_token.starts_with(THEME_SHARE_PREFIX));
        assert!(share_token.ends_with('\n'));
        let decoded = decode_theme(&share_token).expect("valid exported share token");
        assert_eq!(decoded.theme.id, DEFAULT_EXPORT_THEME_ID);
        assert_eq!(decoded.theme.name, "Custom Theme");
        assert_eq!(decoded.theme.visual_globals.center_mode, CenterMode::Mirror);

        // Custom metadata + JSON --output file export strips _local.
        let mut file_out = Vec::new();
        let mut file_err = Vec::new();
        let file_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "export",
                "--id",
                "my-pill",
                "--name",
                "My Pill",
                "--description",
                "Mirror pill layout",
                "--tag",
                "pill",
                "--tag",
                "mirror",
                "--kind",
                "compound",
                "--include-title",
                "--output",
                out_file.to_str().unwrap(),
            ],
            &env,
            &mut std::io::empty(),
            &mut file_out,
            &mut file_err,
        );
        assert_eq!(file_code, ExitCode::SUCCESS);
        assert!(file_err.is_empty());
        let saved_json: Value =
            serde_json::from_slice(&fs::read(&out_file).unwrap()).expect("valid json file");
        assert_eq!(saved_json["id"], json!("my-pill"));
        assert_eq!(saved_json["name"], json!("My Pill"));
        assert_eq!(saved_json["tags"], json!(["pill", "mirror"]));
        assert!(saved_json.get(LOCAL_METADATA_KEY).is_none());
        assert!(saved_json.get("title").is_some());

        // Built-in preset export via --preset.
        let mut preset_out = Vec::new();
        let mut preset_err = Vec::new();
        let preset_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "export",
                "--preset",
                "kanagawa-powerline",
                "--format",
                "share",
            ],
            &env,
            &mut std::io::empty(),
            &mut preset_out,
            &mut preset_err,
        );
        assert_eq!(preset_code, ExitCode::SUCCESS);
        assert!(preset_err.is_empty());
        let preset_decoded =
            decode_theme(&String::from_utf8(preset_out).unwrap()).expect("decode preset share");
        assert_eq!(preset_decoded.theme.id, "kanagawa-powerline");

        // Unknown --preset fails with exit code 1.
        let mut missing_err = Vec::new();
        let missing_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "export",
                "--preset",
                "does-not-exist",
            ],
            &env,
            &mut std::io::empty(),
            &mut Vec::new(),
            &mut missing_err,
        );
        assert_eq!(missing_code, ExitCode::from(1));
        assert!(
            String::from_utf8(missing_err)
                .unwrap()
                .contains("not found")
        );

        // Degraded active config refuses export with exit code 1.
        fs::write(&cfg_path, b"{not valid json").unwrap();
        let mut deg_err = Vec::new();
        let deg_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "export",
            ],
            &env,
            &mut std::io::empty(),
            &mut Vec::new(),
            &mut deg_err,
        );
        assert_eq!(deg_code, ExitCode::from(1));
        assert!(String::from_utf8(deg_err).unwrap().contains("degraded"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn theme_import_supports_file_stdin_direct_share_collisions_safety_and_apply_preserving_local()
    {
        let dir = unique_temp_dir("import");
        let cfg_path = dir.join("settings.json");
        let presets_dir = presets_dir_for_config(&cfg_path);

        fs::write(
            &cfg_path,
            serde_json::to_vec_pretty(&json!({
                "schemaVersion": CURRENT_SCHEMA_VERSION,
                "_local": { "machine": "studio-mac" },
                "globals": { "minimalist": false },
                "lines": [{ "widgets": [{ "type": "cwd" }] }]
            }))
            .unwrap(),
        )
        .unwrap();

        let env = CliEnv::default()
            .with_tty(false, false)
            .with_var("HOME", dir.as_os_str());

        // Create a portable JSON theme file and a share string.
        let sample_theme = ShareableTheme::from_config(
            &crate::config::Config::default(),
            &ThemeExportOptions {
                id: Some("kanagawa-powerline".to_owned()),
                name: Some("Custom Kanagawa".to_owned()),
                description: Some("Overrides built-in".to_owned()),
                kind: ThemeKind::Compound,
                include_title: true,
                ..Default::default()
            },
        );
        let theme_file = dir.join("theme.json");
        fs::write(&theme_file, export_theme_json(&sample_theme).unwrap()).unwrap();
        let share_token = encode_theme_share(&sample_theme).unwrap();

        // 1) Import from file overrides built-in ID and prints override note.
        let mut out1 = Vec::new();
        let mut err1 = Vec::new();
        let code1 = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "import",
                theme_file.to_str().unwrap(),
            ],
            &env,
            &mut std::io::empty(),
            &mut out1,
            &mut err1,
        );
        assert_eq!(code1, ExitCode::SUCCESS);
        assert!(err1.is_empty());
        let out1_str = String::from_utf8(out1).unwrap();
        assert!(out1_str.contains("overrides the built-in preset"));
        assert!(presets_dir.join("kanagawa-powerline.json").exists());

        // 2) Re-importing same ID without --force or --id fails cleanly without modifying file.
        let original_bytes = fs::read(presets_dir.join("kanagawa-powerline.json")).unwrap();
        let mut col_err = Vec::new();
        let col_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "import",
                &share_token,
            ],
            &env,
            &mut std::io::empty(),
            &mut Vec::new(),
            &mut col_err,
        );
        assert_eq!(col_code, ExitCode::from(1));
        let col_err_str = String::from_utf8(col_err).unwrap();
        assert!(col_err_str.contains("--force"));
        assert!(col_err_str.contains("--id"));
        assert_eq!(
            fs::read(presets_dir.join("kanagawa-powerline.json")).unwrap(),
            original_bytes
        );

        // 3) Direct agyt1z: arg with --id saves under new ID and --apply preserves _local.
        let mut apply_out = Vec::new();
        let mut apply_err = Vec::new();
        let apply_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "import",
                &share_token,
                "--id",
                "kanagawa-copy",
                "--apply",
                "--apply-scope",
                "full-reset",
            ],
            &env,
            &mut std::io::empty(),
            &mut apply_out,
            &mut apply_err,
        );
        assert_eq!(apply_code, ExitCode::SUCCESS);
        assert!(apply_err.is_empty());
        assert!(presets_dir.join("kanagawa-copy.json").exists());
        let updated_cfg = load_config(&cfg_path);
        assert_eq!(updated_cfg.status, ConfigStatus::Healthy);
        assert_eq!(
            updated_cfg.config.extra.get(LOCAL_METADATA_KEY),
            Some(&json!({ "machine": "studio-mac" }))
        );

        // 4) Stdin (`-`) import with --force overwrites existing preset.
        let mut stdin_out = Vec::new();
        let mut stdin_err = Vec::new();
        let stdin_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "import",
                "-",
                "--force",
            ],
            &env,
            &mut Cursor::new(share_token.as_bytes()),
            &mut stdin_out,
            &mut stdin_err,
        );
        assert_eq!(stdin_code, ExitCode::SUCCESS);
        assert!(stdin_err.is_empty());
        assert!(String::from_utf8(stdin_out).unwrap().contains("Overwrote"));

        // 5) custom_command payload blocked without --allow-custom-commands, allowed with flag.
        let risky_payload = json!({
            "id": "risky-cli-theme",
            "name": "Risky CLI",
            "description": "Has custom command",
            "kind": "compound",
            "lines": [
                {
                    "widgets": [
                        { "type": "custom_command", "options": { "command": "uname" } }
                    ]
                }
            ]
        })
        .to_string();

        let mut cc_err = Vec::new();
        let cc_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "import",
                "-",
            ],
            &env,
            &mut Cursor::new(risky_payload.as_bytes()),
            &mut Vec::new(),
            &mut cc_err,
        );
        assert_eq!(cc_code, ExitCode::from(1));
        assert!(
            String::from_utf8(cc_err)
                .unwrap()
                .contains("--allow-custom-commands")
        );
        assert!(!presets_dir.join("risky-cli-theme.json").exists());

        let mut cc_ok_out = Vec::new();
        let mut cc_ok_err = Vec::new();
        let cc_ok_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "theme",
                "import",
                "-",
                "--allow-custom-commands",
            ],
            &env,
            &mut Cursor::new(risky_payload.as_bytes()),
            &mut cc_ok_out,
            &mut cc_ok_err,
        );
        assert_eq!(cc_ok_code, ExitCode::SUCCESS);
        assert!(cc_ok_err.is_empty());
        assert!(presets_dir.join("risky-cli-theme.json").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn theme_subcommand_invalid_flags_under_non_tty_stdin_exit_two() {
        let env = CliEnv::default().with_tty(false, false);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run_with_env(
            ["agy-statusline", "theme", "export", "--not-a-real-flag"],
            &env,
            &mut std::io::empty(),
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(code, ExitCode::from(2));
        assert!(stdout.is_empty());
        assert!(!stderr.is_empty());
    }
}
