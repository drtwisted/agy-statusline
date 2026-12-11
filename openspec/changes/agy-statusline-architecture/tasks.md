# Tasks

## 1. Round Investigation Handoff Scaffolding

- [x] 1.1 Scaffold all 8 Round Investigation OpenSpec changes (`round-1-runtime-packaging-harness` through `round-8-interactive-workbench-tui`) with handoff `proposal.md` documents and verify all 9 changes appear cleanly in `openspec list --json`

## 2. Round Investigations and Phase Decomposition

- [x] 2.1 Complete investigation (`specs/`, `design.md`, `tasks.md`) for `round-1-runtime-packaging-harness` (resolving stack selection, cold-start budget, packaging, and payload replay harness) and scaffold its atomic `round-1-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate round-1-runtime-packaging-harness` and `openspec list --json`
- [ ] 2.2 Complete investigation for `round-2-configuration-system` (schema, migrations, safe recovery `F8`, presets `F4`, import/export `F6`, v2 schema slots) and scaffold its `round-2-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate round-2-configuration-system`
- [ ] 2.3 Complete investigation for `round-3-data-ingestion-and-cache` (`stdin` adapter, `B1` line-1 peek, Git `C1`–`C3`, `D5` memory, disk TTL cache, v2 collector hooks) and scaffold its `round-3-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate round-3-data-ingestion-and-cache`
- [ ] 2.4 Complete investigation for `round-4-host-integration-bridge` (atomic `statusLine` + `title` management in `~/.gemini/antigravity-cli/settings.json`) and scaffold its `round-4-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate round-4-host-integration-bridge`
- [ ] 2.5 Complete investigation for `round-5-widget-system` (widget contract, option metadata, mock state scenarios, `E7` hide rules, v1 catalog `A1`–`A13`/`B1`/`C1`–`C3`/`D1`–`D3`/`D5`) and scaffold its `round-5-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate round-5-widget-system`
- [ ] 2.6 Complete investigation for `round-6-layout-and-rendering-engine` (multi-line ANSI engine, live `terminal_width` truncation, `--title` plain-text renderer, TUI hit-test spans, v2 hooks `E4`/`E8`) and scaffold its `round-6-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate round-6-layout-and-rendering-engine`
- [ ] 2.7 Complete investigation for `round-7-cli-entrypoint-and-modes` (unified mode routing, CLI flags/subcommands `F9`, zero-crash circuit-breaker safeguard) and scaffold its `round-7-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate round-7-cli-entrypoint-and-modes`
- [ ] 2.8 Complete investigation for `round-8-interactive-workbench-tui` (mouse-first split-pane gallery + live inspector + bottom status bar + top title preview + themes/host/import-export) and scaffold its `round-8-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate round-8-interactive-workbench-tui`

## Workflow follow-up

- Execute each generated `round-<round-number>-phase-<number>-<phase-title>` OpenSpec change in dependency order via `/openspec-apply-change` and archive completed changes via `/openspec-archive-change`.
- Archive `agy-statusline-architecture` once all 8 round investigations have been completed and synced into durable specs.
