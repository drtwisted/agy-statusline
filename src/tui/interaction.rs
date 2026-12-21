//! Click-activate / hover-place-or-swap state machine, hit-testing, and opt-in drag-and-drop.

use ratatui::layout::Rect;

use crate::config::WidgetInstance;
use crate::render::RenderedLine;
use crate::tui::app::WorkbenchApp;
use crate::tui::inspector::InspectorTarget;

/// Element currently activated for placement, moving, or swapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveItem {
    /// A widget type selected from the Widget Gallery ready to place on a bar or title.
    GalleryWidget {
        /// Canonical widget type identifier.
        widget_type: String,
    },
    /// An existing widget on a status bar line.
    BarWidget {
        /// Zero-based line index inside `config.lines`.
        line_index: usize,
        /// Zero-based widget index inside `config.lines[line_index].widgets`.
        widget_index: usize,
    },
    /// An existing widget on `config.title.widgets`.
    TitleWidget {
        /// Zero-based widget index inside `config.title.widgets`.
        widget_index: usize,
    },
}

/// Target currently under the mouse pointer for hover feedback and scroll routing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum HoverTarget {
    /// Pointer is outside interactive targets or not yet tracked.
    #[default]
    None,
    /// Pointer hovers over an existing status bar widget.
    BarWidget {
        /// Zero-based line index.
        line_index: usize,
        /// Zero-based widget index.
        widget_index: usize,
    },
    /// Pointer hovers over an insertion gap or empty slot on a status bar line.
    BarSlot {
        /// Zero-based line index.
        line_index: usize,
        /// Insertion index inside `config.lines[line_index].widgets`.
        insert_index: usize,
    },
    /// Pointer hovers over an existing window title widget.
    TitleWidget {
        /// Zero-based widget index inside `config.title.widgets`.
        widget_index: usize,
    },
    /// Pointer hovers over an insertion gap or empty slot in the window title strip.
    TitleSlot {
        /// Insertion index inside `config.title.widgets`.
        insert_index: usize,
    },
    /// Pointer hovers over a Widget Gallery tile.
    GalleryTile {
        /// Canonical widget type identifier.
        widget_type: String,
    },
    /// Pointer hovers inside the Property Inspector pane.
    Inspector,
    /// Pointer hovers over top chrome or footer controls.
    Chrome,
}

/// Visual badge state rendered on a status bar or title widget cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellFeedback {
    /// Element is currently active for placement/swapping.
    Active,
    /// Hovering this element while another compatible element is active will swap them.
    Swap,
    /// Hovering this element while a gallery widget is active will insert after it.
    Place,
}

/// Hit-testable bounding span for a widget in the Window Title bar or Window Title strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleHitSpan {
    /// Zero-based index inside `config.title.widgets`.
    pub widget_index: usize,
    /// Widget type identifier.
    pub widget_type: String,
    /// Inclusive terminal column.
    pub start_col: u16,
    /// Exclusive terminal column.
    pub end_col: u16,
    /// Terminal row where this span is drawn.
    pub row: u16,
    /// `true` if the widget evaluated to hidden or empty under the active mock scenario.
    pub hidden: bool,
}

impl TitleHitSpan {
    /// Returns `true` when `(col, row)` falls within this title widget span.
    #[must_use]
    pub const fn contains(&self, col: u16, row: u16) -> bool {
        row == self.row && col >= self.start_col && col < self.end_col
    }
}

/// Result of hit-testing a single rendered status bar line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarHit {
    /// Pointer landed inside a visible widget's rendered span (including padding).
    Widget {
        /// Zero-based line index.
        line_index: usize,
        /// Zero-based widget index inside `config.lines[line_index].widgets`.
        widget_index: usize,
    },
    /// Pointer landed in a separator gap, flex gap, trailing space, or empty line.
    Slot {
        /// Zero-based line index.
        line_index: usize,
        /// Insertion index inside `config.lines[line_index].widgets`.
        insert_index: usize,
    },
}

/// Result of hit-testing the Window Title bar or interactive Title strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleHit {
    /// Pointer landed on an existing title widget.
    Widget {
        /// Zero-based index inside `config.title.widgets`.
        widget_index: usize,
    },
    /// Pointer landed in a separator gap or trailing space of the title strip.
    Slot {
        /// Insertion index inside `config.title.widgets`.
        insert_index: usize,
    },
}

/// Mutable mouse interaction state attached to [`WorkbenchApp`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InteractionState {
    /// Active item awaiting placement or swap target click.
    pub active: Option<ActiveItem>,
    /// Current hovered target updated on mouse move/drag.
    pub hover: HoverTarget,
    /// Most recent pointer coordinates `(column, row)`.
    pub pointer_pos: Option<(u16, u16)>,
    /// Candidate item captured on `Down(Left)` for opt-in drag-and-drop.
    pub drag_candidate: Option<ActiveItem>,
    /// `true` once a `Drag(Left)` moved while `_local.workbench.drag_and_drop` is enabled.
    pub dragging: bool,
}

impl InteractionState {
    /// Clears active placement/swap selection and any in-flight drag state.
    pub fn clear_active(&mut self) {
        self.active = None;
        self.drag_candidate = None;
        self.dragging = false;
    }

