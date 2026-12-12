# Design

## Context

See [proposal.md](proposal.md) and parent Wave 4 [design.md](../wave-4-host-integration-bridge/design.md) (Decisions 3, 4, 6).

Phase 1 delivered `src/host/{paths.rs,io.rs,sidecar.rs}`, providing injectable path resolution, symlink/permission-preserving atomic JSON object I/O with rotating backups, and `host-displaced-hooks.json` sidecar persistence. Phase 2 builds the command resolution, ownership classification, and hook lifecycle layer on top of those primitives in `src/host/{command.rs,hooks.rs}`.

## Goals / Non-Goals

**Goals:**
- Format `statusLine` and `title` commands cleanly across Unix/macOS (`sh -c`) and Windows (`cmd /c`) with injectable `PATH` / executable lookups for deterministic tests.
- Parse leading executable tokens accurately across quoted/unquoted command strings and classify `agy-statusline` ownership strictly by executable basename.
- Implement independent, strongly typed `inspect`, `install`, `configure`, `toggle`, and `uninstall` (including opt-in `restore_previous`) lifecycle APIs for `statusLine` and `title`.
- Enforce the conflict guard (auto-repair command-less invalid shapes; require `force: true` to displace external or command-bearing malformed hooks; refuse uninstalling external hooks unless `force: true`).

**Non-Goals:**
- Read-only `doctor` diagnostic reports and executable-on-disk verification checks for arbitrary commands (Phase 3).
- CLI subcommand parsing or TUI widgets (Waves 7 and 8).

## Decisions

### Decision 1: Cross-Platform Command Formatting & Quoting (`src/host/command.rs`)
- **Choice:**
  - Define `CommandStrategy`: `Auto`, `BareName`, `AbsolutePath(PathBuf)`, `Custom(String)`.
  - Define `CommandFormatOptions { strategy: CommandStrategy, config_path: Option<PathBuf> }` and injectable `CommandEnv { path_env: Option<OsString>, current_exe: Option<PathBuf>, is_windows: bool }` (plus `CommandEnv::from_process()`).
  - In `Auto` mode: check whether `agy-statusline` (or `agy-statusline.exe` on Windows) resolves on `path_env` using `std::env::split_paths` (checking file existence and, on Unix, executable permission bit). If found on `PATH`, emit bare `agy-statusline`; otherwise use `current_exe` (requiring an absolute, non-`~` path) formatted with shell quoting.
  - Quoting rules:
    - Unix/macOS (`sh -c`): leave safe unquoted characters `[A-Za-z0-9_./:@%+=,-]` unquoted; otherwise wrap in single quotes `'...'`, escaping embedded `'` as `'\''`.
    - Windows (`cmd /c`): leave safe unquoted characters `[A-Za-z0-9_./:\-]` unquoted; otherwise wrap in double quotes `"..."`, rejecting embedded control chars (`\r`, `\n`, `\0`) and escaping embedded `"` cleanly.
  - Reject unexpanded leading `~` (`~`, `~/...`, `~\...`) in `AbsolutePath` and `config_path`, and reject empty/whitespace-only `Custom` strings with `CommandFormatError`.
  - Append `--title` when `HookKind::Title`, and `--config <quoted-path>` when `config_path` is `Some`.
- **Rationale:** Deterministic across Unix and Windows without shelling out; matches `sh -c` and `cmd /c` parsing reliably; guarantees `Auto` stays clean for Homebrew/PATH installs and safe for off-PATH/dev installs.
- **Alternatives Considered:** Always quoting every path unconditionally (uglier `settings.json` for simple paths like `/usr/local/bin/agy-statusline`); spawning `which`/`where` subprocesses (slower and platform-inconsistent).

