//! Responsive multi-column live-preview Widget Gallery with search, categories, and scrolling.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::config::{Config, GlobalConfig, LineConfig, PaddingSpec, WidgetInstance, widget_ids};
use crate::render::{RenderEngine, RenderOptions};
use crate::tui::app::{TextCapture, WorkbenchApp, WorkbenchSection};
use crate::tui::interaction::{ActiveItem, HoverTarget};
use crate::tui::render_bridge::rendered_line_to_ratatui_line;
use crate::tui::style::{rounded_block, rounded_block_plain, soft_pill_spans, soft_pill_width};
use crate::widgets::{MockScenario, WidgetCategory, WidgetDescriptor, WidgetRegistry};

const TILE_HEIGHT: u16 = 3;

/// Short chip label for each [`WidgetCategory`] so all 8 category filters fit cleanly.
#[must_use]
pub const fn category_chip_label(category: WidgetCategory) -> &'static str {
    match category {
        WidgetCategory::AgentRuntime => "Agent",
        WidgetCategory::ModesControl => "Modes",
        WidgetCategory::SessionIdentity => "Session",
        WidgetCategory::WorkspaceHost => "Host",
        WidgetCategory::ModelContext => "Model",
        WidgetCategory::UsageBudget => "Budget",
        WidgetCategory::GitVcs => "Git",
        WidgetCategory::LayoutComposition => "Layout",
    }
}

/// Interactive state and frame hit-test geometry for the Widget Gallery.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GalleryState {
    /// Active case-insensitive search string (`/`).
    pub search_query: String,
    /// Optional [`WidgetCategory`] filter (`None` = All).
    pub category_filter: Option<WidgetCategory>,
    /// Zero-based selected tile index within the filtered descriptor list.
    pub selected_index: usize,
    /// First visible grid row offset.
    pub scroll_row: usize,
    /// Hit-test rect for the `/` search bar row.
    pub search_bar_rect: Rect,
    /// Hit-test rects for category filter chips (`None` = All).
    pub category_rects: Vec<(Option<WidgetCategory>, Rect)>,
    /// Hit-test rects for currently visible widget tiles `(widget_type, Rect)`.
    pub tile_rects: Vec<(String, Rect)>,
    /// Most recent grid column count from layout.
    pub last_columns: usize,
    /// Most recent visible row capacity.
    pub last_visible_rows: usize,
    /// Total row count for the current filtered items.
    pub total_rows: usize,
}

