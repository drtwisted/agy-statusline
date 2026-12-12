//! Responsive workbench breakpoint geometry and hit-target layout rects.

use ratatui::layout::Rect;

use crate::tui::app::{LineAction, WorkbenchTab};
use crate::widgets::MockScenario;

/// Minimum supported terminal width before the resize guard activates.
pub const MIN_VIEWPORT_WIDTH: u16 = 40;

/// Minimum supported terminal height before the resize guard activates.
pub const MIN_VIEWPORT_HEIGHT: u16 = 12;

/// Minimum inspector width enforced in [`LayoutMode::MediumSplit`] (`100..=149` cols).
pub const MEDIUM_SPLIT_MIN_INSPECTOR_WIDTH: u16 = 38;

/// Responsive layout mode derived from terminal dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LayoutMode {
    /// `>= 150` cols: 3-column Gallery (`62%`) + split Property Inspector (`38%`).
    WideSplit,
    /// `100..=149` cols: 2-column Gallery (`58%`) + split Property Inspector (`>= 38` cols).
    MediumSplit,
    /// `70..=99` cols: 2-column Gallery + on-demand overlay Property Inspector.
    NarrowOverlay,
    /// `40..=69` cols: 1-column Gallery + on-demand overlay Property Inspector.
    CompactOverlay,
    /// `< 40` cols or `< 12` rows: render clean resize guard prompt.
    #[default]
    TooSmall,
}

impl LayoutMode {
    /// Classifies `(width, height)` into its responsive [`LayoutMode`].
    #[must_use]
    pub const fn from_size(width: u16, height: u16) -> Self {
        if width < MIN_VIEWPORT_WIDTH || height < MIN_VIEWPORT_HEIGHT {
            Self::TooSmall
        } else if width >= 150 {
            Self::WideSplit
        } else if width >= 100 {
            Self::MediumSplit
        } else if width >= 70 {
            Self::NarrowOverlay
        } else {
            Self::CompactOverlay
        }
    }

    /// Number of gallery columns associated with this breakpoint.
    #[must_use]
    pub const fn gallery_columns(self) -> usize {
        match self {
            Self::WideSplit => 3,
            Self::MediumSplit | Self::NarrowOverlay => 2,
            Self::CompactOverlay => 1,
            Self::TooSmall => 0,
        }
    }

    /// Returns `true` when the Property Inspector is shown as a side-by-side split pane.
    #[must_use]
    pub const fn is_split(self) -> bool {
        matches!(self, Self::WideSplit | Self::MediumSplit)
    }

    /// Returns `true` when the Property Inspector renders as an on-demand overlay drawer.
    #[must_use]
    pub const fn uses_overlay_inspector(self) -> bool {
        matches!(self, Self::NarrowOverlay | Self::CompactOverlay)
    }

    /// Short human-readable label for status/placeholder chrome.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WideSplit => "Wide Split (3-col)",
            Self::MediumSplit => "Medium Split (2-col)",
            Self::NarrowOverlay => "Narrow Overlay (2-col)",
            Self::CompactOverlay => "Compact Overlay (1-col)",
            Self::TooSmall => "Too Small",
        }
    }
}

/// Non-overlapping layout geometry and hit-target rectangles for a single workbench frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkbenchLayout {
    /// Root terminal frame area.
    pub area: Rect,
    /// Resolved breakpoint mode.
    pub mode: LayoutMode,
    /// Gallery column count for `mode`.
    pub gallery_columns: usize,
    /// Top single-line Window Title live preview bar.
    pub title_bar: Rect,
    /// Top 2-row mode and mock scenario strip.
    pub top_strip: Rect,
    /// Row 1 of `top_strip` containing tabs and `[Settings]`.
    pub top_strip_row1: Rect,
    /// Row 2 of `top_strip` containing mock scenarios and dirty indicator.
    pub top_strip_row2: Rect,
    /// Clickable tab hit targets `(WorkbenchTab, Rect)`.
    pub tab_rects: Vec<(WorkbenchTab, Rect)>,
    /// Clickable `[Settings]` button rect.
    pub settings_button_rect: Rect,
    /// Clickable mock scenario hit targets `(MockScenario, Rect)`.
    pub mock_rects: Vec<(MockScenario, Rect)>,
    /// Optional 1-row `F8` degraded-config warning banner.
    pub degraded_banner: Option<Rect>,
    /// Middle workspace region between top chrome and bottom preview bar.
    pub middle_area: Rect,
    /// Primary middle pane (`[2]`) hosting the active tab / gallery body.
    pub main_pane: Rect,
    /// Property Inspector (`[3]`) pane (split right column or overlay drawer when open).
    pub inspector_pane: Option<Rect>,
    /// Bottom live status line preview region (`[4]`).
    pub bottom_bar: Rect,
    /// Top header/border row of `bottom_bar` hosting title and line actions.
    pub bottom_header: Rect,
    /// Clickable bottom line management buttons (`+Line`, `-Line`, `Clone`, `Clear`).
    pub line_action_rects: Vec<(LineAction, Rect)>,
    /// Inner content area of `bottom_bar` where rendered status lines appear.
    pub preview_inner: Rect,
    /// Individual rendered line row rectangles inside `preview_inner`.
    pub preview_line_rects: Vec<Rect>,
    /// Bottom 1-row shortcut footer bar.
    pub footer: Rect,
}

