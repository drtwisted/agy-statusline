## ADDED Requirements

### Requirement: Custom single-symbol Apply Mode toggle in SymbolPicker for global caps
When `SymbolPicker` opens for `SymbolPickerTarget::GlobalCap`, it SHALL render a compact Option A pill `Apply Mode` toggle (`This Edge` | `Mirror Pair` | `Cutout Both` | `Chained`) cycled via `m` or mouse click with zero modal nesting, staging the resulting cap/join shape live via `effective_preview_config()` and committing one undoable `HistoryStack` mutation on `( Apply )` / `Enter`.

#### Scenario: Applying a custom single glyph as Mirror Pair, Cutout Both, or Chained in SymbolPicker
- **WHEN** the user opens `SymbolPicker` from Settings `Start Cap` or `End Cap`, cycles `Apply Mode` across `This Edge`, `Mirror Pair`, `Cutout Both`, and `Chained`, selects a glyph, previews live in `[4] Live Preview`, confirms `( Apply )`, and presses `Ctrl+Z`
- **THEN** `Mirror Pair` sets `(sym, mirror_cap_str(sym))`, `Cutout Both` sets `(sym, sym)`, `Chained` sets `cap_join: Chained` with `end_cap: sym` and `start_cap: None`, `[4] Live Preview` reflects each staged mode non-destructively, `( Apply )` records one undoable commit, and `NerdFontMode::Off` emits zero BMP PUA codepoints
