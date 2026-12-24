# TUI UX Guidelines (Option A Full Rounded + Soft Pills)

This document is the comprehensive visual and interaction reference for the `agy-statusline` interactive Ratatui workbench TUI (`src/tui/`). For the concise agent checklist, see [AGENTS.md](../AGENTS.md). For the normative specification, see [openspec/specs/tui-rounded-design-system/spec.md](../openspec/specs/tui-rounded-design-system/spec.md).

---

## 1. Authoritative Spec Hierarchy & Historical Precedence

`openspec/specs/tui-rounded-design-system/spec.md` is the single authoritative specification for workbench TUI visual chrome. It defines the **Option A Full Rounded + Soft Pills** design system and explicitly overrides legacy square-bracket (`[Label]`) phrasing retained as historical record in these 8 older TUI specs:

- `tui-decluttered-chrome-and-theme-browser`
- `interactive-workbench-tui`
- `tui-welcome-themes-host-and-dialogs`
- `tui-gallery-inspector-and-interaction`
- `tui-settings-window`
- `tui-shell-state-and-layout`
- `tui-e2e-verification`
- `tui-visual-color-picker`

Whenever any historical spec conflicts with `tui-rounded-design-system` on borders, pills, buttons, selected rows, form layout, or glyphs, `tui-rounded-design-system` wins without editing the archived-era specs.

---

## 2. Shared Primitive & Icon Inventory

All workbench chrome MUST reuse the shared primitives in `src/tui/style.rs` and centralized glyphs in `src/tui/icons.rs`. A compile-time `include_str!` unit test (`docs_stay_synced_with_public_tui_design_system_helpers` in `src/tui/style.rs`) verifies that all 16 `style.rs` functions and all 7 `TuiIcons` entrypoints remain documented in both `AGENTS.md` and this file.

### 2.1 `src/tui/style.rs` (16 Public Primitives)

