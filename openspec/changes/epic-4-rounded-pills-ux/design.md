# Design

## Context

`epic-2-workbench-themes` introduced `TuiIcons` (`src/tui/icons.rs`) with 1-cell BMP PUA Nerd Font glyphs, and `epic-3-ux-and-agents` established the Option A Full Rounded + Soft Pills visual language (`src/tui/style.rs`) plus the 3-tab Visual Color Picker (`src/tui/color_picker.rs`). However, two visual and process gaps remain:

1. **Inconsistent cap styling & highlight endings:** `soft_pill_spans` currently emits `<U+E0B6> <label> <U+E0B4>` (`label_w + 4`), inflating pill widths when Nerd Font is enabled; most active selectors (Gallery category tabs, Color Picker tabs/swatches, Themes kind tabs/scope, Mock badge, Title/Bar Ref switch, preview toolbar buttons, Welcome and Import/Export selectors) pass `capped_if_nerd = false` or bypass `soft_pill_spans`; and selected list rows across six TUI modules render raw full-width `Color::DarkGray` rectangles without a right-side rounded cap (and `themes.rs` omits `lift_selected_row_contrast`).
2. **Undocumented UX conventions for future implementers:** The repo has no root `AGENTS.md`, `openspec/config.yaml` has empty `context` and `rules`, and `openspec/specs/tui-rounded-design-system/spec.md` only captures two high-level requirements. Subsequent agents implementing new tabs, dialogs, or controls can easily drift back to uncapped pills, square brackets, or low-contrast selected rows.

Note: `git status` currently contains pre-existing uncommitted work introducing `lift_selected_row_contrast` and lifting OFF control text from `Color::DarkGray` to `Color::Gray`. Wave 1 and Wave 2 build directly on top of that contrast-lifting invariant without modifying source files during Tier 1 planning.

## Goals / Non-Goals

**Goals:**
- Standardize `soft_pill_spans` / `soft_pill_width` on tight Nerd Font rounded caps (`<U+E0B6><label><U+E0B4>`) with exact `display_width(label) + 2` width parity against UTF-8 `" <label> "` fallbacks.
- Support explicit cap background blending (`cap_bg`) so capped pills nested inside `Color::DarkGray` selected rows render seamlessly without dark terminal-default notches.
- Roll out tight rounded caps uniformly to every solid-fill active selector, preview toolbar button, ref switch, mock badge, swatch chip, and mode/status badge across the TUI while keeping unboxed `( action )` text pills unchanged.
- Introduce a single shared selected-row highlight helper in `src/tui/style.rs` producing a full-width `Color::DarkGray` bar terminated by `U+E0B4` in the final column (`width - 1`) under Nerd Font ON, with contrast lifting applied uniformly across all list views.
- Codify all new and existing Option A UI/UX guidelines across `openspec/specs/tui-rounded-design-system/spec.md`, repo-root `AGENTS.md` (and optional reference doc), and `openspec/config.yaml`.

**Non-Goals:**
- Changing the piped `agy-statusline` status bar / window title renderer (`src/render/`, `src/widgets/`) or config schema (`schemaVersion: 1`).
- Converting unboxed parenthesized `( action )` text buttons (`( ✓ Apply )`, `( × Close )`, `( × Cancel )`) into solid-fill capped pills.
- Emitting BMP PUA glyphs (`U+E0B6`/`U+E0B4`) when resolved Nerd Font mode is `Off`.
- Introducing user-configurable TUI chrome themes or custom cap glyph shapes in v1.

## Decisions

### Decision 1: Full-width selected item highlight capped at the right edge (`D-001`)
- **Choice:** Selected list rows fill `0..(width - 1)` with `Color::DarkGray` and render `U+E0B4` (`fg: DarkGray, bg: Reset`) in column `width - 1` when Nerd Font is enabled (and fall back to full-width `Color::DarkGray` when Nerd Font is Off).
- **Rationale:** Aligns the right edge cleanly across every row in Inspector, Settings, Themes, Host, Welcome, and Import/Export lists, prevents visual jitter as selection moves between short and long rows, and keeps row-click hit rects identical to rendered highlight bounds.
- **Alternatives considered:** Content-hugging highlight capped immediately after each row's text (rejected: ragged right edge and fragile width alignment with right-aligned badges/clear pills).

### Decision 2: Tight rounded pill caps (`label + 2`) across all solid-fill selectors, toolbar buttons, swatch chips, and badges (`D-002`)
- **Choice:** Replace spaced caps (`<cap> <label> <cap>`, width `label + 4`) with tight caps (`<cap><label><cap>`, width `label + 2`) and apply them to all solid-fill active selectors, preview toolbar buttons (`+Line`, `-Line`, `Clone`, `Clear`), `Mock` scenario badge, `Title/Bar Ref` switch, header/tile badges, Color Picker tabs and swatch chips, Themes tabs/scope, Gallery category tabs, Import/Export mode selectors, Welcome starter selectors, and Window Title strip chips, while keeping unboxed `( action )` buttons as-is.
- **Rationale:** The rounded half-circle cap itself provides visual breathing room around the label, eliminates dummy padding on inactive top tabs, and makes capped Nerd Font pills width-identical to UTF-8 `" <label> "` pills—preventing layout drift at narrow viewports (`40x12`) and keeping hit-rect math simple.
- **Alternatives considered:** Only capping the explicitly listed controls (rejected: leaves Welcome/Import-Export/top-bar `1` & `Settings` visibly inconsistent); also converting unboxed `( action )` pills to solid capped pills (rejected: reduces visual hierarchy between primary selectors and secondary modal actions).

