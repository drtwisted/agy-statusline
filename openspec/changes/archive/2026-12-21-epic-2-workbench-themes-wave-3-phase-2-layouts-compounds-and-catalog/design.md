# Design

## Context

See `proposal.md` and parent wave `openspec/changes/epic-2-workbench-themes-wave-3-color-theme-catalog/design.md` (Decisions 2, 3, and 4).

Phase 1 landed `src/config/palettes.rs` with `builtin_color_presets()` and per-theme palette helpers (`palette_kanagawa_wave()`, `palette_tokyo_night()`, `palette_catppuccin_mocha()`, etc.). Phase 2 wires those 16 `Color` presets into `builtin_presets()` in `src/config/presets.rs` alongside the new `powerline` `Layout`, reclassified `nerd-font` `Layout`, and 3 `Compound` showcase presets, and updates all affected unit, integration, render, widget, and TUI tests.

## Goals / Non-Goals

**Goals:**
- Assemble all 26 built-in presets in deterministic `Layout (6) -> Color (16) -> Compound (4)` order in `builtin_presets()`, keeping `default`, `minimal`, `compact`, `detailed` at indices `0..4`.
- Add `builtin_powerline()` (`ThemeKind::Layout`) with Powerline `\u{e0b1}` separator and zero hardcoded `options.icon`, and reclassify `builtin_nerd_font()` to `ThemeKind::Layout` without changing its ID, tags, lines, or glyph options.
- Add `builtin_kanagawa_powerline()`, `builtin_tokyo_night_detailed()`, and `builtin_catppuccin_compact()` (`ThemeKind::Compound`) by reusing the underlying layout presets and Phase 1 palette builders so layout/palette definitions stay single-source-of-truth.
- Update all callers and tests that previously assumed 6 built-in presets or un-scrolled `[Themes]` user-preset rows.

**Non-Goals:**
- Changing the `[Themes]` TUI browser layout/kind-filter UI (deferred to Wave 4).
- Generating new Wave 3 golden snapshot files or running multi-color-level downsampling audits (deferred to Phase 3).

## Decisions

### Decision 1: Single-Source-of-Truth Showcase Construction
- **Choice:** Construct `kanagawa-powerline`, `tokyo-night-detailed`, and `catppuccin-compact` by starting from `builtin_powerline()`, `builtin_detailed()`, and `builtin_compact()`, setting `kind: ThemeKind::Compound`, updating `id`, `name`, `description`, `tags`, and attaching `palette_kanagawa_wave()`, `palette_tokyo_night()`, and `palette_catppuccin_mocha()` into `visual_globals.palette`.
- **Rationale:** Guarantees showcase presets stay byte-for-byte consistent with their constituent `Layout` and `Color` building blocks and avoids duplicating widget lists.

### Decision 2: `builtin_powerline()` Widget Lineup
- **Choice:** Mirror the clean single-line status bar structure (`agent_state`, `tool_confirmation` (`DefaultValue`), `cwd`, `git_status` (`NoVcs`), `flex_spacer`, `model`, `context_bar`, `session_clock`), with `title: Some(TitleConfig::default())`, `default_separator: Some(" \u{e0b1} ".to_owned())`, `tags: vec!["1-line", "powerline", "nerd-font"]`, `kind: ThemeKind::Layout`, and zero hardcoded `options.icon` overrides so Wave 2's universal `default_nerd_icon()` drives icons automatically whenever Nerd Font mode is active.
- **Rationale:** Gives users a clean universal-Nerd-Font Powerline layout while `nerd-font` remains untouched in output for legacy snapshot/CLI compatibility.

### Decision 3: Scoped Snapshot & TUI Test Updates
- **Choice:**
  - In `tests/render_engine_integration.rs`: keep `matrix_all_presets_across_all_mock_scenarios_and_widths` and `matrix_all_presets_across_all_payload_fixtures` exercising all 26 presets (updating `assert_eq!(presets.len(), 26)`), while scoping `golden_snapshots_for_all_builtin_presets_on_working_scenario` to the 6 legacy snapshot IDs (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) so Phase 2 does not spuriously create 20 snapshot files (Phase 3 adds curated Wave 3 snapshots).
  - In `tests/tui_welcome_themes_host_dialogs.rs` and `tests/tui_e2e_workbench.rs`: because 26 built-ins + 1 appended user preset (`ocean` or `nordic`) exceeds the visible rows on a `160x45` `[Themes]` pane, scroll the user preset into view (e.g., via `KeyCode::End` / selection navigation) before looking up its `preset_rects` entry for mouse hover/click verification.
- **Rationale:** Keeps every invariant test covering all 26 presets while avoiding premature Wave 4 UI changes or Phase 3 snapshot sprawl.

## Risks / Trade-offs

- **[`tests/widgets_git_layout_and_catalog.rs` or `tests/widgets_model_budget.rs` iterating `builtin_presets()` on `Color` presets with empty `lines`]** → Verify those tests handle `preset.lines.is_empty()` cleanly (iterating `preset.lines.iter().flat_map(...)` already handles empty `lines` cleanly; update any test asserting `!preset.lines.is_empty()` to assert `preset.kind == ThemeKind::Color || !preset.lines.is_empty()`).
- **[Starter preset index assertions in Welcome modal tests]** → Placing `default`, `minimal`, `compact`, `detailed` at indices `0..4` keeps Welcome starter indices `1=Default`, `2=Minimal`, `3=Compact`, `4=Detailed` completely intact.
