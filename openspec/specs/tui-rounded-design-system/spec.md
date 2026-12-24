# tui-rounded-design-system Specification

## Purpose

Defines the shared UTF-8 Option A Full Rounded and Soft Pills TUI design system primitives (`src/tui/style.rs` and `src/tui/icons.rs`) providing rounded container borders, soft pill chips/tabs/buttons with optional Nerd Font rounded caps, and color-coded semantic split switches, check-circles, and tri-state inherit indicators.

## Requirements

### Requirement: Shared UTF-8 rounded border and soft pill primitives
The TUI SHALL provide shared style primitives in `src/tui/style.rs` that construct `BorderType::Rounded` (`╭─╮╰─╯`) blocks and render solid-fill pills as tight `<U+E0B6><label><U+E0B4>` capsules (zero inner spaces, optional `cap_bg` blending) when Nerd Font is enabled and `" <label> "` when OFF, yielding identical `display_width_plain(label) + 2` cell width across both modes.

#### Scenario: Building rounded blocks and soft pills with Nerd Font off versus on
- **WHEN** `rounded_block`, `soft_pill_spans`, `soft_pill_spans_on_bg`, and `soft_pill_width` render pills under `NerdFontMode::Off` versus `NerdFontMode::On`
- **THEN** containers use `BorderType::Rounded`, `NerdFontMode::On` renders tight `U+E0B6` + `label` + `U+E0B4` with zero inner spaces (and `cap_bg` applied to both cap spans when nested inside a highlighted row), `NerdFontMode::Off` renders `" label "` with zero BMP PUA glyphs, and both modes measure identically to `display_width_plain(label) + 2`

### Requirement: Shared selected-action pill and slot primitives
`src/tui/style.rs` SHALL provide `selected_action_pill_spans` and `action_button_slot_spans` so selected action buttons drop `( )` and render as tight rounded-capped solid accent pills with optional `cap_bg`, supporting both fixed `label + 4` modal slots and compact `label + 2` list slots while unselected buttons remain `( <label> )`.

#### Scenario: Rendering fixed-slot and compact action buttons across Nerd Font modes
- **WHEN** `selected_action_pill_spans` and `action_button_slot_spans` render selected versus unselected buttons with `fixed_slot = true` and `fixed_slot = false` under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** fixed-slot buttons always measure `display_width_plain(label) + 4` whether selected or unselected, compact selected buttons measure `display_width_plain(label) + 2` with `cap_bg` applied to caps when provided, unselected buttons render `( label )`, and Nerd Font OFF emits zero BMP PUA glyphs

### Requirement: Shared right-capped selected-row primitive
`src/tui/style.rs` SHALL provide `selected_row_line(line, width, icons)` that lifts selected-row contrast, fills `0..(width - 1)` with `Color::DarkGray` while preserving explicit non-`Reset` child backgrounds, clips overflowing spans by terminal column width, and places `U+E0B4` at `width - 1` when Nerd Font is enabled (falling back to full-width `Color::DarkGray` when OFF).

#### Scenario: Truncating, contrast-lifting, and right-capping selected rows
- **WHEN** `selected_row_line` processes short, exact-fit, and overflowing multi-span lines containing `Color::DarkGray` fg, `Modifier::DIM`, and nested explicit-background pills under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** total rendered width equals `width`, `Color::DarkGray` fg is lifted to `Color::Gray` with `DIM` stripped, nested explicit backgrounds are preserved, `NerdFontMode::On` places `U+E0B4` with `bg = Reset` at column `width - 1` when `width >= 2`, and `NerdFontMode::Off` emits zero BMP PUA glyphs

### Requirement: Shared split-edge form-row primitive
`src/tui/style.rs` SHALL provide `split_form_row_line` aligning labels flush-left without trailing `:`, aligning controls flush-right against a consistent zero-jitter right edge (`width - 1` when Nerd Font is ON, else `width`), filling unselected gaps `>= 3` with dimmed `·` leaders and selected gaps with spaces, and returning `control_start_col`.

#### Scenario: Aligning split-edge form rows across unselected, selected, and narrow widths
- **WHEN** `split_form_row_line` builds unselected and selected rows across wide and narrow widths under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** trailing `:` is stripped from labels, `control_start_col` is identical between unselected and selected rows for the same inputs (zero horizontal jitter), unselected rows draw dimmed `·` leaders whenever `gap >= 3` while selected rows use spaces, narrow rows truncate labels cleanly without overlapping controls, and rendered content width fits within the allocated right edge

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

### Requirement: Selected action buttons as tight rounded-capped pills
When an action button is selected in a modal dialog button row or a list-view action row, the TUI SHALL drop surrounding parentheses and render a tight rounded-capped solid accent pill (`<U+E0B6><label><U+E0B4>` under Nerd Font ON, `" <label> "` solid pill under OFF, with `cap_bg` blended inside selected rows), keeping a fixed `display_width(label) + 4` slot in horizontal modal button rows while unselected buttons remain `( <label> )`.

