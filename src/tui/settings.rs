//! Dedicated modal Settings window for `_local.workbench` preferences and `E9` global styling.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::config::{ColorLevel, ColorSpec, Config, NerdFontMode, NumberFormatMode};
use crate::render::{ResolvedColorLevel, display_width_plain};
use crate::tui::app::{GlobalColorSlot, SettingsState, TextCapture, WorkbenchApp, WorkbenchTab};
use crate::tui::icons::TuiIcons;
use crate::tui::inspector::{
    ColorPickerMode, format_color_display, format_color_for_hex_input, parse_hex_color,
    step_color_value,
};
use crate::tui::interaction::rect_contains;
use crate::tui::render_bridge::color_spec_to_ratatui;
use crate::tui::style::{
    action_pill_span, rounded_block, section_divider_line, semantic_switch_spans, stepper_text,
};

const DEFAULT_SEPARATOR_PRESETS: &[Option<&str>] =
    &[None, Some(" | "), Some(" · "), Some(" / "), Some(" ")];

const COLOR_LEVELS: &[ColorLevel] = &[
    ColorLevel::Auto,
    ColorLevel::None,
    ColorLevel::Basic16,
    ColorLevel::Ansi256,
    ColorLevel::Truecolor,
];

const NUMBER_FORMAT_MODES: &[NumberFormatMode] = &[
    NumberFormatMode::Compact,
    NumberFormatMode::Precise,
    NumberFormatMode::Whole,
];

const NERD_FONT_MODES: &[NerdFontMode] = &[NerdFontMode::Auto, NerdFontMode::On, NerdFontMode::Off];

/// Single row inside the flat scrollable Settings window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsRow {
    /// Non-interactive section divider/heading.
    SectionHeader(String),
    /// Non-interactive informational note or caveat line.
    InfoNote(String),
    /// `_local.workbench.welcome_dismissed` checkbox.
    PrefWelcomeDismissed,
    /// `_local.workbench.drag_and_drop` opt-in checkbox.
    PrefDragAndDrop,
    /// `_local.workbench.hover_feedback` checkbox.
    PrefHoverFeedback,
    /// `config.globals.nerd_font` selector (`Auto | On | Off`).
    GlobalNerdFont,
    /// `config.globals.use_theme_bg` selector (`Transparent | Solid`).
    GlobalUseThemeBg,
    /// `config.globals.default_padding.left` stepper (`0..=16`).
    GlobalPaddingLeft,
    /// `config.globals.default_padding.right` stepper (`0..=16`).
    GlobalPaddingRight,
    /// `config.globals.default_separator` preset cycler and inline text capture trigger.
    GlobalDefaultSeparator,
    /// Clears `config.globals.default_separator` back to `None`.
    GlobalDefaultSeparatorClear,
    /// `config.globals.color_level` selector.
    GlobalColorLevel,
    /// `config.globals.number_format.mode` selector.
    GlobalNumberFormatMode,
    /// `config.globals.number_format.decimals` stepper (`auto` / `0..=4`).
    GlobalNumberFormatDecimals,
    /// `config.globals.global_bold` checkbox.
    GlobalBold,
    /// `config.globals.minimalist` checkbox.
    GlobalMinimalist,
    /// `config.globals.inherit_colors` checkbox.
    GlobalInheritColors,
    /// Color picker mode selector (`Basic 16` / `ANSI 256` / `#RRGGBB`) for global colors.
    GlobalColorMode,
    /// Global `fg` or `bg` color value stepper / `#RRGGBB` input trigger.
    GlobalColorValue {
        /// Target global color slot.
        slot: GlobalColorSlot,
    },
    /// Clears global `fg` or `bg` color override back to `None`.
    GlobalColorClear {
        /// Target global color slot.
        slot: GlobalColorSlot,
    },
    /// Read-only v2 global extension placeholder (`E4` Gradient, `E8` Powerline).
    V2GlobalSlot {
        /// Human-readable slot label.
        label: &'static str,
        /// Read-only status description.
        value: &'static str,
    },
    /// Bottom `( × Close )` action row.
    ActionClose,
}

impl SettingsRow {
    /// Returns `true` when this row can receive keyboard focus or mouse activation.
    #[must_use]
    pub const fn is_interactive(&self) -> bool {
        !matches!(self, Self::SectionHeader(_) | Self::InfoNote(_))
    }

    /// Returns `true` when this row represents a numeric stepper supporting `+`/`-` and split clicks.
    #[must_use]
    pub const fn is_numeric_stepper(&self) -> bool {
        matches!(
            self,
            Self::GlobalPaddingLeft | Self::GlobalPaddingRight | Self::GlobalNumberFormatDecimals
        )
    }
}

