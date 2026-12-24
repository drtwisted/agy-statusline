# Design

## Context

See `proposal.md` and parent Wave 2 design (`openspec/changes/epic-5-themes-and-caps-wave-2-pickers-and-preview-ux/design.md`, D-003). Wave 2 Phase 1 (Symbol Picker) and Phase 2 (Inspector/Settings cap wiring & preview margins) are complete and archived. Phase 3 delivers the final Wave 2 piece: opt-in `RenderOptions::edit_mode` rendering of `flex_spacer` guides and dimmed hidden-widget/explicit-separator ghost chips with genuine `WidgetHitSpan`s, plus the `[4] Live Preview` Edit (default) vs In-Use header pill and `e` hotkey.

## Goals / Non-Goals

**Goals:**
- Add `edit_mode: bool` (default `false`) + `with_edit_mode(bool)` to `RenderOptions`.
- Render `flex_spacer`, `hide_when`/empty hidden widgets, and explicit `separator` widgets as clickable, dimmed, PUA-free Edit-mode tokens with genuine `WidgetHitSpan`s, while dropping edit-only ghost chips before visible widgets when overflowing narrow widths.
- Default `WorkbenchApp::preview_edit_mode` to `true`, add clickable `edit_mode_toggle_rect` inside `bottom_header`, wire `e` hotkey (verified collision-free in `src/tui/input.rs`), and verify zero header overlap across all 9 canonical `TestBackend` sizes (`160x45`..`40x12`) under both Nerd Font On and Off.
- Verify full interaction parity (click-to-inspect, click-to-swap, `[`/`]` reorder, delete) on Edit-mode items.

**Non-Goals:**
- Persisting `preview_edit_mode` in `_local.workbench` (session-default `true`).
- Changing piped CLI output or `Title` preview rendering (`edit_mode: false`).
- Adding Wave 3 theme sharing or built-in Pilled themes.

## Decisions

### 1. Edit-Mode Token Representation in `src/render/layout.rs`
- Add `pub edit_mode: bool` (default `false`) and `pub const fn with_edit_mode(mut self, enabled: bool) -> Self` to `RenderOptions` in `src/render/pipeline.rs` (`from_env()` sets `edit_mode: false`).
- Track `is_edit_ghost: bool` on `EvaluatedToken` / `NormalizedContent`:
  - `WidgetOutput::Hidden` or empty `Visible` non-separator widgets (when `options.edit_mode == true`): emit an edit-ghost `NormalizedContent` with `is_edit_ghost: true`, `leading_cap: None`, `trailing_cap: None`, `padding: PaddingSpec::uniform(0)`, `base_style: ResolvedStyle::NONE`, and a single dimmed span (`fg: Some(ColorSpec::Basic(BasicColor::BrightBlack)), dim: true`) containing `"◌ <short_label>"` (zero BMP PUA!). Keep `prev_hidden = true` so `merge_target_hidden` cascades identically to In-Use mode!
  - Explicit `WidgetOutput::Visible(segment)` with `segment.is_separator`: when `options.edit_mode == true`, keep it even if otherwise pruned as orphaned, rendering dimmed `"◌ sep"` (or dimmed literal if non-empty and PUA-free under Nerd Font Off; actually Wave 2 D-003 says dimmed literal or `"◌ sep"` — use `"◌ sep"` when orphaned/empty or literal dimmed when present and concise, emitting `widget_index: Some(idx)` + `WidgetHitSpan`!). Note: also handle `WidgetOutput::Hidden` on `widget_ids::SEPARATOR` in Edit mode as `"◌ sep"` ghost chip so hidden explicit separators remain clickable.
  - `NormalizedItem::FlexSpacer`: when `edit_mode == true`, keep leading/trailing/consecutive `FlexSpacer` items (do not prune them to nothing in `normalize_tokens` when `edit_mode == true`, and keep `widget_index` on `NormalizedItem::FlexSpacer { widget_index: usize }`). Give each `FlexSpacer` a minimum guide width of 1 (`"↔"`) when tight, or expand across spare columns:
    - `width >= 12`: centered `"flex"` guide (`⇠── flex ──⇢` padded symmetrically with `─` between `⇠` and `⇢`)
    - `width >= 5`: `⇠─↔─⇢` (padded symmetrically with `─`)
    - `width >= 1`: `"↔"` repeated or centered single `"↔"` with spaces (`" ".repeat(...)`)
    - Style: `ColorSpec::Basic(BasicColor::BrightBlack)`, `dim: true`, `bg: None`, `widget_index: Some(idx)`, emitting a genuine `WidgetHitSpan`!
    - Overflow ordering (Stage 2): when `norm.content_and_sep_width > max_width`, prioritize dropping `is_edit_ghost == true` items BEFORE real visible widgets (key tuple `(is_edit_ghost, priority, widget_index)`), and in `FlexMode::Collapsed` skip zero-width flex guides or collapse cleanly to keep `display_width <= max_width` strictly!
    - Ensure `center_mode` cap mirroring (`apply_center_mode_caps`) ignores `is_edit_ghost` items (or skips ghost items without caps) so real visible pill caps remain accurate!
    - Ensure a line containing ONLY hidden widgets / flex spacers in Edit mode still renders its ghost chips / flex guides (`norm.content_count > 0 || (edit_mode && norm.flex_count > 0)`).

