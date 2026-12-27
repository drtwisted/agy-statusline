//! Reusable Option A rounded Symbol Picker modal state machine, curated symbol catalogs,
//! and uniform-grid Ratatui renderer with exact mouse hit-testing.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::config::{CapJoinMode, Config, GlobalConfig};
use crate::render::{display_width_plain, mirror_cap_str, truncate_to_width};
use crate::tui::app::WorkbenchApp;
use crate::tui::color_picker::compute_picker_modal_rect;
use crate::tui::icons::TuiIcons;
use crate::tui::style::{
    action_button_slot_spans, action_pill_span, rounded_block, soft_pill_spans,
    soft_pill_spans_on_bg, soft_pill_width,
};

/// Side of a widget or global cap edited by the Symbol Picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CapSide {
    /// Leading (`start_cap`) cap glyph.
    Start,
    /// Trailing (`end_cap`) cap glyph.
    End,
}

/// How a single chosen glyph in the Symbol Picker is applied to `GlobalCap` targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SymbolApplyMode {
    /// Apply only to the opened edge (`start_cap` or `end_cap`).
    #[default]
    ThisEdge,
    /// Apply `(sym, mirror_cap_str(sym))` (or reversed for `CapSide::End`) with `Standalone` join.
    MirrorPair,
    /// Apply `(sym, sym)` with `Standalone` join.
    CutoutBoth,
    /// Set `start_cap = None`, `end_cap = Some(sym)`, and `cap_join = CapJoinMode::Chained`.
    Chained,
}

impl SymbolApplyMode {
    /// Ordered apply modes rendered in the Symbol Picker toggle bar.
    pub const ALL: [Self; 4] = [
        Self::ThisEdge,
        Self::MirrorPair,
        Self::CutoutBoth,
        Self::Chained,
    ];

    /// Full pill label used when horizontal space permits.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ThisEdge => "This Edge",
            Self::MirrorPair => "Mirror Pair",
            Self::CutoutBoth => "Cutout Both",
            Self::Chained => "Chained",
        }
    }

    /// Compact pill label used on narrow viewports (`< 56` cols).
    #[must_use]
    pub const fn compact_label(self) -> &'static str {
        match self {
            Self::ThisEdge => "Edge",
            Self::MirrorPair => "Mirror",
            Self::CutoutBoth => "Cutout",
            Self::Chained => "Chain",
        }
    }

    /// Cycles forward through [`Self::ALL`].
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::ThisEdge => Self::MirrorPair,
            Self::MirrorPair => Self::CutoutBoth,
            Self::CutoutBoth => Self::Chained,
            Self::Chained => Self::ThisEdge,
        }
    }

    /// Cycles backward through [`Self::ALL`].
    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            Self::ThisEdge => Self::Chained,
            Self::MirrorPair => Self::ThisEdge,
            Self::CutoutBoth => Self::MirrorPair,
            Self::Chained => Self::CutoutBoth,
        }
    }
}

/// Applies a staged global cap value onto `globals` according to `side` and `mode`.
///
/// Shared by both `WorkbenchApp::effective_preview_config()` and `apply_symbol_picker()` so
/// live staged previews and committed single-undo edits can never diverge.
pub fn apply_global_cap_with_mode(
    globals: &mut GlobalConfig,
    side: CapSide,
    staged: Option<String>,
    mode: SymbolApplyMode,
) {
    match mode {
        SymbolApplyMode::ThisEdge => match side {
            CapSide::Start => globals.start_cap = staged,
            CapSide::End => globals.end_cap = staged,
        },
        SymbolApplyMode::MirrorPair => match staged {
            Some(sym) if !sym.is_empty() => {
                let mirrored = mirror_cap_str(&sym);
                match side {
                    CapSide::Start => {
                        globals.start_cap = Some(sym);
                        globals.end_cap = Some(mirrored);
                    }
                    CapSide::End => {
                        globals.start_cap = Some(mirrored);
                        globals.end_cap = Some(sym);
                    }
                }
                globals.cap_join = CapJoinMode::Standalone;
            }
            _ => {
                globals.start_cap = None;
                globals.end_cap = None;
            }
        },
        SymbolApplyMode::CutoutBoth => match staged {
            Some(sym) if !sym.is_empty() => {
                globals.start_cap = Some(sym.clone());
                globals.end_cap = Some(sym);
                globals.cap_join = CapJoinMode::Standalone;
            }
            _ => {
                globals.start_cap = None;
                globals.end_cap = None;
            }
        },
        SymbolApplyMode::Chained => match staged {
            Some(sym) if !sym.is_empty() => {
                globals.start_cap = None;
                globals.end_cap = Some(sym);
                globals.cap_join = CapJoinMode::Chained;
            }
            _ => {
                globals.start_cap = None;
                globals.end_cap = None;
                globals.cap_join = CapJoinMode::Standalone;
            }
        },
    }
}

/// Target symbol field currently being edited by the Symbol Picker modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolPickerTarget {
    /// Widget option key in `WidgetInstance.options` (e.g., `"icon"`, `"symbol"`, `"text"`).
    InspectorOptionGlyph {
        /// Option key inside `WidgetInstance.options`.
        key: String,
        /// Human-readable modal header title.
        label: String,
        /// Whether `( Default )` is meaningful for this option.
        allows_default: bool,
    },
    /// Per-widget `start_cap` or `end_cap` (`None` = inherit global, `Some("")` = suppress).
    InspectorWidgetCap {
        /// Which cap side to edit.
        side: CapSide,
        /// Human-readable modal header title.
        title: String,
    },
    /// Per-widget `separator` (`None` = inherit global, `Some("")` = suppress).
    InspectorWidgetSeparator {
        /// Human-readable modal header title.
        title: String,
    },
    /// Global `config.globals.start_cap` or `config.globals.end_cap` (`None` = unset).
    GlobalCap {
        /// Which global cap side to edit.
        side: CapSide,
        /// Human-readable modal header title.
        title: String,
    },
    /// Global `config.globals.default_separator` (`None` = none/off).
    GlobalDefaultSeparator {
        /// Human-readable modal header title.
        title: String,
    },
}

impl SymbolPickerTarget {
    /// Returns the human-readable modal header title for this target.
    #[must_use]
    pub fn title(&self) -> &str {
        match self {
            Self::InspectorOptionGlyph { label, .. } => label.as_str(),
            Self::InspectorWidgetCap { title, .. }
            | Self::InspectorWidgetSeparator { title }
            | Self::GlobalCap { title, .. }
            | Self::GlobalDefaultSeparator { title } => title.as_str(),
        }
    }

    /// Returns whether `( Default )` is enabled for this target.
    #[must_use]
    pub const fn allows_default(&self) -> bool {
        match self {
            Self::InspectorOptionGlyph { allows_default, .. } => *allows_default,
            Self::InspectorWidgetCap { .. }
            | Self::InspectorWidgetSeparator { .. }
            | Self::GlobalCap { .. }
            | Self::GlobalDefaultSeparator { .. } => true,
        }
    }

    /// Returns the staged value produced by activating `( Default )` for this target.
    #[must_use]
    pub fn default_value(&self) -> Option<String> {
        match self {
            Self::InspectorOptionGlyph { .. }
            | Self::InspectorWidgetCap { .. }
            | Self::InspectorWidgetSeparator { .. }
            | Self::GlobalCap { .. } => None,
            Self::GlobalDefaultSeparator { .. } => Config::default().globals.default_separator,
        }
    }

    /// Returns the staged value produced by activating `( None )` for this target.
    #[must_use]
    pub fn none_value(&self) -> Option<String> {
        match self {
            Self::InspectorOptionGlyph { .. }
            | Self::InspectorWidgetCap { .. }
            | Self::InspectorWidgetSeparator { .. } => Some(String::new()),
            Self::GlobalCap { .. } | Self::GlobalDefaultSeparator { .. } => None,
        }
    }

    /// Normalizes a raw custom text buffer into the target's staged representation.
    #[must_use]
    pub fn normalize_custom_input(&self, raw: &str) -> Option<String> {
        match self {
            Self::GlobalCap { .. } | Self::GlobalDefaultSeparator { .. } => {
                if raw.is_empty() {
                    None
                } else {
                    Some(raw.to_owned())
                }
            }
            Self::InspectorOptionGlyph { .. }
            | Self::InspectorWidgetCap { .. }
            | Self::InspectorWidgetSeparator { .. } => Some(raw.to_owned()),
        }
    }
}

/// Categorized symbol tab inside the Symbol Picker modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SymbolPickerTab {
    /// Powerline/pill caps (when Nerd Font is active) and UTF-8/ASCII caps & separators.
    #[default]
    Caps,
    /// Curated 1-cell BMP PUA Nerd Font icons (hidden when Nerd Font is disabled).
    NerdFont,
    /// Curated terminal emojis rendered in uniform `display_width_plain`-aware cells.
    Emoji,
    /// PUA-free geometric, Unicode, and ASCII symbols.
    Symbols,
}

impl SymbolPickerTab {
    const TABS_NERD_ON: [Self; 4] = [Self::Caps, Self::NerdFont, Self::Emoji, Self::Symbols];
    const TABS_NERD_OFF: [Self; 3] = [Self::Caps, Self::Emoji, Self::Symbols];

