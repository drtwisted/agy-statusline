# Design

## Context

See `proposal.md` and parent design `openspec/changes/wave-7-cli-entrypoint-and-modes/design.md`.

Phase 1 delivered the unified `Cli`, `CliEnv`, `ExecutionMode`, and live piped rendering pipeline in `src/cli/{mod.rs,piped.rs}`. Phase 2 attaches the stateful utility subcommands (`install`, `uninstall`, `export`, `import`) directly onto `Cli` and delegates all host-hook mutations and portable config transfer to Waves 4 and 2 respectively.

## Goals / Non-Goals

**Goals:**
- Extend `Cli` in `src/cli/mod.rs` with `#[command(subcommand)] pub command: Option<Command>` covering `Install`, `Uninstall`, `Export`, and `Import` (ready for Phase 3 to add `Preview` and `Doctor`).
- Extend `CliEnv` to capture `AGY_SETTINGS_PATH` and `current_exe: Option<PathBuf>` (with builder `.with_current_exe(...)` and helper `.to_command_env()`) so `host_cmd.rs` never reads process globals directly.
- Implement `src/cli/host_cmd.rs` wrapping Wave 4's `resolve_host_settings_path_with_env`, `displaced_hooks_sidecar_path`, `format_hook_command`, `install_hook`, and `uninstall_hook`.
- Implement `src/cli/transfer_cmd.rs` wrapping Wave 2's `load_config`, `save_config`, `export_portable`, and `import_config`.
- Ensure subcommand flag/argument parse failures under non-TTY `stdin` exit `2` with `stderr` diagnostics, while preserving circuit-breaker exit `0` for non-subcommand piped parse errors.

**Non-Goals:**
- Implementing `preview` or `doctor` (deferred to Phase 3).
- Adding new crate dependencies (`Cargo.toml` and `Cargo.lock` remain untouched).

## Decisions

### Decision 1: `Command` Enum & Subcommand Precedence in `src/cli/mod.rs`
- **Choice:**
  - Add `#[command(subcommand)] pub command: Option<Command>` to `Cli`, where `Command` initially exposes:
    - `Install(InstallArgs)`
    - `Uninstall(UninstallArgs)`
    - `Export(ExportArgs)`
    - `Import(ImportArgs)`
  - Update `resolve_mode` to pass `cli.command.is_some()` into `resolve_mode_with_subcommand`.
  - Update `run_with_panic_guard`: detect whether a recognized subcommand token is present (`install`, `uninstall`, `export`, `import`; helper `args_have_known_subcommand`) so the silent panic hook is ONLY installed for non-subcommand piped invocations, and `parse_and_route_cli` returns `ExitCode::from(2)` with `stderr` output whenever a recognized subcommand fails `clap` parsing even if `stdin` is non-TTY.
  - Note on `args_have_known_subcommand`: scan past argv[0] skipping global flags (`--config <val>`, `--config=<val>`, `--title`) so `agy-statusline --config foo.json install --bad` is accurately recognized as a subcommand invocation!
- **Rationale:** Guarantees CI/script invocations with redirected `/dev/null` stdin receive real non-zero exit codes on CLI typos, while broken `agy` piped invocations without a subcommand still exit `0` to protect Antigravity's 30-failure circuit breaker.

### Decision 2: `install` and `uninstall` CLI Design (`src/cli/host_cmd.rs`)
- **Choice:**
  - `InstallArgs`:
    - `--status-line` (`bool`), `--title` (`bool`), `--all` (`bool`): target hooks resolved as `[StatusLine, Title]` if `--all` or both flags set; `[Title]` if only `--title`; otherwise `[StatusLine]` (default).
    - `--padding <u32>` (`Option<u32>`), `--stack-with-default` (`Option<Option<bool>>` or `--stack-with-default` bool flag — wait: use `--stack-with-default` as a `bool` flag with `Option<bool>` or explicit `#[arg(long)] pub stack_with_default: bool` + `#[arg(long)] pub padding: Option<u32>` + `#[arg(long)] pub disabled: bool`; when NONE of `--padding`, `--stack-with-default`, `--disabled` is specified, pass `status_line_options: None` so updating an already-installed `statusLine` preserves existing `enabled`/`padding`/`stack_with_default` per Wave 4's `InstallHookRequest` contract! When any of those is specified, construct `StatusLineOptions { enabled: !args.disabled, padding: args.padding.unwrap_or(0), stack_with_default: args.stack_with_default }` — or even better, inspect existing installed hook first so specifying `--padding 1` doesn't accidentally wipe an existing `stack_with_default: true`! And for `title`, pass `title_options: args.disabled.then_some(TitleOptions { enabled: false })` or `None` when not disabled).
    - `--command-strategy <auto|bare|absolute>` (`CliCommandStrategy` `ValueEnum`, default `Auto`). For `Absolute`, resolve `env.current_exe` (returning a clear error if unavailable).
    - `--forward-config` (`bool`): when set, resolves the active config path via `env.resolve_config_path(cli_config)` (or requires `--config`/resolved path) and passes `config_path: Some(path)` to `CommandFormatOptions`.
    - `--force` (`bool`): passes `force: args.force` to `InstallHookRequest`.
    - `--agy-settings <path>` (`Option<PathBuf>`): passed to `resolve_host_settings_path_with_env`.
  - `UninstallArgs`:
    - `--status-line`, `--title`, `--all` (same target selection rule; default `[StatusLine]`).
    - `--force` (`bool`), `--restore-previous` (`bool`), `--agy-settings <path>` (`Option<PathBuf>`).
  - Output & exit codes:
    - Print clear human-readable lines to `stdout` reporting each target hook (`installed`, `updated`, `unchanged`, `uninstalled`, `restored from sidecar`), backup path if written, and resolved `settings.json` path.
    - On conflict (`HookError::ExternalHookConflict` / `MalformedHookConflict`), print the error plus explicit hint to re-run with `--force` to `stderr` and return `ExitCode::from(1)`.
    - Note on atomicity when `--all` targets both hooks: validate command formatting for all targets before mutating disk so partial failures are minimized.
