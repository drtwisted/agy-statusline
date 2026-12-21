# widget-contract-and-mocks Specification

## Purpose

Defines the core `Widget` trait contract, declarative option metadata schema, escape-free span and hyperlink output model, `E7` conditional hiding evaluator, shared `E6` formatting helpers, extensible `WidgetRegistry`, five canonical mock state scenarios, and additive canonical widget ID and demand updates for Wave 5 Phase 1.

## Requirements

### Requirement: Escape-free structured widget output and span contract
The widget contract SHALL represent rendered widget results as `Hidden`, `FlexSpacer`, or `Visible` ordered spans carrying text, semantic roles, optional style hints, and optional sanitized hyperlink URLs without embedding raw ANSI or OSC 8 escape sequences.

#### Scenario: Extracting plain text and sanitized hyperlink metadata from rendered spans
- **WHEN** a widget constructs a visible segment containing labeled spans and an attached hyperlink URL
- **THEN** `plain_text()` returns clean concatenated visible text free of escape sequences and the span retains the sanitized hyperlink URL for downstream ANSI/OSC 8 rendering

#### Scenario: Sanitizing control characters and invalid schemes in hyperlink URLs
- **WHEN** a hyperlink URL contains ASCII control characters (`\x1b`, `\x07`, `\n`) or lacks an `http://`/`https://` scheme where required
- **THEN** the URL sanitizer strips control characters or rejects invalid remote schemes so no raw terminal escape sequences can leak into output

### Requirement: Declarative option metadata and panic-free option parsing
The widget metadata model SHALL describe widget options statically via typed `OptionDescriptor` variants (`Bool`, `Enum`, `MultiSelect`, `Int`, `Text`, `Glyph`, `Color`) alongside supported `HideCondition` slices and capability flags, and SHALL parse `WidgetInstance.options` via a tolerant reader that falls back to defaults on invalid or unknown values.

#### Scenario: Falling back safely on mistyped or out-of-range widget options
- **WHEN** `OptionBag` reads an integer outside `[min, max]`, an unknown enum string, a non-boolean value for a boolean option, an invalid color string, or an unrecognized key
- **THEN** each accessor returns its safe default (or `None` for optional fields) without panicking

#### Scenario: Exposing static metadata for generic TUI inspection
- **WHEN** a caller inspects a `WidgetDescriptor`
- **THEN** it provides deterministic category, keywords, typed option descriptors with JSON-convertible defaults, supported `HideCondition` rules, and capability flags

### Requirement: Centralized E7 conditional hiding evaluation
The widget hiding module SHALL evaluate all seven `HideCondition` variants (`zero`, `no_vcs`, `no_data`, `empty`, `default_value`, `idle`, `merge_target_hidden`) uniformly against widget-supplied `HideSignals` and `RenderEvalOptions`.

#### Scenario: Evaluating each HideCondition variant accurately
- **WHEN** `should_hide` is called with any single or combined set of `HideCondition` entries matching the active `HideSignals` or `RenderEvalOptions::merge_target_hidden`
- **THEN** `should_hide` returns `true` if any configured condition matches and `false` otherwise

### Requirement: Shared E6 numeric, currency, percentage, duration, and byte formatting
The widget formatting module SHALL provide shared formatting utilities honoring `NumberFormatConfig` (`precise`, `compact`, `whole` with optional explicit decimal overrides) along with compact duration and host memory size formatters.

#### Scenario: Formatting counts, currency, and percentages across NumberFormatConfig modes
- **WHEN** counts, USD costs, and percentages are formatted under `Precise`, `Compact`, and `Whole` modes with default or explicit `decimals`
- **THEN** each formatter produces deterministic, finite strings (handling zero, large magnitudes, and non-finite floats safely without panicking)

### Requirement: Extensible widget registry with search and demand resolution
`WidgetRegistry` SHALL support deterministic registration (rejecting duplicate widget IDs), lookup by ID, listing by category, case-insensitive keyword search, v2 custom widget registration, and aggregate `DataDemand` computation for a `Config` and `RenderTarget`.

#### Scenario: Registering and querying a custom v2 widget
- **WHEN** a caller registers a custom widget implementing `Widget` with a custom collector ID in `demand()`
- **THEN** `WidgetRegistry` returns the widget via `get`, `by_category`, and `search`, includes its collector ID in `demand_for_config`, and rejects a duplicate registration of the same ID

### Requirement: Five deterministic canonical mock state scenarios
The mock scenario provider SHALL expose five built-in scenarios (`idle`, `working`, `tool_confirm`, `high_context`, `error`) constructing complete `RenderContext` values showcasing Google's **Gemini Helium**, **Gemini Neon**, and **Gemini Carbon** (`1_048_576` context window, 4-bucket Antigravity quota maps, transcript start, Git info, and memory info) with zero filesystem or subprocess I/O.

#### Scenario: Building all five mock scenarios deterministically
- **WHEN** `MockScenario::build_context()` is called for `Idle`, `Working`, `ToolConfirm`, `HighContext`, and `Error`
- **THEN** `Idle` emits `Gemini Helium` (`low`), `Working` emits `Gemini Neon` (`high`), `ToolConfirm` emits `Gemini Carbon` (`medium`, `tool_confirmation_pending: true`), `HighContext` emits `Gemini Neon` (`xhigh`, `88.4%` of `1_048_576`, warning quota headroom), and `Error` emits `Gemini Carbon` (`high`, `98.2%` of `1_048_576`, `agent_state: "ERROR"`, critical quota headroom) with realistic 4-bucket quota maps, Git data, and memory metrics

### Requirement: Additive 33-widget canonical IDs and Git hyperlink demand wiring
`widget_ids::ALL` in configuration schema SHALL additively include the 11 new standalone v1 IDs (`subagents`, `tasks`, `cycle_mode`, `sandbox`, `vim_mode`, `conversation_title`, `account`, `cli_version`, `git_branch`, `git_changes`, `custom_symbol`) alongside all 22 existing IDs (33 total), and `DataDemand::from_config` SHALL map `git_branch`, `git_changes`, and hyperlink-enabled `git_status`/`git_branch` to their required Git collectors.

#### Scenario: Computing collector demand for new Git widgets and hyperlink opt-in
- **WHEN** `DataDemand::from_config` evaluates `git_branch`, `git_changes`, or `git_status`/`git_branch` with `options.hyperlink = true`
- **THEN** `git_branch` demands `git_core`, `git_changes` demands `git_core` and `git_diff_stats`, and `hyperlink = true` additionally demands `git_remote` while all existing Wave 2 and Wave 3 behaviors remain unchanged
