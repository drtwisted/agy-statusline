# tui-rounded-pills-roadmap Specification

## Purpose

Defines the cross-cutting roadmap contracts for `epic-4-rounded-pills-ux`: tight Nerd Font rounded pill caps (`U+E0B6`/`U+E0B4` without extra inner spaces), uniform cap coverage across all solid-fill active selectors, preview toolbar buttons, swatch chips, badges, and selected action buttons, full-width right-capped selected item highlights with contrast lifting and nested cap background blending, split-edge form row alignment (flush-left labels, flush-right controls), Nerd Font Off UTF-8 fallback parity, three-layer UI/UX guideline codification (`openspec/specs/`, repo-root `AGENTS.md`, and `openspec/config.yaml`), and the `epic-4-rounded-pills-ux` Wave-to-Phase cascade convention.

## Requirements

### Requirement: Tight rounded pill caps with zero inner-space inflation
When Nerd Font mode is resolved ON, capped soft pills SHALL render `<U+E0B6><label><U+E0B4>` directly adjacent to the label text with zero extra padding spaces inside the caps, producing an exact total cell width of `display_width(label) + 2` that matches the UTF-8 padded fallback `" <label> "` when Nerd Font mode is OFF.

#### Scenario: Comparing pill cell widths and rendered glyphs under Nerd Font On versus Off
- **WHEN** the shared soft-pill helper renders a pill with label `L` under `NerdFontMode::On` versus `NerdFontMode::Off`
- **THEN** `NerdFontMode::On` renders `U+E0B6` (`fg = pill_bg`), `L` (`fg = pill_fg, bg = pill_bg`), and `U+E0B4` (`fg = pill_bg`) with no spaces between the caps and `L`, `NerdFontMode::Off` renders `" L "` with zero BMP PUA glyphs, and both modes measure identically to `display_width(L) + 2`

### Requirement: Uniform rounded caps across all solid-fill active selectors, toolbar buttons, swatch chips, and badges
The workbench TUI SHALL apply tight rounded caps (when Nerd Font is enabled) to every solid-fill active selector, preview toolbar button, mock/reference control, swatch chip, and mode/status badge across all workbench tabs and modals, while keeping unboxed parenthesized `( action )` text pills unboxed, blending nested pill caps against selected-row backgrounds, and preserving exact mouse hit-rect alignment.

#### Scenario: Rendering active selectors and preview toolbar controls with Nerd Font On
- **WHEN** the workbench renders top navigation tabs, `1` focus pill, active `Settings`, header/tile badges, preview toolbar controls (`Mock`, `Title Ref`/`Bar Ref`, `+Line`/`-Line`/`Clone`/`Clear`), Gallery category tabs, Color Picker tabs and swatches, Themes kind tabs and apply scope, Import/Export mode selectors, Welcome starter selectors, and Window Title strip chips under `NerdFontMode::On`
- **THEN** every solid-fill active selector, swatch chip, ref switch, mock badge, and preview toolbar button renders tight `U+E0B6`/`U+E0B4` caps without inner padding spaces, unboxed `( action )` buttons remain `( label )`, and every mouse hit rectangle aligns with its rendered cells across `160x45` down to `40x12`

#### Scenario: Blending nested rounded pill caps inside a selected list row
- **WHEN** a capped solid-fill pill renders inside a highlighted list row whose row background is `Color::DarkGray` (such as Welcome starter selectors or Import/Export mode selectors)
- **THEN** the pill's left and right cap spans set their background to `Color::DarkGray` so no dark terminal-default notches break the row highlight bar

### Requirement: Full-width right-capped selected item highlights with contrast lifting
Selected list rows across workbench panes and modals SHALL render through a shared selected-row primitive that fills `0..(width - 1)` with `Color::DarkGray`, lifts low-contrast muted foreground spans, and places `U+E0B4` (`fg = Color::DarkGray, bg = Reset`) in column `width - 1` when Nerd Font is enabled, falling back to a full-width rectangular highlight when Nerd Font is OFF.

