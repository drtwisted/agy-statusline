# Design

## Context

See `proposal.md`, parent wave `openspec/changes/wave-5-widget-system/design.md`, and archived Phases 1–3 (`src/widgets/`). Phase 4 implements the final 10 widgets across `src/widgets/catalog/git.rs` (5 Git VCS widgets) and `src/widgets/catalog/layout.rs` (5 layout/composition primitives), wires them into `WidgetRegistry::with_builtins()` to complete all 33 canonical v1 widgets, and adds full-catalog integration verification.

## Goals / Non-Goals

**Goals:**
- Implement `git_status`, `git_branch`, `git_changes`, `git_worktree`, and `git_remote` with accurate lazy `DataDemand`, `NoVcs`/`Zero`/`Empty`/`DefaultValue` hide signals, and sanitized HTTPS hyperlink attachment.
- Implement `custom_text`, `custom_symbol`, `separator`, `flex_spacer`, and `link` with proper `WidgetOutput::FlexSpacer`, `RenderedSegment::is_separator = true`, and clean `--title` plain-text degradation for `link`.
- Verify 100% 1:1 coverage between `widget_ids::ALL` (33 IDs) and `WidgetRegistry::with_builtins()`, full compatibility with all 6 Wave 2 built-in presets, and parity with `DataDemand::from_config`.

**Non-Goals:**
- Spawning `git` subprocesses or inspecting `.git` files inside widgets (owned by Wave 3).
- Emitting raw ANSI/OSC 8 bytes or calculating terminal column layout (owned by Wave 6).

## Decisions

