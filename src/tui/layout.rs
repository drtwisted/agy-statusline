//! Responsive workbench breakpoint geometry and hit-target layout rects.

use ratatui::layout::Rect;

use crate::tui::app::{LineAction, PreviewDockMode, WorkbenchTab};
use crate::tui::icons::TuiIcons;
use crate::tui::style::soft_pill_width;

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
    /// Single-row `[1]` top navigation strip (`y = area.y, height = 1`).
    pub top_strip: Rect,
    /// Whether Nerd Font tab/`[Settings]` icon prefixes fit on `top_strip`.
    pub show_tab_icons: bool,
    /// Clickable tab hit targets `(WorkbenchTab, Rect)`.
    pub tab_rects: Vec<(WorkbenchTab, Rect)>,
    /// Clickable `[Settings]` button rect.
    pub settings_button_rect: Rect,
    /// Optional 1-row `F8` degraded-config warning banner (`y = area.y + 1`).
    pub degraded_banner: Option<Rect>,
    /// Middle workspace region between top chrome and bottom preview bar.
    pub middle_area: Rect,
    /// Primary middle pane (`[2]`) hosting the active tab / gallery body.
    pub main_pane: Rect,
    /// Property Inspector (`[3]`) pane (split right column or overlay drawer when open).
    pub inspector_pane: Option<Rect>,
    /// Bottom live preview dock region (`[4]`).
    pub bottom_bar: Rect,
    /// Top header/border row of `bottom_bar` hosting `[4]`, mock cycle controls, and line actions.
    pub bottom_header: Rect,
    /// Resolved `[4]` preview dock mode for this frame.
    pub preview_mode: PreviewDockMode,
    /// Whether the full `"Mock: "` prefix is reserved before `mock_prev_rect`.
    pub(crate) mock_has_prefix: bool,
    /// Clickable `<` previous-scenario button rect inside `bottom_header`.
    pub mock_prev_rect: Rect,
    /// Clickable scenario name pill rect inside `bottom_header`.
    pub mock_badge_rect: Rect,
    /// Clickable `>` next-scenario button rect inside `bottom_header`.
    pub mock_next_rect: Rect,
    /// Clickable session-only read-only Reference toggle pill rect inside `bottom_header`.
    pub ref_toggle_rect: Rect,
    /// Clickable session-only Edit / In-Use toggle pill rect inside `bottom_header` (`StatusLine` mode only).
    pub edit_mode_toggle_rect: Rect,
    /// Clickable bottom line management buttons (`+Line`, `-Line`, `Clone`, `Clear`).
    pub line_action_rects: Vec<(LineAction, Rect)>,
    /// Inner content area of `bottom_bar` where primary and optional reference rows appear.
    pub preview_inner: Rect,
    /// Clickable Window Title row inside `preview_inner` (only `PreviewDockMode::WindowTitle`).
    pub title_preview_rect: Option<Rect>,
    /// Optional 1-row hairline divider separating interactive and read-only reference previews.
    pub ref_divider_rect: Option<Rect>,
    /// Dimmed non-interactive reference preview row rectangles inside `preview_inner`.
    pub ref_preview_rects: Vec<Rect>,
    /// Individual rendered line row rectangles inside `preview_inner` (only `PreviewDockMode::StatusLine`).
    pub preview_line_rects: Vec<Rect>,
    /// Bottom 1-row shortcut footer bar.
    pub footer: Rect,
}

impl WorkbenchLayout {
    /// Computes deterministic, non-overlapping layout regions for `area` in default
    /// `StatusLine` mode with the read-only Reference row hidden.
    #[must_use]
    pub fn compute(
        area: Rect,
        is_degraded: bool,
        inspector_overlay_open: bool,
        status_line_count: usize,
    ) -> Self {
        Self::compute_for_frame(
            area,
            is_degraded,
            inspector_overlay_open,
            status_line_count,
            PreviewDockMode::StatusLine {
                show_title_ref: false,
                auto_ref: false,
            },
            false,
        )
    }

