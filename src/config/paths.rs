//! Cross-platform configuration and presets path resolution.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

const CONFIG_ENV_VAR: &str = "AGY_STATUSLINE_CONFIG";
const XDG_CONFIG_HOME_ENV_VAR: &str = "XDG_CONFIG_HOME";
const HOME_ENV_VAR: &str = "HOME";
const APPDATA_ENV_VAR: &str = "APPDATA";
const APP_DIR_NAME: &str = "agy-statusline";
const SETTINGS_FILE_NAME: &str = "settings.json";
const PRESETS_DIR_NAME: &str = "presets";

/// Failure encountered while resolving the configuration file path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathResolutionError {
    /// An explicit `--config` path override was empty or whitespace-only.
    EmptyCliOverride,
    /// Neither an override nor `HOME` was set on a Unix/macOS host.
    MissingHomeDir,
    /// Neither an override nor `APPDATA` was set on a Windows host.
    MissingAppDataDir,
}

impl fmt::Display for PathResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCliOverride => {
                f.write_str("explicit --config path override must not be empty")
            }
            Self::MissingHomeDir => {
                f.write_str("could not resolve config directory: HOME is not set")
            }
            Self::MissingAppDataDir => {
                f.write_str("could not resolve config directory: APPDATA is not set")
            }
        }
    }
}

impl std::error::Error for PathResolutionError {}

/// Resolves the active `settings.json` path using process environment variables and host OS.
///
/// Precedence order:
/// 1. Explicit `--config` override
/// 2. `AGY_STATUSLINE_CONFIG`
/// 3. `$XDG_CONFIG_HOME/agy-statusline/settings.json`
/// 4. Platform fallback (`~/.config/agy-statusline/settings.json` on Unix/macOS;
///    `%APPDATA%\agy-statusline\settings.json` on Windows)
///
/// # Errors
///
/// Returns [`PathResolutionError`] if an explicit override is empty or the required platform
/// fallback environment variable (`HOME` or `APPDATA`) is unset/empty.
pub fn resolve_config_path(cli_override: Option<&Path>) -> Result<PathBuf, PathResolutionError> {
    resolve_config_path_with_env(cli_override, |key| std::env::var_os(key), cfg!(windows))
}

/// Resolves the active `settings.json` path using an injectable environment lookup and platform
/// flag for deterministic, thread-safe testing.
///
/// Empty or whitespace-only environment variable values are treated as unset.
///
/// # Errors
///
/// Returns [`PathResolutionError`] if `cli_override` is empty/whitespace-only or if no higher
/// precedence source is set and the platform fallback variable (`HOME` or `APPDATA`) is missing.
pub fn resolve_config_path_with_env(
    cli_override: Option<&Path>,
    env_get: impl Fn(&str) -> Option<OsString>,
    is_windows: bool,
) -> Result<PathBuf, PathResolutionError> {
    if let Some(override_path) = cli_override {
        if is_blank_os_str(override_path.as_os_str()) {
            return Err(PathResolutionError::EmptyCliOverride);
        }
        return Ok(override_path.to_path_buf());
    }

    if let Some(config_path) = non_blank_env(&env_get, CONFIG_ENV_VAR) {
        return Ok(PathBuf::from(config_path));
    }

    if let Some(xdg_home) = non_blank_env(&env_get, XDG_CONFIG_HOME_ENV_VAR) {
        return Ok(PathBuf::from(xdg_home)
            .join(APP_DIR_NAME)
            .join(SETTINGS_FILE_NAME));
    }

    if is_windows {
        let appdata = non_blank_env(&env_get, APPDATA_ENV_VAR)
            .ok_or(PathResolutionError::MissingAppDataDir)?;
        Ok(PathBuf::from(appdata)
            .join(APP_DIR_NAME)
            .join(SETTINGS_FILE_NAME))
    } else {
        let home =
            non_blank_env(&env_get, HOME_ENV_VAR).ok_or(PathResolutionError::MissingHomeDir)?;
        Ok(PathBuf::from(home)
            .join(".config")
            .join(APP_DIR_NAME)
            .join(SETTINGS_FILE_NAME))
    }
}

/// Derives the sibling `presets` directory path from a resolved configuration file path.
#[must_use]
pub fn presets_dir_for_config(config_path: &Path) -> PathBuf {
    match config_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(PRESETS_DIR_NAME),
        _ => PathBuf::from(PRESETS_DIR_NAME),
    }
}

fn non_blank_env(env_get: &impl Fn(&str) -> Option<OsString>, key: &str) -> Option<OsString> {
    env_get(key).filter(|value| !is_blank_os_str(value.as_os_str()))
}

