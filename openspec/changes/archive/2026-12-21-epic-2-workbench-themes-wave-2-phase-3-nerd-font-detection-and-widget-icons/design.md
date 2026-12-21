# Design

## Context

See `proposal.md` for motivation and parent wave `openspec/changes/epic-2-workbench-themes-wave-2-nerd-font-and-palettes/design.md` (Decisions 3 & 4) for the cross-phase architecture.

Phase 1 added `NerdFontMode` (`Auto`, `On`, `Off`) to `GlobalConfig`. Currently:
- `src/render/` has no OS font-directory detector, `RenderOptions` has no Nerd Font fields, `CliEnv` does not capture `AGY_STATUSLINE_NERD_FONT` or inject cached Nerd Font detection, and `src/render/layout.rs` / `src/render/title.rs` / `src/tui/chrome.rs` construct `RenderEvalOptions` without a `nerd_font` toggle.
- `Widget` in `src/widgets/contract.rs` has no `default_nerd_icon` method, `push_icon_prefix` in `src/widgets/catalog/mod.rs` only inspects `options.icon` and returns `()`, `AgentStateWidget` computes `has_icon` independently from `options.icon`, and `ICON_OPTION` in `src/widgets/options.rs` only contains ASCII/emoji presets.

## Goals / Non-Goals

**Goals:**
- Implement `src/render/nerd_font.rs` with `AGY_STATUSLINE_NERD_FONT` env parsing, `OnceLock<bool>`-cached bounded OS font-dir scanning (max depth `3`, entry visit cap `2000`, zero subprocesses), and pure testable `detect_nerd_font_in_dirs(&[PathBuf]) -> bool`.
- Wire `nerd_font_override`, `nerd_font_detected`, and `resolve_nerd_font(&GlobalConfig) -> bool` onto `RenderOptions` and `nerd_font_detected` + `AGY_STATUSLINE_NERD_FONT` capture onto `CliEnv`, keeping `Default` pure (`false`, zero I/O) and `from_env()` / `from_process()` populated with cached host detection.
- Add `Widget::default_nerd_icon` and `RenderEvalOptions.nerd_font: bool`, implement canonical BMP PUA (`U+E000..=U+F8FF`) icons across the 28 icon-bearing built-in widgets (`None` on `context_bar`, `custom_text`, `custom_symbol`, `separator`, `flex_spacer`), enforce `options.icon = ""` suppression in `push_icon_prefix`, deduplicate `AgentStateWidget`'s ASCII indicator, keep `render_title` (and TUI title preview in `src/tui/chrome.rs`) pinned to `nerd_font: false`, and enrich `ICON_OPTION`.

**Non-Goals:**
- Authoring Wave 3 color themes or Wave 4 TUI Settings UI rows.
- Spawning external subprocesses (`fc-list`, `system_profiler`).

## Decisions

