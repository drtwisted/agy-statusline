# Tasks

## 1. Wave Investigation Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 2 Wave handoff changes (`epic-3-ux-and-agents-wave-1-agents-and-icon-fixes`, `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui`, and `epic-3-ux-and-agents-wave-3-visual-color-picker`) via `openspec new change` and verify all three appear with `proposal` done and `isPlanningComplete: false` in `openspec list`.

## 2. Wave Investigations and Phase Decomposition

- [x] 2.1 Investigate `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes` (per-session `DiskCache` rolling `active/total/stale` tracker for `subagents` resolving GitHub issue #1, plus 3-state `Default` / `None` / `Custom` widget `Icon` fix in the Property Inspector), scaffold atomic Tier 3 phase handoffs (`epic-3-ux-and-agents-wave-1-phase-<P>-<phase-slug>`), and verify `openspec validate epic-3-ux-and-agents-wave-1-agents-and-icon-fixes --strict` and `decisions.py validate --change epic-3-ux-and-agents-wave-1-agents-and-icon-fixes --strict` pass.
- [x] 2.2 Investigate `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui` (strict Status Line / Window Title separation in `[4] Live Preview` with opt-in read-only reference toggle, full per-screen Option A Full Rounded + Soft Pills mockups, UTF-8 rounded chrome primitives, and color-coded semantic split switches + check-circles), scaffold atomic Tier 3 phase handoffs (`epic-3-ux-and-agents-wave-2-phase-<P>-<phase-slug>`), and verify `openspec validate epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui --strict` and `decisions.py validate --change epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui --strict` pass.
- [ ] 2.3 Investigate `epic-3-ux-and-agents-wave-3-visual-color-picker` (3-tab Rounded Visual Color Picker modal — `Swatches`, `256 Grid`, `Truecolor` HSL/Hex — with live preview on `[4]`, WCAG contrast readout, `#` quick-hex jump, and single-row swatch integration across Property Inspector and Settings), scaffold atomic Tier 3 phase handoffs (`epic-3-ux-and-agents-wave-3-phase-<P>-<phase-slug>`), and verify `openspec validate epic-3-ux-and-agents-wave-3-visual-color-picker --strict` and `decisions.py validate --change epic-3-ux-and-agents-wave-3-visual-color-picker --strict` pass.

## Workflow follow-up

- Execute generated Tier 3 phase handoffs (`epic-3-ux-and-agents-wave-<W>-phase-<P>-<phase-slug>`) via `apply-wave`.
- Once all wave investigations complete (`2.1` through `2.3` checked), validate `epic-3-ux-and-agents` strictly, sync `ux-and-agents-roadmap` specs, archive `epic-3-ux-and-agents`, and run `decisions.py sync --change epic-3-ux-and-agents`.
