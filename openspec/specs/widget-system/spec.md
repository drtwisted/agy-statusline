# widget-system Specification

## Purpose

Defines the pluggable widget contract, declarative TUI option metadata schema, structured span and hyperlink output model, `E7` conditional hiding rules, canonical mock state scenarios, and the complete 33-widget v1 catalog for `agy-statusline`.

## Requirements

### Requirement: Unified widget contract and extensible registry
The widget system SHALL expose a pluggable widget interface and registry supporting deterministic lookup, category listing, keyword search, demand declaration, and registration of both built-in v1 widgets and custom v2 extension widgets.

#### Scenario: Looking up and searching registered built-in widgets
- **WHEN** a caller queries the default registry by canonical widget ID, category, or search keyword
- **THEN** the registry returns the matching widget metadata deterministically, and unknown widget IDs return `None` without panicking

#### Scenario: Registering a v2 extension widget
- **WHEN** a caller registers a custom widget implementation (such as a future `custom_command` or `git_pr` widget) with a non-conflicting ID
- **THEN** the registry stores the widget, exposes its metadata and demand, and dispatches rendering identically to built-in widgets

### Requirement: Declarative option metadata and tolerant option parsing
Each registered widget SHALL publish static metadata declaring its typed option descriptors (`Bool`, `Enum`, `MultiSelect`, `Int`, `Text`, `Glyph`, `Color`), supported conditional hide rules, and rendering capability flags, and SHALL fall back safely to defaults when configured option values are missing, unrecognized, or mistyped.

#### Scenario: Inspecting widget metadata for generic TUI controls
- **WHEN** the Wave 8 Property Inspector reads a widget's metadata descriptor
- **THEN** it receives typed option definitions with labels, defaults, bounds or enum variants, supported `HideCondition` items, and capability flags without requiring widget-specific UI logic

#### Scenario: Handling malformed or unknown widget options gracefully
- **WHEN** a `WidgetInstance` supplies an out-of-range integer, invalid enum string, wrong JSON type, or unrecognized option key
- **THEN** the widget ignores unknown keys, falls back to safe default values for invalid entries, and renders without panicking

### Requirement: Structured span output with clean plain-text hyperlink degradation
Widgets SHALL return structured output consisting of ordered text spans carrying semantic roles, optional style hints, and optional sanitized hyperlink URLs rather than embedding raw ANSI or OSC 8 escape sequences.

#### Scenario: Rendering hyperlink-capable widgets for statusLine and title modes
- **WHEN** `git_remote`, `link`, or hyperlink-enabled `git_status` renders against a valid URL
- **THEN** the widget attaches the sanitized URL as span metadata with zero raw escape characters in span text, allowing `statusLine` rendering to emit OSC 8 links and `--title` rendering to output clean visible text

#### Scenario: Sanitizing unsafe or control-character URLs
- **WHEN** a configured link or remote URL contains control characters or an unsupported control sequence
- **THEN** control characters are stripped or the hyperlink is omitted while preserving safe visible label text

### Requirement: Conditional hiding evaluation (E7)
The widget system SHALL evaluate all seven conditional hide rules (`zero`, `no_vcs`, `no_data`, `empty`, `default_value`, `idle`, `merge_target_hidden`) consistently across widgets using widget-reported semantic state and render context metadata.

#### Scenario: Suppressing widgets when configured hide conditions match
- **WHEN** a widget instance specifies `hide_when: ["no_vcs"]` outside a Git repository, `hide_when: ["zero"]` on a zero-valued cost or count, or `hide_when: ["idle"]` while `agent_state` is `"IDLE"`
- **THEN** the widget evaluates to hidden and emits no visible spans

#### Scenario: Evaluating merge target hiding
- **WHEN** a widget specifies `hide_when: ["merge_target_hidden"]` and its merge neighbor was hidden
- **THEN** the widget evaluator suppresses the widget cleanly without leaving orphaned separators or empty spans

