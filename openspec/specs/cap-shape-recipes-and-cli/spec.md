# cap-shape-recipes-and-cli Specification

## Purpose

Defines the curated Cap Shape recipe catalog (`src/config/cap_shapes.rs`), orthogonal shape application semantics, and active-shape detection shared by CLI and TUI entrypoints.

## Requirements

### Requirement: Curated four-group Cap Shape recipe catalog
`src/config/cap_shapes.rs` SHALL expose `builtin_cap_shapes()` returning 17 deterministic recipes across four categories (`StandaloneSolid`, `SingleCutout`, `ChainedPowerline`, `Outline`) plus `none`, each carrying ID, name, description, category, cap symbols, `capsule_fill`, `cap_join`, spacing defaults, and a PUA-free Nerd Font Off preview string.

#### Scenario: Listing, looking up, and checking Nerd Font Off previews across all curated recipes
- **WHEN** `builtin_cap_shapes()` and `find_cap_shape(id)` are queried across all 17 recipe IDs
- **THEN** every recipe has a unique kebab-case ID, human-readable name, category, valid cap/fill/join/spacing defaults, and a PUA-free (`U+E000..=U+F8FF`-free) Nerd Font Off preview string

### Requirement: Orthogonal cap-shape application and active-shape detection
`apply_cap_shape` SHALL update structural cap/join globals (`start_cap`, `end_cap`, `capsule_fill`, `cap_join`) and shape-appropriate spacing (unless `keep_spacing` is set) without altering `palette`, `fg`, `bg`, `lines`, or terminal preferences, and `detect_cap_shape` SHALL identify the matching curated recipe from `GlobalConfig`.

#### Scenario: Applying a curated shape preserves colors and terminal prefs and round-trips through detect_cap_shape
- **WHEN** `apply_cap_shape` applies `pill`, `ribbon`, `powerline`, `brackets`, and `none` onto a config carrying an active `ThemePalette`, `use_theme_bg: true`, and `nerd_font: On`
- **THEN** caps, `capsule_fill`, `cap_join`, `default_padding`, and `default_separator` update to the recipe's contract, `palette` and terminal preferences stay intact, and `detect_cap_shape` returns the applied recipe ID
