# Proposal

## Why

Once Wave 2 lands the `layout` / `color` / `compound` schema, per-widget `ThemePalette` cascade, and universal Nerd Font support, `agy-statusline` needs a rich built-in theme catalog featuring the most popular Linux/Neovim/terminal color themes—including **Kanagawa's variations** (`Wave`, `Dragon`, `Lotus`)—alongside clean `Layout` presets and signature `Compound` showcase themes.

## What Changes

- Investigate and specify Wave 3 of `epic-2-workbench-themes` covering the built-in 3-kind theme catalog and multi-color-level rendering verification:
  - Author 16 built-in `Color` themes with authentic per-widget/per-category accents, muted/separator tokens, and severity palettes:
    - **Kanagawa:** `kanagawa-wave`, `kanagawa-dragon`, `kanagawa-lotus`
    - **Catppuccin:** `catppuccin-mocha`, `catppuccin-macchiato`, `catppuccin-latte`
    - **Tokyo Night:** `tokyo-night`, `tokyo-night-storm`
    - **Gruvbox:** `gruvbox-dark`, `gruvbox-light`
    - **Rose Pine:** `rose-pine`, `rose-pine-moon`
    - **Nord:** `nord`
    - **Dracula:** `dracula`
    - **Everforest:** `everforest-dark`
    - **One Dark:** `one-dark`
  - Reclassify existing structural presets (`default`, `minimal`, `compact`, `detailed`, and evolved `powerline` / legacy-compatible `nerd-font` alias) as `Layout` themes that preserve any active `Color` palette when applied.
  - Ship `Compound` themes (`high-contrast` plus curated layout-and-palette showcase presets) that set both widget layout and colors together.
  - Verify contrast, ANSI-256 / Basic-16 downsampling legibility, CLI `preview --preset <id>` compatibility, and golden snapshots across dark and light palettes.
- **Handoff Output:** Atomic Tier 3 Phase changes named `epic-2-workbench-themes-wave-3-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `community-theme-catalog`: Wave-level contract for the built-in `Layout`, `Color` (Kanagawa Wave/Dragon/Lotus + Linux/dev community palettes), and `Compound` theme catalog, legacy preset ID compatibility, and multi-color-level legibility invariants.

### Modified Capabilities
- `config-presets-and-import-export`: Expand the embedded built-in preset catalog from 6 monolithic presets to categorized `Layout`, `Color`, and `Compound` built-in themes while preserving existing preset IDs and user `presets/*.json` override semantics.

## Impact

- **Parent Epic:** `openspec/changes/epic-2-workbench-themes/`
- **Depends on:** `epic-2-workbench-themes-wave-1-quota-and-models` (Gemini Neon/Carbon/Helium snapshot baselines) and `epic-2-workbench-themes-wave-2-nerd-font-and-palettes` (`ThemeKind`, `ThemePalette`, and universal Nerd Font support).
- **Consumed by:** `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux` (`[Themes]` browser, Welcome starter theme picker, and palette swatch previews).
- **Open Questions to Investigate:**
  1. What exact canonical hex values from upstream specifications (rebelot/kanagawa.nvim, catppuccin/palette, folke/tokyonight.nvim, morhetz/gruvbox, rose-pine, nordtheme, dracula, sainnhe/everforest, onedark) map to each widget slot and severity level across all 16 `Color` themes?
  2. Should built-in `Color` themes default to transparent terminal background (`bg: None`, storing surface `bg` as an opt-in bar fill) or solid themed bar `bg` by default, so both dark and light (`kanagawa-lotus`, `catppuccin-latte`, `gruvbox-light`) themes look crisp out of the box?
  3. Which 2–3 signature `Compound` showcase presets (e.g., `kanagawa-powerline`, `tokyo-night-detailed`, `catppuccin-pill`) should ship alongside `high-contrast`, and how should the legacy `"nerd-font"` preset ID behave when selected via `agy-statusline preview --preset nerd-font`?
