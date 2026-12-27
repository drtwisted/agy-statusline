# Design

## Context

In `epic-5-themes-and-caps`, `agy-statusline` gained global and per-widget `start_cap` / `end_cap` symbols, auto pill-blend cap coloring (`cap.fg = widget.bg`, `cap.bg = outer_bar_bg`), `center_mode` mirroring, the Option A rounded Symbol Picker modal, portable `agyt1z:` theme sharing, and five built-in pilled themes.

Real-world usage exposed four interconnected gaps that prevent caps from forming complete element shapes out of the box:

```text
CURRENT PIPELINE (BROKEN SHAPE WHEN ADDING CAPS TO NORMAL LAYOUTS)
==================================================================
  ThemePalette: has `bg` (outer bar), NO `surface` (element body)
  resolve_inherited_or_override_bg(): instance.bg -> inherited -> outer_bar_bg -> globals.bg
                                                                  ^-- beats globals.bg when use_theme_bg=true!
  resolve_separator_style():          outer_bar_bg.or(globals.bg)
                                      ^-- paints globals.bg onto inter-pill gap " "!
  resolve_cap_style_for_fg():         always fg=widget.bg, bg=outer_bar_bg
                                      ^-- cannot invert inward cutout caps (U+E0B0, U+E0B8)
                                      ^-- cannot join adjacent elements bg-to-bg (chained Powerline)

TARGET PIPELINE (COHESIVE ELEMENT SHAPES)
=========================================
  outer_bar_bg  = palette.bg if use_theme_bg else None        (bar canvas + inter-element gaps)
  element_bg    = instance.bg
                  -> inherited.bg (if inherit_colors)
                  -> globals.bg (explicit element surface override)
                  -> palette.surface (when capsule_fill active)
                  -> neutral fallback (when capsule_fill active & no palette.surface)
                  -> outer_bar_bg (when not filled)

  Standalone capsule:   [start_cap] [pad + body + pad] [end_cap]  <-- gap on outer_bar_bg -->
    - outward cap:      fg = widget.bg,   bg = outer_bar_bg
    - inward cutout:    fg = outer_bar_bg, bg = widget.bg
  Chained Powerline:    [body A (bg=A)] [cap: fg=A, bg=B] [body B (bg=B)]
```

## Goals / Non-Goals

**Goals:**
- Make adding a cap pair or single symbol immediately produce complete, well-proportioned element shapes on any layout, any Color theme, and any newly added widget.
- Keep `schemaVersion: 1` strictly backward-compatible (`serde(default)` + `skip_serializing_if` for new optional fields) and preserve lossless `agyt1z:` theme export/import.
- Preserve orthogonal `ThemeKind::Layout` + `ThemeKind::Color` preset composition (no hardcoded `with_pill_bg()` widget mutations required for standard pilled layouts).
- Support standalone paired caps, single-symbol auto-mirror / inverted cutout / single-side accent shapes, and seamless chained Powerline transitions.
- Keep all TUI additions aligned with Option A rounded chrome (`tui-rounded-design-system`) reusing `src/tui/style.rs` and `src/tui/icons.rs` primitives (`rounded_block`, `soft_pill_spans_on_bg`, `action_button_slot_spans`, `selected_row_line`, `split_form_row_line`, `TuiIcons`), with `cap_bg` blending, `lift_selected_row_contrast`, zero-jitter right edges, aligned hit rects across `160x45`..`40x12`, and deterministic PUA-free UTF-8 fallbacks under Nerd Font Off.

**Non-Goals:**
- Multi-stop gradients (`E4` Gradient remains a v2 slot).
- Breaking existing explicit per-widget `instance.bg`, `start_cap_fg`, `end_cap_fg`, or `merge` semantics.
- Introducing a separate heavy standalone "Shape Studio" screen/tab outside Settings + Symbol Picker + Live Preview.

## Decisions