fn is_blank_os_str(value: &std::ffi::OsStr) -> bool {
    match value.to_str() {
        Some(s) => s.trim().is_empty(),
        None => value.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn env_from<'a>(
        pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .into_iter()
            .map(|(k, v)| (k.to_owned(), OsString::from(v)))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn cli_override_beats_all_environment_variables() {
        let env = env_from([
            (CONFIG_ENV_VAR, "/env/override/settings.json"),
            (XDG_CONFIG_HOME_ENV_VAR, "/xdg"),
            (HOME_ENV_VAR, "/home/alice"),
            (APPDATA_ENV_VAR, "C:\\Users\\alice\\AppData\\Roaming"),
        ]);

        let resolved =
            resolve_config_path_with_env(Some(Path::new("/cli/custom.json")), &env, false)
                .expect("cli override should resolve");

        assert_eq!(resolved, PathBuf::from("/cli/custom.json"));
        assert_eq!(
            presets_dir_for_config(&resolved),
            PathBuf::from("/cli/presets")
        );
    }

    #[test]
    fn empty_cli_override_returns_error() {
        let env = env_from([(HOME_ENV_VAR, "/home/alice")]);

        assert_eq!(
            resolve_config_path_with_env(Some(Path::new("")), &env, false),
            Err(PathResolutionError::EmptyCliOverride)
        );
        assert_eq!(
            resolve_config_path_with_env(Some(Path::new("   ")), &env, false),
            Err(PathResolutionError::EmptyCliOverride)
        );
    }

    #[test]
    fn env_override_beats_xdg_and_platform_defaults() {
        let env = env_from([
            (CONFIG_ENV_VAR, "/custom/agy/settings.json"),
            (XDG_CONFIG_HOME_ENV_VAR, "/xdg"),
            (HOME_ENV_VAR, "/home/alice"),
        ]);

        let resolved =
            resolve_config_path_with_env(None, &env, false).expect("env override should resolve");

        assert_eq!(resolved, PathBuf::from("/custom/agy/settings.json"));
    }

    #[test]
    fn blank_env_override_falls_back_to_xdg_config_home() {
        let env = env_from([
            (CONFIG_ENV_VAR, "   "),
            (XDG_CONFIG_HOME_ENV_VAR, "/home/alice/.xdg"),
            (HOME_ENV_VAR, "/home/alice"),
        ]);

        let resolved = resolve_config_path_with_env(None, &env, false).expect("xdg should resolve");

        assert_eq!(
            resolved,
            PathBuf::from("/home/alice/.xdg")
                .join("agy-statusline")
                .join("settings.json")
        );
    }

    #[test]
    fn xdg_config_home_applies_on_both_unix_and_windows() {
        let env = env_from([
            (XDG_CONFIG_HOME_ENV_VAR, "/portable/xdg"),
            (HOME_ENV_VAR, "/home/alice"),
            (APPDATA_ENV_VAR, "C:\\Users\\alice\\AppData\\Roaming"),
        ]);

        let unix_resolved =
            resolve_config_path_with_env(None, &env, false).expect("unix xdg should resolve");
        let windows_resolved =
            resolve_config_path_with_env(None, &env, true).expect("windows xdg should resolve");

        let expected = PathBuf::from("/portable/xdg")
            .join("agy-statusline")
            .join("settings.json");
        assert_eq!(unix_resolved, expected);
        assert_eq!(windows_resolved, expected);
    }

    #[test]
    fn platform_fallback_uses_home_on_unix_and_appdata_on_windows() {
        let unix_env = env_from([(XDG_CONFIG_HOME_ENV_VAR, ""), (HOME_ENV_VAR, "/home/alice")]);
        let unix_resolved =
            resolve_config_path_with_env(None, &unix_env, false).expect("unix home should resolve");
        assert_eq!(
            unix_resolved,
            PathBuf::from("/home/alice/.config/agy-statusline/settings.json")
        );

        let win_env = env_from([(APPDATA_ENV_VAR, "C:\\Users\\alice\\AppData\\Roaming")]);
        let win_resolved =
            resolve_config_path_with_env(None, &win_env, true).expect("windows appdata resolves");
        assert_eq!(
            win_resolved,
            PathBuf::from("C:\\Users\\alice\\AppData\\Roaming")
                .join("agy-statusline")
                .join("settings.json")
        );
    }

    #[test]
    fn missing_platform_fallback_env_returns_typed_error() {
        let empty_env = env_from([]);

        assert_eq!(
            resolve_config_path_with_env(None, &empty_env, false),
            Err(PathResolutionError::MissingHomeDir)
        );
        assert_eq!(
            resolve_config_path_with_env(None, &empty_env, true),
            Err(PathResolutionError::MissingAppDataDir)
        );

        let blank_env = env_from([(HOME_ENV_VAR, "\t"), (APPDATA_ENV_VAR, " ")]);
        assert_eq!(
            resolve_config_path_with_env(None, &blank_env, false),
            Err(PathResolutionError::MissingHomeDir)
        );
        assert_eq!(
            resolve_config_path_with_env(None, &blank_env, true),
            Err(PathResolutionError::MissingAppDataDir)
        );
    }

    #[test]
    fn presets_dir_handles_nested_and_bare_paths() {
        assert_eq!(
            presets_dir_for_config(Path::new(
                "/Users/alice/.config/agy-statusline/settings.json"
            )),
            PathBuf::from("/Users/alice/.config/agy-statusline/presets")
        );
        assert_eq!(
            presets_dir_for_config(Path::new("settings.json")),
            PathBuf::from("presets")
        );
        assert_eq!(
            presets_dir_for_config(Path::new("/settings.json")),
            PathBuf::from("/presets")
        );
    }
}
