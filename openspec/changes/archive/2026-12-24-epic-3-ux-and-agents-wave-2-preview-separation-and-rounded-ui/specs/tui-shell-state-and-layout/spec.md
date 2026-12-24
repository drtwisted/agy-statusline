# Spec Delta

## MODIFIED Requirements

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
