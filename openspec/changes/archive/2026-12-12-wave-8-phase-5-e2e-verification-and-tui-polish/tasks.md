# Tasks

## 1. End-to-End Headless Workbench Journeys (`tests/tui_e2e_workbench.rs`)

- [x] 1.1 Create `tests/tui_e2e_workbench.rs` implementing deterministic headless `TestBackend` end-to-end journeys 1–4: (1) first launch -> Welcome startup (unchecked `"Don't show again"`) -> starter preset quick-pick -> dismiss -> Settings (`,`) synced `_local.workbench` prefs & `E9` global edits -> `Ctrl+S` save, relaunch suppression, and `export_portable` cleanliness; (2) section focus `1`–`4`, vim `hjkl` gallery browse, `/` search, click-activate gallery widget -> hover & click bottom bar to place, click-activate bar widget -> hover & click another widget to swap, re-click & `Esc` deselect, Inspector option & color edits, `Ctrl+Z`/`Ctrl+Y` undo/redo, and `Ctrl+S` save + disk reload verification; (3) `[Themes]` live preview -> tab-switch auto-revert -> return & scoped Apply preserving `_local` -> `Ctrl+Z` revert; and (4) `[Host: agy]` inspect/install/configure/uninstall against an isolated temp `settings.json`, Import modal v2 `custom_command` mandatory safety confirmation, and `F8` corrupt-config `.corrupt.<timestamp>.bak` backup-and-save recovery; verify with `cargo test --test tui_e2e_workbench`.
- [x] 1.2 Add the responsive viewport matrix test (`160x45`, `120x35`, `80x24`, `60x20`, `36x10` across all 4 tabs and all modals asserting zero panics, non-overlapping layout rects, narrow `80x24` overlay Inspector toggle/dismiss preserving Top Title and Bottom Status Line, and `36x10` resize guard) and the piped-mode terminal-isolation + static `src/` TUI crate boundary test (compiled binary piped `statusLine` and `--title` runs emitting zero alternate-screen/mouse-capture/cursor-hide escapes plus scanning `src/` outside `src/tui/` for zero `ratatui`/`crossterm` imports) in `tests/tui_e2e_workbench.rs`; verify with `cargo test --test tui_e2e_workbench`.

## 2. TUI Polish & Final Wave 8 Quality Verification

- [x] 2.1 Resolve any edge-case layout, interaction, or diagnostic polish issues uncovered by the E2E journeys (if any), and run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and full `cargo test` confirming zero warnings and 100% passing tests across the entire workspace.

## Workflow follow-up

- Run independent higher-tier Step 2 verification on the completed implementation.
- Sync `tui-e2e-verification` to `openspec/specs/`, archive `wave-8-phase-5-e2e-verification-and-tui-polish`, sync decisions, and mark Task 2.5 `[x]` in `openspec/changes/wave-8-interactive-workbench-tui/tasks.md`.
- Because Task 2.5 completes all tasks in `wave-8-interactive-workbench-tui/tasks.md`, validate, sync `interactive-workbench-tui` to `openspec/specs/`, archive `wave-8-interactive-workbench-tui`, and sync Wave 8 parent decisions via `decisions.py sync --change wave-8-interactive-workbench-tui`.
