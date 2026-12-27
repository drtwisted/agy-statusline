## ADDED Requirements

### Requirement: Surface and Surface Alt swatches in Themes detail pane
The `Themes` tab SHALL preserve compact 5-dot semantic accent swatches on preset list rows and SHALL display `Surface` and `Surface Alt` swatch indicators in the `Themes` detail pane whenever the highlighted preset carries `palette.surface` or `palette.surface_alt`, maintaining zero BMP PUA leakage under `NerdFontMode::Off` across `160x45`..`40x12`.

#### Scenario: Inspecting a Color or Compound preset with surface tokens in Themes
- **WHEN** the user highlights a built-in `Color` or `Compound` preset (such as `kanagawa-wave`, `catppuccin-pilled`, or `kanagawa-powerline`) in the `Themes` tab under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** list rows retain compact 5-dot semantic swatches without overflow, the detail pane renders labeled `Surface` and `Surface Alt` color swatches alongside `[4] Live Preview`, and `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints
