# Proposal

## Why

Users who craft custom status bar themes—especially with the new caps, separators, center-mode, and color palettes—currently have no way to export or import standalone themes to share with others, and the built-in catalog lacks pilled themes that showcase and dogfood the new cap, separator, and center-mode primitives.

## What Changes

- Design and specify a portable **Theme Export & Import** subsystem unified with the existing `Preset` / `<config-dir>/presets/*.json` format supporting both:
  - Human-readable `.json` theme files (stripping `_local` metadata, carrying `id`, `name`, `description`, `tags`, `kind`, `lines`, optional `title`, and `visual_globals` including caps/separators/center-mode/palette).
  - Compact single-line compressed `agyt1z:<base64url>` share strings (pure-Rust deflate + base64url with strict encoded/decompressed byte caps).
- Add CLI theme sharing workflows (`theme export` / `theme import` with auto-detection for `.json` file, raw JSON stdin, or `agyt1z:` share string, `custom_command` safety confirmation, and `<config-dir>/presets/` installation) and Option A rounded TUI `Themes` tab Export/Import modals (supporting file path and copy/paste share string workflows, immediate catalog reload, and optional apply).
- Add curated built-in **Pilled themes** (a `pilled` Layout preset plus Compound pilled themes paired with popular palettes including a Center-Mode showcase) built exclusively from Wave 1's cap, separator, and center-mode primitives with deterministic Nerd Font Off fallbacks.
- Handoff Output: Decompose into atomic Tier 3 phase handoffs strictly named `epic-5-themes-and-caps-wave-3-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `theme-export-import-sharing`: Portable `.json` and compressed `agyt1z:` theme serialization/deserialization with decompression limits and `custom_command` safety checks, CLI `theme export`/`import` subcommands, and TUI `Themes` tab export/import workflows writing into `<config-dir>/presets/`.

### Modified Capabilities
- `community-theme-catalog`: Expand the built-in preset catalog with curated Pilled Layout and Compound themes (including a Center-Mode showcase) built using the Wave 1 cap/separator engine and verified under both Nerd Font On and Off.
- `tui-decluttered-chrome-and-theme-browser`: Add Option A rounded Export and Import actions/modals to the `Themes` tab with live catalog reload and non-destructive preview/apply integration.
- `cli-host-and-config-subcommands`: Expose non-interactive theme export and import subcommands alongside existing config `export`/`import`.

## Impact

- Parent epic: `openspec/changes/epic-5-themes-and-caps/`
- Depends on: `epic-5-themes-and-caps-wave-1-caps-and-center-mode`, `epic-5-themes-and-caps-wave-2-pickers-and-preview-ux` (Decision D-003)
- Consumed by: End users sharing themes and built-in `Themes` catalog
- **TUI Design System & Parity Impact:**
  - All new `Themes` tab action controls and Export/Import modals follow Option A (`tui-rounded-design-system`) reusing `src/tui/style.rs` and `src/tui/icons.rs` with zero square-bracket `[Label]` chrome.
  - **Nerd Font ON/OFF parity:** Export/Import modal chrome and all new built-in Pilled themes MUST emit zero BMP PUA (`U+E000..=U+F8FF`) codepoints when Nerd Font is Off.
  - **Mouse hit rects & narrow widths (`160x45`..`40x12`):** New `Themes` tab Export/Import action buttons and modal form/action buttons MUST maintain aligned hit rects and overlap-free layouts down to `40x12`.
- Likely target modules (during Tier 3 execution): `Cargo.toml` (pure-Rust deflate crate), `src/config/presets.rs`, `src/config/transfer.rs` (or new `src/config/theme_share.rs`), `src/cli/mod.rs`, `src/cli/transfer_cmd.rs` (or new `src/cli/theme_cmd.rs`), `src/tui/themes.rs`, `src/tui/dialogs.rs`, `src/tui/app.rs`, `src/tui/input.rs`.

### Open Questions to Investigate

1. Which pure-Rust deflate crate (`flate2` with `rust_backend` vs direct `miniz_oxide`) best fits `Cargo.toml`'s lean `opt-level = "s"` + `unsafe_code = "deny"` profile, and what exact max encoded/decompressed byte limits should `agyt1z:` enforce?
2. Should `theme export` allow exporting either the currently active config (choosing `kind`: `Compound` / `Color` / `Layout`, plus `name`/`id`/`description`) OR any existing preset by `--preset <id>`?
3. When importing a theme whose `id` collides with an existing user preset or built-in preset, should the CLI/TUI prompt/require `--force` or auto-disambiguate (`<id>-2`), and should TUI import offer both "Save to Themes" and "Save & Apply"?
4. Should TUI `Export` support copying the `agyt1z:` share string directly via OSC 52 (or displaying it in a selectable/copyable modal + writing `.json` to a chosen path) without adding OS-specific clipboard dependencies?
5. Which exact roster of built-in Pilled themes should ship (e.g., `pilled` Layout + `catppuccin-pilled`, `tokyo-night-pilled`, `kanagawa-pilled`, and a `center-pilled` / mirrored showcase), and how should per-widget pill backgrounds map from each `ThemePalette`?
