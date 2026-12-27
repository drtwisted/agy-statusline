//! Dedicated modal Settings window for `_local.workbench` preferences and `E9` global styling.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::config::{
    CapJoinMode, CapsuleFillMode, CenterMode, ColorLevel, ColorSpec, Config, NerdFontMode,
    NumberFormatMode, apply_cap_shape, builtin_cap_shapes, detect_cap_shape,
};
use crate::render::{ResolvedColorLevel, display_width_plain};
use crate::tui::app::{GlobalColorSlot, SettingsState, TextCapture, WorkbenchApp, WorkbenchTab};
use crate::tui::color_picker::ColorPickerTarget;
use crate::tui::icons::TuiIcons;
use crate::tui::inspector::{format_compact_color_row, format_symbol_display};
use crate::tui::interaction::rect_contains;
use crate::tui::style::{
    action_button_slot_spans, action_pill_span, rounded_block, section_divider_line,
    selected_row_line, semantic_switch_spans, split_form_row_line, stepper_text,
};
use crate::tui::symbol_picker::{CapSide, SymbolPickerTarget};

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

const CENTER_MODES: &[CenterMode] = &[CenterMode::Off, CenterMode::Literal, CenterMode::Mirror];

const CAPSULE_FILL_MODES: &[CapsuleFillMode] = &[
    CapsuleFillMode::Auto,
    CapsuleFillMode::On,
    CapsuleFillMode::Off,
];