/// Builds the ordered flat list of [`SettingsRow`] entries displayed in the Settings window.
#[must_use]
pub fn build_settings_rows() -> Vec<SettingsRow> {
    vec![
        SettingsRow::SectionHeader("Workbench Preferences (_local.workbench)".to_owned()),
        SettingsRow::PrefWelcomeDismissed,
        SettingsRow::PrefDragAndDrop,
        SettingsRow::InfoNote("Note: May be flaky in some terminals, tmux, or SSH.".to_owned()),
        SettingsRow::PrefHoverFeedback,
        SettingsRow::SectionHeader("Global Status Line Styling (E9)".to_owned()),
        SettingsRow::GlobalNerdFont,
        SettingsRow::GlobalUseThemeBg,
        SettingsRow::GlobalPaddingLeft,
        SettingsRow::GlobalPaddingRight,
        SettingsRow::GlobalDefaultSeparator,
        SettingsRow::GlobalDefaultSeparatorClear,
        SettingsRow::GlobalColorLevel,
        SettingsRow::GlobalNumberFormatMode,
        SettingsRow::GlobalNumberFormatDecimals,
        SettingsRow::GlobalBold,
        SettingsRow::GlobalMinimalist,
        SettingsRow::GlobalInheritColors,
        SettingsRow::GlobalColorMode,
        SettingsRow::GlobalColorValue {
            slot: GlobalColorSlot::Fg,
        },
        SettingsRow::GlobalColorClear {
            slot: GlobalColorSlot::Fg,
        },
        SettingsRow::GlobalColorValue {
            slot: GlobalColorSlot::Bg,
        },
        SettingsRow::GlobalColorClear {
            slot: GlobalColorSlot::Bg,
        },
        SettingsRow::SectionHeader("v2 Global Extension Slots (Read-only)".to_owned()),
        SettingsRow::V2GlobalSlot {
            label: "Gradient (E4)",
            value: "Coming in v2 (read-only)",
        },
        SettingsRow::V2GlobalSlot {
            label: "Powerline (E8)",
            value: "Coming in v2 (read-only)",
        },
        SettingsRow::ActionClose,
    ]
}

/// Moves `settings.selected_row` by `delta`, skipping non-interactive headers and notes.
pub fn move_settings_row(settings: &mut SettingsState, delta: isize, rows: &[SettingsRow]) {
    if rows.is_empty() {
        settings.selected_row = 0;
        settings.scroll_offset = 0;
        return;
    }

    let len = rows.len();
    let start = settings.selected_row.min(len - 1);
    let mut next = if delta >= 0 {
        start.saturating_add(delta.unsigned_abs()).min(len - 1)
    } else {
        start.saturating_sub(delta.unsigned_abs())
    };

    if !rows[next].is_interactive() {
        let step_forward = delta >= 0;
        let mut candidate = next;
        let mut found = None;
        if step_forward {
            while candidate + 1 < len {
                candidate += 1;
                if rows[candidate].is_interactive() {
                    found = Some(candidate);
                    break;
                }
            }
        } else {
            while candidate > 0 {
                candidate -= 1;
                if rows[candidate].is_interactive() {
                    found = Some(candidate);
                    break;
                }
            }
        }
        next = found.unwrap_or_else(|| {
            if rows[start].is_interactive() {
                start
            } else {
                rows.iter()
                    .position(SettingsRow::is_interactive)
                    .unwrap_or(0)
            }
        });
    }

    settings.selected_row = next;
    settings.ensure_visible(settings.last_visible_rows.max(1), len);
    if delta < 0
        && let Some(first_interactive) = rows.iter().position(SettingsRow::is_interactive)
        && settings.selected_row == first_interactive
    {
        settings.scroll_offset = 0;
    }
}

/// Jumps `settings.selected_row` to the first interactive row and scrolls to the top.
pub fn jump_settings_top(settings: &mut SettingsState, rows: &[SettingsRow]) {
    settings.selected_row = rows
        .iter()
        .position(SettingsRow::is_interactive)
        .unwrap_or(0);
    settings.scroll_offset = 0;
}

/// Jumps `settings.selected_row` to the last interactive row and ensures it is visible.
pub fn jump_settings_bottom(settings: &mut SettingsState, rows: &[SettingsRow]) {
    if rows.is_empty() {
        settings.selected_row = 0;
        settings.scroll_offset = 0;
        return;
    }
    settings.selected_row = rows
        .iter()
        .rposition(SettingsRow::is_interactive)
        .unwrap_or(rows.len() - 1);
    settings.ensure_visible(settings.last_visible_rows.max(1), rows.len());
}