#### Scenario: Focusing modal dialog buttons and list action rows without horizontal jitter
- **WHEN** focus moves across action buttons in Quit Guard, Import/Export, Corrupt Overwrite, Host Conflict, Help, Inspector, Settings, Host, or Welcome under `NerdFontMode::On` and `NerdFontMode::Off`
- **THEN** the focused button renders as a tight rounded-capped solid accent pill without parentheses, sibling buttons in horizontal rows remain at identical x-coordinates, unselected buttons stay `( label )`, and mouse click hit rects align with rendered buttons

### Requirement: Full-width right-capped selected item highlights
Selected list rows across Inspector, Settings, Themes, Host, Welcome, and Import/Export SHALL render via `selected_row_line` filling columns `0..(width - 1)` with `Color::DarkGray`, applying `lift_selected_row_contrast`, and placing `U+E0B4` (`fg = Color::DarkGray, bg = Reset`) in column `width - 1` when Nerd Font is enabled, falling back to full-width rectangular highlight with zero BMP PUA glyphs when OFF.

#### Scenario: Rendering right-capped selected rows with contrast lifting under Nerd Font On versus Off
- **WHEN** a list row is highlighted across Inspector, Settings, Themes, Host, Welcome, or Import/Export at `160x45` down to `40x12`
- **THEN** `NerdFontMode::On` fills `0..(width - 1)` with `Color::DarkGray` and places `U+E0B4` at column `width - 1` without clipping or leaking `Color::DarkGray` fg / `Modifier::DIM` text, and `NerdFontMode::Off` fills `0..width` with `Color::DarkGray` and zero BMP PUA glyphs

### Requirement: Split-edge form rows with dimmed dot leaders and flush-right checklists
Form rows across Inspector, Settings, Welcome, Host, and Dialogs SHALL use `split_form_row_line` aligning labels flush-left (without trailing `:`) and interactive controls or checklist check-circles flush-right against a consistent right edge (`width - 1` when Nerd Font is ON, `width` when OFF), drawing dimmed `·` leaders on unselected rows and spaces on selected rows while keeping right-aligned hit rects exact.

#### Scenario: Rendering split-edge form rows and checklists across unselected, selected, and narrow widths
- **WHEN** form rows (switches, steppers, tri-state indicators, text fields, color swatch rows, and `hide_when`/multi-select checklists) render unselected versus selected at `160x45` through `40x12`
- **THEN** labels align flush-left without trailing `:`, controls and check-circles align flush-right with zero horizontal shift when selection moves, unselected rows fill gaps >= 3 cols with dimmed `·` leaders while selected rows use clean spaces inside the `DarkGray` bar, narrow rows truncate labels cleanly before colliding with controls, and right-aligned `( × )` / stepper hit rects stay exact

