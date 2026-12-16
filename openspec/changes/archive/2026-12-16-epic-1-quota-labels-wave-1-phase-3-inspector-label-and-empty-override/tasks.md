# Tasks

## 1. Inspector Common Styling Label Controls and OptionText Persistence

- [x] 1.1 Add `InspectorRow::CommonLabel` and `InspectorRow::CommonLabelReset` (`[Reset label]`) to `src/tui/inspector.rs` under `"Common Styling"` gated by `capabilities.supports_label`, implement dynamic `Widget::default_label(instance)` badge formatting (`[<default> (default)]`, `[(none)]`, `[(hidden)]`, `[<custom>]`, and active-edit `[<buffer>_]`), pre-filled `TextCapture::InspectorText` activation, commit normalization (`val == default` -> `None`, explicit `Some("")` hiding, legacy `options["label"]` removal), and undoable `[Reset label]` handling, plus unit tests in `src/tui/inspector.rs`; verify with `cargo test --lib tui::inspector`.
- [x] 1.2 Update `InspectorRow::OptionText` handling in `commit_text_capture` (`src/tui/inspector.rs`) to remove `key` from `instance.options` only when `val == default` and otherwise persist `Value::String(val)` (including `""` for non-empty defaults like `cli_version.prefix`), and add unit tests in `src/tui/inspector.rs` covering non-empty-default and empty-default `OptionText` commits; verify with `cargo test --lib tui::inspector`.

## 2. Integration and End-to-End Verification

- [x] 2.1 Add Inspector integration tests in `tests/tui_gallery_inspector_and_interaction.rs` covering `supports_label` row gating across data vs. content/layout widgets, absence of duplicate `options.label` rows on `context_window`/`session_clock`, live `tokens` default-badge updates on mode change, label editing/hiding/resetting with undo/redo, legacy `options["label"]` cleanup on edit and reset, and `cli_version.prefix` empty-string override persistence; verify with `cargo test --test tui_gallery_inspector_and_interaction`.
- [x] 2.2 Add end-to-end workbench verification in `tests/tui_e2e_workbench.rs` exercising live Inspector and Bottom Status Line previews, save/reload round-trips for custom labels, explicit `""` hidden labels, `[Reset label]`, and `cli_version.prefix = ""`, then verify the full workspace passes `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `openspec validate epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override --strict`, and `decisions.py validate --change epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override --strict`.

## Workflow follow-up

- Run Step 2 independent higher-tier verification audit until `VERDICT: PASS` with zero gaps.
- Sync specs, archive `epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override`, run `decisions.py sync`, check off `2.3` in `epic-1-quota-labels-wave-1-widget-labels/tasks.md`, and sync/archive the completed parent wave `epic-1-quota-labels-wave-1-widget-labels`.
