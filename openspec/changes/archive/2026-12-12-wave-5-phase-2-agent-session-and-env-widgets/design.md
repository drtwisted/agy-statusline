# Design

## Context

See `proposal.md`, parent wave `openspec/changes/wave-5-widget-system/design.md`, and archived Phase 1 `src/widgets/{contract,options,hide,format,registry,mocks}.rs`. Phase 2 implements the first 17 built-in widgets grouped into 4 cohesive domain submodules under `src/widgets/catalog/`.

## Goals / Non-Goals

**Goals:**
- Implement all 17 runtime, modes, session/clock, and workspace/host widgets against Phase 1's `Widget` trait, `OptionBag`, `HideSignals`, `should_hide`, and `format` helpers.
- Support the `"icon"` `OptionDescriptor` (`ICON_OPTION`) on widgets used by Wave 2's `nerd-font` preset (`agent_state`, `tool_confirmation`, `cwd`, `session_clock`, plus optional icons on sibling widgets) so Wave 2 presets work out of the box.
- Wire `WidgetRegistry::with_builtins()` in `src/widgets/registry.rs` to call `catalog::register_builtins(&mut registry)`.

**Non-Goals:**
- Implementing Phase 3 (`model`, `context_window`, `context_bar`, `tokens`, `quota`, `cost`) or Phase 4 (`git_*`, `custom_*`, `separator`, `flex_spacer`, `link`) widgets.

## Decisions

### Module Organization (`src/widgets/catalog/`)
1. `src/widgets/catalog/agent.rs` (`WidgetCategory::AgentRuntime`):
   - `agent_state`: reads `payload.agent_state` (default `"IDLE"` if omitted with `no_data = true`); maps states (`IDLE` -> `Normal`, `WORKING` / `THINKING` -> `Info`, `TOOL_USE` -> `Info`, `TOOL_CONFIRM` / `tool_confirmation_pending == true` -> `Warning`, `ERROR` -> `Critical`); supports `icon` (`Glyph`), `show_indicator` (`Bool`, default `true`, ASCII indicator `*` / `>` / `!` / `x`), `uppercase` (`Bool`, default `true`), `show_tool` (`Bool`, default `false` to show `agent.current_tool` when active).
   - `tool_confirmation`: reads `payload.tool_confirmation_pending == Some(true)`; when `false`/omitted sets `is_default_value = true`, `is_empty = true` (returns `Visible` only if not hidden, e.g., `"OK"` or hidden when `DefaultValue`/`Empty`); when `true`, renders `Warning` severity alert (`"CONFIRM"` + optional `agent.current_tool`), supports `icon`, `label` (`Text`), `show_tool` (`Bool`, default `true`).
   - `activity`: compact summary of active agent (`agent.name`, `agent.current_tool`), active/total `subagents`, `task_count`, `artifact_count`, `pending_input_count`; options `parts` (`MultiSelect`: `agent`, `subagents`, `tasks`, `artifacts`, `pending`), `icon`. Reports `is_zero` when all selected counts are 0 and no non-default agent/tool active, `is_empty` when nothing to display.
   - `subagents`: standalone subagent counter; options `mode` (`Enum`: `active_total | total | active | roles`), `icon`. Reports `is_zero` when relevant count is 0, `is_empty` when `payload.subagents.is_empty()`.
   - `tasks`: standalone task/artifact/pending counter; options `show_artifacts` (`Bool`, default `false`), `show_pending` (`Bool`, default `true`), `icon`. Reports `is_zero` when displayed counts are all 0, `no_data` when `task_count` (and enabled fields) are `None`.
2. `src/widgets/catalog/modes.rs` (`WidgetCategory::ModesControl`):
   - `modes`: combined mode pill (`cycle_mode`, `sandbox`, `vim`); options `parts` (`MultiSelect`: `cycle_mode`, `sandbox`, `vim`), `hide_default_cycle` (`Bool`, default `false`), `icon`. Reports `is_empty` when no active mode parts render.
   - `cycle_mode`: standalone `payload.cycle_mode`; options `uppercase` (`Bool`, default `false`), `icon`. Reports `no_data`/`is_empty` when omitted/blank, `is_default_value` when `"auto"` (case-insensitive).
   - `sandbox`: standalone `payload.sandbox`; options `short` (`Bool`, default `true` e.g. `workspace-write` -> `ws-write` or `rw`, `read-only` -> `ro`), `icon`. Reports `no_data`/`is_empty` when omitted/blank, `is_default_value` when `"workspace-write"`.
   - `vim_mode`: standalone `payload.vim`; active only when `vim.enabled == Some(true)` (otherwise `is_default_value = true`, `is_empty = true`, `no_data = vim.is_none()`); options `short` (`Bool`, default `false`, e.g. `NORMAL` -> `N`, `INSERT` -> `I`), `icon`.
