//! Option A rounded Element Shape Picker modal for browsing and applying curated
//! [`CapShapeRecipe`] entries with live staged preview and exact mouse hit-testing.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::config::{
    CapShapeCategory, CapShapeRecipe, Config, builtin_cap_shapes, detect_cap_shape, find_cap_shape,
};
use crate::render::display_width_plain;
use crate::tui::app::WorkbenchApp;
use crate::tui::color_picker::compute_picker_modal_rect;
use crate::tui::icons::TuiIcons;
use crate::tui::interaction::rect_contains;
use crate::tui::style::{
    action_button_slot_spans, action_pill_span, rounded_block, section_divider_line,
    selected_row_line, semantic_switch_spans, soft_pill_spans_on_bg, split_form_row_line,
};

const CATEGORY_ORDER: [CapShapeCategory; 5] = [
    CapShapeCategory::StandaloneSolid,
    CapShapeCategory::SingleCutout,
    CapShapeCategory::ChainedPowerline,
    CapShapeCategory::Outline,
    CapShapeCategory::None,
];

/// Focused region within the Element Shape Picker modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ShapePickerFooterFocus {
    /// Navigating the grouped recipe list.
    #[default]
    List,
    /// Focusing the `( Apply )` footer button.
    Apply,
    /// Focusing the `( Cancel )` footer button.
    Cancel,
}

impl ShapePickerFooterFocus {
    /// Steps focus across the horizontal footer action buttons (`Apply` <-> `Cancel`).
    #[must_use]
    pub const fn step_footer(self, delta: isize) -> Self {
        match (self, delta >= 0) {
            (Self::List, true) | (Self::Cancel, _) => Self::Apply,
            (Self::List, false) | (Self::Apply, _) => Self::Cancel,
        }
    }
}

/// Single row inside the grouped Element Shape Picker modal list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShapePickerRow {
    /// Non-interactive hairline category section divider.
    SectionHeader(CapShapeCategory),
    /// Interactive curated recipe entry indexed into [`builtin_cap_shapes`].
    Recipe(usize),
}

impl ShapePickerRow {
    /// Returns `true` when this row can receive keyboard focus or mouse selection.
    #[must_use]
    pub const fn is_interactive(self) -> bool {
        matches!(self, Self::Recipe(_))
    }
}

/// Builds the deterministic 5-section grouped row list over [`builtin_cap_shapes`].
#[must_use]
pub fn build_shape_picker_rows() -> Vec<ShapePickerRow> {
    let recipes = builtin_cap_shapes();
    let mut rows = Vec::with_capacity(CATEGORY_ORDER.len() + recipes.len());
    for category in CATEGORY_ORDER {
        rows.push(ShapePickerRow::SectionHeader(category));
        for (idx, recipe) in recipes.iter().enumerate() {
            if recipe.category == category {
                rows.push(ShapePickerRow::Recipe(idx));
            }
        }
    }
    rows
}

/// Clickable geometry rectangles recorded during [`render_shape_picker_modal`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShapePickerLayoutRects {
    /// Outer modal frame rectangle.
    pub window_rect: Rect,
    /// Header `( × Close )` pill rectangle.
    pub close_button_rect: Rect,
    /// Visible interactive recipe row rectangles `(row_index, Rect)`.
    pub row_rects: Vec<(usize, Rect)>,
    /// Footer `Keep Spacing` switch row rectangle.
    pub keep_spacing_rect: Rect,
    /// Footer `( Apply )` button rectangle.
    pub apply_rect: Rect,
    /// Footer `( Cancel )` button rectangle.
    pub cancel_rect: Rect,
}

impl ShapePickerLayoutRects {
    /// Clears all hit rectangles before a new render pass.
    pub fn clear(&mut self) {
        self.window_rect = Rect::default();
        self.close_button_rect = Rect::default();
        self.row_rects.clear();
        self.keep_spacing_rect = Rect::default();
        self.apply_rect = Rect::default();
        self.cancel_rect = Rect::default();
    }