### Decision 1: Auto capsule surface (`palette.surface`) merged with explicit `capsule_fill` (`auto | on | off`)
- **Choice**: Add optional `surface: Option<ColorSpec>` to `ThemePalette` (populated across all 16 built-in Color palettes with WCAG-verified contrast against widget/severity accents) and `capsule_fill: CapsuleFillMode` (`Auto` default, `On`, `Off`) to `GlobalConfig` / `VisualGlobals`, while separating `outer_bar_bg` (bar canvas + separators) from element surface resolution (`globals.bg` / `palette.surface`).
- **Rationale**: Under `Auto` (default), adding solid caps immediately gives every widget—including newly added ones—a clean capsule body without per-widget `bg` hacking; `On` enables solid badges even without caps; `Off` restores opt-out transparent behavior. Fixing separator `bg` bleed and `globals.bg` precedence ensures manual element backgrounds also behave predictably whether `use_theme_bg` is on or off.
- **Alternatives considered**:
  - *Auto-only without opt-out*: rejected because users occasionally want bare floating glyphs or outline caps without any background fill.
  - *Opt-in toggle only*: rejected because adding a solid cap in Settings would still look broken by default until a second toggle was discovered.
  - *UI wizard stamping `widget.bg`*: rejected because it breaks orthogonal Color theme switching and leaves newly added widgets unstyled.

### Decision 2: First-class support for Cap Pairs, Single-Symbol Cutouts, and Seamless Chained Powerline
- **Choice**: Support curated Cap Pairs, Single-Symbol shapes (auto-mirror pair, inward cutout ribbon/parallelogram using inverted `fg = outer_bar_bg, bg = widget.bg`, and single-side filled accent), and seamless chained Powerline transitions (`fg = left.bg, bg = right.bg`) when adjacent elements touch with zero gap.
- **Rationale**: Covers both standalone rounded/slanted pills and classic continuous Powerline bars through one coherent cap geometry model rather than fragmented ad-hoc rules.
- **Alternatives considered**:
  - *Paired outward caps only*: rejected because single directional glyphs (`U+E0B0`, `U+E0B8`) look detached on the start edge without inward cutout inversion, and continuous Powerline layouts remain awkward.

### Decision 3: Full-stack scope (Engine + Refactored Presets + Unified Settings Cap Style Selector + CLI + Share Parity)
- **Choice**: Deliver the engine/palette core, a shared cap-shape recipe catalog, refactored surface-based built-in pilled/Powerline presets, a unified Option A Cap Style selector inside TUI Settings (keeping low-level cap/center controls underneath), and a CLI quick-apply shortcut with `agyt1z:` share parity.
- **Rationale**: Solves both the underlying rendering defect and the 5-step configuration friction across every entrypoint (`TUI`, `CLI`, `Themes`, and shared themes) without bloating the TUI with a new top-level screen.
- **Alternatives considered**:
  - *Engine + Settings only (no CLI)*: rejected because scriptable CLI users also benefit from 1-command cap-shape setup.
  - *Dedicated TUI Shape Studio modal*: deferred; Settings + Symbol Picker + Live Preview already provide live staged feedback and keep chrome minimal.

### Decision 4: Three-Wave Dependency Decomposition
- **Choice**: Decompose `epic-6-element-shapes` into three strictly ordered Tier 2 waves:
  1. **`epic-6-element-shapes-wave-1-surface-and-shape-engine`**: `ThemePalette.surface` (all 16 built-in Color palettes), `CapsuleFillMode` (`auto | on | off`), `globals.bg` / `use_theme_bg` / separator bg bleed fixes, inward cutout cap inversion, seamless chained Powerline transitions, `center_mode` & Nerd Font Off PUA-free parity, and `VisualGlobals` / `agyt1z:` share schema parity.
  2. **`epic-6-element-shapes-wave-2-cap-presets-and-cli`**: Pure cap-shape recipe catalog (Cap Pairs, Single-Symbol modes, Standalone vs Chained), refactoring built-in `pilled` / Powerline presets onto `palette.surface` (removing hardcoded `with_pill_bg()` stamps where orthogonal composition applies), CLI cap-shape shortcut (`agy-statusline config caps ...`), and golden snapshot + WCAG contrast verification.
  3. **`epic-6-element-shapes-wave-3-tui-cap-style-ux`**: Unified Option A rounded Cap Style selector and `Capsule Fill` control in TUI Settings (live staged preview via `effective_preview_config`, single undoable `HistoryStack` commit, preserving granular `Start Cap` / `End Cap` / `Center Mode` overrides), `Themes` / `Inspector` preview polish and `E8` Powerline slot harmonization, and headless `TestBackend` E2E verification across `160x45`..`40x12` under Nerd Font On and Off.
