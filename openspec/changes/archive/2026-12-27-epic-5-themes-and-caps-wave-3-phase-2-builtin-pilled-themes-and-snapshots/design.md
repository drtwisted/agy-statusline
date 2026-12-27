# Design

## Context

See `proposal.md` and parent wave `openspec/changes/epic-5-themes-and-caps-wave-3-theme-sharing-and-pills/design.md` (Decision D-004). Wave 1 (`element-caps-and-center-mode`) implemented global/per-widget `start_cap`, `end_cap`, `separator`, auto pill-blend cap coloring (`cap.fg = widget.bg`, `cap.bg = outer_bar_bg` when `widget.bg != outer_bar_bg`), viewport-midpoint `center_mode` (`literal` / `mirror` with directional glyph reflection), and deterministic Nerd Font Off PUA degradation (solid PUA caps become 1-cell `widget.bg` spaces when `has_distinct_widget_bg`, else stripped).

## Goals / Non-Goals

**Goals:**
- Add 5 curated built-in pilled themes (`pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, `center-pilled`) to `src/config/presets.rs`, expanding `builtin_presets()` from 26 to 31 while preserving all 26 existing preset IDs, ordering, and legacy golden snapshots.
- Verify elevated surface pill contrast (`>= 4.5:1` primary fg, `>= 3.0:1` semantic accents), multi-color-level downsampling (`Truecolor`, `Ansi256`, `Basic16`, `None`) with zero foreground/background collapse, zero BMP PUA under `NerdFontMode::Off`, CLI `preview --preset` exit-0 across all 31 IDs, and locked golden snapshots.

**Non-Goals:**
- Changing any existing 26 built-in presets or existing golden snapshot files.
- TUI `Themes` tab Export/Import modals (Phase 3).

## Decisions

### 1. Catalog Ordering & `pilled` Layout Definition
- Insert `pilled` as the 7th `ThemeKind::Layout` preset (immediately after `nerd-font`).
- Layout structure: single-line balanced telemetry matching `powerline` (`agent_state`, `tool_confirmation` [hide default], `cwd`, `git_status` [hide no_vcs], `flex_spacer`, `model`, `context_bar`, `session_clock`), with `visual_globals`: `start_cap: Some("\u{e0b6}")`, `end_cap: Some("\u{e0b4}")`, `default_separator: Some(" ")`, `default_padding: PaddingSpec::uniform(0)`, tags `["1-line", "pilled", "nerd-font"]`, no hardcoded `options.icon`, and subtle neutral elevated surface `bg: Some(ColorSpec::Ansi256(237))` on each content widget (excluding `flex_spacer`) so auto pill-blending works immediately on transparent bars.

### 2. Four Curated Compound Pilled Showcases
Append 4 `ThemeKind::Compound` presets after `catppuccin-compact`:
1. `catppuccin-pilled`: `pilled` layout + `palette_catppuccin_mocha()` + Catppuccin Surface0 (`#313244`) widget pill `bg`, tags `["1-line", "compound", "dark", "catppuccin", "pilled", "nerd-font"]`.
2. `tokyo-night-pilled`: `pilled` layout + `palette_tokyo_night()` + elevated surface (`#292e42`) widget pill `bg`, tags `["1-line", "compound", "dark", "tokyo-night", "pilled", "nerd-font"]`.
3. `kanagawa-pilled`: `pilled` layout + `palette_kanagawa_wave()` + SumiInk4 (`#363646`) widget pill `bg`, tags `["1-line", "compound", "dark", "kanagawa", "pilled", "nerd-font"]`.
4. `center-pilled`: Center-Mode showcase using `center_mode: CenterMode::Mirror`, `start_cap: Some("\u{e0b6}")`, `end_cap: Some("\u{e0b0}")` (mirroring right of viewport midpoint to `"\u{e0b2}".."\u{e0b4}"`), `default_separator: Some(" ")`, `default_padding: PaddingSpec::uniform(0)`, balanced left/right widgets across `flex_spacer`, `palette_catppuccin_mocha()`, and Surface0 (`#313244`) widget pill `bg`, tags `["1-line", "compound", "dark", "catppuccin", "pilled", "center-mode", "nerd-font"]`.

### 3. Contrast, Downsampling & Golden Snapshot Coverage
- Verify WCAG contrast of `palette.fg`, severity accents (`info`, `success`, `warning`, `critical`), and widget accents against each compound pilled theme's elevated surface pill `bg` (`>= 4.5:1` primary fg, `>= 3.0:1` accents).
- Verify downsampling across `Truecolor`, `Ansi256`, `Basic16`, and `None` under both `use_theme_bg: false` and `true` (ensuring pill `bg` and foregrounds do not collapse on `Ansi256` or `Basic16`, and that `NerdFontMode::Off` emits zero `U+E000..=U+F8FF` codepoints).
- Add curated golden snapshot files under `tests/snapshots/` for `pilled`, `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and `center-pilled` (including Nerd Font On + Off and `center-pilled` mirrored caps), and update CLI `preview --preset` integration tests to cover all 31 built-ins.

## Risks / Trade-offs

- **`Basic16` downsampling of elevated dark pill surfaces (`#313244`, `#292e42`, `#363646`) → Mitigation:** Confirm in unit tests that downsampled foreground accents remain strictly distinct from downsampled pill `bg` (all three dark elevated surfaces downsample to `Black`/`DarkGray`, cleanly separated from bright/colored semantic accents).
- **Existing tests hardcoding `26` built-ins → Mitigation:** Update count/ID assertions in `src/config/presets.rs`, `tests/config_presets_and_transfer.rs`, `tests/render_width_color_style.rs`, `tests/cli_e2e.rs`, and any TUI theme count tests consistently to `31`.
