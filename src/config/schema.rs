//! Versioned configuration data model, canonical widget IDs, and zero-config defaults.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::de::{self, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// Current configuration schema version supported by this binary.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

const fn default_schema_version() -> u32 {
    CURRENT_SCHEMA_VERSION
}

/// Canonical `snake_case` widget type identifiers shared across presets and built-in widgets.
pub mod widget_ids {
    /// Current Antigravity agent execution state indicator.
    pub const AGENT_STATE: &str = "agent_state";
    /// Pending tool confirmation prompt indicator.
    pub const TOOL_CONFIRMATION: &str = "tool_confirmation";
    /// Active LLM model name.
    pub const MODEL: &str = "model";
    /// Context window usage percentage/tokens summary.
    pub const CONTEXT_WINDOW: &str = "context_window";
    /// Visual progress bar for context window occupancy.
    pub const CONTEXT_BAR: &str = "context_bar";
    /// Input/output/cached token counters.
    pub const TOKENS: &str = "tokens";
    /// Usage quota remaining / consumption indicator.
    pub const QUOTA: &str = "quota";
    /// Estimated session cost.
    pub const COST: &str = "cost";
    /// Active turn/tool activity indicator.
    pub const ACTIVITY: &str = "activity";
    /// Active CLI/agent modes indicator.
    pub const MODES: &str = "modes";
    /// Session metadata summary (ID, title, or workspace label).
    pub const SESSION_INFO: &str = "session_info";
    /// Current working directory path.
    pub const CWD: &str = "cwd";
    /// Current terminal width in columns.
    pub const TERMINAL_WIDTH: &str = "terminal_width";
    /// Elapsed session duration or wall-clock time.
    pub const SESSION_CLOCK: &str = "session_clock";
    /// Git branch and working-tree dirty/ahead/behind status.
    pub const GIT_STATUS: &str = "git_status";
    /// Git worktree name or indicator.
    pub const GIT_WORKTREE: &str = "git_worktree";
    /// Git remote tracking summary.
    pub const GIT_REMOTE: &str = "git_remote";
    /// User-supplied static text segment.
    pub const CUSTOM_TEXT: &str = "custom_text";
    /// Explicit separator between adjacent widgets.
    pub const SEPARATOR: &str = "separator";
    /// Flexible expanding spacer that pushes subsequent widgets rightward.
    pub const FLEX_SPACER: &str = "flex_spacer";
    /// Clickable OSC-8 hyperlink widget.
    pub const LINK: &str = "link";
    /// Process or system memory usage indicator.
    pub const MEMORY: &str = "memory";

    /// Active subagents summary indicator.
    pub const SUBAGENTS: &str = "subagents";
    /// Active tasks counter indicator.
    pub const TASKS: &str = "tasks";
    /// Current agent cycle/approval mode indicator.
    pub const CYCLE_MODE: &str = "cycle_mode";
    /// Active sandbox mode indicator.
    pub const SANDBOX: &str = "sandbox";
    /// Vim keybinding mode indicator.
    pub const VIM_MODE: &str = "vim_mode";
    /// Human-readable active conversation title.
    pub const CONVERSATION_TITLE: &str = "conversation_title";
    /// Authenticated user email / account tier indicator.
    pub const ACCOUNT: &str = "account";
    /// Antigravity CLI version indicator.
    pub const CLI_VERSION: &str = "cli_version";
    /// Standalone Git branch name indicator.
    pub const GIT_BRANCH: &str = "git_branch";
    /// Standalone Git working-tree and diff change counts.
    pub const GIT_CHANGES: &str = "git_changes";
    /// User-supplied static icon or glyph symbol.
    pub const CUSTOM_SYMBOL: &str = "custom_symbol";

    /// Complete list of all canonical v1 widget type identifiers.
    pub const ALL: &[&str] = &[
        AGENT_STATE,
        TOOL_CONFIRMATION,
        MODEL,
        CONTEXT_WINDOW,
        CONTEXT_BAR,
        TOKENS,
        QUOTA,
        COST,
        ACTIVITY,
        MODES,
        SESSION_INFO,
        CWD,
        TERMINAL_WIDTH,
        SESSION_CLOCK,
        GIT_STATUS,
        GIT_WORKTREE,
        GIT_REMOTE,
        CUSTOM_TEXT,
        SEPARATOR,
        FLEX_SPACER,
        LINK,
        MEMORY,
        SUBAGENTS,
        TASKS,
        CYCLE_MODE,
        SANDBOX,
        VIM_MODE,
        CONVERSATION_TITLE,
        ACCOUNT,
        CLI_VERSION,
        GIT_BRANCH,
        GIT_CHANGES,
        CUSTOM_SYMBOL,
    ];

    /// Returns `true` if `widget_type` matches one of the canonical v1 widget IDs.
    #[must_use]
    pub fn is_canonical(widget_type: &str) -> bool {
        ALL.contains(&widget_type)
    }
}

/// Standard 16 ANSI terminal palette colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BasicColor {
    /// Standard ANSI black (color 0).
    Black,
    /// Standard ANSI red (color 1).
    Red,
    /// Standard ANSI green (color 2).
    Green,
    /// Standard ANSI yellow (color 3).
    Yellow,
    /// Standard ANSI blue (color 4).
    Blue,
    /// Standard ANSI magenta (color 5).
    Magenta,
    /// Standard ANSI cyan (color 6).
    Cyan,
    /// Standard ANSI white (color 7).
    White,
    /// Bright ANSI black / dark gray (color 8).
    BrightBlack,
    /// Bright ANSI red (color 9).
    BrightRed,
    /// Bright ANSI green (color 10).
    BrightGreen,
    /// Bright ANSI yellow (color 11).
    BrightYellow,
    /// Bright ANSI blue (color 12).
    BrightBlue,
    /// Bright ANSI magenta (color 13).
    BrightMagenta,
    /// Bright ANSI cyan (color 14).
    BrightCyan,
    /// Bright ANSI white (color 15).
    BrightWhite,
}

impl BasicColor {
    const ALL_NAMES: &[(Self, &str)] = &[
        (Self::Black, "black"),
        (Self::Red, "red"),
        (Self::Green, "green"),
        (Self::Yellow, "yellow"),
        (Self::Blue, "blue"),
        (Self::Magenta, "magenta"),
        (Self::Cyan, "cyan"),
        (Self::White, "white"),
        (Self::BrightBlack, "bright_black"),
        (Self::BrightRed, "bright_red"),
        (Self::BrightGreen, "bright_green"),
        (Self::BrightYellow, "bright_yellow"),
        (Self::BrightBlue, "bright_blue"),
        (Self::BrightMagenta, "bright_magenta"),
        (Self::BrightCyan, "bright_cyan"),
        (Self::BrightWhite, "bright_white"),
    ];

    /// Returns the canonical lowercase `snake_case` name of this color.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::Red => "red",
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Blue => "blue",
            Self::Magenta => "magenta",
            Self::Cyan => "cyan",
            Self::White => "white",
            Self::BrightBlack => "bright_black",
            Self::BrightRed => "bright_red",
            Self::BrightGreen => "bright_green",
            Self::BrightYellow => "bright_yellow",
            Self::BrightBlue => "bright_blue",
            Self::BrightMagenta => "bright_magenta",
            Self::BrightCyan => "bright_cyan",
            Self::BrightWhite => "bright_white",
        }
    }
}

impl fmt::Display for BasicColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Error returned when parsing a [`BasicColor`] from a string fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseBasicColorError {
    input: String,
}

impl fmt::Display for ParseBasicColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown basic color name {:?}", self.input)
    }
}