    /// Returns `true` if any element is currently active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Computes visual feedback (`Active` / `Swap` / `Place`) for a status bar widget.
    #[must_use]
    pub fn feedback_for_bar_widget(
        &self,
        line_index: usize,
        widget_index: usize,
        hover_feedback: bool,
    ) -> Option<CellFeedback> {
        if let Some(ActiveItem::BarWidget {
            line_index: a_l,
            widget_index: a_w,
        }) = self.active
            && a_l == line_index
            && a_w == widget_index
        {
            return Some(CellFeedback::Active);
        }

        if !hover_feedback {
            return None;
        }

        let hovered = matches!(
            self.hover,
            HoverTarget::BarWidget {
                line_index: h_l,
                widget_index: h_w,
            } if h_l == line_index && h_w == widget_index
        );
        if !hovered {
            return None;
        }

        match &self.active {
            Some(ActiveItem::BarWidget { .. }) => Some(CellFeedback::Swap),
            Some(ActiveItem::GalleryWidget { .. }) => Some(CellFeedback::Place),
            Some(ActiveItem::TitleWidget { .. }) | None => None,
        }
    }

    /// Returns the insertion index to preview `[PLACE]` on `line_index` when hovering a `BarSlot`.
    #[must_use]
    pub fn place_slot_for_line(&self, line_index: usize, hover_feedback: bool) -> Option<usize> {
        if !hover_feedback {
            return None;
        }
        let can_place = matches!(
            self.active,
            Some(ActiveItem::GalleryWidget { .. } | ActiveItem::BarWidget { .. })
        );
        if !can_place {
            return None;
        }
        match self.hover {
            HoverTarget::BarSlot {
                line_index: h_l,
                insert_index,
            } if h_l == line_index => Some(insert_index),
            _ => None,
        }
    }

    /// Computes visual feedback (`Active` / `Swap` / `Place`) for a Window Title widget.
    #[must_use]
    pub fn feedback_for_title_widget(
        &self,
        widget_index: usize,
        hover_feedback: bool,
    ) -> Option<CellFeedback> {
        if let Some(ActiveItem::TitleWidget { widget_index: a_w }) = self.active
            && a_w == widget_index
        {
            return Some(CellFeedback::Active);
        }

        if !hover_feedback {
            return None;
        }

        let hovered = matches!(
            self.hover,
            HoverTarget::TitleWidget { widget_index: h_w } if h_w == widget_index
        );
        if !hovered {
            return None;
        }

        match &self.active {
            Some(ActiveItem::TitleWidget { .. }) => Some(CellFeedback::Swap),
            Some(ActiveItem::GalleryWidget { .. }) => Some(CellFeedback::Place),
            Some(ActiveItem::BarWidget { .. }) | None => None,
        }
    }

    /// Returns the insertion index to preview `[PLACE]` on the title strip when hovering `TitleSlot`.
    #[must_use]
    pub fn place_slot_for_title(&self, hover_feedback: bool) -> Option<usize> {
        if !hover_feedback {
            return None;
        }
        let can_place = matches!(
            self.active,
            Some(ActiveItem::GalleryWidget { .. } | ActiveItem::TitleWidget { .. })
        );
        if !can_place {
            return None;
        }
        match self.hover {
            HoverTarget::TitleSlot { insert_index } => Some(insert_index),
            _ => None,
        }
    }
}

/// Returns `true` if `(col, row)` lies inside `rect`.
#[must_use]
pub const fn rect_contains(rect: Rect, col: u16, row: u16) -> bool {
    rect.width > 0
        && rect.height > 0
        && col >= rect.x
        && col < rect.right()
        && row >= rect.y
        && row < rect.bottom()
}

/// Hit-tests `rendered` at `col` inside `line_rect` using Wave 6's `RenderedLine::hit_test`
/// plus deterministic gap-slot insertion math.
#[must_use]
pub fn hit_test_bar_line(
    rendered: &RenderedLine,
    line_index: usize,
    line_rect: Rect,
    col: u16,
    widget_count: usize,
) -> Option<BarHit> {
    if line_rect.width == 0 || col < line_rect.x || col >= line_rect.right() {
        return None;
    }
    let rel_col = usize::from(col - line_rect.x);
    if let Some(span) = rendered.hit_test(rel_col) {
        return Some(BarHit::Widget {
            line_index,
            widget_index: span.widget_index,
        });
    }

    if rendered.widget_spans.is_empty() {
        return Some(BarHit::Slot {
            line_index,
            insert_index: 0,
        });
    }

    let last_before = rendered
        .widget_spans
        .iter()
        .enumerate()
        .rfind(|(_, span)| span.end_col <= rel_col);

    let insert_index = match last_before {
        None => 0,
        Some((pos, span)) => {
            if pos + 1 >= rendered.widget_spans.len() {
                widget_count
            } else {
                span.widget_index.saturating_add(1).min(widget_count)
            }
        }
    };

    Some(BarHit::Slot {
        line_index,
        insert_index,
    })
}

/// Hit-tests `spans` inside `strip_rect` at `(col, row)`.
#[must_use]
pub fn hit_test_title_spans(
    spans: &[TitleHitSpan],
    strip_rect: Rect,
    col: u16,
    row: u16,
    widget_count: usize,
) -> Option<TitleHit> {
    if !rect_contains(strip_rect, col, row) {
        return None;
    }

    for span in spans {
        if span.contains(col, row) {
            return Some(TitleHit::Widget {
                widget_index: span.widget_index,
            });
        }
    }

    if spans.is_empty() {
        return Some(TitleHit::Slot { insert_index: 0 });
    }

    let last_before = spans
        .iter()
        .enumerate()
        .rfind(|(_, span)| span.row < row || (span.row == row && span.end_col <= col));

    let insert_index = match last_before {
        None => 0,
        Some((pos, span)) => {
            if pos + 1 >= spans.len() {
                widget_count
            } else {
                span.widget_index.saturating_add(1).min(widget_count)
            }
        }
    };

    Some(TitleHit::Slot { insert_index })
}

