//! Cross-platform Antigravity CLI `settings.json` and sidecar path resolution.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{Path, PathBuf};

const HOST_SETTINGS_ENV_VAR: &str = "AGY_SETTINGS_PATH";
const HOME_ENV_VAR: &str = "HOME";
const USERPROFILE_ENV_VAR: &str = "USERPROFILE";
const GEMINI_DIR_NAME: &str = ".gemini";
const ANTIGRAVITY_CLI_DIR_NAME: &str = "antigravity-cli";
const SETTINGS_FILE_NAME: &str = "settings.json";
const DISPLACED_HOOKS_SIDECAR_FILE_NAME: &str = "host-displaced-hooks.json";

/// Failure encountered while resolving Antigravity CLI's `settings.json` path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostPathError {
    /// An explicit caller override path was empty or whitespace-only.
    EmptyExplicitOverride,
    /// Neither an override nor `HOME` was set on a Unix/macOS host.
    MissingHomeDir,
    /// Neither an override nor `USERPROFILE` was set on a Windows host.
    MissingUserProfileDir,
}

impl fmt::Display for HostPathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyExplicitOverride => {
                f.write_str("explicit Antigravity settings path override must not be empty")
            }
            Self::MissingHomeDir => {
                f.write_str("could not resolve Antigravity settings path: HOME is not set")
            }
            Self::MissingUserProfileDir => {
                f.write_str("could not resolve Antigravity settings path: USERPROFILE is not set")
            }
        }
    }
}

impl std::error::Error for HostPathError {}

/// Resolves Antigravity CLI's `settings.json` path using process environment variables and host OS.
///
/// Precedence order:
/// 1. Explicit caller override (`explicit_override`)
/// 2. `AGY_SETTINGS_PATH`
/// 3. Platform default (`$HOME/.gemini/antigravity-cli/settings.json` on Unix/macOS;
///    `%USERPROFILE%\.gemini\antigravity-cli\settings.json` on Windows)
///
/// # Errors
///
/// Returns [`HostPathError`] if `explicit_override` is empty/whitespace-only or if no higher
/// precedence source is set and the required platform environment variable (`HOME` or
/// `USERPROFILE`) is unset or blank.
pub fn resolve_host_settings_path(
    explicit_override: Option<&Path>,
) -> Result<PathBuf, HostPathError> {
    resolve_host_settings_path_with_env(
        explicit_override,
        |key| std::env::var_os(key),
        cfg!(windows),
    )
}

/// Resolves Antigravity CLI's `settings.json` path using an injectable environment lookup and
/// platform flag for deterministic, thread-safe testing.
///
/// Empty or whitespace-only environment variable values are treated as unset.
///
/// # Errors
///
/// Returns [`HostPathError`] if `explicit_override` is empty/whitespace-only or if no higher
/// precedence source is set and the required platform variable (`HOME` or `USERPROFILE`) is
/// missing or blank.
pub fn resolve_host_settings_path_with_env(
    explicit_override: Option<&Path>,
    env_get: impl Fn(&str) -> Option<OsString>,
    is_windows: bool,
) -> Result<PathBuf, HostPathError> {
    if let Some(override_path) = explicit_override {
        if is_blank_os_str(override_path.as_os_str()) {
            return Err(HostPathError::EmptyExplicitOverride);
        }
        return Ok(override_path.to_path_buf());
    }

    if let Some(env_path) = non_blank_env(&env_get, HOST_SETTINGS_ENV_VAR) {
        return Ok(PathBuf::from(env_path));
    }

    let base_dir = if is_windows {
        non_blank_env(&env_get, USERPROFILE_ENV_VAR).ok_or(HostPathError::MissingUserProfileDir)?
    } else {
        non_blank_env(&env_get, HOME_ENV_VAR).ok_or(HostPathError::MissingHomeDir)?
    };

    Ok(PathBuf::from(base_dir)
        .join(GEMINI_DIR_NAME)
        .join(ANTIGRAVITY_CLI_DIR_NAME)
        .join(SETTINGS_FILE_NAME))
}

/// Derives the displaced-hook sidecar path (`<config_dir>/host-displaced-hooks.json`) inside
/// `agy-statusline`'s configuration directory.
#[must_use]
pub fn displaced_hooks_sidecar_path(config_dir: &Path) -> PathBuf {
    config_dir.join(DISPLACED_HOOKS_SIDECAR_FILE_NAME)
}

