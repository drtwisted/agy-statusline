# Design

## Context

See `proposal.md` for motivation and `openspec/changes/epic-2-workbench-themes-wave-1-quota-and-models/design.md` (Decisions 3 and 4) for the parent wave contract.

Two usability gaps remain in Wave 1:
1. **Stale hook binary drift (`src/host/doctor.rs`, `src/tui/host_tab.rs`):** `diagnose_host` verifies that a hook's executable resolves on disk/`PATH`, but never compares it against `CommandEnv::current_exe`. Meanwhile `[Host: agy]` calls `format_hook_command_with_fallback` with `CommandStrategy::Auto`, which re-emits bare `"agy-statusline"` whenever a stale copy exists on `PATH`.
2. **No-op Inspector `[Apply]` & subtle preview headers (`src/tui/inspector.rs`, `src/tui/interaction.rs`):** Placed `StatusLineWidget` and `TitleWidget` targets render `InspectorRow::ActionApply` (a no-op toast), lack a direct `[+ Duplicate]` action for pairing widgets such as `5h` + `weekly` `quota`, and label both drafts and placed widgets as `Preview: ...`.

## Goals / Non-Goals

**Goals:**
- Detect stale or mismatched owned `agy-statusline` hook binaries strictly read-only (zero subprocesses) inside `diagnose_host` using `fs::canonicalize` and optional `fs::metadata` comparison, emitting `DiagnosticSeverity::Warn` (`hook.command_stale`).
- Enable one-action refresh to `current_exe` (`CommandStrategy::AbsolutePath`) from `[Host: agy]` when `hook.command_stale` is detected (preserving existing `HostTabRow` ordering/focus behavior).
- Replace Inspector's no-op `[Apply]` with `[+ Duplicate]` (`ActionDuplicateBarWidget` / `ActionDuplicateTitleWidget`) inserting an identical clone at `widget_index + 1` via an undoable mutation and advancing selection + Inspector focus to the new copy.
- Upgrade `render_inspector_preview` headers to explicit `Draft: <Display Name> (Gallery)`, `Placed: <Display Name> (Line N #M)`, and `Placed: <Display Name> (Title #M)` labels.

**Non-Goals:**
- Spawning any external subprocess inside `diagnose_host`.
- Introducing theme catalogs, Nerd Font detection, or TUI chrome decluttering (Waves 2–4).
- Modifying `src/widgets/mocks.rs` or golden snapshots.

## Decisions

### Decision 1: Pure Read-Only Canonical Path & Metadata `hook.command_stale` Detection
- **Choice:**
  - Add `pub const HOOK_COMMAND_STALE: &str = "hook.command_stale";` to `diagnostic_codes` in `src/host/doctor.rs` (already publicly re-exported via `src/host/mod.rs`).
  - Have `check_command_executability` (and its helpers `check_explicit_path_executable` / `check_path_env_executable`) return `(bool, Option<PathBuf>)` — `(has_error, resolved_executable)`.
  - In `diagnose_hook_object`, when `resolved_exe` is `Some(hook_exe)`, `matches!(state, HookState::Installed(_) | HookState::InstalledDisabled(_))`, and `env.current_exe` is `Some(cur_exe)`:
    - Call `fs::canonicalize(&hook_exe)` and `fs::canonicalize(cur_exe)`. Only compare when BOTH canonicalizations succeed (avoiding false positives in synthetic tests where `current_exe` points to a non-existent dummy path).
    - If `canon_hook != canon_cur`, build an optional concise metadata comparison note from `fs::metadata(&canon_hook)` and `fs::metadata(&canon_cur)` (older/newer mtime delta and/or differing byte sizes), and push `HostDiagnostic` with `DiagnosticSeverity::Warn`, `code: diagnostic_codes::HOOK_COMMAND_STALE`, `hook: Some(hook)`, message naming both canonical paths (+ metadata note), and remediation instructing the user to refresh the hook to the active binary (e.g., `[Host: agy]` or `agy-statusline install --command-strategy absolute-path` / refreshing the hook).
- **Rationale:** Zero subprocesses, instant, sandbox-safe, catches same-version local rebuilds, and gracefully skips synthetic non-existent `current_exe` paths.

