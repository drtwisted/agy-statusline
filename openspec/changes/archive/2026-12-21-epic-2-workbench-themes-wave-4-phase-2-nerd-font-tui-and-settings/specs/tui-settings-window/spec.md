# Spec Delta

## MODIFIED Requirements

### Requirement: Interactive E9 global status line styling with live preview and undo/redo
The Settings window SHALL present a Global Status Line Styling (`E9`) section editing `config.globals` fields: `nerd_font` (`Auto | On | Off`), `use_theme_bg` (`Transparent | Solid`), `default_padding` (left and right), `default_separator`, `color_level`, `number_format` (mode and decimals), `global_bold`, `minimalist`, `inherit_colors`, and global `fg`/`bg` colors with 16/256/truecolor picker and clear support. Every change SHALL update live preview immediately with undo/redo.

#### Scenario: Editing E9 global styling updates live preview and supports undo/redo
- **WHEN** the user modifies `nerd_font`, `use_theme_bg`, `default_separator`, `minimalist`, `global_bold`, `default_padding`, `color_level`, `number_format`, or global `fg`/`bg` inside Settings
- **THEN** the `[4] Live Preview` dock (and Nerd Font TUI chrome when `nerd_font` changes) updates immediately on the next frame, the dirty indicator appears, and `Ctrl+Z` / `Ctrl+Y` undo and redo the edits accurately

#### Scenario: Global fg and bg colors support 16-color, 256-color, truecolor hex, and clear
- **WHEN** the user switches color picker modes inside Settings to pick a Basic 16 color, an ANSI 256 index, a `#RRGGBB` truecolor hex value, or clears the color
- **THEN** `config.globals.fg` or `config.globals.bg` updates accordingly, invalid hex input displays an error without mutating config, and clearing resets the color to `None`
