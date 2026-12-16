# Proposal

## Why

The Property Inspector currently has no Common Styling control for `WidgetInstance.label`, and `commit_text_capture` in `src/tui/inspector.rs` unconditionally removes the option key whenever a user commits an empty text buffer—making it impossible to clear any label or text option with a non-empty default (such as `ctx`, `RAM`, or `cli_version`'s `prefix = "v"`) from the interactive workbench TUI.

## What Changes

- Add `InspectorRow::CommonLabel` and `InspectorRow::CommonLabelReset` (`[Reset label]`) under **Common Styling** in `src/tui/inspector.rs` whenever the inspected widget's `WidgetCapabilities.supports_label` is `true`, displaying explicit state badges (`[<default> (default)]`, `[(hidden)]`, `[(none)]`, or `[<custom>]`) queried dynamically from `Widget::default_label(instance)`.
- Update `apply_inspector_row` and `commit_text_capture` in `src/tui/inspector.rs` so editing `CommonLabel` pre-fills the active effective label, persists `Some("")` when cleared on a widget with a non-empty default, normalizes to `None` when committed text equals the widget default, and removes any stale legacy `instance.options["label"]` key; activating `[Reset label]` sets `instance.label = None` and removes legacy `options["label"]` via undoable mutation.
- Fix generic `InspectorRow::OptionText` handling in `commit_text_capture` (`src/tui/inspector.rs`) to remove the option key only when `val == default`, storing `Value::String("")` explicitly whenever a non-empty default (such as `cli_version.prefix`) is cleared.
- Add Inspector unit tests in `src/tui/inspector.rs` and integration/E2E tests in `tests/tui_gallery_inspector.rs` and `tests/tui_e2e_verification.rs` covering label editing, empty-string hiding, `[Reset label]`, undo/redo, legacy `options.label` migration, dynamic `tokens` default updates, and `OptionText` empty-string persistence.

## Capabilities

### New Capabilities
- None (delivers TUI Inspector editing and persistence for Wave 1's `widget-configurable-labels` capability).

### Modified Capabilities
- `tui-gallery-inspector-and-interaction`: Add Common Styling `label` and `[Reset label]` controls and persist explicit empty strings for non-empty-default label and `OptionText` fields.

## Impact

- **Parent wave:** `openspec/changes/epic-1-quota-labels-wave-1-widget-labels/` (Decisions D-003, D-004, D-005)
- **Depends on:** `epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract`, `epic-1-quota-labels-wave-1-phase-2-catalog-label-migration`
- **Consumed by:** `epic-1-quota-labels-wave-2-quota-modes` and end users of the interactive Workbench TUI
