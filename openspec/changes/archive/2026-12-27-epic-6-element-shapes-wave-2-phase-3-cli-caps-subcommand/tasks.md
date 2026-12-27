# Tasks

## 1. Top-Level `agy-statusline caps` CLI Subcommand

- [x] 1.1 Create `src/cli/caps_cmd.rs` implementing `CapsArgs`, `CapsSubcommand` (`List`, `Show`, `Apply`, `Set`, `Clear`), `ValueEnum` arg types (`CapsuleFillArg`, `CapJoinArg`, `CenterModeArg`), and `run_caps` backed by `src/config/cap_shapes.rs`, `inspect_config_read_only`, and atomic `save_config` preserving `_local` and guarding corrupt files (`cargo test --lib cli::caps_cmd`).
- [x] 1.2 Wire `pub mod caps_cmd;` and `Command::Caps(CapsArgs)` into `src/cli/mod.rs` (including `"caps"` in `args_have_known_subcommand` for non-TTY exit-code-`2` flag routing and zero raw-mode side effects) (`cargo test --lib cli::`).
- [x] 1.3 Add unit tests in `src/cli/caps_cmd.rs` and CLI E2E integration tests in `tests/cli_caps.rs` covering `caps list` (plain & `--json`), `caps show` (read-only plain & `--json`, missing file, corrupt file), `caps apply <recipe>` (overrides, `--keep-spacing`, unknown recipe), `caps set` (`--start`/`--end`, `--single` standalone vs chained, clearing via `""`, no-flag error, conflicting flags), `caps clear`, `_local` preservation, non-TTY exit-code-`2` routing, and `caps apply` -> `preview` rendering (`cargo test --test cli_caps --test cli_e2e`).
- [x] 1.4 Run full workspace verification (`cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate --specs --strict --report findings`) and confirm zero errors or warnings.

## Workflow follow-up

- Run independent Step 2 verification and strict decision validation (`decisions.py validate --change epic-6-element-shapes-wave-2-phase-3-cli-caps-subcommand --strict`).
- Sync Phase 3 specs, archive Phase 3, sync Phase 3 decisions, tick task `2.3` in parent Wave 2, then validate, sync specs, archive, and sync decisions for `epic-6-element-shapes-wave-2-cap-presets-and-cli`.