### Decision 3: Nerd Font gating preserves PUA-free UTF-8 fallback (`D-003`)
- **Choice:** Gate `U+E0B6`/`U+E0B4` pill caps and right-capped row highlights on `icons.enabled` (resolved Nerd Font ON). When `Off`, render same-width padded `" <label> "` pills and clean full-width rectangular row highlights with zero BMP PUA codepoints.
- **Rationale:** Preserves the existing `tui-decluttered-chrome-and-theme-browser` and `tui-rounded-design-system` contract that non-Nerd-Font terminals never see tofu/missing-glyph boxes.
- **Alternatives considered:** Rendering `U+E0B6`/`U+E0B4` unconditionally (rejected: breaks non-Nerd-Font terminals and existing PUA-free fallback tests).

### Decision 4: Two-wave sequencing with three-layer UI/UX guideline codification (`D-004`, `D-005`)
- **Choice:** Sequence **Wave 1** (tight rounded caps + right-capped row highlights implementation & E2E verification) before **Wave 2** (codifying all new and existing Option A UI/UX guidelines in `openspec/specs/tui-rounded-design-system/spec.md`, repo-root `AGENTS.md`, and `openspec/config.yaml`).
- **Rationale:** Shipping and verifying Wave 1 first guarantees Wave 2 documents exact shipped Rust helper names, contrast rules, and test patterns rather than speculative designs, while landing durable guidance across every automatic discovery channel (OpenSpec specs, OpenSpec config context/rules, and coding-agent `AGENTS.md`).
- **Alternatives considered:** Single-wave epic combining code and guideline docs (rejected: blurs UI verification and documentation review); OpenSpec-only guidelines without root `AGENTS.md` (rejected: misses agents working outside OpenSpec commands).

## Wave Decomposition

```text
epic-4-rounded-pills-ux (Tier 1)
  |
  +--> Wave 1: epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights
  |      Scope: Tight soft_pill_spans (label + 2) + cap_bg blending + shared
  |             right-capped selected-row helper; rollout across top bar,
  |             preview toolbar (mock, ref switch, +Line/-Line/Clone/Clear),
  |             Gallery, Color Picker, Themes, Inspector, Settings, Host,
  |             Welcome, and Dialogs; unit + integration + E2E tests.
  |      Output: epic-4-rounded-pills-ux-wave-1-phase-<P>-<phase-slug>
  |
  +--> Wave 2: epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines
         Depends on: Wave 1 (references verified helpers & specs)
         Scope: Codify new + existing Option A UI/UX guidelines across
                openspec/specs/tui-rounded-design-system/spec.md,
                repo-root AGENTS.md (and companion guide if chosen),
                openspec/config.yaml (context & rules), and style.rs docs.
         Output: epic-4-rounded-pills-ux-wave-2-phase-<P>-<phase-slug>
```

## Risks / Trade-offs

- **Nested cap background bleed:** If a capped pill is placed inside a `Color::DarkGray` selected row (`Welcome`, `Import/Export`, or any future list row) without passing `cap_bg = Some(Color::DarkGray)`, the terminal renders a dark gap around each half-circle cap. **Mitigation:** Provide an explicit `cap_bg` / `soft_pill_spans_on_bg` helper in Wave 1 and codify nested-cap blending in Wave 2 guidelines + tests.
- **Right-cap clipping on narrow rows:** When a selected row's content fills all `width` cells (e.g., at `40x12`), naive append of `U+E0B4` would wrap or drop the cap. **Mitigation:** Truncate/pad selected-row content to `width.saturating_sub(1)` before placing `U+E0B4` at `width - 1` (and degrade cleanly when `width <= 1`).
- **Pre-existing uncommitted contrast-lifting edits:** Six files currently hold uncommitted `lift_selected_row_contrast` edits. **Mitigation:** Keep Tier 1/2 planning strictly under `openspec/`; Wave 1 implementation integrates cleanly with `lift_selected_row_contrast` and ensures `themes.rs` applies it too.
- **Test expectation churn:** Existing tests in `src/tui/style.rs`, `src/tui/chrome.rs`, `src/tui/gallery.rs`, `src/tui/themes.rs`, and `tests/tui_*.rs` assert old spaced caps (`expected_base + 4`) or uncapped active pills. **Mitigation:** Update assertions deliberately alongside new Nerd Font ON/OFF parity tests in Wave 1.

## Open Questions (Deferred to Wave Investigations)

- **Wave 1 (`epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights`):**
  1. Should `mock_badge_rect` keep its fixed 12-col width with inner centering between `U+E0B6`/`U+E0B4` (`U+E0B6` + centered 10-col name + `U+E0B4`) or size tightly to the active scenario name?
  2. For `Title Ref` / `Bar Ref` and narrow (`40x12`) compact fallback labels (`●R` / `○R`, 2 cols), at what minimum width should caps gracefully omit so the glyph + label remain legible?
  3. Should unselected Color Picker swatch chips (`bg = DarkGray`) also receive tight caps alongside the active Cyan swatch chip, or active-only?
  4. Should the shared selected-row helper render directly into a `Frame` / `Rect` or return a padded `Line<'static>` so existing unit tests and `Paragraph` callers remain ergonomic?
- **Wave 2 (`epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines`):**
  1. Should repo-root `AGENTS.md` embed the full TUI UI/UX guidelines inline (concise checklist) or point to a dedicated `docs/tui-ux-guidelines.md` companion reference?
  2. Which per-artifact `rules` in `openspec/config.yaml` (`proposal`, `specs`, `design`, `tasks`) should explicitly enforce UI/UX checklist verification so agents never overlook contrast, caps, hit-rects, or viewport breakpoints?
  3. Should any stale wording in older specs (e.g., `[Brackets]` phrasing in `tui-decluttered-chrome-and-theme-browser` or `interactive-workbench-tui`) be reconciled or cross-referenced from `tui-rounded-design-system`?
