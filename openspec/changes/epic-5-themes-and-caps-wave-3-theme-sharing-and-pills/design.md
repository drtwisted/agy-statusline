# Design

## Context

See `proposal.md` for motivation and scope. Wave 1 (`element-caps-and-center-mode`) added global/per-widget `start_cap`, `end_cap`, `separator`, `start_cap_fg`, `end_cap_fg`, and `center_mode` (`off | literal | mirror`) into `GlobalConfig`, `VisualGlobals`, `WidgetInstance`, and `src/render/`, with auto pill-blending (`cap.fg = widget.bg`, `cap.bg = outer_bar_bg`) and deterministic Nerd Font Off PUA degradation. Wave 2 (`tui-symbol-picker-and-preview-modes`) wired those controls into the Option A rounded workbench TUI (`src/tui/style.rs`, `src/tui/icons.rs`).

`Cargo.toml` targets Rust `edition = 2024`, `opt-level = "s"`, and `unsafe_code = "deny"` with no compression or base64 crate currently in `Cargo.lock`. `<config-dir>/presets/*.json` is already scanned by `list_presets` via `UserPresetFile`, and `src/config/transfer.rs` already provides `inspect_import_safety` and `LOCAL_METADATA_KEY`.

## Goals / Non-Goals

**Goals:**
- Unify `.json` theme files and compressed `agyt1z:` share strings on one `ShareableTheme` / `Preset` representation cleanly loadable by `list_presets`.
- Keep the binary lean and `unsafe`-free using pure-Rust `miniz_oxide` plus a small in-tree RFC 4648 base64url helper.
- Expose ergonomic non-interactive `agy-statusline theme export|import` CLI commands and Option A rounded TUI `Themes` Export/Import modals with best-effort OSC 52 copy and immediate catalog reload.
- Dogfood Wave 1's cap, separator, and center-mode engine with 5 curated built-in Pilled themes verified across `Truecolor`, `Ansi256`, `Basic16`, `None`, and Nerd Font On/Off.

**Non-Goals:**
- Remote URL fetching, theme registries, or network sync.
- OS-specific native clipboard crate dependencies (`arboard`, X11/Wayland/AppKit bindings).
- Rewriting full-config `export`/`import` (`F6`/`E`/`I`) behavior—config transfer remains intact alongside theme sharing.

## Decisions

### 1. Direct `miniz_oxide` + In-Tree Base64url with 64 KiB / 256 KiB Guards (D-001)
**Decision:** Add `miniz_oxide` (`default-features = false, features = ["with-alloc"]` for `deflate_to_vec` / `inflate_to_vec_with_limit`) in `Cargo.toml`, implement a ~50-line RFC 4648 base64url (no-padding) codec in `src/config/theme_share.rs`, and frame share strings as `agyt1z:<base64url(raw-deflate(minified-json))>`. Enforce `MAX_THEME_SHARE_ENCODED_BYTES = 64 * 1024` and `MAX_THEME_SHARE_DECOMPRESSED_BYTES = 256 * 1024` prior to JSON parsing.
**Rationale:** `miniz_oxide` is pure Rust with zero C dependencies, minimal transitive footprint under `opt-level = "s"`, preserves `unsafe_code = "deny"` in our crate, and exposes built-in bounded decompression to stop zip bombs cleanly.
**Alternatives considered:** `flate2` (`rust_backend`) + `base64` crate (pulls additional wrapper crates and `crc32fast` unnecessarily when raw deflate + a tiny base64url helper suffices).

### 2. Dual Export Targets, Strict CLI Collision Guards, and TUI Save / Save & Apply (D-002)
**Decision:**
- `theme export` supports exporting the active configuration (default, with `--kind`, `--id`, `--name`, `--description`, `--tag`, `--include-title`) OR any existing built-in/user preset via `--preset <id>`, outputting `--format json` (default) or `--format share` (`agyt1z:`) to `stdout` or `--output <path>`.
- `theme import <source|->` auto-detects direct `agyt1z:` strings, `-` (`stdin`), or `.json` file paths; rejects path-traversal/invalid IDs; blocks `custom_command` entries unless `--allow-custom-commands`; refuses to overwrite an existing `<config-dir>/presets/<id>.json` unless `--force` or `--id <new-id>` is passed (printing a clear note if overriding a built-in ID); and supports `--apply` (+ `--apply-scope`, `--include-title`).
- TUI `Themes` Import modal decodes pasted `agyt1z:` strings or `.json` paths, provides an editable `ID` field with an inline collision warning, gates `custom_command` entries behind a confirmation step defaulting to `( Cancel )`, and offers fixed-slot `( Save to Themes )` and `( Save & Apply )` buttons.
**Rationale:** Prevents accidental overwrites in scripts while making interactive TUI sharing effortless and reversible via `HistoryStack`.
**Alternatives considered:** Silent `<id>-2` auto-renaming in both CLI and TUI (can create duplicate clutter in scripted workflows) or active-config-only export (forces users to overwrite their live config just to share a saved preset).

### 3. Best-Effort OSC 52 Clipboard Copy with Visible Preview & JSON Fallback (D-003)
**Decision:** Triggering `( Copy Share )` in the TUI Theme Export modal writes an OSC 52 sequence (`\x1b]52;c;<std-base64(share_string)>\x07`) through an isolated testable writer hook in `src/tui/`, while always rendering the `agyt1z:` string visibly inside the modal and offering `( Save .json )` to write a portable file.
**Rationale:** Works over SSH, tmux/local terminals supporting OSC 52, adds zero platform clipboard crate dependencies, and degrades gracefully when a terminal blocks OSC 52.
**Alternatives considered:** Adding `arboard`/platform FFI crates (heavy, platform-fragile, conflicts with lean binary/headless CI) or display-only without copy (worse UX when terminal wraps long strings).