### Decision 1: Bounded Cached OS Font-Directory Detection (`src/render/nerd_font.rs`)
- **Choice:**
  - Export `NERD_FONT_ENV_KEY: &str = "AGY_STATUSLINE_NERD_FONT"`, `parse_nerd_font_env(value: &str) -> Option<bool>`, `is_nerd_font_filename(name: &str) -> bool`, `detect_nerd_font_in_dirs(dirs: &[PathBuf]) -> bool`, `default_os_font_dirs() -> Vec<PathBuf>`, and `detect_nerd_font_cached() -> bool` from `src/render/nerd_font.rs` (re-exported in `src/render/mod.rs`).
  - `parse_nerd_font_env`: case-insensitive trimmed `"1" | "true" | "on"` -> `Some(true)`; `"0" | "false" | "off"` -> `Some(false)`; anything else -> `None`.
  - `is_nerd_font_filename`: requires recognized font extension (`.ttf`, `.otf`, `.ttc`, `.woff2`, case-insensitive) AND lowercase filename containing `"nerd"`, `"nerdfont"`, `" nf "`, `"nf-"`, `"nfm-"`, `"nfp-"`, `"nf."`, `"nfm."`, or `"nfp."`. Rejects unrelated fonts like `"Confetti.ttf"`, `"Information.otf"`, or `"README-nerd.txt"`.
  - `detect_nerd_font_in_dirs`: iterative bounded traversal with `MAX_DEPTH = 3` and `MAX_ENTRIES = 2000`; ignores unreadable/missing directories gracefully and short-circuits on the first matching file.
  - `default_os_font_dirs`:
    - macOS (`target_os = "macos"`): `~/Library/Fonts`, `/Library/Fonts`, `/System/Library/Fonts/Supplemental`
    - Windows (`target_os = "windows"`): `%LOCALAPPDATA%\Microsoft\Windows\Fonts`, `%WINDIR%\Fonts`
    - Linux/BSD/other Unix: `$XDG_DATA_HOME/fonts` (or `~/.local/share/fonts`), `~/.fonts`, `/usr/local/share/fonts`, `/usr/share/fonts`
  - `detect_nerd_font_cached()`: checks `std::env::var(NERD_FONT_ENV_KEY).ok().as_deref().and_then(parse_nerd_font_env)` first, else consults a static `OnceLock<bool>` initialized via `detect_nerd_font_in_dirs(&default_os_font_dirs())`.
- **Rationale:** Zero subprocess overhead, `<5ms` warm/cold budget, cross-platform, and 100% deterministic in tests via `detect_nerd_font_in_dirs` and `parse_nerd_font_env`.

### Decision 2: `RenderOptions` & `CliEnv` Injection + `layout.rs` / `title.rs` / `tui/chrome.rs` Wiring
- **Choice:**
  - `RenderOptions` (`src/render/pipeline.rs`): add `pub nerd_font_override: Option<bool>` and `pub nerd_font_detected: Option<bool>` (both `None` in `Default`), builder helpers `with_nerd_font(bool)` and `with_nerd_font_detected(bool)`, and `resolve_nerd_font(&self, globals: &GlobalConfig) -> bool`:
    ```rust
    if let Some(override_val) = self.nerd_font_override {
        return override_val;
    }
    match globals.nerd_font {
        NerdFontMode::On => true,
        NerdFontMode::Off => false,
        NerdFontMode::Auto => self.nerd_font_detected.unwrap_or(false),
    }
    ```
    `RenderOptions::from_env()` sets `nerd_font_detected: Some(detect_nerd_font_cached())`.
  - `CliEnv` (`src/cli/mod.rs`): add `"AGY_STATUSLINE_NERD_FONT"` to `PROCESS_ENV_KEYS`, add `pub nerd_font_detected: Option<bool>` (default `None` in `CliEnv::default()`, `Some(detect_nerd_font_cached())` in `CliEnv::from_process()`), add `with_nerd_font_detected(bool)`, and in `to_render_options()` compute `let env_override = self.get_env_string(NERD_FONT_ENV_KEY).as_deref().and_then(parse_nerd_font_env);` and set `nerd_font_detected: env_override.or(self.nerd_font_detected)`.
  - `src/render/layout.rs`: pass `nerd_font: options.resolve_nerd_font(&config.globals)` in `RenderEvalOptions`.
  - `src/render/title.rs` and `src/tui/chrome.rs` (title preview strip): explicitly set `nerd_font: false` in `RenderEvalOptions`.
- **Rationale:** Guarantees existing unit, integration, TUI, and golden snapshot tests remain 100% unchanged regardless of host fonts while live runs automatically pick up Nerd Fonts.

