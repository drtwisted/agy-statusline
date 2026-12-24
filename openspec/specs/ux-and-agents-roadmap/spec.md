# ux-and-agents-roadmap Specification

## Purpose

Defines the cross-cutting roadmap contracts for `epic-3-ux-and-agents`: per-session `DiskCache` rolling `active/total/stale` subagent tracking, 3-state widget icon editing (`Default` / `None` / `Custom`), separated Status Line and Window Title live previews with an opt-in read-only reference toggle, the UTF-8 Option A Full Rounded + Soft Pills TUI design language (including color-coded semantic split switches and check-circles), the 3-tab Rounded Visual Color Picker modal, and the `epic-3-ux-and-agents` Wave-to-Phase cascade convention.

## Requirements

### Requirement: Per-session rolling subagents tracking (`active`, `total`, `stale`)
The ingestion and widget layers SHALL track rolling subagent batch totals and cumulative stale counts per session or conversation via the atomic disk cache, preserving the active batch total until active subagents reach zero and then adding that total into cumulative stale, while degrading deterministically to stateless payload counts when no session or conversation identifier is present.

#### Scenario: Folding batch total into stale when active subagents reach zero
- **WHEN** a session reports active subagents across sequential statusline invocations, then partially completes while keeping at least one active subagent, and finally reaches zero active subagents
- **THEN** the batch total remains unchanged while active subagents are non-zero, and once active reaches zero the batch total is added to the cumulative stale counter and the current batch total resets cleanly for the next wave

#### Scenario: Degrading cleanly without session identifiers
- **WHEN** a statusline payload omits both `conversation_id` and `session_id`
- **THEN** the `subagents` widget evaluates counts solely from the current payload without writing unscoped cache entries or panicking

### Requirement: Three-state widget icon contract (`Default`, `None`, `Custom`)
The widget icon pipeline and TUI Property Inspector SHALL distinguish three explicit icon states: `Default` (omitted `options["icon"]`, emitting the widget's default Nerd Font glyph when Nerd Font mode is active), `None` (explicit `options["icon"] = ""`, emitting no icon glyph regardless of Nerd Font mode), and `Custom` (explicit non-empty glyph string).

#### Scenario: Selecting None suppresses the default Nerd Font symbol
- **WHEN** a user selects `None` for a widget's `Icon` option in the Property Inspector while Nerd Font mode is enabled
- **THEN** the widget configuration stores `options["icon"] = ""` and the rendered widget emits no icon prefix

#### Scenario: Selecting Default restores Nerd Font icon fallback
- **WHEN** a user selects `Default` for a widget's `Icon` option in the Property Inspector
- **THEN** `options["icon"]` is omitted from the widget configuration and the widget emits its default Nerd Font icon when Nerd Font mode is active

### Requirement: Separated Status Line and Window Title previews with read-only reference toggle
The workbench `[4] Live Preview` dock SHALL display only the Status Line preview on non-Window-Title tabs and only the Window Title preview on the `Window Title` tab by default, and SHALL provide a toggle control that displays the other component as a non-interactive read-only reference row on demand.

#### Scenario: Switching between Status Line and Window Title tabs with reference toggle off
- **WHEN** the user views the `Status Line` tab versus the `Window Title` tab with the reference toggle disabled
- **THEN** `[4] Live Preview` renders exclusively Status Line rows on `Status Line` and exclusively Window Title output on `Window Title`

#### Scenario: Enabling the read-only reference toggle
- **WHEN** the user activates the reference toggle in `[4] Live Preview`
- **THEN** the complementary preview renders in a dimmed, non-interactive read-only reference region alongside the active editable preview without hijacking clicks or widget selection

### Requirement: UTF-8 Option A Full Rounded and Soft Pills TUI design language
The interactive workbench TUI SHALL adopt a UTF-8 rounded visual language using rounded borders on containers, gallery tiles, and modals, soft pill controls instead of square bracket chrome, and color-coded semantic split boolean controls (switches for binary toggles, rounded check-circles for multi-select lists, and a distinct indicator for tri-state inherit values), with full per-screen mockups validated during Wave 2 planning prior to implementation.

#### Scenario: Rendering rounded chrome and color-coded semantic toggles across workbench screens
- **WHEN** the workbench renders its tabs, panes, gallery tiles, inspector controls, settings, welcome modal, and dialogs
- **THEN** every frame uses rounded borders and soft pill controls, binary toggles render as color-coded switches distinct from multi-select check-circle lists, and no layout regions overlap across supported viewport sizes

### Requirement: Three-tab Rounded Visual Color Picker modal for Inspector and Settings
Both the Property Inspector and Settings window SHALL replace multi-row linear color steppers with a single compact swatch row per color slot that opens a shared 3-tab rounded visual color picker modal (`Swatches` with active theme palette, Basic 16, and curated accents; `256 Grid` 2D clickable xterm-256 cube and grayscale ramp; and `Truecolor` 2D HSL spectrum with Hue slider and RGB/Hex input) featuring live preview updates on `[4] Live Preview`, WCAG contrast feedback, and `#` quick-hex entry.

#### Scenario: Previewing, applying, and cancelling colors from the modal
- **WHEN** a user opens the color picker from an Inspector or Settings color row, navigates across `Swatches`, `256 Grid`, or `Truecolor` (or presses `#` for hex entry), and either applies or cancels
- **THEN** `[4] Live Preview` updates live while navigating, confirming applies the color as a single undoable edit, and pressing `Esc` restores the prior color cleanly

### Requirement: Three-tier `epic-3-ux-and-agents` Wave-to-Phase planning cascade
This epic SHALL decompose into three dependency-ordered Tier 2 Wave handoffs (`epic-3-ux-and-agents-wave-1-agents-and-icon-fixes`, `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui`, and `epic-3-ux-and-agents-wave-3-visual-color-picker`), each generating just-in-time Tier 3 Phase handoffs named `epic-3-ux-and-agents-wave-<W>-phase-<P>-<phase-slug>`.

#### Scenario: Verifying epic wave handoff scaffolding and naming continuity
- **WHEN** Tier 1 planning completes for `epic-3-ux-and-agents`
- **THEN** all three proposal-only Wave handoffs exist under `openspec/changes/` carrying the `epic-3-ux-and-agents-wave-<W>-<wave-slug>` prefix and documenting upstream dependencies, downstream consumers, and open questions for Tier 2 investigation
