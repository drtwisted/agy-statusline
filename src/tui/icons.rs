//! Centralized 1-cell BMP Private Use Area Nerd Font icon table with deterministic ASCII fallbacks.

use crate::tui::app::WorkbenchTab;

/// Resolved TUI chrome glyph set for either Nerd Font or plain ASCII rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TuiIcons {
    /// Whether Nerd Font glyphs are active (`false` = strict ASCII fallback).
    pub enabled: bool,
    /// Tab icon for [`WorkbenchTab::StatusLine`].
    pub tab_status_line: &'static str,
    /// Tab icon for [`WorkbenchTab::WindowTitle`].
    pub tab_window_title: &'static str,
    /// Tab icon for [`WorkbenchTab::Themes`].
    pub tab_themes: &'static str,
    /// Tab icon for [`WorkbenchTab::Host`].
    pub tab_host: &'static str,
    /// Button icon for `[Settings]`.
    pub tab_settings: &'static str,
    /// Search bar icon (`/` fallback).
    pub search: &'static str,
    /// Checked checkbox glyph (`[x]` fallback).
    pub checked: &'static str,
    /// Unchecked checkbox glyph (`[ ]` fallback).
    pub unchecked: &'static str,
    /// Healthy / OK status badge (`OK` fallback).
    pub status_ok: &'static str,
    /// Warning status badge (`WARN` fallback).
    pub status_warn: &'static str,
    /// Error status badge (`ERR` fallback).
    pub status_error: &'static str,
    /// Color palette swatch dot (`*` fallback).
    pub swatch_dot: &'static str,
    /// Active row selection pointer (`>` fallback).
    pub pointer: &'static str,
}

impl TuiIcons {
    /// Returns the icon table for `enabled == true` (1-cell BMP PUA glyphs) or `enabled == false`
    /// (plain ASCII fallbacks).
    #[must_use]
    pub const fn for_nerd_font(enabled: bool) -> Self {
        if enabled {
            Self {
                enabled: true,
                tab_status_line: "\u{f0ae}",
                tab_window_title: "\u{f2d0}",
                tab_themes: "\u{f1fc}",
                tab_host: "\u{f120}",
                tab_settings: "\u{f013}",
                search: "\u{f002}",
                checked: "\u{f046}",
                unchecked: "\u{f096}",
                status_ok: "\u{f00c}",
                status_warn: "\u{f071}",
                status_error: "\u{f00d}",
                swatch_dot: "\u{25cf}",
                pointer: "\u{f0da}",
            }
        } else {
            Self {
                enabled: false,
                tab_status_line: "",
                tab_window_title: "",
                tab_themes: "",
                tab_host: "",
                tab_settings: "",
                search: "/",
                checked: "[x]",
                unchecked: "[ ]",
                status_ok: "OK",
                status_warn: "WARN",
                status_error: "ERR",
                swatch_dot: "*",
                pointer: ">",
            }
        }
    }

