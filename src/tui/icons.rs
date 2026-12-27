//! Centralized 1-cell BMP Private Use Area Nerd Font icon table with deterministic UTF-8
//! rounded fallbacks.
//!
//! Supplies all workbench TUI chrome glyphs consumed by [`crate::tui::style`] under the Option A
//! rounded design system (authoritative spec:
//! `openspec/specs/tui-rounded-design-system/spec.md`; full visual guide:
//! `docs/tui-ux-guidelines.md`).
//!
//! # Glyph & Fallback Contract
//!
//! - **Nerd Font ON (`enabled == true`):** Every icon/cap glyph is strictly a single 1-cell BMP
//!   Private Use Area scalar (`U+E000..=U+F8FF`), except the universal 1-cell geometric symbols
//!   `swatch_dot` (`●`, `U+25CF`) and `tri_inherit` (`◐`, `U+25D0`).
//! - **Nerd Font OFF (`enabled == false`):** Deterministic standard UTF-8 rounded baseline
//!   fallbacks with **zero** BMP PUA (`U+E000..=U+F8FF`) codepoints across all fields and helpers.
//!   Tab and settings prefixes collapse cleanly to `""` while pills and row prefixes preserve
//!   exact column alignment with [`crate::tui::style`].
//!
//! # Public [`TuiIcons`] Entrypoints
//!
//! - [`TuiIcons::for_nerd_font`] — selects the Nerd Font BMP PUA or UTF-8 rounded fallback table
//! - [`TuiIcons::tab_icon`] — bare glyph for a [`WorkbenchTab`] (`""` when disabled)
//! - [`TuiIcons::tab_prefix`] — 2-column `"<glyph> "` tab prefix (`""` when disabled)
//! - [`TuiIcons::settings_prefix`] — 2-column `"<glyph> "` Settings prefix (`""` when disabled)
//! - [`TuiIcons::checkbox`] — multi-select check-circle glyph (`◉`/`○` or `U+F058`/`U+F10C`)
//! - [`TuiIcons::toggle_switch`] — binary toggle switch glyph (`(─●)`/`(○─)` or `U+F205`/`U+F204`)
//! - [`TuiIcons::row_prefix`] — 2-column active row pointer (`"<pointer> "` vs `"  "`)

use crate::tui::app::WorkbenchTab;

/// Resolved TUI chrome glyph set for either Nerd Font or standard UTF-8 rounded rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TuiIcons {
    /// Whether Nerd Font PUA glyphs are active (`false` = standard UTF-8 rounded baseline).
    pub enabled: bool,
    /// Tab icon for [`WorkbenchTab::StatusLine`].
    pub tab_status_line: &'static str,
    /// Tab icon for [`WorkbenchTab::WindowTitle`].
    pub tab_window_title: &'static str,
    /// Tab icon for [`WorkbenchTab::Themes`].
    pub tab_themes: &'static str,
    /// Tab icon for [`WorkbenchTab::Host`].
    pub tab_host: &'static str,
    /// Button icon for Settings.
    pub tab_settings: &'static str,
    /// Search bar icon (`⌕` fallback).
    pub search: &'static str,
    /// Checked check-circle glyph (`◉` fallback, `\u{f058}` Nerd Font).
    pub checked: &'static str,
    /// Unchecked check-circle glyph (`○` fallback, `\u{f10c}` Nerd Font).
    pub unchecked: &'static str,
    /// Binary toggle switch ON glyph (`(─●)` fallback, `\u{f205}` Nerd Font).
    pub toggle_on: &'static str,
    /// Binary toggle switch OFF glyph (`(○─)` fallback, `\u{f204}` Nerd Font).
    pub toggle_off: &'static str,
    /// Tri-state inherit half-circle glyph (`◐`).
    pub tri_inherit: &'static str,
    /// Left rounded pill cap (`\u{e0b6}` when Nerd Font active, `""` otherwise).
    pub pill_left: &'static str,
    /// Right rounded pill cap (`\u{e0b4}` when Nerd Font active, `""` otherwise).
    pub pill_right: &'static str,
    /// Healthy / OK status badge (`● OK` fallback).
    pub status_ok: &'static str,
    /// Warning status badge (`▲ WARN` fallback).
    pub status_warn: &'static str,
    /// Error status badge (`× ERR` fallback).
    pub status_error: &'static str,
    /// Color palette swatch dot (`●`).
    pub swatch_dot: &'static str,
    /// Active row selection pointer (`▸` fallback).
    pub pointer: &'static str,
}

impl TuiIcons {
    /// Returns the icon table for `enabled == true` (1-cell BMP PUA glyphs) or `enabled == false`
    /// (standard UTF-8 rounded baseline without PUA codepoints).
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
                checked: "\u{f058}",
                unchecked: "\u{f10c}",
                toggle_on: "\u{f205}",
                toggle_off: "\u{f204}",
                tri_inherit: "\u{25d0}",
                pill_left: "\u{e0b6}",
                pill_right: "\u{e0b4}",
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
                search: "\u{2315}",
                checked: "\u{25c9}",
                unchecked: "\u{25cb}",
                toggle_on: "(\u{2500}\u{25cf})",
                toggle_off: "(\u{25cb}\u{2500})",
                tri_inherit: "\u{25d0}",
                pill_left: "",
                pill_right: "",
                status_ok: "\u{25cf} OK",
                status_warn: "\u{25b2} WARN",
                status_error: "\u{00d7} ERR",
                swatch_dot: "\u{25cf}",
                pointer: "\u{25b8}",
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

