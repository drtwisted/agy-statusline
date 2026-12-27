//! Core workbench application state, bounded undo/redo history, and `_local.workbench` preferences.

use std::collections::VecDeque;
use std::fmt;
use std::path::{Path, PathBuf};

use ratatui::layout::Rect;
use serde_json::{Map, Value};

use crate::cli::CliEnv;
use crate::config::{
    ColorSpec, Config, ConfigDiagnostic, ConfigDiagnosticKind, ConfigStatus, DEGRADED_CONFIG_BADGE,
    ImportMode, ImportResult, LOCAL_METADATA_KEY, LineConfig, PresetApplyOptions, PresetApplyScope,
    PresetCatalog, SaveError, SaveOptions, ThemePalette, WidgetInstance, apply_cap_shape,
    builtin_presets, detect_cap_shape, list_presets, load_config, presets_dir_for_config,
    save_config,
};
use crate::host::{
    CommandEnv, HookKind, HostHooksInspection, HostReport, displaced_hooks_sidecar_path,
    inspect_hooks,
};
use crate::render::{
    RenderEngine, RenderOptions, RenderedStatusLine, RenderedTitle, ResolvedColorLevel,
};
use crate::tui::color_picker::{ColorPickerState, ColorPickerTarget};
use crate::tui::gallery::GalleryState;
use crate::tui::icons::TuiIcons;
use crate::tui::inspector::{ColorSlot, InspectorState, InspectorTarget};
use crate::tui::interaction::{InteractionState, TitleHitSpan};
use crate::tui::layout::WorkbenchLayout;
use crate::tui::shape_picker::ShapePickerState;
use crate::tui::symbol_picker::{
    CapSide, SymbolApplyMode, SymbolPickerState, SymbolPickerTarget, apply_global_cap_with_mode,
};
use crate::tui::theme_dialogs::{ThemeExportDialog, ThemeImportDialog};
use crate::widgets::{MockScenario, WidgetRegistry};

/// Maximum number of undo snapshots retained in [`HistoryStack`].
pub const HISTORY_LIMIT: usize = 100;

const WORKBENCH_PREFS_KEY: &str = "workbench";

/// Primary workbench navigation tabs shown in the top mode strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkbenchTab {
    /// Status bar multi-line widget gallery and inspector.
    StatusLine,
    /// Single-line plain-text window title editor (`--title`).
    WindowTitle,
    /// Built-in preset themes with live non-destructive preview.
    Themes,
    /// Antigravity CLI host `settings.json` hook status and controls.
    Host,
}

impl WorkbenchTab {
    /// All primary tabs in display order.
    pub const ALL: &[Self] = &[
        Self::StatusLine,
        Self::WindowTitle,
        Self::Themes,
        Self::Host,
    ];

    /// Human-readable chrome label for this tab.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StatusLine => "Status Line",
            Self::WindowTitle => "Window Title",
            Self::Themes => "Themes",
            Self::Host => "Host: agy",
        }
    }

    /// Advances to the next tab, wrapping around.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::StatusLine => Self::WindowTitle,
            Self::WindowTitle => Self::Themes,
            Self::Themes => Self::Host,
            Self::Host => Self::StatusLine,
        }
    }

    /// Moves to the previous tab, wrapping around.
    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            Self::StatusLine => Self::Host,
            Self::WindowTitle => Self::StatusLine,
            Self::Themes => Self::WindowTitle,
            Self::Host => Self::Themes,
        }
    }
}

impl fmt::Display for WorkbenchTab {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Numbered quick-focus workbench sections (`1`–`4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkbenchSection {
    /// `[1]` Top mode tabs and mock scenario strip.
    TopStrip,
    /// `[2]` Primary middle workspace pane (Gallery / Tab body).
    MainPane,
    /// `[3]` Property Inspector / details pane or overlay.
    Inspector,
    /// `[4]` Bottom live status line preview bar.
    BottomBar,
}

impl WorkbenchSection {
    /// All four numbered focus sections in order.
    pub const ALL: &[Self] = &[
        Self::TopStrip,
        Self::MainPane,
        Self::Inspector,
        Self::BottomBar,
    ];

    /// Numeric shortcut (`1`–`4`) for this section.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::TopStrip => 1,
            Self::MainPane => 2,
            Self::Inspector => 3,
            Self::BottomBar => 4,
        }
    }

    /// Maps a numeric shortcut key (`'1'`..`'4'`) to its [`WorkbenchSection`].
    #[must_use]
    pub const fn from_digit(ch: char) -> Option<Self> {
        match ch {
            '1' => Some(Self::TopStrip),
            '2' => Some(Self::MainPane),
            '3' => Some(Self::Inspector),
            '4' => Some(Self::BottomBar),
            _ => None,
        }
    }

    /// Cycles to the next section, wrapping around.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::TopStrip => Self::MainPane,
            Self::MainPane => Self::Inspector,
            Self::Inspector => Self::BottomBar,
            Self::BottomBar => Self::TopStrip,
        }
    }

    /// Cycles to the previous section, wrapping around.
    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            Self::TopStrip => Self::BottomBar,
            Self::MainPane => Self::TopStrip,
            Self::Inspector => Self::MainPane,
            Self::BottomBar => Self::Inspector,
        }
    }
}

/// Separated `[4]` live preview dock mode driven by the active tab and Reference toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewDockMode {
    /// Editing status lines (`Status Line`, `Themes`, `Host`): interactive lines plus optional read-only Title Ref.
    StatusLine {
        /// Whether the dimmed read-only `Ref Title` row is shown.
        show_title_ref: bool,
        /// Whether `show_title_ref` was auto-revealed on `[Themes]` rather than manually toggled.
        auto_ref: bool,
    },
    /// Editing window title (`Window Title`): interactive Title row plus optional read-only Bar Ref.
    WindowTitle {
        /// Whether the dimmed read-only `Ref Bar` row(s) are shown.
        show_bar_ref: bool,
    },
}

impl Default for PreviewDockMode {
    fn default() -> Self {
        Self::StatusLine {
            show_title_ref: false,
            auto_ref: false,
        }
    }
}

/// Interactive actions exposed in the Bottom Live Status Line preview header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineAction {
    /// Append a new empty line to `config.lines`.
    AddLine,
    /// Remove the currently selected line (or clear it if it is the sole remaining line).
    RemoveLine,
    /// Duplicate the currently selected line directly below it.
    CloneLine,
    /// Remove all widgets from the currently selected line.
    ClearLine,
}

impl LineAction {
    /// All bottom bar line actions in display order.
    pub const ALL: &[Self] = &[
        Self::AddLine,
        Self::RemoveLine,
        Self::CloneLine,
        Self::ClearLine,
    ];

    /// Button label rendered in the bottom preview header.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AddLine => "+Line",
            Self::RemoveLine => "-Line",
            Self::CloneLine => "Clone",
            Self::ClearLine => "Clear",
        }
    }
}

/// Local workbench UI preferences stored under `Config.extra["_local"]["workbench"]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkbenchPrefs {
    /// Whether the startup Welcome window has been permanently dismissed.
    pub welcome_dismissed: bool,
    /// Opt-in experimental mouse drag-and-drop (disabled by default).
    pub drag_and_drop: bool,
    /// Highlight hover targets in the workbench UI (enabled by default).
    pub hover_feedback: bool,
}

impl Default for WorkbenchPrefs {
    fn default() -> Self {
        Self {
            welcome_dismissed: false,
            drag_and_drop: false,
            hover_feedback: true,
        }
    }
}

impl WorkbenchPrefs {
    /// Reads workbench preferences from `config.extra["_local"]["workbench"]`, applying field
    /// defaults (`welcome_dismissed = false`, `drag_and_drop = false`, `hover_feedback = true`)
    /// whenever keys are missing or non-boolean.
    #[must_use]
    pub fn from_config(config: &Config) -> Self {
        let defaults = Self::default();
        let Some(wb) = config
            .extra
            .get(LOCAL_METADATA_KEY)
            .and_then(Value::as_object)
            .and_then(|local| local.get(WORKBENCH_PREFS_KEY))
            .and_then(Value::as_object)
        else {
            return defaults;
        };

        Self {
            welcome_dismissed: wb
                .get("welcome_dismissed")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.welcome_dismissed),
            drag_and_drop: wb
                .get("drag_and_drop")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.drag_and_drop),
            hover_feedback: wb
                .get("hover_feedback")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.hover_feedback),
        }
    }

    /// Writes these preferences into `config.extra["_local"]["workbench"]` while preserving any
    /// sibling keys inside `_local` and `_local.workbench`.
    pub fn write_to_config(self, config: &mut Config) {
        let local_entry = config
            .extra
            .entry(LOCAL_METADATA_KEY.to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if !local_entry.is_object() {
            *local_entry = Value::Object(Map::new());
        }

        if let Some(local_obj) = local_entry.as_object_mut() {
            let wb_entry = local_obj
                .entry(WORKBENCH_PREFS_KEY.to_owned())
                .or_insert_with(|| Value::Object(Map::new()));
            if !wb_entry.is_object() {
                *wb_entry = Value::Object(Map::new());
            }

            if let Some(wb_obj) = wb_entry.as_object_mut() {
                wb_obj.insert(
                    "welcome_dismissed".to_owned(),
                    Value::Bool(self.welcome_dismissed),
                );
                wb_obj.insert("drag_and_drop".to_owned(), Value::Bool(self.drag_and_drop));
                wb_obj.insert(
                    "hover_feedback".to_owned(),
                    Value::Bool(self.hover_feedback),
                );
            }
        }
    }
}

/// Bounded undo/redo stack for [`Config`] mutations (max depth [`HISTORY_LIMIT`] = 100).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HistoryStack {
    undo: VecDeque<Config>,
    redo: Vec<Config>,
}

impl HistoryStack {
    /// Creates an empty [`HistoryStack`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            undo: VecDeque::with_capacity(HISTORY_LIMIT),
            redo: Vec::new(),
        }
    }

    /// Records `previous` before a mutation, evicting the oldest snapshot if at capacity and
    /// clearing any redo entries.
    pub fn push_snapshot(&mut self, previous: Config) {
        if self.undo.len() >= HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(previous);
        self.redo.clear();
    }

    /// Restores the most recent snapshot onto `current` and pushes the replaced state to redo.
    pub fn undo(&mut self, current: &mut Config) -> bool {
        let Some(previous) = self.undo.pop_back() else {
            return false;
        };
        self.redo.push(current.clone());
        *current = previous;
        true
    }

    /// Re-applies the most recently undone snapshot onto `current`.
    pub fn redo(&mut self, current: &mut Config) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        if self.undo.len() >= HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(current.clone());
        *current = next;
        true
    }

    /// Number of available undo steps.
    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// Number of available redo steps.
    #[must_use]
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    /// Returns `true` when at least one undo snapshot is available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Returns `true` when at least one redo snapshot is available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Clears all undo and redo snapshots.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

/// Active text-input field currently capturing literal keystrokes and suppressing hotkeys.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TextCapture {
    /// No text input is active; normal workbench hotkeys apply.
    #[default]
    None,
    /// Typing inside the Widget Gallery `/` search bar.
    GallerySearch,
    /// Typing inside an Inspector `OptionKind::Text` / custom `Glyph` field.
    InspectorText {
        /// Row index inside the built Inspector row list.
        row_index: usize,
    },
    /// Typing `config.title.separator` inside the Inspector.
    TitleSeparator,
    /// Typing `config.title.max_length` inside the Inspector.
    TitleMaxLength,
    /// Typing `config.globals.default_separator` inside the Settings window.
    SettingsDefaultSeparator,
    /// Typing a file path inside the Import/Export modal dialog.
    DialogPath,
    /// Typing theme ID inside the Theme Export modal dialog.
    ThemeExportId,
    /// Typing theme display name inside the Theme Export modal dialog.
    ThemeExportName,
    /// Typing theme description inside the Theme Export modal dialog.
    ThemeExportDescription,
    /// Typing optional `.json` output path inside the Theme Export modal dialog.
    ThemeExportPath,
    /// Typing or pasting an `agyt1z:` share string or `.json` path inside Theme Import.
    ThemeImportSource,
    /// Typing target preset ID inside the Theme Import modal dialog.
    ThemeImportId,
}

