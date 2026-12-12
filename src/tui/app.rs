//! Core workbench application state, bounded undo/redo history, and `_local.workbench` preferences.

use std::collections::VecDeque;
use std::fmt;
use std::path::{Path, PathBuf};

use ratatui::layout::Rect;
use serde_json::{Map, Value};

use crate::cli::CliEnv;
use crate::config::{
    Config, ConfigDiagnostic, ConfigDiagnosticKind, ConfigStatus, DEGRADED_CONFIG_BADGE,
    LOCAL_METADATA_KEY, LineConfig, load_config,
};
use crate::render::{
    RenderEngine, RenderOptions, RenderedStatusLine, RenderedTitle, ResolvedColorLevel,
};
use crate::tui::gallery::GalleryState;
use crate::tui::inspector::{ColorPickerMode, InspectorState, InspectorTarget};
use crate::tui::interaction::{InteractionState, TitleHitSpan};
use crate::tui::layout::WorkbenchLayout;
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
    /// Typing a `#RRGGBB` truecolor hex value inside the Inspector color picker.
    InspectorHexColor {
        /// Row index inside the built Inspector row list.
        row_index: usize,
    },
    /// Typing `config.title.separator` inside the Inspector.
    TitleSeparator,
    /// Typing `config.title.max_length` inside the Inspector.
    TitleMaxLength,
    /// Typing `config.globals.default_separator` inside the Settings window.
    SettingsDefaultSeparator,
    /// Typing a `#RRGGBB` truecolor hex value for a global color inside the Settings window.
    SettingsHexColor {
        /// Target global color slot (`Fg` or `Bg`).
        slot: GlobalColorSlot,
    },
}

/// Target global color slot edited inside the Settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlobalColorSlot {
    /// Global foreground color (`config.globals.fg`).
    Fg,
    /// Global background color (`config.globals.bg`).
    Bg,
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
    /// Active color picker mode (`Basic16` / `Ansi256` / `TruecolorHex`).
    pub color_mode: ColorPickerMode,
    /// Last hex validation error message, if any.
    pub hex_error: Option<String>,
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
            color_mode: ColorPickerMode::Basic16,
            hex_error: None,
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
    /// Click-activate / hover-place-or-swap and opt-in drag-and-drop state.
    pub interaction: InteractionState,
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
            interaction: InteractionState::default(),
            title_bar_spans: Vec::new(),
            title_strip_rect: None,
            title_strip_spans: Vec::new(),
            render_engine: RenderEngine::with_builtins(),
            render_options,
            last_layout: None,
            last_rendered_status: RenderedStatusLine::default(),
            last_rendered_title: RenderedTitle::default(),
            status_message: None,
            should_quit: false,
        };
        app.refresh_previews(80);
        app
    }

    /// Loads configuration and rendering environment using `env` and optional `--config` override.
    #[must_use]
    pub fn from_env(config_override: Option<&Path>, env: &CliEnv) -> Self {
        let render_options = env.to_render_options();
        match env.resolve_config_path(config_override) {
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
        }
    }

    /// Returns `true` when any text field is actively capturing literal keystrokes.
    #[must_use]
    pub fn is_text_input_active(&self) -> bool {
        self.text_capture != TextCapture::None
    }

    /// Cancels any active text-input capture without committing non-search fields.
    pub fn cancel_text_capture(&mut self) {
        self.text_capture = TextCapture::None;
        self.text_buffer.clear();
        self.inspector.hex_error = None;
        self.settings.hex_error = None;
    }

    /// Opens the dedicated Settings window and focuses its first interactive row.
    pub fn open_settings(&mut self) {
        if self.is_text_input_active() {
            self.cancel_text_capture();
        }
        self.settings.open = true;
        self.settings.selected_row = 1;
        self.settings.scroll_offset = 0;
        self.settings.hex_error = None;
    }

    /// Closes the dedicated Settings window and cancels any active Settings text input.
    pub fn close_settings(&mut self) {
        if matches!(
            self.text_capture,
            TextCapture::SettingsDefaultSeparator | TextCapture::SettingsHexColor { .. }
        ) {
            self.cancel_text_capture();
        }
        self.settings.open = false;
        self.settings.hex_error = None;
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
            true
        } else {
            false
        }
    }

    /// Redoes the most recently undone configuration mutation.
    pub fn redo(&mut self) -> bool {
        if self.history.redo(&mut self.config) {
            self.clamp_selected_line();
            true
        } else {
            false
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

    /// Switches the active workbench tab.
    pub fn set_tab(&mut self, tab: WorkbenchTab) {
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
            WorkbenchTab::Themes | WorkbenchTab::Host => {}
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
    /// using the active [`MockScenario`].
    pub fn refresh_previews(&mut self, preview_width: u16) {
        let ctx = self.mock_scenario.build_context();
        let width = usize::from(preview_width.max(1));
        let opts = self.render_options.clone().with_terminal_width(width);
        self.last_rendered_status =
            self.render_engine
                .render_status_line(&self.config, &ctx, &opts);
        self.last_rendered_title = self.render_engine.render_title(&self.config, &ctx, &opts);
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::config::{WidgetInstance, export_portable, widget_ids};

    fn test_app() -> WorkbenchApp {
        WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        )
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
}