    /// Returns the ordered visible tabs for the current Nerd Font availability.
    #[must_use]
    pub const fn visible_tabs(nerd_font: bool) -> &'static [Self] {
        if nerd_font {
            &Self::TABS_NERD_ON
        } else {
            &Self::TABS_NERD_OFF
        }
    }

    /// Standard tab label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Caps => "Caps",
            Self::NerdFont => "Nerd Font",
            Self::Emoji => "Emoji",
            Self::Symbols => "Symbols",
        }
    }

    /// Compact tab label used on narrow viewports.
    #[must_use]
    pub const fn compact_label(self) -> &'static str {
        match self {
            Self::Caps => "Caps",
            Self::NerdFont => "NF",
            Self::Emoji => "Emoji",
            Self::Symbols => "Sym",
        }
    }

    /// Cycles forward through visible tabs for `nerd_font`.
    #[must_use]
    pub fn next(self, nerd_font: bool) -> Self {
        let tabs = Self::visible_tabs(nerd_font);
        let idx = tabs.iter().position(|&t| t == self).unwrap_or(0);
        tabs[(idx + 1) % tabs.len()]
    }

    /// Cycles backward through visible tabs for `nerd_font`.
    #[must_use]
    pub fn prev(self, nerd_font: bool) -> Self {
        let tabs = Self::visible_tabs(nerd_font);
        let idx = tabs.iter().position(|&t| t == self).unwrap_or(0);
        tabs[(idx + tabs.len() - 1) % tabs.len()]
    }
}

/// Selects the smart default [`SymbolPickerTab`] for `target` and `nerd_font` availability.
#[must_use]
pub const fn initial_tab_for_target(
    target: &SymbolPickerTarget,
    nerd_font: bool,
) -> SymbolPickerTab {
    match target {
        SymbolPickerTarget::InspectorWidgetCap { .. }
        | SymbolPickerTarget::InspectorWidgetSeparator { .. }
        | SymbolPickerTarget::GlobalCap { .. }
        | SymbolPickerTarget::GlobalDefaultSeparator { .. } => SymbolPickerTab::Caps,
        SymbolPickerTarget::InspectorOptionGlyph { .. } => {
            if nerd_font {
                SymbolPickerTab::NerdFont
            } else {
                SymbolPickerTab::Emoji
            }
        }
    }
}

/// Returns `true` if `s` contains any BMP Private Use Area (`U+E000..=U+F8FF`) scalar.
#[must_use]
pub fn contains_bmp_pua(s: &str) -> bool {
    s.chars().any(|ch| matches!(ch, '\u{e000}'..='\u{f8ff}'))
}

/// Single curated symbol catalog item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolEntry {
    /// Concrete glyph or separator string inserted when selected.
    pub glyph: &'static str,
    /// Short human-readable name shown in the staged readout.
    pub name: &'static str,
    /// Space-separated ASCII search keywords.
    pub keywords: &'static str,
    /// Whether this entry requires Nerd Font PUA support.
    pub requires_nerd_font: bool,
}

impl SymbolEntry {
    fn matches_query(&self, query_lower: &str) -> bool {
        if query_lower.is_empty() {
            return true;
        }
        self.name.to_ascii_lowercase().contains(query_lower)
            || self.keywords.to_ascii_lowercase().contains(query_lower)
            || self.glyph.to_ascii_lowercase().contains(query_lower)
    }
}

const CAPS_CATALOG: &[SymbolEntry] = &[
    // Powerline / Nerd Font PUA caps (excluded when Nerd Font is Off).
    SymbolEntry {
        glyph: "\u{e0b6}",
        name: "Round Left Pill",
        keywords: "cap pill round left powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0b4}",
        name: "Round Right Pill",
        keywords: "cap pill round right powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0b0}",
        name: "Powerline Right",
        keywords: "cap arrow right powerline triangle",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0b2}",
        name: "Powerline Left",
        keywords: "cap arrow left powerline triangle",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0b1}",
        name: "Powerline Thin Right",
        keywords: "sep arrow right thin powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0b3}",
        name: "Powerline Thin Left",
        keywords: "sep arrow left thin powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0b8}",
        name: "Lower-Left Slant",
        keywords: "cap slant diagonal lower left powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0ba}",
        name: "Lower-Right Slant",
        keywords: "cap slant diagonal lower right powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0bc}",
        name: "Upper-Left Slant",
        keywords: "cap slant diagonal upper left powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0be}",
        name: "Upper-Right Slant",
        keywords: "cap slant diagonal upper right powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0c6}",
        name: "Pixelated Right",
        keywords: "cap pixel blocks right powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0c7}",
        name: "Pixelated Left",
        keywords: "cap pixel blocks left powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0ce}",
        name: "Lego Cap",
        keywords: "cap lego brick powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0d2}",
        name: "Trapezoid Left",
        keywords: "cap trapezoid left powerline",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e0d4}",
        name: "Trapezoid Right",
        keywords: "cap trapezoid right powerline",
        requires_nerd_font: true,
    },
    // Universal UTF-8 / ASCII caps & separators (always available).
    SymbolEntry {
        glyph: "(",
        name: "Left Paren",
        keywords: "cap paren round left ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: ")",
        name: "Right Paren",
        keywords: "cap paren round right ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "[",
        name: "Left Bracket",
        keywords: "cap bracket square left ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "]",
        name: "Right Bracket",
        keywords: "cap bracket square right ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "{",
        name: "Left Brace",
        keywords: "cap brace curly left ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "}",
        name: "Right Brace",
        keywords: "cap brace curly right ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2039}",
        name: "Single Angle Left",
        keywords: "cap chevron angle left",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{203a}",
        name: "Single Angle Right",
        keywords: "cap chevron angle right",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{00ab}",
        name: "Double Angle Left",
        keywords: "cap guillemet chevron left",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{00bb}",
        name: "Double Angle Right",
        keywords: "cap guillemet chevron right",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{258c}",
        name: "Left Half Block",
        keywords: "cap block bar left",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2590}",
        name: "Right Half Block",
        keywords: "cap block bar right",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2502}",
        name: "Box Vertical",
        keywords: "sep pipe vertical box",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{00b7}",
        name: "Middle Dot",
        keywords: "sep dot middle bullet",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2022}",
        name: "Bullet",
        keywords: "sep dot bullet",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "/",
        name: "Slash",
        keywords: "sep slash diagonal ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\\",
        name: "Backslash",
        keywords: "sep backslash diagonal ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "|",
        name: "Pipe",
        keywords: "sep pipe bar vertical ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: ":",
        name: "Colon",
        keywords: "sep colon ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "::",
        name: "Double Colon",
        keywords: "sep colon double ascii",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: " | ",
        name: "Spaced Pipe",
        keywords: "sep pipe bar default space",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: " \u{00b7} ",
        name: "Spaced Dot",
        keywords: "sep dot middle space",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: " / ",
        name: "Spaced Slash",
        keywords: "sep slash space",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: " \u{203a} ",
        name: "Spaced Chevron",
        keywords: "sep chevron arrow angle space",
        requires_nerd_font: false,
    },
];

const NERD_FONT_CATALOG: &[SymbolEntry] = &[
    SymbolEntry {
        glyph: "\u{f121}",
        name: "Code",
        keywords: "code dev brackets programming",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e725}",
        name: "Git Branch",
        keywords: "git branch vcs",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f07c}",
        name: "Folder Open",
        keywords: "folder dir directory path",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f017}",
        name: "Clock",
        keywords: "clock time duration timer",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f135}",
        name: "Rocket",
        keywords: "rocket launch fast speed",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f0e7}",
        name: "Bolt",
        keywords: "bolt lightning power fast",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f013}",
        name: "Gear",
        keywords: "gear settings config",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f058}",
        name: "Check Circle",
        keywords: "check ok success done",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f057}",
        name: "Times Circle",
        keywords: "error fail cross close",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f071}",
        name: "Warning",
        keywords: "warn alert triangle caution",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f120}",
        name: "Terminal",
        keywords: "terminal shell cli console",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f2db}",
        name: "Microchip",
        keywords: "cpu chip ai model processor",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f0a0}",
        name: "Disk",
        keywords: "disk memory storage drive",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f155}",
        name: "Dollar",
        keywords: "cost money price usd",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f0eb}",
        name: "Lightbulb",
        keywords: "idea tip hint thinking",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f023}",
        name: "Lock",
        keywords: "lock security private auth",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f0ac}",
        name: "Globe",
        keywords: "globe web network internet",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f080}",
        name: "Bar Chart",
        keywords: "chart metrics stats usage",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f005}",
        name: "Star",
        keywords: "star favorite rating",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f188}",
        name: "Bug",
        keywords: "bug debug issue test",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f09b}",
        name: "GitHub",
        keywords: "github git repo octocat",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e7a8}",
        name: "Rust",
        keywords: "rust cargo lang",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e73c}",
        name: "Python",
        keywords: "python py lang",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{e718}",
        name: "Node",
        keywords: "node js javascript lang",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f0c1}",
        name: "Link",
        keywords: "link chain url connect",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f085}",
        name: "Gears",
        keywords: "gears build engine tools",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f201}",
        name: "Line Chart",
        keywords: "graph trend tokens usage",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f0e8}",
        name: "Sitemap",
        keywords: "agents tree subagents hierarchy",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f02e}",
        name: "Bookmark",
        keywords: "bookmark pin tag label",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f06d}",
        name: "Fire",
        keywords: "fire hot streak flame",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f132}",
        name: "Shield",
        keywords: "shield guard safe protect",
        requires_nerd_font: true,
    },
    SymbolEntry {
        glyph: "\u{f0f3}",
        name: "Bell",
        keywords: "bell notify alert ping",
        requires_nerd_font: true,
    },
];