/// Applies activation (`delta == 0`) or stepping (`delta < 0` / `delta > 0`) on `row_idx`.
/// Returns `true` when `app.config` was mutated.
pub fn apply_settings_row(app: &mut WorkbenchApp, row_idx: usize, delta: isize) -> bool {
    let rows = build_settings_rows();
    let Some(row) = rows.get(row_idx).cloned() else {
        return false;
    };

    match row {
        SettingsRow::SectionHeader(_) | SettingsRow::InfoNote(_) => false,
        SettingsRow::PrefWelcomeDismissed => {
            let mut prefs = app.prefs();
            prefs.welcome_dismissed = !prefs.welcome_dismissed;
            app.set_prefs(prefs)
        }
        SettingsRow::PrefDragAndDrop => {
            let mut prefs = app.prefs();
            prefs.drag_and_drop = !prefs.drag_and_drop;
            app.set_prefs(prefs)
        }
        SettingsRow::PrefHoverFeedback => {
            let mut prefs = app.prefs();
            prefs.hover_feedback = !prefs.hover_feedback;
            app.set_prefs(prefs)
        }
        SettingsRow::GlobalNerdFont => {
            let step = if delta < 0 { -1isize } else { 1isize };
            let changed = app.mutate_config(|cfg| {
                let pos = NERD_FONT_MODES
                    .iter()
                    .position(|&m| m == cfg.globals.nerd_font)
                    .unwrap_or(0);
                let next =
                    (pos as isize + step).rem_euclid(NERD_FONT_MODES.len() as isize) as usize;
                cfg.globals.nerd_font = NERD_FONT_MODES[next];
            });
            sync_staged_theme_preview_if_active(app, changed);
            changed
        }
        SettingsRow::GlobalUseThemeBg => {
            let changed = app.mutate_config(|cfg| {
                cfg.globals.use_theme_bg = !cfg.globals.use_theme_bg;
            });
            sync_staged_theme_preview_if_active(app, changed);
            changed
        }
        SettingsRow::GlobalPaddingLeft => {
            let step = if delta < 0 { -1i16 } else { 1i16 };
            app.mutate_config(|cfg| {
                let cur = i16::from(cfg.globals.default_padding.left);
                cfg.globals.default_padding.left = (cur + step).clamp(0, 16) as u8;
            })
        }
        SettingsRow::GlobalPaddingRight => {
            let step = if delta < 0 { -1i16 } else { 1i16 };
            app.mutate_config(|cfg| {
                let cur = i16::from(cfg.globals.default_padding.right);
                cfg.globals.default_padding.right = (cur + step).clamp(0, 16) as u8;
            })
        }
        SettingsRow::GlobalDefaultSeparator => {
            if delta == 0 {
                app.text_capture = TextCapture::SettingsDefaultSeparator;
                app.text_buffer = app
                    .config
                    .globals
                    .default_separator
                    .clone()
                    .unwrap_or_default();
                app.settings.hex_error = None;
                return false;
            }
            let step = if delta < 0 { -1isize } else { 1isize };
            app.mutate_config(|cfg| {
                let cur = cfg.globals.default_separator.as_deref();
                let pos = DEFAULT_SEPARATOR_PRESETS
                    .iter()
                    .position(|&p| p == cur)
                    .unwrap_or(0);
                let next = (pos as isize + step)
                    .rem_euclid(DEFAULT_SEPARATOR_PRESETS.len() as isize)
                    as usize;
                cfg.globals.default_separator = DEFAULT_SEPARATOR_PRESETS[next].map(str::to_owned);
            })
        }
        SettingsRow::GlobalDefaultSeparatorClear => app.mutate_config(|cfg| {
            cfg.globals.default_separator = None;
        }),
        SettingsRow::GlobalColorLevel => {
            let step = if delta < 0 { -1isize } else { 1isize };
            app.mutate_config(|cfg| {
                let pos = COLOR_LEVELS
                    .iter()
                    .position(|&lvl| lvl == cfg.globals.color_level)
                    .unwrap_or(0);
                let next = (pos as isize + step).rem_euclid(COLOR_LEVELS.len() as isize) as usize;
                cfg.globals.color_level = COLOR_LEVELS[next];
            })
        }
        SettingsRow::GlobalNumberFormatMode => {
            let step = if delta < 0 { -1isize } else { 1isize };
            app.mutate_config(|cfg| {
                let pos = NUMBER_FORMAT_MODES
                    .iter()
                    .position(|&m| m == cfg.globals.number_format.mode)
                    .unwrap_or(0);
                let next =
                    (pos as isize + step).rem_euclid(NUMBER_FORMAT_MODES.len() as isize) as usize;
                cfg.globals.number_format.mode = NUMBER_FORMAT_MODES[next];
            })
        }
        SettingsRow::GlobalNumberFormatDecimals => {
            let dir = if delta < 0 { -1i16 } else { 1i16 };
            app.mutate_config(|cfg| {
                let cur = cfg.globals.number_format.decimals.map_or(-1i16, i16::from);
                let next = (cur + dir).clamp(-1, 4);
                cfg.globals.number_format.decimals = if next < 0 { None } else { Some(next as u8) };
            })
        }
        SettingsRow::GlobalBold => app.mutate_config(|cfg| {
            cfg.globals.global_bold = !cfg.globals.global_bold;
        }),
        SettingsRow::GlobalMinimalist => app.mutate_config(|cfg| {
            cfg.globals.minimalist = !cfg.globals.minimalist;
        }),
        SettingsRow::GlobalInheritColors => app.mutate_config(|cfg| {
            cfg.globals.inherit_colors = !cfg.globals.inherit_colors;
        }),
        SettingsRow::GlobalColorMode => {
            let step = if delta < 0 { -1 } else { 1 };
            app.settings.color_mode = app.settings.color_mode.step(step);
            app.settings.hex_error = None;
            false
        }
        SettingsRow::GlobalColorValue { slot } => {
            if app.settings.color_mode == ColorPickerMode::TruecolorHex && delta == 0 {
                let cur = get_global_color(&app.config, slot)
                    .map(format_color_for_hex_input)
                    .unwrap_or_else(|| String::from("#"));
                app.text_capture = TextCapture::SettingsHexColor { slot };
                app.text_buffer = cur;
                app.settings.hex_error = None;
                return false;
            }
            let step = if delta < 0 { -1isize } else { 1isize };
            let mode = app.settings.color_mode;
            app.mutate_config(|cfg| {
                let cur = get_global_color(cfg, slot);
                let next = step_color_value(cur, mode, step);
                set_global_color(cfg, slot, Some(next));
            })
        }
        SettingsRow::GlobalColorClear { slot } => app.mutate_config(|cfg| {
            set_global_color(cfg, slot, None);
        }),
        SettingsRow::V2GlobalSlot { label, .. } => {
            app.status_message = Some(format!("{label} is a read-only v2 extension slot in v1"));
            false
        }
        SettingsRow::ActionClose => {
            app.close_settings();
            false
        }
    }
}

