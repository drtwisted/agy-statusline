//! Schema-driven Property Inspector, 16/256/truecolor picker, Window Title editor, and v2 slots.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use serde_json::{Value, json};
use unicode_width::UnicodeWidthStr;

use crate::config::{
    BasicColor, ColorSpec, Config, HideCondition, LineConfig, MergeMode, NumberFormatConfig,
    NumberFormatMode, PaddingSpec, WidgetInstance,
};
use crate::render::display_width_plain;
use crate::tui::app::{TextCapture, WorkbenchApp, WorkbenchSection, WorkbenchTab};
use crate::tui::color_picker::ColorPickerTarget;
use crate::tui::interaction::{
    duplicate_bar_widget, duplicate_title_widget, place_gallery_widget_on_bar,
    place_gallery_widget_on_title, remove_bar_widget, remove_title_widget,
};
use crate::tui::render_bridge::{color_spec_to_ratatui, rendered_line_to_ratatui_line};
use crate::tui::style::{
    action_button_slot_spans, action_pill_span, section_divider_line, selected_row_line,
    semantic_check_circle_span, semantic_switch_spans, semantic_tri_bool_span, split_form_row_line,
    stepper_text,
};
use crate::tui::symbol_picker::{CapSide, SymbolPickerTarget};
use crate::widgets::{
    EnumVariant, OptionBag, OptionDefault, OptionKind, WidgetDescriptor, WidgetRegistry,
};

/// Canonical 16-color Basic ANSI palette order for stepping in the color picker.
pub const BASIC_COLORS: [BasicColor; 16] = [
    BasicColor::Black,
    BasicColor::Red,
    BasicColor::Green,
    BasicColor::Yellow,
    BasicColor::Blue,
    BasicColor::Magenta,
    BasicColor::Cyan,
    BasicColor::White,
    BasicColor::BrightBlack,
    BasicColor::BrightRed,
    BasicColor::BrightGreen,
    BasicColor::BrightYellow,
    BasicColor::BrightBlue,
    BasicColor::BrightMagenta,
    BasicColor::BrightCyan,
    BasicColor::BrightWhite,
];

/// Target currently displayed in the Property Inspector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectorTarget {
    /// Staging draft for a catalog widget selected in the Widget Gallery.
    GalleryWidget {
        /// Canonical widget type identifier.
        widget_type: String,
    },
    /// Existing widget inside `config.lines[line_index].widgets[widget_index]`.
    StatusLineWidget {
        /// Zero-based line index.
        line_index: usize,
        /// Zero-based widget index.
        widget_index: usize,
    },
    /// Existing widget inside `config.title.widgets[widget_index]`.
    TitleWidget {
        /// Zero-based widget index.
        widget_index: usize,
    },
    /// Window Title global settings (`title.separator`, `title.max_length`).
    TitleSettings,
}

/// Color slot edited by color picker rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorSlot {
    /// Common `WidgetInstance.fg`.
    Fg,
    /// Common `WidgetInstance.bg`.
    Bg,
    /// Common `WidgetInstance.start_cap_fg`.
    StartCapFg,
    /// Common `WidgetInstance.end_cap_fg`.
    EndCapFg,
    /// Schema `OptionKind::Color` option key.
    Option {
        /// Option key inside `WidgetInstance.options`.
        key: String,
    },
}

/// Common tri-state boolean fields on `WidgetInstance`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriBoolField {
    /// `WidgetInstance.bold`.
    Bold,
    /// `WidgetInstance.dim`.
    Dim,
    /// `WidgetInstance.dim_parens`.
    DimParens,
    /// `WidgetInstance.raw`.
    Raw,
}

/// Single interactive or informational row inside the flat scrollable Property Inspector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectorRow {
    /// Non-interactive section divider/heading.
    SectionHeader(String),
    /// Add staged gallery widget to the selected status line.
    ActionAddToLine,
    /// Add staged gallery widget to `config.title.widgets`.
    ActionAddToTitle,
    /// Duplicate the inspected status bar widget right after itself.
    ActionDuplicateBarWidget,
    /// Duplicate the inspected Window Title widget right after itself.
    ActionDuplicateTitleWidget,
    /// Remove the inspected widget from `config.lines`.
    ActionRemoveBarWidget,
    /// Remove the inspected widget from `config.title.widgets`.
    ActionRemoveTitleWidget,
    /// Schema `OptionKind::Bool`.
    OptionBool {
        key: &'static str,
        label: &'static str,
        default: bool,
    },
    /// Schema `OptionKind::Enum`.
    OptionEnum {
        key: &'static str,
        label: &'static str,
        variants: &'static [EnumVariant],
        default: &'static str,
    },
    /// Schema `OptionKind::MultiSelect` individual choice toggle.
    OptionMultiSelectItem {
        key: &'static str,
        variant_value: &'static str,
        variant_label: &'static str,
        variants: &'static [EnumVariant],
        default: &'static [&'static str],
    },
    /// Schema `OptionKind::Int`.
    OptionInt {
        key: &'static str,
        label: &'static str,
        min: i64,
        max: i64,
        step: i64,
        default: i64,
    },
    /// Schema `OptionKind::Text`.
    OptionText {
        key: &'static str,
        label: &'static str,
        placeholder: &'static str,
        max_len: Option<usize>,
        default: &'static str,
    },
    /// Schema `OptionKind::Glyph`.
    OptionGlyph {
        key: &'static str,
        label: &'static str,
        presets: &'static [&'static str],
        default: &'static str,
    },
    /// Single compact rounded color swatch row (`<Label>  ● <value>  ( Pick )  ( × )`).
    ColorRow { slot: ColorSlot, label: String },
    /// Common `WidgetInstance.start_cap` or `end_cap` override (`None` = inherit global).
    CommonCap { side: CapSide, label: &'static str },
    /// Common `WidgetInstance.separator` override (`None` = inherit global).
    CommonSeparator,
    /// Common `WidgetInstance.label` display label override.
    CommonLabel,
    /// Reset `WidgetInstance.label` back to `None` and remove legacy `options["label"]`.
    CommonLabelReset,
    /// Common tri-state boolean (`bold`, `dim`, `dim_parens`, `raw`).
    CommonTriBool {
        field: TriBoolField,
        label: &'static str,
    },
    /// Common `WidgetInstance.merge`.
    CommonMerge,
    /// Read-only global/merge padding summary row.
    CommonPaddingInfo,
    /// Common `WidgetInstance.priority` (`0..=255` or unset).
    CommonPriority,
    /// Common `WidgetInstance.number_format` mode.
    CommonNumberFormatMode,
    /// Common `WidgetInstance.number_format` decimals.
    CommonNumberFormatDecimals,
    /// `E7` `hide_when` checklist toggle.
    HideConditionRow { condition: HideCondition },
    /// `config.title.separator` editable text field.
    TitleSeparator,
    /// `config.title.max_length` editable numeric field.
    TitleMaxLength,
    /// Read-only v2 extension slot (`E4` Gradient, `D4` Custom Command).
    V2ExtensionSlot {
        label: &'static str,
        value: &'static str,
    },
}

/// Interactive state for the Property Inspector.
#[derive(Debug, Clone, PartialEq)]
pub struct InspectorState {
    /// Currently inspected target.
    pub target: Option<InspectorTarget>,
    /// Staging instance edited when inspecting a Gallery widget before placement.
    pub draft_widget: WidgetInstance,
    /// Focused row index in the built row list.
    pub selected_row: usize,
    /// Vertical scroll offset (first visible row index).
    pub scroll_offset: usize,
    /// Last rendered clickable row rectangles `(row_index, Rect)`.
    pub row_rects: Vec<(usize, Rect)>,
    /// Last rendered clickable `( × )` clear pill rectangles `(row_index, Rect)` for color rows.
    pub color_clear_rects: Vec<(usize, Rect)>,
    /// Cached row count from the most recent build.
    pub last_row_count: usize,
    /// Cached visible row capacity from the most recent draw.
    pub last_visible_rows: usize,
}

impl Default for InspectorState {
    fn default() -> Self {
        Self {
            target: Some(InspectorTarget::GalleryWidget {
                widget_type: "agent_state".to_owned(),
            }),
            draft_widget: WidgetInstance::new("agent_state"),
            selected_row: 0,
            scroll_offset: 0,
            row_rects: Vec::new(),
            color_clear_rects: Vec::new(),
            last_row_count: 0,
            last_visible_rows: 1,
        }
    }
}

impl InspectorState {
    /// Switches the Inspector target to a Gallery widget, initializing `draft_widget` if type changed.
    pub fn inspect_gallery_widget(&mut self, widget_type: String) {
        let same_type = matches!(
            &self.target,
            Some(InspectorTarget::GalleryWidget { widget_type: cur }) if cur == &widget_type
        );
        if !same_type {
            self.draft_widget = WidgetInstance::new(widget_type.clone());
            self.selected_row = 0;
            self.scroll_offset = 0;
        }
        self.target = Some(InspectorTarget::GalleryWidget { widget_type });
    }

    /// Switches the Inspector target to an existing status bar widget.
    pub fn inspect_bar_widget(&mut self, line_index: usize, widget_index: usize) {
        let same = matches!(
            self.target,
            Some(InspectorTarget::StatusLineWidget {
                line_index: l,
                widget_index: w,
            }) if l == line_index && w == widget_index
        );
        if !same {
            self.selected_row = 0;
            self.scroll_offset = 0;
        }
        self.target = Some(InspectorTarget::StatusLineWidget {
            line_index,
            widget_index,
        });
    }

    /// Switches the Inspector target to an existing Window Title widget.
    pub fn inspect_title_widget(&mut self, widget_index: usize) {
        let same = matches!(
            self.target,
            Some(InspectorTarget::TitleWidget { widget_index: w }) if w == widget_index
        );
        if !same {
            self.selected_row = 0;
            self.scroll_offset = 0;
        }
        self.target = Some(InspectorTarget::TitleWidget { widget_index });
    }

    /// Switches the Inspector target to Window Title settings (`separator` & `max_length`).
    pub fn inspect_title_settings(&mut self) {
        if self.target != Some(InspectorTarget::TitleSettings) {
            self.selected_row = 0;
            self.scroll_offset = 0;
        }
        self.target = Some(InspectorTarget::TitleSettings);
    }

    /// Moves row focus by `delta` and skips non-interactive section headers.
    pub fn move_row(&mut self, delta: isize, rows: &[InspectorRow]) {
        if rows.is_empty() {
            self.selected_row = 0;
            self.scroll_offset = 0;
            return;
        }
        let len = rows.len();
        let mut next = if delta >= 0 {
            self.selected_row
                .saturating_add(delta.unsigned_abs())
                .min(len - 1)
        } else {
            self.selected_row.saturating_sub(delta.unsigned_abs())
        };
        if matches!(rows[next], InspectorRow::SectionHeader(_)) {
            if delta >= 0 && next + 1 < len {
                next += 1;
            } else if delta < 0 && next > 0 {
                next -= 1;
            }
        }
        self.selected_row = next;
        self.ensure_visible(self.last_visible_rows.max(1), len);
    }

    /// Jumps to the first Inspector row.
    pub fn jump_top(&mut self) {
        self.selected_row = 0;
        self.scroll_offset = 0;
    }

    /// Jumps to the last Inspector row.
    pub fn jump_bottom(&mut self, row_count: usize) {
        if row_count == 0 {
            self.selected_row = 0;
            self.scroll_offset = 0;
            return;
        }
        self.selected_row = row_count - 1;
        self.ensure_visible(self.last_visible_rows.max(1), row_count);
    }

    /// Scrolls the Inspector viewport vertically by `delta_rows`.
    pub fn scroll_by(&mut self, delta_rows: isize) {
        let max_scroll = self
            .last_row_count
            .saturating_sub(self.last_visible_rows.max(1));
        if delta_rows > 0 {
            self.scroll_offset = self
                .scroll_offset
                .saturating_add(delta_rows.unsigned_abs())
                .min(max_scroll);
        } else if delta_rows < 0 {
            self.scroll_offset = self.scroll_offset.saturating_sub(delta_rows.unsigned_abs());
        }
    }

    /// Clamps `selected_row` and `scroll_offset` to valid bounds without snapping an active
    /// mouse-wheel scroll position back to `selected_row`.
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

    /// Hit-tests `row_rects` at `(col, row)`.
    #[must_use]
    pub fn hit_test_row(&self, col: u16, row: u16) -> Option<usize> {
        self.row_rects
            .iter()
            .find(|(_, r)| {
                r.width > 0
                    && r.height > 0
                    && col >= r.x
                    && col < r.right()
                    && row >= r.y
                    && row < r.bottom()
            })
            .map(|(idx, _)| *idx)
    }

    /// Hit-tests `color_clear_rects` at `(col, row)`.
    #[must_use]
    pub fn hit_test_color_clear(&self, col: u16, row: u16) -> Option<usize> {
        self.color_clear_rects
            .iter()
            .find(|(_, r)| {
                r.width > 0
                    && r.height > 0
                    && col >= r.x
                    && col < r.right()
                    && row >= r.y
                    && row < r.bottom()
            })
            .map(|(idx, _)| *idx)
    }
}

/// Resolves the active [`WidgetInstance`] for `target`, if inspecting a widget instance.
#[must_use]
pub fn resolve_inspected_instance<'a>(
    inspector: &'a InspectorState,
    config: &'a Config,
) -> Option<&'a WidgetInstance> {
    match inspector.target.as_ref()? {
        InspectorTarget::GalleryWidget { widget_type } => {
            if inspector.draft_widget.widget_type == *widget_type {
                Some(&inspector.draft_widget)
            } else {
                None
            }
        }
        InspectorTarget::StatusLineWidget {
            line_index,
            widget_index,
        } => config
            .lines
            .get(*line_index)
            .and_then(|l| l.widgets.get(*widget_index)),
        InspectorTarget::TitleWidget { widget_index } => config.title.widgets.get(*widget_index),
        InspectorTarget::TitleSettings => None,
    }
}

/// Builds the ordered flat list of [`InspectorRow`] controls for `app`'s current Inspector target.
#[must_use]
pub fn build_inspector_rows(app: &WorkbenchApp) -> Vec<InspectorRow> {
    let mut rows = Vec::new();
    let Some(target) = app.inspector.target.as_ref() else {
        return rows;
    };

    if matches!(target, InspectorTarget::TitleSettings) {
        rows.push(InspectorRow::SectionHeader(
            "Window Title Settings".to_owned(),
        ));
        rows.push(InspectorRow::TitleSeparator);
        rows.push(InspectorRow::TitleMaxLength);
        rows.push(InspectorRow::SectionHeader("v2 Extension Slots".to_owned()));
        push_v2_slots(&mut rows);
        return rows;
    }

    let Some(instance) = resolve_inspected_instance(&app.inspector, &app.config) else {
        return rows;
    };
    let descriptor = app.registry.descriptor(&instance.widget_type);

    match target {
        InspectorTarget::GalleryWidget { .. } => {
            if app.active_tab == WorkbenchTab::WindowTitle {
                rows.push(InspectorRow::ActionAddToTitle);
                rows.push(InspectorRow::ActionAddToLine);
            } else {
                rows.push(InspectorRow::ActionAddToLine);
                rows.push(InspectorRow::ActionAddToTitle);
            }
        }
        InspectorTarget::StatusLineWidget { .. } => {
            rows.push(InspectorRow::ActionDuplicateBarWidget);
            rows.push(InspectorRow::ActionRemoveBarWidget);
        }
        InspectorTarget::TitleWidget { .. } => {
            rows.push(InspectorRow::ActionDuplicateTitleWidget);
            rows.push(InspectorRow::ActionRemoveTitleWidget);
        }
        InspectorTarget::TitleSettings => {}
    }

    if let Some(desc) = descriptor
        && !desc.options.is_empty()
    {
        rows.push(InspectorRow::SectionHeader(format!(
            "{} Options",
            desc.display_name
        )));
        for opt in desc.options {
            push_option_rows(&mut rows, opt);
        }
    }

    rows.push(InspectorRow::SectionHeader("Common Styling".to_owned()));
    if descriptor.is_some_and(|d| d.capabilities.supports_label) {
        rows.push(InspectorRow::CommonLabel);
        rows.push(InspectorRow::CommonLabelReset);
    }
    rows.push(InspectorRow::ColorRow {
        slot: ColorSlot::Fg,
        label: "Foreground".to_owned(),
    });
    rows.push(InspectorRow::ColorRow {
        slot: ColorSlot::Bg,
        label: "Background".to_owned(),
    });
    rows.push(InspectorRow::CommonCap {
        side: CapSide::Start,
        label: "Start Cap",
    });
    rows.push(InspectorRow::CommonCap {
        side: CapSide::End,
        label: "End Cap",
    });
    rows.push(InspectorRow::ColorRow {
        slot: ColorSlot::StartCapFg,
        label: "Start Cap Color".to_owned(),
    });
    rows.push(InspectorRow::ColorRow {
        slot: ColorSlot::EndCapFg,
        label: "End Cap Color".to_owned(),
    });
    rows.push(InspectorRow::CommonSeparator);
    rows.push(InspectorRow::CommonTriBool {
        field: TriBoolField::Bold,
        label: "bold",
    });
    rows.push(InspectorRow::CommonTriBool {
        field: TriBoolField::Dim,
        label: "dim",
    });
    rows.push(InspectorRow::CommonTriBool {
        field: TriBoolField::DimParens,
        label: "dim_parens",
    });
    rows.push(InspectorRow::CommonTriBool {
        field: TriBoolField::Raw,
        label: "raw",
    });
    rows.push(InspectorRow::CommonMerge);
    rows.push(InspectorRow::CommonPaddingInfo);
    rows.push(InspectorRow::CommonPriority);
    rows.push(InspectorRow::CommonNumberFormatMode);
    rows.push(InspectorRow::CommonNumberFormatDecimals);

    rows.push(InspectorRow::SectionHeader(
        "Conditional Hide (E7 hide_when)".to_owned(),
    ));
    if let Some(desc) = descriptor {
        for &cond in desc.supported_hide_conditions {
            rows.push(InspectorRow::HideConditionRow { condition: cond });
        }
    }

    if app.active_tab == WorkbenchTab::WindowTitle
        || matches!(target, InspectorTarget::TitleWidget { .. })
    {
        rows.push(InspectorRow::SectionHeader(
            "Window Title Settings".to_owned(),
        ));
        rows.push(InspectorRow::TitleSeparator);
        rows.push(InspectorRow::TitleMaxLength);
    }

    rows.push(InspectorRow::SectionHeader("v2 Extension Slots".to_owned()));
    push_v2_slots(&mut rows);

    rows
}