    /// Computes deterministic, non-overlapping layout regions for `area` with explicit control over
    /// `[4]` `PreviewDockMode` separation and Nerd Font top-bar icon prefixes.
    #[must_use]
    pub fn compute_for_frame(
        area: Rect,
        is_degraded: bool,
        inspector_overlay_open: bool,
        status_line_count: usize,
        preview_mode: PreviewDockMode,
        nerd_font: bool,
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

        let top_strip = Rect {
            x: area.x,
            y: area.y,
            width: area.width,
            height: 1,
        };

        let banner_h = u16::from(is_degraded);
        let degraded_banner = is_degraded.then(|| Rect {
            x: area.x,
            y: area.y.saturating_add(1),
            width: area.width,
            height: 1,
        });

        let footer = Rect {
            x: area.x,
            y: area.bottom().saturating_sub(1),
            width: area.width,
            height: 1,
        };

        let work_y = area.y.saturating_add(1).saturating_add(banner_h);
        let work_h = footer.y.saturating_sub(work_y);

        // Keep at least 3 rows for middle_area and at least 3 rows (2 borders + 1 row) for bottom_bar.
        let max_bottom_h = work_h.saturating_sub(3).max(3);
        let desired_lines = u16::try_from(status_line_count.max(1)).unwrap_or(u16::MAX);
        let (bottom_h, can_show_ref) = match preview_mode {
            PreviewDockMode::StatusLine { show_title_ref, .. } => {
                let can_ref = show_title_ref && max_bottom_h >= 5;
                let ref_rows = if can_ref { 2u16 } else { 0u16 };
                let h = 2u16
                    .saturating_add(ref_rows)
                    .saturating_add(desired_lines)
                    .min(max_bottom_h)
                    .max(3);
                (h, can_ref)
            }
            PreviewDockMode::WindowTitle { show_bar_ref } => {
                let can_ref = show_bar_ref && max_bottom_h >= 5;
                let ref_rows = if can_ref {
                    1u16.saturating_add(desired_lines)
                } else {
                    0u16
                };
                let h = 2u16
                    .saturating_add(1)
                    .saturating_add(ref_rows)
                    .min(max_bottom_h)
                    .max(3);
                (h, can_ref)
            }
        };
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

        let (title_preview_rect, ref_divider_rect, ref_preview_rects, preview_line_rects) =
            match preview_mode {
                PreviewDockMode::StatusLine { .. } => {
                    if can_show_ref && preview_inner.height >= 3 {
                        let ref_row = Rect {
                            x: preview_inner.x,
                            y: preview_inner.y,
                            width: preview_inner.width,
                            height: 1,
                        };
                        let div_row = Rect {
                            x: preview_inner.x,
                            y: preview_inner.y.saturating_add(1),
                            width: preview_inner.width,
                            height: 1,
                        };
                        let lines = (2..preview_inner.height)
                            .map(|row| Rect {
                                x: preview_inner.x,
                                y: preview_inner.y.saturating_add(row),
                                width: preview_inner.width,
                                height: 1,
                            })
                            .collect();
                        (None, Some(div_row), vec![ref_row], lines)
                    } else {
                        let lines = (0..preview_inner.height)
                            .map(|row| Rect {
                                x: preview_inner.x,
                                y: preview_inner.y.saturating_add(row),
                                width: preview_inner.width,
                                height: 1,
                            })
                            .collect();
                        (None, None, Vec::new(), lines)
                    }
                }
                PreviewDockMode::WindowTitle { .. } => {
                    let title_rect = (preview_inner.height >= 1).then_some(Rect {
                        x: preview_inner.x,
                        y: preview_inner.y,
                        width: preview_inner.width,
                        height: 1,
                    });
                    if can_show_ref && preview_inner.height >= 3 {
                        let div_row = Rect {
                            x: preview_inner.x,
                            y: preview_inner.y.saturating_add(1),
                            width: preview_inner.width,
                            height: 1,
                        };
                        let ref_rows = (2..preview_inner.height)
                            .map(|row| Rect {
                                x: preview_inner.x,
                                y: preview_inner.y.saturating_add(row),
                                width: preview_inner.width,
                                height: 1,
                            })
                            .collect();
                        (title_rect, Some(div_row), ref_rows, Vec::new())
                    } else {
                        (title_rect, None, Vec::new(), Vec::new())
                    }
                }
            };

        let (main_pane, inspector_pane) =
            compute_middle_panes(middle_area, mode, inspector_overlay_open);

        let show_tab_icons = nerd_font && top_strip.width >= 84;
        let (tab_rects, settings_button_rect) =
            compute_top_strip_hit_rects(top_strip, show_tab_icons);
        let line_action_rects = match preview_mode {
            PreviewDockMode::StatusLine { .. } => compute_line_action_rects(bottom_header),
            PreviewDockMode::WindowTitle { .. } => Vec::new(),
        };
        let (
            mock_has_prefix,
            mock_prev_rect,
            mock_badge_rect,
            mock_next_rect,
            ref_toggle_rect,
            edit_mode_toggle_rect,
        ) = compute_bottom_mock_and_ref_rects(bottom_header, &line_action_rects, preview_mode);

        Self {
            area,
            mode,
            gallery_columns: mode.gallery_columns(),
            top_strip,
            show_tab_icons,
            tab_rects,
            settings_button_rect,
            degraded_banner,
            middle_area,
            main_pane,
            inspector_pane,
            bottom_bar,
            bottom_header,
            preview_mode,
            mock_has_prefix,
            mock_prev_rect,
            mock_badge_rect,
            mock_next_rect,
            ref_toggle_rect,
            edit_mode_toggle_rect,
            line_action_rects,
            preview_inner,
            title_preview_rect,
            ref_divider_rect,
            ref_preview_rects,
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

    /// Hit-tests `mock_prev_rect`, `mock_next_rect`, and `mock_badge_rect` at `(col, row)`,
    /// returning `Some(-1)` for previous scenario and `Some(1)` for next scenario.
    #[must_use]
    pub fn hit_test_mock_delta(&self, col: u16, row: u16) -> Option<isize> {
        if rect_contains(self.mock_prev_rect, col, row) {
            Some(-1)
        } else if rect_contains(self.mock_next_rect, col, row)
            || rect_contains(self.mock_badge_rect, col, row)
        {
            Some(1)
        } else {
            None
        }
    }

    /// Hit-tests `ref_toggle_rect` at `(col, row)`.
    #[must_use]
    pub fn hit_test_ref_toggle(&self, col: u16, row: u16) -> bool {
        rect_contains(self.ref_toggle_rect, col, row)
    }

    /// Hit-tests `edit_mode_toggle_rect` at `(col, row)`.
    #[must_use]
    pub fn hit_test_edit_mode_toggle(&self, col: u16, row: u16) -> bool {
        rect_contains(self.edit_mode_toggle_rect, col, row)
    }

    /// Hit-tests `line_action_rects` at `(col, row)`.
    #[must_use]
    pub fn hit_test_line_action(&self, col: u16, row: u16) -> Option<LineAction> {
        self.line_action_rects
            .iter()
            .find(|(_, r)| rect_contains(*r, col, row))
            .map(|(action, _)| *action)
    }

    /// Returns the left-side `4` title segment rect inside `bottom_header`.
    #[must_use]
    pub(crate) fn bottom_header_title_rect(&self) -> Rect {
        let left_x = self.bottom_header.x.saturating_add(1);
        let first_btn_x = self
            .line_action_rects
            .first()
            .map_or(self.bottom_header.right().saturating_sub(1), |(_, r)| r.x);
        let fallback_end = if self.ref_toggle_rect.width > 0 {
            self.ref_toggle_rect.x
        } else if self.edit_mode_toggle_rect.width > 0 {
            self.edit_mode_toggle_rect.x
        } else {
            first_btn_x
        };
        let title_end_x = if self.mock_prev_rect.width == 0 {
            fallback_end
        } else if self.mock_has_prefix {
            self.mock_prev_rect.x.saturating_sub(6)
        } else {
            self.mock_prev_rect.x
        };
        let width = title_end_x.saturating_sub(left_x);
        Rect {
            x: left_x,
            y: self.bottom_header.y,
            width,
            height: u16::from(width > 0),
        }
    }

    /// Returns the `"Mock: "` prefix rect inside `bottom_header` when full mock chrome is active.
    #[must_use]
    pub(crate) fn bottom_header_mock_prefix_rect(&self) -> Option<Rect> {
        if self.mock_has_prefix {
            let x = self.mock_prev_rect.x.saturating_sub(6);
            Some(Rect {
                x,
                y: self.bottom_header.y,
                width: self.mock_prev_rect.x.saturating_sub(x),
                height: 1,
            })
        } else {
            None
        }
    }
}

/// Returns the rendered label for `action`, using compact abbreviations on narrow headers.
#[must_use]
pub(crate) const fn line_action_label(action: LineAction, compact: bool) -> &'static str {
    if !compact {
        return action.label();
    }
    match action {
        LineAction::AddLine => "+L",
        LineAction::RemoveLine => "-L",
        LineAction::CloneLine => "Cl",
        LineAction::ClearLine => "X",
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

fn compute_top_strip_hit_rects(
    row: Rect,
    show_tab_icons: bool,
) -> (Vec<(WorkbenchTab, Rect)>, Rect) {
    let icons = TuiIcons::for_nerd_font(show_tab_icons);
    // Prefix soft pill " 1 " (3 cols) + 1 space gap = 4 columns.
    let mut cursor = row.x.saturating_add(4);
    let right = row.right();
    let mut tabs = Vec::with_capacity(WorkbenchTab::ALL.len());

    for &tab in WorkbenchTab::ALL {
        let label = format!("{}{}", icons.tab_prefix(tab), tab.label());
        // Uniform pill pitch: reserve 1-cell Nerd Font rounded cap slots when `show_tab_icons`
        // is enabled so tabs never jitter horizontally when switching active tabs.
        let len = soft_pill_width(&label, show_tab_icons, icons);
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

    let settings_label = format!("{}Settings", icons.settings_prefix());
    let settings_w = soft_pill_width(&settings_label, false, icons);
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

fn compute_line_action_rects(header: Rect) -> Vec<(LineAction, Rect)> {
    // Full buttons (>= 76 cols): "[+Line] [-Line] [Clone] [Clear]" = 31 cols.
    // Compact buttons (< 76 cols): "[+L] [-L] [Cl] [X]" = 18 cols.
    let compact = header.width < 76;
    let total_buttons_w: u16 = if compact { 18 } else { 31 };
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
        let len =
            u16::try_from(line_action_label(action, compact).len().saturating_add(2)).unwrap_or(0);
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

/// Returns the raw (unpadded) Reference toggle label matching `mode` and allocated `width`.
#[must_use]
pub(crate) fn ref_toggle_label(mode: PreviewDockMode, width: u16) -> &'static str {
    let active = matches!(
        mode,
        PreviewDockMode::StatusLine {
            show_title_ref: true,
            ..
        } | PreviewDockMode::WindowTitle { show_bar_ref: true }
    );
    let full = ref_toggle_full_label(mode);
    let full_w = soft_pill_width(full, true, TuiIcons::for_nerd_font(false));
    if width >= full_w {
        full
    } else if width >= 6 {
        if active { "●Ref" } else { "○Ref" }
    } else if width >= 2 {
        if active { "●R" } else { "○R" }
    } else {
        ""
    }
}

const fn ref_toggle_full_label(mode: PreviewDockMode) -> &'static str {
    match mode {
        PreviewDockMode::StatusLine {
            show_title_ref: false,
            ..
        } => "○ Title Ref",
        PreviewDockMode::StatusLine {
            show_title_ref: true,
            auto_ref: false,
        } => "● Title Ref",
        PreviewDockMode::StatusLine {
            show_title_ref: true,
            auto_ref: true,
        } => "● Title Ref (auto)",
        PreviewDockMode::WindowTitle {
            show_bar_ref: false,
        } => "○ Bar Ref",
        PreviewDockMode::WindowTitle { show_bar_ref: true } => "● Bar Ref",
    }
}

/// Returns the raw (unpadded) Edit / In-Use toggle label matching `edit_mode` and allocated `width`.
#[must_use]
pub(crate) const fn edit_mode_toggle_label(edit_mode: bool, width: u16) -> &'static str {
    if width >= 10 {
        if edit_mode {
            "\u{25cf} Edit"
        } else {
            "\u{25cb} In Use"
        }
    } else if width >= 6 {
        if edit_mode {
            "\u{25cf} Ed"
        } else {
            "\u{25cb} In"
        }
    } else if width >= 2 {
        if edit_mode { "Ed" } else { "In" }
    } else {
        ""
    }
}

fn compute_bottom_mock_and_ref_rects(
    header: Rect,
    line_action_rects: &[(LineAction, Rect)],
    preview_mode: PreviewDockMode,
) -> (bool, Rect, Rect, Rect, Rect, Rect) {
    let left_x = header.x.saturating_add(1);
    let first_btn_x = line_action_rects
        .first()
        .map_or(header.right().saturating_sub(1), |(_, r)| r.x);
    let avail = first_btn_x.saturating_sub(left_x);

    let is_status_line = matches!(preview_mode, PreviewDockMode::StatusLine { .. });
    let (full_title_w, med_title_w, compact_title_w): (u16, u16, u16) = if is_status_line {
        (23, 17, 12)
    } else {
        (18, 10, 10)
    };
    let full_ref_w = soft_pill_width(
        ref_toggle_full_label(preview_mode),
        true,
        TuiIcons::for_nerd_font(false),
    );
    let med_ref_w = 6u16;
    let narrow_ref_w = 2u16;
    let full_edit_w = 10u16; // soft_pill_width("○ In Use") == 10; fits both "● Edit" (8) and "○ In Use" (10)
    let med_edit_w = 6u16; // soft_pill_width("● Ed" / "○ In") == 6
    let narrow_edit_w = 2u16; // "Ed" / "In"
    let full_mock_w = 22u16; // "Mock: " (6) + "‹" (1) + 14 (capped 12-col badge) + "›" (1)
    let compact_mock_w = 14u16; // "‹" (1) + up to 12 + "›" (1)
    let mini_mock_w = 11u16; // "‹" (1) + 9-col capped badge + "›" (1)

    let (title_w, use_full_mock, ref_w, edit_w): (u16, bool, u16, u16) = if is_status_line {
        if avail >= full_title_w + full_mock_w + full_ref_w + full_edit_w + 3 {
            (full_title_w, true, full_ref_w, full_edit_w)
        } else if avail >= full_title_w + full_mock_w + med_ref_w + full_edit_w + 3 {
            (full_title_w, true, med_ref_w, full_edit_w)
        } else if avail >= med_title_w + full_mock_w + full_ref_w + full_edit_w + 3 {
            (med_title_w, true, full_ref_w, full_edit_w)
        } else if avail >= med_title_w + compact_mock_w + full_ref_w + full_edit_w + 3 {
            (med_title_w, false, full_ref_w, full_edit_w)
        } else if avail >= med_title_w + compact_mock_w + med_ref_w + full_edit_w + 3 {
            (med_title_w, false, med_ref_w, full_edit_w)
        } else if avail >= med_title_w + compact_mock_w + med_ref_w + med_edit_w + 3 {
            (med_title_w, false, med_ref_w, med_edit_w)
        } else if avail >= compact_title_w + mini_mock_w + med_ref_w + med_edit_w + 3 {
            (compact_title_w, false, med_ref_w, med_edit_w)
        } else if avail >= 4 + 3 + med_ref_w + med_edit_w + 3 {
            (4, false, med_ref_w, med_edit_w)
        } else if avail >= 4 + 3 + narrow_ref_w + narrow_edit_w + 3 {
            (4, false, narrow_ref_w, narrow_edit_w)
        } else {
            (avail.min(4), false, 0, 0)
        }
    } else if avail >= full_title_w + full_mock_w + full_ref_w + 2 {
        (full_title_w, true, full_ref_w, 0)
    } else if avail >= full_title_w + full_mock_w + med_ref_w + 2 {
        (full_title_w, true, med_ref_w, 0)
    } else if avail >= med_title_w + full_mock_w + full_ref_w + 2 {
        (med_title_w, true, full_ref_w, 0)
    } else if avail >= med_title_w + compact_mock_w + full_ref_w + 2 {
        (med_title_w, false, full_ref_w, 0)
    } else if avail >= full_title_w + compact_mock_w + med_ref_w + 2 {
        (full_title_w, false, med_ref_w, 0)
    } else if avail >= med_title_w + compact_mock_w + med_ref_w + 2 {
        (med_title_w, false, med_ref_w, 0)
    } else if avail >= 4 + compact_mock_w + med_ref_w + 2 {
        (4, false, med_ref_w, 0)
    } else if avail >= 4 + 3 + narrow_ref_w + 2 {
        (4, false, narrow_ref_w, 0)
    } else {
        (avail.min(4), false, 0, 0)
    };

    let mock_x = left_x.saturating_add(title_w);
    let reserved_after_mock = match (ref_w > 0, edit_w > 0) {
        (true, true) => ref_w + edit_w + 3,
        (true, false) => ref_w + 2,
        (false, true) => edit_w + 2,
        (false, false) => 0,
    };
    let mock_avail = avail
        .saturating_sub(title_w)
        .saturating_sub(reserved_after_mock);

    let place_trailing_pills = |next_right: u16| -> (Rect, Rect) {
        let mut cursor = next_right;
        let ref_rect = if ref_w > 0 {
            let r = Rect {
                x: cursor.saturating_add(1),
                y: header.y,
                width: ref_w,
                height: 1,
            };
            cursor = r.right();
            r
        } else {
            Rect::default()
        };
        let edit_rect = if edit_w > 0 {
            Rect {
                x: cursor.saturating_add(1),
                y: header.y,
                width: edit_w,
                height: 1,
            }
        } else {
            Rect::default()
        };
        (ref_rect, edit_rect)
    };

    if use_full_mock && mock_avail >= full_mock_w {
        let prev = Rect {
            x: mock_x.saturating_add(6),
            y: header.y,
            width: 1,
            height: 1,
        };
        let badge = Rect {
            x: prev.right(),
            y: header.y,
            width: 14,
            height: 1,
        };
        let next = Rect {
            x: badge.right(),
            y: header.y,
            width: 1,
            height: 1,
        };
        let (ref_rect, edit_rect) = place_trailing_pills(next.right());
        (true, prev, badge, next, ref_rect, edit_rect)
    } else if mock_avail >= 3 {
        let badge_w = mock_avail.saturating_sub(2).min(14);
        let prev = Rect {
            x: mock_x,
            y: header.y,
            width: 1,
            height: 1,
        };
        let badge = Rect {
            x: prev.right(),
            y: header.y,
            width: badge_w,
            height: u16::from(badge_w > 0),
        };
        let next = Rect {
            x: badge.right(),
            y: header.y,
            width: 1,
            height: 1,
        };
        let (ref_rect, edit_rect) = place_trailing_pills(next.right());
        (false, prev, badge, next, ref_rect, edit_rect)
    } else {
        (
            false,
            Rect::default(),
            Rect::default(),
            Rect::default(),
            Rect::default(),
            Rect::default(),
        )
    }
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
        assert!(min_valid.title_preview_rect.is_none());
        assert!(min_valid.ref_divider_rect.is_none());
        assert!(min_valid.ref_preview_rects.is_empty());

        // StatusLine with show_title_ref = true at 40x12 still preserves middle_area.height >= 3.
        let min_status_ref = WorkbenchLayout::compute_for_frame(
            Rect::new(0, 0, 40, 12),
            true,
            false,
            8,
            PreviewDockMode::StatusLine {
                show_title_ref: true,
                auto_ref: false,
            },
            false,
        );
        assert!(min_status_ref.middle_area.height >= 3);
        assert!(min_status_ref.title_preview_rect.is_none());
        assert_eq!(min_status_ref.ref_preview_rects.len(), 1);
        assert!(min_status_ref.ref_divider_rect.is_some());
        assert!(!min_status_ref.preview_line_rects.is_empty());

        // At 40x12 in WindowTitle mode, Title row is shown without status lines or line actions.
        let min_title = WorkbenchLayout::compute_for_frame(
            Rect::new(0, 0, 40, 12),
            true,
            false,
            8,
            PreviewDockMode::WindowTitle { show_bar_ref: true },
            false,
        );
        assert!(min_title.middle_area.height >= 3);
        assert!(min_title.title_preview_rect.is_some());
        assert!(min_title.preview_line_rects.is_empty());
        assert!(min_title.line_action_rects.is_empty());
        assert!(min_title.ref_divider_rect.is_some());
        assert!(!min_title.ref_preview_rects.is_empty());

        // At height >= 16 on StatusLine with Reference OFF, title_preview_rect stays None.
        let height16 = WorkbenchLayout::compute(Rect::new(0, 0, 40, 16), false, false, 1);
        assert!(height16.title_preview_rect.is_none());
        assert_eq!(height16.preview_line_rects.len(), 1);
        assert!(height16.ref_preview_rects.is_empty());
    }

    #[test]
    fn layout_regions_and_hit_targets_never_overlap_or_exceed_bounds() {
        let sizes = [
            (160, 45),
            (120, 35),
            (96, 24),
            (80, 24),
            (76, 24),
            (75, 24),
            (60, 20),
            (40, 16),
            (40, 12),
        ];
        let dock_modes = [
            PreviewDockMode::StatusLine {
                show_title_ref: false,
                auto_ref: false,
            },
            PreviewDockMode::StatusLine {
                show_title_ref: true,
                auto_ref: false,
            },
            PreviewDockMode::StatusLine {
                show_title_ref: true,
                auto_ref: true,
            },
            PreviewDockMode::WindowTitle {
                show_bar_ref: false,
            },
            PreviewDockMode::WindowTitle { show_bar_ref: true },
        ];
        for (w, h) in sizes {
            for degraded in [false, true] {
                for overlay in [false, true] {
                    for preview_mode in dock_modes {
                        let area = Rect::new(0, 0, w, h);
                        let layout = WorkbenchLayout::compute_for_frame(
                            area,
                            degraded,
                            overlay,
                            3,
                            preview_mode,
                            false,
                        );

                        assert_eq!(layout.top_strip.y, 0);
                        assert_eq!(layout.top_strip.height, 1);
                        assert_eq!(layout.middle_area.y, 1 + u16::from(degraded));
                        assert!(layout.middle_area.height >= 3);

                        let mut bands = vec![
                            layout.top_strip,
                            layout.middle_area,
                            layout.bottom_bar,
                            layout.footer,
                        ];
                        if let Some(banner) = layout.degraded_banner {
                            assert_eq!(banner.y, 1);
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

                        // Tab + settings rects do not overlap each other and stay inside top_strip.
                        let mut row1_rects: Vec<Rect> =
                            layout.tab_rects.iter().map(|(_, r)| *r).collect();
                        row1_rects.push(layout.settings_button_rect);
                        for r in &row1_rects {
                            assert!(rect_within(*r, layout.top_strip));
                        }
                        for i in 0..row1_rects.len() {
                            for j in (i + 1)..row1_rects.len() {
                                assert!(!rects_overlap(row1_rects[i], row1_rects[j]));
                            }
                        }

                        // Title + mock + ref toggle + edit toggle + line action rects never overlap and stay inside bottom_header.
                        assert!(layout.ref_toggle_rect.width > 0);
                        assert!(layout.hit_test_ref_toggle(
                            layout.ref_toggle_rect.x,
                            layout.ref_toggle_rect.y
                        ));
                        if matches!(preview_mode, PreviewDockMode::StatusLine { .. }) {
                            assert!(
                                layout.edit_mode_toggle_rect.width > 0,
                                "edit_mode_toggle_rect must be allocated in StatusLine mode at {w}x{h}"
                            );
                            assert!(layout.hit_test_edit_mode_toggle(
                                layout.edit_mode_toggle_rect.x,
                                layout.edit_mode_toggle_rect.y
                            ));
                        } else {
                            assert_eq!(layout.edit_mode_toggle_rect.width, 0);
                        }
                        let mut header_rects = vec![
                            layout.bottom_header_title_rect(),
                            layout.mock_prev_rect,
                            layout.mock_badge_rect,
                            layout.mock_next_rect,
                            layout.ref_toggle_rect,
                            layout.edit_mode_toggle_rect,
                        ];
                        if let Some(prefix_rect) = layout.bottom_header_mock_prefix_rect() {
                            header_rects.push(prefix_rect);
                        }
                        header_rects.extend(layout.line_action_rects.iter().map(|(_, r)| *r));
                        for r in &header_rects {
                            assert!(
                                rect_within(*r, layout.bottom_header),
                                "{r:?} outside {:?} at {w}x{h} ({preview_mode:?})",
                                layout.bottom_header
                            );
                        }
                        for i in 0..header_rects.len() {
                            for j in (i + 1)..header_rects.len() {
                                assert!(
                                    !rects_overlap(header_rects[i], header_rects[j]),
                                    "header rect overlap {:?} vs {:?} at {w}x{h} ({preview_mode:?})",
                                    header_rects[i],
                                    header_rects[j]
                                );
                            }
                        }

                        assert_eq!(
                            layout.hit_test_mock_delta(
                                layout.mock_prev_rect.x,
                                layout.mock_prev_rect.y
                            ),
                            Some(-1)
                        );
                        assert_eq!(
                            layout.hit_test_mock_delta(
                                layout.mock_next_rect.x,
                                layout.mock_next_rect.y
                            ),
                            Some(1)
                        );
                        assert_eq!(
                            layout.hit_test_mock_delta(
                                layout.mock_badge_rect.x,
                                layout.mock_badge_rect.y
                            ),
                            Some(1)
                        );

                        // Preview title, divider, ref rows, and status lines stay inside preview_inner and never overlap.
                        let mut inner_rects = Vec::new();
                        if let Some(title_rect) = layout.title_preview_rect {
                            inner_rects.push(title_rect);
                        }
                        if let Some(div_rect) = layout.ref_divider_rect {
                            inner_rects.push(div_rect);
                        }
                        inner_rects.extend(layout.ref_preview_rects.iter().copied());
                        inner_rects.extend(layout.preview_line_rects.iter().copied());
                        for r in &inner_rects {
                            assert!(rect_within(*r, layout.preview_inner));
                        }
                        for i in 0..inner_rects.len() {
                            for j in (i + 1)..inner_rects.len() {
                                assert!(!rects_overlap(inner_rects[i], inner_rects[j]));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn nerd_font_top_strip_hit_rects_expand_without_overlap_and_collapse_below_84_cols() {
        let mode = PreviewDockMode::StatusLine {
            show_title_ref: false,
            auto_ref: false,
        };
        let utf8_icons = TuiIcons::for_nerd_font(false);
        let nf_icons = TuiIcons::for_nerd_font(true);

        for width in [84u16, 96, 120, 160] {
            let area = Rect::new(0, 0, width, 24);
            let utf8 = WorkbenchLayout::compute_for_frame(area, false, false, 1, mode, false);
            let nf = WorkbenchLayout::compute_for_frame(area, false, false, 1, mode, true);
            assert!(!utf8.show_tab_icons);
            assert!(nf.show_tab_icons);
            assert_eq!(nf.settings_button_rect.width, 12);
            assert_eq!(utf8.settings_button_rect.width, 10);

            for ((tab, ar), (_, nr)) in utf8.tab_rects.iter().zip(nf.tab_rects.iter()) {
                let utf8_label = tab.label().to_owned();
                let nf_label = format!("{}{}", nf_icons.tab_prefix(*tab), tab.label());
                assert_eq!(ar.width, soft_pill_width(&utf8_label, false, utf8_icons));
                assert_eq!(nr.width, soft_pill_width(&nf_label, true, nf_icons));
                // 2 cols for "<icon> "; tight rounded pill caps match `" <label> "` width (+0).
                assert_eq!(nr.width, ar.width + 2);
            }

            let mut row1: Vec<Rect> = nf.tab_rects.iter().map(|(_, r)| *r).collect();
            row1.push(nf.settings_button_rect);
            for r in &row1 {
                assert!(rect_within(*r, nf.top_strip));
            }
            for i in 0..row1.len() {
                for j in (i + 1)..row1.len() {
                    assert!(!rects_overlap(row1[i], row1[j]));
                }
            }
        }

        for width in [40u16, 60, 80, 83] {
            let area = Rect::new(0, 0, width, 20);
            let utf8_narrow =
                WorkbenchLayout::compute_for_frame(area, false, false, 1, mode, false);
            let nf_narrow = WorkbenchLayout::compute_for_frame(area, false, false, 1, mode, true);
            assert!(!nf_narrow.show_tab_icons);
            assert_eq!(nf_narrow.tab_rects, utf8_narrow.tab_rects);
            assert_eq!(
                nf_narrow.settings_button_rect,
                utf8_narrow.settings_button_rect
            );
        }
    }

    #[test]
    fn full_mock_layout_is_fixed_22_cols_with_1_col_arrows_and_14_col_badge() {
        let mode = PreviewDockMode::StatusLine {
            show_title_ref: false,
            auto_ref: false,
        };
        for width in [120u16, 160] {
            let layout = WorkbenchLayout::compute_for_frame(
                Rect::new(0, 0, width, 35),
                false,
                false,
                1,
                mode,
                true,
            );
            assert!(layout.mock_has_prefix);
            let prefix = layout
                .bottom_header_mock_prefix_rect()
                .expect("Mock prefix rect");
            assert_eq!(prefix.width, 6);
            assert_eq!(layout.mock_prev_rect.width, 1);
            assert_eq!(layout.mock_badge_rect.width, 14);
            assert_eq!(layout.mock_next_rect.width, 1);
            assert_eq!(
                prefix.width
                    + layout.mock_prev_rect.width
                    + layout.mock_badge_rect.width
                    + layout.mock_next_rect.width,
                22
            );
            assert_eq!(layout.mock_prev_rect.x, prefix.right());
            assert_eq!(layout.mock_badge_rect.x, layout.mock_prev_rect.right());
            assert_eq!(layout.mock_next_rect.x, layout.mock_badge_rect.right());
            assert_eq!(layout.ref_toggle_rect.width, 13);
        }

        // Raw ref_toggle_label omits embedded outer spaces while preserving allocated widths.
        assert_eq!(ref_toggle_label(mode, 13), "○ Title Ref");
        assert_eq!(ref_toggle_label(mode, 6), "○Ref");
        assert_eq!(ref_toggle_label(mode, 2), "○R");
        let auto_mode = PreviewDockMode::StatusLine {
            show_title_ref: true,
            auto_ref: true,
        };
        assert_eq!(ref_toggle_label(auto_mode, 20), "● Title Ref (auto)");
        assert_eq!(ref_toggle_label(auto_mode, 6), "●Ref");
        assert_eq!(ref_toggle_label(auto_mode, 2), "●R");
    }
}
