# Proposal

## Why

Editing symbols, inspecting widgets, and composing lines in the interactive workbench TUI currently suffer from three friction points: (1) widget icons and glyph fields cycle linearly through a hardcoded list instead of using a visual Symbol Picker modal with Nerd Font symbols (when available), emojis, caps, and ASCII/Unicode symbols; (2) the Property Inspector's top widget live preview has zero vertical or horizontal breathing room against the border and action list; and (3) `[4] Live Preview` always renders in live terminal output mode, hiding `flex_spacer`, explicit `separator`, and `hide_when`-suppressed widgets so users cannot see, click, inspect, or reorder them directly in the preview.

## What Changes

- Design and specify a reusable Option A rounded (`BorderType::Rounded`, zero square-bracket chrome) **Symbol Picker modal** mirroring `src/tui/color_picker.rs`, with categorized tabs (`Caps / Powerline`, availability-aware `Nerd Font`, `Emoji`, `Symbols / ASCII`), search/filter, custom input, live preview on `[4]`, and `Default`/`None` actions.
- Wire the Symbol Picker into every symbol-selection surface across Property Inspector (`icon`, `custom_symbol`, `separator`, per-widget `start_cap` / `end_cap` / `separator`) and Settings (`default_separator`, global `start_cap` / `end_cap`, plus global `center_mode` and cap color overrides from Wave 1).
- Redesign the Property Inspector's top widget live preview area to provide clean vertical and horizontal breathing room while collapsing gracefully on narrow/short terminals down to `40x12`.
- Add **Live Preview Edit mode (default) vs In-Use mode** to `[4] Live Preview`, rendering clickable expanding `flex_spacer` guides and dimmed clickable chips for `hide_when`-hidden widgets and explicit `separator` widgets in Edit mode, with a rounded header toggle pill (and hotkey) to switch to true-to-terminal In-Use mode.
- Handoff Output: Decompose into atomic Tier 3 phase handoffs strictly named `epic-5-themes-and-caps-wave-2-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `tui-symbol-picker-and-preview-modes`: Reusable Option A rounded Symbol Picker modal (Nerd Font / Emoji / Caps / Symbols), padded Property Inspector live preview header, and `[4] Live Preview` Edit mode (default) vs In-Use mode with clickable flex guides and hidden-widget/separator chips.

### Modified Capabilities
- `tui-gallery-inspector-and-interaction`: Replace linear glyph cycling with the Symbol Picker modal across glyph/cap/separator rows, add cap/separator override rows, and add padded breathing room around the Inspector's widget live preview.
- `tui-settings-window`: Wire global `start_cap`, `end_cap`, `default_separator` (via Symbol Picker), `center_mode`, and global cap color override rows into Settings.
- `tui-decluttered-chrome-and-theme-browser`: Add the Edit / In-Use mode toggle pill and Edit-mode placeholder rendering + hit-testing in `[4] Live Preview`.

## Impact

- Parent epic: `openspec/changes/epic-5-themes-and-caps/`
- Depends on: `epic-5-themes-and-caps-wave-1-caps-and-center-mode` (Decisions D-001, D-002, D-004)
- Consumed by: `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`
- **TUI Design System & Parity Impact:**
  - All new chrome follows Option A (`tui-rounded-design-system`) reusing `src/tui/style.rs` and `src/tui/icons.rs` with zero square-bracket `[Label]` chrome.
  - **Nerd Font ON/OFF parity:** Symbol Picker chrome, Edit-mode flex guides and hidden-widget chips, and Inspector preview padding MUST emit zero BMP PUA (`U+E000..=U+F8FF`) codepoints when Nerd Font is Off; the `Nerd Font` symbol tab MUST reflect detected/configured Nerd Font availability clearly.
  - **Mouse hit rects:** Adds hit-testing for Symbol Picker tabs/cells/search/buttons, `[4]` header Edit/In-Use toggle pill, and Edit-mode clickable `flex_spacer` / hidden-widget / explicit-separator spans.
  - **Narrow widths (`160x45`..`40x12`):** Modal sizing, Inspector preview spacing collapse, and `[4]` header compaction MUST stay overlap-free across all canonical `TestBackend` sizes.
- Likely target modules (during Tier 3 execution): `src/tui/symbol_picker.rs` (new), `src/tui/inspector.rs`, `src/tui/settings.rs`, `src/tui/chrome.rs`, `src/tui/layout.rs`, `src/tui/app.rs`, `src/tui/input.rs`, `src/tui/interaction.rs`, `src/render/layout.rs`, `src/render/pipeline.rs`.

### Open Questions to Investigate

1. How should the `Nerd Font` tab in the Symbol Picker behave when Nerd Font is currently `Off` (or `Auto` with no Nerd Font detected): hidden, or visible with a clear inline hint + one-click enable/preview note so users can still inspect or pick glyphs intentionally?
2. What exact visual treatment should the Property Inspector's padded live preview use (e.g., blank top/bottom margin + horizontal inset vs an inner subtle rounded frame), and at what height threshold should padding compact for `40x12`?
3. How should Edit-mode rendering in `[4] Live Preview` be produced—via a dedicated `RenderOptions` edit/reveal mode in `src/render/` (giving exact hit-tested `WidgetHitSpan`s for `flex_spacer`, `separator`, and `hide_when` widgets) or purely inside `src/tui/`?
4. What exact hotkey and header pill labels should switch between `Edit` and `In Use` modes in `[4] Live Preview` without colliding with existing global/section shortcuts or crowding `< 76`-column headers?
5. Should Edit mode's `flex_spacer` guide and dimmed hidden-widget chips support full click-to-inspect, click-to-swap, and Delete/remove parity with visible widgets?