/// Target global color slot edited inside the Settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlobalColorSlot {
    /// Global foreground color (`config.globals.fg`).
    Fg,
    /// Global background color (`config.globals.bg`).
    Bg,
    /// Global leading cap foreground color (`config.globals.start_cap_fg`).
    StartCapFg,
    /// Global trailing cap foreground color (`config.globals.end_cap_fg`).
    EndCapFg,
}

/// Interactive state for the dedicated modal Settings window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsState {
    /// Whether the Settings modal window is currently open.
    pub open: bool,
    /// Focused row index in the built Settings row list.
    pub selected_row: usize,
    /// Vertical scroll offset (first visible row index).
    pub scroll_offset: usize,
    /// Outer bounding rectangle of the rendered Settings window.
    pub window_rect: Rect,
    /// Hit rectangle for the top-right `[Close]` button in the Settings header.
    pub close_button_rect: Rect,
    /// Last rendered clickable row rectangles `(row_index, Rect)`.
    pub row_rects: Vec<(usize, Rect)>,
    /// Last rendered clickable `( × )` clear pill rectangles for global color rows.
    pub color_clear_rects: Vec<(GlobalColorSlot, Rect)>,
    /// Hit rectangle for the `‹` previous-shape half of `GlobalCapShape`.
    pub cap_shape_prev_rect: Rect,
    /// Hit rectangle for the `›` next-shape half of `GlobalCapShape`.
    pub cap_shape_next_rect: Rect,
    /// Cached row count from the most recent build.
    pub last_row_count: usize,
    /// Cached visible row capacity from the most recent draw.
    pub last_visible_rows: usize,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            open: false,
            selected_row: 1,
            scroll_offset: 0,
            window_rect: Rect::default(),
            close_button_rect: Rect::default(),
            row_rects: Vec::new(),
            color_clear_rects: Vec::new(),
            cap_shape_prev_rect: Rect::default(),
            cap_shape_next_rect: Rect::default(),
            last_row_count: 0,
            last_visible_rows: 1,
        }
    }
}

impl SettingsState {
    /// Scrolls the Settings viewport vertically by `delta_rows`.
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
    pub fn hit_test_color_clear(&self, col: u16, row: u16) -> Option<GlobalColorSlot> {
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
            .map(|(slot, _)| *slot)
    }
}

/// Apply scope selector exposed inside the `[Themes]` tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ThemeApplyMode {
    /// Replace status lines and visual globals; preserve window title, `color_level`, `number_format`, and `_local`.
    #[default]
    LinesOnly,
    /// Replace status lines, visual globals, and paired window title; preserve `color_level`, `number_format`, and `_local`.
    LinesAndTitle,
    /// Update only visual globals while keeping existing status lines, window title, and `_local`.
    VisualOnly,
    /// Full preset reset of lines, paired title, and globals while preserving `_local`.
    Full,
}

impl ThemeApplyMode {
    /// All apply modes in display order.
    pub const ALL: &[Self] = &[
        Self::LinesOnly,
        Self::LinesAndTitle,
        Self::VisualOnly,
        Self::Full,
    ];

    /// Short UI button label for this apply scope.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::LinesOnly => "Lines Only",
            Self::LinesAndTitle => "Lines + Title",
            Self::VisualOnly => "Visual Only",
            Self::Full => "Full",
        }
    }

    /// Maps this UI scope to Wave 2 [`PresetApplyOptions`].
    #[must_use]
    pub const fn to_options(self) -> PresetApplyOptions {
        match self {
            Self::LinesOnly => PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: false,
            },
            Self::LinesAndTitle => PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: true,
            },
            Self::VisualOnly => PresetApplyOptions {
                scope: PresetApplyScope::VisualOnly,
                include_title: false,
            },
            Self::Full => PresetApplyOptions {
                scope: PresetApplyScope::FullReset,
                include_title: true,
            },
        }
    }

    /// Cycles to the next [`ThemeApplyMode`].
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::LinesOnly => Self::LinesAndTitle,
            Self::LinesAndTitle => Self::VisualOnly,
            Self::VisualOnly => Self::Full,
            Self::Full => Self::LinesOnly,
        }
    }

    /// Cycles to the previous [`ThemeApplyMode`].
    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            Self::LinesOnly => Self::Full,
            Self::LinesAndTitle => Self::LinesOnly,
            Self::VisualOnly => Self::LinesAndTitle,
            Self::Full => Self::VisualOnly,
        }
    }
}

/// Kind filter tabs for the `[Themes]` preset browser (`All`, `Layout`, `Color`, `Compound`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeFilterKind {
    /// Show all presets regardless of [`crate::config::ThemeKind`].
    #[default]
    All,
    /// Show only [`crate::config::ThemeKind::Layout`] presets.
    Layout,
    /// Show only [`crate::config::ThemeKind::Color`] presets.
    Color,
    /// Show only [`crate::config::ThemeKind::Compound`] presets.
    Compound,
}

impl ThemeFilterKind {
    /// Ordered kind filter tabs rendered in `[Themes]`.
    pub const ALL: [Self; 4] = [Self::All, Self::Layout, Self::Color, Self::Compound];

    /// Display label for this filter tab.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Layout => "Layout",
            Self::Color => "Color",
            Self::Compound => "Compound",
        }
    }

    /// Compact display label for narrow viewports.
    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Layout => "Lay",
            Self::Color => "Col",
            Self::Compound => "Cmp",
        }
    }

    /// Returns `true` when `kind` matches this filter.
    #[must_use]
    pub const fn matches(self, kind: crate::config::ThemeKind) -> bool {
        match self {
            Self::All => true,
            Self::Layout => matches!(kind, crate::config::ThemeKind::Layout),
            Self::Color => matches!(kind, crate::config::ThemeKind::Color),
            Self::Compound => matches!(kind, crate::config::ThemeKind::Compound),
        }
    }

    /// Cycles to the next [`ThemeFilterKind`].
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::Layout,
            Self::Layout => Self::Color,
            Self::Color => Self::Compound,
            Self::Compound => Self::All,
        }
    }

    /// Cycles to the previous [`ThemeFilterKind`].
    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            Self::All => Self::Compound,
            Self::Layout => Self::All,
            Self::Color => Self::Layout,
            Self::Compound => Self::Color,
        }
    }
}

/// Interactive state for the first-run Welcome startup window.
#[derive(Debug, Clone, PartialEq)]
pub struct WelcomeState {
    /// Whether the Welcome modal is currently open.
    pub open: bool,
    /// Focused interactive row index inside the Welcome modal.
    pub selected_row: usize,
    /// Vertical scroll offset inside the Welcome modal.
    pub scroll_offset: usize,
    /// Selected starter preset index (`0` = Keep Current, `1..` = built-in `Layout` presets).
    pub selected_preset_idx: usize,
    /// Selected starter color palette index (`0` = Keep Current, `1..` = `builtin_color_presets()`).
    pub selected_color_idx: usize,
    /// Non-destructive live preview staged behind the Welcome window.
    pub staged_preview: Option<(String, Config)>,
    /// Draft checkbox state for experimental drag-and-drop (`_local.workbench.drag_and_drop`).
    pub drag_and_drop: bool,
    /// Draft checkbox state for `"Don't show again"` (`_local.workbench.welcome_dismissed`, unchecked by default).
    pub dont_show_again: bool,
    /// Cached installation state for `agy` `statusLine` hook (`None` if host path unavailable).
    pub status_line_hook_installed: Option<bool>,
    /// Cached installation state for `agy` `title` hook (`None` if host path unavailable).
    pub title_hook_installed: Option<bool>,
    /// Optional status or conflict note displayed inside Welcome.
    pub hook_feedback: Option<String>,
    /// Outer bounding rectangle of the rendered Welcome modal.
    pub window_rect: Rect,
    /// Hit rectangle for the top-right `[Close]` button.
    pub close_button_rect: Rect,
    /// Last rendered clickable row rectangles `(row_index, Rect)`.
    pub row_rects: Vec<(usize, Rect)>,
    /// Cached total row count.
    pub last_row_count: usize,
    /// Cached visible row count.
    pub last_visible_rows: usize,
}

impl Default for WelcomeState {
    fn default() -> Self {
        Self {
            open: false,
            selected_row: 2,
            scroll_offset: 0,
            selected_preset_idx: 0,
            selected_color_idx: 0,
            staged_preview: None,
            drag_and_drop: false,
            dont_show_again: false,
            status_line_hook_installed: None,
            title_hook_installed: None,
            hook_feedback: None,
            window_rect: Rect::default(),
            close_button_rect: Rect::default(),
            row_rects: Vec::new(),
            last_row_count: 0,
            last_visible_rows: 1,
        }
    }
}

impl WelcomeState {
    /// Initializes Welcome state from loaded [`WorkbenchPrefs`] and startup eligibility.
    #[must_use]
    pub fn from_prefs(prefs: &WorkbenchPrefs, open: bool) -> Self {
        Self {
            open,
            drag_and_drop: prefs.drag_and_drop,
            dont_show_again: prefs.welcome_dismissed,
            ..Self::default()
        }
    }
}

/// Interactive state for the `[Themes]` tab (`F4`).
#[derive(Debug, Clone, PartialEq)]
pub struct ThemesState {
    /// Loaded built-in and user preset catalog plus non-fatal diagnostics.
    pub catalog: PresetCatalog,
    /// Active kind filter (`All`, `Layout`, `Color`, `Compound`).
    pub filter_kind: ThemeFilterKind,
    /// Index of the currently highlighted preset inside `catalog.presets`.
    pub selected_preset: usize,
    /// Index of the preset currently hovered by the mouse pointer, if any.
    pub hovered_preset: Option<usize>,
    /// Active apply scope (`Lines Only`, `Lines + Title`, `Visual Only`, `Full`).
    pub apply_mode: ThemeApplyMode,
    /// Non-destructive live preview staged onto the Top Title & Bottom Status Line.
    pub staged_preview: Option<(String, Config)>,
    /// Vertical scroll offset for the filtered preset list.
    pub scroll_offset: usize,
    /// Last non-fatal notice returned by `apply_preset`.
    pub last_notice: Option<String>,
    /// Last rendered kind filter tab hit rectangles `(ThemeFilterKind, Rect)`.
    pub filter_rects: Vec<(ThemeFilterKind, Rect)>,
    /// Last rendered preset row hit rectangles `(preset_index, Rect)`.
    pub preset_rects: Vec<(usize, Rect)>,
    /// Last rendered scope button hit rectangles `(ThemeApplyMode, Rect)`.
    pub scope_rects: Vec<(ThemeApplyMode, Rect)>,
    /// Hit rectangle for `[Apply]`.
    pub apply_button_rect: Rect,
    /// Hit rectangle for `[Revert]`.
    pub revert_button_rect: Rect,
    /// Hit rectangle for `[Reload]`.
    pub reload_button_rect: Rect,
    /// Hit rectangle for `( Export )`.
    pub export_button_rect: Rect,
    /// Hit rectangle for `( Import )`.
    pub import_button_rect: Rect,
    /// Hit rectangle for `[BG: Transparent]` / `[BG: Solid]` live toggle.
    pub bg_toggle_rect: Rect,
    /// Cached visible preset list rows from the last draw.
    pub last_visible_rows: usize,
}

impl Default for ThemesState {
    fn default() -> Self {
        Self {
            catalog: PresetCatalog {
                presets: builtin_presets(),
                diagnostics: Vec::new(),
            },
            filter_kind: ThemeFilterKind::All,
            selected_preset: 0,
            hovered_preset: None,
            apply_mode: ThemeApplyMode::LinesOnly,
            staged_preview: None,
            scroll_offset: 0,
            last_notice: None,
            filter_rects: Vec::new(),
            preset_rects: Vec::new(),
            scope_rects: Vec::new(),
            apply_button_rect: Rect::default(),
            revert_button_rect: Rect::default(),
            reload_button_rect: Rect::default(),
            export_button_rect: Rect::default(),
            import_button_rect: Rect::default(),
            bg_toggle_rect: Rect::default(),
            last_visible_rows: 1,
        }
    }
}

