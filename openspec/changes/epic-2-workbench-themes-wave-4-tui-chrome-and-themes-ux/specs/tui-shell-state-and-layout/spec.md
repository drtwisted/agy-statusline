# Spec Delta

## MODIFIED Requirements

### Requirement: Responsive column breakpoints and minimum viewport guard
The layout engine SHALL compute non-overlapping workbench regions across four column breakpoints (`>=150` 3-column split, `100..149` 2-column split, `70..99` 2-column gallery with overlay inspector, `<70` 1-column gallery with overlay inspector) using a 1-row `[1]` top navigation bar and consolidated `[4] Live Preview` dock, and render a clean resize guard whenever the terminal is smaller than `40x12`.

#### Scenario: Breakpoints adapt gallery columns and inspector presentation across viewport sizes
- **WHEN** layout geometry is computed for `160x45`, `120x35`, `80x24`, and `60x20` terminals
- **THEN** `160x45` yields a 3-column split pane, `120x35` yields a 2-column split pane with an inspector width of at least 38 columns, `80x24` yields a 2-column gallery with an overlay inspector, and `60x20` yields a 1-column gallery with an overlay inspector while keeping the 1-row `[1]` nav bar and consolidated `[4] Live Preview` dock visible

#### Scenario: Sub-minimum terminal dimensions display a clean resize prompt
- **WHEN** the workbench renders into a `36x10` viewport (below `40x12`)
- **THEN** rendering succeeds without panic and displays a clear minimum-size resize message instead of clipped or overlapping chrome

### Requirement: Live preview chrome, mock state switching, F8 degraded banner, and line controls
The workbench chrome SHALL render a 1-row `[1]` navigation strip (`Status Line`, `Window Title`, `Themes`, `Host: agy`, `*`, `Settings`), clean `[2]`/`[3]` titles without breakpoint suffixes, a persistent `F8` degraded banner when `ConfigStatus::Degraded`, a consolidated `[4] Live Preview` dock (clickable `Mock: < Scenario >`, adaptive `Title:` row, live status lines, and `+Line`/`-Line`/`Clone`/`Clear`), and a Footer bar.

#### Scenario: Switching mock scenarios updates Top Title and Bottom Status Line previews simultaneously
- **WHEN** the active mock scenario switches from `Working` to `HighContext` or `Error` via the `[4]` `Mock: < Scenario >` control or `m`/`M` and the workbench frame is rendered
- **THEN** both the adaptive `Title:` preview row (when shown) and Bottom Live Status Line preview inside `[4]` re-render immediately against the newly selected `MockScenario`

#### Scenario: Degraded config status displays a persistent F8 warning banner
- **WHEN** the workbench loads a malformed configuration yielding `ConfigStatus::Degraded`
- **THEN** a persistent `F8` recovery warning banner describing the degraded state renders below the 1-row `[1]` navigation bar alongside the fallback live preview

#### Scenario: Bottom preview line management actions mutate status lines with undo support
- **WHEN** the user invokes `+Line`, `Clone`, `Clear`, and `-Line` actions on the Bottom Status Line preview
- **THEN** each mutation updates `config.lines` safely (preserving at least one line on `-Line` when only one line remains), keeps the selected line index in bounds, and pushes a reversible snapshot onto the undo stack