- **Rationale:** Matches Wave 4's `InstallHookRequest` / `UninstallHookRequest` / `CommandFormatOptions` contracts 1:1 with zero duplicated host logic.

### Decision 3: `export` and `import` CLI Design (`src/cli/transfer_cmd.rs`)
- **Choice:**
  - `ExportArgs`:
    - `--output <path>` / `-o <path>` (`Option<PathBuf>`): when omitted, write exported JSON to `stdout`; when provided, write to `<path>` (creating parent directories if needed).
    - Loads config via `env.resolve_config_path(cli_config)` + `load_config(&path)`. If `load_result.status` is `ConfigStatus::Degraded(diag)`, print diagnostic to `stderr` and return `ExitCode::from(1)` (never silently export defaults when the user's file is broken!). `Healthy`, `DefaultNewFile`, and `Migrated` export cleanly via `export_portable(&load_result.config)`.
  - `ImportArgs`:
    - `source: PathBuf` (positional `<PATH>`, where `"-"` reads from injected `stdin`).
    - `--merge` (`bool`): selects `ImportMode::Merge` (RFC 7396); default is `ImportMode::Replace`.
    - `--allow-custom-commands` (`bool`): required if `import_result.safety_warnings` is non-empty.
    - `--overwrite-corrupt` (`bool`): forwarded to `SaveOptions { allow_overwrite_corrupt }`.
    - Flow:
      1. Read source JSON text from `stdin` (when `source == "-"`, bounded safely at e.g. 4 MiB or `read_to_string`) or `fs::read_to_string(&source)`.
      2. Resolve target config path via `env.resolve_config_path(cli_config)`.
      3. Load current config when `--merge` is active (if degraded and not `--overwrite-corrupt`, abort with exit `1` and advise `--overwrite-corrupt`; if degraded with `--overwrite-corrupt`, merge onto `Config::default()`). For `Replace`, pass `&Config::default()` as base since Replace discards base fields.
      4. Call `import_config(&raw_json, &base_config, mode)`.
      5. If `!result.safety_warnings.is_empty() && !args.allow_custom_commands`: print every warning (`location`, `widget_type`, `summary`) + hint to pass `--allow-custom-commands` to `stderr`, do NOT save, and exit `1`.
      6. Call `save_config(&config_path, &result.config, SaveOptions { allow_overwrite_corrupt: args.overwrite_corrupt })`. On `SaveError::OverwriteConfirmationRequired(diag)`, print diagnostic + hint to pass `--overwrite-corrupt` to `stderr` and exit `1`.
      7. Print concise confirmation to `stdout` (mode, target path, optional `.corrupt.*.bak` backup path, optional migration notice) and exit `0`.
- **Rationale:** Reuses Wave 2's exact safety boundaries without bypassing overwrite protection or v2 `custom_command` warnings.

## Risks / Trade-offs

- **Existing Phase 1 unit tests constructing `Cli { config, title }` directly** -> Adding `command: Option<Command>` to `Cli` requires updating struct literals in `src/cli/mod.rs` tests. Mitigation: update all `Cli` literals in `src/cli/mod.rs` tests and add comprehensive new subcommand routing tests.
- **Preserving `statusLine` fields on partial `install` update** -> If `statusLine` is already installed with `stack_with_default: true` and the user runs `install --padding 2`, inspecting the existing `InstalledHook` lets us preserve untouched fields instead of resetting them to defaults.