fn push_v2_slots(rows: &mut Vec<InspectorRow>) {
    rows.push(InspectorRow::V2ExtensionSlot {
        label: "Gradient (E4)",
        value: "(v2 slot · read-only)",
    });
    rows.push(InspectorRow::V2ExtensionSlot {
        label: "Custom Command (D4)",
        value: "(v2 slot · read-only)",
    });
}

fn push_option_rows(rows: &mut Vec<InspectorRow>, opt: &crate::widgets::OptionDescriptor) {
    match opt.kind {
        OptionKind::Bool => {
            let default = match opt.default {
                OptionDefault::Bool(b) => b,
                _ => false,
            };
            rows.push(InspectorRow::OptionBool {
                key: opt.key,
                label: opt.label,
                default,
            });
        }
        OptionKind::Enum { variants } => {
            let default = match opt.default {
                OptionDefault::Text(s) => s,
                _ => variants.first().map_or("", |v| v.value),
            };
            rows.push(InspectorRow::OptionEnum {
                key: opt.key,
                label: opt.label,
                variants,
                default,
            });
        }
        OptionKind::MultiSelect { variants } => {
            let default = match opt.default {
                OptionDefault::TextList(items) => items,
                _ => &[],
            };
            rows.push(InspectorRow::SectionHeader(format!(
                "{} (multi)",
                opt.label
            )));
            for v in variants {
                rows.push(InspectorRow::OptionMultiSelectItem {
                    key: opt.key,
                    variant_value: v.value,
                    variant_label: v.label,
                    variants,
                    default,
                });
            }
        }
        OptionKind::Int { min, max, step } => {
            let default = match opt.default {
                OptionDefault::Int(i) => i,
                _ => min,
            };
            rows.push(InspectorRow::OptionInt {
                key: opt.key,
                label: opt.label,
                min,
                max,
                step: step.max(1),
                default,
            });
        }
        OptionKind::Text {
            placeholder,
            max_len,
        } => {
            let default = match opt.default {
                OptionDefault::Text(s) => s,
                _ => "",
            };
            rows.push(InspectorRow::OptionText {
                key: opt.key,
                label: opt.label,
                placeholder,
                max_len,
                default,
            });
        }
        OptionKind::Glyph { presets } => {
            let default = match opt.default {
                OptionDefault::Text(s) => s,
                _ => "",
            };
            rows.push(InspectorRow::OptionGlyph {
                key: opt.key,
                label: opt.label,
                presets,
                default,
            });
        }
        OptionKind::Color => {
            rows.push(InspectorRow::ColorRow {
                slot: ColorSlot::Option {
                    key: opt.key.to_owned(),
                },
                label: opt.label.to_owned(),
            });
        }
    }
}

/// Applies an activation (`Enter` / `Space` / click) or horizontal step (`delta != 0`, `h`/`l`)
/// on Inspector row `row_idx`.
pub fn apply_inspector_row(app: &mut WorkbenchApp, row_idx: usize, delta: isize) -> bool {
    let rows = build_inspector_rows(app);
    let Some(row) = rows.get(row_idx).cloned() else {
        return false;
    };

    match row {
        InspectorRow::SectionHeader(_) => false,
        InspectorRow::ActionAddToLine => {
            if let Some(InspectorTarget::GalleryWidget { widget_type }) =
                app.inspector.target.clone()
            {
                let line_idx = app.selected_line;
                let insert_idx = app
                    .config
                    .lines
                    .get(line_idx)
                    .map_or(0, |l| l.widgets.len());
                return place_gallery_widget_on_bar(app, &widget_type, line_idx, insert_idx);
            }
            false
        }
        InspectorRow::ActionAddToTitle => {
            if let Some(InspectorTarget::GalleryWidget { widget_type }) =
                app.inspector.target.clone()
            {
                let insert_idx = app.config.title.widgets.len();
                return place_gallery_widget_on_title(app, &widget_type, insert_idx);
            }
            false
        }
        InspectorRow::ActionDuplicateBarWidget => {
            if let Some(InspectorTarget::StatusLineWidget {
                line_index,
                widget_index,
            }) = app.inspector.target
            {
                return duplicate_bar_widget(app, line_index, widget_index);
            }
            false
        }
        InspectorRow::ActionDuplicateTitleWidget => {
            if let Some(InspectorTarget::TitleWidget { widget_index }) = app.inspector.target {
                return duplicate_title_widget(app, widget_index);
            }
            false
        }
        InspectorRow::ActionRemoveBarWidget => {
            if let Some(InspectorTarget::StatusLineWidget {
                line_index,
                widget_index,
            }) = app.inspector.target
            {
                return remove_bar_widget(app, line_index, widget_index);
            }
            false
        }
        InspectorRow::ActionRemoveTitleWidget => {
            if let Some(InspectorTarget::TitleWidget { widget_index }) = app.inspector.target {
                return remove_title_widget(app, widget_index);
            }
            false
        }
        InspectorRow::OptionBool { key, default, .. } => mutate_inspected_widget(app, |inst| {
            let cur = OptionBag::from_instance(inst).get_bool(key, default);
            inst.options.insert(key.to_owned(), Value::Bool(!cur));
        }),
        InspectorRow::OptionEnum {
            key,
            variants,
            default,
            ..
        } => {
            if variants.is_empty() {
                return false;
            }
            let step = if delta < 0 { -1isize } else { 1isize };
            mutate_inspected_widget(app, |inst| {
                let allowed: Vec<&str> = variants.iter().map(|v| v.value).collect();
                let cur = OptionBag::from_instance(inst).get_enum(key, &allowed, default);
                let pos = variants.iter().position(|v| v.value == cur).unwrap_or(0);
                let next_pos = (pos as isize + step).rem_euclid(variants.len() as isize) as usize;
                inst.options.insert(
                    key.to_owned(),
                    Value::String(variants[next_pos].value.to_owned()),
                );
            })
        }
        InspectorRow::OptionMultiSelectItem {
            key,
            variant_value,
            variants,
            default,
            ..
        } => mutate_inspected_widget(app, |inst| {
            let allowed: Vec<&str> = variants.iter().map(|v| v.value).collect();
            let mut cur = OptionBag::from_instance(inst).get_multi_select(key, &allowed, default);
            if let Some(pos) = cur.iter().position(|v| v == variant_value) {
                cur.remove(pos);
            } else {
                cur.push(variant_value.to_owned());
            }
            inst.options.insert(key.to_owned(), json!(cur));
        }),
        InspectorRow::OptionInt {
            key,
            min,
            max,
            step,
            default,
            ..
        } => {
            let dir = if delta < 0 { -1i64 } else { 1i64 };
            mutate_inspected_widget(app, |inst| {
                let cur = OptionBag::from_instance(inst).get_int(key, min, max, default);
                let next = cur.saturating_add(dir * step).clamp(min, max);
                inst.options.insert(key.to_owned(), json!(next));
            })
        }
        InspectorRow::OptionText { key, default, .. } => {
            let current = resolve_inspected_instance(&app.inspector, &app.config)
                .map(|inst| {
                    OptionBag::from_instance(inst)
                        .get_str(key, default)
                        .to_owned()
                })
                .unwrap_or_default();
            app.text_capture = TextCapture::InspectorText { row_index: row_idx };
            app.text_buffer = current;
            false
        }
        InspectorRow::OptionGlyph {
            key,
            label,
            presets,
            default,
        } => {
            if delta == 0 {
                let current =
                    resolve_inspected_instance(&app.inspector, &app.config).and_then(|inst| {
                        inst.options
                            .get(key)
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    });
                app.open_symbol_picker(
                    SymbolPickerTarget::InspectorOptionGlyph {
                        key: key.to_owned(),
                        label: label.to_owned(),
                        allows_default: true,
                    },
                    current,
                );
                return false;
            }
            if presets.is_empty() {
                return false;
            }
            let step = if delta < 0 { -1isize } else { 1isize };
            if key == "icon" {
                mutate_inspected_widget(app, |inst| {
                    step_icon_option(inst, presets, step);
                })
            } else {
                mutate_inspected_widget(app, |inst| {
                    let cur = OptionBag::from_instance(inst).get_str(key, default);
                    let pos = presets.iter().position(|&p| p == cur).unwrap_or(0);
                    let next_pos =
                        (pos as isize + step).rem_euclid(presets.len() as isize) as usize;
                    let chosen = presets[next_pos];
                    if chosen.is_empty() {
                        inst.options.remove(key);
                    } else {
                        inst.options
                            .insert(key.to_owned(), Value::String(chosen.to_owned()));
                    }
                })
            }
        }
        InspectorRow::CommonCap { side, label } => {
            if delta != 0 {
                return false;
            }
            let current = resolve_inspected_instance(&app.inspector, &app.config).and_then(
                |inst| match side {
                    CapSide::Start => inst.start_cap.clone(),
                    CapSide::End => inst.end_cap.clone(),
                },
            );
            app.open_symbol_picker(
                SymbolPickerTarget::InspectorWidgetCap {
                    side,
                    title: label.to_owned(),
                },
                current,
            );
            false
        }
        InspectorRow::CommonSeparator => {
            if delta != 0 {
                return false;
            }
            let current = resolve_inspected_instance(&app.inspector, &app.config)
                .and_then(|inst| inst.separator.clone());
            app.open_symbol_picker(
                SymbolPickerTarget::InspectorWidgetSeparator {
                    title: "Separator".to_owned(),
                },
                current,
            );
            false
        }
        InspectorRow::ColorRow { slot, label } => {
            if delta != 0 {
                return false;
            }
            let current = resolve_inspected_instance(&app.inspector, &app.config)
                .and_then(|inst| get_color_slot(inst, &slot));
            app.open_color_picker(ColorPickerTarget::Inspector { slot, title: label }, current);
            false
        }
        InspectorRow::CommonLabel => {
            if delta != 0 {
                return false;
            }
            let current = resolve_inspected_instance(&app.inspector, &app.config)
                .map(|inst| effective_editable_label(&app.registry, inst))
                .unwrap_or_default();
            app.text_capture = TextCapture::InspectorText { row_index: row_idx };
            app.text_buffer = current;
            false
        }
        InspectorRow::CommonLabelReset => {
            if delta != 0 {
                return false;
            }
            mutate_inspected_widget(app, |inst| {
                inst.label = None;
                inst.options.remove("label");
            })
        }
        InspectorRow::CommonTriBool { field, .. } => {
            let forward = delta >= 0;
            mutate_inspected_widget(app, |inst| {
                let slot = match field {
                    TriBoolField::Bold => &mut inst.bold,
                    TriBoolField::Dim => &mut inst.dim,
                    TriBoolField::DimParens => &mut inst.dim_parens,
                    TriBoolField::Raw => &mut inst.raw,
                };
                *slot = cycle_tri_bool(*slot, forward);
            })
        }
        InspectorRow::CommonMerge => {
            let forward = delta >= 0;
            mutate_inspected_widget(app, |inst| {
                let cur = inst.merge.unwrap_or(MergeMode::Off);
                let next = if forward {
                    match cur {
                        MergeMode::Off => MergeMode::Merge,
                        MergeMode::Merge => MergeMode::MergeNoPadding,
                        MergeMode::MergeNoPadding => MergeMode::Off,
                    }
                } else {
                    match cur {
                        MergeMode::Off => MergeMode::MergeNoPadding,
                        MergeMode::Merge => MergeMode::Off,
                        MergeMode::MergeNoPadding => MergeMode::Merge,
                    }
                };
                inst.merge = if next == MergeMode::Off {
                    None
                } else {
                    Some(next)
                };
            })
        }
        InspectorRow::CommonPaddingInfo => false,
        InspectorRow::CommonPriority => {
            let dir = if delta < 0 { -10i16 } else { 10i16 };
            mutate_inspected_widget(app, |inst| {
                let cur = i16::from(inst.priority.unwrap_or(128));
                let next = (cur + dir).clamp(0, 255) as u8;
                inst.priority = Some(next);
            })
        }
        InspectorRow::CommonNumberFormatMode => {
            let forward = delta >= 0;
            mutate_inspected_widget(app, |inst| {
                let cur = inst.number_format.map(|nf| nf.mode);
                let next = cycle_number_format_mode(cur, forward);
                match next {
                    None => inst.number_format = None,
                    Some(mode) => {
                        let decimals = inst.number_format.and_then(|nf| nf.decimals);
                        inst.number_format = Some(NumberFormatConfig { mode, decimals });
                    }
                }
            })
        }
        InspectorRow::CommonNumberFormatDecimals => {
            let dir = if delta < 0 { -1i16 } else { 1i16 };
            mutate_inspected_widget(app, |inst| {
                let mut nf = inst.number_format.unwrap_or_default();
                let cur = nf.decimals.map_or(-1i16, i16::from);
                let next = (cur + dir).clamp(-1, 6);
                nf.decimals = if next < 0 { None } else { Some(next as u8) };
                inst.number_format = Some(nf);
            })
        }
        InspectorRow::HideConditionRow { condition } => mutate_inspected_widget(app, |inst| {
            if let Some(pos) = inst.hide_when.iter().position(|&c| c == condition) {
                inst.hide_when.remove(pos);
            } else {
                inst.hide_when.push(condition);
            }
        }),
        InspectorRow::TitleSeparator => {
            app.text_capture = TextCapture::TitleSeparator;
            app.text_buffer = app
                .config
                .title
                .separator
                .clone()
                .unwrap_or_else(|| " - ".to_owned());
            false
        }
        InspectorRow::TitleMaxLength => {
            if delta != 0 {
                let dir = if delta < 0 { -5isize } else { 5isize };
                return app.mutate_config(|cfg| {
                    let cur = cfg.title.max_length.unwrap_or(80) as isize;
                    let next = (cur + dir).clamp(10, 500) as usize;
                    cfg.title.max_length = Some(next);
                });
            }
            app.text_capture = TextCapture::TitleMaxLength;
            app.text_buffer = app
                .config
                .title
                .max_length
                .map_or_else(String::new, |n| n.to_string());
            false
        }
        InspectorRow::V2ExtensionSlot { label, .. } => {
            app.status_message = Some(format!("{label} is a read-only v2 extension slot in v1"));
            false
        }
    }
}