| Category | Primitive | Signature | Purpose & Width Contract |
|---|---|---|---|
| Containers | `rounded_block` | `(title: impl Into<String>, border_style: Style) -> Block<'static>` | Full-bordered `BorderType::Rounded` (`╭─╮╰─╯`) block with title. |
| Containers | `rounded_block_plain` | `(border_style: Style) -> Block<'static>` | Untitled full-bordered `BorderType::Rounded` block. |
| Soft pills | `soft_pill_spans_on_bg` | `(label: &str, fg: Color, bg: Color, bold: bool, capped_if_nerd: bool, cap_bg: Option<Color>, icons: TuiIcons) -> Vec<Span<'static>>` | Solid pill: `<U+E0B6><label><U+E0B4>` (zero inner spaces) when `capped_if_nerd && icons.enabled`, else `" <label> "`. Applies `cap_bg` to both cap spans. |
| Soft pills | `soft_pill_spans` | `(label: &str, fg: Color, bg: Color, bold: bool, capped_if_nerd: bool, icons: TuiIcons) -> Vec<Span<'static>>` | Convenience wrapper calling `soft_pill_spans_on_bg` with `cap_bg: None`. |
| Soft pills | `soft_pill_width` | `(label: &str, _capped_if_nerd: bool, _icons: TuiIcons) -> u16` | Exact cell width: `display_width_plain(label) + 2` (identical ON and OFF). |
| Buttons | `selected_action_pill_spans` | `(label: &str, fg: Color, bg: Color, cap_bg: Option<Color>, icons: TuiIcons) -> Vec<Span<'static>>` | Bold tight rounded-capped solid accent pill (drops `( )`). Delegates to `soft_pill_spans_on_bg` with `bold = true, capped_if_nerd = true`. |
| Buttons | `action_button_slot_spans` | `(label: &str, selected: bool, fg: Color, unselected_bold: bool, selected_fg: Color, selected_bg: Color, cap_bg: Option<Color>, fixed_slot: bool, icons: TuiIcons) -> Vec<Span<'static>>` | Unselected: `( <label> )` (`label + 4`). Selected: tight pill padded with 1 space per side when `fixed_slot = true` (`label + 4`, zero shift in modal rows), or compact pill when `fixed_slot = false` (`label + 2`, list action rows). Pad spaces inherit `cap_bg`. |
| Buttons | `action_pill_span` | `(label: &str, fg: Color, bold: bool) -> Span<'static>` | Unboxed soft action pill `"( <label> )"` without square brackets. |
| Semantics | `semantic_switch_spans` | `(on: bool, on_label: &str, off_label: &str, icons: TuiIcons) -> Vec<Span<'static>>` | Binary switch: green+bold ON (`\u{f205} On` / `(─●) On`) vs legible `Color::Gray` (no `DIM`) OFF (`\u{f204} Off` / `(○─) Off`). |
| Semantics | `semantic_check_circle_span` | `(checked: bool, icons: TuiIcons) -> Span<'static>` | Multi-select check-circle: green+bold checked (`\u{f058}` / `◉`) vs `Color::Gray` unchecked (`\u{f10c}` / `○`). |
| Semantics | `semantic_tri_bool_span` | `(value: Option<bool>, icons: TuiIcons) -> Span<'static>` | Tri-state override: `None` → `◐ Inherit` (gray), `Some(true)` → `● On` (green+bold), `Some(false)` → `○ Off` (gray). |
| Selection | `lift_selected_row_contrast` | `(line: &mut Line<'_>)` | Lifts `Color::DarkGray` fg → `Color::Gray` and strips `Modifier::DIM` from every span on a selected row. |
| Selection | `selected_row_line` | `(mut line: Line<'static>, width: u16, icons: TuiIcons) -> Line<'static>` | Runs contrast lift, applies `bg(Color::DarkGray)` only to spans with `bg` of `None` or `Some(Color::Reset)`, clips overflow by column width, pads to `width - 1` (ON) / `width` (OFF), and appends `U+E0B4` (`fg = DarkGray, bg = Reset`) at `width - 1` when `icons.enabled && width >= 2`. |
| Forms | `split_form_row_line` | `(prefix: &str, label: &str, label_style: Style, control_spans: Vec<Span<'static>>, width: u16, selected: bool, icons: TuiIcons) -> (Line<'static>, u16)` | Strips a single trailing `:`, aligns label flush-left and control flush-right against `width - 1` (ON, `width >= 2`) or `width` (OFF). Draws dimmed `·` leaders on unselected gaps `>= 3`, spaces on selected rows or gaps `<= 2`. Returns `(line, control_start_col)`. |
| Chrome | `section_divider_line` | `(title: &str, width: usize) -> Line<'static>` | Hairline `── Title ───` in `DarkGray` rule + bold `Cyan` title, filling exactly `width` columns. |
| Chrome | `stepper_text` | `(value: &str) -> String` | Soft stepper display string `"‹ <value> ›"`. |

### 2.2 `src/tui/icons.rs` (7 Public `TuiIcons` Entrypoints)

| Entrypoint | Signature | Behavior |
|---|---|---|
| `TuiIcons::for_nerd_font` | `const fn for_nerd_font(enabled: bool) -> Self` | Selects 1-cell BMP PUA glyphs (`true`) or deterministic PUA-free UTF-8 rounded baseline (`false`). |
| `tab_icon` | `const fn tab_icon(self, tab: WorkbenchTab) -> &'static str` | Bare glyph for a workbench tab; `""` when Nerd Font is OFF. |
| `tab_prefix` | `const fn tab_prefix(self, tab: WorkbenchTab) -> &'static str` | 2-column `"<glyph> "` tab prefix when ON; `""` when OFF. |
| `settings_prefix` | `const fn settings_prefix(self) -> &'static str` | 2-column `"<glyph> "` Settings button prefix when ON; `""` when OFF. |
| `checkbox` | `const fn checkbox(self, checked: bool) -> &'static str` | Multi-select check-circle (`\u{f058}`/`\u{f10c}` ON; `◉`/`○` OFF). |
| `toggle_switch` | `const fn toggle_switch(self, on: bool) -> &'static str` | Binary toggle switch (`\u{f205}`/`\u{f204}` ON; `(─●)`/`(○─)` OFF). |
| `row_prefix` | `const fn row_prefix(self, selected: bool) -> &'static str` | 2-column selection pointer (`"\u{f0da} "` ON / `"▸ "` OFF when selected; `"  "` unselected). |

---

## 3. ASCII Before / After Visual Layouts

