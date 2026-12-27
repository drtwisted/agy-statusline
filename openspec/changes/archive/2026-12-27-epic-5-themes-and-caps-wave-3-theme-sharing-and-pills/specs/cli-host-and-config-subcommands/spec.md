## ADDED Requirements

### Requirement: Non-interactive CLI theme export subcommand
The CLI SHALL provide `agy-statusline theme export` supporting both active-configuration export (`--kind <compound|layout|color>`, `--id <id>`, `--name <name>`, `--description <text>`, `--tag <tag>`, `--include-title`) and existing catalog preset export (`--preset <id>`), emitting either pretty-printed `.json` (`--format json`, default) or a single-line compressed `agyt1z:` share string (`--format share`) to `stdout` or `--output <path>`.

#### Scenario: Exporting active config and built-in presets in JSON and share-string formats
- **WHEN** a user runs `agy-statusline theme export --id my-pill --format share` or `agy-statusline theme export --preset catppuccin-pilled --output cat.json`
- **THEN** the command emits a valid `agyt1z:` single-line token to `stdout` or writes portable preset JSON to `cat.json`, strips `_local` metadata, refuses degraded active configs with exit code `1`, and exits `0` on success

### Requirement: Non-interactive CLI theme import subcommand with collision and safety guards
The CLI SHALL provide `agy-statusline theme import <source|->` auto-detecting `.json` files, `stdin` (`-`), or direct `agyt1z:` strings, enforcing safe IDs, blocking `custom_command` entries unless `--allow-custom-commands` is passed, refusing existing preset file overwrites unless `--force` or `--id <new-id>` is set, and optionally applying via `--apply`.

#### Scenario: Importing, guarding collisions and custom commands, and optionally applying via CLI
- **WHEN** a user runs `agy-statusline theme import <agyt1z-or-file>` on a new theme, retries on an existing preset ID without vs with `--force` or `--id`, imports a `custom_command` theme without vs with `--allow-custom-commands`, and passes `--apply`
- **THEN** valid new themes save to `<config-dir>/presets/<id>.json` with exit `0`, unflagged collisions or `custom_command` payloads leave disk untouched with actionable `stderr` errors and exit `1`, `--apply` atomically updates the active config while preserving `_local`, and invalid `theme` subcommand flags under non-TTY `stdin` exit `2`
