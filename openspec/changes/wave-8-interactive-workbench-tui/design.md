# Design

## Context

See `proposal.md` for motivation and scope. Waves 1–7 have delivered all underlying primitives needed by the Live Workbench TUI:
- **Runtime & TUI crates (`Cargo.toml`):** Rust 2024, `ratatui 0.29` (`crossterm` backend), `crossterm 0.28` (`events`, `windows`), with `src/tui/mod.rs` currently stubbed as `pub fn run_workbench() -> io::Result<()>` and called from `src/cli/mod.rs` on `ExecutionMode::InteractiveTui`.
- **Config, Presets, Recovery & Transfer (`src/config/`):** `load_config` (`ConfigStatus::Healthy | DefaultNewFile | Migrated | Degraded(ConfigDiagnostic)`), `save_config` (`SaveOptions { allow_overwrite_corrupt }`), `PresetCatalog` (`PresetApplyScope`), `export_portable` (strips root `_local`), and `import_config` (`ImportMode::Replace | Merge`, `ImportSafetyWarning` for v2 `custom_command`).
- **Host Bridge (`src/host/`):** `inspect_hooks`, `install_hook`, `uninstall_hook`, `configure_status_line`, `diagnose_host`, and `resolve_host_settings_path`.
- **Widgets & Mocks (`src/widgets/`):** `WidgetRegistry::with_builtins()`, `WidgetDescriptor`, `OptionDescriptor` (`Bool`, `Enum`, `MultiSelect`, `Int`, `Text`, `Glyph`, `Color`), `supported_hide_conditions`, and zero-I/O `MockScenario::ALL` (`Idle`, `Working`, `ToolConfirm`, `HighContext`, `Error`).
- **Rendering & Hit-Test IR (`src/render/`):** `render_status_line` returning `RenderedLine { styled_runs: Vec<StyledRun>, widget_spans: Vec<WidgetHitSpan>, .. }` with `hit_test(col)`, plus `render_title` returning `RenderedTitle`.

All Wave 8 TUI tests MUST be deterministic and headless using `ratatui::backend::TestBackend` and synthetic `crossterm::event::{KeyEvent, MouseEvent}` inputs, without opening a real TTY.

## Goals / Non-Goals

**Goals:**
- Deliver a responsive, mouse-and-keyboard Live Visual Workbench TUI with 1:1 preview fidelity against Wave 6's rendering engine.
- Provide a resilient click-to-activate + hover-to-place/swap interaction model alongside vim (`hjkl`) + number-key (`1`–`4`) navigation and opt-in experimental drag-and-drop.
- Centralize local workbench preferences (`_local.workbench`) and global styling (`E9`) in a dedicated Settings window, paired with a clean Welcome startup window.
- Preserve strict terminal isolation so piped invocations never touch raw mode, alternate screen, or mouse capture.

**Non-Goals:**
- Executing v2 `custom_command` widgets or rendering v2 Gradient (`E4`) / Powerline (`E8`) effects beyond clean read-only placeholder slots and import safety warnings.
- Replacing the non-interactive CLI subcommands (`install`, `uninstall`, `export`, `import`, `preview`, `doctor`) shipped in Wave 7.

## Architecture Overview

```text
src/tui/
  mod.rs          -- Public run_workbench(cli_config, env) + panic-safe RAII TerminalGuard
  app.rs          -- WorkbenchApp state, Config undo/redo stack (depth 100), _local prefs, hit rects
  layout.rs       -- Responsive breakpoint geometry (>=150, 100..149, 70..99, <70, <40x12 guard)
  render_bridge.rs-- StyledRun -> ratatui::text::Span conversion + ColorSpec mapping
  input.rs        -- Global key router (1-4 focus, hjkl/arrows, Ctrl+S/Z/Y, , Settings, ? Help) + mouse router
  interaction.rs  -- Click-activate / hover-place-or-swap state machine + opt-in experimental drag-and-drop
  chrome.rs       -- Top Window Title bar, Top Tab/Mock State strip, F8 banner, Bottom Status Bar, Footer
  gallery.rs      -- Multi-column live-preview Widget Gallery, / search, category filter
  inspector.rs    -- Schema-driven OptionDescriptor editor, 16/256/truecolor picker, E7 hide, Title editor
  settings.rs     -- Dedicated Settings window (_local.workbench prefs + E9 config.globals)
  welcome.rs      -- Welcome startup window (message, upfront preset/drag/host options, unchecked dismiss box)
  themes.rs       -- [Themes] tab with non-destructive live preview, PresetApplyScope, undoable Apply
  host_tab.rs     -- [Host: agy] tab wired to Wave 4 hook lifecycle & diagnostics
  dialogs.rs      -- Import/Export modal (v2 custom_command warning), F8 corrupt save modal, Quit guard, Help
```

## Decisions

