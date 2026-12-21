# Tasks

## 1. Stale Hook Binary Diagnostics & Host Tab Refresh

- [x] 1.1 Update `src/host/doctor.rs` (verifying re-export in `src/host/mod.rs`) to add `diagnostic_codes::HOOK_COMMAND_STALE = "hook.command_stale"`, return the resolved executable `PathBuf` from `check_command_executability`, and for owned hooks (`Installed` / `InstalledDisabled`) compare `fs::canonicalize(hook_exe)` against `fs::canonicalize(env.current_exe)` strictly read-only (zero subprocesses), emitting `DiagnosticSeverity::Warn` (`hook.command_stale`) with both paths, optional file mtime/size comparison note, and refresh remediation whenever they differ (and no warning when equal, non-canonicalizable/`None`, or external).
- [x] 1.2 Update `src/tui/host_tab.rs` (and verify `src/cli/doctor.rs` output) so `hook.command_stale` warnings surface cleanly and activating `StatusLineInstall` / `TitleInstall` when stale formats the hook command using `CommandStrategy::AbsolutePath(current_exe)` (labeling the row `[Point statusLine Hook to Current Binary]` / `[Point title Hook to Current Binary]` and previewing the absolute-path command in `render_host_details`), eliminating the stale warning on refresh.

## 2. Inspector `[+ Duplicate]` & Draft vs. Placed Headers

- [x] 2.1 Add `duplicate_bar_widget` and `duplicate_title_widget` in `src/tui/interaction.rs` cloning the inspected `WidgetInstance`, inserting at `widget_index + 1` via an undoable `app.mutate_config(...)` mutation, and advancing bar/title selection and `app.inspector.target` to the new copy.
- [x] 2.2 Update `src/tui/inspector.rs` to replace `InspectorRow::ActionApply` on placed bar and title widgets with `InspectorRow::ActionDuplicateBarWidget` and `InspectorRow::ActionDuplicateTitleWidget` (`[+ Duplicate]`), update `render_inspector_preview` headers to `Draft: <Display Name> (Gallery)`, `Placed: <Display Name> (Line N #M)`, and `Placed: <Display Name> (Title #M)`, and provide concise footer guidance for `[+ Duplicate]`.

## 3. Tests and Verification

- [x] 3.1 Add/update unit and integration tests in `src/host/doctor.rs`, `tests/host_integration.rs`, `src/tui/host_tab.rs`, `src/tui/inspector.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, and `tests/tui_e2e_workbench.rs`, and verify `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --lib -- host::doctor tui::host_tab tui::inspector`, `cargo test --test host_integration --test tui_gallery_inspector_and_interaction --test tui_welcome_themes_host_dialogs --test tui_e2e_workbench`, full `cargo test`, `openspec validate epic-2-workbench-themes-wave-1-phase-3-stale-hook-diagnostics-and-inspector-ux --strict`, and `decisions.py validate --change epic-2-workbench-themes-wave-1-phase-3-stale-hook-diagnostics-and-inspector-ux --strict` all pass.