3. `src/widgets/catalog/session.rs` (`WidgetCategory::SessionIdentity`):
   - `conversation_title`: reads `payload.conversation_title`; options `max_chars` (`Int`, default `40`, `4..=120`), `icon`. Truncates cleanly on Unicode scalar/grapheme boundaries with `"..."` when exceeding `max_chars`. Reports `no_data`/`is_empty` when absent/blank.
   - `account`: reads `payload.email` and `payload.plan_tier`; options `display` (`Enum`: `both | email | plan | username`, default `both`), `icon`. Reports `no_data`/`is_empty` when requested fields are absent.
   - `cli_version`: reads `payload.version` and `payload.product`; options `show_product` (`Bool`, default `false`), `prefix` (`Text`, default `"v"`), `icon`. Reports `no_data`/`is_empty` when `version` absent.
   - `session_info`: selector over session metadata (`field` `Enum`: `session_id | conversation_id | conversation_title | email | plan_tier | version | combined`, default `session_id`), `id_chars` (`Int`, default `12`, `4..=64`), `icon`.
   - `session_clock`: demands `DataDemand { transcript_start: true, .. }`; computes elapsed seconds from `TranscriptStart::Available { created_at_epoch_ms, .. }` via `ctx.now_epoch_ms.saturating_sub(created_at_epoch_ms) / 1000` and formats via `format_duration_secs`; options `icon`, `label` (`Text`). Reports `no_data = true` on `Pending`/`Invalid`, `is_zero = true` when elapsed == 0.
4. `src/widgets/catalog/env.rs` (`WidgetCategory::WorkspaceHost`):
   - `cwd`: reads `effective_cwd()` or `workspace.project_dir` based on `source` (`Enum`: `current | project`, default `current`); `style` (`Enum`: `tilde | fish | basename | segments | project_relative`, default `tilde`); `max_segments` (`Int`, default `3`, `1..=8`); `icon`. Uses `eval.home_dir` (falling back to `HOME`/`USERPROFILE` env vars) for `~` substitution and normalizes `\`/`/` safely for cross-platform path formatting. Reports `no_data`/`is_empty` when no path is available.
   - `terminal_width`: reads `payload.terminal_width`; options `show_unit` (`Bool`, default `true` -> `120c` or `120 cols`), `icon`. Reports `no_data = true` when omitted, `is_zero = true` when `0`.
   - `memory`: demands `DataDemand { memory: true, .. }`; reads `ctx.memory`; options `format` (`Enum`: `used_total | used | percent | used_percent`, default `used_total`), `warn_percent` (`Int`, default `75`, `1..=100`), `critical_percent` (`Int`, default `90`, `1..=100`), `icon`. Formats bytes via `format_bytes_iec` and percentages via `format_percent` respecting `effective_number_format`. Reports `no_data = true` when `ctx.memory.is_none()`.
5. `src/widgets/catalog/mod.rs`: exports submodules and exposes `pub(crate) fn register_builtins(registry: &mut WidgetRegistry)` invoked by `WidgetRegistry::with_builtins()`.

### Shared Helper Conventions
- All widgets respect `effective_raw(instance, globals)`: when `true`, omit decorative `SpanRole::Icon` and `SpanRole::Label` spans and emit only core value spans.
- All widgets check `should_hide(&instance.hide_when, &signals, eval)` before returning `WidgetOutput::Visible(...)` (returning `WidgetOutput::Hidden` when hidden or when required backing data is unavailable and no fallback text applies).
- Never emit raw ASCII control chars or ANSI escape sequences in any span.

## Risks / Trade-offs

- **Cross-platform `cwd` tests depending on host `HOME` env var** -> Mitigated by using `RenderEvalOptions::home_dir` in tests so `tilde`, `fish`, and `project_relative` paths test deterministically on any OS without mutating process env vars.
- **Unicode-safe truncation in `conversation_title`** -> Mitigated by using `unicode_segmentation::UnicodeSegmentation::graphemes` (already in `Cargo.toml`) so multi-byte characters and emoji never panic or split mid-grapheme.
