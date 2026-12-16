# Proposal

## Why

Across the 33 built-in widgets, display labels are currently inconsistent: only 4 widgets expose an ad-hoc `options.label`, several hardcode non-configurable strings (`RAM `, `sub `, `wt `, `tok `, `in:`, `out:`, ` left`, `c`), and others leak raw payload identifiers (`payload.product`, `quota` bucket keys). Additionally, clearing an `OptionText` field in the TUI Inspector currently deletes the key from `instance.options`, making it impossible to clear a non-empty default label from the UI.

## What Changes

- Investigate and specify the universal `WidgetInstance.label` schema field (`Option<String>`, serialized whenever `Some`, including `Some("")`) and shared label resolution contract (`instance.label` -> legacy `instance.options["label"]` -> widget short human default, suppressed under effective `raw = true`).
- Investigate and fix TUI Inspector Common Styling & text-capture empty-string persistence (`src/tui/inspector.rs`) so clearing a text/label field with a non-empty default stores `""` explicitly and resetting to default removes the override cleanly.
- Audit all 33 built-in widgets in `src/widgets/catalog/` to remove raw payload field leaks (such as `cli_version` printing raw `payload.product`) and replace hardcoded non-configurable labels with configurable short human defaults.
- **Handoff Output:** Atomic Tier 3 Phase implementation changes named `epic-1-quota-labels-wave-1-phase-<P>-<phase-slug>` (e.g., schema/contract & inspector fix, then catalog-wide widget label migration & tests).

## Capabilities

### New Capabilities
- `widget-configurable-labels`: Universal `WidgetInstance.label` configuration, precedence/fallback rules, explicit empty-string hiding, TUI Inspector Common Styling label editing and empty-string persistence, and catalog-wide configurable default labels without raw payload field leaks.

### Modified Capabilities
- `config-schema-and-defaults`: Add optional `label` field to `WidgetInstance` while preserving `schemaVersion: 1` backward compatibility.
- `widget-system`: Standardize configurable default label declaration and resolution across built-in and v2 widgets.
- `tui-gallery-inspector-and-interaction`: Expose common `label` control in Inspector Common Styling and persist explicit empty strings when clearing text fields with non-empty defaults.

## Impact

- **Parent epic:** `openspec/changes/epic-1-quota-labels/`
- **Depends on:** `epic-1-quota-labels` (Decisions D-001, D-002)
- **Consumed by:** `epic-1-quota-labels-wave-2-quota-modes` (consumes the shared label contract and TUI Inspector empty-string behavior for `quota` window defaults `"5h"` / `"7d"` / `"quota"`)
- **Open Questions to Investigate:**
  1. What is the exact default label for each of the 33 built-in widgets (including how `tokens` split mode handles inner `in:`/`out:` sub-tokens alongside an outer label, and how `tool_confirmation`, `link`, and `custom_text` interact with `WidgetInstance.label`)?
  2. Should `WidgetDescriptor` carry a static `default_label: &'static str`, or should widgets supply dynamic/mode-aware defaults (needed by `quota` in Wave 2 for `"5h"` vs `"7d"`) via a shared helper or trait method?
  3. What is the cleanest TUI Inspector interaction for distinguishing "clear label to empty (`Some(\"\")`, hides default)" from "reset label to widget default (`None`)"?
  4. Should `options.label` remain visible in the Inspector for widgets that previously declared it (`context_window`, `session_clock`, `tool_confirmation`, `link`), or be retired from per-widget options in favor of the single Common Styling `label` row while keeping runtime deserialization fallback?
