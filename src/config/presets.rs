//! Embedded built-in presets, fault-tolerant user preset scanning, and non-destructive preset application.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::palettes::{
    builtin_color_presets, palette_catppuccin_mocha, palette_kanagawa_wave, palette_tokyo_night,
};
use super::schema::{
    BasicColor, CURRENT_SCHEMA_VERSION, CapJoinMode, CapsuleFillMode, CenterMode, ColorSpec,
    Config, GlobalConfig, HideCondition, LineConfig, PaddingSpec, ThemePalette, TitleConfig,
    WidgetInstance, widget_ids,
};

/// Classification of a [`Preset`] controlling which configuration dimensions it updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeKind {
    /// Updates widget lines and structural layout globals while keeping active colors and palette.
    Layout,
    /// Updates semantic palette and color globals while keeping widget lines, title, and layout globals.
    Color,
    /// Updates both layout and color dimensions (default for legacy or unspecified presets).
    #[default]
    Compound,
}

/// Origin of a [`Preset`] entry in a [`PresetCatalog`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetSource {
    /// Compiled directly into the `agy-statusline` binary.
    BuiltIn,
    /// Loaded from a `.json` file inside `<config-dir>/presets/`.
    User {
        /// Filesystem path of the loaded user preset file.
        path: PathBuf,
    },
}

/// Visual subset of [`GlobalConfig`] controlled by presets.
///
/// Deliberately excludes terminal capability and user environment preferences (`use_theme_bg`,
/// `nerd_font`, `color_level`, `number_format`, and `extra`) so applying a visual theme does not
/// clobber them unless [`PresetApplyScope::FullReset`] is explicitly requested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisualGlobals {
    /// Default horizontal cell padding applied to widgets.
    pub default_padding: PaddingSpec,
    /// Default separator inserted between adjacent widgets.
    pub default_separator: Option<String>,
    /// Propagate foreground/background styling from adjacent widgets when enabled.
    pub inherit_colors: bool,
    /// Render all widgets in bold unless overridden.
    pub global_bold: bool,
    /// Strip decorative labels/icons for a minimalist layout.
    pub minimalist: bool,
    /// Optional global foreground color override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fg: Option<ColorSpec>,
    /// Optional global background color override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<ColorSpec>,
    /// Optional semantic theme palette override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub palette: Option<ThemePalette>,
    /// Optional global leading cap symbol placed at the start of capsules.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_cap: Option<String>,
    /// Optional global trailing cap symbol placed at the end of capsules.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_cap: Option<String>,
    /// Cap orientation mode for capsules on the right half of a status line.
    #[serde(skip_serializing_if = "CenterMode::is_off")]
    pub center_mode: CenterMode,
    /// Capsule surface fill behavior (`auto`, `on`, or `off`).
    #[serde(skip_serializing_if = "CapsuleFillMode::is_auto")]
    pub capsule_fill: CapsuleFillMode,
    /// Adjacent element cap join mode (`standalone` or `chained`).
    #[serde(skip_serializing_if = "CapJoinMode::is_standalone")]
    pub cap_join: CapJoinMode,
    /// Optional global foreground color override for leading caps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_cap_fg: Option<ColorSpec>,
    /// Optional global foreground color override for trailing caps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_cap_fg: Option<ColorSpec>,
}

impl Default for VisualGlobals {
    fn default() -> Self {
        Self::from(&GlobalConfig::default())
    }
}

impl From<&GlobalConfig> for VisualGlobals {
    fn from(globals: &GlobalConfig) -> Self {
        Self {
            default_padding: globals.default_padding,
            default_separator: globals.default_separator.clone(),
            inherit_colors: globals.inherit_colors,
            global_bold: globals.global_bold,
            minimalist: globals.minimalist,
            fg: globals.fg,
            bg: globals.bg,
            palette: globals.palette.clone(),
            start_cap: globals.start_cap.clone(),
            end_cap: globals.end_cap.clone(),
            center_mode: globals.center_mode,
            capsule_fill: globals.capsule_fill,
            cap_join: globals.cap_join,
            start_cap_fg: globals.start_cap_fg,
            end_cap_fg: globals.end_cap_fg,
        }
    }
}

impl VisualGlobals {
    /// Applies structural layout defaults (`default_padding`, `default_separator`, `minimalist`,
    /// `start_cap`, `end_cap`, `center_mode`, `capsule_fill`, `cap_join`) onto `globals` while
    /// preserving color, palette, and non-visual preferences.
    pub fn apply_layout_to(&self, globals: &mut GlobalConfig) {
        globals.default_padding = self.default_padding;
        globals
            .default_separator
            .clone_from(&self.default_separator);
        globals.minimalist = self.minimalist;
        globals.start_cap.clone_from(&self.start_cap);
        globals.end_cap.clone_from(&self.end_cap);
        globals.center_mode = self.center_mode;
        globals.capsule_fill = self.capsule_fill;
        globals.cap_join = self.cap_join;
    }

    /// Applies color and palette defaults (`palette`, `fg`, `bg`, `inherit_colors`, `global_bold`,
    /// `start_cap_fg`, `end_cap_fg`) onto `globals` while preserving structural layout and
    /// non-visual preferences.
    pub fn apply_color_to(&self, globals: &mut GlobalConfig) {
        globals.palette.clone_from(&self.palette);
        globals.fg = self.fg;
        globals.bg = self.bg;
        globals.inherit_colors = self.inherit_colors;
        globals.global_bold = self.global_bold;
        globals.start_cap_fg = self.start_cap_fg;
        globals.end_cap_fg = self.end_cap_fg;
    }

    /// Applies both layout and color visual defaults onto `globals` while leaving
    /// `use_theme_bg`, `nerd_font`, `color_level`, `number_format`, and `extra` intact.
    pub fn apply_to(&self, globals: &mut GlobalConfig) {
        self.apply_layout_to(globals);
        self.apply_color_to(globals);
    }
}

/// Named starter or user-defined configuration layout and visual theme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    /// Stable identifier (e.g., `"default"`, `"minimal"`, `"nerd-font"`).
    pub id: String,
    /// Human-readable display name.
    pub name: String,
    /// Short summary explaining the preset's layout and intended terminal profile.
    pub description: String,
    /// Searchable classification tags (e.g., `"1-line"`, `"nerd-font"`).
    pub tags: Vec<String>,
    /// Classification controlling whether this preset updates layout, color, or both.
    #[serde(default)]
    pub kind: ThemeKind,
    /// Whether this preset came from built-in defaults or a user file.
    pub source: PresetSource,
    /// Ordered status bar lines defined by this preset.
    pub lines: Vec<LineConfig>,
    /// Optional paired `--title` window title strip.
    pub title: Option<TitleConfig>,
    /// Visual global styling applied by this preset.
    pub visual_globals: VisualGlobals,
}

/// Non-fatal diagnostic recorded when a user preset file in `<config-dir>/presets/` cannot be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetDiagnostic {
    /// Path of the unreadable or malformed preset file (or presets directory).
    pub path: PathBuf,
    /// Human-readable reason the preset was skipped.
    pub message: String,
}

impl fmt::Display for PresetDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.message)
    }
}

/// Combined catalog of built-in and user-discovered presets plus non-fatal load diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct PresetCatalog {
    /// Deterministic ordered list of usable presets.
    pub presets: Vec<Preset>,
    /// Malformed or unreadable user preset entries encountered during scanning.
    pub diagnostics: Vec<PresetDiagnostic>,
}

impl PresetCatalog {
    /// Looks up a preset by exact `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Preset> {
        self.presets.iter().find(|preset| preset.id == id)
    }

    /// Returns references to all presets matching `kind`, preserving catalog order.
    #[must_use]
    pub fn by_kind(&self, kind: ThemeKind) -> Vec<&Preset> {
        self.presets
            .iter()
            .filter(|preset| preset.kind == kind)
            .collect()
    }
}

/// Scope controlling which parts of a [`Config`] are updated by [`apply_preset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PresetApplyScope {
    /// Replace kind-relevant `lines` and visual `globals`; preserve `use_theme_bg`, `nerd_font`,
    /// `color_level`, `number_format`, and `extra`.
    #[default]
    LayoutAndVisual,
    /// Update only kind-relevant visual `globals`, preserving existing `lines`, `use_theme_bg`,
    /// `nerd_font`, `color_level`, `number_format`, and `extra`.
    VisualOnly,
    /// Reset `lines` (for `Layout`/`Compound`) and all `globals` (including `use_theme_bg`,
    /// `nerd_font`, `color_level`, `number_format`, and clearing `extra`) to schema defaults +
    /// kind-relevant preset styling.
    FullReset,
}

/// Options controlling non-destructive [`apply_preset`] behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PresetApplyOptions {
    /// Portions of the configuration to update.
    pub scope: PresetApplyScope,
    /// Replace `config.title` with the preset's paired title strip (`false` by default).
    pub include_title: bool,
}

/// Structured user-facing notice returned alongside an applied configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetNotice {
    /// Preset carried a paired `title` strip that was preserved because `include_title` was `false`.
    TitlePreserved {
        /// Identifier of the preset that was applied.
        preset_id: String,
        /// User-facing explanation suitable for CLI or TUI display.
        message: String,
    },
}

impl fmt::Display for PresetNotice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TitlePreserved { message, .. } => f.write_str(message),
        }
    }
}

/// Pure in-memory result of [`apply_preset`].
#[derive(Debug, Clone, PartialEq)]
pub struct PresetApplyResult {
    /// Resulting configuration after applying the preset.
    pub config: Config,
    /// User-facing notices (such as [`PresetNotice::TitlePreserved`]).
    pub notices: Vec<PresetNotice>,
}

