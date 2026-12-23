# Proposal

## Why

Editing widget or global colors in the Property Inspector and Settings currently requires navigating three separate rows (`Color Mode`, `Color Value`, `Color Clear`) and linearly stepping through up to 256 ANSI color indices one click at a time or typing `#RRGGBB` hex strings blind without seeing the active theme's palette or contrast. Users need a fast, tactile visual color picker built in the workbench's rounded UI language.

## What Changes

- **Single-Row Color Entry Points (Inspector & Settings):**
  - Collapse each color slot's 3-row stepper (`Mode`, `Value`, `Clear`) in both Property Inspector (`fg`, `bg`, `OptionKind::Color`) and Settings (`globals.fg`, `globals.bg`) into a single compact rounded row (`Foreground   ● #89b4fa   Pick   ×`) supporting one-key/click open and direct `×` / `Backspace` clear back to `Inherit`.
- **Shared 3-Tab Rounded Visual Color Picker Modal:**
  - Build a reusable rounded modal overlay positioned above `[4] Live Preview` so users watch real-time color changes on the live status bar as they navigate:
    1. **`Swatches` tab (default):** Active theme's semantic palette tokens (instant harmony), Basic 16 ANSI colors (Standard + Bright), and curated quick accents.
    2. **`256 Grid` tab:** Full 2D clickable xterm-256 matrix (System 0–15, 6×6×6 color cube 16–231, and 24-step grayscale ramp 232–255) with 2D arrow/`hjkl` and single-click navigation.
    3. **`Truecolor` tab:** 2D half-block (`▀`) HSL Saturation × Lightness spectrum, interactive Hue slider, fine H/S/L and R/G/B nudges, and `#RRGGBB` entry.
  - Include a persistent modal footer showing the live swatch, hex/ANSI readout, WCAG contrast ratio badge against the effective background, global `#` quick-hex jump shortcut from any tab, and `( Apply )` / `( ○ Inherit / Clear )` / `( Cancel )` pill actions (`Esc` reverts live preview; `Enter` commits as a single undoable edit).
- **Handoff Output:** Tier 2 investigation will decompose this wave into atomic Tier 3 phase handoffs named `epic-3-ux-and-agents-wave-3-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `tui-visual-color-picker`: Shared 3-tab rounded visual color picker modal (`Swatches`, `256 Grid`, `Truecolor` HSL/Hex) with live statusline preview, WCAG contrast indicator, `#` quick-hex input, capability-aware downsampling notice, and responsive narrow-viewport layout.

### Modified Capabilities
- `tui-gallery-inspector-and-interaction`: Replace the 3-row linear color stepper rows (`ColorMode`, `ColorValue`, `ColorClear`) in the Property Inspector with a single compact swatch row that opens the visual color picker modal or clears directly.
- `tui-settings-window`: Replace the 3-row linear global color stepper rows in Settings (`globals.fg`, `globals.bg`) with compact swatch rows wired to the shared visual color picker modal.

## Impact

- **Parent Epic:** `openspec/changes/epic-3-ux-and-agents/`
- **Depends on:** `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui` (consumes Wave 2's shared rounded modal frame, soft pill buttons, tab chrome, and separated `[4] Live Preview` positioning).
- **Consumed by:** Final verification and archival of `epic-3-ux-and-agents`.
- **Expected implementation areas (Tier 3):** New `src/tui/color_picker.rs` module plus wiring in `src/tui/` (`app.rs`, `chrome.rs`, `input.rs`, `inspector.rs`, `mod.rs`, `settings.rs`) and `tests/tui_*.rs`.
- **Open Questions to Investigate:**
  1. What exact 2D layout ordering should the `6×6×6` xterm-256 color cube use (e.g., 6 rows × 36 cols grouped by 6×6 red/green/blue blocks, or 12 rows × 18 cols) so it fits cleanly inside MediumSplit (`100x30`) and WideSplit viewports?
  2. In the `Truecolor` tab, what keyboard step increments should Hue/Saturation/Lightness use (and should `Shift+Arrow` provide coarse/fine steps), and how should RGB ↔ HSL rounding avoid drift when reopening an existing `#RRGGBB` color?
  3. How should the modal adapt below 70 columns (`NarrowOverlay` / `CompactOverlay` down to `40x12`) while keeping `[4] Live Preview` visible when height allows?
  4. When computing the WCAG contrast badge (`Aa 7.4:1 OK`) while `bg` is inherited/transparent (`None`), what reference background color should be assumed (active theme `palette.bg` vs default dark terminal baseline)?
  5. On `Basic16` / `None` resolved color levels, how should the modal communicate downsampling (e.g., landing on `Swatches` with a subtle downsampling note when viewing `256 Grid` or `Truecolor`)?