### Decision 2: Leading-Token Parser & Ownership Classification (`src/host/command.rs`)
- **Choice:**
  - `parse_leading_executable_token(command: &str) -> Option<String>` trims leading ASCII whitespace and extracts the first shell token, handling:
    - Single-quoted segments (`'...'`, including POSIX `'\''` adjacent concatenation)
    - Double-quoted segments (`"..."`, handling `\"` and `\\` on Unix while preserving Windows path backslashes when not escaping quotes)
    - Unquoted characters up to unquoted whitespace (handling `\ ` escapes when not a Windows path separator).
  - `is_agy_statusline_command(command: &str) -> bool` parses the leading token, extracts its final path segment across both `/` and `\` separators, lowercases for comparison on `.exe` suffix, and returns `true` iff the basename is `"agy-statusline"` or `"agy-statusline.exe"`.
- **Rationale:** Correctly classifies both Unix and Windows commands (even on cross-OS test runs), prevents false positives on wrapper commands (`node /path/agy-statusline-wrapper.js`), and will also be reused directly by Phase 3's `doctor` executability check!
- **Alternatives Considered:** Splitting on whitespace (breaks paths with spaces); substring check for `"agy-statusline"` (false positives).

### Decision 3: Hook State Taxonomy & Independent Lifecycle Operations (`src/host/hooks.rs`)
- **Choice:**
  - `HookKind` (`StatusLine`, `Title`) with `settings_key()` (`"statusLine"` / `"title"`) and `sidecar_slot() -> SidecarHookSlot`.
  - `StatusLineConfig { command: String, enabled: bool, padding: u32, stack_with_default: bool }` and `TitleConfig { command: String, enabled: bool }`.
  - `HookState`:
    - `NotInstalled` (key absent or `Value::Null`)
    - `Installed(InstalledHook)` (`type == "command"`, owned command, `enabled != false`)
    - `InstalledDisabled(InstalledHook)` (`type == "command"`, owned command, `enabled == false`)
    - `ExternalCommand { command: String, enabled: bool, raw: Value }` (`type == "command"`, non-empty non-owned command)
    - `InvalidShape { reason: String, has_command: bool, raw: Value }` (boolean, string, wrong/missing `type`, empty/missing `command`, or non-object value; `has_command: true` when an object contains a non-empty string `command`)
  - Lifecycle APIs accepting `settings_path: &Path` and `sidecar_path: &Path` (so callers and tests pass paths explicitly):
    - `inspect_hooks(settings_path, sidecar_path) -> Result<HostHooksInspection, HookError>`: read-only inspection returning both `status_line` and `title` `HookInspection { state, has_displaced_snapshot }`, plus `settings_exists` and `resolved_settings_path`. (Best-effort: missing `settings.json` or missing sidecar returns clean `NotInstalled` / `false` without creating files.)
    - `install_hook(settings_path, sidecar_path, request: InstallHookRequest) -> Result<HookMutationOutcome, HookError>`:
      - `NotInstalled` / `Installed` / `InstalledDisabled`: writes structured command object (`type: "command"`, `command`, `enabled`, plus `padding`/`stack_with_default` for `StatusLine`). When updating an already-installed `StatusLine` with `options: None`, preserves existing `padding`, `stack_with_default`, and `enabled`; when `options: Some(opts)`, applies them.
      - `InvalidShape { has_command: false, .. }` (e.g., `"statusLine": true/false`): auto-repairs without requiring `force` (creating backup via `write_settings_document`).
      - `ExternalCommand { .. }` or `InvalidShape { has_command: true, .. }`: returns `HookError::ExternalCommandConflict` if `!request.force`; when `request.force`, writes the displaced raw JSON block into `sidecar_path` (before/alongside writing `settings.json`, never adding foreign keys to `settings.json`) and installs the structured block.
    - `configure_status_line(settings_path, patch: StatusLinePatch) -> Result<HookMutationOutcome, HookError>`: updates `padding`, `stack_with_default`, and/or `enabled` on an owned `statusLine` hook (refusing `NotInstalled`, `ExternalCommand`, or `InvalidShape`).
    - `toggle_hook(settings_path, hook: HookKind, enabled: bool) -> Result<HookMutationOutcome, HookError>`: updates only `enabled` on an owned hook (preserving `command`, `padding`, `stack_with_default`; refusing `NotInstalled`, `ExternalCommand`, or `InvalidShape`).
    - `uninstall_hook(settings_path, sidecar_path, request: UninstallHookRequest) -> Result<HookMutationOutcome, HookError>`:
      - Rejects `ExternalCommand` unless `request.force`.
      - When `request.restore_previous` is `true`: loads sidecar first; if no snapshot exists for `hook`, returns `HookError::NoDisplacedHookToRestore` without mutating `settings.json`. Otherwise writes `snapshot.original_block` back into `root[hook.settings_key()]`, persists `settings.json` atomically (with backup), and clears that hook's sidecar slot.
      - When `request.restore_previous` is `false`: if `NotInstalled`, returns a no-op outcome (`changed: false`, no unnecessary disk write); otherwise removes `hook.settings_key()` from `root` and persists atomically (with backup).
- **Rationale:** Clean separation between `install`, `configure`, `toggle`, and `uninstall`; every mutation goes through Phase 1's `load_settings_document` + `write_settings_document`, inheriting symlink/permission preservation, strict JSON validation, unrelated-key preservation, and rotating backups automatically.
- **Alternatives Considered:** Merging `toggle` and `configure` into `install` (forces callers to re-resolve command strings just to flip `enabled` or change `padding` in the TUI).

## Risks / Trade-offs

- **Sidecar write failure during forced install** → Save the displaced hook snapshot to `sidecar_path` *before* mutating `settings.json`; if sidecar persistence fails, abort before touching `settings.json` so no user custom command is ever lost.
- **Preserving extra fields inside an owned hook object vs. canonicalizing** → Keep `statusLine` and `title` blocks cleanly structured with Antigravity's documented keys (`type`, `command`, `enabled`, and for `statusLine`: `padding`, `stack_with_default`), never writing boolean values and never injecting unknown metadata keys.
- **Cross-OS executable detection in `Auto` mode** → Inject `path_env`, `current_exe`, and `is_windows` via `CommandEnv` so Unix and Windows `PATH` resolution and quoting are both verified deterministically in unit tests on any host OS.
