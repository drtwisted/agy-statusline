## ADDED Requirements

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