### Decision 1: Responsive TUI Breakpoints and Narrow-Terminal Inspector Overlay (`D-001`)
- **Choice:** Four column-width breakpoints with minimum viewport guard:
  - `>= 150` cols: Split-pane (`~62%` Gallery with **3 tile columns**, `~38%` Property Inspector).
  - `100..149` cols: Split-pane (`~58%` Gallery with **2 tile columns**, `~42%` Property Inspector, minimum 38 cols).
  - `70..99` cols (covers standard `80x24`): Full-width **2-column** Gallery; Property Inspector collapses into an on-demand overlay/drawer toggled on widget selection and dismissed with `Esc`/`Tab`, keeping Top Title and Bottom Status Line previews visible.
  - `< 70` cols: Single-column Gallery + overlay Inspector; below `40x12`, render a clean "terminal too small" resize prompt.
- **Rationale:** Live widget previews need ~26–32 cells per tile to stay readable; an overlay Inspector on `80x24` preserves both horizontal tile legibility and vertical room for live previews.
- **Alternatives Considered:** Vertical split stacking Gallery above Inspector on narrow terminals (leaves too few rows on 24-row terminals).

### Decision 2: Click-Activate / Hover-Place-or-Swap Primary Mouse Model + Opt-In Drag-and-Drop (`D-002`)
- **Choice:** Use a four-step click-and-hover interaction state machine as the primary mouse placement/reordering model:
  1. Click an element (bottom-bar/title widget or gallery tile) to **activate** it (and load it into the Inspector).
  2. While active, hovering over an empty slot/gap/line displays a **place/insert indicator**; hovering over another widget displays a **swap indicator**.
  3. Clicking the hovered target executes the place, move, or swap (recording a snapshot on the undo stack) and clears active state.
  4. Clicking the active element again or pressing `Esc` deselects it without mutating the layout. Clicking Inspector controls works normally without triggering placement/swap.
  - Experimental mouse drag-and-drop (`Drag(Left)` -> `Up(Left)`) is **disabled by default** (`_local.workbench.drag_and_drop = false`) and opt-in via the Welcome or Settings window with an explicit note that drag-and-drop may be flaky in some terminals/tmux/SSH.
  - Mouse wheel (`ScrollUp`/`ScrollDown`) routes to the hovered pane; hover highlights respect `_local.workbench.hover_feedback` (default `true`).
- **Rationale:** Click + hover + click works reliably over tmux, SSH, and all SGR-capable terminals while remaining intuitive and supporting both bar reordering and gallery placement.
- **Alternatives Considered:** Always-on drag-and-drop only (flaky in multiplexers/SSH); click + arrow buttons only (less direct).

### Decision 3: Vim-Like `hjkl` Navigation and Number-Key Quick Section Focus (`D-003`)
- **Choice:** Support vim-like `h`/`j`/`k`/`l` directional movement (plus `g`/`G` top/bottom) across panes and the 2D Gallery grid alongside arrow keys, `[`/`]` (and `Shift+Left`/`Shift+Right`) for widget reordering, and number keys `1`–`4` for immediate quick focus of numbered workbench sections (`[1]` Top Strip/Tabs, `[2]` Gallery / Main Tab Pane, `[3]` Property Inspector / Details, `[4]` Bottom Status Bar Preview). When any text input (search query, text option, hex color, file path) is actively capturing input, all characters insert literally and navigation/section hotkeys are suppressed until `Esc`/`Enter`.
- **Rationale:** Matches developer terminal ergonomics without colliding with text input fields.
- **Alternatives Considered:** Tab-only pane cycling and arrow-only navigation.

### Decision 4: Welcome Startup Window & Dedicated Settings Window Backed by `_local.workbench` (`D-004`)
- **Choice:**
  - **Welcome Window:** Shown on startup whenever `_local.workbench.welcome_dismissed` is `false`. Contains a welcome message, upfront setup options (starter preset quick-pick with live preview behind, opt-in experimental drag-and-drop checkbox with flakiness caveat, optional `agy` `statusLine`/`title` hook setup toggles), and a `"Don't show again"` checkbox **unchecked by default**. No redundant Welcome launcher is repeated in the main chrome.
  - **Dedicated Settings Window:** Opened via `,` or `[Settings]` in the chrome, housing both **Workbench Preferences** (`_local.workbench`: `welcome_dismissed`, `drag_and_drop`, `hover_feedback`) and **Global Styling (`E9`)** (`config.globals`: `default_padding`, `default_separator`, `color_level`, `number_format`, `global_bold`, `minimalist`, `inherit_colors`, global `fg`/`bg`) plus clean v2 global extension slots (`E4`/`E8`).
  - **Persistence:** Local workbench preferences are serialized under `Config.extra["_local"]["workbench"]`, which Wave 2's `export_portable()` already strips automatically—preserving `schemaVersion: 1` compatibility and clean portable exports.
- **Rationale:** Cleanly separates first-run onboarding from ongoing preference/global-style tuning without polluting portable configs or adding a schema migration.
- **Alternatives Considered:** Repeating a Welcome button in chrome; tucking preferences into ad-hoc Inspector toggles; adding top-level `schemaVersion: 2` fields.

