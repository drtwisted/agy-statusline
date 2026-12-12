# layout-and-rendering-engine Specification

## Purpose

Defines the multi-line width-aware ANSI status line renderer, color/style/merge resolution pipeline, single-line plain-text `--title` renderer, hit-testable layout IR for the Wave 8 TUI, v2 extension seams for Gradients (`E4`) and Powerline (`E8`), and atomic phase decomposition for Wave 6.

## Requirements

### Requirement: Escape-free grapheme display width and ANSI-safe truncation
The rendering engine SHALL compute visible display widths over escape-free text per extended Unicode grapheme cluster—treating compound emoji/ZWJ/VS16 clusters as 2 terminal cells, Private Use Area Nerd Font glyphs as 1 cell, and control bytes/combining marks as 0 cells—and SHALL provide ANSI-stripping and grapheme-safe truncation helpers.

#### Scenario: Measuring Unicode graphemes, Nerd Font icons, and ANSI-wrapped strings
- **WHEN** the width engine measures ASCII text, wide CJK glyphs, compound ZWJ/VS16 emoji clusters, Private Use Area Nerd Font glyphs (`\u{e0a0}`, `\u{e0b1}`), and strings wrapped in ANSI SGR or ST/BEL-terminated OSC 8 escapes
- **THEN** ANSI and OSC 8 escapes contribute `0` width, compound emoji/CJK graphemes measure `2` cells, Nerd Font PUA glyphs measure `1` cell, and combining marks contribute `0` additional cells

#### Scenario: Truncating text to an exact cell budget on grapheme boundaries
- **WHEN** a visible string exceeding a target cell budget is truncated with ASCII `...`
- **THEN** the truncated result never splits a multi-byte UTF-8 sequence or grapheme cluster, ends with `...` whenever the budget is at least 4 cells (or hard-clips within budget when below 4 cells), and has display width less than or equal to the budget

### Requirement: Color capability downsampling, SGR emission, and OSC 8 hyperlinks
The rendering engine SHALL resolve `ColorLevel` (`auto`, `none`, `basic16`, `ansi256`, `truecolor`), downsample higher-depth colors cleanly to the active terminal color ceiling, emit well-formed ANSI SGR sequences with clean resets, and wrap spans carrying sanitized URLs in ST-terminated OSC 8 hyperlinks (`\x1b]8;;<url>\x1b\\...`) in `statusLine` mode.

#### Scenario: Downsampling truecolor and 256-color values across ColorLevel ceilings
- **WHEN** a widget uses a `#RRGGBB` truecolor foreground and `Ansi256` background under `Truecolor`, `Ansi256`, `Basic16`, and `None` color levels
- **THEN** `Truecolor` emits 24-bit SGR codes, `Ansi256` maps RGB to the nearest xterm-256 index, `Basic16` maps both to standard 16-color SGR codes, and `None` suppresses all SGR color sequences while preserving visible text

#### Scenario: Emitting OSC 8 hyperlinks with zero display-width impact
- **WHEN** a span carries a sanitized hyperlink URL during status line rendering
- **THEN** the ANSI output wraps only that span's visible text in `\x1b]8;;<url>\x1b\\` and `\x1b]8;;\x1b\\`, while the line's measured display width and hit-test column span exclude the OSC 8 escape bytes

### Requirement: Widget styling cascade, global overrides, and adjacent merge semantics
The rendering engine SHALL apply per-widget styling (`fg`, `bg`, `bold`, `dim`, `dim_parens`, `raw`), global overrides (`default_padding`, `default_separator`, `inherit_colors`, `global_bold`, `minimalist`, `fg`, `bg`), `SpanRole` styling (`Paren` dimming when `dim_parens` is active), and adjacent widget merging (`off`, `merge`, `merge_no_padding`) including `MergeTargetHidden` propagation.

#### Scenario: Merging adjacent widgets with Merge and MergeNoPadding
- **WHEN** a widget is configured with `merge: "merge"` or `merge: "merge_no_padding"` following a visible predecessor widget
- **THEN** no inter-widget separator is inserted between them, `merge_no_padding` omits the inner boundary padding between the two widgets, and `inherit_colors` or merge styling flows cleanly without duplicating separators

#### Scenario: Propagating MergeTargetHidden when a predecessor hides
- **WHEN** a widget specifies `hide_when: ["merge_target_hidden"]` and its preceding merge target widget evaluates to hidden
- **THEN** the dependent widget receives `merge_target_hidden = true` during evaluation and suppresses itself cleanly without leaving an orphaned separator

#### Scenario: Dimming parenthesized spans and honoring global overrides
- **WHEN** `dim_parens` is enabled on a widget emitting `SpanRole::Paren` spans, or `globals.global_bold` / `globals.fg` / `globals.bg` / `globals.inherit_colors` are configured
- **THEN** `Paren` spans render with dim emphasis while non-paren spans remain unaffected, and explicit widget attributes take precedence over global defaults and inherited colors

