# Design

## Context

See `proposal.md` for motivation and parent Epic `epic-4-rounded-pills-ux` (`design.md`) for overarching context. Wave 1 (`epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights`, archived `2026-12-24`) shipped and verified the complete Option A rounded TUI design system across all 10 TUI modules and 530 tests, leaving `src/tui/style.rs` with 16 shared public primitives and `src/tui/icons.rs` with centralized 1-cell BMP PUA glyphs and PUA-free UTF-8 fallbacks.

Wave 2 Explore Gate (`D-001`..`D-005`) settled all four open questions for codifying those guidelines across OpenSpec, coding-agent docs, rustdoc, and automated sync tests.

## Goals / Non-Goals

**Goals:**
- Establish `openspec/specs/tui-rounded-design-system/spec.md` as the single authoritative visual chrome spec with an explicit precedence clause over legacy `[Brackets]` phrasing in historical wave specs.
- Populate `openspec/config.yaml` with concise TUI-aware project `context` and conditional `"When touching src/tui/..."` per-artifact `rules` (`proposal`, `specs`, `design`, `tasks`) that keep non-TUI changes noise-free.
- Align module-level rustdoc in `src/tui/style.rs` and `src/tui/icons.rs` with the canonical Option A design-system terminology and invariants.
- Create concise, scannable repo-root `AGENTS.md` (mandatory TUI UX rules + complete helper lookup table) paired with comprehensive `docs/tui-ux-guidelines.md` (visual ASCII examples, contrast/color matrices, tight-cap & `cap_bg` rules, split-edge form/checklist rules, right-capped selection, hit-rect & viewport `160x45`..`40x12` checklists, Nerd Font Off fallback guarantees).
- Add a lightweight unit test in `src/tui/style.rs` verifying `AGENTS.md` and `docs/tui-ux-guidelines.md` helper tables stay synchronized with all 16 public `style.rs` primitives and `TuiIcons` entrypoints.

**Non-Goals:**
- Changing runtime TUI rendering, layout, or widget behavior (all UI code shipped in Wave 1).
- Rewriting the 8 historical wave specs (`tui-welcome-themes-host-and-dialogs`, `tui-gallery-inspector-and-interaction`, `tui-decluttered-chrome-and-theme-browser`, `interactive-workbench-tui`, `tui-settings-window`, `tui-shell-state-and-layout`, `tui-e2e-verification`, `tui-visual-color-picker`) to strip `[Brackets]` phrasing.
- Adding external doc-linting tools, scripts, or CI dependencies beyond standard `cargo test` and `openspec validate`.

## Decisions

### 1. Concise `AGENTS.md` + Companion `docs/tui-ux-guidelines.md` (`Wave 2 D-001`)
- **Decision:** Create a compact (~80–120 lines) repo-root `AGENTS.md` containing the mandatory TUI UI/UX checklist, the exact lookup table of `src/tui/style.rs` (16 functions) and `src/tui/icons.rs` entrypoints, key repo verification commands (`cargo test`, `cargo clippy --all-targets -- -D warnings`), and pointers to `docs/tui-ux-guidelines.md` and `openspec/specs/tui-rounded-design-system/spec.md`. Place the full visual reference (ASCII before/after layouts, tight-cap & nested `cap_bg` rules, fixed-slot modal button vs compact list action button guide, split-edge form/checklist layout, contrast-lifting matrix, `160x45`..`40x12` responsive & hit-rect testing checklist, non-destructive preview & single-undo rules) in `docs/tui-ux-guidelines.md`.
- **Rationale:** Minimizes automatic context token cost on every coding session while preserving full depth for TUI work and human onboarding.
- **Alternatives considered:** Single monolithic `AGENTS.md` (rejected: bloats non-TUI turns); pointer-only `AGENTS.md` (rejected: forces extra file reads even for quick TUI checks).

### 2. Conditional TUI-Scoped Rules in `openspec/config.yaml` (`Wave 2 D-002`)
- **Decision:** Populate `openspec/config.yaml` with:
  - `context`: concise Rust CLI + Ratatui workbench TUI architecture note pointing to `AGENTS.md`, `docs/tui-ux-guidelines.md`, and `openspec/specs/tui-rounded-design-system/spec.md` as authoritative for any TUI work.
  - `rules` (`proposal`, `specs`, `design`, `tasks`): conditional rules prefixed with `"When touching src/tui/..."` enforcing Option A rounded borders, tight `label + 2` pill caps & `cap_bg` blending, right-capped selected rows with `lift_selected_row_contrast`, split-edge flush-left/flush-right form rows with dimmed `·` leaders, Nerd Font Off PUA-free parity, and headless `TestBackend` verification across `160x45`..`40x12`.