### Decision 5: Themes Non-Destructive Preview, Undo/Redo, Import Safety, and `F8` Recovery UX (`D-005`)
- **Choice:**
  - **`[Themes]` Tab (`F4`):** Selecting/hovering a preset stages a non-destructive live preview on the Bottom Status Line & Top Title with a `[PREVIEW: <name>]` indicator and selectable `PresetApplyScope` (`Full`, `Lines + Title`, `Lines Only`). Leaving `[Themes]` auto-reverts to the working config; clicking `Apply` / pressing `Enter` commits onto the working config and pushes the prior state onto the undo stack.
  - **Undo/Redo & Dirty Guard:** Bounded in-memory `Config` history stack (depth 100) for `Ctrl+Z` / `Ctrl+Y`; dirty indicator (`*`) derived from equality with the last saved `Config`; quitting while dirty opens `[Save & Quit]`, `[Discard & Quit]`, `[Cancel]`.
  - **Import/Export (`F6`) & `F8` Recovery:** Modal dialogs backed by `export_portable`, `import_config` (Replace/Merge + mandatory confirmation list for any `ImportSafetyWarning`), and `save_config` (`SaveOptions { allow_overwrite_corrupt: true }` gated behind a mandatory `[Backup & Overwrite]` / `[Export Copy Instead]` / `[Cancel]` modal whenever `ConfigStatus::Degraded` is active).
- **Rationale:** Zero accidental data loss, instant visual preset exploration, and full fidelity to Wave 2 safety contracts.
- **Alternatives Considered:** Mutating working config immediately on theme browse; silent corrupt-file overwrite.

### Decision 6: Atomic 5-Phase Decomposition (`D-006`)
- **Choice:** Decompose `wave-8-interactive-workbench-tui` into five sequential, independently testable phases:
  1. `wave-8-phase-1-tui-shell-state-and-layout` — RAII terminal lifecycle, CLI wiring (`--config` + `CliEnv`), `WorkbenchApp` state/undo/redo/`_local` prefs, `StyledRun` -> Ratatui span bridge, responsive breakpoints, top title/tab/mock-state/`F8`-banner/bottom-bar/footer chrome.
  2. `wave-8-phase-2-gallery-inspector-and-mouse-interaction` — Multi-column live-preview Widget Gallery (search + category filter), schema-driven Property Inspector (`OptionDescriptor`, 16/256/truecolor picker, `E7` hide rules, Window Title editor, v2 slots), click-activate/hover-place-or-swap state machine, vim `hjkl` + `1`–`4` section focus, keyboard parity, and opt-in experimental drag-and-drop.
  3. `wave-8-phase-3-settings-window-and-workbench-prefs` — Dedicated Settings window managing `_local.workbench` preferences (`welcome_dismissed`, `drag_and_drop` with flakiness note, `hover_feedback`) and `E9` Global Styling (`config.globals`) with live preview updates and undo support.
  4. `wave-8-phase-4-welcome-themes-host-and-dialogs` — Welcome startup window (unchecked `"Don't show again"` box + upfront setup options), `[Themes]` non-destructive live-preview tab, `[Host: agy]` management tab, Import/Export modal (with v2 `custom_command` safety confirmation), `F8` corrupt-overwrite modal, dirty quit guard, and `?` Help overlay.
  5. `wave-8-phase-5-e2e-verification-and-tui-polish` — Comprehensive headless `TestBackend` end-to-end journeys across all screens/modals/breakpoints, piped-mode terminal-isolation verification, and final clippy/fmt/test polish.
- **Rationale:** Isolates the dedicated Settings window into its own clean phase and keeps every phase reviewable and testable against `TestBackend`.
- **Alternatives Considered:** Combining Settings into Phase 2 or Phase 3 (larger blast radius per phase).

## Risks / Trade-offs

- **Terminal cleanup on panic or crash** -> Mitigated by an RAII `TerminalGuard` plus scoped panic hook restoration inside `src/tui/mod.rs` so alternate screen, raw mode, and mouse capture always unwind cleanly.
- **Mouse event incompatibilities across terminals/tmux/SSH** -> Mitigated by making click-activate/hover-place-or-swap the primary model, keeping drag-and-drop opt-in with an explicit caveat, and guaranteeing 100% keyboard parity (`hjkl`, arrows, `1`–`4`, `[`/`]`).
- **Narrow-terminal rendering overflows or panics** -> Mitigated by explicit responsive breakpoints, `TestBackend` tests across `160x45`, `120x35`, `80x24`, `60x20`, and `36x10` viewports, and saturating rect arithmetic throughout layout code.
- **Accidental leakage of TUI initialization into piped mode** -> Mitigated by keeping all `ratatui`/`crossterm` imports inside `src/tui/` and asserting zero TUI ANSI sequences in piped-mode integration tests.
