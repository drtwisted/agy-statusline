# Spec Delta

## ADDED Requirements

### Requirement: Common Styling label editing, reset, and empty-string text persistence
The Property Inspector SHALL provide Common Styling `label` editing and `[Reset label]` controls for label-capable widgets, and SHALL persist explicit empty strings (`""`) on text and label commits whenever the field's default value is non-empty, removing the override only when the committed text equals the default or when reset.

#### Scenario: Clearing and resetting widget labels and non-empty text options in the Inspector
- **WHEN** a user clears a widget's Common Styling `label` or a non-empty-default `OptionText` field to empty and commits, then resets the label via `[Reset label]`
- **THEN** clearing stores `""` explicitly so the default does not reappear on re-render, and activating `[Reset label]` clears both `instance.label` and any legacy `options["label"]` via an undoable mutation