### Decision 3: `Widget::default_nerd_icon`, `push_icon_prefix` Suppression, `AgentStateWidget` Dedup & `ICON_OPTION`
- **Choice:**
  - Add `pub nerd_font: bool` (default `false`) to `RenderEvalOptions` and `fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> { None }` to `Widget` in `src/widgets/contract.rs`.
  - Implement exact BMP PUA (`U+E000..=U+F8FF`) icons across all 28 icon-bearing built-in widgets per Wave 2 `design.md` Decision 3:
    - `agent.rs`: `agent_state` `\u{f135}`, `tool_confirmation` `\u{f071}`, `activity` `\u{f0e7}`, `subagents` `\u{f0c0}`, `tasks` `\u{f0ae}`
    - `modes.rs`: `modes` `\u{f1de}`, `cycle_mode` `\u{f021}`, `sandbox` `\u{f132}`, `vim_mode` `\u{e62b}`
    - `session.rs`: `conversation_title` `\u{f075}`, `account` `\u{f007}`, `cli_version` `\u{f02b}`, `session_info` `\u{f120}`, `session_clock` `\u{f017}`
    - `env.rs`: `cwd` `\u{f07b}`, `terminal_width` `\u{f07e}`, `memory` `\u{e266}`
    - `model.rs`: `model` `\u{f2db}`, `context_window` `\u{f200}`, `context_bar` `None`
    - `budget.rs`: `tokens` `\u{f1c0}`, `quota` `\u{f252}`, `cost` `\u{f155}`
    - `git.rs`: `git_status` `\u{e0a0}`, `git_branch` `\u{e0a0}`, `git_changes` `\u{f440}`, `git_worktree` `\u{f126}`, `git_remote` `\u{f0c2}`
    - `layout.rs`: `link` `\u{f0c1}`; `custom_text`, `custom_symbol`, `separator`, `flex_spacer` -> `None`
  - Update `push_icon_prefix<W: Widget + ?Sized>(widget: &W, spans: &mut Vec<OutputSpan>, instance: &WidgetInstance, raw_mode: bool, eval: &RenderEvalOptions) -> bool`:
    1. If `raw_mode`: return `false`.
    2. If `let Some(raw_icon) = instance.options.get("icon").and_then(serde_json::Value::as_str)`:
       - If `let Some(icon) = clean_non_empty(Some(raw_icon))`: push icon + `" "`, return `true`.
       - Else: explicit empty/whitespace suppression -> return `false`.
    3. Else if `eval.nerd_font`:
       - If `let Some(icon) = clean_non_empty(widget.default_nerd_icon(instance))`: push icon + `" "`, return `true`.
    4. Return `false`.
  - Update `AgentStateWidget` to set `let has_icon = push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);` so ASCII indicator dedup applies automatically for both custom and default Nerd Font icons unless `options.show_indicator` is explicitly set.
  - Enrich `ICON_OPTION` in `src/widgets/options.rs` by appending key BMP Nerd Font glyphs (`"\u{f135}"`, `"\u{f07b}"`, `"\u{e0a0}"`, `"\u{f2db}"`, `"\u{f200}"`, `"\u{f1c0}"`, `"\u{f252}"`, `"\u{f155}"`, `"\u{f017}"`, `"\u{f071}"`, `"\u{f0e7}"`, `"\u{f0c1}"`) after the existing ASCII/Unicode presets.
- **Rationale:** Every default icon is BMP PUA (guaranteed width `1` in `src/render/width.rs` and compatible with Nerd Fonts v2.3+ and v3.x), explicit `options.icon = ""` suppression is uniform across all widgets, and existing `ICON_OPTION` presets stay intact.

## Risks / Trade-offs

- **[Adding `pub nerd_font: bool` to `RenderEvalOptions`]** → Update all direct struct literals in `src/widgets/hide.rs`, `src/render/layout.rs`, `src/render/title.rs`, `src/tui/chrome.rs`, and `tests/widget_contract_and_mocks.rs`.
- **[Golden snapshots / CLI E2E tests running on a host with Nerd Fonts installed]** → `RenderOptions::default()`, `CliEnv::default()`, and test `isolated_env()` helpers keep `nerd_font_detected: None` (`Auto -> false`, zero host scan), guaranteeing zero regressions on all existing snapshot and E2E suites.