    /// Hit-tests visible interactive recipe rows at `(col, row)`.
    #[must_use]
    pub fn hit_test_row(&self, col: u16, row: u16) -> Option<usize> {
        self.row_rects
            .iter()
            .find(|(_, r)| rect_contains(*r, col, row))
            .map(|(idx, _)| *idx)
    }
}

/// Pure, deterministic state machine for the Option A rounded Element Shape Picker modal.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapePickerState {
    /// Whether the Element Shape Picker modal is currently open.
    pub open: bool,
    /// Focused row index in [`build_shape_picker_rows`] (always an interactive recipe row).
    pub selected_row: usize,
    /// Vertical scroll offset (first visible row index).
    pub scroll_offset: usize,
    /// Whether applying a recipe preserves existing `default_padding` and `default_separator`.
    pub keep_spacing: bool,
    /// Current keyboard focus region (`List`, `Apply`, or `Cancel`).
    pub footer_focus: ShapePickerFooterFocus,
    /// Ephemeral staged [`Config`] driving `[4] Live Preview` without mutating `app.config`.
    pub staged_preview: Option<Config>,
    /// Cached visible list row count from the most recent draw.
    pub last_visible_rows: usize,
    /// Last recipe row index clicked for deterministic double-click commit.
    pub last_clicked_row: Option<usize>,
    /// Clickable geometry rectangles from the most recent draw.
    pub layout_rects: ShapePickerLayoutRects,
}

impl Default for ShapePickerState {
    fn default() -> Self {
        Self {
            open: false,
            selected_row: 1,
            scroll_offset: 0,
            keep_spacing: false,
            footer_focus: ShapePickerFooterFocus::List,
            staged_preview: None,
            last_visible_rows: 1,
            last_clicked_row: None,
            layout_rects: ShapePickerLayoutRects::default(),
        }
    }
}

impl ShapePickerState {
    /// Opens the Element Shape Picker modal, pre-selecting `detected` (or `"pill"` when custom).
    pub fn open(&mut self, detected: Option<&CapShapeRecipe>) {
        let rows = build_shape_picker_rows();
        let target_id = detected
            .or_else(|| find_cap_shape("pill"))
            .map(|r| r.id)
            .unwrap_or("pill");
        let recipes = builtin_cap_shapes();
        let initial_row = rows
            .iter()
            .position(|row| {
                matches!(row, ShapePickerRow::Recipe(idx) if recipes.get(*idx).is_some_and(|r| r.id == target_id))
            })
            .or_else(|| rows.iter().position(|r| r.is_interactive()))
            .unwrap_or(0);

        self.open = true;
        self.selected_row = initial_row;
        self.scroll_offset = 0;
        self.keep_spacing = false;
        self.footer_focus = ShapePickerFooterFocus::List;
        self.staged_preview = None;
        self.last_clicked_row = None;
        self.layout_rects.clear();
    }

    /// Closes the modal and clears transient preview and hit-rect state.
    pub fn close(&mut self) {
        self.open = false;
        self.footer_focus = ShapePickerFooterFocus::List;
        self.staged_preview = None;
        self.last_clicked_row = None;
        self.layout_rects.clear();
    }

