//! Non-interactive `export` and `import` CLI subcommands backed by Wave 2 (`src/config/`).

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args;

use crate::config::{
    Config, ConfigStatus, ImportMode, SaveError, SaveOptions, export_portable, import_config,
    load_config, save_config,
};

use super::CliEnv;

/// Maximum JSON payload size accepted when reading `import -` from `stdin` (4 MiB).
pub const MAX_IMPORT_STDIN_BYTES: u64 = 4 * 1024 * 1024;

/// CLI arguments for `agy-statusline export`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ExportArgs {
    /// Write portable JSON to `<PATH>` instead of `stdout`.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<PathBuf>,
}

/// CLI arguments for `agy-statusline import`.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct ImportArgs {
    /// Path to a JSON configuration file, or `-` to read JSON from `stdin`.
    #[arg(value_name = "PATH|-")]
    pub source: PathBuf,

    /// Apply RFC 7396 JSON Merge Patch onto the active configuration instead of replacing it.
    #[arg(long)]
    pub merge: bool,

    /// Permit importing configurations containing v2 `custom_command` entries.
    #[arg(long)]
    pub allow_custom_commands: bool,

    /// Back up and overwrite an existing corrupt or unsupported configuration file.
    #[arg(long)]
    pub overwrite_corrupt: bool,
}

/// Executes `agy-statusline export` using Wave 2 portable export.
pub fn run_export<W: Write, E: Write>(
    args: &ExportArgs,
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

    let loaded = load_config(&config_path);
    if let ConfigStatus::Degraded(diag) = &loaded.status {
        let _ = writeln!(
            stderr,
            "error: refusing to export degraded configuration: {diag}"
        );
        return ExitCode::from(1);
    }

    let exported = match export_portable(&loaded.config) {
        Ok(json) => json,
        Err(err) => {
            let _ = writeln!(stderr, "error: failed to export configuration: {err}");
            return ExitCode::from(1);
        }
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
        if let Err(err) = fs::write(output_path, exported.as_bytes()) {
            let _ = writeln!(
                stderr,
                "error: failed to write exported configuration to {}: {err}",
                output_path.display()
            );
            return ExitCode::from(1);
        }
        let _ = writeln!(
            stdout,
            "Exported portable configuration to {}",
            output_path.display()
        );
        return ExitCode::SUCCESS;
    }

    if let Err(err) = stdout.write_all(exported.as_bytes()) {
        let _ = writeln!(stderr, "error: failed to write export output: {err}");
        return ExitCode::from(1);
    }

    ExitCode::SUCCESS
}

