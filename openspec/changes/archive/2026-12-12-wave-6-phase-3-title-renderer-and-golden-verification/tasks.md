# Tasks

## 1. Single-Line Plain-Text Title Renderer

- [x] 1.1 Implement `src/render/title.rs` with `RenderedTitle` (`text`, `display_width`, `truncated`), `sanitize_title_text`, separator sanitization, and `render_title` evaluating `config.title.widgets` via `WidgetRegistry` with `MergeTargetHidden` chaining, dropping styles/hyperlinks/ANSI/control bytes, collapsing whitespace, skipping hidden/empty/flex/separator outputs without duplicate separators, joining with `title.separator` (default `" - "`), and truncating to `title.max_length` on grapheme boundaries with `...` (hard-clip `< 4`), along with unit tests; verify with `cargo test render::title`

## 2. Unified RenderEngine Facade

- [x] 2.1 Implement and export `RenderEngine` (`with_builtins`, `Default`, `new`, `with_separator_renderer`, `with_post_processor`, `registry`, `registry_mut`, `render_status_line`, `render_title`, `Debug`) plus `title` module re-exports in `src/render/mod.rs`, along with unit tests verifying default rendering, custom widget registration, and custom v2 hook delegation; verify with `cargo test render::`

## 3. End-to-End Integration and Golden-Snapshot Verification

- [x] 3.1 Add `tests/render_engine_integration.rs` verifying `RenderEngine` across all 6 built-in presets (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) against all 5 `MockScenario` states and all 11 Wave 1 payload fixtures (`narrow_terminal_40.json`, `wide_terminal_160.json`, etc.), asserting strict `display_width <= terminal_width` compliance, monotonic `StyledRun` tiling, column-by-column `hit_test` invariants, OSC 8 hyperlink emission & plain-text degradation, and `--title` purity via `tests/harness/mod.rs`; verify with `cargo test --test render_engine_integration`
- [x] 3.2 Add deterministic golden-snapshot tests in `tests/render_engine_integration.rs` and commit verified golden snapshot files under `tests/snapshots/render_engine/` covering canonical built-in presets (status line plain/ANSI + `--title`), narrow 40-col and wide 160-col fixture renders, and OSC 8 hyperlinks; verify clean match without `UPDATE_SNAPSHOTS` via `cargo test --test render_engine_integration`
- [x] 3.3 Run full workspace quality gates (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `openspec validate wave-6-phase-3-title-renderer-and-golden-verification --strict`, and `decisions.py validate --change wave-6-phase-3-title-renderer-and-golden-verification --strict`) and confirm all checks pass with zero warnings

## Workflow follow-up

- Complete independent Step 2 verification, sync `render-title-and-engine-facade` to main specs, archive `wave-6-phase-3-title-renderer-and-golden-verification`, sync decisions, check off task `2.3` in `openspec/changes/wave-6-layout-and-rendering-engine/tasks.md`, and sync/archive the completed parent `wave-6-layout-and-rendering-engine` wave.
