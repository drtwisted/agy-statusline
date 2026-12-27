## MODIFIED Requirements

### Requirement: Viewport-midpoint center-mode cap orientation
When `globals.center_mode` is `literal` or `mirror`, elements (or merged capsules / chained runs) whose center falls left of the viewport midpoint SHALL render `<start_cap><body+pad><end_cap>`, while right-of-midpoint units SHALL swap outer caps to `<end_cap><body+pad><start_cap>`, re-evaluate cutout styling on the rendered side, and under `mirror` reflect directional glyphs on outer caps and internal chained boundaries.

#### Scenario: Literal versus Mirror orientation across viewport midpoint
- **WHEN** a bounded line with `start_cap: "\u{e0b6}"`, `end_cap: "\u{e0b0}"`, left widgets, a `flex_spacer`, and right widgets renders under `center_mode: "literal"` versus `center_mode: "mirror"`
- **THEN** left-of-center elements render `"\u{e0b6}".."\u{e0b0}"` in both modes, right-of-center elements render literal `"\u{e0b0}".."\u{e0b6}"` under `literal` (with side-aware cutout styling) and reflected `"\u{e0b2}".."\u{e0b4}"` under `mirror`, and column bounds remain monotonic and width-invariant

#### Scenario: Unbounded width fallback using flex_spacer split
- **WHEN** `center_mode` is active with unbounded terminal width (`effective_width == None`)
- **THEN** elements before the first `flex_spacer` (or all elements when no `flex_spacer` exists) stay Left (`S..E`) and elements after the last `flex_spacer` resolve as Right

#### Scenario: Right-side chained Powerline run reflects boundaries under center_mode mirror
- **WHEN** a `cap_join: chained` line with `end_cap: "\u{e0b0}"`, left widgets, a `flex_spacer`, and right widgets renders under `center_mode: "mirror"`
- **THEN** left-side chained transitions emit right-pointing `"\u{e0b0}"` (`fg = left.bg, bg = right.bg`) while right-side chained transitions emit left-pointing `"\u{e0b2}"` (`fg = right.bg, bg = left.bg`) with mirrored outer run caps
