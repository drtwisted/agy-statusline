# Design

## Context

See `proposal.md` and parent epic `openspec/changes/epic-5-themes-and-caps/design.md` for motivation and cross-epic context. Wave 1 establishes the `schemaVersion: 1` config fields and pure `src/render/` engine semantics for global and per-widget start/end caps, per-widget trailing separator overrides, auto pill-blend cap color resolution, viewport-midpoint `center_mode` (`Literal` and `Mirror`), and deterministic Nerd Font Off PUA degradation—before Wave 2 builds the Symbol Picker / TUI controls and Wave 3 adds Theme Export/Import and built-in Pilled themes.

## Goals / Non-Goals

**Goals:**
- Keep all new schema fields strictly additive under `schemaVersion: 1` with zero breakage to legacy configs or existing built-in presets.
- Keep cap resolution, auto pill-blend coloring, directional glyph mirroring, and Nerd Font Off PUA degradation in clean, pure, easily unit-tested functions under `src/render/`.
- Maintain strict `RenderedLine` invariants: monotonic `[start_col, end_col)` `styled_runs`, `display_width <= max_width` under Stage 2/3 overflow, `WidgetHitSpan` covering widget caps, and zero BMP PUA (`U+E000..=U+F8FF`) leakage when Nerd Font is Off.

**Non-Goals:**
- TUI Symbol Picker, Settings/Inspector cap UI rows, or Live Preview Edit mode (Wave 2).
- Portable `.json` / `agyt1z:` theme sharing codec or built-in Pilled presets (Wave 3).
- Gradient/multi-color cap post-processing (reserved behind `RenderPostProcessor`).

## Decisions

### 1. Additive Schema & Three-State `CenterMode` Enum (D-001)
**Decision:** Add `CenterMode` (`Off` [default], `Literal`, `Mirror`; serialized as `"off"` / `"literal"` / `"mirror"`, and custom-deserialized to also accept JSON booleans `false -> Off` and `true -> Literal`), `start_cap: Option<String>`, `end_cap: Option<String>`, `start_cap_fg: Option<ColorSpec>`, and `end_cap_fg: Option<ColorSpec>` to `GlobalConfig` and `VisualGlobals`. Add `start_cap: Option<String>`, `end_cap: Option<String>`, `separator: Option<String>`, `start_cap_fg: Option<ColorSpec>`, and `end_cap_fg: Option<ColorSpec>` (with builder helpers) to `WidgetInstance`.
**Rationale:** Mirrors `WidgetInstance.label`'s established 3-state semantics (`None` = inherit global, `Some("")` = suppress global, `Some(s)` = override), makes literal `E..S` swapping the default active center-mode while offering directional glyph reflection as an explicit option, and maps cleanly to a single 3-choice Settings control in Wave 2.
**Alternatives considered:** Separate `center_mode: bool` + `center_mode_mirror_glyphs: bool` fields (splits one conceptual mode into two Settings rows and allows invalid `center_mode = false, mirror = true` states).

### 2. Outer-Bar Background & Auto Pill-Blend Cap Color Resolution (Epic D-002)
**Decision:** Define `outer_bar_bg(globals) = if globals.use_theme_bg { globals.palette.as_ref().and_then(|p| p.bg) } else { None }`. For a rendered cap belonging to a widget with resolved `base_style`:
- `cap_bg = outer_bar_bg(globals)`
- `explicit_fg = instance.{start|end}_cap_fg.or(globals.{start|end}_cap_fg)`
- `cap_fg`: if `explicit_fg.is_some()` use it; else if `base_style.bg.is_some() && base_style.bg != cap_bg` use `base_style.bg` (auto pill-blend); else fall back to `base_style.fg`.
- `bold = false`, `dim = false` (solid pill caps should not inherit dim/bold distortion unless plain-text transparent fallback uses `base_style.dim` — specifically keep `bold: false, dim: false` on pill-blended caps and inherit `base_style.dim` only when falling back to transparent `widget.fg`).
**Rationale:** Separating `outer_bar_bg` from `globals.bg` ensures setting `globals.bg` on a transparent terminal (`use_theme_bg = false`) turns every widget into a colored pill floating on terminal reset, while setting `use_theme_bg = true` blends pill caps into `palette.bg`. Checking `base_style.bg != cap_bg` prevents invisible same-color-on-same-color caps when a widget uses the bare bar surface.
**Alternatives considered:** Including `globals.bg` in `outer_bar_bg` (would make `globals.bg` pills invisible against themselves).