const CAP_JOIN_MODES: &[CapJoinMode] = &[CapJoinMode::Standalone, CapJoinMode::Chained];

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
    /// `config.globals.default_separator` preset cycler and Symbol Picker trigger.
    GlobalDefaultSeparator,
    /// Clears `config.globals.default_separator` back to `None`.
    GlobalDefaultSeparatorClear,
    /// Curated global cap shape recipe stepper and Shape Picker modal trigger.
    GlobalCapShape,
    /// `config.globals.capsule_fill` selector (`Auto | On | Off`).
    GlobalCapsuleFill,
    /// `config.globals.cap_join` selector (`Standalone | Chained`).
    GlobalCapJoin,
    /// `config.globals.start_cap` or `end_cap` Symbol Picker trigger.
    GlobalCap {
        /// Leading or trailing global cap side.
        side: CapSide,
        /// Human-readable row label.
        label: &'static str,
    },
    /// `config.globals.center_mode` selector (`Off | Literal | Mirror`).
    GlobalCenterMode,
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
    /// Single compact rounded swatch row for global `fg` or `bg` color.
    GlobalColorRow {
        /// Target global color slot.
        slot: GlobalColorSlot,
    },
    /// Read-only v2 global extension placeholder (`E4` Gradient).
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
        SettingsRow::GlobalCapShape,
        SettingsRow::GlobalCapsuleFill,
        SettingsRow::GlobalCapJoin,
        SettingsRow::GlobalCap {
            side: CapSide::Start,
            label: "Start Cap",
        },
        SettingsRow::GlobalCap {
            side: CapSide::End,
            label: "End Cap",
        },
        SettingsRow::GlobalCenterMode,
        SettingsRow::GlobalColorLevel,
        SettingsRow::GlobalNumberFormatMode,
        SettingsRow::GlobalNumberFormatDecimals,
        SettingsRow::GlobalBold,
        SettingsRow::GlobalMinimalist,
        SettingsRow::GlobalInheritColors,
        SettingsRow::GlobalColorRow {
            slot: GlobalColorSlot::Fg,
        },
        SettingsRow::GlobalColorRow {
            slot: GlobalColorSlot::Bg,
        },
        SettingsRow::GlobalColorRow {
            slot: GlobalColorSlot::StartCapFg,
        },
        SettingsRow::GlobalColorRow {
            slot: GlobalColorSlot::EndCapFg,
        },
        SettingsRow::SectionHeader("v2 Global Extension Slots (Read-only)".to_owned()),
        SettingsRow::V2GlobalSlot {
            label: "Gradient (E4)",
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
                let current = app.config.globals.default_separator.clone();
                app.open_symbol_picker(
                    SymbolPickerTarget::GlobalDefaultSeparator {
                        title: "Default Separator".to_owned(),
                    },
                    current,
                );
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
        SettingsRow::GlobalCapShape => {
            if delta == 0 {
                app.open_shape_picker();
                return false;
            }
            let recipes = builtin_cap_shapes();
            let step = if delta < 0 { -1isize } else { 1isize };
            let next_idx = match detect_cap_shape(&app.config.globals)
                .and_then(|cur| recipes.iter().position(|r| r.id == cur.id))
            {
                Some(pos) => (pos as isize + step).rem_euclid(recipes.len() as isize) as usize,
                None if step > 0 => 0,
                None => recipes.len().saturating_sub(1),
            };
            let next_recipe = &recipes[next_idx];
            let changed = app.mutate_config(|cfg| {
                apply_cap_shape(&mut cfg.globals, next_recipe, false);
            });
            sync_staged_theme_preview_if_active(app, changed);
            changed
        }
        SettingsRow::GlobalCapsuleFill => {
            let step = if delta < 0 { -1isize } else { 1isize };
            let changed = app.mutate_config(|cfg| {
                let pos = CAPSULE_FILL_MODES
                    .iter()
                    .position(|&m| m == cfg.globals.capsule_fill)
                    .unwrap_or(0);
                let next =
                    (pos as isize + step).rem_euclid(CAPSULE_FILL_MODES.len() as isize) as usize;
                cfg.globals.capsule_fill = CAPSULE_FILL_MODES[next];
            });
            sync_staged_theme_preview_if_active(app, changed);
            changed
        }
        SettingsRow::GlobalCapJoin => {
            let step = if delta < 0 { -1isize } else { 1isize };
            let changed = app.mutate_config(|cfg| {
                let pos = CAP_JOIN_MODES
                    .iter()
                    .position(|&m| m == cfg.globals.cap_join)
                    .unwrap_or(0);
                let next = (pos as isize + step).rem_euclid(CAP_JOIN_MODES.len() as isize) as usize;
                cfg.globals.cap_join = CAP_JOIN_MODES[next];
            });
            sync_staged_theme_preview_if_active(app, changed);
            changed
        }
        SettingsRow::GlobalCap { side, label } => {
            if delta != 0 {
                return false;
            }
            let current = match side {
                CapSide::Start => app.config.globals.start_cap.clone(),
                CapSide::End => app.config.globals.end_cap.clone(),
            };
            app.open_symbol_picker(
                SymbolPickerTarget::GlobalCap {
                    side,
                    title: format!("Global {label}"),
                },
                current,
            );
            false
        }
        SettingsRow::GlobalCenterMode => {
            let step = if delta < 0 { -1isize } else { 1isize };
            app.mutate_config(|cfg| {
                let pos = CENTER_MODES
                    .iter()
                    .position(|&m| m == cfg.globals.center_mode)
                    .unwrap_or(0);
                let next = (pos as isize + step).rem_euclid(CENTER_MODES.len() as isize) as usize;
                cfg.globals.center_mode = CENTER_MODES[next];
            })
        }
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
        SettingsRow::GlobalColorRow { slot } => {
            if delta != 0 {
                return false;
            }
            let title = global_color_slot_label(slot);
            let current = get_global_color(&app.config, slot);
            app.open_color_picker(
                ColorPickerTarget::Settings {
                    slot,
                    title: title.to_owned(),
                },
                current,
            );
            false
        }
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

/// Clears a global color slot (`config.globals.fg` or `bg`) back to `None` (`Inherit`) as a
/// single undoable mutation (no-op if already `None`).
pub fn clear_settings_color_row(app: &mut WorkbenchApp, slot: GlobalColorSlot) -> bool {
    app.mutate_config(|cfg| {
        set_global_color(cfg, slot, None);
    })
}

/// Commits an active Settings inline text capture (`SettingsDefaultSeparator`).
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

    if let Some(slot) = app.settings.hit_test_color_clear(col, row) {
        if let Some(row_idx) = app.settings.hit_test_row(col, row) {
            app.settings.selected_row = row_idx;
        }
        clear_settings_color_row(app, slot);
        return true;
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
        match rows.get(row_idx) {
            Some(SettingsRow::GlobalCapShape) => {
                if rect_contains(app.settings.cap_shape_prev_rect, col, row) {
                    -1
                } else if rect_contains(app.settings.cap_shape_next_rect, col, row) {
                    1
                } else {
                    0
                }
            }
            Some(r) if r.is_numeric_stepper() => {
                let mid = rect.x + rect.width / 2;
                if col < mid { -1 } else { 1 }
            }
            _ => 0,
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
    app.settings.color_clear_rects.clear();
    app.settings.cap_shape_prev_rect = Rect::default();
    app.settings.cap_shape_next_rect = Rect::default();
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
        let icons = app.icons();
        let line = if let SettingsRow::GlobalColorRow { slot } = row {
            let label = global_color_slot_label(*slot);
            let color = get_global_color(&app.config, *slot);
            let prefix = icons.row_prefix(selected);
            let (line, clear_offset, clear_w) = format_compact_color_row(
                prefix,
                label,
                color,
                level,
                icons,
                selected,
                row_rect.width,
            );
            let clear_x = row_rect.x.saturating_add(clear_offset);
            if clear_x < row_rect.right() {
                let clamped_w = clear_w.min(row_rect.right().saturating_sub(clear_x));
                if clamped_w > 0 {
                    app.settings.color_clear_rects.push((
                        *slot,
                        Rect {
                            x: clear_x,
                            y: row_y,
                            width: clamped_w,
                            height: 1,
                        },
                    ));
                }
            }
            line
        } else if matches!(row, SettingsRow::GlobalCapShape) {
            let prefix = icons.row_prefix(selected);
            let shape_name =
                detect_cap_shape(&app.config.globals).map_or("Custom", |recipe| recipe.name);
            let stepper = stepper_text(shape_name);
            let stepper_w = u16::try_from(display_width_plain(&stepper)).unwrap_or(0);
            let (line, control_start_col) = split_form_row_line(
                prefix,
                "Element Shape",
                Style::default().fg(Color::Gray),
                vec![Span::styled(
                    stepper,
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )],
                row_rect.width,
                selected,
                icons,
            );
            let control_x = row_rect.x.saturating_add(control_start_col);
            if stepper_w >= 4 && control_x < row_rect.right() {
                let visible_w = stepper_w.min(row_rect.right().saturating_sub(control_x));
                let half_cap = 2u16.min(visible_w);
                app.settings.cap_shape_prev_rect = Rect {
                    x: control_x,
                    y: row_y,
                    width: half_cap,
                    height: 1,
                };
                app.settings.cap_shape_next_rect = Rect {
                    x: control_x.saturating_add(visible_w.saturating_sub(half_cap)),
                    y: row_y,
                    width: half_cap,
                    height: 1,
                };
            }
            line
        } else {
            format_settings_row(row, app, level, selected, usize::from(inner.width))
        };
        if selected {
            frame.render_widget(
                Paragraph::new(selected_row_line(line, row_rect.width, icons)),
                row_rect,
            );
        } else {
            frame.render_widget(Paragraph::new(line), row_rect);
        }
    }
}

fn sync_staged_theme_preview_if_active(app: &mut WorkbenchApp, changed: bool) {
    if changed && app.active_tab == WorkbenchTab::Themes && app.themes.staged_preview.is_some() {
        crate::tui::themes::stage_theme_preview(app, app.themes.selected_preset);
    }
}

fn format_settings_row(
    row: &SettingsRow,
    app: &WorkbenchApp,
    level: ResolvedColorLevel,
    selected: bool,
    inner_width: usize,
) -> Line<'static> {
    let icons = app.icons();
    let prefix = icons.row_prefix(selected);
    let row_w = u16::try_from(inner_width).unwrap_or(u16::MAX);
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
            row_w,
            selected,
        ),
        SettingsRow::PrefDragAndDrop => format_switch_row(
            prefix,
            icons,
            prefs.drag_and_drop,
            "On",
            "Off",
            "Enable experimental mouse drag-and-drop",
            key_style,
            row_w,
            selected,
        ),
        SettingsRow::PrefHoverFeedback => format_switch_row(
            prefix,
            icons,
            prefs.hover_feedback,
            "On",
            "Off",
            "Mouse hover feedback",
            key_style,
            row_w,
            selected,
        ),
        SettingsRow::GlobalNerdFont => {
            split_form_row_line(
                prefix,
                "Nerd Font",
                key_style,
                vec![Span::styled(
                    stepper_text(format_nerd_font_mode(globals.nerd_font)),
                    val_style,
                )],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalUseThemeBg => format_switch_row(
            prefix,
            icons,
            globals.use_theme_bg,
            "Solid",
            "Transparent",
            "Theme BG",
            key_style,
            row_w,
            selected,
        ),
        SettingsRow::GlobalPaddingLeft => {
            split_form_row_line(
                prefix,
                "Default Padding Left",
                key_style,
                vec![Span::styled(
                    stepper_text(&globals.default_padding.left.to_string()),
                    val_style,
                )],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalPaddingRight => {
            split_form_row_line(
                prefix,
                "Default Padding Right",
                key_style,
                vec![Span::styled(
                    stepper_text(&globals.default_padding.right.to_string()),
                    val_style,
                )],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalDefaultSeparator => {
            let editing = app.text_capture == TextCapture::SettingsDefaultSeparator;
            let text = if editing {
                format!("{}_", app.text_buffer)
            } else {
                match globals.default_separator.as_deref() {
                    None => "(none)".to_owned(),
                    Some(sep) => {
                        format!("{:?}", format_symbol_display(sep, app.resolved_nerd_font()))
                    }
                }
            };
            split_form_row_line(
                prefix,
                "Default Separator",
                key_style,
                vec![Span::styled(
                    text,
                    if editing {
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        val_style
                    },
                )],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalDefaultSeparatorClear => {
            let mut spans = vec![Span::raw(prefix)];
            spans.extend(action_button_slot_spans(
                "\u{00d7} Clear Default Separator",
                selected,
                Color::DarkGray,
                false,
                Color::Black,
                Color::Yellow,
                Some(Color::DarkGray),
                false,
                icons,
            ));
            Line::from(spans)
        }
        SettingsRow::GlobalCapShape => {
            let shape_name = detect_cap_shape(globals).map_or("Custom", |recipe| recipe.name);
            split_form_row_line(
                prefix,
                "Element Shape",
                key_style,
                vec![Span::styled(stepper_text(shape_name), val_style)],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalCapsuleFill => {
            split_form_row_line(
                prefix,
                "Capsule Fill",
                key_style,
                vec![Span::styled(
                    stepper_text(format_capsule_fill_mode(globals.capsule_fill)),
                    val_style,
                )],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalCapJoin => {
            split_form_row_line(
                prefix,
                "Cap Join",
                key_style,
                vec![Span::styled(
                    stepper_text(format_cap_join_mode(globals.cap_join)),
                    val_style,
                )],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalCap { side, label } => {
            let raw = match side {
                CapSide::Start => globals.start_cap.as_deref(),
                CapSide::End => globals.end_cap.as_deref(),
            };
            let (text, style) = match raw {
                None | Some("") => ("None".to_owned(), Style::default().fg(Color::DarkGray)),
                Some(s) => (
                    format_symbol_display(s, app.resolved_nerd_font()),
                    val_style,
                ),
            };
            split_form_row_line(
                prefix,
                label,
                key_style,
                vec![
                    Span::styled(text, style),
                    Span::raw("  "),
                    action_pill_span("Pick", Color::Cyan, selected),
                ],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalCenterMode => {
            split_form_row_line(
                prefix,
                "Center Mode",
                key_style,
                vec![Span::styled(
                    stepper_text(format_center_mode(globals.center_mode)),
                    val_style,
                )],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalColorLevel => {
            split_form_row_line(
                prefix,
                "Color Level",
                key_style,
                vec![Span::styled(
                    stepper_text(format_color_level(globals.color_level)),
                    val_style,
                )],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalNumberFormatMode => {
            split_form_row_line(
                prefix,
                "Number Format Mode",
                key_style,
                vec![Span::styled(
                    stepper_text(format_number_mode(globals.number_format.mode)),
                    val_style,
                )],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalNumberFormatDecimals => {
            let dec = globals
                .number_format
                .decimals
                .map_or_else(|| "auto".to_owned(), |d| d.to_string());
            split_form_row_line(
                prefix,
                "Number Format Decimals",
                key_style,
                vec![Span::styled(stepper_text(&dec), val_style)],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::GlobalBold => format_switch_row(
            prefix,
            icons,
            globals.global_bold,
            "On",
            "Off",
            "Global Bold",
            key_style,
            row_w,
            selected,
        ),
        SettingsRow::GlobalMinimalist => format_switch_row(
            prefix,
            icons,
            globals.minimalist,
            "On",
            "Off",
            "Minimalist",
            key_style,
            row_w,
            selected,
        ),
        SettingsRow::GlobalInheritColors => format_switch_row(
            prefix,
            icons,
            globals.inherit_colors,
            "On",
            "Off",
            "Inherit Colors",
            key_style,
            row_w,
            selected,
        ),
        SettingsRow::GlobalColorRow { slot } => {
            let label = global_color_slot_label(*slot);
            let color = get_global_color(&app.config, *slot);
            format_compact_color_row(prefix, label, color, level, icons, selected, row_w).0
        }
        SettingsRow::V2GlobalSlot { label, value } => {
            split_form_row_line(
                prefix,
                label,
                key_style,
                vec![Span::styled(
                    (*value).to_owned(),
                    Style::default().fg(Color::DarkGray),
                )],
                row_w,
                selected,
                icons,
            )
            .0
        }
        SettingsRow::ActionClose => {
            let mut spans = vec![Span::raw(prefix)];
            spans.extend(action_button_slot_spans(
                "\u{00d7} Close",
                selected,
                Color::Cyan,
                true,
                Color::Black,
                Color::Cyan,
                Some(Color::DarkGray),
                false,
                icons,
            ));
            Line::from(spans)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn format_switch_row(
    prefix: &str,
    icons: TuiIcons,
    on: bool,
    on_label: &str,
    off_label: &str,
    label: &str,
    key_style: Style,
    width: u16,
    selected: bool,
) -> Line<'static> {
    split_form_row_line(
        prefix,
        label,
        key_style,
        semantic_switch_spans(on, on_label, off_label, icons),
        width,
        selected,
        icons,
    )
    .0
}

const fn format_nerd_font_mode(mode: NerdFontMode) -> &'static str {
    match mode {
        NerdFontMode::Auto => "Auto",
        NerdFontMode::On => "On",
        NerdFontMode::Off => "Off",
    }
}

const fn global_color_slot_label(slot: GlobalColorSlot) -> &'static str {
    match slot {
        GlobalColorSlot::Fg => "Global Foreground",
        GlobalColorSlot::Bg => "Global Background",
        GlobalColorSlot::StartCapFg => "Start Cap Color",
        GlobalColorSlot::EndCapFg => "End Cap Color",
    }
}

const fn format_center_mode(mode: CenterMode) -> &'static str {
    match mode {
        CenterMode::Off => "Off",
        CenterMode::Literal => "Literal",
        CenterMode::Mirror => "Mirror",
    }
}

const fn format_capsule_fill_mode(mode: CapsuleFillMode) -> &'static str {
    match mode {
        CapsuleFillMode::Auto => "Auto",
        CapsuleFillMode::On => "On",
        CapsuleFillMode::Off => "Off",
    }
}

const fn format_cap_join_mode(mode: CapJoinMode) -> &'static str {
    match mode {
        CapJoinMode::Standalone => "Standalone",
        CapJoinMode::Chained => "Chained",
    }
}

const fn get_global_color(config: &Config, slot: GlobalColorSlot) -> Option<ColorSpec> {
    match slot {
        GlobalColorSlot::Fg => config.globals.fg,
        GlobalColorSlot::Bg => config.globals.bg,
        GlobalColorSlot::StartCapFg => config.globals.start_cap_fg,
        GlobalColorSlot::EndCapFg => config.globals.end_cap_fg,
    }
}

const fn set_global_color(config: &mut Config, slot: GlobalColorSlot, color: Option<ColorSpec>) {
    match slot {
        GlobalColorSlot::Fg => config.globals.fg = color,
        GlobalColorSlot::Bg => config.globals.bg = color,
        GlobalColorSlot::StartCapFg => config.globals.start_cap_fg = color,
        GlobalColorSlot::EndCapFg => config.globals.end_cap_fg = color,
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

        // Read-only v2 global slot (Gradient E4) must not mutate config; Powerline (E8) removed.
        let before = app.config.clone();
        assert!(!apply_settings_row(
            &mut app,
            row_index(&SettingsRow::V2GlobalSlot {
                label: "Gradient (E4)",
                value: "Coming in v2 (read-only)",
            }),
            0
        ));
        assert!(
            !build_settings_rows().iter().any(|r| matches!(
                r,
                SettingsRow::V2GlobalSlot {
                    label: "Powerline (E8)",
                    ..
                }
            )),
            "superseded Powerline (E8) placeholder must be removed from Settings"
        );
        assert_eq!(app.config, before);
    }

    #[test]
    fn settings_element_shape_capsule_fill_and_cap_join_controls_step_and_open_picker() {
        let mut app = test_app();
        app.open_settings();

        let rows = build_settings_rows();
        let shape_idx = row_index(&SettingsRow::GlobalCapShape);
        let fill_idx = row_index(&SettingsRow::GlobalCapsuleFill);
        let join_idx = row_index(&SettingsRow::GlobalCapJoin);
        let start_cap_idx = row_index(&SettingsRow::GlobalCap {
            side: CapSide::Start,
            label: "Start Cap",
        });
        assert!(shape_idx < fill_idx && fill_idx < join_idx && join_idx < start_cap_idx);
        assert_eq!(rows[shape_idx], SettingsRow::GlobalCapShape);

        // Inline stepping GlobalCapShape forward from default ("none", last recipe) wraps to "pill".
        assert!(apply_settings_row(&mut app, shape_idx, 1));
        assert_eq!(
            detect_cap_shape(&app.config.globals).map(|r| r.id),
            Some("pill")
        );
        // Undo reverts the single inline step completely.
        assert!(app.undo());
        assert_eq!(
            detect_cap_shape(&app.config.globals).map(|r| r.id),
            Some("none")
        );

        // Capsule Fill cycles Auto -> On -> Off -> Auto with undo.
        assert_eq!(app.config.globals.capsule_fill, CapsuleFillMode::Auto);
        assert!(apply_settings_row(&mut app, fill_idx, 1));
        assert_eq!(app.config.globals.capsule_fill, CapsuleFillMode::On);
        assert!(apply_settings_row(&mut app, fill_idx, 1));
        assert_eq!(app.config.globals.capsule_fill, CapsuleFillMode::Off);
        assert!(app.undo());
        assert_eq!(app.config.globals.capsule_fill, CapsuleFillMode::On);

        // Cap Join cycles Standalone -> Chained -> Standalone with undo.
        assert_eq!(app.config.globals.cap_join, CapJoinMode::Standalone);
        assert!(apply_settings_row(&mut app, join_idx, 1));
        assert_eq!(app.config.globals.cap_join, CapJoinMode::Chained);
        assert!(app.undo());
        assert_eq!(app.config.globals.cap_join, CapJoinMode::Standalone);

        // Activating GlobalCapShape (delta == 0) opens Shape Picker modal without mutating config.
        let before = app.config.clone();
        assert!(!apply_settings_row(&mut app, shape_idx, 0));
        assert!(app.shape_picker.open);
        assert_eq!(app.config, before);
        app.cancel_shape_picker();
        assert!(!app.shape_picker.open);

        // Render and verify mouse clicks on ‹ / › stepper halves vs row label.
        let backend = TestBackend::new(80, 35);
        let mut terminal = Terminal::new(backend).expect("create TestBackend");
        app.settings.selected_row = shape_idx;
        app.settings.ensure_visible(25, rows.len());
        terminal
            .draw(|frame| {
                let area = frame.area();
                render_settings_window(frame, &mut app, area);
            })
            .expect("draw settings with shape controls");

        assert!(app.settings.cap_shape_prev_rect.width > 0);
        assert!(app.settings.cap_shape_next_rect.width > 0);

        // Clicking › steps forward to "pill".
        let next_r = app.settings.cap_shape_next_rect;
        assert!(handle_settings_click(&mut app, next_r.x, next_r.y));
        assert!(!app.shape_picker.open);
        assert_eq!(
            detect_cap_shape(&app.config.globals).map(|r| r.id),
            Some("pill")
        );

        // Clicking ‹ steps backward back to "none".
        let prev_r = app.settings.cap_shape_prev_rect;
        assert!(handle_settings_click(&mut app, prev_r.x, prev_r.y));
        assert!(!app.shape_picker.open);
        assert_eq!(
            detect_cap_shape(&app.config.globals).map(|r| r.id),
            Some("none")
        );

        // Clicking row label body opens Shape Picker modal.
        let row_r = app
            .settings
            .row_rects
            .iter()
            .find(|(idx, _)| *idx == shape_idx)
            .expect("shape row rect")
            .1;
        assert!(handle_settings_click(&mut app, row_r.x + 2, row_r.y));
        assert!(app.shape_picker.open);
    }

    #[test]
    fn settings_color_picker_modes_hex_validation_and_separator_capture() {
        let mut app = test_app();
        app.open_settings();

        // Compact GlobalColorRows for Fg, Bg, StartCapFg, and EndCapFg.
        let fg_row = row_index(&SettingsRow::GlobalColorRow {
            slot: GlobalColorSlot::Fg,
        });
        let bg_row = row_index(&SettingsRow::GlobalColorRow {
            slot: GlobalColorSlot::Bg,
        });
        assert_eq!(
            build_settings_rows()
                .iter()
                .filter(|r| matches!(r, SettingsRow::GlobalColorRow { .. }))
                .count(),
            4
        );

        // Open Visual Color Picker on top of Settings -> pick Basic16 Cyan.
        assert!(!apply_settings_row(&mut app, fg_row, 0));
        assert!(app.settings.open);
        assert!(app.color_picker.open);
        app.color_picker.select_swatch(0, 6); // BasicColor::Cyan
        assert!(app.apply_color_picker());
        assert!(app.settings.open);
        assert!(!app.color_picker.open);
        assert_eq!(
            app.config.globals.fg,
            Some(ColorSpec::Basic(BasicColor::Cyan))
        );

        // Open picker for Bg -> switch to 256 Grid -> select 40.
        assert!(!apply_settings_row(&mut app, bg_row, 0));
        app.color_picker
            .set_tab(crate::tui::color_picker::ColorPickerTab::Grid256);
        app.color_picker.select_grid256(40);
        assert!(app.apply_color_picker());
        assert_eq!(app.config.globals.bg, Some(ColorSpec::Ansi256(40)));

        // Open picker for Fg -> invalid quick-hex displays error without mutating config.
        assert!(!apply_settings_row(&mut app, fg_row, 0));
        app.color_picker.begin_hex_input();
        for ch in ['n', 'o', 't', '-', 'h', 'e', 'x'] {
            app.color_picker.push_hex_char(ch);
        }
        assert!(!app.color_picker.commit_hex_input());
        assert!(app.color_picker.hex_error.is_some());
        assert_eq!(
            app.config.globals.fg,
            Some(ColorSpec::Basic(BasicColor::Cyan))
        );

        // Valid quick-hex updates globals.fg and clears hex_error.
        app.color_picker.cancel_hex_input();
        app.color_picker.begin_hex_input();
        for ch in ['1', '2', 'a', 'b', 'e', 'f'] {
            app.color_picker.push_hex_char(ch);
        }
        assert!(app.color_picker.commit_hex_input());
        assert!(app.color_picker.hex_error.is_none());
        assert!(app.apply_color_picker());
        assert_eq!(
            app.config.globals.fg,
            Some(ColorSpec::Rgb {
                r: 0x12,
                g: 0xab,
                b: 0xef
            })
        );

        // Direct clear resets globals.fg to None with undo support.
        assert!(clear_settings_color_row(&mut app, GlobalColorSlot::Fg));
        assert_eq!(app.config.globals.fg, None);
        assert!(app.undo());
        assert_eq!(
            app.config.globals.fg,
            Some(ColorSpec::Rgb {
                r: 0x12,
                g: 0xab,
                b: 0xef
            })
        );

        // Default separator opens Symbol Picker: custom input sets Some, ( None ) clears to None.
        let sep_row = row_index(&SettingsRow::GlobalDefaultSeparator);
        assert!(!apply_settings_row(&mut app, sep_row, 0));
        assert!(app.symbol_picker.open);
        app.symbol_picker.begin_custom();
        app.symbol_picker.custom_buffer = " :: ".to_owned();
        app.symbol_picker.commit_custom();
        assert!(app.apply_symbol_picker());
        assert!(!app.symbol_picker.open);
        assert_eq!(
            app.config.globals.default_separator.as_deref(),
            Some(" :: ")
        );

        assert!(!apply_settings_row(&mut app, sep_row, 0));
        assert!(app.symbol_picker.open);
        assert!(app.symbol_picker.select_none());
        assert!(app.apply_symbol_picker());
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

        // Verify semantic color coding on an ON toggle glyph (green + bold) and OFF glyph (muted gray).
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
                if cell.symbol() == "\u{f204}" && cell.fg == Color::Gray {
                    saw_gray_off = true;
                }
            }
        }
        assert!(saw_green_on, "expected green+bold ON Nerd Font switch");
        assert!(saw_gray_off, "expected muted gray OFF Nerd Font switch");

        // Verify right-capped selected row and split-edge leaders on unselected rows.
        let win = app.settings.window_rect;
        let selected_row_rect = app
            .settings
            .row_rects
            .iter()
            .find(|(idx, _)| *idx == app.settings.selected_row)
            .expect("selected row rect")
            .1;
        let cap_cell = &buf[(selected_row_rect.right() - 1, selected_row_rect.y)];
        assert_eq!(cap_cell.symbol(), "\u{e0b4}");
        assert_eq!(cap_cell.fg, Color::DarkGray);
        assert_eq!(cap_cell.bg, Color::Reset);

        // Selected row must not contain dimmed dot leaders; unselected form row must contain '·'.
        let sel_row_text: String = (selected_row_rect.x..selected_row_rect.right())
            .map(|x| buf[(x, selected_row_rect.y)].symbol())
            .collect();
        assert!(!sel_row_text.contains('·'));

        let unsel_row_rect = app
            .settings
            .row_rects
            .iter()
            .find(|(idx, _)| *idx == row_index(&SettingsRow::GlobalBold))
            .expect("GlobalBold rect")
            .1;
        let unsel_row_text: String = (unsel_row_rect.x..unsel_row_rect.right())
            .map(|x| buf[(x, unsel_row_rect.y)].symbol())
            .collect();
        assert!(unsel_row_text.contains("Global Bold"));
        assert!(!unsel_row_text.contains("Global Bold:"));
        assert!(unsel_row_text.contains('·'));

        // Selecting ActionClose renders a tight rounded-capped Cyan pill inside DarkGray row.
        app.settings.selected_row = row_index(&SettingsRow::ActionClose);
        let rows = build_settings_rows();
        app.settings
            .ensure_visible(app.settings.last_visible_rows, rows.len());
        terminal
            .draw(|frame| {
                let area = frame.area();
                render_settings_window(frame, &mut app, area);
            })
            .expect("draw settings with ActionClose selected");
        let buf2 = terminal.backend().buffer();
        let close_action_rect = app
            .settings
            .row_rects
            .iter()
            .find(|(idx, _)| *idx == row_index(&SettingsRow::ActionClose))
            .expect("ActionClose rect")
            .1;
        let close_action_text: String = (close_action_rect.x..close_action_rect.right())
            .map(|x| buf2[(x, close_action_rect.y)].symbol())
            .collect();
        assert!(close_action_text.contains("\u{e0b6}\u{00d7} Close\u{e0b4}"));
        assert!(!close_action_text.contains("( \u{00d7} Close )"));
        assert!(win.width > 0);
    }
}
