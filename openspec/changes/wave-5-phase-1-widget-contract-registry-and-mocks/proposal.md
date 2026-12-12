# Proposal

## Why

Every built-in widget across Wave 5, the Wave 6 layout/rendering engine, and the Wave 8 live workbench TUI depends on a single, escape-free widget contract, declarative option schema, centralized `E7` hiding evaluator, shared `E6` formatting helpers, extensible registry, and deterministic mock state scenarios.

## What Changes

- **Core Widget Contract & Output (`src/widgets/contract.rs`):**
  - Define the `Widget` trait (`descriptor`, `demand`, `render`), `WidgetCategory`, `WidgetDescriptor`, `RenderEvalOptions` (including `merge_target_hidden`), `WidgetOutput` (`Hidden`, `FlexSpacer`, `Visible(RenderedSegment)`), `OutputSpan` (`text`, `SpanRole`, optional style hints, optional sanitized `hyperlink`), `Severity`, and `plain_text()` helpers with zero raw ANSI/OSC 8 bytes.
- **Declarative Option Metadata & Tolerant Parsing (`src/widgets/options.rs`):**
  - Define `OptionDescriptor`, `OptionKind` (`Bool`, `Enum`, `MultiSelect`, `Int`, `Text`, `Glyph`, `Color`), `EnumVariant`, and a panic-free `OptionBag` reader over `WidgetInstance.options`.
- **Conditional Hiding (`src/widgets/hide.rs`) & Shared Formatting (`src/widgets/format.rs`):**
  - Implement `HideSignals` and unified evaluation of all 7 `HideCondition` variants (`E7`).
  - Implement shared `E6` formatting helpers (`NumberFormatConfig`: `precise`/`compact`/`whole` with decimals, currency, percentage, compact durations, and binary/SI memory sizes) plus URL sanitization for OSC 8 spans.
- **Extensible Registry (`src/widgets/registry.rs`) & Mock State Scenarios (`src/widgets/mocks.rs`):**
  - Implement `WidgetRegistry` with deterministic lookup, category filtering, keyword search, aggregate `DataDemand` resolution, and v2 custom widget registration.
  - Implement 5 deterministic `MockScenario` presets (`Idle`, `Working`, `ToolConfirm`, `HighContext`, `Error`) building complete `RenderContext` snapshots (payload + transcript start + Git info + memory) with zero I/O.
- **Additive Canonical IDs & Demand Wiring (`src/config/schema.rs`, `src/ingest/demand.rs`):**
  - Add the 11 new standalone canonical IDs (`subagents`, `tasks`, `cycle_mode`, `sandbox`, `vim_mode`, `conversation_title`, `account`, `cli_version`, `git_branch`, `git_changes`, `custom_symbol`) to `widget_ids::ALL` (33 total, preserving all 22 existing IDs).
  - Add `git_branch`, `git_changes`, and `git_status`/`git_branch` `hyperlink: true` (`git_remote`) demand rules in `DataDemand::from_config`.
- **Tests (`tests/widget_contract_and_mocks.rs` + unit tests):**
  - Verify option parsing fallbacks, `E7` hide evaluation, `E6` formatting, URL sanitization, v2 custom widget registration, all 5 mock scenarios, and backward compatibility of all Wave 2/3 tests.
- **Out of Scope:** Implementing concrete built-in catalog widgets (Phases 2–4) and ANSI/layout rendering (Wave 6).

## Capabilities

### New Capabilities
- `widget-contract-and-mocks`: Unified `Widget` trait, declarative option metadata schema, structured span/hyperlink output, `E7` hiding evaluator, shared `E6` formatting helpers, extensible `WidgetRegistry`, and 5 canonical mock state scenarios.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-5-widget-system/`.
- Depends on: Archived Waves 1–3 (`src/config/`, `src/ingest/`).
- Consumed by: `wave-5-phase-2-agent-session-and-env-widgets`, `wave-5-phase-3-model-context-and-budget-widgets`, `wave-5-phase-4-git-and-layout-composition-widgets`, Wave 6 (`src/render/`), and Wave 8 (`src/tui/`).
