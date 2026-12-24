# Design

## Context

See `proposal.md` and parent epic `openspec/changes/epic-5-themes-and-caps/design.md`. Wave 1 (`epic-5-themes-and-caps-wave-1-caps-and-center-mode`) landed the additive `schemaVersion: 1` cap/separator/`CenterMode` schema and pure `src/render/` engine. Wave 2 delivers the interactive TUI authoring and preview experience following **Option A Full Rounded + Soft Pills** (`openspec/specs/tui-rounded-design-system/spec.md`, `src/tui/style.rs`, `src/tui/icons.rs`).

## Goals / Non-Goals

**Goals:**
- Build a single reusable Option A rounded Symbol Picker modal (`src/tui/symbol_picker.rs`) mirroring `src/tui/color_picker.rs` (`rounded_block`, `soft_pill_spans_on_bg` with `cap_bg` blending, `action_button_slot_spans` with `fixed_slot = true` for modal buttons, `selected_row_line` with `lift_selected_row_contrast`).
- Wire the Symbol Picker into every symbol field across Property Inspector and Settings, alongside Wave 1's cap colors (via existing Visual Color Picker) and `center_mode` stepper (`split_form_row_line`).
- Give Property Inspector's top widget live preview clean borderless breathing room (`1` blank row above & below + `2`-col horizontal inset) that degrades gracefully down to `40x12`.
- Default `[4] Live Preview` to Edit mode (revealing clickable expanding `flex_spacer` guides and dimmed clickable hidden-widget / explicit-separator chips via opt-in `RenderOptions::edit_mode`) with a clickable `Edit` / `In Use` header pill and `e` hotkey.
- Guarantee zero BMP PUA (`U+E000..=U+F8FF`) codepoints across every new TUI surface when Nerd Font is Off and exact hit-rect alignment across `160x45`..`40x12`.

**Non-Goals:**
- Portable `.json` / `agyt1z:` theme sharing or built-in Pilled themes (Wave 3).
- Persisting Edit vs In-Use mode across sessions in `_local.workbench` (session-default Edit mode ensures immediate editability on launch).
- Changing piped CLI output (`RenderOptions::default().edit_mode == false`).

## Decisions

### 1. Reusable Option A Rounded Symbol Picker Architecture (D-001)
**Decision:** Create `src/tui/symbol_picker.rs` modeled directly on `src/tui/color_picker.rs`:
- `SymbolPickerTarget`:
  - `InspectorOptionGlyph { key: String, label: String, allows_default: bool }` (covers `icon`, `custom_symbol`, `separator` widget glyph)
  - `InspectorWidgetCap { side: CapSide }` (`start_cap`, `end_cap` on inspected widget — `None` = inherit global, `Some("")` = suppress)
  - `InspectorWidgetSeparator` (`separator` on inspected widget — `None` = inherit global, `Some("")` = suppress)
  - `GlobalCap { side: CapSide }` (`config.globals.start_cap`, `config.globals.end_cap`)
  - `GlobalDefaultSeparator` (`config.globals.default_separator`)
