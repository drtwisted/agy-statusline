# Design

## Context

See `proposal.md` for motivation and scope partition, and `specs/workbench-themes-and-ui/spec.md` for normative behavior contracts.

Codebase exploration across `src/tui/`, `src/config/`, `src/render/`, `src/widgets/`, and `src/host/` surfaced five structural constraints that govern this epic:
1. **Top TUI Chrome Collision (`src/tui/chrome.rs`, `src/tui/layout.rs`):** `WorkbenchLayout::compute` allocates Row 0 to an always-on `Title:` preview strip and Rows 1–2 to `top_strip` (`[1] [Status Line] [Window Title] [Themes] [Host: agy] [Settings]` plus `Mock: [Idle] [Working] [Tool Confirm] [High Context] [Error] * [PREVIEW: ...]`), immediately abutting the `[2] <Tab> (<Breakpoint>)` box border at Row 3.
2. **Flat Global Styling vs. Uncolored Widgets (`src/render/style.rs`, `src/widgets/catalog/`):** Built-in widgets emit semantic `SpanRole` (`Icon`, `Label`, `Value`, `Paren`, `Muted`) and `RenderedSegment.severity` (`Normal`, `Success`, `Info`, `Warning`, `Critical`), leaving `OutputSpan.fg_hint = None`. Meanwhile, `resolve_span_style` currently ignores `RenderedSegment.severity` and has no semantic palette layer between `span.fg_hint` and flat `globals.fg`/`globals.bg`.
3. **Monolithic Presets & Siloed Nerd Font (`src/config/presets.rs`, `src/widgets/options.rs`):** `Preset` has no `kind` discriminator; 5 of 6 built-ins (`default`, `minimal`, `compact`, `detailed`, `nerd-font`) carry zero color definitions, and Nerd Font glyphs are hardcoded exclusively inside `builtin_nerd_font()` via per-widget `options["icon"]`.
4. **Outdated Mock Models & Effort Duplication (`src/widgets/mocks.rs`, `src/widgets/catalog/model.rs`):** `Working`, `HighContext`, and `Error` mocks still emit `Claude Opus 4.1` / `Claude Sonnet 4.5` (`200_000` context windows), while `Idle` / `ToolConfirm` emit `Gemini 2.5 Pro`. On live Antigravity payloads where `display_name` already embeds effort (e.g., `"Gemini 4 Hydrogen (Low)"` with `effort: "low"`), `ModelWidget` appends a redundant `" (low)"`.
5. **Multi-Instance `quota` & Stale Hook Binary Drift (`src/widgets/catalog/budget.rs`, `src/host/`, `src/tui/inspector.rs`):** When an installed `agy` hook binary predates `options.window` (e.g., stale release binary vs. debug TUI build) or when `payload.quota` keys omit hyphenated `-5h`/`-weekly` suffixes so `has_windowed` becomes `false`, both `window: "5h"` and `window: "weekly"` `quota` widgets fall back to `pick_lowest_remaining` and display the weekly limit in both slots. Additionally, `place_gallery_widget_on_bar` silently retargets the Inspector to the placed widget (showing a no-op `[Apply]` row instead of `[+ Duplicate]`).

## Goals / Non-Goals

**Goals:**
- Provide an additive, `schemaVersion: 1`-compatible `ThemeKind` (`layout`, `color`, `compound`) and semantic per-widget `ThemePalette` architecture so Layout and Color themes compose orthogonally and newly placed widgets inherit theme colors automatically.
- Make Nerd Font support universal (`auto | on | off`) across every status line theme/widget and across the TUI Workbench chrome itself, with deterministic offline test overrides and clean ASCII/Unicode fallbacks.
- Declutter TUI chrome into a 1-row `[1]` navigation header while preserving `[1]`–`[4]` numeric focus prefixes and consolidating preview state (`Mock`, `[PREVIEW: ...]`, `Title:`) inside `[4] Live Preview`.
- Align mocks/examples with Google **Gemini Neon**, **Gemini Carbon**, and **Gemini Helium**, eliminate multi-instance `quota` `5h`/`weekly` bleed-through, and detect stale installed hook binaries in `[Host: agy]` and `doctor`.

