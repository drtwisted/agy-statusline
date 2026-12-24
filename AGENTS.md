# AGENTS.md

`agy-statusline` is a Rust CLI (`edition = 2024`, `unsafe_code = "deny"`) with an interactive Ratatui workbench TUI under `src/tui/`. All `ratatui` / `crossterm` terminal setup stays isolated inside `src/tui/`.

## Authoritative TUI Docs & Precedence

- **Normative spec:** [openspec/specs/tui-rounded-design-system/spec.md](openspec/specs/tui-rounded-design-system/spec.md)
- **Full visual guide:** [docs/tui-ux-guidelines.md](docs/tui-ux-guidelines.md) (ASCII layouts, contrast matrix, Nerd Font tables, `TestBackend` checklists)
- **Historical-spec precedence:** `tui-rounded-design-system` ("Option A Full Rounded + Soft Pills") explicitly overrides legacy square-bracket (`[Label]`) phrasing retained as historical record in the 8 older TUI specs. Never reintroduce `[Brackets]` chrome.

## Verification Commands

```bash
cargo test --lib tui::style
cargo test --lib tui::icons
cargo test
cargo clippy --all-targets -- -D warnings
openspec validate --specs --strict --report findings
```

Do not modify `src/tui/style.rs` or `src/tui/icons.rs` exports without updating both this file and `docs/tui-ux-guidelines.md`; `docs_stay_synced_with_public_tui_design_system_helpers` in `src/tui/style.rs` enforces sync during `cargo test`.

## Mandatory Option A TUI UX Checklist

When touching `src/tui/`:

- **Rounded containers:** Use `BorderType::Rounded` (`╭─╮╰─╯`) via `rounded_block` / `rounded_block_plain`; zero square-bracket chrome.
- **Tight pills & `cap_bg`:** Render solid pills as `<U+E0B6><label><U+E0B4>` (zero inner spaces) when Nerd Font is ON and `" <label> "` when OFF; total width is always `display_width_plain(label) + 2`. Pass `cap_bg: Some(bg)` whenever a pill sits inside a highlighted row.
- **Action button slots:** Unselected buttons stay `( <label> )`. Focused buttons drop `( )` and render as bold solid accent pills: `fixed_slot = true` (`label + 4`) in horizontal modal button rows (zero horizontal shift); `fixed_slot = false` (`label + 2`) in compact list action rows.
- **Right-capped selected rows:** Use `selected_row_line` to fill `0..(width - 1)` with `Color::DarkGray`, run `lift_selected_row_contrast` (`DarkGray` fg → `Gray`, strip `DIM`), preserve explicit nested backgrounds, and place `U+E0B4` (`bg = Reset`) at `width - 1` when Nerd Font is ON.
- **Split-edge forms & checklists:** Use `split_form_row_line` (flush-left label without trailing `:`, flush-right control at `width - 1` ON / `width` OFF, zero jitter). Unselected gaps `>= 3` draw dimmed `·` leaders; selected rows use clean spaces.
- **Semantic boolean controls:** Use color-coded switches (`(─●) On` / `(○─) Off` or `U+F205` / `U+F204`), check-circles (`◉` / `○` or `U+F058` / `U+F10C`), and tri-state overrides (`◐ Inherit`, `● On`, `○ Off`). Keep OFF states legible (`Color::Gray`, no `DIM`).
- **Nerd Font Off parity:** Emit zero BMP PUA (`U+E000..=U+F8FF`) codepoints when `icons.enabled == false`, preserving pill widths and row alignment.
- **Responsive & hit rects:** Test across `160x45`..`40x12` with headless `TestBackend`; keep mouse hit rects aligned with rendered geometry (use `soft_pill_width` and `control_start_col`).
- **Live preview & undo:** Drive staged previews through `effective_preview_config` without mutating `self.config`; commit accepted edits as a single undoable mutation on `HistoryStack` (`HISTORY_LIMIT = 100`).

## Helper Lookup Table

### `src/tui/style.rs` (16 Public Primitives)