### Requirement: Canonical mock state scenarios for live TUI previews
The widget system SHALL provide five deterministic built-in mock state scenarios (`idle`, `working`, `tool_confirm`, `high_context`, `error`) supplying complete `RenderContext` snapshots (stdin payload, transcript start, Git metadata, and memory metrics) so every widget renders realistic previews without external I/O.

#### Scenario: Switching mock scenarios updates widget previews deterministically
- **WHEN** a caller renders widgets across `idle`, `working`, `tool_confirm`, `high_context`, and `error` mock scenarios
- **THEN** each scenario produces distinct, realistic outputs reflecting its state (including pending tool confirmation, elevated context usage, active subagents, multi-bucket quota, and error state) with zero filesystem or subprocess access

### Requirement: Additive 33-widget canonical v1 catalog
The widget system SHALL implement and register all 33 canonical v1 widgets—preserving all 22 existing `widget_ids::ALL` entries and adding 11 standalone high-frequency widgets (`subagents`, `tasks`, `cycle_mode`, `sandbox`, `vim_mode`, `conversation_title`, `account`, `cli_version`, `git_branch`, `git_changes`, `custom_symbol`)—grouped across architectural domains.

#### Scenario: Default registry covers all canonical widget IDs and built-in presets
- **WHEN** the default widget registry is initialized and evaluated against every canonical ID in `widget_ids::ALL` and every widget referenced by the six built-in presets
- **THEN** every widget resolves to a registered implementation and renders safely across all five mock scenarios and an empty `RenderContext`

### Requirement: Agent runtime, modes, session, and environment widgets
The widget system SHALL provide built-in widgets for agent execution (`agent_state`, `tool_confirmation`, `activity`, `subagents`, `tasks`), control modes (`modes`, `cycle_mode`, `sandbox`, `vim_mode`), session and identity (`conversation_title`, `account`, `cli_version`, `session_info`, `session_clock`), and workspace/host environment (`cwd`, `terminal_width`, `memory`).

#### Scenario: Formatting working directory and session clock across options
- **WHEN** `cwd` is rendered with `tilde`, `fish`, `basename`, `segments`, or `project_relative` style options and `session_clock` is rendered against an available `TranscriptStart`
- **THEN** `cwd` formats the active path accurately without panicking on non-UTF-8-edge or root paths and `session_clock` formats elapsed session duration deterministically from `now_epoch_ms`

#### Scenario: Standalone mode and session widgets degrade cleanly when inactive
- **WHEN** `vim_mode` renders with Vim disabled or `conversation_title` renders when `conversation_title` is omitted
- **THEN** each widget reports its empty/default/no-data hide flags accurately and produces clean output or suppresses itself according to `hide_when`

### Requirement: Model telemetry, context occupancy, and budget widgets
The widget system SHALL provide built-in widgets for `model`, `context_window`, `context_bar`, `tokens`, `quota`, and `cost`, sharing unified `E6` number formatting (`precise`, `compact`, `whole` with configurable decimals) and dynamic quota bucket resolution (`active_model`, `lowest_remaining`, `specific`, `all`).

#### Scenario: Resolving dynamic quota buckets across selection modes
- **WHEN** `quota` renders a multi-bucket payload containing arbitrary model keys under `active_model`, `lowest_remaining`, `specific`, and `all` modes
- **THEN** `active_model` selects `payload.model.id` (falling back to lowest remaining non-disabled bucket), `lowest_remaining` selects the minimum remaining fraction deterministically, `specific` matches the configured bucket key, and `all` renders a bounded deterministic summary with optional reset timers

#### Scenario: Rendering context progress bar and numeric formatting consistently
- **WHEN** `context_bar`, `context_window`, `tokens`, and `cost` render with configured `NumberFormatConfig` and bar width/style options
- **THEN** numeric values respect `precise`/`compact`/`whole` precision and `context_bar` renders an accurate proportional bar with threshold severity hints

### Requirement: Git VCS and layout composition widgets
The widget system SHALL provide Git widgets (`git_status`, `git_branch`, `git_changes`, `git_worktree`, `git_remote`) integrated with lazy `DataDemand` (including `git_remote` demand when `git_status` enables hyperlinks) alongside layout and composition widgets (`custom_text`, `custom_symbol`, `separator`, `flex_spacer`, `link`).

