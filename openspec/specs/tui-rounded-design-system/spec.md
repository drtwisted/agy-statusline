# tui-rounded-design-system Specification

## Purpose

Defines the shared UTF-8 Option A Full Rounded and Soft Pills TUI design system primitives (`src/tui/style.rs` and `src/tui/icons.rs`) providing rounded container borders, soft pill chips/tabs/buttons with optional Nerd Font rounded caps, and color-coded semantic split switches, check-circles, and tri-state inherit indicators.

## Requirements

### Requirement: Shared UTF-8 rounded border and soft pill primitives
The TUI SHALL provide shared style primitives that construct `BorderType::Rounded` (`╭─╮╰─╯`) blocks for all panes, gallery tiles, modals, and overlays, and render tabs, action buttons, badges, and filter chips as soft padded pills (with optional Nerd Font rounded pill caps `U+E0B6`/`U+E0B4` on active tabs and badges when Nerd Font mode is enabled) using soft `‹ ›` steppers and `·` separators without square-bracket chrome.

#### Scenario: Building rounded blocks and soft pills with Nerd Font off versus on
- **WHEN** shared TUI primitives render blocks, active/inactive tabs, action pills, and badges under `NerdFontMode::Off` versus `NerdFontMode::On`
- **THEN** every container uses `BorderType::Rounded`, every pill uses padded soft styling (with 1-cell Nerd Font rounded caps on active tabs/badges when Nerd Font is active), and computed cell widths match `display_width_plain` identically

### Requirement: Color-coded semantic split boolean controls
The TUI SHALL distinguish binary toggles, multi-select checklist items, and tri-state inherit overrides visually using UTF-8 rounded glyphs with color-coded active/inactive states: `(─●) On` / `(○─) Off` switches (or Nerd Font `U+F205`/`U+F204` when enabled) colored accent/green when ON and muted when OFF; `◉` / `○` check-circles (or Nerd Font `U+F058`/`U+F10C` when enabled) for multi-select lists; and `◐` for tri-state `Inherit`.

#### Scenario: Rendering binary toggles, multi-select lists, and tri-state overrides
- **WHEN** the TUI renders a binary toggle (ON vs OFF), a multi-select checklist item (checked vs unchecked), and a tri-state boolean (`Inherit` vs `On` vs `Off`)
- **THEN** binary toggles display color-coded switch glyphs, multi-select items display color-coded check-circles, and tri-state `Inherit` displays the `◐` half-circle indicator without border or column drift

### Requirement: Wave 2 three-phase atomic decomposition
Wave 2 SHALL decompose implementation into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-3-ux-and-agents-wave-2-phase-1-rounded-chrome-primitives`, `epic-3-ux-and-agents-wave-2-phase-2-separated-live-preview`, and `epic-3-ux-and-agents-wave-2-phase-3-rounded-screens-and-modals`.

#### Scenario: Verifying Wave 2 phase handoff scaffolding
- **WHEN** Wave 2 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with concrete file and verification scopes linked back to `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui`
