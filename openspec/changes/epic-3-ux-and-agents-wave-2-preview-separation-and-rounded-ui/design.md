# Design

## Context

See `proposal.md` and parent Epic 3 design (`openspec/changes/epic-3-ux-and-agents/design.md`). All per-screen **Option A Full Rounded + Soft Pills** mockups (`Status Line`, `Window Title`, `Themes`, `Host`, `Settings`, `Welcome`, `Dialogs`, and narrow `40`–`60` col compaction) and preview separation semantics (`v` session-only toggle + `[Themes]` auto-reveal) were reviewed and approved during Tier 2 exploration (`D-001`–`D-005`). Wave 2 introduces the shared UTF-8 rounded UI primitives first, cleanly isolates preview separation geometry and hit-testing second, and migrates every workbench screen and modal third so Wave 3's Visual Color Picker modal builds directly on these primitives.

## Goals / Non-Goals

**Goals:**
- Centralize rounded borders (`BorderType::Rounded`), soft pills (with optional Nerd Font rounded caps `U+E0B6`/`U+E0B4` on active tabs/badges), color-coded semantic split switches (`(─●) On`/`(○─) Off` + Nerd Font `U+F205`/`U+F204`), check-circles (`◉`/`○` + Nerd Font `U+F058`/`U+F10C`), and tri-state `◐` `Inherit` into reusable primitives (`src/tui/style.rs` + `src/tui/icons.rs`).
- Strictly separate Status Line and Window Title live previews in `[4]` by active tab, adding a session-only read-only Reference toggle (`v` + clickable header pill) and `[Themes]` auto-reveal when staging a title-affecting preset (`Lines + Title` / `Full`).
- Preserve zero-overlap layout invariants, aligned mouse hit rects, and full keyboard/mouse parity across `40x12`, `60x20`, `80x24`, `120x35`, and `160x45` viewports.

**Non-Goals:**
- Building the 3-tab Visual Color Picker modal or collapsing Inspector/Settings color rows (owned by Wave 3).
- Preserving legacy 7-bit ASCII bracket chrome (`[x]`/`[ ]`, `┌─┐`) for `NerdFontMode::Off` (explicitly retired in favor of standard UTF-8 rounded glyphs per Epic 3 `D-004`).
- Persisting the read-only Reference toggle in `_local.workbench` (session-only default OFF per Wave 2 `D-003`).

## Decisions

### 1. Option A Full Rounded + Soft Pills visual blueprint (D-001)
- **Decision:** Every pane (`[2]`, `[3]`, `[4]`), gallery widget card, `Window Title Strip`, Settings modal, Welcome modal, and Dialog uses `BorderType::Rounded` (`╭─╮╰─╯`). Square `[brackets]` are retired in favor of soft padded pills (`( ✓ Apply )`, `● All`, `‹ Working ›`, `── Section ──`, `·` footer dividers). Numeric focus keys `1`–`4` stay clearly visible in chrome titles (`1`, `2 Status Line`, `3 Property Inspector`, `4 Live Preview` / `4 Title Preview`).
- **Rationale:** Preserves tactile card boundaries and instant keyboard focus cues while achieving a calm, modern rounded aesthetic across the whole workbench.
- **Alternatives considered:** Option B (rounded borders only with `[brackets]`) and Option C (borderless gallery tiles) — rejected in Epic 3 explore in favor of Option A.

