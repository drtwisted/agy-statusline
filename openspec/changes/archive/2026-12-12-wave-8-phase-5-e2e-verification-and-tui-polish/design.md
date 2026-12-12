# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/wave-8-interactive-workbench-tui/design.md` for Wave 8 architecture and risks.

Phases 1–4 have delivered the complete Live Visual Workbench TUI (`src/tui/{mod,app,layout,render_bridge,input,interaction,chrome,gallery,inspector,settings,welcome,themes,host_tab,dialogs}.rs`) plus focused per-phase integration suites (`tests/tui_shell_and_layout.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_settings_window.rs`, `tests/tui_welcome_themes_host_dialogs.rs`).

Phase 5 adds the comprehensive cross-screen end-to-end headless verification suite (`tests/tui_e2e_workbench.rs`), verifies piped-mode terminal isolation (both runtime binary output and static `src/` import boundary), resolves any subtle edge-case polish discovered by cross-screen journeys, and runs the final Wave 8 quality audit (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, full `cargo test`).

## Goals / Non-Goals

**Goals:**
- Verify full multi-step cross-screen user journeys in a single deterministic headless suite (`tests/tui_e2e_workbench.rs`) using `ratatui::backend::TestBackend` and isolated temp directories + `CliEnv`.
- Prove zero panics, non-overlapping layout rects, and proper narrow-terminal overlay / resize-guard behavior across every tab and modal at `160x45`, `120x35`, `80x24`, `60x20`, and `36x10`.
- Enforce piped-mode terminal isolation both at runtime (asserting zero TUI terminal-setup ANSI escape sequences on piped `statusLine` and `--title` invocations) and statically (asserting zero `ratatui`/`crossterm` imports outside `src/tui/`).
- Fix any genuine edge-case bugs or polish issues uncovered while executing these end-to-end journeys, keeping all lints and tests clean.

**Non-Goals:**
- Adding new v1 features, changing CLI subcommand contracts, or introducing new external dependencies.
- Modifying real user `~/.gemini` or `~/.config` files during any test.

## Decisions

### Decision 1: Consolidated Cross-Screen E2E Suite in `tests/tui_e2e_workbench.rs`
- **Choice:** Organize `tests/tui_e2e_workbench.rs` into six clearly named, self-contained deterministic integration tests mirroring the proposal journeys:
  1. `e2e_journey_first_launch_welcome_to_settings_save_and_relaunch` — Fresh `WorkbenchApp::from_env` -> Welcome unchecked default -> starter preset quick-pick -> `"Don't show again"` -> dismiss -> Settings `,` verifying synced `_local.workbench` prefs + `E9` global edits -> `Ctrl+S` save -> reload via `WorkbenchApp::from_env` confirming Welcome suppressed & globals persisted -> `export_portable` omits `_local`.
  2. `e2e_journey_keyboard_mouse_click_activate_place_swap_inspector_undo_and_save` — Section focus `1`–`4`, vim `hjkl` browse, `/` search -> click-activate gallery tile -> hover & click bottom bar slot to place -> click-activate bar widget -> hover & click another bar widget to swap -> re-click active widget & `Esc` deselect without mutation -> Inspector option & color edits -> `Ctrl+Z`/`Ctrl+Y` -> `Ctrl+S` save -> reload config from disk verifying exact fidelity.
  3. `e2e_journey_themes_preview_revert_apply_and_undo` — `[Themes]` (`F4`) live preview with `[PREVIEW: <name>]` badge -> switch tab auto-revert without dirtying config -> return, select `Lines + Title` / `Full` scope, Apply -> verify `_local` preserved -> `Ctrl+Z` revert.
  4. `e2e_journey_host_lifecycle_import_v2_safety_and_f8_corrupt_recovery` — Isolated temp host `settings.json` (`[Host: agy]` inspect -> install -> configure `padding`/`stack_with_default` -> uninstall), Import modal (`I`) with v2 `custom_command` payload refusing to apply until confirmed, and `F8` corrupt-config `.corrupt.<timestamp>.bak` backup-and-save flow.
  5. `e2e_responsive_viewport_matrix_across_all_screens_and_modals` — Exercise `160x45`, `120x35`, `80x24`, `60x20`, and `36x10` across all 4 tabs (`StatusLine`, `WindowTitle`, `Themes`, `Host`) and all modals (`Welcome`, `Settings`, `ImportExport`, `CorruptOverwrite`, `QuitGuard`, `Help`), asserting zero panics, non-overlapping layout rects, narrow `80x24` Inspector overlay open/dismiss keeping Top Title and Bottom Status Line visible, and `36x10` resize guard.
  6. `e2e_piped_mode_terminal_isolation_and_tui_crate_boundary` — Execute the compiled `agy-statusline` binary (`env!("CARGO_BIN_EXE_agy-statusline")`) in piped `statusLine` and `--title` modes (healthy and degraded configs), asserting exit code 0 and zero TUI control sequences (`\x1b[?1049`, `\x1b[?1000`, `\x1b[?1002`, `\x1b[?1003`, `\x1b[?1006`, `\x1b[?25l`) on stdout/stderr, plus recursively scanning `src/` outside `src/tui/` to assert zero `ratatui` or `crossterm` imports.
- **Rationale:** Complements Phases 1–4 unit/component tests with true multi-screen stateful journeys and enforces Wave 8's terminal-isolation invariant continuously in CI.
- **Alternatives Considered:** Appending journeys into existing per-phase test files (obscures cross-phase coverage and deviates from `proposal.md`'s explicit `tests/tui_e2e_workbench.rs` artifact).

### Decision 2: Polish-Only Scope for Any `src/tui/` Adjustments
- **Choice:** Only touch `src/tui/` if the end-to-end journeys or `cargo clippy --all-targets -- -D warnings` uncover a concrete layout overlap, state edge case, or panic risk; keep every fix minimal, strictly scoped, and covered by a regression assertion in `tests/tui_e2e_workbench.rs`.
- **Rationale:** Preserves stability of the already verified Phases 1–4 implementation while ensuring Phase 5 can polish any real cross-screen edge case immediately.

## Risks / Trade-offs

- **Binary subprocess test in `tests/tui_e2e_workbench.rs` inheriting host environment variables** -> Mitigated by using `Command::env_clear()` (or overriding `HOME`, `XDG_CONFIG_HOME`, `AGY_STATUSLINE_CONFIG`, `AGY_STATUSLINE_HOST_SETTINGS`, `NO_COLOR`) and isolated temp dirs cleaned up after each test.
- **Static `src/` scan false positives on doc comments mentioning `ratatui`/`crossterm`** -> Mitigated by checking non-comment code lines (or `use ratatui` / `use crossterm` / `ratatui::` / `crossterm::` outside `//` comments) under `src/` excluding `src/tui/`.