fn non_blank_env(env_get: &impl Fn(&str) -> Option<OsString>, key: &str) -> Option<OsString> {
    env_get(key).filter(|value| !is_blank_os_str(value.as_os_str()))
}

fn is_blank_os_str(value: &OsStr) -> bool {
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
    fn explicit_override_supersedes_env_and_platform_defaults() {
        let env = env_from([
            (HOST_SETTINGS_ENV_VAR, "/env/override/settings.json"),
            (HOME_ENV_VAR, "/home/alice"),
            (USERPROFILE_ENV_VAR, "C:\\Users\\alice"),
        ]);

        let unix = resolve_host_settings_path_with_env(
            Some(Path::new("/explicit/agy/settings.json")),
            &env,
            false,
        )
        .expect("explicit override should resolve on unix");
        assert_eq!(unix, PathBuf::from("/explicit/agy/settings.json"));

        let windows = resolve_host_settings_path_with_env(
            Some(Path::new("D:\\custom\\settings.json")),
            &env,
            true,
        )
        .expect("explicit override should resolve on windows");
        assert_eq!(windows, PathBuf::from("D:\\custom\\settings.json"));
    }

    #[test]
    fn blank_explicit_override_returns_typed_error() {
        let env = env_from([
            (HOST_SETTINGS_ENV_VAR, "/env/override/settings.json"),
            (HOME_ENV_VAR, "/home/alice"),
        ]);

        assert_eq!(
            resolve_host_settings_path_with_env(Some(Path::new("")), &env, false),
            Err(HostPathError::EmptyExplicitOverride)
        );
        assert_eq!(
            resolve_host_settings_path_with_env(Some(Path::new("   \t\n ")), &env, false),
            Err(HostPathError::EmptyExplicitOverride)
        );
    }

    #[test]
    fn env_override_beats_platform_defaults_and_blank_env_falls_back() {
        let env = env_from([
            (HOST_SETTINGS_ENV_VAR, "/portable/agy/settings.json"),
            (HOME_ENV_VAR, "/home/alice"),
            (USERPROFILE_ENV_VAR, "C:\\Users\\alice"),
        ]);

        assert_eq!(
            resolve_host_settings_path_with_env(None, &env, false),
            Ok(PathBuf::from("/portable/agy/settings.json"))
        );
        assert_eq!(
            resolve_host_settings_path_with_env(None, &env, true),
            Ok(PathBuf::from("/portable/agy/settings.json"))
        );

        let blank_env = env_from([
            (HOST_SETTINGS_ENV_VAR, "   "),
            (HOME_ENV_VAR, "/home/alice"),
            (USERPROFILE_ENV_VAR, "C:\\Users\\alice"),
        ]);
        assert_eq!(
            resolve_host_settings_path_with_env(None, &blank_env, false),
            Ok(PathBuf::from(
                "/home/alice/.gemini/antigravity-cli/settings.json"
            ))
        );
        assert_eq!(
            resolve_host_settings_path_with_env(None, &blank_env, true),
            Ok(PathBuf::from("C:\\Users\\alice")
                .join(".gemini")
                .join("antigravity-cli")
                .join("settings.json"))
        );
    }

    #[test]
    fn missing_or_blank_platform_home_returns_typed_error() {
        let empty_env = env_from([]);
        assert_eq!(
            resolve_host_settings_path_with_env(None, &empty_env, false),
            Err(HostPathError::MissingHomeDir)
        );
        assert_eq!(
            resolve_host_settings_path_with_env(None, &empty_env, true),
            Err(HostPathError::MissingUserProfileDir)
        );

        let blank_env = env_from([(HOME_ENV_VAR, "  "), (USERPROFILE_ENV_VAR, "\t")]);
        assert_eq!(
            resolve_host_settings_path_with_env(None, &blank_env, false),
            Err(HostPathError::MissingHomeDir)
        );
        assert_eq!(
            resolve_host_settings_path_with_env(None, &blank_env, true),
            Err(HostPathError::MissingUserProfileDir)
        );
    }

    #[test]
    fn displaced_hooks_sidecar_path_joins_config_dir() {
        assert_eq!(
            displaced_hooks_sidecar_path(Path::new("/Users/alice/.config/agy-statusline")),
            PathBuf::from("/Users/alice/.config/agy-statusline/host-displaced-hooks.json")
        );
    }
}
