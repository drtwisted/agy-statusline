# Tasks

## 1. Wave Investigation Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 2 Wave handoff changes (`epic-5-themes-and-caps-wave-1-caps-and-center-mode`, `epic-5-themes-and-caps-wave-2-pickers-and-preview-ux`, and `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`) via `openspec new change` and verify all three appear in `openspec list`.

## 2. Wave Investigations and Phase Decomposition

- [x] 2.1 Investigate `epic-5-themes-and-caps-wave-1-caps-and-center-mode` (global and per-widget `start_cap` / `end_cap` / `separator` schema & `VisualGlobals`, auto pill-blend cap coloring with optional explicit overrides, viewport-midpoint `center_mode` mirroring, and Nerd Font Off cap fallbacks), scaffold atomic Tier 3 phase handoffs (`epic-5-themes-and-caps-wave-1-phase-<P>-<phase-slug>`), and verify `openspec validate epic-5-themes-and-caps-wave-1-caps-and-center-mode --strict` and `decisions.py validate --change epic-5-themes-and-caps-wave-1-caps-and-center-mode --strict` pass.
- [x] 2.2 Investigate `epic-5-themes-and-caps-wave-2-pickers-and-preview-ux` (reusable Option A rounded Symbol Picker modal wired into widget icons, `custom_symbol`, `separator`, global `default_separator`, and global/per-widget caps/separators; padded Property Inspector widget live preview; and Live Preview Edit mode [default] vs In-Use mode with clickable flex guides and hidden-widget/separator chips), scaffold atomic Tier 3 phase handoffs (`epic-5-themes-and-caps-wave-2-phase-<P>-<phase-slug>`), and verify `openspec validate epic-5-themes-and-caps-wave-2-pickers-and-preview-ux --strict` and `decisions.py validate --change epic-5-themes-and-caps-wave-2-pickers-and-preview-ux --strict` pass.
- [x] 2.3 Investigate `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills` (portable `.json` and compressed `agyt1z:` theme export/import codec with safety limits across CLI and TUI `Themes` tab saving into `<config-dir>/presets/`, plus curated built-in Pilled themes including a Center-Mode showcase), scaffold atomic Tier 3 phase handoffs (`epic-5-themes-and-caps-wave-3-phase-<P>-<phase-slug>`), and verify `openspec validate epic-5-themes-and-caps-wave-3-theme-sharing-and-pills --strict` and `decisions.py validate --change epic-5-themes-and-caps-wave-3-theme-sharing-and-pills --strict` pass.

## Workflow follow-up

- Execute generated Tier 3 phase handoffs (`epic-5-themes-and-caps-wave-<W>-phase-<P>-<phase-slug>`) via `apply-wave`, verifying `cargo test`, `cargo clippy --all-targets -- -D warnings`, headless `TestBackend` matrices (`160x45`..`40x12`), and Nerd Font On/Off PUA-free parity.
- Once all wave investigations complete (`2.1` through `2.3` checked), validate `epic-5-themes-and-caps` strictly, sync `theme-studio-and-caps-roadmap` specs, archive `epic-5-themes-and-caps`, and run `decisions.py sync --change epic-5-themes-and-caps`.
