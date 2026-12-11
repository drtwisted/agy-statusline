# Design

## Context

See `proposal.md` for motivation and parent design context in `openspec/changes/wave-2-configuration-system/design.md`.

`src/config/mod.rs` is currently an empty placeholder module created in Wave 1. `Cargo.toml` already includes `serde` (with `derive`) and `serde_json`, enforces `unsafe_code = "deny"`, and targets Rust edition 2024 (MSRV `1.85.0`). Phase 1 implements the pure, I/O-free configuration data model and zero-config defaults so Phase 2 (persistence/migrations/recovery), Phase 3 (presets/import-export), and downstream Waves 5–8 can build directly against stable Rust types.

## Goals / Non-Goals

**Goals:**
- Implement all v1 schema structs/enums and serde codecs in `src/config/schema.rs` and re-export them cleanly from `src/config/mod.rs`.
- Pin canonical v1 widget type ID constants (`pub mod widget_ids`) shared with Phase 3 presets and Wave 5 widgets.
- Guarantee deterministic serialization order (`BTreeMap`) and lossless preservation of unknown v2 fields (`#[serde(flatten)]`).
- Provide an ASCII/standard-Unicode-safe `Config::default()` ready for zero-config startup and degraded-mode fallback.

**Non-Goals:**
- Filesystem reads/writes, path resolution, migrations, or degraded-mode disk diagnostics (Phase 2).
- Multi-preset catalog, `<config-dir>/presets/` scanning, or JSON Merge Patch import/export (Phase 3).
- Adding any new external crate dependencies to `Cargo.toml`.

## Decisions

### Decision 1: Module Layout & Re-Exports (`src/config/schema.rs` + `src/config/mod.rs`)
- **Choice:** Place all schema structs, enums, constants, custom serde codecs, and `Default` implementations in `src/config/schema.rs`, and publicly re-export them from `src/config/mod.rs` (`pub mod schema; pub use schema::*;`).
- **Rationale:** Keeps `src/config/` cleanly separated across Wave 2's 3 phases (`schema.rs` in Phase 1; `paths.rs`, `migrate.rs`, `io.rs` in Phase 2; `presets.rs`, `transfer.rs` in Phase 3) while giving downstream waves concise imports (`agy_statusline::config::{Config, WidgetInstance, widget_ids}`).
- **Alternative Considered:** Putting everything in a single `src/config/mod.rs`. Rejected because Phase 2 and Phase 3 would create a sprawling single file.

### Decision 2: Ergonomic Custom Serde Codecs for `ColorSpec` and `PaddingSpec`
- **Choice:**
  - `ColorSpec` enum:
    - `Basic(BasicColor)` — 16 standard ANSI colors (`black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `white`, `bright_black`, `bright_red`, `bright_green`, `bright_yellow`, `bright_blue`, `bright_magenta`, `bright_cyan`, `bright_white`, case-insensitive on deserialize, canonical lowercase `snake_case` on serialize).
    - `Ansi256(u8)` — accepts JSON integer `0..=255` OR string `"ansi256:<0..=255>"`; serializes compactly as integer `0..=255` (or wait: serializing as integer `0..=255` is unambiguous, concise, and parses cleanly back into `Ansi256(u8)`!).
    - `Rgb { r: u8, g: u8, b: u8 }` — accepts `"#RRGGBB"` hex string (6 hex digits, case-insensitive) and serializes as lowercase `"#rrggbb"`.
  - `PaddingSpec` struct `{ pub left: u8, pub right: u8 }` with custom `Serialize`/`Deserialize`:
    - Accepts either a single JSON integer `n` (`PaddingSpec::uniform(n)`) or `{ "left": l, "right": r }`.
    - Serializes as integer `n` when `left == right`, and as `{ "left": l, "right": r }` when asymmetric.
- **Rationale:** Hand-editing `settings.json` stays concise and readable (`"fg": "bright_cyan"`, `"bg": "#1e1e2e"`, `"fg": 196`, `"default_padding": 1`) while retaining strict validation on deserialize (malformed hex or out-of-range numbers fail cleanly with descriptive serde errors).
- **Alternative Considered:** Serde default externally-tagged enums (`{"Rgb": {"r": 30, "g": 30, "b": 46}}`). Rejected as verbose and error-prone for human config editing.

### Decision 3: Deterministic `BTreeMap` & `#[serde(flatten)]` Forward Compatibility
- **Choice:** Include `#[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")] pub extra: BTreeMap<String, serde_json::Value>` on `Config`, `LineConfig`, `TitleConfig`, `GlobalConfig`, and `WidgetInstance`, and `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub options: BTreeMap<String, serde_json::Value>` on `WidgetInstance`. Use `#[serde(skip_serializing_if = "Option::is_none")]` and `#[serde(default, skip_serializing_if = "Vec::is_empty")]` on optional/collection fields so emitted JSON stays minimal and clean.
- **Rationale:** `BTreeMap` guarantees deterministic key order across runs and golden snapshots; `#[serde(flatten)]` preserves future v2 fields (`gradient`, `powerline`, `custom_commands`, etc.) losslessly across save round-trips.
- **Alternative Considered:** `HashMap<String, Value>` (non-deterministic JSON key ordering) or `#[serde(deny_unknown_fields)]` (breaks forward compatibility with newer config versions).

### Decision 4: Zero-Config Default Layout
- **Choice:** `Config::default()` produces:
  - `schema_version: CURRENT_SCHEMA_VERSION` (`1`)
  - Single balanced line (`lines[0]`):
    - Left: `agent_state`, `tool_confirmation` (`hide_when: [HideCondition::DefaultValue]`), `cwd`, `git_status` (`hide_when: [HideCondition::NoVcs]`)
    - Spacer: `flex_spacer`
    - Right: `model`, `context_window`, `cost` (`hide_when: [HideCondition::Zero]`)
  - `title`: `agent_state`, `cwd`, `model` with separator `" - "` and `max_length: Some(80)`
  - `globals`: `default_padding: PaddingSpec::uniform(1)`, `default_separator: Some(" | ".to_string())`, `color_level: ColorLevel::Auto`, `number_format: NumberFormatConfig::default()` (`Compact`, `decimals: None`), all visual toggles off (`false`).
- **Rationale:** Gives an immediately informative, ASCII-safe 1-line status bar and terminal title on any terminal without requiring Nerd Fonts, and serves identically as the zero-config layout and the `default` built-in preset in Phase 3.

## Risks / Trade-offs

- **`#[serde(flatten)]` interaction with `#[serde(default)]` and missing keys** -> Verified thoroughly with unit tests covering empty JSON `{}` (defaults fill in cleanly), partial JSON, and extra unknown keys at every nesting level.
- **JSON integer ambiguity if `ColorSpec` ever adds another numeric variant** -> `Ansi256(u8)` is the only numeric color representation in terminals (0–255); Basic 16 uses names and Truecolor uses `#RRGGBB` hex strings, keeping deserialization completely unambiguous.
