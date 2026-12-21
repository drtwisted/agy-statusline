# quota-multi-instance-and-google-models Specification

## Purpose

Defines the Wave 1 contract for `epic-2-workbench-themes-wave-1-quota-and-models`: strict multi-instance 5h/weekly quota isolation, model effort-suffix deduplication, Google Gemini Neon/Carbon/Helium mock baselines, read-only stale hook binary diagnostics with quick refresh, Inspector `[+ Duplicate]` UX, and the Wave 1 three-phase atomic decomposition.

## Requirements

### Requirement: Multi-instance 5h and weekly quota isolation
Side-by-side `quota` widget instances configured with `window: "5h"` and `window: "weekly"` SHALL remain strictly isolated across hyphenated, underscored, slashed, colon-separated, bare, or metadata-tagged quota payloads, and `window: "5h"` SHALL never render a bucket whose `reset_in_seconds` exceeds `18_000`.

#### Scenario: Pairing 5h and weekly quota widgets on non-hyphenated and weekly-only payloads
- **WHEN** a status line renders one `quota` widget with `window: "5h"` and another with `window: "weekly"` against underscored keys (`gemini_5h`, `gemini_weekly`) and against a payload containing only a weekly bucket (`reset_in_seconds: 44_580`)
- **THEN** the `5h` instance renders only the 5-hour bucket on the dual payload and hides (`no_data`) on the weekly-only payload, while the `weekly` instance renders the weekly bucket in both cases

### Requirement: Google Gemini Neon, Carbon, and Helium mock baseline and effort deduplication
Built-in `MockScenario` states SHALL showcase Google's **Gemini Neon**, **Gemini Carbon**, and **Gemini Helium** with `1_048_576` context windows, and `model` SHALL omit appending a duplicate `(<effort>)` suffix whenever the chosen model name already ends with a matching case-insensitive parenthesized effort tag.

#### Scenario: Rendering mock scenarios and live payloads with embedded effort
- **WHEN** built-in mock scenarios render across all five states and `model` renders `"Gemini Carbon (Medium)"` with `effort: "medium"`
- **THEN** every mock state displays a Gemini Neon, Carbon, or Helium model with `1_048_576` context capacity, and `model` outputs `"Gemini Carbon (Medium)"` once without appending `"(medium)"`

### Requirement: Read-only stale hook diagnostics and Inspector widget duplication
Host diagnostics SHALL warn without executing subprocesses whenever an owned `agy-statusline` hook resolves to a different binary on disk than the active executable, `[Host: agy]` SHALL support one-action refresh to the active executable, and the Property Inspector SHALL replace its no-op `[Apply]` row on placed widgets with `[+ Duplicate]` and explicit Draft vs. Placed headers.

#### Scenario: Detecting a stale hook binary and duplicating a placed quota widget
- **WHEN** `diagnose_host` inspects an owned `statusLine` hook pointing to an older binary path than `current_exe`, and a user activates `[+ Duplicate]` on a placed `quota` widget in the Property Inspector
- **THEN** `diagnose_host` emits a `Warn` diagnostic (`hook.command_stale`) without spawning subprocesses, and `[+ Duplicate]` inserts an identical clone at `widget_index + 1` via an undoable mutation and focuses the new copy

### Requirement: Wave 1 three-phase atomic decomposition
`epic-2-workbench-themes-wave-1-quota-and-models` SHALL decompose into three sequential atomic Tier 3 phase handoffs named `epic-2-workbench-themes-wave-1-phase-1-quota-isolation-and-model-dedup`, `epic-2-workbench-themes-wave-1-phase-2-google-model-mocks-and-snapshots`, and `epic-2-workbench-themes-wave-1-phase-3-stale-hook-diagnostics-and-inspector-ux`.

#### Scenario: Reviewing scaffolded Wave 1 Tier 3 phase handoffs
- **WHEN** Tier 2 planning for `epic-2-workbench-themes-wave-1-quota-and-models` completes
- **THEN** all three phase directories exist as proposal-only handoffs (`isPlanningComplete: false`) referencing `openspec/changes/epic-2-workbench-themes-wave-1-quota-and-models/` in dependency order