**Non-Goals:**
- Breaking existing `schemaVersion: 1` `config.json` files, user presets in `<config-dir>/presets/*.json`, or piped `statusLine` / `--title` circuit-breaker budgets (`<= 1500ms`, zero raw-mode/TTY queries in piped mode).
- Building external Alacritty/Kitty/Base16 theme file converters or v2 per-character truecolor gradient post-processors (`E4`) in this epic.

## Architecture & Component Boundaries

```text
+-----------------------------------------------------------------------------+
|                         CONFIG & PRESET LAYER (src/config/)                 |
|                                                                             |
|  Config (schemaVersion: 1)               Preset                             |
|  +-- lines: Vec<LineConfig>              +-- kind: layout | color | compound|
|  +-- title: TitleConfig                  +-- lines / title (layout,compound)|
|  +-- globals: GlobalConfig               +-- palette (color, compound)      |
|      +-- nerd_font: auto | on | off      +-- layout_globals / color_globals |
|      +-- palette: Option<ThemePalette>                                      |
+-------------------+-----------------------------------+---------------------+
                    |                                   |
                    v                                   v
+-------------------------------------+   +-----------------------------------+
|   WIDGET & RENDER LAYER             |   |   WORKBENCH TUI LAYER (src/tui/)  |
|   (src/widgets/, src/render/)       |   |                                   |
|                                     |   | [1] Single-row Nav + Settings     |
| - Widget::default_nerd_icon()       |   | [2] Main Pane (Gallery / Themes   |
| - Quota 5h/weekly strict isolation  |   |     with Layout|Color|Compound)   |
| - Model effort suffix dedup         |   | [3] Inspector ([+ Duplicate],     |
| - Style Cascade:                    |   |     clear Draft vs Bar header)    |
|   instance.fg/bg                    |   | [4] Live Preview Dock:            |
|     -> inherit_colors               |   |     Mock: < Working > + [PREVIEW] |
|     -> span.fg_hint                 |   |     Title preview + Status lines  |
|     -> ThemePalette (severity ->    |   | - Nerd Font UI glyphs when active |
|        widget/category -> role/base)|   | - Host stale-binary check         |
|     -> globals.fg/bg                |   +-----------------------------------+
+-------------------------------------+
```

## Decisions

### Decision 1: Decluttered 1-Row `[1]` Header + `[4]` Live Preview Consolidation Preserving `[1]`–`[4]` (D-001)
- **Choice:** Collapse the top TUI header to a single `[1]` navigation row (`[1]` badge, app/dirty indicator, clean tab pills for `Status Line`, `Window Title`, `Themes`, `Host`, and right-aligned `Settings`), preserve `[1]`, `[2]`, `[3]`, `[4]` numeric prefixes on all four sections, strip `(Wide 3-col)`-style debug breakpoint suffixes from `[2]`/`[3]` pane titles, and relocate the compact `Mock: < Scenario >` cycle selector, `[PREVIEW: ...]` badge, and contextual `Title:` preview line into the `[4] Live Preview` dock.
- **Rationale:** Reclaims two vertical rows for the editing workspace, removes the 4-row bracket collision at the top of the screen, keeps `1`–`4` keyboard focus badges explicit, and co-locates `Mock` and `Title:` with the preview output they control.
- **Alternatives Considered:**
  - *Keep a 2-row top header with `Mock:` on Row 2:* Still splits preview controls away from `[4]` and crowds compact viewports.
  - *Remove `[1]`–`[4]` numeric prefixes:* Weakens discoverability of `1`–`4` section focus shortcuts; explicitly rejected by user preference.

