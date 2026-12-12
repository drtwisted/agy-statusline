# Design

## Context

See `proposal.md` and parent design `openspec/changes/wave-7-cli-entrypoint-and-modes/design.md`.

Phases 1 and 2 delivered the core CLI router, live piped rendering with circuit-breaker safeguards, and `install`/`uninstall`/`export`/`import`. Phase 3 completes Wave 7 by adding the read-only `preview` and `doctor` subcommands, wiring them into `src/cli/mod.rs`, adding a comprehensive end-to-end binary CLI test suite (`tests/cli_e2e.rs`), and validating `<20ms` p95 warm cold-start latency via `scripts/bench-cold-start.sh`.

## Goals / Non-Goals

**Goals:**
- Implement `src/cli/preview.rs` reusing `MockScenario`, `PresetCatalog`, `ingest_from_bytes`, and `RenderEngine::with_builtins()` strictly read-only.
- Implement `src/cli/doctor.rs` performing strictly read-only diagnostics across `Host`, `Config`, `Environment`, and `Render Timing` in human `[OK]/[WARN]/[ERR]` and `--json` formats.
- Register `Preview` and `Doctor` in `src/cli/mod.rs` (`Command` enum and `args_have_known_subcommand`).
- Add `tests/cli_e2e.rs` verifying the full unified binary end-to-end and run `scripts/bench-cold-start.sh` against the release binary to verify `<20ms` p95 warm latency.

**Non-Goals:**
- Implementing Wave 8's Ratatui interactive workbench UI.
- Adding any new third-party dependencies (`Cargo.toml` and `Cargo.lock` remain untouched).

## Decisions

### Decision 1: Read-Only Config Inspection Helper Shared by `doctor` and `preview`
- **Choice:** Implement a strictly read-only config inspector (`inspect_config_read_only(path: &Path)`) that:
  1. Checks symlink resolution (`resolve_symlink_target` or `fs::metadata`) without creating parent directories or files.
  2. If the file does not exist -> returns `ReadOnlyConfigStatus::DefaultNewFile` with `Config::default()`.
  3. Reads bytes, parses `serde_json::Value`, runs `migrate_raw_value` purely in memory (NEVER writing `.bak` or migrated files!), deserializes `Config`, and calls `config.validate()`.
  4. Distinguishes `Healthy` (`schemaVersion == 1`), `LegacyNeedsMigration { from_version }` (migrated in memory, disk untouched), and `Degraded { kind, message }` (I/O, JSON parse, unsupported future version, or schema validation error).
- **Rationale:** Wave 2's `load_config` intentionally persists v0->v1 migrations on disk; using an in-memory read-only inspector guarantees `doctor` and `preview` NEVER mutate or create files even when inspecting legacy v0 configs.

### Decision 2: `preview` Subcommand Contract (`src/cli/preview.rs`)
- **Choice:**
  - `PreviewArgs` with `clap::ArgGroup` (`input_source`, `multiple = false`, `required = false`):
    - `--scenario <NAME>` (`Option<String>`, group `"input_source"`): parsed via `MockScenario::from_str` (`idle`, `working`, `tool_confirm`, `high_context`, `error`); defaults to `MockScenario::Working` when none of `--scenario`, `--payload`, `--stdin` is passed.
    - `--payload <PATH>` (`Option<PathBuf>`, group `"input_source"`): reads JSON file and runs `ingest_from_bytes` with `RenderTarget::StatusLine` or `RenderTarget::Title`.
    - `--stdin` (`bool`, group `"input_source"`): reads bounded JSON from `stdin` (4 MiB cap) and runs `ingest_from_bytes`.
    - `--width <COLS>` (`Option<usize>`): sets `RenderOptions::terminal_width_override`.
    - `--title` (`bool`): renders single-line plain-text window title instead of multi-line status line.
    - `--preset <ID>` (`Option<String>`): scans `list_presets(Some(&presets_dir_for_config(&config_path)))`, looks up `catalog.get(id)` (on miss, prints available preset IDs to `stderr` and exits `1`), and applies via `apply_preset(&config, preset, PresetApplyOptions { scope: PresetApplyScope::LayoutAndVisual, include_title: args.title })`.
    - `--plain` (`bool`): for status line mode emits `rendered.to_plain_string()` (zero ANSI/OSC 8 sequences); for `--title` output is already plain text.
  - When the active config is degraded and no `--preset` override replaces it, print a non-fatal warning on `stderr` and still render using in-memory defaults (or prepend `[!CFG]` in statusLine mode just like live mode? Actually, in `preview`, surfacing `[!CFG]` on statusLine when active config is degraded AND printing the diagnostic note on `stderr` gives immediate visibility without failing preview; if `--preset` is passed on a degraded config, apply the preset cleanly onto `Config::default()`).
- **Rationale:** Directly aligns with Wave 2 presets, Wave 5 `MockScenario`, and Wave 6 `RenderEngine` while remaining 100% side-effect-free.

