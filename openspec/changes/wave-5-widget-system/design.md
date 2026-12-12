# Design

## Context

See `proposal.md` for motivation and scope. Wave 5 builds directly on:
- **Wave 2 (`src/config/schema.rs`, `src/config/presets.rs`):** `Config`, `GlobalConfig`, `WidgetInstance` (`fg`, `bg`, `bold`, `dim`, `dim_parens`, `raw`, `merge`, `number_format`, `hide_when`, `priority`, `options: BTreeMap<String, Value>`), `ColorSpec`, `NumberFormatConfig`, `HideCondition` (7 variants), and `widget_ids::ALL`.
- **Wave 3 (`src/ingest/context.rs`, `src/ingest/demand.rs`, `src/ingest/payload.rs`):** `RenderContext` (`StdinPayload`, `TranscriptStart`, `GitInfo`, `MemoryInfo`, `extensions`), `DataDemand`, and `RenderTarget`.
- **Wave 1 (`tests/fixtures/payloads/`):** 11 canonical Antigravity JSON payload fixtures covering `idle`, `working`, `tool_use`, `tool_confirmation_pending`, `quota_buckets_and_cost`, `error`, non-Git VCS, and narrow/wide terminals.

Wave 5 feeds two downstream waves:
- **Wave 6 (`src/render/`):** consumes `WidgetOutput` spans to perform multi-line ANSI + OSC 8 rendering, `--title` plain-text rendering, width-budget truncation, and TUI hit-test span generation.
- **Wave 8 (`src/tui/`):** consumes `WidgetRegistry`, `WidgetDescriptor` / `OptionDescriptor` metadata, and canonical Mock State Scenarios to power the multi-column Widget Gallery, generic live Property Inspector, and Mock State Switcher.

```text
  src/config (Wave 2)            src/ingest (Wave 3)
  WidgetInstance, GlobalConfig   RenderContext, DataDemand
                \                       /
                 v                     v
  +----------------------------------------------------------+
  |                  src/widgets/ (Wave 5)                   |
  |  contract.rs  - Widget trait, WidgetOutput, OutputSpan   |
  |  options.rs   - OptionDescriptor, OptionKind, OptionBag  |
  |  hide.rs      - E7 HideCondition evaluator & HideSignals |
  |  format.rs    - E6 NumberFormat, duration, byte helpers  |
  |  registry.rs  - WidgetRegistry (+ v2 registration seam)  |
  |  mocks.rs     - 5 canonical MockScenario RenderContexts  |
  |  catalog/                                                |
  |    agent.rs   - agent_state, tool_confirmation,          |
  |                 activity, subagents, tasks               |
  |    modes.rs   - modes, cycle_mode, sandbox, vim_mode     |
  |    session.rs - conversation_title, account,             |
  |                 cli_version, session_info, session_clock |
  |    env.rs     - cwd, terminal_width, memory              |
  |    model.rs   - model, context_window, context_bar       |
  |    budget.rs  - tokens, quota, cost                      |
  |    git.rs     - git_status, git_branch, git_changes,     |
  |                 git_worktree, git_remote                 |
  |    layout.rs  - custom_text, custom_symbol, separator,   |
  |                 flex_spacer, link                        |
  +----------------------------+-----------------------------+
                               |
                +--------------+--------------+
                v                             v
      src/render/ (Wave 6)          src/tui/ (Wave 8)
      ANSI/OSC 8 + --title          Gallery + Generic Inspector
```

## Goals / Non-Goals

**Goals:**
- Define a zero-ANSI, span-based widget contract (`Widget` trait + `WidgetOutput`) that renders identically across `statusLine`, `--title`, and TUI previews.
- Expose static, compile-time-checked `WidgetDescriptor` and `OptionDescriptor` metadata so Wave 8 edits widget options generically without per-widget UI code.
- Implement all 33 canonical v1 widgets (preserving all 22 Wave 2 IDs + 11 high-frequency standalone IDs) organized cleanly by architectural domain.
- Centralize `E7` conditional hiding, `E6` numeric/duration/byte formatting, and deterministic 5-state mock scenarios for pure, I/O-free testing and live TUI previews.
- Preserve clean registration and context-extension seams for v2 widgets (`B2`–`B5`, `C4`, `D4`).

