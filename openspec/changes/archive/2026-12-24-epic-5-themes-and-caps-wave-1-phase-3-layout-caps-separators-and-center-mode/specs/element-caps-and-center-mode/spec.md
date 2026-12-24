## ADDED Requirements

### Requirement: Outer-capsule cap wrapping for merged widget groups
When adjacent widgets are joined via `MergeMode::Merge` or `MergeMode::MergeNoPadding`, the layout engine SHALL wrap the contiguous merged group as one outer capsule using the leading widget's resolved `start_cap` on the left edge and the trailing widget's resolved `end_cap` on the right edge, suppressing inner caps at merged boundaries.

#### Scenario: Merged pair renders one seamless outer capsule
- **WHEN** widget B merges into widget A (`merge: "merge"` or `"merge_no_padding"`) under global `start_cap` and `end_cap`
- **THEN** `start_cap` emits only before widget A, `end_cap` emits only after widget B, no caps emit between A and B, and each cap run belongs to its adjacent widget's `WidgetHitSpan`

### Requirement: Trailing per-widget separator override precedence
Between two adjacent non-merged content widgets, separator resolution SHALL apply an explicit `separator` widget first, then `left_instance.separator` (`Some("")` suppresses any separator; `Some(sym)` renders `sym`), and finally `globals.default_separator`.

#### Scenario: Suppressing or customizing the trailing separator of one widget
- **WHEN** widget A sets `separator: Some("")`, widget B sets `separator: Some(" :: ")`, and `globals.default_separator` is `Some(" | ")`
- **THEN** no separator renders between A and B, `" :: "` renders between B and C, and an explicit `separator` widget placed between any pair still supersedes the widget override

### Requirement: Viewport-midpoint center-mode cap orientation
When `globals.center_mode` is `literal` or `mirror`, each surviving element (or merged capsule) whose rendered horizontal center falls left of the viewport midpoint (`center < width / 2`) SHALL render `<start_cap><body+pad><end_cap>`, while elements at or right of the midpoint (`center >= width / 2`) SHALL swap cap slots to `<end_cap><body+pad><start_cap>`, additionally reflecting known directional glyph pairs only under `mirror`.

#### Scenario: Literal versus Mirror orientation across viewport midpoint
- **WHEN** a bounded line with `start_cap: "\u{e0b6}"`, `end_cap: "\u{e0b0}"`, left widgets, a `flex_spacer`, and right widgets renders under `center_mode: "literal"` versus `center_mode: "mirror"`
- **THEN** left-of-center elements render `"\u{e0b6}".."\u{e0b0}"` in both modes, right-of-center elements render literal `"\u{e0b0}".."\u{e0b6}"` under `literal` and reflected `"\u{e0b2}".."\u{e0b4}"` under `mirror`, and column bounds remain monotonic and width-invariant

#### Scenario: Unbounded width fallback using flex_spacer split
- **WHEN** `center_mode` is active with unbounded terminal width (`effective_width == None`)
- **THEN** elements before the first `flex_spacer` (or all elements when no `flex_spacer` exists) stay Left (`S..E`) and elements after the last `flex_spacer` resolve as Right