    /// Returns the bare tab icon glyph for `tab` (`""` when Nerd Font is disabled).
    #[must_use]
    pub const fn tab_icon(self, tab: WorkbenchTab) -> &'static str {
        match tab {
            WorkbenchTab::StatusLine => self.tab_status_line,
            WorkbenchTab::WindowTitle => self.tab_window_title,
            WorkbenchTab::Themes => self.tab_themes,
            WorkbenchTab::Host => self.tab_host,
        }
    }

    /// Returns `"<glyph> "` for `tab` when Nerd Font is active, or `""` when disabled.
    #[must_use]
    pub const fn tab_prefix(self, tab: WorkbenchTab) -> &'static str {
        if !self.enabled {
            return "";
        }
        match tab {
            WorkbenchTab::StatusLine => "\u{f0ae} ",
            WorkbenchTab::WindowTitle => "\u{f2d0} ",
            WorkbenchTab::Themes => "\u{f1fc} ",
            WorkbenchTab::Host => "\u{f120} ",
        }
    }

    /// Returns `"<glyph> "` for `[Settings]` when Nerd Font is active, or `""` when disabled.
    #[must_use]
    pub const fn settings_prefix(self) -> &'static str {
        if self.enabled { "\u{f013} " } else { "" }
    }

    /// Returns the checked or unchecked glyph for `checked`.
    #[must_use]
    pub const fn checkbox(self, checked: bool) -> &'static str {
        if checked {
            self.checked
        } else {
            self.unchecked
        }
    }

    /// Returns the 2-column row selection prefix (`"<pointer> "` when `selected`, `"  "` otherwise).
    #[must_use]
    pub const fn row_prefix(self, selected: bool) -> &'static str {
        if !selected {
            "  "
        } else if self.enabled {
            "\u{f0da} "
        } else {
            "> "
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::display_width_plain;

    #[test]
    fn nerd_font_glyphs_are_strictly_one_cell_bmp_pua_or_swatch_dot() {
        let icons = TuiIcons::for_nerd_font(true);
        assert!(icons.enabled);

        let pua_glyphs = [
            ("tab_status_line", icons.tab_status_line),
            ("tab_window_title", icons.tab_window_title),
            ("tab_themes", icons.tab_themes),
            ("tab_host", icons.tab_host),
            ("tab_settings", icons.tab_settings),
            ("search", icons.search),
            ("checked", icons.checked),
            ("unchecked", icons.unchecked),
            ("status_ok", icons.status_ok),
            ("status_warn", icons.status_warn),
            ("status_error", icons.status_error),
            ("pointer", icons.pointer),
        ];

        for (name, glyph) in pua_glyphs {
            assert_eq!(
                display_width_plain(glyph),
                1,
                "glyph {name} ({glyph:?}) must measure 1 terminal cell"
            );
            let mut chars = glyph.chars();
            let ch = chars.next().expect("non-empty glyph");
            assert!(chars.next().is_none(), "glyph {name} must be 1 scalar");
            assert!(
                matches!(ch, '\u{e000}'..='\u{f8ff}'),
                "glyph {name} (U+{:04X}) must be inside BMP PUA U+E000..=U+F8FF",
                ch as u32
            );
        }

        assert_eq!(display_width_plain(icons.swatch_dot), 1);
        assert_eq!(icons.swatch_dot, "\u{25cf}");

        for &tab in WorkbenchTab::ALL {
            let prefix = icons.tab_prefix(tab);
            assert_eq!(display_width_plain(prefix), 2);
            assert!(prefix.ends_with(' '));
            assert!(prefix.starts_with(icons.tab_icon(tab)));
        }
        assert_eq!(display_width_plain(icons.settings_prefix()), 2);
        assert!(icons.settings_prefix().starts_with(icons.tab_settings));
        assert!(icons.settings_prefix().ends_with(' '));
        assert_eq!(display_width_plain(icons.row_prefix(true)), 2);
        assert_eq!(display_width_plain(icons.row_prefix(false)), 2);
        assert_eq!(icons.checkbox(true), "\u{f046}");
        assert_eq!(icons.checkbox(false), "\u{f096}");
    }

    #[test]
    fn ascii_fallback_parity_when_nerd_font_disabled() {
        let icons = TuiIcons::for_nerd_font(false);
        assert!(!icons.enabled);
        assert_eq!(icons.tab_status_line, "");
        assert_eq!(icons.tab_window_title, "");
        assert_eq!(icons.tab_themes, "");
        assert_eq!(icons.tab_host, "");
        assert_eq!(icons.tab_settings, "");
        assert_eq!(icons.search, "/");
        assert_eq!(icons.checked, "[x]");
        assert_eq!(icons.unchecked, "[ ]");
        assert_eq!(icons.status_ok, "OK");
        assert_eq!(icons.status_warn, "WARN");
        assert_eq!(icons.status_error, "ERR");
        assert_eq!(icons.swatch_dot, "*");
        assert_eq!(icons.pointer, ">");

        for &tab in WorkbenchTab::ALL {
            assert_eq!(icons.tab_prefix(tab), "");
            assert_eq!(icons.tab_icon(tab), "");
        }
        assert_eq!(icons.settings_prefix(), "");
        assert_eq!(icons.checkbox(true), "[x]");
        assert_eq!(icons.checkbox(false), "[ ]");
        assert_eq!(icons.row_prefix(true), "> ");
        assert_eq!(icons.row_prefix(false), "  ");
    }
}