impl std::error::Error for ParseBasicColorError {}

impl FromStr for BasicColor {
    type Err = ParseBasicColorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        for &(color, name) in Self::ALL_NAMES {
            if s.eq_ignore_ascii_case(name) {
                return Ok(color);
            }
        }
        Err(ParseBasicColorError {
            input: s.to_owned(),
        })
    }
}

impl Serialize for BasicColor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for BasicColor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse::<Self>().map_err(de::Error::custom)
    }
}

/// Terminal color specification supporting Basic 16, 256-color palette, and 24-bit RGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorSpec {
    /// Standard 16-color ANSI palette entry.
    Basic(BasicColor),
    /// 8-bit xterm 256-color palette index (`0..=255`).
    Ansi256(u8),
    /// 24-bit truecolor RGB value.
    Rgb {
        /// Red channel (`0..=255`).
        r: u8,
        /// Green channel (`0..=255`).
        g: u8,
        /// Blue channel (`0..=255`).
        b: u8,
    },
}

impl From<BasicColor> for ColorSpec {
    fn from(color: BasicColor) -> Self {
        Self::Basic(color)
    }
}

impl Serialize for ColorSpec {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match *self {
            Self::Basic(color) => serializer.serialize_str(color.as_str()),
            Self::Ansi256(index) => serializer.serialize_u8(index),
            Self::Rgb { r, g, b } => serializer.serialize_str(&format!("#{r:02x}{g:02x}{b:02x}")),
        }
    }
}

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

fn strip_ascii_prefix_ignore_case<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let head = input.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        Some(&input[prefix.len()..])
    } else {
        None
    }
}

impl<'de> Deserialize<'de> for ColorSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ColorSpecVisitor;

        impl Visitor<'_> for ColorSpecVisitor {
            type Value = ColorSpec;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(
                    "a basic color name, an ANSI 256 index (0..=255 or \"ansi256:<n>\"), or a \"#RRGGBB\" hex string",
                )
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                let index = u8::try_from(value)
                    .map_err(|_| E::invalid_value(de::Unexpected::Unsigned(value), &"0..=255"))?;
                Ok(ColorSpec::Ansi256(index))
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                let index = u8::try_from(value)
                    .map_err(|_| E::invalid_value(de::Unexpected::Signed(value), &"0..=255"))?;
                Ok(ColorSpec::Ansi256(index))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                if let Some(hex) = value.strip_prefix('#') {
                    let (r, g, b) = parse_hex_rgb(hex).ok_or_else(|| {
                        E::invalid_value(de::Unexpected::Str(value), &"a 6-digit #RRGGBB hex color")
                    })?;
                    return Ok(ColorSpec::Rgb { r, g, b });
                }

                if let Some(rest) = strip_ascii_prefix_ignore_case(value, "ansi256:") {
                    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(E::invalid_value(
                            de::Unexpected::Str(value),
                            &"\"ansi256:<0..=255>\"",
                        ));
                    }
                    let index = rest.parse::<u8>().map_err(|_| {
                        E::invalid_value(de::Unexpected::Str(value), &"\"ansi256:<0..=255>\"")
                    })?;
                    return Ok(ColorSpec::Ansi256(index));
                }

                value
                    .parse::<BasicColor>()
                    .map(ColorSpec::Basic)
                    .map_err(|_| {
                        E::invalid_value(
                            de::Unexpected::Str(value),
                            &"a Basic 16 color name, \"ansi256:<n>\", or \"#RRGGBB\"",
                        )
                    })
            }
        }

        deserializer.deserialize_any(ColorSpecVisitor)
    }
}

/// Color capability ceiling applied when rendering status lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorLevel {
    /// Detect terminal color support automatically from environment/TTY.
    #[default]
    Auto,
    /// Disable all ANSI color sequences.
    None,
    /// Restrict output to the standard 16 ANSI colors.
    Basic16,
    /// Restrict output to the 256-color palette.
    Ansi256,
    /// Emit 24-bit truecolor sequences.
    Truecolor,
}

/// Controls how a widget merges visually with its adjacent neighbor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeMode {
    /// Render independently with standard separators and padding.
    #[default]
    Off,
    /// Merge with the adjacent widget while keeping padding.
    Merge,
    /// Merge with the adjacent widget without padding between them.
    MergeNoPadding,
}

/// Horizontal cell padding applied around rendered widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PaddingSpec {
    /// Leading space count in terminal cells.
    pub left: u8,
    /// Trailing space count in terminal cells.
    pub right: u8,
}

impl PaddingSpec {
    /// Creates an explicit left/right padding specification.
    #[must_use]
    pub const fn new(left: u8, right: u8) -> Self {
        Self { left, right }
    }

    /// Creates a symmetric padding specification (`left == right`).
    #[must_use]
    pub const fn uniform(padding: u8) -> Self {
        Self {
            left: padding,
            right: padding,
        }
    }
}

impl Default for PaddingSpec {
    fn default() -> Self {
        Self::uniform(1)
    }
}

impl Serialize for PaddingSpec {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.left == self.right {
            serializer.serialize_u8(self.left)
        } else {
            let mut map = serializer.serialize_map(Some(2))?;
            map.serialize_entry("left", &self.left)?;
            map.serialize_entry("right", &self.right)?;
            map.end()
        }
    }
}

impl<'de> Deserialize<'de> for PaddingSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct PaddingMap {
            left: u8,
            right: u8,
        }

        struct PaddingSpecVisitor;

        impl<'de> Visitor<'de> for PaddingSpecVisitor {
            type Value = PaddingSpec;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a non-negative integer (0..=255) or {\"left\": n, \"right\": m}")
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                let padding = u8::try_from(value)
                    .map_err(|_| E::invalid_value(de::Unexpected::Unsigned(value), &"0..=255"))?;
                Ok(PaddingSpec::uniform(padding))
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                let padding = u8::try_from(value)
                    .map_err(|_| E::invalid_value(de::Unexpected::Signed(value), &"0..=255"))?;
                Ok(PaddingSpec::uniform(padding))
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                let parsed = PaddingMap::deserialize(de::value::MapAccessDeserializer::new(map))?;
                Ok(PaddingSpec::new(parsed.left, parsed.right))
            }
        }

        deserializer.deserialize_any(PaddingSpecVisitor)
    }
}

/// Numeric formatting style for token counts, costs, and metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NumberFormatMode {
    /// Full unrounded precision.
    Precise,
    /// Abbreviated SI/compact suffixes (e.g., `12.4k`).
    #[default]
    Compact,
    /// Rounded whole numbers without fractional digits.
    Whole,
}

/// Number formatting preference applied globally or per widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NumberFormatConfig {
    /// Formatting mode (`precise`, `compact`, or `whole`).
    pub mode: NumberFormatMode,
    /// Optional explicit decimal precision override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
}

/// Conditional rule controlling when a widget suppresses itself from output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HideCondition {
    /// Hide when the numeric metric equals zero.
    Zero,
    /// Hide when not inside a version-controlled repository.
    NoVcs,
    /// Hide when the backing metric/source is unavailable.
    NoData,
    /// Hide when the rendered string value is empty.
    Empty,
    /// Hide when the value matches its nominal/default state.
    DefaultValue,
    /// Hide while the agent is idle.
    Idle,
    /// Hide when the widget's merge target itself is hidden.
    MergeTargetHidden,
}