/// Returns the 31 validated built-in presets in deterministic `Layout -> Color -> Compound` order:
/// - 7 `Layout`: `default`, `minimal`, `compact`, `detailed`, `powerline`, `nerd-font`, `pilled`
/// - 16 `Color`: [`builtin_color_presets()`]
/// - 8 `Compound`: `high-contrast`, `kanagawa-powerline`, `tokyo-night-detailed`,
///   `catppuccin-compact`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`,
///   `center-pilled`
#[must_use]
pub fn builtin_presets() -> Vec<Preset> {
    let mut presets = Vec::with_capacity(31);
    presets.extend([
        builtin_default(),
        builtin_minimal(),
        builtin_compact(),
        builtin_detailed(),
        builtin_powerline(),
        builtin_nerd_font(),
        builtin_pilled(),
    ]);
    presets.extend(builtin_color_presets());
    presets.extend([
        builtin_high_contrast(),
        builtin_kanagawa_powerline(),
        builtin_tokyo_night_detailed(),
        builtin_catppuccin_compact(),
        builtin_catppuccin_pilled(),
        builtin_tokyo_night_pilled(),
        builtin_kanagawa_pilled(),
        builtin_center_pilled(),
    ]);
    presets
}

/// Scans an optional `<config-dir>/presets` directory on demand and merges valid `*.json` user
/// presets with [`builtin_presets()`].
///
/// - Missing `presets_dir` (or `None`) cleanly returns the 31 built-ins with zero diagnostics.
/// - Non-`.json` files are ignored silently.
/// - User presets whose `id` matches a built-in override that built-in slot in-place with
///   [`PresetSource::User`]; additional user presets are appended sorted deterministically by `id`.
/// - Unreadable or malformed `.json` files produce non-fatal [`PresetDiagnostic`] entries without
///   aborting catalog loading.
#[must_use]
pub fn list_presets(presets_dir: Option<&Path>) -> PresetCatalog {
    let mut presets = builtin_presets();
    let mut diagnostics = Vec::new();

    let Some(dir) = presets_dir else {
        return PresetCatalog {
            presets,
            diagnostics,
        };
    };

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return PresetCatalog {
                presets,
                diagnostics,
            };
        }
        Err(err) => {
            diagnostics.push(PresetDiagnostic {
                path: dir.to_path_buf(),
                message: format!("failed to read presets directory: {err}"),
            });
            return PresetCatalog {
                presets,
                diagnostics,
            };
        }
    };

    let mut json_paths = Vec::new();
    for entry_res in entries {
        match entry_res {
            Ok(entry) => {
                let path = entry.path();
                let is_json = path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
                if is_json {
                    json_paths.push(path);
                }
            }
            Err(err) => diagnostics.push(PresetDiagnostic {
                path: dir.to_path_buf(),
                message: format!("failed to inspect presets directory entry: {err}"),
            }),
        }
    }

    json_paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    let mut extra_user_presets: Vec<Preset> = Vec::new();
    for path in json_paths {
        match load_user_preset(&path) {
            Ok(preset) => {
                if let Some(existing) = presets.iter_mut().find(|item| item.id == preset.id) {
                    *existing = preset;
                } else if let Some(existing) = extra_user_presets
                    .iter_mut()
                    .find(|item| item.id == preset.id)
                {
                    *existing = preset;
                } else {
                    extra_user_presets.push(preset);
                }
            }
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }

    extra_user_presets.sort_by(|a, b| a.id.cmp(&b.id));
    presets.extend(extra_user_presets);

    PresetCatalog {
        presets,
        diagnostics,
    }
}

/// Applies `preset` to `current` purely in memory without touching disk.
///
/// By default (`options.include_title == false`), `current.title` is preserved and a
/// [`PresetNotice::TitlePreserved`] notice is emitted whenever `preset.title.is_some()`.
#[must_use]
pub fn apply_preset(
    current: &Config,
    preset: &Preset,
    options: PresetApplyOptions,
) -> PresetApplyResult {
    let mut next = match options.scope {
        PresetApplyScope::LayoutAndVisual => {
            let mut updated = current.clone();
            updated.schema_version = CURRENT_SCHEMA_VERSION;
            match preset.kind {
                ThemeKind::Layout => {
                    updated.lines.clone_from(&preset.lines);
                    preset.visual_globals.apply_layout_to(&mut updated.globals);
                }
                ThemeKind::Color => {
                    preset.visual_globals.apply_color_to(&mut updated.globals);
                }
                ThemeKind::Compound => {
                    updated.lines.clone_from(&preset.lines);
                    preset.visual_globals.apply_to(&mut updated.globals);
                }
            }
            updated
        }
        PresetApplyScope::VisualOnly => {
            let mut updated = current.clone();
            updated.schema_version = CURRENT_SCHEMA_VERSION;
            match preset.kind {
                ThemeKind::Layout => preset.visual_globals.apply_layout_to(&mut updated.globals),
                ThemeKind::Color => preset.visual_globals.apply_color_to(&mut updated.globals),
                ThemeKind::Compound => preset.visual_globals.apply_to(&mut updated.globals),
            }
            updated
        }
        PresetApplyScope::FullReset => {
            let mut updated = Config {
                schema_version: CURRENT_SCHEMA_VERSION,
                lines: match preset.kind {
                    ThemeKind::Layout | ThemeKind::Compound => preset.lines.clone(),
                    ThemeKind::Color => current.lines.clone(),
                },
                title: current.title.clone(),
                globals: GlobalConfig::default(),
                extra: BTreeMap::new(),
            };
            match preset.kind {
                ThemeKind::Layout => preset.visual_globals.apply_layout_to(&mut updated.globals),
                ThemeKind::Color => preset.visual_globals.apply_color_to(&mut updated.globals),
                ThemeKind::Compound => preset.visual_globals.apply_to(&mut updated.globals),
            }
            updated
        }
    };

    let mut notices = Vec::new();
    if let Some(preset_title) = &preset.title {
        if options.include_title {
            next.title = preset_title.clone();
        } else {
            notices.push(PresetNotice::TitlePreserved {
                preset_id: preset.id.clone(),
                message: format!(
                    "Window title layout was kept unchanged; enable 'Include window title' to apply preset '{}'s paired title strip.",
                    preset.id
                ),
            });
        }
    }

    PresetApplyResult {
        config: next,
        notices,
    }
}

#[derive(Debug, Deserialize)]
struct UserPresetFile {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    kind: ThemeKind,
    #[serde(default)]
    lines: Option<Vec<LineConfig>>,
    #[serde(default)]
    title: Option<TitleConfig>,
    #[serde(default)]
    visual_globals: Option<VisualGlobals>,
    #[serde(default)]
    globals: Option<VisualGlobals>,
    #[serde(default)]
    palette: Option<ThemePalette>,
}

fn load_user_preset(path: &Path) -> Result<Preset, PresetDiagnostic> {
    let raw = fs::read_to_string(path).map_err(|err| PresetDiagnostic {
        path: path.to_path_buf(),
        message: format!("failed to read preset file: {err}"),
    })?;

    let parsed: UserPresetFile = serde_json::from_str(&raw).map_err(|err| PresetDiagnostic {
        path: path.to_path_buf(),
        message: format!("invalid preset JSON: {err}"),
    })?;

    let lines = match parsed.kind {
        ThemeKind::Color => parsed.lines.unwrap_or_default(),
        ThemeKind::Layout | ThemeKind::Compound => {
            parsed.lines.ok_or_else(|| PresetDiagnostic {
                path: path.to_path_buf(),
                message: "non-color preset file is missing required \"lines\" field".to_owned(),
            })?
        }
    };

    let stem_id = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::trim)
        .filter(|stem| !stem.is_empty())
        .map(str::to_owned);

    let id = parsed
        .id
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .or(stem_id)
        .ok_or_else(|| PresetDiagnostic {
            path: path.to_path_buf(),
            message: "preset file has no usable id or filename stem".to_owned(),
        })?;

    let name = parsed
        .name
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| id.clone());

    let description = parsed
        .description
        .unwrap_or_else(|| format!("User preset loaded from {}", path.display()));

    let mut visual_globals = parsed.visual_globals.or(parsed.globals).unwrap_or_default();
    if let Some(palette) = parsed.palette {
        visual_globals.palette = Some(palette);
    }

    Ok(Preset {
        id,
        name,
        description,
        tags: parsed.tags,
        kind: parsed.kind,
        source: PresetSource::User {
            path: path.to_path_buf(),
        },
        lines,
        title: parsed.title,
        visual_globals,
    })
}

fn widget_with_options(
    widget_type: &str,
    options: impl IntoIterator<Item = (&'static str, Value)>,
) -> WidgetInstance {
    let mut widget = WidgetInstance::new(widget_type);
    for (key, value) in options {
        widget.options.insert(key.to_owned(), value);
    }
    widget
}

fn builtin_default() -> Preset {
    let defaults = Config::default();
    Preset {
        id: "default".to_owned(),
        name: "Default".to_owned(),
        description:
            "Balanced single-line status bar with core agent, workspace, and model telemetry."
                .to_owned(),
        tags: vec![
            "1-line".to_owned(),
            "balanced".to_owned(),
            "ascii".to_owned(),
        ],
        kind: ThemeKind::Layout,
        source: PresetSource::BuiltIn,
        lines: defaults.lines,
        title: Some(defaults.title),
        visual_globals: VisualGlobals::from(&defaults.globals),
    }
}

fn builtin_minimal() -> Preset {
    Preset {
        id: "minimal".to_owned(),
        name: "Minimal".to_owned(),
        description:
            "Low-noise single-line layout with minimalist labels and essential status only."
                .to_owned(),
        tags: vec![
            "1-line".to_owned(),
            "minimal".to_owned(),
            "ascii".to_owned(),
        ],
        kind: ThemeKind::Layout,
        source: PresetSource::BuiltIn,
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::CWD),
                WidgetInstance::new(widget_ids::GIT_STATUS)
                    .with_hide_when(vec![HideCondition::NoVcs]),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                WidgetInstance::new(widget_ids::MODEL),
                WidgetInstance::new(widget_ids::CONTEXT_WINDOW),
            ],
            extra: BTreeMap::new(),
        }],
        title: Some(TitleConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::CWD),
            ],
            separator: Some(" - ".to_owned()),
            max_length: Some(64),
            extra: BTreeMap::new(),
        }),
        visual_globals: VisualGlobals {
            minimalist: true,
            ..VisualGlobals::default()
        },
    }
}

