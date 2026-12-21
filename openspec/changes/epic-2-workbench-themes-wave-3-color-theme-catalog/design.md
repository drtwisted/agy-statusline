# Design

## Context

See `proposal.md` for motivation and scope, `openspec/changes/epic-2-workbench-themes/design.md` for epic-level architecture, and `openspec/specs/theme-palettes-and-nerd-font/spec.md` for the Wave 2 primitives this wave builds on.

Wave 2 already landed the three-kind `ThemeKind` (`layout`, `color`, `compound`) discriminator, `ThemePalette` (`fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`, `categories`, `widgets`), `GlobalConfig.use_theme_bg` (defaulting to `false` for terminal transparency), severity- and role-aware palette style resolution in `src/render/style.rs`, and universal `auto | on | off` Nerd Font detection with canonical widget icons across all 33 built-in widgets.

Currently `src/config/presets.rs` still embeds only the original 6 built-in presets (`default`, `minimal`, `compact`, `detailed` as `Layout`; `high-contrast`, `nerd-font` as `Compound`) and zero built-in `Color` themes. Multiple unit, integration, render-matrix, and TUI tests assume `builtin_presets().len() == 6` or depend on the first four starter presets remaining `default`, `minimal`, `compact`, `detailed` at indices `0..4`.

## Goals / Non-Goals

**Goals:**
- Author 16 canonical Linux/Neovim/terminal `ThemeKind::Color` palettes led by all three Kanagawa variants (`kanagawa-wave`, `kanagawa-dragon`, `kanagawa-lotus`) in a dedicated `src/config/palettes.rs` module.
- Reclassify `nerd-font` as `ThemeKind::Layout` (preserving its legacy ID, tag, separator, and glyph options), add a clean `powerline` `ThemeKind::Layout` preset powered by Wave 2's universal Nerd Font icons, and ship 3 curated `ThemeKind::Compound` showcases (`kanagawa-powerline`, `tokyo-night-detailed`, `catppuccin-compact`) alongside `high-contrast`.
- Keep all existing `schemaVersion: 1` configs, user `presets/*.json` overrides, starter-preset indices (`default`, `minimal`, `compact`, `detailed` first), and `preview --preset <id>` contracts backward-compatible.
- Verify contrast, ANSI-256 / Basic-16 / None downsampling legibility, CLI `preview --preset` coverage, and deterministic golden snapshots across representative dark, light, and compound themes.

**Non-Goals:**
- Redesigning the TUI `[Themes]` browser UI, kind filter tabs, color swatch widgets, or Welcome picker (deferred to Wave 4: `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`).
- Changing `ThemePalette` schema fields, `resolve_span_style` precedence rules, or `rgb_to_ansi256` / `rgb_to_basic16` downsampling math unless verification uncovers an actual defect.
- Importing external Alacritty/Kitty/Base16 theme files or adding new external crate dependencies.

## Decisions

### Decision 1: Dedicated `src/config/palettes.rs` Module & Canonical 16-Theme Hex Roster (D-003)
- **Choice:** Place the 16 built-in `Color` palette builders in a dedicated submodule `src/config/palettes.rs` (re-exported/consumed by `src/config/presets.rs`) so `presets.rs` stays readable and maintainable. Populate all 8 base/severity tokens (`fg`, `bg`, `muted`, `separator`, `info`, `success`, `warning`, `critical`), all 8 canonical `WidgetCategory::id()` accents (`agent_runtime`, `modes_control`, `session_identity`, `workspace_host`, `model_context`, `usage_budget`, `git_vcs`, `layout_composition`), and 12 targeted per-widget overrides (`agent_state`, `cwd`, `memory`, `git_status`, `git_worktree`, `model`, `context_window`, `context_bar`, `quota`, `cost`, `tokens`, `session_clock`) on every theme. Store each theme's authentic upstream surface color in `palette.bg` while relying on Wave 2's `GlobalConfig.use_theme_bg: false` default for transparent terminal rendering.
- **Canonical Upstream Hex Anchors (Base / Surface / Severity / Key Accents):**