const EMOJI_CATALOG: &[SymbolEntry] = &[
    SymbolEntry {
        glyph: "\u{1f680}",
        name: "Rocket",
        keywords: "rocket launch ship fast",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f916}",
        name: "Robot",
        keywords: "robot ai bot agent model",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{26a1}",
        name: "Lightning",
        keywords: "bolt lightning fast energy",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f4c1}",
        name: "Folder",
        keywords: "folder dir directory path",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f33f}",
        name: "Herb",
        keywords: "git branch leaf green",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f525}",
        name: "Fire",
        keywords: "fire flame hot streak",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{23f1}",
        name: "Stopwatch",
        keywords: "clock timer duration time",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f9e0}",
        name: "Brain",
        keywords: "brain ai context thinking memory",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f4b0}",
        name: "Money Bag",
        keywords: "cost money dollar price",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f6e1}",
        name: "Shield",
        keywords: "shield security guard safe",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{26a0}",
        name: "Warning",
        keywords: "warn alert caution",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2705}",
        name: "Check Mark",
        keywords: "check ok done success",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{274c}",
        name: "Cross Mark",
        keywords: "error fail cross wrong",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f3af}",
        name: "Target",
        keywords: "target goal focus accuracy",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f4cc}",
        name: "Pushpin",
        keywords: "pin bookmark mark",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f512}",
        name: "Lock",
        keywords: "lock private auth secure",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f310}",
        name: "Globe",
        keywords: "globe web network internet",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f4bb}",
        name: "Laptop",
        keywords: "laptop computer dev terminal",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f4ca}",
        name: "Bar Chart",
        keywords: "chart stats usage metrics",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2728}",
        name: "Sparkles",
        keywords: "sparkles magic ai shine",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f527}",
        name: "Wrench",
        keywords: "wrench tool fix config",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f4e6}",
        name: "Package",
        keywords: "package box build crate",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f9ea}",
        name: "Test Tube",
        keywords: "test lab experiment check",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f41b}",
        name: "Bug",
        keywords: "bug debug issue",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f50d}",
        name: "Magnifier",
        keywords: "search find inspect zoom",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f3f7}",
        name: "Label",
        keywords: "tag label version release",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f4ac}",
        name: "Speech Balloon",
        keywords: "chat message comment prompt",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f514}",
        name: "Bell",
        keywords: "bell notify alert",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2b50}",
        name: "Star",
        keywords: "star favorite highlight",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f3a8}",
        name: "Palette",
        keywords: "palette theme color art",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f9e9}",
        name: "Puzzle",
        keywords: "puzzle plugin extension widget",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{1f4e1}",
        name: "Antenna",
        keywords: "signal api stream live",
        requires_nerd_font: false,
    },
];

const SYMBOLS_CATALOG: &[SymbolEntry] = &[
    SymbolEntry {
        glyph: "\u{25cf}",
        name: "Filled Circle",
        keywords: "dot circle solid status",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{25c9}",
        name: "Fisheye Circle",
        keywords: "dot circle target active",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{25cb}",
        name: "Hollow Circle",
        keywords: "circle ring empty idle",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{25c6}",
        name: "Filled Diamond",
        keywords: "diamond solid gem",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{25c7}",
        name: "Hollow Diamond",
        keywords: "diamond outline",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{25b8}",
        name: "Right Pointer",
        keywords: "arrow pointer right triangle",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{25b9}",
        name: "Right Pointer Outline",
        keywords: "arrow pointer right hollow",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{25be}",
        name: "Down Pointer",
        keywords: "arrow pointer down triangle",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2605}",
        name: "Filled Star",
        keywords: "star solid favorite",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2606}",
        name: "Hollow Star",
        keywords: "star outline",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2726}",
        name: "Four-Point Star",
        keywords: "sparkle star ai four",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2727}",
        name: "Four-Point Outline",
        keywords: "sparkle star outline",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2713}",
        name: "Check",
        keywords: "check ok tick pass",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2717}",
        name: "Cross",
        keywords: "cross fail x error",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{00b1}",
        name: "Plus-Minus",
        keywords: "diff delta plus minus",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{221e}",
        name: "Infinity",
        keywords: "infinity loop unlimited",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{03bb}",
        name: "Lambda",
        keywords: "lambda function prompt",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{276f}",
        name: "Heavy Angle Right",
        keywords: "prompt chevron arrow right",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{279c}",
        name: "Heavy Arrow Right",
        keywords: "arrow right prompt",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2192}",
        name: "Arrow Right",
        keywords: "arrow right next",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2190}",
        name: "Arrow Left",
        keywords: "arrow left back",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2194}",
        name: "Arrow Both",
        keywords: "arrow sync flex both",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{00b7}",
        name: "Middle Dot",
        keywords: "dot sep middle",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "\u{2022}",
        name: "Bullet",
        keywords: "bullet dot sep",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "|",
        name: "Pipe",
        keywords: "pipe bar sep",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "/",
        name: "Slash",
        keywords: "slash sep",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "::",
        name: "Double Colon",
        keywords: "colon double sep",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "~",
        name: "Tilde",
        keywords: "tilde home approx",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "#",
        name: "Hash",
        keywords: "hash number pound",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "@",
        name: "At Sign",
        keywords: "at user host mention",
        requires_nerd_font: false,
    },
    SymbolEntry {
        glyph: "*",
        name: "Asterisk",
        keywords: "star asterisk wild",
        requires_nerd_font: false,
    },
];

/// Returns the static curated symbol catalog for `tab`.
#[must_use]
pub const fn catalog_for_tab(tab: SymbolPickerTab) -> &'static [SymbolEntry] {
    match tab {
        SymbolPickerTab::Caps => CAPS_CATALOG,
        SymbolPickerTab::NerdFont => NERD_FONT_CATALOG,
        SymbolPickerTab::Emoji => EMOJI_CATALOG,
        SymbolPickerTab::Symbols => SYMBOLS_CATALOG,
    }
}

/// Active input mode inside the Symbol Picker modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SymbolPickerInputMode {
    /// Navigating tabs, 2D symbol grid, and footer buttons.
    #[default]
    Browse,
    /// Typing live ASCII keyword filter (`/`).
    Search,
    /// Typing a direct custom glyph or separator string (`c`).
    Custom,
}

/// Keyboard focus region inside the Symbol Picker modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SymbolPickerFooterFocus {
    /// Grid is focused (`Enter` applies the currently staged value).
    #[default]
    Grid,
    /// Footer `( Default )` button is focused.
    Default,
    /// Footer `( None )` button is focused.
    Clear,
    /// Footer `( Apply )` button is focused.
    Apply,
    /// Footer `( Cancel )` button is focused.
    Cancel,
}

impl SymbolPickerFooterFocus {
    /// Moves horizontal focus across visible footer buttons.
    #[must_use]
    pub const fn step(self, delta: i8, allows_default: bool) -> Self {
        let order: &[Self] = if allows_default {
            &[Self::Default, Self::Clear, Self::Apply, Self::Cancel]
        } else {
            &[Self::Clear, Self::Apply, Self::Cancel]
        };
        let mut idx = 0usize;
        let mut found = false;
        while idx < order.len() {
            if order[idx] as u8 == self as u8 {
                found = true;
                break;
            }
            idx += 1;
        }
        if !found {
            return order[0];
        }
        if delta < 0 {
            if idx == 0 {
                order[order.len() - 1]
            } else {
                order[idx - 1]
            }
        } else {
            order[(idx + 1) % order.len()]
        }
    }
}

/// Clickable geometry rectangles populated on every [`render_symbol_picker_modal`] frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SymbolPickerLayoutRects {
    /// Outer bounding rectangle of the rendered Symbol Picker modal.
    pub window_rect: Rect,
    /// Hit rectangle for the top-right `( × Close )` pill on the modal border.
    pub close_button_rect: Rect,
    /// Hit rectangles for visible tab pills `(SymbolPickerTab, Rect)`.
    pub tab_rects: Vec<(SymbolPickerTab, Rect)>,
    /// Hit rectangles for `GlobalCap` Apply Mode pills `(SymbolApplyMode, Rect)`.
    pub apply_mode_rects: Vec<(SymbolApplyMode, Rect)>,
    /// Hit rectangle for the `/` search input field.
    pub search_bar_rect: Rect,
    /// Hit rectangle for the `c` custom symbol input field.
    pub custom_input_rect: Rect,
    /// Hit rectangles for visible 2D grid cells `(filtered_index, Rect)`.
    pub grid_cell_rects: Vec<(usize, Rect)>,
    /// Hit rectangle for the footer `( Default )` button.
    pub default_rect: Rect,
    /// Hit rectangle for the footer `( None )` button.
    pub none_rect: Rect,
    /// Hit rectangle for the footer `( Apply )` button.
    pub apply_rect: Rect,
    /// Hit rectangle for the footer `( Cancel )` button.
    pub cancel_rect: Rect,
}

