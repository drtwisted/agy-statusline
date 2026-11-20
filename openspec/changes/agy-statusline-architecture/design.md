# Design

## Context

See `proposal.md` for motivation and high-level capability summary.

Antigravity CLI (`agy`) provides two sibling customization hooks in `~/.gemini/antigravity-cli/settings.json` (Windows: `%USERPROFILE%\.gemini\antigravity-cli\settings.json`):

1. **`statusLine`**: `{ "type": "command", "command": "...", "enabled": true, "padding": 0, "stack_with_default": false }`
   - Invoked via `sh -c` (`cmd /c` on Windows) on agent state changes.
   - Throttled to at most once every **300 ms**; hard timeout at **5 seconds**; circuit breaker disables the status line for the session after **30 consecutive non-zero exits**.
   - Accepts multi-line ANSI output on `stdout`.
2. **`title`**: `{ "type": "command", "command": "...", "enabled": true }`
   - Receives the **exact same `stdin` JSON payload** as `statusLine`.
   - Expects **single-line plain text** on `stdout` (multi-line is joined with spaces; control chars/ANSI are stripped).

Unlike Claude Code (which required `ccstatusline` to scrape OAuth credentials, call undocumented usage/profile APIs, and probe `/proc` or `stty` for terminal width), Antigravity CLI natively pipes rich live state directly over `stdin`:
- Core & environment: `cwd`, `session_id`, `conversation_id`, `conversation_title`, `transcript_path`, `workspace` (`current_dir`, `project_dir`), `version`, `product`, `terminal_width`
- Model & context: `model` (`id`, `display_name`, `effort`), `context_window` (`total_input_tokens`, `total_output_tokens`, `context_window_size`, `used_percentage`, `remaining_percentage`, `current_usage`), `exceeds_200k_tokens`
- Antigravity-native runtime: `agent_state`, `agent`, `subagents[]`, `artifact_count`, `task_count`, `pending_input_count`, `tool_confirmation_pending`, `cycle_mode`, `sandbox`, `vim`
- Account, quota & spend: `email`, `plan_tier`, `quota` (map of bucket IDs with `remaining_fraction`/`remaining_amount`, `reset_time`, `reset_in_seconds`, `disabled`), `cost` (`total_usd`, `subagent_usd`, `estimated`)
- VCS hint: `vcs.type` (`git`, `jj`, or `hg`)

Inspection of Antigravity's `transcript.jsonl` also confirms that line 1 (`step_index: 0`) records `created_at` (making Session Clock `B1` an O(1) first-line read), whereas `PLANNER_RESPONSE` rows lack a `completed_at` field and Antigravity exposes no prompt-cache TTL—justifying deferring deeper transcript analytics (`B2`–`B5`) to later versions.

## Goals / Non-Goals

**Goals:**
- Define crisp boundaries, dependencies, and data contracts across 8 independent architectural elements (Rounds 1–8) so each can be investigated and decomposed into atomic phases cleanly.
- Share one widget & rendering core across `statusLine` (multi-line ANSI), `--title` (single-line plain text), and the interactive Live Workbench TUI (with mouse hit-testing spans).
- Keep cold-start latency well below Antigravity's 300ms repaint cadence by making external collectors demand-driven and TTL-cached.
- Preserve clean extension seams for every deferred v2 feature (`B2`–`B5`, `C4`, `D4`, `E4`, `E8`) without prematurely paying their implementation complexity in v1.

**Non-Goals:**
- Selecting the concrete implementation language/TUI framework in this root document (deferred intentionally to Round 1).
- Supporting non-Git VCS (`jj`, `hg`) or replicating Claude-Code-specific OAuth/API polling hacks.
- Implementing source code from this master architecture change.

## System Architecture

