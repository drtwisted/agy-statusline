# Proposal

## Why

Unlike `ccstatusline`'s old-school nested text menus, `agy-statusline` aims for a modern, mouse-and-keyboard **live visual workbench** where users browse a multi-column gallery of live-rendered widgets, tune properties while watching the preview update in real time, and place/arrange them directly onto a live bottom status bar (and top window title preview).

## What Changes

- **Round 8 Investigation Scope (Element 8 — Interactive Configuration Workbench TUI):**
  - Design the **Split-Pane Live Workbench Layout (`F1`–`F5`, `F10`)**:
    - **Top Window Title Preview (`F10`):** live plain-text tab/window title bar rendered by Round 6's `--title` engine.
    - **Top Mode & State Strip:** tabs for `[Status Line]`, `[Window Title]`, `[Themes]`, `[Host: agy]`, plus a live **Mock State Switcher (`F1`)** (`IDLE`, `WORKING`, `TOOL CONFIRM`, `HIGH CONTEXT`, `ERROR`) that updates every gallery tile and preview bar simultaneously.
    - **Left/Main Multi-Column Widget Gallery (`F3`):** numbered multi-column grid where each tile displays the widget label **and** its live rendered preview underneath (e.g., `1. Status` / `* READY`, `10. Context Window` / `[====      ] 30%`), with instant fuzzy/substring search and category filter.
    - **Right Live Property Inspector (`F2`, `F5`):** opens for whichever widget is selected (from the gallery or from the bottom bar), showing a dedicated live preview plus interactive controls for widget options, colors (16/256/truecolor), bold/dim, raw mode, merge mode, number format, conditional hide checklist (`E7`), and `+ Add to Line N` / `Apply` / `Remove` actions.
    - **Bottom Status Line Preview Bar (`F1`, `F2`):** full-width live render of all configured status lines using Round 6's span metadata, supporting direct click-to-select, add/remove lines, clone, clear, and reorder (drag or keyboard arrows).
  - Design **First-Class Mouse + Keyboard Interaction**:
    - Mouse click, scroll wheel, hover feedback, and drag/click reordering alongside complete keyboard parity (arrow/vim navigation, number jump, `/` filter, hotkeys, `Ctrl+S` save).
  - Design **Themes/Presets (`F4`), Import/Export (`F6`), Host Integration (`F7`), and Safe Config Recovery (`F8`)** screens/dialogs inside the workbench.
  - Keep clean UI extension slots for v2 Gradient (`E4`), Powerline (`E8`), and Custom Command (`D4`) editors (including v2 Custom Command import safety warnings).
- **Handoff Output:** This investigation change will decompose its work into atomic implementation OpenSpec changes named `round-8-phase-<number>-<phase-title>`.

## Capabilities

### New Capabilities
- `interactive-workbench-tui`: Mouse-and-keyboard live visual configuration workbench featuring a multi-column live-preview widget gallery, live property inspector, direct-manipulation bottom status bar and top title preview, mock state switching, presets, import/export, and `agy` host management.

### Modified Capabilities

## Impact

- Parent architecture reference: `openspec/changes/agy-statusline-architecture/`.
- Depends on: Rounds 1–7 (TUI framework from Round 1, config/recovery from Round 2, host bridge from Round 4, widget catalog/option schemas/mocks from Round 5, span-aware renderer from Round 6, CLI entry from Round 7).
- **Open Questions to Investigate:**
  1. Responsive TUI breakpoints: how many gallery columns render at 80, 120, and 160+ terminal columns, and how does the Inspector collapse gracefully on narrow terminals?
  2. Exact mouse interaction model (SGR mouse tracking, click-to-select on bottom preview spans, drag-to-reorder vs. click-plus-arrow buttons, scroll wheel focus routing).
  3. How should the **Themes** tab preview built-in starter layouts against the live bottom bar before applying (and support undo/revert)?
  4. Unsaved-changes guard, undo/redo history stack, and malformed-config overwrite warning banner (`F8`) UX.