fn builtin_compact() -> Preset {
    let raw_widget =
        |widget_type: &str, priority: u8, hide_when: Vec<HideCondition>| WidgetInstance {
            raw: Some(true),
            priority: Some(priority),
            hide_when,
            ..WidgetInstance::new(widget_type)
        };

    Preset {
        id: "compact".to_owned(),
        name: "Compact".to_owned(),
        description:
            "Narrow-terminal 40-80 column single-line layout with tight padding and truncation priorities."
                .to_owned(),
        tags: vec![
            "1-line".to_owned(),
            "compact".to_owned(),
            "narrow".to_owned(),
            "ascii".to_owned(),
        ],
        kind: ThemeKind::Layout,
        source: PresetSource::BuiltIn,
        lines: vec![LineConfig {
            widgets: vec![
                raw_widget(widget_ids::AGENT_STATE, 1, Vec::new()),
                raw_widget(
                    widget_ids::TOOL_CONFIRMATION,
                    1,
                    vec![HideCondition::DefaultValue],
                ),
                raw_widget(widget_ids::CWD, 2, Vec::new()),
                raw_widget(widget_ids::GIT_STATUS, 3, vec![HideCondition::NoVcs]),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                raw_widget(widget_ids::CONTEXT_WINDOW, 2, Vec::new()),
            ],
            extra: BTreeMap::new(),
        }],
        title: Some(TitleConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::CWD),
            ],
            separator: Some(" ".to_owned()),
            max_length: Some(48),
            extra: BTreeMap::new(),
        }),
        visual_globals: VisualGlobals {
            default_padding: PaddingSpec::uniform(0),
            default_separator: Some("|".to_owned()),
            minimalist: true,
            ..VisualGlobals::default()
        },
    }
}

fn builtin_detailed() -> Preset {
    Preset {
        id: "detailed".to_owned(),
        name: "Detailed".to_owned(),
        description:
            "Two-line power-user layout with full Antigravity agent, workspace, context, quota, and session telemetry."
                .to_owned(),
        tags: vec!["2-line".to_owned(), "detailed".to_owned(), "ascii".to_owned()],
        kind: ThemeKind::Layout,
        source: PresetSource::BuiltIn,
        lines: vec![
            LineConfig {
                widgets: vec![
                    WidgetInstance::new(widget_ids::AGENT_STATE),
                    WidgetInstance::new(widget_ids::TOOL_CONFIRMATION)
                        .with_hide_when(vec![HideCondition::DefaultValue]),
                    WidgetInstance::new(widget_ids::CWD),
                    WidgetInstance::new(widget_ids::GIT_STATUS)
                        .with_hide_when(vec![HideCondition::NoVcs]),
                    WidgetInstance::new(widget_ids::GIT_WORKTREE)
                        .with_hide_when(vec![HideCondition::NoVcs, HideCondition::Empty]),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    WidgetInstance::new(widget_ids::ACTIVITY)
                        .with_hide_when(vec![HideCondition::Idle]),
                    WidgetInstance::new(widget_ids::SESSION_CLOCK),
                ],
                extra: BTreeMap::new(),
            },
            LineConfig {
                widgets: vec![
                    WidgetInstance::new(widget_ids::MODEL),
                    WidgetInstance::new(widget_ids::CONTEXT_BAR),
                    WidgetInstance::new(widget_ids::TOKENS),
                    WidgetInstance::new(widget_ids::QUOTA)
                        .with_hide_when(vec![HideCondition::NoData]),
                    WidgetInstance::new(widget_ids::COST).with_hide_when(vec![HideCondition::Zero]),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    WidgetInstance::new(widget_ids::MODES)
                        .with_hide_when(vec![HideCondition::Empty]),
                    WidgetInstance::new(widget_ids::MEMORY)
                        .with_hide_when(vec![HideCondition::NoData]),
                ],
                extra: BTreeMap::new(),
            },
        ],
        title: Some(TitleConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::CWD),
                WidgetInstance::new(widget_ids::GIT_STATUS)
                    .with_hide_when(vec![HideCondition::NoVcs]),
                WidgetInstance::new(widget_ids::MODEL),
            ],
            separator: Some(" | ".to_owned()),
            max_length: Some(100),
            extra: BTreeMap::new(),
        }),
        visual_globals: VisualGlobals::default(),
    }
}

fn builtin_high_contrast() -> Preset {
    let hc_widget =
        |widget_type: &str, fg: BasicColor, hide_when: Vec<HideCondition>| WidgetInstance {
            fg: Some(ColorSpec::Basic(fg)),
            bold: Some(true),
            dim: Some(false),
            dim_parens: Some(false),
            hide_when,
            ..WidgetInstance::new(widget_type)
        };

    Preset {
        id: "high-contrast".to_owned(),
        name: "High Contrast".to_owned(),
        description:
            "High-visibility Basic 16-color single-line layout with bold hierarchy and no dim styling."
                .to_owned(),
        tags: vec![
            "1-line".to_owned(),
            "high-contrast".to_owned(),
            "accessible".to_owned(),
            "ascii".to_owned(),
        ],
        kind: ThemeKind::Compound,
        source: PresetSource::BuiltIn,
        lines: vec![LineConfig {
            widgets: vec![
                hc_widget(widget_ids::AGENT_STATE, BasicColor::BrightWhite, Vec::new()),
                hc_widget(
                    widget_ids::TOOL_CONFIRMATION,
                    BasicColor::BrightYellow,
                    vec![HideCondition::DefaultValue],
                ),
                hc_widget(widget_ids::CWD, BasicColor::BrightCyan, Vec::new()),
                hc_widget(
                    widget_ids::GIT_STATUS,
                    BasicColor::BrightGreen,
                    vec![HideCondition::NoVcs],
                ),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                hc_widget(widget_ids::MODEL, BasicColor::BrightMagenta, Vec::new()),
                hc_widget(
                    widget_ids::CONTEXT_WINDOW,
                    BasicColor::BrightWhite,
                    Vec::new(),
                ),
                hc_widget(
                    widget_ids::COST,
                    BasicColor::BrightYellow,
                    vec![HideCondition::Zero],
                ),
            ],
            extra: BTreeMap::new(),
        }],
        title: Some(TitleConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::CWD),
                WidgetInstance::new(widget_ids::MODEL),
            ],
            separator: Some(" :: ".to_owned()),
            max_length: Some(80),
            extra: BTreeMap::new(),
        }),
        visual_globals: VisualGlobals {
            global_bold: true,
            fg: Some(ColorSpec::Basic(BasicColor::BrightWhite)),
            bg: Some(ColorSpec::Basic(BasicColor::Black)),
            ..VisualGlobals::default()
        },
    }
}

fn builtin_powerline() -> Preset {
    Preset {
        id: "powerline".to_owned(),
        name: "Powerline".to_owned(),
        description:
            "Single-line chained Powerline layout using alternating surface transitions and directional arrows."
                .to_owned(),
        tags: vec![
            "1-line".to_owned(),
            "powerline".to_owned(),
            "nerd-font".to_owned(),
        ],
        kind: ThemeKind::Layout,
        source: PresetSource::BuiltIn,
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::TOOL_CONFIRMATION)
                    .with_hide_when(vec![HideCondition::DefaultValue]),
                WidgetInstance::new(widget_ids::CWD),
                WidgetInstance::new(widget_ids::GIT_STATUS)
                    .with_hide_when(vec![HideCondition::NoVcs]),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                WidgetInstance::new(widget_ids::MODEL),
                WidgetInstance::new(widget_ids::CONTEXT_BAR),
                WidgetInstance::new(widget_ids::SESSION_CLOCK),
            ],
            extra: BTreeMap::new(),
        }],
        title: Some(TitleConfig::default()),
        visual_globals: VisualGlobals {
            default_padding: PaddingSpec::uniform(1),
            default_separator: None,
            end_cap: Some("\u{e0b0}".to_owned()),
            cap_join: CapJoinMode::Chained,
            ..VisualGlobals::default()
        },
    }
}

fn builtin_nerd_font() -> Preset {
    let mut git_widget = widget_with_options(widget_ids::GIT_STATUS, [("icon", json!("\u{e0a0}"))]);
    git_widget.hide_when = vec![HideCondition::NoVcs];

    let mut confirm_widget =
        widget_with_options(widget_ids::TOOL_CONFIRMATION, [("icon", json!("\u{f071}"))]);
    confirm_widget.hide_when = vec![HideCondition::DefaultValue];

    Preset {
        id: "nerd-font".to_owned(),
        name: "Nerd Font".to_owned(),
        description: "Single-line layout enriched with Nerd Font glyphs and Powerline separators."
            .to_owned(),
        tags: vec!["1-line".to_owned(), "nerd-font".to_owned()],
        kind: ThemeKind::Layout,
        source: PresetSource::BuiltIn,
        lines: vec![LineConfig {
            widgets: vec![
                widget_with_options(widget_ids::AGENT_STATE, [("icon", json!("\u{f135}"))]),
                confirm_widget,
                widget_with_options(widget_ids::CWD, [("icon", json!("\u{f07b}"))]),
                git_widget,
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                widget_with_options(widget_ids::MODEL, [("icon", json!("\u{f2db}"))]),
                WidgetInstance::new(widget_ids::CONTEXT_BAR),
                widget_with_options(widget_ids::SESSION_CLOCK, [("icon", json!("\u{f017}"))]),
            ],
            extra: BTreeMap::new(),
        }],
        title: Some(TitleConfig::default()),
        visual_globals: VisualGlobals {
            default_separator: Some(" \u{e0b1} ".to_owned()),
            ..VisualGlobals::default()
        },
    }
}

