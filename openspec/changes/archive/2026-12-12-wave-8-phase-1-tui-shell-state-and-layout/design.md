# Design

## Context

See `proposal.md` and parent wave `openspec/changes/wave-8-interactive-workbench-tui/design.md` for overall Wave 8 motivation and architecture.

Currently:
- `src/tui/mod.rs` contains only a placeholder stub `pub fn run_workbench() -> io::Result<()> { Ok(()) }`.
- `src/cli/mod.rs` routes `ExecutionMode::InteractiveTui` to `crate::tui::run_workbench()` inside `dispatch_non_piped` without forwarding `cli.config` or `env`, and has an existing unit test `tty_stdin_with_tty_stdout_launches_interactive_tui_cleanly` that calls `run_with_env` with synthetic `with_tty(true, true)` in a headless test runner.
- `Cargo.toml` already includes `ratatui 0.29` (`crossterm` backend), `crossterm 0.28` (`events`, `windows`), `serde_json`, and `unicode-width`, with `#![deny(unsafe_code)]` via `[lints.rust]`.
- `tests/harness/mod.rs` already exposes `create_test_terminal(width, height)`, `buffer_lines(&Buffer)`, and `buffer_text(&Buffer)`.

## Goals / Non-Goals

**Goals:**
- Deliver the complete, panic-safe TUI foundation (`src/tui/{mod.rs,app.rs,render_bridge.rs,layout.rs,chrome.rs}`) and CLI `--config`/`CliEnv` wiring.
- Expose clean, strongly typed state, hit-target geometry, and headless rendering/event entrypoints so Phases 2–5 can plug in Gallery, Property Inspector, Settings, Welcome, Themes, Host, and Dialog panels cleanly without refactoring Phase 1 primitives.
- Keep 100% of Phase 1 tests headless and deterministic via `ratatui::backend::TestBackend` and synthetic `crossterm::event::Event` inputs.

**Non-Goals:**
- Implementing interactive Gallery tile search/filtering, Property Inspector controls, click-activate/hover-place-or-swap mouse editing, Settings window UI, Welcome window UI, Themes tab UI, Host tab UI, or Import/Export/`F8`/Quit modals (those belong to Phases 2–4; Phase 1 renders clean placeholder/status body frames for the middle panes while rendering full live chrome).
- Adding any new external crate dependencies.

## Decisions

### 1. Panic-Safe RAII `TerminalGuard` and Headless Testability (`src/tui/mod.rs`)
- **Choice:**
  - Define `TerminalGuard` in `src/tui/mod.rs` whose constructor enables raw mode (`crossterm::terminal::enable_raw_mode`), enters alternate screen (`EnterAlternateScreen`), enables SGR mouse capture (`EnableMouseCapture`), and hides the cursor, while installing a panic hook wrapper that runs the exact same best-effort terminal teardown before delegating to the previous hook.
  - `Drop` for `TerminalGuard` restores cursor visibility, disables mouse capture, leaves alternate screen, and disables raw mode, and restores the prior panic hook when unwinding is not active.
  - Provide a testable internal teardown/lifecycle abstraction (`TerminalLifecycle` trait or injectable backend helper) so unit tests can verify teardown ordering and panic safety deterministically without touching the real process TTY.
  - Update `pub fn run_workbench(config_override: Option<&Path>, env: &CliEnv) -> io::Result<()>` to load config via `env.resolve_config_path(config_override)` + `load_config(&path)`, initialize `WorkbenchApp`, enter `TerminalGuard`, and drive a `crossterm::event::poll` / `event::read` loop (`q`/`Ctrl+C` exits in Phase 1, tab/mock-scenario/focus/undo/redo/line-action shortcuts work immediately).
  - Also provide `pub fn render_workbench_frame(frame: &mut Frame<'_>, app: &mut WorkbenchApp)` and `pub fn run_headless_events(app: &mut WorkbenchApp, width: u16, height: u16, events: &[Event]) -> ratatui::buffer::Buffer` for deterministic headless testing.
