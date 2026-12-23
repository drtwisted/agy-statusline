# Design

## Context

See `proposal.md` for motivation and parent Epic 3 context (`openspec/changes/epic-3-ux-and-agents/design.md`). This wave lands two tightly scoped, zero-UI-redesign improvements before Wave 2 transforms TUI chrome:
1. Per-session `DiskCache`-backed rolling `active/total/stale` subagent tracking (`src/ingest/` + `src/widgets/catalog/agent.rs` + `src/widgets/mocks.rs`) closing GitHub Issue #1.
2. Fixing the 3-state widget `Icon` bug in `src/tui/inspector.rs` so selecting `None` stores `options["icon"] = ""` instead of deleting the key and triggering `default_nerd_icon` fallback.

## Goals / Non-Goals

**Goals:**
- Persist rolling subagent batch totals and cumulative stale counts per `conversation_id` / `session_id` using `DiskCache`'s atomic envelope writes without slowing down configs that do not use the `subagents` widget.
- Upgrade `SubagentsWidget` to default to `active_total_stale` (`1/2`, `1/2 (4)`, `0/0 (4)`) while keeping `active_total`, `total`, `active`, and `roles` backwards-compatible.
- Fix `InspectorRow::OptionGlyph` for `icon` so `Default`, `None` (`""`), and `Custom` are cleanly separated in both state storage and UI display.

**Non-Goals:**
- Changing the visual border/pill styling of the Inspector or Live Preview dock (deferred to Wave 2).
- Surfacing `stale` counts inside the composite `activity` widget (deferred behind `RenderContext::subagents_tracker` extension seam).
- Modifying `push_icon_prefix` precedence (it already honors `Some("")` as explicit suppression and `None` as default Nerd Font fallback).

## Decisions

### 1. Parenthesized stale suffix (`active/total (stale)`) with `SpanRole::Paren` (D-001)
- **Decision:** Format `active_total_stale` as `<active>/<total>` followed (when `stale > 0`) by `" ("`, `<stale>` (muted/value), `")"` using `SpanRole::Paren` for parentheses (matching `ModelWidget` and `AgentStateWidget` patterns).
- **Rationale:** Automatically integrates with `dim_parens` / `ThemePalette::muted` so active/total stays primary while archived stale count stays scannable without visual noise.
- **Alternatives considered:**
  - *Slash triple (`1/2/4`)*: Harder to distinguish the archived counter from the live `active/total` ratio at a glance.
  - *Middle-dot split (`1/2 · 4`)*: Collides visually with ` · ` widget separators in several built-in layouts.

### 2. Zero-stale omission and `0/0 (stale)` archived state (D-002)
- **Decision:** When `stale == 0`, omit the parenthesized suffix (`1/2`). Once `stale > 0`, show `active/total (stale)` (`1/2 (4)` while a batch is active; `0/0 (4)` after active drops to zero). In `active_total_stale` mode, `relevant_count = total + stale` (or `active + total + stale`) so `hide_when: ["zero"]` / `["no_data"]` keeps `0/0 (4)` visible when archived subagents exist, while still hiding when `(0, 0, 0)` and `payload.subagents.is_empty()`.
- **Rationale:** Keeps single-batch sessions identical to `1/2` until archiving happens, and preserves the archived count on screen once all active workers finish.
- **Alternatives considered:**
  - *Always render `(0)`*: Adds noise to every session before any subagent completes.
  - *Render `4 stale` when `active == 0`*: Breaks positional consistency between active and idle states.

### 3. Default `active_total_stale` mode & 3-state Inspector `Icon` display (D-003)
- **Decision:**
  - Add `"active_total_stale"` as the first/default variant in `SUBAGENT_MODES` while retaining `"active_total"`, `"total"`, `"active"`, and `"roles"`.
  - Update `SubagentsWidget` mocks (`MockScenario::Working` and `MockScenario::HighContext`) to populate realistic `RenderContext.subagents_tracker` stale counts (e.g., `Working`: `active=1, total=2, stale=2`; `HighContext`: `active=2, total=3, stale=4`) so TUI previews showcase the feature immediately.
  - For `InspectorRow::OptionGlyph` when `key == "icon"`: treat the cycle as `[Default (omitted), None (""), <non-empty presets...>]`, displaying `Default (<glyph>)` when `options["icon"]` is omitted and the inspected widget has a `default_nerd_icon` with Nerd Font active (`Default` otherwise), `None` when `options["icon"] == Some("")`, and `<glyph>` otherwise.
- **Rationale:** Upgrades defaults out of the box without breaking explicit `mode: "active_total"` configs, and directly eliminates the Inspector `Icon` bug while letting users reset back to Nerd Font defaults cleanly.
- **Alternatives considered:**
  - *Keep `active_total` as default*: Forces every user to manually edit config to get GitHub Issue #1 behavior.
  - *Two-state `None`/`Custom` Icon*: Loses easy restoration of automatic Nerd Font defaults.

