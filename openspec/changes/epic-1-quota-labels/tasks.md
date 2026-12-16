# Tasks

## 1. Wave Investigation Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 2 Wave handoff changes (`epic-1-quota-labels-wave-1-widget-labels` and `epic-1-quota-labels-wave-2-quota-modes`) via `openspec new change` and verify both appear with `proposal` done and `isPlanningComplete: false` in `openspec list --json` and `openspec status --change <wave> --json`.

## 2. Wave Investigations and Phase Decomposition

- [ ] 2.1 Investigate `epic-1-quota-labels-wave-1-widget-labels` (universal `WidgetInstance.label` schema & resolution contract, TUI Inspector Common Styling & empty-string override fix, and 33-widget catalog label audit), scaffold atomic Tier 3 phase handoffs (`epic-1-quota-labels-wave-1-phase-<P>-<phase-slug>`), and verify `openspec validate epic-1-quota-labels-wave-1-widget-labels --strict` and `decisions.py validate --change epic-1-quota-labels-wave-1-widget-labels --strict` pass.
- [ ] 2.2 Investigate `epic-1-quota-labels-wave-2-quota-modes` (real-payload `quota` `window` (`5h`/`weekly`/`any`) and Gemini/3P active-model family matching, human default labels on Wave 1's label contract, real-shape mocks/fixtures, presets, and TUI/E2E verification), scaffold atomic Tier 3 phase handoffs (`epic-1-quota-labels-wave-2-phase-<P>-<phase-slug>`), and verify `openspec validate epic-1-quota-labels-wave-2-quota-modes --strict` and `decisions.py validate --change epic-1-quota-labels-wave-2-quota-modes --strict` pass.

## Workflow follow-up

- Execute generated Tier 3 phase handoffs (`epic-1-quota-labels-wave-<W>-phase-<P>-<phase-slug>`) via `apply-wave`.
- Once all wave investigations complete (`2.1` and `2.2` checked), validate `epic-1-quota-labels` strictly, sync `quota-and-widget-labels` specs, archive `epic-1-quota-labels`, and run `decisions.py sync --change epic-1-quota-labels`.