### 3.1 Rounded Containers vs Legacy Square Chrome

```text
BEFORE (legacy square/bracket chrome — forbidden):
+-[ 2 Status ]------------------------+
| [Tab 1] [Tab 2]   [Settings]        |
| [Apply] [Cancel]                    |
+-------------------------------------+

AFTER (Option A rounded + soft pills):
╭─ 2 Status ──────────────────────────╮
│ Status Line  Window Title  Themes │
│  ( Apply )   ( Cancel )             │
╰─────────────────────────────────────╯
```

### 3.2 Tight `label + 2` Pill Caps & Nested `cap_bg` Blending

Both Nerd Font ON and OFF modes MUST measure `display_width_plain(label) + 2`:

```text
Nerd Font ON  (standalone, cap_bg = None):    Apply    -> 1 + 5 + 1 = 7 cols (zero inner spaces)
Nerd Font OFF (standalone):                    Apply     -> 1 + 5 + 1 = 7 cols (solid bg fill)

Nerd Font ON  (nested on DarkGray row):
  WITHOUT cap_bg (WRONG — dark notch leak):  [DarkGray bg] [Reset][Green]Apply[Reset] [DarkGray bg]
  WITH cap_bg: Some(Color::DarkGray) (RIGHT):[DarkGray bg] [DarkGray][Green]Apply[DarkGray] [DarkGray bg]
```

Always pass `cap_bg: Some(Color::DarkGray)` when rendering `soft_pill_spans_on_bg`, `selected_action_pill_spans`, or `action_button_slot_spans` inside a `selected_row_line` highlight.

### 3.3 Fixed-Slot Modal Buttons (`label + 4`) vs Compact List Action Pills (`label + 2`)

```text
Horizontal Modal Row (fixed_slot = true, width invariant = label + 4):
  Focus 0:  Save & Quit   ( Discard )   ( Cancel )
  Focus 1: ( Save & Quit )   Discard    ( Cancel )
  Focus 2: ( Save & Quit )  ( Discard )    Cancel
           ^---------------^ ^-----------^ ^----------^
           15 cols always    11 cols       10 cols  (zero horizontal shift!)

  Nerd Font OFF (fixed_slot = true, still label + 4):
  Focus 0:   Save & Quit    ( Discard )   ( Cancel )

List Action Row (fixed_slot = false, compact width = label + 2):
  Unselected:   ( Reset )
  Selected:   ▸ Reset          (nested cap_bg = Some(Color::DarkGray))
```

### 3.4 Right-Capped Selected Rows (`U+E0B4` at `width - 1`)

```text
Unselected:   Model               (─●) On
Selected ON:  ▸ Model             (─●) On   <- cols 0..width-1 DarkGray bg; col width-1 is U+E0B4 (fg=DarkGray, bg=Reset)
Selected OFF: ▸ Model             (─●) On    <- cols 0..width DarkGray bg; zero BMP PUA codepoints
```

When `width <= 1`, `selected_row_line` degrades cleanly to a 1-column `DarkGray` fill without emitting a cap.

### 3.5 Split-Edge Form Rows & Flush-Right Checklists (Zero Jitter)

Single trailing `:` is stripped from labels (internal colons like `hide: no_vcs:` are preserved). Both unselected and selected rows align controls to the exact same `control_start_col` (`width - 1` when Nerd Font ON and `width >= 2`, else `width`):

```text
Width = 34, Nerd Font ON (content edge = 33, cap at col 33):
  Show Icon ············· (─●) On     (unselected, gap >= 3 -> dimmed · leaders)
▸ Show Icon               (─●) On    (selected, clean spaces inside DarkGray bar)

  hide: no_vcs ················ ◉     (unselected checklist item, flush-right check-circle)
▸ hide: no_vcs                  ◉    (selected checklist item, zero horizontal shift)

Leader threshold:
  gap >= 3  -> " " + "·".repeat(gap - 2) + " "
  gap <= 2  -> " ".repeat(gap)         (clean spaces even when unselected)

Narrow row (label truncates cleanly before colliding with control):
▸ Very Long Prop... On
```

### 3.6 Section Dividers & Steppers

```text
section_divider_line("Colors", 24)  ->  ── Colors ──────────────  (exact 24 cols)
stepper_text("Working")             ->  ‹ Working ›
```

