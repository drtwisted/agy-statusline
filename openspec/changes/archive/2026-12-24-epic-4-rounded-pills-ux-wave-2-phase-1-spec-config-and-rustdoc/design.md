# Design

## Context

See `proposal.md` for motivation and parent Wave 2 `openspec/changes/epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines/design.md` (`D-001`..`D-005`) for settled wave-level architecture. Wave 1 shipped all 16 public Option A rounded design-system primitives in `src/tui/style.rs` and centralized 1-cell BMP PUA + UTF-8 fallback glyphs in `src/tui/icons.rs`. Currently `openspec/config.yaml` contains only commented placeholder examples, `openspec/specs/tui-rounded-design-system/spec.md` lacks an explicit historical-spec precedence clause, and module-level rustdoc in `src/tui/style.rs` and `src/tui/icons.rs` predates Wave 1's expanded primitive inventory (`soft_pill_spans_on_bg`, `selected_action_pill_spans`, `action_button_slot_spans`, `lift_selected_row_contrast`, `selected_row_line`, `split_form_row_line`).

## Goals / Non-Goals

**Goals:**
- Establish the normative historical-spec precedence clause and conditional OpenSpec workflow rule requirement in `tui-rounded-design-system` (synced to `openspec/specs/tui-rounded-design-system/spec.md` on archive).
- Populate `openspec/config.yaml` with concise `context` (<12 lines) and conditional `"When touching src/tui/..."` per-artifact `rules` (`proposal`, `specs`, `design`, `tasks`, 2–3 crisp bullets each) that validate cleanly under `openspec` CLI (`openspec instructions ... --json`).
- Align module-level `//!` rustdoc in `src/tui/style.rs` and `src/tui/icons.rs` with the canonical Option A design-system terminology, all 16 public `style.rs` primitives, `TuiIcons` entrypoints, and Nerd Font Off PUA-free invariants.

**Non-Goals:**
- Authoring `AGENTS.md`, `docs/tui-ux-guidelines.md`, or the doc-to-code sync unit test (owned by Phase 2: `epic-4-rounded-pills-ux-wave-2-phase-2-agents-docs-and-sync-test`).
- Changing any runtime Rust code, function signatures, widget behavior, or test assertions in `src/tui/`.
- Editing the 8 archived-era historical TUI spec files to remove `[Brackets]` wording.

## Decisions

### 1. Concise `openspec/config.yaml` Structure (`Wave 2 D-002`)
- **Decision:** Keep `schema: spec-driven`, add a concise `context` block (under 12 lines) describing the Rust CLI + Ratatui workbench TUI architecture and designating `AGENTS.md`, `docs/tui-ux-guidelines.md`, and `openspec/specs/tui-rounded-design-system/spec.md` as authoritative for any TUI work (including precedence over legacy `[Brackets]` phrasing in older specs), and add conditional `rules` for `proposal`, `specs`, `design`, and `tasks` (2–3 crisp bullets each, all prefixed with `"When touching src/tui/..."`).
- **Rationale:** Ensures OpenSpec prompt payloads stay lean for non-TUI changes while injecting concrete Option A visual/UX and `TestBackend` (`160x45`..`40x12`) verification guardrails whenever `src/tui/` is in scope.
- **Alternatives considered:** Unconditional TUI rules on every artifact (rejected: creates prompt noise for CLI/renderer/ingest changes); context-only without artifact rules (rejected: loses per-artifact checks for specs/design/tasks).

### 2. Canonical Module Rustdoc Alignment in `src/tui/style.rs` and `src/tui/icons.rs`
- **Decision:** Expand the top-level `//!` module doc comments in `src/tui/style.rs` and `src/tui/icons.rs` only—without touching any executable statements or signatures—so in-code docs list:
  - In `src/tui/style.rs`: the canonical Option A design-system principles (rounded `╭─╮╰─╯` borders, tight `U+E0B6`/`U+E0B4` caps with `label + 2` parity and `cap_bg` blending, selected action pill slots, right-capped selected rows with `lift_selected_row_contrast`, split-edge zero-jitter form rows with dimmed `·` leaders, semantic switches/check-circles/tri-state indicators, zero square-bracket chrome, Nerd Font Off PUA-free parity) and all 16 public primitives grouped by purpose, plus pointers to `openspec/specs/tui-rounded-design-system/spec.md` and `docs/tui-ux-guidelines.md`.
  - In `src/tui/icons.rs`: the 1-cell BMP PUA icon table contract, deterministic UTF-8 rounded fallback guarantee (zero PUA codepoints when `enabled == false`), documented `TuiIcons` entrypoints (`for_nerd_font`, `tab_icon`, `tab_prefix`, `settings_prefix`, `checkbox`, `toggle_switch`, `row_prefix`), and pointer to `src/tui/style.rs` and `openspec/specs/tui-rounded-design-system/spec.md`.
- **Rationale:** Keeps rustdoc (`cargo doc`, editor hover tooltips, clippy doc lints) 100% synchronized with the authoritative spec and Wave 2 Phase 2 docs while guaranteeing zero runtime churn.
- **Alternatives considered:** Refactoring or annotating every private helper (rejected: unnecessary noise outside Phase 1's module-level rustdoc scope).

## Risks / Trade-offs

- **YAML formatting or schema regression in `openspec/config.yaml`** -> Mitigation: Verify `openspec instructions proposal --change epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc --json` and `openspec validate --specs --strict --report findings` after editing `openspec/config.yaml` to confirm OpenSpec loads both `context` and `rules` cleanly.
- **Broken intra-doc links in Rustdoc** -> Mitigation: Use valid item links (e.g., `` [`soft_pill_spans_on_bg`] ``) and run `cargo test --lib tui::style`, `cargo test --lib tui::icons`, and `cargo clippy --all-targets -- -D warnings` (plus `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --lib` if appropriate).
