# Spec Delta

## ADDED Requirements

### Requirement: Common Styling label and reset controls for label-capable widgets
The Property Inspector SHALL expose Common Styling `label` and `[Reset label]` controls for widgets whose capabilities declare `supports_label == true` (omitting them for non-label widgets), displaying `[<default> (default)]`, `[(none)]`, `[(hidden)]`, or `[<custom>]` from dynamic `default_label(instance)` lookups across Gallery drafts, Status Line widgets, and Window Title widgets.

#### Scenario: Gating Common Styling label controls by supports_label capability
- **WHEN** the Property Inspector builds rows for a label-capable widget (such as `context_window`, `memory`, `model`, or `tokens`) versus a non-label content/layout widget (`tool_confirmation`, `link`, `custom_text`, `custom_symbol`, `separator`, `flex_spacer`)
- **THEN** Common Styling includes `label` and `[Reset label]` rows for every label-capable widget and omits both rows for every non-label widget, while `context_window` and `session_clock` expose no duplicate `options.label` row

#### Scenario: Displaying dynamic default, none, hidden, and custom label badges
- **WHEN** a label-capable widget is rendered in the Property Inspector with `label: None` and non-empty default `"ctx"`, with `label: None` and empty default `""`, with `label: Some("")` on a non-empty default, with `label: Some("C")`, and during active text capture
- **THEN** the `label` row displays `[ctx (default)]`, `[(none)]`, `[(hidden)]`, `[C]`, and `[<buffer>_]` respectively

#### Scenario: Updating tokens default label badge dynamically when mode changes
- **WHEN** the user inspects a `tokens` widget with `label: None` and cycles its `mode` option across `split`, `total`, `input`, `output`, and `cached`
- **THEN** the Common Styling `label` row dynamically updates its displayed default badge across `[(none)]`, `[tok (default)]`, `[in (default)]`, `[out (default)]`, and `[cached (default)]` without requiring re-selection

### Requirement: Label commit normalization, legacy options.label cleanup, and reset behavior
Editing Common Styling `label` SHALL pre-fill the active effective label in text capture, persist `Some("")` when cleared on a non-empty-default widget, normalize to `None` when committed text equals the widget default, and remove any stale legacy `options["label"]` key; activating `[Reset label]` SHALL restore `instance.label = None` and remove legacy `options["label"]` via an undoable mutation.

#### Scenario: Editing, hiding, and resetting a non-empty default label with undo and redo
- **WHEN** a user inspects a bar widget whose default label is `"ctx"`, activates `label`, commits `"CTX"`, commits an empty buffer `""`, activates `[Reset label]`, and invokes undo and redo
- **THEN** committing `"CTX"` persists `label = Some("CTX")` and updates live previews, committing `""` persists `label = Some("")` (hiding the prefix label without enabling `raw`), `[Reset label]` restores `label = None` (`[ctx (default)]`), and undo/redo cleanly steps back and forward through each state

#### Scenario: Migrating and cleaning up legacy options.label on edit or reset
- **WHEN** a user inspects a `context_window` or `session_clock` widget loaded with `label: None` and legacy `options["label"] = "old"`, then either edits and commits Common Styling `label` or activates `[Reset label]`
- **THEN** opening `label` pre-fills `"old"`, committing a new value stores it in `instance.label` (or `None` if equal to default) while removing `options["label"]`, and activating `[Reset label]` removes `options["label"]` and restores `instance.label = None`

#### Scenario: Editing and clearing a widget whose default label is empty
- **WHEN** a user inspects a widget with empty default label `""` (such as `model`), commits `"AI"`, and later clears the buffer to `""` and commits
- **THEN** committing `"AI"` sets `instance.label = Some("AI")` and displays `[AI]`, and committing `""` normalizes `instance.label` back to `None` (`[(none)]`) because `""` equals the widget's default label

### Requirement: Universal empty-string persistence for OptionText fields with non-empty defaults
Committing an Inspector `OptionText` buffer SHALL remove the option key from `instance.options` only when the committed text equals the option's default value, and SHALL store `Value::String("")` explicitly whenever a non-empty default (such as `cli_version`'s `prefix = "v"`) is cleared to empty.

#### Scenario: Clearing and restoring cli_version prefix through OptionText
- **WHEN** a user inspects `cli_version`, activates its `Prefix` (`OptionText`, default `"v"`), clears the buffer to `""` and commits, and later commits `"v"` again
- **THEN** committing `""` stores `options["prefix"] = Value::String("")` (rendering `2.4.0` without `"v"`), and committing `"v"` removes `"prefix"` from `instance.options` because it matches the default

#### Scenario: Clearing an empty-default OptionText field removes the override key
- **WHEN** a user inspects an `OptionText` field whose default is `""` (such as `custom_text`'s `text` or `link`'s `label`), commits `"HELLO"`, and later commits `""`
- **THEN** committing `"HELLO"` stores `Value::String("HELLO")`, and committing `""` removes the option key from `instance.options` because `""` equals its default
