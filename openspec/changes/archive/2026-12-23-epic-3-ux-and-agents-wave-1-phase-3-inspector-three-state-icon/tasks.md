# Tasks

## 1. Three-State Icon Handling in Property Inspector

- [x] 1.1 Update `src/tui/inspector.rs` so `InspectorRow::OptionGlyph` with `key == "icon"` cycles `[Default (omitted), None (""), <non-empty presets...>]`, stores `Value::String("")` when `None` is selected (instead of removing `"icon"`), removes `"icon"` when `Default` is selected, preserves empty string `""` on text capture commit for `"icon"`, renders `Default (<glyph>)` when Nerd Font is active and the widget defines `default_nerd_icon` (or `Default` otherwise) vs `None` vs `<glyph>`, and surfaces a clear `Default` vs `None` hint in the Inspector footer; verify `cargo test --lib tui::inspector` passes.

## 2. Unit, Integration, and E2E Round-Trip Verification

- [x] 2.1 Add unit and integration tests in `src/tui/inspector.rs` and `tests/tui_gallery_inspector_and_interaction.rs` verifying `Default -> None -> Custom -> Default` stepping, Nerd Font symbol suppression when `None` is selected under `NerdFontMode::On`, `Default (<glyph>)` vs `Default` display, undo/redo, and non-icon `OptionGlyph` preservation; verify `cargo test --lib tui::inspector` and `cargo test --test tui_gallery_inspector_and_interaction` pass.
- [x] 2.2 Add an E2E workbench journey in `tests/tui_e2e_workbench.rs` verifying selecting `None` on a widget's `Icon` under `NerdFontMode::On` removes the Nerd Font icon from both Inspector preview and Live Preview, survives config save/reload, and restores cleanly when stepping back to `Default`, and verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass.

## Workflow follow-up

- Run independent Step 2 verification (`VERDICT: PASS`), sync `tui-gallery-inspector-and-interaction` spec, archive `epic-3-ux-and-agents-wave-1-phase-3-inspector-three-state-icon`, run `decisions.py sync`, tick Task `2.3` in `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes/tasks.md`, and archive/sync completed parent wave `epic-3-ux-and-agents-wave-1-agents-and-icon-fixes`.