/// Resolves the [`HoverTarget`] at `(col, row)` given the most recent layout and rendered state.
#[must_use]
pub fn resolve_hover_target(app: &WorkbenchApp, col: u16, row: u16) -> HoverTarget {
    let Some(layout) = app.last_layout.as_ref() else {
        return HoverTarget::None;
    };

    // Overlay Inspector sits above MainPane on narrow/compact viewports, so check it first!
    if let Some(insp_rect) = layout.inspector_pane
        && rect_contains(insp_rect, col, row)
    {
        return HoverTarget::Inspector;
    }

    // Bottom Status Line preview rows.
    for (line_idx, line_rect) in layout.preview_line_rects.iter().enumerate() {
        if rect_contains(*line_rect, col, row) {
            if line_idx < app.config.lines.len() {
                let widget_count = app.config.lines[line_idx].widgets.len();
                let rendered = app
                    .last_rendered_status
                    .lines
                    .get(line_idx)
                    .cloned()
                    .unwrap_or_else(|| RenderedLine::empty(line_idx));
                if let Some(hit) =
                    hit_test_bar_line(&rendered, line_idx, *line_rect, col, widget_count)
                {
                    return match hit {
                        BarHit::Widget {
                            line_index,
                            widget_index,
                        } => HoverTarget::BarWidget {
                            line_index,
                            widget_index,
                        },
                        BarHit::Slot {
                            line_index,
                            insert_index,
                        } => HoverTarget::BarSlot {
                            line_index,
                            insert_index,
                        },
                    };
                }
            }
            return HoverTarget::Chrome;
        }
    }

    // Interactive Title strip inside [Window Title] tab.
    if let Some(strip_rect) = app.title_strip_rect
        && let Some(hit) = hit_test_title_spans(
            &app.title_strip_spans,
            strip_rect,
            col,
            row,
            app.config.title.widgets.len(),
        )
    {
        return match hit {
            TitleHit::Widget { widget_index } => HoverTarget::TitleWidget { widget_index },
            TitleHit::Slot { insert_index } => HoverTarget::TitleSlot { insert_index },
        };
    }

    // Adaptive Window Title preview row inside [4] Live Preview.
    if let Some(title_rect) = layout.title_preview_rect {
        let title_value_rect = Rect {
            x: title_rect.x.saturating_add(7),
            y: title_rect.y,
            width: title_rect.width.saturating_sub(7),
            height: title_rect.height,
        };
        if let Some(hit) = hit_test_title_spans(
            &app.title_bar_spans,
            title_value_rect,
            col,
            row,
            app.config.title.widgets.len(),
        ) {
            return match hit {
                TitleHit::Widget { widget_index } => HoverTarget::TitleWidget { widget_index },
                TitleHit::Slot { insert_index } => HoverTarget::TitleSlot { insert_index },
            };
        }
    }

    // Gallery tiles inside MainPane.
    for (widget_type, tile_rect) in &app.gallery.tile_rects {
        if rect_contains(*tile_rect, col, row) {
            return HoverTarget::GalleryTile {
                widget_type: widget_type.clone(),
            };
        }
    }

    if rect_contains(layout.top_strip, col, row)
        || rect_contains(layout.bottom_header, col, row)
        || rect_contains(layout.footer, col, row)
    {
        return HoverTarget::Chrome;
    }

    HoverTarget::None
}

/// Inserts a widget instance from the Gallery (preserving any staged Inspector draft options)
/// into `config.lines[line_index].widgets` at `insert_index` via an undoable mutation.
pub fn place_gallery_widget_on_bar(
    app: &mut WorkbenchApp,
    widget_type: &str,
    line_index: usize,
    insert_index: usize,
) -> bool {
    let instance = staged_instance_for(app, widget_type);
    let mut final_idx = 0usize;
    let changed = app.mutate_config(|cfg| {
        if line_index >= cfg.lines.len() {
            return;
        }
        let target = &mut cfg.lines[line_index].widgets;
        let idx = insert_index.min(target.len());
        target.insert(idx, instance);
        final_idx = idx;
    });
    if changed {
        app.select_line(line_index);
        app.selected_bar_widget = Some((line_index, final_idx));
        app.inspector.target = Some(InspectorTarget::StatusLineWidget {
            line_index,
            widget_index: final_idx,
        });
        app.status_message = Some(format!(
            "Placed '{widget_type}' on line {} slot {}",
            line_index + 1,
            final_idx + 1
        ));
    }
    changed
}

/// Inserts a widget instance from the Gallery into `config.title.widgets` at `insert_index`.
pub fn place_gallery_widget_on_title(
    app: &mut WorkbenchApp,
    widget_type: &str,
    insert_index: usize,
) -> bool {
    let instance = staged_instance_for(app, widget_type);
    let mut final_idx = 0usize;
    let changed = app.mutate_config(|cfg| {
        let idx = insert_index.min(cfg.title.widgets.len());
        cfg.title.widgets.insert(idx, instance);
        final_idx = idx;
    });
    if changed {
        app.selected_title_widget = Some(final_idx);
        app.inspector.target = Some(InspectorTarget::TitleWidget {
            widget_index: final_idx,
        });
        app.status_message = Some(format!(
            "Placed '{widget_type}' in Window Title slot {}",
            final_idx + 1
        ));
    }
    changed
}

/// Moves a status bar widget from `(from_line, from_idx)` to `(to_line, insert_index)` via an
/// undoable mutation.
pub fn move_bar_widget(
    app: &mut WorkbenchApp,
    from_line: usize,
    from_idx: usize,
    to_line: usize,
    insert_index: usize,
) -> bool {
    let mut final_idx = 0usize;
    let changed = app.mutate_config(|cfg| {
        if from_line >= cfg.lines.len() || to_line >= cfg.lines.len() {
            return;
        }
        if from_idx >= cfg.lines[from_line].widgets.len() {
            return;
        }
        if from_line == to_line {
            let len = cfg.lines[from_line].widgets.len();
            let clamped = insert_index.min(len);
            if clamped == from_idx || clamped == from_idx + 1 {
                return;
            }
            let item = cfg.lines[from_line].widgets.remove(from_idx);
            let adj = if clamped > from_idx {
                clamped - 1
            } else {
                clamped
            };
            let dest = adj.min(cfg.lines[to_line].widgets.len());
            cfg.lines[to_line].widgets.insert(dest, item);
            final_idx = dest;
        } else {
            let item = cfg.lines[from_line].widgets.remove(from_idx);
            let dest = insert_index.min(cfg.lines[to_line].widgets.len());
            cfg.lines[to_line].widgets.insert(dest, item);
            final_idx = dest;
        }
    });
    if changed {
        app.select_line(to_line);
        app.selected_bar_widget = Some((to_line, final_idx));
        app.inspector.target = Some(InspectorTarget::StatusLineWidget {
            line_index: to_line,
            widget_index: final_idx,
        });
        app.status_message = Some(format!(
            "Moved widget to line {} slot {}",
            to_line + 1,
            final_idx + 1
        ));
    }
    changed
}

/// Swaps two status bar widgets `(a_line, a_idx)` and `(b_line, b_idx)` (same or different lines)
/// via an undoable mutation.
pub fn swap_bar_widgets(
    app: &mut WorkbenchApp,
    a_line: usize,
    a_idx: usize,
    b_line: usize,
    b_idx: usize,
) -> bool {
    if a_line == b_line && a_idx == b_idx {
        return false;
    }
    let changed = app.mutate_config(|cfg| {
        if a_line >= cfg.lines.len() || b_line >= cfg.lines.len() {
            return;
        }
        if a_idx >= cfg.lines[a_line].widgets.len() || b_idx >= cfg.lines[b_line].widgets.len() {
            return;
        }
        if a_line == b_line {
            cfg.lines[a_line].widgets.swap(a_idx, b_idx);
        } else if a_line < b_line {
            let (left, right) = cfg.lines.split_at_mut(b_line);
            std::mem::swap(
                &mut left[a_line].widgets[a_idx],
                &mut right[0].widgets[b_idx],
            );
        } else {
            let (left, right) = cfg.lines.split_at_mut(a_line);
            std::mem::swap(
                &mut left[b_line].widgets[b_idx],
                &mut right[0].widgets[a_idx],
            );
        }
    });
    if changed {
        app.select_line(b_line);
        app.selected_bar_widget = Some((b_line, b_idx));
        app.inspector.target = Some(InspectorTarget::StatusLineWidget {
            line_index: b_line,
            widget_index: b_idx,
        });
        app.status_message = Some("Swapped status line widgets".to_owned());
    }
    changed
}

/// Moves a Window Title widget from `from_idx` to `insert_index` via an undoable mutation.
pub fn move_title_widget(app: &mut WorkbenchApp, from_idx: usize, insert_index: usize) -> bool {
    let mut final_idx = 0usize;
    let changed = app.mutate_config(|cfg| {
        let len = cfg.title.widgets.len();
        if from_idx >= len {
            return;
        }
        let clamped = insert_index.min(len);
        if clamped == from_idx || clamped == from_idx + 1 {
            return;
        }
        let item = cfg.title.widgets.remove(from_idx);
        let adj = if clamped > from_idx {
            clamped - 1
        } else {
            clamped
        };
        let dest = adj.min(cfg.title.widgets.len());
        cfg.title.widgets.insert(dest, item);
        final_idx = dest;
    });
    if changed {
        app.selected_title_widget = Some(final_idx);
        app.inspector.target = Some(InspectorTarget::TitleWidget {
            widget_index: final_idx,
        });
        app.status_message = Some(format!(
            "Moved Window Title widget to slot {}",
            final_idx + 1
        ));
    }
    changed
}

/// Swaps two Window Title widgets via an undoable mutation.
pub fn swap_title_widgets(app: &mut WorkbenchApp, a_idx: usize, b_idx: usize) -> bool {
    if a_idx == b_idx {
        return false;
    }
    let changed = app.mutate_config(|cfg| {
        if a_idx >= cfg.title.widgets.len() || b_idx >= cfg.title.widgets.len() {
            return;
        }
        cfg.title.widgets.swap(a_idx, b_idx);
    });
    if changed {
        app.selected_title_widget = Some(b_idx);
        app.inspector.target = Some(InspectorTarget::TitleWidget {
            widget_index: b_idx,
        });
        app.status_message = Some("Swapped Window Title widgets".to_owned());
    }
    changed
}

/// Reorders a status bar widget left (`delta = -1`) or right (`delta = 1`) via an undoable
/// mutation, returning the new index when moved.
pub fn reorder_bar_widget_by_delta(
    app: &mut WorkbenchApp,
    line_index: usize,
    widget_index: usize,
    delta: isize,
) -> Option<usize> {
    let len = app.config.lines.get(line_index)?.widgets.len();
    if widget_index >= len || delta == 0 {
        return None;
    }
    let target_idx = widget_index.checked_add_signed(delta)?;
    if target_idx >= len {
        return None;
    }
    if swap_bar_widgets(app, line_index, widget_index, line_index, target_idx) {
        Some(target_idx)
    } else {
        None
    }
}