/// Executes `agy-statusline import` using Wave 2 import, safety checks, and atomic persistence.
pub fn run_import<R: Read, W: Write, E: Write>(
    args: &ImportArgs,
    cli_config: Option<&Path>,
    env: &CliEnv,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> ExitCode {
    let raw_json = match read_import_source(&args.source, stdin) {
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

    let mode = if args.merge {
        ImportMode::Merge
    } else {
        ImportMode::Replace
    };

    let base_config = match mode {
        ImportMode::Replace => Config::default(),
        ImportMode::Merge => {
            let loaded = load_config(&config_path);
            match &loaded.status {
                ConfigStatus::Degraded(diag) if !args.overwrite_corrupt => {
                    let _ = writeln!(
                        stderr,
                        "error: refusing to merge onto damaged configuration: {diag}; re-run with --overwrite-corrupt to back up and replace with merged defaults"
                    );
                    return ExitCode::from(1);
                }
                ConfigStatus::Degraded(_) => Config::default(),
                ConfigStatus::Healthy
                | ConfigStatus::DefaultNewFile
                | ConfigStatus::Migrated { .. } => loaded.config,
            }
        }
    };

    let imported = match import_config(&base_config, &raw_json, mode) {
        Ok(result) => result,
        Err(err) => {
            let _ = writeln!(stderr, "error: failed to import configuration: {err}");
            return ExitCode::from(1);
        }
    };

    if !imported.safety_warnings.is_empty() && !args.allow_custom_commands {
        let _ = writeln!(
            stderr,
            "error: imported configuration contains {} v2 custom_command definition(s) requiring confirmation:",
            imported.safety_warnings.len()
        );
        for warning in &imported.safety_warnings {
            let _ = writeln!(stderr, "  - {warning}");
        }
        let _ = writeln!(
            stderr,
            "re-run with --allow-custom-commands to allow importing these definitions"
        );
        return ExitCode::from(1);
    }

    let save_outcome = match save_config(
        &config_path,
        &imported.config,
        SaveOptions {
            allow_overwrite_corrupt: args.overwrite_corrupt,
        },
    ) {
        Ok(outcome) => outcome,
        Err(SaveError::OverwriteConfirmationRequired(diag)) => {
            let _ = writeln!(
                stderr,
                "error: {diag}; re-run with --overwrite-corrupt to write a .corrupt.<timestamp>.bak backup and overwrite it"
            );
            return ExitCode::from(1);
        }
        Err(err) => {
            let _ = writeln!(
                stderr,
                "error: failed to save imported configuration: {err}"
            );
            return ExitCode::from(1);
        }
    };

    let mode_label = match mode {
        ImportMode::Replace => "replace",
        ImportMode::Merge => "merge",
    };
    let _ = writeln!(
        stdout,
        "Imported configuration ({mode_label}) to {}",
        save_outcome.path.display()
    );
    if let Some(from_version) = imported.migrated_from {
        let _ = writeln!(
            stdout,
            "  migrated imported payload from schema v{from_version}"
        );
    }
    if let Some(backup) = &save_outcome.backup_path {
        let _ = writeln!(stdout, "  corrupt backup: {}", backup.display());
    }
    ExitCode::SUCCESS
}

fn read_import_source<R: Read>(source: &Path, stdin: &mut R) -> Result<String, String> {
    if source == Path::new("-") {
        let mut buf = Vec::new();
        stdin
            .take(MAX_IMPORT_STDIN_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|err| format!("failed to read JSON from stdin: {err}"))?;
        if (buf.len() as u64) > MAX_IMPORT_STDIN_BYTES {
            return Err(format!(
                "stdin import payload exceeds maximum size of {MAX_IMPORT_STDIN_BYTES} bytes"
            ));
        }
        return String::from_utf8(buf)
            .map_err(|err| format!("stdin import payload is not valid UTF-8: {err}"));
    }

    if source
        .as_os_str()
        .to_str()
        .is_some_and(|s| s.trim().is_empty())
    {
        return Err(String::from("import source path must not be empty"));
    }

    fs::read_to_string(source).map_err(|err| format!("failed to read {}: {err}", source.display()))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::{Value, json};

    use super::*;
    use crate::cli::run_with_env;
    use crate::config::{CURRENT_SCHEMA_VERSION, LOCAL_METADATA_KEY};

    static TRANSFER_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let seq = TRANSFER_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-transfer-cmd-test-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn export_strips_local_metadata_and_refuses_degraded_config() {
        let dir = unique_temp_dir("export");
        let cfg_path = dir.join("settings.json");
        let out_file = dir.join("nested/backup.json");

        fs::write(
            &cfg_path,
            serde_json::to_vec_pretty(&json!({
                "schemaVersion": CURRENT_SCHEMA_VERSION,
                "_local": { "machine": "laptop" },
                "globals": { "minimalist": true },
                "lines": []
            }))
            .unwrap(),
        )
        .unwrap();

        let env = CliEnv::default()
            .with_tty(false, false)
            .with_var("HOME", dir.as_os_str());

        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "export",
            ],
            &env,
            &mut std::io::empty(),
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(stderr.is_empty());
        let exported: Value = serde_json::from_slice(&stdout).expect("valid exported json");
        assert_eq!(exported["schemaVersion"], json!(CURRENT_SCHEMA_VERSION));
        assert!(exported.get(LOCAL_METADATA_KEY).is_none());
        assert_eq!(exported["globals"]["minimalist"], json!(true));

        let mut file_out = Vec::new();
        let mut file_err = Vec::new();
        let file_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "export",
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
        let saved_export: Value =
            serde_json::from_slice(&fs::read(&out_file).unwrap()).expect("valid file export");
        assert_eq!(saved_export, exported);

        // Corrupt config must refuse export without touching disk.
        let corrupt_bytes = b"{broken json";
        fs::write(&cfg_path, corrupt_bytes).unwrap();
        let mut deg_out = Vec::new();
        let mut deg_err = Vec::new();
        let deg_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "export",
            ],
            &env,
            &mut std::io::empty(),
            &mut deg_out,
            &mut deg_err,
        );
        assert_eq!(deg_code, ExitCode::from(1));
        assert!(deg_out.is_empty());
        assert!(!deg_err.is_empty());
        assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_supports_replace_and_merge_from_file_and_stdin() {
        let dir = unique_temp_dir("import_replace_merge");
        let cfg_path = dir.join("settings.json");
        let full_path = dir.join("full.json");
        fs::write(
            &full_path,
            serde_json::to_vec_pretty(&json!({
                "schemaVersion": 1,
                "globals": {
                    "minimalist": false,
                    "default_separator": " | "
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

        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let replace_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "import",
                full_path.to_str().unwrap(),
            ],
            &env,
            &mut std::io::empty(),
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(replace_code, ExitCode::SUCCESS);
        assert!(stderr.is_empty());

        // Merge from stdin (`-`) updates minimalist while preserving lines and default_separator.
        let patch = br#"{"globals":{"minimalist":true}}"#;
        let mut merge_out = Vec::new();
        let mut merge_err = Vec::new();
        let merge_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "import",
                "-",
                "--merge",
            ],
            &env,
            &mut Cursor::new(patch),
            &mut merge_out,
            &mut merge_err,
        );
        assert_eq!(merge_code, ExitCode::SUCCESS);
        assert!(merge_err.is_empty());

        let loaded = load_config(&cfg_path);
        assert_eq!(loaded.status, ConfigStatus::Healthy);
        assert!(loaded.config.globals.minimalist);
        assert_eq!(
            loaded.config.globals.default_separator.as_deref(),
            Some(" | ")
        );
        assert_eq!(loaded.config.lines.len(), 1);
        assert_eq!(loaded.config.lines[0].widgets.len(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_blocks_custom_commands_without_flag_and_protects_corrupt_files() {
        let dir = unique_temp_dir("safety_and_corrupt");
        let cfg_path = dir.join("settings.json");
        let custom_cmd_file = dir.join("custom.json");
        let valid_file = dir.join("valid.json");

        fs::write(
            &custom_cmd_file,
            serde_json::to_vec_pretty(&json!({
                "schemaVersion": 1,
                "lines": [
                    {
                        "widgets": [
                            { "type": "cwd" },
                            { "type": "custom_command", "options": { "command": "uptime" } }
                        ]
                    }
                ],
                "custom_commands": { "a": { "cmd": "date" } }
            }))
            .unwrap(),
        )
        .unwrap();

        fs::write(
            &valid_file,
            serde_json::to_vec_pretty(&json!({
                "schemaVersion": 1,
                "globals": { "minimalist": true },
                "lines": []
            }))
            .unwrap(),
        )
        .unwrap();

        let corrupt_bytes = b"{not-valid-json";
        fs::write(&cfg_path, corrupt_bytes).unwrap();

        let env = CliEnv::default()
            .with_tty(false, false)
            .with_var("HOME", dir.as_os_str());

        // Custom command import without --allow-custom-commands fails and lists every location.
        let mut cc_out = Vec::new();
        let mut cc_err = Vec::new();
        let cc_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "import",
                custom_cmd_file.to_str().unwrap(),
            ],
            &env,
            &mut std::io::empty(),
            &mut cc_out,
            &mut cc_err,
        );
        assert_eq!(cc_code, ExitCode::from(1));
        assert!(cc_out.is_empty());
        let cc_err_str = String::from_utf8(cc_err).unwrap();
        assert!(cc_err_str.contains("lines[0].widgets[1]"));
        assert!(cc_err_str.contains("custom_commands"));
        assert!(cc_err_str.contains("--allow-custom-commands"));
        assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);

        // Valid import without --overwrite-corrupt fails and leaves corrupt file untouched.
        let mut ov_err = Vec::new();
        let ov_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "import",
                valid_file.to_str().unwrap(),
            ],
            &env,
            &mut std::io::empty(),
            &mut Vec::new(),
            &mut ov_err,
        );
        assert_eq!(ov_code, ExitCode::from(1));
        assert!(
            String::from_utf8(ov_err)
                .unwrap()
                .contains("--overwrite-corrupt")
        );
        assert_eq!(fs::read(&cfg_path).unwrap(), corrupt_bytes);

        // Both flags allow saving custom_commands over corrupt file with .corrupt.*.bak backup.
        let mut ok_out = Vec::new();
        let mut ok_err = Vec::new();
        let ok_code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "import",
                custom_cmd_file.to_str().unwrap(),
                "--allow-custom-commands",
                "--overwrite-corrupt",
            ],
            &env,
            &mut std::io::empty(),
            &mut ok_out,
            &mut ok_err,
        );
        assert_eq!(ok_code, ExitCode::SUCCESS);
        assert!(ok_err.is_empty());
        assert!(
            String::from_utf8(ok_out)
                .unwrap()
                .contains("corrupt backup:")
        );

        let backups: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".corrupt."))
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read(backups[0].path()).unwrap(), corrupt_bytes);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_from_stdin_enforces_size_limit() {
        let dir = unique_temp_dir("stdin_limit");
        let cfg_path = dir.join("settings.json");
        let env = CliEnv::default()
            .with_tty(false, false)
            .with_var("HOME", dir.as_os_str());
        let oversized = vec![b' '; (MAX_IMPORT_STDIN_BYTES as usize) + 1];

        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run_with_env(
            [
                "agy-statusline",
                "--config",
                cfg_path.to_str().unwrap(),
                "import",
                "-",
            ],
            &env,
            &mut Cursor::new(oversized),
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(code, ExitCode::from(1));
        assert!(stdout.is_empty());
        assert!(
            String::from_utf8(stderr)
                .unwrap()
                .contains("exceeds maximum size")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
