# Proposal

## Why

Status bar themes and individual widgets currently support only a single global `default_separator` (or explicit `separator` widgets) with no way to attach arbitrary start/end cap symbols, override separators per widget, or mirror caps around the viewport center for symmetric split-bar and pilled layouts. Settling the `schemaVersion: 1` data model and rendering engine contracts first unlocks the Wave 2 TUI picker/editor controls and the Wave 3 theme sharing codec and built-in pilled themes.

## What Changes

- Investigate and specify additive `schemaVersion: 1` configuration fields for theme-wide (`GlobalConfig` / `VisualGlobals`) and per-widget (`WidgetInstance`) `start_cap`, `end_cap`, `separator`, optional explicit cap color overrides, and theme-wide `center_mode`.
- Specify auto pill-blend cap color inheritance (`cap.fg = widget.bg`, `cap.bg = outer bar bg` when a widget has a resolved background; `widget.fg` when transparent; explicit cap color override when set) and merge-group cap boundary behavior (`MergeMode::Merge` / `MergeNoPadding`).
- Specify viewport-midpoint `center_mode` cap mirroring (`Left: S..E` for elements left of `width / 2`, `Right: E..S` for elements at or right of `width / 2`), width budgeting, `WidgetHitSpan` bounds, and deterministic Nerd Font Off cap fallbacks.
- Handoff Output: Decompose into atomic Tier 3 phase handoffs strictly named `epic-5-themes-and-caps-wave-1-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `element-caps-and-center-mode`: Theme-wide and per-widget start/end caps, per-widget separator overrides, auto pill-blend cap color resolution with explicit overrides, viewport-midpoint center-mode cap mirroring, and Nerd Font Off fallbacks.

### Modified Capabilities
- `config-schema-and-defaults`: Additive optional cap, cap-color, separator-override, and `center_mode` fields on `GlobalConfig` and `WidgetInstance` (preserving `schemaVersion: 1` backward compatibility).
- `theme-palettes-and-nerd-font`: Propagate cap, separator, and `center_mode` fields through `VisualGlobals` and `Preset` layout/compound application.
- `render-multiline-layout-and-spans`: Emit styled cap runs inside widget hit spans, honor per-widget separator overrides, and resolve viewport-midpoint `center_mode` orientation cleanly across bounded and unbounded widths.

## Impact

- Parent epic: `openspec/changes/epic-5-themes-and-caps/`
- Depends on: `epic-5-themes-and-caps` (Decisions D-001, D-002)
- Consumed by: `epic-5-themes-and-caps-wave-2-pickers-and-preview-ux`, `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`
- Likely target modules (during Tier 3 execution): `src/config/schema.rs`, `src/config/presets.rs`, `src/render/layout.rs`, `src/render/pipeline.rs`, `src/render/style.rs`, `src/render/nerd_font.rs`.

### Open Questions to Investigate

1. What exact JSON field names and suppression semantics should per-widget `start_cap`, `end_cap`, and `separator` overrides use (`None` = inherit global, `Some("")` = suppress global, `Some(sym)` = custom symbol)?
2. For `MergeMode::Merge` / `MergeNoPadding` groups, should start/end caps wrap the outer merged capsule (first widget's `start_cap` and last widget's `end_cap`) or each constituent widget individually?
3. Under `center_mode`, how should an element whose rendered column span straddles `width / 2` (or when `effective_width` is `None` / unbounded) be classified, and how should asymmetric cap widths converge in layout?
4. Which PUA Powerline/pill glyphs (e.g. `U+E0B6`/`U+E0B4`, `U+E0B2`/`U+E0B0`, `U+E0B8`/`U+E0BA`, `U+E0BC`/`U+E0BE`) need built-in deterministic Nerd Font Off fallbacks vs stripping/plain spacing?
5. Should per-widget `separator` override apply to the separator emitted *after* the widget (right boundary) or *before* it, and how does it interact with an explicit `separator` widget?