### 2. Shared UTF-8 rounded chrome primitives & `TuiIcons` update (D-002)
- **Decision:** Introduce `src/tui/style.rs` (alongside updating `src/tui/icons.rs`) providing:
  - `rounded_block(title: impl Into<String>, border_style: Style) -> Block<'static>` (`Borders::ALL`, `BorderType::Rounded`).
  - `pill_spans(label, fg, bg, active, nerd_font) -> Vec<Span<'static>>` (padded highlight pills; wraps active top-strip tabs and interaction/preview badges in 1-cell Nerd Font rounded caps `\u{e0b6}` / `\u{e0b4}` when `nerd_font == true`, with exact `display_width_plain` matching hit rects).
  - `toggle_switch_spans(on: bool, on_label: &str, off_label: &str, icons: TuiIcons) -> Vec<Span<'static>>`:
    - Nerd Font ON: `\u{f205}` (green/bold) + `on_label` when ON; `\u{f204}` (dark gray/dim) + `off_label` when OFF.
    - Nerd Font OFF (UTF-8): `(─●)` (green/bold) + `on_label` when ON; `(○─)` (dark gray/dim) + `off_label` when OFF.
  - `check_circle_span(checked: bool, icons: TuiIcons) -> Span<'static>`:
    - Nerd Font ON: `\u{f058}` (green/bold) vs `\u{f10c}` (dark gray).
    - Nerd Font OFF (UTF-8): `◉` (green/bold) vs `○` (dark gray).
  - `tri_bool_display(value: Option<bool>) -> (&'static str, Color)`: `None` -> `("◐ Inherit", Color::Gray)`, `Some(true)` -> `("● On", Color::Green)`, `Some(false)` -> `("○ Off", Color::DarkGray)`.
  - Update `TuiIcons::for_nerd_font(false)` to use UTF-8 rounded symbols (`search: "⌕"`, `swatch_dot: "●"`, `pointer: "▸"`, `status_ok: "● OK"`, `status_warn: "▲ WARN"`, `status_error: "× ERR"`, `toggle_on: "(─●)"`, `toggle_off: "(○─)"`, `checked: "◉"`, `unchecked: "○"`), and `TuiIcons::for_nerd_font(true)` with 1-cell BMP PUA glyphs (`toggle_on: "\u{f205}"`, `toggle_off: "\u{f204}"`, `checked: "\u{f058}"`, `unchecked: "\u{f10c}"`, `pill_left: "\u{e0b6}"`, `pill_right: "\u{e0b4}"`).
- **Rationale:** Centralizing primitives guarantees consistent width calculation, colors, and glyphs across all 8 TUI modules and makes Wave 3's Color Picker modal trivial to style consistently.

### 3. Strictly separated `[4] Live Preview` + session-only `v` Reference toggle & `[Themes]` auto-reveal (D-003, D-004)
- **Decision:**
  - Add `pub show_preview_reference: bool` (default `false`, session-only — not persisted in `_local.workbench`) and `pub themes_auto_ref_suppressed: bool` (reset whenever leaving `[Themes]` or changing `apply_mode`) on `WorkbenchApp`.
  - Define `PreviewDockMode`:
    - `StatusLine { show_title_ref: bool, auto_ref: bool }` when `active_tab != WorkbenchTab::WindowTitle`.
    - `WindowTitle { show_bar_ref: bool }` when `active_tab == WorkbenchTab::WindowTitle`.
  - Auto-reveal condition on `[Themes]`: `active_tab == WorkbenchTab::Themes && !app.themes_auto_ref_suppressed && matches!(app.themes.apply_mode, ThemeApplyMode::LinesAndTitle | ThemeApplyMode::Full) && staged_preset_has_title(app)`. Clicking the Ref pill or pressing `v` while auto-revealed toggles `themes_auto_ref_suppressed = true` (manual override); otherwise `v` or clicking `layout.ref_toggle_rect` flips `app.show_preview_reference`.
  - Layout geometry (`WorkbenchLayout::compute_for_frame`):
    - On `StatusLine` mode: allocate `preview_line_rects` for status lines; if `show_title_ref` and `max_bottom_h >= 5`, reserve 1 row for `ref_preview_rects` (`Ref Title │ ...`) + 1 hairline divider row (`ref_divider_rect`) above `preview_line_rects`. Line action buttons (`+Line`, `-Line`, `Clone`, `Clear`) appear in `bottom_header`.
    - On `WindowTitle` mode: allocate 1 row for `title_preview_rect` (interactive, populates `app.title_bar_spans`) and omit `line_action_rects` (`vec![]`); if `show_bar_ref` and `max_bottom_h >= 5`, reserve 1 hairline divider row + `ref_preview_rects` for the dimmed read-only status line(s) (capped so `middle_area.height >= 3` always holds).
    - Read-only reference rows NEVER populate `app.title_bar_spans` or accept widget click/hover placement hits — clicking/hovering them is a no-op.
  - Responsive header compaction in `bottom_header`:
    - `>= 96` cols: `─ 4 Live Preview (1/1) ` · `Mock ‹ Working ›` · `○ Title Ref` (or `● Title Ref (auto)`) · `+Line  -Line  Cl  Clr`
    - `60..95` cols: `─ 4 Preview (1/1) ` · `‹ Working ›` · `○Ref` · `+L -L Cl X`
    - `40..59` cols: `─ 4 ` · `‹Working›` · `○R` · `+L -L Cl X`
