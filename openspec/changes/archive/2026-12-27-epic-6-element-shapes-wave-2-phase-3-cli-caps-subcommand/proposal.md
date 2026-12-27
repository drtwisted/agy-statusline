# Proposal

## Why

Scriptable and CLI-first users need a concise, non-interactive command to inspect, apply, customize, and clear element cap shapes on their active configuration without hand-editing JSON or opening the TUI.

## What Changes

- **`src/cli/caps_cmd.rs` & `src/cli/mod.rs`**:
  - Add top-level `Command::Caps(CapsArgs)` (`agy-statusline caps`) with subcommands:
    - `list [--json]`: prints all 17 curated recipes from `builtin_cap_shapes()` grouped by category (or structured JSON).
    - `show [--json]`: strictly read-only inspection via `inspect_config_read_only`, reporting detected recipe ID (or `"custom"`), `start_cap`, `end_cap`, `capsule_fill`, `cap_join`, `center_mode`, `default_padding`, and `default_separator`.
    - `apply <recipe> [--center-mode <off|literal|mirror>] [--fill <auto|on|off>] [--keep-spacing]`: applies a curated recipe via `apply_cap_shape` plus optional overrides and persists atomically while preserving `_local` and colors.
    - `set [--start <sym>] [--end <sym>] [--single <sym>] [--fill <auto|on|off>] [--join <standalone|chained>] [--center-mode <off|literal|mirror>]`: custom cap-shape configuration (`--single` conflicts with `--start`/`--end`, sets both caps in standalone mode or `end_cap` + clears `start_cap` in chained mode; empty `""` clears an individual cap).
    - `clear [--keep-spacing]`: resets caps, cap fg overrides, `capsule_fill: auto`, `cap_join: standalone`, `center_mode: off`, and restores default spacing unless `--keep-spacing`.
  - Ensure zero interactive raw-mode side effects, corrupt-config protection on mutating subcommands (exit `1`), and exit-code-`2` invalid-argument routing under non-TTY `stdin`.
- **Tests (`src/cli/caps_cmd.rs`, `tests/cli_caps.rs`)**:
  - Cover all 5 subcommands (`list`, `show`, `apply`, `set`, `clear`), `--json`, `--keep-spacing`, `--single` standalone vs chained, `_local` preservation, corrupt-config safety, non-TTY exit-code-`2` flag errors, and end-to-end `caps apply` -> `preview` rendering.

## Capabilities

### New Capabilities
- `cap-shape-recipes-and-cli`: Complete Wave 2 cap-shape catalog + CLI contract.

### Modified Capabilities
- `cli-host-and-config-subcommands`: Add `agy-statusline caps` subcommand and non-TTY exit-code-`2` routing.

## Impact

- **Parent Wave**: `openspec/changes/epic-6-element-shapes-wave-2-cap-presets-and-cli/`
- **Depends on**: `epic-6-element-shapes-wave-2-phase-1-cap-shape-recipe-catalog`, `epic-6-element-shapes-wave-2-phase-2-surface-presets-and-snapshots`
- **Downstream consumers**: Wave 3 TUI Settings Cap Style UX, end-user CLI workflows
- **Verification**: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `openspec validate --specs --strict --report findings`
