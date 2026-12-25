# Design

## Context

See `proposal.md` for motivation and scope triage. `agy-statusline` is a zero-`unsafe` Rust 2024 CLI and Ratatui workbench TUI (`src/config/`, `src/render/`, `src/cli/`, `src/tui/`). The existing architecture already provides:
- `schemaVersion: 1` `Config`, `GlobalConfig`, `WidgetInstance`, `ThemePalette`, `VisualGlobals`, and `Preset` / `UserPresetFile` scanning `<config-dir>/presets/*.json`.
- A multi-stage render pipeline (`src/render/layout.rs`, `src/render/pipeline.rs`, `src/render/style.rs`) with `SeparatorRenderer`, `RenderPostProcessor`, `StyledRun`, and `WidgetHitSpan`.
- The **Option A Full Rounded + Soft Pills** TUI design system (`src/tui/style.rs`, `src/tui/icons.rs`, `openspec/specs/tui-rounded-design-system/spec.md`) and the reusable modal picker pattern in `src/tui/color_picker.rs`.

## Goals / Non-Goals

**Goals:**
- Extend `GlobalConfig` / `VisualGlobals` and `WidgetInstance` cleanly without bumping `schemaVersion` (additive optional fields defaulting to `None`/`false`).
- Keep `src/render/` pure and deterministic so piped CLI output (`In-Use` semantics) and TUI `Edit` mode share one layout engine without duplicating layout math.
- Build a single reusable Option A rounded Symbol Picker modal (`src/tui/symbol_picker.rs`) consumed by Inspector (icons, `custom_symbol`, `separator`, per-widget caps/separators) and Settings (global caps, `default_separator`).
- Reuse the `Preset` / `<config-dir>/presets/*.json` model as the single source of truth for `.json` and `agyt1z:` theme export/import across CLI and TUI.

**Non-Goals:**
- Networked theme registries, cloud sync, or third-party marketplace downloads.
- Breaking `schemaVersion: 1` serialization or altering existing built-in presets' default appearance when caps are unset.
- Adding `unsafe` code or heavy external dependencies (compression in Wave 3 uses a single lean pure-Rust deflate crate).

## Decisions

### 1. Three-Wave Dependency-Ordered Decomposition
**Decision:** Organize the epic into three sequential waves:
1. `epic-5-themes-and-caps-wave-1-caps-and-center-mode` — Cap/separator/center-mode schema (`GlobalConfig`, `VisualGlobals`, `WidgetInstance`), cap color auto pill-blending + explicit overrides, viewport-midpoint center-mode mirroring in `src/render/`, and Nerd Font Off cap fallbacks.
2. `epic-5-themes-and-caps-wave-2-pickers-and-preview-ux` — Reusable Option A rounded Symbol Picker modal (`src/tui/symbol_picker.rs`), wiring Symbol Picker and cap/separator/center-mode controls into Settings and Property Inspector, clean breathing room around the Inspector widget live preview, and Live Preview Edit mode (default) vs In-Use mode.
3. `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills` — Portable `.json` + compressed `agyt1z:` theme export/import codec, CLI (`theme export`/`import`) and TUI `Themes` tab sharing workflows, and curated built-in Pilled themes (Layout + Compound + Center-Mode showcase).

**Rationale:** Wave 1 locks down the data model and rendering invariants consumed directly by Wave 2's TUI controls/previews and Wave 3's theme serialization and built-in pilled themes.
**Alternatives considered:** Putting Theme Export/Import in Wave 1 was rejected because theme payloads must serialize the new cap, separator, and center-mode fields introduced in Wave 1; bundling Pilled themes into Wave 1 was rejected because building them alongside Theme Export/Import in Wave 3 lets us dogfood the full stack (caps + symbol picker + sharing).

### 2. Center-Mode Cap Mirroring Split by Viewport Midpoint (D-001)
**Decision:** When `center_mode` is enabled, elements whose rendered horizontal anchor falls left of the viewport midpoint (`col < width / 2`) render `<start_cap><widget><end_cap>`, while elements at or right of the midpoint (`col >= width / 2`) mirror to `<end_cap><widget><start_cap>`.
**Rationale:** Anchoring to the actual viewport center handles 0, 1, or multiple `flex_spacer`s consistently and matches user mental models of left-half vs right-half terminal geometry.
**Alternatives considered:** Splitting strictly by `flex_spacer` position (fails when a line has zero spacers or two spacers with a centered group) or mirroring the left side instead of the right side (less intuitive when defining normal left-to-right `start_cap` / `end_cap` pairs).

### 3. Auto Pill-Blend Cap Coloring with Optional Explicit Overrides (D-002)
**Decision:** When a widget has a resolved background color (`widget.bg`), its start and end caps default to `cap.fg = widget.bg` and `cap.bg = outer bar background` (`palette.bg` when `use_theme_bg` is enabled, else `globals.bg`, else terminal reset). When `widget.bg` is `None`, caps default to `widget.fg`. Optional explicit cap color overrides (`start_cap_fg` / `end_cap_fg` or equivalent in Wave 1) supersede auto-blending when configured.
**Rationale:** Solid Powerline/pill caps (`U+E0B6`/`U+E0B4`, `U+E0B2`/`U+E0B0`) work out-of-the-box with zero manual color wiring, while bracket/emoji caps on transparent bars remain legible and customizable.
**Alternatives considered:** Manual-only cap colors (too tedious for multi-widget themes) or auto-only with no overrides (blocks creative accent caps on transparent bars).