/// Root versioned configuration document (`schemaVersion: 1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Configuration schema version (`1` for v1).
    #[serde(rename = "schemaVersion", default = "default_schema_version")]
    pub schema_version: u32,
    /// Ordered status bar line definitions.
    pub lines: Vec<LineConfig>,
    /// Plain-text terminal window title configuration (`--title`).
    pub title: TitleConfig,
    /// Global styling, padding, and formatting overrides.
    pub globals: GlobalConfig,
    /// Forward-compatible container for unrecognized v2+ root fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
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
                    WidgetInstance::new(widget_ids::CONTEXT_WINDOW),
                    WidgetInstance::new(widget_ids::COST).with_hide_when(vec![HideCondition::Zero]),
                ],
                extra: BTreeMap::new(),
            }],
            title: TitleConfig::default(),
            globals: GlobalConfig::default(),
            extra: BTreeMap::new(),
        }
    }
}

/// Single status bar line containing ordered widgets and forward-compatible metadata.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LineConfig {
    /// Ordered widgets rendered on this line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub widgets: Vec<WidgetInstance>,
    /// Forward-compatible container for unrecognized v2+ line fields (e.g., `gradient`, `powerline`).
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Plain-text window title strip configuration (`--title`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TitleConfig {
    /// Ordered widgets concatenated into the window title.
    pub widgets: Vec<WidgetInstance>,
    /// Plain-text separator placed between non-empty title widgets.
    pub separator: Option<String>,
    /// Maximum character/column length before title truncation.
    pub max_length: Option<usize>,
    /// Forward-compatible container for unrecognized v2+ title fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

impl Default for TitleConfig {
    fn default() -> Self {
        Self {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::CWD),
                WidgetInstance::new(widget_ids::MODEL),
            ],
            separator: Some(" - ".to_owned()),
            max_length: Some(80),
            extra: BTreeMap::new(),
        }
    }
}

/// Controls whether Nerd Font glyphs are used when rendering widgets and separators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NerdFontMode {
    /// Automatically detect whether Nerd Font glyphs should be used.
    #[default]
    Auto,
    /// Force-enable Nerd Font glyphs.
    On,
    /// Force-disable Nerd Font glyphs and use ASCII/plain fallbacks.
    Off,
}

/// Controls how `start_cap` and `end_cap` behave for capsules on the right half of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CenterMode {
    /// Keep declared `start_cap` / `end_cap` orientation across the entire line.
    #[default]
    Off,
    /// Swap `start_cap` and `end_cap` verbatim on right-half capsules.
    Literal,
    /// Swap `start_cap` and `end_cap` and reflect directional glyphs on right-half capsules.
    Mirror,
}

/// Controls whether capped elements automatically receive elevated capsule surface fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapsuleFillMode {
    /// Fill elements automatically when solid shape caps are active.
    #[default]
    Auto,
    /// Always apply capsule surface fills to elements.
    On,
    /// Never automatically apply capsule surface fills.
    Off,
}

impl CapsuleFillMode {
    /// Returns `true` when `self` is [`CapsuleFillMode::Auto`].
    #[must_use]
    pub const fn is_auto(&self) -> bool {
        matches!(self, Self::Auto)
    }

    /// Returns the canonical lowercase `snake_case` name of this mode.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::On => "on",
            Self::Off => "off",
        }
    }
}

/// Controls how adjacent elements join when caps or Powerline transitions are enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapJoinMode {
    /// Render each element as a standalone capsule with its own leading and trailing caps.
    #[default]
    Standalone,
    /// Chain contiguous elements seamlessly with alternating surfaces and bg-to-bg transitions.
    Chained,
}

impl CapJoinMode {
    /// Returns `true` when `self` is [`CapJoinMode::Standalone`].
    #[must_use]
    pub const fn is_standalone(&self) -> bool {
        matches!(self, Self::Standalone)
    }

    /// Returns the canonical lowercase `snake_case` name of this mode.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standalone => "standalone",
            Self::Chained => "chained",
        }
    }
}

impl CenterMode {
    /// Returns `true` when `self` is [`CenterMode::Off`].
    #[must_use]
    pub const fn is_off(&self) -> bool {
        matches!(self, Self::Off)
    }

    /// Returns the canonical lowercase `snake_case` name of this mode.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Literal => "literal",
            Self::Mirror => "mirror",
        }
    }
}

impl<'de> Deserialize<'de> for CenterMode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CenterModeVisitor;

        impl Visitor<'_> for CenterModeVisitor {
            type Value = CenterMode;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("\"off\", \"literal\", \"mirror\", or a boolean (false/true)")
            }

            fn visit_bool<E: de::Error>(self, value: bool) -> Result<Self::Value, E> {
                Ok(if value {
                    CenterMode::Literal
                } else {
                    CenterMode::Off
                })
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                match value {
                    "off" => Ok(CenterMode::Off),
                    "literal" => Ok(CenterMode::Literal),
                    "mirror" => Ok(CenterMode::Mirror),
                    other => Err(E::invalid_value(
                        de::Unexpected::Str(other),
                        &"\"off\", \"literal\", or \"mirror\"",
                    )),
                }
            }
        }

        deserializer.deserialize_any(CenterModeVisitor)
    }
}

/// Semantic color palette applied across base text, severities, widget categories, and widgets.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemePalette {
    /// Default foreground color for unstyled widget text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fg: Option<ColorSpec>,
    /// Default background color for the status bar surface.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<ColorSpec>,
    /// Elevated capsule/segment background color for capped elements and even chained segments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface: Option<ColorSpec>,
    /// Alternate elevated background color for odd chained Powerline segments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface_alt: Option<ColorSpec>,
    /// Muted foreground color for labels, units, and secondary metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<ColorSpec>,
    /// Foreground color for separators between widgets.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub separator: Option<ColorSpec>,
    /// Accent color for informational severity spans.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub info: Option<ColorSpec>,
    /// Accent color for healthy/success severity spans.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub success: Option<ColorSpec>,
    /// Accent color for warning severity spans.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<ColorSpec>,
    /// Accent color for critical/error severity spans.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub critical: Option<ColorSpec>,
    /// Category-level foreground accents keyed by canonical `WidgetCategory::id()`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub categories: BTreeMap<String, ColorSpec>,
    /// Widget-level foreground accents keyed by canonical widget ID (`widget_ids::*`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub widgets: BTreeMap<String, ColorSpec>,
}

impl ThemePalette {
    /// Returns `true` if no palette colors, category accents, or widget accents are configured.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fg.is_none()
            && self.bg.is_none()
            && self.surface.is_none()
            && self.surface_alt.is_none()
            && self.muted.is_none()
            && self.separator.is_none()
            && self.info.is_none()
            && self.success.is_none()
            && self.warning.is_none()
            && self.critical.is_none()
            && self.categories.is_empty()
            && self.widgets.is_empty()
    }
}

