# Proposal

## Why

Adding element caps (`start_cap` / `end_cap`) to an existing `agy-statusline` layout currently renders detached floating glyphs beside unbacked text instead of cohesive, complete shapes: widgets have no elevated surface fill (`ThemePalette` has bar `bg` but no `surface` token), setting `globals.bg` smears background color onto inter-element separators and is overridden by `use_theme_bg`, single directional glyphs cannot invert into cutout ribbons or parallelograms, and configuring a clean capped layout requires 5+ scattered edits across Settings and per-widget `bg` overrides. Users need a simple, reliable way to give every element in any layout a complete capped shape—using either a cap pair or a single symbol, standalone or seamlessly chained—that composes cleanly with every Color theme and newly added widget.

## What Changes

- **In-Scope**:
  - **Capsule Surface & Background Precedence (`Wave 1`)**: Add optional `surface` to `ThemePalette` (populated and contrast-verified across all 16 built-in Color palettes), add `capsule_fill` mode (`auto` default, `on`, `off`) on `GlobalConfig` / `VisualGlobals`, fix separator/gap background styling so `globals.bg` and capsule surfaces never bleed into inter-element gaps (`outer_bar_bg` stays clean), and fix `globals.bg` vs `use_theme_bg` precedence under `schemaVersion: 1`.
  - **Pair, Single-Symbol Cutout, & Chained Powerline Geometries (`Wave 1`)**: Support automatic inward/cutout cap color inversion (`fg = outer_bar_bg, bg = widget.bg`) when a single directional glyph forms ribbons or parallelograms, single-side accent caps on filled surfaces, and seamless chained Powerline bg-to-bg transitions (`cap.fg = left.bg, cap.bg = right.bg`) when adjacent elements touch without gaps, with full `center_mode` and Nerd Font Off PUA-free parity.
  - **Cap Shape Catalog, Surface-Based Presets, & CLI Shortcut (`Wave 2`)**: Introduce a reusable catalog of curated Cap Pairs and Single-Symbol shape recipes; refactor built-in `pilled` and Powerline presets to rely on `palette.surface` + capsule fill instead of hardcoded `with_pill_bg()` per-widget `bg` stamps (so any Color theme composes orthogonally with capped layouts and newly added widgets automatically match); add a CLI quick-apply shortcut (e.g., `agy-statusline config caps ...`) and verify `agyt1z:` portable theme share round-tripping.
  - **Unified TUI Cap Style Selector & Polish (`Wave 3`)**: Add an Option A rounded (`BorderType::Rounded`, zero square-bracket chrome) **Element Shape / Cap Style** selector and `Capsule Fill` (`Auto | On | Off`) control in TUI Settings (alongside live staged preview and single undoable `HistoryStack` commits), while preserving fine-grained `Start Cap` / `End Cap` / `Center Mode` and per-widget overrides, harmonizing the `E8` Powerline slot and `Themes` / `Inspector` previews.
- **Deferred (with extension seams)**:
  - Dedicated standalone visual "Shape Studio" tab/modal (current Settings + Symbol Picker + Live Preview cover 1-click and custom flows; Wave 2's pure shape recipe catalog leaves a clean seam if a dedicated studio is ever desired).
  - Multi-stop color gradients across segments (`E4` Gradient remains a read-only v2 slot).
- **Dropped**:
  - One-off mutation wizards that stamp hardcoded `widget.bg` values onto existing widgets (replaced by reactive `palette.surface` + `capsule_fill` rendering).
- **Deferred Technical Decisions**:
  - Exact JSON field naming and serde defaults for `capsule_fill`, `cap_join` / chained mode, and inward-cutout detection heuristics (settled in Wave 1 investigation).
  - Exact curated shape preset list, CLI subcommand flag grammar, and how existing built-in Powerline/Pilled presets migrate without breaking custom user overrides (settled in Wave 2 investigation).
  - Exact Settings row layout, picker/inline UX for pair vs single-symbol mode, and `E8` slot replacement behavior (settled in Wave 3 investigation).

## Capabilities

### New Capabilities
- `element-shapes-roadmap`: Cross-cutting roadmap contract for `epic-6-element-shapes`, covering `ThemePalette.surface` and `capsule_fill` (`auto | on | off`), clean separator/outer-bar separation, paired/single-symbol cutout and seamless chained Powerline cap geometries, surface-backed preset composition and CLI cap-shape shortcuts, Option A rounded TUI Cap Style UX, and the three-wave Tier 2/Tier 3 cascade (`epic-6-element-shapes-wave-<W>-*` -> `epic-6-element-shapes-wave-<W>-phase-<P>-*`).

### Modified Capabilities
- None at Tier 1 epic level (concrete deltas to `theme-palettes-and-nerd-font`, `element-caps-and-center-mode`, `community-theme-catalog`, `theme-export-import-sharing`, `cli-host-and-config-subcommands`, `tui-settings-window`, and `tui-decluttered-chrome-and-theme-browser` are authored just-in-time during Waves 1–3).

## Impact

- **Config & Rendering (`src/config/`, `src/render/`)**: `ThemePalette`, `GlobalConfig`, `VisualGlobals`, `theme_share`, `palettes.rs`, `presets.rs`, `render/style.rs`, `render/caps.rs`, `render/layout.rs`, `render/pipeline.rs`.
- **CLI (`src/cli/`)**: New cap-shape configuration shortcut subcommand/flags with preview/json parity.
- **Workbench TUI (`src/tui/`)**: `settings.rs`, `symbol_picker.rs`, `themes.rs`, `inspector.rs`, `app.rs` — strictly adhering to Option A rounded chrome (`tui-rounded-design-system`), zero square-bracket chrome, Nerd Font ON/OFF PUA-free parity (zero `U+E000..=U+F8FF` when Off), aligned mouse hit rects, and responsive behavior across `160x45`..`40x12`.
- **3-Tier Cascade**: `epic-6-element-shapes` scaffolds 3 proposal-only Tier 2 wave handoffs (`epic-6-element-shapes-wave-1-surface-and-shape-engine`, `epic-6-element-shapes-wave-2-cap-presets-and-cli`, `epic-6-element-shapes-wave-3-tui-cap-style-ux`), each decomposing into atomic Tier 3 phase handoffs (`epic-6-element-shapes-wave-<W>-phase-<P>-<phase-slug>`) just-in-time.