- **Rationale:** Cleanly isolates each editing target, keeps `v` collision-free with Host's `r`, gives safe visibility before overwriting Window Title from `[Themes]`, and preserves non-overlapping geometry down to `40x12`.

### 4. Atomic Phase Decomposition (D-005)
Wave 2 decomposes into three sequential, independently verifiable Tier 3 phase handoffs carrying the full parent wave prefix (`epic-3-ux-and-agents-wave-2`):

| Phase | Change Name | Scope & Ownership | Verification |
|---|---|---|---|
| **Phase 1** | `epic-3-ux-and-agents-wave-2-phase-1-rounded-chrome-primitives` | `src/tui/icons.rs`, new `src/tui/style.rs`, `src/tui/mod.rs` exports + unit tests verifying 1-cell Nerd Font PUA widths, UTF-8 switch/check-circle/pill builders, and `BorderType::Rounded` block helper | `cargo test --lib tui::icons` & `cargo test --lib tui::style` & `cargo clippy --all-targets -- -D warnings` |
| **Phase 2** | `epic-3-ux-and-agents-wave-2-phase-2-separated-live-preview` | `src/tui/app.rs` (`show_preview_reference`, `themes_auto_ref_suppressed`, `PreviewDockMode`), `src/tui/layout.rs` (`ref_toggle_rect`, `ref_divider_rect`, `ref_preview_rects`, Window Title vs Status Line layout & narrow compaction), `src/tui/mod.rs`, `src/tui/chrome.rs` (`render_bottom_preview`, `render_bottom_header`, read-only reference rows), `src/tui/input.rs` (`v` hotkey + click `ref_toggle_rect`, blocking clicks on read-only reference rows), `tests/tui_shell_and_layout.rs` | `cargo test --lib tui::layout` & `cargo test --test tui_shell_and_layout` & `cargo test` |
| **Phase 3** | `epic-3-ux-and-agents-wave-2-phase-3-rounded-screens-and-modals` | Migrate all remaining screens & modals to Option A rounded borders, soft pills, and color-coded semantic split switches/check-circles: `src/tui/chrome.rs`, `src/tui/gallery.rs`, `src/tui/inspector.rs`, `src/tui/themes.rs`, `src/tui/host_tab.rs`, `src/tui/settings.rs`, `src/tui/welcome.rs`, `src/tui/dialogs.rs`, plus full TUI integration/E2E suite updates (`tests/tui_*.rs`) | `cargo test` & `cargo clippy --all-targets -- -D warnings` across `40x12`..`160x45` |

## Risks / Trade-offs

- **Existing TUI tests asserting ASCII `[x]`/`[ ]`, `[Settings]`, `[+Line]`, or adaptive `Title:` row at `height >= 16`** -> Phase 2 updates layout/preview tests for strict tab separation + `v` reference toggle, and Phase 3 updates screen/E2E tests to assert rounded borders, soft pill labels, and semantic switches without loosening any behavioral or non-overlap assertions.
- **Nerd Font rounded pill caps (`U+E0B6`/`U+E0B4`) width calculation in top strip** -> Phase 1 asserts `display_width_plain("\u{e0b6}") == 1` and `display_width_plain("\u{e0b4}") == 1`, and Phase 2/3 compute hit rects from the exact rendered pill width so mouse click targets stay pixel-exact in both Nerd Font ON and OFF modes.
- **Tight vertical viewports (`40x12`) when Reference toggle is turned ON** -> `compute_for_frame` caps reference rows whenever `max_bottom_h < 5` so `middle_area.height >= 3` invariant is never violated.
