# Proposal

## Why

Live Antigravity CLI `stdin` payloads (`agy-stdin.json`) report quota buckets keyed by model family and rate-limit window (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`) alongside display-style `model.id` strings (`"Gemini 4 Hydrogen (High)"`). The current `quota` widget looks up exact `model.id` keys, falls back to `lowest_remaining` (often selecting `gemini-weekly` instead of the active 5-hour limit), and prints raw JSON bucket keys (`gemini-weekly: 76.1%`), while built-in mocks and fixtures still use synthetic exact-model-ID keys.

## What Changes

- Investigate and specify orthogonal `window` selection (`"5h"` default, `"weekly"`, `"any"`) and active-model family matching (`gemini-*` vs `3p-*`, preserving backward-compatible exact `model.id` fallback) inside the existing `quota` widget while keeping remaining percentage/amount and optional reset countdown rendering.
- Integrate `quota` with Wave 1's universal `WidgetInstance.label` contract so default labels are short and human-readable (`"5h"`, `"7d"`, `"quota"`), overrideable to any text or clearable to `""` to hide, and never leak raw JSON bucket keys by default.
- Update canonical mock scenarios (`src/widgets/mocks.rs`), replay fixtures (adding/aligning a live-shape Antigravity fixture matching `agy-stdin.json`), presets/defaults where appropriate, and TUI gallery/inspector + E2E verification.
- **Handoff Output:** Atomic Tier 3 Phase implementation changes named `epic-1-quota-labels-wave-2-phase-<P>-<phase-slug>` (e.g., `quota` window/family modes & human labels, then real-shape mocks/fixtures, presets & E2E verification).

## Capabilities

### New Capabilities
- `quota-window-and-family-modes`: Orthogonal `window` (`5h`, `weekly`, `any`) filtering, active-model family resolution (`gemini-*` / `3p-*`) with legacy exact-ID fallback, and human-readable default labels for multi-bucket Antigravity quota payloads.

### Modified Capabilities
- `widgets-model-context-and-budget`: Extend `quota` widget requirements with `window` option, Gemini/3P family matching, and configurable human default labels instead of raw bucket key prefixes.
- `widget-contract-and-mocks`: Align canonical `MockScenario` quota buckets with live Antigravity family+window bucket keys.

## Impact

- **Parent epic:** `openspec/changes/epic-1-quota-labels/`
- **Depends on:** `epic-1-quota-labels` (Decisions D-001, D-003), `epic-1-quota-labels-wave-1-widget-labels` (universal `WidgetInstance.label` contract and TUI Inspector empty-string override behavior)
- **Consumed by:** End users of piped `statusLine` / `--title` hooks and the interactive Workbench TUI
- **Open Questions to Investigate:**
  1. What are the exact model-family classification rules (e.g., `gemini` substring/prefix matching vs `3p` fallback when `model.id` or `model.display_name` is Gemini, Claude/3P, or absent) and window suffix matching rules (`-5h`, `-weekly`, and unrecognized suffixes)?
  2. When `selection: "all"` displays multiple buckets on one line, how should each bucket's human tag render (e.g., shortened `"5h"` / `"7d"` / `"3p 5h"` vs optional `show_bucket_name` behavior) without leaking raw keys by default?
  3. Should `show_bucket_name` be deprecated/repurposed or kept as an opt-in option when a user explicitly wants raw bucket keys or multi-bucket tags?
  4. Should `Config::default()` or specific built-in presets (`src/config/presets.rs`) be updated to include or tune `quota` with `window: "5h"`, and which existing golden/replay tests expect legacy mock bucket keys?
