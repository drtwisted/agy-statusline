# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/wave-6-layout-and-rendering-engine/design.md` for the Wave 6 architecture. Phases 1 and 2 delivered `src/render/width.rs` (`strip_ansi`, `display_width_plain`, `truncate_to_width`), `src/render/color.rs`, `src/render/style.rs`, `src/render/pipeline.rs` (`RenderOptions`, `RenderedStatusLine`, `RenderPostProcessor`, `SeparatorRenderer`), and `src/render/layout.rs` (`render_status_line`, `render_status_line_with_hooks`).

Phase 3 completes Wave 6 by delivering the single-line plain-text `--title` renderer (`src/render/title.rs`), exposing a cohesive `RenderEngine` facade in `src/render/mod.rs`, and locking in end-to-end integration and golden-snapshot tests across every preset, mock scenario, and payload fixture.

## Goals / Non-Goals

**Goals:**
- Implement `src/render/title.rs` (`RenderedTitle`, `sanitize_title_text`, `render_title`) guaranteeing zero ANSI/OSC escapes, zero control characters, single-line whitespace normalization, clean omission of hidden/empty widgets, `MergeTargetHidden` chaining, and grapheme-safe `max_length` truncation.
- Export a clean, zero-I/O, `Send + Sync` `RenderEngine` facade in `src/render/mod.rs` ready for Wave 7 CLI modes and Wave 8 Ratatui TUI previews.
- Add comprehensive end-to-end tests in `tests/render_engine_integration.rs` and committed golden snapshots under `tests/snapshots/render_engine/` using the existing `tests/harness/mod.rs` helpers (`assert_golden`, `assert_plain_text_title`, `assert_lines_fit_width`, `all_payload_fixture_names`).

**Non-Goals:**
- Implementing CLI argument parsing, `stdin` piping, or `--title` flag handling in `src/main.rs` (owned by Wave 7).
- Implementing Ratatui widgets or interactive TUI screens (owned by Wave 8).
- Modifying `Cargo.toml` or adding new dependencies.

## Decisions

### Decision 1: Aggressive Plain-Text Sanitization for Both Widget Output and Title Separator
- **Choice:** Implement `sanitize_title_text(input: &str) -> String` in `src/render/title.rs` that: (1) strips ANSI/OSC/DCS/ESC escape sequences via `crate::render::width::strip_ansi`, (2) replaces `\r`, `\n`, `\t` with ASCII space `' '`, (3) drops any remaining Unicode control characters (`ch.is_control()`), and (4) collapses consecutive whitespace into a single space while trimming leading/trailing whitespace. Also sanitize `config.title.separator` (defaulting to `" - "` when `None`, preserving explicit `Some("")`) by stripping ANSI/OSC escapes, replacing `\r`/`\n`/`\t` with `' '`, and dropping remaining control characters while preserving intentional surrounding spaces like `" - "`.
- **Rationale:** Guarantees `--title` output can never break terminal window-title escape framing or fail `assert_plain_text_title`, even if a widget option or user-configured `title.separator` contains ANSI sequences, newlines, or control bytes.
- **Alternatives Considered:** Relying solely on widgets' `sanitize_span_text`. Rejected because custom v2 widgets or user-configured `title.separator` values could still introduce control bytes or ANSI sequences.

### Decision 2: Skipping Layout-Only Elements (`FlexSpacer` & Explicit `separator`) in Title Evaluation
- **Choice:** Evaluate `config.title.widgets` left-to-right via `WidgetRegistry::render_widget` passing `RenderEvalOptions { merge_target_hidden, home_dir }` (preserving `prev_hidden` chaining across content widgets). Ignore `WidgetOutput::Hidden`, `WidgetOutput::FlexSpacer`, and `WidgetOutput::Visible(seg)` where `seg.is_separator` (or whose sanitized text is empty) before joining surviving non-empty widget texts with the sanitized `title.separator`.
- **Rationale:** Window titles have no horizontal column alignment or dual separator model; skipping flex spacers and explicit separators prevents stray pipes or double delimiters when users copy status-line widget lists into `config.title.widgets`.
- **Alternatives Considered:** Rendering explicit `separator` widgets inline alongside `title.separator`. Rejected because it produces duplicate separators such as `"WORKING - | - agy-statusline"`.

### Decision 3: Owned `RenderEngine` Facade Wrapping `WidgetRegistry` and Boxed v2 Hooks
- **Choice:** Define `RenderEngine` in `src/render/mod.rs` holding `registry: WidgetRegistry`, `separator_renderer: Box<dyn SeparatorRenderer>`, and `post_processor: Box<dyn RenderPostProcessor>`, with `RenderEngine::with_builtins()` (`Default`), `RenderEngine::new(registry)`, builder methods `with_separator_renderer(...)` and `with_post_processor(...)`, `registry()` / `registry_mut()` accessors, and `render_status_line(&self, config, ctx, options)` / `render_title(&self, config, ctx, options)`.
- **Rationale:** Gives Waves 7 and 8 a single, ergonomic, `Send + Sync` entry point that supports custom widgets and v2 Powerline/Gradient hooks without exposing low-level module plumbing, while keeping the free functions (`render_status_line`, `render_status_line_with_hooks`, `render_title`) directly callable.
- **Alternatives Considered:** Generic `RenderEngine<S, P>` type parameters. Rejected because Waves 7 and 8 will construct engines dynamically based on runtime config (e.g., enabling v2 hooks only when configured), where trait-object boxing avoids viral generic signatures across CLI and TUI structs.

### Decision 4: Deterministic Golden Snapshots Under `tests/snapshots/render_engine/`
- **Choice:** Commit human-readable golden snapshot files under `tests/snapshots/render_engine/` generated with explicit deterministic `RenderOptions` (`with_color_level(ColorLevel::Truecolor)`, `with_home_dir("/Users/dev")`, explicit `terminal_width_override` or fixture `terminal_width`) and verified with `tests/harness/mod.rs::assert_golden`. Store ANSI snapshots with visible escape notation or exact raw UTF-8 strings (following `tests/snapshots/replay_smoke/` conventions) alongside plain-text and `--title` snapshots so diffs stay transparent and CI-deterministic across macOS/Linux/Windows.
- **Rationale:** Eliminates environment-dependent flakiness (`HOME`, `COLUMNS`, `NO_COLOR`, `COLORTERM`, `TERM`) while locking down regression detection for all 6 presets, narrow/wide terminals, OSC 8 hyperlinks, and `--title`.
- **Alternatives Considered:** Generating snapshots with `RenderOptions::from_env()`. Rejected because developer/CI terminal environment variables would break snapshot reproducibility.

## Risks / Trade-offs

- **Fixture `cwd` paths varying by OS or `$HOME`** -> Mitigated by passing an explicit `RenderOptions::default().with_home_dir(...)` matching fixture paths (or keeping fixture-derived paths deterministic without reading process `HOME`).
- **Golden snapshot brittleness on intentional formatting tweaks** -> Mitigated by reusing `tests/harness/mod.rs::assert_golden` (`UPDATE_SNAPSHOTS=1`) and focusing snapshots on representative canonical presets/scenarios while running invariant assertions (width, monotonic spans, `hit_test`, title purity) across the entire 6x5 + 6x11 matrix.