impl GalleryState {
    /// Returns the filtered widget descriptors matching `search_query` and `category_filter`.
    #[must_use]
    pub fn filtered(&self, registry: &WidgetRegistry) -> Vec<&'static WidgetDescriptor> {
        filtered_descriptors(registry, &self.search_query, self.category_filter)
    }

    /// Returns the currently selected widget ID in the filtered gallery, if any.
    #[must_use]
    pub fn selected_widget_id(&self, registry: &WidgetRegistry) -> Option<String> {
        let items = self.filtered(registry);
        let idx = self.selected_index.min(items.len().saturating_sub(1));
        items.get(idx).map(|d| d.id.to_owned())
    }

    /// Selects the tile matching `widget_type` inside the current filtered list, returning `true`
    /// if found.
    pub fn select_by_id(&mut self, registry: &WidgetRegistry, widget_type: &str) -> bool {
        let items = self.filtered(registry);
        if let Some(pos) = items.iter().position(|d| d.id == widget_type) {
            self.selected_index = pos;
            self.ensure_visible(self.last_columns.max(1), self.last_visible_rows.max(1));
            true
        } else {
            false
        }
    }

    /// Clamps `selected_index` and `scroll_row` to valid bounds for `total_items`.
    pub fn clamp(&mut self, total_items: usize, columns: usize, visible_rows: usize) {
        let cols = columns.max(1);
        let vis = visible_rows.max(1);
        self.last_columns = cols;
        self.last_visible_rows = vis;
        self.total_rows = if total_items == 0 {
            0
        } else {
            total_items.div_ceil(cols)
        };

        if total_items == 0 {
            self.selected_index = 0;
            self.scroll_row = 0;
            return;
        }
        if self.selected_index >= total_items {
            self.selected_index = total_items - 1;
        }
        let max_scroll = self.total_rows.saturating_sub(vis);
        if self.scroll_row > max_scroll {
            self.scroll_row = max_scroll;
        }
    }

    /// Ensures `selected_index` is visible inside `[scroll_row, scroll_row + visible_rows)`.
    pub fn ensure_visible(&mut self, columns: usize, visible_rows: usize) {
        let cols = columns.max(1);
        let vis = visible_rows.max(1);
        let row = self.selected_index / cols;
        if row < self.scroll_row {
            self.scroll_row = row;
        } else if row >= self.scroll_row + vis {
            self.scroll_row = row + 1 - vis;
        }
    }

    /// Moves 2D grid selection by `(delta_col, delta_row)` and auto-scrolls into view.
    pub fn move_selection(
        &mut self,
        delta_col: isize,
        delta_row: isize,
        total_items: usize,
        columns: usize,
        visible_rows: usize,
    ) {
        if total_items == 0 {
            self.clamp(0, columns, visible_rows);
            return;
        }
        let cols = columns.max(1);
        let vis = visible_rows.max(1);
        self.clamp(total_items, cols, vis);

        let cur = self.selected_index;
        let cur_row = cur / cols;
        let cur_col = cur % cols;

        let next = if delta_col != 0 {
            if delta_col > 0 {
                cur.saturating_add(delta_col.unsigned_abs())
                    .min(total_items - 1)
            } else {
                cur.saturating_sub(delta_col.unsigned_abs())
            }
        } else if delta_row != 0 {
            let max_row = (total_items - 1) / cols;
            let target_row = if delta_row > 0 {
                cur_row
                    .saturating_add(delta_row.unsigned_abs())
                    .min(max_row)
            } else {
                cur_row.saturating_sub(delta_row.unsigned_abs())
            };
            (target_row * cols + cur_col).min(total_items - 1)
        } else {
            cur
        };

        self.selected_index = next;
        self.ensure_visible(cols, vis);
    }

    /// Jumps selection to the first tile (`g` / `Home`).
    pub fn jump_top(&mut self) {
        self.selected_index = 0;
        self.scroll_row = 0;
    }

    /// Jumps selection to the last tile (`G` / `End`).
    pub fn jump_bottom(&mut self, total_items: usize, columns: usize, visible_rows: usize) {
        if total_items == 0 {
            self.clamp(0, columns, visible_rows);
            return;
        }
        self.selected_index = total_items - 1;
        self.clamp(total_items, columns, visible_rows);
        self.ensure_visible(columns.max(1), visible_rows.max(1));
    }

    /// Scrolls the gallery viewport vertically by `delta_rows` without losing valid bounds.
    pub fn scroll_by(
        &mut self,
        delta_rows: isize,
        total_items: usize,
        columns: usize,
        visible_rows: usize,
    ) {
        let cols = columns.max(1);
        let vis = visible_rows.max(1);
        self.clamp(total_items, cols, vis);
        let max_scroll = self.total_rows.saturating_sub(vis);
        if delta_rows > 0 {
            self.scroll_row = self
                .scroll_row
                .saturating_add(delta_rows.unsigned_abs())
                .min(max_scroll);
        } else if delta_rows < 0 {
            self.scroll_row = self.scroll_row.saturating_sub(delta_rows.unsigned_abs());
        }
    }

    /// Cycles `category_filter`: `None` -> each `WidgetCategory` -> `None`.
    pub fn cycle_category(&mut self) {
        self.category_filter = match self.category_filter {
            None => Some(WidgetCategory::ALL[0]),
            Some(cur) => {
                let idx = WidgetCategory::ALL
                    .iter()
                    .position(|&c| c == cur)
                    .unwrap_or(0);
                if idx + 1 < WidgetCategory::ALL.len() {
                    Some(WidgetCategory::ALL[idx + 1])
                } else {
                    None
                }
            }
        };
        self.selected_index = 0;
        self.scroll_row = 0;
    }

    /// Sets `category_filter` explicitly and resets selection to the top of the filtered grid.
    pub fn set_category(&mut self, category: Option<WidgetCategory>) {
        self.category_filter = category;
        self.selected_index = 0;
        self.scroll_row = 0;
    }

    /// Hit-tests `category_rects` at `(col, row)`, returning `Some(filter)` when a chip matched.
    #[must_use]
    pub fn hit_test_category(&self, col: u16, row: u16) -> Option<Option<WidgetCategory>> {
        self.category_rects
            .iter()
            .find(|(_, r)| {
                r.width > 0
                    && r.height > 0
                    && col >= r.x
                    && col < r.right()
                    && row >= r.y
                    && row < r.bottom()
            })
            .map(|(cat, _)| *cat)
    }

    /// Hit-tests `tile_rects` at `(col, row)`, returning the widget type ID if hit.
    #[must_use]
    pub fn hit_test_tile(&self, col: u16, row: u16) -> Option<String> {
        self.tile_rects
            .iter()
            .find(|(_, r)| {
                r.width > 0
                    && r.height > 0
                    && col >= r.x
                    && col < r.right()
                    && row >= r.y
                    && row < r.bottom()
            })
            .map(|(id, _)| id.clone())
    }
}