/// Commits an active Settings inline text capture (`SettingsDefaultSeparator` or `SettingsHexColor`).
/// Returns `true` if `app.config` was mutated.
pub fn commit_settings_text_capture(app: &mut WorkbenchApp) -> bool {
    let capture = std::mem::take(&mut app.text_capture);
    let buffer = std::mem::take(&mut app.text_buffer);

    match capture {
        TextCapture::SettingsDefaultSeparator => app.mutate_config(|cfg| {
            cfg.globals.default_separator = if buffer.is_empty() {
                None
            } else {
                Some(buffer)
            };
        }),
        TextCapture::SettingsHexColor { slot } => {
            let Some(color) = parse_hex_color(&buffer) else {
                app.settings.hex_error = Some("Expected #RRGGBB hex".to_owned());
                app.status_message = Some("Invalid color: expected #RRGGBB hex".to_owned());
                return false;
            };
            app.settings.hex_error = None;
            app.mutate_config(|cfg| {
                set_global_color(cfg, slot, Some(color));
            })
        }
        other => {
            app.text_capture = other;
            app.text_buffer = buffer;
            false
        }
    }
}

/// Handles a left mouse click inside the open Settings modal window.
/// Returns `true` if the click fell within the Settings window bounds.
pub fn handle_settings_click(app: &mut WorkbenchApp, col: u16, row: u16) -> bool {
    if rect_contains(app.settings.close_button_rect, col, row) {
        app.close_settings();
        return true;
    }

    if !rect_contains(app.settings.window_rect, col, row) {
        return false;
    }

    let Some(row_idx) = app.settings.hit_test_row(col, row) else {
        return true;
    };

    app.settings.selected_row = row_idx;
    let delta = if let Some((_, rect)) = app
        .settings
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == row_idx)
    {
        let rows = build_settings_rows();
        if rows
            .get(row_idx)
            .is_some_and(SettingsRow::is_numeric_stepper)
        {
            let mid = rect.x + rect.width / 2;
            if col < mid { -1 } else { 1 }
        } else {
            0
        }
    } else {
        0
    };

    apply_settings_row(app, row_idx, delta);
    true
}

/// Renders the dedicated Settings modal centered inside `middle_area` so the Bottom Status Line
/// live preview remains visible beneath it.
pub fn render_settings_window(frame: &mut Frame<'_>, app: &mut WorkbenchApp, middle_area: Rect) {
    app.settings.row_rects.clear();
    app.settings.close_button_rect = Rect::default();

    if middle_area.width < 10 || middle_area.height < 4 {
        app.settings.window_rect = Rect::default();
        return;
    }

    let rows = build_settings_rows();
    app.settings.last_row_count = rows.len();

    let width = if middle_area.width < 70 {
        middle_area.width
    } else {
        middle_area.width.saturating_sub(2).min(78)
    };
    let margin_y = u16::from(middle_area.height >= 20);
    let desired_h = u16::try_from(rows.len())
        .unwrap_or(u16::MAX)
        .saturating_add(2);
    let max_h = middle_area
        .height
        .saturating_sub(margin_y.saturating_mul(2));
    let height = desired_h.min(max_h).max(middle_area.height.min(6));
    let x = middle_area
        .x
        .saturating_add(middle_area.width.saturating_sub(width) / 2);
    let y = middle_area
        .y
        .saturating_add(middle_area.height.saturating_sub(height) / 2);
    let window_rect = Rect {
        x,
        y,
        width,
        height,
    };
    app.settings.window_rect = window_rect;

    frame.render_widget(Clear, window_rect);

    let inner_h_est = usize::from(window_rect.height.saturating_sub(2)).max(1);
    let title = if rows.len() > inner_h_est {
        let start_disp = app.settings.scroll_offset.min(rows.len().saturating_sub(1)) + 1;
        let end_disp = (app.settings.scroll_offset + inner_h_est).min(rows.len());
        format!(" Settings ({start_disp}-{end_disp}/{}) ", rows.len())
    } else {
        " Settings ".to_owned()
    };

    let block = rounded_block(
        title,
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );
    let inner = block.inner(window_rect);
    frame.render_widget(block, window_rect);

    // Top-right soft pill `( × Close )` button on the Settings window header border.
    let close_span = action_pill_span("\u{00d7} Close", Color::LightRed, true);
    let close_w = u16::try_from(display_width_plain(close_span.content.as_ref())).unwrap_or(11);
    if window_rect.width >= close_w.saturating_add(4) {
        let close_rect = Rect {
            x: window_rect
                .right()
                .saturating_sub(close_w.saturating_add(1)),
            y: window_rect.y,
            width: close_w,
            height: 1,
        };
        app.settings.close_button_rect = close_rect;
        frame.render_widget(Paragraph::new(close_span), close_rect);
    }

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let vis_rows = usize::from(inner.height);
    app.settings.last_visible_rows = vis_rows;
    app.settings.clamp(vis_rows, rows.len());

    let start = app.settings.scroll_offset;
    let end = (start + vis_rows).min(rows.len());
    let level = app.resolved_color_level();

    for (offset, row_idx) in (start..end).enumerate() {
        let row_y = inner.y.saturating_add(u16::try_from(offset).unwrap_or(0));
        let row_rect = Rect {
            x: inner.x,
            y: row_y,
            width: inner.width,
            height: 1,
        };
        let row = &rows[row_idx];
        if row.is_interactive() {
            app.settings.row_rects.push((row_idx, row_rect));
        }

        let selected = row_idx == app.settings.selected_row;
        let mut line = format_settings_row(
            row,
            row_idx,
            &rows,
            app,
            level,
            selected,
            usize::from(inner.width),
        );
        if selected {
            lift_dark_gray_fg(&mut line);
        }
        let style = if selected {
            Style::default().bg(Color::DarkGray)
        } else {
            Style::default()
        };
        frame.render_widget(Paragraph::new(line).style(style), row_rect);
    }
}