/// Reorders a Window Title widget left (`delta = -1`) or right (`delta = 1`) via an undoable
/// mutation, returning the new index when moved.
pub fn reorder_title_widget_by_delta(
    app: &mut WorkbenchApp,
    widget_index: usize,
    delta: isize,
) -> Option<usize> {
    let len = app.config.title.widgets.len();
    if widget_index >= len || delta == 0 {
        return None;
    }
    let target_idx = widget_index.checked_add_signed(delta)?;
    if target_idx >= len {
        return None;
    }
    if swap_title_widgets(app, widget_index, target_idx) {
        Some(target_idx)
    } else {
        None
    }
}

/// Duplicates a placed status bar widget at `widget_index + 1` via an undoable mutation,
/// advancing bar selection and Inspector focus to the new copy.
pub fn duplicate_bar_widget(
    app: &mut WorkbenchApp,
    line_index: usize,
    widget_index: usize,
) -> bool {
    let Some(cloned) = app
        .config
        .lines
        .get(line_index)
        .and_then(|line| line.widgets.get(widget_index))
        .cloned()
    else {
        return false;
    };
    let widget_type = cloned.widget_type.clone();
    let insert_idx = widget_index + 1;
    let changed = app.mutate_config(|cfg| {
        if let Some(line) = cfg.lines.get_mut(line_index)
            && widget_index < line.widgets.len()
        {
            line.widgets.insert(insert_idx, cloned);
        }
    });
    if changed {
        app.select_line(line_index);
        app.selected_bar_widget = Some((line_index, insert_idx));
        app.inspector.inspect_bar_widget(line_index, insert_idx);
        app.interaction.clear_active();
        app.status_message = Some(format!(
            "Duplicated '{widget_type}' to line {} slot {}",
            line_index + 1,
            insert_idx + 1
        ));
    }
    changed
}

/// Duplicates a placed Window Title widget at `widget_index + 1` via an undoable mutation,
/// advancing title selection and Inspector focus to the new copy.
pub fn duplicate_title_widget(app: &mut WorkbenchApp, widget_index: usize) -> bool {
    let Some(cloned) = app.config.title.widgets.get(widget_index).cloned() else {
        return false;
    };
    let widget_type = cloned.widget_type.clone();
    let insert_idx = widget_index + 1;
    let changed = app.mutate_config(|cfg| {
        if widget_index < cfg.title.widgets.len() {
            cfg.title.widgets.insert(insert_idx, cloned);
        }
    });
    if changed {
        app.selected_title_widget = Some(insert_idx);
        app.inspector.inspect_title_widget(insert_idx);
        app.interaction.clear_active();
        app.status_message = Some(format!(
            "Duplicated '{widget_type}' in Window Title slot {}",
            insert_idx + 1
        ));
    }
    changed
}

/// Removes a status bar widget via an undoable mutation.
pub fn remove_bar_widget(app: &mut WorkbenchApp, line_index: usize, widget_index: usize) -> bool {
    let changed = app.mutate_config(|cfg| {
        if let Some(line) = cfg.lines.get_mut(line_index)
            && widget_index < line.widgets.len()
        {
            line.widgets.remove(widget_index);
        }
    });
    if changed {
        let remaining = app
            .config
            .lines
            .get(line_index)
            .map_or(0, |l| l.widgets.len());
        if remaining == 0 {
            app.selected_bar_widget = None;
            app.inspector.target = app
                .gallery
                .selected_widget_id(&app.registry)
                .map(|id| InspectorTarget::GalleryWidget { widget_type: id });
        } else {
            let next_idx = widget_index.min(remaining - 1);
            app.selected_bar_widget = Some((line_index, next_idx));
            app.inspector.target = Some(InspectorTarget::StatusLineWidget {
                line_index,
                widget_index: next_idx,
            });
        }
        app.interaction.clear_active();
        app.status_message = Some("Removed widget from status line".to_owned());
    }
    changed
}

/// Removes a Window Title widget via an undoable mutation.
pub fn remove_title_widget(app: &mut WorkbenchApp, widget_index: usize) -> bool {
    let changed = app.mutate_config(|cfg| {
        if widget_index < cfg.title.widgets.len() {
            cfg.title.widgets.remove(widget_index);
        }
    });
    if changed {
        let remaining = app.config.title.widgets.len();
        if remaining == 0 {
            app.selected_title_widget = None;
            app.inspector.target = Some(InspectorTarget::TitleSettings);
        } else {
            let next_idx = widget_index.min(remaining - 1);
            app.selected_title_widget = Some(next_idx);
            app.inspector.target = Some(InspectorTarget::TitleWidget {
                widget_index: next_idx,
            });
        }
        app.interaction.clear_active();
        app.status_message = Some("Removed widget from Window Title".to_owned());
    }
    changed
}