| ID | Family / Polarity | `fg` | `bg` | `muted` | `separator` | `info` | `success` | `warning` | `critical` | Primary Accents (`cwd` / `git_status` / `model` / `quota`) |
|----|-------------------|------|------|---------|-------------|--------|-----------|-----------|------------|-----------------------------------------------------------|
| `kanagawa-wave` | Kanagawa (dark) | `#dcd7ba` | `#1f1f28` | `#727169` | `#54546d` | `#7fb4ca` | `#98bb6c` | `#e6c384` | `#ff5d62` | `#7e9cd8` / `#98bb6c` / `#957fb8` / `#ffa066` |
| `kanagawa-dragon` | Kanagawa (dark) | `#c5c9c5` | `#181616` | `#737c73` | `#625e5a` | `#8ba4b0` | `#87a987` | `#c4b28a` | `#c4746e` | `#8ba4b0` / `#87a987` / `#8992a7` / `#b6927b` |
| `kanagawa-lotus` | Kanagawa (light) | `#545464` | `#f2ecbc` | `#716e61` | `#8a8980` | `#4d699b` | `#6f894e` | `#cc6d00` | `#c84053` | `#4d699b` / `#6f894e` / `#624c83` / `#cc6d00` |
| `catppuccin-mocha` | Catppuccin (dark) | `#cdd6f4` | `#1e1e2e` | `#6c7086` | `#585b70` | `#89dceb` | `#a6e3a1` | `#f9e2af` | `#f38ba8` | `#89b4fa` / `#a6e3a1` / `#cba6f7` / `#fab387` |
| `catppuccin-macchiato` | Catppuccin (dark) | `#cad3f5` | `#24273a` | `#6e738d` | `#5b6078` | `#91d7e3` | `#a6da95` | `#eed49f` | `#ed8796` | `#8aadf4` / `#a6da95` / `#c6a0f6` / `#f5a97f` |
| `catppuccin-latte` | Catppuccin (light) | `#4c4f69` | `#eff1f5` | `#6c6f85` | `#9ca0b0` | `#04a5e5` | `#40a02b` | `#df8e1d` | `#d20f39` | `#1e66f5` / `#40a02b` / `#8839ef` / `#fe640b` |
| `tokyo-night` | Tokyo Night (dark) | `#c0caf5` | `#1a1b26` | `#565f89` | `#414868` | `#0db9d7` | `#9ece6a` | `#e0af68` | `#f7768e` | `#7aa2f7` / `#9ece6a` / `#bb9af7` / `#ff9e64` |
| `tokyo-night-storm` | Tokyo Night (dark) | `#c0caf5` | `#24283b` | `#565f89` | `#414868` | `#0db9d7` | `#9ece6a` | `#e0af68` | `#f7768e` | `#7aa2f7` / `#9ece6a` / `#9d7cd8` / `#ff9e64` |
| `gruvbox-dark` | Gruvbox (dark) | `#ebdbb2` | `#282828` | `#928374` | `#665c54` | `#83a598` | `#b8bb26` | `#fabd2f` | `#fb4934` | `#83a598` / `#b8bb26` / `#d3869b` / `#fe8019` |
| `gruvbox-light` | Gruvbox (light) | `#3c3836` | `#fbf1c7` | `#7c6f64` | `#a89984` | `#076678` | `#79740e` | `#b57614` | `#9d0006` | `#076678` / `#79740e` / `#8f3f71` / `#af3a03` |
| `rose-pine` | Rose Pine (dark) | `#e0def4` | `#191724` | `#6e6a86` | `#524f67` | `#9ccfd8` | `#9ccfd8` | `#f6c177` | `#eb6f92` | `#9ccfd8` / `#ebbcba` / `#c4a7e7` / `#f6c177` |
| `rose-pine-moon` | Rose Pine (dark) | `#e0def4` | `#232136` | `#6e6a86` | `#56526e` | `#9ccfd8` | `#3e8fb0` | `#f6c177` | `#eb6f92` | `#9ccfd8` / `#ea9a97` / `#c4a7e7` / `#f6c177` |
| `nord` | Nord (dark) | `#d8dee9` | `#2e3440` | `#616e88` | `#4c566a` | `#88c0d0` | `#a3be8c` | `#ebcb8b` | `#bf616a` | `#81a1c1` / `#a3be8c` / `#b48ead` / `#d08770` |
| `dracula` | Dracula (dark) | `#f8f8f2` | `#282a36` | `#6272a4` | `#44475a` | `#8be9fd` | `#50fa7b` | `#f1fa8c` | `#ff5555` | `#8be9fd` / `#50fa7b` / `#bd93f9` / `#ffb86c` |
| `everforest-dark` | Everforest (dark) | `#d3c6aa` | `#2d353b` | `#859289` | `#56635f` | `#7fbbb3` | `#a7c080` | `#dbbc7f` | `#e67e80` | `#7fbbb3` / `#a7c080` / `#d699b6` / `#e69875` |
| `one-dark` | One Dark (dark) | `#abb2bf` | `#282c34` | `#5c6370` | `#4b5263` | `#56b6c2` | `#98c379` | `#e5c07b` | `#e06c75` | `#61afef` / `#98c379` / `#c678dd` / `#d19a66` |

