# render-multiline-layout-and-spans Specification

## Purpose

Defines multi-line status bar widget evaluation with `MergeTargetHidden` chaining, default and explicit separator orphan pruning, `flex_spacer` distribution, deterministic `terminal_width` overflow cascading, structured hit-testable `RenderedStatusLine` layout IR, and minimal v2 `RenderPostProcessor` and `SeparatorRenderer` extension seams.

## Requirements

### Requirement: Multi-line widget evaluation and MergeTargetHidden chaining
The layout engine SHALL evaluate every configured line independently in widget order via `WidgetRegistry`, propagating `merge_target_hidden` to dependent widgets whenever their preceding merge target evaluates to hidden and chaining that state across consecutive merged widgets.

#### Scenario: Propagating MergeTargetHidden across adjacent merged widgets
- **WHEN** a status line contains a predecessor widget that evaluates to hidden followed by one or more widgets configured with `hide_when: ["merge_target_hidden"]`
- **THEN** each dependent widget receives `merge_target_hidden = true` during evaluation, suppresses itself cleanly, and leaves no orphaned separators on the line

#### Scenario: Preserving independent lines when one line has no visible widgets
- **WHEN** a configuration defines multiple status lines where one line evaluates to all-hidden widgets and another line has visible widgets
- **THEN** each configured line produces a corresponding `RenderedLine` preserving its `line_index`, with the empty line having empty `plain`, empty `ansi`, `display_width == 0`, and empty `styled_runs` and `widget_spans`

### Requirement: Separator insertion, merge boundary padding, and orphan pruning
The layout engine SHALL insert separators between adjacent non-merged content widgets in precedence order (explicit `separator` widget, then trailing `left_instance.separator` override with `""` suppressing emission, then `globals.default_separator`), apply `default_padding` with inner boundary stripping for `MergeNoPadding`, and prune leading, trailing, duplicate, and flex-adjacent orphaned separators.

#### Scenario: Pruning orphaned explicit separators after hidden widgets
- **WHEN** a status line contains leading, trailing, consecutive, or flex-adjacent explicit `separator` widgets resulting from hidden neighbor widgets
- **THEN** all orphaned explicit separators are pruned so at most one separator renders between any two surviving non-merged content widgets and none render at line boundaries or beside flex spacers

#### Scenario: Merging adjacent widgets with Merge and MergeNoPadding
- **WHEN** a visible widget follows another visible widget with `merge: "merge"` or `merge: "merge_no_padding"`
- **THEN** no separator is inserted between the merged pair, `merge` retains both widgets' inner padding, `merge_no_padding` omits the predecessor's trailing padding and successor's leading padding, and the successor's hit span records `merged_with_prev = true`

#### Scenario: Resolving per-widget trailing separator override and empty suppression
- **WHEN** a non-merged widget defines `separator: Some(" · ")` or `separator: Some("")` without an explicit `separator` widget after it
- **THEN** the layout engine emits `" · "` or suppresses the separator respectively for that trailing boundary while leaving other boundaries on `globals.default_separator`

### Requirement: Terminal width resolution and flex spacer expansion
The layout engine SHALL resolve effective line width in order (`terminal_width_override`, `stdin.terminal_width`, parsed `COLUMNS`, then unbounded) and distribute spare horizontal columns evenly across active `flex_spacer` slots, collapsing each active spacer to a single space when unbounded.

#### Scenario: Expanding flex spacers to right-align trailing widgets
- **WHEN** a status line contains left widgets, one or more active `flex_spacer` widgets, and right widgets under a `terminal_width` wider than the total widget and separator width
- **THEN** the spare columns are distributed across the active `flex_spacer` runs so the trailing widget aligns flush with `terminal_width` and `display_width == terminal_width`

#### Scenario: Falling back to single-space flex separation when unbounded
- **WHEN** no `terminal_width_override`, `stdin.terminal_width`, or valid positive `COLUMNS` value is provided
- **THEN** the engine renders without width clipping and emits a single-space run for each active `flex_spacer` separating visible content

### Requirement: Deterministic narrow-terminal overflow cascade
When a line exceeds effective `terminal_width`, the layout engine SHALL collapse flex spacers to `0` cells, then hide lowest-priority widgets one by one (highest numeric `priority` first, defaulting to `128`, tie-breaking right-to-left) while pruning orphaned separators and `MergeTargetHidden` dependents and keeping at least one surviving widget, and finally truncate surviving wide widget(s) on grapheme boundaries with `...` (hard-clipping when budget is under 4 cells).