    /// Returns the currently highlighted [`CapShapeRecipe`], if valid.
    #[must_use]
    pub fn selected_recipe(&self) -> Option<&'static CapShapeRecipe> {
        let rows = build_shape_picker_rows();
        let recipes = builtin_cap_shapes();
        match rows.get(self.selected_row).copied() {
            Some(ShapePickerRow::Recipe(idx)) => recipes.get(idx),
            _ => None,
        }
    }

    /// Moves `selected_row` by `delta`, skipping section headers. Returns `true` if changed.
    pub fn move_selection(&mut self, delta: isize) -> bool {
        let rows = build_shape_picker_rows();
        if rows.is_empty() {
            self.selected_row = 0;
            self.scroll_offset = 0;
            return false;
        }

        let len = rows.len();
        let start = self.selected_row.min(len - 1);
        let mut next = if delta >= 0 {
            start.saturating_add(delta.unsigned_abs()).min(len - 1)
        } else {
            start.saturating_sub(delta.unsigned_abs())
        };

        if !rows[next].is_interactive() {
            let mut candidate = next;
            let mut found = None;
            if delta >= 0 {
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
                    rows.iter().position(|r| r.is_interactive()).unwrap_or(0)
                }
            });
        }

        let changed = next != self.selected_row;
        self.selected_row = next;
        self.footer_focus = ShapePickerFooterFocus::List;
        self.last_clicked_row = None;
        self.ensure_visible(self.last_visible_rows.max(1), len);
        if delta < 0
            && let Some(first) = rows.iter().position(|r| r.is_interactive())
            && self.selected_row == first
        {
            self.scroll_offset = 0;
        }
        changed
    }

    /// Jumps selection to the first interactive recipe row.
    pub fn jump_top(&mut self) -> bool {
        let rows = build_shape_picker_rows();
        let first = rows.iter().position(|r| r.is_interactive()).unwrap_or(0);
        let changed = first != self.selected_row;
        self.selected_row = first;
        self.scroll_offset = 0;
        self.footer_focus = ShapePickerFooterFocus::List;
        self.last_clicked_row = None;
        changed
    }

    /// Jumps selection to the last interactive recipe row.
    pub fn jump_bottom(&mut self) -> bool {
        let rows = build_shape_picker_rows();
        if rows.is_empty() {
            return false;
        }
        let last = rows
            .iter()
            .rposition(|r| r.is_interactive())
            .unwrap_or(rows.len() - 1);
        let changed = last != self.selected_row;
        self.selected_row = last;
        self.footer_focus = ShapePickerFooterFocus::List;
        self.last_clicked_row = None;
        self.ensure_visible(self.last_visible_rows.max(1), rows.len());
        changed
    }

    /// Selects a specific interactive row index in [`build_shape_picker_rows`].
    pub fn select_row(&mut self, row_idx: usize) -> bool {
        let rows = build_shape_picker_rows();
        let Some(row) = rows.get(row_idx).copied() else {
            return false;
        };
        if !row.is_interactive() {
            return false;
        }
        self.selected_row = row_idx;
        self.footer_focus = ShapePickerFooterFocus::List;
        self.ensure_visible(self.last_visible_rows.max(1), rows.len());
        true
    }

    /// Toggles `keep_spacing`.
    pub fn toggle_keep_spacing(&mut self) {
        self.keep_spacing = !self.keep_spacing;
    }

    /// Scrolls the recipe list viewport vertically by `delta_rows`.
    pub fn scroll_by(&mut self, delta_rows: isize) {
        let total_rows = build_shape_picker_rows().len();
        let max_scroll = total_rows.saturating_sub(self.last_visible_rows.max(1));
        if delta_rows > 0 {
            self.scroll_offset = self
                .scroll_offset
                .saturating_add(delta_rows.unsigned_abs())
                .min(max_scroll);
        } else if delta_rows < 0 {
            self.scroll_offset = self.scroll_offset.saturating_sub(delta_rows.unsigned_abs());
        }
    }

    /// Clamps `selected_row` and `scroll_offset` to valid bounds.
    pub fn clamp(&mut self, visible_rows: usize, total_rows: usize) {
        let vis = visible_rows.max(1);
        if total_rows == 0 {
            self.selected_row = 0;
            self.scroll_offset = 0;
            return;
        }
        if self.selected_row >= total_rows {
            self.selected_row = total_rows - 1;
        }
        let max_scroll = total_rows.saturating_sub(vis);
        if self.scroll_offset > max_scroll {
            self.scroll_offset = max_scroll;
        }
    }

    /// Keeps `selected_row` inside `[scroll_offset, scroll_offset + visible_rows)`.
    pub fn ensure_visible(&mut self, visible_rows: usize, total_rows: usize) {
        let vis = visible_rows.max(1);
        self.clamp(vis, total_rows);
        if total_rows == 0 {
            return;
        }
        if self.selected_row < self.scroll_offset {
            self.scroll_offset = self.selected_row;
        } else if self.selected_row >= self.scroll_offset + vis {
            self.scroll_offset = self.selected_row + 1 - vis;
        }
        let max_scroll = total_rows.saturating_sub(vis);
        if self.scroll_offset > max_scroll {
            self.scroll_offset = max_scroll;
        }
    }
}

