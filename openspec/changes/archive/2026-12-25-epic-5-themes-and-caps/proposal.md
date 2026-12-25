# Proposal

## Why

Users customizing and sharing `agy-statusline` setups currently hit five concrete workflow and expressive-styling gaps: (1) there is no way to export or import standalone shareable themes—only full `settings.json` configurations—preventing easy theme sharing across users; (2) `[4] Live Preview` always renders in live terminal output mode, hiding `flex_spacer` elements, explicit `separator` widgets, and `hide_when`-suppressed widgets so users cannot see, click, inspect, or reorder them directly in the preview; (3) widget icons and glyph fields still rely on linear cycling through a small preset list or raw text entry instead of a visual Symbol Picker modal with Nerd Font glyphs (when available), emojis, caps, and ASCII/Unicode symbols; (4) the Property Inspector's top widget live preview sits flush against its borders and action rows with zero breathing room; and (5) themes and individual widgets lack arbitrary start-cap, end-cap, and separator symbols, viewport-midpoint center-mode cap mirroring, and built-in pilled themes built on those primitives.

## What Changes

- Establish the Tier 1 epic (`epic-5-themes-and-caps`) governing cross-cutting contracts for arbitrary element caps and separators with viewport-midpoint center-mode mirroring, a reusable Option A rounded Symbol Picker modal, padded Property Inspector live preview, Live Preview Edit mode (default) vs In-Use mode, portable `.json` and compressed `agyt1z:` theme sharing (CLI + TUI), and built-in pilled themes.
- Lock the epic scope partition grounded in the existing `schemaVersion: 1` config, `Preset` / `VisualGlobals` catalog, `SeparatorRenderer` / `RenderPostProcessor` render pipeline, and Option A Full Rounded + Soft Pills (`tui-rounded-design-system`) workbench TUI:
  - **In-Scope:**
    - **Arbitrary Start/End Caps & Separators (Global + Per-Widget Overrides):** Add theme-wide (`GlobalConfig` / `VisualGlobals`) and per-widget (`WidgetInstance`) support for any UTF-8 symbol as `start_cap`, `end_cap`, and `separator`, with auto pill-blend color inheritance (`cap.fg = widget.bg`, `cap.bg = outer bar bg` when a widget has a background; falling back to `widget.fg` when transparent) plus optional explicit cap color overrides.
    - **Viewport-Midpoint Center-Mode:** Add theme-wide center-mode cap orientation that keeps `start_cap..end_cap` (`S..E`) on elements left of the rendered viewport midpoint (`col < width / 2`) and mirrors to `end_cap..start_cap` (`E..S`) on elements right of center, with deterministic Nerd Font Off fallbacks and accurate `WidgetHitSpan` bounds.
    - **Reusable Option A Rounded Symbol Picker Modal:** Build a reusable rounded modal mirroring `src/tui/color_picker.rs` (Option A `BorderType::Rounded`, zero square-bracket chrome) with categorized browsing (`Caps / Powerline`, `Nerd Font` [availability-aware], `Emoji`, `Symbols / ASCII`), search/filter, custom symbol entry, and `Default`/`None` actions—reused everywhere symbols are selected (widget `icon`, `custom_symbol`, `separator`, global `default_separator`, and global/per-widget `start_cap` / `end_cap` / `separator`).
    - **Property Inspector Live Preview Clean Spacing:** Give the widget live preview at the top of the Property Inspector clean vertical and horizontal breathing room while collapsing gracefully down to `40x12`.
    - **Live Preview Edit Mode (Default) vs In-Use Mode:** Default `[4] Live Preview` to **Edit mode**, rendering clickable expanding `flex_spacer` guides and dimmed clickable chips for `hide_when`-hidden widgets and explicit `separator` widgets; provide a toggle in `[4]`'s header (and hotkey) to switch to **In-Use mode** for true-to-terminal output.
    - **Portable Theme Export & Import (`.json` + `agyt1z:` Share Strings):** Support exporting the active configuration or a catalog preset as either a portable `.json` theme file (unified with `<config-dir>/presets/*.json` `Preset` schema) or a compressed `agyt1z:` single-line share string (pure-Rust deflate + base64url), and importing either format via CLI (`theme export` / `theme import`) and the TUI `Themes` tab into `<config-dir>/presets/` (with `custom_command` safety checks and optional immediate apply).
    - **Built-In Pilled Themes:** Add curated built-in pilled themes (a `pilled` Layout preset plus Compound pilled themes including a Center-Mode showcase) constructed exclusively with the new cap, separator, and center-mode primitives, with clean Nerd Font Off fallbacks.
  - **Deferred (behind clean extension seams):**
    - Remote/URL theme registry fetching or online community gallery sync — preserved behind the local `Preset` / `agyt1z:` codec and `<config-dir>/presets/` catalog boundary.
    - Per-cap custom color gradients or animated/dynamic caps — preserved behind `RenderPostProcessor` and optional explicit cap color override fields.
    - Persistent cross-session "Recent Symbols" history in `_local.workbench` — preserved behind the Symbol Picker's category tab seam.
  - **Dropped:**
    - Uncompressed `agyt1:`-only share format without deflate compression (standardizing on `agyt1z:` compressed share strings alongside readable `.json` files).
    - Reintroducing square-bracket `[Label]` chrome in any new picker, header toggle, or theme transfer dialog (all new TUI surfaces follow `tui-rounded-design-system`).
  - **Deferred Technical Decisions:**
    - Exact schema field names, `Option<String>` vs explicit empty-string clear semantics for per-widget cap/separator overrides, exact center-mode tie-breaking when an element straddles `width / 2` or width is unbounded, and Nerd Font Off cap fallback mapping (resolved in Wave 1).
    - Exact Symbol Picker tab layout, curated glyph catalog sizes, search/filter keybindings, narrow-viewport (`40x12`..`99x24`) modal compaction, Inspector preview box framing vs whitespace margins, and Edit-mode chip/flex visual styling and hit-testing (resolved in Wave 2).
    - Exact `agyt1z:` envelope framing, maximum decompressed payload guard (zip-bomb protection), CLI subcommand flags (`theme export` / `theme import`), TUI modal flows for export/import/paste, and the exact roster/palettes of new built-in pilled themes (resolved in Wave 3).
- Define a **3-tier OpenSpec planning cascade**:
  1. This root epic change (`epic-5-themes-and-caps`)
  2. Three dependency-ordered **Wave Investigation OpenSpec handoffs**:
     - `epic-5-themes-and-caps-wave-1-caps-and-center-mode`
     - `epic-5-themes-and-caps-wave-2-pickers-and-preview-ux`
     - `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`
  3. Atomic **Phase Implementation OpenSpec changes** generated just-in-time by each wave, strictly named `epic-5-themes-and-caps-wave-<W>-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `theme-studio-and-caps-roadmap`: Cross-cutting roadmap contract for global and per-widget start/end caps and separators with auto pill-blend coloring, viewport-midpoint center-mode mirroring, the reusable Option A rounded Symbol Picker modal, padded Property Inspector widget preview, Live Preview Edit (default) vs In-Use modes, portable `.json` and `agyt1z:` theme sharing (CLI + TUI), built-in pilled themes, and the `epic-5-themes-and-caps` Wave-to-Phase cascade convention.

### Modified Capabilities

## Impact

- Creates the `epic-5-themes-and-caps` OpenSpec planning hierarchy in `openspec/changes/`.
- Produces 3 downstream proposal-only Wave Investigation handoffs:
  - `epic-5-themes-and-caps-wave-1-caps-and-center-mode`
  - `epic-5-themes-and-caps-wave-2-pickers-and-preview-ux`
  - `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`
- **TUI Design System & Parity Impact:** Downstream waves touching `src/tui/` MUST comply with Option A (`tui-rounded-design-system`) and affect:
  - **Nerd Font ON/OFF parity:** Symbol Picker modal, Live Preview Edit-mode guides/chips, Inspector preview framing, Themes Export/Import modals, and pilled theme previews MUST emit zero BMP PUA (`U+E000..=U+F8FF`) codepoints when Nerd Font is Off (and the Symbol Picker MUST gracefully reflect Nerd Font availability).
  - **Mouse hit rects:** New clickable regions are added for the Symbol Picker grid/tabs/buttons, Live Preview Edit/In-Use header toggle, Edit-mode clickable `flex_spacer` / hidden-widget / explicit-separator spans, and Themes tab Export/Import controls.
  - **Narrow terminal widths (`160x45`..`40x12`):** Inspector preview padding, `[4]` header toggle compaction, Symbol Picker modal sizing, and Theme Export/Import modal layout MUST remain usable and overlap-free down to `40x12`.
- **Codebase & Dependency Impact (during Tier 3 execution):**
  - `src/config/` (`schema.rs`, `presets.rs`, `palettes.rs`, `transfer.rs`, new theme-sharing codec)
  - `src/render/` (`layout.rs`, `pipeline.rs`, `style.rs`, `nerd_font.rs`)
  - `src/cli/` (`mod.rs`, `transfer_cmd.rs` or new `theme_cmd.rs`)
  - `src/tui/` (`app.rs`, `chrome.rs`, `inspector.rs`, `settings.rs`, `themes.rs`, `layout.rs`, `input.rs`, `interaction.rs`, `dialogs.rs`, plus a new reusable `symbol_picker.rs` module)
  - `Cargo.toml` (Wave 3 adds one lean pure-Rust deflate crate such as `flate2` with `rust_backend` / `miniz_oxide`, preserving `unsafe_code = "deny"`).
