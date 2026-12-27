# Design

## Context

See `proposal.md` and `openspec/changes/epic-6-element-shapes-wave-2-cap-presets-and-cli/design.md`. Phase 1 delivered the 17-recipe catalog (`src/config/cap_shapes.rs`) and Phase 2 refactored built-in presets onto `palette.surface` / `CapJoinMode::Chained`. Phase 3 exposes the top-level `agy-statusline caps` CLI subcommand in `src/cli/caps_cmd.rs` and wires it into `src/cli/mod.rs`.

## Goals / Non-Goals

**Goals:**
- Implement `src/cli/caps_cmd.rs` (`CapsArgs`, `CapsSubcommand`, `CapsuleFillArg`, `CapJoinArg`, `CenterModeArg`, `run_caps`) covering `list`, `show`, `apply`, `set`, and `clear`.
- Wire `pub mod caps_cmd;` and `Command::Caps(CapsArgs)` into `src/cli/mod.rs` (including `"caps"` in `args_have_known_subcommand` so invalid flags under non-TTY `stdin` exit `2`).
- Keep `caps show` strictly read-only via `inspect_config_read_only` (zero filesystem writes even when no config exists yet; returns exit `1` with diagnostic on `stderr` if active config is degraded/corrupt).
- Protect corrupt target config files on mutating commands (`apply`, `set`, `clear`) by loading via `load_config` / checking `ConfigStatus::RecoveredFromCorrupt` vs `inspect_config_read_only` before persisting via `save_config` with `SaveOptions::default()` (never overwriting a corrupt file silently; preserving `_local` metadata and palette/colors!).
- Cover all 5 subcommands, `--json`, `--keep-spacing`, `--single` standalone vs chained, `_local` preservation, corrupt-config protection, non-TTY exit-code-`2` errors, and `caps apply` -> `preview` rendering in unit and E2E tests.

**Non-Goals:**
- TUI Settings Cap Style picker or Symbol Picker changes (Wave 3).

## Decisions

### Decision 1: Corrupt-config guard via `inspect_config_read_only` prior to atomic `save_config`
- **Choice**: Before mutating `settings.json` in `apply`, `set`, or `clear`, run `inspect_config_read_only(&config_path)`. If `status.is_degraded()`, write the diagnostic error to `stderr` and return `ExitCode::from(1)` without touching disk. Otherwise load via `load_config` (or use the inspected healthy/default/migrated `Config`), mutate `config.globals`, and persist via `save_config(&config_path, &config, SaveOptions::default())` (which preserves `_local` in `config.extra`).
- **Rationale**: Prevents `load_config`'s automatic recovery from silently overwriting a broken user file on `caps apply/set/clear`, matching `theme import --apply` and `export` safety contracts while cleanly supporting brand-new config files (`DefaultNewFile`).

### Decision 2: `--single <sym>` semantics in `caps set`
- **Choice**: Mark `--single` with `conflicts_with_all = ["start", "end"]` in `clap`. When `--single <sym>` is supplied:
  - Resolve effective `cap_join = args.join.map(Into::into).unwrap_or(config.globals.cap_join)`.
  - If `cap_join == CapJoinMode::Chained`, set `start_cap = None` and `end_cap = non_empty(sym)` (so `caps set --single "\u{e0b0}" --join chained` produces a clean chained Powerline bar with no unintended start cutout).
  - If `cap_join == CapJoinMode::Standalone`, set both `start_cap = non_empty(sym)` and `end_cap = non_empty(sym)` (producing an automatic single-symbol cutout ribbon/parallelogram!).
  - Require at least one of `--start`, `--end`, `--single`, `--fill`, `--join`, or `--center-mode` on `caps set` (exiting `1` with actionable error if none provided).
- **Rationale**: Makes both standalone single-symbol ribbons and chained Powerline strips effortless one-liners without ambiguous conflicting flags.

## Risks / Trade-offs

- **Empty string `""` passed to `--start ""` / `--end ""` / `--single ""`** → Mitigation: Treat empty string as clearing the corresponding global cap (`None`), so users can clear just one side (`caps set --start ""`) cleanly.
