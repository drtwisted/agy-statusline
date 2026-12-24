# Proposal

## Why

The workbench TUI now follows a rich, cohesive Option A rounded design system—covering rounded borders, tight Nerd Font pill caps (`U+E0B6`/`U+E0B4` with `label + 2` parity) across active selectors, toolbar buttons, swatches, and selected action buttons, full-width right-capped selected-row highlights, split-edge form-row alignment (flush-left labels, flush-right controls), nested cap background blending, selected-row contrast lifting, color-coded semantic switches/check-circles/tri-state indicators, zero square-bracket chrome, Nerd Font Off PUA-free fallbacks, and responsive hit-rect alignment—yet these rules are currently scattered across archived changes and implementation files. Without a single, automatically discovered guideline set across `AGENTS.md`, `openspec/config.yaml`, and `openspec/specs/tui-rounded-design-system/spec.md`, subsequent implementers can inadvertently drift away from established UI/UX standards.

## What Changes

- Audit all existing TUI UX specs (`tui-rounded-design-system`, `tui-decluttered-chrome-and-theme-browser`, `tui-visual-color-picker`, `interactive-workbench-tui`) and Wave 1's shipped `src/tui/style.rs` primitives to assemble a complete, contradiction-free inventory of TUI UI/UX guidelines.
- Codify the canonical UI/UX guidelines across three mutually consistent layers:
  1. **Normative OpenSpec specification (`openspec/specs/tui-rounded-design-system/spec.md`):** Consolidate all Option A TUI design-system requirements (rounded containers, tight pill caps & coverage including selected action buttons, nested `cap_bg` blending, right-capped selected rows, split-edge flush-left/flush-right form row alignment, contrast lifting & OFF-state legibility, semantic boolean/tri-state controls, zero-bracket chrome, Nerd Font Off PUA-free parity, viewport responsiveness `160x45`..`40x12`, mouse hit-rect parity, non-destructive live preview, and single-undo integrity).
  2. **Repo-root agent guidance (`AGENTS.md`, plus companion `docs/tui-ux-guidelines.md` if selected during Wave 2 explore):** Provide a concise, scannable, mandatory UI/UX contract and helper map (`src/tui/style.rs`, `src/tui/icons.rs`) that coding agents automatically load on every task.
  3. **OpenSpec workflow enforcement (`openspec/config.yaml`):** Populate `context` and per-artifact `rules` (`proposal`, `specs`, `design`, `tasks`) so every future `openspec` planning and verification flow checks TUI changes against the design system automatically.
- Align module-level rustdoc in `src/tui/style.rs` (and `src/tui/icons.rs` where needed) so in-code documentation mirrors the canonical guideline names and invariants.
- **Handoff Output:** Atomic Tier 3 implementation phase handoffs named `epic-4-rounded-pills-ux-wave-2-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-rounded-design-system`: Codify the complete Option A TUI UX guideline contract (including tight rounded caps on selectors and selected buttons, right-capped selected rows, split-edge flush-left/flush-right form alignment, contrast lifting, nested cap blending, responsive viewport/hit-rect invariants, and discoverable repo/OpenSpec guidance alignment) as the authoritative reference specification for future TUI changes.

## Impact

- Parent Epic: `openspec/changes/epic-4-rounded-pills-ux/`
- Depends on: `epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights` (must be investigated and shipped so Wave 2 documents verified helper APIs, glyph rules, and test invariants).
- Consumed by: All future TUI features, refactors, OpenSpec proposals, and coding agents working in `agy-statusline`.
- Expected file scope during Tier 3 phase execution: `AGENTS.md`, optional `docs/tui-ux-guidelines.md`, `openspec/config.yaml`, `openspec/specs/tui-rounded-design-system/spec.md` (via delta spec + archive), and rustdoc in `src/tui/style.rs` / `src/tui/icons.rs`.
- **Open Questions to Investigate:**
  1. Should repo-root `AGENTS.md` contain the full concise TUI UI/UX checklist inline, or act as a compact index pointing to `docs/tui-ux-guidelines.md` for detailed tables and ASCII examples?
  2. What exact `openspec/config.yaml` `context` lines and per-artifact `rules` (`proposal`, `specs`, `design`, `tasks`) keep OpenSpec prompts high-signal without bloating non-TUI changes?
  3. Should outdated square-bracket phrasing in historical specs (`tui-decluttered-chrome-and-theme-browser`, `interactive-workbench-tui`) be left as historical record with a clear precedence note in `tui-rounded-design-system`, or updated via delta specs?
  4. Should Wave 2 include a lightweight verification check (e.g., doc/spec cross-reference check or existing test suite verification) confirming every helper named in `AGENTS.md` matches `src/tui/style.rs`?
