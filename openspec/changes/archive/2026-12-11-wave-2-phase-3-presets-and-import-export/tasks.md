# Tasks

## 1. Built-In and User Presets (`F4`)

- [x] 1.1 Create `src/config/presets.rs` implementing `PresetSource`, `VisualGlobals`, `Preset`, `PresetDiagnostic`, `PresetCatalog`, `PresetApplyScope`, `PresetApplyOptions`, `PresetNotice`, `PresetApplyResult`, `builtin_presets()` (6 validated built-ins: `default`, `minimal`, `compact`, `detailed`, `high-contrast`, `nerd-font`), `list_presets(presets_dir)` (scanning `<config-dir>/presets/*.json` with override support and malformed-file tolerance), and pure `apply_preset` (preserving `title` by default with `PresetNotice::TitlePreserved` and preserving non-visual preferences unless `FullReset`); verify with unit tests via `cargo test config::presets`

## 2. Portable Export and Replace/Merge Import (`F6`)

- [x] 2.1 Create `src/config/transfer.rs` implementing `LOCAL_METADATA_KEY` (`"_local"`), `ImportMode`, `ImportSafetyWarning`, `ImportResult`, `TransferError`, `export_portable`, `inspect_import_safety` (flagging `type == "custom_command"` in lines/title and top-level `custom_commands`), and `import_config` (handling legacy v0 migration, rejecting future versions, `Replace` mode, and RFC 7396 `Merge` mode distinguishing omitted vs. explicit default vs. `null` reset and wholesale array replacement); verify with unit tests via `cargo test config::transfer`

## 3. Public Re-Exports and End-to-End Config Integration Tests

- [x] 3.1 Re-export `presets` and `transfer` from `src/config/mod.rs` and add `tests/config_presets_and_transfer.rs` covering all 6 built-ins (including `nerd-font`), `<config-dir>/presets/*.json` user preset scanning + malformed diagnostics, `apply_preset` title-preservation notice vs. `include_title: true`, portable export stripping `_local`, Replace & RFC 7396 Merge import edge cases, and `custom_command` safety warnings; verify with `cargo test --all-targets`

## 4. Quality and OpenSpec Verification

- [x] 4.1 Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-2-phase-3-presets-and-import-export --strict` and confirm zero errors or warnings