- **CLI test compatibility (`src/cli/mod.rs`):**
  - Keep `run_with_env` routing `ExecutionMode::InteractiveTui` to `crate::tui::run_workbench(cli.config.as_deref(), env)`.
  - Add an internal/pub(crate) `run_with_env_and_tui_launcher` helper used by `src/cli/mod.rs` unit tests so `tty_stdin_with_tty_stdout_launches_interactive_tui_cleanly` verifies that `--config` and `CliEnv` are forwarded to the TUI launcher without trying to open a real OS TTY inside `cargo test`.
- **Alternatives Considered:** Opening `/dev/tty` in unit tests (flaky/impossible in headless CI); keeping `run_workbench()` parameterless and reading process globals inside `src/tui/` (breaks `CliEnv` determinism).

### 2. Core State, History, and `_local.workbench` Preferences (`src/tui/app.rs`)
- **Choice:**
  - `WorkbenchTab`: `StatusLine`, `WindowTitle`, `Themes`, `Host`.
  - `WorkbenchSection`: `TopStrip` (`1`), `MainPane` (`2`), `Inspector` (`3`), `BottomBar` (`4`).
  - `WorkbenchPrefs`: `{ welcome_dismissed: bool, drag_and_drop: bool, hover_feedback: bool }` with defaults `false`, `false`, `true`, read from and written into `Config.extra["_local"]["workbench"]` (creating `_local` object if absent, preserving any sibling `_local` keys, and removing empty `_local`/`workbench` artifacts only if unnecessary—keeping valid JSON object serialization so Wave 2's `export_portable` strips `_local` automatically).
  - `HistoryStack`: bounded `VecDeque<Config>` for `undo` (max capacity `HISTORY_LIMIT = 100`) and `Vec<Config>` for `redo`. `push_snapshot` records the pre-mutation `Config`, evicts oldest when `len == 100`, and clears `redo`. `WorkbenchApp::mutate_config(|cfg| ...)` pushes a snapshot only when the closure actually changes `self.config` (avoiding no-op undo entries).
  - `WorkbenchApp` holds: `config`, `saved_config`, `config_path: Option<PathBuf>`, `config_status: ConfigStatus`, `history: HistoryStack`, `active_tab: WorkbenchTab`, `mock_scenario: MockScenario` (default `MockScenario::Working`), `focused_section: WorkbenchSection` (default `WorkbenchSection::MainPane`), `selected_line: usize`, `inspector_overlay_open: bool`, `render_engine: RenderEngine`, `render_options: RenderOptions`, `last_layout: Option<WorkbenchLayout>`, `last_rendered_status: RenderedStatusLine`, `last_rendered_title: RenderedTitle`, `status_message: Option<String>`, and `should_quit: bool`.
  - Line management methods (`add_line`, `remove_selected_line`, `clone_selected_line`, `clear_selected_line`) all go through `mutate_config` so they are undoable/redoable, maintain `selected_line < config.lines.len()`, and guarantee `config.lines` never drops below 1 line (`remove_selected_line` clears the sole remaining line or is a no-op if already empty, keeping index 0 valid).
- **Alternatives Considered:** Storing `WorkbenchPrefs` in a separate file (fragments user config and diverges from Wave 8 `D-004`).

### 3. `StyledRun` -> Ratatui Span Bridge (`src/tui/render_bridge.rs`)
- **Choice:**
  - `color_spec_to_ratatui(spec: ColorSpec, level: ResolvedColorLevel) -> Option<ratatui::style::Color>`:
    - Calls Wave 6's `crate::render::downsample_color(spec, level)` first so `TrueColor`, `Ansi256`, `Basic16`, and `None` follow the exact same downsampling math as piped ANSI output.
    - Maps `BasicColor` -> exact `ratatui::style::Color` (`Black`..`White`, `DarkGray` for `BrightBlack`, `LightRed`..`LightWhite` for `Bright*`), `Ansi256(n)` -> `Color::Indexed(n)`, `Rgb { r, g, b }` -> `Color::Rgb(r, g, b)`.
  - `styled_run_to_span(run: &StyledRun, level: ResolvedColorLevel) -> Span<'static>` maps `fg`, `bg`, `Modifier::BOLD`, and `Modifier::DIM`.
  - `rendered_line_to_ratatui_line(line: &RenderedLine, level: ResolvedColorLevel) -> Line<'static>` preserves exact span order and plain text.
- **Alternatives Considered:** Re-parsing ANSI escape sequences from `RenderedLine::ansi` with an external crate (adds unnecessary dependency and loses structured `StyledRun` fidelity).

### 4. Responsive Breakpoint Geometry (`src/tui/layout.rs`)
- **Choice:**
  - `LayoutMode`:
    - `TooSmall` (`width < 40 || height < 12`)
    - `WideSplit` (`width >= 150`: 3 gallery cols, `62%` main / `38%` inspector)
    - `MediumSplit` (`100..=149`: 2 gallery cols, `58%` main / `42%` inspector with inspector width clamped to `>= 38`)
    - `NarrowOverlay` (`70..=99`: 2 gallery cols, full-width main + centered/right overlay inspector rect when `inspector_overlay_open`)
    - `CompactOverlay` (`40..=69`: 1 gallery col, full-width main + overlay inspector rect when `inspector_overlay_open`)
  - Vertical stack (all using saturating arithmetic so zero overflow/underflow panics):
    1. Top Window Title Preview: 1 row (bordered or compact single-line bar with `Title:` prefix).
    2. Top Mode & Mock State Strip: 2 rows (row 1: `[1] [Status Line] [Window Title] [Themes] [Host: agy]   [Settings]`; row 2: `Mock: [Idle] [Working] [Tool Confirm] [High Context] [Error]` + dirty `*` indicator).
    3. Optional `F8` Degraded Config Banner: 1 row when `config_status.is_degraded()`, 0 rows otherwise.
    4. Middle Workspace: `Min(3)` remaining rows (split into `[2]` Main + `[3]` Inspector when split mode, or full-width `[2]` + optional overlay `[3]` rect).
    5. Bottom Live Status Line Preview (`[4]`): `2 + visible_lines` rows (header with line count + `[+Line] [-Line] [Clone] [Clear]` buttons, rendered status lines capped to available space with minimum 1 row, border).
    6. Footer Shortcut Bar: 1 row showing key hints (`1-4 Focus`, `Tab Switch`, `m Mock`, `Ctrl+Z/Y Undo/Redo`, `q Quit`).
  - Store computed `Rect`s (including tab rects, mock scenario rects, line action button rects, and rendered preview line origin rects) on `WorkbenchLayout` so Phase 2 mouse hit-testing plugs straight in.
- **Alternatives Considered:** Hard-coded `Layout::default()` inline in draw code (makes breakpoint unit testing and Phase 2 mouse hit-testing fragile).

### 5. Live Preview Chrome (`src/tui/chrome.rs`)
- **Choice:**
  - Dedicated pure render functions for each chrome region (`render_title_bar`, `render_top_strip`, `render_degraded_banner`, `render_middle_placeholders`, `render_bottom_preview`, `render_footer`, `render_too_small_guard`) reading `WorkbenchApp` and `WorkbenchLayout`.
  - Refresh cached `RenderedTitle` and `RenderedStatusLine` using `RenderEngine` + `MockScenario::build_context()` + `RenderOptions { terminal_width_override: Some(preview_inner_width), .. }` on every render pass so live previews always match the exact preview bar width and active mock scenario.

## Risks / Trade-offs

- **Terminal left in raw mode on panic** -> Mitigated by RAII `TerminalGuard` + scoped panic hook that tears down terminal state before unwinding.
- **Headless CI test failure if CLI unit test touches real TTY** -> Mitigated by routing `src/cli/mod.rs` tests through an injectable launcher while keeping production `run_with_env` wired directly to `crate::tui::run_workbench`.
- **Short terminals (`height = 12..18`) with many configured status lines** -> Mitigated by clamping bottom preview line rows so the middle workspace always keeps at least 3 rows and saturating all `Rect` calculations.
