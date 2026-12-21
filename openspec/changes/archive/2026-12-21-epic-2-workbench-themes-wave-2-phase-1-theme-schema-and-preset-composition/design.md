# Design

## Context

See `proposal.md` for motivation and parent wave `openspec/changes/epic-2-workbench-themes-wave-2-nerd-font-and-palettes/design.md` (Decision 1) for the cross-phase architecture.

Currently:
- `src/config/schema.rs` defines `GlobalConfig` under `schemaVersion: 1` with `#[serde(default)]` and `#[serde(flatten)] pub extra: BTreeMap<String, Value>`, but has no `nerd_font`, `use_theme_bg`, or `palette` fields.
- `src/config/presets.rs` defines `Preset` without a `ThemeKind` discriminator, `VisualGlobals` applies all structural and color globals together in `apply_to`, `apply_preset` unconditionally replaces `lines` and all visual globals on `LayoutAndVisual`, and `UserPresetFile` requires `"lines"` and only reads `visual_globals`/`globals`.
- `src/config/mod.rs` re-exports everything from `schema::*` and `presets::*`, so adding public types in those modules exposes them automatically under `agy_statusline::config`.

## Goals / Non-Goals

**Goals:**
- Add `NerdFontMode`, `ThemePalette`, `GlobalConfig.nerd_font`, `GlobalConfig.use_theme_bg`, and `GlobalConfig.palette` in `src/config/schema.rs` with strict `schemaVersion: 1` backward compatibility.
- Add `ThemeKind` (`Layout`, `Color`, `Compound`), `Preset.kind`, `VisualGlobals.palette`, partitioned `VisualGlobals::apply_layout_to` / `apply_color_to` / `apply_to`, and `PresetCatalog::by_kind(ThemeKind)` in `src/config/presets.rs`.
- Make `apply_preset` kind-aware across `LayoutAndVisual`, `VisualOnly`, and `FullReset`, and update `UserPresetFile` loading to support omitted `"kind"` (`Compound`), `"kind": "color"` without `"lines"`, and top-level or nested `"palette"`.

**Non-Goals:**
- Rendering `ThemePalette` in `src/render/style.rs` or `src/render/layout.rs` (Phase 2).
- Nerd Font OS detection or `Widget::default_nerd_icon` (Phase 3).
- Expanding built-in color theme catalog beyond the 6 existing presets (Wave 3) or TUI UI changes (Wave 4).

## Decisions

### Decision 1: `NerdFontMode` and `ThemePalette` Representation on `GlobalConfig`
- **Choice:**
  - `NerdFontMode` enum (`#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]`, `#[serde(rename_all = "snake_case")]`) with `#[default] Auto`, `On`, `Off`.
  - `ThemePalette` struct (`#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]`, `#[serde(default)]`) with optional `ColorSpec` fields (`fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical` — each `#[serde(skip_serializing_if = "Option::is_none")]`) plus `categories: BTreeMap<String, ColorSpec>` and `widgets: BTreeMap<String, ColorSpec>` (each `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]`), plus `pub fn is_empty(&self) -> bool`.
  - On `GlobalConfig`:
    - `pub nerd_font: NerdFontMode` (defaults to `NerdFontMode::Auto`)
    - `pub use_theme_bg: bool` (defaults to `false`)
    - `#[serde(skip_serializing_if = "Option::is_none")] pub palette: Option<ThemePalette>` (defaults to `None`)
- **Rationale:** Keeps `src/config` decoupled from `src/widgets` (using canonical `String` keys in `categories` and `widgets`), preserves forward-compatible unknown widget/category IDs, omits `"palette"` when `None`, and keeps `schemaVersion: 1` round-tripping intact.
- **Alternatives Considered:** Typing map keys as `WidgetCategory` would create a circular dependency between `src/config` and `src/widgets`.

