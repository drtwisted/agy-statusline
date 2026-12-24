## ADDED Requirements

### Requirement: Live Preview Edit and In-Use mode toggle pill and Edit-mode placeholder rendering
The `4 Live Preview` dock SHALL default to **Edit mode**, display a tight-capped Option A `Edit` / `In Use` toggle pill in `bottom_header` (compacting cleanly without overlap across `160x45`..`40x12` and toggled via click or `e`), render clickable expanding `flex_spacer` guides and dimmed clickable chips for `hide_when`-hidden widgets and explicit `separator` widgets in Edit mode with zero BMP PUA under Nerd Font Off, and render exact terminal output in In-Use mode.

#### Scenario: Toggling Edit versus In-Use mode across terminal sizes and Nerd Font modes
- **WHEN** the workbench renders `4 Live Preview` in default Edit mode versus after pressing `e` or clicking the mode toggle pill across `160x45`, `120x35`, `96x24`, `80x24`, `76x24`, `75x24`, `60x20`, `40x16`, and `40x12` under Nerd Font On and Off
- **THEN** Edit mode exposes clickable `flex_spacer` guides and dimmed hidden-widget/separator chips with full inspect/swap/reorder/delete parity, In-Use mode hides all edit-only guides/chips, no `bottom_header` hit rects overlap, and Nerd Font Off emits zero `U+E000..=U+F8FF` codepoints
