//! Non-interactive `caps` CLI subcommand (`list`, `show`, `apply`, `set`, and `clear`).

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use clap::{Args, Subcommand, ValueEnum};
use serde::Serialize;

use crate::config::{
    CapJoinMode, CapShapeCategory, CapShapeRecipe, CapsuleFillMode, CenterMode, Config,
    ConfigStatus, PaddingSpec, SaveOptions, apply_cap_shape, builtin_cap_shapes, detect_cap_shape,
    find_cap_shape, load_config, save_config,
};

use super::{CliEnv, ReadOnlyConfigStatus, inspect_config_read_only};

/// CLI arguments for `agy-statusline caps`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct CapsArgs {
    /// Cap shape subcommand (`list`, `show`, `apply`, `set`, or `clear`).
    #[command(subcommand)]
    pub command: CapsSubcommand,
}

/// Subcommands under `agy-statusline caps`.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum CapsSubcommand {
    /// List all curated element cap shape recipes.
    List(CapsListArgs),
    /// Show the active element cap shape configuration (strictly read-only).
    Show(CapsShowArgs),
    /// Apply a curated cap shape recipe to the active configuration.
    Apply(CapsApplyArgs),
    /// Customize individual cap glyphs, fill, join, or center mode.
    Set(CapsSetArgs),
    /// Clear active caps and reset cap shape settings to defaults.
    Clear(CapsClearArgs),
}

/// CLI arguments for `agy-statusline caps list`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct CapsListArgs {
    /// Emit structured JSON array of all built-in recipes.
    #[arg(long)]
    pub json: bool,
}

/// CLI arguments for `agy-statusline caps show`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct CapsShowArgs {
    /// Emit structured JSON describing the active cap shape settings.
    #[arg(long)]
    pub json: bool,
}

/// CLI arguments for `agy-statusline caps apply`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct CapsApplyArgs {
    /// Built-in cap shape recipe ID (see `agy-statusline caps list`).
    #[arg(value_name = "RECIPE")]
    pub recipe: String,

    /// Override center mode (`off`, `literal`, or `mirror`).
    #[arg(long, value_enum, value_name = "MODE")]
    pub center_mode: Option<CenterModeArg>,

    /// Override capsule fill mode (`auto`, `on`, or `off`).
    #[arg(long, value_enum, value_name = "MODE")]
    pub fill: Option<CapsuleFillArg>,

    /// Preserve existing `default_padding` and `default_separator`.
    #[arg(long)]
    pub keep_spacing: bool,
}

/// CLI arguments for `agy-statusline caps set`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct CapsSetArgs {
    /// Leading global cap symbol (pass `""` to clear `start_cap`).
    #[arg(long, value_name = "SYMBOL")]
    pub start: Option<String>,

    /// Trailing global cap symbol (pass `""` to clear `end_cap`).
    #[arg(long, value_name = "SYMBOL")]
    pub end: Option<String>,

    /// Single glyph applied to both ends in standalone mode, or `end_cap` only in chained mode.
    #[arg(long, value_name = "SYMBOL", conflicts_with_all = ["start", "end"])]
    pub single: Option<String>,

    /// Capsule fill mode (`auto`, `on`, or `off`).
    #[arg(long, value_enum, value_name = "MODE")]
    pub fill: Option<CapsuleFillArg>,

    /// Adjacent element join mode (`standalone` or `chained`).
    #[arg(long, value_enum, value_name = "MODE")]
    pub join: Option<CapJoinArg>,

    /// Cap orientation mode on the right half of a line (`off`, `literal`, or `mirror`).
    #[arg(long, value_enum, value_name = "MODE")]
    pub center_mode: Option<CenterModeArg>,
}

/// CLI arguments for `agy-statusline caps clear`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct CapsClearArgs {
    /// Preserve existing `default_padding` and `default_separator`.
    #[arg(long)]
    pub keep_spacing: bool,
}

/// CLI selector for [`CapsuleFillMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CapsuleFillArg {
    /// Automatically fill elements when solid shape caps are active.
    Auto,
    /// Always apply capsule surface fills.
    On,
    /// Disable automatic capsule surface fills.
    Off,
}