#### Scenario: Lazy demand and non-Git hiding across Git widgets
- **WHEN** `git_branch`, `git_changes`, `git_status`, `git_worktree`, or `git_remote` is configured with `NoVcs` hiding and `RenderContext.git` is `None`
- **THEN** each Git widget reports `no_vcs` and hides cleanly, while demand computation accurately requests only the required `git_core`, `git_diff_stats`, `git_worktree`, and `git_remote` collectors

#### Scenario: Rendering layout primitives and clickable links
- **WHEN** `custom_text`, `custom_symbol`, `separator`, `flex_spacer`, and `link` are evaluated
- **THEN** `flex_spacer` marks itself as an expanding layout element for Wave 6, `separator` and `custom_text`/`custom_symbol` emit their configured glyphs/text, and `link` attaches its sanitized target URL to its visible label span

### Requirement: Wave 5 architectural four-phase decomposition
The Wave 5 investigation SHALL decompose its implementation into four atomic OpenSpec phase changes named `wave-5-phase-<number>-<phase-title>` grouped by architectural domain: core contract/registry/mocks, agent/session/environment widgets, model/context/budget widgets, and Git/layout composition widgets.

#### Scenario: Reviewing scaffolded Wave 5 phase handoffs
- **WHEN** a developer inspects active OpenSpec changes after Wave 5 investigation completes
- **THEN** `wave-5-phase-1-widget-contract-registry-and-mocks`, `wave-5-phase-2-agent-session-and-env-widgets`, `wave-5-phase-3-model-context-and-budget-widgets`, and `wave-5-phase-4-git-and-layout-composition-widgets` exist as proposal-only handoff changes linked to `wave-5-widget-system`

### Requirement: Widget label capability metadata, default_label hook, and shared resolution helpers
`WidgetCapabilities` SHALL expose a `supports_label` boolean flag (defaulting to `false` in `WidgetCapabilities::NONE`), `Widget` SHALL provide a `default_label(&self, instance: &WidgetInstance) -> &'static str` method defaulting to `""`, and the widget contract SHALL provide shared `resolve_widget_label` and `push_label_prefix` helpers enforcing `supports_label` gating, raw-mode suppression, deterministic precedence, and ASCII control-character sanitization.

#### Scenario: Resolving label precedence and explicit empty-string hiding
- **WHEN** a label-capable widget with `default_label == "ctx"` is evaluated via `resolve_widget_label` with `instance.label = Some("C")`, with `instance.label = Some("")` alongside `options.label = "old"`, with `instance.label = None` and `options.label = "old"`, with `instance.label = None` and `options.label = ""`, with non-string `options.label`, and with both unset
- **THEN** `resolve_widget_label` returns `Some("C")`, `None`, `Some("old")`, `None`, `Some("ctx")`, and `Some("ctx")` respectively, and `push_label_prefix` emits `SpanRole::Label` followed by a single `" "` `SpanRole::Normal` spacer whenever a label resolves

#### Scenario: Suppressing decorative labels under raw mode or unsupported capability
- **WHEN** `resolve_widget_label` or `push_label_prefix` is called with `effective_raw(instance, globals) == true` (via `instance.raw = Some(true)` or `globals.minimalist = true` without `instance.raw = Some(false)`) or on a widget whose `capabilities.supports_label` is `false`
- **THEN** `resolve_widget_label` returns `None` and `push_label_prefix` appends no spans

#### Scenario: Sanitizing control characters and blank labels
- **WHEN** a label-capable widget resolves a custom label containing ASCII control or ANSI escape bytes (such as `"\x1b[31mGPU\x07\n"`), surrounding whitespace (`"  mem  "`), or only whitespace/control bytes (`" \x1b\t\n "`)
- **THEN** control bytes are stripped and whitespace trimmed (`Some("[31mGPU")`, `Some("mem")`), while whitespace-only or control-only inputs resolve to `None` without falling back to `options.label` or `default_label`

