# Proposal

## Why

`agy-statusline`'s interactive TUI top chrome stacks four colliding rows (`Title:` preview bar, `[1]` bracket-heavy tab strip, 5-button `Mock:` strip, and workspace border) that feel cluttered and noisy, while its examples still feature Anthropic Claude and outdated Gemini 2.5 models instead of Google's current Antigravity lineup (**Gemini Neon**, **Gemini Carbon**, **Gemini Helium**), and multi-instance `5h` + `weekly` `quota` setups can misrender both slots as weekly when bucket keys vary or an installed hook binary is stale. At the same time, themes are currently monolithic layout-plus-global presets where Nerd Font support is trapped in a single `"nerd-font"` preset and no orthogonal **Layout**, **Color** (per-widget semantic palettes), and **Compound** theme model or curated Linux/dev community palette catalog (including **Kanagawa** variations) exists.

## What Changes

- Establish the Tier 1 epic (`epic-2-workbench-themes`) defining the cross-cutting 3-kind theme architecture (`layout`, `color`, `compound`), per-widget semantic color palettes, universal Nerd Font support across status lines and TUI chrome, decluttered TUI layout preserving `[1]`–`[4]` section focus prefixes, Google **Gemini Neon / Carbon / Helium** mock examples, and multi-instance `quota` + stale-hook hardening.
- Lock the epic scope partition grounded in the existing `schemaVersion: 1` configuration, Wave 5/6 render pipeline, and Wave 8 TUI contracts:
  - **In-Scope:**
    - **Multi-instance `quota` & Hook Binary Diagnostics + Google Model Refresh:** Broaden `quota` `5h`/`weekly` bucket classification (supporting non-hyphenated keys/fields and guarding `window: "5h"` against selecting `>5h` reset buckets), surface stale/mismatched installed hook binary warnings with one-action update in `[Host: agy]` and `doctor`, add Inspector widget duplication (`[+ Duplicate]`) without misleading no-op `[Apply]` buttons, suppress duplicate `(<effort>)` suffixes in `ModelWidget`, and migrate all `MockScenario` examples, preview fixtures, and snapshots to **Gemini Neon**, **Gemini Carbon**, and **Gemini Helium**.
    - **Universal Nerd Font System (`auto | on | off`):** Local OS font-directory Nerd Font auto-detection paired with an explicit user override in Welcome/Settings; canonical default Nerd Font glyphs across all built-in widgets so *every* theme supports Nerd Font icons automatically; and Nerd Font-enhanced TUI Workbench UI chrome with clean ASCII/Unicode fallback.
    - **Three-Kind Theme Architecture (`layout`, `color`, `compound`) & Per-Widget `ThemePalette`:** Classify themes into `Layout` (widget arrangement, title, separators/padding — preserving active colors), `Color` (semantic `ThemePalette` with base/muted/separator tokens, severity colors, and per-category/per-widget accent colors — preserving widget layout and coloring newly added Gallery widgets automatically), and `Compound` (both layout and colors/per-widget styling).
    - **Popular Linux/Dev Color Theme Pack (including Kanagawa variations):** Built-in `Color` themes led by **Kanagawa Wave, Kanagawa Dragon, and Kanagawa Lotus**, alongside **Catppuccin** (Mocha, Macchiato, Latte), **Tokyo Night** (Night, Storm), **Gruvbox** (Dark, Light), **Rose Pine** (Main, Moon), **Nord**, **Dracula**, **Everforest Dark**, and **One Dark**, paired with refined `Layout` themes and showcase `Compound` presets.
    - **Decluttered TUI Top Chrome & 3-Kind `[Themes]` Browser:** Collapse the top header into a single clean `[1]` navigation bar, keep `[1]`–`[4]` numeric focus prefixes on all four sections, remove debug breakpoint labels from pane borders, relocate `Mock` cycling, staged preview badges, and `Title:` preview into the `[4] Live Preview` dock, and upgrade `[Themes]` with kind filtering (`Layout`, `Color`, `Compound`, `All`), palette swatches, and terminal-bg toggling.
  - **Deferred (behind clean extension seams):**
    - External Base16 / Base24 / Kitty / Alacritty `.toml`/`.yaml` theme importer CLI subcommand — preserved behind the `PresetCatalog` and `ThemePalette` JSON schema.
    - Per-character horizontal truecolor text gradients (`E4`) and background-bridging Powerline segment post-processors (`E8`) beyond standard separator/palette styling.
    - Terminal emulator CSI/OSC font-query probing (not portably supported across terminal emulators; covered by OS font-dir detection + explicit `auto | on | off` preference).
  - **Dropped:**
    - Siloing Nerd Font support inside a single dedicated preset while leaving other layouts without Nerd Font access.
    - Showcasing Anthropic Claude or legacy Gemini 2.5 model names in user-facing TUI mock scenarios and default preview examples.
  - **Deferred Technical Decisions:**
    - Exact `QuotaWidget` bucket-key tokenization & `reset_in_seconds` ceiling rules and stale-hook binary fingerprint comparison mechanism (resolved in Wave 1).
    - Exact `ThemePalette` JSON field schema, per-widget vs category fallback table, and OS Nerd Font directory scan caching rules (resolved in Wave 2).
    - Final hex palette token mappings and ANSI-256 / Basic-16 downsampling verification across all built-in Linux/dev color themes and compound showcase presets (resolved in Wave 3).
    - Exact `[1]` top bar and `[4] Live Preview` responsive breakpoint compaction below 70 columns and Nerd Font TUI glyph table (resolved in Wave 4).
- Define a **3-tier OpenSpec planning cascade**:
  1. This root epic change (`epic-2-workbench-themes`)
  2. Four dependency-ordered **Wave Investigation OpenSpec handoffs**:
     - `epic-2-workbench-themes-wave-1-quota-and-models`
     - `epic-2-workbench-themes-wave-2-nerd-font-and-palettes`
     - `epic-2-workbench-themes-wave-3-color-theme-catalog`
     - `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`
  3. Atomic **Phase Implementation OpenSpec changes** generated just-in-time by each wave, strictly named `epic-2-workbench-themes-wave-<W>-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `workbench-themes-and-ui`: Cross-cutting contract for the three-kind theme model (`layout`, `color`, `compound`) with per-widget semantic `ThemePalette` resolution, universal Nerd Font detection and icon rendering across widgets and TUI chrome, decluttered `[1]`–`[4]` TUI layout and `[4] Live Preview` dock, Google Gemini Neon/Carbon/Helium mock lineup, multi-instance `quota` + stale-hook safeguards, and the `epic-2-workbench-themes` Wave-to-Phase cascade convention.

### Modified Capabilities

## Impact

- Creates the `epic-2-workbench-themes` OpenSpec planning hierarchy in `openspec/changes/`.
- Produces 4 downstream proposal-only Wave Investigation handoffs:
  - `epic-2-workbench-themes-wave-1-quota-and-models`
  - `epic-2-workbench-themes-wave-2-nerd-font-and-palettes`
  - `epic-2-workbench-themes-wave-3-color-theme-catalog`
  - `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux`
- Downstream waves will touch `src/config/` (`schema.rs`, `presets.rs`), `src/render/style.rs`, `src/widgets/` (`contract.rs`, `options.rs`, `mocks.rs`, `catalog/`), `src/host/`, `src/cli/doctor.rs`, `src/tui/` (`layout.rs`, `chrome.rs`, `themes.rs`, `inspector.rs`, `interaction.rs`, `gallery.rs`, `settings.rs`, `welcome.rs`, `host.rs`), and integration/snapshot suites during Tier 3 phase execution via `apply-wave`.
