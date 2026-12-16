# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/epic-1-quota-labels-wave-1-widget-labels/design.md` (Decisions D-003, D-004, D-005) for Wave 1 architecture.

Phase 1 established `WidgetInstance.label: Option<String>`, `WidgetCapabilities.supports_label`, `Widget::default_label(&self, instance)`, and shared prefix resolution. Phase 2 migrated all 33 built-in widgets and retired the legacy `options.label` descriptors from `context_window` and `session_clock`.

Inspection of `src/tui/inspector.rs` and `src/tui/input.rs` confirms:
- `build_inspector_rows` constructs a flat `Vec<InspectorRow>` per inspected target (`GalleryWidget`, `StatusLineWidget`, `TitleWidget`, `TitleSettings`), with a `"Common Styling"` section containing fg/bg color controls, tri-bools (`bold`, `dim`, `dim_parens`, `raw`), `merge`, `padding`, `priority`, and `number_format`.
- `TextCapture::InspectorText { row_index }` already suppresses workbench navigation/section-focus hotkeys (`h`/`j`/`k`/`l`/`q`/`1`–`4`) during text entry, routes `Enter` to `commit_text_capture`, and routes `Esc` to `cancel_text_capture`.
- `commit_text_capture` for `InspectorRow::OptionText` currently checks `if val.is_empty() { inst.options.remove(key); }`, dropping explicit empty overrides when `default` is non-empty (such as `cli_version.prefix = "v"`).
- `app.registry.get(&instance.widget_type)` returns `Option<&dyn Widget>`, providing direct access to `widget.default_label(instance)` without duplicating per-widget default logic.
- Existing integration test suites live at `tests/tui_gallery_inspector_and_interaction.rs` and `tests/tui_e2e_workbench.rs` (note: `proposal.md` informally referred to them as `tui_gallery_inspector.rs` and `tui_e2e_verification.rs`; implementation and verification target the actual files in `tests/`).

## Goals / Non-Goals

**Goals:**
- Add `InspectorRow::CommonLabel` and `InspectorRow::CommonLabelReset` to the `"Common Styling"` section in `src/tui/inspector.rs` whenever `descriptor.capabilities.supports_label` is `true`.
- Render clear, unambiguous state badges (`[<default> (default)]`, `[(none)]`, `[(hidden)]`, `[<custom>]`, and active-edit `[<buffer>_]`) using live `widget.default_label(instance)` queries.
- Support pre-filled text capture, explicit `Some("")` hiding, `val == default -> None` normalization, legacy `options["label"]` cleanup on edit/reset, and undoable `[Reset label]` across Gallery drafts, Status Line widgets, and Window Title widgets.
- Fix `InspectorRow::OptionText` in `commit_text_capture` to compare `val == default` instead of `val.is_empty()`.
- Verify all behaviors with unit tests in `src/tui/inspector.rs` and integration/E2E tests in `tests/tui_gallery_inspector_and_interaction.rs` and `tests/tui_e2e_workbench.rs`.

**Non-Goals:**
- Changing `WidgetInstance` schema, `Widget` trait, or any built-in widget catalog implementation (completed in Phases 1 and 2).
- Changing `OptionGlyph` preset cycling or empty-removal behavior (not part of Wave 1 scope; `OptionGlyph` presets already default to `""`).
- Modifying `TextCapture` variants or adding keyboard-only reset hotkeys outside the Inspector row list.

## Decisions

### Decision 1: Place `CommonLabel` and `CommonLabelReset` at the top of `"Common Styling"` reusing `TextCapture::InspectorText`
- **Choice:** Add two variants to `InspectorRow`: `CommonLabel` and `CommonLabelReset`. In `build_inspector_rows`, immediately after `SectionHeader("Common Styling")`, emit both rows when `descriptor.is_some_and(|d| d.capabilities.supports_label)`. Reuse `TextCapture::InspectorText { row_index }` for `CommonLabel` editing.
- **Rationale:** Placing `label` and `[Reset label]` at the top of `"Common Styling"` makes label configuration immediately visible without scrolling past 6 color rows, mirrors `[Clear fg]`/`[Clear bg]` affordances (`Style::default().fg(Color::DarkGray)`), and automatically inherits hotkey suppression, keyboard `Enter`/`Esc` handling, and mouse click activation without touching `src/tui/input.rs`.
- **Alternatives Considered:**
  - *Adding a dedicated `TextCapture::InspectorLabel` variant:* Redundant because `TextCapture::InspectorText { row_index }` already dispatches via `rows.get(row_index)` inside `commit_text_capture` and is handled identically by `src/tui/input.rs`.
  - *Placing `CommonLabel` at the bottom of `"Common Styling"`:* Buries the most frequently edited display property below color/priority/number-format controls.

