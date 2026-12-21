# Design

## Context

See `proposal.md` for motivation and scope, and `specs/theme-palettes-and-nerd-font/spec.md` (plus the four modified capability deltas) for normative behavior contracts.

Codebase exploration across `src/config/`, `src/render/`, `src/widgets/`, and `src/cli/` surfaced four concrete constraints that shape Wave 2:
1. **`GlobalConfig` & `Preset` (`src/config/schema.rs`, `src/config/presets.rs`):** `GlobalConfig` serializes in `snake_case` with `#[serde(default)]` and `#[serde(flatten)] pub extra: BTreeMap<String, Value>`, and `export_portable` preserves `globals` while stripping `_local`. `Preset` currently has no `kind` field, `UserPresetFile` requires `lines: Vec<LineConfig>`, and `VisualGlobals` mixes structural layout defaults (`default_padding`, `default_separator`, `minimalist`) with color globals (`inherit_colors`, `global_bold`, `fg`, `bg`).
2. **Style Cascade (`src/render/style.rs`, `src/render/layout.rs`):** `resolve_span_style` and `resolve_widget_base_style` currently resolve `instance.fg/bg -> inherit_colors -> span.fg_hint -> globals.fg/bg` and ignore `RenderedSegment.severity` and widget identity/category even though built-in widgets already emit rich `SpanRole` (`Icon`, `Label`, `Value`, `Normal`, `Paren`, `Muted`) and `Severity` (`Normal`, `Info`, `Success`, `Warning`, `Critical`).
3. **33-Widget Catalog & Width Measurement (`src/widgets/contract.rs`, `src/widgets/catalog/`, `src/render/width.rs`):** `widget_ids::ALL` contains **33** canonical built-in widgets across 8 `WidgetCategory` variants (`agent_runtime`, `modes_control`, `session_identity`, `workspace_host`, `model_context`, `usage_budget`, `git_vcs`, `layout_composition`). All 28 data/alert widgets plus `custom_text` and `link` call `push_icon_prefix`, `AgentStateWidget` already hides its ASCII indicator when an icon prefix is emitted, and `src/render/width.rs` already measures BMP (`U+E000..=U+F8FF`) and SMP (`U+F0000..=U+FFFFD`) Private Use Area glyphs as width `1`.
4. **Pure Rendering & Deterministic Snapshots (`src/render/pipeline.rs`, `src/cli/mod.rs`):** `RenderOptions::default()` and `CliEnv::default()` never touch host process environment or disk so unit tests and golden snapshots stay reproducible across machines; only `from_env()` snapshots host state.

## Goals / Non-Goals

**Goals:**
- Introduce `ThemeKind` (`layout`, `color`, `compound`), `ThemePalette`, `use_theme_bg`, and `NerdFontMode` (`auto | on | off`) under `schemaVersion: 1` with zero breaking changes to existing configs or user presets.
- Make `apply_preset` cleanly orthogonal across `Layout`, `Color`, and `Compound` themes while preserving existing preset IDs and explicit `PresetApplyScope` controls (`VisualOnly`, `FullReset`).
- Wire `ThemePalette` into `src/render/style.rs` and `src/render/layout.rs` so every widget adopts distinct harmonious accents and dynamic severity colors automatically while keeping labels/parens legible and respecting explicit `WidgetInstance` overrides first.
- Provide fast, subprocess-free, cached OS Nerd Font detection with deterministic test injection and canonical BMP Nerd Font v3 default icons across the built-in widget catalog (with `options.icon = ""` suppression and `--title` PUA protection).

**Non-Goals:**
- Authoring the 16 built-in Linux/dev community color themes (`Kanagawa`, `Catppuccin`, `Tokyo Night`, etc.) or reclassifying all Wave 3 showcase presets — delegated to Wave 3 (`epic-2-workbench-themes-wave-3-color-theme-catalog`).
- Modifying TUI Workbench chrome, `[Themes]` filter tabs, or Settings UI rows — delegated to Wave 4 (`epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`).
- Adding per-widget background pill styling or v2 gradient post-processors.

## Architecture & Component Boundaries