/// Executes a click-activate or hover-place-or-swap transition on `target`.
pub fn execute_activation_or_target(app: &mut WorkbenchApp, target: &HoverTarget) -> bool {
    match (app.interaction.active.clone(), target) {
        // Re-clicking the active element deselects without mutating Config.
        (
            Some(ActiveItem::BarWidget {
                line_index: a_l,
                widget_index: a_w,
            }),
            HoverTarget::BarWidget {
                line_index: t_l,
                widget_index: t_w,
            },
        ) if a_l == *t_l && a_w == *t_w => {
            app.interaction.clear_active();
            app.status_message = Some("Deselected widget".to_owned());
            false
        }
        (
            Some(ActiveItem::TitleWidget { widget_index: a_w }),
            HoverTarget::TitleWidget { widget_index: t_w },
        ) if a_w == *t_w => {
            app.interaction.clear_active();
            app.status_message = Some("Deselected title widget".to_owned());
            false
        }
        (
            Some(ActiveItem::GalleryWidget { widget_type: a_id }),
            HoverTarget::GalleryTile { widget_type: t_id },
        ) if a_id == *t_id => {
            app.interaction.clear_active();
            app.status_message = Some("Deselected gallery widget".to_owned());
            false
        }

        // Active BarWidget -> target BarWidget (swap) or BarSlot (move).
        (
            Some(ActiveItem::BarWidget {
                line_index: from_l,
                widget_index: from_w,
            }),
            HoverTarget::BarWidget {
                line_index: to_l,
                widget_index: to_w,
            },
        ) => {
            let changed = swap_bar_widgets(app, from_l, from_w, *to_l, *to_w);
            app.interaction.clear_active();
            changed
        }
        (
            Some(ActiveItem::BarWidget {
                line_index: from_l,
                widget_index: from_w,
            }),
            HoverTarget::BarSlot {
                line_index: to_l,
                insert_index,
            },
        ) => {
            let changed = move_bar_widget(app, from_l, from_w, *to_l, *insert_index);
            app.interaction.clear_active();
            changed
        }

        // Active GalleryWidget -> target BarSlot / BarWidget / TitleSlot / TitleWidget.
        (
            Some(ActiveItem::GalleryWidget { widget_type }),
            HoverTarget::BarSlot {
                line_index,
                insert_index,
            },
        ) => {
            let changed =
                place_gallery_widget_on_bar(app, &widget_type, *line_index, *insert_index);
            app.interaction.clear_active();
            changed
        }
        (
            Some(ActiveItem::GalleryWidget { widget_type }),
            HoverTarget::BarWidget {
                line_index,
                widget_index,
            },
        ) => {
            let changed = place_gallery_widget_on_bar(
                app,
                &widget_type,
                *line_index,
                widget_index.saturating_add(1),
            );
            app.interaction.clear_active();
            changed
        }
        (
            Some(ActiveItem::GalleryWidget { widget_type }),
            HoverTarget::TitleSlot { insert_index },
        ) => {
            let changed = place_gallery_widget_on_title(app, &widget_type, *insert_index);
            app.interaction.clear_active();
            changed
        }
        (
            Some(ActiveItem::GalleryWidget { widget_type }),
            HoverTarget::TitleWidget { widget_index },
        ) => {
            let changed =
                place_gallery_widget_on_title(app, &widget_type, widget_index.saturating_add(1));
            app.interaction.clear_active();
            changed
        }

        // Active TitleWidget -> target TitleWidget (swap) or TitleSlot (move).
        (
            Some(ActiveItem::TitleWidget {
                widget_index: from_w,
            }),
            HoverTarget::TitleWidget { widget_index: to_w },
        ) => {
            let changed = swap_title_widgets(app, from_w, *to_w);
            app.interaction.clear_active();
            changed
        }
        (
            Some(ActiveItem::TitleWidget {
                widget_index: from_w,
            }),
            HoverTarget::TitleSlot { insert_index },
        ) => {
            let changed = move_title_widget(app, from_w, *insert_index);
            app.interaction.clear_active();
            changed
        }

        // Activating a new element (or switching active source to a clicked gallery tile / widget).
        (
            _,
            HoverTarget::BarWidget {
                line_index,
                widget_index,
            },
        ) => {
            app.select_line(*line_index);
            app.selected_bar_widget = Some((*line_index, *widget_index));
            app.inspector.inspect_bar_widget(*line_index, *widget_index);
            app.interaction.active = Some(ActiveItem::BarWidget {
                line_index: *line_index,
                widget_index: *widget_index,
            });
            app.interaction.drag_candidate = app.interaction.active.clone();
            app.interaction.dragging = false;
            if app
                .last_layout
                .as_ref()
                .is_some_and(|l| l.mode.uses_overlay_inspector())
            {
                app.inspector_overlay_open = true;
            }
            app.status_message = Some(
                "Active widget: click another widget to swap or a gap to place, Esc to cancel"
                    .to_owned(),
            );
            false
        }
        (_, HoverTarget::TitleWidget { widget_index }) => {
            app.selected_title_widget = Some(*widget_index);
            app.inspector.inspect_title_widget(*widget_index);
            app.interaction.active = Some(ActiveItem::TitleWidget {
                widget_index: *widget_index,
            });
            app.interaction.drag_candidate = app.interaction.active.clone();
            app.interaction.dragging = false;
            if app
                .last_layout
                .as_ref()
                .is_some_and(|l| l.mode.uses_overlay_inspector())
            {
                app.inspector_overlay_open = true;
            }
            app.status_message = Some(
                "Active title widget: click another to swap or a gap to place, Esc to cancel"
                    .to_owned(),
            );
            false
        }
        (_, HoverTarget::GalleryTile { widget_type }) => {
            app.gallery.select_by_id(&app.registry, widget_type);
            app.inspector.inspect_gallery_widget(widget_type.clone());
            app.interaction.active = Some(ActiveItem::GalleryWidget {
                widget_type: widget_type.clone(),
            });
            app.interaction.drag_candidate = app.interaction.active.clone();
            app.interaction.dragging = false;
            if app
                .last_layout
                .as_ref()
                .is_some_and(|l| l.mode.uses_overlay_inspector())
            {
                app.inspector_overlay_open = true;
            }
            app.status_message = Some(format!(
                "Active '{widget_type}': click a status line or title slot to place, Esc to cancel"
            ));
            false
        }
        (_, HoverTarget::BarSlot { line_index, .. }) => {
            app.select_line(*line_index);
            false
        }
        _ => false,
    }
}

/// Processes a `MouseEventKind::Moved` event, updating hovered target and pointer coordinates.
pub fn handle_mouse_move(app: &mut WorkbenchApp, col: u16, row: u16) {
    app.interaction.pointer_pos = Some((col, row));
    app.interaction.hover = resolve_hover_target(app, col, row);
    if app.active_tab == crate::tui::app::WorkbenchTab::Themes {
        crate::tui::themes::handle_themes_hover(app, col, row);
    }
}

