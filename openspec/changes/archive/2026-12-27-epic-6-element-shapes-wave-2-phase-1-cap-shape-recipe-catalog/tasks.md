# Tasks

## 1. Curated Cap Shape Recipe Catalog

- [x] 1.1 Create `src/config/cap_shapes.rs` and re-export from `src/config/mod.rs` with `CapShapeCategory`, `CapShapeRecipe` (`Serialize`), and `builtin_cap_shapes()` returning all 17 curated recipes (`pill`, `arrow`, `slant-lower`, `slant-upper`, `trapezoid`, `flame`, `half-block`, `ribbon`, `parallelogram-right`, `parallelogram-left`, `powerline`, `powerline-round`, `powerline-slant`, `parens`, `brackets`, `chevrons`, `none`) with full rustdocs (`cargo test --lib config::cap_shapes`).
- [x] 1.2 Implement `find_cap_shape`, `apply_cap_shape(globals, recipe, keep_spacing)`, and `detect_cap_shape(globals)` in `src/config/cap_shapes.rs`, preserving palette/colors/terminal preferences, applying shape-appropriate spacing unless `keep_spacing` is `true`, and clearing `start_cap_fg`/`end_cap_fg` on `none` (`cargo test --lib config::cap_shapes`).
- [x] 1.3 Add comprehensive unit tests in `src/config/cap_shapes.rs` verifying all 17 IDs and ordering, `find_cap_shape` case-insensitivity and unknown lookup, `apply_cap_shape` + `detect_cap_shape` round-trip (with `keep_spacing: false` and `true`), color/palette/env preservation, `nf_off_preview` zero BMP PUA (`U+E000..=U+F8FF`), and cross-checks against `render::caps::{contains_solid_cap_glyph, is_inward_cutout_cap}` (`cargo test --lib config::cap_shapes`).
- [x] 1.4 Run full config + workspace test suite and strict clippy (`cargo test --lib config:: && cargo test && cargo clippy --all-targets -- -D warnings`) and confirm zero warnings or regressions.

## Workflow follow-up

- Run independent Step 2 verification and strict decision validation (`decisions.py validate --change epic-6-element-shapes-wave-2-phase-1-cap-shape-recipe-catalog --strict`).
- Sync delta specs, archive `epic-6-element-shapes-wave-2-phase-1-cap-shape-recipe-catalog`, sync decisions, and tick task `2.1` in `openspec/changes/epic-6-element-shapes-wave-2-cap-presets-and-cli/tasks.md`.
