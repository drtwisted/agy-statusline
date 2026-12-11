# Design

## Context

See `proposal.md` for motivation and parent design context in `openspec/changes/wave-2-configuration-system/design.md`.

Phase 1 delivered `src/config/schema.rs` (`Config`, `LineConfig`, `TitleConfig`, `GlobalConfig`, `WidgetInstance`, `widget_ids`, `Config::default()`) and Phase 2 delivered `src/config/{paths,migrate,io}.rs` (`presets_dir_for_config`, `migrate_raw_value`). Phase 3 completes Wave 2 by adding built-in/user presets (`F4`) and portable export plus Replace/Merge import (`F6`) with zero new crate dependencies and `unsafe_code = "deny"`.

## Goals / Non-Goals

**Goals:**
- Ship 6 embedded built-in presets (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) validated by tests.
- Scan `<config-dir>/presets/*.json` on demand with deterministic ordering, built-in override support, and fault-tolerant diagnostics.
- Implement pure in-memory `apply_preset` with `PresetApplyScope` + `include_title: false` default and explicit `PresetNotice::TitlePreserved` user-facing notices.
- Implement `export_portable`, `import_config` (`Replace` & RFC 7396 `Merge`), and `inspect_import_safety` for v2 `custom_command` (`D4`) hooks.

