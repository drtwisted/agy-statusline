# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/wave-8-interactive-workbench-tui/design.md` (Decisions 4, 5, and 6) for the overarching Wave 8 architecture.

Phases 1–3 have delivered:
- `WorkbenchApp` state, bounded depth-100 `HistoryStack`, `WorkbenchPrefs` under `Config.extra["_local"]["workbench"]`, `TextCapture`, responsive `WorkbenchLayout`, `render_chrome`, `handle_event`, and deterministic `TestBackend` `run_headless_events`.
- Dedicated Settings modal (`src/tui/settings.rs`) anchored inside `layout.middle_area` with modal input trapping and `Ctrl+Z`/`Ctrl+Y` live undo/redo.
- Wave 2 config/presets/transfer primitives (`list_presets`, `presets_dir_for_config`, `PresetCatalog`, `PresetApplyScope`, `PresetApplyOptions`, `apply_preset`, `export_portable`, `import_config`, `ImportMode`, `ImportSafetyWarning`, `save_config`, `SaveOptions`, `SaveError::OverwriteConfirmationRequired`).
- Wave 4 host primitives (`inspect_hooks`, `install_hook`, `uninstall_hook`, `configure_status_line`, `diagnose_host`, `displaced_hooks_sidecar_path`, `format_hook_command`, `CommandEnv`).

Phase 4 completes the remaining interactive tabs and dialogs in four focused modules (`src/tui/welcome.rs`, `src/tui/themes.rs`, `src/tui/host_tab.rs`, `src/tui/dialogs.rs`) and wires them into `app.rs`, `chrome.rs`, `input.rs`, `interaction.rs`, and `mod.rs`.

## Goals / Non-Goals

**Goals:**
- Deliver first-run onboarding via `src/tui/welcome.rs` backed by `_local.workbench.welcome_dismissed` without repeating a Welcome launcher in main chrome.
- Deliver non-destructive live theme browsing, scope selection, auto-revert on leave, and undoable Apply in `src/tui/themes.rs` (`F4`).
- Deliver interactive Antigravity CLI hook management, `statusLine` option tuning, external-hook force-overwrite confirmation, restore-previous uninstall, and doctor diagnostics in `src/tui/host_tab.rs` (`F7`).
- Deliver safe saving (`Ctrl+S`), `F8` corrupt-config backup-and-overwrite modal, Import/Export modal (`F6`/`I`/`E`) with mandatory v2 `custom_command` safety confirmation, dirty-state quit guard (`q`), and `?` Help overlay in `src/tui/dialogs.rs`.
- Keep all tests 100% deterministic and headless via `TestBackend` and injectable `CliEnv`/temp paths.

**Non-Goals:**
- Cross-screen full end-to-end journey suite and piped-mode terminal-isolation audits (Phase 5: `wave-8-phase-5-e2e-verification-and-tui-polish`).
- Adding any new external crate dependencies or changing Wave 2 / Wave 4 public library contracts.

## Decisions

