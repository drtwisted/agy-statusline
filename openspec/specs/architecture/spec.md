# architecture Specification

## Purpose

Defines the top-level architectural contracts, Antigravity CLI integration boundaries, feature scope partitions (v1, v2, dropped), and 3-tier OpenSpec Round-to-Phase planning conventions for `agy-statusline`.

## Requirements

### Requirement: Unified executable serving piped render and interactive workbench modes
The system SHALL operate as a single unified executable that supports piped `statusLine` rendering, piped plain-text `--title` rendering, interactive TUI workbench configuration, and non-interactive utility subcommands without requiring separate installations.

#### Scenario: Piped status line render invoked by Antigravity CLI
- **WHEN** `agy` pipes a session JSON payload to `stdin` in a non-TTY context without `--title`
- **THEN** the executable outputs ANSI-formatted multi-line status bar text to `stdout` and exits with code `0`

#### Scenario: Piped terminal title render invoked by Antigravity CLI
- **WHEN** `agy` pipes a session JSON payload to `stdin` with `--title`
- **THEN** the executable outputs a single line of plain text with no ANSI or control escape sequences to `stdout` and exits with code `0`

#### Scenario: Interactive TUI workbench launch
- **WHEN** a user runs the executable in an interactive TTY with no subcommand
- **THEN** the executable launches the mouse-and-keyboard Live Workbench TUI

### Requirement: Circuit-breaker-safe piped execution under Antigravity CLI constraints
The system SHALL complete piped renders well within Antigravity CLI's 5-second timeout and 300ms repaint cadence, and SHALL avoid non-zero exits on recoverable runtime or configuration errors so Antigravity CLI's 30-consecutive-failure circuit breaker is never triggered.

#### Scenario: Malformed user configuration during piped render
- **WHEN** the user's configuration file cannot be parsed during a piped render
- **THEN** the executable preserves the existing file on disk without overwriting it, renders in-memory default output with a visible invalid-config warning indicator, and exits with code `0`

#### Scenario: Missing optional fields in stdin payload
- **WHEN** Antigravity CLI omits optional JSON fields (such as `model`, `vcs`, `cost`, `quota`, `vim`, or `conversation_title`)
- **THEN** widgets dependent on absent data apply their configured fallback or conditional hide rules and the render succeeds with exit code `0`

### Requirement: Dual Antigravity host hook support (`statusLine` and `title`)
The system SHALL manage both the `statusLine` (`type`, `command`, `enabled`, `padding`, `stack_with_default`) and `title` (`type`, `command`, `enabled`) object blocks inside `~/.gemini/antigravity-cli/settings.json` atomically with pre-modification backups, preserving unrelated settings and never writing boolean values for either block.

#### Scenario: Installing status line and title hooks into existing settings
- **WHEN** a user installs `agy-statusline` for both status line and window title
- **THEN** the host bridge validates existing JSON, writes a backup, and atomically updates `statusLine` and `title` as structured command objects while leaving all other `settings.json` keys intact

### Requirement: Scoped v1 capability boundaries and v2 extension seams
The v1 architecture SHALL deliver Antigravity-native widgets (`A1`–`A13`), line-1 transcript Session Clock (`B1`), Git-only VCS widgets (`C1`–`C3`), utility/layout/system widgets (`D1`–`D3`, `D5`), responsive multi-line ANSI + `--title` rendering (`E1`–`E3`, `E5`–`E7`, `E9`–`E10`), and the mouse-enabled Live Workbench TUI (`F1`–`F10`), while preserving clean extension points for v2 features (`B2`–`B5`, `C4`, `D4`, `E4`, `E8`) and excluding non-Git VCS (`C5` Jujutsu, `C6` Mercurial).

#### Scenario: Non-Git repository reported in stdin payload
- **WHEN** Antigravity CLI reports `vcs.type` as `"jj"` or `"hg"`
- **THEN** Git collectors are skipped cleanly and Git widgets apply their `no-vcs` hide/fallback behavior without spawning non-Git VCS commands

### Requirement: Live Workbench TUI interaction model
The interactive configuration utility SHALL present a split-pane visual workbench combining a multi-column numbered widget gallery with per-widget live previews, a live property inspector, a bottom live status line preview bar, a top live window title preview, a switchable Antigravity mock state selector, and full mouse plus keyboard control.

#### Scenario: Selecting, customizing, and adding a widget in the workbench
- **WHEN** a user clicks or selects a widget in the multi-column gallery, edits its properties in the inspector, and triggers add-to-line
- **THEN** the inspector preview updates immediately on each property change and the configured widget appears live in the bottom status line preview bar

### Requirement: 3-Tier OpenSpec Round-to-Phase handoff convention
Architectural exploration and implementation planning SHALL follow a 3-tier OpenSpec cascade where this root change maps to 8 dependency-ordered Round Investigation OpenSpec changes (`round-1-*` through `round-8-*`), and each Round Investigation OpenSpec decomposes its design into atomic Phase Implementation OpenSpec changes named `round-<round-number>-phase-<number>-<phase-title>`.

#### Scenario: Decomposing a round investigation into implementation phases
- **WHEN** a Round Investigation OpenSpec (for example, `round-3-data-ingestion-and-cache`) completes design investigation
- **THEN** it produces concrete atomic implementation OpenSpec changes matching `round-3-phase-<number>-<phase-title>`