impl WorkbenchLayout {
    /// Computes deterministic, non-overlapping layout regions for `area`.
    #[must_use]
    pub fn compute(
        area: Rect,
        is_degraded: bool,
        inspector_overlay_open: bool,
        status_line_count: usize,
    ) -> Self {
        let mode = LayoutMode::from_size(area.width, area.height);
        if mode == LayoutMode::TooSmall {
            return Self {
                area,
                mode,
                gallery_columns: 0,
                ..Self::default()
            };
        }

        let title_bar = Rect {
            x: area.x,
            y: area.y,
            width: area.width,
            height: 1,
        };
        let top_strip = Rect {
            x: area.x,
            y: area.y.saturating_add(1),
            width: area.width,
            height: 2,
        };
        let top_strip_row1 = Rect {
            x: top_strip.x,
            y: top_strip.y,
            width: top_strip.width,
            height: 1,
        };
        let top_strip_row2 = Rect {
            x: top_strip.x,
            y: top_strip.y.saturating_add(1),
            width: top_strip.width,
            height: 1,
        };

        let banner_h = u16::from(is_degraded);
        let degraded_banner = is_degraded.then(|| Rect {
            x: area.x,
            y: area.y.saturating_add(3),
            width: area.width,
            height: 1,
        });

        let footer = Rect {
            x: area.x,
            y: area.bottom().saturating_sub(1),
            width: area.width,
            height: 1,
        };

        let work_y = area.y.saturating_add(3).saturating_add(banner_h);
        let work_h = footer.y.saturating_sub(work_y);

        // Keep at least 3 rows for middle_area and at least 3 rows (2 borders + 1 line) for bottom_bar.
        let max_bottom_h = work_h.saturating_sub(3).max(3);
        let desired_lines = u16::try_from(status_line_count.max(1)).unwrap_or(u16::MAX);
        let bottom_h = 2u16.saturating_add(desired_lines).min(max_bottom_h).max(3);
        let middle_h = work_h.saturating_sub(bottom_h);

        let middle_area = Rect {
            x: area.x,
            y: work_y,
            width: area.width,
            height: middle_h,
        };

        let bottom_bar = Rect {
            x: area.x,
            y: work_y.saturating_add(middle_h),
            width: area.width,
            height: bottom_h,
        };
        let bottom_header = Rect {
            x: bottom_bar.x,
            y: bottom_bar.y,
            width: bottom_bar.width,
            height: 1,
        };
        let preview_inner = Rect {
            x: bottom_bar.x.saturating_add(1),
            y: bottom_bar.y.saturating_add(1),
            width: bottom_bar.width.saturating_sub(2),
            height: bottom_bar.height.saturating_sub(2),
        };
        let preview_line_rects = (0..preview_inner.height)
            .map(|row| Rect {
                x: preview_inner.x,
                y: preview_inner.y.saturating_add(row),
                width: preview_inner.width,
                height: 1,
            })
            .collect();

        let (main_pane, inspector_pane) =
            compute_middle_panes(middle_area, mode, inspector_overlay_open);

        let (tab_rects, settings_button_rect) = compute_row1_hit_rects(top_strip_row1);
        let mock_rects = compute_row2_hit_rects(top_strip_row2);
        let line_action_rects = compute_line_action_rects(bottom_header);

        Self {
            area,
            mode,
            gallery_columns: mode.gallery_columns(),
            title_bar,
            top_strip,
            top_strip_row1,
            top_strip_row2,
            tab_rects,
            settings_button_rect,
            mock_rects,
            degraded_banner,
            middle_area,
            main_pane,
            inspector_pane,
            bottom_bar,
            bottom_header,
            line_action_rects,
            preview_inner,
            preview_line_rects,
            footer,
        }
    }