/// Processes a `MouseEventKind::Drag(Left)` event; ignored unless `_local.workbench.drag_and_drop`
/// is `true`.
pub fn handle_mouse_drag(app: &mut WorkbenchApp, col: u16, row: u16) {
    app.interaction.pointer_pos = Some((col, row));
    if !app.prefs().drag_and_drop {
        return;
    }

    let hover = resolve_hover_target(app, col, row);
    app.interaction.hover = hover.clone();

    // Support synthetic Drag sequences that begin without a preceding Down event.
    if app.interaction.drag_candidate.is_none() && !app.interaction.dragging {
        let candidate = match &hover {
            HoverTarget::BarWidget {
                line_index,
                widget_index,
            } => Some(ActiveItem::BarWidget {
                line_index: *line_index,
                widget_index: *widget_index,
            }),
            HoverTarget::TitleWidget { widget_index } => Some(ActiveItem::TitleWidget {
                widget_index: *widget_index,
            }),
            HoverTarget::GalleryTile { widget_type } => Some(ActiveItem::GalleryWidget {
                widget_type: widget_type.clone(),
            }),
            _ => None,
        };
        if let Some(item) = candidate {
            app.interaction.drag_candidate = Some(item.clone());
            app.interaction.active = Some(item);
        }
    }

    if let Some(candidate) = &app.interaction.drag_candidate
        && !target_matches_active(candidate, &hover)
    {
        app.interaction.dragging = true;
    }
}

/// Processes a `MouseEventKind::Up(Left)` event; executes drag drop only when opted in and an
/// actual drag moved to a target.
pub fn handle_mouse_up(app: &mut WorkbenchApp, col: u16, row: u16) {
    app.interaction.pointer_pos = Some((col, row));
    let hover = resolve_hover_target(app, col, row);
    app.interaction.hover = hover.clone();

    if app.prefs().drag_and_drop && app.interaction.dragging {
        if let Some(candidate) = app.interaction.drag_candidate.take() {
            app.interaction.active = Some(candidate);
            let _ = execute_activation_or_target(app, &hover);
        }
        app.interaction.clear_active();
        return;
    }

    app.interaction.drag_candidate = None;
    app.interaction.dragging = false;
}

fn target_matches_active(active: &ActiveItem, target: &HoverTarget) -> bool {
    match (active, target) {
        (
            ActiveItem::BarWidget {
                line_index: a_l,
                widget_index: a_w,
            },
            HoverTarget::BarWidget {
                line_index: t_l,
                widget_index: t_w,
            },
        ) => a_l == t_l && a_w == t_w,
        (
            ActiveItem::TitleWidget { widget_index: a_w },
            HoverTarget::TitleWidget { widget_index: t_w },
        ) => a_w == t_w,
        (
            ActiveItem::GalleryWidget { widget_type: a_id },
            HoverTarget::GalleryTile { widget_type: t_id },
        ) => a_id == t_id,
        _ => false,
    }
}