```
                         +------------------------------------+
                         |      agy (Antigravity CLI)         |
                         |  ~/.gemini/antigravity-cli/        |
                         |          settings.json             |
                         |   - statusLine (ANSI multi-line)   |
                         |   - title (plain single-line)      |
                         +-----------------+------------------+
                                           |
                       pipes JSON to stdin | reads stdout
                       (max 1/300ms, 5s    | (30-fail circuit
                        timeout)           |  breaker)
                                           v
+------------------------------------------------------------------------------+
|  ROUND 7: CLI ENTRYPOINT & EXECUTION MODES (Unified Binary)                  |
|   - Piped Status Line Mode    - Piped --title Mode                           |
|   - Interactive TUI Mode      - Utility Subcommands (install/preview/doctor) |
+----------------+--------------------------------------------+----------------+
                 |                                            |
                 v                                            v
+-----------------------------------+        +---------------------------------+
|  RUNTIME RENDERING PIPELINE       |        |  ROUND 8: LIVE WORKBENCH TUI    |
|                                   |        |  - Top Window Title preview     |
|  ROUND 3: Data Ingestion & Cache  |        |  - Multi-col Widget Gallery     |
|   - Stdin JSON adapter            |        |    w/ live per-widget previews  |
|   - B1 line-1 transcript peek     |        |  - Live Property Inspector      |
|   - Git collectors (C1-C3) + TTL  |        |  - Bottom Status Line preview   |
|   - System memory (D5)            |        |  - Mouse + keyboard control     |
|   - [v2 hooks: B2-B5, C4, D4]     |        |  - Themes, Import/Export, Host  |
|                 |                 |        +----------------+----------------+
|                 v                 |                         |
|  ROUND 5: Widget System           |                         |
|   - Widget contract + option meta |                         |
|   - Mock state scenarios          |                         |
|   - Built-ins (A1-A13,B1,C1-C3,D) |                         |
|   - Conditional hide rules (E7)   |                         |
|                 |                 |                         |
|                 v                 |                         |
|  ROUND 6: Layout & Render Engine  |                         |
|   - Multi-line ANSI + flex/width  |                         |
|   - Plain-text --title mode (E10) |                         |
|   - Span coords for TUI mouse hit |                         |
|   - [v2 hooks: E4, E8]            |                         |
+----------------+------------------+                         |
                 |                                            |
                 +----------------------+---------------------+
                                        |
              +-------------------------+-------------------------+
              v                                                   v
+-----------------------------------+        +---------------------------------+
|  ROUND 2: CONFIGURATION SYSTEM    |        |  ROUND 4: HOST BRIDGE (agy)     |
|   - Versioned settings.json       |        |   - Atomic read/backup/write    |
|   - Migrations & safe recovery    |        |     of agy settings.json        |
|   - Presets & import/export (F6)  |        |   - statusLine & title blocks   |
+-----------------------------------+        +---------------------------------+

+------------------------------------------------------------------------------+
|  ROUND 1: RUNTIME, PACKAGING & TEST HARNESS (Foundation — resolved first)    |
|   - Language & mouse-TUI framework selection, cold-start budget, packaging   |
|   - Canonical Antigravity payload fixtures & visual/width snapshot harness   |
+------------------------------------------------------------------------------+
```

## Decisions

### Decision 1: Unified Executable Architecture
- **Choice:** Ship one executable that handles piped `statusLine` rendering, piped `--title` rendering, interactive TUI editing, and CLI utility subcommands.
- **Rationale:** Zero config-schema drift between renderer and TUI, single installation artifact, and shared widget/layout code guarantees exact 1:1 fidelity between TUI live previews and live `agy` output.
- **Alternative Considered:** Separate ultra-light shell/compiled render script + separate TUI configurator. Rejected due to schema duplication, preview drift, and harder distribution—provided Round 1 chooses a stack with fast cold start (or lazy TUI initialization).

### Decision 2: Dependency-Ordered 8-Round Decomposition
- **Choice:** Order the 8 architectural elements as Rounds 1–8 by technical dependency:
  1. `round-1-runtime-packaging-harness` — Stack, build/packaging, payload replay harness
  2. `round-2-configuration-system` — Settings schema, migrations, safe recovery, presets, import/export
  3. `round-3-data-ingestion-and-cache` — Stdin adapter, `B1` peek, Git `C1`–`C3`, `D5`, disk TTL cache
  4. `round-4-host-integration-bridge` — Atomic `agy` `settings.json` management (`statusLine` + `title`)
  5. `round-5-widget-system` — Widget contract, option schema, mock scenarios, built-in catalog
  6. `round-6-layout-and-rendering-engine` — Multi-line ANSI engine, `--title` plain-text engine, TUI hit spans
  7. `round-7-cli-entrypoint-and-modes` — Mode routing, CLI subcommands, zero-crash guard
  8. `round-8-interactive-workbench-tui` — Mouse-first split-pane Live Workbench TUI
