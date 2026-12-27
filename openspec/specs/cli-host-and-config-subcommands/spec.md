# cli-host-and-config-subcommands Specification

## Purpose

Defines the non-interactive CLI subcommands `install`, `uninstall`, `export`, and `import` for `agy-statusline`, delegating Antigravity CLI hook management to Wave 4 and portable configuration transfer, RFC 7396 merging, v2 `custom_command` safety inspection, and corrupt-file backup safeguards to Wave 2.

## Requirements

### Requirement: Non-interactive host install subcommand
The CLI SHALL provide an `install` subcommand backed by the Wave 4 host integration bridge supporting `--status-line`, `--title`, `--all` (defaulting to `--status-line` when none is specified), `--padding <u32>`, `--stack-with-default`, `--disabled`, `--command-strategy <auto|bare|absolute>`, `--forward-config`, `--force`, and `--agy-settings <path>`.

#### Scenario: Installing both statusLine and title hooks with options
- **WHEN** a user runs `agy-statusline install --all --padding 1 --stack-with-default`
- **THEN** the command backs up existing Antigravity `settings.json`, writes structured `statusLine` and `title` command objects (never booleans), prints a summary of applied changes to `stdout`, and exits with code `0`

#### Scenario: Forwarding custom config path and selecting command strategy
- **WHEN** a user runs `agy-statusline --config /custom/settings.json install --status-line --command-strategy bare --forward-config`
- **THEN** the installed `statusLine.command` embeds bare `agy-statusline` with `--config /custom/settings.json` forwarded cleanly

#### Scenario: Refusing external hook overwrite without force and snapshotting on force
- **WHEN** `statusLine` is owned by an external command and `install` runs without `--force`, then runs with `--force`
- **THEN** the unforced run leaves `settings.json` unmodified, writes an actionable conflict message advising `--force` to `stderr`, and exits with code `1`; the forced run snapshots the displaced hook in the sidecar store, writes `agy-statusline`, and exits with code `0`

### Requirement: Non-interactive host uninstall subcommand
The CLI SHALL provide an `uninstall` subcommand backed by the Wave 4 host integration bridge supporting `--status-line`, `--title`, `--all` (defaulting to `--status-line` when none is specified), `--force`, `--restore-previous`, and `--agy-settings <path>`.

#### Scenario: Uninstalling statusLine cleanly preserves sibling title hook
- **WHEN** both `statusLine` and `title` are installed and a user runs `agy-statusline uninstall --status-line`
- **THEN** `statusLine` is removed, `title` and unrelated keys remain untouched, a summary is printed to `stdout`, and the command exits with code `0`

#### Scenario: Restoring a previously displaced external hook on uninstall
- **WHEN** a user runs `agy-statusline uninstall --status-line --restore-previous` after a forced install over an external command
- **THEN** the exact displaced hook JSON block is restored from the sidecar into `settings.json`, the sidecar slot is cleared, and the command exits with code `0`

#### Scenario: Guarding external hooks against unforced uninstall
- **WHEN** `statusLine` is owned by an external command and `uninstall` runs without `--force`
- **THEN** `settings.json` remains unchanged, an error explaining `--force` is written to `stderr`, and the process exits with code `1`

### Requirement: Portable configuration export subcommand
The CLI SHALL provide an `export` subcommand supporting optional `--output <path>` that loads the active configuration (respecting `--config`), strips machine-local `_local` metadata via Wave 2 portable export, and writes formatted versioned JSON to `stdout` or `<path>`.

#### Scenario: Exporting portable JSON to stdout and to a file
- **WHEN** a user runs `agy-statusline export` versus `agy-statusline export --output backup.json`
- **THEN** valid pretty-printed `schemaVersion: 1` JSON with `_local` removed is written to `stdout` or `backup.json` respectively, and the process exits with code `0`

#### Scenario: Refusing export when active configuration file is corrupt
- **WHEN** the active `settings.json` cannot be parsed or validated and a user runs `agy-statusline export`
- **THEN** the command writes the diagnostic error to `stderr` without overwriting disk and exits with code `1`

### Requirement: Portable configuration import subcommand with safety and recovery guards
The CLI SHALL provide an `import <path|->` subcommand supporting `--merge` (RFC 7396 Merge Patch instead of default Replace), `--allow-custom-commands`, and `--overwrite-corrupt`, reading from a file or `stdin` (`-`), blocking v2 `custom_command` entries unless explicitly permitted, and honoring `.corrupt.<timestamp>.bak` overwrite protection.

#### Scenario: Replace versus Merge import from file and stdin
- **WHEN** a user runs `agy-statusline import full.json` versus `agy-statusline import - --merge` with partial JSON on `stdin`
- **THEN** Replace mode replaces the configuration with the validated document, Merge mode applies RFC 7396 Merge Patch semantics onto the active configuration, both atomically persist the result, and both exit with code `0`