/// Commits the active `TextCapture` buffer into `app.config` (or draft widget) via undoable
/// `mutate_config` when applicable.
pub fn commit_text_capture(app: &mut WorkbenchApp) -> bool {
    let capture = std::mem::take(&mut app.text_capture);
    let buffer = std::mem::take(&mut app.text_buffer);

    match capture {
        TextCapture::None
        | TextCapture::GallerySearch
        | TextCapture::SettingsDefaultSeparator
        | TextCapture::DialogPath
        | TextCapture::ThemeExportId
        | TextCapture::ThemeExportName
        | TextCapture::ThemeExportDescription
        | TextCapture::ThemeExportPath
        | TextCapture::ThemeImportSource
        | TextCapture::ThemeImportId => false,
        TextCapture::InspectorText { row_index } => {
            let rows = build_inspector_rows(app);
            match rows.get(row_index) {
                Some(InspectorRow::CommonLabel) => {
                    let default_label = resolve_inspected_instance(&app.inspector, &app.config)
                        .map_or("", |inst| widget_default_label(&app.registry, inst));
                    mutate_inspected_widget(app, |inst| {
                        inst.options.remove("label");
                        inst.label = if buffer == default_label {
                            None
                        } else {
                            Some(buffer)
                        };
                    })
                }
                Some(InspectorRow::OptionText {
                    key,
                    max_len,
                    default,
                    ..
                }) => {
                    let key = *key;
                    let default = *default;
                    let val: String = match *max_len {
                        Some(limit) => buffer.chars().take(limit).collect(),
                        None => buffer,
                    };
                    mutate_inspected_widget(app, |inst| {
                        if val == default {
                            inst.options.remove(key);
                        } else {
                            inst.options.insert(key.to_owned(), Value::String(val));
                        }
                    })
                }
                Some(InspectorRow::OptionGlyph { key, .. }) => {
                    let key = *key;
                    mutate_inspected_widget(app, |inst| {
                        if key == "icon" {
                            inst.options.insert(key.to_owned(), Value::String(buffer));
                        } else if buffer.is_empty() {
                            inst.options.remove(key);
                        } else {
                            inst.options.insert(key.to_owned(), Value::String(buffer));
                        }
                    })
                }
                _ => false,
            }
        }
        TextCapture::TitleSeparator => app.mutate_config(|cfg| {
            cfg.title.separator = Some(buffer);
        }),
        TextCapture::TitleMaxLength => {
            let trimmed = buffer.trim();
            if trimmed.is_empty() {
                return app.mutate_config(|cfg| {
                    cfg.title.max_length = None;
                });
            }
            match trimmed.parse::<usize>() {
                Ok(n) if n > 0 => app.mutate_config(|cfg| {
                    cfg.title.max_length = Some(n);
                }),
                _ => {
                    app.status_message = Some("Invalid title.max_length (expected > 0)".to_owned());
                    false
                }
            }
        }
    }
}

/// Parses `#RRGGBB` or `RRGGBB` into `ColorSpec::Rgb`.
#[must_use]
pub fn parse_hex_color(raw: &str) -> Option<ColorSpec> {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(ColorSpec::Rgb { r, g, b })
}

/// Clears the color slot at Inspector row `row_idx` back to `None` (`Inherit`) via an undoable
/// mutation (no-op if not a `ColorRow` or already `None`).
pub fn clear_inspector_color_row(app: &mut WorkbenchApp, row_idx: usize) -> bool {
    let rows = build_inspector_rows(app);
    let Some(InspectorRow::ColorRow { slot, .. }) = rows.get(row_idx).cloned() else {
        return false;
    };
    mutate_inspected_widget(app, |inst| {
        set_color_slot(inst, &slot, None);
    })
}

/// Clears a per-widget cap or separator override at Inspector row `row_idx` back to `None`
/// (inherit global) via an undoable mutation.
pub fn clear_inspector_symbol_row(app: &mut WorkbenchApp, row_idx: usize) -> bool {
    let rows = build_inspector_rows(app);
    match rows.get(row_idx).cloned() {
        Some(InspectorRow::CommonCap { side, .. }) => {
            mutate_inspected_widget(app, |inst| match side {
                CapSide::Start => inst.start_cap = None,
                CapSide::End => inst.end_cap = None,
            })
        }
        Some(InspectorRow::CommonSeparator) => mutate_inspected_widget(app, |inst| {
            inst.separator = None;
        }),
        _ => false,
    }
}

/// Handles a left mouse click inside `inspector_pane` without triggering any bar/title swap.
pub fn handle_inspector_click(app: &mut WorkbenchApp, col: u16, row: u16) -> bool {
    app.focus_section(WorkbenchSection::Inspector);
    if let Some(clear_row_idx) = app.inspector.hit_test_color_clear(col, row) {
        app.inspector.selected_row = clear_row_idx;
        return clear_inspector_color_row(app, clear_row_idx);
    }
    let Some(row_idx) = app.inspector.hit_test_row(col, row) else {
        return false;
    };
    app.inspector.selected_row = row_idx;
    let delta = if let Some((_, rect)) = app
        .inspector
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == row_idx)
    {
        let rows = build_inspector_rows(app);
        match rows.get(row_idx) {
            Some(
                InspectorRow::OptionInt { .. }
                | InspectorRow::CommonPriority
                | InspectorRow::CommonNumberFormatDecimals,
            ) => {
                let mid = rect.x + rect.width / 2;
                if col < mid { -1 } else { 1 }
            }
            _ => 0,
        }
    } else {
        0
    };
    apply_inspector_row(app, row_idx, delta)
}

/// Returns concise dimmed notice/description guidance for the given [`InspectorRow`].
#[must_use]
pub fn inspector_row_hint(
    row: &InspectorRow,
    _instance: Option<&WidgetInstance>,
    descriptor: Option<&WidgetDescriptor>,
) -> Option<String> {
    let find_option_desc = |key: &str| -> Option<String> {
        descriptor
            .and_then(|d| d.options.iter().find(|opt| opt.key == key))
            .map(|opt| opt.description.to_owned())
    };

    match row {
        InspectorRow::SectionHeader(_) => descriptor.map(|d| d.description.to_owned()),
        InspectorRow::ActionAddToLine => {
            Some("Add this widget to the currently selected status line.".to_owned())
        }
        InspectorRow::ActionAddToTitle => {
            Some("Add this widget to the Window Title bar.".to_owned())
        }
        InspectorRow::ActionDuplicateBarWidget => Some(
            "Duplicate this widget right after its current slot on the status line (Ctrl+Z to undo)."
                .to_owned(),
        ),
        InspectorRow::ActionDuplicateTitleWidget => Some(
            "Duplicate this widget right after its current slot in the Window Title (Ctrl+Z to undo)."
                .to_owned(),
        ),
        InspectorRow::ActionRemoveBarWidget => {
            Some("Remove this widget from the selected status line.".to_owned())
        }
        InspectorRow::ActionRemoveTitleWidget => {
            Some("Remove this widget from the Window Title bar.".to_owned())
        }
        InspectorRow::OptionBool { key, .. }
        | InspectorRow::OptionEnum { key, .. }
        | InspectorRow::OptionMultiSelectItem { key, .. }
        | InspectorRow::OptionInt { key, .. }
        | InspectorRow::OptionText { key, .. } => find_option_desc(key),
        InspectorRow::OptionGlyph { key, .. } => {
            if *key == "icon" {
                Some(
                    "Icon prefix: Default uses Nerd Font glyph when enabled; choose None to render nothing."
                        .to_owned(),
                )
            } else {
                find_option_desc(key).or_else(|| {
                    Some("Enter/Space opens Symbol Picker; h/l cycles presets when available.".to_owned())
                })
            }
        }
        InspectorRow::CommonCap { side, .. } => Some(match side {
            CapSide::Start => {
                "Leading cap override — Enter/Space to open Symbol Picker, Backspace to inherit global."
                    .to_owned()
            }
            CapSide::End => {
                "Trailing cap override — Enter/Space to open Symbol Picker, Backspace to inherit global."
                    .to_owned()
            }
        }),
        InspectorRow::CommonSeparator => Some(
            "Separator override after this widget — Enter/Space to open Symbol Picker, Backspace to inherit global."
                .to_owned(),
        ),
        InspectorRow::ColorRow { slot, .. } => match slot {
            ColorSlot::Option { key } => find_option_desc(key).or_else(|| {
                Some("Open Visual Color Picker (Enter/Space) or clear to Inherit (Backspace).".to_owned())
            }),
            ColorSlot::Fg => Some(
                "Foreground color override — Enter/Space to pick, Backspace or × to clear to Inherit."
                    .to_owned(),
            ),
            ColorSlot::Bg => Some(
                "Background color override — Enter/Space to pick, Backspace or × to clear to Inherit."
                    .to_owned(),
            ),
            ColorSlot::StartCapFg => Some(
                "Start cap foreground color — Enter/Space to pick, Backspace or × to clear (auto pill-blend / inherit)."
                    .to_owned(),
            ),
            ColorSlot::EndCapFg => Some(
                "End cap foreground color — Enter/Space to pick, Backspace or × to clear (auto pill-blend / inherit)."
                    .to_owned(),
            ),
        },
        InspectorRow::CommonLabel => Some(
            "Override display label; submit empty text to hide default label (Reset restores default)."
                .to_owned(),
        ),
        InspectorRow::CommonLabelReset => {
            Some("Restore default widget label and clear any legacy label option.".to_owned())
        }
        InspectorRow::CommonTriBool { field, .. } => Some(match field {
            TriBoolField::Bold => "Override bold text weight (inherit, true, or false).".to_owned(),
            TriBoolField::Dim => {
                "Override dimmed text intensity (inherit, true, or false).".to_owned()
            }
            TriBoolField::DimParens => {
                "Dim parenthetical details such as reset timers or effort.".to_owned()
            }
            TriBoolField::Raw => {
                "Render raw value only, suppressing icon, label, and decorations.".to_owned()
            }
        }),
        InspectorRow::CommonMerge => {
            Some("Merge adjacent widget into this segment with or without padding.".to_owned())
        }
        InspectorRow::CommonPaddingInfo => {
            Some("Global horizontal cell padding (configured in Settings via ',').".to_owned())
        }
        InspectorRow::CommonPriority => {
            Some("Overflow drop priority (lower values drop first; default 128).".to_owned())
        }
        InspectorRow::CommonNumberFormatMode => {
            Some("Numeric formatting mode for this widget (inherit, compact, precise, whole)."
                .to_owned())
        }
        InspectorRow::CommonNumberFormatDecimals => {
            Some("Fixed decimal places override when formatting numbers (auto or 0..6).".to_owned())
        }
        InspectorRow::HideConditionRow { condition } => Some(match condition {
            HideCondition::Zero => "Hide widget when its primary numeric value is zero.".to_owned(),
            HideCondition::NoVcs => {
                "Hide widget when no supported VCS repository is detected.".to_owned()
            }
            HideCondition::NoData => {
                "Hide widget when required payload or transcript data is unavailable.".to_owned()
            }
            HideCondition::Empty => "Hide widget when its formatted output would be empty.".to_owned(),
            HideCondition::DefaultValue => {
                "Hide widget when its value matches the normal/default state.".to_owned()
            }
            HideCondition::Idle => "Hide widget when the agent is in the idle state.".to_owned(),
            HideCondition::MergeTargetHidden => {
                "Hide this widget when the preceding merged widget is hidden.".to_owned()
            }
        }),
        InspectorRow::TitleSeparator => {
            Some("Text separator placed between widgets in the Window Title.".to_owned())
        }
        InspectorRow::TitleMaxLength => {
            Some("Maximum character length for the Window Title before truncation.".to_owned())
        }
        InspectorRow::V2ExtensionSlot { .. } => {
            Some("Reserved v2 extension slot (read-only in v1).".to_owned())
        }
    }
}

fn wrapped_line_count(text: &str, width: u16) -> u16 {
    let max_w = usize::from(width.max(1));
    let mut lines: usize = 1;
    let mut line_w: usize = 0;

    for word in text.split_whitespace() {
        let w = word.width();
        if line_w == 0 {
            if w <= max_w {
                line_w = w;
            } else {
                lines += (w - 1) / max_w;
                line_w = ((w - 1) % max_w) + 1;
            }
        } else if line_w + 1 + w <= max_w {
            line_w += 1 + w;
        } else {
            lines += 1;
            if w <= max_w {
                line_w = w;
            } else {
                lines += (w - 1) / max_w;
                line_w = ((w - 1) % max_w) + 1;
            }
        }
    }

    u16::try_from(lines).unwrap_or(u16::MAX)
}

/// Renders the Property Inspector inside `area`, updating `app.inspector.row_rects`.
pub fn render_inspector(frame: &mut Frame<'_>, app: &mut WorkbenchApp, area: Rect) {
    app.inspector.row_rects.clear();
    app.inspector.color_clear_rects.clear();
    if area.width < 4 || area.height < 2 {
        return;
    }

    let rows = build_inspector_rows(app);
    app.inspector.last_row_count = rows.len();

    // Borderless clean margin around the inspected widget live preview, collapsing cleanly on short viewports.
    let preview_h: u16 = if area.height >= 10 {
        4
    } else if area.height >= 6 {
        3
    } else if area.height >= 4 {
        2
    } else {
        1
    };
    let preview_rect = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: preview_h,
    };
    render_inspector_preview(frame, app, preview_rect);

    let list_y = area.y.saturating_add(preview_h);
    let avail_h = area.bottom().saturating_sub(list_y);
    if avail_h == 0 {
        return;
    }

    let instance = resolve_inspected_instance(&app.inspector, &app.config).cloned();
    let descriptor = instance
        .as_ref()
        .and_then(|inst| app.registry.descriptor(&inst.widget_type));
    let selected_row_ref = if rows.is_empty() {
        None
    } else {
        rows.get(app.inspector.selected_row.min(rows.len() - 1))
    };
    let hint =
        selected_row_ref.and_then(|row| inspector_row_hint(row, instance.as_ref(), descriptor));

    let footer_h = if area.height >= 6 {
        if let Some(hint_text) = hint.as_deref() {
            let max_footer_h = if area.height >= 12 {
                3
            } else if area.height >= 8 {
                2
            } else {
                1
            };
            wrapped_line_count(hint_text, area.width)
                .clamp(1, max_footer_h)
                .min(avail_h.saturating_sub(1))
        } else {
            0
        }
    } else {
        0
    };

    let list_h = avail_h.saturating_sub(footer_h);
    if list_h == 0 {
        return;
    }

    let vis_rows = usize::from(list_h);
    app.inspector.last_visible_rows = vis_rows;
    app.inspector.clamp(vis_rows, rows.len());

    let start = app.inspector.scroll_offset;
    let end = (start + vis_rows).min(rows.len());
    let insp_focused = app.focused_section == WorkbenchSection::Inspector;
    let level = app.resolved_color_level();

    for (offset, row_idx) in (start..end).enumerate() {
        let y = list_y.saturating_add(u16::try_from(offset).unwrap_or(0));
        let row_rect = Rect {
            x: area.x,
            y,
            width: area.width,
            height: 1,
        };
        let row = &rows[row_idx];
        let is_selected = row_idx == app.inspector.selected_row;
        let highlighted = is_selected && insp_focused;
        let hit_rect = if let Some(pill_label) = action_pill_label(row, app) {
            let prefix_w: u16 = 2;
            let pill_x = area.x.saturating_add(prefix_w);
            let avail_w = area.width.saturating_sub(prefix_w);
            let extra_w = if highlighted { 2 } else { 4 };
            let pill_w = u16::try_from(display_width_plain(&pill_label).saturating_add(extra_w))
                .unwrap_or(avail_w)
                .min(avail_w);
            Rect {
                x: pill_x,
                y,
                width: pill_w,
                height: 1,
            }
        } else {
            row_rect
        };
        if !matches!(row, InspectorRow::SectionHeader(_)) {
            app.inspector.row_rects.push((row_idx, hit_rect));
        }

        let icons = app.icons();
        let line = if let InspectorRow::ColorRow { slot, label } = row {
            let color = instance.as_ref().and_then(|i| get_color_slot(i, slot));
            let prefix = icons.row_prefix(highlighted);
            let (line, clear_offset, clear_w) = format_compact_color_row(
                prefix,
                label,
                color,
                level,
                icons,
                highlighted,
                row_rect.width,
            );
            let clear_x = row_rect.x.saturating_add(clear_offset);
            if clear_x < row_rect.right() {
                let clamped_w = clear_w.min(row_rect.right().saturating_sub(clear_x));
                if clamped_w > 0 {
                    app.inspector.color_clear_rects.push((
                        row_idx,
                        Rect {
                            x: clear_x,
                            y,
                            width: clamped_w,
                            height: 1,
                        },
                    ));
                }
            }
            line
        } else {
            format_inspector_row(
                row,
                row_idx,
                instance.as_ref(),
                app,
                level,
                highlighted,
                usize::from(area.width),
            )
        };
        if highlighted {
            frame.render_widget(
                Paragraph::new(selected_row_line(line, row_rect.width, icons)),
                row_rect,
            );
        } else if is_selected {
            frame.render_widget(
                Paragraph::new(line).style(Style::default().add_modifier(Modifier::BOLD)),
                row_rect,
            );
        } else {
            frame.render_widget(Paragraph::new(line), row_rect);
        }
    }

    if footer_h > 0
        && let Some(hint_text) = hint
    {
        let footer_rect = Rect {
            x: area.x,
            y: area.bottom().saturating_sub(footer_h),
            width: area.width,
            height: footer_h,
        };
        frame.render_widget(
            Paragraph::new(hint_text)
                .style(
                    Style::default()
                        .fg(Color::DarkGray)
                        .add_modifier(Modifier::DIM),
                )
                .wrap(Wrap { trim: true }),
            footer_rect,
        );
    }
}