impl From<CapsuleFillArg> for CapsuleFillMode {
    fn from(value: CapsuleFillArg) -> Self {
        match value {
            CapsuleFillArg::Auto => Self::Auto,
            CapsuleFillArg::On => Self::On,
            CapsuleFillArg::Off => Self::Off,
        }
    }
}

/// CLI selector for [`CapJoinMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CapJoinArg {
    /// Render each capped element as a standalone capsule.
    Standalone,
    /// Chain contiguous elements with alternating surfaces and bg-to-bg transitions.
    Chained,
}

impl From<CapJoinArg> for CapJoinMode {
    fn from(value: CapJoinArg) -> Self {
        match value {
            CapJoinArg::Standalone => Self::Standalone,
            CapJoinArg::Chained => Self::Chained,
        }
    }
}

/// CLI selector for [`CenterMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CenterModeArg {
    /// Keep declared cap orientation across the entire line.
    Off,
    /// Swap `start_cap` and `end_cap` verbatim on right-half capsules.
    Literal,
    /// Swap `start_cap` and `end_cap` and mirror directional glyphs on right-half capsules.
    Mirror,
}

impl From<CenterModeArg> for CenterMode {
    fn from(value: CenterModeArg) -> Self {
        match value {
            CenterModeArg::Off => Self::Off,
            CenterModeArg::Literal => Self::Literal,
            CenterModeArg::Mirror => Self::Mirror,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct CapsShowReport {
    recipe: &'static str,
    start_cap: Option<String>,
    end_cap: Option<String>,
    capsule_fill: CapsuleFillMode,
    cap_join: CapJoinMode,
    center_mode: CenterMode,
    default_padding: PaddingSpec,
    default_separator: Option<String>,
}

/// Dispatches `agy-statusline caps <list|show|apply|set|clear>`.
pub fn run_caps<W: Write, E: Write>(
    args: &CapsArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    match &args.command {
        CapsSubcommand::List(list_args) => run_caps_list(list_args, stdout, stderr),
        CapsSubcommand::Show(show_args) => {
            run_caps_show(show_args, cli_config, env, stdout, stderr)
        }
        CapsSubcommand::Apply(apply_args) => {
            run_caps_apply(apply_args, cli_config, env, stdout, stderr)
        }
        CapsSubcommand::Set(set_args) => run_caps_set(set_args, cli_config, env, stdout, stderr),
        CapsSubcommand::Clear(clear_args) => {
            run_caps_clear(clear_args, cli_config, env, stdout, stderr)
        }
    }
}

fn run_caps_list<W: Write, E: Write>(
    args: &CapsListArgs,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    let recipes = builtin_cap_shapes();

    if args.json {
        let encoded = match serde_json::to_string_pretty(recipes) {
            Ok(json) => json,
            Err(err) => {
                let _ = writeln!(stderr, "error: failed to serialize cap shapes: {err}");
                return ExitCode::from(1);
            }
        };
        if let Err(err) = writeln!(stdout, "{encoded}") {
            let _ = writeln!(stderr, "error: failed to write caps list output: {err}");
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }

    let mut current_category: Option<CapShapeCategory> = None;
    for recipe in recipes {
        if current_category != Some(recipe.category) {
            if current_category.is_some() {
                let _ = writeln!(stdout);
            }
            let _ = writeln!(stdout, "{}", recipe.category.label());
            current_category = Some(recipe.category);
        }

        let caps_summary = format_recipe_caps(recipe);
        let padding = format_padding(recipe.default_padding);
        let separator = format_separator(recipe.default_separator);
        if let Err(err) = writeln!(
            stdout,
            "  {:<20} {:<20} {:<10} pad={padding} sep={separator}  {}",
            recipe.id, recipe.name, caps_summary, recipe.description
        ) {
            let _ = writeln!(stderr, "error: failed to write caps list output: {err}");
            return ExitCode::from(1);
        }
    }

    ExitCode::SUCCESS
}

fn run_caps_show<W: Write, E: Write>(
    args: &CapsShowArgs,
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

    let inspection = inspect_config_read_only(&config_path);
    if let ReadOnlyConfigStatus::Degraded { message, .. } = &inspection.status {
        let _ = writeln!(
            stderr,
            "error: cannot inspect degraded configuration {}: {message}",
            config_path.display()
        );
        return ExitCode::from(1);
    }

    let globals = &inspection.config.globals;
    let report = CapsShowReport {
        recipe: detect_cap_shape(globals).map_or("custom", |recipe| recipe.id),
        start_cap: normalize_non_empty_opt(globals.start_cap.as_deref()),
        end_cap: normalize_non_empty_opt(globals.end_cap.as_deref()),
        capsule_fill: globals.capsule_fill,
        cap_join: globals.cap_join,
        center_mode: globals.center_mode,
        default_padding: globals.default_padding,
        default_separator: globals.default_separator.clone(),
    };

    if args.json {
        let encoded = match serde_json::to_string_pretty(&report) {
            Ok(json) => json,
            Err(err) => {
                let _ = writeln!(stderr, "error: failed to serialize cap shape status: {err}");
                return ExitCode::from(1);
            }
        };
        if let Err(err) = writeln!(stdout, "{encoded}") {
            let _ = writeln!(stderr, "error: failed to write caps show output: {err}");
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }

    let result = (|| -> std::io::Result<()> {
        writeln!(stdout, "recipe:            {}", report.recipe)?;
        writeln!(
            stdout,
            "start_cap:         {}",
            format_cap_value(report.start_cap.as_deref())
        )?;
        writeln!(
            stdout,
            "end_cap:           {}",
            format_cap_value(report.end_cap.as_deref())
        )?;
        writeln!(
            stdout,
            "capsule_fill:      {}",
            report.capsule_fill.as_str()
        )?;
        writeln!(stdout, "cap_join:          {}", report.cap_join.as_str())?;
        writeln!(stdout, "center_mode:       {}", report.center_mode.as_str())?;
        writeln!(
            stdout,
            "default_padding:   {}",
            format_padding(report.default_padding)
        )?;
        writeln!(
            stdout,
            "default_separator: {}",
            format_separator(report.default_separator.as_deref())
        )?;
        Ok(())
    })();

    if let Err(err) = result {
        let _ = writeln!(stderr, "error: failed to write caps show output: {err}");
        return ExitCode::from(1);
    }

    ExitCode::SUCCESS
}

fn run_caps_apply<W: Write, E: Write>(
    args: &CapsApplyArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    let requested = args.recipe.trim();
    let Some(recipe) = find_cap_shape(requested) else {
        let available: Vec<&str> = builtin_cap_shapes().iter().map(|r| r.id).collect();
        let _ = writeln!(
            stderr,
            "error: unknown cap shape recipe '{requested}'. Available recipes: {}",
            available.join(", ")
        );
        return ExitCode::from(1);
    };

    let config_path = match env.resolve_config_path(cli_config) {
        Ok(path) => path,
        Err(err) => {
            let _ = writeln!(stderr, "error: {err}");
            return ExitCode::from(1);
        }
    };

    let mut config = match load_mutable_config(&config_path, stderr) {
        Ok(config) => config,
        Err(code) => return code,
    };

    apply_cap_shape(&mut config.globals, recipe, args.keep_spacing);
    if let Some(fill) = args.fill {
        config.globals.capsule_fill = fill.into();
    }
    if let Some(center_mode) = args.center_mode {
        config.globals.center_mode = center_mode.into();
    }

    match save_config(&config_path, &config, SaveOptions::default()) {
        Ok(outcome) => {
            let _ = writeln!(
                stdout,
                "Applied cap shape '{}' to {}",
                recipe.id,
                outcome.path.display()
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            let _ = writeln!(
                stderr,
                "error: failed to save configuration {}: {err}",
                config_path.display()
            );
            ExitCode::from(1)
        }
    }
}

fn run_caps_set<W: Write, E: Write>(
    args: &CapsSetArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    let has_mutation = args.start.is_some()
        || args.end.is_some()
        || args.single.is_some()
        || args.fill.is_some()
        || args.join.is_some()
        || args.center_mode.is_some();
    if !has_mutation {
        let _ = writeln!(
            stderr,
            "error: caps set requires at least one of --start, --end, --single, --fill, --join, or --center-mode"
        );
        return ExitCode::from(1);
    }

    let config_path = match env.resolve_config_path(cli_config) {
        Ok(path) => path,
        Err(err) => {
            let _ = writeln!(stderr, "error: {err}");
            return ExitCode::from(1);
        }
    };

    let mut config = match load_mutable_config(&config_path, stderr) {
        Ok(config) => config,
        Err(code) => return code,
    };

    if let Some(join) = args.join {
        config.globals.cap_join = join.into();
    }

    if let Some(single) = &args.single {
        let normalized = normalize_non_empty(single);
        if config.globals.cap_join == CapJoinMode::Chained {
            config.globals.start_cap = None;
            config.globals.end_cap = normalized;
        } else {
            config.globals.start_cap.clone_from(&normalized);
            config.globals.end_cap = normalized;
        }
    } else {
        if let Some(start) = &args.start {
            config.globals.start_cap = normalize_non_empty(start);
        }
        if let Some(end) = &args.end {
            config.globals.end_cap = normalize_non_empty(end);
        }
    }

    if let Some(fill) = args.fill {
        config.globals.capsule_fill = fill.into();
    }
    if let Some(center_mode) = args.center_mode {
        config.globals.center_mode = center_mode.into();
    }

    let detected = detect_cap_shape(&config.globals).map_or("custom", |recipe| recipe.id);
    match save_config(&config_path, &config, SaveOptions::default()) {
        Ok(outcome) => {
            let _ = writeln!(
                stdout,
                "Updated cap shape ({detected}) in {}",
                outcome.path.display()
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            let _ = writeln!(
                stderr,
                "error: failed to save configuration {}: {err}",
                config_path.display()
            );
            ExitCode::from(1)
        }
    }
}

fn run_caps_clear<W: Write, E: Write>(
    args: &CapsClearArgs,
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

    let mut config = match load_mutable_config(&config_path, stderr) {
        Ok(config) => config,
        Err(code) => return code,
    };

    if let Some(none_recipe) = find_cap_shape("none") {
        apply_cap_shape(&mut config.globals, none_recipe, args.keep_spacing);
    } else {
        config.globals.start_cap = None;
        config.globals.end_cap = None;
        config.globals.start_cap_fg = None;
        config.globals.end_cap_fg = None;
        config.globals.capsule_fill = CapsuleFillMode::Auto;
        config.globals.cap_join = CapJoinMode::Standalone;
        if !args.keep_spacing {
            config.globals.default_padding = PaddingSpec::uniform(1);
            config.globals.default_separator = Some(" | ".to_owned());
        }
    }
    config.globals.center_mode = CenterMode::Off;

    match save_config(&config_path, &config, SaveOptions::default()) {
        Ok(outcome) => {
            let _ = writeln!(stdout, "Cleared cap shape in {}", outcome.path.display());
            ExitCode::SUCCESS
        }
        Err(err) => {
            let _ = writeln!(
                stderr,
                "error: failed to save configuration {}: {err}",
                config_path.display()
            );
            ExitCode::from(1)
        }
    }
}

fn load_mutable_config<E: Write>(config_path: &Path, stderr: &mut E) -> Result<Config, ExitCode> {
    let inspection = inspect_config_read_only(config_path);
    if let ReadOnlyConfigStatus::Degraded { message, .. } = inspection.status {
        let _ = writeln!(
            stderr,
            "error: refusing to modify degraded configuration {}: {message}",
            config_path.display()
        );
        return Err(ExitCode::from(1));
    }

    let loaded = load_config(config_path);
    if let ConfigStatus::Degraded(diag) = loaded.status {
        let _ = writeln!(
            stderr,
            "error: refusing to modify degraded configuration: {diag}"
        );
        return Err(ExitCode::from(1));
    }

    Ok(loaded.config)
}

fn normalize_non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

fn normalize_non_empty_opt(value: Option<&str>) -> Option<String> {
    value.filter(|s| !s.is_empty()).map(str::to_owned)
}

fn format_cap_value(value: Option<&str>) -> &str {
    value.filter(|s| !s.is_empty()).unwrap_or("none")
}

fn format_recipe_caps(recipe: &CapShapeRecipe) -> String {
    match (recipe.start_cap, recipe.end_cap) {
        (Some(start), Some(end)) => format!("{start}..{end}"),
        (None, Some(end)) => format!("..{end}"),
        (Some(start), None) => format!("{start}.."),
        (None, None) => "none".to_owned(),
    }
}

fn format_padding(padding: PaddingSpec) -> String {
    if padding.left == padding.right {
        padding.left.to_string()
    } else {
        format!("left={}, right={}", padding.left, padding.right)
    }
}

fn format_separator(separator: Option<&str>) -> String {
    match separator {
        Some(sep) => format!("{sep:?}"),
        None => "none".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::{Value, json};

    use super::*;
    use crate::cli::run_with_env;
    use crate::config::{CURRENT_SCHEMA_VERSION, LOCAL_METADATA_KEY};

    static CAPS_CMD_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let seq = CAPS_CMD_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-caps-cmd-test-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn run_args(env: &CliEnv, args: &[&str]) -> (ExitCode, String, String) {
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run_with_env(args, env, &mut std::io::empty(), &mut stdout, &mut stderr);
        (
            code,
            String::from_utf8(stdout).expect("stdout utf8"),
            String::from_utf8(stderr).expect("stderr utf8"),
        )
    }

    #[test]
    fn caps_list_supports_plain_and_json_without_config_io() {
        let env = CliEnv::default().with_tty(false, false);

        let (plain_code, plain_out, plain_err) =
            run_args(&env, &["agy-statusline", "caps", "list"]);
        assert_eq!(plain_code, ExitCode::SUCCESS);
        assert!(plain_err.is_empty());
        assert!(plain_out.contains("Standalone Solids"));
        assert!(plain_out.contains("Single-Symbol Cutouts"));
        assert!(plain_out.contains("Chained Powerline"));
        assert!(plain_out.contains("Outline Wraps"));
        assert!(plain_out.contains("Reset"));
        for recipe in builtin_cap_shapes() {
            assert!(
                plain_out.contains(recipe.id),
                "plain list missing recipe id {}",
                recipe.id
            );
        }

        let (json_code, json_out, json_err) =
            run_args(&env, &["agy-statusline", "caps", "list", "--json"]);
        assert_eq!(json_code, ExitCode::SUCCESS);
        assert!(json_err.is_empty());
        let parsed: Value = serde_json::from_str(&json_out).expect("valid json");
        let list = parsed.as_array().expect("json array");
        assert_eq!(list.len(), 17);
        assert_eq!(list[0]["id"], json!("pill"));
        assert_eq!(list[16]["id"], json!("none"));
    }

    #[test]
    fn caps_show_is_strictly_read_only_for_missing_valid_and_corrupt_configs() {
        let dir = unique_temp_dir("show");
        let env = CliEnv::default()
            .with_tty(false, false)
            .with_var("HOME", dir.as_os_str());

        // Missing file reports default `none` and creates zero files/dirs.
        let missing = dir.join("nested/settings.json");
        let missing_str = missing.to_str().unwrap();
        let (code, out, err) = run_args(
            &env,
            &[
                "agy-statusline",
                "--config",
                missing_str,
                "caps",
                "show",
                "--json",
            ],
        );
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(err.is_empty());
        let parsed: Value = serde_json::from_str(&out).expect("valid show json");
        assert_eq!(parsed["recipe"], json!("none"));
        assert!(parsed["start_cap"].is_null());
        assert!(parsed["end_cap"].is_null());
        assert_eq!(parsed["capsule_fill"], json!("auto"));
        assert_eq!(parsed["cap_join"], json!("standalone"));
        assert_eq!(parsed["center_mode"], json!("off"));
        assert_eq!(parsed["default_padding"], json!(1));
        assert_eq!(parsed["default_separator"], json!(" | "));
        assert!(!missing.parent().unwrap().exists());

        // Custom combination reports `"custom"` in plain and JSON modes.
        let cfg = dir.join("settings.json");
        let cfg_str = cfg.to_str().unwrap();
        let custom_bytes = serde_json::to_vec_pretty(&json!({
            "schemaVersion": CURRENT_SCHEMA_VERSION,
            "globals": {
                "start_cap": "{",
                "end_cap": "}",
                "capsule_fill": "on",
                "cap_join": "standalone",
                "center_mode": "mirror",
                "default_padding": 2,
                "default_separator": " :: "
            },
            "lines": []
        }))
        .unwrap();
        fs::write(&cfg, &custom_bytes).unwrap();

        let (plain_code, plain_out, plain_err) = run_args(
            &env,
            &["agy-statusline", "--config", cfg_str, "caps", "show"],
        );
        assert_eq!(plain_code, ExitCode::SUCCESS);
        assert!(plain_err.is_empty());
        assert!(plain_out.contains("recipe:            custom"));
        assert!(plain_out.contains("start_cap:         {"));
        assert!(plain_out.contains("end_cap:           }"));
        assert!(plain_out.contains("capsule_fill:      on"));
        assert!(plain_out.contains("center_mode:       mirror"));
        assert_eq!(fs::read(&cfg).unwrap(), custom_bytes);

        // Corrupt file fails with exit 1 and leaves disk untouched.
        let corrupt = b"{not-json";
        fs::write(&cfg, corrupt).unwrap();
        let (bad_code, bad_out, bad_err) = run_args(
            &env,
            &["agy-statusline", "--config", cfg_str, "caps", "show"],
        );
        assert_eq!(bad_code, ExitCode::from(1));
        assert!(bad_out.is_empty());
        assert!(bad_err.contains("degraded"));
        assert_eq!(fs::read(&cfg).unwrap(), corrupt);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn caps_apply_set_clear_preserve_local_and_guard_corrupt_files() {
        let dir = unique_temp_dir("mutate");
        let cfg = dir.join("settings.json");
        let cfg_str = cfg.to_str().unwrap();
        fs::write(
            &cfg,
            serde_json::to_vec_pretty(&json!({
                "schemaVersion": CURRENT_SCHEMA_VERSION,
                "_local": { "machine": "dev-box" },
                "globals": {
                    "fg": "cyan",
                    "bg": "#111111",
                    "start_cap_fg": "red",
                    "end_cap_fg": "blue",
                    "default_padding": 3,
                    "default_separator": " :: "
                },
                "lines": [{ "widgets": [{ "type": "cwd" }] }]
            }))
            .unwrap(),
        )
        .unwrap();

        let env = CliEnv::default()
            .with_tty(false, false)
            .with_var("HOME", dir.as_os_str());

        // Unknown recipe fails exit 1 without mutating disk.
        let before = fs::read(&cfg).unwrap();
        let (unk_code, _, unk_err) = run_args(
            &env,
            &[
                "agy-statusline",
                "--config",
                cfg_str,
                "caps",
                "apply",
                "bogus",
            ],
        );
        assert_eq!(unk_code, ExitCode::from(1));
        assert!(unk_err.contains("unknown cap shape recipe"));
        assert_eq!(fs::read(&cfg).unwrap(), before);

        // apply with --keep-spacing + --center-mode + --fill preserves _local and colors.
        let (code, _, err) = run_args(
            &env,
            &[
                "agy-statusline",
                "--config",
                cfg_str,
                "caps",
                "apply",
                "ribbon",
                "--center-mode",
                "mirror",
                "--fill",
                "on",
                "--keep-spacing",
            ],
        );
        assert_eq!(code, ExitCode::SUCCESS, "stderr={err}");
        let json_val: Value = serde_json::from_slice(&fs::read(&cfg).unwrap()).unwrap();
        assert_eq!(json_val[LOCAL_METADATA_KEY]["machine"], json!("dev-box"));
        assert_eq!(json_val["globals"]["fg"], json!("cyan"));
        assert_eq!(json_val["globals"]["bg"], json!("#111111"));
        assert_eq!(json_val["globals"]["start_cap"], json!("\u{e0b0}"));
        assert_eq!(json_val["globals"]["end_cap"], json!("\u{e0b0}"));
        assert_eq!(json_val["globals"]["center_mode"], json!("mirror"));
        assert_eq!(json_val["globals"]["capsule_fill"], json!("on"));
        assert_eq!(json_val["globals"]["default_padding"], json!(3));
        assert_eq!(json_val["globals"]["default_separator"], json!(" :: "));

        // caps set with no mutation flags fails exit 1.
        let (empty_code, _, empty_err) = run_args(
            &env,
            &["agy-statusline", "--config", cfg_str, "caps", "set"],
        );
        assert_eq!(empty_code, ExitCode::from(1));
        assert!(empty_err.contains("requires at least one"));

        // caps set --single in standalone mode sets both caps.
        let (s1_code, _, s1_err) = run_args(
            &env,
            &[
                "agy-statusline",
                "--config",
                cfg_str,
                "caps",
                "set",
                "--single",
                "\u{e0b8}",
                "--join",
                "standalone",
            ],
        );
        assert_eq!(s1_code, ExitCode::SUCCESS, "stderr={s1_err}");
        let s1_json: Value = serde_json::from_slice(&fs::read(&cfg).unwrap()).unwrap();
        assert_eq!(s1_json["globals"]["start_cap"], json!("\u{e0b8}"));
        assert_eq!(s1_json["globals"]["end_cap"], json!("\u{e0b8}"));
        assert!(s1_json["globals"].get("cap_join").is_none()); // standalone omitted when default

        // caps set --single with --join chained sets end_cap and clears start_cap.
        let (s2_code, _, s2_err) = run_args(
            &env,
            &[
                "agy-statusline",
                "--config",
                cfg_str,
                "caps",
                "set",
                "--single",
                "\u{e0b0}",
                "--join",
                "chained",
            ],
        );
        assert_eq!(s2_code, ExitCode::SUCCESS, "stderr={s2_err}");
        let s2_json: Value = serde_json::from_slice(&fs::read(&cfg).unwrap()).unwrap();
        assert!(s2_json["globals"].get("start_cap").is_none());
        assert_eq!(s2_json["globals"]["end_cap"], json!("\u{e0b0}"));
        assert_eq!(s2_json["globals"]["cap_join"], json!("chained"));

        // caps set --start/--end and clearing just start via "".
        let (s3_code, _, s3_err) = run_args(
            &env,
            &[
                "agy-statusline",
                "--config",
                cfg_str,
                "caps",
                "set",
                "--start",
                "[",
                "--end",
                "]",
                "--join",
                "standalone",
            ],
        );
        assert_eq!(s3_code, ExitCode::SUCCESS, "stderr={s3_err}");
        let (s4_code, _, s4_err) = run_args(
            &env,
            &[
                "agy-statusline",
                "--config",
                cfg_str,
                "caps",
                "set",
                "--start",
                "",
            ],
        );
        assert_eq!(s4_code, ExitCode::SUCCESS, "stderr={s4_err}");
        let s4_json: Value = serde_json::from_slice(&fs::read(&cfg).unwrap()).unwrap();
        assert!(s4_json["globals"].get("start_cap").is_none());
        assert_eq!(s4_json["globals"]["end_cap"], json!("]"));

        // caps clear resets caps, cap fg overrides, fill, join, center_mode, and spacing.
        let (clr_code, _, clr_err) = run_args(
            &env,
            &["agy-statusline", "--config", cfg_str, "caps", "clear"],
        );
        assert_eq!(clr_code, ExitCode::SUCCESS, "stderr={clr_err}");
        let clr_json: Value = serde_json::from_slice(&fs::read(&cfg).unwrap()).unwrap();
        assert_eq!(clr_json[LOCAL_METADATA_KEY]["machine"], json!("dev-box"));
        assert_eq!(clr_json["globals"]["fg"], json!("cyan"));
        assert!(clr_json["globals"].get("start_cap").is_none());
        assert!(clr_json["globals"].get("end_cap").is_none());
        assert!(clr_json["globals"].get("start_cap_fg").is_none());
        assert!(clr_json["globals"].get("end_cap_fg").is_none());
        assert!(clr_json["globals"].get("capsule_fill").is_none());
        assert!(clr_json["globals"].get("cap_join").is_none());
        assert!(clr_json["globals"].get("center_mode").is_none());
        assert_eq!(clr_json["globals"]["default_padding"], json!(1));
        assert_eq!(clr_json["globals"]["default_separator"], json!(" | "));

        // Corrupt config refuses apply/set/clear with exit 1 and untouched bytes.
        let corrupt = b"{corrupt";
        fs::write(&cfg, corrupt).unwrap();
        for argv in [
            vec![
                "agy-statusline",
                "--config",
                cfg_str,
                "caps",
                "apply",
                "pill",
            ],
            vec![
                "agy-statusline",
                "--config",
                cfg_str,
                "caps",
                "set",
                "--start",
                "(",
            ],
            vec!["agy-statusline", "--config", cfg_str, "caps", "clear"],
        ] {
            let (bad_code, bad_out, bad_err) = run_args(&env, &argv);
            assert_eq!(bad_code, ExitCode::from(1), "expected exit 1 for {argv:?}");
            assert!(bad_out.is_empty());
            assert!(bad_err.contains("degraded"));
            assert_eq!(fs::read(&cfg).unwrap(), corrupt);
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