/// Global visual and formatting defaults applied across status bar lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct GlobalConfig {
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
    /// Maximum ANSI color depth emitted during rendering.
    pub color_level: ColorLevel,
    /// Default numeric formatting applied when a widget does not override it.
    pub number_format: NumberFormatConfig,
    /// Nerd Font icon rendering mode (`auto`, `on`, or `off`).
    pub nerd_font: NerdFontMode,
    /// Apply the active theme's background color across status bar padding and segments.
    pub use_theme_bg: bool,
    /// Optional semantic theme palette supplying base, severity, category, and widget colors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub palette: Option<ThemePalette>,
    /// Optional global leading cap symbol placed at the start of capsules.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_cap: Option<String>,
    /// Optional global trailing cap symbol placed at the end of capsules.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_cap: Option<String>,
    /// Optional global foreground color override for leading caps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_cap_fg: Option<ColorSpec>,
    /// Optional global foreground color override for trailing caps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_cap_fg: Option<ColorSpec>,
    /// Cap orientation mode for capsules on the right half of a status line.
    #[serde(skip_serializing_if = "CenterMode::is_off")]
    pub center_mode: CenterMode,
    /// Capsule surface fill behavior (`auto`, `on`, or `off`).
    #[serde(skip_serializing_if = "CapsuleFillMode::is_auto")]
    pub capsule_fill: CapsuleFillMode,
    /// Adjacent element cap join mode (`standalone` or `chained`).
    #[serde(skip_serializing_if = "CapJoinMode::is_standalone")]
    pub cap_join: CapJoinMode,
    /// Forward-compatible container for unrecognized v2+ global fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            default_padding: PaddingSpec::uniform(1),
            default_separator: Some(" | ".to_owned()),
            inherit_colors: false,
            global_bold: false,
            minimalist: false,
            fg: None,
            bg: None,
            color_level: ColorLevel::Auto,
            number_format: NumberFormatConfig::default(),
            nerd_font: NerdFontMode::Auto,
            use_theme_bg: false,
            palette: None,
            start_cap: None,
            end_cap: None,
            start_cap_fg: None,
            end_cap_fg: None,
            center_mode: CenterMode::Off,
            capsule_fill: CapsuleFillMode::Auto,
            cap_join: CapJoinMode::Standalone,
            extra: BTreeMap::new(),
        }
    }
}

/// Configured instance of a widget within a status bar line or title strip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetInstance {
    /// Optional stable instance identifier for presets, TUI selection, or merge targeting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Canonical or future extension widget type identifier (JSON key `"type"`).
    #[serde(rename = "type")]
    pub widget_type: String,
    /// Optional foreground color override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg: Option<ColorSpec>,
    /// Optional background color override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<ColorSpec>,
    /// Optional bold text toggle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    /// Optional dim text toggle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dim: Option<bool>,
    /// Dim surrounding parentheses/brackets when supported by the widget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dim_parens: Option<bool>,
    /// Render the widget's raw value without decorative prefixes/labels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<bool>,
    /// Optional custom display label override (`Some("")` hides the widget's default label).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Optional per-widget leading cap override (`Some("")` suppresses the global cap).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_cap: Option<String>,
    /// Optional per-widget trailing cap override (`Some("")` suppresses the global cap).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_cap: Option<String>,
    /// Optional per-widget trailing separator override (`Some("")` suppresses the global separator).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separator: Option<String>,
    /// Optional per-widget foreground color override for the leading cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_cap_fg: Option<ColorSpec>,
    /// Optional per-widget foreground color override for the trailing cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_cap_fg: Option<ColorSpec>,
    /// Visual merge behavior with the adjacent widget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge: Option<MergeMode>,
    /// Per-widget numeric formatting override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_format: Option<NumberFormatConfig>,
    /// Conditions under which this widget hides itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hide_when: Vec<HideCondition>,
    /// Width-truncation priority (lower values survive narrow terminals longer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    /// Free-form widget-specific options interpreted by Wave 5 widgets or future versions.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, Value>,
    /// Forward-compatible container for unrecognized v2+ widget fields.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

impl WidgetInstance {
    /// Creates a new [`WidgetInstance`] with the given widget type and default optional settings.
    #[must_use]
    pub fn new(widget_type: impl Into<String>) -> Self {
        Self {
            id: None,
            widget_type: widget_type.into(),
            fg: None,
            bg: None,
            bold: None,
            dim: None,
            dim_parens: None,
            raw: None,
            label: None,
            start_cap: None,
            end_cap: None,
            separator: None,
            start_cap_fg: None,
            end_cap_fg: None,
            merge: None,
            number_format: None,
            hide_when: Vec::new(),
            priority: None,
            options: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }

    /// Attaches conditional hide rules to this widget instance.
    #[must_use]
    pub fn with_hide_when(mut self, hide_when: Vec<HideCondition>) -> Self {
        self.hide_when = hide_when;
        self
    }

    /// Attaches a custom display label override to this widget instance.
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Attaches a per-widget leading cap override (`""` suppresses the global cap).
    #[must_use]
    pub fn with_start_cap(mut self, start_cap: impl Into<String>) -> Self {
        self.start_cap = Some(start_cap.into());
        self
    }

    /// Attaches a per-widget trailing cap override (`""` suppresses the global cap).
    #[must_use]
    pub fn with_end_cap(mut self, end_cap: impl Into<String>) -> Self {
        self.end_cap = Some(end_cap.into());
        self
    }

    /// Attaches a per-widget trailing separator override (`""` suppresses the global separator).
    #[must_use]
    pub fn with_separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = Some(separator.into());
        self
    }

    /// Attaches a per-widget leading cap foreground color override.
    #[must_use]
    pub const fn with_start_cap_fg(mut self, color: ColorSpec) -> Self {
        self.start_cap_fg = Some(color);
        self
    }

