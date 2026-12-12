# Design

## Context

See `proposal.md` and parent wave `openspec/changes/wave-5-widget-system/design.md`. This phase establishes the entire foundational API layer under `src/widgets/` and applies the strictly additive 11-ID expansion in `src/config/schema.rs` and Git demand rules in `src/ingest/demand.rs` so Phases 2, 3, and 4 can implement all 33 built-in widgets against stable, tested contracts.

## Goals / Non-Goals

**Goals:**
- Deliver clean, well-documented, `unsafe`-free Rust modules under `src/widgets/`: `contract.rs`, `options.rs`, `hide.rs`, `format.rs`, `registry.rs`, `mocks.rs`, and `mod.rs` re-exports.
- Keep all widget metadata (`WidgetDescriptor`, `OptionDescriptor`, `OptionKind`, `OptionDefault`) `'static` and const-constructible so built-in widgets incur zero per-render metadata allocation.
- Ensure `WidgetRegistry::demand_for_config` bridges both built-in `DataDemand::from_config` and per-widget `Widget::demand` (supporting v2 custom widgets seamlessly).
- Keep all 22 existing `widget_ids` and all existing Wave 1–4 tests 100% passing.

**Non-Goals:**
- Registering concrete built-in catalog widgets in `WidgetRegistry::with_builtins()` (added in Phases 2–4).
- Implementing ANSI SGR / OSC 8 emission or width layout math (Wave 6).

## Decisions

### Module Layout (`src/widgets/`)
- `src/widgets/contract.rs`: `WidgetCategory`, `SpanRole`, `Severity`, `OutputSpan`, `RenderedSegment`, `WidgetOutput`, `RenderEvalOptions`, `WidgetCapabilities`, `WidgetDescriptor`, `Widget` trait, and `effective_raw(instance, globals)` helper.
- `src/widgets/options.rs`: `EnumVariant`, `OptionKind`, `OptionDefault`, `OptionDescriptor`, reusable `ICON_OPTION` constant, and `OptionBag<'a>` tolerant reader (`get_bool`, `get_bool_any`, `get_int`, `get_str`, `get_non_empty_str`, `get_enum`, `get_multi_select`, `get_color`).
- `src/widgets/hide.rs`: `HideSignals` (with `from_context(ctx)`) and `should_hide(conditions, signals, eval)`.
- `src/widgets/format.rs`: `effective_number_format`, `format_u64`, `format_f64`, `format_currency_usd`, `format_percent`, `format_duration_secs`, `format_bytes_iec`, and `sanitize_hyperlink_url(raw, require_http_scheme)`.
- `src/widgets/registry.rs`: `RegistryError`, `WidgetRegistry` (`new`, `with_builtins`, `register`, `get`, `descriptor`, `all_descriptors`, `by_category`, `search`, `len`, `is_empty`, `demand_for_config`, `render_widget`).
- `src/widgets/mocks.rs`: `MockScenario` (`Idle`, `Working`, `ToolConfirm`, `HighContext`, `Error`) with `ALL`, `id`, `display_name`, `description`, `FromStr`, and `build_context() -> RenderContext`.
- `src/widgets/mod.rs`: public module declarations and clean re-exports of the core contract types.

### Additive Wave 2 & Wave 3 Updates
- `src/config/schema.rs`: add constants `SUBAGENTS`, `TASKS`, `CYCLE_MODE`, `SANDBOX`, `VIM_MODE`, `CONVERSATION_TITLE`, `ACCOUNT`, `CLI_VERSION`, `GIT_BRANCH`, `GIT_CHANGES`, `CUSTOM_SYMBOL` and append them to `widget_ids::ALL` (33 total).
- `src/ingest/demand.rs`:
  - `GIT_STATUS`: existing `git_core` + `git_diff_stats` (unless disabled) + `git_remote = true` when `options.hyperlink == true`.
  - `GIT_BRANCH`: `git_core = true` + `git_remote = true` when `options.hyperlink == true`.
  - `GIT_CHANGES`: `git_core = true`, `git_diff_stats = true` (unless disabled).

### Deterministic Mock Timestamps & Rich Contexts
- Fixed anchor `MOCK_NOW_EPOCH_MS` (e.g., `2026-12-12T10:30:00Z`) and deterministic `TranscriptStart::Available` offsets per scenario (`Idle`: 8m, `Working`: 24m, `ToolConfirm`: 14m, `HighContext`: 1h18m, `Error`: 32m) so snapshot/unit assertions are 100% deterministic across machines and timezones.
- All 5 scenarios populate `GitInfo` (`core`, `worktree`, `remote` including fork info in at least one scenario), `MemoryInfo`, multi-bucket `quota`, `cost`, `subagents`, `vim`, `cycle_mode`, `sandbox`, `email`, `plan_tier`, and `conversation_title`.

## Risks / Trade-offs

- **Existing Wave 2 test checking exact count or list of `widget_ids::ALL`** -> Check `tests/config_schema.rs` and unit tests in `src/config/schema.rs` during implementation and update count assertions if any assert `22` while verifying all original 22 IDs remain present.
- **Float edge cases (`NaN`, `inf`, `-0.0`) in `E6` formatters** -> Explicitly guard non-finite values and `-0.0` normalization in `format.rs` with dedicated unit tests.