/// Formats the preview snippet for `recipe` under `nerd_font` availability.
///
/// Always returns `recipe.nf_off_preview` (zero BMP PUA codepoints) when `nerd_font == false`.
#[must_use]
pub fn format_recipe_preview(recipe: &CapShapeRecipe, nerd_font: bool) -> String {
    if !nerd_font {
        return recipe.nf_off_preview.to_owned();
    }
    match (recipe.start_cap, recipe.end_cap) {
        (Some(start), Some(end)) => format!("{start}a{end} {start}b{end}"),
        (None, Some(end)) => format!(" a {end} b {end}"),
        (Some(start), None) => format!("{start}a {start}b"),
        (None, None) => recipe.nf_off_preview.to_owned(),
    }
}

/// Renders the Option A rounded Element Shape Picker modal and populates
/// `app.shape_picker.layout_rects` for exact mouse hit-testing across `160x45`..`40x12`.
pub fn render_shape_picker_modal(
    frame: &mut Frame<'_>,
    app: &mut WorkbenchApp,
    frame_area: Rect,
    middle_area: Rect,
) {
    if !app.shape_picker.open {
        return;
    }
    app.shape_picker.layout_rects.clear();

    let nerd_font = app.resolved_nerd_font();
    let icons = app.icons();
    let window_rect = compute_picker_modal_rect(frame_area, middle_area);
    if window_rect.width < 10 || window_rect.height < 6 {
        return;
    }
    app.shape_picker.layout_rects.window_rect = window_rect;

    frame.render_widget(Clear, window_rect);

    let rows = build_shape_picker_rows();
    let inner_h_est = usize::from(window_rect.height.saturating_sub(2)).max(1);
    let footer_h: u16 = if inner_h_est >= 4 { 2 } else { 1 };
    let list_h = window_rect
        .height
        .saturating_sub(2)
        .saturating_sub(footer_h);
    let vis_rows = usize::from(list_h).max(1);
    app.shape_picker.last_visible_rows = vis_rows;
    app.shape_picker.ensure_visible(vis_rows, rows.len());

    let title = if rows.len() > vis_rows {
        let start_disp = app
            .shape_picker
            .scroll_offset
            .min(rows.len().saturating_sub(1))
            + 1;
        let end_disp = (app.shape_picker.scroll_offset + vis_rows).min(rows.len());
        format!(" Element Shape ({start_disp}-{end_disp}/{}) ", rows.len())
    } else {
        " Element Shape ".to_owned()
    };

    let block = rounded_block(
        title,
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );
    let inner = block.inner(window_rect);
    frame.render_widget(block, window_rect);

    // Top-right soft pill `( × Close )` button on the modal border.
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
        app.shape_picker.layout_rects.close_button_rect = close_rect;
        frame.render_widget(Paragraph::new(close_span), close_rect);
    }

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let footer_y = inner.bottom().saturating_sub(footer_h);
    let list_rect = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: footer_y.saturating_sub(inner.y),
    };

    render_recipe_list(frame, app, list_rect, &rows, nerd_font, icons);

    let footer_rect = Rect {
        x: inner.x,
        y: footer_y,
        width: inner.width,
        height: footer_h,
    };
    render_picker_footer(frame, &mut app.shape_picker, footer_rect, icons);
}