- **Rationale:** Gives adjacent widgets distinct visual hierarchy within each upstream theme's authentic color language, keeps default rendering transparent via `use_theme_bg: false`, enables opt-in themed bar fills via `use_theme_bg: true`, and supplies authentic surface + accent swatch colors for Wave 4's `[Themes]` browser.
- **Alternatives Considered:**
  - *Category-only palettes (zero `widgets` overrides):* Adjacent same-category widgets (`model` next to `context_window`/`context_bar`, `quota` next to `cost`, `git_status` next to `git_worktree`) collapse to one color.
  - *Omitting `palette.bg` on dark themes:* Breaks opt-in `use_theme_bg: true` solid bar backgrounds and strips surface swatches from Wave 4.

### Decision 2: `powerline` Layout Addition & Backward-Compatible `nerd-font` Reclassification (D-001)
- **Choice:** Add a new `powerline` `ThemeKind::Layout` preset (single-line status bar with `default_separator: Some(" \u{e0b1} ")` and zero hardcoded per-widget `options.icon`, relying on Wave 2's universal Nerd Font icons) AND reclassify legacy `nerd-font` from `ThemeKind::Compound` to `ThemeKind::Layout` while keeping its exact ID (`"nerd-font"`), `"nerd-font"` tag, Powerline separator, and explicit glyph options.
- **Rationale:** Keeps `preview --preset nerd-font` and existing `preset_nerd-font_working_100.snap` 100% backward-compatible (even when Nerd Font detection is `off`), while letting users orthogonally layer any of the 16 `Color` themes onto either `powerline` or `nerd-font`.
- **Alternatives Considered:**
  - *Stripping explicit `options.icon` from `nerd-font`:* Breaks existing `preset_nerd-font_working_100.snap` under deterministic `RenderOptions::default()` and changes legacy CLI output when Nerd Font auto-detection is off.
  - *Not adding `powerline`:* Forces users who want Powerline separators with Wave 2's universal dynamic Nerd Font toggle to use hardcoded legacy icons.

### Decision 3: Three Signature `Compound` Showcase Presets & Deterministic 26-Preset Catalog Order (D-002)
- **Choice:** Ship 4 built-in `ThemeKind::Compound` presets:
  1. `high-contrast` (existing Basic-16 bold accessible preset, unchanged).
  2. `kanagawa-powerline` (`powerline` single-line layout + `kanagawa-wave` palette).
  3. `tokyo-night-detailed` (`detailed` two-line layout + `tokyo-night` palette).
  4. `catppuccin-compact` (`compact` narrow layout + `catppuccin-mocha` palette).
  Order `builtin_presets()` deterministically as **6 `Layout`** (`default`, `minimal`, `compact`, `detailed`, `powerline`, `nerd-font`) -> **16 `Color`** (`kanagawa-wave`..`one-dark`) -> **4 `Compound`** (`high-contrast`, `kanagawa-powerline`, `tokyo-night-detailed`, `catppuccin-compact`).
- **Rationale:** Keeping `default`, `minimal`, `compact`, `detailed` at indices `0..4` preserves Welcome starter-preset indices (`1=Default`, `2=Minimal`, `3=Compact`) and gives users immediate turnkey flagship pairings alongside orthogonal `Layout` + `Color` composition.
- **Alternatives Considered:**
  - *Shipping only `high-contrast` as `Compound`:* Leaves users without ready-made 1-click showcase pairings.
  - *Putting `Color` presets before `Layout` presets:* Shifts Welcome starter indices and breaks existing starter-preset navigation assumptions.

### Decision 4: Atomic Three-Phase Decomposition (D-004)
- **Choice:** Split Wave 3 into three sequential, independently verifiable Tier 3 phases carrying the full parent wave prefix `epic-2-workbench-themes-wave-3`:
  1. **`epic-2-workbench-themes-wave-3-phase-1-color-theme-palettes`**
     - Create `src/config/palettes.rs` (wired via `src/config/mod.rs`) implementing all 16 canonical `Color` theme presets and helper constructors (`builtin_color_presets()`, individual palette builders for `Compound` reuse).
     - Add unit tests verifying all 16 IDs, polarity tags (`"dark"`/`"light"`), non-empty base/severity/8-category/12-widget keys, WCAG relative-luminance contrast ratios of primary `fg` and accents against `palette.bg`, and distinctness of adjacent same-line widget accents.
  2. **`epic-2-workbench-themes-wave-3-phase-2-layouts-compounds-and-catalog`**
     - Update `src/config/presets.rs` to add `builtin_powerline()` (`ThemeKind::Layout`), reclassify `builtin_nerd_font()` to `ThemeKind::Layout`, add the 3 `Compound` showcases (`kanagawa-powerline`, `tokyo-night-detailed`, `catppuccin-compact`), and assemble all 26 presets in deterministic `Layout -> Color -> Compound` order in `builtin_presets()`.
     - Update preset catalog tests and affected callers (`src/config/presets.rs`, `tests/config_presets_and_transfer.rs`, `tests/render_engine_integration.rs`, `tests/widgets_git_layout_and_catalog.rs`, `tests/tui_welcome_themes_host_dialogs.rs`, `tests/tui_e2e_workbench.rs`) so the 26-preset catalog, user preset overrides, scrolling/visibility in `[Themes]`, and orthogonal composition tests all pass cleanly.
  3. **`epic-2-workbench-themes-wave-3-phase-3-downsampling-cli-and-snapshots`**
     - Add comprehensive multi-color-level (`Truecolor`, `Ansi256`, `Basic16`, `None`) downsampling & legibility verification across all 16 `Color` + 4 `Compound` themes (both `use_theme_bg: false` and `use_theme_bg: true`), verifying foreground-vs-background non-collapse after downsampling and zero SGR escapes under `ColorLevel::None`.
     - Add CLI `preview --preset <id>` E2E verification across representative `Layout`, `Color` (dark & light), and `Compound` IDs in `tests/cli_e2e.rs`.
     - Add curated golden snapshots in `tests/snapshots/render_engine/` (preserving existing 6 legacy snapshots and adding representative dark, light, `powerline`, and `Compound` showcase snapshots across `Truecolor` / `Ansi256` / `Basic16`).

## Risks / Trade-offs

- **[Expanding `builtin_presets()` from 6 to 26 pushes appended user presets past a single 25–26 row `[Themes]` list viewport on `160x45`]** → Phase 2 explicitly audits `tests/tui_welcome_themes_host_dialogs.rs` and `tests/tui_e2e_workbench.rs` (scrolling/selecting the user preset into view before hover/click assertions) without modifying Wave 4's `[Themes]` UI architecture prematurely.
- **[Running full `preset × fixture × width` matrix over 26 presets could slow down `tests/render_engine_integration.rs`]** → Keep the 26-preset invariant matrix fast in pure in-memory Rust (26 × 12 × 3 renders take tens of milliseconds in debug mode) and keep golden snapshot files curated to the 6 legacy presets plus representative Wave 3 dark/light/powerline/compound presets rather than generating 26+ redundant golden files.
- **[Some muted/separator colors on light themes (`kanagawa-lotus`, `catppuccin-latte`, `gruvbox-light`) or dark themes could collapse onto `palette.bg` when downsampled to `Basic16`]** → Phase 1 verifies WCAG contrast in truecolor and Phase 3 explicitly asserts non-collapse of downsampled `fg`, `info`, `success`, `warning`, and `critical` against downsampled `palette.bg` at both `Ansi256` and `Basic16`, tuning any borderline muted/accent hex within the upstream palette family if needed.