/// Interactive state for the `[Host: agy]` management tab (`F7`).
#[derive(Debug, Clone, PartialEq)]
pub struct HostTabState {
    /// Latest read-only inspection of Antigravity CLI `settings.json` and sidecar.
    pub inspection: Option<HostHooksInspection>,
    /// Latest read-only doctor report across host `settings.json`, sidecar, and `CommandEnv`.
    pub report: Option<HostReport>,
    /// Latest non-fatal error message from inspection or hook mutation.
    pub last_error: Option<String>,
    /// Latest informational outcome message from hook mutation.
    pub last_outcome_msg: Option<String>,
    /// Focused interactive row index inside `[Host: agy]`.
    pub selected_row: usize,
    /// Vertical scroll offset inside `[Host: agy]`.
    pub scroll_offset: usize,
    /// Draft/active `statusLine.padding` value.
    pub padding_draft: u32,
    /// Draft/active `statusLine.stack_with_default` value.
    pub stack_with_default_draft: bool,
    /// Last rendered clickable row rectangles `(row_index, Rect)`.
    pub row_rects: Vec<(usize, Rect)>,
    /// Cached visible row capacity.
    pub last_visible_rows: usize,
    /// Cached total row count.
    pub last_row_count: usize,
}

impl Default for HostTabState {
    fn default() -> Self {
        Self {
            inspection: None,
            report: None,
            last_error: None,
            last_outcome_msg: None,
            selected_row: 2,
            scroll_offset: 0,
            padding_draft: 0,
            stack_with_default_draft: false,
            row_rects: Vec::new(),
            last_visible_rows: 1,
            last_row_count: 0,
        }
    }
}

/// Mode of the Import/Export modal dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TransferDialogMode {
    /// Export portable JSON (`schemaVersion: 1`, `_local` stripped) to a file.
    #[default]
    Export,
    /// Import JSON from a file in Replace or RFC 7396 Merge mode.
    Import,
}

/// Pending v2 `custom_command` safety confirmation inside the Import modal.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingImportConfirmation {
    /// Validated `import_config` result awaiting explicit user confirmation.
    pub result: ImportResult,
    /// Vertical scroll offset for the `ImportSafetyWarning` list.
    pub warning_scroll: usize,
    /// Focused confirmation button (`0` = Confirm & Apply, `1` = Cancel).
    pub selected_action: usize,
}

/// State for the Import/Export modal (`F6` / `I` / `E`).
#[derive(Debug, Clone, PartialEq)]
pub struct ImportExportDialog {
    /// Active transfer direction (`Export` or `Import`).
    pub mode: TransferDialogMode,
    /// Import strategy (`Replace` or `Merge`) when `mode == TransferDialogMode::Import`.
    pub import_mode: ImportMode,
    /// Target filesystem path input.
    pub path_input: String,
    /// Mandatory confirmation prompt when `import_config` returns `ImportSafetyWarning` entries.
    pub pending_safety_confirmation: Option<PendingImportConfirmation>,
    /// Validation or I/O error surfaced inside the modal.
    pub error: Option<String>,
    /// Focused row inside the Import/Export modal.
    pub selected_row: usize,
    /// Outer bounding rectangle of the modal.
    pub window_rect: Rect,
    /// Hit rectangle for the header `[Close]` button.
    pub close_button_rect: Rect,
    /// Hit rectangles for modal rows `(row_index, Rect)`.
    pub row_rects: Vec<(usize, Rect)>,
    /// Hit rectangle for `[Confirm & Apply]` during safety confirmation.
    pub confirm_button_rect: Rect,
    /// Hit rectangle for `[Cancel]` during safety confirmation.
    pub cancel_button_rect: Rect,
}

impl Default for ImportExportDialog {
    fn default() -> Self {
        Self {
            mode: TransferDialogMode::Export,
            import_mode: ImportMode::Replace,
            path_input: String::new(),
            pending_safety_confirmation: None,
            error: None,
            selected_row: 2,
            window_rect: Rect::default(),
            close_button_rect: Rect::default(),
            row_rects: Vec::new(),
            confirm_button_rect: Rect::default(),
            cancel_button_rect: Rect::default(),
        }
    }
}

/// State for the mandatory `F8` corrupt-config overwrite confirmation modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorruptOverwriteDialog {
    /// Diagnostic explaining why the target config is degraded.
    pub diagnostic: ConfigDiagnostic,
    /// Whether saving should exit the workbench once backup-and-save succeeds.
    pub quit_after_save: bool,
    /// Focused action (`0` = Backup & Save, `1` = Export Copy Instead, `2` = Cancel).
    pub selected_action: usize,
    /// Optional save failure message.
    pub error: Option<String>,
    /// Outer bounding rectangle of the modal.
    pub window_rect: Rect,
    /// Hit rectangle for the header `[Close]` button.
    pub close_button_rect: Rect,
    /// Hit rectangles for the three modal buttons.
    pub action_rects: [Rect; 3],
}

/// State for the dirty-state quit guard modal (`q` when `is_dirty()`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuitGuardDialog {
    /// Focused action (`0` = Save & Quit, `1` = Discard & Quit, `2` = Cancel).
    pub selected_action: usize,
    /// Outer bounding rectangle of the modal.
    pub window_rect: Rect,
    /// Hit rectangle for the header `[Close]` button.
    pub close_button_rect: Rect,
    /// Hit rectangles for the three modal buttons.
    pub action_rects: [Rect; 3],
}

/// Host hook conflict action awaiting force-overwrite confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostConflictAction {
    /// Force-overwrite an external/malformed hook during install (snapshotting to sidecar).
    Install,
    /// Force-remove an external/malformed hook during uninstall.
    Uninstall,
}

/// State for the `[Host: agy]` external-hook force-overwrite confirmation modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostForceOverwriteDialog {
    /// Target hook slot (`StatusLine` or `Title`).
    pub hook: HookKind,
    /// Human-readable conflict description.
    pub conflict_summary: String,
    /// Conflicting operation awaiting confirmation.
    pub action: HostConflictAction,
    /// Focused button (`0` = Force Confirm, `1` = Cancel).
    pub selected_action: usize,
    /// Optional execution error message.
    pub error: Option<String>,
    /// Outer bounding rectangle of the modal.
    pub window_rect: Rect,
    /// Hit rectangle for the header `[Close]` button.
    pub close_button_rect: Rect,
    /// Hit rectangles for `[Force ...]` and `[Cancel]`.
    pub action_rects: [Rect; 2],
}

/// State for the `?` Help overlay.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HelpDialog {
    /// Vertical scroll offset inside the Help overlay.
    pub scroll_offset: usize,
    /// Outer bounding rectangle of the modal.
    pub window_rect: Rect,
    /// Hit rectangle for the header `[Close]` button.
    pub close_button_rect: Rect,
    /// Hit rectangle for the footer `[Close]` button.
    pub close_action_rect: Rect,
    /// Cached visible line capacity.
    pub last_visible_rows: usize,
    /// Cached total help lines.
    pub last_row_count: usize,
}

/// Highest-priority active workbench dialog modal.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ActiveDialog {
    /// No dialog modal is open.
    #[default]
    None,
    /// Import / Export portable JSON modal (`F6` / `I` / `E`).
    ImportExport(Box<ImportExportDialog>),
    /// Option A rounded Theme Export modal (`y` on `[Themes]`).
    ThemeExport(Box<ThemeExportDialog>),
    /// Option A rounded Theme Import modal (`p` on `[Themes]`).
    ThemeImport(Box<ThemeImportDialog>),
    /// Mandatory `F8` corrupt-config overwrite confirmation modal.
    CorruptOverwrite(CorruptOverwriteDialog),
    /// Dirty-state quit guard modal (`q`).
    QuitGuard(QuitGuardDialog),
    /// Dismissible `?` Help overlay.
    Help(HelpDialog),
    /// External host hook force-overwrite confirmation modal.
    HostForceOverwrite(HostForceOverwriteDialog),
}

/// Top-level modal dialog container attached to [`WorkbenchApp`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DialogState {
    /// Currently open modal dialog, if any.
    pub active: ActiveDialog,
}

impl DialogState {
    /// Returns `true` when any dialog modal is currently open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        !matches!(self.active, ActiveDialog::None)
    }

    /// Closes any active dialog modal.
    pub fn close(&mut self) {
        self.active = ActiveDialog::None;
    }
}

/// Complete state model for the interactive workbench TUI.
#[derive(Debug)]
pub struct WorkbenchApp {
    /// Active working configuration edited in the workbench.
    pub config: Config,
    /// Last-saved configuration snapshot used for dirty detection (`config != saved_config`).
    pub saved_config: Config,
    /// Resolved configuration path on disk, if path resolution succeeded.
    pub config_path: Option<PathBuf>,
    /// Configuration load lifecycle status (e.g., `Healthy`, `DefaultNewFile`, `Degraded`).
    pub config_status: ConfigStatus,
    /// Bounded depth-100 undo/redo history stack.
    pub history: HistoryStack,
    /// Currently selected top-level workbench tab.
    pub active_tab: WorkbenchTab,
    /// Active deterministic mock scenario driving live previews.
    pub mock_scenario: MockScenario,
    /// Currently focused workbench section (`1`–`4`).
    pub focused_section: WorkbenchSection,
    /// Zero-based selected status line index inside `config.lines`.
    pub selected_line: usize,
    /// Zero-based selected `(line_index, widget_index)` in the Bottom Preview Bar.
    pub selected_bar_widget: Option<(usize, usize)>,
    /// Zero-based selected `widget_index` in `config.title.widgets`.
    pub selected_title_widget: Option<usize>,
    /// Whether the overlay Property Inspector is open on narrow/compact terminals.
    pub inspector_overlay_open: bool,
    /// Active text-capture mode suppressing navigation/section/quit hotkeys.
    pub text_capture: TextCapture,
    /// Scratch buffer for non-search inline text inputs.
    pub text_buffer: String,
    /// Built-in and custom widget metadata registry.
    pub registry: WidgetRegistry,
    /// Multi-column Widget Gallery state and hit rects.
    pub gallery: GalleryState,
    /// Schema-driven Property Inspector state and hit rects.
    pub inspector: InspectorState,
    /// Dedicated Settings modal window state and hit rects.
    pub settings: SettingsState,
    /// Shared 3-tab Visual Color Picker modal state and hit rects.
    pub color_picker: ColorPickerState,
    /// Shared Option A rounded Symbol Picker modal state and hit rects.
    pub symbol_picker: SymbolPickerState,
    /// Option A rounded Element Shape Picker modal state and hit rects.
    pub shape_picker: ShapePickerState,
    /// First-run Welcome startup window state and hit rects.
    pub welcome: WelcomeState,
    /// `[Themes]` tab state (`F4`) with non-destructive live preview.
    pub themes: ThemesState,
    /// `[Host: agy]` tab state (`F7`) backed by Wave 4 host APIs.
    pub host_tab: HostTabState,
    /// Modal dialog stack (`F6` Import/Export, `F8` Corrupt Overwrite, Quit Guard, Help, Host Conflict).
    pub dialogs: DialogState,
    /// Resolved path to Antigravity CLI `settings.json` (when resolvable from `CliEnv`).
    pub host_settings_path: Option<PathBuf>,
    /// Resolved path to `host-displaced-hooks.json` sidecar near `config_path`.
    pub sidecar_path: Option<PathBuf>,
    /// Resolved `<config-dir>/presets` directory for user presets.
    pub presets_dir: Option<PathBuf>,
    /// Injectable environment for deterministic `format_hook_command` and `diagnose_host`.
    pub command_env: CommandEnv,
    /// Optional `--config` override forwarded to hook command formatting.
    pub cli_config_override: Option<PathBuf>,
    /// Click-activate / hover-place-or-swap and opt-in drag-and-drop state.
    pub interaction: InteractionState,
    /// Session-only read-only Reference preview toggle inside `[4]` (default `false`, never persisted).
    pub show_preview_reference: bool,
    /// Session-only Live Preview Edit mode toggle inside `[4]` (default `true`, never persisted).
    /// When `true`, `[4]` renders clickable expanding `flex_spacer` guides and dimmed hidden-widget /
    /// explicit-separator chips; when `false`, `[4]` renders exact In-Use terminal output.
    pub preview_edit_mode: bool,
    /// Suppresses automatic `Title Ref` staging on `[Themes]` until tab switch or `apply_mode` change.
    pub themes_auto_ref_suppressed: bool,
    /// Hit-testable spans for the top single-line Window Title preview bar.
    pub title_bar_spans: Vec<TitleHitSpan>,
    /// Bounding rect of the clickable Window Title strip inside the `[Window Title]` tab.
    pub title_strip_rect: Option<Rect>,
    /// Hit-testable spans inside `title_strip_rect`.
    pub title_strip_spans: Vec<TitleHitSpan>,
    /// Unified Wave 6 rendering engine.
    pub render_engine: RenderEngine,
    /// Environment-derived rendering options (color depth, home directory, etc.).
    pub render_options: RenderOptions,
    /// Computed layout rectangles from the most recent frame draw (used for mouse hit-testing).
    pub last_layout: Option<WorkbenchLayout>,
    /// Most recently rendered status bar lines for the active mock scenario.
    pub last_rendered_status: RenderedStatusLine,
    /// Most recently rendered plain-text window title for the active mock scenario.
    pub last_rendered_title: RenderedTitle,
    /// Optional transient status/feedback message.
    pub status_message: Option<String>,
    /// Queued best-effort OSC 52 clipboard escape sequences flushed by `run_workbench`.
    pub pending_osc52: Vec<String>,
    /// Set to `true` when the TUI should exit cleanly.
    pub should_quit: bool,
}

