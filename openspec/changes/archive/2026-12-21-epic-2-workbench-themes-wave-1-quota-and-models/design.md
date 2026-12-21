# Design

## Context

See `proposal.md` for Wave 1 motivation and scope, and `specs/` for the normative contracts across `quota-multi-instance-and-google-models`, `quota-window-and-family-modes`, `widgets-model-context-and-budget`, `widget-contract-and-mocks`, `host-diagnostics-and-doctor-checks`, and `tui-gallery-inspector-and-interaction`.

Codebase inspection of the existing implementation revealed four concrete root causes addressed by this wave:
1. **Narrow Quota Key & Family Parsing (`src/widgets/catalog/budget.rs`):** `split_bucket_window_suffix` only strips `-5h`, `-weekly`, and `-7d`, `select_active_model_bucket` only checks `"gemini-"` and `"3p-"` prefixes, `classify_model_family` only checks `"gemini"`, and `filter_buckets_by_window` falls back to returning all buckets unfiltered whenever `has_windowed == false`—even if a bucket has `reset_in_seconds > 18_000` (>5h).
2. **Duplicate Model Effort Suffix & Outdated Mocks (`src/widgets/catalog/model.rs`, `src/widgets/mocks.rs`):** `ModelWidget::render` unconditionally appends `" (<effort>)"` whenever `show_effort` is true and `model.effort` is non-empty, doubling suffixes on live Antigravity names like `"Gemini 4 Hydrogen (Low)"`. Meanwhile `MockScenario::{Working, HighContext, Error}` emit Claude Opus 4.1 / Sonnet 4.5 (`200_000` ctx) and `Idle`/`ToolConfirm` emit Gemini 2.5 Pro.
3. **Silent Stale Hook Binary Drift (`src/host/doctor.rs`, `src/tui/host_tab.rs`):** `diagnose_host` verifies that the hook's leading executable token resolves and is executable, but never compares the resolved executable against `CommandEnv::current_exe`. Meanwhile `CommandStrategy::Auto` re-emits bare `"agy-statusline"` whenever any stale copy exists on `PATH`, making it hard to repoint hooks at a newer binary from `[Host: agy]`.
4. **No-op Inspector `[Apply]` Row (`src/tui/inspector.rs`, `src/tui/interaction.rs`):** On placed `StatusLineWidget` and `TitleWidget` targets, `build_inspector_rows` renders `InspectorRow::ActionApply`, whose handler does nothing except set a status toast, while users trying to place a second `quota` widget have no direct `[+ Duplicate]` action and only subtle `(Gallery)` vs `(Line 1 #2)` preview headers.

## Goals / Non-Goals

**Goals:**
- Guarantee strict isolation between `window: "5h"` and `window: "weekly"` `quota` instances across delimited/bare/metadata-tagged keys and `> 18_000s` reset durations, while preserving legacy `quota_buckets_and_cost.json` (`16_200s`) and live `3p-5h` (`reset_in_seconds: None`).
- Deduplicate trailing `(<effort>)` suffixes in `ModelWidget` and migrate all five `MockScenario` states and mock-driven golden snapshots to Google's **Gemini Neon**, **Gemini Carbon**, and **Gemini Helium** (`1_048_576` context window).
- Detect stale or mismatched installed `agy-statusline` hook binaries strictly read-only (zero subprocesses) inside `diagnose_host` and expose a one-action refresh to the running executable in `[Host: agy]`.
- Replace Inspector's no-op `[Apply]` with `[+ Duplicate]` (cloning and focusing at `widget_index + 1`) and unmistakable `Draft:` vs. `Placed:` preview headers.

**Non-Goals:**
- Introducing `ThemeKind`, `ThemePalette`, Nerd Font detection, or TUI chrome decluttering (deferred to Waves 2–4).
- Rewriting the 11 legacy Wave 1 replay fixtures under `tests/fixtures/payloads/` or removing targeted `3p-*` third-party quota routing unit tests.
- Spawning external subprocesses inside `diagnose_host` (violates the read-only non-executing contract and risks latency/test-script breakage).

## Decisions