### Decision 2: One-Action Refresh to `current_exe` on `[Host: agy]` Without Breaking Row Ordering
- **Choice:**
  - Add helper `hook_is_stale(app: &WorkbenchApp, hook: HookKind) -> bool` checking `app.host_tab.report` for `diagnostic_codes::HOOK_COMMAND_STALE` on `Some(hook)`.
  - In `src/tui/host_tab.rs`, add helper `format_host_tab_hook_command(app: &WorkbenchApp, hook: HookKind)`: when `hook_is_stale(app, hook)` is true and `app.command_env.current_exe` is `Some(cur)`, format via `format_hook_command(CommandFormatOptions { hook, strategy: CommandStrategy::AbsolutePath(cur.clone()), config_override: app.cli_config_override.as_deref() }, &app.command_env)`. Otherwise delegate to `format_hook_command_with_fallback`.
  - Use `format_host_tab_hook_command` in `install_host_hook` and `render_host_details`.
  - In `format_host_row`, render `HostTabRow::StatusLineInstall` / `HostTabRow::TitleInstall` as `[Point statusLine Hook to Current Binary]` / `[Point title Hook to Current Binary]` (highlighted in `Color::Yellow` bold) whenever `hook_is_stale(app, hook)` is true, and keep `[Install / Update <key> Hook]` otherwise.
- **Rationale:** Keeps `StatusLineInstall` as the first interactive row (preserving existing `[Host: agy]` keyboard/mouse tests) while guaranteeing that clicking or pressing Enter on it when stale actually bypasses a stale `PATH` copy and repoints the hook to `current_exe`.

### Decision 3: Inspector `[+ Duplicate]` (`widget_index + 1`) & Explicit `Draft:` / `Placed:` Headers
- **Choice:**
  - Add `pub fn duplicate_bar_widget(app: &mut WorkbenchApp, line_index: usize, widget_index: usize) -> bool` and `pub fn duplicate_title_widget(app: &mut WorkbenchApp, widget_index: usize) -> bool` in `src/tui/interaction.rs`:
    - Validate bounds, clone the target `WidgetInstance`, insert at `widget_index + 1` inside `app.mutate_config(...)`, update `app.bar_selected_line` / `app.bar_selected_widget` (or `app.title_selected_widget`) to `widget_index + 1`, update `app.inspector.inspect_bar_widget(line_index, widget_index + 1)` (or `inspect_title_widget(widget_index + 1)`), clear any `active_element`, and set an informative `app.status_message`.
  - In `src/tui/inspector.rs`:
    - Replace `InspectorRow::ActionApply` with `InspectorRow::ActionDuplicateBarWidget` and `InspectorRow::ActionDuplicateTitleWidget` rendered as `[+ Duplicate]`, wired to `duplicate_bar_widget` and `duplicate_title_widget`, with clear footer guidance.
    - Update `render_inspector_preview` headers to:
      - `Draft: {display_name} (Gallery)` for `GalleryWidget`
      - `Placed: {display_name} (Line {} #{})` for `StatusLineWidget`
      - `Placed: {display_name} (Title #{})` for `TitleWidget`
      - `Settings: Window Title` (or `Placed: Window Title`) for `TitleSettings` (keep `Window Title` clean and unmistakable).
- **Rationale:** Makes duplicating a placed widget (such as pairing `5h` and `weekly` `quota`) immediate, adjacent, focused, and undoable, while removing the confusing no-op `[Apply]` button.

## Risks / Trade-offs

- **[Existing `diagnose_host` tests that construct `CommandEnv` with a real `current_exe` and a different dummy hook executable in a temp dir]** → Audit `src/host/doctor.rs`, `tests/host_integration.rs`, and `tests/cli_preview_doctor_and_e2e.rs` to verify whether any test passes an existing `current_exe` distinct from its temp dummy script and asserts `overall_severity() == Ok` / `!has_warnings()`.
- **[Existing Inspector tests referencing `InspectorRow::ActionApply` or `"Preview: ..."`]** → Update any affected assertions cleanly to `[+ Duplicate]` and `Draft:`/`Placed:` headers while keeping all undo/redo and mouse/keyboard tests passing.
