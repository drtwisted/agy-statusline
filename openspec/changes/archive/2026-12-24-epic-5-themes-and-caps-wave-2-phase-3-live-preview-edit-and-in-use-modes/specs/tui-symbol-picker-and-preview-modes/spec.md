# Spec Delta

## ADDED Requirements

### Requirement: Opt-in RenderOptions edit_mode placeholder rendering
`RenderOptions` SHALL expose an opt-in `edit_mode: bool` field defaulting to `false` (preserving piped CLI output untouched) with `with_edit_mode(bool)`. When enabled, layout SHALL render clickable `flex_spacer` guides, dimmed hidden-widget ghost chips, and dimmed explicit `separator` chips with genuine `WidgetHitSpan`s, zero BMP PUA codepoints, and overflow priority dropping ghosts before visible widgets.

#### Scenario: Rendering Edit mode guides and ghost chips with strict width bounds
- **WHEN** `render_status_line` runs with `edit_mode: true` on a line containing a `flex_spacer`, an explicit `separator`, and a hidden widget across wide and narrow widths (including `40` cols)
- **THEN** wide layouts show the expanding flex guide (`⇠── flex ──⇢` / `⇠─↔─⇢` / `↔`), dimmed ghost chip (`◌ <short>`), and dimmed separator chip (`◌ sep`) with genuine `WidgetHitSpan`s and zero BMP PUA codepoints, narrow layouts strictly preserve `display_width <= max_width` dropping ghost chips before real visible widgets, and `edit_mode: false` omits all edit-only guides and chips

### Requirement: Live Preview Edit mode default with full interaction parity
`WorkbenchApp` SHALL default `[4] Live Preview` to **Edit mode** (`preview_edit_mode = true`), passing `.with_edit_mode(app.preview_edit_mode)` only for StatusLine preview rendering (keeping `Title` rendering and piped CLI at `edit_mode: false`), and SHALL support click-to-inspect, click-to-swap, `[`/`]` reorder, and delete on Edit-mode `flex_spacer` guides, hidden-widget ghost chips, and explicit `separator` chips via `WidgetHitSpan`.

#### Scenario: Inspecting, swapping, reordering, and deleting Edit-mode items
- **WHEN** `[4] Live Preview` renders a line containing a `flex_spacer`, an explicit `separator`, and a `hide_when`-hidden widget in default Edit mode
- **THEN** clicking each item inspects it in the Property Inspector, drag/swap and `[`/`]` reorder move it cleanly on the line, delete removes it as an undoable edit, and switching to In-Use mode hides all edit-only guides and chips immediately
