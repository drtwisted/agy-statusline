# Proposal

## Why

All configuration persistence, preset, widget, rendering, CLI, and TUI subsystems depend on a single, strongly typed, versioned `Config` data model. Defining the schema, canonical widget type IDs, styling/formatting enums, forward-compatible v2 extension slots, and zero-config defaults first establishes a pure, I/O-free foundation that every subsequent phase and wave compiles against.

## What Changes

- Implement the versioned `schemaVersion: 1` configuration schema in `src/config/schema.rs` and re-export its public API from `src/config/mod.rs`:
  - `Config`, `LineConfig`, `TitleConfig`, `GlobalConfig`, `WidgetInstance`, `ColorSpec` (Basic 16, 256-color, Truecolor RGB), `ColorLevel`, `MergeMode`, `PaddingSpec`, `NumberFormatConfig` (`Precise` / `Compact` / `Whole` + optional decimals), and `HideCondition` (`Zero`, `NoVcs`, `NoData`, `Empty`, `DefaultValue`, `Idle`, `MergeTargetHidden`).
  - Canonical v1 `widget_ids` string constants (`agent_state`, `tool_confirmation`, `model`, `context_window`, `context_bar`, `tokens`, `quota`, `cost`, `activity`, `modes`, `session_info`, `cwd`, `terminal_width`, `session_clock`, `git_status`, `git_worktree`, `git_remote`, `custom_text`, `separator`, `flex_spacer`, `link`, `memory`) so Wave 2 presets and Wave 5 widgets share one compile-time naming contract.
  - Lossless `#[serde(flatten)] extra: BTreeMap<String, serde_json::Value>` fields at top-level, line, title, globals, and widget levels plus free-form `WidgetInstance.options: BTreeMap<String, serde_json::Value>` for forward-compatible v2 extensions (`E4` gradients, `E8` powerline, `D4` custom commands, `C4` Git PR/CI, `B2`–`B5` transcript widgets).
  - Zero-config `Config::default()` returning the balanced ASCII/standard-Unicode-safe default status bar and window title configuration.
- Add unit tests in `src/config/schema.rs` (or `tests/config_schema.rs`) verifying serialization round-trips, defaults, color specs, hide conditions, and lossless preservation of unknown v2 fields.

## Capabilities

### New Capabilities
- `config-schema-and-defaults`: Versioned v1 configuration data model, canonical widget ID constants, zero-config default layout, and lossless forward-compatible JSON serialization.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-2-configuration-system/`.
- Depends on: Wave 1 (`wave-1-runtime-packaging-harness`, archived).
- Consumed by: `wave-2-phase-2-persistence-migrations-and-recovery`, `wave-2-phase-3-presets-and-import-export`, and Waves 5–8.
