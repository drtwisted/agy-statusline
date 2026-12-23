# Proposal

## Why

Two targeted functional bugs and feature gaps need resolution before the TUI visual overhaul begins:
1. GitHub [Issue #1](https://github.com/drtwisted/agy-statusline/issues/1) asks the `subagents` widget to surface `active, total, stale` counts where the active batch `total` stays pinned until `active` reaches zero and then sums into cumulative `stale` across refreshes.
2. Selecting `(none)` for `Icon` in the Property Inspector currently deletes `options["icon"]` instead of writing `""`, causing `push_icon_prefix` to fall back to the widget's default Nerd Font symbol instead of rendering nothing.

## What Changes

- **Per-Session `DiskCache` Subagent Rolling Tracker (Issue #1):**
  - Add a session-scoped subagent counter tracker backed by `DiskCache` (keyed by `conversation_id` / `session_id`) that preserves batch `total` while `active > 0` and folds `total` into cumulative `stale` once `active` drops to `0`, falling back deterministically to payload-only counts when no session/conversation ID is present.
  - Surface `active`, `total`, and `stale` counts on `RenderContext` and update `SubagentsWidget` (plus mock scenarios and fixtures) to render the rolling/stale counts and honor `hide_when` signals cleanly.
- **Three-State Widget `Icon` Editing Fix:**
  - Update `InspectorRow::OptionGlyph` (and `ICON_OPTION` handling) so `Icon` exposes three explicit states: `Default` (omits `options["icon"]`, allowing default Nerd Font glyph when enabled), `None` (stores `options["icon"] = ""`, suppressing all icon output), and `Custom` glyph preset or entered string.
  - Ensure Inspector display clearly differentiates `Default` (showing the effective Nerd Font glyph when active) from `None` (suppressing the icon), with full undo/redo and config save/reload round-trip coverage.
- **Handoff Output:** Tier 2 investigation will decompose this wave into atomic Tier 3 phase handoffs named `epic-3-ux-and-agents-wave-1-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `subagents-rolling-tracker`: Per-session `DiskCache` state machine tracking rolling batch `total` and cumulative `stale` subagent counts across statusline invocations with stateless fallback.

### Modified Capabilities
- `widgets-agent-session-and-env`: Extend `subagents` widget display modes, formatting, and `hide_when` behavior to incorporate rolling `total` and cumulative `stale` counts alongside `active`.
- `tui-gallery-inspector-and-interaction`: Distinguish `Default`, `None` (`""`), and `Custom` states for `Icon` in the Property Inspector so selecting `None` explicitly suppresses Nerd Font fallback glyphs.

## Impact

- **Parent Epic:** `openspec/changes/epic-3-ux-and-agents/`
- **Depends on:** None (first wave of `epic-3-ux-and-agents`; builds on existing `DiskCache` and `push_icon_prefix` contracts).
- **Consumed by:** `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui` (renders the 3-state `Icon` row and updated `subagents` mock preview inside the rounded Inspector & Live Preview).
- **Expected implementation areas (Tier 3):** `src/ingest/` (`cache.rs`, `context.rs`, `demand.rs`, `mod.rs`), `src/widgets/` (`catalog/agent.rs`, `catalog/mod.rs`, `options.rs`, `mocks.rs`), `src/tui/inspector.rs`, and corresponding unit/integration tests.
- **Open Questions to Investigate:**
  1. What exact display format should `subagents` use for `active`, `total`, and `stale` (e.g., `1/2 · 4`, `1/2 (4)`, or `1/2/4`), and should `stale == 0` omit the stale segment or show `0`?
  2. Should the new `active_total_stale` representation replace the default `mode` (`active_total`) or be added as the new default variant while keeping `active_total` selectable?
  3. How should the batch `total` update if new subagents spawn mid-batch (e.g., `max(batch_total, payload_len)` vs tracking unique subagent IDs seen in the current batch)?
  4. What `DiskCache` TTL and scope-key precedence (`conversation_id` -> `session_id`) should govern session tracker retention and stale-cache expiry?
  5. Should `Icon` cycling in the Inspector place `Default` and `None` as the first two presets in `OptionGlyph`, and should `Default` display the widget's actual default Nerd Font glyph inline (e.g., `Default (🚀)`) when Nerd Font is active?
