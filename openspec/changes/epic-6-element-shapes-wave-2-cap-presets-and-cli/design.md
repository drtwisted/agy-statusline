# Design

## Context

Wave 1 (`epic-6-element-shapes-wave-1-surface-and-shape-engine`) delivered `CapsuleFillMode`, `CapJoinMode`, `ThemePalette.surface` / `surface_alt` across all 16 built-in Color palettes, automatic inward cutout cap inversion, separator `bg` isolation, and seamless chained Powerline transitions in the layout engine.

Wave 2 builds three user-facing and reusable layers directly on top of Wave 1:
1. A pure curated Cap Shape recipe catalog (`src/config/cap_shapes.rs`) shared by both the CLI and Wave 3's TUI Settings selector.
2. Surface-backed built-in presets in `src/config/presets.rs` (removing hardcoded `with_pill_bg()` widget stamps from all 5 pilled presets and upgrading `powerline` / `kanagawa-powerline` to true `CapJoinMode::Chained` Powerline strips).
3. A top-level `agy-statusline caps` CLI subcommand (`src/cli/caps_cmd.rs` wired in `src/cli/mod.rs`).

## Goals / Non-Goals

**Goals:**
- Provide a single, deterministic 17-entry (`16` shapes + `none`) Cap Shape recipe catalog covering Standalone Solids, Single-Symbol Cutouts, Chained Powerline Strips, Outline Wraps, and Reset (`none`), with shape-appropriate spacing defaults and PUA-free Nerd Font Off preview text.
- Refactor `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` to remove hardcoded per-widget `with_pill_bg()` overrides so they inherit `palette.surface` dynamically, and upgrade `powerline` / `kanagawa-powerline` to `cap_join: Chained` (`end_cap: "\u{e0b0}"`).
- Expose top-level `agy-statusline caps` (`list`, `show`, `apply`, `set`, `clear`) matching the ergonomics, safety guards, and non-TTY exit-code-`2` routing of `agy-statusline theme`.
- Lock updated golden snapshots and verify multi-color-level downsampling, WCAG contrast, orthogonal Layout × Color composition, and Nerd Font Off PUA-free parity across all 31 built-in presets.

**Non-Goals:**
- Interactive TUI Settings Cap Style selector, Symbol Picker changes, or `Themes`/`Inspector` chrome updates (deferred to Wave 3).
- Adding new built-in preset IDs beyond the existing 31 presets.

## Decisions

### Decision 1: Curated 4-group Cap Shape recipe catalog with shape-appropriate spacing (`src/config/cap_shapes.rs`)
- **Choice**: Define `CapShapeCategory` (`StandaloneSolid`, `SingleCutout`, `ChainedPowerline`, `Outline`, `None`) and `CapShapeRecipe` in `src/config/cap_shapes.rs` with 17 static entries:
  - **Standalone Solids** (`default_padding: 0`, `default_separator: Some(" ")`, `capsule_fill: Auto`, `cap_join: Standalone`):
    - `pill` (`\u{e0b6}` / `\u{e0b4}`, NF-off preview `" a  b "`)
    - `arrow` (`\u{e0b2}` / `\u{e0b0}`, NF-off preview `" a  b "`)
    - `slant-lower` (`\u{e0ba}` / `\u{e0b8}`, NF-off preview `" a  b "`)
    - `slant-upper` (`\u{e0be}` / `\u{e0bc}`, NF-off preview `" a  b "`)
    - `trapezoid` (`\u{e0ba}` / `\u{e0bc}`, NF-off preview `" a  b "`)
    - `flame` (`\u{e0c2}` / `\u{e0c0}`, NF-off preview `" a  b "`)
    - `half-block` (`▐` / `▌`, NF-off preview `"▐a▌ ▐b▌"`)
  - **Single-Symbol Cutouts** (`default_padding: 0`, `default_separator: Some(" ")`, `capsule_fill: Auto`, `cap_join: Standalone`):
    - `ribbon` (`\u{e0b0}` / `\u{e0b0}`, NF-off preview `" a  b "`)
    - `parallelogram-right` (`\u{e0b8}` / `\u{e0b8}`, NF-off preview `" a  b "`)
    - `parallelogram-left` (`\u{e0bc}` / `\u{e0bc}`, NF-off preview `" a  b "`)
  - **Chained Powerline** (`default_padding: 1`, `default_separator: None`, `capsule_fill: Auto`, `cap_join: Chained`):
    - `powerline` (`None` / `\u{e0b0}`, NF-off preview `" a │ b "`)
    - `powerline-round` (`None` / `\u{e0b4}`, NF-off preview `" a │ b "`)
    - `powerline-slant` (`None` / `\u{e0b8}`, NF-off preview `" a │ b "`)
  - **Outline Wraps** (`default_padding: 0`, `default_separator: Some(" ")`, `capsule_fill: Auto`, `cap_join: Standalone`):
    - `parens` (`(` / `)`, NF-off preview `"(a) (b)"`)
    - `brackets` (`[` / `]`, NF-off preview `"[a] [b]"`)
    - `chevrons` (`‹` / `›`, NF-off preview `"‹a› ‹b›"`)
  - **Reset**:
    - `none` (`None` / `None`, `default_padding: 1`, `default_separator: Some(" | ")`, `capsule_fill: Auto`, `cap_join: Standalone`, NF-off preview `" a | b "`)
  - `apply_cap_shape(globals, recipe, keep_spacing: bool)` updates `start_cap`, `end_cap`, `capsule_fill`, `cap_join` (and clears `start_cap_fg`/`end_cap_fg` only when applying `none` or `caps clear`), updating `default_padding` and `default_separator` unless `keep_spacing == true`, while leaving `palette`, `fg`, `bg`, `use_theme_bg`, `nerd_font`, `color_level`, and `number_format` untouched.
  - `detect_cap_shape(globals) -> Option<&'static CapShapeRecipe>` matches `(start_cap, end_cap, cap_join)` against the catalog (returning `Some(none)` when both caps are empty/None and `cap_join == Standalone`, or `None` when a custom cap combination is active).