impl SymbolPickerLayoutRects {
    /// Clears all hit rectangles before a new render pass.
    pub fn clear(&mut self) {
        self.window_rect = Rect::default();
        self.close_button_rect = Rect::default();
        self.tab_rects.clear();
        self.apply_mode_rects.clear();
        self.search_bar_rect = Rect::default();
        self.custom_input_rect = Rect::default();
        self.grid_cell_rects.clear();
        self.default_rect = Rect::default();
        self.none_rect = Rect::default();
        self.apply_rect = Rect::default();
        self.cancel_rect = Rect::default();
    }
}

/// Pure, deterministic state machine for the Option A rounded Symbol Picker modal.
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolPickerState {
    /// Whether the Symbol Picker modal is currently open.
    pub open: bool,
    /// Target symbol field currently being edited, if open.
    pub target: Option<SymbolPickerTarget>,
    /// Apply mode used when `target` is [`SymbolPickerTarget::GlobalCap`].
    pub apply_mode: SymbolApplyMode,
    /// Active symbol category tab.
    pub active_tab: SymbolPickerTab,
    /// Current modal input mode (`Browse`, `Search`, or `Custom`).
    pub input_mode: SymbolPickerInputMode,
    /// Current footer button focus (`Grid` when navigating the 2D symbol grid).
    pub footer_focus: SymbolPickerFooterFocus,
    /// Original symbol value captured on [`Self::open`] for clean `Esc` / `Cancel` revert.
    pub original_value: Option<String>,
    /// Currently staged symbol value driving non-destructive live preview.
    pub staged_value: Option<String>,
    /// Snapshot of `staged_value` before entering `Custom` mode so `Esc` restores cleanly.
    pre_custom_staged: Option<Option<String>>,
    /// Ephemeral staged [`Config`] preview driving `[4] Live Preview` without dirtying `app.config`.
    pub staged_preview: Option<Config>,
    /// Active `/` keyword search query.
    pub search_query: String,
    /// Active `c` custom text buffer.
    pub custom_buffer: String,
    /// Focused index within the currently visible filtered entry list.
    pub grid_cursor: usize,
    /// Vertical scroll offset in grid rows.
    pub scroll_row: usize,
    /// Number of columns rendered in the most recent frame (used for `Up`/`Down` movement).
    pub grid_cols: usize,
    /// Last grid index clicked for deterministic double-click commit.
    pub last_clicked_cell: Option<usize>,
    /// Clickable geometry rectangles from the most recent frame draw.
    pub layout_rects: SymbolPickerLayoutRects,
}

impl Default for SymbolPickerState {
    fn default() -> Self {
        Self {
            open: false,
            target: None,
            apply_mode: SymbolApplyMode::ThisEdge,
            active_tab: SymbolPickerTab::Caps,
            input_mode: SymbolPickerInputMode::Browse,
            footer_focus: SymbolPickerFooterFocus::Grid,
            original_value: None,
            staged_value: None,
            pre_custom_staged: None,
            staged_preview: None,
            search_query: String::new(),
            custom_buffer: String::new(),
            grid_cursor: 0,
            scroll_row: 0,
            grid_cols: 8,
            last_clicked_cell: None,
            layout_rects: SymbolPickerLayoutRects::default(),
        }
    }
}

impl SymbolPickerState {
    /// Opens the Symbol Picker for `target` starting from `current_value`, selecting the smart
    /// default tab for `target` and `nerd_font` availability.
    pub fn open(
        &mut self,
        target: SymbolPickerTarget,
        current_value: Option<String>,
        nerd_font: bool,
    ) {
        self.open = true;
        self.active_tab = initial_tab_for_target(&target, nerd_font);
        self.target = Some(target);
        self.apply_mode = SymbolApplyMode::ThisEdge;
        self.input_mode = SymbolPickerInputMode::Browse;
        self.footer_focus = SymbolPickerFooterFocus::Grid;
        self.original_value = current_value.clone();
        self.staged_value = current_value.clone();
        self.pre_custom_staged = None;
        self.staged_preview = None;
        self.search_query.clear();
        self.custom_buffer = current_value.unwrap_or_default();
        self.grid_cursor = 0;
        self.scroll_row = 0;
        self.last_clicked_cell = None;
        self.layout_rects.clear();

        // Sync grid cursor to an existing matching entry in the initial tab if present.
        if let Some(ref cur) = self.staged_value {
            let entries = self.filtered_entries(nerd_font);
            if let Some(pos) = entries.iter().position(|e| e.glyph == cur.as_str()) {
                self.grid_cursor = pos;
            }
        }
    }

    /// Closes the modal and clears transient search/custom/preview state.
    pub fn close(&mut self) {
        self.open = false;
        self.target = None;
        self.apply_mode = SymbolApplyMode::ThisEdge;
        self.input_mode = SymbolPickerInputMode::Browse;
        self.footer_focus = SymbolPickerFooterFocus::Grid;
        self.pre_custom_staged = None;
        self.staged_preview = None;
        self.search_query.clear();
        self.custom_buffer.clear();
        self.grid_cursor = 0;
        self.scroll_row = 0;
        self.last_clicked_cell = None;
        self.layout_rects.clear();
    }

    /// Returns `true` when the active target is [`SymbolPickerTarget::GlobalCap`].
    #[must_use]
    pub const fn is_global_cap_target(&self) -> bool {
        matches!(self.target, Some(SymbolPickerTarget::GlobalCap { .. }))
    }

    /// Cycles [`Self::apply_mode`] forward when editing a `GlobalCap` target.
    pub fn cycle_apply_mode(&mut self) -> bool {
        if !self.is_global_cap_target() {
            return false;
        }
        self.apply_mode = self.apply_mode.next();
        self.last_clicked_cell = None;
        true
    }

    /// Directly selects `mode` when editing a `GlobalCap` target.
    pub fn set_apply_mode(&mut self, mode: SymbolApplyMode) -> bool {
        if !self.is_global_cap_target() {
            return false;
        }
        self.apply_mode = mode;
        self.last_clicked_cell = None;
        true
    }

    /// Returns `true` when literal text entry (`Search` or `Custom`) is active.
    #[must_use]
    pub const fn is_text_mode(&self) -> bool {
        matches!(
            self.input_mode,
            SymbolPickerInputMode::Search | SymbolPickerInputMode::Custom
        )
    }

    /// Ensures `active_tab` is valid for `nerd_font` (falling back from `NerdFont` to `Emoji`
    /// whenever Nerd Font is disabled).
    pub fn normalize_tab(&mut self, nerd_font: bool) {
        if !nerd_font && self.active_tab == SymbolPickerTab::NerdFont {
            self.active_tab = SymbolPickerTab::Emoji;
        }
    }

    /// Switches to `tab` (normalized for `nerd_font`), clamps the grid cursor, and resets
    /// double-click tracking.
    pub fn set_tab(&mut self, tab: SymbolPickerTab, nerd_font: bool) {
        self.active_tab = if !nerd_font && tab == SymbolPickerTab::NerdFont {
            SymbolPickerTab::Emoji
        } else {
            tab
        };
        self.footer_focus = SymbolPickerFooterFocus::Grid;
        self.last_clicked_cell = None;
        self.grid_cursor = 0;
        self.scroll_row = 0;
        if let Some(ref cur) = self.staged_value {
            let entries = self.filtered_entries(nerd_font);
            if let Some(pos) = entries.iter().position(|e| e.glyph == cur.as_str()) {
                self.grid_cursor = pos;
            }
        }
    }

    /// Returns the currently visible filtered symbol entries for `nerd_font`.
    ///
    /// When `search_query` is empty, returns entries from `active_tab` (normalized for
    /// `nerd_font`). When `search_query` is non-empty, searches across all visible tabs so users
    /// can find any symbol without switching tabs first, while strictly excluding BMP PUA entries
    /// whenever `!nerd_font`.
    #[must_use]
    pub fn filtered_entries(&self, nerd_font: bool) -> Vec<SymbolEntry> {
        let query_lower = self.search_query.trim().to_ascii_lowercase();
        let effective_tab = if !nerd_font && self.active_tab == SymbolPickerTab::NerdFont {
            SymbolPickerTab::Emoji
        } else {
            self.active_tab
        };

        let mut out = Vec::new();
        if query_lower.is_empty() {
            for &entry in catalog_for_tab(effective_tab) {
                if !nerd_font && (entry.requires_nerd_font || contains_bmp_pua(entry.glyph)) {
                    continue;
                }
                out.push(entry);
            }
        } else {
            for &tab in SymbolPickerTab::visible_tabs(nerd_font) {
                for &entry in catalog_for_tab(tab) {
                    if !nerd_font && (entry.requires_nerd_font || contains_bmp_pua(entry.glyph)) {
                        continue;
                    }
                    if entry.matches_query(&query_lower)
                        && !out.iter().any(|e: &SymbolEntry| e.glyph == entry.glyph)
                    {
                        out.push(entry);
                    }
                }
            }
        }
        out
    }

    /// Moves the 2D grid cursor by `(dx, dy)` and stages the newly focused symbol.
    pub fn move_grid(&mut self, dx: i16, dy: i16, nerd_font: bool) -> bool {
        let entries = self.filtered_entries(nerd_font);
        if entries.is_empty() {
            self.grid_cursor = 0;
            return false;
        }
        let cols = self.grid_cols.max(1);
        let max_idx = entries.len() - 1;
        let cur = self.grid_cursor.min(max_idx);
        let row = (cur / cols) as isize;
        let col = (cur % cols) as isize;
        let total_rows = entries.len().div_ceil(cols) as isize;

        let next_row = (row + isize::from(dy)).clamp(0, total_rows - 1) as usize;
        let next_col = (col + isize::from(dx)).clamp(0, (cols - 1) as isize) as usize;
        let next_idx = (next_row * cols + next_col).min(max_idx);

        self.grid_cursor = next_idx;
        self.footer_focus = SymbolPickerFooterFocus::Grid;
        self.last_clicked_cell = None;
        self.stage_entry(entries[next_idx]);
        true
    }