```text
+-------------------------------------------------------------------------+
|                   CONFIG & PRESETS (src/config/)                        |
|                                                                         |
|  GlobalConfig (schemaVersion: 1)          Preset                        |
|  +-- nerd_font: NerdFontMode (auto)       +-- kind: ThemeKind           |
|  +-- use_theme_bg: bool (false)           +-- lines: Vec<LineConfig>    |
|  +-- palette: Option<ThemePalette>        +-- title: Option<TitleConfig>|
|       +-- fg, bg, muted, separator        +-- visual_globals            |
|       +-- info, success, warning, critical     (layout + color + pal.)  |
|       +-- categories: BTreeMap<String, ColorSpec>                       |
|       +-- widgets: BTreeMap<String, ColorSpec>                          |
+--------------------+----------------------------------+-----------------+
                     |                                  |
                     v                                  v
+--------------------------------------+  +-------------------------------+
|  NERD FONT & WIDGETS                 |  |  STYLE CASCADE (src/render/)  |
|  (src/render/nerd_font.rs,           |  |                               |
|   src/widgets/contract.rs, catalog/) |  |  SpanStyleContext             |
|                                      |  |  +-- widget_type: &str        |
|  RenderOptions / CliEnv              |  |  +-- category: Option<Cat>    |
|  +-- nerd_font_override: Opt<bool>   |  |  +-- severity: Severity       |
|  +-- nerd_font_detected: Opt<bool>   |  |                               |
|  -> RenderEvalOptions.nerd_font      |  |  fg precedence:               |
|     (always false in render_title)   |  |   1. instance.fg              |
|  -> Widget::default_nerd_icon()      |  |   2. inherit_colors           |
|  -> push_icon_prefix():              |  |   3. span.fg_hint             |
|     - "" -> suppress                 |  |   4. ThemePalette (role ->    |
|     - non-empty -> custom glyph      |  |      severity -> widget ->    |
|     - omitted -> default_nerd_icon   |  |      category -> palette.fg)  |
|       when nerd_font && !raw         |  |   5. globals.fg               |
+--------------------------------------+  +-------------------------------+
```

## Decisions

### Decision 1: `ThemePalette`, `use_theme_bg`, `NerdFontMode`, and `ThemeKind` Schema with Kind-Aware `apply_preset` (D-001)
- **Choice:**
  - Add three `schemaVersion: 1`-compatible fields to `GlobalConfig` (`snake_case`, `#[serde(default)]`):
    - `nerd_font: NerdFontMode` (`Auto` default, `On`, `Off`)
    - `use_theme_bg: bool` (`false` default)
    - `palette: Option<ThemePalette>` (`skip_serializing_if = "Option::is_none"`)
  - Define `ThemePalette` with optional `ColorSpec` fields (`fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`) plus `categories: BTreeMap<String, ColorSpec>` (keyed by canonical `WidgetCategory::id()`) and `widgets: BTreeMap<String, ColorSpec>` (keyed by canonical `widget_ids::*`). Use `String` map keys so `src/config` stays decoupled from `src/widgets` and preserves unknown v2 widget/category IDs.
  - Add `ThemeKind` (`Layout`, `Color`, `Compound`, `#[serde(rename_all = "snake_case")]`) to `Preset`, defaulting omitted `"kind"` in `UserPresetFile` to `ThemeKind::Compound`, making `UserPresetFile.lines` default to empty so `"kind": "color"` user presets can omit `"lines"`, and accepting `"palette"` at top-level or inside `visual_globals` / `globals`.
  - Add `palette: Option<ThemePalette>` to `VisualGlobals` and split its application into `apply_layout_to(&mut GlobalConfig)` (`default_padding`, `default_separator`, `minimalist`), `apply_color_to(&mut GlobalConfig)` (`palette`, `fg`, `bg`, `inherit_colors`, `global_bold`), and `apply_to(&mut GlobalConfig)` (both).
  - Make `apply_preset` with default `PresetApplyScope::LayoutAndVisual` kind-aware:
    - `ThemeKind::Layout`: replaces `lines` (+ `title` if `include_title`) and applies layout globals only; preserves `palette`, `fg`, `bg`, `inherit_colors`, `global_bold`, `use_theme_bg`, `nerd_font`, `color_level`, `number_format`.
    - `ThemeKind::Color`: applies color globals + `palette` only; preserves `lines`, `title` (no `TitlePreserved` notice when `preset.title` is `None`), layout globals, `use_theme_bg`, `nerd_font`, `color_level`, `number_format`.
    - `ThemeKind::Compound`: replaces `lines` (+ `title` if `include_title`) and applies both layout + color globals; preserves `use_theme_bg`, `nerd_font`, `color_level`, `number_format`.
    - `PresetApplyScope::VisualOnly` applies color globals (for `Color`) or visual globals (for `Layout`/`Compound`) without modifying `lines`; `PresetApplyScope::FullReset` resets `globals` to defaults before applying the preset.
  - Classify Wave 2's existing 6 built-in presets minimally and compatibly (`default`, `minimal`, `compact`, `detailed` as `Layout`; `high-contrast`, `nerd-font` as `Compound` until Wave 3 expands the catalog) while keeping all 6 IDs and existing preset order intact, and expose `PresetCatalog::by_kind(ThemeKind)`.