    /// Returns `"<glyph> "` for Settings when Nerd Font is active, or `""` when disabled.
    #[must_use]
    pub const fn settings_prefix(self) -> &'static str {
        if self.enabled { "\u{f013} " } else { "" }
    }

    /// Returns the checked or unchecked check-circle glyph for `checked`.
    #[must_use]
    pub const fn checkbox(self, checked: bool) -> &'static str {
        if checked {
            self.checked
        } else {
            self.unchecked
        }
    }

    /// Returns the binary toggle switch glyph for `on`.
    #[must_use]
    pub const fn toggle_switch(self, on: bool) -> &'static str {
        if on { self.toggle_on } else { self.toggle_off }
    }

    /// Returns the 2-column row selection prefix (`"<pointer> "` when `selected`, `"  "` otherwise).
    #[must_use]
    pub const fn row_prefix(self, selected: bool) -> &'static str {
        if !selected {
            "  "
        } else if self.enabled {
            "\u{f0da} "
        } else {
            "\u{25b8} "
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::display_width_plain;

    #[test]
    fn nerd_font_glyphs_are_strictly_one_cell_bmp_pua_or_geometric_symbols() {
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
            ("toggle_on", icons.toggle_on),
            ("toggle_off", icons.toggle_off),
            ("pill_left", icons.pill_left),
            ("pill_right", icons.pill_right),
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
        assert_eq!(display_width_plain(icons.tri_inherit), 1);
        assert_eq!(icons.tri_inherit, "\u{25d0}");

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
        assert_eq!(icons.checkbox(true), "\u{f058}");
        assert_eq!(icons.checkbox(false), "\u{f10c}");
        assert_eq!(icons.toggle_switch(true), "\u{f205}");
        assert_eq!(icons.toggle_switch(false), "\u{f204}");
    }

    #[test]
    fn utf8_rounded_baseline_when_nerd_font_disabled() {
        let icons = TuiIcons::for_nerd_font(false);
        assert!(!icons.enabled);
        assert_eq!(icons.tab_status_line, "");
        assert_eq!(icons.tab_window_title, "");
        assert_eq!(icons.tab_themes, "");
        assert_eq!(icons.tab_host, "");
        assert_eq!(icons.tab_settings, "");
        assert_eq!(icons.search, "⌕");
        assert_eq!(icons.checked, "◉");
        assert_eq!(icons.unchecked, "○");
        assert_eq!(icons.toggle_on, "(─●)");
        assert_eq!(icons.toggle_off, "(○─)");
        assert_eq!(icons.tri_inherit, "◐");
        assert_eq!(icons.pill_left, "");
        assert_eq!(icons.pill_right, "");
        assert_eq!(icons.status_ok, "● OK");
        assert_eq!(icons.status_warn, "▲ WARN");
        assert_eq!(icons.status_error, "× ERR");
        assert_eq!(icons.swatch_dot, "●");
        assert_eq!(icons.pointer, "▸");

        // Verify cell widths and absence of Nerd Font BMP PUA codepoints.
        let single_cell_glyphs = [
            ("search", icons.search),
            ("checked", icons.checked),
            ("unchecked", icons.unchecked),
            ("tri_inherit", icons.tri_inherit),
            ("swatch_dot", icons.swatch_dot),
            ("pointer", icons.pointer),
        ];
        for (name, glyph) in single_cell_glyphs {
            assert_eq!(
                display_width_plain(glyph),
                1,
                "UTF-8 glyph {name} ({glyph:?}) must measure 1 terminal cell"
            );
        }
        assert_eq!(display_width_plain(icons.toggle_on), 4);
        assert_eq!(display_width_plain(icons.toggle_off), 4);
        assert_eq!(display_width_plain(icons.status_ok), 4);
        assert_eq!(display_width_plain(icons.status_warn), 6);
        assert_eq!(display_width_plain(icons.status_error), 5);

        let all_fields = [
            icons.tab_status_line,
            icons.tab_window_title,
            icons.tab_themes,
            icons.tab_host,
            icons.tab_settings,
            icons.search,
            icons.checked,
            icons.unchecked,
            icons.toggle_on,
            icons.toggle_off,
            icons.tri_inherit,
            icons.pill_left,
            icons.pill_right,
            icons.status_ok,
            icons.status_warn,
            icons.status_error,
            icons.swatch_dot,
            icons.pointer,
        ];
        for field in all_fields {
            assert!(
                !field
                    .chars()
                    .any(|ch| matches!(ch, '\u{e000}'..='\u{f8ff}')),
                "UTF-8 baseline glyph {field:?} must not contain BMP PUA codepoints"
            );
        }

        for &tab in WorkbenchTab::ALL {
            assert_eq!(icons.tab_prefix(tab), "");
            assert_eq!(icons.tab_icon(tab), "");
        }
        assert_eq!(icons.settings_prefix(), "");
        assert_eq!(icons.checkbox(true), "◉");
        assert_eq!(icons.checkbox(false), "○");
        assert_eq!(icons.toggle_switch(true), "(─●)");
        assert_eq!(icons.toggle_switch(false), "(○─)");
        assert_eq!(icons.row_prefix(true), "▸ ");
        assert_eq!(icons.row_prefix(false), "  ");
        assert_eq!(display_width_plain(icons.row_prefix(true)), 2);
        assert_eq!(display_width_plain(icons.row_prefix(false)), 2);
    }
}