    /// Focuses and stages the entry at `filtered_index`.
    pub fn select_grid_index(&mut self, filtered_index: usize, nerd_font: bool) -> bool {
        let entries = self.filtered_entries(nerd_font);
        let Some(&entry) = entries.get(filtered_index) else {
            return false;
        };
        self.grid_cursor = filtered_index;
        self.footer_focus = SymbolPickerFooterFocus::Grid;
        self.stage_entry(entry);
        true
    }

    fn stage_entry(&mut self, entry: SymbolEntry) {
        self.staged_value = Some(entry.glyph.to_owned());
        self.custom_buffer = entry.glyph.to_owned();
    }

    /// Enters `/` live search mode.
    pub fn begin_search(&mut self) {
        self.input_mode = SymbolPickerInputMode::Search;
        self.footer_focus = SymbolPickerFooterFocus::Grid;
        self.last_clicked_cell = None;
    }

    /// Appends a character to `search_query`, re-filters, and stages the top match if any.
    pub fn push_search_char(&mut self, ch: char, nerd_font: bool) {
        if self.input_mode != SymbolPickerInputMode::Search || ch.is_control() {
            return;
        }
        if self.search_query.chars().count() < 32 {
            self.search_query.push(ch);
            self.after_search_changed(nerd_font);
        }
    }

    /// Deletes the last character from `search_query` and updates the filtered selection.
    pub fn pop_search_char(&mut self, nerd_font: bool) {
        if self.input_mode != SymbolPickerInputMode::Search {
            return;
        }
        self.search_query.pop();
        self.after_search_changed(nerd_font);
    }

    /// Clears `search_query` and exits `Search` mode back to `Browse`.
    pub fn clear_and_exit_search(&mut self) {
        self.search_query.clear();
        self.input_mode = SymbolPickerInputMode::Browse;
        self.grid_cursor = 0;
        self.scroll_row = 0;
        self.last_clicked_cell = None;
    }

    /// Exits `Search` mode while keeping `search_query` active.
    pub fn finish_search(&mut self) {
        self.input_mode = SymbolPickerInputMode::Browse;
    }

    fn after_search_changed(&mut self, nerd_font: bool) {
        let entries = self.filtered_entries(nerd_font);
        self.grid_cursor = 0;
        self.scroll_row = 0;
        self.last_clicked_cell = None;
        if let Some(&first) = entries.first() {
            self.stage_entry(first);
        }
    }

    /// Enters `c` direct custom text entry mode, pre-filled with the current staged string.
    pub fn begin_custom(&mut self) {
        self.pre_custom_staged = Some(self.staged_value.clone());
        self.custom_buffer = self.staged_value.clone().unwrap_or_default();
        self.input_mode = SymbolPickerInputMode::Custom;
        self.footer_focus = SymbolPickerFooterFocus::Grid;
        self.last_clicked_cell = None;
    }

    /// Appends a non-control character to `custom_buffer` and updates `staged_value` live.
    pub fn push_custom_char(&mut self, ch: char) -> bool {
        if self.input_mode != SymbolPickerInputMode::Custom {
            return false;
        }
        if ch.is_control() || ch == '\u{007f}' {
            return false;
        }
        if self.custom_buffer.chars().count() >= 16 {
            return false;
        }
        self.custom_buffer.push(ch);
        self.sync_staged_from_custom();
        true
    }

    /// Deletes the last character from `custom_buffer` and updates `staged_value` live.
    pub fn pop_custom_char(&mut self) -> bool {
        if self.input_mode != SymbolPickerInputMode::Custom {
            return false;
        }
        if self.custom_buffer.pop().is_some() {
            self.sync_staged_from_custom();
            true
        } else {
            false
        }
    }

    /// Commits `custom_buffer` into `staged_value` and returns to `Browse` mode.
    pub fn commit_custom(&mut self) {
        self.sync_staged_from_custom();
        self.pre_custom_staged = None;
        self.input_mode = SymbolPickerInputMode::Browse;
    }

    /// Cancels custom text entry, restoring the pre-custom `staged_value`.
    pub fn cancel_custom(&mut self) {
        if let Some(prev) = self.pre_custom_staged.take() {
            self.staged_value = prev.clone();
            self.custom_buffer = prev.unwrap_or_default();
        }
        self.input_mode = SymbolPickerInputMode::Browse;
    }

    fn sync_staged_from_custom(&mut self) {
        let sanitized: String = self
            .custom_buffer
            .chars()
            .filter(|ch| !ch.is_control() && *ch != '\u{007f}')
            .collect();
        self.custom_buffer = sanitized;
        if let Some(ref target) = self.target {
            self.staged_value = target.normalize_custom_input(&self.custom_buffer);
        } else {
            self.staged_value = Some(self.custom_buffer.clone());
        }
    }

    /// Activates the `( Default )` quick action, staging the target's default value.
    pub fn select_default(&mut self) -> bool {
        let Some(ref target) = self.target else {
            return false;
        };
        if !target.allows_default() {
            return false;
        }
        let val = target.default_value();
        self.staged_value = val.clone();
        self.custom_buffer = val.unwrap_or_default();
        self.input_mode = SymbolPickerInputMode::Browse;
        self.pre_custom_staged = None;
        self.last_clicked_cell = None;
        true
    }

    /// Activates the `( None )` quick action, staging target-appropriate suppression or unset.
    pub fn select_none(&mut self) -> bool {
        let Some(ref target) = self.target else {
            return false;
        };
        let val = target.none_value();
        self.staged_value = val.clone();
        self.custom_buffer = val.unwrap_or_default();
        self.input_mode = SymbolPickerInputMode::Browse;
        self.pre_custom_staged = None;
        self.last_clicked_cell = None;
        true
    }
}

/// Renders the Option A rounded Symbol Picker modal and populates `app.symbol_picker.layout_rects`
/// for exact mouse hit-testing across `160x45`..`40x12`.
pub fn render_symbol_picker_modal(
    frame: &mut Frame<'_>,
    app: &mut WorkbenchApp,
    frame_area: Rect,
    middle_area: Rect,
) {
    if !app.symbol_picker.open {
        return;
    }
    app.symbol_picker.layout_rects.clear();

    let nerd_font = app.resolved_nerd_font();
    let icons = app.icons();
    app.symbol_picker.normalize_tab(nerd_font);

    let window_rect = compute_picker_modal_rect(frame_area, middle_area);
    if window_rect.width < 10 || window_rect.height < 6 {
        return;
    }
    app.symbol_picker.layout_rects.window_rect = window_rect;

    frame.render_widget(Clear, window_rect);

    let title = app.symbol_picker.target.as_ref().map_or_else(
        || " Symbol Picker ".to_owned(),
        |t| format!(" {} ", t.title()),
    );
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
        app.symbol_picker.layout_rects.close_button_rect = close_rect;
        frame.render_widget(Paragraph::new(close_span), close_rect);
    }

    if inner.width == 0 || inner.height < 4 {
        return;
    }

    // Row 0: Categorized tab strip.
    let tab_row = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: 1,
    };
    render_tab_strip(frame, &mut app.symbol_picker, tab_row, nerd_font, icons);

    // Row 1: Search & Custom bar (when inner height >= 5).
    let has_input_row = inner.height >= 5;
    let mut body_top_y = if has_input_row {
        let input_row = Rect {
            x: inner.x,
            y: inner.y.saturating_add(1),
            width: inner.width,
            height: 1,
        };
        render_input_bar(frame, &mut app.symbol_picker, input_row, nerd_font, icons);
        inner.y.saturating_add(2)
    } else {
        inner.y.saturating_add(1)
    };

    // Optional Apply Mode toggle bar (ONLY for `SymbolPickerTarget::GlobalCap`).
    if app.symbol_picker.is_global_cap_target() && inner.bottom().saturating_sub(body_top_y) >= 3 {
        let apply_row = Rect {
            x: inner.x,
            y: body_top_y,
            width: inner.width,
            height: 1,
        };
        render_apply_mode_bar(frame, &mut app.symbol_picker, apply_row, icons);
        body_top_y = body_top_y.saturating_add(1);
    }

    // Bottom 2 rows (or 1 on ultra-short 40x12): Live staged readout + fixed-slot action buttons.
    let footer_h = if inner.bottom().saturating_sub(body_top_y) >= 3 {
        2u16
    } else {
        1u16
    };
    let footer_y = inner.bottom().saturating_sub(footer_h);
    let body_rect = Rect {
        x: inner.x,
        y: body_top_y,
        width: inner.width,
        height: footer_y.saturating_sub(body_top_y),
    };

    render_symbol_grid(frame, &mut app.symbol_picker, body_rect, nerd_font, icons);

    let footer_rect = Rect {
        x: inner.x,
        y: footer_y,
        width: inner.width,
        height: footer_h,
    };
    render_picker_footer(frame, &mut app.symbol_picker, footer_rect, nerd_font, icons);
}