impl WorkbenchApp {
    /// Constructs a [`WorkbenchApp`] from a pre-loaded [`Config`], path, status, and render options.
    #[must_use]
    pub fn new(
        config: Config,
        config_path: Option<PathBuf>,
        config_status: ConfigStatus,
        render_options: RenderOptions,
    ) -> Self {
        let saved_config = config.clone();
        let prefs = WorkbenchPrefs::from_config(&config);
        let welcome_open = !prefs.welcome_dismissed && !config_status.is_degraded();
        let presets_dir = config_path.as_deref().map(presets_dir_for_config);
        let sidecar_path = config_path.as_deref().map(sidecar_path_for_config);
        let catalog = list_presets(presets_dir.as_deref());
        let selected_bar_widget = if !config.lines.is_empty() && !config.lines[0].widgets.is_empty()
        {
            Some((0, 0))
        } else {
            None
        };
        let selected_title_widget = (!config.title.widgets.is_empty()).then_some(0);
        let mut app = Self {
            config,
            saved_config,
            config_path,
            config_status,
            history: HistoryStack::new(),
            active_tab: WorkbenchTab::StatusLine,
            mock_scenario: MockScenario::Working,
            focused_section: WorkbenchSection::MainPane,
            selected_line: 0,
            selected_bar_widget,
            selected_title_widget,
            inspector_overlay_open: false,
            text_capture: TextCapture::None,
            text_buffer: String::new(),
            registry: WidgetRegistry::with_builtins(),
            gallery: GalleryState::default(),
            inspector: InspectorState::default(),
            settings: SettingsState::default(),
            color_picker: ColorPickerState::default(),
            symbol_picker: SymbolPickerState::default(),
            shape_picker: ShapePickerState::default(),
            welcome: WelcomeState::from_prefs(&prefs, welcome_open),
            themes: ThemesState {
                catalog,
                ..ThemesState::default()
            },
            host_tab: HostTabState::default(),
            dialogs: DialogState::default(),
            host_settings_path: None,
            sidecar_path,
            presets_dir,
            command_env: CommandEnv {
                path_env: None,
                current_exe: None,
                is_windows: cfg!(windows),
            },
            cli_config_override: None,
            interaction: InteractionState::default(),
            show_preview_reference: false,
            preview_edit_mode: true,
            themes_auto_ref_suppressed: false,
            title_bar_spans: Vec::new(),
            title_strip_rect: None,
            title_strip_spans: Vec::new(),
            render_engine: RenderEngine::with_builtins(),
            render_options,
            last_layout: None,
            last_rendered_status: RenderedStatusLine::default(),
            last_rendered_title: RenderedTitle::default(),
            status_message: None,
            pending_osc52: Vec::new(),
            should_quit: false,
        };
        app.refresh_previews(80);
        app
    }

    /// Loads configuration and rendering environment using `env` and optional `--config` override.
    #[must_use]
    pub fn from_env(config_override: Option<&Path>, env: &CliEnv) -> Self {
        let render_options = env.to_render_options();
        let host_settings_path = env.resolve_host_settings_path(None).ok();
        let command_env = env.to_command_env();
        let cli_config_override = config_override.map(Path::to_path_buf);

        let app = match env.resolve_config_path(config_override) {
            Ok(path) => {
                let loaded = load_config(&path);
                Self::new(
                    loaded.config,
                    Some(loaded.path),
                    loaded.status,
                    render_options,
                )
            }
            Err(err) => {
                let diag = ConfigDiagnostic {
                    path: config_override.map(Path::to_path_buf).unwrap_or_default(),
                    kind: ConfigDiagnosticKind::IoError,
                    message: err.to_string(),
                    requires_overwrite_confirmation: true,
                    piped_badge: DEGRADED_CONFIG_BADGE,
                };
                Self::new(
                    Config::default(),
                    None,
                    ConfigStatus::Degraded(diag),
                    render_options,
                )
            }
        };

        let sidecar_path = app.sidecar_path.clone();
        let presets_dir = app.presets_dir.clone();
        app.with_host_paths(
            host_settings_path,
            sidecar_path,
            presets_dir,
            command_env,
            cli_config_override,
        )
    }

    /// Injects isolated host/sidecar/preset paths and [`CommandEnv`] for deterministic testing.
    #[must_use]
    pub fn with_host_paths(
        mut self,
        host_settings_path: Option<PathBuf>,
        sidecar_path: Option<PathBuf>,
        presets_dir: Option<PathBuf>,
        command_env: CommandEnv,
        cli_config_override: Option<PathBuf>,
    ) -> Self {
        self.host_settings_path = host_settings_path;
        self.sidecar_path = sidecar_path;
        self.presets_dir = presets_dir;
        self.command_env = command_env;
        self.cli_config_override = cli_config_override;
        self.themes.catalog = list_presets(self.presets_dir.as_deref());
        self.refresh_welcome_hook_status();
        self
    }

    /// Refreshes cached `statusLine` and `title` hook installation flags inside [`WelcomeState`].
    pub fn refresh_welcome_hook_status(&mut self) {
        if let (Some(host_path), Some(sidecar_path)) = (
            self.host_settings_path.as_deref(),
            self.sidecar_path.as_deref(),
        ) && let Ok(insp) = inspect_hooks(host_path, sidecar_path)
        {
            self.welcome.status_line_hook_installed = Some(matches!(
                insp.status_line.state,
                crate::host::HookState::Installed(_)
            ));
            self.welcome.title_hook_installed = Some(matches!(
                insp.title.state,
                crate::host::HookState::Installed(_)
            ));
        } else {
            self.welcome.status_line_hook_installed = None;
            self.welcome.title_hook_installed = None;
        }
    }

    /// Returns the active [`ThemePalette`] configured on `self.config.globals.palette`, if any.
    #[must_use]
    pub fn active_theme_palette(&self) -> Option<&ThemePalette> {
        self.config.globals.palette.as_ref()
    }

    /// Queues an OSC 52 clipboard escape sequence to be written by `run_workbench`.
    pub fn queue_osc52(&mut self, sequence: String) {
        self.pending_osc52.push(sequence);
    }