- **Rationale**: Gives CLI and Wave 3 TUI Settings a single zero-allocation catalog with immediate shape recognition and clean spacing out of the box, while `--keep-spacing` provides an escape hatch for custom padding/separator setups.
- **Alternatives considered**:
  - *Smaller 8-recipe catalog*: rejected because Wave 1 already supports trapezoids, flames, half-blocks, upper/lower slants, parallelograms, and outline wraps natively.
  - *Never touching padding/separator*: rejected because leaving `default_separator: " | "` on rounded pills or chained Powerline strips produces broken gaps.

### Decision 2: Refactor all 5 pilled presets off `with_pill_bg()` and upgrade `powerline` / `kanagawa-powerline` to `cap_join: Chained`
- **Choice**:
  - Delete `with_pill_bg()` in `src/config/presets.rs`; `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` leave every widget's `bg: None` and rely on Wave 1's `capsule_fill: Auto` + `palette.surface` (falling back to `Ansi256(237)` on unstyled `pilled`).
  - Update `builtin_powerline()` (and thus `builtin_kanagawa_powerline()`) to set `cap_join: CapJoinMode::Chained`, `end_cap: Some("\u{e0b0}")`, `default_padding: PaddingSpec::uniform(1)`, and `default_separator: None` (updating `powerline` / `kanagawa-powerline` golden snapshots accordingly while keeping legacy `nerd-font` on `\u{e0b1}` thin separators).
- **Rationale**: Eliminates hardcoded widget backgrounds that broke Color theme switching, gives newly added widgets automatic pill/Powerline styling, and makes the flagship `powerline` / `kanagawa-powerline` presets showcase Wave 1's alternating-surface chained Powerline engine natively.
- **Alternatives considered**:
  - *Keeping legacy `powerline` as thin `\u{e0b1}` and adding separate `powerline-chained` presets*: rejected to avoid preset bloat when `nerd-font` already preserves the thin `\u{e0b1}` style.