### Decision 2: Three-Kind Theme Model (`layout`, `color`, `compound`) & Per-Widget `ThemePalette` Cascade (D-002)
- **Choice:**
  - Add `ThemeKind` (`layout`, `color`, `compound`; defaulting user presets without `kind` to `compound` for backward compatibility) to `Preset`.
  - Add an optional `ThemePalette` to `GlobalConfig` containing base/role tokens (`fg`, `bg`, `muted`, `separator`), semantic severity overrides (`info`, `success`, `warning`, `critical`), category accents (`agent`, `modes`, `session`, `host`, `model`, `budget`, `git`, `layout`), and optional per-widget overrides (`widgets: BTreeMap<String, ColorSpec>` or fg/bg style entry).
  - Thread `RenderedSegment.severity` and widget identity/category into Wave 6 style resolution (`src/render/style.rs`) below explicit `WidgetInstance.fg`/`bg`, `inherit_colors`, and `span.fg_hint`, so different widgets automatically receive distinct harmonious colors from the active palette and escalate to warning/critical colors dynamically.
  - Partition `apply_preset` so `Layout` presets update `lines` (+ optional `title`) and structural layout globals (`default_padding`, `default_separator`, `minimalist`) while preserving `globals.palette`/`fg`/`bg`; `Color` presets update `globals.palette` and color globals while preserving `lines`/`title` and structural layout globals; and `Compound` presets update both.
- **Rationale:** Makes Layout and Color themes genuinely orthogonal, ensures newly added Gallery widgets immediately adopt the active Color theme without re-applying presets, and supports signature Compound presets cleanly.
- **Alternatives Considered:**
  - *Monochrome `globals.fg` / `globals.bg` color themes:* Produces flat single-color bars that cannot distinguish `cwd`, `git_status`, `model`, and `quota`.
  - *Mutating `WidgetInstance.fg` in place on Color theme apply:* Destroys user per-widget overrides and leaves subsequently added Gallery widgets unstyled.

