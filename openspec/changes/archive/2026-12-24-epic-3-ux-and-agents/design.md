# Design

## Context

See `proposal.md` for motivation and scope partition. `agy-statusline` runs on `schemaVersion: 1` configuration, an atomic disk cache (`src/ingest/cache.rs`), a 33-widget registry (`src/widgets/`), a deterministic multi-line + title render engine (`src/render/`), and a Ratatui 0.29 interactive workbench TUI (`src/tui/`). Every architectural decision below preserves backwards compatibility with existing user configs while cleanly sequencing widget/icon fixes, rounded TUI primitives, and the visual color picker across three waves.

## Goals / Non-Goals

**Goals:**
- Provide a clean, dependency-ordered boundary between ingestion/widget fixes (Wave 1), TUI layout + rounded chrome primitives (Wave 2), and the interactive visual color picker built on those primitives (Wave 3).
- Require exhaustive per-screen visual mockups during Wave 2 planning before any TUI rendering code is modified.
- Preserve single-binary, zero-unsafe, deterministic headless rendering (`TestBackend`) and undo/redo integrity across all new TUI interactions.

**Non-Goals:**
- Changing `schemaVersion` or breaking backwards compatibility of existing `config.json` files (including existing `options["icon"]` strings or `ColorSpec` values).
- Maintaining strict 7-bit ASCII TUI chrome fallback branches once the UTF-8 rounded baseline lands in Wave 2.
- Implementing Wave-level details (exact `subagents` formatting strings, exact per-screen mockup layouts, or exact 256-cube/HSL math) prematurely inside this Tier 1 epic.

## Decisions

### 1. Track `subagents` `active/total/stale` via per-session `DiskCache` (D-001)
- **Decision:** Persist a small per-session/conversation subagent state envelope in `DiskCache` (`src/ingest/cache.rs`), holding batch `total` while `active > 0` and folding `total` into cumulative `stale` when `active` transitions to `0`, with stateless payload-only fallback when neither `conversation_id` nor `session_id` is present.
- **Rationale:** Statusline rendering is invoked as a short-lived process per refresh; `DiskCache` already provides atomic cross-platform JSON persistence with corrupt-file resilience.
- **Alternatives considered:**
  - *Stateless payload-only classification*: Cannot preserve rolling batch `total` or cumulative `stale` across turns once completed subagents drop from `stdin.subagents`.
  - *Also mutating `activity` widget in Wave 1*: Deferred behind the shared `RenderContext` state seam to keep Wave 1 focused on `subagents`.

### 2. Three-state widget `Icon` contract in Property Inspector (D-002)
- **Decision:** Model the Inspector `Icon` control with three explicit states: `Default` (removes `options["icon"]` so `default_nerd_icon` applies when Nerd Font is active), `None` (stores `options["icon"] = ""` so `push_icon_prefix` emits nothing), and `Custom` (stores the selected preset or typed glyph).
- **Rationale:** Matches `push_icon_prefix`'s existing 3-way precedence in `src/widgets/catalog/mod.rs` and directly fixes the bug where selecting `(none)` removed the key and fell back to a Nerd Font glyph.
- **Alternatives considered:**
  - *Two-state `None` / `Custom` only*: Would prevent users from resetting a widget back to its automatic Nerd Font default without manually editing JSON.

### 3. Strictly separated Live Preview dock with opt-in read-only reference toggle (D-003)
- **Decision:** Render only Status Line rows in `[4] Live Preview` on `Status Line` (and `Themes`/`Host`) and only Window Title output on `Window Title` by default; expose a compact toggle in `[4]`'s header (plus shortcut) that appends/prepends the complementary component in a dimmed, non-interactive read-only reference strip.
- **Rationale:** Eliminates preview cross-talk and wasted vertical rows while preserving on-demand full-setup inspection.
- **Alternatives considered:**
  - *Keep adaptive height-based mixed preview (`height >= 16`)*: Continues mixing title and statusline previews unpredictably based on terminal height.

