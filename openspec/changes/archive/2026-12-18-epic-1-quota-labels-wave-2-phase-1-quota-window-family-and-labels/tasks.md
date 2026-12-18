# Tasks

## 1. Quota Window Filtering, Family Matching, and Human Labels

- [x] 1.1 Update `src/widgets/catalog/budget.rs` to add the orthogonal `window` option (`"5h"` default, `"weekly"`, `"any"`) with TUI-ready descriptions in `QUOTA_OPTIONS`, expand `QUOTA_BUCKET_NAME_MODES` to `auto`/`human`/`raw`/`never` (updating `QUOTA_SELECTIONS` and `show_bucket_name` descriptions), implement case-insensitive `-5h` and `-weekly`/`-7d` suffix classification and window filtering (bypassing for `selection: "specific"`, retaining all buckets on legacy windowless payloads, hiding as `no_data` when a windowed payload lacks the requested window), and upgrade `selection: "active_model"` to exact/ASCII-ci `model.id` -> Gemini/3P family (`model.id` falling back to `model.display_name`) -> lowest-remaining non-disabled resolution; verify with `cargo test --lib widgets::catalog::budget`.
- [x] 1.2 Implement `QuotaWidget::default_label` (`"5h"` / `"7d"` / `"quota"` / `""` single-mention matrix including suffix-derived `specific` defaults) and 4-mode `show_bucket_name` rendering (`auto`, `human`, `raw` with transparent legacy `"always"` alias, and `never`, emitting family-only `"3P"`/`"Gemini"` in fixed-window `"all"`, full `"3P 5h"`/`"Gemini 7d"` in `"any"` or `"human"`, raw `<key>: ` for unrecognized keys or `"raw"`, and zero raw-key leakage on single-bucket `"auto"` fallback) plus thorough unit tests in `src/widgets/catalog/budget.rs`; verify with `cargo test --lib widgets::catalog::budget`.

## 2. Integration Tests, Preset Snapshot Alignment, and Quality Gates

- [x] 2.1 Update and expand `tests/widgets_model_budget.rs` with integration coverage for live 4-bucket Antigravity payloads across `window` (`5h`, `weekly`, `any`, missing-window hiding), `active_model` Gemini/3P family resolution (`model.id`, `display_name` fallback, absent model fallback), legacy windowless exact-ID preservation (`quota_buckets_and_cost.json`), single-mention `"all"` formatting, `show_bucket_name` (`auto`, `human`, `raw`, legacy `"always"`, `never`), explicit `label: ""` / custom label override, and `raw` mode suppression; verify with `cargo test --test widgets_model_budget`.
- [x] 2.2 Update `tests/snapshots/render_engine/preset_detailed_working_100.snap` for `QuotaWidget`'s default `"5h"` label and verify full repository checks pass cleanly (`cargo fmt --check`, `cargo clippy --all-targets`, `cargo test --lib widgets::catalog::budget`, `cargo test --test widgets_model_budget --test render_engine_integration`, and `cargo test`).

## Workflow follow-up

- Run independent higher-tier Step 2 verification before syncing specs and archiving `epic-1-quota-labels-wave-2-phase-1-quota-window-family-and-labels`.
- Mark task `2.1` in `openspec/changes/epic-1-quota-labels-wave-2-quota-modes/tasks.md` after archive and decision sync.
