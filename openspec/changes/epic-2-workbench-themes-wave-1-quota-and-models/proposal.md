# Proposal

## Why

Side-by-side `5h` and `weekly` `quota` widgets can currently both render the weekly quota when an installed `agy` hook binary is stale relative to the TUI build or when quota payload keys omit hyphenated `-5h`/`-weekly` suffixes (causing `has_windowed` to fall back to unfiltered `lowest_remaining`), while `ModelWidget` can double-print `(<effort>)` on live Antigravity display names and user-facing `MockScenario` examples still display Anthropic Claude and legacy Gemini 2.5 models instead of Google's **Gemini Neon**, **Gemini Carbon**, and **Gemini Helium**. Landing these fixes first ensures every downstream theme and TUI snapshot in Epic 2 renders accurate quota windows and current Google models.

## What Changes

- Investigate and specify Wave 1 of `epic-2-workbench-themes` covering multi-instance `quota` isolation, `ModelWidget` effort deduplication, Google **Gemini Neon / Carbon / Helium** mock and snapshot migration, stale hook binary diagnostics, and TUI Inspector multi-instance duplication UX:
  - Broaden `QuotaWidget` window token matching (`-5h`, `_5h`, `-5hr`, bare `5h`; `-weekly`, `_weekly`, `-7d`, `_7d`, bare `weekly`/`7d`, plus optional bucket metadata) and guard `window: "5h"` against selecting buckets with `reset_in_seconds > 18_000`.
  - Recognize `"neon"`, `"carbon"`, `"helium"`, and `"hydrogen"` as Gemini-family models in `QuotaWidget` active-model family matching, and suppress duplicate trailing `(<effort>)` suffixes in `ModelWidget` when `display_name`/`id` already embeds the matching effort tag.
  - Migrate all five `MockScenario` builders (`Idle`, `Working`, `ToolConfirm`, `HighContext`, `Error`), user-facing preview examples, and affected golden snapshots to Google **Gemini Neon**, **Gemini Carbon**, and **Gemini Helium** (`1_048_576` context windows), while preserving targeted `3p-*` quota unit tests.
  - Detect stale or version-mismatched installed `agy` hook binaries in `src/host/` (`doctor` and `[Host: agy]`) with one-action hook refresh, and replace the no-op `[Apply]` row on placed Inspector widgets with `[+ Duplicate]` and clear Draft vs. Placed headers.
- **Handoff Output:** Atomic Tier 3 Phase changes named `epic-2-workbench-themes-wave-1-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `quota-multi-instance-and-google-models`: Wave-level contract for strict 5h/weekly multi-instance quota isolation, Gemini Neon/Carbon/Helium mock lineup and effort deduplication, stale hook binary diagnostics, and Inspector widget duplication.

### Modified Capabilities
- `quota-window-and-family-modes`: Broaden 5h/weekly bucket key classification, recognize Neon/Carbon/Helium Gemini family names, and guard `window: "5h"` from falling back to `>5h` reset buckets.
- `widgets-model-context-and-budget`: Suppress duplicate trailing `(<effort>)` suffixes in `model` when the model name already embeds effort.
- `widget-contract-and-mocks`: Update `MockScenario` contexts from Claude / Gemini 2.5 to Google Gemini Neon, Carbon, and Helium with 1M context windows.
- `host-diagnostics-and-doctor-checks`: Add stale or version-mismatched installed hook binary detection and remediation guidance.
- `tui-gallery-inspector-and-interaction`: Replace misleading no-op `[Apply]` on placed widgets with `[+ Duplicate]` and explicit Draft vs. Placed Inspector headers.

## Impact

- **Parent Epic:** `openspec/changes/epic-2-workbench-themes/`
- **Depends on:** None (first wave in `epic-2-workbench-themes`).
- **Consumed by:** `epic-2-workbench-themes-wave-2-nerd-font-and-palettes`, `epic-2-workbench-themes-wave-3-color-theme-catalog`, and `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux` (all downstream golden snapshots and TUI previews rely on Wave 1's Gemini Neon/Carbon/Helium mock baselines).
- **Open Questions to Investigate:**
  1. What exact delimiter/tokenization rules and `reset_in_seconds <= 18_000` fallback semantics should `QuotaWidget` apply when `reset_in_seconds` is `None` versus `Some(> 18_000)` on un-suffixed legacy fixtures (`quota_buckets_and_cost.json`) so legacy exact-ID tests continue passing while `window: "5h"` never displays a weekly bucket?
  2. Which exact `id`, `display_name`, and `effort` combinations of **Gemini Neon**, **Gemini Carbon**, and **Gemini Helium** should each of the 5 `MockScenario`s (`Idle`, `Working`, `ToolConfirm`, `HighContext`, `Error`) carry, and which legacy JSON fixtures under `tests/fixtures/payloads/` stay pinned for backward-compatibility replay vs. gain updated Google model examples?
  3. How should `src/host/` detect a stale installed hook binary without slowing down TUI startup or violating sandbox constraints (e.g., invoking `<resolved_binary> --version` with a short timeout vs. comparing executable canonical path / build version string)?
  4. When `[+ Duplicate]` is activated on an existing status bar or title widget in the Inspector, should it insert immediately after the inspected slot (`widget_index + 1`) and focus the new copy so changing `Quota Window: 5h -> weekly` is an instant two-step flow?
