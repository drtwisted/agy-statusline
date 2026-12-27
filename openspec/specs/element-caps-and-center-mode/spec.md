# element-caps-and-center-mode Specification

## Purpose

Defines theme-wide and per-widget element start/end caps, trailing per-widget separator overrides, auto pill-blend cap color inheritance with explicit overrides, directional glyph reflection and viewport-midpoint center-mode mirroring (`literal` and `mirror`), deterministic Nerd Font Off BMP PUA degradation, and the three-phase Tier 3 decomposition of Wave 1.

## Requirements

### Requirement: Effective cap symbol resolution and ANSI control sanitization
Element cap symbol resolution SHALL resolve per-widget `start_cap` / `end_cap` before `GlobalConfig` `start_cap` / `end_cap`, treat explicit empty string (`Some("")`) as suppression of the global cap, strip ANSI escape sequences and ASCII control characters, and return `None` when the sanitized result is empty.

#### Scenario: Resolving inherited, suppressed, and overridden cap symbols
- **WHEN** `GlobalConfig` sets `start_cap: Some("\u{e0b6}")` and widgets specify `start_cap: None`, `start_cap: Some("")`, and `start_cap: Some("▌")`
- **THEN** resolution returns `Some("\u{e0b6}")`, `None`, and `Some("▌")` respectively, stripping any embedded ANSI escapes or ASCII control characters

### Requirement: Auto pill-blend cap coloring with explicit overrides
Rendered `start_cap` and `end_cap` symbols SHALL resolve `outer_bar_bg` as `palette.bg` when `use_theme_bg` is enabled (else `None`), apply explicit `instance` or `globals` cap foreground overrides first, otherwise invert inward cutout solid caps (`fg = outer_bar_bg.or(palette.bg).or(Black), bg = widget.bg`) or pill-blend outward caps (`fg = widget.bg, bg = outer_bar_bg`) whenever `widget.bg` is distinct from `outer_bar_bg`, falling back to `widget.fg` on `outer_bar_bg`.

#### Scenario: Pill-blending solid widget on transparent and themed bar surfaces
- **WHEN** a widget with `bg: "#313244"` resolves outward cap style under `use_theme_bg: false` versus `use_theme_bg: true` (`palette.bg: "#1e1e2e"`) with no explicit cap fg override
- **THEN** cap style resolves to `fg: Some(#313244), bg: None` when transparent and `fg: Some(#313244), bg: Some(#1e1e2e)` when `use_theme_bg` is enabled

#### Scenario: Inverting inward cutout caps on transparent and themed bar surfaces
- **WHEN** a widget with `bg: "#313244"` resolves an inward cutout cap (`U+E0B0` on `Start`, or `U+E0B2` on `End`) under `use_theme_bg: false` and `use_theme_bg: true` (`palette.bg: "#1e1e2e"`)
- **THEN** the inward cutout cap resolves `fg: Some(#1e1e2e), bg: Some(#313244)` (falling back to `BasicColor::Black` fg only when no `palette.bg` exists), and an explicit cap fg override renders on `bg: Some(#313244)`

#### Scenario: Falling back cleanly on transparent widgets or same-bg widgets and honoring explicit overrides
- **WHEN** a widget has `bg: None`, shares `widget.bg == outer_bar_bg`, or specifies `start_cap_fg` / `end_cap_fg`
- **THEN** an explicit cap fg override wins whenever present, and otherwise the cap falls back to `widget.fg` so caps never render invisible

### Requirement: Directional glyph reflection for center-mode mirror
Directional glyph reflection SHALL map paired Powerline/pill glyphs, half-blocks, and paired brackets/chevrons/slashes 1-to-1 to their horizontal mirror counterparts with identical display width and reverse grapheme order for multi-grapheme cap strings, while leaving symmetric symbols unchanged.

#### Scenario: Mirroring directional Powerline, bracket, and multi-grapheme caps preserves width
- **WHEN** directional reflection runs on `"\u{e0b6}"`, `"\u{e0b0}"`, `"\u{e0b8}"`, `"▌"`, `"("`, `"[>"`, and `"│"`
- **THEN** outputs are `"\u{e0b4}"`, `"\u{e0b2}"`, `"\u{e0ba}"`, `"▐"`, `")"`, `"<]"`, and `"│"`, each preserving exact display width and round-tripping back to the original under double reflection

