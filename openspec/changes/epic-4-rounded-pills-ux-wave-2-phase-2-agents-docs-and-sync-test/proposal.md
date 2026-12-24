# Proposal

## Why

Coding agents working outside OpenSpec commands automatically read repo-root `AGENTS.md`, while human contributors and deep TUI changes benefit from a comprehensive visual reference with ASCII layouts, contrast/color matrices, and responsive hit-rect checklists. Pairing both documents with a lightweight doc-to-code unit test in `src/tui/style.rs` ensures documented helper names never drift from shipped Rust exports.

## What Changes

- **Repo-root agent guidance (`AGENTS.md`):** Author a concise (~80–120 lines), scannable guide containing mandatory Option A TUI UX rules, the exact lookup table of all 16 public `src/tui/style.rs` primitives and `src/tui/icons.rs` entrypoints, historical-spec precedence note, standard verification commands (`cargo test`, `cargo clippy --all-targets -- -D warnings`), and pointers to `docs/tui-ux-guidelines.md` and `openspec/specs/tui-rounded-design-system/spec.md`.
- **Full TUI UX reference (`docs/tui-ux-guidelines.md`):** Author a comprehensive reference guide with ASCII before/after layouts, tight `label + 2` rounded cap & nested `cap_bg` blending rules, fixed-slot modal button vs compact list action button contracts, right-capped selected-row highlights & contrast-lifting matrix, split-edge form & flush-right checklist rules (dimmed `·` leaders unselected, clean spaces selected, zero horizontal jitter), Nerd Font Off PUA-free fallback rules, responsive viewport (`160x45`..`40x12`) & mouse hit-rect checklist, and non-destructive live preview / single-undo invariants.
- **Automated doc-to-code sync test (`src/tui/style.rs`):** Add a lightweight `#[test]` using `include_str!("../../AGENTS.md")` and `include_str!("../../docs/tui-ux-guidelines.md")` verifying every one of the 16 public `style.rs` primitives and documented `TuiIcons` entrypoints appears in both documents.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-rounded-design-system`: Deliver `AGENTS.md`, `docs/tui-ux-guidelines.md`, and the automated doc-to-code helper inventory sync unit test in `src/tui/style.rs`.

## Impact

- Parent Wave: `openspec/changes/epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines/`
- Depends on: `epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc`.
- Consumed by: All future coding agents and contributors working in `agy-statusline`.
- Concrete files: `AGENTS.md`, `docs/tui-ux-guidelines.md`, `src/tui/style.rs` (doc-sync unit test).
- Verification: `cargo test --lib tui::style`, `cargo test`, and `cargo clippy --all-targets -- -D warnings`.