### Decision 1: Host & Preset Environment Context on `WorkbenchApp`
- **Choice:** Extend `WorkbenchApp` with environment-derived optional paths and `CommandEnv`:
  - `host_settings_path: Option<PathBuf>` (resolved via `env.resolve_host_settings_path(None)` in `from_env`)
  - `sidecar_path: Option<PathBuf>` (derived from `config_path`'s parent via `displaced_hooks_sidecar_path`)
  - `presets_dir: Option<PathBuf>` (derived from `config_path` via `presets_dir_for_config`)
  - `command_env: CommandEnv` (from `env.to_command_env()`)
  - `cli_config_override: Option<PathBuf>` (so `format_hook_command` preserves `--config` when invoked with an override)
  - Provide a builder/setter helper `WorkbenchApp::with_host_paths(...)` so headless tests using `WorkbenchApp::new(...)` can inject isolated temp host/sidecar/preset paths without touching user directories.
- **Rationale:** Matches Wave 7 `CliEnv` determinism and guarantees headless TUI tests never read or write real `~/.gemini/antigravity-cli/settings.json` or `~/.config/agy-statusline/`.
- **Alternatives Considered:** Reading `std::env` directly inside `host_tab.rs`/`themes.rs` (breaks test isolation and violates Wave 7 `CliEnv` discipline).

### Decision 2: Effective Preview Config Pattern for Non-Destructive Live Previews
- **Choice:** Add `WorkbenchApp::effective_preview_config(&self) -> &Config` and `WorkbenchApp::preview_badge(&self) -> Option<String>`:
  - When the Welcome window is open and has a starter preset selected (`welcome.staged_preview: Option<(String, Config)>`), return that staged `Config`.
  - When on `WorkbenchTab::Themes` and `themes.staged_preview: Option<(String, Config)>` is active, return that staged `Config` and badge `Some(format!("[PREVIEW: {name}]"))`.
  - Otherwise return `&self.config` and `None`.
  - `WorkbenchApp::refresh_previews(width)` and `chrome::render_title_bar` render from `effective_preview_config()`, and `chrome::render_top_strip` / `render_bottom_preview` display the `[PREVIEW: <name>]` badge whenever `preview_badge()` is `Some`.
  - Switching away from `WorkbenchTab::Themes` (in `WorkbenchApp::set_tab`, `next_tab`, `prev_tab`) automatically clears `themes.staged_preview` so the live preview reverts to `&self.config` immediately without ever mutating `self.config` or `self.history`.
- **Rationale:** Guarantees 100% non-destructive theme and Welcome starter-preset previews with zero undo-stack pollution and instant auto-revert on tab change.
- **Alternatives Considered:** Mutating `app.config` and stashing a rollback clone (risks dirty-flag flicker, stale undo history, or leaked edits if any exit path skips rollback).

### Decision 3: Welcome Startup Initialization & Persistence of `"Don't show again"`
- **Choice:**
  - Initialize `app.welcome.open = !prefs.welcome_dismissed && !config_status.is_degraded()` inside `WorkbenchApp::new` (which `from_env` calls). Suppressing Welcome when `config_status.is_degraded()` ensures `F8` corrupt-config recovery takes immediate priority over onboarding when a malformed `settings.json` was loaded.
  - Anchor the Welcome modal inside `layout.middle_area` (just like Settings) so the Top Title and Bottom Status Line stay visible behind Welcome while previewing starter presets.
  - Rows inside Welcome (`WelcomeRow`):
    1. Welcome message / intro lines (non-interactive)
    2. Starter preset selector (`Keep Current` + built-in presets; `h`/`l`/arrows/click cycles and live-previews on bars behind)
    3. Opt-in experimental drag-and-drop checkbox (`_local.workbench.drag_and_drop`) + explicit terminal/tmux/SSH flakiness caveat line
    4. Optional `agy` `statusLine` hook toggle (wired to Wave 4 `inspect_hooks` / `install_hook` / `uninstall_hook`)
    5. Optional `agy` `title` hook toggle (wired to Wave 4 `inspect_hooks` / `install_hook` / `uninstall_hook`)
    6. `"Don't show again"` checkbox (**unchecked by default**, synced with `_local.workbench.welcome_dismissed`)
    7. `[Start Editing]` button (also dismissible via `Esc`)
  - On dismissal:
    - If a starter preset (other than `Keep Current`) was selected, apply it onto `app.config` via `app.mutate_config(...)` while preserving `_local`.
    - Write the chosen `drag_and_drop` and `welcome_dismissed` flags into `app.config`'s `_local.workbench`.
    - If `welcome_dismissed` was checked (`true`) and `app.config_path` is `Some(path)` and `!app.config_status.is_degraded()`: persist `_local.workbench` to disk via `save_config` (updating `saved_config`'s `_local.workbench` and saving `saved_config` if other dirty edits exist, or saving `app.config` and calling `mark_saved()` if no other edits exist). That way checking `"Don't show again"` and dismissing Welcome persists across relaunches even if the user quits without pressing `Ctrl+S`, while keeping any chosen starter preset undoable via `Ctrl+Z` and dirty until `Ctrl+S`.
  - Update existing Phase 1–3 test helpers (`default_app()` / `test_app()`) to dismiss Welcome (or set `welcome_dismissed: true`) so existing Gallery/Inspector/Settings tests target the main workspace directly, while `tests/tui_welcome_themes_host_dialogs.rs` tests first-run Welcome startup behavior end to end.
- **Rationale:** Keeps `WorkbenchApp::new` and `WorkbenchApp::from_env` faithful to the startup Welcome contract without breaking degraded-config recovery or existing Phase 1–3 tests.
- **Alternatives Considered:** Only opening Welcome in `run_workbench()` (would make startup Welcome untestable via `WorkbenchApp::from_env` in headless tests).

### Decision 4: `[Themes]` Apply Scope Mapping to Wave 2 `PresetApplyOptions`
- **Choice:** Expose four clear `ThemeApplyMode` options in `[Themes]` backed directly by Wave 2 `apply_preset`:
  1. `Lines Only` -> `PresetApplyOptions { scope: PresetApplyScope::LayoutAndVisual, include_title: false }` (default)
  2. `Lines + Title` -> `PresetApplyOptions { scope: PresetApplyScope::LayoutAndVisual, include_title: true }`
  3. `Visual Only` -> `PresetApplyOptions { scope: PresetApplyScope::VisualOnly, include_title: false }`
  4. `Full` -> `PresetApplyOptions { scope: PresetApplyScope::FullReset, include_title: true }`
  - In all modes, preserve `current.extra.get("_local")` across `apply_preset` so local workbench preferences (`welcome_dismissed`, `drag_and_drop`, `hover_feedback`) are never unexpectedly wiped by applying a theme.
  - Render preset list + scope selector + `[Apply]` + `[Revert]` + `[Reload]` in `[2] Main Pane`, and render detailed preset metadata (source built-in/user path, description, tags, line count, paired title info, and non-fatal `PresetDiagnostic` warnings) in `[3]` (when split) or inline when narrow.
- **Rationale:** Covers every scope named in the proposal (`Full`, `Lines + Title`, `Lines Only`) plus Wave 2's `VisualOnly` while keeping `_local` machine preferences safe.
- **Alternatives Considered:** Exposing raw `PresetApplyScope` without `include_title` toggle (would omit `Lines + Title`).

### Decision 5: Unified Modal Stack (`ActiveDialog`) and Input Priority
- **Choice:** Add `dialogs: DialogState` on `WorkbenchApp` with an explicit `ActiveDialog` enum:
  - `ActiveDialog::None`
  - `ActiveDialog::ImportExport(ImportExportDialog)` (mode: `Export | Import`, `import_mode: ImportMode`, `path_input: String`, `pending_safety_confirmation: Option<PendingImportConfirmation>`, `error: Option<String>`, `selected_action: usize`)
  - `ActiveDialog::CorruptOverwrite(CorruptOverwriteDialog)` (`diagnostic: ConfigDiagnostic`, `quit_after_save: bool`, `selected_action: usize` for `[Backup to .corrupt.*.bak & Save]`, `[Export Copy Instead]`, `[Cancel]`)
  - `ActiveDialog::QuitGuard(QuitGuardDialog)` (`selected_action: usize` for `[Save & Quit]`, `[Discard & Quit]`, `[Cancel]`)
  - `ActiveDialog::Help(HelpDialog)` (`scroll_offset: usize`)
  - `ActiveDialog::HostForceOverwrite(HostForceOverwriteDialog)` (`hook: HookKind`, `conflict_summary: String`, `selected_action: usize` for `[Force Overwrite & Backup Previous]`, `[Cancel]`)
  - Extend `TextCapture` with `DialogPath` so typing file paths in Import/Export suppresses all navigation/section/quit hotkeys automatically.
  - Input dispatch priority in `src/tui/input.rs`:
    1. `Ctrl+C` (immediate exit)
    2. Active `TextCapture` (literal typing, `Enter` commits, `Esc` cancels text input only)
    3. Active `dialogs.active != ActiveDialog::None` (modal traps keyboard & mouse; `Esc` closes modal)
    4. `app.welcome.open` (modal traps keyboard & mouse; `Esc` dismisses)
    5. `app.settings.open` (modal traps keyboard & mouse; `Ctrl+Z`/`Ctrl+Y` allowed)
    6. Global shortcuts (`Ctrl+S` safe save, `Ctrl+Z`/`Ctrl+Y` undo/redo, `F4` Themes, `F6`/`I`/`E` Import/Export, `F7` Host, `F8` Corrupt recovery when degraded, `,` Settings, `?` Help, `q` dirty-aware quit)
    7. Tab/section dispatch (`StatusLine`, `WindowTitle`, `Themes`, `Host`)
  - Render order in `chrome::render_chrome`: base chrome -> `app.settings.open` -> `app.welcome.open` -> `app.dialogs.active` (highest z-order, anchored cleanly inside `layout.middle_area` or centered safely within `layout.area` while respecting `LayoutMode::TooSmall` early return).
- **Rationale:** Single deterministic modal priority chain eliminates overlapping-modal event leaks and guarantees `F8` recovery and `QuitGuard` can safely chain (`[Save & Quit]` -> `CorruptOverwrite` -> `[Export Copy Instead]` -> `ImportExport(Export)`).
- **Alternatives Considered:** Independent boolean flags per dialog (prone to inconsistent precedence and overlapping renders).

## Risks / Trade-offs

- **Existing Phase 1–3 tests expect immediate main-workspace access and dirty `q` quit** -> Mitigated by updating Phase 1–3 test helpers (`default_app`/`test_app`) to dismiss Welcome, updating `src/tui/mod.rs`'s `headless_events_route_tabs_focus_mocks_undo_redo_and_quit` to verify dirty quit guard or clean quit, and keeping all Phase 1–3 behavioral assertions intact.
- **Host tab or Welcome hook actions running in environments where host settings path cannot be resolved** -> Mitigated by cleanly surfacing a non-fatal diagnostic/status error message in the UI instead of panicking or unwrapping.
- **Long warning lists in Import v2 `custom_command` safety confirmation or Host doctor diagnostics on `80x24` / `60x20` viewports** -> Mitigated by vertical scroll offsets (`j`/`k`/arrows/wheel) and clamped saturating rect geometry inside every dialog and tab body.
- **Corrupt config overwritten accidentally through `[Save & Quit]`** -> Mitigated by routing both `Ctrl+S` and `[Save & Quit]` through a single `WorkbenchApp::try_save_config(quit_after_save: bool)` helper that always intercepts `ConfigStatus::Degraded` and `SaveError::OverwriteConfirmationRequired` and opens `ActiveDialog::CorruptOverwrite`.
