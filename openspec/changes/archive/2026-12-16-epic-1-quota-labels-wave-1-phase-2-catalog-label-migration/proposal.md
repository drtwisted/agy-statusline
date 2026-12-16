# Proposal

## Why

Across the 33 built-in widgets, display prefixes are currently inconsistent: `memory`, `subagents`, `git_worktree`, and `tokens` hardcode non-configurable prefixes (`RAM `, `sub `, `wt `, `tok `, `in `, `out `, `cached `), only `context_window` and `session_clock` expose prefix `options.label`, and `cli_version` / `quota` can leak raw payload strings (`payload.product`, bucket keys). With Phase 1's shared label contract in place, every built-in widget must be audited and migrated consistently.

## What Changes

- Migrate all 33 built-in widgets across `src/widgets/catalog/{agent,budget,env,git,layout,model,modes,session}.rs`:
  - Set `supports_label: true` on the 27 data widgets and call the shared `push_label_prefix` helper so every data widget honors `WidgetInstance.label`, legacy `options.label`, explicit `Some("")` hiding, and `raw = true` suppression.
  - Implement `Widget::default_label` for non-empty defaults: `context_window` (`"ctx"`), `memory` (`"RAM"`), `subagents` (`"sub"`), `git_worktree` (`"wt"`), and mode-aware `tokens` (`"tok"`, `"in"`, `"out"`, `"cached"`, and `""` in `split` mode while keeping inner `in:`/`out:` sub-tokens unless `raw = true`).
  - Retire duplicate `options.label` entries from `CONTEXT_WINDOW_OPTIONS` and `SESSION_CLOCK_OPTIONS` while retaining runtime fallback to `instance.options["label"]`.
  - Keep `cli_version` default label `""` (never leaking raw `payload.product` by default) and let explicit `WidgetInstance.label` take precedence over opt-in `show_product`.
  - Wire `quota` to accept explicit `WidgetInstance.label` (with Wave 1 interim default `""` so existing Wave 5 quota tests stay green until Wave 2's window/family overhaul).
  - Keep `supports_label: false` on content/layout widgets (`tool_confirmation`, `link`, `custom_text`, `custom_symbol`, `separator`, `flex_spacer`), preserving `tool_confirmation` (`Alert Label`) and `link` (`Visible Label`) as primary `OutputSpan::value` content unaffected by `raw = true`.
- Add comprehensive unit and integration tests across `src/widgets/catalog/*.rs`, `tests/widgets_agent_session_env.rs`, `tests/widgets_model_budget.rs`, and `tests/widgets_git_layout_and_catalog.rs` covering all 33 widgets for default labels, custom overrides, explicit empty hiding, legacy `options.label` fallback, and raw mode.

## Capabilities

### New Capabilities
- None (delivers catalog adoption of Wave 1's `widget-configurable-labels` capability).

### Modified Capabilities
- `widget-system`: Standardize configurable prefix labels, mode-aware default labels, and content-widget boundaries across all 33 built-in widgets.

## Impact

- **Parent wave:** `openspec/changes/epic-1-quota-labels-wave-1-widget-labels/` (Decisions D-002, D-003, D-005)
- **Depends on:** `epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract`
- **Consumed by:** `epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override` and `epic-1-quota-labels-wave-2-quota-modes`
