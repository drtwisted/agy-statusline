# Proposal

## Why

Users need a portable, safe, scriptable way to export and import standalone `agy-statusline` themes (carrying Wave 1 caps, separators, `center_mode`, and palettes) both as readable `.json` files matching `<config-dir>/presets/*.json` and as compact single-line `agyt1z:` share strings before TUI modals can build on the same codec.

## What Changes

- Add pure-Rust `miniz_oxide` (`default-features = false, features = ["with-alloc"]`) to `Cargo.toml` (preserving `opt-level = "s"` and `unsafe_code = "deny"`).
- Implement `src/config/theme_share.rs` (and re-export via `src/config/mod.rs`) providing:
  - Unified `ShareableTheme` serialization from either active `Config` (with `kind`, `id`, `name`, `description`, `tags`, `include_title`) or an existing `Preset`, stripping `_local` metadata and runtime `PresetSource`.
  - In-tree RFC 4648 base64url (no padding) + `agyt1z:<base64url(raw-deflate(minified-json))>` encoder/decoder enforcing `64 KiB` max encoded input and `256 KiB` max decompressed payload before JSON parsing.
  - Auto-detecting theme parser (`agyt1z:` share string or JSON document), safe filename-stem ID validation (rejecting path separators/traversal), `inspect_import_safety` integration for `custom_command` detection, collision checking against `<config-dir>/presets/<id>.json` and built-in IDs, and atomic preset saving.
- Implement `src/cli/theme_cmd.rs` and wire `Command::Theme` (`theme export` and `theme import`) into `src/cli/mod.rs` (including `args_have_known_subcommand` recognition for `"theme"`):
  - `agy-statusline theme export [--preset <id>] [--kind <compound|layout|color>] [--id <id>] [--name <name>] [--description <text>] [--tag <tag>...] [--include-title] [--format <json|share>] [--output <path>]`
  - `agy-statusline theme import <source|-> [--id <new-id>] [--force] [--allow-custom-commands] [--apply] [--apply-scope <layout-and-visual|visual-only|full-reset>] [--include-title]`
- Add comprehensive unit and CLI integration tests covering JSON and `agyt1z:` round-trips, zip-bomb/oversized/corrupt payloads, path-traversal IDs, `custom_command` blocking, collision/`--force`/`--id` guards, and `--apply`.

## Capabilities

### New Capabilities
- `theme-export-import-sharing`: Core `.json` and `agyt1z:` theme serialization/deserialization, decompression guards, ID validation, safety inspection, and preset persistence.

### Modified Capabilities
- `cli-host-and-config-subcommands`: Non-interactive `theme export` and `theme import` CLI subcommands and non-TTY subcommand error routing.

## Impact

- Parent wave: `openspec/changes/epic-5-themes-and-caps-wave-3-theme-sharing-and-pills/`
- Depends on: Wave 1 (`element-caps-and-center-mode`)
- Consumed by: `epic-5-themes-and-caps-wave-3-phase-3-tui-theme-export-import-modals`
- Target files: `Cargo.toml`, `Cargo.lock`, `src/config/theme_share.rs`, `src/config/mod.rs`, `src/cli/theme_cmd.rs`, `src/cli/mod.rs`, and unit/integration tests.