    /// Attaches a per-widget trailing cap foreground color override.
    #[must_use]
    pub const fn with_end_cap_fg(mut self, color: ColorSpec) -> Self {
        self.end_cap_fg = Some(color);
        self
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn basic_color_case_insensitive_deserialize_and_canonical_serialize() {
        let cases = [
            ("\"black\"", BasicColor::Black, "\"black\""),
            ("\"BRIGHT_CYAN\"", BasicColor::BrightCyan, "\"bright_cyan\""),
            (
                "\"Bright_Magenta\"",
                BasicColor::BrightMagenta,
                "\"bright_magenta\"",
            ),
            ("\"white\"", BasicColor::White, "\"white\""),
        ];

        for (raw, expected, serialized) in cases {
            let parsed: ColorSpec = serde_json::from_str(raw).expect("valid basic color");
            assert_eq!(parsed, ColorSpec::Basic(expected));
            assert_eq!(serde_json::to_string(&parsed).unwrap(), serialized);

            let standalone: BasicColor = serde_json::from_str(raw).expect("standalone basic color");
            assert_eq!(standalone, expected);
            assert_eq!(serde_json::to_string(&standalone).unwrap(), serialized);
        }
    }

    #[test]
    fn color_spec_ansi256_and_rgb_codecs_round_trip() {
        assert_eq!(
            serde_json::from_str::<ColorSpec>("0").unwrap(),
            ColorSpec::Ansi256(0)
        );
        assert_eq!(
            serde_json::from_str::<ColorSpec>("196").unwrap(),
            ColorSpec::Ansi256(196)
        );
        assert_eq!(
            serde_json::from_str::<ColorSpec>("255").unwrap(),
            ColorSpec::Ansi256(255)
        );
        assert_eq!(
            serde_json::from_str::<ColorSpec>("\"ansi256:196\"").unwrap(),
            ColorSpec::Ansi256(196)
        );
        assert_eq!(
            serde_json::from_str::<ColorSpec>("\"ANSI256:42\"").unwrap(),
            ColorSpec::Ansi256(42)
        );
        assert_eq!(
            serde_json::to_string(&ColorSpec::Ansi256(196)).unwrap(),
            "196"
        );

        let rgb: ColorSpec = serde_json::from_str("\"#1E1e2E\"").unwrap();
        assert_eq!(
            rgb,
            ColorSpec::Rgb {
                r: 0x1e,
                g: 0x1e,
                b: 0x2e,
            }
        );
        assert_eq!(serde_json::to_string(&rgb).unwrap(), "\"#1e1e2e\"");
    }

    #[test]
    fn color_spec_rejects_malformed_encodings() {
        let invalid = [
            "\"#zzzzzz\"",
            "\"#fff\"",
            "\"#1234567\"",
            "\"#+12345\"",
            "\"unknown_color\"",
            "\"ansi256:\"",
            "\"ansi256:256\"",
            "\"ansi256:-1\"",
            "\"ansi256:+5\"",
            "-1",
            "256",
            "1.5",
            "true",
        ];

        for raw in invalid {
            let result = serde_json::from_str::<ColorSpec>(raw);
            assert!(result.is_err(), "expected error for color {raw}");
        }
    }

    #[test]
    fn padding_spec_uniform_and_asymmetric_codecs() {
        let uniform: PaddingSpec = serde_json::from_str("1").unwrap();
        assert_eq!(uniform, PaddingSpec::uniform(1));
        assert_eq!(serde_json::to_string(&uniform).unwrap(), "1");

        let symmetric_obj: PaddingSpec = serde_json::from_str(r#"{"left":2,"right":2}"#).unwrap();
        assert_eq!(symmetric_obj, PaddingSpec::uniform(2));
        assert_eq!(serde_json::to_string(&symmetric_obj).unwrap(), "2");

        let asymmetric: PaddingSpec = serde_json::from_str(r#"{"left":2,"right":0}"#).unwrap();
        assert_eq!(asymmetric, PaddingSpec::new(2, 0));
        assert_eq!(
            serde_json::to_string(&asymmetric).unwrap(),
            r#"{"left":2,"right":0}"#
        );

        let invalid = [
            "-1",
            "256",
            "\"1\"",
            r#"{"left":1}"#,
            r#"{"left":1,"right":2,"top":3}"#,
            r#"{"left":300,"right":0}"#,
        ];
        for raw in invalid {
            assert!(
                serde_json::from_str::<PaddingSpec>(raw).is_err(),
                "expected error for padding {raw}"
            );
        }
    }

    #[test]
    fn enums_serialize_in_expected_snake_case() {
        assert_eq!(
            serde_json::to_string(&ColorLevel::Auto).unwrap(),
            "\"auto\""
        );
        assert_eq!(
            serde_json::to_string(&ColorLevel::None).unwrap(),
            "\"none\""
        );
        assert_eq!(
            serde_json::to_string(&ColorLevel::Basic16).unwrap(),
            "\"basic16\""
        );
        assert_eq!(
            serde_json::to_string(&ColorLevel::Ansi256).unwrap(),
            "\"ansi256\""
        );
        assert_eq!(
            serde_json::to_string(&ColorLevel::Truecolor).unwrap(),
            "\"truecolor\""
        );

        assert_eq!(serde_json::to_string(&MergeMode::Off).unwrap(), "\"off\"");
        assert_eq!(
            serde_json::to_string(&MergeMode::Merge).unwrap(),
            "\"merge\""
        );
        assert_eq!(
            serde_json::to_string(&MergeMode::MergeNoPadding).unwrap(),
            "\"merge_no_padding\""
        );

        let conditions = [
            (HideCondition::Zero, "\"zero\""),
            (HideCondition::NoVcs, "\"no_vcs\""),
            (HideCondition::NoData, "\"no_data\""),
            (HideCondition::Empty, "\"empty\""),
            (HideCondition::DefaultValue, "\"default_value\""),
            (HideCondition::Idle, "\"idle\""),
            (HideCondition::MergeTargetHidden, "\"merge_target_hidden\""),
        ];
        for (cond, json_str) in conditions {
            assert_eq!(serde_json::to_string(&cond).unwrap(), json_str);
            assert_eq!(
                serde_json::from_str::<HideCondition>(json_str).unwrap(),
                cond
            );
        }

        let default_nf: NumberFormatConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(
            default_nf,
            NumberFormatConfig {
                mode: NumberFormatMode::Compact,
                decimals: None,
            }
        );
        assert_eq!(
            serde_json::to_string(&default_nf).unwrap(),
            r#"{"mode":"compact"}"#
        );

        let precise_nf = NumberFormatConfig {
            mode: NumberFormatMode::Precise,
            decimals: Some(3),
        };
        assert_eq!(
            serde_json::to_string(&precise_nf).unwrap(),
            r#"{"mode":"precise","decimals":3}"#
        );
        assert_eq!(
            serde_json::from_str::<NumberFormatConfig>(r#"{"mode":"whole","decimals":0}"#).unwrap(),
            NumberFormatConfig {
                mode: NumberFormatMode::Whole,
                decimals: Some(0),
            }
        );
    }

    #[test]
    fn full_v1_config_round_trip_and_json_naming() {
        let mut custom_options = BTreeMap::new();
        custom_options.insert("show_dirty".to_owned(), json!(true));
        custom_options.insert("branch_max_len".to_owned(), json!(24));

        let config = Config {
            schema_version: CURRENT_SCHEMA_VERSION,
            lines: vec![
                LineConfig {
                    widgets: vec![
                        WidgetInstance {
                            id: Some("w-agent".to_owned()),
                            widget_type: widget_ids::AGENT_STATE.to_owned(),
                            fg: Some(ColorSpec::Basic(BasicColor::BrightCyan)),
                            bg: Some(ColorSpec::Rgb {
                                r: 0x1e,
                                g: 0x1e,
                                b: 0x2e,
                            }),
                            bold: Some(true),
                            dim: Some(false),
                            dim_parens: Some(true),
                            raw: Some(false),
                            label: None,
                            start_cap: Some("\u{e0b6}".to_owned()),
                            end_cap: Some("\u{e0b4}".to_owned()),
                            separator: Some("".to_owned()),
                            start_cap_fg: Some(ColorSpec::Basic(BasicColor::Cyan)),
                            end_cap_fg: Some(ColorSpec::Ansi256(208)),
                            merge: Some(MergeMode::Merge),
                            number_format: Some(NumberFormatConfig {
                                mode: NumberFormatMode::Precise,
                                decimals: Some(2),
                            }),
                            hide_when: vec![HideCondition::Idle, HideCondition::NoData],
                            priority: Some(1),
                            options: custom_options,
                            extra: BTreeMap::new(),
                        },
                        WidgetInstance::new(widget_ids::FLEX_SPACER),
                        WidgetInstance::new(widget_ids::GIT_STATUS)
                            .with_hide_when(vec![HideCondition::NoVcs, HideCondition::Empty]),
                    ],
                    extra: BTreeMap::new(),
                },
                LineConfig {
                    widgets: vec![WidgetInstance {
                        fg: Some(ColorSpec::Ansi256(196)),
                        merge: Some(MergeMode::MergeNoPadding),
                        number_format: Some(NumberFormatConfig {
                            mode: NumberFormatMode::Whole,
                            decimals: None,
                        }),
                        hide_when: vec![HideCondition::MergeTargetHidden],
                        ..WidgetInstance::new(widget_ids::COST)
                    }],
                    extra: BTreeMap::new(),
                },
            ],
            title: TitleConfig {
                widgets: vec![
                    WidgetInstance::new(widget_ids::CWD),
                    WidgetInstance::new(widget_ids::MODEL),
                ],
                separator: Some(" :: ".to_owned()),
                max_length: Some(100),
                extra: BTreeMap::new(),
            },
            globals: GlobalConfig {
                default_padding: PaddingSpec::new(2, 0),
                default_separator: Some(" | ".to_owned()),
                inherit_colors: true,
                global_bold: true,
                minimalist: false,
                fg: Some(ColorSpec::Basic(BasicColor::White)),
                bg: Some(ColorSpec::Ansi256(235)),
                color_level: ColorLevel::Truecolor,
                number_format: NumberFormatConfig {
                    mode: NumberFormatMode::Compact,
                    decimals: Some(1),
                },
                nerd_font: NerdFontMode::On,
                use_theme_bg: true,
                palette: Some(ThemePalette {
                    fg: Some(ColorSpec::Rgb {
                        r: 0xcd,
                        g: 0xd6,
                        b: 0xf4,
                    }),
                    bg: Some(ColorSpec::Rgb {
                        r: 0x1e,
                        g: 0x1e,
                        b: 0x2e,
                    }),
                    surface: Some(ColorSpec::Rgb {
                        r: 0x31,
                        g: 0x32,
                        b: 0x44,
                    }),
                    surface_alt: Some(ColorSpec::Rgb {
                        r: 0x45,
                        g: 0x47,
                        b: 0x5a,
                    }),
                    muted: Some(ColorSpec::Ansi256(245)),
                    separator: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
                    info: Some(ColorSpec::Basic(BasicColor::BrightCyan)),
                    success: Some(ColorSpec::Basic(BasicColor::BrightGreen)),
                    warning: Some(ColorSpec::Basic(BasicColor::BrightYellow)),
                    critical: Some(ColorSpec::Basic(BasicColor::BrightRed)),
                    categories: BTreeMap::from([(
                        "git_vcs".to_owned(),
                        ColorSpec::Basic(BasicColor::Green),
                    )]),
                    widgets: BTreeMap::from([(
                        widget_ids::MODEL.to_owned(),
                        ColorSpec::Basic(BasicColor::Magenta),
                    )]),
                }),
                start_cap: Some("[".to_owned()),
                end_cap: Some("]".to_owned()),
                start_cap_fg: Some(ColorSpec::Basic(BasicColor::BrightCyan)),
                end_cap_fg: Some(ColorSpec::Rgb {
                    r: 0xaa,
                    g: 0xbb,
                    b: 0xcc,
                }),
                center_mode: CenterMode::Mirror,
                capsule_fill: CapsuleFillMode::On,
                cap_join: CapJoinMode::Chained,
                extra: BTreeMap::new(),
            },
            extra: BTreeMap::new(),
        };

        let value = serde_json::to_value(&config).unwrap();
        assert_eq!(value.get("schemaVersion"), Some(&json!(1)));
        assert!(value.get("schema_version").is_none());
        assert_eq!(
            value["lines"][0]["widgets"][0]["type"],
            json!("agent_state")
        );
        assert!(value["lines"][0]["widgets"][0].get("widget_type").is_none());
        assert_eq!(
            value["globals"]["default_padding"],
            json!({"left": 2, "right": 0})
        );

        let round_tripped: Config = serde_json::from_value(value).unwrap();
        assert_eq!(round_tripped, config);
    }

    #[test]
    fn empty_and_partial_json_fill_defaults_and_preserve_explicit_empty_or_none() {
        let from_empty: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(from_empty, Config::default());

        let partial: Config = serde_json::from_str(
            r#"{
                "globals": {
                    "minimalist": true
                }
            }"#,
        )
        .unwrap();
        assert_eq!(partial.schema_version, 1);
        assert_eq!(partial.lines, Config::default().lines);
        assert_eq!(partial.title, Config::default().title);
        assert!(partial.globals.minimalist);
        assert_eq!(partial.globals.default_padding, PaddingSpec::uniform(1));
        assert_eq!(partial.globals.default_separator.as_deref(), Some(" | "));

        // Explicitly empty lines and explicitly null title/global option fields must round-trip.
        let explicit_empty = Config {
            lines: Vec::new(),
            title: TitleConfig {
                widgets: Vec::new(),
                separator: None,
                max_length: None,
                extra: BTreeMap::new(),
            },
            globals: GlobalConfig {
                default_separator: None,
                ..GlobalConfig::default()
            },
            ..Config::default()
        };
        let json_str = serde_json::to_string(&explicit_empty).unwrap();
        let parsed: Config = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed, explicit_empty);
    }

    #[test]
    fn unknown_future_widget_type_and_v2_extra_fields_round_trip_losslessly() {
        let raw_v2_json = json!({
            "schemaVersion": 1,
            "powerline": { "enabled": true, "separator": ">" },
            "lines": [
                {
                    "gradient": { "from": "#ff00aa", "to": "#00aaff" },
                    "widgets": [
                        {
                            "type": "custom_command",
                            "options": {
                                "command": "uptime",
                                "interval_ms": 5000
                            },
                            "gradient_stops": ["#112233", "#445566"]
                        }
                    ]
                }
            ],
            "title": {
                "widgets": [{ "type": "cwd" }],
                "separator": " - ",
                "max_length": 64,
                "custom_flag": true
            },
            "globals": {
                "v2_theme": "tokyo_night"
            }
        });

        let parsed: Config = serde_json::from_value(raw_v2_json.clone()).unwrap();
        assert_eq!(
            parsed.extra.get("powerline"),
            Some(&json!({ "enabled": true, "separator": ">" }))
        );
        assert_eq!(
            parsed.lines[0].extra.get("gradient"),
            Some(&json!({ "from": "#ff00aa", "to": "#00aaff" }))
        );
        assert_eq!(parsed.lines[0].widgets[0].widget_type, "custom_command");
        assert_eq!(
            parsed.lines[0].widgets[0].options.get("command"),
            Some(&json!("uptime"))
        );
        assert_eq!(
            parsed.lines[0].widgets[0].extra.get("gradient_stops"),
            Some(&json!(["#112233", "#445566"]))
        );
        assert_eq!(parsed.title.extra.get("custom_flag"), Some(&json!(true)));
        assert_eq!(
            parsed.globals.extra.get("v2_theme"),
            Some(&json!("tokyo_night"))
        );

        let reserialized = serde_json::to_value(&parsed).unwrap();
        assert_eq!(reserialized["powerline"], raw_v2_json["powerline"]);
        assert_eq!(
            reserialized["lines"][0]["gradient"],
            raw_v2_json["lines"][0]["gradient"]
        );
        assert_eq!(
            reserialized["lines"][0]["widgets"][0]["type"],
            json!("custom_command")
        );
        assert_eq!(
            reserialized["lines"][0]["widgets"][0]["options"],
            raw_v2_json["lines"][0]["widgets"][0]["options"]
        );
        assert_eq!(
            reserialized["lines"][0]["widgets"][0]["gradient_stops"],
            raw_v2_json["lines"][0]["widgets"][0]["gradient_stops"]
        );
        assert_eq!(reserialized["title"]["custom_flag"], json!(true));
        assert_eq!(reserialized["globals"]["v2_theme"], json!("tokyo_night"));
    }

    #[test]
    fn default_config_uses_canonical_widget_ids_and_is_ascii_safe() {
        let cfg = Config::default();
        assert_eq!(cfg.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(cfg.lines.len(), 1);
        assert!(!cfg.lines[0].widgets.is_empty());
        assert!(
            cfg.lines[0]
                .widgets
                .iter()
                .any(|w| w.widget_type == widget_ids::FLEX_SPACER)
        );

        for widget in &cfg.lines[0].widgets {
            assert!(
                widget_ids::is_canonical(&widget.widget_type),
                "non-canonical default line widget: {}",
                widget.widget_type
            );
        }

        assert!(!cfg.title.widgets.is_empty());
        for widget in &cfg.title.widgets {
            assert!(
                widget_ids::is_canonical(&widget.widget_type),
                "non-canonical default title widget: {}",
                widget.widget_type
            );
        }

        assert!(cfg.globals.default_separator.as_deref().unwrap().is_ascii());
        assert!(cfg.title.separator.as_deref().unwrap().is_ascii());

        let json_str = serde_json::to_string_pretty(&cfg).unwrap();
        let decoded: Config = serde_json::from_str(&json_str).unwrap();
        assert_eq!(decoded, cfg);
    }

    #[test]
    fn widget_instance_label_serialization_builder_and_v1_compatibility() {
        let none_widget = WidgetInstance::new(widget_ids::MODEL);
        let none_json = serde_json::to_value(&none_widget).unwrap();
        assert!(none_json.get("label").is_none());
        let none_round_trip: WidgetInstance = serde_json::from_value(none_json).unwrap();
        assert_eq!(none_round_trip.label, None);

        let empty_widget = WidgetInstance::new(widget_ids::MODEL).with_label("");
        let empty_json = serde_json::to_value(&empty_widget).unwrap();
        assert_eq!(empty_json.get("label"), Some(&json!("")));
        let empty_round_trip: WidgetInstance = serde_json::from_value(empty_json).unwrap();
        assert_eq!(empty_round_trip.label.as_deref(), Some(""));

        let mut custom_widget = WidgetInstance::new(widget_ids::QUOTA).with_label("5h");
        custom_widget
            .extra
            .insert("future_flag".to_owned(), json!(true));
        let custom_json = serde_json::to_value(&custom_widget).unwrap();
        assert_eq!(custom_json.get("label"), Some(&json!("5h")));
        assert_eq!(custom_json.get("future_flag"), Some(&json!(true)));
        let custom_round_trip: WidgetInstance = serde_json::from_value(custom_json).unwrap();
        assert_eq!(custom_round_trip, custom_widget);

        let legacy_v1_json = json!({
            "schemaVersion": 1,
            "lines": [
                {
                    "widgets": [
                        {
                            "type": "session_clock",
                            "options": {
                                "label": "elapsed"
                            },
                            "future_widget_field": { "nested": 1 }
                        }
                    ]
                }
            ]
        });
        let legacy_cfg: Config = serde_json::from_value(legacy_v1_json).unwrap();
        let legacy_widget = &legacy_cfg.lines[0].widgets[0];
        assert_eq!(legacy_widget.label, None);
        assert_eq!(legacy_widget.options.get("label"), Some(&json!("elapsed")));
        assert_eq!(
            legacy_widget.extra.get("future_widget_field"),
            Some(&json!({ "nested": 1 }))
        );
    }

    #[test]
    fn nerd_font_mode_and_theme_palette_defaults_serialization_and_validation() {
        assert_eq!(NerdFontMode::default(), NerdFontMode::Auto);
        for (mode, expected) in [
            (NerdFontMode::Auto, "\"auto\""),
            (NerdFontMode::On, "\"on\""),
            (NerdFontMode::Off, "\"off\""),
        ] {
            assert_eq!(serde_json::to_string(&mode).unwrap(), expected);
            assert_eq!(
                serde_json::from_str::<NerdFontMode>(expected).unwrap(),
                mode
            );
        }
        assert!(serde_json::from_str::<NerdFontMode>("\"always\"").is_err());

        let empty_palette = ThemePalette::default();
        assert!(empty_palette.is_empty());
        assert_eq!(serde_json::to_string(&empty_palette).unwrap(), "{}");
        assert_eq!(
            serde_json::from_str::<ThemePalette>("{}").unwrap(),
            empty_palette
        );

        let mut palette = ThemePalette {
            fg: Some(ColorSpec::Basic(BasicColor::White)),
            ..ThemePalette::default()
        };
        assert!(!palette.is_empty());
        palette
            .categories
            .insert("model_context".to_owned(), ColorSpec::Ansi256(75));
        palette.widgets.insert(
            widget_ids::COST.to_owned(),
            ColorSpec::Basic(BasicColor::Yellow),
        );
        let palette_val = serde_json::to_value(&palette).unwrap();
        assert!(palette_val.get("bg").is_none());
        assert_eq!(
            serde_json::from_value::<ThemePalette>(palette_val).unwrap(),
            palette
        );

        // Invalid ColorSpec entries anywhere inside ThemePalette must fail cleanly.
        let invalid_palettes = [
            r#"{"fg": "not_a_color"}"#,
            r##"{"critical": "#123"}"##,
            r#"{"categories": {"git_vcs": 256}}"#,
            r##"{"widgets": {"model": "#zzzzzz"}}"##,
        ];
        for raw in invalid_palettes {
            assert!(
                serde_json::from_str::<ThemePalette>(raw).is_err(),
                "expected invalid ColorSpec error for {raw}"
            );
        }

        // Default Config omits globals.palette while legacy v1 JSON populates schema defaults.
        let default_val = serde_json::to_value(Config::default()).unwrap();
        assert!(default_val["globals"].get("palette").is_none());
        assert_eq!(default_val["globals"]["nerd_font"], json!("auto"));
        assert_eq!(default_val["globals"]["use_theme_bg"], json!(false));

        let legacy_cfg: Config = serde_json::from_value(json!({
            "schemaVersion": 1,
            "globals": {
                "minimalist": true
            }
        }))
        .unwrap();
        assert_eq!(legacy_cfg.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(legacy_cfg.globals.palette, None);
        assert!(!legacy_cfg.globals.use_theme_bg);
        assert_eq!(legacy_cfg.globals.nerd_font, NerdFontMode::Auto);
    }

    #[test]
    fn center_mode_serde_string_bool_compat_and_validation() {
        assert_eq!(CenterMode::default(), CenterMode::Off);
        assert!(CenterMode::Off.is_off());
        assert!(!CenterMode::Literal.is_off());
        assert!(!CenterMode::Mirror.is_off());

        for (mode, expected) in [
            (CenterMode::Off, "\"off\""),
            (CenterMode::Literal, "\"literal\""),
            (CenterMode::Mirror, "\"mirror\""),
        ] {
            assert_eq!(serde_json::to_string(&mode).unwrap(), expected);
            assert_eq!(serde_json::from_str::<CenterMode>(expected).unwrap(), mode);
            assert_eq!(format!("\"{}\"", mode.as_str()), expected);
        }

        // Boolean backward/ergonomic compatibility.
        assert_eq!(
            serde_json::from_str::<CenterMode>("false").unwrap(),
            CenterMode::Off
        );
        assert_eq!(
            serde_json::from_str::<CenterMode>("true").unwrap(),
            CenterMode::Literal
        );

        // Invalid strings and non-string/non-bool JSON types must be rejected cleanly.
        for raw in [
            "\"invalid\"",
            "\"OFF\"",
            "\"on\"",
            "\"swap\"",
            "0",
            "1",
            "null",
            "[]",
            "{}",
        ] {
            assert!(
                serde_json::from_str::<CenterMode>(raw).is_err(),
                "expected error for CenterMode {raw}"
            );
        }
    }

    #[test]
    fn caps_separators_and_center_mode_legacy_defaults_suppression_and_builders() {
        // Default Config omits all cap fields and center_mode when unset / Off.
        let default_val = serde_json::to_value(Config::default()).unwrap();
        let default_globals = default_val["globals"].as_object().unwrap();
        for key in [
            "start_cap",
            "end_cap",
            "start_cap_fg",
            "end_cap_fg",
            "center_mode",
        ] {
            assert!(
                !default_globals.contains_key(key),
                "default globals must omit {key}"
            );
        }

        // Legacy schemaVersion: 1 JSON deserializes with defaults and preserves extra.
        let legacy_json = json!({
            "schemaVersion": 1,
            "extra_root": "keep",
            "globals": {
                "minimalist": true
            },
            "lines": [
                {
                    "widgets": [
                        { "type": "model" }
                    ]
                }
            ]
        });
        let legacy_cfg: Config = serde_json::from_value(legacy_json).unwrap();
        assert_eq!(legacy_cfg.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(legacy_cfg.globals.center_mode, CenterMode::Off);
        assert_eq!(legacy_cfg.globals.start_cap, None);
        assert_eq!(legacy_cfg.globals.end_cap, None);
        assert_eq!(legacy_cfg.globals.start_cap_fg, None);
        assert_eq!(legacy_cfg.globals.end_cap_fg, None);
        assert_eq!(legacy_cfg.extra.get("extra_root"), Some(&json!("keep")));
        let legacy_widget = &legacy_cfg.lines[0].widgets[0];
        assert_eq!(legacy_widget.start_cap, None);
        assert_eq!(legacy_widget.end_cap, None);
        assert_eq!(legacy_widget.separator, None);
        assert_eq!(legacy_widget.start_cap_fg, None);
        assert_eq!(legacy_widget.end_cap_fg, None);

        // JSON boolean center_mode: true deserializes as Literal and serializes as "literal".
        let bool_cfg: Config = serde_json::from_value(json!({
            "schemaVersion": 1,
            "globals": { "center_mode": true }
        }))
        .unwrap();
        assert_eq!(bool_cfg.globals.center_mode, CenterMode::Literal);
        assert_eq!(
            serde_json::to_value(&bool_cfg).unwrap()["globals"]["center_mode"],
            json!("literal")
        );

        // Re-serialization of None widget omits all optional cap/separator keys.
        let bare = WidgetInstance::new(widget_ids::CWD);
        let bare_val = serde_json::to_value(&bare).unwrap();
        let bare_obj = bare_val.as_object().unwrap();
        for key in [
            "start_cap",
            "end_cap",
            "separator",
            "start_cap_fg",
            "end_cap_fg",
        ] {
            assert!(
                !bare_obj.contains_key(key),
                "bare WidgetInstance must omit {key}"
            );
        }

        // Some("") suppression round-trips verbatim.
        let suppressed = WidgetInstance::new(widget_ids::CWD)
            .with_start_cap("")
            .with_end_cap("")
            .with_separator("");
        let suppressed_val = serde_json::to_value(&suppressed).unwrap();
        assert_eq!(suppressed_val["start_cap"], json!(""));
        assert_eq!(suppressed_val["end_cap"], json!(""));
        assert_eq!(suppressed_val["separator"], json!(""));
        assert_eq!(
            serde_json::from_value::<WidgetInstance>(suppressed_val).unwrap(),
            suppressed
        );

        // Custom symbols and cap fg builders round-trip cleanly.
        let custom = WidgetInstance::new(widget_ids::MODEL)
            .with_start_cap("\u{e0b6}")
            .with_end_cap("\u{e0b4}")
            .with_separator(" · ")
            .with_start_cap_fg(ColorSpec::Rgb {
                r: 0x11,
                g: 0x22,
                b: 0x33,
            })
            .with_end_cap_fg(ColorSpec::Basic(BasicColor::BrightMagenta));
        let custom_val = serde_json::to_value(&custom).unwrap();
        assert_eq!(custom_val["start_cap"], json!("\u{e0b6}"));
        assert_eq!(custom_val["end_cap"], json!("\u{e0b4}"));
        assert_eq!(custom_val["separator"], json!(" · "));
        assert_eq!(custom_val["start_cap_fg"], json!("#112233"));
        assert_eq!(custom_val["end_cap_fg"], json!("bright_magenta"));
        assert_eq!(
            serde_json::from_value::<WidgetInstance>(custom_val).unwrap(),
            custom
        );

        // Invalid cap color fails deserialization cleanly.
        assert!(
            serde_json::from_value::<GlobalConfig>(json!({ "start_cap_fg": "nope" })).is_err()
        );
        assert!(
            serde_json::from_value::<WidgetInstance>(json!({
                "type": "model",
                "end_cap_fg": 999
            }))
            .is_err()
        );
    }

    #[test]
    fn capsule_fill_cap_join_and_surface_tokens_round_trip_and_omit_defaults() {
        assert_eq!(CapsuleFillMode::default(), CapsuleFillMode::Auto);
        assert!(CapsuleFillMode::Auto.is_auto());
        assert!(!CapsuleFillMode::On.is_auto());
        assert!(!CapsuleFillMode::Off.is_auto());
        for (mode, expected) in [
            (CapsuleFillMode::Auto, "\"auto\""),
            (CapsuleFillMode::On, "\"on\""),
            (CapsuleFillMode::Off, "\"off\""),
        ] {
            assert_eq!(serde_json::to_string(&mode).unwrap(), expected);
            assert_eq!(
                serde_json::from_str::<CapsuleFillMode>(expected).unwrap(),
                mode
            );
            assert_eq!(format!("\"{}\"", mode.as_str()), expected);
        }
        assert!(serde_json::from_str::<CapsuleFillMode>("\"always\"").is_err());

        assert_eq!(CapJoinMode::default(), CapJoinMode::Standalone);
        assert!(CapJoinMode::Standalone.is_standalone());
        assert!(!CapJoinMode::Chained.is_standalone());
        for (mode, expected) in [
            (CapJoinMode::Standalone, "\"standalone\""),
            (CapJoinMode::Chained, "\"chained\""),
        ] {
            assert_eq!(serde_json::to_string(&mode).unwrap(), expected);
            assert_eq!(
                serde_json::from_str::<CapJoinMode>(expected).unwrap(),
                mode
            );
            assert_eq!(format!("\"{}\"", mode.as_str()), expected);
        }
        assert!(serde_json::from_str::<CapJoinMode>("\"merged\"").is_err());

        // Default Config omits capsule_fill and cap_join.
        let default_val = serde_json::to_value(Config::default()).unwrap();
        let default_globals = default_val["globals"].as_object().unwrap();
        assert!(!default_globals.contains_key("capsule_fill"));
        assert!(!default_globals.contains_key("cap_join"));

        // Legacy schemaVersion: 1 JSON deserializes to defaults.
        let legacy: Config = serde_json::from_value(json!({
            "schemaVersion": 1,
            "globals": {
                "palette": { "fg": "#dcd7ba", "bg": "#1f1f28" }
            }
        }))
        .unwrap();
        assert_eq!(legacy.globals.capsule_fill, CapsuleFillMode::Auto);
        assert_eq!(legacy.globals.cap_join, CapJoinMode::Standalone);
        let legacy_palette = legacy.globals.palette.as_ref().unwrap();
        assert_eq!(legacy_palette.surface, None);
        assert_eq!(legacy_palette.surface_alt, None);

        // ThemePalette::is_empty() accounts for surface and surface_alt.
        let surface_only = ThemePalette {
            surface: Some(ColorSpec::Rgb {
                r: 0x2a,
                g: 0x2a,
                b: 0x37,
            }),
            ..ThemePalette::default()
        };
        assert!(!surface_only.is_empty());
        let surface_alt_only = ThemePalette {
            surface_alt: Some(ColorSpec::Rgb {
                r: 0x36,
                g: 0x36,
                b: 0x46,
            }),
            ..ThemePalette::default()
        };
        assert!(!surface_alt_only.is_empty());

        // Invalid surface colors fail cleanly.
        assert!(serde_json::from_str::<ThemePalette>(r#"{"surface":"bad"}"#).is_err());
        assert!(serde_json::from_str::<ThemePalette>(r#"{"surface_alt":999}"#).is_err());
    }
}
