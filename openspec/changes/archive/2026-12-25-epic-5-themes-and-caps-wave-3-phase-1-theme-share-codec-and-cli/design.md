# Design

## Context

See `proposal.md` and parent wave `openspec/changes/epic-5-themes-and-caps-wave-3-theme-sharing-and-pills/design.md`. `agy-statusline` already provides `Preset`, `VisualGlobals` (including Wave 1 `start_cap`, `end_cap`, `start_cap_fg`, `end_cap_fg`, `center_mode`), `UserPresetFile`, `list_presets`, `presets_dir_for_config`, `inspect_import_safety`, and `save_config`. Phase 1 builds the standalone theme sharing codec and CLI commands consumed by Phase 3's TUI modals.

## Goals / Non-Goals

**Goals:**
- Keep `Cargo.toml` lean (`opt-level = "s"`, `unsafe_code = "deny"`) with pure-Rust `miniz_oxide = { version = "0.8", default-features = false, features = ["with-alloc"] }` and an in-tree RFC 4648 base64url codec.
- Provide one authoritative `ShareableTheme` representation in `src/config/theme_share.rs` loadable directly by `list_presets`.
- Expose clean, non-interactive `agy-statusline theme export` and `agy-statusline theme import` subcommands with full safety, collision, and non-TTY argument routing parity.

**Non-Goals:**
- Built-in pilled presets (Phase 2).
- TUI `Themes` Export/Import modals and OSC 52 clipboard output (Phase 3).

## Decisions

### 1. `ShareableTheme` Wire Format & Defaults
`ShareableTheme` serializes as a JSON object directly compatible with `UserPresetFile` (`src/config/presets.rs`):
- `id: String` (default `"custom-theme"` when exporting active config without `--id`)
- `name: String` (default `"Custom Theme"` when exporting active config without `--name`)
- `description: String` (default `"Exported custom theme."` when omitted)
- `tags: Vec<String>` (omitted when empty)
- `kind: ThemeKind` (`compound` default)
- `lines: Vec<LineConfig>` (empty for `ThemeKind::Color`; omitted when empty on `Color` or serialized cleanly)
- `title: Option<TitleConfig>` (omitted when `None`; only included for active-config export when `include_title` is `true` and `kind != Color`)
- `visual_globals: VisualGlobals` (omits non-visual fields like `use_theme_bg`, `nerd_font`, `color_level`, `number_format`, and `_local`)

### 2. `agyt1z:` Encoding, Base64url, and Decompression Guards
- Prefix: `THEME_SHARE_PREFIX = "agyt1z:"`.
- Encode: minify `ShareableTheme` via `serde_json::to_vec`, compress with `miniz_oxide::deflate::compress_to_vec(&json, 6)` (raw deflate, level 6), encode with in-tree RFC 4648 URL-safe base64 without `=` padding, prepend `"agyt1z:"`.
- Decode:
  1. Trim surrounding ASCII whitespace; reject if `trimmed.len() > MAX_THEME_SHARE_ENCODED_BYTES` (`64 * 1024`).
  2. Strip `"agyt1z:"`; decode base64url (reject invalid characters, padding, or `len % 4 == 1`, plus non-zero trailing bits).
  3. Inflate via `miniz_oxide::inflate::decompress_to_vec_with_limit(&compressed, MAX_THEME_SHARE_DECOMPRESSED_BYTES)` (`256 * 1024`), mapping `TINFLStatus::HasMoreOutput` to `ThemeShareError::DecompressedTooLarge`.
  4. Parse UTF-8 -> `serde_json::Value` -> strip `_local` -> `inspect_import_safety` -> deserialize `ShareableTheme` -> validate `id` and `lines` (non-color themes require `lines`).

### 3. Strict ID Validation & Atomic Preset Persistence
- `validate_theme_id(id: &str)` requires non-empty ASCII length `1..=64`, starting with `[a-zA-Z0-9]`, remaining bytes in `[a-zA-Z0-9._-]`, and `!id.contains("..")`.
- `inspect_theme_collision(presets_dir, id)` reports:
  - `user_file_exists`: `<presets_dir>/<id>.json` already exists on disk.
  - `overrides_builtin`: `builtin_presets().iter().any(|p| p.id == id)`.
- `save_theme_preset(presets_dir, theme, overwrite_existing)` creates `presets_dir` if needed, refuses if `user_file_exists && !overwrite_existing`, and writes `<presets_dir>/<id>.json` atomically using a unique sibling temp file + rename (matching `src/config/io.rs`).

### 4. CLI Subcommand Routing (`src/cli/theme_cmd.rs` + `src/cli/mod.rs`)
- Add `Command::Theme(ThemeArgs)` in `src/cli/mod.rs` and recognize `"theme"` in `args_have_known_subcommand` so invalid flags under non-TTY `stdin` exit `2` cleanly.
- `theme export`:
  - `--preset <id>` loads from `list_presets(Some(&presets_dir))` (fails if not found); rejects combining `--preset` with active-config-only flags? Actually allow overriding `--id`/`--name`/`--description` or simply apply metadata overrides if explicitly passed, and use the preset's own fields by default!
  - Without `--preset`: loads active config via `load_config(&config_path)`, refuses `ConfigStatus::Degraded`, builds `ShareableTheme` via `ShareableTheme::from_config`.
  - `--format <json|share>` (default `json`) writes to `--output <path>` or `stdout` (always ending with `\n`).
- `theme import <source|->`:
  - Auto-detection order:
    1. If `<source> == "-"`: read `stdin` up to `MAX_IMPORT_STDIN_BYTES`.
    2. Else if `<source>.trim_start().starts_with("agyt1z:")`: treat `<source>` directly as an inline share string!
    3. Else read file at `<source>` (accepting either `.json` or a text file containing an `agyt1z:` token).
  - Apply `--id <new-id>` override if provided, validate ID strictly, check `safety_warnings` against `--allow-custom-commands`, check collision against `--force`, atomically save to `presets_dir/<id>.json`.
  - If `--apply`: load active config (refusing degraded unless clean, preserving `_local`), run `apply_preset` with `--apply-scope` (default `layout-and-visual`) and `--include-title`, and persist via `save_config`.

## Risks / Trade-offs

- **New crate in `Cargo.lock` (`miniz_oxide`) → Mitigation:** Pin `default-features = false, features = ["with-alloc"]` and verify `cargo clippy --all-targets -- -D warnings` and `cargo test` succeed cleanly under `unsafe_code = "deny"`.
- **Ambiguous CLI `<source>` when a malformed `agyt1z:` string is passed directly vs a missing filename → Mitigation:** Anything starting with `agyt1z:` (after trim) routes directly to the share-string decoder so users get a clear codec error instead of `No such file or directory`.