fn render_inspector_preview(frame: &mut Frame<'_>, app: &WorkbenchApp, area: Rect) {
    let header_text = match &app.inspector.target {
        Some(InspectorTarget::GalleryWidget { widget_type }) => {
            let name = app
                .registry
                .descriptor(widget_type)
                .map_or(widget_type.as_str(), |d| d.display_name);
            format!("Draft: {name} (Gallery)")
        }
        Some(InspectorTarget::StatusLineWidget {
            line_index,
            widget_index,
        }) => {
            let name = resolve_inspected_instance(&app.inspector, &app.config).map_or("?", |w| {
                app.registry
                    .descriptor(&w.widget_type)
                    .map_or(w.widget_type.as_str(), |d| d.display_name)
            });
            format!(
                "Placed: {name} (Line {} #{})",
                line_index + 1,
                widget_index + 1
            )
        }
        Some(InspectorTarget::TitleWidget { widget_index }) => {
            let name = resolve_inspected_instance(&app.inspector, &app.config).map_or("?", |w| {
                app.registry
                    .descriptor(&w.widget_type)
                    .map_or(w.widget_type.as_str(), |d| d.display_name)
            });
            format!("Placed: {name} (Title #{})", widget_index + 1)
        }
        Some(InspectorTarget::TitleSettings) => "Settings: Window Title".to_owned(),
        None => "Inspector (select a widget)".to_owned(),
    };

    let preview_cfg = app.effective_preview_config();
    let inset: u16 = if area.width >= 8 { 2 } else { 0 };
    let preview_width = usize::from(area.width.saturating_sub(inset.saturating_mul(2))).max(1);

    let mut preview_line = match &app.inspector.target {
        Some(InspectorTarget::TitleSettings) => Line::from(Span::styled(
            app.last_rendered_title.text.clone(),
            Style::default().fg(Color::White),
        )),
        _ => match app.effective_inspected_instance() {
            Some(inst) => render_instance_preview_line(
                &app.render_engine,
                &preview_cfg.globals,
                app.mock_scenario,
                &app.render_options,
                &inst,
                preview_width,
            ),
            None => Line::from(Span::styled("(none)", Style::default().fg(Color::DarkGray))),
        },
    };
    if inset > 0 {
        let mut spans = Vec::with_capacity(preview_line.spans.len() + 1);
        spans.push(Span::raw(" ".repeat(usize::from(inset))));
        spans.extend(preview_line.spans);
        preview_line = Line::from(spans);
    }

    let mut lines = vec![Line::from(Span::styled(
        header_text,
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    ))];
    if area.height >= 4 {
        lines.push(Line::raw(""));
        lines.push(preview_line);
        lines.push(Line::raw(""));
    } else if area.height == 3 {
        lines.push(preview_line);
        lines.push(Line::raw(""));
    } else if area.height == 2 {
        lines.push(preview_line);
    }
    frame.render_widget(Paragraph::new(lines), area);
}

fn render_instance_preview_line(
    engine: &crate::render::RenderEngine,
    globals: &crate::config::GlobalConfig,
    scenario: crate::widgets::MockScenario,
    render_options: &crate::render::RenderOptions,
    instance: &WidgetInstance,
    width: usize,
) -> Line<'static> {
    let mut g = globals.clone();
    g.default_padding = PaddingSpec::uniform(0);
    let cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![instance.clone()],
            ..LineConfig::default()
        }],
        globals: g,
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

fn action_pill_label(row: &InspectorRow, app: &WorkbenchApp) -> Option<String> {
    match row {
        InspectorRow::ActionAddToLine => Some(format!("+ Add to Line {}", app.selected_line + 1)),
        InspectorRow::ActionAddToTitle => Some("+ Add to Title".to_owned()),
        InspectorRow::ActionDuplicateBarWidget | InspectorRow::ActionDuplicateTitleWidget => {
            Some("+ Duplicate".to_owned())
        }
        InspectorRow::ActionRemoveBarWidget | InspectorRow::ActionRemoveTitleWidget => {
            Some("\u{00d7} Remove".to_owned())
        }
        InspectorRow::CommonLabelReset => Some("Reset label".to_owned()),
        _ => None,
    }
}

