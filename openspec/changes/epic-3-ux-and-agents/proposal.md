# Proposal

## Why

Five concrete UX and widget issues currently hold back `agy-statusline`'s daily polish: (1) GitHub [Issue #1](https://github.com/drtwisted/agy-statusline/issues/1) asks the `subagents` widget to track rolling `active, total, stale` counts where batch `total` persists until `active` reaches zero and then folds into cumulative `stale`; (2) selecting `(none)` for a widget's `Icon` option in the Property Inspector removes the `icon` key instead of storing `""`, causing `push_icon_prefix` to emit the widget's default Nerd Font glyph instead of nothing; (3) `[4] Live Preview` mixes both the Window Title and Status Line previews on every tab instead of cleanly isolating each editing context with an opt-in read-only reference toggle; (4) every TUI container, tile, button, checkbox, and modal uses sharp `BorderType::Plain` (`┌─┐`) corners and square `[brackets]` instead of a cohesive rounded, soft-pill design language; and (5) editing colors in the Property Inspector and Settings requires clicking linearly through 3 separate rows and up to 256 ANSI indices instead of picking visually from a rounded color picker.

## What Changes

- Establish the Tier 1 epic (`epic-3-ux-and-agents`) governing cross-cutting contracts for stateful `subagents` rolling/stale tracking, 3-state Inspector icon editing, separated Status Line / Window Title live previews with read-only reference toggling, the **Option A Full Rounded + Soft Pills** UTF-8 TUI design language (including color-coded semantic split switches & check-circles), and the 3-tab Rounded Visual Color Picker modal.
- Lock the epic scope partition grounded in the existing `schemaVersion: 1` config, `DiskCache` ingestion layer, Wave 5/6 widget/render pipeline, and Wave 8 TUI architecture:
  - **In-Scope:**
    - **Stateful `subagents` `active/total/stale` Tracking (GitHub Issue #1):** Track rolling batch `total` and cumulative `stale` subagent counts per session/conversation via the existing atomic `DiskCache` (holding batch `total` while `active > 0` and adding `total` into `stale` when `active` reaches `0`), with deterministic stateless payload-only fallback when no `conversation_id` or `session_id` is available.
    - **3-State Widget Icon Contract & Bug Fix:** Fix `InspectorRow::OptionGlyph` (and `ICON_OPTION` handling) so `Icon` distinguishes three explicit states: `Default` (omitted `options["icon"]`, allowing `default_nerd_icon` when Nerd Font is enabled), `None` (stores explicit `options["icon"] = ""` so `push_icon_prefix` emits nothing), and `Custom` glyph preset or entered character.
    - **Separated Live Preview Dock & Read-Only Reference Toggle:** Show only the Status Line in `[4] Live Preview` on non-Title tabs and only the Window Title preview on the `Window Title` tab by default, plus a compact toggle control (and hotkey) in `[4]`'s header that reveals the opposite component as a dimmed, non-interactive read-only reference row.
    - **Option A Full Rounded + Soft Pills UI Language (UTF-8 Baseline):** Transition all TUI panes, gallery tiles, dialogs, Welcome, Settings, and overlays to `BorderType::Rounded` (`╭─╮╰─╯`) with soft pill controls, color-coded semantic split switches (for binary toggles) + rounded check-circles (for multi-select lists) + `◐` tri-state `Inherit`, standardizing on UTF-8 rounded Unicode (dropping 7-bit ASCII fallback constraints), preceded by exhaustive per-screen mockups in Wave 2 before any UI code changes.
    - **3-Tab Rounded Visual Color Picker Modal (Inspector & Settings):** Collapse each color slot's 3-row linear stepper (`Mode`, `Value`, `Clear`) into a single compact swatch row (`● #89b4fa  Pick  ×`) that opens a reusable rounded modal with three tabs — `Swatches` (Active Theme Palette + Basic 16 + Curated Accents), `256 Grid` (2D clickable xterm-256 cube + grayscale ramp), and `Truecolor` (2D half-block HSL Saturation×Lightness spectrum + Hue slider + RGB/Hex) — with real-time live preview on `[4]`, WCAG contrast feedback, and `#` quick-hex jump.
  - **Deferred (behind clean extension seams):**
    - Surfacing cumulative `stale` subagents inside the composite `activity` widget — preserved behind the shared session tracker output on `RenderContext`.
    - New rounded-pill Powerline/capsule status bar layout presets — preserved behind the existing `PresetCatalog` and `ThemeKind::Layout` schema.
    - Persistent cross-session "Recent Colors" history stored inside `_local.workbench` — preserved behind the color picker's `Swatches` section seam.
  - **Dropped:**
    - Strict 7-bit ASCII fallback chrome (`[x]`/`[ ]`, `--O`/`O--`, sharp `┌─┐` fallback branches) for the TUI workbench — standardized on UTF-8 rounded glyphs.
    - Retaining the 3-row linear `Basic16`/`Ansi256` 256-click color stepper in Property Inspector and Settings.
  - **Deferred Technical Decisions:**
    - Exact `subagents` display format/separator (`active/total · stale` vs `active/total/stale`), `mode` enum defaults, TTL/eviction policy for the `DiskCache` subagent tracker, and multi-batch transition edge cases (resolved in Wave 1).
    - Full per-screen visual mockups (Status Line, Window Title, Themes, Host, Settings, Welcome, Dialogs), exact UTF-8 vs Nerd Font switch/pill glyphs, header button compaction below 70 columns, and whether the read-only reference toggle persists in `_local.workbench` (resolved in Wave 2).
    - Exact 2D 256-cube cell ordering, HSL half-block quantization & keyboard step increments, narrow-viewport (`< 70` cols) modal stacking, and color-level downsampling indicator behavior in the Color Picker modal (resolved in Wave 3).
- Define a **3-tier OpenSpec planning cascade**:
  1. This root epic change (`epic-3-ux-and-agents`)
  2. Three dependency-ordered **Wave Investigation OpenSpec handoffs**:
     - `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes`
     - `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui`
     - `epic-3-ux-and-agents-wave-3-visual-color-picker`
  3. Atomic **Phase Implementation OpenSpec changes** generated just-in-time by each wave, strictly named `epic-3-ux-and-agents-wave-<W>-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `ux-and-agents-roadmap`: Cross-cutting contract for per-session `DiskCache` `subagents` `active/total/stale` tracking, 3-state `Default`/`None`/`Custom` widget icon editing, separated Status Line and Window Title live previews with read-only reference toggling, the UTF-8 Option A Full Rounded + Soft Pills UI design system (with color-coded semantic split switches and check-circles), the 3-tab Rounded Visual Color Picker modal for Inspector and Settings, and the `epic-3-ux-and-agents` Wave-to-Phase cascade convention.

### Modified Capabilities

## Impact

- Creates the `epic-3-ux-and-agents` OpenSpec planning hierarchy in `openspec/changes/`.
- Produces 3 downstream proposal-only Wave Investigation handoffs:
  - `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes`
  - `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui`
  - `epic-3-ux-and-agents-wave-3-visual-color-picker`
- Downstream waves will touch `src/ingest/` (`cache.rs`, `context.rs`, `demand.rs`, `mod.rs`), `src/widgets/` (`catalog/agent.rs`, `catalog/mod.rs`, `options.rs`, `mocks.rs`), `src/tui/` (`app.rs`, `chrome.rs`, `dialogs.rs`, `gallery.rs`, `host_tab.rs`, `icons.rs`, `input.rs`, `inspector.rs`, `interaction.rs`, `layout.rs`, `mod.rs`, `settings.rs`, `themes.rs`, `welcome.rs`, plus a new rounded color-picker module), and unit/integration/E2E test suites during Tier 3 phase execution via `apply-wave`.
