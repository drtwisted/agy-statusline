# Proposal

## Why

Selecting `(none)` for a widget's `Icon` option in the Property Inspector currently calls `inst.options.remove("icon")`, which leaves the key omitted and causes `push_icon_prefix` to render the widget's default Nerd Font symbol instead of nothing. Separating `Default` (omitted), `None` (`""`), and `Custom` in the Inspector eliminates this bug while making automatic Nerd Font fallback easy to inspect and restore.

## What Changes

- **`src/tui/inspector.rs`**:
  - Update `InspectorRow::OptionGlyph` stepping and text-capture commit logic for `key == "icon"` (three-state cycle: `Default` -> removes `"icon"`, `None` -> inserts `Value::String("")`, `Custom` -> inserts `Value::String(preset)`).
  - Update `format_inspector_row` for `OptionGlyph` (`key == "icon"`) so:
    - Omitted `options["icon"]` renders `Default (<glyph>)` when the inspected widget's `default_nerd_icon(instance)` is `Some(glyph)` and `app.resolved_nerd_font()` is `true` (or `Default` otherwise).
    - Explicit `options["icon"] == ""` renders `None`.
    - Explicit non-empty string renders the chosen glyph.
  - Ensure contextual hint footer explains `Default` vs `None` clearly when the `Icon` row is selected.
- **Tests (`src/tui/inspector.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_e2e_workbench.rs`)**:
  - Verify stepping `Default -> None -> Custom -> Default` with Nerd Font enabled (`NerdFontMode::On`) suppresses any Nerd Font symbol when `None` is selected and restores it on `Default`.
  - Verify undo/redo and config save/reload preserve explicit `options["icon"] = ""` vs omitted `options["icon"]`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-gallery-inspector-and-interaction`: Add 3-state `Default` / `None` / `Custom` behavior and display for widget `Icon` in the Property Inspector.

## Impact

- **Parent Wave:** `openspec/changes/epic-3-ux-and-agents-wave-1-agents-and-icon-fixes/`
- **Depends on:** `epic-3-ux-and-agents-wave-1-phase-2-subagents-widget-and-mocks` (sequential Wave 1 phase order; verifies live preview output alongside updated `subagents` mocks).
- **Downstream consumers:** `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui` (renders this 3-state `Icon` row inside the rounded Property Inspector).
