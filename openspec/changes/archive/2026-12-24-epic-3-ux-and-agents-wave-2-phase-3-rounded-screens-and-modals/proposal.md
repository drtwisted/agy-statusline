# Proposal

## Why

With shared UTF-8 rounded primitives (Phase 1) and separated live previews (Phase 2) in place, every remaining workbench screen, gallery card, inspector row, tab strip, modal, and dialog needs to transition from sharp `BorderType::Plain` (`┌─┐`) corners and square `[brackets]` to the approved **Option A Full Rounded + Soft Pills** design language with color-coded semantic split switches and check-circles.

## What Changes

- **`src/tui/chrome.rs` & `src/tui/layout.rs`**:
  - Migrate top navigation strip (`1`, `Status Line`, `Window Title`, `Themes`, `Host: agy`, dirty dot `•`, `Settings`) to soft pills (with Nerd Font rounded caps on active tab when enabled) and align top-strip hit rects with exact pill widths.
  - Migrate `[2]`, `[3]`, `[4]`, and `Window Title Strip` frames to `rounded_block` (`BorderType::Rounded`) with clean `2 <Tab>` / `3 Property Inspector` / `4 Live Preview` titles, soft pill Title Strip chips, and `·`-delimited footer bar.
- **`src/tui/gallery.rs`**:
  - Migrate every gallery widget card to `BorderType::Rounded` (`╭─ 1 · Agent State ─╮`), search bar to UTF-8 `⌕`, and category filter bar to soft pills (`● All`, `Agent`, ...).
- **`src/tui/inspector.rs`**:
  - Migrate action buttons (`( + Add to Line )`, `( + Duplicate )`, `( × Remove )`) to soft pills, section headers to `── Title ──`, steppers to `‹ val ›`, `OptionBool` to color-coded semantic switches, `OptionMultiSelectItem` and `HideConditionRow` to color-coded check-circles, and `CommonTriBool` to `◐ Inherit` / `● On` / `○ Off`.
- **`src/tui/themes.rs` & `src/tui/host_tab.rs`**:
  - Migrate filter tabs, scope chips, and action buttons to soft pills, `Theme BG` and `Stack Default` to color-coded switches, and Host badges to rounded `● OK` / `▲ WARN` / `× ERR` glyphs.
- **`src/tui/settings.rs`, `src/tui/welcome.rs`, `src/tui/dialogs.rs`**:
  - Migrate all modal frames (`Settings`, `Welcome`, `Import/Export`, `F8 Corrupt Recovery`, `Unsaved Changes`, `? Help`) to `BorderType::Rounded` with soft `( × Close )` and dialog action pills, and migrate all binary toggles to color-coded semantic switches.
- **Tests (`src/tui/*.rs`, `tests/tui_*.rs`)**:
  - Update and expand unit, integration, and E2E headless `TestBackend` assertions across `40x12`, `60x20`, `80x24`, `120x35`, and `160x45` verifying rounded borders, soft pill hit rects, color-coded switches/check-circles, and zero overlap.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tui-gallery-inspector-and-interaction`: Apply Option A rounded gallery cards, soft pills, and color-coded semantic Inspector controls.
- `tui-settings-window`: Apply rounded Settings modal frame, soft close pill, and color-coded semantic switches.
- `tui-welcome-themes-host-and-dialogs`: Apply rounded frames, soft pills, and color-coded semantic switches across Welcome, Themes, Host, and Dialogs.

## Impact

- **Parent Wave:** `openspec/changes/epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui/`
- **Depends on:** `epic-3-ux-and-agents-wave-2-phase-2-separated-live-preview`.
- **Downstream consumers:** `epic-3-ux-and-agents-wave-3-visual-color-picker` builds its 3-tab Rounded Visual Color Picker modal on top of this completed rounded UI system.