    /// Drains and returns all queued OSC 52 clipboard escape sequences.
    pub fn take_pending_osc52(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_osc52)
    }

    /// Opens the shared Visual Color Picker modal for `target` starting from `current`,
    /// initializing swatches from the active theme palette and staging a live preview immediately.
    pub fn open_color_picker(&mut self, target: ColorPickerTarget, current: Option<ColorSpec>) {
        if self.is_text_input_active() {
            self.cancel_text_capture();
        }
        let palette = self.config.globals.palette.clone();
        let level = self.resolved_color_level();
        self.color_picker
            .open(target, current, palette.as_ref(), level);
        self.refresh_color_picker_preview();
    }

    /// Rebuilds the ephemeral staged preview [`Config`] for the open Visual Color Picker and
    /// re-renders `[4] Live Preview` without mutating `self.config`, dirty state, or undo history.
    pub fn refresh_color_picker_preview(&mut self) {
        if !self.color_picker.open {
            self.color_picker.staged_preview = None;
            return;
        }
        let mut preview_cfg = self.config.clone();
        let staged = self.color_picker.staged_color;
        if let Some(target) = self.color_picker.target.clone() {
            apply_color_picker_target_to_config(
                &mut preview_cfg,
                &self.inspector.target,
                &target,
                staged,
            );
        }
        self.color_picker.staged_preview = Some(preview_cfg);
        let width = self
            .last_layout
            .as_ref()
            .map_or(80, |l| l.preview_inner.width.max(1));
        self.refresh_previews(width);
    }

    /// Commits the staged color from the Visual Color Picker modal in a single undoable mutation
    /// (or closes cleanly with zero undo entries if the color is unchanged).
    pub fn apply_color_picker(&mut self) -> bool {
        if !self.color_picker.open {
            return false;
        }
        let target = self.color_picker.target.clone();
        let staged = self.color_picker.staged_color;
        let original = self.color_picker.original_color;
        self.color_picker.close();

        let width = self
            .last_layout
            .as_ref()
            .map_or(80, |l| l.preview_inner.width.max(1));

        if staged == original {
            self.refresh_previews(width);
            return false;
        }

        let changed = match target {
            Some(ColorPickerTarget::Settings { slot, .. }) => {
                self.mutate_config(|cfg| match slot {
                    GlobalColorSlot::Fg => cfg.globals.fg = staged,
                    GlobalColorSlot::Bg => cfg.globals.bg = staged,
                    GlobalColorSlot::StartCapFg => cfg.globals.start_cap_fg = staged,
                    GlobalColorSlot::EndCapFg => cfg.globals.end_cap_fg = staged,
                })
            }
            Some(ColorPickerTarget::Inspector { slot, .. }) => {
                match self.inspector.target.clone() {
                    Some(InspectorTarget::GalleryWidget { widget_type }) => {
                        if self.inspector.draft_widget.widget_type != widget_type {
                            self.inspector.draft_widget = WidgetInstance::new(widget_type);
                        }
                        let before = self.inspector.draft_widget.clone();
                        apply_color_slot_to_widget(&mut self.inspector.draft_widget, &slot, staged);
                        self.inspector.draft_widget != before
                    }
                    Some(InspectorTarget::StatusLineWidget {
                        line_index,
                        widget_index,
                    }) => self.mutate_config(|cfg| {
                        if let Some(inst) = cfg
                            .lines
                            .get_mut(line_index)
                            .and_then(|l| l.widgets.get_mut(widget_index))
                        {
                            apply_color_slot_to_widget(inst, &slot, staged);
                        }
                    }),
                    Some(InspectorTarget::TitleWidget { widget_index }) => {
                        self.mutate_config(|cfg| {
                            if let Some(inst) = cfg.title.widgets.get_mut(widget_index) {
                                apply_color_slot_to_widget(inst, &slot, staged);
                            }
                        })
                    }
                    Some(InspectorTarget::TitleSettings) | None => false,
                }
            }
            None => false,
        };

        self.refresh_previews(width);
        changed
    }

    /// Clears the active Visual Color Picker target to `None` (`Inherit`) as a single undoable edit.
    pub fn inherit_color_picker(&mut self) -> bool {
        if !self.color_picker.open {
            return false;
        }
        self.color_picker.select_inherit();
        self.apply_color_picker()
    }

    /// Cancels the Visual Color Picker modal and immediately restores `[4] Live Preview` without
    /// modifying `self.config`, dirty state, or undo history.
    pub fn cancel_color_picker(&mut self) {
        if !self.color_picker.open {
            return;
        }
        self.color_picker.close();
        let width = self
            .last_layout
            .as_ref()
            .map_or(80, |l| l.preview_inner.width.max(1));
        self.refresh_previews(width);
    }

    /// Opens the shared Option A rounded Symbol Picker modal for `target` starting from `current`,
    /// choosing the smart default tab for `target` and Nerd Font availability, and staging a live
    /// preview immediately.
    pub fn open_symbol_picker(&mut self, target: SymbolPickerTarget, current: Option<String>) {
        if self.text_capture != TextCapture::None {
            self.cancel_text_capture();
        }
        let nerd_font = self.resolved_nerd_font();
        self.symbol_picker.open(target, current, nerd_font);
        self.refresh_symbol_picker_preview();
    }

    /// Rebuilds the ephemeral staged preview [`Config`] for the open Symbol Picker and re-renders
    /// `[4] Live Preview` without mutating `self.config`, dirty state, or undo history.
    pub fn refresh_symbol_picker_preview(&mut self) {
        if !self.symbol_picker.open {
            self.symbol_picker.staged_preview = None;
            return;
        }
        let mut preview_cfg = self.config.clone();
        let staged = self.symbol_picker.staged_value.clone();
        let apply_mode = self.symbol_picker.apply_mode;
        if let Some(target) = self.symbol_picker.target.clone() {
            apply_symbol_picker_target_to_config(
                &mut preview_cfg,
                &self.inspector.target,
                &target,
                staged,
                apply_mode,
            );
        }
        self.symbol_picker.staged_preview = Some(preview_cfg);
        let width = self
            .last_layout
            .as_ref()
            .map_or(80, |l| l.preview_inner.width.max(1));
        self.refresh_previews(width);
    }

    /// Commits the staged symbol from the Symbol Picker modal in a single undoable mutation
    /// (or closes cleanly with zero undo entries if the value is unchanged).
    pub fn apply_symbol_picker(&mut self) -> bool {
        if !self.symbol_picker.open {
            return false;
        }
        let target = self.symbol_picker.target.clone();
        let staged = self.symbol_picker.staged_value.clone();
        let original = self.symbol_picker.original_value.clone();
        let apply_mode = self.symbol_picker.apply_mode;
        self.symbol_picker.close();

        let width = self
            .last_layout
            .as_ref()
            .map_or(80, |l| l.preview_inner.width.max(1));

        if staged == original && !matches!(target, Some(SymbolPickerTarget::GlobalCap { .. })) {
            self.refresh_previews(width);
            return false;
        }

        let changed = match target {
            Some(SymbolPickerTarget::GlobalCap { side, .. }) => self.mutate_config(|cfg| {
                apply_global_cap_with_mode(&mut cfg.globals, side, staged.clone(), apply_mode);
            }),
            Some(SymbolPickerTarget::GlobalDefaultSeparator { .. }) => self.mutate_config(|cfg| {
                cfg.globals.default_separator = staged.clone();
            }),
            Some(
                ref insp_target @ (SymbolPickerTarget::InspectorOptionGlyph { .. }
                | SymbolPickerTarget::InspectorWidgetCap { .. }
                | SymbolPickerTarget::InspectorWidgetSeparator { .. }),
            ) => match self.inspector.target.clone() {
                Some(InspectorTarget::GalleryWidget { widget_type }) => {
                    if self.inspector.draft_widget.widget_type != widget_type {
                        self.inspector.draft_widget = WidgetInstance::new(widget_type);
                    }
                    let before = self.inspector.draft_widget.clone();
                    apply_symbol_target_to_widget(
                        &mut self.inspector.draft_widget,
                        insp_target,
                        staged,
                    );
                    self.inspector.draft_widget != before
                }
                Some(InspectorTarget::StatusLineWidget {
                    line_index,
                    widget_index,
                }) => self.mutate_config(|cfg| {
                    if let Some(inst) = cfg
                        .lines
                        .get_mut(line_index)
                        .and_then(|l| l.widgets.get_mut(widget_index))
                    {
                        apply_symbol_target_to_widget(inst, insp_target, staged.clone());
                    }
                }),
                Some(InspectorTarget::TitleWidget { widget_index }) => self.mutate_config(|cfg| {
                    if let Some(inst) = cfg.title.widgets.get_mut(widget_index) {
                        apply_symbol_target_to_widget(inst, insp_target, staged.clone());
                    }
                }),
                Some(InspectorTarget::TitleSettings) | None => false,
            },
            None => false,
        };

        self.refresh_previews(width);
        changed
    }

    /// Cancels the Symbol Picker modal and immediately restores `[4] Live Preview` without
    /// modifying `self.config`, dirty state, or undo history.
    pub fn cancel_symbol_picker(&mut self) {
        if !self.symbol_picker.open {
            return;
        }
        self.symbol_picker.close();
        let width = self
            .last_layout
            .as_ref()
            .map_or(80, |l| l.preview_inner.width.max(1));
        self.refresh_previews(width);
    }

    /// Opens the Option A rounded Element Shape Picker modal pre-selected on the detected shape
    /// (defaulting to `"pill"` when custom) and stages a live preview immediately.
    pub fn open_shape_picker(&mut self) {
        if self.text_capture != TextCapture::None {
            self.cancel_text_capture();
        }
        let detected = detect_cap_shape(&self.config.globals);
        self.shape_picker.open(detected);
        self.refresh_shape_picker_preview();
    }

    /// Rebuilds the ephemeral staged preview [`Config`] for the open Element Shape Picker modal
    /// without mutating `self.config`, dirty state, or undo history.
    pub fn refresh_shape_picker_preview(&mut self) {
        if !self.shape_picker.open {
            self.shape_picker.staged_preview = None;
            return;
        }
        let mut preview_cfg = self.config.clone();
        if let Some(recipe) = self.shape_picker.selected_recipe() {
            apply_cap_shape(
                &mut preview_cfg.globals,
                recipe,
                self.shape_picker.keep_spacing,
            );
        }
        self.shape_picker.staged_preview = Some(preview_cfg);
        let width = self
            .last_layout
            .as_ref()
            .map_or(80, |l| l.preview_inner.width.max(1));
        self.refresh_previews(width);
    }

    /// Commits the highlighted [`CapShapeRecipe`] from the Element Shape Picker modal as a single
    /// undoable `HistoryStack` mutation (or closes cleanly with zero undo entries if unchanged).
    pub fn commit_shape_picker(&mut self) -> bool {
        if !self.shape_picker.open {
            return false;
        }
        let recipe = self.shape_picker.selected_recipe();
        let keep_spacing = self.shape_picker.keep_spacing;
        self.shape_picker.close();

        let width = self
            .last_layout
            .as_ref()
            .map_or(80, |l| l.preview_inner.width.max(1));

        let changed = if let Some(recipe) = recipe {
            self.mutate_config(|cfg| {
                apply_cap_shape(&mut cfg.globals, recipe, keep_spacing);
            })
        } else {
            false
        };

        self.refresh_previews(width);
        changed
    }

    /// Cancels the Element Shape Picker modal and immediately restores `[4] Live Preview` without
    /// modifying `self.config`, dirty state, or undo history.
    pub fn cancel_shape_picker(&mut self) {
        if !self.shape_picker.open {
            return;
        }
        self.shape_picker.close();
        let width = self
            .last_layout
            .as_ref()
            .map_or(80, |l| l.preview_inner.width.max(1));
        self.refresh_previews(width);
    }

    /// Returns `(explicit_opposite, global_opposite, theme_opposite)` for WCAG 2.1 contrast
    /// evaluation of the currently open Visual Color Picker target.
    #[must_use]
    pub fn color_picker_reference_colors(
        &self,
    ) -> (Option<ColorSpec>, Option<ColorSpec>, Option<ColorSpec>) {
        let editing_bg = self
            .color_picker
            .target
            .as_ref()
            .is_some_and(ColorPickerTarget::is_bg);
        let theme_opposite = self
            .config
            .globals
            .palette
            .as_ref()
            .and_then(|pal| if editing_bg { pal.fg } else { pal.bg });
        let global_opposite = if editing_bg {
            self.config.globals.fg
        } else {
            self.config.globals.bg
        };
        let explicit_opposite = match self.color_picker.target.as_ref() {
            Some(ColorPickerTarget::Inspector { .. }) => {
                let widget = match self.inspector.target.as_ref() {
                    Some(InspectorTarget::StatusLineWidget {
                        line_index,
                        widget_index,
                    }) => self
                        .config
                        .lines
                        .get(*line_index)
                        .and_then(|l| l.widgets.get(*widget_index)),
                    Some(InspectorTarget::TitleWidget { widget_index }) => {
                        self.config.title.widgets.get(*widget_index)
                    }
                    Some(InspectorTarget::GalleryWidget { .. }) => {
                        Some(&self.inspector.draft_widget)
                    }
                    Some(InspectorTarget::TitleSettings) | None => None,
                };
                widget.and_then(|inst| if editing_bg { inst.fg } else { inst.bg })
            }
            Some(ColorPickerTarget::Settings { .. }) | None => None,
        };
        (explicit_opposite, global_opposite, theme_opposite)
    }

    /// Returns the currently inspected [`WidgetInstance`] with any active staged Symbol Picker
    /// or Visual Color Picker edits overlaid (including `GalleryWidget` draft instances).
    #[must_use]
    pub(crate) fn effective_inspected_instance(&self) -> Option<WidgetInstance> {
        let preview_cfg = self.effective_preview_config();
        match self.inspector.target.as_ref()? {
            InspectorTarget::GalleryWidget { widget_type } => {
                if self.inspector.draft_widget.widget_type != *widget_type {
                    return None;
                }
                let mut draft = self.inspector.draft_widget.clone();
                if self.symbol_picker.open
                    && let Some(ref target) = self.symbol_picker.target
                {
                    apply_symbol_target_to_widget(
                        &mut draft,
                        target,
                        self.symbol_picker.staged_value.clone(),
                    );
                }
                if self.color_picker.open
                    && let Some(ColorPickerTarget::Inspector { ref slot, .. }) =
                        self.color_picker.target
                {
                    apply_color_slot_to_widget(&mut draft, slot, self.color_picker.staged_color);
                }
                Some(draft)
            }
            InspectorTarget::StatusLineWidget {
                line_index,
                widget_index,
            } => preview_cfg
                .lines
                .get(*line_index)
                .and_then(|l| l.widgets.get(*widget_index))
                .cloned(),
            InspectorTarget::TitleWidget { widget_index } => {
                preview_cfg.title.widgets.get(*widget_index).cloned()
            }
            InspectorTarget::TitleSettings => None,
        }
    }

    /// Returns the configuration that should drive the live Bottom Status Line and Top Window Title
    /// previews (staged Color Picker / Welcome / Themes live preview when active, otherwise
    /// `&self.config`).
    #[must_use]
    pub fn effective_preview_config(&self) -> &Config {
        effective_preview_config_ref(
            &self.config,
            self.active_tab,
            &self.color_picker,
            &self.symbol_picker,
            &self.shape_picker,
            &self.welcome,
            &self.themes,
        )
    }

    /// Returns `[PREVIEW: <name>]` when a non-destructive Welcome or `[Themes]` preview is staged.
    #[must_use]
    pub fn preview_badge(&self) -> Option<String> {
        if self.welcome.open
            && let Some((ref name, _)) = self.welcome.staged_preview
        {
            return Some(format!("[PREVIEW: {name}]"));
        }
        if self.active_tab == WorkbenchTab::Themes
            && let Some((ref name, _)) = self.themes.staged_preview
        {
            return Some(format!("[PREVIEW: {name}]"));
        }
        None
    }

    /// Attempts to save the working configuration safely.
    ///
    /// Intercepts [`ConfigStatus::Degraded`] and [`SaveError::OverwriteConfirmationRequired`] by
    /// opening the mandatory `F8` corrupt-config overwrite confirmation modal instead of mutating
    /// disk.
    pub fn try_save_config(&mut self, quit_after_save: bool) -> bool {
        if let ConfigStatus::Degraded(diag) = &self.config_status {
            self.dialogs.active = ActiveDialog::CorruptOverwrite(CorruptOverwriteDialog {
                diagnostic: diag.clone(),
                quit_after_save,
                selected_action: 0,
                error: None,
                window_rect: Rect::default(),
                close_button_rect: Rect::default(),
                action_rects: [Rect::default(); 3],
            });
            return false;
        }

        let Some(path) = self.config_path.clone() else {
            self.status_message =
                Some("No config file path configured; use Export (E) to save a copy.".to_owned());
            return false;
        };

        match save_config(
            &path,
            &self.config,
            SaveOptions {
                allow_overwrite_corrupt: false,
            },
        ) {
            Ok(outcome) => {
                self.mark_saved();
                self.config_status = ConfigStatus::Healthy;
                self.status_message = Some(format!("Saved config to {}", outcome.path.display()));
                if quit_after_save {
                    self.should_quit = true;
                }
                true
            }
            Err(SaveError::OverwriteConfirmationRequired(diag)) => {
                self.config_status = ConfigStatus::Degraded(diag.clone());
                self.dialogs.active = ActiveDialog::CorruptOverwrite(CorruptOverwriteDialog {
                    diagnostic: diag,
                    quit_after_save,
                    selected_action: 0,
                    error: None,
                    window_rect: Rect::default(),
                    close_button_rect: Rect::default(),
                    action_rects: [Rect::default(); 3],
                });
                false
            }
            Err(err) => {
                self.status_message = Some(format!("Save failed: {err}"));
                false
            }
        }
    }

    /// Opens the `F8` corrupt-config overwrite confirmation modal when `config_status` is degraded.
    pub fn open_corrupt_overwrite_dialog(&mut self, quit_after_save: bool) -> bool {
        let ConfigStatus::Degraded(diag) = self.config_status.clone() else {
            self.status_message =
                Some("Configuration is healthy; F8 recovery is not needed.".to_owned());
            return false;
        };
        if self.is_text_input_active() {
            self.cancel_text_capture();
        }
        self.dialogs.active = ActiveDialog::CorruptOverwrite(CorruptOverwriteDialog {
            diagnostic: diag,
            quit_after_save,
            selected_action: 0,
            error: None,
            window_rect: Rect::default(),
            close_button_rect: Rect::default(),
            action_rects: [Rect::default(); 3],
        });
        true
    }

    /// Returns `true` when any text field is actively capturing literal keystrokes.
    #[must_use]
    pub fn is_text_input_active(&self) -> bool {
        self.text_capture != TextCapture::None
            || (self.symbol_picker.open && self.symbol_picker.is_text_mode())
    }

    /// Cancels any active text-input capture without committing non-search fields.
    pub fn cancel_text_capture(&mut self) {
        self.text_capture = TextCapture::None;
        self.text_buffer.clear();
    }

    /// Opens the dedicated Settings window and focuses its first interactive row.
    pub fn open_settings(&mut self) {
        if self.is_text_input_active() {
            self.cancel_text_capture();
        }
        self.settings.open = true;
        self.settings.selected_row = 1;
        self.settings.scroll_offset = 0;
    }

    /// Closes the dedicated Settings window and cancels any active Settings text input.
    pub fn close_settings(&mut self) {
        if self.text_capture == TextCapture::SettingsDefaultSeparator {
            self.cancel_text_capture();
        }
        self.settings.open = false;
    }

    /// Toggles the dedicated Settings window open or closed.
    pub fn toggle_settings(&mut self) {
        if self.settings.open {
            self.close_settings();
        } else {
            self.open_settings();
        }
    }

    /// Returns `true` if `config` differs from `saved_config`.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.config != self.saved_config
    }

    /// Marks the current `config` as clean/saved.
    pub fn mark_saved(&mut self) {
        self.saved_config = self.config.clone();
    }

    /// Returns the effective [`ResolvedColorLevel`] for preview rendering.
    #[must_use]
    pub fn resolved_color_level(&self) -> ResolvedColorLevel {
        self.render_options
            .resolve_color_level(&self.config.globals)
    }

    /// Returns whether Nerd Font chrome icons should render for the active preview configuration.
    #[must_use]
    pub fn resolved_nerd_font(&self) -> bool {
        self.render_options
            .resolve_nerd_font(&self.effective_preview_config().globals)
    }

    /// Returns the centralized [`TuiIcons`] glyph table for [`Self::resolved_nerd_font`].
    #[must_use]
    pub fn icons(&self) -> TuiIcons {
        TuiIcons::for_nerd_font(self.resolved_nerd_font())
    }

    /// Reads [`WorkbenchPrefs`] from `self.config.extra["_local"]["workbench"]`.
    #[must_use]
    pub fn prefs(&self) -> WorkbenchPrefs {
        WorkbenchPrefs::from_config(&self.config)
    }

    /// Updates [`WorkbenchPrefs`] under `self.config.extra["_local"]["workbench"]` via
    /// undoable [`Self::mutate_config`].
    pub fn set_prefs(&mut self, prefs: WorkbenchPrefs) -> bool {
        self.mutate_config(|cfg| prefs.write_to_config(cfg))
    }

    /// Executes `mutate` on `self.config` and pushes a pre-mutation snapshot onto `self.history`
    /// only if `self.config` actually changed.
    pub fn mutate_config<F>(&mut self, mutate: F) -> bool
    where
        F: FnOnce(&mut Config),
    {
        let before = self.config.clone();
        mutate(&mut self.config);
        if self.config == before {
            return false;
        }
        self.history.push_snapshot(before);
        self.clamp_selected_line();
        true
    }

    /// Undoes the most recent configuration mutation.
    pub fn undo(&mut self) -> bool {
        if self.history.undo(&mut self.config) {
            self.clamp_selected_line();
            self.sync_staged_theme_preview_if_active();
            true
        } else {
            false
        }
    }

    /// Redoes the most recently undone configuration mutation.
    pub fn redo(&mut self) -> bool {
        if self.history.redo(&mut self.config) {
            self.clamp_selected_line();
            self.sync_staged_theme_preview_if_active();
            true
        } else {
            false
        }
    }

    fn sync_staged_theme_preview_if_active(&mut self) {
        if self.active_tab == WorkbenchTab::Themes && self.themes.staged_preview.is_some() {
            crate::tui::themes::stage_theme_preview(self, self.themes.selected_preset);
        }
    }

    /// Appends a new empty [`LineConfig`] and selects it (undoable).
    pub fn add_line(&mut self) -> bool {
        let changed = self.mutate_config(|cfg| {
            cfg.lines.push(LineConfig::default());
        });
        if changed && !self.config.lines.is_empty() {
            self.selected_line = self.config.lines.len() - 1;
        }
        changed
    }

    /// Removes the selected line when multiple lines exist, or clears the sole remaining line so
    /// `config.lines` retains at least one valid line (undoable).
    pub fn remove_selected_line(&mut self) -> bool {
        let len = self.config.lines.len();
        if len == 0 {
            return false;
        }
        if len == 1 {
            return self.clear_selected_line();
        }
        let target = self.selected_line.min(len - 1);
        self.mutate_config(|cfg| {
            cfg.lines.remove(target);
        })
    }

    /// Duplicates the selected line directly after itself and selects the clone (undoable).
    pub fn clone_selected_line(&mut self) -> bool {
        let len = self.config.lines.len();
        if len == 0 {
            return self.add_line();
        }
        let idx = self.selected_line.min(len - 1);
        let changed = self.mutate_config(|cfg| {
            let cloned = cfg.lines[idx].clone();
            cfg.lines.insert(idx + 1, cloned);
        });
        if changed {
            self.selected_line = (idx + 1).min(self.config.lines.len().saturating_sub(1));
        }
        changed
    }

    /// Clears all widgets from the selected line (undoable; no-op if already empty).
    pub fn clear_selected_line(&mut self) -> bool {
        let len = self.config.lines.len();
        if len == 0 {
            return false;
        }
        let idx = self.selected_line.min(len - 1);
        self.mutate_config(|cfg| {
            cfg.lines[idx].widgets.clear();
        })
    }

    /// Executes a bottom-bar [`LineAction`].
    pub fn apply_line_action(&mut self, action: LineAction) -> bool {
        match action {
            LineAction::AddLine => self.add_line(),
            LineAction::RemoveLine => self.remove_selected_line(),
            LineAction::CloneLine => self.clone_selected_line(),
            LineAction::ClearLine => self.clear_selected_line(),
        }
    }

    /// Selects a status bar line by zero-based index, clamped to valid bounds.
    pub fn select_line(&mut self, index: usize) {
        if self.config.lines.is_empty() {
            self.selected_line = 0;
            self.selected_bar_widget = None;
        } else {
            self.selected_line = index.min(self.config.lines.len() - 1);
            let wlen = self.config.lines[self.selected_line].widgets.len();
            self.selected_bar_widget = if wlen == 0 {
                None
            } else {
                let idx = self
                    .selected_bar_widget
                    .filter(|(l, _)| *l == self.selected_line)
                    .map_or(0, |(_, w)| w)
                    .min(wlen - 1);
                Some((self.selected_line, idx))
            };
        }
    }

    /// Returns whether the currently highlighted `[Themes]` preset includes a paired window title.
    #[must_use]
    pub fn staged_theme_affects_title(&self) -> bool {
        self.themes
            .catalog
            .presets
            .get(self.themes.selected_preset)
            .is_some_and(|preset| preset.title.is_some())
    }

    /// Computes the separated `[4]` preview dock mode for the active tab, Reference toggle, and
    /// `[Themes]` auto-reveal eligibility.
    #[must_use]
    pub fn preview_dock_mode(&self) -> PreviewDockMode {
        if self.active_tab == WorkbenchTab::WindowTitle {
            return PreviewDockMode::WindowTitle {
                show_bar_ref: self.show_preview_reference,
            };
        }
        let auto_eligible = self.active_tab == WorkbenchTab::Themes
            && !self.themes_auto_ref_suppressed
            && matches!(
                self.themes.apply_mode,
                ThemeApplyMode::LinesAndTitle | ThemeApplyMode::Full
            )
            && self.staged_theme_affects_title();
        PreviewDockMode::StatusLine {
            show_title_ref: self.show_preview_reference || auto_eligible,
            auto_ref: !self.show_preview_reference && auto_eligible,
        }
    }

    /// Toggles the session-only read-only Reference row inside `[4]`, or suppresses `[Themes]`
    /// auto-reveal when collapsing an automatically revealed `Title Ref`.
    pub fn toggle_preview_reference(&mut self) {
        if matches!(
            self.preview_dock_mode(),
            PreviewDockMode::StatusLine { auto_ref: true, .. }
        ) {
            self.themes_auto_ref_suppressed = true;
        } else {
            self.show_preview_reference = !self.show_preview_reference;
            self.themes_auto_ref_suppressed = false;
        }
    }

    /// Toggles `[4] Live Preview` between Edit mode (default) and In-Use mode, refreshing
    /// previews immediately without mutating `self.config`.
    pub fn toggle_preview_edit_mode(&mut self) {
        self.preview_edit_mode = !self.preview_edit_mode;
        let width = self
            .last_layout
            .as_ref()
            .map_or(80, |l| l.preview_inner.width.max(1));
        self.refresh_previews(width);
        self.status_message = Some(if self.preview_edit_mode {
            "Preview mode: Edit (flex guides & hidden chips)".to_owned()
        } else {
            "Preview mode: In Use (exact terminal output)".to_owned()
        });
    }

    /// Switches the active workbench tab, auto-reverting any staged `[Themes]` preview when
    /// leaving [`WorkbenchTab::Themes`].
    pub fn set_tab(&mut self, tab: WorkbenchTab) {
        if self.active_tab != tab {
            self.themes_auto_ref_suppressed = false;
        }
        if self.active_tab == WorkbenchTab::Themes && tab != WorkbenchTab::Themes {
            self.themes.staged_preview = None;
            self.themes.hovered_preset = None;
        }
        self.active_tab = tab;
        match tab {
            WorkbenchTab::WindowTitle => {
                if matches!(
                    self.inspector.target,
                    Some(InspectorTarget::StatusLineWidget { .. }) | None
                ) {
                    self.inspector.target = self
                        .selected_title_widget
                        .map(|widget_index| InspectorTarget::TitleWidget { widget_index })
                        .or(Some(InspectorTarget::TitleSettings));
                    self.inspector.selected_row = 0;
                    self.inspector.scroll_offset = 0;
                }
            }
            WorkbenchTab::StatusLine => {
                if matches!(
                    self.inspector.target,
                    Some(InspectorTarget::TitleSettings | InspectorTarget::TitleWidget { .. })
                        | None
                ) {
                    self.inspector.target = self
                        .gallery
                        .selected_widget_id(&self.registry)
                        .map(|widget_type| InspectorTarget::GalleryWidget { widget_type });
                    self.inspector.selected_row = 0;
                    self.inspector.scroll_offset = 0;
                }
            }
            WorkbenchTab::Themes => {
                crate::tui::themes::reload_themes_catalog(self);
                crate::tui::themes::stage_theme_preview(self, self.themes.selected_preset);
            }
            WorkbenchTab::Host => {
                crate::tui::host_tab::refresh_host_tab(self);
            }
        }
    }

    /// Advances to the next workbench tab.
    pub fn next_tab(&mut self) {
        self.set_tab(self.active_tab.next());
    }

    /// Moves to the previous workbench tab.
    pub fn prev_tab(&mut self) {
        self.set_tab(self.active_tab.prev());
    }

    /// Sets the active mock scenario.
    pub fn set_mock_scenario(&mut self, scenario: MockScenario) {
        self.mock_scenario = scenario;
    }

    /// Advances to the next [`MockScenario`] in [`MockScenario::ALL`].
    pub fn next_mock_scenario(&mut self) {
        let idx = MockScenario::ALL
            .iter()
            .position(|&s| s == self.mock_scenario)
            .unwrap_or(0);
        self.mock_scenario = MockScenario::ALL[(idx + 1) % MockScenario::ALL.len()];
    }

    /// Moves to the previous [`MockScenario`] in [`MockScenario::ALL`].
    pub fn prev_mock_scenario(&mut self) {
        let idx = MockScenario::ALL
            .iter()
            .position(|&s| s == self.mock_scenario)
            .unwrap_or(0);
        let prev_idx = if idx == 0 {
            MockScenario::ALL.len() - 1
        } else {
            idx - 1
        };
        self.mock_scenario = MockScenario::ALL[prev_idx];
    }

    /// Focuses a numbered workbench section (`1`–`4`).
    pub fn focus_section(&mut self, section: WorkbenchSection) {
        self.focused_section = section;
        if section == WorkbenchSection::Inspector
            && self
                .last_layout
                .as_ref()
                .is_some_and(|l| l.mode.uses_overlay_inspector())
        {
            self.inspector_overlay_open = true;
        }
    }

    /// Toggles the overlay Property Inspector used on `<100`-column viewports.
    pub fn toggle_inspector_overlay(&mut self) {
        self.inspector_overlay_open = !self.inspector_overlay_open;
    }

    /// Re-renders `last_rendered_status` and `last_rendered_title` for `preview_width` columns
    /// using the active [`MockScenario`] and [`Self::effective_preview_config`].
    pub fn refresh_previews(&mut self, preview_width: u16) {
        let ctx = self.mock_scenario.build_context();
        let width = usize::from(preview_width.max(1));
        let opts = self.render_options.clone().with_terminal_width(width);
        let status_edit_mode = self.preview_edit_mode
            && matches!(self.preview_dock_mode(), PreviewDockMode::StatusLine { .. });
        let status_opts = opts.clone().with_edit_mode(status_edit_mode);
        let cfg = effective_preview_config_ref(
            &self.config,
            self.active_tab,
            &self.color_picker,
            &self.symbol_picker,
            &self.shape_picker,
            &self.welcome,
            &self.themes,
        );
        self.last_rendered_status = self
            .render_engine
            .render_status_line(cfg, &ctx, &status_opts);
        self.last_rendered_title = self.render_engine.render_title(cfg, &ctx, &opts);
    }

    fn clamp_selected_line(&mut self) {
        if self.config.lines.is_empty() {
            self.selected_line = 0;
            self.selected_bar_widget = None;
        } else {
            if self.selected_line >= self.config.lines.len() {
                self.selected_line = self.config.lines.len() - 1;
            }
            let wlen = self.config.lines[self.selected_line].widgets.len();
            if wlen == 0 {
                self.selected_bar_widget = None;
            } else {
                let cur_w = self
                    .selected_bar_widget
                    .filter(|(l, _)| *l == self.selected_line)
                    .map_or(0, |(_, w)| w)
                    .min(wlen - 1);
                self.selected_bar_widget = Some((self.selected_line, cur_w));
            }
        }

        if self.config.title.widgets.is_empty() {
            self.selected_title_widget = None;
        } else {
            let cur_t = self
                .selected_title_widget
                .unwrap_or(0)
                .min(self.config.title.widgets.len() - 1);
            self.selected_title_widget = Some(cur_t);
        }

        match self.inspector.target.clone() {
            Some(InspectorTarget::StatusLineWidget {
                line_index,
                widget_index,
            }) => {
                if line_index >= self.config.lines.len()
                    || self.config.lines[line_index].widgets.is_empty()
                {
                    self.inspector.target = self
                        .gallery
                        .selected_widget_id(&self.registry)
                        .map(|id| InspectorTarget::GalleryWidget { widget_type: id });
                } else if widget_index >= self.config.lines[line_index].widgets.len() {
                    self.inspector.target = Some(InspectorTarget::StatusLineWidget {
                        line_index,
                        widget_index: self.config.lines[line_index].widgets.len() - 1,
                    });
                }
            }
            Some(InspectorTarget::TitleWidget { widget_index }) => {
                if self.config.title.widgets.is_empty() {
                    self.inspector.target = Some(InspectorTarget::TitleSettings);
                } else if widget_index >= self.config.title.widgets.len() {
                    self.inspector.target = Some(InspectorTarget::TitleWidget {
                        widget_index: self.config.title.widgets.len() - 1,
                    });
                }
            }
            _ => {}
        }
    }
}