**Non-Goals:**
- Emitting raw ANSI SGR or OSC 8 escape bytes, terminal width truncation, or multi-line layout math (owned by Wave 6).
- Performing filesystem or subprocess I/O inside widgets (all external data enters via Wave 3 `RenderContext`).
- Implementing v2 widgets (`B2`–`B5`, `C4`, `D4`) or TUI rendering code (owned by Wave 8).

## Decisions

### Decision 1: Additive 33-Widget Canonical Catalog (Open Question 1 — Option B)
- **Choice:** Keep all 22 existing `widget_ids::ALL` entries fully supported and add 11 high-frequency standalone canonical widget IDs for 33 total v1 widgets:
  - Agent/Modes/Session/Env (17): existing `agent_state`, `tool_confirmation`, `activity`, `modes`, `session_info`, `session_clock`, `cwd`, `terminal_width`, `memory` + new `subagents`, `tasks`, `cycle_mode`, `sandbox`, `vim_mode`, `conversation_title`, `account`, `cli_version`.
  - Model/Context/Budget (6): `model`, `context_window`, `context_bar`, `tokens`, `quota`, `cost`.
  - Git VCS (5): existing `git_status`, `git_worktree`, `git_remote` + new `git_branch`, `git_changes`.
  - Layout & Composition (5): existing `custom_text`, `separator`, `flex_spacer`, `link` + new `custom_symbol`.
- **Rationale:** Users frequently place signals like `vim_mode`, `conversation_title` (especially in `--title`), `git_branch`, `git_changes`, `subagents`, and `custom_symbol` independently on separate lines or sides of a flex spacer. Keeping the 22 existing IDs preserves 100% compatibility with Wave 2 presets and configs while making `widget_ids::ALL` and `DataDemand` updates strictly additive.
- **Alternative Considered:** Option A (strictly 22 composite widgets with sub-fields selectable only via options). Rejected because high-frequency signals deserve 1-click gallery placement and independent styling/positioning.
- **Recorded Decision:** `D-001`.

### Decision 2: Declarative Rust `WidgetDescriptor` and `OptionDescriptor` Schema (Open Question 2 — Option A)
- **Choice:** Every `Widget` returns a static `WidgetDescriptor` containing:
  - Identity & discovery: `id`, `display_name`, `description`, `category: WidgetCategory` (`AgentRuntime`, `ModesControl`, `SessionIdentity`, `WorkspaceHost`, `ModelContext`, `UsageBudget`, `GitVcs`, `LayoutComposition`), and `keywords: &'static [&'static str]`.
  - Typed option descriptors: `options: &'static [OptionDescriptor]` where `OptionKind` covers `Bool`, `Enum { variants }`, `MultiSelect { variants }`, `Int { min, max, step }`, `Text { placeholder, max_len }`, `Glyph { presets }` (used for `"icon"` and `custom_symbol`), and `Color` (`ColorSpec`).
  - Capabilities & hiding: `supported_hide_conditions: &'static [HideCondition]`, `supports_raw`, `supports_dim_parens`, `supports_number_format`, `supports_hyperlink`, and `is_layout_element`.
  - Option reads use a tolerant `OptionBag` helper over `WidgetInstance.options` that never panics on wrong JSON types, unknown keys, or out-of-range numbers.
- **Rationale:** Gives Wave 8's Property Inspector exact metadata for controls, bounds, and applicable `E7` checkboxes with compile-time checking and zero runtime JSON-Schema parsing overhead.
- **Alternative Considered:** Option B (emitting JSON Schema strings per widget). Rejected due to unnecessary parser complexity in Wave 8 and weaker static guarantees.
- **Recorded Decision:** `D-002`.