- **Rationale:** Separating `globals.use_theme_bg` from `palette.bg` lets every Color theme carry its authentic surface background (used by Wave 4 swatches and opt-in fills) while preserving the user's transparent-vs-filled preference across theme switches. Putting `nerd_font` on `GlobalConfig` mirrors `color_level` and keeps standalone `config.json` portable across piped and interactive runs.
- **Alternatives Considered:**
  - *Storing `{ fg, bg }` structs in `ThemePalette.widgets`:* Adds unnecessary JSON verbosity when Wave 2/3/4 only need foreground widget accents and a bar-wide `use_theme_bg` toggle.
  - *Storing `nerd_font` in `_local`:* Stripped by `export_portable` and invisible to clean standalone `config.json` fixtures.

### Decision 2: `ThemePalette` Semantic Style Cascade Across `SpanRole`, `Severity`, and Widget/Category Accents (D-002)
- **Choice:**
  - Introduce `SpanStyleContext<'a>` (`widget_type: &'a str`, `category: Option<WidgetCategory>`, `severity: Severity`) and context-aware helpers (`resolve_span_style_with_context`, `resolve_widget_base_style_with_context`) in `src/render/style.rs`, delegating existing `resolve_span_style` / `resolve_widget_base_style` with `Severity::Normal` and `category: None` so existing unit/integration tests remain source-compatible.
  - Foreground (`fg`) precedence:
    1. `instance.fg`
    2. `globals.inherit_colors` -> `inherited.fg`
    3. `span.fg_hint`
    4. `globals.palette` (when `Some(palette)`):
       - `SpanRole::Muted | SpanRole::Paren`: `palette.muted.or(palette.fg)`
       - `SpanRole::Label`: `palette.muted.or_else(|| widget_or_category_accent).or(palette.fg)`
       - `SpanRole::Icon | SpanRole::Value | SpanRole::Normal`: non-`Normal` `severity` (`Info -> palette.info`, `Success -> palette.success`, `Warning -> palette.warning`, `Critical -> palette.critical`), then `palette.widgets.get(widget_type)`, then `category.and_then(|c| palette.categories.get(c.id()))`, then `palette.fg`
    5. `globals.fg`
  - Background (`bg`) precedence:
    1. `instance.bg`
    2. `globals.inherit_colors` -> `inherited.bg`
    3. `globals.use_theme_bg.then(|| palette.bg).flatten()`
    4. `globals.bg`
  - Default separator (`resolve_separator_style`):
    - `fg`: `palette.separator -> palette.muted -> palette.fg -> globals.fg`
    - `bg`: `(globals.use_theme_bg ? palette.bg : None) -> globals.bg`
  - Widget padding (`resolve_widget_base_style_with_context`): resolves `bg` using the same `use_theme_bg`-gated cascade so themed backgrounds fill padding seamlessly without gaps, and resolves `fg` through the widget accent / `palette.fg` fallback.
  - Update `src/render/layout.rs` to look up `registry.get(&instance.widget_type).map(|w| w.descriptor().category)` and pass `SpanStyleContext` (including `segment.severity`) into `resolve_widget_base_style_with_context` and `resolve_span_style_with_context`.
- **Rationale:** Keeping `Label`, `Paren`, and `Muted` on `palette.muted` establishes crisp visual hierarchy (subordinate `ctx` / `RAM` / `5h` labels paired with vivid widget accents and unmistakable `Warning`/`Critical` value highlights) while keeping `instance.fg`/`bg` as an absolute override.
- **Alternatives Considered:**
  - *Coloring `SpanRole::Label` with the widget accent or severity color:* Flattens hierarchy between prefix labels and live metrics.
  - *Replacing `resolve_span_style` signature in place:* Unnecessarily churns existing callers and Wave 6 unit tests.

