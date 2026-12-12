# Design

## Context

See [proposal.md](proposal.md) and parent Wave 4 [design.md](../wave-4-host-integration-bridge/design.md) (Decisions 5 & 6).

Phases 1 and 2 implemented `src/host/{paths.rs,io.rs,sidecar.rs,command.rs,hooks.rs}`. Phase 3 adds the read-only host diagnostic engine (`src/host/doctor.rs`), finalizes `src/host/mod.rs` exports for Wave 7 (`agy-statusline doctor` / `install` / `uninstall`) and Wave 8 (`Host: agy` TUI tab), and lands cross-cutting integration tests in `tests/host_integration.rs`.

## Goals / Non-Goals

**Goals:**
- Provide one authoritative read-only `diagnose_host(settings_path, sidecar_path, env: &CommandEnv) -> HostReport` API that never mutates disk and never panics.
- Emit structured `HostDiagnostic` entries with stable diagnostic codes, `DiagnosticSeverity::{Ok, Warn, Error}`, optional `HookKind`, human-readable messages, and concrete remediation hints (including Antigravity CLI's 30-consecutive-failure session circuit breaker guidance).
- Verify command executability deterministically against injectable `CommandEnv` (`PATH`, `is_windows`) and real filesystem checks (including Unix execute bits under `#[cfg(unix)]`).
- Exercise the complete Wave 4 bridge end-to-end via integration tests in `tests/host_integration.rs`.

**Non-Goals:**
- Formatting terminal/CLI output tables or ANSI colors for `agy-statusline doctor` (Wave 7).
- Rendering TUI panels for `Host: agy` (Wave 8).
- Spawning or executing the configured hook command itself during `doctor` (we verify filesystem/PATH executability statically so `doctor` stays fast, side-effect-free, and safe against untrusted external commands).

## Decisions

### Decision 1: Structured `HostReport` & `HostDiagnostic` Model (`src/host/doctor.rs`)
- **Choice:**
  - `DiagnosticSeverity`: `Ok`, `Warn`, `Error` (ordered `Ok < Warn < Error` so `overall_severity()` returns the maximum severity across diagnostics).
  - `HostDiagnostic { severity: DiagnosticSeverity, code: &'static str, hook: Option<HookKind>, message: String, remediation: Option<String> }` with stable snake-case/dot-free codes (e.g., `settings.missing`, `settings.symlink_cycle`, `settings.invalid_json`, `settings.root_not_object`, `settings.io_error`, `settings.read_only`, `settings.ok`, `sidecar.invalid`, `sidecar.displaced_available`, `hook.not_installed`, `hook.installed`, `hook.disabled`, `hook.external`, `hook.boolean_misconfiguration`, `hook.invalid_shape`, `hook.invalid_padding`, `hook.invalid_stack_with_default`, `hook.command_ok`, `hook.command_missing_token`, `hook.command_not_found`, `hook.command_not_executable`, `hook.circuit_breaker_hint`).
  - `HostReport { settings_path: PathBuf, resolved_settings_path: Option<PathBuf>, settings_exists: bool, status_line: Option<HookInspection>, title: Option<HookInspection>, diagnostics: Vec<HostDiagnostic> }` with `has_errors()`, `has_warnings()`, and `overall_severity()` helper methods.
- **Rationale:** Stable diagnostic codes let Wave 7 CLI (`--json` or human summary), Wave 8 TUI badges, and unit/integration tests match specific findings without brittle string matching.
- **Alternatives Considered:** Returning plain `Vec<String>` warnings (hard to group by severity/hook in the TUI and brittle to test).

### Decision 2: Non-Destructive Settings & Sidecar Inspection Order
- **Choice:**
  1. Inspect sidecar (`load_displaced_hooks(sidecar_path)`): if `Ok(store)`, record availability per hook (`statusLine`/`title`); if `Err(err)`, emit `Warn` (`sidecar.invalid`) and continue inspecting `settings.json` (sidecar problems never mask settings diagnostics).
  2. Resolve `settings_path` symlink chain via `resolve_symlink_target`: on `SymlinkCycle` or I/O error, emit `Error` (`settings.symlink_cycle` / `settings.io_error`) and return early.
  3. Load `settings.json` via `load_settings_document`:
     - `ParseError` → emit `Error` (`settings.invalid_json`) with remediation (fix JSON manually; bridge will not overwrite corrupt files) and return early.
     - `RootNotObject` → emit `Error` (`settings.root_not_object`) and return early.
     - `Io` → emit `Error` (`settings.io_error`) and return early.
     - `!doc.exists` → emit `Warn` (`settings.missing`, remediation suggesting `agy-statusline install`) and populate `status_line`/`title` as `NotInstalled`.
     - `doc.exists` → check `fs::metadata(&resolved)` for read-only permissions (`permissions().readonly()`) emitting `Warn` (`settings.read_only`) if read-only, plus `Ok` (`settings.ok`) otherwise.
  4. For each hook (`HookKind::StatusLine`, `HookKind::Title`):
     - Classify via `classify_hook_value`, build `HookInspection`, and emit shape/ownership/enabled diagnostics.
     - Inspect raw JSON value specifically for boolean misconfiguration (`Value::Bool(_)`) to emit `hook.boolean_misconfiguration` with explicit explanation that Antigravity CLI ignores boolean values.
     - For `StatusLine` object values, inspect raw `padding` (must be non-negative integer fitting `u32`, if present) and `stack_with_default` (must be boolean, if present) to emit specific `hook.invalid_padding` / `hook.invalid_stack_with_default` errors.
     - For any hook with a configured non-empty `command` string (owned, external, or command-bearing object), verify executability (Decision 3).
     - If any `Error` diagnostic was emitted for that hook (misconfiguration or unresolvable/non-executable binary), emit a `Warn` `hook.circuit_breaker_hint` explaining that Antigravity CLI disables the hook for the session after 30 consecutive non-zero exits and restarting `agy` resets the circuit breaker.
     - If a displaced snapshot exists in the sidecar for that hook, emit an `Ok` `sidecar.displaced_available` note pointing to `--restore-previous`.
- **Rationale:** Ensures `diagnose_host` always surfaces maximum actionable information in one pass without panicking or mutating disk.
- **Alternatives Considered:** Stopping on the first hook error (hides sibling hook issues from `doctor`).

### Decision 3: Static Command Executability Check (`CommandEnv`)
- **Choice:**
  - Parse the leading executable token using Phase 2's `parse_leading_executable_token(command)`.
  - If the token contains a path separator (`/` or `\`) or is absolute: inspect that path directly on disk (must exist, be a file, and on Unix have at least one execute bit `mode & 0o111 != 0`).
  - Otherwise (bare binary name like `agy-statusline` or `node`): search `env.path_env` via `std::env::split_paths` (checking `<dir>/<token>` and, when `env.is_windows` and token lacks an extension, `.exe`/`.cmd`/`.bat` suffixes).
  - Distinguish `hook.command_not_found` (missing on disk / `PATH`) from `hook.command_not_executable` (file exists on Unix without execute permissions or is a directory) with targeted remediation (`chmod +x` vs install / update `PATH`).
- **Rationale:** Safe (never spawns arbitrary user commands), fast, cross-platform, and 100% deterministic in tests via `CommandEnv`.
- **Alternatives Considered:** Spawning `<command> --version` (unsafe for arbitrary external hooks and slow).

## Risks / Trade-offs

- **Windows `PATHEXT` variations** → Handle common executable suffixes (`.exe`, `.cmd`, `.bat`, `.com`) when `env.is_windows` is true and the bare token has no extension, covering standard Antigravity/Windows installs without over-complicating shell emulation.
- **Relative command paths like `./my-status.sh`** → Resolve relative paths against current working directory for existence checks, and emit a `Warn` or clear message if missing since `agy` invokes hooks from varying session `cwd`s.
