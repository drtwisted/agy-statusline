# Proposal

## Why

Git VCS widgets (`C1`–`C3`) share `RenderContext.git`, lazy `DataDemand` gating, `NoVcs` hiding, and browseable remote OSC 8 hyperlinks, while layout/composition primitives (`D1`–`D3`) govern static labels, symbols, separators, flex spacing, and clickable links. Completing them in Phase 4 finishes the 33-widget v1 catalog and enables end-to-end catalog, demand, preset, and mock/fixture verification.

## What Changes

- **Git VCS Widgets (`src/widgets/catalog/git.rs`):**
  - Implement `git_status` (`C1`: branch/detached SHA, dirty indicator, staged/unstaged/untracked/conflict/stash counts, ahead/behind, optional `+ins -del` diff stats respecting `show_diff_stats`/`diff_stats`, optional `"icon"` glyph, opt-in `hyperlink` linking to `origin.web_url` and adding `git_remote` demand).
  - Implement `git_branch` (`C1` standalone: branch or detached short SHA + optional ahead/behind, opt-in `hyperlink` adding `git_remote` demand).
  - Implement `git_changes` (`C1` standalone: dirty file counts + `+ins -del` diff stats with `Zero`/`NoVcs` hiding and `git_core` + `git_diff_stats` demand).
  - Implement `git_worktree` (`C2`: linked worktree badge/name and total worktree count, `DefaultValue`/`Empty`/`NoVcs` hiding).
  - Implement `git_remote` (`C3`: `owner/repo`, host, fork indicator with `upstream`, default-on sanitized `hyperlink` from `web_url`).
- **Layout & Composition Widgets (`src/widgets/catalog/layout.rs`):**
  - Implement `custom_text` (`D1` static text), `custom_symbol` (`D1` glyph/icon picker), `separator` (`D2` manual separator marked `is_separator: true`), `flex_spacer` (`D2` returning `WidgetOutput::FlexSpacer`), and `link` (`D3` sanitized hyperlink URL with clean plain-text `label` / host fallback).
- **Full 33-Widget Catalog Verification (`tests/widgets_git_layout_and_catalog.rs`):**
  - Register all 10 widgets in `WidgetRegistry::with_builtins()`.
  - Verify end-to-end that all 33 canonical `widget_ids::ALL` entries are registered, all 6 Wave 2 built-in presets resolve every widget cleanly, registry demand matches `DataDemand::from_config`, zero widgets emit raw ANSI/OSC 8 escape characters, and every widget renders panic-free across all 5 `MockScenario` states, all Wave 1 payload fixtures, and empty contexts.
- **Out of Scope:** Wave 6 ANSI/layout rendering engine, Wave 7 CLI wiring, and Wave 8 TUI implementation.

## Capabilities

### New Capabilities
- `widgets-git-and-layout-composition`: Built-in Git VCS widgets (`git_status`, `git_branch`, `git_changes`, `git_worktree`, `git_remote`), layout/composition primitives (`custom_text`, `custom_symbol`, `separator`, `flex_spacer`, `link`), and full 33-widget v1 catalog verification.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-5-widget-system/`.
- Depends on: `wave-5-phase-1-widget-contract-registry-and-mocks`, `wave-5-phase-2-agent-session-and-env-widgets`, `wave-5-phase-3-model-context-and-budget-widgets`.
- Consumed by: Wave 6 (`src/render/`), Wave 7 (`src/cli/`), and Wave 8 (`src/tui/`).