### 2. `[4] Live Preview` Header Toggle Pill & Hotkey (`e`)
- Add `pub preview_edit_mode: bool` (default `true`) to `WorkbenchApp` in `src/tui/app.rs`, plus `pub fn toggle_preview_edit_mode(&mut self)` (flips flag, refreshes previews using `last_layout`'s `preview_inner.width`, sets concise `status_message`).
- In `WorkbenchApp::refresh_previews`: pass `.with_edit_mode(self.preview_edit_mode)` when calling `render_status_line`, and keep `render_title` with `edit_mode: false`.
  - Also check `src/tui/chrome.rs` line 612 (`render_status_line` for the Title dock's bar reference!) — keep bar reference in Title dock at `edit_mode: false` (true-to-terminal reference!).
- Add `pub edit_mode_toggle_rect: Rect` to `WorkbenchLayout` in `src/tui/layout.rs`.
  - Only allocated when `matches!(preview_mode, PreviewDockMode::StatusLine { .. })` (zero width in `WindowTitle` mode).
  - Tiered labels (zero BMP PUA):
    - Full (`10` cols w/ tight pill `label + 2`): `"● Edit"` (8 + 2) / `"○ In Use"` (8 + 2)
    - Compact (`6` cols w/ tight pill `label + 2`): `"● Ed"` (4 + 2) / `"○ Use"` (5 + 2 -> `"○ In"`, 4 + 2)
    - Ultra-narrow (`2` cols fallback): `"Ed"` / `"In"`
  - Place `edit_mode_toggle_rect` right beside `ref_toggle_rect` (before `line_action_rects`) inside `compute_bottom_mock_and_ref_rects`, degrading smoothly across all 9 canonical sizes (`160x45`, `120x35`, `96x24`, `80x24`, `76x24`, `75x24`, `60x20`, `40x16`, `40x12`) with zero overlap!
- In `src/tui/chrome.rs`: render `edit_mode_toggle_rect` using `soft_pill_spans` (cyan/green active pill for Edit, dark gray/gray for In Use, zero square-bracket chrome).
- In `src/tui/input.rs`: bind `KeyCode::Char('e')` (when not in text capture, modal, or dialogs) and click on `layout.edit_mode_toggle_rect` to `app.toggle_preview_edit_mode()`.

### 3. Existing Test Compatibility Audit
- Defaulting `preview_edit_mode = true` may affect existing tests that assert hidden widgets/flex spaces are *absent* in `[4] Live Preview` without toggling to In-Use mode.
- The implementer should inspect every test failure caused by default `edit_mode = true`, decide cleanly whether the test checks In-Use terminal parity (in which case toggle `app.preview_edit_mode = false` or press `e` in that test) vs general preview rendering, and record a concise implementation decision for any updated test.

## Risks / Trade-offs

- **Header crowding at `76x24`, `75x24`, `60x20`, `40x16`, `40x12` → Mitigation:** Explicit tiered compaction inside `compute_bottom_mock_and_ref_rects` and property assertions in `src/tui/layout.rs` + `tests/tui_*.rs` across all 9 canonical sizes.
- **Ghost chips distorting `prev_hidden` cascade or `center_mode` mirroring → Mitigation:** Keep `prev_hidden = true` when emitting edit-only ghost chips and ignore `is_edit_ghost` when resolving `center_mode` outer cap pairs and separators (do not emit extra separator noise around edit-only ghost chips unless explicit).