#### Scenario: Supporting dynamic instance-aware defaults on custom widgets
- **WHEN** a registered custom v2 widget overrides `default_label(&self, instance)` based on `instance.options` and sets `capabilities.supports_label = true`
- **THEN** `default_label` and `resolve_widget_label` reflect the instance's option-driven default dynamically and honor `instance.label` overrides and `raw` suppression identically to built-in widgets

### Requirement: Built-in catalog label capability classification and shared prefix resolution
All 33 built-in widgets SHALL classify `WidgetCapabilities.supports_label` deterministically—`true` on the 27 data widgets and `false` on the 6 content/layout widgets (`tool_confirmation`, `link`, `custom_text`, `custom_symbol`, `separator`, `flex_spacer`)—and every label-capable data widget SHALL emit its prefix label solely through the shared label helper.

#### Scenario: Auditing supports_label classification across all 33 built-in widgets
- **WHEN** the default widget registry is queried across all 33 canonical widget IDs
- **THEN** exactly 27 data widgets report `capabilities.supports_label == true` and exactly 6 content/layout widgets (`tool_confirmation`, `link`, `custom_text`, `custom_symbol`, `separator`, `flex_spacer`) report `capabilities.supports_label == false`

#### Scenario: Custom labels, explicit hiding, legacy fallback, and raw suppression across data widgets
- **WHEN** any of the 27 label-capable built-in widgets renders with a custom `WidgetInstance.label`, with `WidgetInstance.label = Some("")`, with legacy `options.label`, and with `raw = true`
- **THEN** custom `WidgetInstance.label` emits a sanitized `SpanRole::Label` prefix plus `" "` spacer, `Some("")` suppresses the prefix label without enabling raw mode, legacy `options.label` acts as fallback when `instance.label` is `None`, and `raw = true` suppresses the prefix label

### Requirement: Non-empty and mode-aware default labels across the built-in catalog
Built-in widgets with concise default prefixes SHALL report them via `Widget::default_label`—`context_window` (`"ctx"`), `memory` (`"RAM"`), `subagents` (`"sub"`), `git_worktree` (`"wt"`), and mode-aware `tokens` (`"tok"`, `"in"`, `"out"`, `"cached"`, or `""` in `split` mode)—while all other data widgets default to `""`.

#### Scenario: Rendering default, renamed, and hidden labels on non-empty-default widgets
- **WHEN** `context_window`, `memory`, `subagents`, and `git_worktree` render with default configuration, with a custom `WidgetInstance.label`, and with `WidgetInstance.label = Some("")`
- **THEN** default configuration emits `"ctx "`, `"RAM "`, `"sub "`, and `"wt "` (retaining `" left"` on `context_window` remaining mode when not raw), custom `label` replaces the default prefix, and `Some("")` omits the prefix while preserving icons and normal formatting

#### Scenario: Rendering mode-aware tokens default labels and split-mode inner tokens
- **WHEN** `tokens` renders across `total`, `input`, `output`, `cached`, and `split` modes with default configuration, with `WidgetInstance.label = Some("T")`, with `WidgetInstance.label = Some("")`, and with `raw = true`
- **THEN** `default_label` returns `"tok"`, `"in"`, `"out"`, `"cached"`, and `""` respectively, custom `label` prefixes all five modes (including outer `"T "` before `in:`/`out:` in `split` mode), `Some("")` hides the outer prefix without removing `split` inner `in:`/`out:` labels, and `raw = true` suppresses both outer prefix and `split` inner labels

### Requirement: Legacy options.label retirement and special-case data/content widget semantics
`context_window` and `session_clock` SHALL retire `options.label` from their static `OptionDescriptor` lists while retaining runtime fallback to `instance.options["label"]`, `cli_version` SHALL default to no product prefix with explicit labels overriding `show_product`, `quota` SHALL honor explicit labels in Wave 1 without breaking Wave 5 defaults, and `tool_confirmation` and `link` SHALL preserve `options.label` as primary `OutputSpan::value` content.

