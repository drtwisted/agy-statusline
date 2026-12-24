# Spec Delta

## ADDED Requirements

### Requirement: Authoritative Option A TUI UX guideline precedence
`openspec/specs/tui-rounded-design-system/spec.md` SHALL serve as the authoritative normative specification for workbench TUI visual chrome, overriding any legacy square-bracket (`[Label]`) phrasing retained as historical record in earlier wave specifications.

#### Scenario: Resolving visual chrome conflicts against historical specs
- **WHEN** a contributor or agent reads an older TUI spec (`tui-decluttered-chrome-and-theme-browser`, `interactive-workbench-tui`, `tui-welcome-themes-host-and-dialogs`, `tui-gallery-inspector-and-interaction`, `tui-settings-window`, `tui-shell-state-and-layout`, `tui-e2e-verification`, or `tui-visual-color-picker`) mentioning `[Brackets]` alongside `tui-rounded-design-system`
- **THEN** `tui-rounded-design-system` explicitly governs all visual chrome (rounded `╭─╮╰─╯` borders, tight `U+E0B6`/`U+E0B4` caps, right-capped selected rows, split-edge form rows, and zero square-bracket chrome) without requiring edits to historical wave specs

### Requirement: Multi-layer discoverable TUI UX agent and OpenSpec guidance
The repository SHALL codify the Option A TUI design system across three synchronized layers: a concise mandatory checklist and helper map in repo-root `AGENTS.md`, a full visual/UX reference with ASCII examples and contrast/viewport checklists in `docs/tui-ux-guidelines.md`, and TUI-scoped `context` plus conditional per-artifact `rules` (`"When touching src/tui/..."`) in `openspec/config.yaml`, mirrored in `src/tui/style.rs` and `src/tui/icons.rs` rustdoc.

#### Scenario: Discovering and enforcing TUI guidelines automatically across coding and OpenSpec flows
- **WHEN** an agent opens the repository or runs OpenSpec planning (`proposal`, `specs`, `design`, `tasks`) on a change touching `src/tui/`
- **THEN** `AGENTS.md` provides the concise mandatory checklist and `src/tui/{style,icons}.rs` helper table, `docs/tui-ux-guidelines.md` provides full examples and edge-case matrices, and `openspec/config.yaml` injects TUI-scoped rules only when TUI files are in scope

### Requirement: Automated doc-to-code helper inventory sync check
`src/tui/style.rs` SHALL include a lightweight unit test verifying that every public `src/tui/style.rs` and `src/tui/icons.rs` design-system helper documented in `AGENTS.md` and `docs/tui-ux-guidelines.md` remains synchronized with shipped public Rust exports.

#### Scenario: Detecting stale or undocumented style primitives during cargo test
- **WHEN** `cargo test --lib tui::style` runs after any change to `src/tui/style.rs`, `AGENTS.md`, or `docs/tui-ux-guidelines.md`
- **THEN** the doc-sync unit test asserts that all 16 public `style.rs` primitives and documented `TuiIcons` entrypoints appear in `AGENTS.md` and `docs/tui-ux-guidelines.md` with zero missing or renamed helpers

### Requirement: Wave 2 two-phase atomic decomposition
Wave 2 SHALL decompose implementation into two sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc` and `epic-4-rounded-pills-ux-wave-2-phase-2-agents-docs-and-sync-test`.

#### Scenario: Verifying Wave 2 phase handoff scaffolding
- **WHEN** Wave 2 planning completes and active OpenSpec changes are listed
- **THEN** both proposal-only Tier 3 phase changes exist under `openspec/changes/` with concrete file and verification scopes linked back to `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines`
