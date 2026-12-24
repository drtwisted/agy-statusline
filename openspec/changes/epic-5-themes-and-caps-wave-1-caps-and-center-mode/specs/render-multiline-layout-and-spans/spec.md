## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Outer-capsule element caps and viewport-midpoint center_mode layout
The layout engine SHALL wrap each surviving standalone widget or merged widget capsule with its resolved `start_cap` and `end_cap` runs (included in the owning widget's `WidgetHitSpan` and overflow width budget), strip caps gracefully during Stage 3 ultra-narrow truncation if needed to fit `terminal_width`, and apply `CenterMode::Literal` or `CenterMode::Mirror` cap orientation for elements at or right of `width / 2`.

#### Scenario: Caps are counted in width budgeting, flex alignment, and hit-testing
- **WHEN** a bounded line with global caps and a `flex_spacer` renders across normal and ultra-narrow widths
- **THEN** cap display widths are deducted from flex spare columns, cap runs carry their owning `widget_index` so `hit_test` covers caps, and Stage 2/3 overflow enforces `display_width <= terminal_width` strictly

#### Scenario: Center-mode mirrors right-half capsule caps without shifting column bounds
- **WHEN** a bounded line with `center_mode: "literal"` or `"mirror"` renders widgets on both sides of `width / 2`
- **THEN** left-half capsules keep `start_cap..end_cap`, right-half capsules swap to `end_cap..start_cap` (with directional glyph mirroring under `mirror`), and `styled_runs` tile `[0, display_width)` monotonically