| Group | Helper | Contract |
|---|---|---|
| Containers | `rounded_block` | Full-bordered `BorderType::Rounded` block with title |
| Containers | `rounded_block_plain` | Untitled full-bordered `BorderType::Rounded` block |
| Soft pills | `soft_pill_spans_on_bg` | Tight capped pill (ON) or `" <label> "` (OFF) with optional `cap_bg` |
| Soft pills | `soft_pill_spans` | Delegates to `soft_pill_spans_on_bg` with `cap_bg: None` |
| Soft pills | `soft_pill_width` | Always `display_width_plain(label) + 2` (ON/OFF parity) |
| Buttons | `selected_action_pill_spans` | Bold tight rounded-capped solid accent pill (no `( )`) |
| Buttons | `action_button_slot_spans` | `( label )` unselected; fixed `label + 4` or compact `label + 2` selected |
| Buttons | `action_pill_span` | Unboxed soft action pill `"( <label> )"` |
| Semantics | `semantic_switch_spans` | Binary switch: green+bold ON vs legible `Color::Gray` OFF |
| Semantics | `semantic_check_circle_span` | Multi-select check-circle: green+bold checked vs `Color::Gray` unchecked |
| Semantics | `semantic_tri_bool_span` | Tri-state override: `◐ Inherit`, `● On`, `○ Off` |
| Selection | `lift_selected_row_contrast` | Lifts `Color::DarkGray` fg → `Color::Gray` and strips `Modifier::DIM` |
| Selection | `selected_row_line` | `DarkGray` bar, contrast lift, preserves nested bg, `U+E0B4` cap at `width - 1` |
| Forms | `split_form_row_line` | Flush-left label, flush-right control, dimmed `·` leaders, returns `control_start_col` |
| Chrome | `section_divider_line` | Hairline `── Title ───` filling exactly `width` columns |
| Chrome | `stepper_text` | Soft stepper string `"‹ <value> ›"` |

### `src/tui/icons.rs` (7 Public `TuiIcons` Entrypoints)

| Entrypoint | Contract |
|---|---|
| `TuiIcons::for_nerd_font` | Selects 1-cell BMP PUA table (`true`) or PUA-free UTF-8 fallback (`false`) |
| `tab_icon` | Bare glyph for `WorkbenchTab` (`""` when OFF) |
| `tab_prefix` | 2-column `"<glyph> "` tab prefix (`""` when OFF) |
| `settings_prefix` | 2-column `"<glyph> "` Settings prefix (`""` when OFF) |
| `checkbox` | Check-circle glyph (`◉`/`○` or `U+F058`/`U+F10C`) |
| `toggle_switch` | Binary switch glyph (`(─●)`/`(○─)` or `U+F205`/`U+F204`) |
| `row_prefix` | 2-column row pointer (`"▸ "`/`"\u{f0da} "` selected, `"  "` unselected) |

## Responsive Breakpoints (`src/tui/layout.rs`)

| `LayoutMode` | Condition | Layout |
|---|---|---|
| `WideSplit` | `width >= 150` | 3-column Gallery (`62%`) + split Property Inspector (`38%`) |
| `MediumSplit` | `100..=149` | 2-column Gallery (`58%`) + split Property Inspector (`>= 38` cols) |
| `NarrowOverlay` | `70..=99` | 2-column Gallery + on-demand overlay Property Inspector |
| `CompactOverlay` | `40..=69` | 1-column Gallery + on-demand overlay Property Inspector |
| `TooSmall` | `< 40` cols or `< 12` rows | Resize guard prompt (`MIN_VIEWPORT_WIDTH = 40`, `MIN_VIEWPORT_HEIGHT = 12`) |

Canonical `TestBackend` sizes: `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, `(40, 12)`.

## Repository Notes

- **Module map:** `src/cli/` (args/routing), `src/config/` (schema/presets/persistence), `src/host/` (host hooks/doctor), `src/ingest/` (stdin/git/cache/transcript), `src/render/` (width/color/layout engine), `src/widgets/` (status widgets), `src/tui/` (workbench UI + isolated terminal setup), `tests/tui_*.rs` (`TestBackend` suites).
- Keep `src/tui/` pure of non-TUI side effects; piped CLI invocations must never enter raw mode or alternate screen.
- Leave unrelated pre-existing untracked files untouched, and never commit unless explicitly asked.
