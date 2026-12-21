# Spec Delta

## ADDED Requirements

### Requirement: Kind-filtered Themes browser with 5-dot swatches, live Theme BG toggle, and Welcome starter color picker
The `[Themes]` tab SHALL provide clickable `[All]`, `[Layout]`, `[Color]`, and `[Compound]` filter tabs cycled via `f`/`F` (keeping `h`/`l`/`Left`/`Right`/`s` for apply scope), inline 5-dot palette swatches beside `Color` and `Compound` rows plus expanded palette swatches in `[3] Theme Details`, a live `[BG: Transparent | Solid]` toggle (`b` or click) mutating `use_theme_bg` with undo, and an independent `Starter Color` selector alongside `Starter Preset` in `[Welcome]`.

#### Scenario: Filtering by kind, inspecting 5-dot swatches, toggling Theme BG, and composing Welcome starters
- **WHEN** the user cycles `[Themes]` kind filters via `f`/`F` or clicks filter pills, toggles `Theme BG` via `b` or click, highlights a `Color` or `Compound` preset, and chooses both a starter Layout and a starter Color in `[Welcome]`
- **THEN** the `[Themes]` list filters cleanly to matching `ThemeKind` entries with live counts, inline 5-dot swatches render palette colors using `TuiIcons::swatch_dot`, `b` toggles `config.globals.use_theme_bg` live with undo support, `[3] Theme Details` shows theme kind and palette tokens, and `[Welcome]` composes the chosen starter Layout and Color live behind the modal
