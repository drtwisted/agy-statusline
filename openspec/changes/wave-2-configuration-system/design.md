# Design

## Context

See `proposal.md` for motivation and parent architecture context in `openspec/changes/agy-statusline-architecture/`.

Wave 1 established the `agy-statusline` Rust crate (`edition = "2024"`, MSRV `1.85.0`, `unsafe_code = "deny"`, `serde` + `serde_json` already in `Cargo.toml`) with a dedicated `src/config/` module and a `<20ms` p95 piped cold-start latency budget. Because Antigravity CLI disables a custom status line after 30 consecutive non-zero exits, `src/config/` must be pure-Rust, fast to parse, completely panic-free on bad input, and strictly non-destructive when user settings on disk are malformed or from a newer binary version.

Downstream Waves 5 (Widget System), 6 (Layout & Rendering Engine), 7 (CLI Entrypoint), and 8 (Interactive Workbench TUI) all read and mutate the single `Config` model defined here.

## Goals / Non-Goals

**Goals:**
- Define a stable, versioned (`schemaVersion: 1`) JSON schema and Rust data model in `src/config/` with lossless forward-compatibility for v2 features (`E4` gradients, `E8` powerline, `D4` custom commands, `C4` Git PR/CI, `B2`–`B5` transcript widgets).
- Provide zero-config defaults, deterministic cross-platform path resolution, versioned migrations with pre-migration backups, and symlink-preserving atomic saves.
- Implement Safe Config Recovery (`F8`) guaranteeing broken configs are never silently overwritten and surface `[!CFG]` in piped `statusLine` mode while keeping `--title` clean.
- Ship 6 embedded built-in presets (`default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`) plus fault-tolerant `<config-dir>/presets/*.json` scanning and non-destructive `apply_preset` semantics (preserving `title` unless requested, with an explicit user-facing notice).
- Provide portable JSON export, Replace vs. RFC 7396 Merge import (`F6`), and a pre-import safety hook for future v2 `custom_command` (`D4`) entries.
- Decompose Wave 2 into 3 atomic Phase Implementation OpenSpec changes (`wave-2-phase-1-*` through `wave-2-phase-3-*`).

**Non-Goals:**
- Implementing widget evaluation logic, option UI schemas, or mock payload rendering (Wave 5).
- Rendering ANSI output, calculating grapheme widths, or formatting numbers at render time (Wave 6).
- Parsing CLI flags or printing `doctor` diagnostics (Wave 7 — Wave 2 only accepts a resolved `Option<&Path>` override and returns structured diagnostics).
- Managing `~/.gemini/antigravity-cli/settings.json` (Wave 4 — Host Integration Bridge).
- Executing custom shell commands (`D4`) or rendering gradients/Powerline (`E4`, `E8`) — Wave 2 only reserves schema slots and safety inspection hooks.

## Decisions

### Decision 1: Structured `schemaVersion: 1` JSON Schema with Lossless `extra` Maps
- **Choice:** Represent the configuration as:
  ```text
  Config {
    schema_version: u32,                     // JSON: "schemaVersion" (current: 1)
    lines: Vec<LineConfig>,                  // object per line: { widgets, extra }
    title: TitleConfig,                      // { widgets, separator, max_length, extra }
    globals: GlobalConfig,                   // padding, separator, inherit_colors, global_bold,
                                             // minimalist, fg, bg, color_level, number_format, extra
    extra: BTreeMap<String, Value>,          // #[serde(flatten)] top-level v2 extension slots
  }

  WidgetInstance {
    id: Option<String>,
    widget_type: String,                     // JSON: "type" (canonical snake_case IDs)
    fg: Option<ColorSpec>,                   // Basic16 | Ansi256(u8) | Truecolor { r, g, b }
    bg: Option<ColorSpec>,
    bold: Option<bool>,
    dim: Option<bool>,
    dim_parens: Option<bool>,
    raw: Option<bool>,
    merge: Option<MergeMode>,                // Off | Merge | MergeNoPadding
    number_format: Option<NumberFormatConfig>, // mode: Precise|Compact|Whole, decimals: Option<u8>
    hide_when: Vec<HideCondition>,           // Zero, NoVcs, NoData, Empty, DefaultValue, Idle, MergeTargetHidden
    priority: Option<u8>,
    options: BTreeMap<String, Value>,        // widget-specific typed options decoded by Wave 5
    extra: BTreeMap<String, Value>,          // #[serde(flatten)] per-widget v2 slots (e.g. gradient)
  }
  ```
  Establish canonical `snake_case` widget type ID constants (`agent_state`, `tool_confirmation`, `model`, `context_window`, `context_bar`, `tokens`, `quota`, `cost`, `activity`, `modes`, `session_info`, `cwd`, `terminal_width`, `session_clock`, `git_status`, `git_worktree`, `git_remote`, `custom_text`, `separator`, `flex_spacer`, `link`, `memory`) as string constants so Wave 2 presets and Wave 5 widgets share one naming contract without coupling Wave 2 to Wave 5 implementations.
