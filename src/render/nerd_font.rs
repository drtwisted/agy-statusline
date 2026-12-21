//! Bounded, subprocess-free Nerd Font installation detection for `NerdFontMode::Auto`.

use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

/// Environment variable overriding host Nerd Font auto-detection (`"1"`, `"true"`, `"on"`,
/// `"0"`, `"false"`, `"off"`).
pub const NERD_FONT_ENV_KEY: &str = "AGY_STATUSLINE_NERD_FONT";

const MAX_DEPTH: usize = 3;
const MAX_ENTRIES: usize = 2000;
const FONT_EXTENSIONS: [&str; 4] = [".ttf", ".otf", ".ttc", ".woff2"];
const NERD_FONT_MARKERS: [&str; 9] = [
    "nerd", "nerdfont", " nf ", "nf-", "nfm-", "nfp-", "nf.", "nfm.", "nfp.",
];

static DETECTED_NERD_FONT: OnceLock<bool> = OnceLock::new();

/// Parses an `AGY_STATUSLINE_NERD_FONT` override value into an explicit boolean, or `None` when
/// unrecognized or blank.
#[must_use]
pub fn parse_nerd_font_env(value: &str) -> Option<bool> {
    let trimmed = value.trim();
    if trimmed == "1" || trimmed.eq_ignore_ascii_case("true") || trimmed.eq_ignore_ascii_case("on")
    {
        Some(true)
    } else if trimmed == "0"
        || trimmed.eq_ignore_ascii_case("false")
        || trimmed.eq_ignore_ascii_case("off")
    {
        Some(false)
    } else {
        None
    }
}

/// Returns `true` when `name` has a recognized font file extension and matches Nerd Font naming
/// conventions without triggering false positives on unrelated fonts such as `"Confetti.ttf"`.
#[must_use]
pub fn is_nerd_font_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if !FONT_EXTENSIONS.iter().any(|ext| lower.ends_with(ext)) {
        return false;
    }
    NERD_FONT_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
}

/// Scans `dirs` iteratively for any matching Nerd Font file, bounded to `MAX_DEPTH = 3` directory
/// levels and `MAX_ENTRIES = 2000` visited entries, ignoring missing or unreadable directories.
#[must_use]
pub fn detect_nerd_font_in_dirs(dirs: &[PathBuf]) -> bool {
    let mut queue: VecDeque<(PathBuf, usize)> = dirs.iter().cloned().map(|d| (d, 0)).collect();
    let mut visited = 0usize;

    while let Some((dir, depth)) = queue.pop_front() {
        if depth >= MAX_DEPTH || visited >= MAX_ENTRIES {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        for entry in entries.flatten() {
            if visited >= MAX_ENTRIES {
                return false;
            }
            visited += 1;

            let Ok(ft) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            let is_dir = ft.is_dir() || (ft.is_symlink() && path.is_dir());
            if is_dir {
                if depth + 1 < MAX_DEPTH {
                    queue.push_back((path, depth + 1));
                }
                continue;
            }

            let is_file = ft.is_file() || (ft.is_symlink() && path.is_file());
            if is_file
                && let Some(name) = entry.file_name().to_str()
                && is_nerd_font_filename(name)
            {
                return true;
            }
        }
    }

    false
}

fn non_empty_env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Returns the standard OS font search directories for the current target platform.
#[must_use]
pub fn default_os_font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = non_empty_env_path("HOME") {
            dirs.push(home.join("Library").join("Fonts"));
        }
        dirs.push(PathBuf::from("/Library/Fonts"));
        dirs.push(PathBuf::from("/System/Library/Fonts/Supplemental"));
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(local_app_data) = non_empty_env_path("LOCALAPPDATA") {
            dirs.push(
                local_app_data
                    .join("Microsoft")
                    .join("Windows")
                    .join("Fonts"),
            );
        }
        if let Some(windir) = non_empty_env_path("WINDIR") {
            dirs.push(windir.join("Fonts"));
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(xdg_data) = non_empty_env_path("XDG_DATA_HOME") {
            dirs.push(xdg_data.join("fonts"));
        } else if let Some(home) = non_empty_env_path("HOME") {
            dirs.push(home.join(".local").join("share").join("fonts"));
        }
        if let Some(home) = non_empty_env_path("HOME") {
            dirs.push(home.join(".fonts"));
        }
        dirs.push(PathBuf::from("/usr/local/share/fonts"));
        dirs.push(PathBuf::from("/usr/share/fonts"));
    }

    dirs
}

