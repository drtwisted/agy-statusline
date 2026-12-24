# Tasks

## 1. OpenSpec Workflow Configuration

- [x] 1.1 Populate `openspec/config.yaml` with concise project `context` (<12 lines designating `AGENTS.md`, `docs/tui-ux-guidelines.md`, and `openspec/specs/tui-rounded-design-system/spec.md` as authoritative for workbench TUI visual chrome over legacy `[Brackets]` phrasing) and conditional per-artifact `rules` (`proposal`, `specs`, `design`, `tasks`, 2–3 crisp bullets each prefixed with `"When touching src/tui/..."`), and verify `openspec instructions proposal --change epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc --json` returns the populated `context` and `rules` and `openspec validate --specs --strict --report findings` passes.

## 2. Module Rustdoc Alignment

- [x] 2.1 Update the module-level `//!` rustdoc in `src/tui/style.rs` (docs only, zero runtime code changes) to document the canonical Option A rounded design-system principles, all 16 public primitives grouped by purpose, tight `label + 2` pill & `cap_bg` blending, fixed/compact selected action pill slots, right-capped selected rows with `lift_selected_row_contrast`, split-edge zero-jitter form rows with dimmed `·` leaders, semantic boolean/tri-state controls, zero square-bracket chrome, and Nerd Font Off PUA-free parity, and verify `cargo test --lib tui::style` passes.
- [x] 2.2 Update the module-level `//!` rustdoc in `src/tui/icons.rs` (docs only, zero runtime code changes) to document the centralized 1-cell BMP PUA icon table, deterministic PUA-free UTF-8 rounded fallback contract, and `TuiIcons` public entrypoints (`for_nerd_font`, `tab_icon`, `tab_prefix`, `settings_prefix`, `checkbox`, `toggle_switch`, `row_prefix`), and verify `cargo test --lib tui::icons` and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- After independent Step 2 verification passes, sync `tui-rounded-design-system` delta spec cleanly into `openspec/specs/tui-rounded-design-system/spec.md`, archive `epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc`, and run `decisions.py sync --change epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc`.