- **Rationale:**
  - Object-based `LineConfig` (instead of bare `Vec<Vec<WidgetInstance>>`) gives v2 per-line gradients (`E4`) and Powerline alignment (`E8`) a clean home without breaking v1 schemas.
  - Free-form `options: BTreeMap<String, Value>` keeps `src/config` decoupled from Wave 5's per-widget option structs while ensuring deterministic key ordering on serialization (`BTreeMap`) and lossless preservation of unknown v2 options.
  - `#[serde(flatten)] extra: BTreeMap<String, Value>` at top-level, line, title, globals, and widget levels guarantees unknown fields from newer versions survive save round-trips.
- **Alternatives Considered:**
  - *Bare `lines: WidgetInstance[][]`*: Slightly shorter JSON, but cannot hold per-line metadata (`gradient`, `powerline`) cleanly without a breaking schema v2 migration.
  - *Statically-typed Rust `enum WidgetOptions` inside Wave 2*: Couples Wave 2 tightly to every Wave 5 widget before Wave 5 is designed and breaks unknown future widget types.

### Decision 2: Cross-Platform Path Precedence, Migrations & Symlink-Preserving Atomic Saves
- **Choice:**
  - **Path resolution precedence:**
    1. Explicit CLI override (`--config <path>` passed into the resolver)
    2. `AGY_STATUSLINE_CONFIG` environment variable (if non-empty)
    3. `$XDG_CONFIG_HOME/agy-statusline/settings.json` (if `XDG_CONFIG_HOME` is non-empty on any platform)
    4. Platform fallback: `$HOME/.config/agy-statusline/settings.json` on macOS/Linux; `%APPDATA%\agy-statusline\settings.json` on Windows (pure stdlib `std::env` resolution — zero extra OS crate dependencies).
  - **Migrations:** Inspect raw JSON `schemaVersion` before typed deserialization:
    - Missing `schemaVersion` or `0` -> run `v0 -> v1` normalizer.
    - `schemaVersion == 1` -> current, load directly.
    - `schemaVersion > 1` -> fail cleanly into `ConfigStatus::Degraded(ConfigError::UnsupportedVersion { found, max_supported: 1 })` without touching disk.
    - Whenever a migration upgrades an on-disk file, write a sibling backup (`settings.json.v<old>.bak`, or timestamped if already present) before atomically persisting the migrated file.
  - **Atomic symlink-preserving save:**
    - Resolve symlinks on the target path to its real destination path (handling both existing targets and dangling symlinks whose parent directory exists).
    - Create parent directories if missing, write pretty-printed JSON to a unique temp file in the real target's parent directory, `sync_all()`, and atomically `fs::rename` over the real target.