- `SymbolPickerTab`:
  - `Caps` (Powerline/pill PUA caps + UTF-8/ASCII caps when Nerd Font is On; strictly UTF-8/ASCII caps like `(`, `)`, `[`, `]`, `{`, `}`, `‹`, `›`, `«`, `»`, `▌`, `▐`, `│`, `·`, `/`, `\`, `|`, `:` when Nerd Font is Off!)
  - `NerdFont` (curated 1-cell BMP PUA Nerd Font icons grouped by dev/git/ai/system/status — **hidden** from the visible tab bar when `!app.resolved_nerd_font()`!)
  - `Emoji` (curated single/standard terminal emojis: 🚀, 🤖, ⚡, 📁, 🌿, 🔥, ⏱, 🧠, 💰, 🛡, ⚠, ✅, ❌, 🎯, 📌, 🔒, 🌐, 💻, 📊, ✨, etc., with safe `display_width_plain`-aware cell spacing so wide 2-cell emojis never misalign grid columns!)
  - `Symbols` (PUA-free geometric/Unicode/ASCII symbols: `●`, `◉`, `○`, `◆`, `◇`, `▸`, `▹`, `★`, `☆`, `✦`, `⚡`, `✓`, `✗`, `±`, `∞`, `λ`, `❯`, `→`, `·`, `•`, `|`, `/`, `::`, etc.)
- Smart default initial tab: `Caps` when opened for cap/separator targets; `NerdFont` when opened for icon/glyph targets with Nerd Font active, else `Emoji` when Nerd Font is Off.
- Live `/` search filter (filters symbols by curated ASCII keyword/name across the active tab or all visible tabs), direct custom text input (`c` or clicking custom input field), quick actions `( Default )` / `( None )`, live preview bar showing the staged symbol, and zero-jitter `fixed_slot = true` `( Apply )` / `( Cancel )` buttons via `action_button_slot_spans`.
- Live preview staging: `WorkbenchApp::effective_preview_config()` overlays `app.symbol_picker`'s staged value without mutating `self.config`; confirming commits a single undoable mutation on `HistoryStack`.

### 2. Borderless Clean Margin Around Property Inspector Widget Preview (D-002)
**Decision:** In `src/tui/inspector.rs`:
- When `area.height >= 10`: reserve `preview_h = 4` rows:
  - Row `0`: header (`Draft: <Name> (Gallery)` / `Placed: <Name> (Line N #M)` / `Settings: Window Title`)
  - Row `1`: blank top margin
  - Row `2`: widget live preview indented by `2` columns left/right (`inset = 2`, available preview width = `area.width.saturating_sub(4)`), rendered against `app.effective_preview_config().globals` so live staged cap/color/symbol changes show immediately!
  - Row `3`: blank bottom margin separating the preview cleanly from the first `── Section ──` divider or action row.
- When `area.height >= 6 && area.height < 10`: compact to `preview_h = 3` (header, inset preview, 1 blank bottom margin).
- When `area.height < 6` (e.g., ultra-short `40x12` overlay): compact cleanly to `preview_h = 2` (or `1` if `< 4`) matching existing safe bounds so form rows never vanish.

### 3. Live Preview Edit Mode (Default) vs In-Use Mode via `RenderOptions::edit_mode` (D-003)
**Decision:**
- Add `pub edit_mode: bool` (default `false`) + `.with_edit_mode(bool)` builder to `RenderOptions` in `src/render/pipeline.rs`.
- When `options.edit_mode == true` in `src/render/layout.rs`:
  - `WidgetOutput::Hidden` (or empty `Visible`) non-separator widgets become dimmed ghost content tokens (`◌ <short_id>`, e.g., `◌ confirm`, `◌ git`, `◌ cost`, `◌ modes`, `◌ mem`, using short human-readable labels, styled `Color::BrightBlack` / `dim: true`, `bg: None`, skipping outer caps so ghost chips look unmistakably distinct from active live widgets!) and emit genuine `WidgetHitSpan`s.
  - Explicit `separator` widgets (even if otherwise pruned as orphaned) become clickable dimmed separator tokens (`◌ sep` or dimmed literal separator with `widget_index = Some(idx)`) emitting genuine `WidgetHitSpan`s.
  - `FlexSpacer` items still expand across spare columns (or minimum 5 cols / `↔` when tight), rendering a subtle dimmed expanding guide (`⇠── flex ──⇢` when width `>= 12`, `⇠─↔─⇢` when `5..12`, `↔` when `1..5`, zero BMP PUA!) tagged with `widget_index = Some(idx)` and emitting a genuine `WidgetHitSpan`!
  - Narrow-terminal Stage 2/3 overflow still enforces `display_width <= max_width` strictly (dropping edit-only ghost chips before real visible widgets when overflowing, so live widgets stay legible even on `40x12`!).
- In `WorkbenchApp`:
  - Add `pub preview_edit_mode: bool` defaulting to `true` (Edit mode on launch).
  - Pass `.with_edit_mode(app.preview_edit_mode)` when rendering `[4] Live Preview` in StatusLine mode (piped CLI and `Title` rendering keep `edit_mode: false`).
  - Add `pub edit_mode_toggle_rect: Rect` in `WorkbenchLayout` (`bottom_header`), rendering a tight-capped Option A pill (`● Edit` in cyan/green vs `○ In Use` in gray, compacting to `●Ed`/`○Use` or `Ed`/`In` on narrow headers with zero overlap against Title, Mock, Ref, and Line Actions across `160x45`..`40x12`).
  - Wire hotkey `e` (when not in text capture/modal) and click on `edit_mode_toggle_rect` to toggle `app.preview_edit_mode`.
  - Because `flex_spacer`, hidden widgets, and explicit separators emit genuine `WidgetHitSpan`s, `src/tui/interaction.rs` automatically supports click-to-inspect, click-to-swap, `[`/`]` reorder, and delete with zero special-case hacks!

### 4. Atomic Phase Decomposition (D-004)

```text
epic-5-themes-and-caps-wave-2-pickers-and-preview-ux
  |-- phase-1: epic-5-themes-and-caps-wave-2-phase-1-symbol-picker-modal
  |     Files: src/tui/symbol_picker.rs (new), src/tui/mod.rs, src/tui/app.rs,
  |            src/tui/chrome.rs, src/tui/input.rs, tests/tui_*.rs
  |     Deliverables: Reusable Option A rounded Symbol Picker modal, availability-aware
  |                   Nerd Font tab + PUA filtering, search/custom/Default/None,
  |                   effective_preview_config staging, hit rects & TestBackend tests.
  |
  |-- phase-2: epic-5-themes-and-caps-wave-2-phase-2-inspector-settings-caps-and-preview-spacing
  |     Files: src/tui/inspector.rs, src/tui/settings.rs, src/tui/app.rs,
  |            src/tui/input.rs, tests/tui_*.rs
  |     Deliverables: Wire Symbol Picker into Inspector (icons, custom_symbol, separator,
  |                   widget caps/separator) & Settings (default_separator, global caps),
  |                   add cap color rows (Color Picker) & global center_mode stepper,
  |                   borderless clean margin around Inspector live preview, TestBackend tests.
  |
  +-- phase-3: epic-5-themes-and-caps-wave-2-phase-3-live-preview-edit-and-in-use-modes
        Files: src/render/pipeline.rs, src/render/layout.rs, src/tui/app.rs,
               src/tui/layout.rs, src/tui/chrome.rs, src/tui/input.rs,
               src/tui/interaction.rs, tests/tui_*.rs
        Deliverables: RenderOptions::edit_mode (flex_spacer guides + dimmed hidden/sep chips
                      with WidgetHitSpans), [4] Live Preview Edit (default) vs In-Use toggle
                      pill + 'e' hotkey, full inspect/swap/reorder/delete parity, E2E matrix.
```

## Risks / Trade-offs

- **Wide 2-cell emojis inside the Symbol Picker grid → Mitigation:** Compute fixed cell column widths (`cell_w >= 4`, using `display_width_plain`) when rendering and hit-testing each Symbol Picker grid cell so 2-cell emojis and 1-cell symbols share identical uniform grid pitch with zero border drift!
- **`[4]` `bottom_header` horizontal pressure at `76` / `75` / `60` / `40` cols → Mitigation:** Add explicit tiered compaction for `edit_mode_toggle_rect` inside `compute_bottom_mock_and_ref_rects` and assert zero overlapping rects across all 9 canonical `TestBackend` sizes (`160x45`, `120x35`, `96x24`, `80x24`, `76x24`, `75x24`, `60x20`, `40x16`, `40x12`) under both Nerd Font On and Off.
- **Existing TUI tests expecting In-Use rendering in `[4]` by default → Mitigation:** Check existing `tests/tui_*.rs` assertions when switching default `preview_edit_mode` to `true` in Phase 3; ensure existing interaction/hit-test tests benefit cleanly and update only assertions that explicitly checked hidden-widget absence without toggling to In-Use mode (recording a clear implementation decision if any test needs toggling to In-Use mode to assert In-Use behavior!).