### Requirement: Deterministic Nerd Font Off PUA cap and separator degradation
When Nerd Font is disabled (`nerd_font == false`), PUA degradation SHALL convert solid BMP PUA caps on distinct-`bg` widgets into 1-cell `widget.bg` spaces, convert chained transitions into `"│"` (equal `bg`) or clean boundaries (distinct `bg`), strip solid PUA caps on transparent/same-bg widgets, map thin PUA separators to `│`, `·`, `/`, `\`, and strip all other `U+E000..=U+F8FF` codepoints.

#### Scenario: Degrading solid PUA caps, thin PUA separators, and unknown PUA glyphs cleanly
- **WHEN** Nerd Font Off degradation evaluates outward `"\u{e0b6}"` (with and without distinct widget `bg`), inward cutout `"\u{e0b0}"` on `Start`, chained transitions (distinct vs equal `bg`), `" \u{e0b1} "`, `"\u{e0b5}"`, `"\u{e0b9}"`, `"\u{e0bd}"`, and `"\u{f135}"`
- **THEN** zero `U+E000..=U+F8FF` codepoints remain, outward and inward solid caps produce a 1-cell `widget.bg` space when `has_distinct_widget_bg` is true and empty when false, equal-bg chained boundaries render `"│"`, and thin PUA separators map deterministically to `"│"`, `"·"`, `"/"`, and `"\\"`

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
When `globals.center_mode` is `literal` or `mirror`, elements (or merged capsules / chained runs) whose center falls left of the viewport midpoint SHALL render `<start_cap><body+pad><end_cap>`, while right-of-midpoint units SHALL swap outer caps to `<end_cap><body+pad><start_cap>`, re-evaluate cutout styling on the rendered side, and under `mirror` reflect directional glyphs on outer caps and internal chained boundaries.

#### Scenario: Literal versus Mirror orientation across viewport midpoint
- **WHEN** a bounded line with `start_cap: "\u{e0b6}"`, `end_cap: "\u{e0b0}"`, left widgets, a `flex_spacer`, and right widgets renders under `center_mode: "literal"` versus `center_mode: "mirror"`
- **THEN** left-of-center elements render `"\u{e0b6}".."\u{e0b0}"` in both modes, right-of-center elements render literal `"\u{e0b0}".."\u{e0b6}"` under `literal` (with side-aware cutout styling) and reflected `"\u{e0b2}".."\u{e0b4}"` under `mirror`, and column bounds remain monotonic and width-invariant

#### Scenario: Unbounded width fallback using flex_spacer split
- **WHEN** `center_mode` is active with unbounded terminal width (`effective_width == None`)
- **THEN** elements before the first `flex_spacer` (or all elements when no `flex_spacer` exists) stay Left (`S..E`) and elements after the last `flex_spacer` resolve as Right

#### Scenario: Right-side chained Powerline run reflects boundaries under center_mode mirror
- **WHEN** a `cap_join: chained` line with `end_cap: "\u{e0b0}"`, left widgets, a `flex_spacer`, and right widgets renders under `center_mode: "mirror"`
- **THEN** left-side chained transitions emit right-pointing `"\u{e0b0}"` (`fg = left.bg, bg = right.bg`) while right-side chained transitions emit left-pointing `"\u{e0b2}"` (`fg = right.bg, bg = left.bg`) with mirrored outer run caps

### Requirement: Theme-wide and per-widget cap and separator override schema
`GlobalConfig` and `VisualGlobals` SHALL support `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, `center_mode` (`off`, `literal`, `mirror`, accepting booleans `false`/`true`), `capsule_fill` (`auto`, `on`, `off`), and `cap_join` (`standalone`, `chained`), and `WidgetInstance` SHALL support per-widget `start_cap`, `end_cap`, `separator`, `start_cap_fg`, and `end_cap_fg` overrides under `schemaVersion: 1`.

#### Scenario: Round-tripping omitted, suppressed, and custom cap and separator overrides
- **WHEN** a `schemaVersion: 1` config specifies global `start_cap`, `end_cap`, `center_mode: "literal"`, `capsule_fill: "on"`, `cap_join: "chained"`, and widgets with omitted, `""`, and custom `start_cap`/`end_cap`/`separator` values
- **THEN** serialization omits `None` and default keys (`center_mode: off`, `capsule_fill: auto`, `cap_join: standalone`), preserves explicit `""` suppression verbatim, deserializes legacy configs without these keys to defaults (`None` / `off` / `auto` / `standalone`), and accepts JSON `"center_mode": true` as `literal`

### Requirement: Wave 1 three-phase atomic decomposition
Wave 1 (`epic-5-themes-and-caps-wave-1-caps-and-center-mode`) SHALL decompose into three sequential, independently verifiable Tier 3 phase handoffs preserving the full wave prefix: `epic-5-themes-and-caps-wave-1-phase-1-caps-and-center-mode-schema`, `epic-5-themes-and-caps-wave-1-phase-2-cap-styling-and-nerd-font-fallback`, and `epic-5-themes-and-caps-wave-1-phase-3-layout-caps-separators-and-center-mode`.

#### Scenario: Verifying Wave 1 phase handoff scaffolding
- **WHEN** Wave 1 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase handoffs exist under `openspec/changes/` with `proposal` done, `isPlanningComplete: false`, and concrete file/test scopes tied back to Wave 1

### Requirement: Solid-cap classification and capsule-mode surface resolution with separator isolation
The style engine SHALL classify solid cap glyphs separately from outline/ASCII symbols, activate capsule fill when `cap_join == chained`, `capsule_fill == on`, or `capsule_fill == auto` with a solid cap, resolve active element `bg` via `instance.bg -> inherited.bg -> globals.bg -> palette.surface/surface_alt -> Ansi256(237)/Ansi256(239)` with separators isolated on `outer_bar_bg`, and preserve legacy non-capped `globals.bg` behavior when inactive.

#### Scenario: Capsule-mode element fill and separator gap isolation versus legacy high-contrast preservation
- **WHEN** element and separator styles resolve under capsule mode active (`use_theme_bg: false` and `use_theme_bg: true`, with `globals.bg` unset versus explicitly set, and with `alt_surface` false versus true) versus capsule mode inactive (non-capped `high-contrast` with `globals.bg: Black` or outline caps under `capsule_fill: auto`)
- **THEN** active capsule mode fills widget bodies with `globals.bg` before `palette.surface` / `palette.surface_alt` / neutral fallback (`Ansi256(237)` / `Ansi256(239)`) while keeping separator `bg` strictly at `outer_bar_bg`, and inactive capsule mode retains legacy `outer_bar_bg.or(globals.bg)` on both widgets and separators
