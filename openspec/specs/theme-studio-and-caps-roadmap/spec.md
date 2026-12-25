# theme-studio-and-caps-roadmap Specification

## Purpose

Defines the cross-cutting roadmap contract for `epic-5-themes-and-caps`, governing theme-wide and per-widget start/end caps and separators with auto pill-blend coloring, viewport-midpoint `center_mode` mirroring, the reusable Option A rounded Symbol Picker modal, padded Property Inspector widget preview, Live Preview Edit vs In-Use modes, portable `.json` and compressed `agyt1z:` theme sharing (CLI and TUI), curated built-in pilled themes, and the three-wave Tier 2/Tier 3 OpenSpec cascade.

## Requirements

### Requirement: Theme-Wide and Per-Widget Element Caps and Separators
The configuration schema and rendering engine SHALL support any arbitrary UTF-8 symbol for element `start_cap`, `end_cap`, and `separator` both as theme-wide global defaults (propagated through `VisualGlobals` and `Preset`) and as per-widget overrides on individual widget instances, while preserving backward compatibility with existing `schemaVersion: 1` configurations.

#### Scenario: Global caps wrap each non-merged widget element
- **WHEN** a configuration defines global `start_cap` and `end_cap` symbols and renders a status line
- **THEN** each surviving non-merged widget element is wrapped with the global `start_cap` and `end_cap` symbols and its bounding hit span includes its rendered caps

#### Scenario: Per-widget override supersedes global cap or separator
- **WHEN** a widget instance specifies an explicit `start_cap`, `end_cap`, or `separator` override (including empty-string suppression)
- **THEN** the rendering engine applies the widget's override in place of the global default for that element without altering sibling widgets

### Requirement: Cap Color Inheritance and Auto Pill-Blending
Rendered `start_cap` and `end_cap` symbols SHALL automatically pill-blend when their owning widget has a resolved background color (`cap.fg = widget.bg` and `cap.bg = outer bar background`), fall back to the widget's foreground color when the widget has no background color, and allow optional explicit cap foreground color overrides at global and per-widget scope.

#### Scenario: Solid pill widget auto-blends caps into outer background
- **WHEN** a widget renders with a resolved background color and no explicit cap color override
- **THEN** its start and end caps render with foreground set to the widget's background color and background set to the outer bar background (or terminal reset when transparent)

#### Scenario: Transparent widget or explicit override styles caps legibly
- **WHEN** a widget renders without a background color or specifies an explicit cap color override
- **THEN** the cap renders using the explicit override when present, or the widget's resolved foreground color when transparent

### Requirement: Viewport-Midpoint Center-Mode Cap Mirroring
The configuration schema and rendering engine SHALL support a theme-wide `center_mode` option that keeps `start_cap..end_cap` ordering for elements positioned left of the rendered viewport midpoint (`col < width / 2`) and mirrors cap placement to `end_cap..start_cap` for elements positioned at or right of the viewport midpoint.

#### Scenario: Right-side elements mirror caps around viewport center
- **WHEN** `center_mode` is enabled on a bounded terminal width with widgets on both sides of a `flex_spacer`
- **THEN** elements left of `width / 2` render `<start_cap><widget><end_cap>` and elements at or right of `width / 2` render `<end_cap><widget><start_cap>`

#### Scenario: Unbounded or single-side layouts stay deterministic
- **WHEN** `center_mode` is enabled with unbounded terminal width or all elements on one side of the midpoint
- **THEN** cap orientation resolves deterministically without panics, column drift, or invalid hit-span bounds

### Requirement: Reusable Option A Rounded Symbol Picker Modal
The workbench TUI SHALL provide a reusable Option A rounded (`BorderType::Rounded`, zero square-bracket chrome) Symbol Picker modal with categorized browsing (`Caps / Powerline`, availability-aware `Nerd Font`, `Emoji`, and `Symbols / ASCII`), live filtering, custom input, and `Default` / `None` quick actions, reused across every icon, cap, and separator control.

#### Scenario: Symbol Picker opens from widget icon and cap controls with Nerd Font parity
- **WHEN** a user activates any icon, cap, or separator picker row in Property Inspector or Settings
- **THEN** the Option A rounded Symbol Picker modal opens with `cap_bg`-blended pills, right-capped selected rows with `lift_selected_row_contrast`, keyboard and mouse hit-rect alignment across `160x45`..`40x12`, and zero BMP PUA (`U+E000..=U+F8FF`) chrome codepoints when Nerd Font is Off

