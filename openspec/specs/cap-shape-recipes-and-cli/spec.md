# cap-shape-recipes-and-cli Specification

## Purpose

Defines the curated Cap Shape recipe catalog (`src/config/cap_shapes.rs`), orthogonal shape application and active-shape detection semantics, and the top-level `agy-statusline caps` CLI subcommand (`list`, `show`, `apply`, `set`, `clear`) for quick, scriptable element-shape configuration.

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

### Requirement: Top-level agy-statusline caps CLI subcommand
The CLI SHALL provide a top-level `agy-statusline caps` subcommand with `list`, `show`, `apply <recipe>`, `set`, and `clear` actions supporting `--json` on read actions, `--center-mode`/`--fill`/`--join`/`--start`/`--end`/`--single`/`--keep-spacing` flags, strict read-only inspection on `show`, atomic persistence preserving `_local` and corrupt-file protection on mutating actions, and exit-code-`2` usage errors under non-TTY `stdin`.

#### Scenario: Listing, inspecting, applying, setting, and clearing cap shapes via CLI
- **WHEN** a user runs `agy-statusline caps list --json`, `agy-statusline caps apply ribbon --center-mode mirror`, `agy-statusline caps show --json`, `agy-statusline caps set --single "\u{e0b8}" --fill on`, `agy-statusline caps clear`, and `agy-statusline caps --unknown-flag` under non-TTY `stdin`
- **THEN** `list` outputs all 17 recipes cleanly, `apply` and `set` atomically update `settings.json` while preserving `_local` and colors, `show` reports the active shape strictly read-only, `clear` resets caps and spacing cleanly, corrupt target configs refuse mutation with exit `1`, and unknown flags exit `2`

### Requirement: Wave 2 three-phase atomic decomposition
Wave 2 (`epic-6-element-shapes-wave-2-cap-presets-and-cli`) SHALL decompose into three sequential, independently verifiable Tier 3 phase handoffs preserving the full wave prefix: `epic-6-element-shapes-wave-2-phase-1-cap-shape-recipe-catalog`, `epic-6-element-shapes-wave-2-phase-2-surface-presets-and-snapshots`, and `epic-6-element-shapes-wave-2-phase-3-cli-caps-subcommand`.

#### Scenario: Verifying Wave 2 phase handoff scaffolding
- **WHEN** Wave 2 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase handoffs exist under `openspec/changes/` and appear in `openspec list` with concrete file and test scopes tied back to Wave 2
