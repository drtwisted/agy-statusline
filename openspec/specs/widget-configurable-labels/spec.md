# widget-configurable-labels Specification

## Purpose

Defines universal widget display-label configuration (`WidgetInstance.label`), deterministic label precedence and raw-mode suppression, catalog-wide short human defaults without raw payload leaks, TUI Inspector label editing and empty-string override persistence, and Wave 1's three-phase atomic decomposition.

## Requirements

### Requirement: Universal WidgetInstance label field and serialization
`WidgetInstance` SHALL provide an optional `label` string field under `schemaVersion: 1` that omits `"label"` during JSON serialization when `None` and preserves `"label": ""` verbatim when explicitly set to `Some("")`.

#### Scenario: Serializing omitted, explicit empty, and custom labels
- **WHEN** three `WidgetInstance` values are serialized to JSON with `label: None`, `label: Some("")`, and `label: Some("mem")`
- **THEN** the first omits `"label"`, the second serializes `"label": ""`, and the third serializes `"label": "mem"`, and all three round-trip identically on deserialization

#### Scenario: Loading existing schemaVersion 1 configurations without a label field
- **WHEN** a legacy `schemaVersion: 1` configuration containing `options.label` and no top-level `label` field is deserialized
- **THEN** `WidgetInstance.label` defaults to `None`, `options["label"]` is preserved, and no migration or error occurs

### Requirement: Deterministic label precedence, sanitization, and raw-mode suppression
Widgets that support display labels SHALL resolve the active prefix label using the precedence order `instance.label`, then legacy `instance.options["label"]`, then the widget's instance-aware default label, stripping ASCII control characters and suppressing the decorative label span whenever effective `raw` mode is enabled.

#### Scenario: Applying precedence and explicit empty-string hiding
- **WHEN** a widget with default label `"ctx"` renders with `label: Some("C")`, with `label: Some("")` alongside `options.label: "old"`, with `label: None` and `options.label: "old"`, and with both unset
- **THEN** the widget emits `"C "`, suppresses the label span without enabling `raw`, emits `"old "`, and emits `"ctx "` respectively

#### Scenario: Suppressing decorative labels in raw or minimalist mode
- **WHEN** a label-capable widget renders with `instance.raw == Some(true)` or global `minimalist == true` (unless overridden by `instance.raw == Some(false)`)
- **THEN** the decorative prefix label span is omitted regardless of whether a default or custom label is configured

#### Scenario: Sanitizing control characters in custom labels
- **WHEN** a widget is configured with a custom label containing ANSI escape or ASCII control characters
- **THEN** control bytes are stripped before emission, and a whitespace-only or control-only label produces no visible label span

### Requirement: Dynamic widget default labels and catalog-wide configurable prefixes
Every widget implementation SHALL be able to report an instance-aware default label (defaulting to `""`) and declare whether it supports Common Styling prefix labels, eliminating hardcoded non-configurable prefixes across the 33-widget catalog while preserving primary content text on content widgets.

#### Scenario: Rendering built-in widgets with non-empty and mode-aware default labels
- **WHEN** `context_window`, `memory`, `subagents`, `git_worktree`, and `tokens` render with default configuration
- **THEN** they resolve default labels `"ctx"`, `"RAM"`, `"sub"`, `"wt"`, and mode-aware `tokens` defaults (`"tok"`, `"in"`, `"out"`, `"cached"`, or `""` in `split` mode with inner `in:`/`out:` tokens) that can each be renamed or hidden via `WidgetInstance.label`

#### Scenario: Adding custom prefix labels to value-only data widgets and avoiding raw product leaks
- **WHEN** value-only data widgets (such as `model`, `cost`, `session_clock`, `cli_version`, or `git_branch`) render with default configuration versus with an explicit `WidgetInstance.label`
- **THEN** they emit no prefix label by default (with `cli_version` not emitting raw `payload.product` by default) and emit the sanitized custom label prefix when configured, with an explicit `cli_version` `label` taking precedence over opt-in `show_product`

#### Scenario: Preserving primary content text for tool_confirmation and link
- **WHEN** `tool_confirmation` or `link` renders with `options.label` configured, including under `raw = true`
- **THEN** `options.label` remains the widget's primary visible alert or hyperlink anchor text rather than a decorative prefix, and structural layout widgets (`custom_text`, `custom_symbol`, `separator`, `flex_spacer`) do not expose Common Styling prefix labels

### Requirement: TUI Inspector Common Styling label control and empty-string override persistence
The Property Inspector SHALL expose `label` and `[Reset label]` controls in Common Styling for label-capable widgets, retire duplicate per-widget `options.label` controls from `context_window` and `session_clock`, and persist explicit empty strings whenever a user clears any text or label field whose default value is non-empty.

#### Scenario: Clearing a non-empty default label and resetting to default in the Inspector
- **WHEN** a user edits a widget's Common Styling `label` whose default is `"ctx"`, commits an empty buffer, and later activates `[Reset label]`
- **THEN** committing the empty buffer persists `instance.label = Some("")` (displaying `[(hidden)]` and hiding the label in previews) and removes any legacy `options["label"]`, while `[Reset label]` restores `instance.label = None` via an undoable mutation

#### Scenario: Persisting explicit empty strings for OptionText fields with non-empty defaults
- **WHEN** a user edits an `OptionText` field whose default is non-empty (such as `cli_version`'s `prefix` defaulting to `"v"`), clears the buffer to empty, and commits
- **THEN** `instance.options` stores `""` explicitly instead of deleting the key, and removes the option key only when the committed value equals the field's default

### Requirement: Wave 1 three-phase atomic decomposition
`epic-1-quota-labels-wave-1-widget-labels` SHALL decompose into three sequential atomic Tier 3 phase handoffs named `epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract`, `epic-1-quota-labels-wave-1-phase-2-catalog-label-migration`, and `epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override`.

#### Scenario: Reviewing scaffolded Wave 1 Tier 3 phase handoffs
- **WHEN** Tier 2 planning for `epic-1-quota-labels-wave-1-widget-labels` completes
- **THEN** all three phase directories exist as proposal-only handoffs (`isPlanningComplete: false`) referencing `openspec/changes/epic-1-quota-labels-wave-1-widget-labels/` in dependency order