fn render_tab_strip(
    frame: &mut Frame<'_>,
    picker: &mut SymbolPickerState,
    area: Rect,
    nerd_font: bool,
    icons: TuiIcons,
) {
    let visible = SymbolPickerTab::visible_tabs(nerd_font);
    let compact = area.width < 46;
    let mut cursor_x = area.x;

    for &tab in visible {
        let label = if compact {
            tab.compact_label()
        } else {
            tab.label()
        };
        let pill_w = soft_pill_width(label, true, icons);
        if cursor_x.saturating_add(pill_w) > area.right() {
            break;
        }
        let active = picker.active_tab == tab;
        let (fg, bg, bold) = if active {
            (Color::Black, Color::Cyan, true)
        } else {
            (Color::Gray, Color::Reset, false)
        };
        let rect = Rect {
            x: cursor_x,
            y: area.y,
            width: pill_w,
            height: 1,
        };
        picker.layout_rects.tab_rects.push((tab, rect));
        frame.render_widget(
            Paragraph::new(Line::from(soft_pill_spans(
                label, fg, bg, bold, active, icons,
            ))),
            rect,
        );
        cursor_x = cursor_x.saturating_add(pill_w).saturating_add(1);
    }

    let hint = "/ Search \u{00b7} c Custom";
    let hint_w = u16::try_from(display_width_plain(hint)).unwrap_or(0);
    if area.right() >= cursor_x.saturating_add(hint_w).saturating_add(1) {
        let hint_rect = Rect {
            x: area.right().saturating_sub(hint_w),
            y: area.y,
            width: hint_w,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(hint, Style::default().fg(Color::DarkGray))),
            hint_rect,
        );
    }
}

fn render_apply_mode_bar(
    frame: &mut Frame<'_>,
    picker: &mut SymbolPickerState,
    area: Rect,
    icons: TuiIcons,
) {
    if area.width < 12 {
        return;
    }

    let (prefix, compact) = if area.width >= 56 {
        ("Apply: ", false)
    } else if area.width >= 39 {
        ("Apply: ", true)
    } else if area.width >= 35 {
        ("m: ", true)
    } else {
        ("", true)
    };

    let mut cursor_x = area.x;
    if !prefix.is_empty() {
        let prefix_w = u16::try_from(display_width_plain(prefix))
            .unwrap_or(0)
            .min(area.width);
        if prefix_w > 0 {
            frame.render_widget(
                Paragraph::new(Span::styled(prefix, Style::default().fg(Color::DarkGray))),
                Rect {
                    x: cursor_x,
                    y: area.y,
                    width: prefix_w,
                    height: 1,
                },
            );
            cursor_x = cursor_x.saturating_add(prefix_w);
        }
    }

    for mode in SymbolApplyMode::ALL {
        let label = if compact {
            mode.compact_label()
        } else {
            mode.label()
        };
        let pill_w = soft_pill_width(label, true, icons);
        if cursor_x.saturating_add(pill_w) > area.right() {
            break;
        }
        let active = picker.apply_mode == mode;
        let (fg, bg, bold) = if active {
            (Color::Black, Color::Cyan, true)
        } else {
            (Color::Gray, Color::Reset, false)
        };
        let rect = Rect {
            x: cursor_x,
            y: area.y,
            width: pill_w,
            height: 1,
        };
        picker.layout_rects.apply_mode_rects.push((mode, rect));
        frame.render_widget(
            Paragraph::new(Line::from(soft_pill_spans(
                label, fg, bg, bold, active, icons,
            ))),
            rect,
        );
        cursor_x = cursor_x.saturating_add(pill_w).saturating_add(1);
    }

    let hint = "(m)";
    let hint_w = u16::try_from(display_width_plain(hint)).unwrap_or(0);
    if area.right() >= cursor_x.saturating_add(hint_w) {
        let hint_rect = Rect {
            x: area.right().saturating_sub(hint_w),
            y: area.y,
            width: hint_w,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(hint, Style::default().fg(Color::DarkGray))),
            hint_rect,
        );
    }
}