fn sync_staged_theme_preview_if_active(app: &mut WorkbenchApp, changed: bool) {
    if changed && app.active_tab == WorkbenchTab::Themes && app.themes.staged_preview.is_some() {
        crate::tui::themes::stage_theme_preview(app, app.themes.selected_preset);
    }
}

fn format_settings_row(
    row: &SettingsRow,
    row_idx: usize,
    rows: &[SettingsRow],
    app: &WorkbenchApp,
    level: ResolvedColorLevel,
    selected: bool,
    inner_width: usize,
) -> Line<'static> {
    let icons = app.icons();
    let prefix = icons.row_prefix(selected);
    let key_style = Style::default().fg(Color::Gray);
    let val_style = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD);
    let prefs = app.prefs();
    let globals = &app.config.globals;

    match row {
        SettingsRow::SectionHeader(title) => section_divider_line(title, inner_width),
        SettingsRow::InfoNote(note) => Line::from(Span::styled(
            format!("  {note}"),
            Style::default().fg(Color::DarkGray),
        )),
        SettingsRow::PrefWelcomeDismissed => format_switch_row(
            prefix,
            icons,
            prefs.welcome_dismissed,
            "On",
            "Off",
            "Don't show welcome window on startup",
            key_style,
        ),
        SettingsRow::PrefDragAndDrop => format_switch_row(
            prefix,
            icons,
            prefs.drag_and_drop,
            "On",
            "Off",
            "Enable experimental mouse drag-and-drop",
            key_style,
        ),
        SettingsRow::PrefHoverFeedback => format_switch_row(
            prefix,
            icons,
            prefs.hover_feedback,
            "On",
            "Off",
            "Mouse hover feedback",
            key_style,
        ),
        SettingsRow::GlobalNerdFont => Line::from(vec![
            Span::styled(format!("{prefix}Nerd Font: "), key_style),
            Span::styled(
                stepper_text(format_nerd_font_mode(globals.nerd_font)),
                val_style,
            ),
        ]),
        SettingsRow::GlobalUseThemeBg => format_switch_row(
            prefix,
            icons,
            globals.use_theme_bg,
            "Solid",
            "Transparent",
            "Theme BG",
            key_style,
        ),
        SettingsRow::GlobalPaddingLeft => Line::from(vec![
            Span::styled(format!("{prefix}Default Padding Left: "), key_style),
            Span::styled(
                stepper_text(&globals.default_padding.left.to_string()),
                val_style,
            ),
        ]),
        SettingsRow::GlobalPaddingRight => Line::from(vec![
            Span::styled(format!("{prefix}Default Padding Right: "), key_style),
            Span::styled(
                stepper_text(&globals.default_padding.right.to_string()),
                val_style,
            ),
        ]),
        SettingsRow::GlobalDefaultSeparator => {
            let editing = app.text_capture == TextCapture::SettingsDefaultSeparator;
            let text = if editing {
                format!("{}_", app.text_buffer)
            } else {
                match globals.default_separator.as_deref() {
                    None => "(none)".to_owned(),
                    Some(sep) => format!("{sep:?}"),
                }
            };
            Line::from(vec![
                Span::styled(format!("{prefix}Default Separator: "), key_style),
                Span::styled(
                    text,
                    if editing {
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        val_style
                    },
                ),
            ])
        }
        SettingsRow::GlobalDefaultSeparatorClear => Line::from(vec![
            Span::raw(prefix),
            action_pill_span(
                "\u{00d7} Clear Default Separator",
                if selected {
                    Color::Gray
                } else {
                    Color::DarkGray
                },
                false,
            ),
        ]),
        SettingsRow::GlobalColorLevel => Line::from(vec![
            Span::styled(format!("{prefix}Color Level: "), key_style),
            Span::styled(
                stepper_text(format_color_level(globals.color_level)),
                val_style,
            ),
        ]),
        SettingsRow::GlobalNumberFormatMode => Line::from(vec![
            Span::styled(format!("{prefix}Number Format Mode: "), key_style),
            Span::styled(
                stepper_text(format_number_mode(globals.number_format.mode)),
                val_style,
            ),
        ]),
        SettingsRow::GlobalNumberFormatDecimals => {
            let dec = globals
                .number_format
                .decimals
                .map_or_else(|| "auto".to_owned(), |d| d.to_string());
            Line::from(vec![
                Span::styled(format!("{prefix}Number Format Decimals: "), key_style),
                Span::styled(stepper_text(&dec), val_style),
            ])
        }
        SettingsRow::GlobalBold => format_switch_row(
            prefix,
            icons,
            globals.global_bold,
            "On",
            "Off",
            "Global Bold",
            key_style,
        ),
        SettingsRow::GlobalMinimalist => format_switch_row(
            prefix,
            icons,
            globals.minimalist,
            "On",
            "Off",
            "Minimalist",
            key_style,
        ),
        SettingsRow::GlobalInheritColors => format_switch_row(
            prefix,
            icons,
            globals.inherit_colors,
            "On",
            "Off",
            "Inherit Colors",
            key_style,
        ),
        SettingsRow::GlobalColorMode => Line::from(vec![
            Span::styled(format!("{prefix}Color Picker Mode: "), key_style),
            Span::styled(stepper_text(app.settings.color_mode.label()), val_style),
        ]),
        SettingsRow::GlobalColorValue { slot } => {
            let label = match slot {
                GlobalColorSlot::Fg => "Global Foreground (fg)",
                GlobalColorSlot::Bg => "Global Background (bg)",
            };
            let editing_hex = app.text_capture == TextCapture::SettingsHexColor { slot: *slot };
            let color = get_global_color(&app.config, *slot);
            let display = if editing_hex {
                format!("{}_", app.text_buffer)
            } else {
                color.map_or_else(|| "none".to_owned(), format_color_display)
            };
            let swatch = color.and_then(|c| color_spec_to_ratatui(c, level));
            let swatch_style = swatch.map_or(val_style, |c| {
                Style::default().fg(c).add_modifier(Modifier::BOLD)
            });
            let mut spans = vec![Span::styled(format!("{prefix}{label}: "), key_style)];
            if !editing_hex && let Some(c) = swatch {
                spans.push(Span::styled(
                    format!("{} ", icons.swatch_dot),
                    Style::default().fg(c),
                ));
            }
            spans.push(Span::styled(
                display,
                if editing_hex {
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD)
                } else {
                    swatch_style
                },
            ));
            let show_error_here = row_idx == app.settings.selected_row
                || !matches!(
                    rows.get(app.settings.selected_row),
                    Some(SettingsRow::GlobalColorValue { .. })
                );
            if show_error_here
                && app.settings.color_mode == ColorPickerMode::TruecolorHex
                && let Some(err) = &app.settings.hex_error
            {
                spans.push(Span::styled(
                    format!(" ({err})"),
                    Style::default().fg(Color::LightRed),
                ));
            }
            Line::from(spans)
        }
        SettingsRow::GlobalColorClear { slot } => {
            let label = match slot {
                GlobalColorSlot::Fg => "Clear Global fg",
                GlobalColorSlot::Bg => "Clear Global bg",
            };
            Line::from(vec![
                Span::raw(prefix),
                action_pill_span(
                    &format!("\u{00d7} {label}"),
                    if selected {
                        Color::Gray
                    } else {
                        Color::DarkGray
                    },
                    false,
                ),
            ])
        }
        SettingsRow::V2GlobalSlot { label, value } => Line::from(vec![
            Span::styled(format!("{prefix}{label}: "), key_style),
            Span::styled((*value).to_owned(), Style::default().fg(Color::DarkGray)),
        ]),
        SettingsRow::ActionClose => Line::from(vec![
            Span::raw(prefix),
            action_pill_span("\u{00d7} Close", Color::Cyan, true),
        ]),
    }
}