### Decision 2: `ThemeKind`, `VisualGlobals` Partitioning, and Kind-Aware `apply_preset`
- **Choice:**
  - `ThemeKind` enum (`#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]`, `#[serde(rename_all = "snake_case")]`) with `Layout`, `Color`, `#[default] Compound`.
  - Add `pub kind: ThemeKind` to `Preset` and `pub palette: Option<ThemePalette>` (with `#[serde(skip_serializing_if = "Option::is_none")]`) to `VisualGlobals` (updated in `From<&GlobalConfig>`).
  - Partition `VisualGlobals` application:
    - `apply_layout_to(&self, globals: &mut GlobalConfig)`: sets `default_padding`, `default_separator`, `minimalist`.
    - `apply_color_to(&self, globals: &mut GlobalConfig)`: sets `palette`, `fg`, `bg`, `inherit_colors`, `global_bold`.
    - `apply_to(&self, globals: &mut GlobalConfig)`: calls `apply_layout_to` + `apply_color_to`.
  - Kind-aware `apply_preset`:
    - `PresetApplyScope::LayoutAndVisual`:
      - `ThemeKind::Layout`: updates `lines`, calls `apply_layout_to`; preserves `palette`, `fg`, `bg`, `inherit_colors`, `global_bold`, `use_theme_bg`, `nerd_font`, `color_level`, `number_format`, `extra`.
      - `ThemeKind::Color`: preserves `lines` and structural globals; calls `apply_color_to`; preserves `use_theme_bg`, `nerd_font`, `color_level`, `number_format`, `extra`.
      - `ThemeKind::Compound`: updates `lines`, calls `apply_to`; preserves `use_theme_bg`, `nerd_font`, `color_level`, `number_format`, `extra`.
    - `PresetApplyScope::VisualOnly`: preserves `lines`, applies `apply_layout_to` for `Layout`, `apply_color_to` for `Color`, and `apply_to` for `Compound`.
    - `PresetApplyScope::FullReset`: resets `globals = GlobalConfig::default()` and `extra = BTreeMap::new()`, updates `lines` for `Layout`/`Compound` (preserving `current.lines` for `Color` so color-only presets never wipe lines to empty), and applies `apply_layout_to` / `apply_color_to` / `apply_to` by kind.
    - Title handling: if `preset.title` is `Some(preset_title)` (and `preset.kind != ThemeKind::Color` or `preset.title.is_some()`): replace `next.title` when `options.include_title`, else emit `TitlePreserved`. Since `Color` presets normally carry `title: None`, no `TitlePreserved` notice is emitted; even if a `Color` preset did not specify a title, `notices` stays empty. (If a `Color` preset has `title: None`, the existing `if let Some(preset_title) = &preset.title` naturally skips it and preserves `current.title` without notice; we also ensure `Color` presets in `LayoutAndVisual` preserve `title` unless `include_title` is explicitly requested and `preset.title` is `Some`.)
  - Classify existing 6 built-ins: `default`, `minimal`, `compact`, `detailed` -> `ThemeKind::Layout`; `high-contrast`, `nerd-font` -> `ThemeKind::Compound`.
  - Add `PresetCatalog::by_kind(&self, kind: ThemeKind) -> Vec<&Preset>` preserving catalog order.
- **Rationale:** Ensures `Layout` and `Color` themes compose cleanly in either order without clobbering user preferences (`use_theme_bg`, `nerd_font`, `color_level`, `number_format`), while preserving backwards compatibility with existing `Compound` presets and `VisualOnly`/`FullReset` tests.
- **Alternatives Considered:** Making `Layout` in `VisualOnly` call `apply_to` would unexpectedly clear an active `globals.palette`.

### Decision 3: `UserPresetFile` Backward-Compatible & Color-Only Parsing
- **Choice:**
  - Add `#[serde(default)] kind: ThemeKind` (defaults to `ThemeKind::Compound`), `#[serde(default)] lines: Vec<LineConfig>`, and `#[serde(default)] palette: Option<ThemePalette>` to `UserPresetFile`.
  - When `parsed.kind != ThemeKind::Color` and `"lines"` was omitted (i.e. `lines: Option<Vec<LineConfig>>` is `None`), return a `PresetDiagnostic` requiring `"lines"` for non-color presets, while allowing `"kind": "color"` presets to omit `"lines"` (yielding `Vec::new()`).
  - Resolve `visual_globals = parsed.visual_globals.or(parsed.globals).unwrap_or_default()`. If top-level `parsed.palette` is `Some(p)`, set `visual_globals.palette = Some(p)` (giving top-level `"palette"` precedence when present, while still accepting `visual_globals.palette` or `globals.palette`).
- **Rationale:** Rejecting missing `"lines"` on malformed non-color JSON preserves existing diagnostic behavior while allowing clean, concise `"kind": "color"` preset files with top-level `"palette"` and no `"lines"`.
- **Alternatives Considered:** Allowing empty/omitted `"lines"` unconditionally on all presets would silently accept arbitrary unrelated JSON objects like `{}` as valid compound presets with zero lines.

## Risks / Trade-offs

- **[Adding fields to `GlobalConfig` / `VisualGlobals` / `Preset`]** → Audit all struct literal initializers in `src/` and `tests/` (most already use `..GlobalConfig::default()`, while one unit test in `src/config/schema.rs` enumerates every field explicitly and must be updated).
- **[Existing tests assuming `apply_preset` on `detailed` overwrites `fg`/`bg`]** → Existing tests in `src/config/presets.rs` and `tests/config_presets_and_transfer.rs` test `detailed` (`Layout`), `compact` (`Layout` with `VisualOnly`), and `high-contrast` (`Compound`), all of which remain green and will be augmented with explicit orthogonal `Color` + `Layout` composition tests.