/// Filters `registry` descriptors by optional `category` and case-insensitive substring/fuzzy
/// `query` over `id`, `display_name`, `description`, and `keywords`.
#[must_use]
pub fn filtered_descriptors(
    registry: &WidgetRegistry,
    query: &str,
    category: Option<WidgetCategory>,
) -> Vec<&'static WidgetDescriptor> {
    let base: Vec<&'static WidgetDescriptor> = match category {
        Some(cat) => registry.by_category(cat),
        None => registry.all_descriptors(),
    };

    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return base;
    }

    let compact_needle: String = needle
        .chars()
        .filter(|ch| !ch.is_ascii_whitespace() && *ch != '_' && *ch != '-')
        .collect();

    base.into_iter()
        .filter(|desc| {
            let id_lc = desc.id.to_ascii_lowercase();
            let name_lc = desc.display_name.to_ascii_lowercase();
            let desc_lc = desc.description.to_ascii_lowercase();
            let substring_hit = id_lc.contains(&needle)
                || name_lc.contains(&needle)
                || desc_lc.contains(&needle)
                || desc
                    .keywords
                    .iter()
                    .any(|kw| kw.to_ascii_lowercase().contains(&needle));
            if substring_hit {
                return true;
            }
            !compact_needle.is_empty() && is_subsequence(&compact_needle, &id_lc)
        })
        .collect()
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut chars = needle.chars();
    let Some(mut cur) = chars.next() else {
        return true;
    };
    for h in haystack.chars() {
        if h == cur {
            match chars.next() {
                Some(next) => cur = next,
                None => return true,
            }
        }
    }
    false
}

/// Renders a single widget preview line through Wave 6's [`RenderEngine`] against `scenario`.
#[must_use]
pub fn render_widget_tile_preview(
    engine: &RenderEngine,
    globals: &GlobalConfig,
    scenario: MockScenario,
    render_options: &RenderOptions,
    widget_type: &str,
    width: usize,
) -> Line<'static> {
    if widget_type == widget_ids::FLEX_SPACER {
        return Line::from(Span::styled(
            "<---> flex spacer",
            Style::default().fg(Color::DarkGray),
        ));
    }
    if widget_type == widget_ids::SEPARATOR {
        let sep = globals.default_separator.as_deref().unwrap_or(" | ");
        return Line::from(Span::styled(
            format!("sep: {:?}", sep),
            Style::default().fg(Color::Gray),
        ));
    }

    let mut tile_globals = globals.clone();
    tile_globals.default_padding = PaddingSpec::uniform(0);
    let cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![WidgetInstance::new(widget_type)],
            ..LineConfig::default()
        }],
        globals: tile_globals,
        ..Config::default()
    };
    let ctx = scenario.build_context();
    let opts = render_options.clone().with_terminal_width(width.max(4));
    let rendered = engine.render_status_line(&cfg, &ctx, &opts);
    let level = opts.resolve_color_level(&cfg.globals);

    match rendered.lines.first() {
        Some(line) if !line.plain.is_empty() => rendered_line_to_ratatui_line(line, level),
        _ => Line::from(Span::styled(
            format!("(hidden in {})", scenario.display_name()),
            Style::default().fg(Color::DarkGray),
        )),
    }
}

