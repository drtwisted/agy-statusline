# Tasks

## 1. Settings Shape Controls & Option A Element Shape Picker Modal

- [x] 1.1 Create `src/tui/shape_picker.rs` (exported from `src/tui/mod.rs`) implementing `ShapePickerState`, `ShapePickerFooterFocus`, `ShapePickerRow`, `build_shape_picker_rows()` (5 grouped sections over `builtin_cap_shapes()`), Option A rounded `render_shape_picker_modal` (`rounded_block`, `section_divider_line`, `selected_row_line`, `soft_pill_spans_on_bg`, `semantic_switch_spans` for `Keep Spacing`, fixed-slot `action_button_slot_spans` for `( Apply )`/`( Cancel )`, PUA-free NF-off rendering using `recipe.nf_off_preview`), and hit-rect structs with unit tests (`cargo test --lib tui::shape_picker`).
- [x] 1.2 Add `SettingsRow::GlobalCapShape`, `SettingsRow::GlobalCapsuleFill`, and `SettingsRow::GlobalCapJoin` above `GlobalCap { Start }` in `src/tui/settings.rs` (inline stepping + `Enter`/click opening Shape Picker on `GlobalCapShape`, undoable stepping on `Capsule Fill` and `Cap Join`), and remove the stale `Powerline (E8)` read-only placeholder from Settings, updating unit tests (`cargo test --lib tui::settings`).
- [x] 1.3 Wire `shape_picker: ShapePickerState`, `open_shape_picker`, `commit_shape_picker` (single undoable `HistoryStack` mutation), `cancel_shape_picker`, and live staged preview in `WorkbenchApp::effective_preview_config()` (`src/tui/app.rs`), modal keyboard handling (`src/tui/input.rs`), mouse hit-rect routing (`src/tui/interaction.rs`), and overlay frame rendering (`src/tui/mod.rs` / `src/tui/chrome.rs`), with unit tests (`cargo test --lib tui::app --lib tui::input --lib tui::interaction`).
- [x] 1.4 Update any pre-existing `tests/tui_*.rs` assertions referencing the removed Settings `Powerline (E8)` placeholder and run full verification (`cargo test --lib tui::style`, `cargo test --lib tui::icons`, `cargo test`, `cargo clippy --all-targets -- -D warnings`) confirming zero warnings, zero doc-sync drift, and zero regressions.

## Workflow follow-up

- Run independent Step 2 verification and strict decision validation (`decisions.py validate --change epic-6-element-shapes-wave-3-phase-1-settings-shape-controls-and-picker-modal --strict`).
- Sync delta specs, archive `epic-6-element-shapes-wave-3-phase-1-settings-shape-controls-and-picker-modal`, sync decisions, and tick task `2.1` in `openspec/changes/epic-6-element-shapes-wave-3-tui-cap-style-ux/tasks.md`.