#### Scenario: Retiring duplicate options.label descriptors while preserving runtime fallback
- **WHEN** `context_window` and `session_clock` descriptors are inspected and instances configured only with legacy `options.label` are rendered
- **THEN** neither descriptor publishes an option with key `"label"`, while runtime rendering still honors legacy `options.label` whenever `WidgetInstance.label` is `None`

#### Scenario: Precedence between cli_version explicit label and opt-in show_product
- **WHEN** `cli_version` renders with default options, with `show_product = true` and `label = None`, with `show_product = true` and `label = Some("agy")`, and with `show_product = true` and `label = Some("")`
- **THEN** default renders `v<version>` without `payload.product`, `show_product = true` with `label = None` prepends `<product> `, `label = Some("agy")` renders `agy v<version>` without `<product>`, and `label = Some("")` renders `v<version>` without `<product>`

#### Scenario: Interim Wave 1 quota label override and preserved Wave 5 defaults
- **WHEN** `quota` renders with `label = None` versus with an explicit `WidgetInstance.label` (such as `Some("5h")`) on single-bucket rendering including `active_model` fallback
- **THEN** `label = None` preserves Wave 5 bucket rendering verbatim, whereas an explicit `WidgetInstance.label` emits the resolved prefix label via the shared helper and suppresses the auto fallback raw bucket key on single-bucket rendering

#### Scenario: Preserving tool_confirmation and link primary content text under raw mode
- **WHEN** `tool_confirmation` and `link` render with `options.label` configured alongside `WidgetInstance.label = Some("IGNORED")` and `raw = true`
- **THEN** `WidgetInstance.label` is ignored (`supports_label == false`), and `options.label` renders as primary `OutputSpan::value` content even when `raw = true`

### Requirement: Configurable display label capability and mode-aware defaults
The widget contract SHALL allow each widget to declare label support via capability metadata and compute an instance-aware default display label, with built-in data widgets resolving `instance.label`, legacy `options.label`, and the default label uniformly via a shared helper that suppresses decorative labels in raw mode.

#### Scenario: Resolving default and overridden labels across built-in and custom widgets
- **WHEN** a label-capable built-in or custom widget renders with default configuration, a custom `WidgetInstance.label`, an explicit `WidgetInstance.label = Some("")`, or `raw = true`
- **THEN** default configuration uses `Widget::default_label(instance)`, custom `label` overrides it, `Some("")` hides the label while preserving icons and normal formatting, and `raw = true` suppresses the decorative label span

### Requirement: Canonical default Nerd Font widget icons with explicit suppression and enriched presets
`Widget` SHALL provide `default_nerd_icon` (default `None`) and `RenderEvalOptions` SHALL carry `nerd_font: bool` (default `false`); built-in widgets SHALL return BMP PUA icons across the 28 icon-bearing widgets, `push_icon_prefix` SHALL treat `options.icon = ""` as explicit suppression and omitted `options.icon` as fallback when active and non-raw, `render_title` SHALL pin `nerd_font: false`, and `ICON_OPTION` SHALL add BMP Nerd Font presets.

#### Scenario: Auditing default_nerd_icon coverage and 1-cell BMP width across all 33 built-in widgets
- **WHEN** the default widget registry is queried across all 33 canonical widget IDs
- **THEN** exactly 28 icon-bearing widgets return a non-empty BMP PUA (`U+E000..=U+F8FF`) glyph measuring display width `1`, and `context_bar`, `custom_text`, `custom_symbol`, `separator`, and `flex_spacer` return `None`

#### Scenario: Enforcing options.icon precedence, explicit empty suppression, agent_state indicator dedup, and title safeguard
- **WHEN** an icon-bearing widget (including `agent_state` and `cwd`) renders with `eval.nerd_font = true` under omitted `options.icon`, `options.icon = ""`, `options.icon = "*"`, `raw = true`, and via `render_title`
- **THEN** omitted `options.icon` emits `default_nerd_icon` (and suppresses `agent_state`'s ASCII indicator unless `options.show_indicator` is set), `options.icon = ""` emits no icon, `options.icon = "*"` emits `"*"`, `raw = true` suppresses all icons, and `render_title` does not emit automatic Nerd Font icons
