# Design

## Context

See [proposal.md](proposal.md) for motivation and [specs/host-integration-bridge/spec.md](specs/host-integration-bridge/spec.md) for normative behavioral requirements.

Antigravity CLI (`agy`) reads two sibling hook objects from `~/.gemini/antigravity-cli/settings.json` (`%USERPROFILE%\.gemini\antigravity-cli\settings.json` on Windows):

- `statusLine`: `{ "type": "command", "command": "...", "enabled": true, "padding": 0, "stack_with_default": false }`
- `title`: `{ "type": "command", "command": "...", "enabled": true }`

Both commands execute via `sh -c` on Unix/macOS and `cmd /c` on Windows, with a 300ms repaint throttle, 5s timeout, and a 30-consecutive-failure session circuit breaker. Writing boolean `"statusLine": true/false` or `"title": true/false` is a known misconfiguration that `agy` ignores as a command-less object.

Currently `src/host/mod.rs` is a stub. `src/config/io.rs` already demonstrates symlink-chain resolution (`MAX_SYMLINK_DEPTH = 40`) and sibling temp-file + `sync_all` + `rename` writes, but does not preserve existing file permissions (which matters for `agy`'s `settings.json`, often `0600`). Wave 4 lives entirely inside `src/host/` and provides a pure library API consumed by Wave 7 (CLI `install` / `uninstall` / `doctor`) and Wave 8 (TUI `Host: agy` tab) without pulling in CLI or TUI dependencies.

## Goals / Non-Goals

**Goals:**
- Provide a self-contained, zero-unsafe, cross-platform Rust API in `src/host/` for safe `agy` `settings.json` inspection, backup, mutation, displaced-hook restoration, and diagnostics.
- Guarantee unrelated keys in `agy`'s `settings.json`, symlink chains, and file permissions are preserved on every write, and invalid JSON aborts without touching disk.
- Keep `agy`'s `settings.json` 100% free of foreign metadata keys while still enabling 1-step rollback of displaced user hooks via an opt-in sidecar store in `agy-statusline`'s own config directory.
- Keep all path, environment, `PATH`, and executable lookups injectable so unit and integration tests run deterministically across Linux, macOS, and Windows without mutating real user home directories.

**Non-Goals:**
- Implementing CLI subcommand argument parsing (`install`, `uninstall`, `doctor`) — handled by Wave 7.
- Implementing the `Host: agy` TUI tab UI — handled by Wave 8.
- Executing or probing the `agy` binary itself or modifying any `agy` configuration keys outside `statusLine` and `title`.
- Supporting JSONC/comments in `settings.json` (Antigravity CLI reads standard JSON; malformed JSON aborts safely).

## Decisions

### Decision 1: Cross-Platform `settings.json` Path Resolution & Env Override
- **Choice:** Resolve Antigravity CLI's `settings.json` path via an injectable `resolve_host_settings_path_with_env` helper using strict precedence:
  1. Explicit caller override (`Option<&Path>`, rejecting blank/whitespace-only values)
  2. `AGY_SETTINGS_PATH` (non-blank environment override)
  3. Platform default: `$HOME/.gemini/antigravity-cli/settings.json` on Unix/macOS; `%USERPROFILE%\.gemini\antigravity-cli\settings.json` on Windows.
- **Rationale:** Mirrors the testable injectable-env pattern established in `src/config/paths.rs`, enables custom/portable `agy` setups via `AGY_SETTINGS_PATH`, and guarantees deterministic cross-platform tests without mutating process env vars.
- **Alternatives Considered:** Hardcoding `dirs`/`home` crate lookups (adds an unnecessary dependency and weakens deterministic unit testing); using `XDG_CONFIG_HOME` (incorrect because Antigravity CLI always uses `~/.gemini/antigravity-cli/`).

### Decision 2: Symlink- and Permission-Preserving Atomic Write + Rotating Sibling Backups
- **Choice:**
  - Resolve symlink chains up to 40 hops (supporting relative and dangling symlinks while rejecting cycles) before reading, backing up, or writing.
  - Parse existing files strictly into `serde_json::Map<String, Value>` (rejecting non-object roots or invalid JSON without mutating disk) so unrelated keys are preserved verbatim.
  - Before replacing an existing target file, copy exact original bytes to a sibling timestamped backup (`settings.json.agy-statusline.<unix_ts>.bak`, with collision suffix `.<seq>` if needed), preserving source permissions, and rotate by keeping the latest **5** `settings.json.agy-statusline.*.bak` files (never deleting user-created backups such as `settings.json.bak`).
  - Write formatted JSON + trailing newline to a unique sibling temp file, apply the existing target's `fs::Permissions` (when the target exists) before finalizing, `sync_all`, and atomically `rename` onto the resolved target.
- **Rationale:** Prevents corrupting `agy` settings on crashes, protects symlinked dotfile setups, avoids weakening `0600` permissions on atomic replace, and provides bounded multi-step rollback history without cluttering `~/.gemini/antigravity-cli/`.
- **Alternatives Considered:** Single rolling `settings.json.bak` (a second TUI toggle immediately destroys the pre-install original); unbounded timestamped backups (accumulates files across repeated toggles); sharing `src/config/io.rs` directly (Wave 2's config IO does not copy file permissions and embeds Safe Config Recovery semantics unsuitable for `agy`'s file, so `src/host/io.rs` will implement dedicated permission-preserving host I/O).

### Decision 3: Command Formatting Strategy (`Auto` Bare-vs-Quoted-Absolute) & Token-Based Ownership Detection
- **Choice:**
  - Support `CommandStrategy`:
    - `Auto` (default): resolve `agy-statusline` (or `agy-statusline.exe` on Windows) on `PATH`. If found (and when a current executable is known, resolves consistently), emit bare `agy-statusline` (or `agy-statusline --title`); otherwise emit the shell-quoted absolute executable path (POSIX single-quote escaping `'...'` on Unix; double-quote escaping `"..."` on Windows). Never emit unexpanded `~`.
    - `BareName`: always emit `agy-statusline` (+ flags).
    - `AbsolutePath(PathBuf)`: always emit shell-quoted absolute path (+ flags).
    - `Custom(String)`: pass through a validated non-empty caller-provided command string.
  - Support optional `--config <path>` forwarding (properly shell-quoted when spaces/special chars are present) for custom `agy-statusline` config files.
  - Classify existing hook ownership by parsing the leading executable token (respecting POSIX/Windows quotes) and checking whether its file stem equals `agy-statusline` (case-insensitive on Windows, `.exe` suffix tolerated)—never substring matching the whole command line.
- **Rationale:** Bare `agy-statusline` stays resilient across Homebrew upgrades and synced dotfiles when on `PATH`, while quoted absolute paths keep non-`PATH` or dev installs working under `sh -c` / `cmd /c`. Token-based ownership avoids false positives on wrappers like `node ~/agy-statusline-wrapper.js`.
- **Alternatives Considered:** Always absolute path (brittle across Homebrew Cellar updates and synced dotfiles); always bare name (fails if `~/.local/bin` or `~/.cargo/bin` isn't on `PATH`); substring check for `"agy-statusline"` (false positives on wrapper scripts).

### Decision 4: External Hook Conflict Guard & Sidecar Snapshot with Opt-In Restore (2B)
- **Choice:**
  - Classify each hook (`StatusLine`, `Title`) into `HookState`: `NotInstalled`, `Installed`, `InstalledDisabled`, `ExternalCommand`, or `InvalidShape`.
  - Distinguish command-less invalid shapes (such as boolean `"statusLine": true/false`) from command-bearing malformed objects: `install` auto-repairs command-less invalid shapes without `--force` (after creating a backup), while refusing `ExternalCommand` or command-bearing malformed objects unless `force: true`.
  - Keep `agy`'s `settings.json` strictly free of foreign metadata keys. When `install` with `force: true` displaces an `ExternalCommand`, save the displaced raw JSON block per hook into a small sidecar JSON file (`host-displaced-hooks.json`) located in `agy-statusline`'s config directory (passed explicitly as `sidecar_path` / `config_dir` so callers and tests stay decoupled).
  - `uninstall` refuses to remove an `ExternalCommand` unless `force: true`. By default (`restore_previous: false`), uninstall cleanly deletes the hook key. When `restore_previous: true`, uninstall reads the displaced raw JSON block from the sidecar, writes it back into `settings.json` (after backup), and clears that hook's sidecar entry.
- **Rationale:** Protects user customizations from silent clobbering, avoids polluting `agy`'s schema with unknown keys, keeps default uninstall clean (avoiding resurrecting stale/deleted scripts automatically), and still gives CLI (`--restore-previous`) and TUI (`Host: agy` tab) users a 1-step rollback when trialing `agy-statusline`.
- **Alternatives Considered:** Stateless backup-only (no 1-click rollback for displaced custom scripts); automatic restore on plain `uninstall` (risks silently resurrecting a long-deleted script and triggering `agy`'s 30-failure circuit breaker); storing previous commands inside `agy`'s `settings.json` (risks host schema validation errors).

### Decision 5: Structured Host Diagnostics (`HostReport` / `HostDiagnostic`)
- **Choice:** Expose a read-only `diagnose_host(...) -> HostReport` API returning typed diagnostics (`Severity::{Ok, Warn, Error}`, stable diagnostic `code`, human-readable `message`, optional `hook`, and actionable `remediation`) covering:
  1. Settings file existence, symlink target resolution, readability/writability, permissions, and valid JSON object root.
  2. Hook shape validation (explicitly flagging boolean `"statusLine": true/false` and `"title": true/false`, wrong `type`, or missing/empty `command`).
  3. Ownership & enabled state for both `statusLine` and `title` (plus whether a displaced hook snapshot is available to restore).
  4. Command executability check: parse leading executable token from configured `command`, resolve against injectable `PATH` or filesystem, and verify it exists and is executable.
  5. `statusLine` field sanity (`padding` non-negative integer, `stack_with_default` boolean) and circuit-breaker recovery guidance (noting that `agy` disables the hook for the active session after 30 consecutive non-zero exits and restarting `agy` resets the breaker).
- **Rationale:** Gives Wave 7 (`agy-statusline doctor`) and Wave 8 (`Host: agy` TUI tab) identical diagnostic data without duplicating validation logic, and keeps every check unit-testable via injectable `PATH`/env.
- **Alternatives Considered:** Ad-hoc string warnings built separately in CLI and TUI (causes drift and harder testing).

### Decision 6: Atomic Phase Decomposition
- **Choice:** Split `wave-4-host-integration-bridge` into 3 sequential, independently testable phases under `src/host/`:
  1. `wave-4-phase-1-settings-path-and-atomic-io` — `src/host/paths.rs`, `src/host/io.rs`, `src/host/sidecar.rs`: path resolution (`AGY_SETTINGS_PATH` + platform defaults), symlink- and permission-preserving atomic JSON object read/write, rotating timestamped backups (keep latest 5), and displaced-hook sidecar store.
  2. `wave-4-phase-2-hook-lifecycle-and-command-resolution` — `src/host/command.rs`, `src/host/hooks.rs`: cross-platform command formatting (`Auto` / `BareName` / `AbsolutePath` / `Custom` + `--config`), executable-token ownership parsing, `statusLine` & `title` inspect/install/configure/toggle/uninstall/restore-previous operations with conflict guards and boolean auto-repair.
  3. `wave-4-phase-3-host-diagnostics-and-doctor-checks` — `src/host/doctor.rs`, `src/host/mod.rs` public re-exports, and cross-cutting integration tests: structured `HostReport` / `HostDiagnostic` suite, command executability checks, circuit-breaker recovery hints, and end-to-end symlink/permission/restore workflows.
- **Rationale:** Separates filesystem safety primitives (Phase 1), hook state-machine & shell-quoting logic (Phase 2), and read-only health diagnostics + public surface integration (Phase 3) into crisp, small, reviewable changes.
- **Alternatives Considered:** Single monolithic Wave 4 phase (too large for crisp review and verification); 2 phases merging diagnostics into lifecycle (mixes write-path mutation semantics with read-only `doctor` checks).

## Module Architecture

```text
src/host/
├── mod.rs       Public bridge facade & re-exports (Wave 7 CLI & Wave 8 TUI entry)
├── paths.rs     Host settings.json & sidecar path resolution (injectable env/OS)
├── io.rs        Symlink/permission-preserving atomic JSON I/O + rotating backups (N=5)
├── sidecar.rs   Displaced-hook snapshot store (host-displaced-hooks.json)
├── command.rs   CommandStrategy formatting, shell quoting, leading-token parser
├── hooks.rs     HookKind/HookState, inspect/install/configure/toggle/uninstall/restore
└── doctor.rs    Structured HostReport / HostDiagnostic checks + circuit-breaker hints
```

## Risks / Trade-offs

- **Windows permission & symlink semantics differ from Unix** → Use `std::fs::Permissions` copy cleanly across platforms without Unix-only `unsafe` code, gate Unix-specific mode-bit (`0o600`) and POSIX executable-bit assertions with `#[cfg(unix)]`, and test Windows quoting/path logic via pure platform-parameterized functions (`is_windows: bool`).
- **Backup timestamp collisions during rapid consecutive writes in tests or TUI toggles** → Append a monotonic/collision suffix (`.1`, `.2`, ...) when a backup filename already exists in the same second, and sort rotation candidates deterministically by `(timestamp, sequence)`.
- **Shell quoting edge cases (`sh -c` vs. `cmd /c`)** → Centralize quoting and leading-token unquoting in `src/host/command.rs` with thorough round-trip tests covering spaces, single quotes, double quotes, and Windows drive paths.
- **Sidecar file missing or unreadable during `uninstall`** → Treat sidecar reads as best-effort during default `uninstall` (clean removal never fails due to sidecar absence) and return a clear typed error only when `restore_previous: true` is explicitly requested with no valid snapshot.
