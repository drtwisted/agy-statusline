# Proposal

## Why

Two interconnected TUI ergonomics and visual craft upgrades require coordinated design before new modals are built:
1. `[4] Live Preview` currently mixes the Window Title and Status Line previews on every tab when terminal height is `>= 16`, cluttering the status line workspace and wasting rows when editing only one target.
2. All 10 TUI `Block` containers, gallery tiles, buttons, tabs, modals, and boolean controls use sharp `BorderType::Plain` (`┌─┐`) corners and square `[brackets]`, rather than a cohesive **Option A Full Rounded + Soft Pills** UTF-8 aesthetic with color-coded semantic split switches and check-circles.

## What Changes

- **Full Per-Screen Rounded UI Mockups (Mandatory Tier 2 Design Gate):**
  - Produce and align on detailed visual mockups for every workbench screen (`Status Line`, `Window Title`, `Themes`, `Host`, `Settings`, `Welcome`, and modal `Dialogs`) before scaffolding implementation phases.
- **Separated `[4] Live Preview` + Opt-In Read-Only Reference Toggle:**
  - Show only Status Line rows on `Status Line` (and `Themes`/`Host`) and only Window Title preview on `Window Title` by default (hiding status line action buttons `+Line`/`-Line`/`Clone`/`Clear` when viewing `Window Title`).
  - Add a clickable toggle pill (and keyboard shortcut) in `[4]`'s header that reveals the opposite component as a dimmed, non-interactive read-only reference row separated by a soft hairline divider.
- **Option A Full Rounded + Soft Pills UTF-8 Design Language:**
  - Switch all workbench panes, gallery cards, modals, dialogs, Welcome, and Settings frames to `BorderType::Rounded` (`╭─╮╰─╯`).
  - Replace square `[bracket]` tabs, buttons, chips, and badges with soft padded pills (with optional Nerd Font rounded pill caps when Nerd Font is enabled) and soft `‹ ›` / `·` separators.
  - Introduce color-coded **Semantic Split** boolean controls: switches for binary toggles (`OptionBool`, Settings, Welcome, Host), rounded check-circles for multi-select lists (`Hide When`, `Activity` parts), and `◐` for tri-state `Inherit`, with active/inactive color tinting.
  - Standardize TUI chrome on UTF-8 rounded Unicode (retiring 7-bit ASCII bracket fallbacks) while preserving strict 1-cell glyph widths and non-overlapping layout invariants across `40x12`..`160x45`.
- **Handoff Output:** Tier 2 investigation will decompose this wave into atomic Tier 3 phase handoffs named `epic-3-ux-and-agents-wave-2-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `tui-rounded-design-system`: Shared UTF-8 rounded UI primitives (rounded borders, soft pill chips/tabs/buttons, color-coded semantic split switches and check-circles, and responsive compaction rules) applied across all workbench screens and modals.

### Modified Capabilities
- `tui-decluttered-chrome-and-theme-browser`: Replace adaptive mixed `Title:` + Status Line preview with strict tab-based separation and an opt-in read-only reference toggle, and migrate top bar, `[4]` dock, and `[Themes]` chrome to the UTF-8 rounded design system.
- `tui-shell-state-and-layout`: Update layout geometry and hit-rect computation for separated preview modes, read-only reference rows, and rounded pill chrome across all viewport breakpoints.
- `tui-gallery-inspector-and-interaction`: Migrate gallery cards, category chips, search bar, and Inspector rows/toggles/checklists to Option A rounded cards and color-coded semantic split controls.
- `tui-settings-window`: Migrate Settings overlay borders, switches, and controls to the rounded design system.
- `tui-welcome-themes-host-and-dialogs`: Migrate Welcome, Host tab, and modal dialogs to rounded borders, soft pills, and color-coded semantic switches.

## Impact

- **Parent Epic:** `openspec/changes/epic-3-ux-and-agents/`
- **Depends on:** `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes` (3-state `Icon` row and updated `subagents` mock preview render inside the redesigned Inspector and Live Preview).
- **Consumed by:** `epic-3-ux-and-agents-wave-3-visual-color-picker` (reuses Wave 2's shared rounded modal frame, pill buttons, tab strip, and UTF-8 icon primitives).
- **Expected implementation areas (Tier 3):** `src/tui/` (`app.rs`, `chrome.rs`, `dialogs.rs`, `gallery.rs`, `host_tab.rs`, `icons.rs`, `input.rs`, `inspector.rs`, `interaction.rs`, `layout.rs`, `mod.rs`, `settings.rs`, `themes.rs`, `welcome.rs`) and `tests/tui_*.rs`.
- **Open Questions to Investigate:**
  1. Final visual approval of full per-screen mockups for `Window Title`, `Themes`, `Host`, `Settings`, `Welcome`, and `Dialogs` (matching the approved `Status Line` Option A aesthetic).
  2. Exact UTF-8 switch glyph pair when Nerd Font is off (`(─●)`/`(○─)` vs `──●`/`○──`) alongside Nerd Font `fa-toggle-on/off` (`\u{f205}`/`\u{f204}`), and exact Nerd Font rounded pill cap treatment (`\u{e0b6}`/`\u{e0b4}` vs padded background pills).
  3. Should the read-only reference toggle state persist in `_local.workbench` preferences or stay session-only, and what hotkey should toggle it (e.g., `r`)?
  4. On `[Themes]` when `apply_mode` is `Lines + Title` or `Full`, should `[4] Live Preview` still obey the reference toggle or auto-show the read-only Title reference while staging a title-affecting preset?
  5. How should `[4]` header controls (`Mock ‹ Working ›`, `Title Ref` toggle, and `+Line`/`-Line`/`Cl`/`Clr`) compact cleanly on narrow `40..75`-column viewports without overlapping?
