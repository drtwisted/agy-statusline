# quota-and-widget-labels Specification

## Purpose

Defines the cross-cutting widget display-label contract, TUI Inspector empty-string override behavior, real-payload multi-window quota bucket resolution, and the Tier 1-to-Tier 3 Wave/Phase handoff convention for `epic-1-quota-labels`.

## Requirements

### Requirement: Universal configurable widget label contract
Every widget instance SHALL support an optional `label` configuration field that overrides the widget's short human-readable default label when set, hides the label when explicitly set to an empty string (`""`) without enabling `raw` mode, and falls back to legacy `options.label` when `label` is omitted.

#### Scenario: Explicit label override, empty-string hide, and legacy fallback
- **WHEN** a widget with a non-empty default label is configured with `label: "5h"`, `label: ""`, or omitted `label` with legacy `options.label: "custom"`
- **THEN** `label: "5h"` renders `"5h"` as the label span, `label: ""` suppresses the label while preserving icons and normal formatting, and omitted `label` uses `"custom"` before falling back to the widget's default label

#### Scenario: Raw mode continues to suppress decorative labels
- **WHEN** a widget is rendered with effective `raw = true` (from instance `raw` or global `minimalist`)
- **THEN** decorative label spans remain suppressed regardless of default or configured label text

### Requirement: No raw payload field key leaks in default widget output
Built-in widgets SHALL NOT emit raw internal payload keys (such as quota JSON bucket keys like `gemini-5h` or raw `payload.product` strings) as default display labels; widgets MUST display short human-readable defaults or omit labels when none is appropriate.

#### Scenario: Rendering real Antigravity CLI quota and version payloads with defaults
- **WHEN** `quota` and `cli_version` render against a live Antigravity payload containing `quota["gemini-5h"]` and `product: "antigravity"` with default widget configuration
- **THEN** `quota` displays its human window default label (such as `"5h"`) rather than `"gemini-5h:"`, and `cli_version` does not leak raw `"antigravity"` as a non-configurable label prefix

### Requirement: TUI Inspector empty-string override persistence
The TUI Property Inspector SHALL persist an explicit empty string (`""`) when a user clears a text or label field whose default value is non-empty, and SHALL remove the override key only when the entered value equals the field's default.

#### Scenario: Clearing a non-empty default label in the Inspector
- **WHEN** a user edits a widget's label field whose default is `"ctx"` or `"5h"`, clears the buffer to empty, and commits the edit
- **THEN** the widget configuration stores `""` explicitly so the label stays hidden instead of reverting to the default value

### Requirement: Real-payload quota window and model-family modes
The `quota` widget SHALL support an orthogonal `window` option (`"5h"` default, `"weekly"`, `"any"`) combined with active-model family matching (`gemini-*` vs `3p-*`) while preserving backward-compatible exact `model.id` matching and remaining percentage/amount plus optional reset countdown rendering.

#### Scenario: Selecting the active 5-hour or weekly quota bucket for a Gemini or 3P model
- **WHEN** `quota` renders a payload with `model.id: "Gemini 4 Hydrogen (High)"` and buckets `gemini-5h`, `gemini-weekly`, `3p-5h`, and `3p-weekly` under `selection: "active_model"`
- **THEN** `window: "5h"` selects `gemini-5h` with default human label `"5h"`, `window: "weekly"` selects `gemini-weekly` with default human label `"7d"`, and switching to a non-Gemini model selects the corresponding `3p-*` bucket

#### Scenario: Backward compatibility with legacy exact model-ID quota keys
- **WHEN** `quota` renders a legacy payload whose `quota` map is keyed directly by exact `model.id` values (such as `"claude-opus-4-1"`)
- **THEN** `active_model` matching continues to resolve the matching bucket cleanly without failing or panicking

### Requirement: Scope boundaries and extension seams for epic-1-quota-labels
The epic SHALL preserve clean additive extension seams for future template/format strings, standalone quota window widgets, and used-percentage/bar quota styles without introducing breaking `schemaVersion: 1` config changes.

#### Scenario: Round-tripping existing schemaVersion 1 configs
- **WHEN** an existing `schemaVersion: 1` configuration using `options.label` or existing `quota` options (`selection`, `bucket`, `unit`, `show_reset`) is loaded and saved
- **THEN** it deserializes without error, preserves unknown fields losslessly, and renders valid output without requiring migration

### Requirement: Three-tier epic-to-wave-to-phase naming and handoff cascade
`epic-1-quota-labels` SHALL decompose into two sequential Tier 2 Wave Investigation handoffs (`epic-1-quota-labels-wave-1-widget-labels` and `epic-1-quota-labels-wave-2-quota-modes`) scaffolded as proposal-only changes, each of which SHALL later decompose into atomic Tier 3 Phase changes strictly named `epic-1-quota-labels-wave-<W>-phase-<P>-<phase-slug>`.

#### Scenario: Verifying Tier 1 epic and Tier 2 wave handoff structure
- **WHEN** Tier 1 planning for `epic-1-quota-labels` completes
- **THEN** `epic-1-quota-labels` passes strict OpenSpec and decision validation, both Tier 2 wave directories exist with `proposal.md` only (`isPlanningComplete: false`), and no `*-phase-*` directories exist yet