### 4. Dual Theme Sharing Formats Unified on `Preset` Schema (D-003)
**Decision:** Support both portable `.json` files (matching `<config-dir>/presets/*.json`) and compressed `agyt1z:<base64url>` share strings (pure-Rust deflate over minified preset JSON), exposed in both CLI and the TUI `Themes` tab. Imports auto-detect format, enforce a decompressed byte cap and `custom_command` safety checks, persist into `<config-dir>/presets/<id>.json`, reload the catalog, and optionally apply immediately.
**Rationale:** `.json` files are readable and git-diffable for dotfiles, while `agyt1z:` strings are ~55–65% shorter single-line tokens suitable for chat, issues, and READMEs.
**Alternatives considered:** JSON-only (clumsy to paste in chat) or uncompressed `agyt1:` base64url (nearly 1.5 KiB for compound themes).

### 5. Live Preview Edit Mode (Default) vs In-Use Mode (D-004)
**Decision:** `[4] Live Preview` defaults to **Edit mode**, rendering clickable expanding `flex_spacer` guides and dimmed clickable chips for `hide_when`-hidden widgets and explicit `separator` widgets, with an Option A rounded toggle pill in `[4]`'s header (and hotkey) to switch to **In-Use mode** (exact live terminal output).
**Rationale:** Eliminates the dead-end where users cannot click, inspect, or delete hidden widgets or flex spacers in Live Preview without switching mock scenarios.
**Alternatives considered:** Showing only `flex_spacer` guides (still leaves `hide_when` widgets unreachable in preview) or persisting the mode across sessions (session-default Edit mode keeps editing immediately ergonomic while Wave 2 settles whether an optional pref toggle is worthwhile).

### 6. Option A Rounded TUI Design System & Primitive Reuse
**Decision:** All new TUI surfaces (Symbol Picker modal, Inspector padded preview, Live Preview Edit/In-Use toggle & chips, and Themes Export/Import modals) MUST reuse `src/tui/style.rs` and `src/tui/icons.rs` (`rounded_block`, `soft_pill_spans_on_bg` with `cap_bg` blending, `action_button_slot_spans`, `selected_row_line` with `lift_selected_row_contrast`, `split_form_row_line`, `TuiIcons`), preserve zero-jitter flush-right controls and modal buttons, and define deterministic PUA-free UTF-8 rounded fallbacks for every glyph under Nerd Font Off.

## Wave Decomposition

```text
epic-5-themes-and-caps
  |-- wave-1: epic-5-themes-and-caps-wave-1-caps-and-center-mode
  |     Scope: Global + per-widget start_cap/end_cap/separator schema,
  |            auto pill-blend + explicit cap color overrides,
  |            viewport-midpoint center-mode mirroring, Nerd Font Off cap fallbacks.
  |     Consumed by: Wave 2, Wave 3
  |
  |-- wave-2: epic-5-themes-and-caps-wave-2-pickers-and-preview-ux
  |     Scope: Reusable Symbol Picker modal, Settings & Inspector wiring
  |            (icons, caps, separators, center-mode), Inspector live preview
  |            breathing room, Live Preview Edit (default) vs In-Use mode.
  |     Depends on: Wave 1
  |     Consumed by: Wave 3 (UX verification & dogfooding)
  |
  +-- wave-3: epic-5-themes-and-caps-wave-3-theme-sharing-and-pills
        Scope: Portable .json & agyt1z: theme codec + safety limits,
               CLI + Themes-tab Export/Import into presets/,
               built-in Pilled themes (Layout + Compound + Center-Mode).
        Depends on: Wave 1, Wave 2
```

## Risks / Trade-offs

- **Two-pass width/midpoint interaction in `center_mode` → Mitigation:** Compute initial line layout to determine each widget's rendered column anchor against `width / 2`; when asymmetric start/end cap widths could shift neighbors on swap, converge deterministically in Wave 1 with explicit unit tests for odd/even widths, straddling widgets, and multi-line configs.
- **Nerd Font Off leakage in Pilled themes and Symbol Picker → Mitigation:** Enforce `U+E000..=U+F8FF` absence assertions in both `render` unit tests and headless `TestBackend` TUI tests across `160x45`..`40x12`, with deterministic UTF-8/plain cap fallbacks.
- **Edit-mode preview crowding on narrow terminals (`40x12`..`75x24`) → Mitigation:** Design compact Edit-mode flex guides and ghost chips that gracefully shrink or truncate under Stage 2/3 width budgeting while keeping In-Use mode completely untouched.
- **Decompression bombs or malicious `custom_command` payloads in `agyt1z:` imports → Mitigation:** Bound both encoded input size and streaming decompressed byte limit in Wave 3 before JSON parsing, and route every imported theme through `inspect_import_safety`.

## Open Questions

Deferred to their respective Tier 2 Wave investigations:
- **Wave 1:** Exact JSON field names for caps/cap colors/center-mode, suppression semantics (`""` vs `null`) for per-widget overrides, straddling-midpoint tie-breaking rule, and Nerd Font Off cap fallback table.
- **Wave 2:** Symbol Picker tab/category roster, search/filter keymap, narrow-viewport compaction, Inspector preview framing vs margin layout, and Edit-mode chip/flex visual styling and keyboard focus order.
- **Wave 3:** Exact `agyt1z:` header/checksum framing and max decompressed bytes, CLI subcommand flag ergonomics (`theme export`/`import`), TUI export/import modal UX (file path vs clipboard/paste), and exact built-in pilled theme roster.