### Decision 3: Top-level `agy-statusline caps` CLI subcommand (`src/cli/caps_cmd.rs`)
- **Choice**: Add `Command::Caps(CapsArgs)` in `src/cli/mod.rs` with subcommands:
  - `caps list [--json]`: prints grouped table or structured JSON array of all 17 recipes.
  - `caps show [--json]`: strictly read-only inspection via `inspect_config_read_only`; prints detected recipe ID (or `"custom"`), `start_cap`, `end_cap`, `capsule_fill`, `cap_join`, `center_mode`, `default_padding`, `default_separator`.
  - `caps apply <recipe> [--center-mode <off|literal|mirror>] [--fill <auto|on|off>] [--keep-spacing]`: looks up `<recipe>` via `find_cap_shape`, applies via `apply_cap_shape` plus optional overrides, and persists atomically via `save_config` (preserving `_local` and refusing corrupt target configs).
  - `caps set [--start <sym>] [--end <sym>] [--single <sym>] [--fill <auto|on|off>] [--join <standalone|chained>] [--center-mode <off|literal|mirror>]`: requires at least one mutation flag; `--single <sym>` conflicts with `--start`/`--end` and sets `(Some(sym), Some(sym))` in standalone mode or `(None, Some(sym))` when `--join chained` (or active `cap_join == Chained`) so single-symbol ribbons and chained arrows both work in one flag; passing `""` to `--start`/`--end` clears that global cap (`None`).
  - `caps clear [--keep-spacing]`: resets caps, cap fg overrides, `capsule_fill: Auto`, `cap_join: Standalone`, `center_mode: Off`, and restores default spacing unless `--keep-spacing`.
- **Rationale**: Mirrors `agy-statusline theme` cleanly as a first-class top-level command with full scripting (`--json`, exit codes `0`/`1`/`2`) and zero interactive terminal side effects.
- **Alternatives considered**:
  - *Nesting under `theme caps` or adding a new `config` wrapper*: rejected because `agy-statusline` has no `config` subcommand and `caps` is a distinct, frequent layout operation.

### Decision 4: Atomic Three-Phase Decomposition
Wave 2 decomposes into three sequential, independently verifiable Tier 3 phase handoffs preserving `<wave-prefix>` (`epic-6-element-shapes-wave-2`):

1. **`epic-6-element-shapes-wave-2-phase-1-cap-shape-recipe-catalog`**:
   - Create `src/config/cap_shapes.rs` (re-exported from `src/config/mod.rs`) with `CapShapeCategory`, `CapShapeRecipe`, `builtin_cap_shapes()`, `find_cap_shape()`, `apply_cap_shape()`, and `detect_cap_shape()`.
   - Add thorough unit tests in `src/config/cap_shapes.rs` covering all 17 entries, spacing behavior (`keep_spacing` false/true), color/palette/env preservation, detection round-tripping, and PUA-free NF-off previews.
2. **`epic-6-element-shapes-wave-2-phase-2-surface-presets-and-snapshots`**:
   - Remove `with_pill_bg()` from `src/config/presets.rs` across all 5 pilled presets (`pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, `center-pilled`) and upgrade `powerline` / `kanagawa-powerline` to `cap_join: CapJoinMode::Chained` with `end_cap: "\u{e0b0}"`.
   - Update unit tests, orthogonal `pilled`/`powerline` × `Color` composition tests, multi-color-level downsampling tests, Nerd Font Off PUA-free assertions, and golden snapshots across `src/config/presets.rs`, `tests/config_presets_and_transfer.rs`, and `tests/render_engine_integration.rs`.
3. **`epic-6-element-shapes-wave-2-phase-3-cli-caps-subcommand`**:
   - Implement `src/cli/caps_cmd.rs` and wire `Command::Caps(CapsArgs)` into `src/cli/mod.rs` (including non-TTY exit-code-`2` flag routing and `show` read-only guarantees).
   - Add unit tests in `src/cli/caps_cmd.rs` and CLI E2E integration tests in `tests/cli_caps.rs` covering `list`, `show`, `apply`, `set`, `clear`, `--json`, `_local` preservation, corrupt-config safety, and `preview` integration.

## Risks / Trade-offs

- **Updating `powerline` and `kanagawa-powerline` golden snapshots**: Upgrading `powerline` / `kanagawa-powerline` to `cap_join: Chained` intentionally changes their rendered output from thin `\u{e0b1}` separators to alternating-surface solid Powerline arrows (`\u{e0b0}`). *Mitigation*: Phase 2 explicitly audits and updates `powerline` and `kanagawa-powerline` golden snapshots and tests while preserving all 6 legacy non-powerline golden snapshots (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) pixel-identical.
- **Passing raw Unicode PUA symbols on the command line via `caps set --start/--end/--single`**: Users may prefer readable names rather than pasting raw `\u{e0b0}` glyphs. *Mitigation*: `caps apply <recipe>` handles all 16 common Powerline/cutout/outline shapes by plain ASCII kebab-case ID (`pill`, `ribbon`, `powerline`, `slant-lower`, etc.), while `caps set` remains available for arbitrary custom symbols.
