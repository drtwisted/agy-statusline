# Proposal

## Why

The workbench TUI currently pads extra spaces inside Nerd Font rounded pill caps (`<U+E0B6> <label> <U+E0B4>`), leaves most active selectors and preview toolbar controls uncapped (Gallery widget type tabs, Color Picker tabs and swatches, Mock scenario badge, Title/Bar Ref switch, `+Line`/`-Line`/`Clone`/`Clear` buttons, Themes kind tabs and apply scope, Import/Export and Welcome selectors), renders selected action buttons in dialogs and list views as plain background-filled `( Label )` strings, renders selected list rows as hard rectangular `Color::DarkGray` blocks instead of right-capped highlight bars, and places form controls inline immediately after `Label: ` instead of the Option A mockup split-edge layout (flush-left labels and flush-right controls). Unifying every solid-fill pill and selected button on tight `label + 2` caps, every selected row on a full-width right-capped bar, and every form row on flush-left/flush-right alignment delivers a cohesive rounded visual language with zero layout jitter between Nerd Font On and Off.

## What Changes

- Investigate and design the tight rounded-cap pill primitives (`soft_pill_spans` / `soft_pill_width` with `display_width(label) + 2` width parity and nested `cap_bg` support), a shared selected-button pill helper (converting focused `( Label )` buttons into tight rounded-capped pills), a shared full-width right-capped selected-row highlight helper (`U+E0B4` at `width - 1` + `lift_selected_row_contrast`), and a shared split-edge form-row alignment helper (flush-left labels, flush-right controls) in `src/tui/style.rs`.
- Audit and roll out tight `U+E0B6`/`U+E0B4` rounded caps (gated on resolved Nerd Font ON, with same-width padded UTF-8 fallback when OFF) across:
  - Top strip (`src/tui/chrome.rs`, `src/tui/layout.rs`): active navigation tabs (dropping dummy inactive-tab outer spaces), `1` focus pill, active `Settings` pill, and `ACTIVE`/`SWAP`/`PLACE`/`PREVIEW` badges.
  - Preview dock toolbar (`src/tui/chrome.rs`, `src/tui/layout.rs`): `Mock` scenario badge, `Title Ref`/`Bar Ref` switch pill, and all preview toolbar buttons (`+Line`, `-Line`, `Clone`, `Clear` and compact forms).
  - Widget Gallery (`src/tui/gallery.rs`): category filter tabs (`All`, `Agent`, ...) and `ACTIVE` tile badge.
  - Visual Color Picker (`src/tui/color_picker.rs`): modal tab strip (`Swatches`, `256 Grid`, `Truecolor`) and swatch chips.
  - Themes browser (`src/tui/themes.rs`): kind filter tabs (`All`, `Layout`, `Color`, `Compound`), apply scope selectors (`Both`, `Status Line`, `Window Title`), and preset list selection rows.
  - Remaining screens & dialogs (`src/tui/inspector.rs`, `src/tui/settings.rs`, `src/tui/host_tab.rs`, `src/tui/welcome.rs`, `src/tui/dialogs.rs`, `src/tui/chrome.rs` Window Title strip): Import/Export `Mode`/`Import Mode`, Welcome `Starter Preset`/`Starter Color` (with nested `cap_bg = Color::DarkGray` when row is selected), Window Title strip chips, selected modal & list action buttons rendered as tight rounded-capped pills (dropping `( )` when selected), full-width right-capped selected-row highlights across all list views, and split-edge form-row alignment (flush-left labels, flush-right controls) with exact mouse hit-rect alignment.
- Verify mouse hit-rect alignment, contrast lifting, Nerd Font On/Off parity, and zero overlap across `160x45`, `120x35`, `80x24`, `60x20`, and `40x12` viewports.
- **Handoff Output:** Atomic Tier 3 implementation phase handoffs named `epic-4-rounded-pills-ux-wave-1-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-rounded-design-system`: Update soft-pill specification to tight `U+E0B6`/`U+E0B4` caps (`label + 2` width parity, no inner spaces, nested `cap_bg` blending), uniform solid-fill selector/toolbar/swatch and selected-button cap coverage, full-width right-capped selected-row highlight bars with contrast lifting, and split-edge form-row alignment (flush-left labels, flush-right controls).
- `tui-decluttered-chrome-and-theme-browser`: Align top-strip active/inactive tab pitch, preview toolbar (`Mock`, `Title/Bar Ref`, `+Line`/`-Line`/`Clone`/`Clear`), and Themes kind/scope pills with tight rounded caps and exact hit-rect parity.
- `tui-visual-color-picker`: Align Color Picker tab strip and swatch chips with tight Nerd Font rounded caps and exact hit-rect parity across all viewports.

## Impact

- Parent Epic: `openspec/changes/epic-4-rounded-pills-ux/`
- Depends on: `epic-4-rounded-pills-ux` (Tier 1 decisions `D-001`..`D-008`) and existing `src/tui/style.rs` / `src/tui/icons.rs` primitives.
- Consumed by: `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines` (documents the verified helpers, contracts, and test patterns shipped by Wave 1).
- Expected code/test scope during Tier 3 phase execution: `src/tui/{style,layout,chrome,gallery,themes,color_picker,inspector,settings,host_tab,welcome,dialogs}.rs` and `tests/tui_*.rs`.
- **Open Questions to Investigate:**
  1. Should `mock_badge_rect` preserve its fixed 12-col width with inner centering between `U+E0B6`/`U+E0B4` (10-col centered text + 2 caps) or shrink-wrap dynamically to the active scenario name?
  2. At ultra-narrow viewports (`40x12`), what minimum width threshold should omit caps on compact `ref_toggle_rect` (`●R`/`○R`) and compact toolbar buttons so labels remain fully legible?
  3. In the Color Picker `Swatches` tab, should both the selected (`Cyan`) and unselected (`DarkGray`) solid-fill swatch chips use tight rounded caps, or only the active selected swatch chip?
  4. Should the shared right-capped selected-row + split-edge form-row helpers return a padded/truncated `Line<'static>` (plus control column offset for right-aligned hit rects) or render directly to `Frame`?
  5. How should `themes.rs` selected rows with solid-background 5-dot swatches (`use_theme_bg = true`) and right-aligned `inspector.rs`/`settings.rs` color rows with inline `( Pick )`/`( × )` pills reserve column `width - 1` for `U+E0B4` and keep hit rects accurate?
  6. For selected modal buttons switching from `( Label )` (`len + 4`) to `<capL>Label<capR>` (`len + 2`), should sibling buttons keep a fixed horizontal slot (`len + 4` with 1-cell padding on each side when selected) so buttons never shift horizontally on focus change?
  7. On split-edge form rows (flush-left label, flush-right control), should trailing `:` colons on labels be removed (`Show Icon        (─●) On`) or kept, and should checklist rows (`hide_when`, multi-select items) also align check-circles flush-right or stay left-prefixed?
