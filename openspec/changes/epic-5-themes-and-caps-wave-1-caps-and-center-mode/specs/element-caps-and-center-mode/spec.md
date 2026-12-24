## Purpose

Defines theme-wide and per-widget element start/end caps, trailing per-widget separator overrides, auto pill-blend cap color inheritance with explicit overrides, viewport-midpoint center-mode cap mirroring (`literal` and `mirror`), deterministic Nerd Font Off PUA degradation, and the three-phase Tier 3 decomposition of Wave 1.

## ADDED Requirements

### Requirement: Theme-wide and per-widget cap and separator override schema
`GlobalConfig` and `VisualGlobals` SHALL support optional `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, and `center_mode` (`off` default, `literal`, or `mirror`, also deserializing JSON booleans `false` as `off` and `true` as `literal`), and `WidgetInstance` SHALL support optional `start_cap`, `end_cap`, `separator`, `start_cap_fg`, and `end_cap_fg` overrides where omitted inherits global, `""` suppresses global, and non-empty overrides global under `schemaVersion: 1`.

#### Scenario: Round-tripping omitted, suppressed, and custom cap and separator overrides
- **WHEN** a `schemaVersion: 1` config specifies global `start_cap`, `end_cap`, `center_mode: "literal"`, and widgets with omitted, `""`, and custom `start_cap`/`end_cap`/`separator` values
- **THEN** serialization omits `None` keys, preserves explicit `""` suppression verbatim, deserializes legacy configs without these keys to defaults (`None` / `off`), and accepts JSON `"center_mode": true` as `literal`

### Requirement: Auto pill-blend cap coloring with explicit overrides
Rendered `start_cap` and `end_cap` symbols SHALL resolve colors by applying explicit `instance` or `globals` cap foreground overrides first, otherwise auto pill-blending (`cap.fg = widget.bg`, `cap.bg = outer_bar_bg`) whenever `widget.bg` is present and distinct from `outer_bar_bg`, and otherwise falling back to `widget.fg` on `outer_bar_bg`.

#### Scenario: Pill-blending solid widget on transparent and themed bar surfaces
- **WHEN** a widget with `bg: "#313244"` renders with `use_theme_bg: false` versus `use_theme_bg: true` (`palette.bg: "#1e1e2e"`) and no explicit cap color override
- **THEN** caps render with `fg = #313244` and `bg = None` when transparent, and `fg = #313244` and `bg = #1e1e2e` when `use_theme_bg` is enabled

#### Scenario: Falling back cleanly on transparent widgets or same-bg widgets and honoring explicit overrides
- **WHEN** a widget has `bg: None`, shares `widget.bg == outer_bar_bg`, or specifies `start_cap_fg` / `end_cap_fg`
- **THEN** an explicit cap fg override wins whenever present, and otherwise the cap falls back to `widget.fg` so caps never render invisible

### Requirement: Outer-capsule cap wrapping for merged widget groups
When adjacent widgets are joined via `MergeMode::Merge` or `MergeMode::MergeNoPadding`, the layout engine SHALL wrap the contiguous merged group as one outer capsule using the leading widget's resolved `start_cap` on the left edge and the trailing widget's resolved `end_cap` on the right edge, suppressing inner caps at merged boundaries.

#### Scenario: Merged pair renders one seamless outer capsule
- **WHEN** widget B merges into widget A (`merge: "merge"` or `"merge_no_padding"`) under global `start_cap` and `end_cap`
- **THEN** `start_cap` emits only before widget A, `end_cap` emits only after widget B, no caps emit between A and B, and each cap run belongs to its adjacent widget's `WidgetHitSpan`

### Requirement: Trailing per-widget separator override precedence
Between two adjacent non-merged content widgets, separator resolution SHALL apply an explicit `separator` widget first, then `left_instance.separator` (`Some("")` suppresses any separator; `Some(sym)` renders `sym`), and finally `globals.default_separator`.

#### Scenario: Suppressing or customizing the trailing separator of one widget
- **WHEN** widget A sets `separator: Some("")`, widget B sets `separator: Some(" :: ")`, and `globals.default_separator` is `Some(" | ")`
- **THEN** no separator renders between A and B, `" :: "` renders between B and C, and an explicit `separator` widget placed between any pair still supersedes the widget override

### Requirement: Viewport-midpoint center-mode cap orientation
When `globals.center_mode` is `literal` or `mirror`, each surviving element (or merged capsule) whose rendered horizontal center falls left of the viewport midpoint (`center < width / 2`) SHALL render `<start_cap><body+pad><end_cap>`, while elements at or right of the midpoint (`center >= width / 2`) SHALL swap cap slots to `<end_cap><body+pad><start_cap>`, additionally reflecting known directional glyph pairs only under `mirror`.

#### Scenario: Literal versus Mirror orientation across viewport midpoint
- **WHEN** a bounded line with `start_cap: "\u{e0b6}"`, `end_cap: "\u{e0b0}"`, left widgets, a `flex_spacer`, and right widgets renders under `center_mode: "literal"` versus `center_mode: "mirror"`
- **THEN** left-of-center elements render `"\u{e0b6}".."\u{e0b0}"` in both modes, right-of-center elements render literal `"\u{e0b0}".."\u{e0b6}"` under `literal` and reflected `"\u{e0b2}".."\u{e0b4}"` under `mirror`, and column bounds remain monotonic and width-invariant

#### Scenario: Unbounded width fallback using flex_spacer split
- **WHEN** `center_mode` is active with unbounded terminal width (`effective_width == None`)
- **THEN** elements before the first `flex_spacer` (or all elements when no `flex_spacer` exists) stay Left (`S..E`) and elements after the last `flex_spacer` resolve as Right

### Requirement: Deterministic Nerd Font Off PUA cap and separator degradation
When Nerd Font is disabled (`nerd_font == false`), the rendering engine SHALL degrade solid BMP PUA Powerline/pill caps on widgets with a distinct resolved `bg` into 1-cell padded `widget.bg` spaces, map thin PUA separators to deterministic ASCII/UTF-8 glyphs (`|`, `/`, `\`, `·`), and strip all remaining BMP PUA (`U+E000..=U+F8FF`) codepoints in caps and separators.

#### Scenario: Zero PUA leakage and preserved pill width when Nerd Font is Off
- **WHEN** a status line configured with `start_cap: "\u{e0b6}"`, `end_cap: "\u{e0b4}"`, and `default_separator: " \u{e0b1} "` renders with `nerd_font == false`
- **THEN** rendered output contains zero `U+E000..=U+F8FF` codepoints, widgets with a distinct `bg` preserve pill width via 1-cell `widget.bg` cap spaces, transparent widgets strip solid PUA caps cleanly, and `\u{e0b1}` degrades to `"│"`

### Requirement: Wave 1 three-phase atomic decomposition
Wave 1 (`epic-5-themes-and-caps-wave-1-caps-and-center-mode`) SHALL decompose into three sequential, independently verifiable Tier 3 phase handoffs preserving the full wave prefix: `epic-5-themes-and-caps-wave-1-phase-1-caps-and-center-mode-schema`, `epic-5-themes-and-caps-wave-1-phase-2-cap-styling-and-nerd-font-fallback`, and `epic-5-themes-and-caps-wave-1-phase-3-layout-caps-separators-and-center-mode`.

#### Scenario: Verifying Wave 1 phase handoff scaffolding
- **WHEN** Wave 1 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase handoffs exist under `openspec/changes/` with `proposal` done, `isPlanningComplete: false`, and concrete file/test scopes tied back to Wave 1