#### Scenario: Rendering selected rows across list views under Nerd Font On versus Off
- **WHEN** a list row is selected in Property Inspector, Settings, Themes, Host, Welcome, or Import/Export under `NerdFontMode::On` versus `NerdFontMode::Off`
- **THEN** under `NerdFontMode::On` the highlight bar spans the inner row width with `Color::DarkGray` background and terminates with `U+E0B4` (`fg = Color::DarkGray`) in the final cell without clipping or leaking dimmed dark-gray text, and under `NerdFontMode::Off` it renders a full-width `Color::DarkGray` highlight with zero BMP PUA glyphs

### Requirement: Selected action buttons render as tight rounded-capped pills
When an action button is selected or focused in either a modal dialog action row or a list-view action row, it SHALL render as a tight rounded-capped pill (`<U+E0B6>Label<U+E0B4>` under Nerd Font ON, `" Label "` solid accent pill under Nerd Font OFF, dropping parentheses when selected) with `cap_bg` blended when nested inside a selected list row, while unselected action buttons remain unboxed `( Label )` text pills.

#### Scenario: Focusing action buttons in modal dialogs and list views
- **WHEN** an action button is selected in Quit Guard, Import/Export, Corrupt Overwrite, Host Conflict, Help, Property Inspector, Settings, Host, or Welcome under `NerdFontMode::On` versus `NerdFontMode::Off`
- **THEN** the selected button drops `( )` and renders as a solid accent rounded-capped pill (`U+E0B6`/`U+E0B4` when Nerd Font is ON, padded solid pill when OFF) instead of a rectangular background over `( Label )`, unselected buttons stay `( Label )`, and mouse click hit rects match rendered bounds

### Requirement: Split-edge form row alignment (flush-left labels, flush-right controls)
Form rows across Property Inspector, Settings, Welcome, Host, and Dialogs SHALL render labels flush-left and interactive controls or values flush-right using a shared layout helper, preserving a clean right margin for the selected-row rounded cap, degrading gracefully on narrow widths (`40x12`) without overlap, and keeping mouse hit targets (such as color clear pills and numeric steppers) aligned to the right-aligned control coordinates.

#### Scenario: Rendering flush-left labels and flush-right controls across viewports
- **WHEN** Property Inspector, Settings, Welcome, Host, or Import/Export renders switches, steppers, tri-state indicators, text values, and compact color rows across `160x45` down to `40x12`
- **THEN** each row places its label on the left edge and its control/value flush-right (reserving column `width - 1` for `U+E0B4` on selected rows when Nerd Font is ON), narrow widths truncate the label cleanly before colliding with the control, and color-clear or stepper clicks hit their exact rendered positions

### Requirement: Three-layer UI/UX guideline codification for future implementers
All new rounded-cap and row-highlight rules alongside existing Option A TUI design-system conventions SHALL be codified coherently across three durable layers: (1) normative requirements in `openspec/specs/tui-rounded-design-system/spec.md`, (2) repo-root `AGENTS.md` (and any linked reference guide) for automatic coding-agent discovery, and (3) `openspec/config.yaml` (`context` and artifact `rules`) for automatic OpenSpec planning and verification alignment.

#### Scenario: Verifying future implementer and OpenSpec discovery of TUI UX guidelines
- **WHEN** a future agent opens the repository or runs `openspec instructions` for a new TUI change
- **THEN** repo-root `AGENTS.md`, `openspec/config.yaml`, and `openspec/specs/tui-rounded-design-system/spec.md` consistently state the tight rounded-cap rules, right-capped selected-row rules, contrast-lifting rules, semantic control glyphs, zero-bracket chrome, Nerd Font Off fallback contract, and responsive/hit-test verification requirements without contradictions

### Requirement: Three-tier `epic-4-rounded-pills-ux` Wave-to-Phase planning cascade
This epic SHALL decompose into two dependency-ordered Tier 2 Wave handoffs (`epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights` and `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines`), each generating just-in-time Tier 3 Phase handoffs named `epic-4-rounded-pills-ux-wave-<W>-phase-<P>-<phase-slug>`.

#### Scenario: Verifying epic wave handoff scaffolding and naming continuity
- **WHEN** Tier 1 planning completes for `epic-4-rounded-pills-ux`
- **THEN** both proposal-only Wave handoffs exist under `openspec/changes/` carrying the `epic-4-rounded-pills-ux-wave-<W>-<wave-slug>` prefix and documenting upstream dependencies, downstream consumers, and open questions for Tier 2 investigation