fn format_switch_row(
    prefix: &str,
    icons: TuiIcons,
    on: bool,
    on_label: &str,
    off_label: &str,
    label: &str,
    key_style: Style,
) -> Line<'static> {
    let mut spans = vec![Span::styled(format!("{prefix}{label}: "), key_style)];
    spans.extend(semantic_switch_spans(on, on_label, off_label, icons));
    Line::from(spans)
}

fn lift_dark_gray_fg(line: &mut Line<'_>) {
    for span in &mut line.spans {
        if span.style.fg == Some(Color::DarkGray) {
            span.style = span
                .style
                .fg(Color::Gray)
                .remove_modifier(Modifier::DIM);
        }
    }
}

const fn format_nerd_font_mode(mode: NerdFontMode) -> &'static str {
    match mode {
        NerdFontMode::Auto => "Auto",
        NerdFontMode::On => "On",
        NerdFontMode::Off => "Off",
    }
}

const fn get_global_color(config: &Config, slot: GlobalColorSlot) -> Option<ColorSpec> {
    match slot {
        GlobalColorSlot::Fg => config.globals.fg,
        GlobalColorSlot::Bg => config.globals.bg,
    }
}

const fn set_global_color(config: &mut Config, slot: GlobalColorSlot, color: Option<ColorSpec>) {
    match slot {
        GlobalColorSlot::Fg => config.globals.fg = color,
        GlobalColorSlot::Bg => config.globals.bg = color,
    }
}

