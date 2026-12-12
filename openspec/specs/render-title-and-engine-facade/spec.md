# render-title-and-engine-facade Specification

## Purpose

Defines the single-line plain-text `--title` renderer (`E10`), the unified `RenderEngine` facade in `src/render/mod.rs` combining status-line and title rendering with v2 hooks, and comprehensive preset, mock-scenario, payload-fixture, width-compliance, OSC 8, TUI hit-test, and golden-snapshot verification for Wave 6.

## Requirements

### Requirement: Single-line plain-text terminal title rendering
The title renderer SHALL evaluate `config.title.widgets` via `WidgetRegistry`, strip all styling, hyperlink URLs, ANSI/OSC escape sequences, and control characters, collapse embedded newlines and tabs into single spaces, omit hidden or empty widget outputs without duplicate separators, join surviving texts with `config.title.separator` (defaulting to `" - "` when `None`), and truncate to `config.title.max_length` on grapheme boundaries with `...` (hard-clipping below 4 cells).

#### Scenario: Rendering clean single-line plain text from hyperlinked and hidden widgets
- **WHEN** `render_title` evaluates a title strip containing a hyperlinked widget, a hidden widget, a widget with embedded newlines/tabs or ANSI escapes, and a visible trailing widget
- **THEN** the hidden widget is omitted without duplicate separators, hyperlink URLs and ANSI/OSC/control bytes are excluded, whitespace runs collapse into single spaces, and the resulting `RenderedTitle.text` passes single-line plain-text validation

#### Scenario: Truncating an over-budget title on Unicode grapheme boundaries
- **WHEN** the joined plain-text title exceeds `config.title.max_length` (including multi-byte CJK or compound emoji graphemes)
- **THEN** `render_title` truncates on grapheme boundaries with `...` when `max_length >= 4` (or hard-clips without `...` when `< 4`), sets `RenderedTitle.truncated = true`, and guarantees `RenderedTitle.display_width <= max_length`

#### Scenario: Returning empty title cleanly when all widgets are hidden or empty
- **WHEN** all configured title widgets evaluate to hidden, flex spacers, separators, or whitespace-only text
- **THEN** `render_title` returns `RenderedTitle { text: "", display_width: 0, truncated: false }` with zero stray separators

### Requirement: Unified RenderEngine facade for status line and title rendering
The `render` module SHALL export a `RenderEngine` facade encapsulating a `WidgetRegistry`, a `SeparatorRenderer` (defaulting to `StandardSeparatorRenderer`), and a `RenderPostProcessor` (defaulting to `NoopPostProcessor`), providing ergonomic `render_status_line` and `render_title` methods for Waves 7 and 8.

#### Scenario: Rendering status lines and titles through RenderEngine with custom hooks
- **WHEN** a caller constructs `RenderEngine::with_builtins()` (optionally attaching a custom `SeparatorRenderer` and/or `RenderPostProcessor`) and invokes `render_status_line` and `render_title`
- **THEN** `render_status_line` delegates through the configured hooks and returns a structured `RenderedStatusLine`, while `render_title` returns a clean plain-text `RenderedTitle` using the engine's registry

### Requirement: End-to-end preset, mock, fixture, and golden-snapshot verification
The Wave 6 verification suite SHALL validate `RenderEngine` across all 6 built-in presets (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`), all 5 `MockScenario` states, and all 11 Wave 1 payload fixtures, asserting width compliance, `--title` purity, OSC 8 hyperlink rendering and plain degradation, TUI `hit_test` invariants, and committed deterministic golden snapshots.

#### Scenario: Verifying width compliance, title purity, and TUI hit-test invariants across all presets and inputs
- **WHEN** the integration suite renders every built-in preset against all 5 `MockScenario` states and all 11 payload fixtures (including `narrow_terminal_40.json` and `wide_terminal_160.json`)
- **THEN** every bounded status line satisfies `display_width <= terminal_width`, every `StyledRun` sequence tiles `[0, display_width)` monotonically, every `hit_test(line, col)` lookup maps back to a valid widget or non-widget gap, and every rendered `--title` passes strict single-line plain-text validation

#### Scenario: Matching committed deterministic golden snapshots for presets and edge cases
- **WHEN** the integration suite renders representative presets, narrow/wide layouts, ANSI/OSC 8 outputs, and `--title` strips under deterministic `RenderOptions`
- **THEN** the rendered outputs match committed golden snapshots under `tests/snapshots/render_engine/` byte-for-byte