**Non-Goals:**
- Executing preset scanning during piped `statusLine` / `--title` startup (presets are loaded on demand by TUI/CLI subcommands only).
- Rendering TUI dialogs or prompting interactively for `custom_command` confirmation (Waves 7–8 consume the structured notices and safety warnings exposed here).
- Persisting preset applications automatically to disk (`apply_preset` and `import_config` are pure in-memory transforms; callers save via Phase 2's `save_config`).

## Decisions

### Decision 1: Preset Data Model, Built-In Lineup & User File Format (`src/config/presets.rs`)
- **Choice:**
  - `PresetSource`: `BuiltIn` | `User { path: PathBuf }`.
  - `VisualGlobals`: the visual subset of `GlobalConfig` (`default_padding`, `default_separator`, `inherit_colors`, `global_bold`, `minimalist`, `fg`, `bg`).
  - `Preset`: `{ id, name, description, tags: Vec<String>, source: PresetSource, lines: Vec<LineConfig>, title: Option<TitleConfig>, visual_globals: VisualGlobals }`.
  - **6 built-in presets** returned by `builtin_presets()`:
    1. `default` — matches `Config::default()` exactly (1-line balanced, ASCII/standard-Unicode safe).
    2. `minimal` — 1-line low-noise (`minimalist: true`, `agent_state`, `cwd`, `git_status`, `flex_spacer`, `model`, `context_window`).
    3. `compact` — 1-line narrow-terminal (40–80 cols, tight padding `0`, `raw: true`, explicit truncation priorities, `agent_state`, `tool_confirmation`, `cwd`, `git_status`, `flex_spacer`, `context_window`).
    4. `detailed` — 2-line power-user Antigravity telemetry (L1: `agent_state`, `tool_confirmation`, `cwd`, `git_status`, `git_worktree`, `flex_spacer`, `activity`, `session_clock`; L2: `model`, `context_bar`, `tokens`, `quota`, `cost`, `flex_spacer`, `modes`, `memory`).
    5. `high-contrast` — 1-line Basic 16-color, `global_bold: true`, no dim styling, bold high-visibility colors.
    6. `nerd-font` — tagged `["1-line", "nerd-font"]`, using Nerd Font glyphs in widget `options` (e.g., `"icon": "\u{e0a0}"` for git, `"\u{f07b}"` for cwd, `"\u{f2db}"` for model, `"\u{f017}"` for clock) and separators.
  - **User preset files (`<config-dir>/presets/*.json`):** Deserialize via a forgiving `UserPresetFile` struct supporting optional `id` (defaults to file stem), optional `name` (defaults to `id`), optional `description`, optional `tags`, `lines`, optional `title`, and `visual_globals` (accepting either `"visual_globals"` or `"globals"` so exported configs or minimal preset files both work easily!).
  - **Catalog ordering (`list_presets(presets_dir: Option<&Path>)`):** Start with the 6 built-ins in canonical order; read `*.json` files from `presets_dir` sorted by filename; if a user preset's `id` matches a built-in, replace that built-in slot in-place with `PresetSource::User { path }`; otherwise append extra user presets sorted by `id`. Malformed JSON or unreadable `.json` files produce `PresetDiagnostic { path, message }` and never abort catalog loading.
- **Rationale:** Gives Wave 8's Themes tab instant offline built-ins (including a first-class Nerd Font preset) plus zero-friction custom JSON presets in `<config-dir>/presets/` with clean override semantics and crash safety.

### Decision 2: Non-Destructive `apply_preset` with Default Title Preservation & Notice
- **Choice:**
  - `PresetApplyScope`: `LayoutAndVisual` (default), `VisualOnly`, `FullReset`.
  - `PresetApplyOptions { pub scope: PresetApplyScope, pub include_title: bool }` with `Default` yielding `LayoutAndVisual` and `include_title: false`.
  - `PresetNotice`: `TitlePreserved { preset_id: String, message: String }`.
  - `PresetApplyResult { pub config: Config, pub notices: Vec<PresetNotice> }`.
  - Behavior:
    - `LayoutAndVisual`: replaces `lines` and visual fields on `globals`; preserves `color_level`, `number_format`, `globals.extra`, and root `extra`. Replaces `title` ONLY if `options.include_title && preset.title.is_some()`. If `!options.include_title && preset.title.is_some()`, preserves `current.title` and pushes `PresetNotice::TitlePreserved` with a clear user-facing note (e.g., `"Window title layout was kept unchanged; enable 'Include window title' to apply preset '<id>'s paired title strip."`).
    - `VisualOnly`: updates only visual fields on `globals` (preserving `lines`, `title`, `color_level`, `number_format`, and `extra`); if `options.include_title && preset.title.is_some()`, also updates `title`.
    - `FullReset`: resets `globals` (including `color_level`, `number_format`, and clearing `extra`), replaces `lines`, and preserves `title` unless `options.include_title` is `true` (emitting `TitlePreserved` when skipped so title preservation stays consistent unless explicitly requested).
- **Rationale:** Guarantees a user's hand-tuned `--title` bar is never silently overwritten when previewing or applying themes, while returning a structured notice Wave 8/CLI can display immediately.

### Decision 3: Portable Export, Replace vs. RFC 7396 Merge Import & `D4` Safety Hook (`src/config/transfer.rs`)
- **Choice:**
  - `LOCAL_METADATA_KEY = "_local"`: `export_portable(config: &Config)` converts `config` to `serde_json::Value`, strips any `_local` key at the root object (if present in `extra`), ensures `"schemaVersion": CURRENT_SCHEMA_VERSION`, and formats with `serde_json::to_string_pretty` + `\n`.
  - `ImportMode`: `Replace` | `Merge`.
  - `ImportSafetyWarning { pub location: String, pub widget_type: String, pub summary: String }`.
  - `inspect_import_safety(raw: &serde_json::Value) -> Vec<ImportSafetyWarning>`:
    - Inspects `lines[i].widgets[j]` (and legacy `lines[i][j]`) and `title.widgets[j]` for `"type": "custom_command"`.
    - Inspects top-level `"custom_commands"` (non-null/non-empty) if present.
    - Returns structured warnings in deterministic order.
  - `import_config(current: &Config, raw_json: &str, mode: ImportMode) -> Result<ImportResult, TransferError>`:
    1. Parse `raw_json` into `serde_json::Value` (must be a JSON object).
    2. Run `migrate_raw_value` when `mode == Replace`, OR when `mode == Merge` and `raw` declares `schemaVersion` (rejecting unsupported future versions > 1 in both modes, and normalizing legacy `lines: [[...]]` if present in a Merge patch too!).
    3. Strip any `_local` root key from the imported value.
    4. Run `inspect_import_safety` on the normalized imported value to collect `safety_warnings`.
    5. Apply mode:
       - `Replace`: deserialize normalized value directly into `Config`.
       - `Merge`: convert `current` via `serde_json::to_value(current)`, apply RFC 7396 recursive merge (`merge_patch(&mut base, patch)` — where object keys absent in `patch` stay untouched, keys with `Value::Null` are removed from `base` so serde restores `None`/schema defaults, nested objects recurse, and primitives/arrays overwrite wholesale), ensure `"schemaVersion": CURRENT_SCHEMA_VERSION`, and deserialize back into `Config`.
    6. Return `ImportResult { config, migrated_from, safety_warnings }`.
- **Rationale:** RFC 7396 JSON Merge Patch cleanly handles the exact "omitted vs. explicit default vs. explicit `null` reset" matrix without duplicating `Config` into parallel patch structs, and reuses Phase 2's `migrate_raw_value` so old exports upgrade seamlessly.

## Risks / Trade-offs

- **RFC 7396 Merge Patch on a `globals.global_bold: false` when `current` had `global_bold: true`** -> Because `serde_json::to_value(current)` serializes `global_bold: true`, and `patch` has `global_bold: false` (a non-null JSON boolean), `merge_patch` overwrites `base["globals"]["global_bold"] = false`, which deserializes cleanly as `false`. Conversely, omitting `global_bold` leaves `true` untouched, and setting `global_bold: null` deletes the key so `#[serde(default)]` restores `false`!
- **Partial Merge patch omitting `schemaVersion` vs. legacy v0 Replace payload** -> In `Replace` mode, missing `schemaVersion` triggers `v0 -> v1` migration (reporting `migrated_from: Some(0)`). In `Merge` mode, a partial snippet like `{"globals": {"global_bold": false}}` naturally omits `schemaVersion` and shouldn't be treated as a legacy v0 file—only an explicit `schemaVersion: 0` or legacy `lines: [[...]]` triggers migration, while explicit `schemaVersion > 1` is still rejected!