fn render_input_bar(
    frame: &mut Frame<'_>,
    picker: &mut SymbolPickerState,
    area: Rect,
    nerd_font: bool,
    icons: TuiIcons,
) {
    if area.width < 12 {
        return;
    }
    let gap = 1u16;
    let half_w = area.width.saturating_sub(gap) / 2;
    let search_w = half_w.max(6).min(area.width);
    let custom_x = area.x.saturating_add(search_w).saturating_add(gap);
    let custom_w = area.right().saturating_sub(custom_x);

    let search_rect = Rect {
        x: area.x,
        y: area.y,
        width: search_w,
        height: 1,
    };
    picker.layout_rects.search_bar_rect = search_rect;

    let search_active = picker.input_mode == SymbolPickerInputMode::Search;
    let search_prefix = format!("{} / ", icons.search);
    let search_val = if search_active {
        format!("{}_", picker.search_query)
    } else if picker.search_query.is_empty() {
        "search".to_owned()
    } else {
        picker.search_query.clone()
    };
    let search_style = if search_active {
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    } else if picker.search_query.is_empty() {
        Style::default().fg(Color::DarkGray)
    } else {
        Style::default().fg(Color::Cyan)
    };
    let search_text = truncate_to_width(
        &format!("{search_prefix}{search_val}"),
        usize::from(search_rect.width),
    )
    .text;
    frame.render_widget(
        Paragraph::new(Span::styled(search_text, search_style)),
        search_rect,
    );

    if custom_w >= 6 {
        let custom_rect = Rect {
            x: custom_x,
            y: area.y,
            width: custom_w,
            height: 1,
        };
        picker.layout_rects.custom_input_rect = custom_rect;

        let custom_active = picker.input_mode == SymbolPickerInputMode::Custom;
        let display_buf = if !nerd_font && contains_bmp_pua(&picker.custom_buffer) {
            "(NF)".to_owned()
        } else {
            picker.custom_buffer.clone()
        };
        let custom_val = if custom_active {
            format!("{display_buf}_")
        } else if display_buf.is_empty() {
            "(empty)".to_owned()
        } else {
            display_buf
        };
        let custom_style = if custom_active {
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        let label_prefix = if custom_w >= 14 { "Custom: " } else { "c: " };
        let custom_text = truncate_to_width(
            &format!("{label_prefix}{custom_val}"),
            usize::from(custom_rect.width),
        )
        .text;
        frame.render_widget(
            Paragraph::new(Span::styled(custom_text, custom_style)),
            custom_rect,
        );
    }
}

fn render_symbol_grid(
    frame: &mut Frame<'_>,
    picker: &mut SymbolPickerState,
    area: Rect,
    nerd_font: bool,
    icons: TuiIcons,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let entries = picker.filtered_entries(nerd_font);
    let cell_w: u16 = if area.width >= 44 { 5 } else { 4 };
    let cols = usize::from(area.width / cell_w).max(1);
    picker.grid_cols = cols;

    if entries.is_empty() {
        picker.grid_cursor = 0;
        picker.scroll_row = 0;
        let msg = truncate_to_width("No matching symbols.", usize::from(area.width)).text;
        frame.render_widget(
            Paragraph::new(Span::styled(msg, Style::default().fg(Color::DarkGray))),
            Rect {
                x: area.x,
                y: area.y,
                width: area.width,
                height: 1,
            },
        );
        return;
    }

    let max_idx = entries.len() - 1;
    picker.grid_cursor = picker.grid_cursor.min(max_idx);

    let total_rows = entries.len().div_ceil(cols);
    let vis_rows = usize::from(area.height);
    let cur_row = picker.grid_cursor / cols;
    let max_scroll = total_rows.saturating_sub(vis_rows);
    if cur_row < picker.scroll_row {
        picker.scroll_row = cur_row;
    } else if cur_row >= picker.scroll_row + vis_rows {
        picker.scroll_row = (cur_row + 1 - vis_rows).min(max_scroll);
    } else {
        picker.scroll_row = picker.scroll_row.min(max_scroll);
    }

    let inner_w = usize::from(cell_w.saturating_sub(2));
    for vis_r in 0..vis_rows {
        let row_idx = picker.scroll_row + vis_r;
        if row_idx >= total_rows {
            break;
        }
        let row_y = area.y.saturating_add(u16::try_from(vis_r).unwrap_or(0));
        for col_idx in 0..cols {
            let entry_idx = row_idx * cols + col_idx;
            let Some(&entry) = entries.get(entry_idx) else {
                break;
            };
            let cell_x = area
                .x
                .saturating_add(u16::try_from(col_idx).unwrap_or(0).saturating_mul(cell_w));
            if cell_x.saturating_add(cell_w) > area.right() {
                break;
            }
            let cell_rect = Rect {
                x: cell_x,
                y: row_y,
                width: cell_w,
                height: 1,
            };
            picker
                .layout_rects
                .grid_cell_rects
                .push((entry_idx, cell_rect));

            let selected = entry_idx == picker.grid_cursor
                && picker.footer_focus == SymbolPickerFooterFocus::Grid;
            let padded_inner = pad_glyph_to_width(entry.glyph, inner_w);
            let line = if selected {
                Line::from(soft_pill_spans_on_bg(
                    &padded_inner,
                    Color::Black,
                    Color::Cyan,
                    true,
                    true,
                    None,
                    icons,
                ))
            } else {
                Line::from(Span::styled(
                    format!(" {padded_inner} "),
                    Style::default().fg(Color::White),
                ))
            };
            frame.render_widget(Paragraph::new(line), cell_rect);
        }
    }
}

fn pad_glyph_to_width(glyph: &str, target_w: usize) -> String {
    if target_w == 0 {
        return String::new();
    }
    let clipped = truncate_to_width(glyph, target_w);
    let pad = target_w.saturating_sub(clipped.width);
    let left_pad = pad / 2;
    let right_pad = pad - left_pad;
    format!(
        "{}{}{}",
        " ".repeat(left_pad),
        clipped.text,
        " ".repeat(right_pad)
    )
}

fn render_picker_footer(
    frame: &mut Frame<'_>,
    picker: &mut SymbolPickerState,
    area: Rect,
    nerd_font: bool,
    icons: TuiIcons,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let entries = picker.filtered_entries(nerd_font);
    let matched_name = picker
        .staged_value
        .as_deref()
        .and_then(|val| entries.iter().find(|e| e.glyph == val).map(|e| e.name));

    if area.height >= 2 {
        let readout_row = Rect {
            x: area.x,
            y: area.y,
            width: area.width,
            height: 1,
        };
        let staged_desc = match picker.staged_value.as_deref() {
            None => "(Default)".to_owned(),
            Some("") => "(None)".to_owned(),
            Some(s) => {
                let safe_glyph = if !nerd_font && contains_bmp_pua(s) {
                    "(NF glyph)"
                } else {
                    s
                };
                if let Some(name) = matched_name {
                    format!("{safe_glyph}  {name}")
                } else {
                    format!("{safe_glyph}  (Custom)")
                }
            }
        };
        let full = format!("Staged: {staged_desc}");
        let clipped = truncate_to_width(&full, usize::from(readout_row.width)).text;
        frame.render_widget(
            Paragraph::new(Span::styled(
                clipped,
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )),
            readout_row,
        );
    }

    let buttons_y = area.bottom().saturating_sub(1);
    let allows_default = picker
        .target
        .as_ref()
        .is_none_or(SymbolPickerTarget::allows_default);
    let compact = area.width < 46;

    struct FooterButtonSpec {
        focus: SymbolPickerFooterFocus,
        label: &'static str,
        fg: Color,
        unselected_bold: bool,
        selected_bg: Color,
    }

    let mut specs = Vec::with_capacity(4);
    if allows_default {
        specs.push(FooterButtonSpec {
            focus: SymbolPickerFooterFocus::Default,
            label: if compact { "Def" } else { "Default" },
            fg: Color::Cyan,
            unselected_bold: false,
            selected_bg: Color::Cyan,
        });
    }
    specs.push(FooterButtonSpec {
        focus: SymbolPickerFooterFocus::Clear,
        label: "None",
        fg: Color::Yellow,
        unselected_bold: false,
        selected_bg: Color::Yellow,
    });
    specs.push(FooterButtonSpec {
        focus: SymbolPickerFooterFocus::Apply,
        label: if compact { "Apply" } else { "\u{2713} Apply" },
        fg: Color::Green,
        unselected_bold: true,
        selected_bg: Color::Green,
    });
    specs.push(FooterButtonSpec {
        focus: SymbolPickerFooterFocus::Cancel,
        label: if compact { "Esc" } else { "\u{00d7} Cancel" },
        fg: Color::LightRed,
        unselected_bold: false,
        selected_bg: Color::LightRed,
    });

    let mut cursor_x = area.x;
    for spec in specs {
        let selected = picker.footer_focus == spec.focus;
        let spans = action_button_slot_spans(
            spec.label,
            selected,
            spec.fg,
            spec.unselected_bold,
            Color::Black,
            spec.selected_bg,
            None,
            true,
            icons,
        );
        let w = u16::try_from(display_width_plain(spec.label).saturating_add(4)).unwrap_or(0);
        if w == 0 || cursor_x.saturating_add(w) > area.right() {
            continue;
        }
        let rect = Rect {
            x: cursor_x,
            y: buttons_y,
            width: w,
            height: 1,
        };
        match spec.focus {
            SymbolPickerFooterFocus::Default => picker.layout_rects.default_rect = rect,
            SymbolPickerFooterFocus::Clear => picker.layout_rects.none_rect = rect,
            SymbolPickerFooterFocus::Apply => picker.layout_rects.apply_rect = rect,
            SymbolPickerFooterFocus::Cancel => picker.layout_rects.cancel_rect = rect,
            SymbolPickerFooterFocus::Grid => {}
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), rect);
        cursor_x = cursor_x.saturating_add(w).saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cap_target() -> SymbolPickerTarget {
        SymbolPickerTarget::InspectorWidgetCap {
            side: CapSide::Start,
            title: "Model · Start Cap".to_owned(),
        }
    }

    fn icon_target() -> SymbolPickerTarget {
        SymbolPickerTarget::InspectorOptionGlyph {
            key: "icon".to_owned(),
            label: "Model · Icon".to_owned(),
            allows_default: true,
        }
    }

    #[test]
    fn smart_initial_tab_depends_on_target_and_nerd_font() {
        assert_eq!(
            initial_tab_for_target(&cap_target(), true),
            SymbolPickerTab::Caps
        );
        assert_eq!(
            initial_tab_for_target(&cap_target(), false),
            SymbolPickerTab::Caps
        );
        assert_eq!(
            initial_tab_for_target(
                &SymbolPickerTarget::GlobalDefaultSeparator {
                    title: "Default Separator".to_owned()
                },
                true
            ),
            SymbolPickerTab::Caps
        );
        assert_eq!(
            initial_tab_for_target(&icon_target(), true),
            SymbolPickerTab::NerdFont
        );
        assert_eq!(
            initial_tab_for_target(&icon_target(), false),
            SymbolPickerTab::Emoji
        );
    }

    #[test]
    fn nerd_font_off_hides_nerd_tab_and_excludes_all_bmp_pua_entries() {
        assert_eq!(
            SymbolPickerTab::visible_tabs(true),
            &[
                SymbolPickerTab::Caps,
                SymbolPickerTab::NerdFont,
                SymbolPickerTab::Emoji,
                SymbolPickerTab::Symbols,
            ]
        );
        assert_eq!(
            SymbolPickerTab::visible_tabs(false),
            &[
                SymbolPickerTab::Caps,
                SymbolPickerTab::Emoji,
                SymbolPickerTab::Symbols,
            ]
        );

        let mut picker = SymbolPickerState::default();
        picker.open(cap_target(), None, false);

        for &tab in &[
            SymbolPickerTab::Caps,
            SymbolPickerTab::NerdFont,
            SymbolPickerTab::Emoji,
            SymbolPickerTab::Symbols,
        ] {
            picker.set_tab(tab, false);
            assert_ne!(picker.active_tab, SymbolPickerTab::NerdFont);
            let entries = picker.filtered_entries(false);
            assert!(!entries.is_empty());
            for entry in entries {
                assert!(!entry.requires_nerd_font);
                assert!(
                    !contains_bmp_pua(entry.glyph),
                    "BMP PUA leaked in Nerd Font OFF mode: {:?}",
                    entry.glyph
                );
            }
        }

        // Cross-tab search under Nerd Font OFF also never returns PUA glyphs.
        picker.begin_search();
        for ch in "powerline".chars() {
            picker.push_search_char(ch, false);
        }
        assert!(picker.filtered_entries(false).is_empty());
    }

    #[test]
    fn search_custom_default_and_none_semantics_behave_deterministically() {
        let mut picker = SymbolPickerState::default();
        picker.open(icon_target(), None, true);
        assert_eq!(picker.active_tab, SymbolPickerTab::NerdFont);

        // Live search across visible tabs finds emoji rocket too.
        picker.begin_search();
        for ch in "rocket".chars() {
            picker.push_search_char(ch, true);
        }
        let matches = picker.filtered_entries(true);
        assert!(matches.iter().any(|e| e.glyph == "\u{f135}"));
        assert!(matches.iter().any(|e| e.glyph == "\u{1f680}"));
        picker.clear_and_exit_search();
        assert!(picker.search_query.is_empty());
        assert!(!picker.is_text_mode());

        // Custom text entry strips control chars and restores on cancel.
        picker.staged_value = Some("★".to_owned());
        picker.begin_custom();
        assert!(picker.is_text_mode());
        assert!(!picker.push_custom_char('\n'));
        assert!(!picker.push_custom_char('\u{001b}'));
        assert!(picker.push_custom_char('!'));
        assert_eq!(picker.staged_value.as_deref(), Some("★!"));
        picker.cancel_custom();
        assert_eq!(picker.staged_value.as_deref(), Some("★"));

        // Default vs None on per-widget/option targets.
        assert!(picker.select_none());
        assert_eq!(picker.staged_value, Some(String::new()));
        assert!(picker.select_default());
        assert_eq!(picker.staged_value, None);

        // GlobalDefaultSeparator distinguishes Default (" | ") vs None (None).
        picker.open(
            SymbolPickerTarget::GlobalDefaultSeparator {
                title: "Default Separator".to_owned(),
            },
            None,
            true,
        );
        assert!(picker.select_default());
        assert_eq!(
            picker.staged_value,
            Config::default().globals.default_separator
        );
        assert!(picker.select_none());
        assert_eq!(picker.staged_value, None);
    }

    #[test]
    fn pad_glyph_to_width_handles_one_cell_two_cell_emoji_and_three_cell_separators() {
        for target_w in [2usize, 3usize] {
            for glyph in ["●", "🚀", " | ", "\u{e0b6}"] {
                let padded = pad_glyph_to_width(glyph, target_w);
                assert_eq!(
                    display_width_plain(&padded),
                    target_w,
                    "padded width mismatch for {glyph:?} at target_w={target_w}"
                );
            }
        }
    }

    #[test]
    fn apply_global_cap_with_mode_covers_all_four_modes_and_clear_semantics() {
        // ThisEdge modifies only the targeted edge.
        let mut g = GlobalConfig::default();
        apply_global_cap_with_mode(
            &mut g,
            CapSide::Start,
            Some("\u{e0b6}".to_owned()),
            SymbolApplyMode::ThisEdge,
        );
        assert_eq!(g.start_cap.as_deref(), Some("\u{e0b6}"));
        assert_eq!(g.end_cap, None);

        // MirrorPair on Start sets (sym, mirror(sym)) and Standalone.
        g.cap_join = CapJoinMode::Chained;
        apply_global_cap_with_mode(
            &mut g,
            CapSide::Start,
            Some("\u{e0b6}".to_owned()),
            SymbolApplyMode::MirrorPair,
        );
        assert_eq!(g.start_cap.as_deref(), Some("\u{e0b6}"));
        assert_eq!(g.end_cap.as_deref(), Some("\u{e0b4}"));
        assert_eq!(g.cap_join, CapJoinMode::Standalone);

        // MirrorPair on End sets (mirror(sym), sym) and Standalone.
        apply_global_cap_with_mode(
            &mut g,
            CapSide::End,
            Some("\u{e0b0}".to_owned()),
            SymbolApplyMode::MirrorPair,
        );
        assert_eq!(g.start_cap.as_deref(), Some("\u{e0b2}"));
        assert_eq!(g.end_cap.as_deref(), Some("\u{e0b0}"));
        assert_eq!(g.cap_join, CapJoinMode::Standalone);

        // CutoutBoth sets (sym, sym) and Standalone.
        apply_global_cap_with_mode(
            &mut g,
            CapSide::Start,
            Some("\u{e0b0}".to_owned()),
            SymbolApplyMode::CutoutBoth,
        );
        assert_eq!(g.start_cap.as_deref(), Some("\u{e0b0}"));
        assert_eq!(g.end_cap.as_deref(), Some("\u{e0b0}"));
        assert_eq!(g.cap_join, CapJoinMode::Standalone);

        // Chained sets start=None, end=Some(sym), cap_join=Chained.
        apply_global_cap_with_mode(
            &mut g,
            CapSide::Start,
            Some("\u{e0b0}".to_owned()),
            SymbolApplyMode::Chained,
        );
        assert_eq!(g.start_cap, None);
        assert_eq!(g.end_cap.as_deref(), Some("\u{e0b0}"));
        assert_eq!(g.cap_join, CapJoinMode::Chained);

        // Clearing (None) in Chained clears both caps and resets cap_join to Standalone.
        apply_global_cap_with_mode(&mut g, CapSide::Start, None, SymbolApplyMode::Chained);
        assert_eq!(g.start_cap, None);
        assert_eq!(g.end_cap, None);
        assert_eq!(g.cap_join, CapJoinMode::Standalone);

        // Clearing (None) in MirrorPair / CutoutBoth clears both caps.
        g.start_cap = Some("(".to_owned());
        g.end_cap = Some(")".to_owned());
        apply_global_cap_with_mode(&mut g, CapSide::Start, None, SymbolApplyMode::MirrorPair);
        assert_eq!(g.start_cap, None);
        assert_eq!(g.end_cap, None);
    }

    #[test]
    fn symbol_picker_global_cap_apply_mode_preview_commit_undo_cancel_and_hit_rects() {
        use crate::config::{ConfigStatus, NerdFontMode};
        use crate::render::RenderOptions;
        use crate::tui::run_headless_events;
        use crossterm::event::{
            Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
        };

        let mut cfg = Config::default();
        cfg.globals.nerd_font = NerdFontMode::On;
        let mut app = WorkbenchApp::new(
            cfg,
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.welcome.open = false;

        // Open for GlobalCap Start: Apply Mode bar must render with 4 hit rects.
        app.open_symbol_picker(
            SymbolPickerTarget::GlobalCap {
                side: CapSide::Start,
                title: "Global Start Cap".to_owned(),
            },
            None,
        );
        app.symbol_picker.staged_value = Some("\u{e0b6}".to_owned());
        app.refresh_symbol_picker_preview();

        let buf = run_headless_events(&mut app, 120, 35, &[]);
        assert_eq!(app.symbol_picker.layout_rects.apply_mode_rects.len(), 4);
        let text: String = (0..35)
            .map(|y| (0..120).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("Apply:"));
        assert!(text.contains("This Edge"));
        assert!(text.contains("Mirror Pair"));
        assert!(text.contains("Cutout Both"));
        assert!(text.contains("Chained"));

        // Pressing 'm' in Browse cycles Apply Mode and updates effective_preview_config live.
        let _ = run_headless_events(
            &mut app,
            120,
            35,
            &[Event::Key(KeyEvent::new(
                KeyCode::Char('m'),
                KeyModifiers::NONE,
            ))],
        );
        assert_eq!(app.symbol_picker.apply_mode, SymbolApplyMode::MirrorPair);
        assert_eq!(
            app.effective_preview_config().globals.start_cap.as_deref(),
            Some("\u{e0b6}")
        );
        assert_eq!(
            app.effective_preview_config().globals.end_cap.as_deref(),
            Some("\u{e0b4}")
        );
        // Live preview must not mutate self.config.
        assert_eq!(app.config.globals.start_cap, None);
        assert_eq!(app.config.globals.end_cap, None);

        // Clicking the Chained pill directly selects Chained and updates preview.
        let chained_rect = app
            .symbol_picker
            .layout_rects
            .apply_mode_rects
            .iter()
            .find(|(m, _)| *m == SymbolApplyMode::Chained)
            .expect("chained pill rect")
            .1;
        let _ = run_headless_events(
            &mut app,
            120,
            35,
            &[Event::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: chained_rect.x + 1,
                row: chained_rect.y,
                modifiers: KeyModifiers::NONE,
            })],
        );
        assert_eq!(app.symbol_picker.apply_mode, SymbolApplyMode::Chained);
        assert_eq!(app.effective_preview_config().globals.start_cap, None);
        assert_eq!(
            app.effective_preview_config().globals.end_cap.as_deref(),
            Some("\u{e0b6}")
        );
        assert_eq!(
            app.effective_preview_config().globals.cap_join,
            CapJoinMode::Chained
        );

        // Clicking Apply commits a single undoable mutation.
        let apply_rect = app.symbol_picker.layout_rects.apply_rect;
        let _ = run_headless_events(
            &mut app,
            120,
            35,
            &[Event::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: apply_rect.x + 1,
                row: apply_rect.y,
                modifiers: KeyModifiers::NONE,
            })],
        );
        assert!(!app.symbol_picker.open);
        assert_eq!(app.config.globals.start_cap, None);
        assert_eq!(app.config.globals.end_cap.as_deref(), Some("\u{e0b6}"));
        assert_eq!(app.config.globals.cap_join, CapJoinMode::Chained);

        // Single Ctrl+Z undoes the entire commit cleanly.
        assert!(app.undo());
        assert_eq!(app.config.globals.start_cap, None);
        assert_eq!(app.config.globals.end_cap, None);
        assert_eq!(app.config.globals.cap_join, CapJoinMode::Standalone);

        // Cancel discards staged mode without mutating config.
        app.open_symbol_picker(
            SymbolPickerTarget::GlobalCap {
                side: CapSide::Start,
                title: "Global Start Cap".to_owned(),
            },
            None,
        );
        assert_eq!(app.symbol_picker.apply_mode, SymbolApplyMode::ThisEdge);
        app.symbol_picker.staged_value = Some("(".to_owned());
        app.symbol_picker
            .set_apply_mode(SymbolApplyMode::CutoutBoth);
        app.refresh_symbol_picker_preview();
        assert_eq!(
            app.effective_preview_config().globals.end_cap.as_deref(),
            Some("(")
        );
        app.cancel_symbol_picker();
        assert_eq!(app.config.globals.start_cap, None);
        assert_eq!(app.config.globals.end_cap, None);

        // Non-GlobalCap targets must NOT render the Apply Mode bar.
        app.open_symbol_picker(cap_target(), None);
        let _ = run_headless_events(&mut app, 120, 35, &[]);
        assert!(app.symbol_picker.layout_rects.apply_mode_rects.is_empty());
        app.cancel_symbol_picker();

        // Nerd Font Off + compact 40x12 renders all 4 compact pills with zero BMP PUA.
        app.config.globals.nerd_font = NerdFontMode::Off;
        app.open_symbol_picker(
            SymbolPickerTarget::GlobalCap {
                side: CapSide::Start,
                title: "Global Start Cap".to_owned(),
            },
            Some("(".to_owned()),
        );
        let narrow_buf = run_headless_events(&mut app, 40, 12, &[]);
        assert_eq!(app.symbol_picker.layout_rects.apply_mode_rects.len(), 4);
        let narrow_text: String = (0..12)
            .map(|y| {
                (0..40)
                    .map(|x| narrow_buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        assert!(
            !contains_bmp_pua(&narrow_text),
            "BMP PUA leaked in SymbolPicker under NerdFontMode::Off"
        );
    }
}