fn effective_preview_config_ref<'a>(
    config: &'a Config,
    active_tab: WorkbenchTab,
    color_picker: &'a ColorPickerState,
    symbol_picker: &'a SymbolPickerState,
    shape_picker: &'a ShapePickerState,
    welcome: &'a WelcomeState,
    themes: &'a ThemesState,
) -> &'a Config {
    if shape_picker.open
        && let Some(ref staged) = shape_picker.staged_preview
    {
        return staged;
    }
    if symbol_picker.open
        && let Some(ref staged) = symbol_picker.staged_preview
    {
        return staged;
    }
    if color_picker.open
        && let Some(ref staged) = color_picker.staged_preview
    {
        return staged;
    }
    if welcome.open
        && let Some((_, ref staged)) = welcome.staged_preview
    {
        return staged;
    }
    if active_tab == WorkbenchTab::Themes
        && let Some((_, ref staged)) = themes.staged_preview
    {
        return staged;
    }
    config
}

fn apply_symbol_picker_target_to_config(
    cfg: &mut Config,
    inspector_target: &Option<InspectorTarget>,
    picker_target: &SymbolPickerTarget,
    value: Option<String>,
    apply_mode: SymbolApplyMode,
) {
    match picker_target {
        SymbolPickerTarget::GlobalCap { side, .. } => {
            apply_global_cap_with_mode(&mut cfg.globals, *side, value, apply_mode);
        }
        SymbolPickerTarget::GlobalDefaultSeparator { .. } => {
            cfg.globals.default_separator = value;
        }
        SymbolPickerTarget::InspectorOptionGlyph { .. }
        | SymbolPickerTarget::InspectorWidgetCap { .. }
        | SymbolPickerTarget::InspectorWidgetSeparator { .. } => match inspector_target {
            Some(InspectorTarget::StatusLineWidget {
                line_index,
                widget_index,
            }) => {
                if let Some(inst) = cfg
                    .lines
                    .get_mut(*line_index)
                    .and_then(|l| l.widgets.get_mut(*widget_index))
                {
                    apply_symbol_target_to_widget(inst, picker_target, value);
                }
            }
            Some(InspectorTarget::TitleWidget { widget_index }) => {
                if let Some(inst) = cfg.title.widgets.get_mut(*widget_index) {
                    apply_symbol_target_to_widget(inst, picker_target, value);
                }
            }
            Some(InspectorTarget::GalleryWidget { .. } | InspectorTarget::TitleSettings) | None => {
            }
        },
    }
}

