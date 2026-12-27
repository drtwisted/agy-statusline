## ADDED Requirements

### Requirement: Top-level agy-statusline caps CLI subcommand
The CLI SHALL provide a top-level `agy-statusline caps` subcommand with `list`, `show`, `apply <recipe>`, `set`, and `clear` actions supporting `--json` on read actions, `--center-mode`/`--fill`/`--join`/`--start`/`--end`/`--single`/`--keep-spacing` flags, strict read-only inspection on `show`, atomic persistence preserving `_local` and corrupt-file protection on mutating actions, and exit-code-`2` usage errors under non-TTY `stdin`.

#### Scenario: Listing, inspecting, applying, setting, and clearing cap shapes via CLI
- **WHEN** a user runs `agy-statusline caps list --json`, `agy-statusline caps apply ribbon --center-mode mirror`, `agy-statusline caps show --json`, `agy-statusline caps set --single "\u{e0b8}" --fill on`, `agy-statusline caps clear`, and `agy-statusline caps --unknown-flag` under non-TTY `stdin`
- **THEN** `list` outputs all 17 recipes cleanly, `apply` and `set` atomically update `settings.json` while preserving `_local` and colors, `show` reports the active shape strictly read-only, `clear` resets caps and spacing cleanly, corrupt target configs refuse mutation with exit `1`, and unknown flags exit `2`
