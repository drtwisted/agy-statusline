# Tasks

## 1. Cached OS Nerd Font Detection & RenderOptions / CliEnv Wiring

- [x] 1.1 Add `src/render/nerd_font.rs` (`NERD_FONT_ENV_KEY`, `parse_nerd_font_env`, `is_nerd_font_filename`, `detect_nerd_font_in_dirs` bounded to depth 3 / 2000 entries, `default_os_font_dirs`, `detect_nerd_font_cached`), re-export in `src/render/mod.rs`, add `nerd_font_override`, `nerd_font_detected`, `.with_nerd_font()`, `.with_nerd_font_detected()`, and `resolve_nerd_font(&GlobalConfig)` to `RenderOptions` (`src/render/pipeline.rs`), add `nerd_font_detected`, `.with_nerd_font_detected()`, and `"AGY_STATUSLINE_NERD_FONT"` capture to `CliEnv` (`src/cli/mod.rs`), add unit tests in `src/render/nerd_font.rs`, `src/render/pipeline.rs`, and `src/cli/mod.rs` covering positive/negative filenames, depth/entry bounds, env override parsing, and `RenderOptions`/`CliEnv` precedence, and verify `cargo test --lib render::nerd_font && cargo test --lib render::pipeline && cargo test --lib cli::` passes.

## 2. Widget Contract, `push_icon_prefix` Suppression & All 33 Built-In Icons

- [x] 2.1 Add `pub nerd_font: bool` (default `false`) to `RenderEvalOptions` and `fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> { None }` to `Widget` (`src/widgets/contract.rs`), update `push_icon_prefix` (`src/widgets/catalog/mod.rs`) to return `bool` with `options.icon = ""` suppression and `eval.nerd_font` fallback, wire `default_nerd_icon` and updated `push_icon_prefix` calls across all 8 catalog modules (`agent.rs`, `modes.rs`, `session.rs`, `env.rs`, `model.rs`, `budget.rs`, `git.rs`, `layout.rs` — 28 BMP PUA icons + 5 `None` widgets), update `AgentStateWidget` to derive `has_icon` from `push_icon_prefix`, enrich `ICON_OPTION` presets (`src/widgets/options.rs`), update `RenderEvalOptions` literals (`src/widgets/hide.rs`, `src/render/layout.rs`, `src/render/title.rs`, `src/tui/chrome.rs`, `tests/widget_contract_and_mocks.rs`) with `layout.rs` passing `options.resolve_nerd_font(&config.globals)` and `title.rs` / `tui/chrome.rs` pinned to `nerd_font: false`, and verify `cargo test --lib widgets:: && cargo test --lib render::` passes.

## 3. Integration & Regression Coverage

- [x] 3.1 Add integration tests in `tests/widget_contract_and_mocks.rs`, `tests/render_engine_integration.rs`, and `tests/cli_e2e.rs` verifying all 33 built-in widgets' `default_nerd_icon` coverage and BMP PUA width `1` (28 icons + 5 `None`), `options.icon` precedence (omitted vs. `""` suppression vs. custom override vs. `raw = true`), `AgentStateWidget` ASCII indicator dedup with and without explicit `show_indicator`, `render_title` PUA safeguard under `NerdFontMode::On` / `nerd_font_override = Some(true)`, `ICON_OPTION` BMP presets, and `AGY_STATUSLINE_NERD_FONT` CLI piped rendering, and verify `cargo test --test widget_contract_and_mocks --test render_engine_integration --test cli_e2e` passes.

## 4. End-to-End Workspace Verification

- [x] 4.1 Run `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `openspec validate epic-2-workbench-themes-wave-2-phase-3-nerd-font-detection-and-widget-icons --strict`, and `decisions.py validate --change epic-2-workbench-themes-wave-2-phase-3-nerd-font-detection-and-widget-icons --strict` and confirm all unit, integration, and golden snapshot tests pass with zero warnings or regressions.