    /// Hit-tests `tab_rects` at `(col, row)`.
    #[must_use]
    pub fn hit_test_tab(&self, col: u16, row: u16) -> Option<WorkbenchTab> {
        self.tab_rects
            .iter()
            .find(|(_, r)| rect_contains(*r, col, row))
            .map(|(tab, _)| *tab)
    }

    /// Hit-tests `mock_rects` at `(col, row)`.
    #[must_use]
    pub fn hit_test_mock(&self, col: u16, row: u16) -> Option<MockScenario> {
        self.mock_rects
            .iter()
            .find(|(_, r)| rect_contains(*r, col, row))
            .map(|(scenario, _)| *scenario)
    }

    /// Hit-tests `line_action_rects` at `(col, row)`.
    #[must_use]
    pub fn hit_test_line_action(&self, col: u16, row: u16) -> Option<LineAction> {
        self.line_action_rects
            .iter()
            .find(|(_, r)| rect_contains(*r, col, row))
            .map(|(action, _)| *action)
    }
}

fn rect_contains(rect: Rect, col: u16, row: u16) -> bool {
    rect.width > 0
        && rect.height > 0
        && col >= rect.x
        && col < rect.right()
        && row >= rect.y
        && row < rect.bottom()
}

fn compute_middle_panes(
    middle_area: Rect,
    mode: LayoutMode,
    inspector_overlay_open: bool,
) -> (Rect, Option<Rect>) {
    match mode {
        LayoutMode::WideSplit => {
            let main_w =
                u16::try_from(u32::from(middle_area.width) * 62 / 100).unwrap_or(middle_area.width);
            let insp_w = middle_area.width.saturating_sub(main_w);
            let main = Rect {
                x: middle_area.x,
                y: middle_area.y,
                width: main_w,
                height: middle_area.height,
            };
            let insp = Rect {
                x: middle_area.x.saturating_add(main_w),
                y: middle_area.y,
                width: insp_w,
                height: middle_area.height,
            };
            (main, Some(insp))
        }
        LayoutMode::MediumSplit => {
            let raw_insp = u16::try_from(u32::from(middle_area.width) * 42 / 100)
                .unwrap_or(MEDIUM_SPLIT_MIN_INSPECTOR_WIDTH);
            let insp_w = raw_insp
                .max(MEDIUM_SPLIT_MIN_INSPECTOR_WIDTH)
                .min(middle_area.width.saturating_sub(1));
            let main_w = middle_area.width.saturating_sub(insp_w);
            let main = Rect {
                x: middle_area.x,
                y: middle_area.y,
                width: main_w,
                height: middle_area.height,
            };
            let insp = Rect {
                x: middle_area.x.saturating_add(main_w),
                y: middle_area.y,
                width: insp_w,
                height: middle_area.height,
            };
            (main, Some(insp))
        }
        LayoutMode::NarrowOverlay | LayoutMode::CompactOverlay => {
            let insp = inspector_overlay_open.then(|| {
                let desired = u16::try_from(u32::from(middle_area.width) * 75 / 100)
                    .unwrap_or(middle_area.width);
                let min_w = middle_area.width.min(34);
                let max_w = middle_area.width.min(56);
                let overlay_w = desired.clamp(min_w, max_w);
                Rect {
                    x: middle_area.right().saturating_sub(overlay_w),
                    y: middle_area.y,
                    width: overlay_w,
                    height: middle_area.height,
                }
            });
            (middle_area, insp)
        }
        LayoutMode::TooSmall => (Rect::default(), None),
    }
}

fn compute_row1_hit_rects(row: Rect) -> (Vec<(WorkbenchTab, Rect)>, Rect) {
    // Prefix "[1] " is 4 columns.
    let mut cursor = row.x.saturating_add(4);
    let right = row.right();
    let mut tabs = Vec::with_capacity(WorkbenchTab::ALL.len());

    for &tab in WorkbenchTab::ALL {
        let len = u16::try_from(tab.label().len().saturating_add(2)).unwrap_or(0);
        let available = right.saturating_sub(cursor);
        let width = len.min(available);
        tabs.push((
            tab,
            Rect {
                x: cursor,
                y: row.y,
                width,
                height: u16::from(width > 0),
            },
        ));
        cursor = cursor.saturating_add(len).saturating_add(1).min(right);
    }

    let settings_w = 10u16; // "[Settings]"
    let settings_x = if right.saturating_sub(cursor) >= settings_w.saturating_add(2) {
        right.saturating_sub(settings_w)
    } else {
        cursor
    };
    let settings_actual_w = settings_w.min(right.saturating_sub(settings_x));
    let settings_rect = Rect {
        x: settings_x,
        y: row.y,
        width: settings_actual_w,
        height: u16::from(settings_actual_w > 0),
    };

    (tabs, settings_rect)
}

