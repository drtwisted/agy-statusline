# Tasks

## 1. Wave Investigation Handoff Scaffolding

- [x] 1.1 Scaffold all 8 Wave Investigation OpenSpec changes (`wave-1-runtime-packaging-harness` through `wave-8-interactive-workbench-tui`) with handoff `proposal.md` documents and verify all 9 changes appear cleanly in `openspec list --json`

## 2. Wave Investigations and Phase Decomposition

- [x] 2.1 Complete investigation (`specs/`, `design.md`, `tasks.md`) for `wave-1-runtime-packaging-harness` (resolving stack selection, cold-start budget, packaging, and payload replay harness) and scaffold its atomic `wave-1-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate wave-1-runtime-packaging-harness` and `openspec list --json`
- [x] 2.2 Complete investigation for `wave-2-configuration-system` (schema, migrations, safe recovery `F8`, presets `F4`, import/export `F6`, v2 schema slots) and scaffold its `wave-2-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate wave-2-configuration-system`
- [x] 2.3 Complete investigation for `wave-3-data-ingestion-and-cache` (`stdin` adapter, `B1` line-1 peek, Git `C1`–`C3`, `D5` memory, disk TTL cache, v2 collector hooks) and scaffold its `wave-3-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate wave-3-data-ingestion-and-cache`
- [x] 2.4 Complete investigation for `wave-4-host-integration-bridge` (atomic `statusLine` + `title` management in `~/.gemini/antigravity-cli/settings.json`) and scaffold its `wave-4-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate wave-4-host-integration-bridge`
- [x] 2.5 Complete investigation for `wave-5-widget-system` (widget contract, option metadata, mock state scenarios, `E7` hide rules, v1 catalog `A1`–`A13`/`B1`/`C1`–`C3`/`D1`–`D3`/`D5`) and scaffold its `wave-5-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate wave-5-widget-system`
- [x] 2.6 Complete investigation for `wave-6-layout-and-rendering-engine` (multi-line ANSI engine, live `terminal_width` truncation, `--title` plain-text renderer, TUI hit-test spans, v2 hooks `E4`/`E8`) and scaffold its `wave-6-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate wave-6-layout-and-rendering-engine`
- [x] 2.7 Complete investigation for `wave-7-cli-entrypoint-and-modes` (unified mode routing, CLI flags/subcommands `F9`, zero-crash circuit-breaker safeguard) and scaffold its `wave-7-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate wave-7-cli-entrypoint-and-modes`
- [x] 2.8 Complete investigation for `wave-8-interactive-workbench-tui` (mouse-first split-pane gallery + live inspector + bottom status bar + top title preview + themes/host/import-export) and scaffold its `wave-8-phase-<number>-<phase-title>` OpenSpec changes; verify with `openspec validate wave-8-interactive-workbench-tui`

## Workflow follow-up

- Execute each generated `wave-<wave-number>-phase-<number>-<phase-title>` OpenSpec change in dependency order via `/openspec-apply-change` and archive completed changes via `/openspec-archive-change`.
- Archive `agy-statusline-architecture` once all 8 wave investigations have been completed and synced into durable specs.