### Decision 3: Dynamic Multi-Bucket Quota Resolution for `A7` (Open Question 3 — Option A)
- **Choice:** `quota` supports a `selection` enum option with four deterministic modes:
  1. `active_model` *(default)*: resolves `payload.model.id` in `payload.quota`; if absent, falls back to `lowest_remaining` (preferring non-disabled buckets unless all buckets are disabled).
  2. `lowest_remaining`: picks the bucket with the smallest `remaining_fraction` (or smallest `remaining_amount` when fractions are absent), breaking ties deterministically by bucket key.
  3. `specific`: matches the configured `bucket` option (exact match, then case-insensitive fallback); reports `no_data` if not found.
  4. `all`: renders a sorted compact summary across buckets capped by `max_buckets` (default `3`, range `1..=8`).
  - Additional options: `show_reset` (`bool`, formatting `reset_in_seconds` as compact durations like `4h30m`), `unit` (`percent | amount`), `show_bucket_name` (`auto | always | never`), and `warn_threshold` / `critical_threshold` percentages.
- **Rationale:** Adapts cleanly to arbitrary future model IDs in Antigravity's `quota` map while surfacing the active model's quota by default.
- **Alternative Considered:** Option B (only `lowest_remaining` and `specific`). Rejected because showing the currently active model's bucket is the most common user expectation.
- **Recorded Decision:** `D-003`.

### Decision 4: Structured `WidgetOutput` Spans and Sanitized Hyperlinks (Open Question 4 — Option A)
- **Choice:** `Widget::render` returns `WidgetOutput`:
  - `WidgetOutput::Hidden` (when suppressed by `E7` or unavailable data),
  - `WidgetOutput::FlexSpacer` (for `flex_spacer`, signaling expanding layout space to Wave 6), or
  - `WidgetOutput::Visible(RenderedSegment)` containing `spans: Vec<OutputSpan>`, `is_separator: bool`, and optional semantic severity (`Normal | Info | Success | Warning | Critical`).
  - Each `OutputSpan` contains `{ text: String, role: SpanRole (Normal | Icon | Label | Value | Paren | Muted), fg_hint: Option<ColorSpec>, bold_hint: Option<bool>, dim_hint: Option<bool>, hyperlink: Option<String> }`, plus a `plain_text()` helper that concatenates span texts with zero escape sequences.
  - Hyperlinks are supported by `git_status` (opt-in `hyperlink: bool`, default `false`; when `true`, `Widget::demand` also requests `git_remote`), `git_branch` (opt-in `hyperlink: bool`, default `false`; requests `git_remote`), `git_remote` (default `hyperlink: true`), and `link` (`D3`, configured `url` + `label`, degrading to `label` or host/URL in plain-text `--title`).
  - All hyperlink URLs are sanitized (rejecting empty/whitespace strings, stripping ASCII control chars `0x00..=0x1F` and `0x7F`, and validating `http://`/`https://` for Git remotes).
- **Rationale:** Keeps Wave 5 100% escape-free, lets Wave 6 measure grapheme display width accurately and emit OSC 8 only in `statusLine` mode, and guarantees zero control-character leakage in `--title` mode.
- **Alternative Considered:** Option B (emitting raw OSC 8 escape strings inside Wave 5 and stripping in Wave 6). Rejected because it forces escape parsing in both width calculation and plain-text rendering.
- **Recorded Decision:** `D-004`.