### 4. Five Built-In Pilled Themes Using Elevated Surface Pills (D-004)
**Decision:** Expand `builtin_presets()` from 26 to 31 presets:
- `pilled` (`ThemeKind::Layout`, 7th layout): rounded `start_cap: "\u{e0b6}"`, `end_cap: "\u{e0b4}"`, `default_separator: Some(" ")`, `default_padding: PaddingSpec::uniform(0)`, subtle neutral dark pill surface `ColorSpec::Ansi256(237)` on content widgets (no hardcoded `options.icon`).
- `catppuccin-pilled` (`ThemeKind::Compound`): `pilled` layout + `palette_catppuccin_mocha()` + Surface0 (`#313244`) widget pill `bg`.
- `tokyo-night-pilled` (`ThemeKind::Compound`): `pilled` layout + `palette_tokyo_night()` + elevated surface (`#292e42`) widget pill `bg`.
- `kanagawa-pilled` (`ThemeKind::Compound`): `pilled` layout + `palette_kanagawa_wave()` + SumiInk4 (`#363646`) widget pill `bg`.
- `center-pilled` (`ThemeKind::Compound`): `center_mode: CenterMode::Mirror` showcase with directional caps (`start_cap: "\u{e0b6}"`, `end_cap: "\u{e0b0}"`, mirroring right of midpoint to `"\u{e0b2}".."\u{e0b4}"`), `flex_spacer` balancing left/right telemetry, `palette_catppuccin_mocha()`, and Surface0 (`#313244`) widget pill `bg`.
**Rationale:** Elevated surface pills preserve authentic per-widget palette foreground colors, severity escalation (warning/critical), and >= 4.5:1 / >= 3.0:1 contrast across `Truecolor`, `Ansi256`, and `Basic16`, while cleanly exercising Wave 1 auto pill-blending and Nerd Font Off 1-cell `widget.bg` fallback spaces.
**Alternatives considered:** Vibrant accent-filled pills with dark `palette.bg` text (overrides per-widget severity colors and risks `Basic16` downsampling collisions on saturated accents).

### 5. Collision-Free Themes Hotkeys & Option A Rounded Modals
**Decision:** Because global `e`, `i`, `E`, `I`, `c`, and `x` are already bound in `src/tui/input.rs`, bind `Themes`-local `y` (Export / Share) and `p` (Import / Paste) alongside clickable Option A action pills in `render_action_row` (`Export (y)` / `Import (p)`, compacting cleanly down to `40x12`). Both new modals (`ThemeExportDialog`, `ThemeImportDialog`) live under `ActiveDialog` in `src/tui/dialogs.rs` (or a dedicated `src/tui/theme_dialogs.rs` module) and strictly reuse `rounded_block`, `split_form_row_line`, `action_button_slot_spans` (`fixed_slot = true`), `selected_row_line`, and `TuiIcons`.

### 6. Atomic Phase Decomposition (D-005)
Decompose Wave 3 into three sequential, independently testable Tier 3 phases carrying prefix `epic-5-themes-and-caps-wave-3`:

```text
epic-5-themes-and-caps-wave-3-theme-sharing-and-pills
  |-- phase-1: epic-5-themes-and-caps-wave-3-phase-1-theme-share-codec-and-cli
  |     Scope: miniz_oxide dep, src/config/theme_share.rs (JSON + agyt1z: codec,
  |            base64url, 64K/256K limits, ID validation, safety check, atomic save),
  |            src/cli/theme_cmd.rs + src/cli/mod.rs (`theme export` / `theme import`).
  |
  |-- phase-2: epic-5-themes-and-caps-wave-3-phase-2-builtin-pilled-themes-and-snapshots
  |     Scope: 5 built-in pilled presets in src/config/presets.rs (31 total),
  |            contrast/downsampling/Nerd-Font-Off tests, CLI preview parity,
  |            and golden snapshots.
  |
  +-- phase-3: epic-5-themes-and-caps-wave-3-phase-3-tui-theme-export-import-modals
        Scope: Themes tab Export (y) / Import (p) buttons, Option A rounded
               Theme Export (OSC 52 + visible preview + .json) and Theme Import
               (auto-detect + editable ID + collision/safety guards + Save / Save & Apply)
               modals, catalog reload, and TestBackend matrix (160x45..40x12).
        Depends on: phase-1, phase-2
```

## Risks / Trade-offs

- **Existing tests asserting `builtin_presets().len() == 26` → Mitigation:** Update catalog count/ID assertions in Phase 2 alongside comprehensive tests for all 31 built-in presets, keeping existing 26 IDs and golden snapshots unchanged.
- **Action row crowding on `Themes` at `40x12`..`75x24` → Mitigation:** Add progressive label tiers (`Export (y)` → `Export` → `Exp`, `Import (p)` → `Import` → `Imp`) and verify zero overlap across all 9 canonical `TestBackend` sizes in Phase 3.
- **Terminal ignores OSC 52 or wraps long `agyt1z:` strings → Mitigation:** Display the share string cleanly in the Export modal and keep `( Save .json )` directly beside `( Copy Share )`; keep OSC 52 writes behind an injectable sink so unit tests verify the exact escape sequence without touching host clipboards.
- **`pilled` Layout applied onto a Light Color theme → Mitigation:** Document `pilled` Layout as a dark-surface pill starter (matching 13/16 built-in themes) and verify all Compound pilled themes against their own paired palettes across all color levels.
