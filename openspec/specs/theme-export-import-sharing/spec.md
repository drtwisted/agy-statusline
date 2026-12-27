# theme-export-import-sharing Specification

## Purpose

Defines portable `.json` and compressed `agyt1z:` theme serialization and deserialization unified with the `Preset` schema, bounded pure-Rust deflate/base64url decoding guards, strict theme ID validation, `custom_command` safety inspection, collision reporting, and atomic persistence into `<config-dir>/presets/`.

## Requirements

### Requirement: Portable JSON theme serialization unified with Preset schema
`src/config/theme_share.rs` SHALL serialize standalone themes from an active `Config` (defaulting omitted `id`/`name` to `"custom-theme"` / `"Custom Theme"`) or an existing `Preset` into `.json` compatible with `<config-dir>/presets/*.json`, stripping `_local` and `PresetSource` while preserving `id`, `name`, `description`, `tags`, `kind`, `lines`, optional `title`, and `visual_globals` (including `capsule_fill`, `cap_join`, and palette `surface`/`surface_alt`).

#### Scenario: Round-tripping an active config with caps and center-mode via JSON
- **WHEN** a user exports an active configuration carrying custom `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, `center_mode`, `capsule_fill`, `cap_join`, per-widget cap/separator overrides, `_local` metadata, and a `ThemePalette` (including `surface` and `surface_alt`) as portable `.json` and `agyt1z:`
- **THEN** the exported theme omits `_local` and `source`, preserves all visual globals, lines, and optional title, loads cleanly via `list_presets`, and round-trips identically on import

#### Scenario: Exporting a Color-kind theme omits lines and title
- **WHEN** a theme is exported with `ThemeKind::Color` from an active config or built-in `Color` preset
- **THEN** the serialized theme preserves `visual_globals` (including `palette.surface`, `palette.surface_alt`, and color globals) with empty `lines` and omitted `title`

### Requirement: Compressed agyt1z share string codec with strict decompression guards
`src/config/theme_share.rs` SHALL encode portable themes as single-line `agyt1z:<base64url>` tokens using pure-Rust `miniz_oxide` raw deflate over minified theme JSON and RFC 4648 base64url without padding, and SHALL enforce a 64 KiB maximum encoded input size and a 256 KiB maximum decompressed byte limit before JSON parsing.

#### Scenario: Round-tripping a compound theme through agyt1z share string
- **WHEN** a Compound theme with caps, palette, and multi-widget lines is encoded to `agyt1z:<payload>` and decoded back
- **THEN** the token starts with `agyt1z:`, contains only URL-safe base64 characters with no whitespace or `=` padding, is shorter than the pretty JSON, and decodes to an equivalent theme

#### Scenario: Rejecting oversized, malformed, or zip-bomb share strings before JSON parsing
- **WHEN** the decoder receives an input larger than 64 KiB, an invalid prefix or base64url alphabet/length, corrupted deflate bytes, or a compressed payload expanding past 256 KiB
- **THEN** decoding returns a structured `ThemeShareError` without panicking, allocating unbounded memory, or invoking JSON deserialization

### Requirement: Auto-detecting theme import with strict ID validation, safety checks, and atomic preset persistence
The theme importer SHALL auto-detect `agyt1z:` share strings versus JSON documents, enforce strict theme IDs matching `^[a-zA-Z0-9][a-zA-Z0-9._-]{0,63}$` without `".."`, inspect `lines`, `title.widgets`, and top-level `custom_commands` via `inspect_import_safety`, report user/built-in preset ID collisions, and atomically write `<presets-dir>/<id>.json`.

#### Scenario: Rejecting traversal IDs and flagging custom_command payloads
- **WHEN** an imported `.json` or `agyt1z:` theme uses an invalid ID (such as `../escape`, `a/b`, `.hidden`, `a..b`, or >64 chars) or includes a `custom_command` widget or top-level `custom_commands`
- **THEN** invalid IDs fail validation immediately before writing, and `custom_command` entries produce structured `ImportSafetyWarning` records so callers can block persistence unless explicitly confirmed

#### Scenario: Detecting collisions and atomically saving to presets directory
- **WHEN** a valid theme is saved into `<config-dir>/presets/` with a new ID versus an existing user preset file or built-in preset ID
- **THEN** collision inspection distinguishes new, existing user-file, and built-in-override states, refuses unforced overwrite of an existing user preset file, and writes validated JSON atomically via temp-file rename when permitted

### Requirement: Wave 3 three-phase atomic decomposition
Wave 3 (`epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`) SHALL decompose into three sequential, independently verifiable Tier 3 phase handoffs preserving the full parent wave prefix: `epic-5-themes-and-caps-wave-3-phase-1-theme-share-codec-and-cli`, `epic-5-themes-and-caps-wave-3-phase-2-builtin-pilled-themes-and-snapshots`, and `epic-5-themes-and-caps-wave-3-phase-3-tui-theme-export-import-modals`.

#### Scenario: Verifying Wave 3 phase handoff scaffolding
- **WHEN** Wave 3 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with `proposal` done, `isPlanningComplete: false`, and concrete file and test verification scopes tied back to `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`
