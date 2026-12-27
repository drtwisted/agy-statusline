## MODIFIED Requirements

### Requirement: Subcommand argument error routing under non-TTY stdin
When a recognized subcommand (`install`, `uninstall`, `export`, `import`, `preview`, `theme`, `caps`, `doctor`) is invoked with invalid arguments or flags under non-TTY `stdin`, the CLI SHALL emit the usage error on `stderr` and exit with code `2` instead of silently exiting `0`, while preserving exit-code-`0` circuit-breaker behavior for non-subcommand piped invocations.

#### Scenario: Invalid subcommand flag in CI exits non-zero with usage error
- **WHEN** a script invokes `agy-statusline install --unknown-flag` or `agy-statusline caps --unknown-flag` with `stdin` redirected from `/dev/null`
- **THEN** the CLI prints the `clap` error to `stderr` and exits with code `2`

## ADDED Requirements

### Requirement: Non-interactive CLI caps subcommand for shape recipes and custom caps
The CLI SHALL provide `agy-statusline caps` with subcommands `list` (`--json`), `show` (`--json`), `apply <recipe>` (`--center-mode`, `--fill`, `--keep-spacing`), `set` (`--start`, `--end`, `--single`, `--fill`, `--join`, `--center-mode`), and `clear` (`--keep-spacing`), operating without interactive raw mode, keeping `show` strictly read-only, protecting corrupt config files on disk, and persisting mutations atomically while preserving `_local` metadata.

#### Scenario: Running caps list, show, apply, set, and clear end-to-end
- **WHEN** a user runs `caps list`, `caps apply pill`, `caps show --json`, `caps set --single "\u{e0b0}" --join chained`, and `caps clear` against a valid config file versus a corrupt config file
- **THEN** valid commands exit `0` with deterministic output, mutations preserve `_local` and palette colors atomically, `show` never writes disk, and mutating commands exit `1` on corrupt configs or unknown recipe IDs without overwriting disk