- **Rationale:** Settling the stack and fixture harness in Round 1 unblocks concrete design for Rounds 2–8; Rounds 3 and 4 can proceed in parallel after Round 2; completing Round 7 yields a working end-to-end piped tool before Round 8 adds the visual workbench.

### Decision 3: Feature Triage (v1 vs. v2 vs. Dropped)
- **v1 Core:**
  - Widgets: `A1`–`A13` (Antigravity-native), `B1` (line-1 transcript Session Clock), `C1`–`C3` (Git core, worktree, remotes/links), `D1`–`D3` (custom text/symbol, separators/flex, OSC 8 link), `D5` (memory usage)
  - Rendering: `E1`–`E3` (multi-line, live `terminal_width` truncation, 16/256/truecolor), `E5`–`E7` (widget styling/merge/raw, number formatting, conditional hide), `E9`–`E10` (global overrides, `--title` plain-text mode)
  - TUI & Host: `F1`–`F10` (live workbench, gallery, inspector, themes, color editor, import/export, `agy` settings bridge for `statusLine` + `title`, safe config recovery, CLI flags/subcommands, title preview/editor)
- **v2 Deferred (with explicit extension seams in v1 interfaces):**
  - `B2` (Token Speed), `B3` (Compaction Counter), `B4a` (Cache Hit Rate), `B4b` (Prompt Cache Timer — evaluate applicability), `B5` (Cost Rate)
  - `C4` (Git PR & CI Status background network polling)
  - `D4` (Custom Command execution + TTL cache + import safety confirmation)
  - `E4` (Gradient colors), `E8` (Powerline mode + column alignment)
- **Dropped:**
  - `C5` (Jujutsu), `C6` (Mercurial), and Claude-Code-specific OAuth/Keychain/status API scraping.

### Decision 4: Live Visual Workbench TUI (with Mouse Support)
- **Choice:** Replace `ccstatusline`'s nested menu tree with a persistent split-pane workbench:
  - Top bar: live Window Title preview + tab strip (`Status Line`, `Window Title`, `Themes`, `Host: agy`) + Mock State switcher.
  - Main left pane: numbered multi-column Widget Gallery where every entry shows both its title and live rendered preview underneath (`1. Status / * READY`, `10. Context Window / [====      ] 30%`).
  - Main right pane: live Property Inspector driven by Round 5's widget option schema, showing instant preview updates and `+ Add to Line N` / `Apply` / `Remove`.
  - Bottom bar: full-width live Status Line preview rendered by Round 6 with clickable widget spans for direct selection and reordering.
  - Full mouse support (click, scroll, hover, drag/reorder) alongside keyboard parity.
- **Rationale:** Dramatically reduces configuration friction and directly aligns Round 5 (option schemas + mock providers) and Round 6 (span hit-testing) to support the TUI cleanly without ad-hoc coupling.

### Decision 5: 3-Tier OpenSpec Planning Cascade
- **Choice:** Structure all planning as:
  1. Root architecture change (`agy-statusline-architecture`)
  2. Eight Round Investigation changes (`round-1-*` .. `round-8-*`)
  3. Atomic implementation changes generated by each round, strictly named `round-<round-number>-phase-<number>-<phase-title>`
- **Rationale:** Keeps every implementation OpenSpec small, reviewable, and independently executable while maintaining traceability back to the parent round and master architecture.

## Risks / Trade-offs

- **Unified binary cold-start vs. rich TUI framework** -> Mitigated by placing stack selection and cold-start benchmarking in Round 1 before any code design; native compiled stacks (e.g., Go + Bubble Tea or Rust + Ratatui) or lazy-loaded runtimes will be scored explicitly against a `<20ms` piped target.
- **Over-engineering v2 extension seams** -> Mitigated by limiting v2 seams to small interface boundaries (collector interface in Round 3, widget registry entry in Round 5, render pass hook in Round 6, optional schema fields in Round 2) rather than speculative dead code.
- **Mouse tracking & terminal compatibility** -> Mitigated in Round 1 and Round 8 by requiring full keyboard parity alongside SGR mouse support and graceful narrow-terminal layouts.
- **Antigravity CLI payload evolution** -> Mitigated in Round 3 by tolerant JSON decoding (ignoring unknown fields, safely defaulting null/omitted fields) and maintaining a versioned fixture corpus in Round 1.

## Open Questions

- **Implementation Stack (Deferred to Round 1):** Choice of language, TUI library (mouse + split-pane ergonomics), grapheme-width library, and packaging/release pipeline.
