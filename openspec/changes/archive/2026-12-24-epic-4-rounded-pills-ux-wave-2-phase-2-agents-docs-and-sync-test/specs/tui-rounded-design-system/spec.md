# Spec Delta

## ADDED Requirements

### Requirement: Multi-layer discoverable TUI UX agent and OpenSpec guidance
The repository SHALL codify the Option A TUI design system across synchronized docs: a concise (~80–120 lines) mandatory checklist and helper map in repo-root `AGENTS.md` and a full visual/UX reference with ASCII layouts and contrast/viewport checklists in `docs/tui-ux-guidelines.md`, aligned with `openspec/config.yaml` and `src/tui/{style,icons}.rs` rustdoc.

#### Scenario: Discovering concise rules in AGENTS.md and full visual references in docs/tui-ux-guidelines.md
- **WHEN** a coding agent or contributor opens `AGENTS.md` or `docs/tui-ux-guidelines.md` for workbench TUI work
- **THEN** `AGENTS.md` (~80–120 lines) provides the mandatory Option A TUI UX checklist, historical-spec `[Brackets]` precedence note, exact lookup table for all 16 public `src/tui/style.rs` primitives and `TuiIcons` entrypoints, verification commands, and pointers to `docs/tui-ux-guidelines.md` and `openspec/specs/tui-rounded-design-system/spec.md`, while `docs/tui-ux-guidelines.md` provides ASCII layouts, tight `label + 2` pill & `cap_bg` rules, fixed vs compact selected action button rules, right-capped selected-row & contrast-lifting matrices, split-edge form & checklist rules, Nerd Font Off PUA-free rules, `160x45`..`40x12` responsive/hit-rect checklists, and non-destructive live preview / single-undo invariants

### Requirement: Automated doc-to-code helper inventory sync check
`src/tui/style.rs` SHALL include a lightweight unit test verifying that every public `src/tui/style.rs` and `src/tui/icons.rs` design-system helper documented in `AGENTS.md` and `docs/tui-ux-guidelines.md` remains synchronized with shipped public Rust exports.

#### Scenario: Detecting stale or undocumented style primitives during cargo test
- **WHEN** `cargo test --lib tui::style` runs after any change to `src/tui/style.rs`, `AGENTS.md`, or `docs/tui-ux-guidelines.md`
- **THEN** the doc-sync unit test reads `AGENTS.md` and `docs/tui-ux-guidelines.md` via `include_str!` and asserts that all 16 public `style.rs` primitives and all documented `TuiIcons` entrypoints appear in both documents with zero missing or renamed helpers