### Decision 2: Shared helper for resolving dynamic default and effective display/edit label in `src/tui/inspector.rs`
- **Choice:** Introduce small internal helpers in `src/tui/inspector.rs`:
  - `widget_default_label(registry: &WidgetRegistry, instance: &WidgetInstance) -> &'static str` calling `registry.get(&instance.widget_type).map_or("", |w| w.default_label(instance))`.
  - `effective_editable_label(registry: &WidgetRegistry, instance: &WidgetInstance) -> String` implementing the same `instance.label -> instance.options["label"] (as_str) -> widget_default_label` precedence for pre-filling `app.text_buffer`.
  - Display formatting in `format_inspector_row` for `CommonLabel`:
    - While editing (`TextCapture::InspectorText { row_index: row_idx }`): `[{text_buffer}_]` in bold Yellow.
    - When `instance.label` is `None` and `instance.options.get("label").and_then(Value::as_str)` is `None`:
      - If `!default.is_empty()` -> `[{default} (default)]`
      - Else -> `[(none)]`
    - Else (explicit `instance.label` or legacy string `options["label"]` resolved as `explicit`):
      - If `explicit.is_empty()` and `!default.is_empty()` -> `[(hidden)]`
      - Else if `explicit.is_empty()` -> `[(none)]`
      - Else -> `[{explicit}]`
- **Rationale:** Guarantees Inspector display, text-buffer pre-fill, and runtime `resolve_widget_label` never diverge, handles legacy `options["label"]` transparently before normalization, and reacts instantaneously when `tokens.mode` changes.
- **Alternatives Considered:**
  - *Storing `default: &'static str` inside `InspectorRow::CommonLabel`:* Still works on fresh `build_inspector_rows`, but querying via helper keeps `InspectorRow::CommonLabel` clean and zero-payload like `CommonMerge` and `CommonPriority`.

### Decision 3: Normalization and legacy cleanup in `commit_text_capture` and `CommonLabelReset`
- **Choice:**
  - In `commit_text_capture` for `Some(InspectorRow::CommonLabel)`: resolve `default_label: &'static str` from `resolve_inspected_instance` and `app.registry` prior to calling `mutate_inspected_widget(app, |inst| { ... })` (avoiding borrow conflicts with `&mut WorkbenchApp`). Inside the mutation closure: always call `inst.options.remove("label");`, then set `inst.label = if buffer == default_label { None } else { Some(buffer) };`.
  - In `apply_inspector_row` for `InspectorRow::CommonLabelReset`: call `mutate_inspected_widget(app, |inst| { inst.label = None; inst.options.remove("label"); })`.
  - In `commit_text_capture` for `Some(InspectorRow::OptionText { key, max_len, default, .. })`: apply `max_len` truncation as before, then compare `if val == *default { inst.options.remove(key); } else { inst.options.insert(key.to_owned(), Value::String(val)); }`.
- **Rationale:** Satisfies D-003 and D-004 cleanly: clearing a non-empty default stores `Some("")` / `Value::String("")`, restoring the default normalizes to omitted/absent, legacy `options["label"]` is cleaned up on the first Inspector edit or reset, and `mutate_inspected_widget` skips undo push automatically when `Config` is unchanged (via `WorkbenchApp::mutate_config` equality check).
- **Alternatives Considered:**
  - *Removing `options["label"]` only when `buffer != default_label`:* Would leave stale legacy `options["label"]` behind when a user normalizes back to default.

## Risks / Trade-offs

- **[Existing TUI tests may assert specific row indices or Common Styling ordering]** → Audited `src/tui/inspector.rs`, `tests/tui_gallery_inspector_and_interaction.rs`, and `tests/tui_e2e_workbench.rs`: existing tests look up rows by `InspectorRow` variant matching via `.iter().position(...)`, so adding `CommonLabel` and `CommonLabelReset` preserves compatibility; full `cargo test` will confirm zero regressions.
- **[`apply_inspector_row` called with `delta != 0` (`h`/`l`) on `CommonLabel` or `CommonLabelReset`]** → Following `OptionText` and `ColorClear` conventions, `CommonLabel` enters text capture on activation (`Enter`/`Space`/click; ignore or enter consistently—guarding `delta != 0` as no-op on `CommonLabel` and `CommonLabelReset` avoids accidental text capture or reset when pressing `h`/`l`!). Let's check: `OptionText` currently enters text capture even on `h`/`l`, while `ColorClear` clears on `h`/`l`. For `CommonLabelReset`, guarding `if delta != 0 { return false; }` prevents accidental label resets if a user presses `h`/`l` while scanning rows, while `Enter`/`Space`/mouse click (`delta == 0`) always resets cleanly. Similarly, for `CommonLabel`, `Enter`/`Space`/mouse click (`delta == 0`) opens text capture (and we can allow `delta == 0` or match `OptionText`; guarding `if delta != 0 { return false; }` on `CommonLabelReset` is strictly safer!).
- **[`proposal.md` vs actual test file paths]** → `proposal.md` mentions `tests/tui_gallery_inspector.rs` and `tests/tui_e2e_verification.rs`, while the repository's actual files are `tests/tui_gallery_inspector_and_interaction.rs` and `tests/tui_e2e_workbench.rs`. Phase 3 tasks and tests target the real files so no stray duplicate test files are created.