### Decision 3: Canonical BMP Nerd Font v3 `default_nerd_icon` Mapping Across All 33 Built-In Widgets & Suppression Semantics (D-003)
- **Choice:**
  - Add `fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> { None }` to `Widget` and `pub nerd_font: bool` (default `false`) to `RenderEvalOptions`.
  - Assign canonical Nerd Fonts v3 BMP PUA (`U+E000..=U+F8FF`) codepoints across all **28 icon-bearing built-in widgets** (leaving `context_bar`, `custom_text`, `custom_symbol`, `separator`, and `flex_spacer` returning `None`):
    - **AgentRuntime (5):** `agent_state` `\u{f135}`, `tool_confirmation` `\u{f071}`, `activity` `\u{f0e7}`, `subagents` `\u{f0c0}`, `tasks` `\u{f0ae}`
    - **ModesControl (4):** `modes` `\u{f1de}`, `cycle_mode` `\u{f021}`, `sandbox` `\u{f132}`, `vim_mode` `\u{e62b}`
    - **SessionIdentity (5):** `conversation_title` `\u{f075}`, `account` `\u{f007}`, `cli_version` `\u{f02b}`, `session_info` `\u{f120}`, `session_clock` `\u{f017}`
    - **WorkspaceHost (3):** `cwd` `\u{f07b}`, `terminal_width` `\u{f07e}`, `memory` `\u{e266}`
    - **ModelContext (3):** `model` `\u{f2db}`, `context_window` `\u{f200}`, `context_bar` `None`
    - **UsageBudget (3):** `tokens` `\u{f1c0}`, `quota` `\u{f252}`, `cost` `\u{f155}`
    - **GitVcs (5):** `git_status` `\u{e0a0}`, `git_branch` `\u{e0a0}`, `git_changes` `\u{f440}`, `git_worktree` `\u{f126}`, `git_remote` `\u{f0c2}`
    - **LayoutComposition (5):** `link` `\u{f0c1}`; `custom_text`, `custom_symbol`, `separator`, `flex_spacer` -> `None`
  - Update shared `push_icon_prefix` (returning `bool` indicating whether an icon was emitted) to enforce exact `options.icon` precedence:
    1. If `raw_mode == true`: emit nothing (`false`).
    2. If `instance.options.get("icon")` is a JSON string:
       - Non-empty after sanitization/trimming -> emit custom icon (`true`).
       - Empty or whitespace-only (`""`) -> explicit suppression (`false`, never falls back to `default_nerd_icon`).
    3. Otherwise (key absent or non-string): if `eval.nerd_font`, emit `widget.default_nerd_icon(instance)` if `Some` (`true`).
  - Update `AgentStateWidget` to derive `has_icon` from the return value of `push_icon_prefix`, automatically suppressing the redundant ASCII `*`/`>`/`!`/`x` indicator whenever a default Nerd Font icon emits (unless `options.show_indicator` is explicitly set).
  - Keep `src/render/title.rs` evaluating widgets with `RenderEvalOptions { nerd_font: false, .. }` so OS window title bars never emit automatic PUA glyphs that render as tofu boxes.
  - Enrich `ICON_OPTION` quick-pick presets in `src/widgets/options.rs` with key BMP Nerd Font glyphs alongside the existing ASCII/Unicode presets.
- **Rationale:** BMP PUA codepoints guarantee width `1` in `src/render/width.rs` and work on both Nerd Fonts v2.3+ and v3.x. Explicit empty-string suppression mirrors Epic 1's `WidgetInstance.label = Some("")` contract.
- **Alternatives Considered:**
  - *SMP `U+F0000+` Material Design icons:* Break on older Nerd Fonts v2.x installs without adding legibility benefits.
  - *Allowing automatic Nerd Font icons in `--title`:* Produces broken glyphs in macOS/Windows/Linux window manager title bars.

### Decision 4: Cached OS Font-Directory Detection for `NerdFontMode::Auto` & Deterministic Test Pinning (D-004)
- **Choice:**
  - Add `src/render/nerd_font.rs` implementing:
    - `detect_nerd_font_cached() -> bool`: evaluates `AGY_STATUSLINE_NERD_FONT` (`1`/`true`/`on` -> `true`, `0`/`false`/`off` -> `false`) first, then consults a `OnceLock<bool>` running a bounded directory scan (max recursion depth `3`, entry visit cap `2000`, zero external subprocesses).
    - Pure testable helper `detect_nerd_font_in_dirs(dirs: &[PathBuf]) -> bool` scanning `.ttf`, `.otf`, `.ttc`, `.woff2` filenames (case-insensitive) matching `"nerd"`, `"nerdfont"`, or Nerd Fonts v3 token patterns (`" nf "`, `"nf-"`, `"nfm-"`, `"nfp-"`, `"nf."`, `"nfm."`, `"nfp."`).
    - Default OS font directories:
      - macOS: `~/Library/Fonts`, `/Library/Fonts`, `/System/Library/Fonts/Supplemental`
      - Linux/BSD: `$XDG_DATA_HOME/fonts` (or `~/.local/share/fonts`), `~/.fonts`, `/usr/local/share/fonts`, `/usr/share/fonts`
      - Windows: `%LOCALAPPDATA%\Microsoft\Windows\Fonts`, `%WINDIR%\Fonts`
  - Add `pub nerd_font_override: Option<bool>` and `pub nerd_font_detected: Option<bool>` (with builder helpers `.with_nerd_font(bool)` / `.with_nerd_font_detected(bool)`) to `RenderOptions`, and `pub nerd_font_detected: Option<bool>` to `CliEnv`.
  - Resolution order in `RenderOptions::resolve_nerd_font(&self, globals: &GlobalConfig) -> bool`:
    `self.nerd_font_override` -> `match globals.nerd_font { On => true, Off => false, Auto => self.nerd_font_detected.unwrap_or(false) }`.
  - `RenderOptions::default()` and `CliEnv::default()` set `nerd_font_detected: None` (`Auto -> false`, zero filesystem I/O). `RenderOptions::from_env()` and `CliEnv::from_env()` populate `nerd_font_detected: Some(detect_nerd_font_cached())` (respecting `AGY_STATUSLINE_NERD_FONT` from `CliEnv.env_vars` when present).