### 4. Option A Full Rounded + Soft Pills UTF-8 UI language with color-coded semantic toggles (D-004)
- **Decision:** Adopt `BorderType::Rounded` (`╭─╮╰─╯`) across all TUI containers, gallery tiles, modals, and overlays; replace square `[brackets]` with soft pill controls; introduce color-coded semantic split boolean controls (switches for binary toggles, rounded check-circles for multi-select lists, and `◐` for tri-state `Inherit`); standardize on UTF-8 rounded glyphs without 7-bit ASCII chrome fallbacks; and author full per-screen mockups in Wave 2 before implementation.
- **Rationale:** Gives every widget card tactile boundaries for mouse/keyboard placement, visually separates binary settings from set-membership checklists, and eliminates ASCII-fallback compromises.
- **Alternatives considered:**
  - *Option B (Rounded borders only, keep `[brackets]`)*: Leaves buttons, tabs, and checkboxes visually sharp.
  - *Option C (Borderless gallery tiles with shared outer frame)*: Less explicit click/hover card boundaries across 3-column layouts.
  - *Retaining 7-bit ASCII fallback mode*: Forces compromises in switches and pills despite universal UTF-8 support in target terminals.

### 5. Three-tab Rounded Visual Color Picker modal (D-005)
- **Decision:** Collapse each 3-row color stepper (`Mode`, `Value`, `Clear`) in Property Inspector and Settings into a single compact swatch row (`● <color>  Pick  ×`) opening a shared 3-tab rounded modal: `Swatches` (active theme palette + Basic 16 + curated accents), `256 Grid` (2D clickable xterm-256 cube + grayscale ramp), and `Truecolor` (2D half-block HSL Saturation×Lightness spectrum + Hue slider + RGB/Hex), with live preview on `[4]`, WCAG contrast feedback, and `#` quick-hex jump.
- **Rationale:** Eliminates linear 256-click stepping, prioritizes active theme palette harmony, and unifies color editing across Inspector and Settings.
- **Alternatives considered:**
  - *Inline collapsible swatch grid inside Inspector*: Cramped inside 38-col MediumSplit inspector panes and too narrow for a 2D 256-color grid or HSL spectrum.
  - *2-tab modal without Truecolor HSL*: Forces users back to manual hex typing whenever picking custom RGB tones.

### 6. Three-wave dependency-ordered decomposition (D-006)
- **Decision:** Sequence execution as:
  1. `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes` — Per-session `DiskCache` `subagents` tracker (`Issue #1`) + 3-state Icon bug fix (`#2`).
  2. `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui` — Separated Live Preview + read-only reference toggle (`#3`) + full per-screen mockups and Option A Full Rounded + Soft Pills UTF-8 UI language (`#4`).
  3. `epic-3-ux-and-agents-wave-3-visual-color-picker` — 3-tab Rounded Visual Color Picker modal for Property Inspector & Settings (`#5`), built directly atop Wave 2's rounded UI primitives.
- **Rationale:** Wave 1 delivers high-value bug fixes immediately with zero UI churn; Wave 2 establishes the shared rounded UI chrome & pill/switch helpers before Wave 3 builds the new color picker modal on top of them.

## Risks / Trade-offs

- **Existing TUI snapshot/headless tests asserting ASCII or bracket chrome** -> Wave 2 explicitly audits and updates TUI test assertions (`tests/tui_*.rs` and `src/tui/*.rs` unit tests) to the new UTF-8 rounded contract without weakening non-overlap or hit-rect invariants.
- **DiskCache write contention or stale session files for `subagents` tracker** -> Wave 1 reuses `DiskCache`'s atomic temp-file-and-rename writes and defines a clear TTL + corrupt-entry recovery fallback.
- **Half-block `▀` Truecolor HSL rendering on Basic 16 / narrow terminals** -> Wave 3 degrades gracefully via existing `downsample_color`, defaults `Basic16` terminals to the `Swatches` tab, and stacks narrow layouts cleanly down to `40x12`.
- **Visual drift if rounded UI is implemented without thorough screen-by-screen design** -> Wave 2 enforces a full per-screen mockup review (Status Line, Window Title, Themes, Host, Settings, Welcome, Dialogs) during Tier 2 exploration before scaffolding implementation phases.

## Open Questions

Deferred intentionally to their owning Tier 2 Wave investigations:
1. *(Wave 1)* Exact `subagents` display string format, `mode` enum options/default, and `DiskCache` TTL / multi-batch edge cases.
2. *(Wave 2)* Complete per-screen rounded UI mockups, exact UTF-8 vs Nerd Font switch glyphs, read-only reference toggle persistence (`_local.workbench` vs session-only) and `Themes`/`Host` preview behavior, and header compaction below 70 columns.
3. *(Wave 3)* Exact 256-cube 2D grid layout, HSL quantization/step granularity, narrow-viewport (`< 70` cols) modal layout, and contrast calculation baseline when `bg` is inherited/transparent.