### 4. Per-session `DiskCache` rolling tracker state machine (D-004)
- **Decision:**
  - Add `pub subagents_tracker: bool` to `DataDemand` (set for `widget_ids::SUBAGENTS`, plus `SubagentsWidget::demand`) and `pub subagents_tracker: Option<SubagentsTrackerSnapshot>` (`active: usize, total: usize, stale: usize`) to `RenderContext`.
  - Add `subagents_tracker_ttl_ms: u64` (`86_400_000`, 24h) to `CachePolicy` and a pure `SubagentsTrackerState` (`batch_total: usize`, `batch_ids: BTreeSet<String>`, `stale: usize`) persisted under collector ID `"subagents_tracker"` scoped by `non_blank(conversation_id).or(non_blank(session_id))`.
  - Pure transition function `advance(prev: Option<SubagentsTrackerState>, payload: &[SubagentPayload]) -> (SubagentsTrackerState, SubagentsTrackerSnapshot)`:
    1. Count `active` via shared `is_subagent_active(sub)` helper.
    2. If `active > 0`: insert each non-blank `sub.id` into `batch_ids`; set `batch_total = batch_total.max(batch_ids.len()).max(payload.len())`; emit `(active, batch_total, stale)`.
    3. If `active == 0`: if `batch_total > 0`, `stale = stale.saturating_add(batch_total)` and `batch_total = 0`, `batch_ids.clear()`; else if `batch_total == 0 && !payload.is_empty()`, fold `payload.len()`? Wait: handle carefully! If a brand-new session starts directly with 0 active and 2 already-`IDLE`/`DONE` entries in `payload.subagents` (e.g., first render after completion), fold `payload.len()` once by tracking `archived_ids: BTreeSet<String>` (or only when `prev` is `None` / unseen IDs) so repeated invocations with the same 2 `IDLE` entries stay idempotent at `stale = 2` and never double-count!
    4. Write updated state back to `DiskCache` only when `!options.read_only_cache` and a session scope key exists.
- **Rationale:** Tracking `batch_ids` + `archived_ids` (bounded/deduplicated per session) guarantees exact counting even when subagents appear/disappear mid-batch OR remain in `stdin.subagents` in `"DONE"`/`"IDLE"` state across multiple consecutive refreshes!
- **Alternatives considered:**
  - *Simple counter without ID deduplication*: Would double-count if Antigravity CLI keeps completed `"DONE"` subagents in `stdin.subagents` on subsequent ticks.

### 5. Atomic Phase Decomposition (D-005)
Wave 1 decomposes into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix (`epic-3-ux-and-agents-wave-1`):

| Phase | Change Name | Scope & Ownership | Verification |
|---|---|---|---|
| **Phase 1** | `epic-3-ux-and-agents-wave-1-phase-1-subagents-session-tracker` | `src/ingest/demand.rs`, `src/ingest/cache.rs`, `src/ingest/context.rs`, `src/ingest/mod.rs`, shared `is_subagent_active` helper, pure `SubagentsTrackerState` state machine + `tests/ingest_*.rs` | `cargo test` covering multi-batch transitions, mid-batch spawns, repeated idle idempotence, `read_only_cache`, no-session fallback, TTL/corrupt recovery |
| **Phase 2** | `epic-3-ux-and-agents-wave-1-phase-2-subagents-widget-and-mocks` | `src/widgets/catalog/agent.rs` (`active_total_stale` default mode, `SpanRole::Paren` formatting, hide signals), `src/widgets/mocks.rs`, `tests/widgets_agent_session_env.rs`, `tests/widgets_git_layout_and_catalog.rs` | `cargo test` covering all 5 `subagents` modes, `dim_parens`, `hide_when` with stale counts, and updated mock scenarios |
| **Phase 3** | `epic-3-ux-and-agents-wave-1-phase-3-inspector-three-state-icon` | `src/tui/inspector.rs` (3-state `Default` / `None` / `Custom` `OptionGlyph` handling for `"icon"`, `Default (<glyph>)` label rendering, text capture empty-string preservation for `"icon"`), `tests/tui_gallery_inspector_and_interaction.rs`, `tests/tui_e2e_workbench.rs` | `cargo test` covering cycling `Default -> None -> Custom -> Default`, Nerd Font suppression when `None`, undo/redo, and save/reload round-trip |

## Risks / Trade-offs

- **Antigravity CLI keeping `"DONE"` subagents in `stdin.subagents` on subsequent refreshes** -> Mitigated by `archived_ids` deduplication in `SubagentsTrackerState`: once a batch folds into `stale`, its seen IDs move into `archived_ids` so subsequent ticks containing those same inactive entries remain strictly idempotent (`stale` does not increment again), while a fresh subagent ID starting active begins a new batch cleanly.
- **Existing tests expecting `subagents` default output `1/2` in `Working` / `HighContext` mocks** -> Phase 2 audits and updates mock expectations (`Working` / `HighContext` snapshots or assertions) cleanly alongside explicit unit tests for both `active_total_stale` and legacy `active_total`.
- **Non-icon `OptionGlyph` widgets (if any exist or are added later)** -> Phase 3 scopes the `Default` vs `None` (`""`) 3-state semantics explicitly to `key == "icon"` (or any `OptionGlyph` whose `default == OptionDefault::None` on a widget with `default_nerd_icon`), ensuring custom glyph options with other defaults remain unaffected.
