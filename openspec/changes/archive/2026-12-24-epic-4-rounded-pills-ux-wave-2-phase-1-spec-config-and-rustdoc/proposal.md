# Proposal

## Why

Future OpenSpec proposals, designs, tasks, and in-code edits touching `src/tui/` need an authoritative, automatically enforced visual/UX contract. Consolidating the Option A rounded design system precedence clause in `tui-rounded-design-system`, populating conditional TUI rules in `openspec/config.yaml`, and aligning module-level rustdoc in `src/tui/style.rs` and `src/tui/icons.rs` establishes the normative foundation before authoring repo-root agent docs.

## What Changes

- **Normative spec consolidation (`tui-rounded-design-system`):** Add the authoritative Option A TUI UX guideline precedence clause (overriding legacy `[Brackets]` phrasing retained as historical record across 8 earlier TUI specs) and the multi-layer discoverable guidance & helper-sync requirements via Phase 1 delta spec synced to `openspec/specs/tui-rounded-design-system/spec.md`.
- **OpenSpec workflow configuration (`openspec/config.yaml`):** Populate `context` with a concise Rust CLI + Ratatui workbench TUI pointer (`AGENTS.md`, `docs/tui-ux-guidelines.md`, `openspec/specs/tui-rounded-design-system/spec.md`) and populate conditional per-artifact `rules` (`proposal`, `specs`, `design`, `tasks`) prefixed with `"When touching src/tui/..."` covering rounded borders, tight `label + 2` pill caps & `cap_bg` blending, right-capped selected rows with `lift_selected_row_contrast`, split-edge flush-left/flush-right form rows with dimmed `·` leaders, Nerd Font Off PUA-free parity, and `160x45`..`40x12` headless `TestBackend` verification.
- **In-code rustdoc alignment (`src/tui/style.rs`, `src/tui/icons.rs`):** Update module-level doc comments to mirror the canonical Option A design-system terminology, 16-primitive inventory, and Nerd Font Off PUA-free fallback invariants.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-rounded-design-system`: Codify the authoritative Option A TUI UX guideline precedence clause and OpenSpec workflow configuration contract.

## Impact

- Parent Wave: `openspec/changes/epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines/`
- Depends on: Wave 1 (`epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights`, archived) and Wave 2 design (`D-001`..`D-005`).
- Consumed by: `epic-4-rounded-pills-ux-wave-2-phase-2-agents-docs-and-sync-test` and all future OpenSpec TUI changes.
- Concrete files: `openspec/config.yaml`, `src/tui/style.rs` (module rustdoc), `src/tui/icons.rs` (module rustdoc), and `openspec/specs/tui-rounded-design-system/spec.md` (via Phase 1 archive sync).
- Verification: `openspec validate --specs --strict --report findings`, `cargo test --lib tui::style`, `cargo test --lib tui::icons`, and `cargo clippy --all-targets -- -D warnings`.