fn builtin_kanagawa_powerline() -> Preset {
    let mut preset = builtin_powerline();
    preset.id = "kanagawa-powerline".to_owned();
    preset.name = "Kanagawa Powerline".to_owned();
    preset.description =
        "Single-line chained Powerline layout paired with the dark Kanagawa Wave palette."
            .to_owned();
    preset.tags = vec![
        "1-line".to_owned(),
        "compound".to_owned(),
        "dark".to_owned(),
        "kanagawa".to_owned(),
        "powerline".to_owned(),
        "nerd-font".to_owned(),
    ];
    preset.kind = ThemeKind::Compound;
    preset.visual_globals.palette = Some(palette_kanagawa_wave());
    preset
}

fn builtin_tokyo_night_detailed() -> Preset {
    let mut preset = builtin_detailed();
    preset.id = "tokyo-night-detailed".to_owned();
    preset.name = "Tokyo Night Detailed".to_owned();
    preset.description =
        "Two-line detailed layout paired with the dark Tokyo Night palette.".to_owned();
    preset.tags = vec![
        "2-line".to_owned(),
        "compound".to_owned(),
        "dark".to_owned(),
        "tokyo-night".to_owned(),
        "detailed".to_owned(),
    ];
    preset.kind = ThemeKind::Compound;
    preset.visual_globals.palette = Some(palette_tokyo_night());
    preset
}

fn builtin_pilled() -> Preset {
    Preset {
        id: "pilled".to_owned(),
        name: "Pilled".to_owned(),
        description:
            "Single-line rounded capsule layout with elevated surface-backed pills and auto-blended caps."
                .to_owned(),
        tags: vec![
            "1-line".to_owned(),
            "pilled".to_owned(),
            "nerd-font".to_owned(),
        ],
        kind: ThemeKind::Layout,
        source: PresetSource::BuiltIn,
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::TOOL_CONFIRMATION)
                    .with_hide_when(vec![HideCondition::DefaultValue]),
                WidgetInstance::new(widget_ids::CWD),
                WidgetInstance::new(widget_ids::GIT_STATUS)
                    .with_hide_when(vec![HideCondition::NoVcs]),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                WidgetInstance::new(widget_ids::MODEL),
                WidgetInstance::new(widget_ids::CONTEXT_BAR),
                WidgetInstance::new(widget_ids::SESSION_CLOCK),
            ],
            extra: BTreeMap::new(),
        }],
        title: Some(TitleConfig::default()),
        visual_globals: VisualGlobals {
            default_padding: PaddingSpec::uniform(0),
            default_separator: Some(" ".to_owned()),
            start_cap: Some("\u{e0b6}".to_owned()),
            end_cap: Some("\u{e0b4}".to_owned()),
            ..VisualGlobals::default()
        },
    }
}

fn builtin_catppuccin_compact() -> Preset {
    let mut preset = builtin_compact();
    preset.id = "catppuccin-compact".to_owned();
    preset.name = "Catppuccin Compact".to_owned();
    preset.description =
        "Narrow-terminal compact layout paired with the dark Catppuccin Mocha palette.".to_owned();
    preset.tags = vec![
        "1-line".to_owned(),
        "compound".to_owned(),
        "dark".to_owned(),
        "catppuccin".to_owned(),
        "compact".to_owned(),
        "narrow".to_owned(),
    ];
    preset.kind = ThemeKind::Compound;
    preset.visual_globals.palette = Some(palette_catppuccin_mocha());
    preset
}

fn builtin_catppuccin_pilled() -> Preset {
    let mut preset = builtin_pilled();
    preset.id = "catppuccin-pilled".to_owned();
    preset.name = "Catppuccin Pilled".to_owned();
    preset.description =
        "Single-line rounded capsule layout with Catppuccin Mocha accents on Surface0 pills."
            .to_owned();
    preset.tags = vec![
        "1-line".to_owned(),
        "compound".to_owned(),
        "dark".to_owned(),
        "catppuccin".to_owned(),
        "pilled".to_owned(),
        "nerd-font".to_owned(),
    ];
    preset.kind = ThemeKind::Compound;
    preset.visual_globals.palette = Some(palette_catppuccin_mocha());
    preset
}

fn builtin_tokyo_night_pilled() -> Preset {
    let mut preset = builtin_pilled();
    preset.id = "tokyo-night-pilled".to_owned();
    preset.name = "Tokyo Night Pilled".to_owned();
    preset.description =
        "Single-line rounded capsule layout with Tokyo Night accents on elevated dark pills."
            .to_owned();
    preset.tags = vec![
        "1-line".to_owned(),
        "compound".to_owned(),
        "dark".to_owned(),
        "tokyo-night".to_owned(),
        "pilled".to_owned(),
        "nerd-font".to_owned(),
    ];
    preset.kind = ThemeKind::Compound;
    preset.visual_globals.palette = Some(palette_tokyo_night());
    preset
}

fn builtin_kanagawa_pilled() -> Preset {
    let mut preset = builtin_pilled();
    preset.id = "kanagawa-pilled".to_owned();
    preset.name = "Kanagawa Pilled".to_owned();
    preset.description =
        "Single-line rounded capsule layout with Kanagawa Wave accents on elevated surface pills."
            .to_owned();
    preset.tags = vec![
        "1-line".to_owned(),
        "compound".to_owned(),
        "dark".to_owned(),
        "kanagawa".to_owned(),
        "pilled".to_owned(),
        "nerd-font".to_owned(),
    ];
    preset.kind = ThemeKind::Compound;
    preset.visual_globals.palette = Some(palette_kanagawa_wave());
    preset
}

