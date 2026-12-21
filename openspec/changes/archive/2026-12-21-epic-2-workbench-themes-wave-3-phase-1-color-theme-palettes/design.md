# Design

## Context

See `proposal.md` and parent wave `openspec/changes/epic-2-workbench-themes-wave-3-color-theme-catalog/design.md` (Decisions 1 and 4).

Wave 2 landed `ThemeKind`, `ThemePalette`, `VisualGlobals`, and `GlobalConfig.use_theme_bg: false`. Phase 1 creates the dedicated `src/config/palettes.rs` module and exports it from `src/config/mod.rs` without modifying `builtin_presets()` yet (Phase 2 wires the 16 `Color` themes into `builtin_presets()` alongside `powerline`, reclassified `nerd-font`, and the 3 `Compound` showcases).

## Goals / Non-Goals

**Goals:**
- Implement all 16 canonical Linux/dev `ThemeKind::Color` presets in `src/config/palettes.rs` using exact upstream RGB hex values from the parent wave `design.md` table.
- Expose `builtin_color_presets() -> Vec<Preset>` and reusable palette builders (`palette_kanagawa_wave()`, `palette_tokyo_night()`, `palette_catppuccin_mocha()`, plus helpers for the remaining themes as needed).
- Verify all palette completeness, canonical widget/category IDs, polarity luminance, WCAG contrast, and adjacent-widget distinctness invariants via unit tests in `src/config/palettes.rs`.

**Non-Goals:**
- Modifying `src/config/presets.rs` (`builtin_presets()` remains 6 presets until Phase 2).
- Modifying `src/render/`, `src/tui/`, or adding external dependencies.

## Decisions

### Decision 1: Pure `const fn rgb(u8, u8, u8) -> ColorSpec` Spec Table Builders
- **Choice:** Construct all 16 palettes via concise internal `const fn rgb(r: u8, g: u8, b: u8) -> ColorSpec` helpers and a shared `PaletteSpec` struct in `src/config/palettes.rs` that fills all 8 base/severity tokens, all 8 canonical `WidgetCategory::id()` keys (`agent_runtime`, `modes_control`, `session_identity`, `workspace_host`, `model_context`, `usage_budget`, `git_vcs`, `layout_composition`), and 12 canonical `widget_ids::*` keys (`agent_state`, `cwd`, `memory`, `git_status`, `git_worktree`, `model`, `context_window`, `context_bar`, `quota`, `cost`, `tokens`, `session_clock`).
- **Rationale:** Zero runtime hex parsing overhead, compile-time checked RGB components, uniform token structure across all 16 themes, and zero risk of missing a category or widget key.
- **Alternatives Considered:**
  - *Embedding raw JSON strings and deserializing at runtime:* Adds runtime parsing overhead and hides missing keys until tests run.

### Decision 2: Upstream Canonical Hexes with Verified Truecolor Contrast Floor
- **Choice:** Use the canonical upstream RGB hex values from parent wave `design.md` Decision 1, verifying in unit tests that:
  - Every `"dark"` theme (`13` themes) has `relative_luminance(bg) < 0.15` and every `"light"` theme (`kanagawa-lotus`, `catppuccin-latte`, `gruvbox-light`) has `relative_luminance(bg) > 0.65`.
  - Primary `fg` achieves WCAG contrast `>= 4.5:1` against `bg`.
  - All four severity tokens (`info`, `success`, `warning`, `critical`) and primary widget accents achieve WCAG contrast `>= 3.0:1` against `bg` (if any upstream light/dark accent falls narrowly below `3.0:1`, select the closest higher-contrast tone from that same upstream theme's official palette—e.g., Catppuccin Latte `Yellow`/`Sky`, Rose Pine `Foam`/`Pine`, Gruvbox Light `Green`/`Yellow`).
  - Adjacent same-line widget pairs (`cwd` vs `memory`, `git_status` vs `git_worktree`, `model` vs `context_window`, `quota` vs `cost`) have distinct colors on every theme.
- **Rationale:** Guarantees legible dark and light themes immediately in Truecolor while keeping every color authentic to its upstream theme specification.

### Decision 3: `Preset` Shape for `ThemeKind::Color`
- **Choice:** Each entry returned by `builtin_color_presets()` sets `kind: ThemeKind::Color`, `source: PresetSource::BuiltIn`, `lines: Vec::new()`, `title: None`, `tags` containing `"color"`, polarity (`"dark"` or `"light"`), and family tag (e.g., `"kanagawa"`, `"catppuccin"`, `"tokyo-night"`, `"gruvbox"`, `"rose-pine"`, `"nord"`, `"dracula"`, `"everforest"`, `"one-dark"`), and `visual_globals: VisualGlobals { palette: Some(palette), ..VisualGlobals::default() }`.
- **Rationale:** Matches Wave 2's `apply_preset` contract where `ThemeKind::Color` presets update only color globals (`palette`, `fg`, `bg`, `inherit_colors`, `global_bold`) without touching `lines`, `title`, or structural layout globals.

## Risks / Trade-offs

- **[An upstream light-theme accent like Catppuccin Latte Sky `#04a5e5` or Yellow `#df8e1d` may land slightly below `3.0:1` on `#eff1f5`]** → Check exact WCAG luminance in Phase 1 unit tests and, for any single accent below `3.0:1`, pick the closest darker official token from the same upstream palette (e.g., Latte Sapphire `#209fb5` or Blue `#1e66f5` / Peach `#fe640b` / Maroon `#e64553`), recording any micro-adjustment via `decisions.py`.
- **[Dead-code lint warnings before Phase 2 wires `builtin_color_presets()` into `presets.rs`]** → Export `pub mod palettes; pub use palettes::*;` from `src/config/mod.rs` so the functions are part of the library's public API and satisfy `cargo clippy --all-targets -- -D warnings` with zero `#[allow(dead_code)]` hacks.
