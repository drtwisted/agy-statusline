# Spec Delta

## MODIFIED Requirements

### Requirement: Schema-driven Property Inspector with color picker and E7 hide rules
The Property Inspector SHALL dynamically generate interactive controls from each widget's `OptionDescriptor` metadata (`Bool`, `Enum`, `MultiSelect`, `Int`, `Text`, `Glyph`, `Color` with 16/256/truecolor picker and hex input), common widget styling, explicit Draft vs. Placed preview headers, `+ Add` actions on Gallery drafts, and `[+ Duplicate]` plus `[Remove]` actions on placed bar and title widgets.

#### Scenario: Editing widget options, colors, and E7 hide rules updates live previews with undo
- **WHEN** the user selects a widget and toggles bold, picks a Basic 16 / ANSI 256 / `#RRGGBB` color, edits a schema option, or toggles a `hide_when` rule in the Property Inspector
- **THEN** the Inspector preview and Bottom Status Line (or Window Title) preview update immediately and push a reversible snapshot onto the undo stack

#### Scenario: Duplicating a placed status bar or title widget in the Inspector
- **WHEN** the user inspects a placed widget (such as a `quota` widget on Line 1 Slot #2 or a title widget at Slot #1) and activates `[+ Duplicate]`
- **THEN** the Inspector header displays `Placed: <Name> (Line 1 #2)` (versus `Draft: <Name> (Gallery)` for gallery drafts), activating `[+ Duplicate]` inserts an identical clone at `widget_index + 1` via an undoable mutation, and selection/Inspector focus advance directly to the new copy

#### Scenario: Narrow viewports display Inspector as a dismissible overlay
- **WHEN** the viewport is `80x24` (`70..=99` cols) and the user selects a widget from the Gallery or Bottom Preview Bar
- **THEN** the Property Inspector opens as an overlay drawer without hiding the Top Window Title or Bottom Status Line previews, and pressing `Esc` or `Tab` dismisses it