#### Scenario: Applying or canceling a symbol updates history cleanly
- **WHEN** a user previews symbols in the Symbol Picker and confirms or cancels
- **THEN** previewing stages changes via `effective_preview_config` without mutating `config`, confirming commits one undoable mutation on `HistoryStack`, and canceling restores the prior state

### Requirement: Property Inspector Widget Live Preview Breathing Room
The Property Inspector SHALL display clean vertical and horizontal breathing room around the inspected widget's live preview header so the rendered widget preview never collides with container borders or the action list below it, while gracefully collapsing spacing on tight terminal heights down to `40x12`.

#### Scenario: Standard and narrow viewports preserve legible padded preview
- **WHEN** the Property Inspector renders at standard (`160x45`, `120x35`) and narrow (`80x24`, `40x12`) terminal sizes
- **THEN** standard viewports present clean padding around the widget live preview separated from split-edge form rows with dimmed `·` leaders, and narrow viewports compact gracefully without clipping or overlapping hit rects

### Requirement: Live Preview Edit Mode and In-Use Mode
The `[4] Live Preview` dock SHALL default to **Edit mode**, cleanly revealing `flex_spacer` elements as clickable expanding guides and `hide_when`-suppressed widgets and explicit `separator` widgets as dimmed clickable chips, and SHALL provide a rounded toggle pill in the preview header (plus keyboard shortcut) to switch to **In-Use mode** rendering exact live terminal output.

#### Scenario: Edit mode exposes hidden widgets and flex spacers for selection
- **WHEN** `[4] Live Preview` is in its default Edit mode on a line containing a `flex_spacer`, an explicit `separator`, or a widget hidden by `hide_when`
- **THEN** each such element renders cleanly with PUA-free Nerd Font Off parity and accurate mouse hit-test rects so clicking or focusing it selects it in the Property Inspector

#### Scenario: In-Use mode matches true terminal rendering
- **WHEN** the user toggles `[4] Live Preview` to In-Use mode
- **THEN** edit-only guides and hidden-widget chips disappear so the dock reflects exact live `agy-statusline` terminal output while keeping all Option A header controls aligned across `160x45`..`40x12`

### Requirement: Portable Theme Export and Import Sharing
`agy-statusline` SHALL support exporting and importing standalone shareable themes as both portable `.json` files (unified with `<config-dir>/presets/*.json` `Preset` format) and compressed `agyt1z:` single-line share strings across both the CLI and the TUI `Themes` tab, validating safety warnings for `custom_command` entries and storing imported themes in `<config-dir>/presets/`.

#### Scenario: Round-trip theme sharing via JSON file and compressed share string
- **WHEN** a user exports a theme (including caps, separators, center-mode, and palette) as `.json` or an `agyt1z:` string and imports it on another machine via CLI or TUI
- **THEN** the importer auto-detects the format, enforces decompressed size and `custom_command` safety checks, saves the preset under `<config-dir>/presets/`, reloads the catalog, and reproduces the exported theme identically

### Requirement: Built-In Pilled Themes Catalog
The built-in preset catalog SHALL include curated pilled themes (a `pilled` Layout preset and Compound pilled themes including a Center-Mode showcase) built exclusively from the global/per-widget cap, separator, and center-mode primitives with deterministic Nerd Font Off fallbacks.

#### Scenario: Built-in pilled themes render cleanly with Nerd Font On and Off
- **WHEN** a built-in pilled theme is applied and rendered with Nerd Font On or Nerd Font Off
- **THEN** Nerd Font On renders rounded pill caps seamlessly blended with widget backgrounds, and Nerd Font Off renders clean PUA-free UTF-8/plain fallbacks with zero `U+E000..=U+F8FF` codepoints

### Requirement: Three-Tier Epic-to-Wave-to-Phase Cascade Convention
This epic (`epic-5-themes-and-caps`) SHALL decompose into three dependency-ordered Tier 2 Wave Investigation changes (`epic-5-themes-and-caps-wave-1-caps-and-center-mode`, `epic-5-themes-and-caps-wave-2-pickers-and-preview-ux`, and `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`), each generating atomic Tier 3 Phase handoffs strictly named `epic-5-themes-and-caps-wave-<W>-phase-<P>-<phase-slug>`.

#### Scenario: Waves execute in dependency order with proposal-only handoffs
- **WHEN** Tier 1 epic planning completes
- **THEN** all three wave handoffs exist as proposal-only changes under `openspec/changes/`, and each wave produces its own atomic phase handoffs just-in-time before implementation via `apply-wave`