### 3. Outer-Capsule Wrapping for Merged Widget Groups (D-002)
**Decision:** Identify contiguous runs of `NormalizedContent` joined by `merged_with_prev == true` as one capsule `[first..=last]`. Only `first` emits a leading cap slot (`first`'s resolved `start_cap`, styled from `first`'s `base_style`) and only `last` emits a trailing cap slot (`last`'s resolved `end_cap`, styled from `last`'s `base_style`). Intermediate merged boundaries emit no caps.
**Rationale:** Preserves the core contract of `MergeMode`—adjacent merged widgets behave visually as one unified pill/capsule—while keeping each cap run tagged with its adjacent widget's `widget_index` for accurate hit-testing.
**Alternatives considered:** Per-widget wrapping inside merged groups (breaks visual continuity of merged pills).

### 4. Trailing Per-Widget Separator Override Precedence (D-003)
**Decision:** In `StandardSeparatorRenderer::render_separator`, evaluate:
1. Explicit `separator` widget (`ctx.explicit_segment` / `ctx.explicit_instance`) — highest precedence.
2. `ctx.left_instance.separator`: `Some("")` -> return `None` (suppress separator); `Some(raw)` -> sanitize & apply Nerd Font Off degradation and `resolve_separator_style(ctx.globals)`.
3. `ctx.globals.default_separator`: sanitize & apply Nerd Font Off degradation and `resolve_separator_style(ctx.globals)`.
Pass `nerd_font: bool` into `SeparatorSlotContext` (defaulting safely) so `StandardSeparatorRenderer` degrades PUA separators deterministically when `nerd_font == false`.
**Rationale:** Keeps separator resolution centralized inside the existing `SeparatorRenderer` seam and naturally handles orphan pruning when widgets hide.
**Alternatives considered:** Leading override on `right_instance` (less intuitive when configuring a widget's trailing divider).

### 5. Viewport-Midpoint `center_mode` Resolution & Directional Glyph Mirror Table (D-001)
**Decision:**
- Compute each capsule's initial `[start_col, end_col)` after flex distribution (bounded width) or single-space flex layout (unbounded width).
- Classify each capsule as `Left` or `Right`:
  - `CenterMode::Off`: always `Left`.
  - Bounded `max_width`: `capsule_center = start_col + capsule_width / 2`; `Right` iff `capsule_center >= max_width / 2`.
  - Unbounded (`effective_width == None`): if the line has at least one `FlexSpacer`, capsules after the last `FlexSpacer` are `Right`; otherwise all capsules stay `Left`.
- For `Right` capsules:
  - Swap the leading and trailing cap slots (`leading = end_cap`, `trailing = start_cap`, preserving each slot's resolved cap fg/style against the edge widget's `base_style`).
  - Under `CenterMode::Literal`: emit swapped symbols verbatim.
  - Under `CenterMode::Mirror`: apply a pure, symmetric 1-to-1 equal-width glyph reflection helper (`mirror_cap_str`) across directional pairs: Powerline/pill (`\u{e0b0}<->\u{e0b2}`, `\u{e0b1}<->\u{e0b3}`, `\u{e0b4}<->\u{e0b6}`, `\u{e0b5}<->\u{e0b7}`, `\u{e0b8}<->\u{e0ba}`, `\u{e0b9}<->\u{e0bb}`, `\u{e0bc}<->\u{e0be}`, `\u{e0bd}<->\u{e0bf}`, `\u{e0c0}<->\u{e0c2}`, `\u{e0c1}<->\u{e0c3}`, `\u{e0c4}<->\u{e0c6}`, `\u{e0c5}<->\u{e0c7}`, `\u{e0c8}<->\u{e0ca}`, `\u{e0cc}<->\u{e0ce}`, `\u{e0d2}<->\u{e0d4}`), half-blocks (`▌<->▐`), brackets/chevrons (`(<->)`, `[<->]`, `{<->}`, `<<->>`, `‹<->›`, `«<->»`, `⟨<->⟩`, `◤<->◥`, `◣<->◢`, `/<->\`), reversing grapheme order if multi-char.
- Width invariance holds strictly (`w(S) + w(body) + w(E) == w(E) + w(body) + w(S)` and every mirrored pair has identical display width), so one pass yields exact final column positions without re-layout oscillation.

### 6. Deterministic Nerd Font Off PUA Degradation (D-004)
**Decision:** Add a pure sanitizer/degrader in `src/render/caps.rs` (invoked for caps and separators whenever `nerd_font == false`):
- Solid PUA cap glyphs (`U+E0B0`, `U+E0B2`, `U+E0B4`, `U+E0B6`, `U+E0B8`, `U+E0BA`, `U+E0BC`, `U+E0BE`, `U+E0C0`, `U+E0C2`, `U+E0C4`, `U+E0C6`, `U+E0C8`, `U+E0CA`, `U+E0CC`, `U+E0CE`, `U+E0D2`, `U+E0D4`): when `has_distinct_widget_bg == true`, render as a 1-cell space `" "` styled with `bg = widget.bg` (preserving Option A pill width parity!); when `has_distinct_widget_bg == false`, degrade to `""`.
- Thin PUA separators/caps: `U+E0B1`/`U+E0B3` -> `"│"`, `U+E0B5`/`U+E0B7`/`U+E0C1`/`U+E0C3` -> `"·"`, `U+E0B9`/`U+E0BB` -> `"/"`, `U+E0BD`/`U+E0BF` -> `"\\"`.
- Any other BMP PUA char (`\u{e000}..=\u{f8ff}`): strip cleanly.
- Non-PUA Unicode/ASCII/emoji symbols pass through untouched (after stripping control/ANSI escapes).

### 7. Atomic Phase Decomposition (D-005)

```text
epic-5-themes-and-caps-wave-1-caps-and-center-mode
  |-- phase-1: epic-5-themes-and-caps-wave-1-phase-1-caps-and-center-mode-schema
  |     Files: src/config/schema.rs, src/config/presets.rs, src/config/mod.rs
  |     Deliverables: CenterMode enum, GlobalConfig/VisualGlobals/WidgetInstance
  |                   cap/separator/cap-color fields, ThemeKind apply rules, serde tests.
  |
  |-- phase-2: epic-5-themes-and-caps-wave-1-phase-2-cap-styling-and-nerd-font-fallback
  |     Files: src/render/caps.rs (new), src/render/style.rs, src/render/pipeline.rs,
  |            src/render/mod.rs
  |     Deliverables: Outer-bar bg & auto pill-blend cap style resolver, directional
  |                   glyph mirror table, Nerd Font Off PUA degradation helper, unit tests.
  |
  +-- phase-3: epic-5-themes-and-caps-wave-1-phase-3-layout-caps-separators-and-center-mode
        Files: src/render/layout.rs, src/render/pipeline.rs, tests/
        Deliverables: Outer-capsule merged-group cap emission, trailing widget separator
                      override in StandardSeparatorRenderer, viewport-midpoint center_mode
                      (Literal & Mirror + unbounded fallback), Stage 2/3 overflow &
                      WidgetHitSpan integration, CLI preview & Nerd Font On/Off E2E tests.
```

## Risks / Trade-offs

- **Asymmetric Stage 3 ultra-narrow truncation with caps → Mitigation:** When a sole surviving widget still exceeds `max_width` in Stage 3, strip caps alongside padding before truncating widget text so `display_width <= max_width` holds even at `max_width = 1..4`.
- **`SeparatorSlotContext` struct expansion → Mitigation:** `SeparatorSlotContext` is an internal crate public struct (`pub struct`); check all test/internal constructions of `SeparatorSlotContext` when adding `nerd_font: bool` in Phase 3 so `cargo test` and `cargo clippy --all-targets -- -D warnings` stay green.
- **Zero-PUA guarantee on existing `powerline` / `nerd-font` presets → Mitigation:** Degrading `U+E0B1` to `"│"` when `nerd_font == false` improves Nerd Font Off output on existing presets; verify existing snapshot/unit tests in Phase 3 and update any test explicitly expecting raw PUA under `nerd_font == false` only if contradictory (check carefully in Phase 3 before changing any existing assertion!).
