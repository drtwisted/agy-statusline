## ADDED Requirements

### Requirement: Portable JSON theme serialization unified with Preset schema
The theme-sharing codec SHALL serialize standalone themes (from either an active `Config` or an existing catalog `Preset`) into clean, pretty-printed `.json` compatible with `<config-dir>/presets/*.json`, stripping machine-local `_local` metadata and runtime `PresetSource` while preserving `id`, `name`, `description`, `tags`, `kind`, `lines`, optional `title`, and `visual_globals` (including caps, separators, `center_mode`, cap color overrides, and `palette`).

#### Scenario: Round-tripping an active config with caps and center-mode via JSON
- **WHEN** a user exports an active configuration carrying custom `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, `center_mode`, per-widget cap/separator overrides, and a `ThemePalette` as a portable `.json` theme
- **THEN** the output is valid pretty-printed JSON with `_local` omitted, loads cleanly via `list_presets`, and reproduces all visual globals, lines, and optional title identically on import

#### Scenario: Exporting a Color-kind theme omits layout lines and title
- **WHEN** a theme is exported with `kind: "color"` from either an active config or a built-in `Color` preset
- **THEN** the serialized theme preserves `visual_globals` (including `palette` and color globals) with empty `lines` and `title: null` so importing and applying it updates colors without replacing user widget lines

### Requirement: Compressed agyt1z share string codec with strict decompression guards
The theme-sharing codec SHALL encode portable themes as single-line `agyt1z:<base64url>` strings using pure-Rust raw deflate over minified theme JSON and RFC 4648 base64url without padding, and SHALL enforce a 64 KiB maximum encoded input size and a 256 KiB maximum decompressed byte limit before JSON parsing.

#### Scenario: Round-tripping a compound pilled theme through agyt1z share string
- **WHEN** a Compound theme with caps, palette, and multi-widget lines is encoded to `agyt1z:<payload>` and decoded back
- **THEN** the encoded token starts with `agyt1z:`, contains no whitespace or padding `=` characters, is materially shorter than the raw JSON, and decodes back to an equivalent theme

#### Scenario: Rejecting oversized, malformed, or zip-bomb share strings before JSON parsing
- **WHEN** the decoder receives an input exceeding 64 KiB, an invalid prefix or base64url sequence, corrupted deflate bytes, or a compressed payload whose inflated size exceeds 256 KiB
- **THEN** decoding fails deterministically with a structured error without panicking, allocating unbounded memory, or invoking JSON deserialization

### Requirement: Auto-detecting theme import with safety checks and preset persistence
The theme importer SHALL auto-detect whether raw input is an `agyt1z:` share string or a JSON theme document, validate safe filename-compatible theme IDs (rejecting path separators or traversal segments), inspect `lines`, `title.widgets`, and top-level `custom_commands` via `inspect_import_safety`, and atomically save validated themes into `<config-dir>/presets/<id>.json`.

#### Scenario: Blocking unsafe custom_command definitions and path-traversal IDs
- **WHEN** an imported `.json` or `agyt1z:` theme contains a `custom_command` widget or declares an invalid ID such as `../escape` or `dir/theme`
- **THEN** path-traversal IDs are rejected unconditionally, and `custom_command` entries surface structured safety warnings that block saving unless explicitly confirmed by the caller

#### Scenario: Detecting preset ID collisions before overwriting user files
- **WHEN** an imported theme targets an `id` whose `<config-dir>/presets/<id>.json` file already exists (or matches a built-in preset ID)
- **THEN** the importer reports the collision status cleanly so CLI callers can require `--force` or `--id <new-id>` and TUI callers can surface an inline warning before saving

### Requirement: Wave 3 three-phase atomic decomposition
Wave 3 (`epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`) SHALL decompose into three sequential, independently verifiable Tier 3 phase handoffs preserving the full parent wave prefix: `epic-5-themes-and-caps-wave-3-phase-1-theme-share-codec-and-cli`, `epic-5-themes-and-caps-wave-3-phase-2-builtin-pilled-themes-and-snapshots`, and `epic-5-themes-and-caps-wave-3-phase-3-tui-theme-export-import-modals`.

#### Scenario: Verifying Wave 3 phase handoff scaffolding
- **WHEN** Wave 3 planning completes and active OpenSpec changes are listed
- **THEN** all three proposal-only Tier 3 phase changes exist under `openspec/changes/` with `proposal` done, `isPlanningComplete: false`, and concrete file and test verification scopes tied back to `epic-5-themes-and-caps-wave-3-theme-sharing-and-pills`
