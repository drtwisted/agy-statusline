# Design

## Context

See `proposal.md` for motivation and parent Wave 2 `openspec/changes/epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines/design.md` (`D-001`, `D-003`, `D-004`, `D-005`) for settled wave decisions. Phase 1 (`epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc`, archived) established the normative historical-spec precedence clause in `openspec/specs/tui-rounded-design-system/spec.md`, populated conditional TUI rules in `openspec/config.yaml`, and aligned module-level rustdoc in `src/tui/style.rs` and `src/tui/icons.rs`. Neither repo-root `AGENTS.md` nor `docs/tui-ux-guidelines.md` exists yet.

## Goals / Non-Goals

**Goals:**
- Author a concise (~80–120 lines), scannable repo-root `AGENTS.md` containing:
  - Repository overview (`agy-statusline` Rust CLI + Ratatui workbench TUI) and standard verification commands (`cargo test`, `cargo clippy --all-targets -- -D warnings`, `openspec validate --specs --strict --report findings`).
  - Mandatory Option A TUI UI/UX checklist and explicit historical-spec precedence note (`openspec/specs/tui-rounded-design-system/spec.md` overrides legacy `[Brackets]` phrasing in older wave specs).
  - Exact helper lookup table covering all 16 public `src/tui/style.rs` primitives and all 7 `TuiIcons` public entrypoints (`TuiIcons::for_nerd_font`, `tab_icon`, `tab_prefix`, `settings_prefix`, `checkbox`, `toggle_switch`, `row_prefix`).
  - Pointers to `docs/tui-ux-guidelines.md` and `openspec/specs/tui-rounded-design-system/spec.md`.
- Author a comprehensive `docs/tui-ux-guidelines.md` covering:
  - Authoritative spec hierarchy & historical `[Brackets]` precedence.
  - Complete `src/tui/style.rs` (16 primitives) and `src/tui/icons.rs` (`TuiIcons` entrypoints) helper reference with exact signatures/contracts.
  - ASCII before/after visual layouts for rounded containers, tight `label + 2` pill caps & nested `cap_bg` blending, fixed-slot (`label + 4`) modal buttons vs compact (`label + 2`) list action buttons, right-capped selected rows (`U+E0B4` at `width - 1`), and split-edge form & flush-right checklist rows (dimmed `·` leaders unselected, clean spaces selected, zero horizontal jitter).
  - Color & contrast-lifting matrix (`lift_selected_row_contrast`: `DarkGray` fg -> `Gray`, `DIM` stripped, OFF-state `Color::Gray` legibility, semantic green/cyan/yellow/red/gray roles, preserving explicit nested backgrounds).
  - Nerd Font ON vs OFF parity table (1-cell BMP PUA glyphs vs PUA-free UTF-8 rounded fallbacks, zero `U+E000..=U+F8FF` when OFF).
  - Responsive viewport (`160x45`..`40x12`), mouse hit-rect alignment, non-destructive live preview, and single-undo integrity checklists for `TestBackend` verification.
- Add a lightweight `#[test]` (`docs_stay_synced_with_public_tui_design_system_helpers`) in `src/tui/style.rs` using `include_str!("../../AGENTS.md")` and `include_str!("../../docs/tui-ux-guidelines.md")` verifying every one of the 16 public `style.rs` primitives and all 7 `TuiIcons` entrypoints appears in both documents.

**Non-Goals:**
- Changing runtime TUI rendering, layout, widgets, or non-test production code in `src/tui/`.
- Adding external doc-linting tools, scripts, or CI workflow modifications.
- Modifying the 8 archived-era historical TUI specs.

## Decisions

### 1. Concise `AGENTS.md` Budget (~80–120 Lines) (`Wave 2 D-001`)
- **Decision:** Keep `AGENTS.md` tightly scoped (~80–120 lines) with compact tables and bullet checklists, delegating ASCII examples, color matrices, and detailed testing recipes to `docs/tui-ux-guidelines.md`.
- **Rationale:** Every agent session automatically loads `AGENTS.md`; staying within ~80–120 lines keeps non-TUI sessions fast while still putting all mandatory TUI guardrails and helper names directly in context.
- **Alternatives considered:** Inlining full ASCII tables in `AGENTS.md` (rejected: inflates every turn).

### 2. Compile-Time `include_str!` Doc-Sync Unit Test in `src/tui/style.rs` (`Wave 2 D-004`)
- **Decision:** Add `docs_stay_synced_with_public_tui_design_system_helpers` inside `#[cfg(test)] mod tests` in `src/tui/style.rs`, loading `include_str!("../../AGENTS.md")` and `include_str!("../../docs/tui-ux-guidelines.md")` and asserting backticked symbol presence for all 16 public `style.rs` functions and all 7 `TuiIcons` public entrypoints (`TuiIcons::for_nerd_font`, `tab_icon`, `tab_prefix`, `settings_prefix`, `checkbox`, `toggle_switch`, `row_prefix`).
- **Rationale:** Runs automatically on every `cargo test` with zero filesystem CWD fragility, zero external dependencies, and immediate compile/test failure if either doc is moved, deleted, or drifts from public exports.
- **Alternatives considered:** Runtime `std::fs::read_to_string` relative to `CARGO_MANIFEST_DIR` (viable, but `include_str!` also verifies file existence at compile time and requires zero I/O error handling).

## Risks / Trade-offs

- **Line-count drift in `AGENTS.md`** -> Mitigation: Keep `AGENTS.md` within ~80–120 lines and verify with `wc -l AGENTS.md` during implementation and verification.
- **Documentation drift from actual signatures in `src/tui/style.rs` / `src/tui/icons.rs`** -> Mitigation: Ground every helper description in the current `src/tui/style.rs` and `src/tui/icons.rs` source and verify `cargo test --lib tui::style`, `cargo test`, and `cargo clippy --all-targets -- -D warnings`.
