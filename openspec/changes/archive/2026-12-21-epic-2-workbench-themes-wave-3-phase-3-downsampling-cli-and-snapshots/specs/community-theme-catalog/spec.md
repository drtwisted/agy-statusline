# Spec Delta

## ADDED Requirements

### Requirement: Downsampled Ansi256, Basic16, and None legibility across all built-in themes
Every built-in `Color` (16) and `Compound` (4) theme SHALL render cleanly across `Truecolor`, `Ansi256`, `Basic16`, and `None` under both `use_theme_bg: false` and `use_theme_bg: true`, preserving width/hit-test invariants, omitting SGR escapes under `None`, omitting `palette.bg` when `use_theme_bg: false`, and keeping downsampled `fg`, `info`, `success`, `warning`, and `critical` distinct from downsampled `palette.bg` at `Ansi256` and `Basic16`.

#### Scenario: Verifying multi-color-level downsampling and non-collapse across all 16 Color and 4 Compound themes
- **WHEN** every built-in `Color` preset (applied onto `default`) and every built-in `Compound` preset renders across `Truecolor`, `Ansi256`, `Basic16`, and `None` with both `use_theme_bg: false` and `use_theme_bg: true`
- **THEN** all display-width, plain-text, and `hit_test` invariants pass, `ColorLevel::None` emits zero ANSI SGR sequences, `use_theme_bg: false` omits `48;` background escapes for `Color` themes while `use_theme_bg: true` emits `palette.bg`, and for every palette-bearing theme its downsampled `fg`, `info`, `success`, `warning`, and `critical` tokens remain strictly distinct from its downsampled `palette.bg` at both `Ansi256` and `Basic16`

### Requirement: CLI preview compatibility and curated dark, light, and compound golden snapshots
`agy-statusline preview --preset <id>` SHALL exit 0 for every built-in preset ID across all three `ThemeKind`s (`Layout`, `Color`, and `Compound`), emitting ANSI color codes in styled mode and zero escapes under `--plain`, and the render engine golden snapshot suite SHALL lock down representative dark, light, `powerline`, and `Compound` showcase snapshots across `Truecolor`, `Ansi256`, and `Basic16` alongside the 6 preserved legacy snapshots.

#### Scenario: Running CLI preview across all 26 built-in preset IDs and checking curated golden snapshots
- **WHEN** `agy-statusline preview --scenario working --preset <id>` runs across every built-in preset ID (and with `--plain` on representative themes) and the golden snapshot suite runs on `powerline`, `kanagawa-wave`, `kanagawa-lotus`, `catppuccin-latte`, `gruvbox-light`, `kanagawa-powerline` (`Truecolor`, `Ansi256`, `Basic16`), `tokyo-night-detailed`, and `catppuccin-compact`
- **THEN** every CLI invocation exits 0 with non-empty output (`--plain` escape-free, color themes emitting SGR escapes without `--plain`), all 6 legacy golden snapshots remain unchanged, and every curated Wave 3 golden snapshot matches deterministically