### Decision 3: `doctor` Subcommand Sections, Checks & JSON Schema (`src/cli/doctor.rs`)
- **Choice:**
  - `DoctorArgs`: `--json` (`bool`), `--agy-settings <PATH>` (`Option<PathBuf>`).
  - Structured report serialized identically for human formatting and `--json`:
    - `overall_severity`: `"ok" | "warn" | "error"`
    - `timing_ms`: `f64` (measured render latency in milliseconds)
    - `sections`: ordered array of 4 sections (`host`, `config`, `environment`, `render_timing`), each carrying `{ id, title, severity, checks: [{ severity, code, hook?, message, remediation? }] }`
    - Top-level flat `diagnostics` list (for easy JSON filtering across all sections) plus optional `host_settings_path` and `config_path` metadata.
  - Section details:
    1. **`host` (`Host — Antigravity CLI`)**: resolves `settings_path` (`env.resolve_host_settings_path`) and `sidecar_path` (`displaced_hooks_sidecar_path`), calls `diagnose_host(&settings_path, &sidecar_path, &env.to_command_env())`, and maps every `HostDiagnostic` verbatim (preserving `severity`, `code`, `hook`, `message`, and `remediation`—including `"statusLine": true` `hook.boolean_misconfiguration`, broken/non-executable binaries, and `hook.circuit_breaker_hint`).
    2. **`config` (`Config — agy-statusline`)**: resolves config path via `env.resolve_config_path`, runs `inspect_config_read_only`:
       - `Healthy` -> `Ok` (`config.ok`)
       - `DefaultNewFile` -> `Ok` (`config.default_new_file`)
       - `LegacyNeedsMigration { from_version }` -> `Warn` (`config.legacy_schema`, remediation to upgrade without mutating disk)
       - `Degraded` -> `Error` (`config.degraded`, remediation noting Safe Config Recovery leaves file intact and how to repair or `import --overwrite-corrupt`)
    3. **`environment` (`Environment & Tools`)**:
       - Probes `git --version` via `run_command_with_timeout` (400ms timeout, using injectable `git_program` or `"git"` resolved via `env.get_env_os("PATH")`): `Ok` (`env.git_ok`) with parsed version line, or `Warn` (`env.git_missing`) if unavailable (non-fatal since non-Git users still work).
       - Inspects resolved cache directory (`env.resolve_cache_dir()`) strictly read-only: checks whether directory (or nearest existing ancestor) exists and is not read-only (`Ok` `env.cache_dir_ok`, or `Warn` `env.cache_dir_unwritable`). Never creates directories or temp files!
       - Reports effective color level resolved from `NO_COLOR`/`COLORTERM`/`TERM` (`Ok` `env.color_level`).
    4. **`render_timing` (`Render Timing`)**:
       - Measures a real `RenderEngine::with_builtins().render_status_line` + `render_title` pass over `MockScenario::Working.build_context()` using the resolved config and `env.to_render_options()`.
       - Classifies elapsed milliseconds: `<= 20.0ms` -> `Ok` (`timing.ok`), `<= 300.0ms` -> `Warn` (`timing.elevated`), `> 300.0ms` -> `Error` (`timing.exceeds_cadence`).
  - Exit code: `ExitCode::SUCCESS` (`0`) if `overall_severity != Error`; `ExitCode::from(1)` if any finding has `Error` severity.
- **Rationale:** Strictly read-only across all 4 sections, zero duplicated host diagnostic logic, clean human `[OK]`/`[WARN]`/`[ERR]` display, and machine-readable `--json` output for scripts/CI.

### Decision 4: Full Binary E2E Suite & Cold-Start Benchmark Gate
- **Choice:**
  - Add `tests/cli_e2e.rs` exercising the compiled binary across:
    - Piped `statusLine` and `--title` with custom `--config` and degraded `[!CFG]` recovery
    - `preview` across `--scenario`, `--payload`, `--stdin`, `--preset`, `--width`, `--title`, `--plain`, and conflicting/unknown flags
    - `doctor` human + `--json` across healthy host, `"statusLine": true` boolean misconfiguration (verifying exit `1` + circuit-breaker hint + disk untouched), broken command path (exit `1`), disabled sibling hook (`Warn` -> exit `0`), legacy v0 config (verifying disk untouched + `Warn` -> exit `0`), and corrupt config (exit `1`)
    - Full lifecycle smoke (`install --all` -> `doctor` exit `0` -> `export` -> `import --merge` -> `preview` -> `uninstall --all`)
    - Subcommand argument error exit `2` under `/dev/null` stdin vs non-subcommand piped invalid flag exit `0`
  - Run `scripts/bench-cold-start.sh` against the release binary to verify `<20ms` p95 across all 4 benchmark scenarios (`statusLine/idle`, `statusLine/working`, `title/idle`, `title/working`).
- **Rationale:** Proves Wave 7 works seamlessly end-to-end and fulfills Wave 1's `<20ms` p95 cold-start SLA with live rendering wired in.

## Risks / Trade-offs

- **Environment `PATH` isolation for `git` probe in `doctor` unit tests** -> Passing `PATH` from `CliEnv` into `Command::new("git").env("PATH", ...)` (or resolving `git` via `CliEnv`'s `PATH`) ensures unit tests can deterministically test both `git` present and `git` absent without touching process globals.
- **Cold-start benchmark variance under heavy CPU load** -> `scripts/bench-cold-start.sh` runs 5 warmup + 50 measured runs per scenario using the release build; release LTO + zero async runtime keeps p95 well under 10ms on modern macOS/Linux hosts.