### Requirement: Multi-line layout composition, flex spacers, and responsive width budgeting
The rendering engine SHALL assemble arbitrary configured status lines independently, insert default or explicit separators while pruning leading/trailing/duplicate orphaned separators, distribute spare horizontal columns across `flex_spacer` instances, and enforce `terminal_width` bounds through deterministic flex collapse, priority-based widget hiding, and grapheme-safe `...` truncation.

#### Scenario: Distributing spare width across flex spacers
- **WHEN** a status line contains left widgets, one or more `flex_spacer` widgets, and right widgets under a `terminal_width` wider than the total widget width
- **THEN** the flex spacers expand to fill the remaining columns so trailing widgets align flush with the right edge and the total line width equals `terminal_width`

#### Scenario: Resolving overflow on narrow terminals via flex collapse, priority hiding, and truncation
- **WHEN** a configured status line exceeds `terminal_width` (such as a 40-column terminal)
- **THEN** the engine first collapses flex spacers to `0` cells, then hides lowest-priority widgets (highest `priority` value first, default `128`, tie-breaking right-to-left) while pruning orphaned separators and keeping at least the highest-priority widget visible, and finally truncates the widest surviving widget(s) with `...` so the rendered line width is less than or equal to `terminal_width`

#### Scenario: Handling unbounded width when terminal width is unavailable
- **WHEN** no width override, `stdin.terminal_width`, or `COLUMNS` environment width is present
- **THEN** the engine renders without arbitrary clipping and collapses each active `flex_spacer` to a minimal single-space separation

### Requirement: Structured render IR with per-widget hit-testing spans for TUI integration
The status line renderer SHALL return a structured multi-line render result exposing per-line ANSI output, plain text, exact display width, ordered styled text runs (carrying resolved colors, attributes, hyperlink, widget index, and half-open `[start_col, end_col)` bounds), and per-widget hit-testable spans (`line_index`, `widget_index`, `widget_id`, `widget_type`, `[start_col, end_col)` covering widget and padding, truncation and merge flags) with a direct `(line_index, col)` hit-test lookup.

#### Scenario: Mapping mouse columns back to clicked widgets on a multi-line status bar
- **WHEN** a status bar renders two lines containing visible, merged, flex-separated, and hidden widgets and a caller queries `hit_test(line_index, col)`
- **THEN** columns inside any visible widget's content or padding return that widget's exact `WidgetHitSpan` (`line_index`, `widget_index`, `widget_id`, `widget_type`, `[start_col, end_col)`), columns inside separators or flex gaps return `None`, and every `StyledRun` range tiles monotonically across the line's display width

### Requirement: Single-line plain-text terminal title rendering
The rendering engine SHALL provide a `--title` plain-text renderer that evaluates `config.title.widgets`, strips all ANSI/OSC escape sequences and control characters, joins visible non-empty widget texts with `config.title.separator` (defaulting cleanly when omitted), collapses newlines/tabs into single spaces, and truncates to `config.title.max_length` on grapheme boundaries with `...`.

#### Scenario: Rendering clean single-line plain text with max-length truncation
- **WHEN** `render_title` evaluates a title strip containing hyperlinked widgets, hidden widgets, and text exceeding `title.max_length`
- **THEN** hidden widgets are omitted without duplicate separators, hyperlink URLs and ANSI escapes are excluded, output contains zero control characters or newlines, and display width does not exceed `title.max_length`

### Requirement: Extension seams for v2 Gradients and Powerline visual modes
The rendering pipeline SHALL expose minimal, zero-overhead v2 extension hooks—including a post-layout cross-line processor hook with mutable access to laid-out `RenderedLine` styled runs and column spans, and a separator rendering hook—so future Gradients (`E4`) and Powerline (`E8`) implementations integrate without rewriting core width, merge, or overflow layout logic.

#### Scenario: Registering a custom post-layout processor on the rendering pipeline
- **WHEN** a caller attaches a custom post-layout processor that recolors `StyledRun` cells or aligns columns across lines before ANSI serialization
- **THEN** the rendering engine invokes the processor after layout and before ANSI emission, reflecting the transformed styles in both `styled_runs` and the serialized `ansi` string while preserving accurate hit-test bounds

### Requirement: Atomic Wave 6 phase decomposition
Wave 6 implementation SHALL be decomposed into three cohesive, sequentially dependent OpenSpec phases under `openspec/changes/wave-6-phase-<P>-<slug>/`: Phase 1 (width, color, and style pipeline), Phase 2 (multi-line layout, width budgeting, hit spans, and v2 pipeline hooks), and Phase 3 (`--title` plain-text renderer, unified `RenderEngine` facade, and preset/mock/fixture golden verification).

#### Scenario: Verifying Wave 6 phase handoffs and dependency order
- **WHEN** Wave 6 planning completes
- **THEN** `wave-6-phase-1-width-color-and-style-pipeline`, `wave-6-phase-2-multiline-layout-budget-and-spans`, and `wave-6-phase-3-title-renderer-and-golden-verification` exist as proposal-only OpenSpec handoffs linked to `wave-6-layout-and-rendering-engine`
