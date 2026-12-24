# tui-shell-state-and-layout Specification

## Purpose

Defines the panic-safe terminal lifecycle, CLI wiring, core workbench application state with bounded undo/redo and `_local.workbench` preferences, 1:1 `StyledRun`-to-Ratatui rendering bridge, responsive layout engine, and live preview chrome for `agy-statusline`'s interactive workbench TUI.

## Requirements

### Requirement: Panic-safe TUI terminal lifecycle and CLI config wiring
The workbench TUI SHALL isolate all raw-mode, alternate-screen, and SGR mouse-capture terminal operations strictly inside the TUI module behind an RAII cleanup guard with panic-hook restoration, and receive `--config` overrides and `CliEnv` context from the CLI entrypoint.

#### Scenario: Terminal state restores cleanly on normal exit or panic unwind
- **WHEN** an interactive TUI session exits normally or unwinds due to an unexpected panic
- **THEN** the RAII cleanup guard disables mouse capture, leaves the alternate screen, disables raw mode, and restores cursor visibility before returning control

#### Scenario: CLI passes config override and environment into the workbench without leaking into piped mode
- **WHEN** the CLI routes an interactive TTY invocation with `--config <path>` versus a piped invocation
- **THEN** interactive mode forwards the `--config` path and `CliEnv` snapshot to the workbench launcher, while piped invocations never execute any terminal-initialization code

### Requirement: Workbench state, bounded undo/redo, and local preference persistence
The workbench state model SHALL track the active and last-saved configurations for dirty detection, maintain a bounded undo/redo history stack of depth 100, track active tab, mock scenario, section focus (`1`–`4`), and `ConfigStatus`, and persist local workbench preferences under `Config.extra["_local"]["workbench"]`.

#### Scenario: Configuration edits track dirty state and enforce bounded undo/redo depth 100
- **WHEN** the user performs more than 100 configuration mutations, undoes edits, and then performs a new edit
- **THEN** dirty state reflects inequality against the last-saved configuration, undo history retains at most 100 prior snapshots, undo/redo restore exact snapshots, and a new edit clears the redo stack

#### Scenario: Local workbench preferences default cleanly and round-trip without polluting portable exports
- **WHEN** local preferences (`welcome_dismissed`, `drag_and_drop`, `hover_feedback`) are read from a default config, modified, serialized under `Config.extra["_local"]["workbench"]`, reloaded, and exported via portable export
- **THEN** defaults are `welcome_dismissed = false`, `drag_and_drop = false`, and `hover_feedback = true`, edits round-trip cleanly in `Config`, and portable export strips `_local` completely

### Requirement: Faithful StyledRun to Ratatui rendering bridge
The rendering bridge SHALL convert Wave 6 `RenderedLine` and `StyledRun` structures into Ratatui `Line` and `Span` values with 1:1 fidelity for Basic 16, ANSI 256, and 24-bit RGB colors, bold and dim modifiers, and `ResolvedColorLevel` downsampling.

#### Scenario: StyledRun colors, modifiers, and downsampling map accurately to Ratatui spans
- **WHEN** a `RenderedLine` containing Basic 16, ANSI 256, and RGB `StyledRun`s with bold and dim attributes is bridged under `TrueColor`, `Ansi256`, `Basic16`, and `None` color levels
- **THEN** each resulting Ratatui `Span` preserves exact text and bold/dim modifiers and maps foreground/background colors according to the active `ResolvedColorLevel`

#### Scenario: RenderedStatusLine and RenderedTitle preserve exact visible text in preview spans
- **WHEN** a multi-line `RenderedStatusLine` is bridged to Ratatui lines
- **THEN** the concatenated span text on each line matches `RenderedLine::plain` exactly with no raw ANSI escape sequences

### Requirement: Responsive column breakpoints and minimum viewport guard
The layout engine SHALL compute non-overlapping workbench regions across four column breakpoints (`>=150` 3-column split, `100..149` 2-column split, `70..99` 2-column gallery with overlay inspector, `<70` 1-column gallery with overlay inspector) using a 1-row `[1]` top navigation bar and consolidated `[4] Live Preview` dock, and render a clean resize guard whenever the terminal is smaller than `40x12`.

#### Scenario: Breakpoints adapt gallery columns and inspector presentation across viewport sizes
- **WHEN** layout geometry is computed for `160x45`, `120x35`, `80x24`, and `60x20` terminals
- **THEN** `160x45` yields a 3-column split pane, `120x35` yields a 2-column split pane with an inspector width of at least 38 columns, `80x24` yields a 2-column gallery with an overlay inspector, and `60x20` yields a 1-column gallery with an overlay inspector while keeping the 1-row `[1]` nav bar and consolidated `[4] Live Preview` dock visible

#### Scenario: Sub-minimum terminal dimensions display a clean resize prompt
- **WHEN** the workbench renders into a `36x10` viewport (below `40x12`)
- **THEN** rendering succeeds without panic and displays a clear minimum-size resize message instead of clipped or overlapping chrome

### Requirement: Live preview chrome, mock state switching, F8 degraded banner, and line controls
The workbench chrome SHALL render a 1-row `1` rounded-pill navigation strip, clean `2`/`3` rounded pane titles without breakpoint suffixes, a persistent `F8` degraded banner when `ConfigStatus::Degraded`, a separated `4` Live Preview dock (clickable `Mock ‹ Scenario ›`, `v` Reference toggle, tab-isolated Status Line or Window Title preview plus dimmed read-only Reference when active, and line actions on Status Line preview tabs), and a `·`-delimited Footer bar.

#### Scenario: Switching mock scenarios updates Top Title and Bottom Status Line previews simultaneously
- **WHEN** the active mock scenario switches from `Working` to `HighContext` or `Error` via the `[4]` `Mock ‹ Scenario ›` control or `m`/`M` and the workbench frame is rendered
- **THEN** both the active preview and any visible read-only Reference preview inside `[4]` re-render immediately against the newly selected `MockScenario`

#### Scenario: Degraded config status displays a persistent F8 warning banner
- **WHEN** the workbench loads a malformed configuration yielding `ConfigStatus::Degraded`
- **THEN** a persistent `F8` recovery warning banner describing the degraded state renders below the 1-row `1` navigation bar alongside the fallback live preview

#### Scenario: Bottom preview line management actions mutate status lines with undo support
- **WHEN** the user invokes `+Line`, `Clone`, `Clear`, and `-Line` actions on the Bottom Status Line preview
- **THEN** each mutation updates `config.lines` safely (preserving at least one line on `-Line` when only one line remains), keeps the selected line index in bounds, and pushes a reversible snapshot onto the undo stack