### Decision 3: Universal Nerd Font Detection, Widget Defaults & TUI Chrome Enhancement (D-003)
- **Choice:**
  - Introduce a 3-state Nerd Font setting (`auto` default, `on`, `off`) with deterministic environment/test injection (so piped/snapshot tests remain 100% deterministic regardless of the developer machine's installed fonts) and lightweight local OS font-directory detection (`~/Library/Fonts`, `/Library/Fonts`, `~/.local/share/fonts`, `/usr/share/fonts`, Windows Fonts) cached out of the hot path.
  - Extend `Widget` with a canonical `default_nerd_icon(&self, instance: &WidgetInstance) -> Option<&'static str>` (and enrich `ICON_OPTION` glyph presets with Nerd Font icons) so when Nerd Font resolves to active and effective `raw` is `false`, every built-in widget emits a crisp icon across *all* themes unless overridden (`options.icon` non-empty overrides; explicit `""` suppresses).
  - Upgrade TUI Workbench chrome (`chrome.rs`, `gallery.rs`, `themes.rs`, `inspector.rs`, `welcome.rs`, `settings.rs`, `host.rs`) to use Nerd Font UI glyphs when active, falling back cleanly to ASCII/Unicode when `off`.
- **Rationale:** Unlocks Nerd Font polish across every layout/color/compound combination and the TUI interface itself while respecting SSH/non-Nerd-Font terminals via `auto | on | off` and preserving deterministic tests.
- **Alternatives Considered:**
  - *Keep Nerd Font as a single `nerd-font` preset:* Forces users to abandon `detailed`, `compact`, or custom layouts just to get icons.
  - *Terminal CSI/OSC active-font probing:* Unsupported or blocked across most terminals and violates piped-mode zero-TTY-query rules.

### Decision 4: Curated Linux/Dev Community Color Theme Roster Led by Kanagawa Variations (D-004)
- **Choice:** Ship 16 built-in `Color` themes with authentic per-widget palette mappings and verified Truecolor / ANSI-256 / Basic-16 rendering:
  - **Kanagawa:** `kanagawa-wave`, `kanagawa-dragon`, `kanagawa-lotus` (light)
  - **Catppuccin:** `catppuccin-mocha`, `catppuccin-macchiato`, `catppuccin-latte` (light)
  - **Tokyo Night:** `tokyo-night`, `tokyo-night-storm`
  - **Gruvbox:** `gruvbox-dark`, `gruvbox-light` (light)
  - **Rose Pine:** `rose-pine`, `rose-pine-moon`
  - **Nord:** `nord`
  - **Dracula:** `dracula`
  - **Everforest:** `everforest-dark`
  - **One Dark:** `one-dark`
  Reclassify structural built-ins (`default`, `minimal`, `compact`, `detailed`, and evolved `powerline` / legacy-compatible `nerd-font`) as `Layout` themes, and provide `Compound` themes (`high-contrast` plus curated layout+palette showcase presets).
- **Rationale:** Covers the dominant palettes in the Linux/Neovim/terminal community—including all three canonical Kanagawa variants—while keeping existing preset IDs valid for CLI `--preset` callers.
- **Alternatives Considered:**
  - *Shipping only 3–4 generic dark palettes:* Misses major community standards and light-terminal variants (`kanagawa-lotus`, `catppuccin-latte`, `gruvbox-light`).

### Decision 5: Gemini Neon/Carbon/Helium Examples, Multi-Instance `quota` Isolation & Stale Hook Detection (D-005)
- **Choice:**
  - Update all five `MockScenario` contexts (`Idle`, `Working`, `ToolConfirm`, `HighContext`, `Error`), preview examples, and affected golden snapshots to Google's **Gemini Neon**, **Gemini Carbon**, and **Gemini Helium** (`1_048_576` context window, scaled token counts preserving warning/critical percentages), while preserving targeted unit tests that exercise `3p-*` third-party quota family routing.
  - Deduplicate trailing `(<effort>)` in `ModelWidget` when the resolved model name already ends with case-insensitive `(<effort>)`, and recognize `"neon"`, `"carbon"`, `"helium"`, and `"hydrogen"` as Gemini family models in `QuotaWidget`.
  - Harden `QuotaWidget` window matching to recognize `-5h`/`_5h`/`-5hr`/bare `5h` and `-weekly`/`_weekly`/`-7d`/`_7d`/bare `weekly`/`7d` (plus optional bucket window metadata) and prevent `window: "5h"` from ever selecting a bucket whose `reset_in_seconds > 18_000` (>5h).
  - Add installed hook binary version/build staleness detection to `src/host/` (`doctor` and `[Host: agy]`) with one-action hook refresh, and replace the no-op `[Apply]` row on placed widgets in `src/tui/inspector.rs` with `[+ Duplicate]` + unmistakable Draft vs. Placed headers.
- **Rationale:** Directly resolves both the live stale-binary root cause and payload-key edge cases behind dual `quota` widgets showing weekly quota, while bringing all examples onto current Google Antigravity models.
- **Alternatives Considered:**
  - *Only rebuilding local release binary without hardening `QuotaWidget` or `doctor`:* Leaves users vulnerable to stale hook binaries after future upgrades and to non-hyphenated quota key variations.

### Decision 6: Dependency-Ordered Four-Wave Decomposition (D-006)
- **Choice:** Execute `epic-2-workbench-themes` across four sequential waves:
  1. `epic-2-workbench-themes-wave-1-quota-and-models` — `QuotaWidget` 5h/weekly isolation, `ModelWidget` effort deduplication, Gemini Neon/Carbon/Helium mock & snapshot migration, stale hook binary diagnostics, and Inspector `[+ Duplicate]` UX.
  2. `epic-2-workbench-themes-wave-2-nerd-font-and-palettes` — `ThemeKind`, `ThemePalette` schema & per-widget/severity style cascade, orthogonal `apply_preset` composition, and universal Nerd Font (`auto | on | off`) detection + widget default icons.
  3. `epic-2-workbench-themes-wave-3-color-theme-catalog` — 16 Linux/dev `Color` themes (Kanagawa Wave/Dragon/Lotus, Catppuccin, Tokyo Night, Gruvbox, Rose Pine, Nord, Dracula, Everforest, One Dark), `Layout` theme reclassification, and `Compound` showcase presets with multi-color-level snapshots.
  4. `epic-2-workbench-themes-wave-4-tui-chrome-and-themes-ux` — 1-row `[1]` top bar + `[4] Live Preview` dock consolidation (keeping `[1]`–`[4]`), Nerd Font-enhanced TUI chrome, and 3-kind `[Themes]` browser with swatches and terminal-bg toggle.
- **Rationale:** Ordering model/quota fixes first prevents double-churning golden snapshots in Wave 3/4; building schema/style/Nerd Font primitives in Wave 2 unlocks pure catalog authoring in Wave 3 and clean TUI integration in Wave 4.
- **Alternatives Considered:**
  - *Starting with Wave 4 TUI overhaul first:* Would require reworking `[Themes]` and Nerd Font TUI chrome once Wave 2/3 types land.

## Risks / Trade-offs

- **[Nerd Font `auto` detection causing non-deterministic test snapshots across developer machines]** → Pin `RenderOptions` / `CliEnv` / test harnesses to explicit Nerd Font resolution (`off` by default in existing deterministic unit/snapshot harnesses unless testing Nerd Font mode, `auto` only when snapshotting real host environment in `RenderOptions::from_env()`).
- **[Reclassifying `builtin_presets()` and expanding the catalog from 6 to 22+ entries affecting existing tests asserting `presets.len() == 6`]** → Audit all `builtin_presets()` callers (`tests/config_presets_and_transfer.rs`, `tests/render_engine_integration.rs`, `welcome.rs`, `themes.rs`) during Wave 2/3 so legacy IDs (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) remain addressable by ID while catalog helpers expose `by_kind(ThemeKind)`.
- **[Moving `Mock` and `Title:` into `[4] Live Preview` tightening vertical space on `40x12` minimum viewports]** → Make the `Title:` preview line inside `[4]` adaptive (shown when non-empty on viewports with sufficient height or when `[Window Title]` / title-bearing theme preview is active, collapsing gracefully at `height == 12`) and verify across the full responsive viewport matrix in Wave 4.
- **[Color theme background fill vs. transparent terminal background preference]** → Support optional `palette.bg` with a clean `use_theme_bg` / terminal-background toggle so users can choose solid status bar backgrounds or transparent terminal backgrounds without losing per-widget foreground accents.

## Open Questions

All epic-level scope and architecture questions are settled; wave-specific technical questions are delegated explicitly to Waves 1–4:
- **Wave 1:** Exact `QuotaWidget` key tokenizer rules + `18_000s` reset guard behavior on missing `reset_in_seconds`, exact `Gemini Neon` / `Carbon` / `Helium` per-scenario effort assignments, and `--version` vs. binary hash/mtime check for stale installed hooks.
- **Wave 2:** Exact `ThemePalette` JSON key naming, category-vs-widget fallback matrix across all 23 widgets, `icon: ""` explicit suppression vs. `None` default Nerd Font fallback, and where `nerd_font` lives (`GlobalConfig` vs. `_local` override).
- **Wave 3:** Exact hex codes for each of the 16 built-in Linux/dev palettes, default `bg` behavior (terminal-transparent vs. surface fill), and which `Compound` showcase presets ship alongside `high-contrast`.
- **Wave 4:** Exact `[1]` top bar and `[4] Live Preview` header hit-test geometry across `WideSplit`, `MediumSplit`, `NarrowOverlay`, and `CompactOverlay` (`40x12`), Nerd Font TUI glyph table, and `[Themes]` kind-filter keyboard/mouse bindings.
