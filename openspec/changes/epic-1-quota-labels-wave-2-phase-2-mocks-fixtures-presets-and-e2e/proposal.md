# Proposal

## Why

Even after `QuotaWidget` supports live Antigravity `window` and Gemini/3P family modes in Phase 1, the built-in `MockScenario` states still emit synthetic exact-model-ID quota maps, the canonical replay corpus has no live-shape Antigravity 4-bucket fixture matching `agy-stdin.json`, and the TUI Property Inspector does not render `OptionDescriptor.description` notices inside the editor. Wave 2 Phase 2 aligns mocks, replay fixtures, presets, and the Property Inspector footer with live Antigravity payloads and verifies the full CLI and TUI flows end-to-end.

## What Changes

- Update `src/widgets/mocks.rs`:
  - Replace synthetic exact-ID quota maps in `mock_quota` and all five `MockScenario` builders (`Idle`, `Working`, `ToolConfirm`, `HighContext`, `Error`) with realistic 4-bucket Antigravity quota maps (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`), naturally exercising Gemini (`Idle`, `ToolConfirm`) and 3P/Claude (`Working`, `HighContext`, `Error`) families across scenarios.
- Add 12th canonical replay fixture and update replay/golden coverage while preserving all 11 legacy fixtures:
  - Add `tests/fixtures/payloads/antigravity_live_quota.json` modeled on `agy-stdin.json` (with `Gemini 4 Hydrogen (Low)` and `gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`).
  - Register the 12th fixture in `tests/harness/mod.rs`, update `tests/replay_smoke.rs` (count 12 + assertions on `antigravity_live_quota.json`) and add its `tests/snapshots/replay_smoke/antigravity_live_quota.{default,title}.snap` snapshots.
  - Keep `Config::default()` (`src/config/schema.rs`) unchanged and align `tests/snapshots/render_engine/preset_detailed_working_100.snap` with the updated 4-bucket `MockScenario::Working` and default `"5h"` quota label.
- Update `src/tui/inspector.rs`:
  - Add a compact dimmed option description/notice footer at the bottom of the Property Inspector pane when vertical space permits (`area.height >= 6`), displaying the selected option's `OptionDescriptor.description` (and contextual notices for Common Styling rows and `quota`'s `window` behavior) without breaking existing hit-testing or short-viewport rendering.
- Add/update tests across `tests/widget_contract_and_mocks.rs`, `tests/render_engine_integration.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_e2e_workbench.rs`, and `tests/cli_e2e.rs` verifying 4-bucket mocks, dynamic `quota` `(default)` label updates in Inspector (`5h` <-> `7d` <-> `quota` <-> `(none)`), Inspector hint footer rendering, and piped CLI rendering against `antigravity_live_quota.json`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `widget-contract-and-mocks`: Align all five canonical `MockScenario` quota maps with live 4-bucket Antigravity keys (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`).
- `tui-gallery-inspector-and-interaction`: Add a compact dimmed option description/notice footer to the Property Inspector pane surfacing option behavior notices directly inside the editor.

## Impact

- **Parent wave:** `openspec/changes/epic-1-quota-labels-wave-2-quota-modes/` (Decisions D-001, D-004, D-005)
- **Depends on:** `epic-1-quota-labels-wave-2-phase-1-quota-window-family-and-labels`
- **Consumed by:** End users of `agy-statusline` piped hooks, `agy-statusline preview`, and the interactive Workbench TUI
