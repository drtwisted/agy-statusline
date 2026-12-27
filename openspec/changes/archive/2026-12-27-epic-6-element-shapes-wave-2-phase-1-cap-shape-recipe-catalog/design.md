# Design

## Context

See `proposal.md` and `openspec/changes/epic-6-element-shapes-wave-2-cap-presets-and-cli/design.md`. Phase 1 implements the pure, zero-allocation curated Cap Shape recipe catalog in `src/config/cap_shapes.rs` and re-exports it from `src/config/mod.rs` so Phase 2 presets, Phase 3 `agy-statusline caps`, and Wave 3's TUI Settings Cap Style selector all share one authoritative source of truth.

## Goals / Non-Goals

**Goals:**
- Define `CapShapeCategory` (`StandaloneSolid`, `SingleCutout`, `ChainedPowerline`, `Outline`, `None`) with `as_str()` / `label()` and `Serialize` (`snake_case`).
- Define `CapShapeRecipe` with static metadata (`id`, `name`, `description`, `category`, `start_cap: Option<&'static str>`, `end_cap: Option<&'static str>`, `capsule_fill: CapsuleFillMode`, `cap_join: CapJoinMode`, `default_padding: PaddingSpec`, `default_separator: Option<&'static str>`, `nf_off_preview: &'static str`) and `Serialize` so `caps list --json` can serialize directly.
- Expose `builtin_cap_shapes() -> &'static [CapShapeRecipe]` (17 entries), `find_cap_shape(id: &str) -> Option<&'static CapShapeRecipe>` (case-insensitive ASCII lookup), `apply_cap_shape(globals: &mut GlobalConfig, recipe: &CapShapeRecipe, keep_spacing: bool)`, and `detect_cap_shape(globals: &GlobalConfig) -> Option<&'static CapShapeRecipe>`.
- Cover all 17 entries, spacing vs `keep_spacing`, orthogonal preservation, detection round-tripping, and PUA-free `nf_off_preview` invariants with unit tests.

**Non-Goals:**
- Refactoring built-in presets in `src/config/presets.rs` (Phase 2).
- Adding CLI subcommands in `src/cli/` (Phase 3).

## Decisions

### Decision 1: Static `&'static [CapShapeRecipe]` table with `Serialize`
- **Choice**: Store all 17 recipes as a `const BUILTIN_CAP_SHAPES: &[CapShapeRecipe]` slice with `#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]`.
- **Rationale**: Zero heap allocations for catalog queries, direct `serde_json` serialization for `caps list --json`, and `Copy` ergonomics for TUI/CLI callers.

### Decision 2: `detect_cap_shape` normalized matching
- **Choice**: Match `(normalized_start_cap, normalized_end_cap, globals.cap_join)` where `Some("")` is normalized to `None`. Match `none` when `start == None && end == None && cap_join == CapJoinMode::Standalone`. Return `None` for any custom cap pair not in the 17-entry catalog.
- **Rationale**: Keeps `caps show` and Wave 3 TUI Settings accurately recognizing active recipes even if users customized `default_padding`, `default_separator`, or `center_mode`, while cleanly reporting `"custom"` when arbitrary glyphs are set.

### Decision 3: `apply_cap_shape` clears cap fg overrides only on `none`
- **Choice**: Applying a shape updates `start_cap`, `end_cap`, `capsule_fill`, `cap_join`, and (when `!keep_spacing`) `default_padding` and `default_separator`. Applying `none` (`CapShapeCategory::None`) also clears `start_cap_fg` and `end_cap_fg` so resetting back to plain separators leaves no stale cap colors; applying non-`none` shapes preserves user `start_cap_fg` / `end_cap_fg` overrides.
- **Rationale**: Switching between shapes (e.g., `pill` -> `slant-lower`) keeps deliberate cap accent overrides intact while resetting via `none` gives a clean slate.

## Risks / Trade-offs

- **Exact glyph consistency with Wave 1 `caps.rs` solid/inward tables** → Mitigation: Verify in unit tests that every `StandaloneSolid` and `SingleCutout` recipe's caps classify via `contains_solid_cap_glyph` (`true`), every `SingleCutout` recipe's `start_cap` satisfies `is_inward_cutout_cap(..., CapSide::Start)` (`true`), and every `Outline` recipe's caps satisfy `contains_solid_cap_glyph` (`false`).
