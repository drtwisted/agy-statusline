# Design

## Context

See `proposal.md` and parent wave design (`openspec/changes/epic-3-ux-and-agents-wave-1-agents-and-icon-fixes/design.md`). `push_icon_prefix` in `src/widgets/catalog/mod.rs` already implements three-way precedence (`options["icon"]` omitted -> default Nerd Font icon; `options["icon"] == ""` -> explicit suppression rendering nothing; `options["icon"] == "<glyph>"` -> custom glyph). However, `src/tui/inspector.rs` currently deletes `options["icon"]` when stepping to `""` (`(none)`), causing the default Nerd Font symbol to appear instead of nothing.

## Goals / Non-Goals

**Goals:**
- Model `"icon"` in `InspectorRow::OptionGlyph` with three explicit states: `Default` (omitted), `None` (`""`), and `Custom` (`"<glyph>"`).
- Render `Default (<glyph>)` when Nerd Font mode is active and the inspected widget defines `default_nerd_icon(instance)` (otherwise `Default`), `None` when `options["icon"] == Some("")`, and `<glyph>` for custom values.
- Provide a clear contextual hint in the Inspector footer explaining `Default` vs `None` for the `Icon` row.
- Verify undo/redo, live preview suppression under `NerdFontMode::On`, and config save/reload round-trip persistence.

**Non-Goals:**
- Changing the visual border/pill chrome of the Inspector (deferred to Wave 2).
- Altering `push_icon_prefix` precedence or non-`"icon"` `OptionGlyph` behavior.

## Decisions

### 1. Three-state `"icon"` cycle helper in `src/tui/inspector.rs`
- Define an internal `enum IconOptionState<'a> { Default, None, Custom(&'a str) }` parsed directly from `inst.options.get("icon").and_then(Value::as_str)`:
  - `None` (absent or non-string) -> `IconOptionState::Default`
  - `Some(s)` where `s.chars().filter(|c| !c.is_ascii_control()).collect::<String>().trim().is_empty()` -> `IconOptionState::None`
  - `Some(s)` -> `IconOptionState::Custom(s)`
- Ordered cycle sequence for `key == "icon"`: `[Default, None, Custom(p1), Custom(p2), ...]` where `p1, p2, ...` are `presets.iter().copied().filter(|p| !p.is_empty())`.
- On step (`delta >= 0` -> `+1`, `delta < 0` -> `-1`):
  - Find current position in the sequence (if an unlisted custom string is present, stepping `+1` moves to `Default` and `-1` moves to the last preset).
  - Wrap via `rem_euclid`.
  - Apply mutation:
    - `Default` -> `inst.options.remove("icon")`
    - `None` -> `inst.options.insert("icon".to_owned(), Value::String(String::new()))`
    - `Custom(s)` -> `inst.options.insert("icon".to_owned(), Value::String(s.to_owned()))`
- On `TextCapture::InspectorText` commit for `OptionGlyph { key: "icon", .. }`: store `Value::String(buffer)` (preserving explicit `""` as `None` rather than removing `"icon"`).

### 2. Inline `Default (<glyph>)` display and footer hint
- In `format_inspector_row` for `OptionGlyph { key: "icon", .. }`:
  - `Default`: if `app.resolved_nerd_font()` and `instance.and_then(|inst| app.registry.get(&inst.widget_type).and_then(|w| w.default_nerd_icon(inst)))` is `Some(glyph)`, display `format!("Default ({glyph})")`; otherwise display `"Default"`.
  - `None`: display `"None"`.
  - `Custom(s)`: display `s`.
- In `inspector_row_hint` for `OptionGlyph { key: "icon", .. }`: return `Some("Icon prefix: Default uses Nerd Font glyph when enabled; choose None to render nothing.".to_owned())`.

## Risks / Trade-offs

- **Existing Inspector unit tests assuming 1 step from default `OptionGlyph` selects `"●"` (index 1 in `ICON_OPTION.presets`)** -> Audit `src/tui/inspector.rs` tests (`inspector_covers_option_kinds_colors_hide_when_and_v2_slots_with_undo`, etc.) and update step assertions to reflect `Default -> None -> "●"` cleanly!