- **Rationale:** Delivers `<5ms` zero-subprocess auto-detection in production while guaranteeing 100% deterministic unit tests and golden snapshots regardless of whether a developer or CI machine has Nerd Fonts installed.
- **Alternatives Considered:**
  - *Spawning `fc-list` / `system_profiler`:* Too slow and non-portable for the `1500ms` piped status-line budget.
  - *Running host scan inside `RenderOptions::default()`:* Would break golden snapshots across machines with/without Nerd Fonts.

### Decision 5: Atomic Phase Decomposition (D-005)
- **Choice:** Decompose Wave 2 into three sequential Tier 3 phases:
  1. `epic-2-workbench-themes-wave-2-phase-1-theme-schema-and-preset-composition` — `ThemePalette`, `NerdFontMode`, `use_theme_bg`, `ThemeKind`, `VisualGlobals` layout/color partitioning, kind-aware `apply_preset`, `UserPresetFile` updates, and `PresetCatalog::by_kind`.
  2. `epic-2-workbench-themes-wave-2-phase-2-palette-style-cascade` — `SpanStyleContext`, `ThemePalette` role/severity/widget/category/bg/separator resolution in `src/render/style.rs`, and `src/render/layout.rs` wiring.
  3. `epic-2-workbench-themes-wave-2-phase-3-nerd-font-detection-and-widget-icons` — `src/render/nerd_font.rs`, `RenderOptions`/`CliEnv` injection, `RenderEvalOptions.nerd_font`, `Widget::default_nerd_icon` across all 33 built-in widgets, `push_icon_prefix` `""` suppression, `AgentStateWidget` indicator dedup, `render_title` safeguard, and enriched `ICON_OPTION` presets.
- **Rationale:** Each phase maps cleanly to one architectural module boundary (`src/config/` -> `src/render/style.rs` -> `src/render/nerd_font.rs` + `src/widgets/`), keeps diffs small and independently testable, and preserves all existing golden snapshots at every step.
- **Alternatives Considered:**
  - *Combining all three into a single monolithic phase:* Mixes schema migrations, rendering cascade semantics, and 33-widget icon updates into one oversized verification surface.

## Risks / Trade-offs

- **[Changing default `apply_preset` behavior for `Layout` built-in presets]** → Audit `tests/config_presets_and_transfer.rs` and `src/config/presets.rs` tests in Phase 1 so `Layout` presets explicitly preserve `globals.palette` / `fg` / `bg`, while `Compound` presets (`high-contrast`, `nerd-font`) continue applying both layout and visual styling.
- **[`CliEnv::from_env` vs. `CliEnv::default` in CLI/TUI integration tests]** → Keep `CliEnv::default()` and test `isolated_env()` helpers pinning `nerd_font_detected: None` (`Auto -> false`), and add dedicated Nerd Font unit/integration tests that inject `nerd_font_detected: Some(true)` or temp font directories.
- **[False positives in font filename matching]** → Require recognized font file extensions (`.ttf`, `.otf`, `.ttc`, `.woff2`) and specific Nerd Font substrings/tokens (`"nerd"`, `"nerdfont"`, `" nf "`, `"nf-"`, `"nfm-"`, `"nfp-"`, `"nf."`, `"nfm."`, `"nfp."`) so unrelated system fonts like `"Confetti.ttf"` or `"Information.otf"` never trigger false positives.
- **[`InheritedColors::advance` interaction with `ThemePalette`]** → When `globals.inherit_colors == false` (the default), palette accents apply independently per widget; when `globals.inherit_colors == true`, explicit `instance.fg`/`bg` and `span.fg_hint` propagate ahead of palette defaults just as in Wave 6.
