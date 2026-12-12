# Proposal

## Why

Users and dotfiles/CI scripts need non-interactive CLI subcommands to install or uninstall Antigravity CLI's `statusLine` and `title` hooks safely and to export or import portable `agy-statusline` configurations without launching the interactive TUI.

## What Changes

- Add `src/cli/host_cmd.rs` implementing `install` and `uninstall` subcommands backed by Wave 4 (`src/host/`):
  - `install`: `--status-line`, `--title`, `--all` (default `--status-line`), `--padding <u32>`, `--stack-with-default`, `--disabled`, `--command-strategy <auto|bare|absolute>`, `--forward-config`, `--force` (snapshotting displaced external hooks in Wave 4's sidecar), and `--agy-settings <path>`.
  - `uninstall`: `--status-line`, `--title`, `--all` (default `--status-line`), `--force`, `--restore-previous`, and `--agy-settings <path>`.
  - Print clear summaries of applied changes, backups, and actionable conflict remediation messages with non-zero exits on guarded errors.
- Add `src/cli/transfer_cmd.rs` implementing `export` and `import` subcommands (`F6`) backed by Wave 2 (`src/config/transfer.rs` and `src/config/io.rs`):
  - `export [--output <path>]`: emits portable versioned JSON (`_local` stripped) to `stdout` or `<path>`.
  - `import <path|-> [--merge] [--allow-custom-commands] [--overwrite-corrupt]`: imports JSON from file or `stdin` in Replace (default) or RFC 7396 Merge mode, refuses v2 `custom_command` entries unless `--allow-custom-commands` is passed, and honors Wave 2's `.corrupt.<timestamp>.bak` overwrite protection.
- Wire `install`, `uninstall`, `export`, and `import` into `src/cli/mod.rs` and add unit + integration tests under `tests/cli_host_and_transfer.rs`.

## Capabilities

### New Capabilities
- `cli-host-and-config-subcommands`: Non-interactive `install`, `uninstall`, `export`, and `import` CLI subcommands with external-hook conflict guards, sidecar restore, v2 `custom_command` import safety checks, and corrupt-config backup protection.

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-7-cli-entrypoint-and-modes/`.
- Depends on: `wave-7-phase-1-cli-routing-piped-render-and-safeguards`.
- Consumed by: `wave-7-phase-3-preview-doctor-and-e2e-verification` and end-user / dotfiles / CI workflows.
