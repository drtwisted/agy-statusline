# widgets-git-and-layout-composition Specification

## Purpose

Defines the 5 Git VCS widgets (`git_status`, `git_branch`, `git_changes`, `git_worktree`, `git_remote`), the 5 layout and composition primitives (`custom_text`, `custom_symbol`, `separator`, `flex_spacer`, `link`), and complete 33-widget v1 catalog verification in `WidgetRegistry::with_builtins()`.

## Requirements

### Requirement: Core Git status, branch, and changes widgets (C1)
The widget catalog SHALL provide `git_status`, `git_branch`, and `git_changes` widgets reading `RenderContext.git.core` (and optional `git.remote` when hyperlinks are enabled), declaring minimal `DataDemand` (`git_core`, `git_diff_stats` unless disabled, and `git_remote` when `hyperlink: true`), reporting `no_vcs`/`zero`/`no_data` hide signals, and emitting escape-free spans with optional sanitized `origin.web_url` hyperlinks.

#### Scenario: Rendering git_status, git_branch, and git_changes inside and outside Git repositories
- **WHEN** `git_status`, `git_branch`, and `git_changes` render against a dirty Git snapshot (branch/detached SHA, staged/unstaged/untracked/conflict/stash counts, ahead/behind, `+ins -del` diff stats) versus `RenderContext.git = None`
- **THEN** inside Git each widget renders its configured segments cleanly (attaching sanitized `origin.web_url` when `hyperlink: true` on `git_status`/`git_branch`), while outside Git each reports `no_vcs = true` and hides cleanly

#### Scenario: Declaring accurate lazy DataDemand for C1 widgets
- **WHEN** `Widget::demand` is called on `git_status`, `git_branch`, and `git_changes` with default options, `show_diff_stats = false` / `diff_stats = false`, and `hyperlink = true`
- **THEN** `git_branch` demands only `git_core` (plus `git_remote` when `hyperlink: true`), `git_changes` and `git_status` demand `git_core` + `git_diff_stats` unless diff stats are disabled, and `git_status` adds `git_remote` only when `hyperlink: true`

### Requirement: Git worktree and remote widgets (C2, C3)
The widget catalog SHALL provide `git_worktree` (demanding `git_worktree = true`) and `git_remote` (demanding `git_remote = true`) widgets surfacing linked worktree metadata, `owner/repo` and host labels, fork/upstream indicators, and default-on sanitized HTTPS hyperlinks from `GitRemoteEndpoint::web_url`.

#### Scenario: Rendering linked worktrees and forked remotes with sanitized OSC 8 hyperlinks
- **WHEN** `git_worktree` renders for primary vs. linked worktrees and `git_remote` renders for a forked repository with valid `origin.web_url`
- **THEN** `git_worktree` sets `is_default_value = true` on primary non-linked worktrees and renders the linked worktree name/count when linked, while `git_remote` formats `owner/repo` (with fork indicator) and attaches the sanitized `https://` hyperlink on its span without emitting raw escape bytes

### Requirement: Layout, static custom, and clickable link primitives (D1, D2, D3)
The widget catalog SHALL provide `custom_text`, `custom_symbol`, `separator`, `flex_spacer`, and `link` widgets supporting user-defined text/glyphs, separator flagging (`is_separator = true`), expanding flex spacing (`WidgetOutput::FlexSpacer`), and sanitized clickable hyperlinks with clean plain-text degradation for `--title` mode.

#### Scenario: Rendering flex_spacer, separator, custom text/symbol, and clickable link
- **WHEN** `flex_spacer`, `separator`, `custom_text`, `custom_symbol`, and `link` are evaluated
- **THEN** `flex_spacer` returns `WidgetOutput::FlexSpacer`, `separator` returns a visible segment with `is_separator = true`, `custom_text` and `custom_symbol` render their sanitized text/glyph (reporting `is_empty` when blank), and `link` attaches its sanitized target URL to its visible `label` (or host/URL fallback when `label` is blank) with zero raw escape bytes in `plain_text()`

### Requirement: Complete 33-widget canonical v1 catalog and preset verification
`WidgetRegistry::with_builtins()` SHALL register every canonical widget ID in `widget_ids::ALL` (exact 33-widget 1:1 coverage), resolve every widget referenced across all six Wave 2 built-in presets, agree with `DataDemand::from_config`, emit zero raw ANSI/OSC 8 control characters, and render panic-free across all five `MockScenario` states, all Wave 1 payload fixtures, and `RenderContext::default()`.

#### Scenario: Verifying complete 33-widget registry parity and cross-scenario safety
- **WHEN** integration tests audit `WidgetRegistry::with_builtins()` against `widget_ids::ALL`, `builtin_presets()`, `DataDemand::from_config`, all 5 `MockScenario` states, all 11 Wave 1 fixtures, and `RenderContext::default()`
- **THEN** every canonical ID is registered with unique non-empty metadata, every preset widget resolves cleanly, demand matches `DataDemand::from_config`, and every rendered output is panic-free and free of ASCII control characters