fn staged_instance_for(app: &WorkbenchApp, widget_type: &str) -> WidgetInstance {
    if let Some(InspectorTarget::GalleryWidget {
        widget_type: inspected,
    }) = &app.inspector.target
        && inspected == widget_type
        && app.inspector.draft_widget.widget_type == widget_type
    {
        return app.inspector.draft_widget.clone();
    }
    WidgetInstance::new(widget_type)
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::config::{Config, ConfigStatus, widget_ids};
    use crate::render::style::ResolvedStyle;
    use crate::render::{RenderOptions, ResolvedColorLevel, StyledRun, WidgetHitSpan};
    use crate::tui::app::WorkbenchPrefs;
    use crate::tui::render_workbench_frame;

    fn sample_rendered_line() -> RenderedLine {
        let mut line = RenderedLine {
            line_index: 0,
            ansi: String::new(),
            plain: String::new(),
            display_width: 0,
            styled_runs: vec![
                StyledRun::from_style(" alpha ", ResolvedStyle::NONE, None, Some(0)),
                StyledRun::from_style(" | ", ResolvedStyle::NONE, None, None),
                StyledRun::from_style(" beta ", ResolvedStyle::NONE, None, Some(1)),
            ],
            widget_spans: vec![
                WidgetHitSpan {
                    line_index: 0,
                    widget_index: 0,
                    widget_id: None,
                    widget_type: "agent_state".to_owned(),
                    start_col: 0,
                    end_col: 0,
                    truncated: false,
                    merged_with_prev: false,
                },
                WidgetHitSpan {
                    line_index: 0,
                    widget_index: 1,
                    widget_id: None,
                    widget_type: "cwd".to_owned(),
                    start_col: 0,
                    end_col: 0,
                    truncated: false,
                    merged_with_prev: false,
                },
            ],
        };
        line.finalize(ResolvedColorLevel::Basic16);
        line
    }

    #[test]
    fn bar_line_hit_test_resolves_widgets_and_gap_insertion_slots() {
        let rendered = sample_rendered_line();
        // " alpha " -> [0, 7), " | " -> [7, 10), " beta " -> [10, 16)
        let rect = Rect::new(1, 20, 40, 1);

        assert_eq!(
            hit_test_bar_line(&rendered, 0, rect, 1, 2),
            Some(BarHit::Widget {
                line_index: 0,
                widget_index: 0,
            })
        );
        assert_eq!(
            hit_test_bar_line(&rendered, 0, rect, 8, 2),
            Some(BarHit::Slot {
                line_index: 0,
                insert_index: 1,
            })
        );
        assert_eq!(
            hit_test_bar_line(&rendered, 0, rect, 12, 2),
            Some(BarHit::Widget {
                line_index: 0,
                widget_index: 1,
            })
        );
        assert_eq!(
            hit_test_bar_line(&rendered, 0, rect, 25, 2),
            Some(BarHit::Slot {
                line_index: 0,
                insert_index: 2,
            })
        );

        let empty = RenderedLine::empty(0);
        assert_eq!(
            hit_test_bar_line(&empty, 0, rect, 5, 0),
            Some(BarHit::Slot {
                line_index: 0,
                insert_index: 0,
            })
        );
    }

    #[test]
    fn click_activate_hover_swap_place_and_deselect_work_with_undo() {
        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.welcome.open = false;
        let original_w0 = app.config.lines[0].widgets[0].widget_type.clone();
        let original_w2 = app.config.lines[0].widgets[2].widget_type.clone();

        // Activate widget 0.
        execute_activation_or_target(
            &mut app,
            &HoverTarget::BarWidget {
                line_index: 0,
                widget_index: 0,
            },
        );
        assert_eq!(
            app.interaction.active,
            Some(ActiveItem::BarWidget {
                line_index: 0,
                widget_index: 0,
            })
        );

        // Hover widget 2 -> Swap indicator.
        app.interaction.hover = HoverTarget::BarWidget {
            line_index: 0,
            widget_index: 2,
        };
        assert_eq!(
            app.interaction.feedback_for_bar_widget(0, 0, true),
            Some(CellFeedback::Active)
        );
        assert_eq!(
            app.interaction.feedback_for_bar_widget(0, 2, true),
            Some(CellFeedback::Swap)
        );

        // Click widget 2 -> executes swap with undo and clears active.
        assert!(execute_activation_or_target(
            &mut app,
            &HoverTarget::BarWidget {
                line_index: 0,
                widget_index: 2,
            },
        ));
        assert!(app.interaction.active.is_none());
        assert_eq!(app.config.lines[0].widgets[0].widget_type, original_w2);
        assert_eq!(app.config.lines[0].widgets[2].widget_type, original_w0);
        assert!(app.undo());
        assert_eq!(app.config.lines[0].widgets[0].widget_type, original_w0);
        assert_eq!(app.config.lines[0].widgets[2].widget_type, original_w2);

        // Activate gallery widget, hover empty slot, place, then undo.
        execute_activation_or_target(
            &mut app,
            &HoverTarget::GalleryTile {
                widget_type: widget_ids::MEMORY.to_owned(),
            },
        );
        app.interaction.hover = HoverTarget::BarSlot {
            line_index: 0,
            insert_index: 1,
        };
        assert_eq!(app.interaction.place_slot_for_line(0, true), Some(1));
        assert!(execute_activation_or_target(
            &mut app,
            &HoverTarget::BarSlot {
                line_index: 0,
                insert_index: 1,
            },
        ));
        assert_eq!(
            app.config.lines[0].widgets[1].widget_type,
            widget_ids::MEMORY
        );
        assert!(app.undo());

        // Self-click deselects without mutating Config.
        execute_activation_or_target(
            &mut app,
            &HoverTarget::BarWidget {
                line_index: 0,
                widget_index: 0,
            },
        );
        assert!(app.interaction.active.is_some());
        let undo_before = app.history.undo_len();
        assert!(!execute_activation_or_target(
            &mut app,
            &HoverTarget::BarWidget {
                line_index: 0,
                widget_index: 0,
            },
        ));
        assert!(app.interaction.active.is_none());
        assert_eq!(app.history.undo_len(), undo_before);
    }

    #[test]
    fn drag_and_drop_is_disabled_by_default_and_executes_only_when_opted_in() {
        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.welcome.open = false;
        let mut terminal = Terminal::new(TestBackend::new(120, 35)).expect("create terminal");
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw initial frame");

        let line_rect = app.last_layout.as_ref().unwrap().preview_line_rects[0];
        let span0 = app.last_rendered_status.lines[0].widget_spans[0].clone();
        let span2 = app.last_rendered_status.lines[0].widget_spans[2].clone();
        let col0 = line_rect.x + u16::try_from(span0.start_col).unwrap();
        let col2 = line_rect.x + u16::try_from(span2.start_col).unwrap();
        let row = line_rect.y;
        let orig_order: Vec<String> = app.config.lines[0]
            .widgets
            .iter()
            .map(|w| w.widget_type.clone())
            .collect();

        // Default drag_and_drop == false: Drag + Up leaves order unchanged.
        assert!(!app.prefs().drag_and_drop);
        handle_mouse_drag(&mut app, col0, row);
        handle_mouse_drag(&mut app, col2, row);
        handle_mouse_up(&mut app, col2, row);
        let after_default: Vec<String> = app.config.lines[0]
            .widgets
            .iter()
            .map(|w| w.widget_type.clone())
            .collect();
        assert_eq!(after_default, orig_order);

        // Opt in to drag_and_drop = true -> Drag + Up swaps span0 and span2 widgets.
        app.set_prefs(WorkbenchPrefs {
            drag_and_drop: true,
            ..WorkbenchPrefs::default()
        });
        handle_mouse_drag(&mut app, col0, row);
        handle_mouse_drag(&mut app, col2, row);
        handle_mouse_up(&mut app, col2, row);
        assert_eq!(
            app.config.lines[0].widgets[span0.widget_index].widget_type,
            orig_order[span2.widget_index]
        );
        assert_eq!(
            app.config.lines[0].widgets[span2.widget_index].widget_type,
            orig_order[span0.widget_index]
        );
    }
}