fn format_inspector_row(
    row: &InspectorRow,
    row_idx: usize,
    instance: Option<&WidgetInstance>,
    app: &WorkbenchApp,
    level: crate::render::ResolvedColorLevel,
    highlighted: bool,
    width: usize,
) -> Line<'static> {
    let icons = app.icons();
    let prefix = icons.row_prefix(highlighted);
    let row_w = u16::try_from(width).unwrap_or(u16::MAX);
    let key_style = Style::default().fg(Color::Gray);
    let val_style = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD);

    match row {
        InspectorRow::SectionHeader(title) => section_divider_line(title, width),
        InspectorRow::ActionAddToLine => {
            let label = format!("+ Add to Line {}", app.selected_line + 1);
            let mut spans = vec![Span::raw(prefix)];
            spans.extend(action_button_slot_spans(
                &label,
                highlighted,
                Color::Green,
                true,
                Color::Black,
                Color::Green,
                Some(Color::DarkGray),
                false,
                icons,
            ));
            Line::from(spans)
        }
        InspectorRow::ActionAddToTitle => {
            let mut spans = vec![Span::raw(prefix)];
            spans.extend(action_button_slot_spans(
                "+ Add to Title",
                highlighted,
                Color::Green,
                true,
                Color::Black,
                Color::Green,
                Some(Color::DarkGray),
                false,
                icons,
            ));
            Line::from(spans)
        }
        InspectorRow::ActionDuplicateBarWidget | InspectorRow::ActionDuplicateTitleWidget => {
            let mut spans = vec![Span::raw(prefix)];
            spans.extend(action_button_slot_spans(
                "+ Duplicate",
                highlighted,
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
        InspectorRow::ActionRemoveBarWidget | InspectorRow::ActionRemoveTitleWidget => {
            let mut spans = vec![Span::raw(prefix)];
            spans.extend(action_button_slot_spans(
                "\u{00d7} Remove",
                highlighted,
                Color::LightRed,
                true,
                Color::Black,
                Color::LightRed,
                Some(Color::DarkGray),
                false,
                icons,
            ));
            Line::from(spans)
        }
        InspectorRow::OptionBool {
            key,
            label,
            default,
        } => {
            let checked = instance
                .map(|i| OptionBag::from_instance(i).get_bool(key, *default))
                .unwrap_or(*default);
            split_form_row_line(
                prefix,
                label,
                key_style,
                semantic_switch_spans(checked, "On", "Off", icons),
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::OptionEnum {
            key,
            label,
            variants,
            default,
        } => {
            let allowed: Vec<&str> = variants.iter().map(|v| v.value).collect();
            let cur = instance
                .map(|i| OptionBag::from_instance(i).get_enum(key, &allowed, default))
                .unwrap_or(*default);
            split_form_row_line(
                prefix,
                label,
                key_style,
                vec![Span::styled(stepper_text(cur), val_style)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::OptionMultiSelectItem {
            key,
            variant_value,
            variant_label,
            variants,
            default,
        } => {
            let allowed: Vec<&str> = variants.iter().map(|v| v.value).collect();
            let selected = instance
                .map(|i| {
                    OptionBag::from_instance(i)
                        .get_multi_select(key, &allowed, default)
                        .iter()
                        .any(|v| v == variant_value)
                })
                .unwrap_or(false);
            let ms_prefix = format!("{prefix}  ");
            split_form_row_line(
                &ms_prefix,
                variant_label,
                key_style,
                vec![semantic_check_circle_span(selected, icons)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::OptionInt {
            key,
            label,
            min,
            max,
            default,
            ..
        } => {
            let val = instance
                .map(|i| OptionBag::from_instance(i).get_int(key, *min, *max, *default))
                .unwrap_or(*default);
            split_form_row_line(
                prefix,
                label,
                key_style,
                vec![Span::styled(stepper_text(&val.to_string()), val_style)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::OptionText {
            key,
            label,
            placeholder,
            default,
            ..
        } => {
            let editing = app.text_capture == TextCapture::InspectorText { row_index: row_idx };
            let (text, style) = if editing {
                (
                    format!("{}_", app.text_buffer),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                let v = instance
                    .map(|i| OptionBag::from_instance(i).get_str(key, default))
                    .unwrap_or(*default);
                if v.is_empty() {
                    (
                        format!("({placeholder})"),
                        Style::default().fg(Color::DarkGray),
                    )
                } else {
                    (v.to_owned(), val_style)
                }
            };
            split_form_row_line(
                prefix,
                label,
                key_style,
                vec![Span::styled(text, style)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::OptionGlyph {
            key,
            label,
            default,
            ..
        } => {
            let editing = app.text_capture == TextCapture::InspectorText { row_index: row_idx };
            let val = if editing {
                format!("{}_", app.text_buffer)
            } else if *key == "icon" {
                match instance
                    .map(icon_option_state)
                    .unwrap_or(IconOptionState::Default)
                {
                    IconOptionState::Default => {
                        let default_glyph = if app.resolved_nerd_font() {
                            instance.and_then(|inst| {
                                app.registry
                                    .get(&inst.widget_type)
                                    .and_then(|w| w.default_nerd_icon(inst))
                            })
                        } else {
                            None
                        };
                        match default_glyph {
                            Some(glyph) => format!("Default ({glyph})"),
                            None => "Default".to_owned(),
                        }
                    }
                    IconOptionState::None => "None".to_owned(),
                    IconOptionState::Custom(s) => {
                        format_symbol_display(s, app.resolved_nerd_font())
                    }
                }
            } else {
                let v = instance
                    .map(|i| OptionBag::from_instance(i).get_str(key, default))
                    .unwrap_or(*default);
                if v.is_empty() {
                    "(none)".to_owned()
                } else {
                    format_symbol_display(v, app.resolved_nerd_font())
                }
            };
            split_form_row_line(
                prefix,
                label,
                key_style,
                vec![Span::styled(
                    stepper_text(&val),
                    if editing {
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        val_style
                    },
                )],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::ColorRow { slot, label } => {
            let color = instance.and_then(|i| get_color_slot(i, slot));
            format_compact_color_row(prefix, label, color, level, icons, highlighted, row_w).0
        }
        InspectorRow::CommonCap { side, label } => {
            let raw = instance.and_then(|i| match side {
                CapSide::Start => i.start_cap.as_deref(),
                CapSide::End => i.end_cap.as_deref(),
            });
            let (text, style) = match raw {
                None => ("Inherit".to_owned(), Style::default().fg(Color::DarkGray)),
                Some("") => ("None".to_owned(), Style::default().fg(Color::Gray)),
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
                    action_pill_span("Pick", Color::Cyan, highlighted),
                ],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::CommonSeparator => {
            let raw = instance.and_then(|i| i.separator.as_deref());
            let (text, style) = match raw {
                None => ("Inherit".to_owned(), Style::default().fg(Color::DarkGray)),
                Some("") => ("None".to_owned(), Style::default().fg(Color::Gray)),
                Some(s) => (
                    format_symbol_display(s, app.resolved_nerd_font()),
                    val_style,
                ),
            };
            split_form_row_line(
                prefix,
                "Separator",
                key_style,
                vec![
                    Span::styled(text, style),
                    Span::raw("  "),
                    action_pill_span("Pick", Color::Cyan, highlighted),
                ],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::CommonLabel => {
            let editing = app.text_capture == TextCapture::InspectorText { row_index: row_idx };
            let badge = if editing {
                format!("{}_", app.text_buffer)
            } else {
                let default = instance.map_or("", |i| widget_default_label(&app.registry, i));
                let explicit = instance.and_then(|i| {
                    i.label
                        .as_deref()
                        .or_else(|| i.options.get("label").and_then(Value::as_str))
                });
                match explicit {
                    None => {
                        if default.is_empty() {
                            "(none)".to_owned()
                        } else {
                            format!("{default} (default)")
                        }
                    }
                    Some("") => {
                        if default.is_empty() {
                            "(none)".to_owned()
                        } else {
                            "(hidden)".to_owned()
                        }
                    }
                    Some(val) => val.to_owned(),
                }
            };
            split_form_row_line(
                prefix,
                "label",
                key_style,
                vec![Span::styled(
                    badge,
                    if editing {
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        val_style
                    },
                )],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::CommonLabelReset => {
            let mut spans = vec![Span::raw(prefix)];
            spans.extend(action_button_slot_spans(
                "Reset label",
                highlighted,
                Color::DarkGray,
                false,
                Color::Black,
                Color::Gray,
                Some(Color::DarkGray),
                false,
                icons,
            ));
            Line::from(spans)
        }
        InspectorRow::CommonTriBool { field, label } => {
            let val = instance.and_then(|i| match field {
                TriBoolField::Bold => i.bold,
                TriBoolField::Dim => i.dim,
                TriBoolField::DimParens => i.dim_parens,
                TriBoolField::Raw => i.raw,
            });
            split_form_row_line(
                prefix,
                label,
                key_style,
                vec![semantic_tri_bool_span(val, icons)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::CommonMerge => {
            let mode = instance.and_then(|i| i.merge).unwrap_or(MergeMode::Off);
            let txt = match mode {
                MergeMode::Off => "off",
                MergeMode::Merge => "merge",
                MergeMode::MergeNoPadding => "merge_no_padding",
            };
            split_form_row_line(
                prefix,
                "merge",
                key_style,
                vec![Span::styled(stepper_text(txt), val_style)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::CommonPaddingInfo => {
            let p = app.config.globals.default_padding;
            let muted = Style::default().fg(Color::DarkGray);
            split_form_row_line(
                prefix,
                "padding",
                muted,
                vec![Span::styled(
                    format!("L={} R={} (global)", p.left, p.right),
                    muted,
                )],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::CommonPriority => {
            let val = instance
                .and_then(|i| i.priority)
                .map_or_else(|| "128 (default)".to_owned(), |p| p.to_string());
            split_form_row_line(
                prefix,
                "priority",
                key_style,
                vec![Span::styled(stepper_text(&val), val_style)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::CommonNumberFormatMode => {
            let txt = match instance.and_then(|i| i.number_format).map(|nf| nf.mode) {
                None => "inherit",
                Some(NumberFormatMode::Compact) => "compact",
                Some(NumberFormatMode::Precise) => "precise",
                Some(NumberFormatMode::Whole) => "whole",
            };
            split_form_row_line(
                prefix,
                "number_format",
                key_style,
                vec![Span::styled(stepper_text(txt), val_style)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::CommonNumberFormatDecimals => {
            let txt = instance
                .and_then(|i| i.number_format)
                .and_then(|nf| nf.decimals)
                .map_or_else(|| "auto".to_owned(), |d| d.to_string());
            split_form_row_line(
                prefix,
                "decimals",
                key_style,
                vec![Span::styled(stepper_text(&txt), val_style)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::HideConditionRow { condition } => {
            let active = instance.is_some_and(|i| i.hide_when.contains(condition));
            let label = format!("hide_when: {}", hide_condition_label(*condition));
            split_form_row_line(
                prefix,
                &label,
                key_style,
                vec![semantic_check_circle_span(active, icons)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::TitleSeparator => {
            let editing = app.text_capture == TextCapture::TitleSeparator;
            let sep = if editing {
                format!("{}_", app.text_buffer)
            } else {
                app.config
                    .title
                    .separator
                    .clone()
                    .unwrap_or_else(|| " - ".to_owned())
            };
            split_form_row_line(
                prefix,
                "title.separator",
                key_style,
                vec![Span::styled(
                    sep,
                    if editing {
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        val_style
                    },
                )],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::TitleMaxLength => {
            let editing = app.text_capture == TextCapture::TitleMaxLength;
            let val = if editing {
                format!("{}_", app.text_buffer)
            } else {
                stepper_text(
                    &app.config
                        .title
                        .max_length
                        .map_or_else(|| "none".to_owned(), |n| n.to_string()),
                )
            };
            split_form_row_line(
                prefix,
                "title.max_length",
                key_style,
                vec![Span::styled(
                    val,
                    if editing {
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        val_style
                    },
                )],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
        InspectorRow::V2ExtensionSlot { label, value } => {
            let muted = Style::default().fg(Color::DarkGray);
            split_form_row_line(
                prefix,
                label,
                muted,
                vec![Span::styled((*value).to_owned(), muted)],
                row_w,
                highlighted,
                icons,
            )
            .0
        }
    }
}

/// Returns human-readable name for a [`HideCondition`].
#[must_use]
pub const fn hide_condition_label(cond: HideCondition) -> &'static str {
    match cond {
        HideCondition::Zero => "zero",
        HideCondition::NoVcs => "no_vcs",
        HideCondition::NoData => "no_data",
        HideCondition::Empty => "empty",
        HideCondition::DefaultValue => "default_value",
        HideCondition::Idle => "idle",
        HideCondition::MergeTargetHidden => "merge_target_hidden",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IconOptionState<'a> {
    Default,
    None,
    Custom(&'a str),
}

fn icon_option_state(inst: &WidgetInstance) -> IconOptionState<'_> {
    match inst.options.get("icon").and_then(Value::as_str) {
        None => IconOptionState::Default,
        Some(s)
            if s.chars()
                .filter(|c| !c.is_ascii_control())
                .collect::<String>()
                .trim()
                .is_empty() =>
        {
            IconOptionState::None
        }
        Some(s) => IconOptionState::Custom(s),
    }
}

fn step_icon_option(inst: &mut WidgetInstance, presets: &[&'static str], step: isize) {
    let mut cycle = Vec::with_capacity(presets.len() + 2);
    cycle.push(IconOptionState::Default);
    cycle.push(IconOptionState::None);
    for &preset in presets {
        if !preset.is_empty() {
            cycle.push(IconOptionState::Custom(preset));
        }
    }

    let cur = icon_option_state(inst);
    let next_pos = match cycle.iter().position(|state| *state == cur) {
        Some(pos) => (pos as isize + step).rem_euclid(cycle.len() as isize) as usize,
        None if step >= 0 => 0,
        None => cycle.len() - 1,
    };

    match cycle[next_pos] {
        IconOptionState::Default => {
            inst.options.remove("icon");
        }
        IconOptionState::None => {
            inst.options
                .insert("icon".to_owned(), Value::String(String::new()));
        }
        IconOptionState::Custom(glyph) => {
            inst.options
                .insert("icon".to_owned(), Value::String(glyph.to_owned()));
        }
    }
}

fn widget_default_label(registry: &WidgetRegistry, instance: &WidgetInstance) -> &'static str {
    registry
        .get(&instance.widget_type)
        .map_or("", |w| w.default_label(instance))
}

fn effective_editable_label(registry: &WidgetRegistry, instance: &WidgetInstance) -> String {
    if let Some(raw) = instance.label.as_deref() {
        return raw.to_owned();
    }
    if let Some(raw) = instance.options.get("label").and_then(Value::as_str) {
        return raw.to_owned();
    }
    widget_default_label(registry, instance).to_owned()
}

fn mutate_inspected_widget<F>(app: &mut WorkbenchApp, f: F) -> bool
where
    F: FnOnce(&mut WidgetInstance),
{
    match app.inspector.target.clone() {
        Some(InspectorTarget::GalleryWidget { widget_type }) => {
            if app.inspector.draft_widget.widget_type != widget_type {
                app.inspector.draft_widget = WidgetInstance::new(widget_type);
            }
            let before = app.inspector.draft_widget.clone();
            f(&mut app.inspector.draft_widget);
            app.inspector.draft_widget != before
        }
        Some(InspectorTarget::StatusLineWidget {
            line_index,
            widget_index,
        }) => app.mutate_config(|cfg| {
            if let Some(inst) = cfg
                .lines
                .get_mut(line_index)
                .and_then(|l| l.widgets.get_mut(widget_index))
            {
                f(inst);
            }
        }),
        Some(InspectorTarget::TitleWidget { widget_index }) => app.mutate_config(|cfg| {
            if let Some(inst) = cfg.title.widgets.get_mut(widget_index) {
                f(inst);
            }
        }),
        Some(InspectorTarget::TitleSettings) | None => false,
    }
}

/// Formats a stored symbol/cap/separator string for display in Inspector and Settings rows,
/// guaranteeing zero BMP PUA (`U+E000..=U+F8FF`) codepoints when `nerd_font` is `false`.
#[must_use]
pub(crate) fn format_symbol_display(value: &str, nerd_font: bool) -> String {
    let has_pua = value
        .chars()
        .any(|ch| matches!(ch, '\u{e000}'..='\u{f8ff}'));
    if nerd_font || !has_pua {
        return value.to_owned();
    }
    let degraded = crate::render::degrade_separator_for_nerd_font_off(value);
    if !degraded.trim().is_empty() {
        degraded
    } else {
        "(NF)".to_owned()
    }
}

fn get_color_slot(inst: &WidgetInstance, slot: &ColorSlot) -> Option<ColorSpec> {
    match slot {
        ColorSlot::Fg => inst.fg,
        ColorSlot::Bg => inst.bg,
        ColorSlot::StartCapFg => inst.start_cap_fg,
        ColorSlot::EndCapFg => inst.end_cap_fg,
        ColorSlot::Option { key } => OptionBag::from_instance(inst).get_color(key),
    }
}

fn set_color_slot(inst: &mut WidgetInstance, slot: &ColorSlot, value: Option<ColorSpec>) {
    match slot {
        ColorSlot::Fg => inst.fg = value,
        ColorSlot::Bg => inst.bg = value,
        ColorSlot::StartCapFg => inst.start_cap_fg = value,
        ColorSlot::EndCapFg => inst.end_cap_fg = value,
        ColorSlot::Option { key } => match value {
            Some(color) => {
                if let Ok(json_val) = serde_json::to_value(color) {
                    inst.options.insert(key.clone(), json_val);
                }
            }
            None => {
                inst.options.remove(key);
            }
        },
    }
}

/// Formats a single compact rounded color swatch row using split-edge alignment
/// (`<prefix><Label> ··· ● <value>  ( Pick )  ( × )`) and returns `(line, clear_offset, clear_width)`
/// so callers can register the right-aligned `( × )` pill's clickable hit rectangle accurately.
pub(crate) fn format_compact_color_row(
    prefix: &str,
    label: &str,
    color: Option<ColorSpec>,
    level: crate::render::ResolvedColorLevel,
    icons: crate::tui::icons::TuiIcons,
    highlighted: bool,
    width: u16,
) -> (Line<'static>, u16, u16) {
    let key_style = Style::default().fg(Color::Gray);
    let val_style = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD);
    let swatch = color.and_then(|c| color_spec_to_ratatui(c, level));

    let mut control_spans = Vec::new();
    if let Some(c) = color {
        let dot_color = swatch.unwrap_or(Color::White);
        let text_style = swatch.map_or(val_style, |col| {
            Style::default().fg(col).add_modifier(Modifier::BOLD)
        });
        control_spans.push(Span::styled(
            format!("{} ", icons.swatch_dot),
            Style::default().fg(dot_color),
        ));
        control_spans.push(Span::styled(format_color_display(c), text_style));
    } else {
        control_spans.push(Span::styled(
            format!("{} ", icons.swatch_dot),
            Style::default().fg(Color::DarkGray),
        ));
        control_spans.push(Span::styled(
            "Inherit",
            Style::default().fg(Color::DarkGray),
        ));
    }

    control_spans.push(Span::raw("  "));
    control_spans.push(action_pill_span("Pick", Color::Cyan, highlighted));
    control_spans.push(Span::raw("  "));

    let clear_rel_offset_usize: usize = control_spans
        .iter()
        .map(|s| display_width_plain(s.content.as_ref()))
        .sum();
    let clear_rel_offset = u16::try_from(clear_rel_offset_usize).unwrap_or(u16::MAX);
    let clear_span = action_pill_span(
        "\u{00d7}",
        if color.is_some() {
            Color::LightRed
        } else {
            Color::DarkGray
        },
        false,
    );
    let clear_w = u16::try_from(display_width_plain(clear_span.content.as_ref())).unwrap_or(5);
    control_spans.push(clear_span);

    let (line, control_start_col) = split_form_row_line(
        prefix,
        label,
        key_style,
        control_spans,
        width,
        highlighted,
        icons,
    );
    let clear_offset = control_start_col.saturating_add(clear_rel_offset);

    (line, clear_offset, clear_w)
}

/// Formats a [`ColorSpec`] for human-readable display in color-picker rows.
#[must_use]
pub fn format_color_display(color: ColorSpec) -> String {
    match color {
        ColorSpec::Basic(b) => b.as_str().to_owned(),
        ColorSpec::Ansi256(n) => format!("ansi256:{n}"),
        ColorSpec::Rgb { r, g, b } => format!("#{r:02x}{g:02x}{b:02x}"),
    }
}

const fn cycle_tri_bool(cur: Option<bool>, forward: bool) -> Option<bool> {
    if forward {
        match cur {
            None => Some(true),
            Some(true) => Some(false),
            Some(false) => None,
        }
    } else {
        match cur {
            None => Some(false),
            Some(true) => None,
            Some(false) => Some(true),
        }
    }
}

const fn cycle_number_format_mode(
    cur: Option<NumberFormatMode>,
    forward: bool,
) -> Option<NumberFormatMode> {
    if forward {
        match cur {
            None => Some(NumberFormatMode::Compact),
            Some(NumberFormatMode::Compact) => Some(NumberFormatMode::Precise),
            Some(NumberFormatMode::Precise) => Some(NumberFormatMode::Whole),
            Some(NumberFormatMode::Whole) => None,
        }
    } else {
        match cur {
            None => Some(NumberFormatMode::Whole),
            Some(NumberFormatMode::Compact) => None,
            Some(NumberFormatMode::Precise) => Some(NumberFormatMode::Compact),
            Some(NumberFormatMode::Whole) => Some(NumberFormatMode::Precise),
        }
    }
}

/// Verifies `WidgetRegistry` contains descriptors covering every `OptionKind` for tests.
#[must_use]
pub fn descriptor_for(
    registry: &WidgetRegistry,
    widget_type: &str,
) -> Option<&'static WidgetDescriptor> {
    registry.descriptor(widget_type)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigStatus, widget_ids};
    use crate::render::RenderOptions;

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

    #[test]
    fn inspector_covers_option_kinds_colors_hide_when_and_v2_slots_with_undo() {
        let mut app = test_app();
        // Line 0 widget 3 is `git_status` (has Bool options + NoVcs/Idle hide_when).
        app.inspector.inspect_bar_widget(0, 3);
        let rows = build_inspector_rows(&app);

        // Must contain remaining v2 read-only slots and omit superseded Powerline (E8).
        assert!(rows.iter().any(|r| matches!(
            r,
            InspectorRow::V2ExtensionSlot {
                label: "Gradient (E4)",
                ..
            }
        )));
        assert!(
            !rows.iter().any(|r| matches!(
                r,
                InspectorRow::V2ExtensionSlot {
                    label: "Powerline (E8)",
                    ..
                }
            )),
            "superseded Powerline (E8) placeholder must be removed from Inspector"
        );
        assert!(rows.iter().any(|r| matches!(
            r,
            InspectorRow::V2ExtensionSlot {
                label: "Custom Command (D4)",
                ..
            }
        )));

        // Toggle bold via CommonTriBool.
        let bold_idx = rows
            .iter()
            .position(|r| {
                matches!(
                    r,
                    InspectorRow::CommonTriBool {
                        field: TriBoolField::Bold,
                        ..
                    }
                )
            })
            .expect("bold row");
        assert!(apply_inspector_row(&mut app, bold_idx, 1));
        assert_eq!(app.config.lines[0].widgets[3].bold, Some(true));

        // Pick Basic 16 fg color via Visual Color Picker (Swatches tab).
        let fg_row_idx = rows
            .iter()
            .position(|r| {
                matches!(
                    r,
                    InspectorRow::ColorRow {
                        slot: ColorSlot::Fg,
                        ..
                    }
                )
            })
            .expect("fg color row");
        assert!(!apply_inspector_row(&mut app, fg_row_idx, 0));
        assert!(app.color_picker.open);
        app.color_picker.move_swatch(1, 0);
        assert!(app.apply_color_picker());
        assert!(matches!(
            app.config.lines[0].widgets[3].fg,
            Some(ColorSpec::Basic(_))
        ));

        // Open again, switch to 256 Grid and pick Ansi256.
        assert!(!apply_inspector_row(&mut app, fg_row_idx, 0));
        app.color_picker
            .set_tab(crate::tui::color_picker::ColorPickerTab::Grid256);
        app.color_picker.select_grid256(40);
        assert!(app.apply_color_picker());
        assert_eq!(
            app.config.lines[0].widgets[3].fg,
            Some(ColorSpec::Ansi256(40))
        );

        // Open again and commit Truecolor #ff8800 via quick-hex.
        assert!(!apply_inspector_row(&mut app, fg_row_idx, 0));
        app.color_picker.begin_hex_input();
        for ch in ['f', 'f', '8', '8', '0', '0'] {
            app.color_picker.push_hex_char(ch);
        }
        assert!(app.color_picker.commit_hex_input());
        assert!(app.apply_color_picker());
        assert_eq!(
            app.config.lines[0].widgets[3].fg,
            Some(ColorSpec::Rgb {
                r: 0xff,
                g: 0x88,
                b: 0x00,
            })
        );

        // Toggle E7 hide_when rule.
        let hide_idx = rows
            .iter()
            .position(|r| {
                matches!(
                    r,
                    InspectorRow::HideConditionRow {
                        condition: HideCondition::NoVcs
                    }
                )
            })
            .expect("NoVcs row");
        assert!(apply_inspector_row(&mut app, hide_idx, 0));
        assert!(
            !app.config.lines[0].widgets[3]
                .hide_when
                .contains(&HideCondition::NoVcs)
        );

        // Undo restores NoVcs.
        assert!(app.undo());
        assert!(
            app.config.lines[0].widgets[3]
                .hide_when
                .contains(&HideCondition::NoVcs)
        );

        // Click v2 slot -> does not mutate Config.
        let v2_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::V2ExtensionSlot { .. }))
            .expect("v2 row");
        let undo_len = app.history.undo_len();
        assert!(!apply_inspector_row(&mut app, v2_idx, 0));
        assert_eq!(app.history.undo_len(), undo_len);
    }

    #[test]
    fn inspector_covers_enum_int_multiselect_text_glyph_and_title_settings() {
        let mut app = test_app();
        // Test Enum, Int, Text on `context_bar` (line 0 + add).
        app.inspector
            .inspect_gallery_widget(widget_ids::CONTEXT_BAR.to_owned());
        let rows = build_inspector_rows(&app);
        let add_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::ActionAddToLine))
            .expect("add row");
        assert!(apply_inspector_row(&mut app, add_idx, 0));
        let added_idx = app.config.lines[0].widgets.len() - 1;
        assert_eq!(
            app.config.lines[0].widgets[added_idx].widget_type,
            widget_ids::CONTEXT_BAR
        );

        // Now inspecting the added status line widget (`context_bar` has width: Int, style: Enum).
        let rows2 = build_inspector_rows(&app);
        let int_idx = rows2
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionInt { key: "width", .. }))
            .expect("width int row");
        assert!(apply_inspector_row(&mut app, int_idx, 1));
        assert!(
            app.config.lines[0].widgets[added_idx]
                .options
                .contains_key("width")
        );

        let enum_idx = rows2
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionEnum { .. }))
            .expect("enum row");
        assert!(apply_inspector_row(&mut app, enum_idx, 1));

        // Test MultiSelect on `modes`.
        app.inspector
            .inspect_gallery_widget(widget_ids::MODES.to_owned());
        let mode_rows = build_inspector_rows(&app);
        let ms_idx = mode_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionMultiSelectItem { .. }))
            .expect("multiselect row");
        assert!(apply_inspector_row(&mut app, ms_idx, 0));
        assert!(app.inspector.draft_widget.options.contains_key("parts"));

        // Test Text & Glyph on `custom_text` / `custom_symbol`.
        app.inspector
            .inspect_gallery_widget(widget_ids::CUSTOM_TEXT.to_owned());
        let txt_rows = build_inspector_rows(&app);
        let txt_idx = txt_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionText { .. }))
            .expect("text row");
        apply_inspector_row(&mut app, txt_idx, 0);
        app.text_buffer = "HELLO".to_owned();
        assert!(commit_text_capture(&mut app));
        assert_eq!(
            app.inspector.draft_widget.options.get("text"),
            Some(&json!("HELLO"))
        );

        app.inspector
            .inspect_gallery_widget(widget_ids::CUSTOM_SYMBOL.to_owned());
        let glyph_rows = build_inspector_rows(&app);
        let glyph_idx = glyph_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionGlyph { .. }))
            .expect("glyph row");
        assert!(apply_inspector_row(&mut app, glyph_idx, 1));

        // Title settings (`title.separator` and `title.max_length`).
        app.inspector.inspect_title_settings();
        let t_rows = build_inspector_rows(&app);
        let sep_idx = t_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::TitleSeparator))
            .expect("title sep");
        apply_inspector_row(&mut app, sep_idx, 0);
        app.text_buffer = " :: ".to_owned();
        assert!(commit_text_capture(&mut app));
        assert_eq!(app.config.title.separator.as_deref(), Some(" :: "));

        let max_idx = t_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::TitleMaxLength))
            .expect("title max len");
        assert!(apply_inspector_row(&mut app, max_idx, 1));
        assert_eq!(app.config.title.max_length, Some(85));
    }

    #[test]
    fn inspector_covers_color_clear_invalid_hex_rejection_and_option_color_slot() {
        use crate::ingest::RenderContext;
        use crate::widgets::{
            OptionDescriptor, RenderEvalOptions, RenderedSegment, Widget, WidgetCapabilities,
            WidgetCategory, WidgetDescriptor, WidgetOutput,
        };

        struct ColorOptWidget;
        static COLOR_OPT_OPTIONS: &[OptionDescriptor] = &[OptionDescriptor {
            key: "accent",
            label: "Accent",
            description: "Custom accent color option.",
            kind: OptionKind::Color,
            default: OptionDefault::None,
        }];
        static COLOR_OPT_DESC: WidgetDescriptor = WidgetDescriptor {
            id: "test_color_opt",
            display_name: "Test Color Opt",
            description: "Test widget exposing OptionKind::Color.",
            category: WidgetCategory::LayoutComposition,
            keywords: &[],
            options: COLOR_OPT_OPTIONS,
            supported_hide_conditions: &[],
            capabilities: WidgetCapabilities::NONE,
        };
        impl Widget for ColorOptWidget {
            fn descriptor(&self) -> &'static WidgetDescriptor {
                &COLOR_OPT_DESC
            }
            fn render(
                &self,
                _ctx: &RenderContext,
                _instance: &WidgetInstance,
                _globals: &crate::config::GlobalConfig,
                _eval: RenderEvalOptions,
            ) -> WidgetOutput {
                WidgetOutput::Visible(RenderedSegment::from_text("ok"))
            }
        }

        let mut app = test_app();
        app.registry.register(ColorOptWidget).expect("register");
        app.inspector
            .inspect_gallery_widget("test_color_opt".to_owned());

        // Add to line 0 so mutations go through Config + undo stack.
        let rows = build_inspector_rows(&app);
        let add_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::ActionAddToLine))
            .expect("add row");
        assert!(apply_inspector_row(&mut app, add_idx, 0));
        let added_idx = app.config.lines[0].widgets.len() - 1;

        let rows2 = build_inspector_rows(&app);
        // Compact ColorRows for OptionKind::Color ("accent"), fg, bg, start_cap_fg, and end_cap_fg.
        let opt_color_idx = rows2
            .iter()
            .position(|r| {
                matches!(
                    r,
                    InspectorRow::ColorRow {
                        slot: ColorSlot::Option { key },
                        ..
                    } if key == "accent"
                )
            })
            .expect("option color row");
        assert_eq!(
            rows2
                .iter()
                .filter(|r| matches!(r, InspectorRow::ColorRow { .. }))
                .count(),
            5
        );

        // Set Basic 16 color on OptionKind::Color slot via Visual Color Picker.
        assert!(!apply_inspector_row(&mut app, opt_color_idx, 0));
        assert!(app.color_picker.open);
        app.color_picker.move_swatch(1, 0);
        assert!(app.apply_color_picker());
        assert!(
            app.config.lines[0].widgets[added_idx]
                .options
                .contains_key("accent")
        );

        // Open picker, enter invalid quick-hex -> hex_error set, Config & undo unmutated.
        let cfg_before = app.config.clone();
        let undo_before = app.history.undo_len();
        assert!(!apply_inspector_row(&mut app, opt_color_idx, 0));
        app.color_picker.begin_hex_input();
        for ch in ['z', 'z', 'z', 'z', 'z', 'z'] {
            app.color_picker.push_hex_char(ch);
        }
        assert!(!app.color_picker.commit_hex_input());
        assert!(app.color_picker.hex_error.is_some());
        assert_eq!(app.config, cfg_before);
        assert_eq!(app.history.undo_len(), undo_before);

        // Enter valid #12ab34 hex on OptionKind::Color slot and apply.
        app.color_picker.cancel_hex_input();
        app.color_picker.begin_hex_input();
        for ch in ['1', '2', 'a', 'b', '3', '4'] {
            app.color_picker.push_hex_char(ch);
        }
        assert!(app.color_picker.commit_hex_input());
        assert!(app.color_picker.hex_error.is_none());
        assert!(app.apply_color_picker());
        assert_eq!(
            app.config.lines[0].widgets[added_idx].options.get("accent"),
            Some(&json!("#12ab34"))
        );

        // Direct clear OptionKind::Color via clear_inspector_color_row (undoable).
        let undo_before_clear = app.history.undo_len();
        assert!(clear_inspector_color_row(&mut app, opt_color_idx));
        assert!(
            !app.config.lines[0].widgets[added_idx]
                .options
                .contains_key("accent")
        );
        assert_eq!(app.history.undo_len(), undo_before_clear + 1);
        // Clearing again when already None is a no-op.
        assert!(!clear_inspector_color_row(&mut app, opt_color_idx));

        // Also verify direct clear on common fg slot.
        let fg_row_idx = rows2
            .iter()
            .position(|r| {
                matches!(
                    r,
                    InspectorRow::ColorRow {
                        slot: ColorSlot::Fg,
                        ..
                    }
                )
            })
            .expect("fg color row");
        assert!(!apply_inspector_row(&mut app, fg_row_idx, 0));
        app.color_picker.move_swatch(2, 0);
        assert!(app.apply_color_picker());
        assert!(app.config.lines[0].widgets[added_idx].fg.is_some());
        assert!(clear_inspector_color_row(&mut app, fg_row_idx));
        assert!(app.config.lines[0].widgets[added_idx].fg.is_none());
    }

    fn line_text(line: &Line<'_>) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn inspector_common_label_gating_and_no_duplicate_options_label() {
        let mut app = test_app();

        // Label-capable widgets emit CommonLabel and CommonLabelReset directly under Common Styling.
        for id in [
            widget_ids::CONTEXT_WINDOW,
            widget_ids::MEMORY,
            widget_ids::MODEL,
            widget_ids::TOKENS,
            widget_ids::SESSION_CLOCK,
        ] {
            app.inspector.inspect_gallery_widget(id.to_owned());
            let rows = build_inspector_rows(&app);
            let common_idx = rows
                .iter()
                .position(|r| matches!(r, InspectorRow::SectionHeader(h) if h == "Common Styling"))
                .expect("Common Styling header");
            assert_eq!(rows.get(common_idx + 1), Some(&InspectorRow::CommonLabel));
            assert_eq!(
                rows.get(common_idx + 2),
                Some(&InspectorRow::CommonLabelReset)
            );
            assert!(
                !rows
                    .iter()
                    .any(|r| matches!(r, InspectorRow::OptionText { key: "label", .. })),
                "{id} must not expose duplicate options.label OptionText row"
            );
        }

        // Non-label content/layout widgets omit CommonLabel and CommonLabelReset.
        for id in [
            widget_ids::TOOL_CONFIRMATION,
            widget_ids::LINK,
            widget_ids::CUSTOM_TEXT,
            widget_ids::CUSTOM_SYMBOL,
            widget_ids::SEPARATOR,
            widget_ids::FLEX_SPACER,
        ] {
            app.inspector.inspect_gallery_widget(id.to_owned());
            let rows = build_inspector_rows(&app);
            assert!(
                !rows.iter().any(|r| matches!(
                    r,
                    InspectorRow::CommonLabel | InspectorRow::CommonLabelReset
                )),
                "{id} must omit CommonLabel and CommonLabelReset"
            );
        }

        // TitleSettings omits CommonLabel and CommonLabelReset; StatusLineWidget and TitleWidget include them.
        app.inspector.inspect_title_settings();
        let title_settings_rows = build_inspector_rows(&app);
        assert!(!title_settings_rows.iter().any(|r| matches!(
            r,
            InspectorRow::CommonLabel | InspectorRow::CommonLabelReset
        )));

        app.config.lines[0].widgets = vec![WidgetInstance::new(widget_ids::CONTEXT_WINDOW)];
        app.inspector.inspect_bar_widget(0, 0);
        let bar_rows = build_inspector_rows(&app);
        assert!(bar_rows.contains(&InspectorRow::CommonLabel));
        assert!(bar_rows.contains(&InspectorRow::CommonLabelReset));

        app.config.title.widgets = vec![WidgetInstance::new(widget_ids::MODEL)];
        app.inspector.inspect_title_widget(0);
        let title_rows = build_inspector_rows(&app);
        assert!(title_rows.contains(&InspectorRow::CommonLabel));
        assert!(title_rows.contains(&InspectorRow::CommonLabelReset));
    }

    #[test]
    fn inspector_common_label_badges_and_dynamic_tokens_default() {
        let mut app = test_app();
        let level = app.resolved_color_level();

        // 1. context_window: default "ctx"
        app.inspector
            .inspect_gallery_widget(widget_ids::CONTEXT_WINDOW.to_owned());
        let rows = build_inspector_rows(&app);
        let label_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabel))
            .expect("CommonLabel row");
        let reset_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabelReset))
            .expect("CommonLabelReset row");

        let assert_split_label = |rendered: &Line<'_>, expected_val: &str, selected: bool| {
            let text = line_text(rendered);
            if selected {
                assert!(text.starts_with("▸ label "), "got: {text:?}");
                assert!(
                    !text.contains('·'),
                    "selected row must omit leaders: {text:?}"
                );
            } else {
                assert!(text.starts_with("  label "), "got: {text:?}");
                assert!(
                    !text.contains("label:"),
                    "must omit trailing colon: {text:?}"
                );
                assert!(
                    text.contains('·'),
                    "unselected row must have dot leaders: {text:?}"
                );
            }
            assert!(
                text.ends_with(expected_val),
                "expected flush-right {expected_val:?}, got: {text:?}"
            );
        };

        let rendered_default = format_inspector_row(
            &rows[label_idx],
            label_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        assert_split_label(&rendered_default, "ctx (default)", false);

        let rendered_reset = format_inspector_row(
            &rows[reset_idx],
            reset_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        assert_eq!(line_text(&rendered_reset), "  ( Reset label )");
        assert_eq!(rendered_reset.spans[1].style.fg, Some(Color::DarkGray));

        // Explicit custom label "C" -> C
        app.inspector.draft_widget.label = Some("C".to_owned());
        let rendered_custom = format_inspector_row(
            &rows[label_idx],
            label_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        assert_split_label(&rendered_custom, "C", false);

        // Explicit empty hide "" on non-empty default -> (hidden)
        app.inspector.draft_widget.label = Some(String::new());
        let rendered_hidden = format_inspector_row(
            &rows[label_idx],
            label_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        assert_split_label(&rendered_hidden, "(hidden)", false);

        // Active text capture -> <buffer>_
        app.text_capture = TextCapture::InspectorText {
            row_index: label_idx,
        };
        app.text_buffer = "CT".to_owned();
        let rendered_editing = format_inspector_row(
            &rows[label_idx],
            label_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            true,
            40,
        );
        assert_split_label(&rendered_editing, "CT_", true);
        assert_eq!(
            rendered_editing.spans.last().unwrap().style.fg,
            Some(Color::Yellow)
        );
        app.text_capture = TextCapture::None;
        app.text_buffer.clear();

        // 2. model: default "" -> (none) for both None and Some("")
        app.inspector
            .inspect_gallery_widget(widget_ids::MODEL.to_owned());
        let model_rows = build_inspector_rows(&app);
        let model_label_idx = model_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabel))
            .expect("CommonLabel row");
        let model_none = format_inspector_row(
            &model_rows[model_label_idx],
            model_label_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        assert_split_label(&model_none, "(none)", false);

        // 3. tokens: dynamically updates default badge as mode cycles split -> total -> input -> output -> cached
        app.inspector
            .inspect_gallery_widget(widget_ids::TOKENS.to_owned());
        let tok_rows = build_inspector_rows(&app);
        let mode_idx = tok_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionEnum { key: "mode", .. }))
            .expect("tokens mode row");
        let tok_label_idx = tok_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabel))
            .expect("tokens CommonLabel row");

        let expected = [
            ("split", "(none)"),
            ("total", "tok (default)"),
            ("input", "in (default)"),
            ("output", "out (default)"),
            ("cached", "cached (default)"),
        ];
        for (i, (expected_mode, expected_val)) in expected.iter().enumerate() {
            if i > 0 {
                assert!(apply_inspector_row(&mut app, mode_idx, 1));
                assert_eq!(
                    app.inspector
                        .draft_widget
                        .options
                        .get("mode")
                        .and_then(Value::as_str),
                    Some(*expected_mode)
                );
            }
            let rendered = format_inspector_row(
                &tok_rows[tok_label_idx],
                tok_label_idx,
                Some(&app.inspector.draft_widget),
                &app,
                level,
                false,
                40,
            );
            assert_split_label(&rendered, expected_val, false);
        }
    }

    #[test]
    fn inspector_common_label_edit_hide_normalize_legacy_cleanup_reset_and_undo() {
        let mut app = test_app();
        app.config.lines[0].widgets = vec![
            WidgetInstance::new(widget_ids::CONTEXT_WINDOW),
            WidgetInstance::new(widget_ids::MODEL),
            {
                let mut legacy = WidgetInstance::new(widget_ids::SESSION_CLOCK);
                legacy.options.insert("label".to_owned(), json!("old"));
                legacy
            },
        ];

        // Inspect context_window (default "ctx") on line 0.
        app.inspector.inspect_bar_widget(0, 0);
        let rows = build_inspector_rows(&app);
        let label_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabel))
            .expect("CommonLabel row");
        let reset_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabelReset))
            .expect("CommonLabelReset row");

        // Horizontal steps (h/l) on CommonLabel and CommonLabelReset are safe no-ops.
        assert!(!apply_inspector_row(&mut app, label_idx, 1));
        assert_eq!(app.text_capture, TextCapture::None);
        assert!(!apply_inspector_row(&mut app, reset_idx, -1));
        assert_eq!(app.config.lines[0].widgets[0].label, None);

        // Activate CommonLabel -> pre-fills "ctx"; commit "CTX".
        assert!(!apply_inspector_row(&mut app, label_idx, 0));
        assert_eq!(
            app.text_capture,
            TextCapture::InspectorText {
                row_index: label_idx
            }
        );
        assert_eq!(app.text_buffer, "ctx");
        app.text_buffer = "CTX".to_owned();
        assert!(commit_text_capture(&mut app));
        assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some("CTX"));

        // Re-open -> pre-fills "CTX"; clear to "" -> persists Some("").
        apply_inspector_row(&mut app, label_idx, 0);
        assert_eq!(app.text_buffer, "CTX");
        app.text_buffer.clear();
        assert!(commit_text_capture(&mut app));
        assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some(""));

        // Reset label -> restores None with undo/redo.
        assert!(apply_inspector_row(&mut app, reset_idx, 0));
        assert_eq!(app.config.lines[0].widgets[0].label, None);
        assert!(app.undo());
        assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some(""));
        assert!(app.undo());
        assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some("CTX"));
        assert!(app.redo());
        assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some(""));
        assert!(app.redo());
        assert_eq!(app.config.lines[0].widgets[0].label, None);

        // Committing exact default "ctx" normalizes to None without pushing a no-op change.
        let undo_before = app.history.undo_len();
        apply_inspector_row(&mut app, label_idx, 0);
        assert_eq!(app.text_buffer, "ctx");
        assert!(!commit_text_capture(&mut app));
        assert_eq!(app.config.lines[0].widgets[0].label, None);
        assert_eq!(app.history.undo_len(), undo_before);

        // Empty-default widget (`model`): "AI" -> Some("AI"), "" -> None.
        app.inspector.inspect_bar_widget(0, 1);
        let model_rows = build_inspector_rows(&app);
        let model_label_idx = model_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabel))
            .expect("model CommonLabel");
        apply_inspector_row(&mut app, model_label_idx, 0);
        assert_eq!(app.text_buffer, "");
        app.text_buffer = "AI".to_owned();
        assert!(commit_text_capture(&mut app));
        assert_eq!(app.config.lines[0].widgets[1].label.as_deref(), Some("AI"));
        apply_inspector_row(&mut app, model_label_idx, 0);
        assert_eq!(app.text_buffer, "AI");
        app.text_buffer.clear();
        assert!(commit_text_capture(&mut app));
        assert_eq!(app.config.lines[0].widgets[1].label, None);

        // Legacy options["label"] = "old" on session_clock: pre-fills "old", cleans up on edit and reset.
        app.inspector.inspect_bar_widget(0, 2);
        let sc_rows = build_inspector_rows(&app);
        let sc_label_idx = sc_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabel))
            .expect("session_clock CommonLabel");
        let sc_reset_idx = sc_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabelReset))
            .expect("session_clock CommonLabelReset");

        apply_inspector_row(&mut app, sc_label_idx, 0);
        assert_eq!(app.text_buffer, "old");
        app.text_buffer = "new".to_owned();
        assert!(commit_text_capture(&mut app));
        assert_eq!(app.config.lines[0].widgets[2].label.as_deref(), Some("new"));
        assert!(!app.config.lines[0].widgets[2].options.contains_key("label"));

        // Undo back to legacy state, then verify [Reset label] clears legacy options["label"].
        assert!(app.undo());
        assert_eq!(app.config.lines[0].widgets[2].label, None);
        assert_eq!(
            app.config.lines[0].widgets[2].options.get("label"),
            Some(&json!("old"))
        );
        assert!(apply_inspector_row(&mut app, sc_reset_idx, 0));
        assert_eq!(app.config.lines[0].widgets[2].label, None);
        assert!(!app.config.lines[0].widgets[2].options.contains_key("label"));
    }

    #[test]
    fn inspector_option_text_persists_empty_override_only_for_non_empty_default() {
        let mut app = test_app();

        // Non-empty default: `cli_version` `prefix` (default "v").
        app.inspector
            .inspect_gallery_widget(widget_ids::CLI_VERSION.to_owned());
        let cv_rows = build_inspector_rows(&app);
        let prefix_idx = cv_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionText { key: "prefix", .. }))
            .expect("cli_version prefix OptionText row");

        // Pre-fills default "v"; clearing to "" stores Value::String("").
        apply_inspector_row(&mut app, prefix_idx, 0);
        assert_eq!(app.text_buffer, "v");
        app.text_buffer.clear();
        assert!(commit_text_capture(&mut app));
        assert_eq!(
            app.inspector.draft_widget.options.get("prefix"),
            Some(&json!(""))
        );

        // Re-opening pre-fills ""; committing "v" removes the option key.
        apply_inspector_row(&mut app, prefix_idx, 0);
        assert_eq!(app.text_buffer, "");
        app.text_buffer = "v".to_owned();
        assert!(commit_text_capture(&mut app));
        assert!(!app.inspector.draft_widget.options.contains_key("prefix"));

        // Committing non-default value stores it.
        apply_inspector_row(&mut app, prefix_idx, 0);
        app.text_buffer = "rel-".to_owned();
        assert!(commit_text_capture(&mut app));
        assert_eq!(
            app.inspector.draft_widget.options.get("prefix"),
            Some(&json!("rel-"))
        );

        // Empty default: `custom_text` `text` (default "").
        app.inspector
            .inspect_gallery_widget(widget_ids::CUSTOM_TEXT.to_owned());
        let ct_rows = build_inspector_rows(&app);
        let text_idx = ct_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionText { key: "text", .. }))
            .expect("custom_text text OptionText row");

        apply_inspector_row(&mut app, text_idx, 0);
        app.text_buffer = "HELLO".to_owned();
        assert!(commit_text_capture(&mut app));
        assert_eq!(
            app.inspector.draft_widget.options.get("text"),
            Some(&json!("HELLO"))
        );

        apply_inspector_row(&mut app, text_idx, 0);
        app.text_buffer.clear();
        assert!(commit_text_capture(&mut app));
        assert!(!app.inspector.draft_widget.options.contains_key("text"));
    }

    #[test]
    fn inspector_quota_dynamic_default_labels_and_hint_footer_adaptive_rendering() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        use ratatui::buffer::Buffer;

        fn buffer_text(buf: &Buffer) -> String {
            let mut out = String::new();
            for y in buf.area.top()..buf.area.bottom() {
                let mut row = String::new();
                for x in buf.area.left()..buf.area.right() {
                    row.push_str(buf[(x, y)].symbol());
                }
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(row.trim_end());
            }
            out
        }

        let mut app = test_app();
        let level = app.resolved_color_level();
        app.inspector
            .inspect_gallery_widget(widget_ids::QUOTA.to_owned());
        let rows = build_inspector_rows(&app);

        let selection_idx = rows
            .iter()
            .position(|r| {
                matches!(
                    r,
                    InspectorRow::OptionEnum {
                        key: "selection",
                        ..
                    }
                )
            })
            .expect("quota selection row");
        let window_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionEnum { key: "window", .. }))
            .expect("quota window row");
        let bucket_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionText { key: "bucket", .. }))
            .expect("quota bucket row");
        let label_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabel))
            .expect("quota CommonLabel row");

        // 1. Dynamic quota default label badges across window & selection.
        let render_label = |app: &WorkbenchApp| -> String {
            let line = format_inspector_row(
                &rows[label_idx],
                label_idx,
                Some(&app.inspector.draft_widget),
                app,
                level,
                false,
                40,
            );
            line_text(&line)
        };

        assert!(render_label(&app).starts_with("  label "));
        assert!(render_label(&app).ends_with("5h (default)"));
        assert!(apply_inspector_row(&mut app, window_idx, 1)); // weekly
        assert!(render_label(&app).ends_with("7d (default)"));
        assert!(apply_inspector_row(&mut app, window_idx, 1)); // any
        assert!(render_label(&app).ends_with("quota (default)"));

        // selection -> all with window=any => (none), then 5h => 5h (default), weekly => 7d (default)
        assert!(apply_inspector_row(&mut app, selection_idx, -1)); // active_model -> all
        assert!(render_label(&app).ends_with("(none)"));
        assert!(apply_inspector_row(&mut app, window_idx, 1)); // 5h
        assert!(render_label(&app).ends_with("5h (default)"));
        assert!(apply_inspector_row(&mut app, window_idx, 1)); // weekly
        assert!(render_label(&app).ends_with("7d (default)"));

        // selection -> specific: weekly bucket => 7d (default), suffixless => quota (default)
        assert!(apply_inspector_row(&mut app, selection_idx, -1)); // specific
        apply_inspector_row(&mut app, bucket_idx, 0);
        app.text_buffer = "gemini-weekly".to_owned();
        assert!(commit_text_capture(&mut app));
        assert!(render_label(&app).ends_with("7d (default)"));
        apply_inspector_row(&mut app, bucket_idx, 0);
        app.text_buffer = "custom-tier".to_owned();
        assert!(commit_text_capture(&mut app));
        assert!(render_label(&app).ends_with("quota (default)"));

        // 2. inspector_row_hint checks for quota.window and CommonLabel.
        let quota_desc = app.registry.descriptor(widget_ids::QUOTA);
        let window_hint = inspector_row_hint(
            &rows[window_idx],
            Some(&app.inspector.draft_widget),
            quota_desc,
        )
        .expect("quota.window hint");
        assert!(window_hint.contains("\"5h\"/\"weekly\""));
        assert!(window_hint.contains("\"any\" picks lowest remaining"));

        let label_hint = inspector_row_hint(
            &rows[label_idx],
            Some(&app.inspector.draft_widget),
            quota_desc,
        )
        .expect("CommonLabel hint");
        assert!(label_hint.contains("Override display label"));

        // 3. Adaptive footer height & row_rects isolation across viewport heights.
        app.inspector.selected_row = window_idx;
        let render_at = |app: &mut WorkbenchApp, w: u16, h: u16| -> Buffer {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).expect("test terminal");
            terminal
                .draw(|frame| render_inspector(frame, app, Rect::new(0, 0, w, h)))
                .expect("draw inspector");
            terminal.backend().buffer().clone()
        };

        // Tall pane (46x15): preview_h=4 (borderless clean margin), footer_h=3 -> vis_rows=8.
        let tall_buf = render_at(&mut app, 46, 15);
        assert_eq!(app.inspector.last_visible_rows, 8);
        assert!(
            app.inspector
                .row_rects
                .iter()
                .all(|(_, r)| r.y >= 4 && r.bottom() <= 12),
            "row_rects must sit below 4-row preview margin and not overlap 3-row footer"
        );
        let tall_text = buffer_text(&tall_buf);
        assert!(tall_text.contains("lowest remaining in active family."));
        let footer_cell = &tall_buf[(0, 12)];
        assert_eq!(footer_cell.fg, Color::DarkGray);
        assert!(footer_cell.modifier.contains(Modifier::DIM));

        // Medium pane (46x9, 6..=9): preview_h=3, footer_h=2 -> vis_rows=4.
        let _med_buf = render_at(&mut app, 46, 9);
        assert_eq!(app.inspector.last_visible_rows, 4);
        assert!(
            app.inspector
                .row_rects
                .iter()
                .all(|(_, r)| r.y >= 3 && r.bottom() <= 7)
        );

        // Compact pane (46x6, 6..=7): preview_h=3, footer_h=1 -> vis_rows=2.
        let _compact_buf = render_at(&mut app, 46, 6);
        assert_eq!(app.inspector.last_visible_rows, 2);
        assert!(
            app.inspector
                .row_rects
                .iter()
                .all(|(_, r)| r.y >= 3 && r.bottom() <= 5)
        );

        // Ultra-short pane (46x5, <6): footer_h=0, vis_rows=3, no footer rendered.
        let short_buf = render_at(&mut app, 46, 5);
        assert_eq!(app.inspector.last_visible_rows, 3);
        assert!(!buffer_text(&short_buf).contains("filter matching windows"));

        // Minimal pane (46x3, <4): preview_h=1, footer_h=0, vis_rows=2.
        let _tiny_buf = render_at(&mut app, 46, 3);
        assert_eq!(app.inspector.last_visible_rows, 2);
    }

    #[test]
    fn inspector_draft_vs_placed_headers_and_duplicate_action_with_undo() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        use ratatui::buffer::Buffer;

        fn buffer_text(buf: &Buffer) -> String {
            let mut out = String::new();
            for y in buf.area.top()..buf.area.bottom() {
                let mut row = String::new();
                for x in buf.area.left()..buf.area.right() {
                    row.push_str(buf[(x, y)].symbol());
                }
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(row.trim_end());
            }
            out
        }

        let render_inspector_text = |app: &mut WorkbenchApp| -> String {
            let mut terminal = Terminal::new(TestBackend::new(50, 14)).expect("test terminal");
            terminal
                .draw(|frame| render_inspector(frame, app, Rect::new(0, 0, 50, 14)))
                .expect("draw inspector");
            buffer_text(terminal.backend().buffer())
        };

        let mut app = test_app();

        // 1. Gallery draft header: `Draft: Quota (Gallery)`
        app.inspector
            .inspect_gallery_widget(widget_ids::QUOTA.to_owned());
        assert!(render_inspector_text(&mut app).contains("Draft: Quota (Gallery)"));

        // 2. Placed bar widget header: `Placed: Quota (Line 1 #2)` + `[+ Duplicate]` action
        let mut custom_quota = WidgetInstance::new(widget_ids::QUOTA);
        custom_quota.label = Some("5hQ".to_owned());
        app.config.lines[0].widgets = vec![
            WidgetInstance::new(widget_ids::AGENT_STATE),
            custom_quota,
            WidgetInstance::new(widget_ids::MODEL),
        ];
        app.select_line(0);
        app.selected_bar_widget = Some((0, 1));
        app.inspector.inspect_bar_widget(0, 1);

        let bar_text = render_inspector_text(&mut app);
        assert!(bar_text.contains("Placed: Quota (Line 1 #2)"));
        assert!(bar_text.contains("( + Duplicate )"));
        assert!(bar_text.contains("( × Remove )"));
        assert!(!bar_text.contains("[Apply]"));

        let bar_rows = build_inspector_rows(&app);
        let dup_bar_idx = bar_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::ActionDuplicateBarWidget))
            .expect("ActionDuplicateBarWidget row");
        let bar_hint = inspector_row_hint(&bar_rows[dup_bar_idx], None, None).unwrap();
        assert!(bar_hint.contains("Duplicate this widget"));

        assert!(apply_inspector_row(&mut app, dup_bar_idx, 0));
        assert_eq!(app.config.lines[0].widgets.len(), 4);
        assert_eq!(
            app.config.lines[0].widgets[2].widget_type,
            widget_ids::QUOTA
        );
        assert_eq!(app.config.lines[0].widgets[2].label.as_deref(), Some("5hQ"));
        assert_eq!(app.selected_bar_widget, Some((0, 2)));
        assert_eq!(
            app.inspector.target,
            Some(InspectorTarget::StatusLineWidget {
                line_index: 0,
                widget_index: 2,
            })
        );
        assert!(render_inspector_text(&mut app).contains("Placed: Quota (Line 1 #3)"));

        // Undo / redo bar duplication
        assert!(app.undo());
        assert_eq!(app.config.lines[0].widgets.len(), 3);
        assert!(app.redo());
        assert_eq!(app.config.lines[0].widgets.len(), 4);

        // 3. Placed title widget header: `Placed: Model (Title #1)` + `[+ Duplicate]`
        app.config.title.widgets = vec![WidgetInstance::new(widget_ids::MODEL)];
        app.selected_title_widget = Some(0);
        app.inspector.inspect_title_widget(0);

        let title_text = render_inspector_text(&mut app);
        assert!(title_text.contains("Placed: Model (Title #1)"));
        assert!(title_text.contains("( + Duplicate )"));
        assert!(title_text.contains("( × Remove )"));
        let title_rows = build_inspector_rows(&app);
        let dup_title_idx = title_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::ActionDuplicateTitleWidget))
            .expect("ActionDuplicateTitleWidget row");
        assert!(apply_inspector_row(&mut app, dup_title_idx, 0));
        assert_eq!(app.config.title.widgets.len(), 2);
        assert_eq!(app.selected_title_widget, Some(1));
        assert_eq!(
            app.inspector.target,
            Some(InspectorTarget::TitleWidget { widget_index: 1 })
        );
        assert!(render_inspector_text(&mut app).contains("Placed: Model (Title #2)"));

        assert!(app.undo());
        assert_eq!(app.config.title.widgets.len(), 1);

        // 4. TitleSettings header: `Settings: Window Title`
        app.inspector.inspect_title_settings();
        assert!(render_inspector_text(&mut app).contains("Settings: Window Title"));
    }

    #[test]
    fn inspector_three_state_icon_cycle_display_text_commit_and_non_icon_preservation() {
        use crate::config::NerdFontMode;

        let mut app = test_app();
        app.config.globals.nerd_font = NerdFontMode::On;
        app.config.lines[0].widgets = vec![
            WidgetInstance::new(widget_ids::AGENT_STATE),
            WidgetInstance::new(widget_ids::CONTEXT_BAR),
            WidgetInstance::new(widget_ids::CUSTOM_SYMBOL),
        ];

        // 1. `agent_state` defines default_nerd_icon = Some("\u{f135}").
        app.inspector.inspect_bar_widget(0, 0);
        let rows = build_inspector_rows(&app);
        let icon_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionGlyph { key: "icon", .. }))
            .expect("agent_state icon OptionGlyph row");
        let level = app.resolved_color_level();

        let render_icon_row = |app: &WorkbenchApp, idx: usize| -> String {
            let inst = resolve_inspected_instance(&app.inspector, &app.config);
            let r = build_inspector_rows(app);
            let line = format_inspector_row(&r[idx], idx, inst, app, level, false, 40);
            line_text(&line)
        };

        // Initial omitted state -> Default (<glyph>) when Nerd Font is On, Default when Off.
        assert!(!app.config.lines[0].widgets[0].options.contains_key("icon"));
        let default_nf = render_icon_row(&app, icon_idx);
        assert!(
            default_nf.starts_with("  Icon ") && default_nf.ends_with("‹ Default (\u{f135}) ›")
        );
        let hint = inspector_row_hint(
            &rows[icon_idx],
            Some(&app.config.lines[0].widgets[0]),
            app.registry.descriptor(widget_ids::AGENT_STATE),
        )
        .expect("icon hint");
        assert_eq!(
            hint,
            "Icon prefix: Default uses Nerd Font glyph when enabled; choose None to render nothing."
        );

        app.config.globals.nerd_font = NerdFontMode::Off;
        let default_off = render_icon_row(&app, icon_idx);
        assert!(default_off.starts_with("  Icon ") && default_off.ends_with("‹ Default ›"));
        app.config.globals.nerd_font = NerdFontMode::On;

        // Step +1: Default -> None (stores explicit "").
        assert!(apply_inspector_row(&mut app, icon_idx, 1));
        assert_eq!(
            app.config.lines[0].widgets[0].options.get("icon"),
            Some(&json!(""))
        );
        assert!(render_icon_row(&app, icon_idx).ends_with("‹ None ›"));

        // Step +1: None -> Custom("●") (first non-empty preset).
        assert!(apply_inspector_row(&mut app, icon_idx, 1));
        assert_eq!(
            app.config.lines[0].widgets[0].options.get("icon"),
            Some(&json!("●"))
        );
        assert!(render_icon_row(&app, icon_idx).ends_with("‹ ● ›"));

        // Step -1 twice: Custom("●") -> None -> Default.
        assert!(apply_inspector_row(&mut app, icon_idx, -1));
        assert_eq!(
            app.config.lines[0].widgets[0].options.get("icon"),
            Some(&json!(""))
        );
        assert!(render_icon_row(&app, icon_idx).ends_with("‹ None ›"));

        assert!(apply_inspector_row(&mut app, icon_idx, -1));
        assert!(!app.config.lines[0].widgets[0].options.contains_key("icon"));
        assert!(render_icon_row(&app, icon_idx).ends_with("‹ Default (\u{f135}) ›"));

        // Wraparound: step -1 from Default -> last non-empty preset; step +1 -> Default.
        assert!(apply_inspector_row(&mut app, icon_idx, -1));
        assert_eq!(
            app.config.lines[0].widgets[0].options.get("icon"),
            Some(&json!("\u{f0c1}"))
        );
        assert!(apply_inspector_row(&mut app, icon_idx, 1));
        assert!(!app.config.lines[0].widgets[0].options.contains_key("icon"));

        // Unlisted custom string: +1 -> Default, -1 -> last preset.
        app.config.lines[0].widgets[0]
            .options
            .insert("icon".to_owned(), json!("★"));
        assert!(render_icon_row(&app, icon_idx).ends_with("‹ ★ ›"));
        assert!(apply_inspector_row(&mut app, icon_idx, 1));
        assert!(!app.config.lines[0].widgets[0].options.contains_key("icon"));

        app.config.lines[0].widgets[0]
            .options
            .insert("icon".to_owned(), json!("★"));
        assert!(apply_inspector_row(&mut app, icon_idx, -1));
        assert_eq!(
            app.config.lines[0].widgets[0].options.get("icon"),
            Some(&json!("\u{f0c1}"))
        );

        // Text capture commit on key == "icon" preserves empty string "" as None.
        app.text_capture = TextCapture::InspectorText {
            row_index: icon_idx,
        };
        app.text_buffer.clear();
        assert!(commit_text_capture(&mut app));
        assert_eq!(
            app.config.lines[0].widgets[0].options.get("icon"),
            Some(&json!(""))
        );
        assert!(render_icon_row(&app, icon_idx).ends_with("‹ None ›"));

        // Undo / redo across text commit -> wrap -> Default.
        assert!(app.undo());
        assert_eq!(
            app.config.lines[0].widgets[0].options.get("icon"),
            Some(&json!("\u{f0c1}"))
        );
        assert!(app.redo());
        assert_eq!(
            app.config.lines[0].widgets[0].options.get("icon"),
            Some(&json!(""))
        );

        // 2. Widget with ICON_OPTION and no default_nerd_icon (`context_bar`) displays `Default` even with NF On.
        app.inspector.inspect_bar_widget(0, 1);
        let cb_rows = build_inspector_rows(&app);
        let cb_icon_idx = cb_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionGlyph { key: "icon", .. }))
            .expect("context_bar icon row");
        assert!(render_icon_row(&app, cb_icon_idx).ends_with("‹ Default ›"));

        // 3. Non-icon OptionGlyph (`custom_symbol` key == "symbol") preserves legacy behavior.
        app.inspector.inspect_bar_widget(0, 2);
        let sym_rows = build_inspector_rows(&app);
        let sym_idx = sym_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionGlyph { key: "symbol", .. }))
            .expect("custom_symbol symbol row");
        let sym_text = render_icon_row(&app, sym_idx);
        assert!(sym_text.starts_with("  Symbol ") && sym_text.ends_with("‹ * ›"));
        assert!(apply_inspector_row(&mut app, sym_idx, 1));
        assert_eq!(
            app.config.lines[0].widgets[2].options.get("symbol"),
            Some(&json!("|"))
        );
        app.text_capture = TextCapture::InspectorText { row_index: sym_idx };
        app.text_buffer.clear();
        assert!(commit_text_capture(&mut app));
        assert!(
            !app.config.lines[0].widgets[2]
                .options
                .contains_key("symbol")
        );
        let sym_hint = inspector_row_hint(
            &sym_rows[sym_idx],
            Some(&app.config.lines[0].widgets[2]),
            app.registry.descriptor(widget_ids::CUSTOM_SYMBOL),
        )
        .expect("symbol hint");
        assert_eq!(sym_hint, "Static glyph or symbol rendered as an icon span.");
    }

    #[test]
    fn inspector_option_a_semantic_controls_dividers_steppers_and_exact_action_rects() {
        use crate::config::NerdFontMode;
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let mut app = test_app();
        app.config.globals.nerd_font = NerdFontMode::Off;
        let level = app.resolved_color_level();

        // 1. Gallery widget (`git_status`): ActionAddToLine & ActionAddToTitle exact pill rects.
        app.inspector
            .inspect_gallery_widget(widget_ids::GIT_STATUS.to_owned());
        let rows = build_inspector_rows(&app);
        let mut terminal = Terminal::new(TestBackend::new(48, 30)).expect("test terminal");
        terminal
            .draw(|frame| render_inspector(frame, &mut app, Rect::new(0, 0, 48, 30)))
            .expect("draw inspector");

        let add_line_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::ActionAddToLine))
            .expect("ActionAddToLine");
        let add_title_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::ActionAddToTitle))
            .expect("ActionAddToTitle");

        let add_line_rect = app
            .inspector
            .row_rects
            .iter()
            .find(|(i, _)| *i == add_line_idx)
            .expect("add line rect")
            .1;
        assert_eq!(add_line_rect.x, 2);
        assert_eq!(
            usize::from(add_line_rect.width),
            display_width_plain("( + Add to Line 1 )")
        );
        // Trailing blank space past the pill is not part of the click rect.
        assert_eq!(
            app.inspector
                .hit_test_row(add_line_rect.right(), add_line_rect.y),
            None
        );
        assert_eq!(
            app.inspector.hit_test_row(add_line_rect.x, add_line_rect.y),
            Some(add_line_idx)
        );

        let add_title_rect = app
            .inspector
            .row_rects
            .iter()
            .find(|(i, _)| *i == add_title_idx)
            .expect("add title rect")
            .1;
        assert_eq!(add_title_rect.x, 2);
        assert_eq!(
            usize::from(add_title_rect.width),
            display_width_plain("( + Add to Title )")
        );

        // 2. Section header divider fills exact pane width.
        let sec_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::SectionHeader(h) if h == "Common Styling"))
            .expect("Common Styling header");
        let sec_line = format_inspector_row(
            &rows[sec_idx],
            sec_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            32,
        );
        let sec_text = line_text(&sec_line);
        assert!(sec_text.starts_with("── Common Styling ─"));
        assert_eq!(display_width_plain(&sec_text), 32);

        // 3. OptionBool uses color-coded semantic switch in UTF-8 and Nerd Font modes.
        let bool_idx = rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionBool { .. }))
            .expect("OptionBool row");
        let bool_line_utf8 = format_inspector_row(
            &rows[bool_idx],
            bool_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        let bool_text_utf8 = line_text(&bool_line_utf8);
        assert!(
            bool_text_utf8.contains("(─●) On") || bool_text_utf8.contains("(○─) Off"),
            "expected UTF-8 semantic switch, got: {bool_text_utf8}"
        );
        app.config.globals.nerd_font = NerdFontMode::On;
        let bool_line_nf = format_inspector_row(
            &rows[bool_idx],
            bool_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        let bool_text_nf = line_text(&bool_line_nf);
        assert!(
            bool_text_nf.contains("\u{f205} On") || bool_text_nf.contains("\u{f204} Off"),
            "expected Nerd Font semantic switch, got: {bool_text_nf}"
        );
        app.config.globals.nerd_font = NerdFontMode::Off;

        // 4. CommonTriBool uses semantic_tri_bool_span (◐ Inherit / ● On / ○ Off).
        let bold_idx = rows
            .iter()
            .position(|r| {
                matches!(
                    r,
                    InspectorRow::CommonTriBool {
                        field: TriBoolField::Bold,
                        ..
                    }
                )
            })
            .expect("bold row");
        let tri_inherit = format_inspector_row(
            &rows[bold_idx],
            bold_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        let tri_inherit_text = line_text(&tri_inherit);
        assert!(tri_inherit_text.starts_with("  bold ") && tri_inherit_text.ends_with("◐ Inherit"));
        assert!(tri_inherit_text.contains('·'));
        assert_eq!(
            tri_inherit.spans.last().unwrap().style.fg,
            Some(Color::Gray)
        );

        app.inspector.draft_widget.bold = Some(true);
        let tri_on = format_inspector_row(
            &rows[bold_idx],
            bold_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        let tri_on_text = line_text(&tri_on);
        assert!(tri_on_text.starts_with("  bold ") && tri_on_text.ends_with("● On"));
        assert_eq!(tri_on.spans.last().unwrap().style.fg, Some(Color::Green));
        assert!(
            tri_on
                .spans
                .last()
                .unwrap()
                .style
                .add_modifier
                .contains(Modifier::BOLD)
        );

        app.inspector.draft_widget.bold = Some(false);
        let tri_off = format_inspector_row(
            &rows[bold_idx],
            bold_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        let tri_off_text = line_text(&tri_off);
        assert!(tri_off_text.starts_with("  bold ") && tri_off_text.ends_with("○ Off"));
        assert_eq!(tri_off.spans.last().unwrap().style.fg, Some(Color::Gray));

        // 5. HideConditionRow aligns check-circle flush-right with dimmed dot leader.
        let hide_idx = rows
            .iter()
            .position(|r| {
                matches!(
                    r,
                    InspectorRow::HideConditionRow {
                        condition: HideCondition::NoVcs
                    }
                )
            })
            .expect("NoVcs row");
        app.inspector.draft_widget.hide_when = vec![HideCondition::NoVcs];
        let hide_checked = format_inspector_row(
            &rows[hide_idx],
            hide_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        let hide_checked_text = line_text(&hide_checked);
        assert!(
            hide_checked_text.starts_with("  hide_when: no_vcs ")
                && hide_checked_text.ends_with('◉'),
            "got: {hide_checked_text:?}"
        );
        assert_eq!(
            hide_checked.spans.last().unwrap().style.fg,
            Some(Color::Green)
        );
        app.inspector.draft_widget.hide_when.clear();
        let hide_unchecked = format_inspector_row(
            &rows[hide_idx],
            hide_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        let hide_unchecked_text = line_text(&hide_unchecked);
        assert!(
            hide_unchecked_text.starts_with("  hide_when: no_vcs ")
                && hide_unchecked_text.ends_with('○'),
            "got: {hide_unchecked_text:?}"
        );
        assert_eq!(
            hide_unchecked.spans.last().unwrap().style.fg,
            Some(Color::Gray)
        );

        // 6. OptionMultiSelectItem aligns check-circle flush-right.
        app.inspector
            .inspect_gallery_widget(widget_ids::MODES.to_owned());
        let mode_rows = build_inspector_rows(&app);
        let ms_idx = mode_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::OptionMultiSelectItem { .. }))
            .expect("OptionMultiSelectItem row");
        let ms_line = format_inspector_row(
            &mode_rows[ms_idx],
            ms_idx,
            Some(&app.inspector.draft_widget),
            &app,
            level,
            false,
            40,
        );
        let ms_text = line_text(&ms_line);
        assert!(
            ms_text.ends_with('◉') || ms_text.ends_with('○'),
            "got: {ms_text:?}"
        );

        // 7. Placed bar widget: ActionDuplicateBarWidget, ActionRemoveBarWidget, CommonLabelReset exact rects.
        app.config.lines[0].widgets = vec![WidgetInstance::new(widget_ids::CONTEXT_WINDOW)];
        app.inspector.inspect_bar_widget(0, 0);
        let placed_rows = build_inspector_rows(&app);
        terminal
            .draw(|frame| render_inspector(frame, &mut app, Rect::new(0, 0, 48, 30)))
            .expect("draw placed inspector");

        let dup_idx = placed_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::ActionDuplicateBarWidget))
            .expect("ActionDuplicateBarWidget");
        let rem_idx = placed_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::ActionRemoveBarWidget))
            .expect("ActionRemoveBarWidget");
        let reset_idx = placed_rows
            .iter()
            .position(|r| matches!(r, InspectorRow::CommonLabelReset))
            .expect("CommonLabelReset");

        let dup_rect = app
            .inspector
            .row_rects
            .iter()
            .find(|(i, _)| *i == dup_idx)
            .expect("dup rect")
            .1;
        assert_eq!(dup_rect.x, 2);
        assert_eq!(
            usize::from(dup_rect.width),
            display_width_plain("( + Duplicate )")
        );

        let rem_rect = app
            .inspector
            .row_rects
            .iter()
            .find(|(i, _)| *i == rem_idx)
            .expect("rem rect")
            .1;
        assert_eq!(rem_rect.x, 2);
        assert_eq!(
            usize::from(rem_rect.width),
            display_width_plain("( × Remove )")
        );

        let reset_rect = app
            .inspector
            .row_rects
            .iter()
            .find(|(i, _)| *i == reset_idx)
            .expect("reset rect")
            .1;
        assert_eq!(reset_rect.x, 2);
        assert_eq!(
            usize::from(reset_rect.width),
            display_width_plain("( Reset label )")
        );

        // Clicking the Duplicate pill triggers duplication; clicking outside does not.
        assert!(!handle_inspector_click(
            &mut app,
            dup_rect.right(),
            dup_rect.y
        ));
        assert_eq!(app.config.lines[0].widgets.len(), 1);
        assert!(handle_inspector_click(&mut app, dup_rect.x, dup_rect.y));
        assert_eq!(app.config.lines[0].widgets.len(), 2);

        // 8. Selected action row renders tight rounded-capped pill with cap_bg = DarkGray & right-capped row under NF ON.
        app.config.globals.nerd_font = NerdFontMode::On;
        app.focus_section(WorkbenchSection::Inspector);
        app.inspector.selected_row = dup_idx;
        terminal
            .draw(|frame| render_inspector(frame, &mut app, Rect::new(0, 0, 48, 30)))
            .expect("draw selected action row");
        let buf = terminal.backend().buffer();
        let sel_dup_rect = app
            .inspector
            .row_rects
            .iter()
            .find(|(i, _)| *i == dup_idx)
            .expect("selected dup rect")
            .1;
        assert_eq!(
            usize::from(sel_dup_rect.width),
            display_width_plain("+ Duplicate") + 2
        );
        assert_eq!(buf[(sel_dup_rect.x, sel_dup_rect.y)].symbol(), "\u{e0b6}");
        assert_eq!(buf[(sel_dup_rect.x, sel_dup_rect.y)].fg, Color::Cyan);
        assert_eq!(buf[(sel_dup_rect.x, sel_dup_rect.y)].bg, Color::DarkGray);
        assert_eq!(
            buf[(sel_dup_rect.right() - 1, sel_dup_rect.y)].symbol(),
            "\u{e0b4}"
        );
        assert_eq!(buf[(47, sel_dup_rect.y)].symbol(), "\u{e0b4}");
        assert_eq!(buf[(47, sel_dup_rect.y)].fg, Color::DarkGray);
        assert_eq!(buf[(47, sel_dup_rect.y)].bg, Color::Reset);
    }
}