### Decision 1: Broadened `QuotaWidget` Tokenization, Gemini Family Names & `18_000s` Guard (D-001)
- **Choice:**
  - Broaden `classify_bucket_window` / `split_bucket_window_suffix` in `src/widgets/catalog/budget.rs` to inspect both the bucket key and optional `extra` metadata (`window`, `period`, `interval`):
    - Tokenize/strip case-insensitively across `-`, `_`, `/`, `:`, and whitespace delimiters, plus bare keys: `5h` / `5hr` / `5hour` -> `QuotaWindow::FiveHour`; `weekly` / `7d` / `week` -> `QuotaWindow::Weekly`.
  - Broaden family prefix matching in `parse_known_bucket_key` and `select_active_model_bucket` to match `gemini` / `3p` followed by any supported delimiter (`-`, `_`, `/`, `:`), and extend `classify_model_family` to classify model names containing `"gemini"`, `"neon"`, `"carbon"`, `"helium"`, or `"hydrogen"` (case-insensitive) as `"gemini"`.
  - Enforce `FIVE_HOUR_MAX_RESET_SECS: u64 = 18_000` whenever `selection != "specific"`:
    - When `has_windowed == true`: filter to matching `QuotaWindow`, and for `window == "5h"` also reject buckets with `reset_in_seconds.is_some_and(|s| s > 18_000)` (retaining `None` so live `3p-5h` still renders).
    - When `has_windowed == false` (windowless payload):
      - `window == "5h"` retains buckets with `reset_in_seconds.is_none_or(|s| s <= 18_000)` (preserving `quota_buckets_and_cost.json`'s `16_200s` and `None` fixtures while hiding as `no_data` if only `> 18_000s` buckets exist).
      - `window == "weekly"` restricts to buckets with `reset_in_seconds.is_some_and(|s| s > 18_000)` when any exist, otherwise retains all legacy windowless buckets.
  - In `src/widgets/catalog/model.rs`, before appending `(<effort>)`, inspect whether the chosen model name already ends with a parenthesized token matching the full effort string or its canonical abbreviation (`abbreviate_effort`) case-insensitively (e.g., `(Low)` / `(L)` for `effort: "low"`), and skip appending if matched.
- **Rationale:** Covers both malformed/variant quota keys and un-suffixed >5h buckets without breaking existing live (`3p-5h` with `reset_in_seconds: None`) or legacy (`quota_buckets_and_cost.json`) payloads, and eliminates `"Gemini 4 Hydrogen (Low) (low)"` / `"(L)"` duplication.
- **Alternatives Considered:**
  - *Keep strict hyphen-only `-5h`/`-weekly` parsing:* Fails on `_5h`, `-5hr`, bare `5h`, or metadata-tagged buckets.
  - *Reject `reset_in_seconds: None` under `window: "5h"`:* Breaks live Antigravity `3p-5h` payloads that omit `reset_in_seconds`.

### Decision 2: Google Gemini Neon / Carbon / Helium `MockScenario` Lineup & Pinned Legacy Fixtures (D-002)
- **Choice:** Update all five builders in `src/widgets/mocks.rs` to Google's current model lineup with `context_window_size: Some(1_048_576)` and proportionally scaled token counts preserving existing percentage/warning/critical states:
  - `Idle`: `id: "gemini-helium"`, `display_name: "Gemini Helium"`, `effort: "low"`, `2.2%` used, `gemini-5h: 92%`
  - `Working`: `id: "gemini-neon"`, `display_name: "Gemini Neon"`, `effort: "high"`, `37.0%` used, `gemini-5h: 84%` (with `gemini-weekly: 79%`)
  - `ToolConfirm`: `id: "gemini-carbon"`, `display_name: "Gemini Carbon"`, `effort: "medium"`, `4.8%` used, `gemini-5h: 74%`
  - `HighContext`: `id: "gemini-neon"`, `display_name: "Gemini Neon"`, `effort: "xhigh"`, `88.4%` used (`exceeds_200k_tokens: true`), `gemini-5h: 24%` (Warning), `gemini-weekly: 42%`
  - `Error`: `id: "gemini-carbon"`, `display_name: "Gemini Carbon"`, `effort: "high"`, `98.2%` used (`exceeds_200k_tokens: true`), `gemini-5h: 5%` (Critical), `gemini-weekly: 12%`
  - Keep all 11 legacy replay fixtures in `tests/fixtures/payloads/` pinned untouched (preserving `tests/replay_smoke.rs` and `tests/ingest_payload_and_demand.rs` regression coverage), keep dedicated `3p-*` quota routing tests in `src/widgets/catalog/budget.rs` and `tests/widgets_model_budget.rs`, and update mock-driven unit tests and `tests/snapshots/render_engine/preset_*`.
- **Rationale:** Ensures every TUI preview and preset golden snapshot showcases Gemini Neon/Carbon/Helium with realistic 1M context windows and working Warning/Critical quota states before Waves 2–4 build new theme snapshots on top.
- **Alternatives Considered:**
  - *Rewrite legacy replay fixtures in `tests/fixtures/payloads/`:* Churns unrelated Wave 1 replay snapshots and sacrifices backward-compatibility coverage for legacy payload shapes.

### Decision 3: Pure Read-Only Canonical Path & Metadata Stale-Hook Diagnostics + One-Action Refresh (D-003)
- **Choice:**
  - Add `diagnostic_codes::HOOK_COMMAND_STALE = "hook.command_stale"` in `src/host/doctor.rs` (re-exported via `src/host/mod.rs`).
  - Inside `check_command_executability`, return the resolved `PathBuf` when an executable is found; when `matches!(state, HookState::Installed(_) | HookState::InstalledDisabled(_))` and `env.current_exe` is `Some(cur)`, canonicalize both paths via `fs::canonicalize` without executing any subprocess.
  - If the canonical paths differ, emit a `DiagnosticSeverity::Warn` diagnostic with code `hook.command_stale`, naming the resolved hook binary and `current_exe` (plus optional older/newer mtime or byte-size delta note from `fs::metadata`) and actionable remediation.
  - In `src/tui/host_tab.rs`, when refreshing/installing a hook while `hook.command_stale` is present (or via a dedicated `[Point Hook to Current Binary]` / smart install action when `PATH` resolves to a different binary than `current_exe`), format the command with `CommandStrategy::AbsolutePath(current_exe)` so installing/refreshing genuinely switches the hook off the stale `PATH` copy.
- **Rationale:** Keeps `diagnose_host` instant, sandbox-safe, and strictly non-executing (preserving existing dummy-script tests), and catches stale local rebuilds sharing the same Cargo semver (`0.2.0`) that a `--version` check would miss.
- **Alternatives Considered:**
  - *Spawn `<resolved_binary> --version` with a 250ms timeout inside `diagnose_host`:* Adds subprocess startup overhead on `[Host: agy]` open, breaks the non-executing guarantee of `diagnose_host`, and cannot distinguish two `0.2.0` binaries built from different commits.

### Decision 4: Inspector `[+ Duplicate]` Action & Explicit Draft vs. Placed Headers (D-004)
- **Choice:**
  - Replace `InspectorRow::ActionApply` on `StatusLineWidget` and `TitleWidget` targets in `src/tui/inspector.rs` with `InspectorRow::ActionDuplicateBarWidget` and `InspectorRow::ActionDuplicateTitleWidget` rendered as `[+ Duplicate]`.
  - Add `duplicate_bar_widget(app, line_index, widget_index)` and `duplicate_title_widget(app, widget_index)` in `src/tui/interaction.rs` that clone the inspected `WidgetInstance`, insert it at `widget_index + 1` via `app.mutate_config(...)` (full undo/redo support), and move selection + `app.inspector.target` to the newly inserted copy.
  - Update `render_inspector_preview` headers to clearly distinguish `Draft: <Display Name> (Gallery)` from `Placed: <Display Name> (Line N #M)` and `Placed: <Display Name> (Title #M)`.
- **Rationale:** Eliminates the misleading no-op `[Apply]` row, makes paired `5h` + `weekly` `quota` setup a two-step workflow (`[+ Duplicate]` -> toggle `Quota Window`), and prevents users from accidentally editing a Gallery draft thinking it modifies a placed bar widget.
- **Alternatives Considered:**
  - *Keep `[Apply]` alongside `[+ Duplicate]`:* Retains a confusing no-op button because Inspector edits already apply live.
  - *Append duplicated widget to the end of the line:* Forces extra reordering steps when creating adjacent paired widgets like `5h` and `7d` quota.

### Decision 5: Atomic Three-Phase Decomposition (D-005)
- **Choice:** Decompose `epic-2-workbench-themes-wave-1-quota-and-models` into three sequential Tier 3 phases carrying the verbatim `<wave-prefix>` (`epic-2-workbench-themes-wave-1`):
  1. `epic-2-workbench-themes-wave-1-phase-1-quota-isolation-and-model-dedup` — `QuotaWidget` broadened window/family/metadata classification + `18_000s` guard, `ModelWidget` trailing effort deduplication, and unit/integration widget tests.
  2. `epic-2-workbench-themes-wave-1-phase-2-google-model-mocks-and-snapshots` — `MockScenario` migration to Google Gemini Neon/Carbon/Helium (`1_048_576` ctx), tuned `gemini-5h` severity headroom, and mock/preset snapshot updates while preserving legacy fixtures and `3p-*` tests.
  3. `epic-2-workbench-themes-wave-1-phase-3-stale-hook-diagnostics-and-inspector-ux` — Read-only `hook.command_stale` binary mismatch detection in `src/host/doctor.rs`, one-action refresh to `current_exe` in `[Host: agy]`, Inspector `[+ Duplicate]` (`widget_index + 1`), explicit `Draft:` vs. `Placed:` headers, and host/TUI tests.
- **Rationale:** Keeps behavioral widget changes, golden snapshot updates, and host/TUI UX changes cleanly isolated so each phase has a crisp diff and fast targeted test gate.
- **Alternatives Considered:**
  - *Merge Phases 1 and 2:* Mixes core quota/model algorithm review with bulk mock/snapshot diff churn.

## Risks / Trade-offs

- **[Changing `MockScenario::Working` from `Claude Opus 4.1` (`3p-5h`: 68%) to `Gemini Neon` (`gemini-5h`: 84%) updates `preset_*_working_100.snap` and mock-asserting tests]** → Perform all mock and snapshot updates cleanly in Phase 2 and verify the full `cargo test` suite before Phase 3 begins.
- **[Canonicalizing `env.current_exe` in tests where `current_exe` points to a non-existent dummy path]** → Only emit `hook.command_stale` when `fs::canonicalize` succeeds for both the resolved hook executable and `env.current_exe` (or fall back safely without erroring when `current_exe` is `None` or nonexistent), preventing false positives in synthetic unit tests.
- **[Existing Inspector tests referencing `ActionApply` or `"Preview: ... (Gallery)"` header text]** → Audit `src/tui/inspector.rs` and `tests/tui_*.rs` in Phase 3 to update assertions cleanly to `[+ Duplicate]` and `Draft:`/`Placed:` headers.
