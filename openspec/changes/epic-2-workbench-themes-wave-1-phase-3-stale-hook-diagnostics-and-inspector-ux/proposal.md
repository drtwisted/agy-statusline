# Proposal

## Why

When a user runs a newer `agy-statusline` build (for example a freshly compiled local binary or updated install) while `settings.json` still executes an older `agy-statusline` binary from `PATH` or another directory, `doctor` and `[Host: agy]` currently report `Ok`—silently running stale widget logic such as pre-`window` `quota` rendering. Meanwhile, in the TUI Property Inspector, placed status bar and title widgets show a misleading no-op `[Apply]` row instead of a `[+ Duplicate]` action and only subtle `(Gallery)` vs. `(Line 1 #2)` preview headers, making multi-instance `quota` (`5h` + `weekly`) setup harder than necessary.

## What Changes

- Update `src/host/doctor.rs` and `src/host/mod.rs`:
  - Add `diagnostic_codes::HOOK_COMMAND_STALE = "hook.command_stale"`.
  - Extend `check_command_executability` to return the resolved executable `PathBuf`, and for owned `agy-statusline` hooks (`HookState::Installed | InstalledDisabled`) compare `fs::canonicalize(hook_exe)` against `fs::canonicalize(env.current_exe)` strictly read-only (zero subprocesses), emitting `DiagnosticSeverity::Warn` (`hook.command_stale`) with both paths, optional file mtime/size comparison note, and refresh remediation whenever they differ.
- Update `src/tui/host_tab.rs` (and verify `src/cli/doctor.rs` rendering):
  - Surface `hook.command_stale` warnings cleanly and ensure refreshing/installing a hook when `PATH` resolves to a different binary than `current_exe` (or via a dedicated one-action refresh row/behavior) points the hook at `current_exe` via `CommandStrategy::AbsolutePath` so the stale `PATH` copy is actually bypassed.
- Update `src/tui/inspector.rs` and `src/tui/interaction.rs`:
  - Replace `InspectorRow::ActionApply` on `StatusLineWidget` and `TitleWidget` targets with `InspectorRow::ActionDuplicateBarWidget` / `InspectorRow::ActionDuplicateTitleWidget` (`[+ Duplicate]`), backed by `duplicate_bar_widget` and `duplicate_title_widget` inserting an identical clone at `widget_index + 1` via an undoable mutation and focusing the new copy.
  - Upgrade `render_inspector_preview` headers to explicit `Draft: <Name> (Gallery)` vs. `Placed: <Name> (Line N #M)` / `Placed: <Name> (Title #M)` labels.
- Add/update unit and integration tests in `src/host/doctor.rs`, `tests/host_integration.rs`, `src/tui/host_tab.rs`, `src/tui/inspector.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, and `tests/tui_e2e_workbench.rs`.

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `host-diagnostics-and-doctor-checks`: Add pure read-only canonical path and metadata `hook.command_stale` binary mismatch detection for owned hooks.
- `tui-gallery-inspector-and-interaction`: Replace the no-op `[Apply]` row on placed widgets with `[+ Duplicate]` (at `widget_index + 1`, focused, undoable) and explicit `Draft:` vs. `Placed:` Inspector preview headers.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-1-quota-and-models/`
- **Depends on:** `epic-2-workbench-themes-wave-1-phase-2-google-model-mocks-and-snapshots` (TUI tests run against the updated Gemini Neon/Carbon/Helium mock baselines).
- **Consumed by:** End users of `agy-statusline doctor` and the TUI Workbench (`[Host: agy]` and Property Inspector), and downstream Wave 4 TUI chrome updates.