fn render_recipe_list(
    frame: &mut Frame<'_>,
    app: &mut WorkbenchApp,
    area: Rect,
    rows: &[ShapePickerRow],
    nerd_font: bool,
    icons: TuiIcons,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let vis_rows = usize::from(area.height);
    app.shape_picker.last_visible_rows = vis_rows;
    app.shape_picker.clamp(vis_rows, rows.len());

    let active_id = detect_cap_shape(&app.config.globals).map(|r| r.id);
    let recipes = builtin_cap_shapes();
    let start = app.shape_picker.scroll_offset;
    let end = (start + vis_rows).min(rows.len());

    for (offset, row_idx) in (start..end).enumerate() {
        let row_y = area.y.saturating_add(u16::try_from(offset).unwrap_or(0));
        let row_rect = Rect {
            x: area.x,
            y: row_y,
            width: area.width,
            height: 1,
        };
        match rows[row_idx] {
            ShapePickerRow::SectionHeader(category) => {
                let divider = section_divider_line(category.label(), usize::from(area.width));
                frame.render_widget(Paragraph::new(divider), row_rect);
            }
            ShapePickerRow::Recipe(recipe_idx) => {
                app.shape_picker
                    .layout_rects
                    .row_rects
                    .push((row_idx, row_rect));
                let recipe = &recipes[recipe_idx];
                let selected = row_idx == app.shape_picker.selected_row;
                let is_active = active_id == Some(recipe.id);
                let prefix = icons.row_prefix(selected);
                let label_style = if selected {
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };

                let preview = format_recipe_preview(recipe, nerd_font);
                let mut control_spans = Vec::new();
                let show_active_pill = is_active
                    && usize::from(area.width)
                        >= display_width_plain(recipe.name) + display_width_plain(&preview) + 13;
                if show_active_pill {
                    control_spans.extend(soft_pill_spans_on_bg(
                        "Active",
                        Color::Black,
                        Color::Green,
                        true,
                        true,
                        selected.then_some(Color::DarkGray),
                        icons,
                    ));
                    control_spans.push(Span::raw(" "));
                }
                control_spans.push(Span::styled(
                    preview,
                    if selected {
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(Color::Cyan)
                    },
                ));

                let (line, _) = split_form_row_line(
                    prefix,
                    recipe.name,
                    label_style,
                    control_spans,
                    row_rect.width,
                    selected,
                    icons,
                );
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
    }
}

fn render_picker_footer(
    frame: &mut Frame<'_>,
    picker: &mut ShapePickerState,
    area: Rect,
    icons: TuiIcons,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    if area.height >= 2 {
        let switch_rect = Rect {
            x: area.x,
            y: area.y,
            width: area.width,
            height: 1,
        };
        picker.layout_rects.keep_spacing_rect = switch_rect;
        let label = if area.width >= 30 {
            "Keep Spacing (s)"
        } else {
            "Keep Spacing"
        };
        let (line, _) = split_form_row_line(
            "  ",
            label,
            Style::default().fg(Color::Gray),
            semantic_switch_spans(picker.keep_spacing, "On", "Off", icons),
            switch_rect.width,
            false,
            icons,
        );
        frame.render_widget(Paragraph::new(line), switch_rect);
    }

    let buttons_y = area.bottom().saturating_sub(1);
    let apply_label = "Apply";
    let cancel_label = "Cancel";
    let apply_w = u16::try_from(display_width_plain(apply_label).saturating_add(4)).unwrap_or(9);
    let cancel_w = u16::try_from(display_width_plain(cancel_label).saturating_add(4)).unwrap_or(10);
    let gap = 2u16;
    let total_w = apply_w.saturating_add(gap).saturating_add(cancel_w);
    let start_x = area
        .x
        .saturating_add(area.width.saturating_sub(total_w) / 2);

    let apply_rect = Rect {
        x: start_x,
        y: buttons_y,
        width: apply_w.min(area.right().saturating_sub(start_x)),
        height: 1,
    };
    picker.layout_rects.apply_rect = apply_rect;
    let apply_selected = picker.footer_focus == ShapePickerFooterFocus::Apply;
    let apply_spans = action_button_slot_spans(
        apply_label,
        apply_selected,
        Color::Green,
        true,
        Color::Black,
        Color::Green,
        None,
        true,
        icons,
    );
    frame.render_widget(Paragraph::new(Line::from(apply_spans)), apply_rect);

    let cancel_x = start_x.saturating_add(apply_w).saturating_add(gap);
    if cancel_x < area.right() {
        let cancel_rect = Rect {
            x: cancel_x,
            y: buttons_y,
            width: cancel_w.min(area.right().saturating_sub(cancel_x)),
            height: 1,
        };
        picker.layout_rects.cancel_rect = cancel_rect;
        let cancel_selected = picker.footer_focus == ShapePickerFooterFocus::Cancel;
        let cancel_spans = action_button_slot_spans(
            cancel_label,
            cancel_selected,
            Color::Gray,
            false,
            Color::Black,
            Color::Yellow,
            None,
            true,
            icons,
        );
        frame.render_widget(Paragraph::new(Line::from(cancel_spans)), cancel_rect);
    }
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::config::{ConfigStatus, NerdFontMode};
    use crate::render::RenderOptions;
    use crate::tui::layout::WorkbenchLayout;

    fn test_app(nerd_font: NerdFontMode) -> WorkbenchApp {
        let mut cfg = Config::default();
        cfg.globals.nerd_font = nerd_font;
        let mut app = WorkbenchApp::new(
            cfg,
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.welcome.open = false;
        app
    }

    fn buffer_text(buf: &ratatui::buffer::Buffer) -> String {
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn contains_bmp_pua(s: &str) -> bool {
        s.chars().any(|ch| matches!(ch, '\u{e000}'..='\u{f8ff}'))
    }

    #[test]
    fn build_shape_picker_rows_groups_all_17_recipes_into_5_sections() {
        let rows = build_shape_picker_rows();
        assert_eq!(rows.len(), 22);

        let headers: Vec<CapShapeCategory> = rows
            .iter()
            .filter_map(|r| match r {
                ShapePickerRow::SectionHeader(c) => Some(*c),
                ShapePickerRow::Recipe(_) => None,
            })
            .collect();
        assert_eq!(headers, CATEGORY_ORDER);

        let recipe_count = rows.iter().filter(|r| r.is_interactive()).count();
        assert_eq!(recipe_count, builtin_cap_shapes().len());
    }

    #[test]
    fn state_navigation_skips_section_headers_and_toggles_keep_spacing() {
        let mut state = ShapePickerState::default();
        state.open(find_cap_shape("pill"));
        assert!(state.open);
        assert_eq!(state.selected_recipe().map(|r| r.id), Some("pill"));
        assert!(!state.keep_spacing);

        // Open with None (custom) defaults to "pill".
        state.open(None);
        assert_eq!(state.selected_recipe().map(|r| r.id), Some("pill"));

        // Moving down crosses from StandaloneSolid (7 items) over SingleCutout header to "ribbon".
        for _ in 0..7 {
            assert!(state.move_selection(1));
        }
        assert_eq!(state.selected_recipe().map(|r| r.id), Some("ribbon"));

        // Jump bottom lands on "none", jump top returns to "pill".
        assert!(state.jump_bottom());
        assert_eq!(state.selected_recipe().map(|r| r.id), Some("none"));
        assert!(state.jump_top());
        assert_eq!(state.selected_recipe().map(|r| r.id), Some("pill"));

        state.toggle_keep_spacing();
        assert!(state.keep_spacing);
    }

    #[test]
    fn render_shape_picker_modal_option_a_chrome_and_nf_off_pua_free() {
        let mut app = test_app(NerdFontMode::Off);
        app.shape_picker.open(find_cap_shape("pill"));

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).expect("TestBackend");
        terminal
            .draw(|frame| {
                let layout = WorkbenchLayout::compute(frame.area(), false, false, 1);
                render_shape_picker_modal(frame, &mut app, frame.area(), layout.middle_area);
            })
            .expect("draw shape picker");

        let buf = terminal.backend().buffer();
        let text = buffer_text(buf);

        // Zero BMP PUA under Nerd Font Off.
        assert!(
            !contains_bmp_pua(&text),
            "Nerd Font Off Shape Picker must emit zero BMP PUA codepoints:\n{text}"
        );

        // Option A rounded corners and zero square-bracket modal buttons.
        let win = app.shape_picker.layout_rects.window_rect;
        assert_eq!(buf[(win.x, win.y)].symbol(), "╭");
        assert_eq!(buf[(win.right() - 1, win.y)].symbol(), "╮");
        assert_eq!(buf[(win.x, win.bottom() - 1)].symbol(), "╰");
        assert_eq!(buf[(win.right() - 1, win.bottom() - 1)].symbol(), "╯");
        assert!(text.contains("Element Shape"));
        assert!(text.contains("( \u{00d7} Close )"));
        assert!(text.contains("── Standalone Solids"));
        assert!(text.contains("Keep Spacing"));
        assert!(text.contains("( Apply )"));
        assert!(text.contains("( Cancel )"));
        assert!(!text.contains("[Apply]") && !text.contains("[Cancel]"));

        // Verify hit rects are populated and non-empty.
        assert!(app.shape_picker.layout_rects.close_button_rect.width > 0);
        assert!(app.shape_picker.layout_rects.keep_spacing_rect.width > 0);
        assert!(app.shape_picker.layout_rects.apply_rect.width > 0);
        assert!(app.shape_picker.layout_rects.cancel_rect.width > 0);
        assert!(!app.shape_picker.layout_rects.row_rects.is_empty());
    }

    #[test]
    fn render_shape_picker_modal_nerd_font_on_has_capped_active_pill_and_fixed_slot_buttons() {
        let mut app = test_app(NerdFontMode::On);
        let pill = find_cap_shape("pill").expect("pill");
        crate::config::apply_cap_shape(&mut app.config.globals, pill, false);
        app.shape_picker.open(Some(pill));

        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).expect("TestBackend");
        terminal
            .draw(|frame| {
                let layout = WorkbenchLayout::compute(frame.area(), false, false, 1);
                render_shape_picker_modal(frame, &mut app, frame.area(), layout.middle_area);
            })
            .expect("draw shape picker NF on");

        let buf = terminal.backend().buffer();
        let apply_rect_unsel = app.shape_picker.layout_rects.apply_rect;
        let cancel_rect_unsel = app.shape_picker.layout_rects.cancel_rect;

        // Selected row has right cap U+E0B4 and nested Active pill with cap_bg = DarkGray.
        let sel_rect = app
            .shape_picker
            .layout_rects
            .row_rects
            .iter()
            .find(|(idx, _)| *idx == app.shape_picker.selected_row)
            .expect("selected row rect")
            .1;
        assert_eq!(buf[(sel_rect.right() - 1, sel_rect.y)].symbol(), "\u{e0b4}");
        let sel_text: String = (sel_rect.x..sel_rect.right())
            .map(|x| buf[(x, sel_rect.y)].symbol())
            .collect();
        assert!(sel_text.contains("\u{e0b6}Active\u{e0b4}"));

        // Focusing Apply keeps exact same button slot rects (zero horizontal shift).
        app.shape_picker.footer_focus = ShapePickerFooterFocus::Apply;
        terminal
            .draw(|frame| {
                let layout = WorkbenchLayout::compute(frame.area(), false, false, 1);
                render_shape_picker_modal(frame, &mut app, frame.area(), layout.middle_area);
            })
            .expect("draw shape picker Apply focused");
        assert_eq!(app.shape_picker.layout_rects.apply_rect, apply_rect_unsel);
        assert_eq!(app.shape_picker.layout_rects.cancel_rect, cancel_rect_unsel);
        let buf2 = terminal.backend().buffer();
        let apply_text: String = (apply_rect_unsel.x..apply_rect_unsel.right())
            .map(|x| buf2[(x, apply_rect_unsel.y)].symbol())
            .collect();
        assert!(apply_text.contains("\u{e0b6}Apply\u{e0b4}"));
        assert!(!apply_text.contains("( Apply )"));
    }
}
