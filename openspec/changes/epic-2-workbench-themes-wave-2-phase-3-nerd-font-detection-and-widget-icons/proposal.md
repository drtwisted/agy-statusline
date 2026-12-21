# Proposal

## Why

Nerd Font icons are currently locked inside a single hardcoded `"nerd-font"` preset and absent across all other layouts and themes. Completing Wave 2 requires fast, subprocess-free, cached OS Nerd Font detection with deterministic test pinning plus canonical BMP Nerd Font v3 default icons across all 33 built-in widgets with explicit `options.icon = ""` suppression and `--title` protection.

## What Changes

- Add `src/render/nerd_font.rs` (wired into `src/render/mod.rs`, `src/render/pipeline.rs`, and `src/cli/mod.rs`):
  - Implement `AGY_STATUSLINE_NERD_FONT` env override parsing and a `OnceLock<bool>`-cached, bounded (max depth 3, entry cap ~2000) filename scan across macOS, Linux/BSD, and Windows font directories plus a pure `detect_nerd_font_in_dirs(&[PathBuf]) -> bool` helper for unit testing.
  - Add `nerd_font_override: Option<bool>` and `nerd_font_detected: Option<bool>` (plus builder helpers and `resolve_nerd_font(&GlobalConfig) -> bool`) to `RenderOptions`, and `nerd_font_detected: Option<bool>` to `CliEnv` so `RenderOptions::default()` and `CliEnv::default()` resolve `Auto -> false` deterministically with zero filesystem I/O while `from_env()` supplies cached host detection.
  - Pass resolved `nerd_font` into `RenderEvalOptions` in `src/render/layout.rs`, while keeping `src/render/title.rs` pinned to `nerd_font: false` so OS window title bars never emit automatic PUA glyphs.
- Extend `src/widgets/contract.rs`, `src/widgets/options.rs`, and `src/widgets/catalog/` (`mod.rs`, `agent.rs`, `modes.rs`, `session.rs`, `env.rs`, `model.rs`, `budget.rs`, `git.rs`, `layout.rs`):
  - Add `Widget::default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> { None }` and `RenderEvalOptions.nerd_font: bool` (default `false`).
  - Implement canonical Nerd Fonts v3 BMP PUA (`U+E000..=U+F8FF`) default icons across the 28 icon-bearing built-in widgets (`None` on `context_bar`, `custom_text`, `custom_symbol`, `separator`, `flex_spacer`).
  - Update `push_icon_prefix` to return `bool`, treat explicit `options.icon = ""` (or whitespace) as suppression, fall back to `default_nerd_icon` when omitted and `eval.nerd_font && !raw_mode`, and wire `AgentStateWidget` to hide its ASCII indicator when a default Nerd Font icon emits (unless `options.show_indicator` is explicitly set).
  - Enrich `ICON_OPTION` quick-pick presets in `src/widgets/options.rs` with key BMP Nerd Font glyphs.
- Add comprehensive unit and integration tests covering OS font-dir scanning (including negative false-positive names), `RenderOptions`/`CliEnv` precedence, all-33-widget `default_nerd_icon` BMP width-1 audit, `options.icon = ""` suppression, `AgentStateWidget` indicator dedup, `render_title` safeguard, and unchanged existing golden snapshots.

## Capabilities

### New Capabilities
- *(none — implements Wave 2's universal Nerd Font contract)*

### Modified Capabilities
- `render-width-color-and-style`: Add deterministic Nerd Font resolution (`nerd_font_override`, `nerd_font_detected`, `resolve_nerd_font`) in `RenderOptions`.
- `widget-system`: Add `Widget::default_nerd_icon`, `RenderEvalOptions.nerd_font`, canonical BMP Nerd Font icons across built-in widgets, explicit `options.icon = ""` suppression, `--title` safeguard, and enriched `ICON_OPTION` presets.

## Impact

- **Parent Wave:** `openspec/changes/epic-2-workbench-themes-wave-2-nerd-font-and-palettes/`
- **Depends on:** `epic-2-workbench-themes-wave-2-phase-1-theme-schema-and-preset-composition` (for `NerdFontMode` on `GlobalConfig`).
- **Consumed by:** Wave 3 (`epic-2-workbench-themes-wave-3-color-theme-catalog`) and Wave 4 (`epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`).