fn compute_row2_hit_rects(row: Rect) -> Vec<(MockScenario, Rect)> {
    // Prefix "Mock: " is 6 columns.
    let mut cursor = row.x.saturating_add(6);
    let right = row.right();
    let mut mocks = Vec::with_capacity(MockScenario::ALL.len());

    for &scenario in MockScenario::ALL {
        let len = u16::try_from(scenario.display_name().len().saturating_add(2)).unwrap_or(0);
        let available = right.saturating_sub(cursor);
        let width = len.min(available);
        mocks.push((
            scenario,
            Rect {
                x: cursor,
                y: row.y,
                width,
                height: u16::from(width > 0),
            },
        ));
        cursor = cursor.saturating_add(len).saturating_add(1).min(right);
    }

    mocks
}

fn compute_line_action_rects(header: Rect) -> Vec<(LineAction, Rect)> {
    // Buttons: "[+Line] [-Line] [Clone] [Clear]" = 7 + 1 + 7 + 1 + 7 + 1 + 7 = 31 cols,
    // anchored 2 cols before the right border ("─┐").
    let total_buttons_w: u16 = 31;
    let right_margin: u16 = 2;
    let min_x = header.x.saturating_add(2);
    let buttons_start = header
        .right()
        .saturating_sub(total_buttons_w.saturating_add(right_margin))
        .max(min_x);
    let right_limit = header.right().saturating_sub(1);

    let mut cursor = buttons_start;
    let mut out = Vec::with_capacity(LineAction::ALL.len());
    for &action in LineAction::ALL {
        let len = u16::try_from(action.label().len().saturating_add(2)).unwrap_or(0);
        let available = right_limit.saturating_sub(cursor);
        let width = len.min(available);
        out.push((
            action,
            Rect {
                x: cursor,
                y: header.y,
                width,
                height: u16::from(width > 0),
            },
        ));
        cursor = cursor
            .saturating_add(len)
            .saturating_add(1)
            .min(right_limit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: Rect, b: Rect) -> bool {
        if a.width == 0 || a.height == 0 || b.width == 0 || b.height == 0 {
            return false;
        }
        a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
    }

    fn rect_within(inner: Rect, outer: Rect) -> bool {
        if inner.width == 0 || inner.height == 0 {
            return true;
        }
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.right() <= outer.right()
            && inner.bottom() <= outer.bottom()
    }

    #[test]
    fn breakpoints_cover_all_canonical_viewports_and_minimum_guard() {
        let wide = WorkbenchLayout::compute(Rect::new(0, 0, 160, 45), false, false, 1);
        assert_eq!(wide.mode, LayoutMode::WideSplit);
        assert_eq!(wide.gallery_columns, 3);
        assert!(wide.inspector_pane.is_some());
        assert_eq!(
            wide.main_pane.width + wide.inspector_pane.unwrap().width,
            160
        );

        let medium = WorkbenchLayout::compute(Rect::new(0, 0, 120, 35), false, false, 2);
        assert_eq!(medium.mode, LayoutMode::MediumSplit);
        assert_eq!(medium.gallery_columns, 2);
        let medium_insp = medium.inspector_pane.expect("medium has split inspector");
        assert!(medium_insp.width >= MEDIUM_SPLIT_MIN_INSPECTOR_WIDTH);
        assert_eq!(medium.main_pane.width + medium_insp.width, 120);

        let medium_edge = WorkbenchLayout::compute(Rect::new(0, 0, 100, 24), false, false, 1);
        assert_eq!(medium_edge.mode, LayoutMode::MediumSplit);
        assert!(medium_edge.inspector_pane.unwrap().width >= MEDIUM_SPLIT_MIN_INSPECTOR_WIDTH);

        let narrow_closed = WorkbenchLayout::compute(Rect::new(0, 0, 80, 24), false, false, 1);
        assert_eq!(narrow_closed.mode, LayoutMode::NarrowOverlay);
        assert_eq!(narrow_closed.gallery_columns, 2);
        assert_eq!(narrow_closed.main_pane.width, 80);
        assert!(narrow_closed.inspector_pane.is_none());

        let narrow_open = WorkbenchLayout::compute(Rect::new(0, 0, 80, 24), false, true, 1);
        assert_eq!(narrow_open.mode, LayoutMode::NarrowOverlay);
        assert!(narrow_open.inspector_pane.is_some());
        assert!(rect_within(
            narrow_open.inspector_pane.unwrap(),
            narrow_open.middle_area
        ));

        let compact = WorkbenchLayout::compute(Rect::new(0, 0, 60, 20), false, true, 1);
        assert_eq!(compact.mode, LayoutMode::CompactOverlay);
        assert_eq!(compact.gallery_columns, 1);
        assert_eq!(compact.main_pane.width, 60);
        assert!(rect_within(
            compact.inspector_pane.unwrap(),
            compact.middle_area
        ));

        let small = WorkbenchLayout::compute(Rect::new(0, 0, 36, 10), false, false, 1);
        assert_eq!(small.mode, LayoutMode::TooSmall);
        assert_eq!(small.gallery_columns, 0);

        // Edge minimum valid size with degraded banner and many lines must not panic or collapse middle.
        let min_valid = WorkbenchLayout::compute(Rect::new(0, 0, 40, 12), true, true, 8);
        assert_eq!(min_valid.mode, LayoutMode::CompactOverlay);
        assert!(min_valid.degraded_banner.is_some());
        assert!(min_valid.middle_area.height >= 3);
        assert!(min_valid.bottom_bar.height >= 3);
    }

    #[test]
    fn layout_regions_and_hit_targets_never_overlap_or_exceed_bounds() {
        let sizes = [(160, 45), (120, 35), (80, 24), (60, 20), (40, 12)];
        for (w, h) in sizes {
            for degraded in [false, true] {
                for overlay in [false, true] {
                    let area = Rect::new(0, 0, w, h);
                    let layout = WorkbenchLayout::compute(area, degraded, overlay, 3);

                    let mut bands = vec![
                        layout.title_bar,
                        layout.top_strip,
                        layout.middle_area,
                        layout.bottom_bar,
                        layout.footer,
                    ];
                    if let Some(banner) = layout.degraded_banner {
                        bands.push(banner);
                    }

                    for rect in &bands {
                        assert!(rect_within(*rect, area), "{rect:?} out of {area:?}");
                    }
                    for i in 0..bands.len() {
                        for j in (i + 1)..bands.len() {
                            assert!(
                                !rects_overlap(bands[i], bands[j]),
                                "overlap between {:?} and {:?} at {w}x{h}",
                                bands[i],
                                bands[j]
                            );
                        }
                    }

                    if layout.mode.is_split() {
                        let insp = layout.inspector_pane.unwrap();
                        assert!(!rects_overlap(layout.main_pane, insp));
                        assert!(rect_within(layout.main_pane, layout.middle_area));
                        assert!(rect_within(insp, layout.middle_area));
                    } else if let Some(insp) = layout.inspector_pane {
                        assert!(rect_within(insp, layout.middle_area));
                    }

                    // Tab + settings rects do not overlap each other and stay inside top_strip_row1.
                    let mut row1_rects: Vec<Rect> =
                        layout.tab_rects.iter().map(|(_, r)| *r).collect();
                    row1_rects.push(layout.settings_button_rect);
                    for r in &row1_rects {
                        assert!(rect_within(*r, layout.top_strip_row1));
                    }
                    for i in 0..row1_rects.len() {
                        for j in (i + 1)..row1_rects.len() {
                            assert!(!rects_overlap(row1_rects[i], row1_rects[j]));
                        }
                    }

                    // Mock rects do not overlap and stay inside top_strip_row2.
                    for i in 0..layout.mock_rects.len() {
                        assert!(rect_within(layout.mock_rects[i].1, layout.top_strip_row2));
                        for j in (i + 1)..layout.mock_rects.len() {
                            assert!(!rects_overlap(
                                layout.mock_rects[i].1,
                                layout.mock_rects[j].1
                            ));
                        }
                    }

                    // Line action rects do not overlap and stay inside bottom_header.
                    for i in 0..layout.line_action_rects.len() {
                        assert!(rect_within(
                            layout.line_action_rects[i].1,
                            layout.bottom_header
                        ));
                        for j in (i + 1)..layout.line_action_rects.len() {
                            assert!(!rects_overlap(
                                layout.line_action_rects[i].1,
                                layout.line_action_rects[j].1
                            ));
                        }
                    }
                }
            }
        }
    }
}