/// Checks `AGY_STATUSLINE_NERD_FONT` first and otherwise returns the process-cached result of
/// scanning [`default_os_font_dirs`] for installed Nerd Fonts.
#[must_use]
pub fn detect_nerd_font_cached() -> bool {
    if let Some(override_val) = std::env::var(NERD_FONT_ENV_KEY)
        .ok()
        .as_deref()
        .and_then(parse_nerd_font_env)
    {
        return override_val;
    }

    *DETECTED_NERD_FONT.get_or_init(|| detect_nerd_font_in_dirs(&default_os_font_dirs()))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn unique_temp_dir(label: &str) -> PathBuf {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy-statusline-nerd-font-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp font test dir");
        dir
    }

    #[test]
    fn parse_nerd_font_env_handles_truthy_falsy_and_invalid_values() {
        for truthy in ["1", "true", "TRUE", "True", "on", "ON", "  on  ", "\t1\n"] {
            assert_eq!(parse_nerd_font_env(truthy), Some(true), "input={truthy:?}");
        }
        for falsy in [
            "0", "false", "FALSE", "False", "off", "OFF", " off ", "\t0\n",
        ] {
            assert_eq!(parse_nerd_font_env(falsy), Some(false), "input={falsy:?}");
        }
        for invalid in ["", "   ", "auto", "yes", "no", "2", "maybe"] {
            assert_eq!(parse_nerd_font_env(invalid), None, "input={invalid:?}");
        }
    }

    #[test]
    fn is_nerd_font_filename_accepts_nerd_fonts_and_rejects_false_positives() {
        let positives = [
            "JetBrainsMonoNerdFont-Regular.ttf",
            "HackNerdFontMono-Bold.otf",
            "MesloLGS NF Regular.ttf",
            "FiraCodeNF-Retina.woff2",
            "CaskaydiaCoveNFM-Regular.ttc",
            "SymbolsNFP-Regular.TTF",
            "UbuntuMonoNF.ttf",
            "SpaceMonoNFM.OTF",
            "DroidSansNFP.woff2",
            "Iosevka-nerdfont-mono.ttf",
        ];
        for name in positives {
            assert!(is_nerd_font_filename(name), "expected positive for {name}");
        }

        let negatives = [
            "Confetti.ttf",
            "Information.otf",
            "Uniform.ttc",
            "Infinity.woff2",
            "README-nerd.txt",
            "JetBrainsMono-Regular.ttf",
            "nerd-font-notes.md",
            "nf-icons.json",
            "nf-.txt",
        ];
        for name in negatives {
            assert!(!is_nerd_font_filename(name), "expected negative for {name}");
        }
    }

    #[test]
    fn detect_nerd_font_in_dirs_respects_missing_dirs_depth_and_entry_bounds() {
        let root = unique_temp_dir("bounds");
        let missing = root.join("does-not-exist");
        assert!(!detect_nerd_font_in_dirs(std::slice::from_ref(&missing)));

        // Depth 1 (direct child) and Depth 3 (root/a/b/font.ttf) are found; Depth 4 is excluded.
        let deep_4 = root.join("a/b/c");
        fs::create_dir_all(&deep_4).unwrap();
        fs::write(deep_4.join("DeepNerdFont.ttf"), b"stub").unwrap();
        assert!(!detect_nerd_font_in_dirs(&[missing.clone(), root.clone()]));

        let depth_3 = root.join("a/b");
        let font_d3 = depth_3.join("FoundAtDepth3NF.otf");
        fs::write(&font_d3, b"stub").unwrap();
        assert!(detect_nerd_font_in_dirs(&[missing, root.clone()]));
        fs::remove_file(&font_d3).unwrap();

        // Entry cap (2000): fill first dir with >2000 non-matching files so second dir is never reached.
        let crowded = unique_temp_dir("crowded");
        for i in 0..2005 {
            fs::write(crowded.join(format!("RegularFont-{i:04}.ttf")), b"").unwrap();
        }
        let second = unique_temp_dir("second");
        fs::write(second.join("JetBrainsMonoNerdFont-Regular.ttf"), b"").unwrap();

        assert!(!detect_nerd_font_in_dirs(&[
            crowded.clone(),
            second.clone()
        ]));
        assert!(detect_nerd_font_in_dirs(&[second.clone(), crowded.clone()]));

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&crowded);
        let _ = fs::remove_dir_all(&second);
    }

    #[test]
    fn default_os_font_dirs_returns_platform_paths() {
        let dirs = default_os_font_dirs();
        assert!(!dirs.is_empty());
        #[cfg(target_os = "macos")]
        assert!(dirs.contains(&PathBuf::from("/Library/Fonts")));
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        assert!(dirs.contains(&PathBuf::from("/usr/share/fonts")));
    }
}