### 1. `src/widgets/catalog/git.rs` (`WidgetCategory::GitVcs`)
- Shared helper `git_remote_web_url(ctx)` extracts sanitized `http://`/`https://` `origin.web_url` from `ctx.git.as_ref().and_then(|g| g.remote.as_ref()).and_then(|r| r.origin.as_ref()).and_then(|o| o.web_url.as_deref())`.
- Shared helper `diff_stats_enabled(instance)` respects `show_diff_stats` and `diff_stats` options identically to `src/ingest/demand.rs::widget_disables_diff_stats`.
- **`git_status` (`widget_ids::GIT_STATUS`):**
  - Demand: `git_core = true`, `git_diff_stats = diff_stats_enabled(instance)`, `git_remote = bag.get_bool("hyperlink", false)`.
  - Options: `icon` (`ICON_OPTION`), `show_ahead_behind` (`Bool`, default `true`), `show_counts` (`Bool`, default `true`), `show_diff_stats` (`Bool`, default `true`), `show_stash` (`Bool`, default `false`), `hyperlink` (`Bool`, default `false`).
  - Renders branch (or `@<short_sha>` when detached, or `(unborn)` when neither), dirty `*` / detailed counts (`+staged`, `~unstaged`, `?untracked`, `!conflicts`, `^stash`), ahead/behind (`+N/-M` or `↑N↓M` — ASCII-safe `+N/-M` or `^N/vN`? Let's keep clean ASCII-friendly `+N -M` for diff stats and `^N vN` or `↑N ↓N` — wait: Wave 2 `Config::default()` says ASCII/standard-Unicode-safe with no Nerd Font glyphs required, so `↑`/`↓` or `+`/`-` are both safe; using `↑`/`↓` for ahead/behind avoids ambiguity with `+ins`/`-del` diff stats!), and `+ins -del` diff stats when present & enabled.
  - Severity: `Critical` if `conflict_count > 0`, `Warning` if `is_dirty`, else `Normal`.
  - Attaches sanitized `origin.web_url` on branch span when `hyperlink == true` and URL is valid HTTPS/HTTP.
  - When `ctx.git.as_ref().and_then(|g| g.core.as_ref())` is `None`: sets `no_vcs = true`, `no_data = true`, `is_empty = true`, returns `WidgetOutput::Hidden`.
- **`git_branch` (`widget_ids::GIT_BRANCH`):**
  - Demand: `git_core = true`, `git_remote = bag.get_bool("hyperlink", false)`.
  - Options: `icon` (`ICON_OPTION`), `show_ahead_behind` (`Bool`, default `true`), `show_dirty_mark` (`Bool`, default `true`), `hyperlink` (`Bool`, default `false`).
  - Renders branch name (or `@<short_sha>` when detached) + optional dirty `*` + optional `↑N`/`↓M`; attaches sanitized `origin.web_url` when `hyperlink == true`.
  - Returns `Hidden` with `no_vcs = true` / `no_data = true` when `git.core` is `None`.
- **`git_changes` (`widget_ids::GIT_CHANGES`):**
  - Demand: `git_core = true`, `git_diff_stats = diff_stats_enabled(instance)`.
  - Options: `icon` (`ICON_OPTION`), `show_counts` (`Bool`, default `true`), `show_diff_stats` (`Bool`, default `true`), `show_stash` (`Bool`, default `false`).
  - Sets `is_zero = !core.is_dirty && core.insertions.unwrap_or(0) == 0 && core.deletions.unwrap_or(0) == 0 && (!show_stash || core.stash_count == 0)`.
  - When clean (`is_zero == true`) and NOT hidden by `hide_when`: renders `"clean"` (or if `hide_when` has `Zero`/`Empty`/`DefaultValue`, hides cleanly).
- **`git_worktree` (`widget_ids::GIT_WORKTREE`):**
  - Demand: `git_worktree = true`.
  - Options: `icon` (`ICON_OPTION`), `show_count` (`Bool`, default `true`), `only_linked` (`Bool`, default `true`).
  - Sets `is_default_value = !wt.is_linked_worktree`, `is_empty = only_linked && !wt.is_linked_worktree`.
  - When `only_linked == true` and `!wt.is_linked_worktree`, returns `WidgetOutput::Hidden` (matching `detailed` preset's clean display when on main worktree). When `only_linked == false`, renders worktree name (e.g., `main` or linked name) + optional `(N)` count in `SpanRole::Paren`.
- **`git_remote` (`widget_ids::GIT_REMOTE`):**
  - Demand: `git_remote = true`.
  - Options: `icon` (`ICON_OPTION`), `target` (`Enum`: `origin | upstream | auto`, default `origin`), `show_host` (`Bool`, default `false`), `show_fork` (`Bool`, default `true`), `hyperlink` (`Bool`, default `true`).
  - Formats `owner/repo` (with optional `host/` prefix and optional `(fork)` / `(upstream: owner/repo)` in `SpanRole::Paren`), attaching sanitized HTTP/HTTPS `web_url` when `hyperlink == true`.
  - Returns `Hidden` with `no_vcs = true` / `no_data = true` when `git.remote` or selected endpoint is `None`.

### 2. `src/widgets/catalog/layout.rs` (`WidgetCategory::LayoutComposition`)
- **`custom_text` (`widget_ids::CUSTOM_TEXT`):**
  - Options: `text` (`Text`, default `""`), `icon` (`ICON_OPTION`).
  - Sanitizes `text` (strips control chars); sets `is_empty` when trimmed text is empty; returns `Hidden` when empty or hidden by `E7`.
- **`custom_symbol` (`widget_ids::CUSTOM_SYMBOL`):**
  - Options: `symbol` (`Glyph`, presets `["*", "|", "/", ">", "::", "->", "•", "◆"]`, default `"*"`).
  - Sanitizes glyph; sets `is_empty` when blank; emits `OutputSpan::icon(symbol)`.
- **`separator` (`widget_ids::SEPARATOR`):**
  - `WidgetCapabilities { is_layout_element: true, .. }`.
  - Options: `text` (`Text`, default `"|"`).
  - Returns `WidgetOutput::Visible(RenderedSegment { spans: vec![OutputSpan::muted(sanitized)], is_separator: true, severity: Severity::Normal })` (or `Hidden` if `hide_when` matches, e.g., `MergeTargetHidden` / `Empty`).
- **`flex_spacer` (`widget_ids::FLEX_SPACER`):**
  - `WidgetCapabilities { is_layout_element: true, .. }`.
  - Returns `WidgetOutput::Hidden` if `should_hide` triggers (e.g., `Idle` / `MergeTargetHidden`), otherwise `WidgetOutput::FlexSpacer`.
- **`link` (`widget_ids::LINK`):**
  - `WidgetCapabilities { supports_raw: true, supports_hyperlink: true, .. }`.
  - Options: `url` (`Text`, default `""`), `label` (`Text`, default `""`), `icon` (`ICON_OPTION`).
  - Sanitizes `url` via `sanitize_hyperlink_url(raw, false)`. Visible label falls back from sanitized `label` -> extracted host/path from sanitized `url` -> sanitized `url`. If both `url` and `label` are blank, sets `is_empty = true` / `no_data = true` and returns `Hidden`.
  - Attaches `hyperlink` on the value span (`OutputSpan::value(visible).with_hyperlink(url)`), so `statusLine` emits OSC 8 while `--title` degrades cleanly to `plain_text()` with zero escapes!

### 3. Complete 33-Widget Catalog & Integration Verification
- Register `git::register(registry)` and `layout::register(registry)` in `src/widgets/catalog/mod.rs::register_builtins()`.
- `tests/widgets_git_layout_and_catalog.rs` verifies:
  1. Exact 1:1 parity: `registry.len() == widget_ids::ALL.len() == 33`, every ID in `widget_ids::ALL` is registered and every registered ID is in `widget_ids::ALL`, every `WidgetCategory::ALL` has >= 1 widget.
  2. All 6 Wave 2 `builtin_presets()` resolve every line and title widget in `WidgetRegistry::with_builtins()`.
  3. `WidgetRegistry::demand_for_config` matches `DataDemand::from_config` across all 33 widgets and option variants (`show_diff_stats = false`, `hyperlink = true`, `StatusLine` vs `Title`).
  4. All 33 widgets render panic-free and free of ASCII control characters (`0x00..=0x1F`, `0x7F`) across all 5 `MockScenario` states, all 11 Wave 1 fixtures, and `RenderContext::default()`.
  5. Dedicated behavioral tests for all 5 Git widgets (`git_status`, `git_branch`, `git_changes`, `git_worktree`, `git_remote`) and all 5 layout/composition widgets (`custom_text`, `custom_symbol`, `separator`, `flex_spacer`, `link`).

## Risks / Trade-offs

- **Existing Phase 2–3 test asserting `registry.len() == 23`** -> Check `tests/widgets_model_budget.rs` during task 1.3 and ensure any exact count assertion (`23`) is updated cleanly to `>= 23` (or `== widget_ids::ALL.len()`), while Phase 4 asserts exact 33-widget 1:1 catalog parity!
- **Control-character injection in `link.url` or `custom_text.text`** -> Sanitized via `sanitize_hyperlink_url` and `sanitize_span_text` with dedicated regression tests.