/// Renders the Widget Gallery (search bar, category chips, and multi-column live tiles) inside
/// `area`, updating `app.gallery` hit-test rects and scroll bounds.
pub fn render_gallery(frame: &mut Frame<'_>, app: &mut WorkbenchApp, area: Rect, columns: usize) {
    app.gallery.tile_rects.clear();
    app.gallery.category_rects.clear();
    app.gallery.search_bar_rect = Rect::default();

    if area.width < 4 || area.height < 3 {
        return;
    }

    let search_rect = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: 1,
    };
    app.gallery.search_bar_rect = search_rect;
    render_search_bar(frame, app, search_rect);

    let cat_rect = Rect {
        x: area.x,
        y: area.y.saturating_add(1),
        width: area.width,
        height: 1,
    };
    render_category_bar(frame, app, cat_rect);

    let grid_y = area.y.saturating_add(2);
    let grid_h = area.bottom().saturating_sub(grid_y);
    if grid_h == 0 {
        return;
    }
    let grid_area = Rect {
        x: area.x,
        y: grid_y,
        width: area.width,
        height: grid_h,
    };

    let cols = columns.max(1);
    let descriptors = app.gallery.filtered(&app.registry);
    let total_items = descriptors.len();
    let row_h = if grid_area.height >= TILE_HEIGHT {
        TILE_HEIGHT
    } else {
        1
    };
    let visible_rows = usize::from(grid_area.height / row_h).max(1);
    app.gallery.clamp(total_items, cols, visible_rows);

    if descriptors.is_empty() {
        let empty_msg = Paragraph::new(Line::from(Span::styled(
            "No widgets match search/category filter (press '/' or click All to reset)",
            Style::default().fg(Color::DarkGray),
        )));
        frame.render_widget(empty_msg, grid_area);
        return;
    }

    let col_w = grid_area.width / u16::try_from(cols).unwrap_or(1).max(1);
    let extra_w = grid_area.width % u16::try_from(cols).unwrap_or(1).max(1);
    let start_row = app.gallery.scroll_row;
    let end_row = (start_row + visible_rows).min(app.gallery.total_rows);
    let gallery_focused = app.focused_section == WorkbenchSection::MainPane;
    let hover_feedback = app.prefs().hover_feedback;
    let icons = app.icons();

    for vis_row_idx in 0..(end_row - start_row) {
        let grid_row = start_row + vis_row_idx;
        let y = grid_area
            .y
            .saturating_add(u16::try_from(vis_row_idx).unwrap_or(0) * row_h);
        if y >= grid_area.bottom() {
            break;
        }
        let h = row_h.min(grid_area.bottom().saturating_sub(y));

        let mut x = grid_area.x;
        for col_idx in 0..cols {
            let item_idx = grid_row * cols + col_idx;
            let w = col_w + u16::from(col_idx < usize::from(extra_w));
            if item_idx >= total_items {
                break;
            }
            let tile_rect = Rect {
                x,
                y,
                width: w,
                height: h,
            };
            x = x.saturating_add(w);

            let desc = descriptors[item_idx];
            app.gallery.tile_rects.push((desc.id.to_owned(), tile_rect));

            let is_selected = item_idx == app.gallery.selected_index;
            let is_active = matches!(
                &app.interaction.active,
                Some(ActiveItem::GalleryWidget { widget_type }) if widget_type == desc.id
            );
            let is_hovered = hover_feedback
                && matches!(
                    &app.interaction.hover,
                    HoverTarget::GalleryTile { widget_type } if widget_type == desc.id
                );

            let preview_w = usize::from(w.saturating_sub(2)).max(4);
            let preview_line = render_widget_tile_preview(
                &app.render_engine,
                &app.config.globals,
                app.mock_scenario,
                &app.render_options,
                desc.id,
                preview_w,
            );

            if h >= TILE_HEIGHT {
                let border_style = if is_active {
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD)
                } else if is_selected && gallery_focused {
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else if is_selected || is_hovered {
                    Style::default().fg(Color::White)
                } else {
                    Style::default().fg(Color::DarkGray)
                };

                let base_title = format!(" {} \u{00b7} {} ", item_idx + 1, desc.display_name);
                let block = if is_active {
                    let mut title_spans = vec![Span::styled(base_title, border_style)];
                    title_spans.extend(soft_pill_spans(
                        "ACTIVE",
                        Color::Black,
                        Color::Green,
                        true,
                        true,
                        icons,
                    ));
                    title_spans.push(Span::raw(" "));
                    rounded_block_plain(border_style).title(Line::from(title_spans))
                } else {
                    rounded_block(base_title, border_style)
                };
                frame.render_widget(Paragraph::new(preview_line).block(block), tile_rect);
            } else {
                let prefix_style = if is_active {
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD)
                } else if is_selected {
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Gray)
                };
                let mut spans = vec![Span::styled(
                    format!("{} \u{00b7} {}: ", item_idx + 1, desc.display_name),
                    prefix_style,
                )];
                spans.extend(preview_line.spans);
                frame.render_widget(Paragraph::new(Line::from(spans)), tile_rect);
            }
        }
    }
}