---

## 4. Color & Contrast-Lifting Matrix

`lift_selected_row_contrast` guarantees readability whenever a row is painted onto a `Color::DarkGray` selection background:

| Span Input Style | Inside `selected_row_line` | Rationale |
|---|---|---|
| `fg = Some(Color::DarkGray)` | `fg = Some(Color::Gray)`, `DIM` stripped | Avoids invisible dark-gray-on-dark-gray text. |
| Any `fg` with `Modifier::DIM` | `fg` preserved, `DIM` stripped | Keeps dimmed hints/labels legible on highlighted bars. |
| `bg = None` or `Some(Color::Reset)` | `bg = Some(Color::DarkGray)` | Extends selection bar seamlessly behind text. |
| Explicit non-`Reset` `bg` (e.g., color swatch, solid pill) | `bg` preserved unchanged | Prevents clobbering nested badges or chips. |

### Semantic Control & Chrome Color Roles

| Role | Color / Modifier | Used By |
|---|---|---|
| Active / ON / Checked | `Color::Green` + `Modifier::BOLD` | `semantic_switch_spans(true)`, `semantic_check_circle_span(true)`, `semantic_tri_bool_span(Some(true))` |
| Inactive / OFF / Unchecked / Inherit | `Color::Gray` (NO `Modifier::DIM`) | `semantic_switch_spans(false)`, `semantic_check_circle_span(false)`, `semantic_tri_bool_span(None | Some(false))` |
| Section titles / active chrome | `Color::Cyan` + `Modifier::BOLD` | `section_divider_line` titles, active containers/pills |
| Dot leaders & hairline rules | `Color::DarkGray` (`+ DIM` on leaders) | Unselected `split_form_row_line` leaders, `section_divider_line` rules |
| Selection bar & right cap | `bg = Color::DarkGray`, cap `fg = DarkGray, bg = Reset` | `selected_row_line` |
| Warnings / errors | Semantic yellow / red (paired with distinct icon & text) | Status badges (`status_warn`, `status_error`), validation alerts |

Never rely on color alone: pair every state with a distinct glyph (`(─●)` vs `(○─)`, `◉` vs `○`, `◐` vs `●` vs `○`, `● OK` vs `▲ WARN` vs `× ERR`).

---

## 5. Nerd Font ON vs OFF Parity Table

When `icons.enabled == false`, **zero** BMP Private Use Area (`U+E000..=U+F8FF`) codepoints may appear in any field, helper output, or rendered buffer.

| Element | Nerd Font ON (`true`) | Nerd Font OFF (`false`) | Width Parity Note |
|---|---|---|---|
| `pill_left` / `pill_right` | `U+E0B6` / `U+E0B4` (1 cell each) | `""` / `""` (space padding inside pill) | `soft_pill_width` is always `label + 2` |
| `tab_status_line` | `U+F0AE` (1 cell) | `""` | `tab_prefix` is 2 cols ON / `""` OFF |
| `tab_window_title` | `U+F2D0` (1 cell) | `""` | `tab_prefix` is 2 cols ON / `""` OFF |
| `tab_themes` | `U+F1FC` (1 cell) | `""` | `tab_prefix` is 2 cols ON / `""` OFF |
| `tab_host` | `U+F120` (1 cell) | `""` | `tab_prefix` is 2 cols ON / `""` OFF |
| `tab_settings` | `U+F013` (1 cell) | `""` | `settings_prefix` is 2 cols ON / `""` OFF |
| `search` | `U+F002` (1 cell) | `⌕` (`U+2315`, 1 cell) | 1 cell both modes |
| `checked` / `unchecked` | `U+F058` / `U+F10C` (1 cell each) | `◉` / `○` (1 cell each) | 1 cell both modes |
| `toggle_on` / `toggle_off` | `U+F205` / `U+F204` (1 cell each) | `(─●)` / `(○─)` (4 cells each) | `split_form_row_line` right-aligns either width |
| `tri_inherit` | `◐` (`U+25D0`, 1 cell) | `◐` (`U+25D0`, 1 cell) | Universal geometric glyph |
| `swatch_dot` | `●` (`U+25CF`, 1 cell) | `●` (`U+25CF`, 1 cell) | Universal geometric glyph |
| `pointer` (`row_prefix`) | `U+F0DA` (`"\u{f0da} "`, 2 cols) | `▸` (`"▸ "`, 2 cols) | Always 2 cols (`"  "` unselected) |
| `status_ok` | `U+F00C` (1 cell) | `● OK` (4 cells) | Zero PUA when OFF |
| `status_warn` | `U+F071` (1 cell) | `▲ WARN` (6 cells) | Zero PUA when OFF |
| `status_error` | `U+F00D` (1 cell) | `× ERR` (5 cells) | Zero PUA when OFF |

