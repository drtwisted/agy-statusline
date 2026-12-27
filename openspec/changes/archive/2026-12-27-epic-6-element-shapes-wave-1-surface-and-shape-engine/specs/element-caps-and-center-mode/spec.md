## MODIFIED Requirements

### Requirement: Auto pill-blend cap coloring with explicit overrides
Rendered `start_cap` and `end_cap` symbols SHALL resolve `outer_bar_bg` as `palette.bg` when `use_theme_bg` is enabled (else `None`), apply explicit `instance` or `globals` cap foreground overrides first, otherwise invert inward cutout solid caps (`fg = outer_bar_bg.or(palette.bg).or(Black), bg = widget.bg`) or pill-blend outward caps (`fg = widget.bg, bg = outer_bar_bg`) whenever `widget.bg` is distinct from `outer_bar_bg`, falling back to `widget.fg` on `outer_bar_bg`.

#### Scenario: Pill-blending solid widget on transparent and themed bar surfaces
- **WHEN** a widget with `bg: "#313244"` resolves outward cap style under `use_theme_bg: false` versus `use_theme_bg: true` (`palette.bg: "#1e1e2e"`) with no explicit cap fg override
- **THEN** cap style resolves to `fg: Some(#313244), bg: None` when transparent and `fg: Some(#313244), bg: Some(#1e1e2e)` when `use_theme_bg` is enabled

#### Scenario: Inverting inward cutout caps on transparent and themed bar surfaces
- **WHEN** a widget with `bg: "#313244"` resolves an inward cutout cap (`U+E0B0` on `Start`) under `use_theme_bg: false` and `use_theme_bg: true` (`palette.bg: "#1e1e2e"`)
- **THEN** the inward cutout cap resolves `fg: Some(#1e1e2e), bg: Some(#313244)` (falling back to `BasicColor::Black` fg only when no `palette.bg` exists)

#### Scenario: Falling back cleanly on transparent widgets or same-bg widgets and honoring explicit overrides
- **WHEN** a widget has `bg: None`, shares `widget.bg == outer_bar_bg`, or specifies `start_cap_fg` / `end_cap_fg`
- **THEN** an explicit cap fg override wins whenever present, and otherwise the cap falls back to `widget.fg` so caps never render invisible

### Requirement: Deterministic Nerd Font Off PUA cap and separator degradation
When Nerd Font is disabled (`nerd_font == false`), PUA degradation SHALL convert outward and inward solid BMP PUA Powerline/pill caps on widgets with a distinct resolved `bg` into 1-cell `widget.bg` spaces, convert chained solid Powerline transitions into `"│"` (when adjacent `bg` matches) or clean boundary transitions (when distinct), strip solid PUA caps on transparent widgets, map thin PUA separators to `│`, `·`, `/`, `\`, and strip all remaining `U+E000..=U+F8FF` codepoints.

#### Scenario: Degrading solid PUA caps, thin PUA separators, and unknown PUA glyphs cleanly
- **WHEN** Nerd Font Off degradation evaluates `"\u{e0b6}"` (with and without distinct widget `bg`), inward cutout `"\u{e0b0}"`, chained transitions (distinct vs equal `bg`), `" \u{e0b1} "`, `"\u{e0b5}"`, `"\u{e0b9}"`, `"\u{e0bd}"`, and `"\u{f135}"`
- **THEN** zero `U+E000..=U+F8FF` codepoints remain, outward and inward solid caps produce 1-cell `widget.bg` spaces when `has_distinct_widget_bg` is true and empty when false, equal-bg chained boundaries render `"│"`, and thin PUA separators map deterministically to `"│"`, `"·"`, `"/"`, and `"\\"`

### Requirement: Theme-wide and per-widget cap and separator override schema
`GlobalConfig` and `VisualGlobals` SHALL support optional `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, `center_mode` (`off` default, `literal`, `mirror`, accepting booleans `false`/`true`), `capsule_fill` (`auto` default, `on`, `off`), and `cap_join` (`standalone` default, `chained`), and `WidgetInstance` SHALL support optional `start_cap`, `end_cap`, `separator`, `start_cap_fg`, and `end_cap_fg` overrides under `schemaVersion: 1`.

#### Scenario: Round-tripping omitted, suppressed, and custom cap and separator overrides
- **WHEN** a `schemaVersion: 1` config specifies global `start_cap`, `end_cap`, `center_mode: "literal"`, `capsule_fill: "on"`, `cap_join: "chained"`, and widgets with omitted, `""`, and custom `start_cap`/`end_cap`/`separator` values
- **THEN** serialization omits `None` and default keys, preserves explicit `""` suppression verbatim, deserializes legacy configs without these keys to defaults (`None` / `off` / `auto` / `standalone`), and accepts JSON `"center_mode": true` as `literal`