- **Rationale:** Dotfiles managers (GNU Stow, Chezmoi, Nix/Home Manager) symlink `~/.config/agy-statusline/settings.json`; naive temp-and-rename on the symlink path replaces the symlink with a regular file and breaks the user's dotfiles repo. Using `std::env` avoids adding extra crates to the hot piped cold-start path.
- **Alternatives Considered:**
  - *macOS `~/Library/Application Support/agy-statusline/settings.json`*: Inconsistent with CLI developer tools (and Antigravity CLI's own `~/.gemini/antigravity-cli/settings.json`) and harder to edit/symlink in dotfiles.
  - *Direct `fs::write`*: Risk of truncated/empty `settings.json` on crash or concurrent invocation.

### Decision 3: Safe Config Recovery (`F8`) & Degraded-Mode Indicator
- **Choice:**
  - `load_config(path)` returns `ConfigLoadResult { config: Config, path: PathBuf, status: ConfigStatus }`, where `ConfigStatus` is `Healthy`, `DefaultNewFile` (file absent), `Migrated { from_version, backup_path }`, or `Degraded(ConfigDiagnostic)`.
  - `ConfigDiagnostic` carries `path`, `kind` (`IoError`, `ParseError`, `ValidationError`, `UnsupportedVersion`), human-readable `message`, `requires_overwrite_confirmation: true`, and `piped_badge: &'static str` set to `"[!CFG]"`.
  - **Piped `statusLine` contract:** Wave 6/7 prepends `"[!CFG]"` (bold warning style) on line 1 when `status` is `Degraded`.
  - **Piped `--title` contract:** Window title output stays clean (does not inject `"[!CFG]"`), avoiding noisy terminal tab titles while `doctor` and TUI surface the full diagnostic.
  - **Save guard (`save_config`):** Refuses to overwrite a degraded target unless `SaveOptions { allow_overwrite_corrupt: true }` is explicitly passed (after TUI user confirmation), and even when confirmed, copies the existing broken file to `<file>.corrupt.<unix_ts>.bak` before atomically saving.
- **Rationale:** `"[!CFG]"` is 6 ASCII columns wide, renders identically on every terminal and narrow 40-column view without Nerd Font or Unicode double-width ambiguity, and guarantees zero silent data loss.
- **Alternatives Considered:**
  - *Unicode `⚠ CFG` badge*: Risk of 1-cell vs 2-cell width mismatch across terminal emulators.
  - *Auto-renaming broken `settings.json` on piped render*: Mutating disk during a background 300ms render poll surprises users and violates non-destructive read semantics.

### Decision 4: Built-in & User Presets (`F4`) with Default Title Preservation & Notice
- **Choice:**
  - Model presets with `Preset { id, name, description, tags: Vec<String>, source: PresetSource, lines: Vec<LineConfig>, title: Option<TitleConfig>, visual_globals: VisualGlobals }`, where `PresetSource` is `BuiltIn` or `User { path: PathBuf }`.
  - **6 embedded built-in presets** compiled into the binary (validated by unit tests):
    1. `default` — 1-line balanced, ASCII/standard-Unicode safe (zero-config fallback)
    2. `minimal` — 1-line low-noise (`minimalist: true`)
    3. `compact` — 1-line narrow-terminal (40–80 cols), raw values, tight priorities
    4. `detailed` — 2-line power-user Antigravity telemetry showcase
    5. `high-contrast` — 1-line Basic 16-color, bold hierarchy, no dim text
    6. `nerd-font` — rich Nerd Font glyph layout, tagged `"nerd-font"` for explicit opt-in
  - **User presets scanning (`<config-dir>/presets/*.json`):** `list_presets(config_dir)` returns `PresetCatalog { presets, diagnostics }`. Valid user preset JSON files are loaded alongside built-ins (sorted deterministically; if a user preset shares an ID with a built-in, the user preset overrides it with `PresetSource::User` so users can customize built-in themes cleanly), while invalid JSON/IO failures produce non-fatal `PresetDiagnostic` warnings without breaking catalog loading.
  - **Non-destructive `apply_preset(&current, &preset, options)`:**
    - `PresetApplyOptions { scope: PresetApplyScope, include_title: bool }` defaulting to `PresetApplyScope::LayoutAndVisual` and `include_title: false`.
    - Updates `lines` (for `LayoutAndVisual` / `FullReset`) and visual `globals` (`default_padding`, `default_separator`, `inherit_colors`, `global_bold`, `minimalist`, `fg`, `bg`), while preserving `color_level`, `number_format`, and unrelated `extra` unless `scope == FullReset`.
    - **Leaves `title` untouched when `include_title == false`** and returns `PresetApplyResult { config, notices: Vec<PresetNotice> }`. When `preset.title.is_some()` and `!options.include_title`, emits `PresetNotice::TitlePreserved` with a clear user-facing message (e.g., *"Window title layout was kept unchanged; enable 'Include window title' to apply this preset's paired title strip."*), ensuring Wave 8 TUI and CLI callers surface that note to the user.
- **Rationale:** Embeds zero-I/O defaults while giving power users immediate file-based custom presets in `<config-dir>/presets/`, satisfies Nerd Font users explicitly without breaking ASCII terminals by default, and prevents preset switching from unexpectedly clobbering a hand-tuned `--title` strip while making the behavior transparent.
- **Alternatives Considered:**
  - *Always replacing `title` on preset apply*: Unexpectedly wipes custom terminal tab titles when browsing status bar themes.
  - *Deferring `<config-dir>/presets/*.json` to v2*: Unnecessary delay given lightweight directory scanning on interactive/CLI demand (piped render mode never scans `presets/`).

### Decision 5: Portable Export, Replace vs. RFC 7396 Merge Import (`F6`) & `D4` Safety Hook
- **Choice:**
  - **Export (`export_portable(&Config)`):** Serializes a clean, pretty-printed versioned JSON document containing only portable user configuration (no runtime diagnostics, file paths, or machine-local state).
  - **Import (`import_config(&current, json_str, mode)`):**
    - Parses raw `serde_json::Value` first, runs schema migration on the raw JSON if needed (rejecting unsupported future `schemaVersion`).
    - **Replace mode:** Validates and deserializes the migrated JSON as a complete `Config`, replacing `current`.
    - **Merge mode:** Applies **RFC 7396 JSON Merge Patch** recursively onto `serde_json::to_value(current)` before deserializing back into `Config`:
      - Key omitted in import -> existing value untouched.
      - Key present with concrete value (even equal to default) -> overwrites existing value.
      - Key explicitly set to `null` -> removes/resets optional or defaulted field back to `None` / schema default.
      - Arrays (`lines`, `title.widgets`, `hide_when`) -> replaced wholesale when present, preserved when omitted.
  - **Pre-import safety hook (`inspect_import_safety(&Value)`):** Scans `lines` and `title.widgets` (and top-level extensions) for `type == "custom_command"` (`D4`) or executable command definitions, returning `Vec<ImportSafetyWarning>` so Wave 7/8 callers can prompt for explicit confirmation before activating imported executable widgets in v2.
- **Rationale:** Operating on `serde_json::Value` with RFC 7396 avoids duplicating the entire `Config` struct into parallel `Option<Option<T>>` patch types while unambiguously distinguishing omitted keys from explicit resets.
- **Alternatives Considered:**
  - *Typed `PartialConfig` patch struct*: High maintenance overhead and easy to drift as fields evolve.
  - *Deep-merging widget arrays by index*: Produces surprising hybrid lines when source and target have different line counts or widget orderings.

### Decision 6: Atomic Phase Decomposition (Wave 2 -> Phases 1–3)
Decompose Wave 2 implementation into three sequential, cohesive, independently testable OpenSpec changes:
1. **`wave-2-phase-1-config-schema-and-defaults`** — Core Rust types in `src/config/schema.rs` & `src/config/mod.rs` (`Config`, `LineConfig`, `TitleConfig`, `GlobalConfig`, `WidgetInstance`, `ColorSpec`, `MergeMode`, `NumberFormatConfig`, `HideCondition`, canonical widget ID constants, v2 `extra` preservation, zero-config `default` config) + comprehensive serde round-trip and forward-compatibility unit tests.
2. **`wave-2-phase-2-persistence-migrations-and-recovery`** — Cross-platform path resolver (`src/config/paths.rs`), schema version migration runner with pre-migration backups (`src/config/migrate.rs`), symlink-preserving atomic persistence and Safe Config Recovery `F8` (`src/config/io.rs`: `ConfigLoadResult`, `ConfigStatus::Degraded`, `[!CFG]` badge contract, `requires_overwrite_confirmation`, `.corrupt.<timestamp>.bak` backup) + temp-dir/symlink/corruption tests.
3. **`wave-2-phase-3-presets-and-import-export`** — Presets system `F4` (`src/config/presets.rs`: 6 built-in presets including `nerd-font`, `<config-dir>/presets/*.json` fault-tolerant scanner, `apply_preset` preserving `title` by default with `PresetNotice::TitlePreserved`) and portable Import/Export `F6` (`src/config/transfer.rs`: portable export, Replace vs. RFC 7396 Merge import, `D4` pre-import safety inspection hook) + unit/integration tests.

## Risks / Trade-offs

- **Cold-start overhead from preset scanning** -> Mitigated by keeping `list_presets` strictly on-demand (used by TUI / CLI utility subcommands, NEVER invoked during piped `statusLine` or `--title` renders).
- **Widget ID drift between Wave 2 presets and Wave 5 catalog** -> Mitigated by exporting canonical `pub mod widget_ids` string constants from `src/config/schema.rs` so Wave 5 imports and validates against the exact same IDs at compile time.
- **RFC 7396 `null` reset on non-optional fields in Merge import** -> Mitigated by having the merge normalizer drop `null` entries from the merged JSON object so serde's `#[serde(default)]` seamlessly restores the schema default for both `Option<T>` and non-optional defaulted fields.
- **Symlink cycles or broken symlinks during atomic save** -> Mitigated by bounding symlink resolution depth (e.g., max 40 hops, matching OS `ELOOP`) and handling dangling symlinks by resolving the symlink target relative to the symlink's parent directory.