fn builtin_center_pilled() -> Preset {
    let mut preset = builtin_pilled();
    preset.id = "center-pilled".to_owned();
    preset.name = "Center Pilled".to_owned();
    preset.description =
        "Mirrored center-mode showcase with directional caps facing inward across a flex spacer."
            .to_owned();
    preset.tags = vec![
        "1-line".to_owned(),
        "compound".to_owned(),
        "dark".to_owned(),
        "catppuccin".to_owned(),
        "pilled".to_owned(),
        "center-mode".to_owned(),
        "nerd-font".to_owned(),
    ];
    preset.kind = ThemeKind::Compound;
    preset.visual_globals.center_mode = CenterMode::Mirror;
    preset.visual_globals.start_cap = Some("\u{e0b6}".to_owned());
    preset.visual_globals.end_cap = Some("\u{e0b0}".to_owned());
    preset.visual_globals.palette = Some(palette_catppuccin_mocha());
    preset
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::json;

    use super::*;
    use crate::config::{ColorLevel, NerdFontMode, NumberFormatConfig, NumberFormatMode};

    static TEMP_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    fn make_temp_dir(label: &str) -> PathBuf {
        let seq = TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy_statusline_presets_test_{label}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    const EXPECTED_BUILTIN_IDS: [&str; 31] = [
        "default",
        "minimal",
        "compact",
        "detailed",
        "powerline",
        "nerd-font",
        "pilled",
        "kanagawa-wave",
        "kanagawa-dragon",
        "kanagawa-lotus",
        "catppuccin-mocha",
        "catppuccin-macchiato",
        "catppuccin-latte",
        "tokyo-night",
        "tokyo-night-storm",
        "gruvbox-dark",
        "gruvbox-light",
        "rose-pine",
        "rose-pine-moon",
        "nord",
        "dracula",
        "everforest-dark",
        "one-dark",
        "high-contrast",
        "kanagawa-powerline",
        "tokyo-night-detailed",
        "catppuccin-compact",
        "catppuccin-pilled",
        "tokyo-night-pilled",
        "kanagawa-pilled",
        "center-pilled",
    ];

    #[test]
    fn builtin_31_presets_are_valid_canonical_and_ordered() {
        let presets = builtin_presets();
        assert_eq!(presets.len(), 31);
        let ids: Vec<&str> = presets.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, EXPECTED_BUILTIN_IDS);

        for preset in &presets {
            assert_eq!(preset.source, PresetSource::BuiltIn);
            if preset.kind == ThemeKind::Color {
                assert!(
                    preset.lines.is_empty(),
                    "color preset '{}' must have empty lines",
                    preset.id
                );
                assert!(
                    preset.title.is_none(),
                    "color preset '{}' must have no title",
                    preset.id
                );
                assert!(
                    preset.visual_globals.palette.is_some(),
                    "color preset '{}' must carry a palette",
                    preset.id
                );
            } else {
                assert!(
                    !preset.lines.is_empty(),
                    "non-color preset '{}' must define lines",
                    preset.id
                );
            }
            for widget in preset
                .lines
                .iter()
                .flat_map(|line| line.widgets.iter())
                .chain(preset.title.iter().flat_map(|t| t.widgets.iter()))
            {
                assert!(
                    widget_ids::is_canonical(&widget.widget_type),
                    "preset '{}' uses non-canonical widget '{}'",
                    preset.id,
                    widget.widget_type
                );
            }
        }

        // First four layouts must remain ASCII-safe in separators and untagged with "nerd-font".
        for preset in &presets[..4] {
            if let Some(sep) = &preset.visual_globals.default_separator {
                assert!(sep.is_ascii(), "preset '{}' separator not ASCII", preset.id);
            }
            assert!(!preset.tags.iter().any(|t| t == "nerd-font"));
        }

        // Default preset matches Config::default().
        let default_cfg = Config::default();
        assert_eq!(presets[0].lines, default_cfg.lines);
        assert_eq!(presets[0].title.as_ref(), Some(&default_cfg.title));
        assert_eq!(
            presets[0].visual_globals,
            VisualGlobals::from(&default_cfg.globals)
        );

        // Detailed preset is 2-line.
        assert_eq!(presets[3].lines.len(), 2);

        // Powerline layout uses chained \u{e0b0} transitions with zero hardcoded bg or options.icon.
        let powerline = &presets[4];
        assert_eq!(powerline.id, "powerline");
        assert_eq!(powerline.kind, ThemeKind::Layout);
        assert!(powerline.tags.iter().any(|t| t == "powerline"));
        assert!(powerline.tags.iter().any(|t| t == "nerd-font"));
        assert_eq!(powerline.visual_globals.cap_join, CapJoinMode::Chained);
        assert_eq!(powerline.visual_globals.start_cap, None);
        assert_eq!(
            powerline.visual_globals.end_cap.as_deref(),
            Some("\u{e0b0}")
        );
        assert_eq!(
            powerline.visual_globals.default_padding,
            PaddingSpec::uniform(1)
        );
        assert_eq!(powerline.visual_globals.default_separator, None);
        assert_eq!(powerline.visual_globals.capsule_fill, CapsuleFillMode::Auto);
        assert!(
            powerline
                .lines
                .iter()
                .flat_map(|l| l.widgets.iter())
                .all(|w| !w.options.contains_key("icon") && w.bg.is_none())
        );

        // Nerd-font layout preserves legacy ID, tag, separator, and explicit glyph options.
        let nerd_font = &presets[5];
        assert_eq!(nerd_font.id, "nerd-font");
        assert_eq!(nerd_font.kind, ThemeKind::Layout);
        assert!(nerd_font.tags.iter().any(|t| t == "nerd-font"));
        assert_eq!(
            nerd_font.visual_globals.default_separator.as_deref(),
            Some(" \u{e0b1} ")
        );
        assert!(
            nerd_font
                .lines
                .iter()
                .flat_map(|l| l.widgets.iter())
                .any(|w| w.options.contains_key("icon"))
        );

        // Pilled layout uses rounded caps, single-space separator, zero padding, surface-backed
        // capsule_fill: auto (zero hardcoded per-widget bg), and zero hardcoded options.icon.
        let pilled = &presets[6];
        assert_eq!(pilled.id, "pilled");
        assert_eq!(pilled.kind, ThemeKind::Layout);
        assert!(pilled.tags.iter().any(|t| t == "pilled"));
        assert!(pilled.tags.iter().any(|t| t == "nerd-font"));
        assert_eq!(pilled.visual_globals.start_cap.as_deref(), Some("\u{e0b6}"));
        assert_eq!(pilled.visual_globals.end_cap.as_deref(), Some("\u{e0b4}"));
        assert_eq!(
            pilled.visual_globals.default_separator.as_deref(),
            Some(" ")
        );
        assert_eq!(
            pilled.visual_globals.default_padding,
            PaddingSpec::uniform(0)
        );
        assert_eq!(pilled.visual_globals.center_mode, CenterMode::Off);
        assert_eq!(pilled.visual_globals.capsule_fill, CapsuleFillMode::Auto);
        assert_eq!(pilled.visual_globals.cap_join, CapJoinMode::Standalone);
        for widget in pilled.lines.iter().flat_map(|l| l.widgets.iter()) {
            assert!(!widget.options.contains_key("icon"));
            assert_eq!(widget.bg, None);
        }

        // High-contrast compound avoids dim styling and stays ASCII-safe.
        let high_contrast = &presets[23];
        assert_eq!(high_contrast.id, "high-contrast");
        assert_eq!(high_contrast.kind, ThemeKind::Compound);
        assert!(high_contrast.visual_globals.global_bold);
        assert!(!high_contrast.tags.iter().any(|t| t == "nerd-font"));
        assert!(
            high_contrast
                .lines
                .iter()
                .flat_map(|l| l.widgets.iter())
                .all(|w| w.dim != Some(true))
        );

        // Curated Compound showcases stay aligned with their constituent layouts and palettes.
        let kanagawa_pl = &presets[24];
        assert_eq!(kanagawa_pl.id, "kanagawa-powerline");
        assert_eq!(kanagawa_pl.kind, ThemeKind::Compound);
        assert_eq!(kanagawa_pl.lines, powerline.lines);
        assert_eq!(kanagawa_pl.visual_globals.cap_join, CapJoinMode::Chained);
        assert_eq!(
            kanagawa_pl.visual_globals.end_cap.as_deref(),
            Some("\u{e0b0}")
        );
        assert_eq!(
            kanagawa_pl.visual_globals.default_padding,
            PaddingSpec::uniform(1)
        );
        assert_eq!(kanagawa_pl.visual_globals.default_separator, None);
        assert!(
            kanagawa_pl
                .lines
                .iter()
                .flat_map(|l| l.widgets.iter())
                .all(|w| w.bg.is_none())
        );
        assert_eq!(
            kanagawa_pl.visual_globals.palette,
            Some(palette_kanagawa_wave())
        );

        let tokyo_det = &presets[25];
        assert_eq!(tokyo_det.id, "tokyo-night-detailed");
        assert_eq!(tokyo_det.kind, ThemeKind::Compound);
        assert_eq!(tokyo_det.lines, presets[3].lines);
        assert_eq!(
            tokyo_det.visual_globals.palette,
            Some(palette_tokyo_night())
        );

        let cat_compact = &presets[26];
        assert_eq!(cat_compact.id, "catppuccin-compact");
        assert_eq!(cat_compact.kind, ThemeKind::Compound);
        assert_eq!(cat_compact.lines, presets[2].lines);
        assert_eq!(
            cat_compact.visual_globals.palette,
            Some(palette_catppuccin_mocha())
        );

        // Four curated Compound pilled showcases (all surface-backed with widget.bg == None).
        let pilled_cases = [
            (
                27,
                "catppuccin-pilled",
                palette_catppuccin_mocha(),
                CenterMode::Off,
                "\u{e0b6}",
                "\u{e0b4}",
            ),
            (
                28,
                "tokyo-night-pilled",
                palette_tokyo_night(),
                CenterMode::Off,
                "\u{e0b6}",
                "\u{e0b4}",
            ),
            (
                29,
                "kanagawa-pilled",
                palette_kanagawa_wave(),
                CenterMode::Off,
                "\u{e0b6}",
                "\u{e0b4}",
            ),
            (
                30,
                "center-pilled",
                palette_catppuccin_mocha(),
                CenterMode::Mirror,
                "\u{e0b6}",
                "\u{e0b0}",
            ),
        ];
        for (idx, expected_id, expected_palette, center_mode, start_cap, end_cap) in pilled_cases {
            let preset = &presets[idx];
            assert_eq!(preset.id, expected_id);
            assert_eq!(preset.kind, ThemeKind::Compound);
            assert_eq!(preset.visual_globals.center_mode, center_mode);
            assert_eq!(preset.visual_globals.start_cap.as_deref(), Some(start_cap));
            assert_eq!(preset.visual_globals.end_cap.as_deref(), Some(end_cap));
            assert_eq!(
                preset.visual_globals.default_separator.as_deref(),
                Some(" ")
            );
            assert_eq!(
                preset.visual_globals.default_padding,
                PaddingSpec::uniform(0)
            );
            assert_eq!(preset.visual_globals.capsule_fill, CapsuleFillMode::Auto);
            assert_eq!(preset.visual_globals.cap_join, CapJoinMode::Standalone);
            assert_eq!(preset.visual_globals.palette, Some(expected_palette));
            assert!(preset.tags.iter().any(|t| t == "pilled"));
            assert!(preset.tags.iter().any(|t| t == "nerd-font"));
            if center_mode == CenterMode::Mirror {
                assert!(preset.tags.iter().any(|t| t == "center-mode"));
            }
            for widget in preset.lines.iter().flat_map(|l| l.widgets.iter()) {
                assert!(!widget.options.contains_key("icon"));
                assert_eq!(widget.bg, None);
            }
        }
    }

    #[test]
    fn list_presets_handles_missing_dir_overrides_non_json_and_malformed_files() {
        let missing = std::env::temp_dir().join("agy_statusline_nonexistent_presets_dir_xyz");
        let missing_catalog = list_presets(Some(&missing));
        assert_eq!(missing_catalog.presets.len(), 31);
        assert!(missing_catalog.diagnostics.is_empty());

        let dir = make_temp_dir("catalog");
        fs::write(dir.join("notes.txt"), "ignore me").unwrap();
        fs::write(dir.join("broken.json"), "{ invalid json").unwrap();
        fs::write(
            dir.join("my-theme.json"),
            r#"{
                "name": "My Theme",
                "tags": ["custom"],
                "lines": [{ "widgets": [{ "type": "model" }] }],
                "globals": { "minimalist": true }
            }"#,
        )
        .unwrap();
        fs::write(
            dir.join("minimal.json"),
            r#"{
                "id": "minimal",
                "name": "User Minimal",
                "kind": "layout",
                "lines": [{ "widgets": [{ "type": "cwd" }] }]
            }"#,
        )
        .unwrap();
        fs::write(
            dir.join("kanagawa-wave.json"),
            r##"{
                "id": "kanagawa-wave",
                "name": "User Kanagawa Wave",
                "kind": "color",
                "palette": { "fg": "#ffffff", "bg": "#000000" }
            }"##,
        )
        .unwrap();

        let catalog = list_presets(Some(&dir));
        assert_eq!(catalog.diagnostics.len(), 1);
        assert_eq!(catalog.diagnostics[0].path, dir.join("broken.json"));

        let ids: Vec<&str> = catalog.presets.iter().map(|p| p.id.as_str()).collect();
        let mut expected_ids = EXPECTED_BUILTIN_IDS.to_vec();
        expected_ids.push("my-theme");
        assert_eq!(ids, expected_ids);

        assert_eq!(
            catalog.get("minimal").unwrap().source,
            PresetSource::User {
                path: dir.join("minimal.json")
            }
        );
        assert_eq!(catalog.get("minimal").unwrap().name, "User Minimal");
        assert_eq!(
            catalog.get("kanagawa-wave").unwrap().source,
            PresetSource::User {
                path: dir.join("kanagawa-wave.json")
            }
        );
        assert_eq!(
            catalog.get("kanagawa-wave").unwrap().name,
            "User Kanagawa Wave"
        );
        assert_eq!(catalog.get("kanagawa-wave").unwrap().kind, ThemeKind::Color);
        assert_eq!(
            catalog.get("my-theme").unwrap().source,
            PresetSource::User {
                path: dir.join("my-theme.json")
            }
        );
        assert!(catalog.get("my-theme").unwrap().visual_globals.minimalist);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_preset_preserves_title_and_non_visual_prefs_unless_requested() {
        let mut current = Config {
            title: TitleConfig {
                widgets: vec![WidgetInstance::new(widget_ids::CWD)],
                separator: Some(" :: ".to_owned()),
                max_length: Some(42),
                extra: BTreeMap::new(),
            },
            ..Config::default()
        };
        current.globals.color_level = ColorLevel::Ansi256;
        current.globals.number_format = NumberFormatConfig {
            mode: NumberFormatMode::Precise,
            decimals: Some(3),
        };
        current
            .globals
            .extra
            .insert("v2_theme".to_owned(), json!("solarized"));
        current
            .extra
            .insert("powerline".to_owned(), json!({ "enabled": true }));

        let detailed = builtin_presets()
            .into_iter()
            .find(|p| p.id == "detailed")
            .unwrap();

        // Default options preserve title and emit TitlePreserved notice.
        let applied = apply_preset(&current, &detailed, PresetApplyOptions::default());
        assert_eq!(applied.config.lines, detailed.lines);
        assert_eq!(applied.config.title, current.title);
        assert_eq!(applied.config.globals.color_level, ColorLevel::Ansi256);
        assert_eq!(
            applied.config.globals.number_format,
            current.globals.number_format
        );
        assert_eq!(applied.config.globals.extra, current.globals.extra);
        assert_eq!(applied.config.extra, current.extra);
        assert_eq!(applied.notices.len(), 1);
        assert!(matches!(
            &applied.notices[0],
            PresetNotice::TitlePreserved { preset_id, .. } if preset_id == "detailed"
        ));

        // include_title: true replaces title and emits no notice.
        let with_title = apply_preset(
            &current,
            &detailed,
            PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: true,
            },
        );
        assert_eq!(with_title.config.title, detailed.title.clone().unwrap());
        assert!(with_title.notices.is_empty());

        // VisualOnly keeps current.lines intact.
        let hc = builtin_presets()
            .into_iter()
            .find(|p| p.id == "high-contrast")
            .unwrap();
        let visual_only = apply_preset(
            &current,
            &hc,
            PresetApplyOptions {
                scope: PresetApplyScope::VisualOnly,
                include_title: false,
            },
        );
        assert_eq!(visual_only.config.lines, current.lines);
        assert!(visual_only.config.globals.global_bold);
        assert_eq!(visual_only.config.title, current.title);
        assert_eq!(visual_only.notices.len(), 1);

        // FullReset clears color_level, number_format, and extra, while still preserving title by default.
        let full_reset = apply_preset(
            &current,
            &hc,
            PresetApplyOptions {
                scope: PresetApplyScope::FullReset,
                include_title: false,
            },
        );
        assert_eq!(full_reset.config.lines, hc.lines);
        assert_eq!(full_reset.config.globals.color_level, ColorLevel::Auto);
        assert_eq!(
            full_reset.config.globals.number_format,
            NumberFormatConfig::default()
        );
        assert!(full_reset.config.globals.extra.is_empty());
        assert!(full_reset.config.extra.is_empty());
        assert_eq!(full_reset.config.title, current.title);
        assert_eq!(full_reset.notices.len(), 1);
    }

    #[test]
    fn builtin_kinds_and_by_kind_filter_correctly() {
        assert_eq!(ThemeKind::default(), ThemeKind::Compound);
        let catalog = list_presets(None);
        let layout_ids: Vec<&str> = catalog
            .by_kind(ThemeKind::Layout)
            .into_iter()
            .map(|p| p.id.as_str())
            .collect();
        let compound_ids: Vec<&str> = catalog
            .by_kind(ThemeKind::Compound)
            .into_iter()
            .map(|p| p.id.as_str())
            .collect();
        let color_ids: Vec<&str> = catalog
            .by_kind(ThemeKind::Color)
            .into_iter()
            .map(|p| p.id.as_str())
            .collect();

        assert_eq!(
            layout_ids,
            vec![
                "default",
                "minimal",
                "compact",
                "detailed",
                "powerline",
                "nerd-font",
                "pilled",
            ]
        );
        assert_eq!(color_ids, &EXPECTED_BUILTIN_IDS[7..23]);
        assert_eq!(
            compound_ids,
            vec![
                "high-contrast",
                "kanagawa-powerline",
                "tokyo-night-detailed",
                "catppuccin-compact",
                "catppuccin-pilled",
                "tokyo-night-pilled",
                "kanagawa-pilled",
                "center-pilled",
            ]
        );
    }

    #[test]
    fn orthogonal_powerline_nerd_font_and_compound_showcases_apply_cleanly() {
        let catalog = list_presets(None);
        let kanagawa = catalog.get("kanagawa-wave").unwrap();
        let powerline = catalog.get("powerline").unwrap();
        let nerd_font = catalog.get("nerd-font").unwrap();

        let mut base = Config::default();
        base.globals.use_theme_bg = true;
        base.globals.nerd_font = NerdFontMode::On;
        base.globals.color_level = ColorLevel::Truecolor;
        base.globals.number_format = NumberFormatConfig {
            mode: NumberFormatMode::Precise,
            decimals: Some(2),
        };
        base.extra
            .insert("_local".to_owned(), json!({ "keep": true }));

        let after_color = apply_preset(&base, kanagawa, PresetApplyOptions::default());
        assert_eq!(
            after_color.config.globals.palette,
            Some(palette_kanagawa_wave())
        );

        let after_powerline = apply_preset(
            &after_color.config,
            powerline,
            PresetApplyOptions::default(),
        );
        assert_eq!(after_powerline.config.lines, powerline.lines);
        assert_eq!(after_powerline.config.globals.default_separator, None);
        assert_eq!(
            after_powerline.config.globals.default_padding,
            PaddingSpec::uniform(1)
        );
        assert_eq!(
            after_powerline.config.globals.end_cap.as_deref(),
            Some("\u{e0b0}")
        );
        assert_eq!(
            after_powerline.config.globals.cap_join,
            CapJoinMode::Chained
        );
        assert_eq!(
            after_powerline.config.globals.palette,
            Some(palette_kanagawa_wave())
        );
        assert!(
            after_powerline
                .config
                .lines
                .iter()
                .flat_map(|l| l.widgets.iter())
                .all(|w| !w.options.contains_key("icon") && w.bg.is_none())
        );

        let after_nerd_font = apply_preset(
            &after_color.config,
            nerd_font,
            PresetApplyOptions::default(),
        );
        assert_eq!(after_nerd_font.config.lines, nerd_font.lines);
        assert_eq!(
            after_nerd_font.config.globals.palette,
            Some(palette_kanagawa_wave())
        );
        assert!(
            after_nerd_font
                .config
                .lines
                .iter()
                .flat_map(|l| l.widgets.iter())
                .any(|w| w.options.contains_key("icon"))
        );

        for (compound_id, expected_palette) in [
            ("kanagawa-powerline", palette_kanagawa_wave()),
            ("tokyo-night-detailed", palette_tokyo_night()),
            ("catppuccin-compact", palette_catppuccin_mocha()),
        ] {
            let compound = catalog.get(compound_id).unwrap();
            let applied = apply_preset(&base, compound, PresetApplyOptions::default());
            assert_eq!(applied.config.lines, compound.lines);
            assert_eq!(
                applied.config.globals.default_separator,
                compound.visual_globals.default_separator
            );
            assert_eq!(
                applied.config.globals.default_padding,
                compound.visual_globals.default_padding
            );
            assert_eq!(applied.config.globals.palette, Some(expected_palette));
            assert!(applied.config.globals.use_theme_bg);
            assert_eq!(applied.config.globals.nerd_font, NerdFontMode::On);
            assert_eq!(applied.config.globals.color_level, ColorLevel::Truecolor);
            assert_eq!(
                applied.config.globals.number_format,
                base.globals.number_format
            );
            assert_eq!(applied.config.extra, base.extra);
        }
    }

    #[test]
    fn kind_aware_apply_preset_composes_layout_and_color_orthogonally() {
        let palette = ThemePalette {
            fg: Some(ColorSpec::Rgb {
                r: 0xc0,
                g: 0xca,
                b: 0xf5,
            }),
            bg: Some(ColorSpec::Rgb {
                r: 0x1a,
                g: 0x1b,
                b: 0x26,
            }),
            info: Some(ColorSpec::Basic(BasicColor::BrightCyan)),
            ..ThemePalette::default()
        };

        let color_preset = Preset {
            id: "tokyo-night".to_owned(),
            name: "Tokyo Night".to_owned(),
            description: "Color theme".to_owned(),
            tags: vec!["color".to_owned()],
            kind: ThemeKind::Color,
            source: PresetSource::BuiltIn,
            lines: Vec::new(),
            title: None,
            visual_globals: VisualGlobals {
                fg: Some(ColorSpec::Basic(BasicColor::BrightWhite)),
                bg: Some(ColorSpec::Basic(BasicColor::Black)),
                inherit_colors: true,
                global_bold: true,
                palette: Some(palette.clone()),
                ..VisualGlobals::default()
            },
        };

        let catalog = list_presets(None);
        let detailed = catalog.get("detailed").unwrap();

        let mut base = Config::default();
        base.globals.nerd_font = NerdFontMode::On;
        base.globals.use_theme_bg = true;
        base.globals.color_level = ColorLevel::Truecolor;
        base.globals.number_format = NumberFormatConfig {
            mode: NumberFormatMode::Precise,
            decimals: Some(2),
        };
        base.globals
            .extra
            .insert("future_global".to_owned(), json!("keep"));
        base.extra.insert("future_root".to_owned(), json!(123));

        // Color first, then Layout (detailed).
        let after_color = apply_preset(&base, &color_preset, PresetApplyOptions::default());
        assert!(after_color.notices.is_empty());
        assert_eq!(after_color.config.lines, base.lines);
        assert_eq!(after_color.config.title, base.title);
        assert_eq!(
            after_color.config.globals.default_separator,
            base.globals.default_separator
        );
        assert_eq!(
            after_color.config.globals.default_padding,
            base.globals.default_padding
        );
        assert_eq!(after_color.config.globals.palette, Some(palette.clone()));
        assert!(after_color.config.globals.inherit_colors);
        assert!(after_color.config.globals.global_bold);
        assert_eq!(after_color.config.globals.nerd_font, NerdFontMode::On);
        assert!(after_color.config.globals.use_theme_bg);

        let color_then_layout =
            apply_preset(&after_color.config, detailed, PresetApplyOptions::default());
        assert_eq!(color_then_layout.notices.len(), 1);
        assert_eq!(color_then_layout.config.lines, detailed.lines);
        assert_eq!(
            color_then_layout.config.globals.palette,
            Some(palette.clone())
        );
        assert_eq!(
            color_then_layout.config.globals.fg,
            color_preset.visual_globals.fg
        );
        assert_eq!(
            color_then_layout.config.globals.bg,
            color_preset.visual_globals.bg
        );
        assert!(color_then_layout.config.globals.inherit_colors);
        assert!(color_then_layout.config.globals.global_bold);
        assert_eq!(color_then_layout.config.globals.nerd_font, NerdFontMode::On);
        assert!(color_then_layout.config.globals.use_theme_bg);
        assert_eq!(
            color_then_layout.config.globals.color_level,
            ColorLevel::Truecolor
        );
        assert_eq!(
            color_then_layout.config.globals.number_format,
            base.globals.number_format
        );
        assert_eq!(color_then_layout.config.globals.extra, base.globals.extra);
        assert_eq!(color_then_layout.config.extra, base.extra);

        // Layout first, then Color: must match color-then-layout.
        let after_layout = apply_preset(&base, detailed, PresetApplyOptions::default());
        let layout_then_color = apply_preset(
            &after_layout.config,
            &color_preset,
            PresetApplyOptions::default(),
        );
        assert!(layout_then_color.notices.is_empty());
        assert_eq!(layout_then_color.config, color_then_layout.config);

        // VisualOnly with Layout preserves lines and active palette/colors.
        let compact = catalog.get("compact").unwrap();
        let visual_layout = apply_preset(
            &color_then_layout.config,
            compact,
            PresetApplyOptions {
                scope: PresetApplyScope::VisualOnly,
                include_title: false,
            },
        );
        assert_eq!(visual_layout.config.lines, detailed.lines);
        assert_eq!(
            visual_layout.config.globals.default_padding,
            PaddingSpec::uniform(0)
        );
        assert!(visual_layout.config.globals.minimalist);
        assert_eq!(visual_layout.config.globals.palette, Some(palette.clone()));

        // FullReset with Color keeps current lines, resets user prefs/extra, applies palette.
        let full_color = apply_preset(
            &color_then_layout.config,
            &color_preset,
            PresetApplyOptions {
                scope: PresetApplyScope::FullReset,
                include_title: false,
            },
        );
        assert!(full_color.notices.is_empty());
        assert_eq!(full_color.config.lines, detailed.lines);
        assert_eq!(full_color.config.globals.palette, Some(palette));
        assert_eq!(full_color.config.globals.nerd_font, NerdFontMode::Auto);
        assert!(!full_color.config.globals.use_theme_bg);
        assert_eq!(full_color.config.globals.color_level, ColorLevel::Auto);
        assert!(full_color.config.globals.extra.is_empty());
        assert!(full_color.config.extra.is_empty());
    }

    #[test]
    fn user_presets_support_color_only_legacy_compound_and_palette_locations() {
        let dir = make_temp_dir("user_kinds_and_palettes");
        fs::write(
            dir.join("legacy.json"),
            r#"{
                "lines": [{ "widgets": [{ "type": "cwd" }] }]
            }"#,
        )
        .unwrap();
        fs::write(
            dir.join("color-top.json"),
            r##"{
                "name": "Color Top",
                "kind": "color",
                "palette": {
                    "fg": "#cdd6f4",
                    "bg": "#1e1e2e",
                    "categories": { "git_vcs": "bright_green" }
                }
            }"##,
        )
        .unwrap();
        fs::write(
            dir.join("color-nested.json"),
            r##"{
                "kind": "color",
                "visual_globals": {
                    "fg": "white",
                    "palette": { "info": "cyan" }
                }
            }"##,
        )
        .unwrap();
        fs::write(
            dir.join("missing-lines.json"),
            r#"{
                "name": "Broken Non-Color"
            }"#,
        )
        .unwrap();
        fs::write(
            dir.join("bad-palette-color.json"),
            r#"{
                "kind": "color",
                "palette": { "fg": "not_a_color" }
            }"#,
        )
        .unwrap();

        let catalog = list_presets(Some(&dir));
        assert_eq!(catalog.diagnostics.len(), 2);

        let legacy = catalog.get("legacy").unwrap();
        assert_eq!(legacy.kind, ThemeKind::Compound);
        assert_eq!(legacy.lines.len(), 1);

        let color_top = catalog.get("color-top").unwrap();
        assert_eq!(color_top.kind, ThemeKind::Color);
        assert!(color_top.lines.is_empty());
        assert_eq!(
            color_top.visual_globals.palette.as_ref().and_then(|p| p.fg),
            Some(ColorSpec::Rgb {
                r: 0xcd,
                g: 0xd6,
                b: 0xf4
            })
        );

        let color_nested = catalog.get("color-nested").unwrap();
        assert_eq!(color_nested.kind, ThemeKind::Color);
        assert_eq!(
            color_nested
                .visual_globals
                .palette
                .as_ref()
                .and_then(|p| p.info),
            Some(ColorSpec::Basic(BasicColor::Cyan))
        );

        let color_ids: Vec<&str> = catalog
            .by_kind(ThemeKind::Color)
            .into_iter()
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(color_ids.len(), 18);
        assert_eq!(&color_ids[16..], ["color-nested", "color-top"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn visual_globals_propagates_caps_center_mode_and_cap_colors_orthogonally() {
        let mut base = Config::default();
        base.globals.use_theme_bg = true;
        base.globals.nerd_font = NerdFontMode::On;
        base.globals.color_level = ColorLevel::Truecolor;
        base.globals.number_format = NumberFormatConfig {
            mode: NumberFormatMode::Whole,
            decimals: Some(0),
        };

        let layout_preset = Preset {
            id: "caps-layout".to_owned(),
            name: "Caps Layout".to_owned(),
            description: "Layout with caps and center_mode".to_owned(),
            tags: vec!["test".to_owned()],
            kind: ThemeKind::Layout,
            source: PresetSource::BuiltIn,
            lines: vec![LineConfig {
                widgets: vec![WidgetInstance::new(widget_ids::MODEL)],
                extra: BTreeMap::new(),
            }],
            title: None,
            visual_globals: VisualGlobals {
                start_cap: Some("\u{e0b6}".to_owned()),
                end_cap: Some("\u{e0b4}".to_owned()),
                center_mode: CenterMode::Mirror,
                capsule_fill: CapsuleFillMode::On,
                cap_join: CapJoinMode::Chained,
                start_cap_fg: Some(ColorSpec::Basic(BasicColor::Red)),
                end_cap_fg: Some(ColorSpec::Basic(BasicColor::Red)),
                ..VisualGlobals::default()
            },
        };

        let color_preset = Preset {
            id: "caps-color".to_owned(),
            name: "Caps Color".to_owned(),
            description: "Color preset with cap fg overrides".to_owned(),
            tags: vec!["test".to_owned()],
            kind: ThemeKind::Color,
            source: PresetSource::BuiltIn,
            lines: Vec::new(),
            title: None,
            visual_globals: VisualGlobals {
                palette: Some(palette_tokyo_night()),
                start_cap: Some("WRONG".to_owned()),
                end_cap: Some("WRONG".to_owned()),
                center_mode: CenterMode::Literal,
                capsule_fill: CapsuleFillMode::Off,
                cap_join: CapJoinMode::Standalone,
                start_cap_fg: Some(ColorSpec::Rgb {
                    r: 0x7a,
                    g: 0xa2,
                    b: 0xf7,
                }),
                end_cap_fg: Some(ColorSpec::Basic(BasicColor::BrightCyan)),
                ..VisualGlobals::default()
            },
        };

        // Apply Layout first, then Color.
        let after_layout = apply_preset(&base, &layout_preset, PresetApplyOptions::default());
        assert_eq!(
            after_layout.config.globals.start_cap.as_deref(),
            Some("\u{e0b6}")
        );
        assert_eq!(
            after_layout.config.globals.end_cap.as_deref(),
            Some("\u{e0b4}")
        );
        assert_eq!(after_layout.config.globals.center_mode, CenterMode::Mirror);
        assert_eq!(
            after_layout.config.globals.capsule_fill,
            CapsuleFillMode::On
        );
        assert_eq!(after_layout.config.globals.cap_join, CapJoinMode::Chained);
        assert_eq!(after_layout.config.globals.start_cap_fg, None);
        assert_eq!(after_layout.config.globals.end_cap_fg, None);

        let layout_then_color = apply_preset(
            &after_layout.config,
            &color_preset,
            PresetApplyOptions::default(),
        );
        assert_eq!(
            layout_then_color.config.globals.start_cap.as_deref(),
            Some("\u{e0b6}")
        );
        assert_eq!(
            layout_then_color.config.globals.end_cap.as_deref(),
            Some("\u{e0b4}")
        );
        assert_eq!(
            layout_then_color.config.globals.center_mode,
            CenterMode::Mirror
        );
        assert_eq!(
            layout_then_color.config.globals.capsule_fill,
            CapsuleFillMode::On
        );
        assert_eq!(
            layout_then_color.config.globals.cap_join,
            CapJoinMode::Chained
        );
        assert_eq!(
            layout_then_color.config.globals.start_cap_fg,
            color_preset.visual_globals.start_cap_fg
        );
        assert_eq!(
            layout_then_color.config.globals.end_cap_fg,
            color_preset.visual_globals.end_cap_fg
        );
        assert_eq!(
            layout_then_color.config.globals.palette,
            Some(palette_tokyo_night())
        );
        assert!(
            layout_then_color
                .config
                .globals
                .palette
                .as_ref()
                .and_then(|p| p.surface)
                .is_some()
        );
        assert!(
            layout_then_color
                .config
                .globals
                .palette
                .as_ref()
                .and_then(|p| p.surface_alt)
                .is_some()
        );

        // Apply Color first, then Layout: must produce identical caps, center_mode, and colors.
        let after_color = apply_preset(&base, &color_preset, PresetApplyOptions::default());
        assert_eq!(after_color.config.globals.start_cap, None);
        assert_eq!(after_color.config.globals.end_cap, None);
        assert_eq!(after_color.config.globals.center_mode, CenterMode::Off);
        assert_eq!(
            after_color.config.globals.capsule_fill,
            CapsuleFillMode::Auto
        );
        assert_eq!(after_color.config.globals.cap_join, CapJoinMode::Standalone);
        assert_eq!(
            after_color.config.globals.start_cap_fg,
            color_preset.visual_globals.start_cap_fg
        );
        assert_eq!(
            after_color.config.globals.end_cap_fg,
            color_preset.visual_globals.end_cap_fg
        );

        let color_then_layout = apply_preset(
            &after_color.config,
            &layout_preset,
            PresetApplyOptions::default(),
        );
        assert_eq!(color_then_layout.config, layout_then_color.config);
        assert!(color_then_layout.config.globals.use_theme_bg);
        assert_eq!(color_then_layout.config.globals.nerd_font, NerdFontMode::On);
        assert_eq!(
            color_then_layout.config.globals.color_level,
            ColorLevel::Truecolor
        );
        assert_eq!(
            color_then_layout.config.globals.number_format,
            base.globals.number_format
        );

        // Compound preset applies both geometry and cap color overrides together.
        let compound = Preset {
            id: "caps-compound".to_owned(),
            name: "Caps Compound".to_owned(),
            description: "Compound cap preset".to_owned(),
            tags: vec!["test".to_owned()],
            kind: ThemeKind::Compound,
            source: PresetSource::BuiltIn,
            lines: layout_preset.lines.clone(),
            title: None,
            visual_globals: VisualGlobals {
                start_cap: Some("(".to_owned()),
                end_cap: Some(")".to_owned()),
                center_mode: CenterMode::Literal,
                capsule_fill: CapsuleFillMode::Off,
                cap_join: CapJoinMode::Chained,
                start_cap_fg: Some(ColorSpec::Basic(BasicColor::Yellow)),
                end_cap_fg: Some(ColorSpec::Basic(BasicColor::Green)),
                palette: Some(palette_kanagawa_wave()),
                ..VisualGlobals::default()
            },
        };
        let applied_compound = apply_preset(&base, &compound, PresetApplyOptions::default());
        assert_eq!(
            VisualGlobals::from(&applied_compound.config.globals),
            compound.visual_globals
        );

        // Default VisualGlobals omits capsule_fill and cap_join in serialized JSON.
        let default_vg_val = serde_json::to_value(VisualGlobals::default()).unwrap();
        assert!(default_vg_val.get("capsule_fill").is_none());
        assert!(default_vg_val.get("cap_join").is_none());

        // UserPresetFile deserializes cap fields and JSON boolean center_mode automatically.
        let dir = make_temp_dir("caps_user_preset");
        fs::write(
            dir.join("pilled.json"),
            r##"{
                "id": "pilled",
                "name": "Pilled",
                "kind": "compound",
                "lines": [{ "widgets": [{ "type": "model", "start_cap": "", "separator": "·" }] }],
                "visual_globals": {
                    "start_cap": "\ue0b6",
                    "end_cap": "\ue0b4",
                    "center_mode": true,
                    "start_cap_fg": "#ff8800",
                    "end_cap_fg": "bright_blue"
                }
            }"##,
        )
        .unwrap();
        let catalog = list_presets(Some(&dir));
        assert!(catalog.diagnostics.is_empty());
        let pilled = catalog.get("pilled").unwrap();
        assert_eq!(pilled.visual_globals.start_cap.as_deref(), Some("\u{e0b6}"));
        assert_eq!(pilled.visual_globals.end_cap.as_deref(), Some("\u{e0b4}"));
        assert_eq!(pilled.visual_globals.center_mode, CenterMode::Literal);
        assert_eq!(
            pilled.visual_globals.start_cap_fg,
            Some(ColorSpec::Rgb {
                r: 0xff,
                g: 0x88,
                b: 0x00,
            })
        );
        assert_eq!(
            pilled.visual_globals.end_cap_fg,
            Some(ColorSpec::Basic(BasicColor::BrightBlue))
        );
        assert_eq!(pilled.lines[0].widgets[0].start_cap.as_deref(), Some(""));
        assert_eq!(pilled.lines[0].widgets[0].separator.as_deref(), Some("·"));

        let _ = fs::remove_dir_all(&dir);
    }

    fn linearize_srgb(channel: u8) -> f64 {
        let s = f64::from(channel) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }

    fn relative_luminance(color: ColorSpec) -> f64 {
        let (r, g, b) = match color {
            ColorSpec::Rgb { r, g, b } => (r, g, b),
            ColorSpec::Ansi256(idx) => crate::render::ansi256_to_rgb(idx),
            other => panic!("unexpected non-RGB color spec in pilled contrast test: {other:?}"),
        };
        0.2126 * linearize_srgb(r) + 0.7152 * linearize_srgb(g) + 0.0722 * linearize_srgb(b)
    }

    fn contrast_ratio(a: ColorSpec, b: ColorSpec) -> f64 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
        (lighter + 0.05) / (darker + 0.05)
    }

    #[test]
    fn compound_pilled_themes_meet_wcag_contrast_on_elevated_pill_surfaces() {
        let presets = builtin_presets();
        for id in [
            "catppuccin-pilled",
            "tokyo-night-pilled",
            "kanagawa-pilled",
            "center-pilled",
        ] {
            let preset = presets
                .iter()
                .find(|p| p.id == id)
                .unwrap_or_else(|| panic!("missing preset {id}"));
            assert!(
                preset
                    .lines
                    .iter()
                    .flat_map(|l| l.widgets.iter())
                    .all(|w| w.bg.is_none()),
                "preset '{id}' must not stamp hardcoded per-widget bg overrides"
            );
            let palette = preset
                .visual_globals
                .palette
                .as_ref()
                .expect("compound pilled theme must carry palette");
            let pill_bg = palette
                .surface
                .expect("compound pilled theme palette must define surface");

            let fg = palette.fg.expect("palette fg");
            let fg_ratio = contrast_ratio(fg, pill_bg);
            assert!(
                fg_ratio >= 4.5,
                "preset '{id}' primary fg contrast {fg_ratio:.2}:1 < 4.5:1 on {pill_bg:?}"
            );

            for (name, color) in [
                ("info", palette.info.expect("info")),
                ("success", palette.success.expect("success")),
                ("warning", palette.warning.expect("warning")),
                ("critical", palette.critical.expect("critical")),
            ] {
                let ratio = contrast_ratio(color, pill_bg);
                assert!(
                    ratio >= 3.0,
                    "preset '{id}' severity accent '{name}' contrast {ratio:.2}:1 < 3.0:1 on {pill_bg:?}"
                );
            }

            for widget in preset.lines.iter().flat_map(|l| l.widgets.iter()) {
                if widget.widget_type == widget_ids::FLEX_SPACER {
                    continue;
                }
                if let Some(&accent) = palette.widgets.get(&widget.widget_type) {
                    let ratio = contrast_ratio(accent, pill_bg);
                    assert!(
                        ratio >= 3.0,
                        "preset '{id}' widget '{}' accent contrast {ratio:.2}:1 < 3.0:1 on {pill_bg:?}",
                        widget.widget_type
                    );
                }
            }
        }
    }
}
