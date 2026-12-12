# Proposal

## Why

The core value of the Live Workbench TUI is letting users browse live-rendered widgets in a multi-column gallery, tune options and colors in real time via a schema-driven Property Inspector, and place or reorder widgets directly on the status line and window title using both reliable click-activate/hover-place-or-swap mouse controls and fast vim-style keyboard shortcuts.

## What Changes

- **Multi-Column Live Widget Gallery (`src/tui/gallery.rs`):**
  - Render a responsive multi-column grid of widgets from `WidgetRegistry::with_builtins()`, showing each widget's display name and live Wave 6 rendered preview underneath against the active `MockScenario`.
  - Add instant `/` fuzzy/substring search over widget names/keywords, category filtering (`WidgetCategory`), and scroll-wheel navigation.
- **Schema-Driven Property Inspector & Window Title Editor (`src/tui/inspector.rs`):**
  - Dynamically render controls from `OptionDescriptor` (`Bool`, `Enum`, `MultiSelect`, `Int`, `Text`, `Glyph`, `Color` with 16/256/truecolor picker and hex entry), common styling (`fg`, `bg`, `bold`, `dim`, `raw`, `merge`, `padding`, `number_format`, `E7` `hide_when` checklist), and `+ Add` / `Apply` / `Remove` actions.
  - Support `[Window Title]` tab editing (`title.widgets`, `title.separator`, `title.max_length`) reusing Gallery + Inspector + clickable Title preview strip.
  - Include clean read-only v2 extension slots (`E4` Gradient, `E8` Powerline, `D4` Custom Command).
- **Click-Activate / Hover-Place-or-Swap, Vim `hjkl`, Number-Key Section Focus & Opt-In Drag-and-Drop (`src/tui/interaction.rs`, `src/tui/input.rs`):**
  - Implement primary mouse placement/reordering: click element to activate -> hover empty slot/line (place indicator) or another widget (swap indicator) -> click to execute -> click active element again or `Esc` to deselect (Inspector controls remain clickable without triggering swap).
  - Support opt-in experimental drag-and-drop when `_local.workbench.drag_and_drop` is enabled.
  - Implement vim-like `h`/`j`/`k`/`l` (plus `g`/`G`) navigation alongside arrow keys, `[`/`]` (and `Shift+Left`/`Shift+Right`) reordering, number keys `1`–`4` for instant section focus (`[1]` Top Strip, `[2]` Gallery/Main Pane, `[3]` Inspector, `[4]` Bottom Preview Bar), text-input hotkey suppression, and hovered-pane mouse-wheel routing.
- **Headless Interaction Tests (`tests/tui_gallery_inspector_and_interaction.rs`):**
  - Deterministic `TestBackend` + synthetic `KeyEvent`/`MouseEvent` tests covering search/category filtering, option/color editing, click-activate/hover/place/swap/deselect, opt-in drag-and-drop, vim `hjkl`, `1`–`4` quick focus, and text-input suppression.

## Capabilities

### New Capabilities
- `tui-gallery-inspector-and-interaction`: Multi-column live-preview Widget Gallery, schema-driven Property Inspector, Window Title editing, click-activate/hover-place-or-swap mouse model, vim `hjkl` and `1`–`4` section focus, and opt-in drag-and-drop.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-8-interactive-workbench-tui/`.
- Depends on: `wave-8-phase-1-tui-shell-state-and-layout`.
- Consumed by: `wave-8-phase-3-settings-window-and-workbench-prefs`, `wave-8-phase-4-welcome-themes-host-and-dialogs`, `wave-8-phase-5-e2e-verification-and-tui-polish`.