fn apply_symbol_target_to_widget(
    inst: &mut WidgetInstance,
    picker_target: &SymbolPickerTarget,
    value: Option<String>,
) {
    match picker_target {
        SymbolPickerTarget::InspectorOptionGlyph { key, .. } => match value {
            Some(text) => {
                inst.options
                    .insert(key.clone(), serde_json::Value::String(text));
            }
            None => {
                inst.options.remove(key);
            }
        },
        SymbolPickerTarget::InspectorWidgetCap { side, .. } => match side {
            CapSide::Start => inst.start_cap = value,
            CapSide::End => inst.end_cap = value,
        },
        SymbolPickerTarget::InspectorWidgetSeparator { .. } => {
            inst.separator = value;
        }
        SymbolPickerTarget::GlobalCap { .. }
        | SymbolPickerTarget::GlobalDefaultSeparator { .. } => {}
    }
}

fn apply_color_picker_target_to_config(
    cfg: &mut Config,
    inspector_target: &Option<InspectorTarget>,
    picker_target: &ColorPickerTarget,
    value: Option<ColorSpec>,
) {
    match picker_target {
        ColorPickerTarget::Settings { slot, .. } => match slot {
            GlobalColorSlot::Fg => cfg.globals.fg = value,
            GlobalColorSlot::Bg => cfg.globals.bg = value,
            GlobalColorSlot::StartCapFg => cfg.globals.start_cap_fg = value,
            GlobalColorSlot::EndCapFg => cfg.globals.end_cap_fg = value,
        },
        ColorPickerTarget::Inspector { slot, .. } => match inspector_target {
            Some(InspectorTarget::StatusLineWidget {
                line_index,
                widget_index,
            }) => {
                if let Some(inst) = cfg
                    .lines
                    .get_mut(*line_index)
                    .and_then(|l| l.widgets.get_mut(*widget_index))
                {
                    apply_color_slot_to_widget(inst, slot, value);
                }
            }
            Some(InspectorTarget::TitleWidget { widget_index }) => {
                if let Some(inst) = cfg.title.widgets.get_mut(*widget_index) {
                    apply_color_slot_to_widget(inst, slot, value);
                }
            }
            Some(InspectorTarget::GalleryWidget { .. } | InspectorTarget::TitleSettings) | None => {
            }
        },
    }
}