---

## 6. Responsive Viewport (`160x45`..`40x12`), Mouse Hit-Rect & `TestBackend` Checklist

### 6.1 Breakpoints (`src/tui/layout.rs`)

| `LayoutMode` | Size Condition | Layout |
|---|---|---|
| `WideSplit` | `width >= 150` | 3-column Gallery (`62%`) + split Property Inspector (`38%`) |
| `MediumSplit` | `100..=149` | 2-column Gallery (`58%`) + split Property Inspector (`>= 38` cols) |
| `NarrowOverlay` | `70..=99` | 2-column Gallery + on-demand overlay Property Inspector |
| `CompactOverlay` | `40..=69` | 1-column Gallery + on-demand overlay Property Inspector |
| `TooSmall` | `< 40` cols or `< 12` rows | Clean resize guard prompt (`MIN_VIEWPORT_WIDTH = 40`, `MIN_VIEWPORT_HEIGHT = 12`) |

### 6.2 Verification Checklist for Any `src/tui/` Change

When adding or editing TUI screens, modals, widgets, or chrome, verify with headless Ratatui `TestBackend`:

- [ ] **Canonical viewports:** Render cleanly without panics, overlaps, or out-of-bounds rects across `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)`.
- [ ] **Nerd Font OFF PUA-free scan:** Assert no rendered cell contains `'\u{e000}'..='\u{f8ff}'` when `NerdFontMode::Off`.
- [ ] **Hit-rect alignment:** Compute pill hit widths via `soft_pill_width`, right-aligned control hit rects from `split_form_row_line`'s returned `control_start_col`, and confirm modal buttons keep identical x-coordinates across focus changes.
- [ ] **No stray square-bracket chrome:** Confirm new headers, tabs, pills, and buttons use `rounded_block`, `soft_pill_spans_on_bg`, `action_button_slot_spans`, and `action_pill_span` rather than `[Label]`.
- [ ] **Nested `cap_bg` check:** Verify pills inside `selected_row_line` carry `cap_bg: Some(Color::DarkGray)` on both cap spans (and pad spaces when `fixed_slot = true`).
- [ ] **Contrast check:** Verify no `Color::DarkGray` fg or `Modifier::DIM` leaks onto `Color::DarkGray` selected backgrounds.
- [ ] **Existing suites:** Run `cargo test --lib tui::style`, `cargo test --lib tui::icons`, relevant `tests/tui_*.rs` suites (`tui_shell_and_layout`, `tui_gallery_inspector_and_interaction`, `tui_settings_window`, `tui_welcome_themes_host_dialogs`, `tui_color_picker`, `tui_e2e_workbench`), full `cargo test`, and `cargo clippy --all-targets -- -D warnings`.

---

## 7. Non-Destructive Live Preview & Single-Undo Integrity

- **Staged previews never mutate `self.config`:** Visual Color Picker, Welcome, and Themes live previews flow exclusively through `WorkbenchApp::effective_preview_config`. Navigating, hovering, or scrubbing staged values MUST leave `self.config` dirty flags and undo history untouched.
- **Cancel restores cleanly:** Dismissing a modal or clearing a staged preview discards the temporary buffer with zero undo-stack entries.
- **Single-undo commit:** Confirming an accepted preview or multi-field edit (such as applying a Color Picker choice or clearing to `Inherit`) records exactly **one** undoable mutation on `HistoryStack` (bounded at `HISTORY_LIMIT = 100`).
- **Safe saves on degraded configs:** Saving when configuration status is degraded or disk changed externally routes through the mandatory overwrite-confirmation modal rather than silently overwriting user data.