### Decision 5: Centralized `E7` Hiding, Shared `E6` Formatting, and 5 Mock State Scenarios
- **Choice:**
  - `HideSignals` (`is_zero`, `no_vcs`, `no_data`, `is_empty`, `is_default_value`, `is_idle`) are produced by widgets and evaluated uniformly against `WidgetInstance.hide_when` (plus optional `merge_target_hidden: bool` passed by Wave 6 during line composition).
  - Shared `E6` numeric formatting (`format_number`, `format_tokens`, `format_currency`, `format_percent`, `format_duration`, `format_bytes`) respects `WidgetInstance.number_format.unwrap_or(globals.number_format)` across all numeric widgets.
  - Five built-in `MockScenario` presets (`Idle`, `Working`, `ToolConfirm`, `HighContext`, `Error`) construct complete deterministic `RenderContext` values (including `TranscriptStart`, `GitInfo` with core/worktree/remote, and `MemoryInfo`) without reading disk or spawning processes.
- **Rationale:** Eliminates duplicated hide/formatting logic across 33 widgets and guarantees consistent Wave 8 Gallery and bottom-bar previews.

### Decision 6: Architectural Four-Phase Decomposition
- **Choice:** Decompose `wave-5-widget-system` into four atomic phases grouped by architectural domain:
  1. `wave-5-phase-1-widget-contract-registry-and-mocks` — Core widget trait, `WidgetDescriptor`/`OptionDescriptor` schema, `WidgetOutput`/`OutputSpan`, `E7` hide evaluator, shared `E6` number/duration/byte formatters, `WidgetRegistry` (+ v2 extension seam), 5 canonical Mock State Scenarios, and additive `widget_ids::ALL` + `DataDemand` support for the 11 new IDs and `git_status`/`git_branch` hyperlink demand.
  2. `wave-5-phase-2-agent-session-and-env-widgets` — Runtime, control mode, session/transcript, and workspace/host environment widgets (`agent_state`, `tool_confirmation`, `activity`, `subagents`, `tasks`, `modes`, `cycle_mode`, `sandbox`, `vim_mode`, `conversation_title`, `account`, `cli_version`, `session_info`, `session_clock`, `cwd`, `terminal_width`, `memory`).
  3. `wave-5-phase-3-model-context-and-budget-widgets` — Model, context occupancy, and usage/budget telemetry widgets (`model`, `context_window`, `context_bar`, `tokens`, `quota`, `cost`) sharing `E6` numeric/threshold formatting and dynamic quota bucket resolution.
  4. `wave-5-phase-4-git-and-layout-composition-widgets` — Git VCS widgets (`git_status`, `git_branch`, `git_changes`, `git_worktree`, `git_remote`) + layout/composition widgets (`custom_text`, `custom_symbol`, `separator`, `flex_spacer`, `link`) + full 33-widget catalog, demand, preset, and mock/fixture integration suite.
- **Rationale:** Aligns module boundaries with shared data sources and formatting subsystems rather than an artificial native-vs-extra split. Phases 2, 3, and 4 all depend cleanly on Phase 1 only.
- **Recorded Decision:** `D-005`.

## Risks / Trade-offs

- **Additive `widget_ids::ALL` expansion touches Wave 2/3 files in Phase 1** -> Mitigated by keeping all 22 existing IDs and behavior unchanged, adding only the 11 new constants and `DataDemand` match arms with regression tests verifying all existing Wave 2/3 tests remain green.
- **33 widgets increase option surface area** -> Mitigated by sharing a reusable `OptionBag`, standard option descriptors (e.g., `"icon"` `Glyph` option), and uniform `E6`/`E7` helpers across every domain module.
- **Wave 5 vs. Wave 6 boundary for `merge_target_hidden` and `raw`/`minimalist`** -> Mitigated by having widgets respect `effective_raw = instance.raw.unwrap_or(globals.minimalist)` when producing spans (omitting decorative labels/icons) while accepting a `RenderEvalOptions { merge_target_hidden: bool, .. }` parameter so Wave 6 drives neighbor-dependent merge hiding cleanly during line assembly.
- **Cross-platform `cwd` formatting (`~` expansion, Windows `\` vs. POSIX `/`)** -> Mitigated by normalizing path separators safely and accepting optional home directory injection in unit tests so tests are deterministic across macOS, Linux, and Windows.