#### Scenario: Resolving overflow by collapsing flex spacers then hiding low-priority widgets
- **WHEN** a line with a `flex_spacer` and widgets of differing priorities exceeds `terminal_width`
- **THEN** the engine first collapses flex spacers to `0`, then drops widgets in descending `priority` order (right-to-left on ties), prunes orphaned separators and `MergeTargetHidden` dependents after each drop, and stops as soon as the line fits within `terminal_width`

#### Scenario: Truncating the last surviving wide widget on ultra-narrow terminals
- **WHEN** a single surviving widget still exceeds a narrow `terminal_width` after flex collapse and priority hiding
- **THEN** the widget's visible text is truncated on grapheme boundaries with `...` (or hard-clipped when remaining budget is below `4` cells), its `WidgetHitSpan` records `truncated = true`, and `display_width <= terminal_width` holds strictly

### Requirement: Structured RenderedStatusLine IR with monotonic spans and hit-testing
The status line renderer SHALL return a `RenderedStatusLine` exposing per-line `ansi`, `plain`, `display_width`, monotonically tiled `StyledRun`s, and `WidgetHitSpan` entries (including widget padding) with a direct `hit_test(line_index, col)` lookup and `to_ansi_string()` serialization.

#### Scenario: Hit-testing mouse columns across widgets, padding, separators, and flex gaps
- **WHEN** a caller queries `hit_test(line_index, col)` across all columns of a rendered multi-line status bar
- **THEN** columns inside a visible widget's content or padding return that widget's `WidgetHitSpan` with exact `line_index`, `widget_index`, `widget_id`, `widget_type`, and `[start_col, end_col)`, columns inside separators, flex gaps, or out-of-bounds indices return `None`, and `styled_runs` tile `[0, display_width)` monotonically without gaps or overlaps

### Requirement: Post-layout processor and separator renderer v2 extension seams
The rendering pipeline SHALL expose `RenderPostProcessor` (defaulting to `NoopPostProcessor`) invoked across all laid-out `RenderedLine`s before final ANSI serialization, and `SeparatorRenderer` (defaulting to `StandardSeparatorRenderer`) controlling separator text and style between adjacent widget slots.

#### Scenario: Reflecting custom post-layout processor mutations in both IR and ANSI output
- **WHEN** a custom `RenderPostProcessor` recolors `StyledRun` entries or adjusts cross-line column runs before serialization
- **THEN** the pipeline invokes the processor after layout budgeting and before ANSI emission, reflecting the updated styles in `styled_runs`, `ansi`, `plain`, `display_width`, and `widget_spans`

#### Scenario: Injecting a custom SeparatorRenderer into line composition
- **WHEN** a caller supplies a custom `SeparatorRenderer` implementation
- **THEN** the layout engine uses the custom renderer's separator text and resolved style between adjacent non-merged content widgets and accounts for its exact display width during flex expansion and overflow budgeting

### Requirement: Outer-capsule element caps and viewport-midpoint center_mode layout
The layout engine SHALL wrap each surviving standalone widget or merged widget capsule with its resolved `start_cap` and `end_cap` runs (included in the owning widget's `WidgetHitSpan` and overflow width budget), strip caps gracefully during Stage 3 ultra-narrow truncation if needed to fit `terminal_width`, and apply `CenterMode::Literal` or `CenterMode::Mirror` cap orientation for elements at or right of `width / 2`.

#### Scenario: Caps are counted in width budgeting, flex alignment, and hit-testing
- **WHEN** a bounded line with global caps and a `flex_spacer` renders across normal and ultra-narrow widths
- **THEN** cap display widths are deducted from flex spare columns, cap runs carry their owning `widget_index` so `hit_test` covers caps, and Stage 2/3 overflow enforces `display_width <= terminal_width` strictly

#### Scenario: Center-mode mirrors right-half capsule caps without shifting column bounds
- **WHEN** a bounded line with `center_mode: "literal"` or `"mirror"` renders widgets on both sides of `width / 2`
- **THEN** left-half capsules keep `start_cap..end_cap`, right-half capsules swap to `end_cap..start_cap` (with directional glyph mirroring under `mirror`), and `styled_runs` tile `[0, display_width)` monotonically