const fn format_color_level(level: ColorLevel) -> &'static str {
    match level {
        ColorLevel::Auto => "auto",
        ColorLevel::None => "none",
        ColorLevel::Basic16 => "basic16",
        ColorLevel::Ansi256 => "ansi256",
        ColorLevel::Truecolor => "truecolor",
    }
}

const fn format_number_mode(mode: NumberFormatMode) -> &'static str {
    match mode {
        NumberFormatMode::Compact => "compact",
        NumberFormatMode::Precise => "precise",
        NumberFormatMode::Whole => "whole",
    }
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::config::{BasicColor, ConfigStatus};
    use crate::render::RenderOptions;
    use crate::tui::layout::WorkbenchLayout;

    fn test_app() -> WorkbenchApp {
        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.welcome.open = false;
        app
    }

    fn row_index(target: &SettingsRow) -> usize {
        build_settings_rows()
            .iter()
            .position(|r| r == target)
            .expect("settings row present")
    }

    #[test]
    fn settings_rows_toggle_prefs_e9_globals_and_v2_readonly_slots() {
        let mut app = test_app();
        app.open_settings();
        assert!(app.settings.open);

        // Toggle all three `_local.workbench` prefs.
        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::PrefWelcomeDismissed),
            0
        ));
        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::PrefDragAndDrop),
            0
        ));
        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::PrefHoverFeedback),
            0
        ));
        let prefs = app.prefs();
        assert!(prefs.welcome_dismissed);
        assert!(prefs.drag_and_drop);
        assert!(!prefs.hover_feedback);

        // Step padding, cycle separator, set color level & number format, toggle E9 flags.
        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::GlobalPaddingLeft),
            1
        ));
        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::GlobalPaddingRight),
            -1
        ));
        assert_eq!(app.config.globals.default_padding.left, 2);
        assert_eq!(app.config.globals.default_padding.right, 0);

        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::GlobalDefaultSeparator),
            1
        ));
        assert_eq!(app.config.globals.default_separator.as_deref(), Some(" · "));

        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::GlobalColorLevel),
            1
        ));
        assert_eq!(app.config.globals.color_level, ColorLevel::None);

        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::GlobalNumberFormatMode),
            1
        ));
        assert_eq!(
            app.config.globals.number_format.mode,
            NumberFormatMode::Precise
        );
        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::GlobalNumberFormatDecimals),
            1
        ));
        assert_eq!(app.config.globals.number_format.decimals, Some(0));

        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::GlobalBold),
            0
        ));
        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::GlobalMinimalist),
            0
        ));
        assert!(apply_settings_row(
            &mut app,
            row_index(&SettingsRow::GlobalInheritColors),
            0
        ));
        assert!(app.config.globals.global_bold);
        assert!(app.config.globals.minimalist);
        assert!(app.config.globals.inherit_colors);

        // Read-only v2 global slots must not mutate config.
        let before = app.config.clone();
        assert!(!apply_settings_row(
            &mut app,
            row_index(&SettingsRow::V2GlobalSlot {
                label: "Gradient (E4)",
                value: "Coming in v2 (read-only)",
            }),
            0
        ));
        assert!(!apply_settings_row(
            &mut app,
            row_index(&SettingsRow::V2GlobalSlot {
                label: "Powerline (E8)",
                value: "Coming in v2 (read-only)",
            }),
            0
        ));
        assert_eq!(app.config, before);
    }

    #[test]
    fn settings_color_picker_modes_hex_validation_and_separator_capture() {
        let mut app = test_app();
        app.open_settings();

        // Basic16 -> Ansi256 -> TruecolorHex for Global fg.
        let fg_row = row_index(&SettingsRow::GlobalColorValue {
            slot: GlobalColorSlot::Fg,
        });
        let mode_row = row_index(&SettingsRow::GlobalColorMode);
        assert!(apply_settings_row(&mut app, fg_row, 1));
        assert_eq!(
            app.config.globals.fg,
            Some(ColorSpec::Basic(BasicColor::Cyan))
        );

        apply_settings_row(&mut app, mode_row, 1);
        assert_eq!(app.settings.color_mode, ColorPickerMode::Ansi256);
        assert!(apply_settings_row(&mut app, fg_row, 1));
        assert_eq!(app.config.globals.fg, Some(ColorSpec::Ansi256(40)));

        apply_settings_row(&mut app, mode_row, 1);
        assert_eq!(app.settings.color_mode, ColorPickerMode::TruecolorHex);
        assert!(!apply_settings_row(&mut app, fg_row, 0));
        assert_eq!(
            app.text_capture,
            TextCapture::SettingsHexColor {
                slot: GlobalColorSlot::Fg
            }
        );

        // Invalid hex displays error without mutating config.
        app.text_buffer = "not-hex".to_owned();
        assert!(!commit_settings_text_capture(&mut app));
        assert!(app.settings.hex_error.is_some());
        assert_eq!(app.config.globals.fg, Some(ColorSpec::Ansi256(40)));

        // Valid hex updates globals.fg and clears hex_error.
        assert!(!apply_settings_row(&mut app, fg_row, 0));
        app.text_buffer = "#12abef".to_owned();
        assert!(commit_settings_text_capture(&mut app));
        assert!(app.settings.hex_error.is_none());
        assert_eq!(
            app.config.globals.fg,
            Some(ColorSpec::Rgb {
                r: 0x12,
                g: 0xab,
                b: 0xef
            })
        );

        // Clear fg resets to None.
        let clear_fg_row = row_index(&SettingsRow::GlobalColorClear {
            slot: GlobalColorSlot::Fg,
        });
        assert!(apply_settings_row(&mut app, clear_fg_row, 0));
        assert_eq!(app.config.globals.fg, None);

        // Default separator inline capture: non-empty sets Some, empty sets None.
        let sep_row = row_index(&SettingsRow::GlobalDefaultSeparator);
        assert!(!apply_settings_row(&mut app, sep_row, 0));
        assert_eq!(app.text_capture, TextCapture::SettingsDefaultSeparator);
        app.text_buffer = " :: ".to_owned();
        assert!(commit_settings_text_capture(&mut app));
        assert_eq!(
            app.config.globals.default_separator.as_deref(),
            Some(" :: ")
        );

        assert!(!apply_settings_row(&mut app, sep_row, 0));
        app.text_buffer.clear();
        assert!(commit_settings_text_capture(&mut app));
        assert_eq!(app.config.globals.default_separator, None);
    }

    #[test]
    fn settings_navigation_skips_headers_and_renders_with_close_rect() {
        let mut app = test_app();
        app.open_settings();
        let rows = build_settings_rows();
        assert_eq!(app.settings.selected_row, 1);

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).expect("create TestBackend");
        terminal
            .draw(|frame| {
                let layout = WorkbenchLayout::compute(frame.area(), false, false, 1);
                render_settings_window(frame, &mut app, layout.middle_area);
            })
            .expect("initial draw settings window");

        // Moving down past PrefDragAndDrop (row 2) must skip InfoNote (row 3) to row 4.
        move_settings_row(&mut app.settings, 1, &rows);
        assert_eq!(app.settings.selected_row, 2);
        move_settings_row(&mut app.settings, 1, &rows);
        assert_eq!(app.settings.selected_row, 4);

        terminal
            .draw(|frame| {
                let layout = WorkbenchLayout::compute(frame.area(), false, false, 1);
                render_settings_window(frame, &mut app, layout.middle_area);
            })
            .expect("draw settings window");

        assert!(app.settings.window_rect.width > 0);
        assert!(app.settings.close_button_rect.width > 0);
        assert!(!app.settings.row_rects.is_empty());

        let buf = terminal.backend().buffer();
        let win = app.settings.window_rect;
        assert_eq!(buf[(win.x, win.y)].symbol(), "╭");
        assert_eq!(buf[(win.right() - 1, win.y)].symbol(), "╮");
        assert_eq!(buf[(win.x, win.bottom() - 1)].symbol(), "╰");
        assert_eq!(buf[(win.right() - 1, win.bottom() - 1)].symbol(), "╯");

        let close_rect = app.settings.close_button_rect;
        let close_text: String = (close_rect.x..close_rect.right())
            .map(|x| buf[(x, close_rect.y)].symbol())
            .collect();
        assert_eq!(close_text, "( × Close )");

        let text: String = (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("Settings"));
        assert!(text.contains("( × Close )"));
        assert!(text.contains("── Workbench Preferences"));
        assert!(text.contains("‹ Auto ›"));
        assert!(text.contains("(○─) Off"));
        assert!(text.contains("(─●) On"));
        assert!(text.contains("(○─) Transparent"));
        assert!(text.contains("flaky"));
    }

    #[test]
    fn settings_renders_nerd_font_switches_and_semantic_colors() {
        let mut app = test_app();
        app.config.globals.nerd_font = NerdFontMode::On;
        app.config.globals.use_theme_bg = true;
        app.config.globals.global_bold = true;
        app.open_settings();

        let backend = TestBackend::new(80, 30);
        let mut terminal = Terminal::new(backend).expect("create TestBackend");
        terminal
            .draw(|frame| {
                let area = frame.area();
                render_settings_window(frame, &mut app, area);
            })
            .expect("draw settings window with nerd font");

        let buf = terminal.backend().buffer();
        let text: String = (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("\u{f205} Solid"));
        assert!(text.contains("\u{f205} On"));
        assert!(text.contains("\u{f204} Off"));

        // Verify semantic color coding on an ON toggle glyph (green + bold) and OFF glyph (dark gray).
        let mut saw_green_on = false;
        let mut saw_gray_off = false;
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                let cell = &buf[(x, y)];
                if cell.symbol() == "\u{f205}"
                    && cell.fg == Color::Green
                    && cell.modifier.contains(Modifier::BOLD)
                {
                    saw_green_on = true;
                }
                if cell.symbol() == "\u{f204}" && cell.fg == Color::DarkGray {
                    saw_gray_off = true;
                }
            }
        }
        assert!(saw_green_on, "expected green+bold ON Nerd Font switch");
        assert!(saw_gray_off, "expected dark gray OFF Nerd Font switch");
    }
}
