# Spec Delta

## ADDED Requirements

### Requirement: Three-state widget Icon selector in Property Inspector (`Default`, `None`, `Custom`)
The Property Inspector SHALL expose widget `Icon` (`OptionGlyph` for key `"icon"`) with three distinct states: `Default` (omitting `options["icon"]`, displaying `Default (<glyph>)` when the inspected widget defines a default Nerd Font icon and Nerd Font mode is active, or `Default` otherwise), `None` (storing `options["icon"] = ""` explicitly so `push_icon_prefix` suppresses any default Nerd Font icon and renders nothing), and `Custom` (storing a non-empty preset or user-entered glyph string).

#### Scenario: Cycling Icon from Default to None suppresses the default Nerd Font symbol
- **WHEN** a user inspects a widget with a default Nerd Font icon (such as `agent_state` or `model`) while Nerd Font mode is enabled, and steps the `Icon` row from `Default` to `None`
- **THEN** the widget stores `options["icon"] = ""` via an undoable mutation, the Inspector row displays `None`, and both the Inspector preview and Live Preview render the widget without any Nerd Font icon prefix

#### Scenario: Stepping Icon back to Default restores automatic Nerd Font fallback
- **WHEN** a user steps a widget's `Icon` row from `None` (or a custom preset) back to `Default`
- **THEN** `options["icon"]` is removed from `instance.options` via an undoable mutation, the Inspector row displays `Default (<glyph>)` when Nerd Font mode is enabled, and the default Nerd Font icon renders again

#### Scenario: Persisting and reloading None versus Default across config save
- **WHEN** a config containing one widget with `Icon = None` (`options["icon"] = ""`) and another with `Icon = Default` (omitted `options["icon"]`) is saved to disk and reloaded
- **THEN** the first widget retains `options["icon"] = ""` (rendering nothing even with Nerd Font enabled) while the second continues to inherit its default Nerd Font icon