- **Rationale:** Keeps OpenSpec planning prompts high-signal for CLI/renderer/widget changes while guaranteeing TUI changes never drift from the design system.
- **Alternatives considered:** Minimal context-only config (rejected: misses artifact-specific verification guardrails); unconditional TUI rules on every artifact (rejected: adds noise to non-TUI changes).

### 3. Historical Spec Precedence Clause (`Wave 2 D-003`)
- **Decision:** Leave legacy `[Brackets]` phrasing untouched across the 8 older TUI specs as historical record, and add an explicit normative precedence requirement in `openspec/specs/tui-rounded-design-system/spec.md` (and note it in `AGENTS.md` and `docs/tui-ux-guidelines.md`).
- **Rationale:** Avoids editing 68 lines across 8 archived-era specs while giving agents and reviewers an unambiguous conflict-resolution rule.
- **Alternatives considered:** Delta-patching all 8 older specs (rejected: high churn with zero runtime benefit).

### 4. Lightweight Doc-to-Code Helper Sync Unit Test (`Wave 2 D-004`)
- **Decision:** Add a `#[test]` in `src/tui/style.rs` reading `include_str!("../../AGENTS.md")` and `include_str!("../../docs/tui-ux-guidelines.md")` and asserting that all 16 public `style.rs` primitives (`rounded_block`, `rounded_block_plain`, `soft_pill_spans_on_bg`, `soft_pill_spans`, `soft_pill_width`, `selected_action_pill_spans`, `action_button_slot_spans`, `action_pill_span`, `semantic_switch_spans`, `semantic_check_circle_span`, `semantic_tri_bool_span`, `lift_selected_row_contrast`, `selected_row_line`, `split_form_row_line`, `section_divider_line`, `stepper_text`) and documented `TuiIcons` entrypoints (`TuiIcons::for_nerd_font`, `tab_prefix`, `settings_prefix`, `toggle_switch`, `checkbox`, `row_prefix`) appear in both docs.
- **Rationale:** Catches renamed or removed helpers immediately during `cargo test` with zero external tooling or runtime overhead.
- **Alternatives considered:** Manual review only (rejected: easy to drift over time).

### 5. Atomic Two-Phase Decomposition (`Wave 2 D-005`)
Wave 2 decomposes into two sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix (`epic-4-rounded-pills-ux-wave-2`):

| Phase | Change Name | Scope & Ownership | Verification |
|---|---|---|---|
| **Phase 1** | `epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc` | Consolidate Option A TUI UX guideline requirements and historical-spec precedence clause into `openspec/specs/tui-rounded-design-system/spec.md` (via Phase 1 delta spec + sync), populate `openspec/config.yaml` (`context` and conditional `"When touching src/tui/..."` `rules`), and align module-level rustdoc in `src/tui/style.rs` and `src/tui/icons.rs` | `openspec validate --specs --strict --report findings`, `cargo test --lib tui::style`, `cargo test --lib tui::icons`, `cargo clippy --all-targets -- -D warnings` |
| **Phase 2** | `epic-4-rounded-pills-ux-wave-2-phase-2-agents-docs-and-sync-test` | Author concise repo-root `AGENTS.md`, author comprehensive `docs/tui-ux-guidelines.md` (ASCII examples, contrast/color matrices, tight-cap & `cap_bg`, split-edge forms & checklists, right-capped rows, selected button slots, responsive/hit-rect & Nerd Font Off checklists), and add the doc-to-code helper sync unit test in `src/tui/style.rs` | `cargo test --lib tui::style`, `cargo test`, `cargo clippy --all-targets -- -D warnings` |

## Risks / Trade-offs

- **`include_str!` path coupling in `src/tui/style.rs`:** `include_str!("../../AGENTS.md")` requires `AGENTS.md` and `docs/tui-ux-guidelines.md` to exist at repo root before the test compiles -> Mitigation: Phase 2 creates both files and the unit test atomically in the same phase.
- **Overly verbose `openspec/config.yaml` rules:** Long rules inflate every `openspec instructions` JSON payload -> Mitigation: Keep `context` concise (<12 lines) and limit each artifact rule list to 2–3 crisp, conditional bullets (`"When touching src/tui/..."`).