#### Scenario: Blocking v2 custom_command widgets unless explicitly allowed
- **WHEN** an imported JSON document contains a `custom_command` widget or top-level `custom_commands` field and `--allow-custom-commands` is not passed
- **THEN** the command refuses to save, lists every detected executable entry location on `stderr`, and exits with code `1`; re-running with `--allow-custom-commands` succeeds and exits with code `0`

#### Scenario: Protecting an existing corrupt config unless --overwrite-corrupt is set
- **WHEN** the target `settings.json` on disk is malformed and `import valid.json` runs without `--overwrite-corrupt`, then with `--overwrite-corrupt`
- **THEN** the unflagged run leaves the broken file untouched and exits with code `1`; the flagged run writes a `.corrupt.<timestamp>.bak` backup, atomically saves the imported configuration, and exits with code `0`

### Requirement: Subcommand argument error routing under non-TTY stdin
When a recognized subcommand (`install`, `uninstall`, `export`, `import`, `preview`, `theme`, `caps`, `doctor`) is invoked with invalid arguments or flags under non-TTY `stdin`, the CLI SHALL emit the usage error on `stderr` and exit with code `2` instead of silently exiting `0`, while preserving exit-code-`0` circuit-breaker behavior for non-subcommand piped invocations.

#### Scenario: Invalid subcommand flag in CI exits non-zero with usage error
- **WHEN** a script invokes `agy-statusline install --unknown-flag` or `agy-statusline caps --unknown-flag` with `stdin` redirected from `/dev/null`
- **THEN** the CLI prints the `clap` error to `stderr` and exits with code `2`

### Requirement: Non-interactive CLI theme export subcommand
The CLI SHALL provide `agy-statusline theme export` supporting both active-configuration export (`--kind <compound|layout|color>`, `--id <id>`, `--name <name>`, `--description <text>`, `--tag <tag>`, `--include-title`) and catalog preset export (`--preset <id>`), emitting either pretty-printed `.json` (`--format json`, default) or a single-line `agyt1z:` share string (`--format share`) to `stdout` or `--output <path>`.

#### Scenario: Exporting active config and catalog presets in JSON and share formats
- **WHEN** a user runs `agy-statusline theme export --format share` (defaulting to `custom-theme` / `Custom Theme`), `agy-statusline theme export --id my-pill --kind compound --output pill.json`, or `agy-statusline theme export --preset kanagawa-powerline --format share`
- **THEN** valid pretty JSON or a single-line `agyt1z:` token is written to `stdout` or `--output`, `_local` is stripped, degraded active configs or unknown `--preset` IDs fail with exit code `1` on `stderr`, and valid exports exit `0`

### Requirement: Non-interactive CLI theme import subcommand with collision and safety guards
The CLI SHALL provide `agy-statusline theme import <source|->` auto-detecting direct `agyt1z:` arguments, `stdin` (`-`), or `.json`/share files, validating safe IDs, blocking `custom_command` entries unless `--allow-custom-commands` is passed, refusing to overwrite existing `<config-dir>/presets/<id>.json` unless `--force` or `--id <new-id>` is set, and optionally applying via `--apply`.

#### Scenario: Importing themes, guarding collisions and custom commands, and optionally applying
- **WHEN** a user runs `agy-statusline theme import <source>` on a new theme, retries on a colliding user preset file without vs with `--force` or `--id`, imports a `custom_command` payload without vs with `--allow-custom-commands`, or passes `--apply` (with optional `--apply-scope` / `--include-title`)
- **THEN** new themes persist atomically to `<config-dir>/presets/<id>.json` with exit `0`, unflagged collisions or `custom_command` entries leave disk untouched with actionable `stderr` errors and exit `1`, `--apply` saves the updated active config while preserving `_local`, and invalid `theme` flags under non-TTY `stdin` exit `2`

### Requirement: Non-interactive CLI caps subcommand for shape recipes and custom caps
The CLI SHALL provide `agy-statusline caps` with subcommands `list` (`--json`), `show` (`--json`), `apply <recipe>` (`--center-mode`, `--fill`, `--keep-spacing`), `set` (`--start`, `--end`, `--single`, `--fill`, `--join`, `--center-mode`), and `clear` (`--keep-spacing`), operating without interactive raw mode, keeping `show` strictly read-only, protecting corrupt config files on disk, and persisting mutations atomically while preserving `_local` metadata.

#### Scenario: Running caps list, show, apply, set, and clear end-to-end
- **WHEN** a user runs `caps list`, `caps apply pill`, `caps show --json`, `caps set --single "\u{e0b0}" --join chained`, and `caps clear` against a valid config file versus a corrupt config file
- **THEN** valid commands exit `0` with deterministic output, mutations preserve `_local` and palette colors atomically, `show` never writes disk, and mutating commands exit `1` on corrupt configs or unknown recipe IDs without overwriting disk