### Requirement: Wave 1 three-phase atomic decomposition
Wave 1 SHALL decompose implementation into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-4-rounded-pills-ux-wave-1-phase-1-pill-row-and-form-primitives`, `epic-4-rounded-pills-ux-wave-1-phase-2-bars-gallery-themes-and-picker-caps`, and `epic-4-rounded-pills-ux-wave-1-phase-3-form-alignment-buttons-and-e2e`.

#### Scenario: Verifying Wave 1 phase handoff scaffolding
- **WHEN** Wave 1 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with concrete file and verification scopes linked back to `epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights`

### Requirement: Authoritative Option A TUI UX guideline precedence
`openspec/specs/tui-rounded-design-system/spec.md` SHALL serve as the authoritative normative specification for workbench TUI visual chrome, overriding any legacy square-bracket (`[Label]`) phrasing retained as historical record in earlier wave specifications.

#### Scenario: Resolving visual chrome conflicts against historical specs
- **WHEN** a contributor or agent reads an older TUI spec (`tui-decluttered-chrome-and-theme-browser`, `interactive-workbench-tui`, `tui-welcome-themes-host-and-dialogs`, `tui-gallery-inspector-and-interaction`, `tui-settings-window`, `tui-shell-state-and-layout`, `tui-e2e-verification`, or `tui-visual-color-picker`) mentioning `[Brackets]` alongside `tui-rounded-design-system`
- **THEN** `tui-rounded-design-system` explicitly governs all visual chrome (rounded `╭─╮╰─╯` borders, tight `U+E0B6`/`U+E0B4` caps with `label + 2` width parity and `cap_bg` blending, right-capped selected rows with contrast lifting, split-edge flush-left/flush-right form rows with dimmed `·` leaders, color-coded semantic boolean/tri-state controls, Nerd Font Off PUA-free fallbacks, and zero square-bracket chrome) without requiring edits to historical wave specs

### Requirement: Conditional OpenSpec TUI workflow configuration
`openspec/config.yaml` SHALL define concise project `context` pointing to the authoritative TUI UX references (`AGENTS.md`, `docs/tui-ux-guidelines.md`, `openspec/specs/tui-rounded-design-system/spec.md`) and conditional per-artifact `rules` (`proposal`, `specs`, `design`, `tasks`) prefixed with `"When touching src/tui/..."`.

#### Scenario: Enforcing TUI design-system rules conditionally in OpenSpec
- **WHEN** OpenSpec generates artifact instructions for `proposal`, `specs`, `design`, or `tasks`
- **THEN** `openspec/config.yaml` parses cleanly as valid YAML with concise `context` (<12 lines) and `"When touching src/tui/..."` rules covering Option A rounded borders, tight `label + 2` pill caps & `cap_bg` blending, right-capped selected rows with `lift_selected_row_contrast`, split-edge form rows with dimmed `·` leaders, Nerd Font Off PUA-free parity, and headless `TestBackend` verification across `160x45`..`40x12`

### Requirement: Aligned module-level rustdoc for TUI design-system primitives
Module-level rustdoc in `src/tui/style.rs` and `src/tui/icons.rs` SHALL document the canonical Option A design-system terminology, all 16 public `style.rs` primitives, `TuiIcons` entrypoints, and Nerd Font Off PUA-free fallback invariants without altering runtime behavior.

#### Scenario: Reviewing in-code documentation for style and icon primitives
- **WHEN** a contributor inspects module-level rustdoc in `src/tui/style.rs` and `src/tui/icons.rs` and runs unit tests and clippy
- **THEN** both modules document the canonical Option A terms, primitive inventory, and PUA-free fallback guarantees cleanly, and `cargo test --lib tui::style`, `cargo test --lib tui::icons`, and `cargo clippy --all-targets -- -D warnings` pass with zero warnings

### Requirement: Multi-layer discoverable TUI UX agent and OpenSpec guidance
The repository SHALL codify the Option A TUI design system across synchronized docs: a concise (~80–120 lines) mandatory checklist and helper map in repo-root `AGENTS.md` and a full visual/UX reference with ASCII layouts and contrast/viewport checklists in `docs/tui-ux-guidelines.md`, aligned with `openspec/config.yaml` and `src/tui/{style,icons}.rs` rustdoc.

#### Scenario: Discovering concise rules in AGENTS.md and full visual references in docs/tui-ux-guidelines.md
- **WHEN** a coding agent or contributor opens `AGENTS.md` or `docs/tui-ux-guidelines.md` for workbench TUI work
- **THEN** `AGENTS.md` (~80–120 lines) provides the mandatory Option A TUI UX checklist, historical-spec `[Brackets]` precedence note, exact lookup table for all 16 public `src/tui/style.rs` primitives and `TuiIcons` entrypoints, verification commands, and pointers to `docs/tui-ux-guidelines.md` and `openspec/specs/tui-rounded-design-system/spec.md`, while `docs/tui-ux-guidelines.md` provides ASCII layouts, tight `label + 2` pill & `cap_bg` rules, fixed vs compact selected action button rules, right-capped selected-row & contrast-lifting matrices, split-edge form & checklist rules, Nerd Font Off PUA-free rules, `160x45`..`40x12` responsive/hit-rect checklists, and non-destructive live preview / single-undo invariants

### Requirement: Automated doc-to-code helper inventory sync check
`src/tui/style.rs` SHALL include a lightweight unit test verifying that every public `src/tui/style.rs` and `src/tui/icons.rs` design-system helper documented in `AGENTS.md` and `docs/tui-ux-guidelines.md` remains synchronized with shipped public Rust exports.

#### Scenario: Detecting stale or undocumented style primitives during cargo test
- **WHEN** `cargo test --lib tui::style` runs after any change to `src/tui/style.rs`, `AGENTS.md`, or `docs/tui-ux-guidelines.md`
- **THEN** the doc-sync unit test reads `AGENTS.md` and `docs/tui-ux-guidelines.md` via `include_str!` and asserts that all 16 public `style.rs` primitives and all documented `TuiIcons` entrypoints appear in both documents with zero missing or renamed helpers

### Requirement: Wave 2 two-phase atomic decomposition
Wave 2 SHALL decompose implementation into two sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix: `epic-4-rounded-pills-ux-wave-2-phase-1-spec-config-and-rustdoc` and `epic-4-rounded-pills-ux-wave-2-phase-2-agents-docs-and-sync-test`.

#### Scenario: Verifying Wave 2 phase handoff scaffolding
- **WHEN** Wave 2 planning completes and active OpenSpec changes are listed
- **THEN** both proposal-only Tier 3 phase changes exist under `openspec/changes/` with concrete file and verification scopes linked back to `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines`