fn apply_color_slot_to_widget(
    inst: &mut WidgetInstance,
    slot: &ColorSlot,
    value: Option<ColorSpec>,
) {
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

fn sidecar_path_for_config(config_path: &Path) -> PathBuf {
    match config_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => displaced_hooks_sidecar_path(parent),
        _ => displaced_hooks_sidecar_path(Path::new(".")),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::config::{WidgetInstance, export_portable, widget_ids};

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
    fn dirty_tracking_and_bounded_undo_redo_depth_100() {
        let mut app = test_app();
        assert!(!app.is_dirty());
        assert!(!app.history.can_undo());
        assert!(!app.history.can_redo());

        // No-op mutation must not push an undo snapshot or mark dirty.
        assert!(!app.mutate_config(|_| {}));
        assert!(!app.is_dirty());
        assert_eq!(app.history.undo_len(), 0);

        // Perform 105 distinct mutations; undo depth must stay capped at 100.
        for i in 1..=105usize {
            let changed = app.mutate_config(|cfg| {
                cfg.title.max_length = Some(i);
            });
            assert!(changed);
        }
        assert!(app.is_dirty());
        assert_eq!(app.config.title.max_length, Some(105));
        assert_eq!(app.history.undo_len(), HISTORY_LIMIT);
        assert_eq!(app.history.redo_len(), 0);

        // Undo 3 steps -> restores exact snapshots 104, 103, 102.
        assert!(app.undo());
        assert_eq!(app.config.title.max_length, Some(104));
        assert!(app.undo());
        assert_eq!(app.config.title.max_length, Some(103));
        assert!(app.undo());
        assert_eq!(app.config.title.max_length, Some(102));
        assert_eq!(app.history.undo_len(), 97);
        assert_eq!(app.history.redo_len(), 3);

        // Redo 2 steps -> restores 103, 104.
        assert!(app.redo());
        assert_eq!(app.config.title.max_length, Some(103));
        assert!(app.redo());
        assert_eq!(app.config.title.max_length, Some(104));
        assert_eq!(app.history.redo_len(), 1);

        // New edit clears redo stack.
        assert!(app.mutate_config(|cfg| {
            cfg.title.max_length = Some(999);
        }));
        assert_eq!(app.history.redo_len(), 0);
        assert_eq!(app.config.title.max_length, Some(999));

        // Undo remaining 100 steps -> oldest retained snapshot is max_length=Some(5).
        let mut undo_count = 0usize;
        while app.undo() {
            undo_count += 1;
        }
        assert_eq!(undo_count, 100);
        assert_eq!(app.config.title.max_length, Some(5));
        assert!(!app.undo());

        // Redo back to 999 and mark_saved clears dirty flag.
        while app.redo() {}
        assert_eq!(app.config.title.max_length, Some(999));
        app.mark_saved();
        assert!(!app.is_dirty());
    }

    #[test]
    fn local_workbench_prefs_defaults_round_trip_and_portable_export_stripping() {
        let mut cfg = Config::default();
        assert_eq!(
            WorkbenchPrefs::from_config(&cfg),
            WorkbenchPrefs {
                welcome_dismissed: false,
                drag_and_drop: false,
                hover_feedback: true,
            }
        );

        // Preserve sibling `_local` keys when updating `_local.workbench`.
        cfg.extra.insert(
            LOCAL_METADATA_KEY.to_owned(),
            json!({
                "notes": "keep me",
                "workbench": { "custom_flag": 42 }
            }),
        );
        let modified = WorkbenchPrefs {
            welcome_dismissed: true,
            drag_and_drop: true,
            hover_feedback: false,
        };
        modified.write_to_config(&mut cfg);

        let serialized = serde_json::to_string(&cfg).expect("serialize config");
        let reloaded: Config = serde_json::from_str(&serialized).expect("reload config");
        assert_eq!(WorkbenchPrefs::from_config(&reloaded), modified);
        assert_eq!(
            reloaded.extra[LOCAL_METADATA_KEY]["notes"],
            json!("keep me")
        );
        assert_eq!(
            reloaded.extra[LOCAL_METADATA_KEY]["workbench"]["custom_flag"],
            json!(42)
        );

        // Portable export must strip `_local` completely.
        let portable = export_portable(&reloaded).expect("export portable");
        let portable_val: Value = serde_json::from_str(&portable).expect("parse portable json");
        assert!(portable_val.get(LOCAL_METADATA_KEY).is_none());
        assert!(!portable.contains("welcome_dismissed"));
        assert!(!portable.contains("drag_and_drop"));
    }

    #[test]
    fn line_management_actions_preserve_bounds_and_support_undo_redo() {
        let mut app = test_app();
        assert_eq!(app.config.lines.len(), 1);
        assert_eq!(app.selected_line, 0);
        assert!(!app.config.lines[0].widgets.is_empty());

        // Clone line 0 -> 2 lines, selected_line = 1.
        assert!(app.clone_selected_line());
        assert_eq!(app.config.lines.len(), 2);
        assert_eq!(app.selected_line, 1);
        assert_eq!(app.config.lines[0], app.config.lines[1]);

        // Add empty line -> 3 lines, selected_line = 2.
        assert!(app.add_line());
        assert_eq!(app.config.lines.len(), 3);
        assert_eq!(app.selected_line, 2);
        assert!(app.config.lines[2].widgets.is_empty());

        // Clear already-empty line 2 is a no-op.
        assert!(!app.clear_selected_line());

        // Select line 1 and clear it -> line 1 becomes empty.
        app.select_line(1);
        assert!(app.clear_selected_line());
        assert!(app.config.lines[1].widgets.is_empty());

        // Remove line 2 -> back to 2 lines, selected_line clamped in bounds.
        app.select_line(2);
        assert!(app.remove_selected_line());
        assert_eq!(app.config.lines.len(), 2);
        assert_eq!(app.selected_line, 1);

        // Remove line 1 -> 1 line left, selected_line = 0.
        assert!(app.remove_selected_line());
        assert_eq!(app.config.lines.len(), 1);
        assert_eq!(app.selected_line, 0);

        // Remove sole non-empty line clears it instead of dropping below 1 line.
        assert!(!app.config.lines[0].widgets.is_empty());
        assert!(app.remove_selected_line());
        assert_eq!(app.config.lines.len(), 1);
        assert_eq!(app.selected_line, 0);
        assert!(app.config.lines[0].widgets.is_empty());

        // Removing sole already-empty line is a no-op.
        assert!(!app.remove_selected_line());

        // Undo restores non-empty line 0.
        assert!(app.undo());
        assert_eq!(app.config.lines.len(), 1);
        assert!(!app.config.lines[0].widgets.is_empty());

        // Test selecting out-of-bounds clamps safely.
        app.select_line(99);
        assert_eq!(app.selected_line, 0);

        // Ensure widgets can still be mutated after undo/redo.
        assert!(app.mutate_config(|cfg| {
            cfg.lines[0]
                .widgets
                .push(WidgetInstance::new(widget_ids::MEMORY));
        }));
        assert!(app.undo());
        assert!(app.redo());
    }

    #[test]
    fn preview_dock_mode_separates_tabs_toggles_reference_and_auto_reveals_on_themes() {
        let mut app = test_app();
        assert!(!app.show_preview_reference);
        assert!(!app.themes_auto_ref_suppressed);
        assert_eq!(
            app.preview_dock_mode(),
            PreviewDockMode::StatusLine {
                show_title_ref: false,
                auto_ref: false,
            }
        );

        // Toggle reference ON on StatusLine -> WindowTitle inherits show_preview_reference as show_bar_ref.
        app.toggle_preview_reference();
        assert!(app.show_preview_reference);
        assert_eq!(
            app.preview_dock_mode(),
            PreviewDockMode::StatusLine {
                show_title_ref: true,
                auto_ref: false,
            }
        );
        app.set_tab(WorkbenchTab::WindowTitle);
        assert_eq!(
            app.preview_dock_mode(),
            PreviewDockMode::WindowTitle { show_bar_ref: true }
        );
        app.toggle_preview_reference();
        assert!(!app.show_preview_reference);
        assert_eq!(
            app.preview_dock_mode(),
            PreviewDockMode::WindowTitle {
                show_bar_ref: false
            }
        );

        // Switching to Themes with a paired-title preset under LinesOnly stays collapsed;
        // LinesAndTitle / Full auto-reveals Title Ref with auto_ref = true.
        app.set_tab(WorkbenchTab::Themes);
        let paired_idx = app
            .themes
            .catalog
            .presets
            .iter()
            .position(|p| p.title.is_some())
            .expect("built-in preset with paired title");
        let color_only_idx = app
            .themes
            .catalog
            .presets
            .iter()
            .position(|p| p.title.is_none())
            .expect("built-in color preset without paired title");
        app.themes.selected_preset = paired_idx;
        app.themes.apply_mode = ThemeApplyMode::LinesOnly;
        assert_eq!(
            app.preview_dock_mode(),
            PreviewDockMode::StatusLine {
                show_title_ref: false,
                auto_ref: false,
            }
        );

        app.themes.apply_mode = ThemeApplyMode::LinesAndTitle;
        assert_eq!(
            app.preview_dock_mode(),
            PreviewDockMode::StatusLine {
                show_title_ref: true,
                auto_ref: true,
            }
        );

        // Color-only preset without paired title does NOT auto-reveal.
        app.themes.selected_preset = color_only_idx;
        assert_eq!(
            app.preview_dock_mode(),
            PreviewDockMode::StatusLine {
                show_title_ref: false,
                auto_ref: false,
            }
        );

        // Back to paired preset under Full scope -> auto-reveals; toggle_preview_reference suppresses it.
        app.themes.selected_preset = paired_idx;
        app.themes.apply_mode = ThemeApplyMode::Full;
        assert_eq!(
            app.preview_dock_mode(),
            PreviewDockMode::StatusLine {
                show_title_ref: true,
                auto_ref: true,
            }
        );
        app.toggle_preview_reference();
        assert!(app.themes_auto_ref_suppressed);
        assert!(!app.show_preview_reference);
        assert_eq!(
            app.preview_dock_mode(),
            PreviewDockMode::StatusLine {
                show_title_ref: false,
                auto_ref: false,
            }
        );

        // Switching tabs resets themes_auto_ref_suppressed.
        app.set_tab(WorkbenchTab::Host);
        assert!(!app.themes_auto_ref_suppressed);
        app.set_tab(WorkbenchTab::Themes);
        assert_eq!(
            app.preview_dock_mode(),
            PreviewDockMode::StatusLine {
                show_title_ref: true,
                auto_ref: true,
            }
        );
    }

    #[test]
    fn shape_picker_stages_live_preview_commits_single_undo_and_cancels_cleanly() {
        let mut app = test_app();
        app.open_shape_picker();
        assert!(app.shape_picker.open);
        assert_eq!(app.history.undo_len(), 0);
        assert!(!app.is_dirty());

        // Jump to "pill" and refresh staged preview: effective_preview_config reflects "pill"
        // while self.config remains untouched ("none").
        assert!(app.shape_picker.jump_top());
        app.refresh_shape_picker_preview();
        assert_eq!(
            detect_cap_shape(&app.effective_preview_config().globals).map(|r| r.id),
            Some("pill")
        );
        assert_eq!(
            detect_cap_shape(&app.config.globals).map(|r| r.id),
            Some("none")
        );
        assert!(!app.is_dirty());
        assert_eq!(app.history.undo_len(), 0);

        // Cancel restores preview to self.config with zero history entries.
        app.cancel_shape_picker();
        assert!(!app.shape_picker.open);
        assert_eq!(
            detect_cap_shape(&app.effective_preview_config().globals).map(|r| r.id),
            Some("none")
        );
        assert_eq!(app.history.undo_len(), 0);

        // Re-open, select "pill", commit -> 1 undoable edit reverted completely by undo().
        app.open_shape_picker();
        assert!(app.shape_picker.jump_top());
        app.refresh_shape_picker_preview();
        assert!(app.commit_shape_picker());
        assert!(!app.shape_picker.open);
        assert_eq!(
            detect_cap_shape(&app.config.globals).map(|r| r.id),
            Some("pill")
        );
        assert_eq!(app.history.undo_len(), 1);
        assert!(app.undo());
        assert_eq!(
            detect_cap_shape(&app.config.globals).map(|r| r.id),
            Some("none")
        );
    }
}
