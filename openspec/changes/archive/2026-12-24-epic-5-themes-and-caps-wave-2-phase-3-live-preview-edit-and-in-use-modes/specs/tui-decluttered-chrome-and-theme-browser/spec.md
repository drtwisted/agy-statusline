# Spec Delta

## ADDED Requirements

### Requirement: Tight-capped Edit and In-Use toggle pill in 4 Live Preview header
The `4 Live Preview` dock `bottom_header` SHALL render a clickable Option A tight-capped `Edit` / `In Use` toggle pill (using `soft_pill_spans`, zero square-bracket chrome, zero BMP PUA when Nerd Font is Off) when in `StatusLine` preview mode, toggled by click or the collision-free `e` hotkey (suppressed during text capture or modals), and compacted cleanly with zero overlap against title, mock selector, reference toggle, and line action buttons across `160x45`..`40x12`.

#### Scenario: Toggling Edit and In-Use mode via hotkey and header pill across responsive sizes
- **WHEN** the workbench renders `4 Live Preview` at `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** all `bottom_header` hit rects stay inside `bottom_header` with zero pairwise overlap, clicking the toggle pill or pressing `e` flips `preview_edit_mode` and re-renders `[4]` immediately, and `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints
