# Tasks

## 1. Wave Investigation Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 2 Wave handoff changes (`epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights` and `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines`) via `openspec new change` and verify both appear with `proposal` done and `isPlanningComplete: false` in `openspec list`.

## 2. Wave Investigations and Phase Decomposition

- [ ] 2.1 Investigate `epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights` (tight `U+E0B6`/`U+E0B4` rounded pill caps with `label + 2` width parity and nested `cap_bg` blending across all solid-fill active selectors, preview toolbar buttons, mock/ref switches, badges, swatch chips, and selected modal/list action buttons; shared full-width right-capped selected-row highlights with contrast lifting; and split-edge form-row alignment with flush-left labels and flush-right controls across all TUI forms), scaffold atomic Tier 3 phase handoffs (`epic-4-rounded-pills-ux-wave-1-phase-<P>-<phase-slug>`), and verify `openspec validate epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights --strict` and `decisions.py validate --change epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights --strict` pass.
- [ ] 2.2 Investigate `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines` (codify new tight-cap, selected rounded-capped button, right-capped row highlight, split-edge flush-left/flush-right form alignment, nested `cap_bg`, and contrast-lifting rules alongside all existing Option A TUI UI/UX guidelines across `openspec/specs/tui-rounded-design-system/spec.md`, repo-root `AGENTS.md`, `openspec/config.yaml`, and `src/tui/style.rs` rustdoc), scaffold atomic Tier 3 phase handoffs (`epic-4-rounded-pills-ux-wave-2-phase-<P>-<phase-slug>`), and verify `openspec validate epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines --strict` and `decisions.py validate --change epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines --strict` pass.

## Workflow follow-up

- Execute generated Tier 3 phase handoffs (`epic-4-rounded-pills-ux-wave-<W>-phase-<P>-<phase-slug>`) via `apply-wave`.
- Once all wave investigations complete (`2.1` and `2.2` checked), validate `epic-4-rounded-pills-ux` strictly, sync `tui-rounded-pills-roadmap` specs, archive `epic-4-rounded-pills-ux`, and run `decisions.py sync --change epic-4-rounded-pills-ux`.