- **Rationale**: Locks down schema, contrast math, and rendering invariants in Wave 1 before building reusable presets/CLI on top in Wave 2 and wiring interactive TUI chrome in Wave 3.

## Risks / Trade-offs

- **Backward compatibility of `globals.bg` on existing configs**: Changing `resolve_separator_style()` to stop painting `globals.bg` onto separators when caps/capsules are active could subtly change legacy configs that relied on `globals.bg` as a full-bar solid strip without `palette.bg`. *Mitigation*: Wave 1 will explicitly investigate whether `globals.bg` stays full-bar when no caps/capsule fill are active versus introducing a dedicated `element_bg` or scoped separator rule so existing non-capped configs stay pixel-identical.
- **Contrast on elevated `palette.surface`**: Every widget accent and severity color in all 16 built-in Color palettes must maintain readable contrast against `palette.surface` (not just `palette.bg`). *Mitigation*: Wave 1 will extend palette contrast unit tests to verify `fg`, severity, and widget accents against `surface` for both dark and light palettes.
- **Chained Powerline adjacent surface distinction**: When two adjacent Powerline segments share the identical `palette.surface` fill, a solid arrow with `fg = left.bg, bg = right.bg` becomes invisible (`fg == bg`). *Mitigation*: Wave 1 will explicitly design fallback behavior for equal-bg adjacent chained segments (e.g., thin Powerline divider `U+E0B1`/`U+E0B3` or alternating surface/accent stepping).
- **Nerd Font Off parity**: Inverted cutouts and chained Powerline glyphs rely on BMP PUA codepoints when Nerd Font is On. *Mitigation*: Every new shape geometry must define a deterministic PUA-free UTF-8/ASCII fallback (zero `U+E000..=U+F8FF`) verified in unit and `TestBackend` tests.

## Open Questions (Deferred to Wave Investigations)

- **Wave 1**:
  1. Should explicit global element surface color use `globals.bg` (scoped away from separators when caps/capsule fill are active) or a separate `globals.surface_bg` / `globals.element_bg` field to guarantee 100% legacy non-capped `globals.bg` pixel compatibility?
  2. How should inward cutout inversion be triggered—purely automatically from glyph directionality vs edge (`start_cap` pointing right = inward cutout; `end_cap` pointing left = inward cutout), or also controllable via an explicit cap-join/cutout enum?
  3. In seamless chained Powerline mode, how should equal-background adjacent segments separate (thin PUA divider `U+E0B1`/`U+E0B3` vs alternating `surface` / `surface_alt` / category-tinted fills)?
- **Wave 2**:
  4. Which exact curated Cap Pair and Single-Symbol presets belong in the built-in shape catalog, and should `pilled` presets set `default_padding: 0` / `default_separator: " "` automatically when a shape recipe is applied?
  5. What exact CLI subcommand/flag shape fits `src/cli/` best (e.g., `agy-statusline config caps <preset|--pair|--single|--chained|--fill>`), and should any new Layout/Compound presets (e.g. Slanted or Ribbon) be added to `PresetCatalog`?
- **Wave 3**:
  6. In TUI Settings, should the unified Cap Style control open an inline/modal Option A picker or extend `SymbolPicker` with a `Shapes / Pairs` tab, and how should the existing read-only `Powerline (E8)` placeholder row evolve?