fn render_search_bar(frame: &mut Frame<'_>, app: &WorkbenchApp, area: Rect) {
    let icons = app.icons();
    let capturing = app.text_capture == TextCapture::GallerySearch;
    let total = app.registry.len();
    let matched = app.gallery.filtered(&app.registry).len();

    let label_style = if capturing {
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Cyan)
    };
    let query_span = if capturing {
        Span::styled(
            format!("{}_", app.gallery.search_query),
            Style::default()
                .fg(Color::White)
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
    } else if app.gallery.search_query.is_empty() {
        Span::styled(
            "(press / to search widgets)",
            Style::default().fg(Color::DarkGray),
        )
    } else {
        Span::styled(
            app.gallery.search_query.clone(),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
    };

    let search_prefix = format!("{} Search (/): ", icons.search);

    let line = Line::from(vec![
        Span::styled(search_prefix, label_style),
        query_span,
        Span::styled(
            format!("  ({matched}/{total})"),
            Style::default().fg(Color::DarkGray),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn render_category_bar(frame: &mut Frame<'_>, app: &mut WorkbenchApp, area: Rect) {
    let icons = app.icons();
    let mut spans = Vec::new();
    let mut cursor_x = area.x;
    let right = area.right();

    let mut chips: Vec<(Option<WidgetCategory>, &str)> = Vec::with_capacity(9);
    chips.push((None, "All"));
    for &cat in WidgetCategory::ALL {
        chips.push((Some(cat), category_chip_label(cat)));
    }

    for (idx, (cat, label)) in chips.into_iter().enumerate() {
        if idx > 0 {
            if cursor_x >= right {
                break;
            }
            spans.push(Span::raw(" "));
            cursor_x = cursor_x.saturating_add(1);
        }
        let active = app.gallery.category_filter == cat;
        let pill_label = if active {
            format!("\u{25cf} {label}")
        } else {
            label.to_owned()
        };
        let chip_w = soft_pill_width(&pill_label, false, icons);
        if cursor_x >= right {
            break;
        }
        let avail = chip_w.min(right.saturating_sub(cursor_x));
        app.gallery.category_rects.push((
            cat,
            Rect {
                x: cursor_x,
                y: area.y,
                width: avail,
                height: u16::from(avail > 0),
            },
        ));
        cursor_x = cursor_x.saturating_add(chip_w);

        let (fg, bg, bold) = if active {
            (Color::Black, Color::Cyan, true)
        } else {
            (Color::Gray, Color::Reset, false)
        };
        spans.extend(soft_pill_spans(&pill_label, fg, bg, bold, active, icons));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigStatus;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn search_and_category_filtering_matches_git_and_fuzzy_queries() {
        let registry = WidgetRegistry::with_builtins();

        let all = filtered_descriptors(&registry, "", None);
        assert_eq!(all.len(), 33);

        let git_by_query = filtered_descriptors(&registry, "git", None);
        assert_eq!(git_by_query.len(), 5);
        assert!(git_by_query.iter().all(|d| d.id.starts_with("git_")));

        let git_by_category = filtered_descriptors(&registry, "", Some(WidgetCategory::GitVcs));
        assert_eq!(git_by_category.len(), 5);
        assert!(
            git_by_category
                .iter()
                .all(|d| d.category == WidgetCategory::GitVcs)
        );

        let fuzzy = filtered_descriptors(&registry, "ctxw", None);
        assert!(fuzzy.iter().any(|d| d.id == widget_ids::CONTEXT_WINDOW));
    }

    #[test]
    fn gallery_tile_preview_updates_with_mock_scenario() {
        let engine = RenderEngine::with_builtins();
        let globals = GlobalConfig::default();
        let opts = RenderOptions::default();

        let working = render_widget_tile_preview(
            &engine,
            &globals,
            MockScenario::Working,
            &opts,
            widget_ids::AGENT_STATE,
            30,
        );
        let error = render_widget_tile_preview(
            &engine,
            &globals,
            MockScenario::Error,
            &opts,
            widget_ids::AGENT_STATE,
            30,
        );
        let working_text: String = working.spans.iter().map(|s| s.content.as_ref()).collect();
        let error_text: String = error.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(working_text.contains("WORKING"));
        assert!(error_text.contains("ERROR"));
        assert_ne!(working_text, error_text);
    }

    #[test]
    fn gallery_grid_navigation_and_scrolling_honor_column_counts() {
        let mut gallery = GalleryState::default();
        // 33 items, 3 columns -> 11 rows; 2 visible rows.
        gallery.move_selection(1, 0, 33, 3, 2);
        assert_eq!(gallery.selected_index, 1);
        gallery.move_selection(0, 1, 33, 3, 2);
        assert_eq!(gallery.selected_index, 4);
        assert_eq!(gallery.scroll_row, 0);

        // Moving down again scrolls viewport to row 2 -> scroll_row = 1.
        gallery.move_selection(0, 1, 33, 3, 2);
        assert_eq!(gallery.selected_index, 7);
        assert_eq!(gallery.scroll_row, 1);

        gallery.jump_bottom(33, 3, 2);
        assert_eq!(gallery.selected_index, 32);
        assert_eq!(gallery.scroll_row, 9);

        gallery.jump_top();
        assert_eq!(gallery.selected_index, 0);
        assert_eq!(gallery.scroll_row, 0);

        gallery.scroll_by(3, 33, 3, 2);
        assert_eq!(gallery.scroll_row, 3);
    }

    #[test]
    fn gallery_render_populates_tile_and_category_hit_rects() {
        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        let mut terminal = Terminal::new(TestBackend::new(90, 20)).expect("terminal");
        terminal
            .draw(|f| render_gallery(f, &mut app, Rect::new(0, 0, 90, 20), 3))
            .expect("draw gallery");

        assert_eq!(app.gallery.category_rects.len(), 9);
        assert!(!app.gallery.tile_rects.is_empty());
        assert_eq!(app.gallery.tile_rects[0].0, widget_ids::AGENT_STATE);

        let buf = terminal.backend().buffer();
        let text: String = (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        // Search bar uses UTF-8 ⌕ prefix, category bar uses soft pills without [brackets],
        // and tiles use rounded borders (╭ 1 · Agent State ─╮).
        assert!(text.contains("⌕ Search (/):"));
        assert!(text.contains(" ● All "));
        assert!(text.contains(" Agent "));
        assert!(!text.contains("[All]"));
        assert!(!text.contains("[Agent]"));
        assert!(text.contains("╭ 1 · Agent State "));
        assert!(text.contains("╮"));
        assert!(text.contains("╰"));
        assert!(text.contains("╯"));

        // Verify category_rects match rendered soft pill bounds exactly.
        let (all_cat, all_rect) = app.gallery.category_rects[0];
        assert_eq!(all_cat, None);
        let all_rendered: String = (all_rect.x..all_rect.right())
            .map(|x| buf[(x, all_rect.y)].symbol())
            .collect();
        assert_eq!(all_rendered, " ● All ");
        assert_eq!(
            app.gallery.hit_test_category(all_rect.x, all_rect.y),
            Some(None)
        );

        let (agent_cat, agent_rect) = app.gallery.category_rects[1];
        assert_eq!(agent_cat, Some(WidgetCategory::AgentRuntime));
        let agent_rendered: String = (agent_rect.x..agent_rect.right())
            .map(|x| buf[(x, agent_rect.y)].symbol())
            .collect();
        assert_eq!(agent_rendered, " Agent ");
        assert_eq!(
            app.gallery
                .hit_test_category(agent_rect.right().saturating_sub(1), agent_rect.y),
            Some(Some(WidgetCategory::AgentRuntime))
        );
    }

    #[test]
    fn gallery_nerd_font_caps_active_category_and_active_tile_badge_with_same_widths() {
        use crate::config::NerdFontMode;
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.interaction.active = Some(ActiveItem::GalleryWidget {
            widget_type: widget_ids::AGENT_STATE.to_owned(),
        });

        app.config.globals.nerd_font = NerdFontMode::Off;
        let mut term_off = Terminal::new(TestBackend::new(90, 20)).expect("terminal");
        term_off
            .draw(|f| render_gallery(f, &mut app, Rect::new(0, 0, 90, 20), 3))
            .expect("draw gallery off");
        let off_rects = app.gallery.category_rects.clone();
        let off_text: String = (0..20)
            .map(|y| {
                (0..90)
                    .map(|x| term_off.backend().buffer()[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(off_text.contains(" ACTIVE "));
        assert!(!off_text.contains('\u{e0b6}'));
        assert!(!off_text.contains('\u{e0b4}'));

        app.config.globals.nerd_font = NerdFontMode::On;
        let mut term_on = Terminal::new(TestBackend::new(90, 20)).expect("terminal");
        term_on
            .draw(|f| render_gallery(f, &mut app, Rect::new(0, 0, 90, 20), 3))
            .expect("draw gallery on");
        let on_rects = app.gallery.category_rects.clone();
        assert_eq!(on_rects, off_rects);

        let buf = term_on.backend().buffer();
        let (all_cat, all_rect) = on_rects[0];
        assert_eq!(all_cat, None);
        let all_rendered: String = (all_rect.x..all_rect.right())
            .map(|x| buf[(x, all_rect.y)].symbol())
            .collect();
        assert_eq!(all_rendered, "\u{e0b6}\u{25cf} All\u{e0b4}");

        let (_, agent_rect) = on_rects[1];
        let agent_rendered: String = (agent_rect.x..agent_rect.right())
            .map(|x| buf[(x, agent_rect.y)].symbol())
            .collect();
        assert_eq!(agent_rendered, " Agent ");

        let on_text: String = (0..20)
            .map(|y| (0..90).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(on_text.contains("\u{e0b6}ACTIVE\u{e0b4}"));
    }
}
