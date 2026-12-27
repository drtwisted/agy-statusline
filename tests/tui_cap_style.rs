//! Headless Ratatui `TestBackend` E2E integration tests for Epic 6 Wave 3 cap-style TUI UX:
//! - Settings `Element Shape`, `Capsule Fill`, and `Cap Join` controls (keyboard + mouse + undo)
//! - Option A rounded Element Shape Picker modal (5 groups, `Keep Spacing`, live preview, cancel, undo)
//! - `SymbolPicker` `GlobalCap` `Apply Mode` bar (`This Edge` | `Mirror Pair` | `Cutout Both` | `Chained`)
//! - `Themes` detail pane `Surface` / `Surface Alt` swatches and orthogonal layout x color preview
//! - Absence of superseded `Powerline (E8)` placeholder in Settings and Inspector
//! - Full 9-size responsive matrix (`160x45`..`40x12`) under `NerdFontMode::On` and `NerdFontMode::Off`

use agy_statusline::config::{
    CapJoinMode, CapsuleFillMode, Config, ConfigStatus, NerdFontMode, detect_cap_shape,
    find_cap_shape,
};
use agy_statusline::render::{RenderOptions, mirror_cap_str};
use agy_statusline::tui::color_spec_to_ratatui;
use agy_statusline::tui::inspector::{InspectorRow, InspectorTarget, build_inspector_rows};
use agy_statusline::tui::settings::{SettingsRow, build_settings_rows};
use agy_statusline::tui::shape_picker::{
    ShapePickerFooterFocus, ShapePickerRow, build_shape_picker_rows,
};
use agy_statusline::tui::symbol_picker::{
    CapSide, SymbolApplyMode, SymbolPickerInputMode, SymbolPickerTarget, contains_bmp_pua,
};
use agy_statusline::tui::{
    ThemeApplyMode, WorkbenchApp, WorkbenchPrefs, WorkbenchTab, run_headless_events,
};
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

const CANONICAL_SIZES: [(u16, u16); 9] = [
    (160, 45),
    (120, 35),
    (96, 24),
    (80, 24),
    (76, 24),
    (75, 24),
    (60, 20),
    (40, 16),
    (40, 12),
];

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn ctrl_key(ch: char) -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL))
}

fn left_click(col: u16, row: u16) -> Event {
    Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: col,
        row,
        modifiers: KeyModifiers::NONE,
    })
}

fn click_rect_center(r: Rect) -> Event {
    left_click(r.x + r.width / 2, r.y + r.height / 2)
}

fn test_app(nerd_font: NerdFontMode) -> WorkbenchApp {
    let mut cfg = Config::default();
    cfg.globals.nerd_font = nerd_font;
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    let mut app = WorkbenchApp::new(
        cfg,
        None,
        ConfigStatus::DefaultNewFile,
        RenderOptions::default(),
    );
    app.welcome.open = false;
    app
}

fn buffer_text(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn rect_text(buf: &Buffer, rect: Rect) -> String {
    if rect.width == 0 || rect.height == 0 {
        return String::new();
    }
    (rect.y..rect.bottom())
        .map(|y| {
            (rect.x..rect.right())
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_no_bmp_pua(buf: &Buffer, context: &str) {
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            let sym = buf[(x, y)].symbol();
            for ch in sym.chars() {
                assert!(
                    !('\u{e000}'..='\u{f8ff}').contains(&ch),
                    "{context}: unexpected BMP PUA U+{:04X} at ({x}, {y})",
                    ch as u32
                );
            }
        }
    }
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.width > 0
        && a.height > 0
        && b.width > 0
        && b.height > 0
        && a.x < b.right()
        && b.x < a.right()
        && a.y < b.bottom()
        && b.y < a.bottom()
}

fn rect_inside(inner: Rect, outer: Rect) -> bool {
    inner.width > 0
        && inner.height > 0
        && inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

fn assert_pairwise_disjoint(rects: &[(&str, Rect)], context: &str) {
    for (i, (name_a, rect_a)) in rects.iter().enumerate() {
        assert!(
            rect_a.width > 0 && rect_a.height > 0,
            "{context}: rect {name_a} must be non-empty: {rect_a:?}"
        );
        for (name_b, rect_b) in rects.iter().skip(i + 1) {
            assert!(
                !rects_overlap(*rect_a, *rect_b),
                "{context}: {name_a} ({rect_a:?}) overlaps {name_b} ({rect_b:?})"
            );
        }
    }
}

fn assert_rounded_border(buf: &Buffer, win: Rect, context: &str) {
    assert_eq!(buf[(win.x, win.y)].symbol(), "╭", "{context}: top-left");
    assert_eq!(
        buf[(win.right() - 1, win.y)].symbol(),
        "╮",
        "{context}: top-right"
    );
    assert_eq!(
        buf[(win.x, win.bottom() - 1)].symbol(),
        "╰",
        "{context}: bottom-left"
    );
    assert_eq!(
        buf[(win.right() - 1, win.bottom() - 1)].symbol(),
        "╯",
        "{context}: bottom-right"
    );
}

fn assert_no_bracket_button_chrome(text: &str, context: &str) {
    for forbidden in [
        "[Apply]",
        "[Cancel]",
        "[× Close]",
        "[Close]",
        "[Default]",
        "[None]",
        "[Def]",
        "[Esc]",
        "[Pick]",
        "[On]",
        "[Off]",
        "[All",
        "[Lines Only]",
        "[Revert]",
        "[Reload]",
        "[This Edge]",
        "[Mirror Pair]",
        "[Cutout Both]",
        "[Chained]",
    ] {
        assert!(
            !text.contains(forbidden),
            "{context}: unexpected square-bracket chrome {forbidden:?} in:\n{text}"
        );
    }
}

fn settings_row_index(target: &SettingsRow) -> usize {
    build_settings_rows()
        .iter()
        .position(|r| r == target)
        .unwrap_or_else(|| panic!("missing Settings row {target:?}"))
}

fn shape_picker_row_index(recipe_id: &str) -> usize {
    let recipes = agy_statusline::config::builtin_cap_shapes();
    build_shape_picker_rows()
        .iter()
        .position(|r| matches!(r, ShapePickerRow::Recipe(idx) if recipes[*idx].id == recipe_id))
        .unwrap_or_else(|| panic!("missing ShapePicker recipe {recipe_id}"))
}

// ---------------------------------------------------------------------------
// Task 1.1: Settings controls, Element Shape Picker modal, Powerline (E8) gone
// ---------------------------------------------------------------------------

#[test]
fn settings_shape_fill_join_inline_stepping_mouse_undo_and_no_powerline_e8() {
    let mut app = test_app(NerdFontMode::On);
    let shape_idx = settings_row_index(&SettingsRow::GlobalCapShape);
    let fill_idx = settings_row_index(&SettingsRow::GlobalCapsuleFill);
    let join_idx = settings_row_index(&SettingsRow::GlobalCapJoin);

    // Confirm Powerline (E8) is absent from both Settings and Inspector row models.
    assert!(
        !build_settings_rows().iter().any(|r| matches!(
            r,
            SettingsRow::V2GlobalSlot {
                label: "Powerline (E8)",
                ..
            }
        )),
        "Powerline (E8) must be removed from Settings"
    );
    app.inspector.target = Some(InspectorTarget::StatusLineWidget {
        line_index: 0,
        widget_index: 0,
    });
    assert!(
        !build_inspector_rows(&app).iter().any(|r| matches!(
            r,
            InspectorRow::V2ExtensionSlot {
                label: "Powerline (E8)",
                ..
            }
        )),
        "Powerline (E8) must be removed from Inspector"
    );

    // Open Settings via `,` hotkey and scroll to GlobalCapShape.
    let buf_open = run_headless_events(&mut app, 100, 36, &[key(KeyCode::Char(','))]);
    assert!(app.settings.open);
    assert!(!buffer_text(&buf_open).contains("Powerline (E8)"));
    assert!(buffer_text(&buf_open).contains("Element Shape"));
    assert!(buffer_text(&buf_open).contains("Capsule Fill"));
    assert!(buffer_text(&buf_open).contains("Cap Join"));

    // Keyboard stepping on Element Shape (`none` -> `pill` via Right, back via Left).
    app.settings.selected_row = shape_idx;
    let initial_cfg = app.config.clone();
    let _ = run_headless_events(&mut app, 100, 36, &[key(KeyCode::Right)]);
    assert_eq!(
        detect_cap_shape(&app.config.globals).map(|r| r.id),
        Some("pill")
    );
    assert_eq!(
        detect_cap_shape(&app.effective_preview_config().globals).map(|r| r.id),
        Some("pill")
    );
    let after_pill = app.config.clone();

    // Ctrl+Z undoes, Ctrl+Y redoes.
    let _ = run_headless_events(&mut app, 100, 36, &[ctrl_key('z')]);
    assert_eq!(app.config, initial_cfg);
    let _ = run_headless_events(&mut app, 100, 36, &[ctrl_key('y')]);
    assert_eq!(app.config, after_pill);

    // Keyboard stepping on Capsule Fill (`Auto` -> `On` -> `Off`) and undo/redo.
    app.settings.selected_row = fill_idx;
    assert_eq!(app.config.globals.capsule_fill, CapsuleFillMode::Auto);
    let _ = run_headless_events(&mut app, 100, 36, &[key(KeyCode::Char('l'))]);
    assert_eq!(app.config.globals.capsule_fill, CapsuleFillMode::On);
    let _ = run_headless_events(&mut app, 100, 36, &[key(KeyCode::Char('l'))]);
    assert_eq!(app.config.globals.capsule_fill, CapsuleFillMode::Off);
    let _ = run_headless_events(&mut app, 100, 36, &[ctrl_key('z')]);
    assert_eq!(app.config.globals.capsule_fill, CapsuleFillMode::On);

    // Keyboard stepping on Cap Join (`Standalone` -> `Chained`) and undo.
    app.settings.selected_row = join_idx;
    assert_eq!(app.config.globals.cap_join, CapJoinMode::Standalone);
    let _ = run_headless_events(&mut app, 100, 36, &[key(KeyCode::Right)]);
    assert_eq!(app.config.globals.cap_join, CapJoinMode::Chained);
    let _ = run_headless_events(&mut app, 100, 36, &[ctrl_key('z')]);
    assert_eq!(app.config.globals.cap_join, CapJoinMode::Standalone);

    // Mouse clicks on ‹ / › stepper halves step inline without opening modal.
    app.settings.selected_row = shape_idx;
    let _ = run_headless_events(&mut app, 100, 36, &[]);
    let prev_r = app.settings.cap_shape_prev_rect;
    let next_r = app.settings.cap_shape_next_rect;
    assert!(prev_r.width > 0 && next_r.width > 0);
    assert!(!rects_overlap(prev_r, next_r));

    let cur_id = detect_cap_shape(&app.config.globals).map(|r| r.id);
    let _ = run_headless_events(&mut app, 100, 36, &[click_rect_center(next_r)]);
    assert!(!app.shape_picker.open);
    let stepped_id = detect_cap_shape(&app.config.globals).map(|r| r.id);
    assert_ne!(stepped_id, cur_id);

    // Re-read the rendered `‹` hit rect because changing label width resizes the stepper.
    let updated_prev_r = app.settings.cap_shape_prev_rect;
    let _ = run_headless_events(&mut app, 100, 36, &[click_rect_center(updated_prev_r)]);
    assert!(!app.shape_picker.open);
    assert_eq!(detect_cap_shape(&app.config.globals).map(|r| r.id), cur_id);

    // Clicking the Element Shape row body opens the Element Shape Picker modal.
    let shape_row_r = app
        .settings
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == shape_idx)
        .expect("shape row rect")
        .1;
    let _ = run_headless_events(
        &mut app,
        100,
        36,
        &[left_click(shape_row_r.x + 2, shape_row_r.y)],
    );
    assert!(app.shape_picker.open);
}

#[test]
fn shape_picker_modal_browse_groups_keep_spacing_live_preview_cancel_and_single_undo() {
    // Configure distinctive padding & separator before constructing WorkbenchApp so is_dirty() starts false.
    let mut cfg = Config::default();
    cfg.globals.nerd_font = NerdFontMode::Off;
    cfg.globals.default_padding.left = 3;
    cfg.globals.default_padding.right = 4;
    cfg.globals.default_separator = Some(" :: ".to_owned());
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    let mut app = WorkbenchApp::new(
        cfg,
        None,
        ConfigStatus::DefaultNewFile,
        RenderOptions::default(),
    );
    app.welcome.open = false;
    let original_cfg = app.config.clone();

    // Open Settings and press Enter on Element Shape row to open Shape Picker modal.
    app.open_settings();
    app.settings.selected_row = settings_row_index(&SettingsRow::GlobalCapShape);
    let buf_open = run_headless_events(&mut app, 100, 34, &[key(KeyCode::Enter)]);
    assert!(app.shape_picker.open);
    assert!(!app.history.can_undo());
    assert!(!app.is_dirty());
    assert_no_bmp_pua(&buf_open, "shape picker open NF off");

    // Verify [4] Live Preview stays uncovered beneath the modal.
    let layout = app.last_layout.as_ref().expect("layout");
    assert!(!rects_overlap(
        app.shape_picker.layout_rects.window_rect,
        layout.bottom_bar
    ));

    // Verify all 5 category headers appear as we browse top-to-bottom.
    let mut seen_text = buffer_text(&buf_open);
    let _ = run_headless_events(&mut app, 100, 34, &[key(KeyCode::Home)]);
    let buf_top = run_headless_events(&mut app, 100, 34, &[]);
    seen_text.push('\n');
    seen_text.push_str(&buffer_text(&buf_top));
    let buf_bot = run_headless_events(&mut app, 100, 34, &[key(KeyCode::End)]);
    seen_text.push('\n');
    seen_text.push_str(&buffer_text(&buf_bot));
    for header in [
        "Standalone Solids",
        "Single-Symbol Cutouts",
        "Chained Powerline",
        "Outline Wraps",
        "Reset",
    ] {
        assert!(
            seen_text.contains(header),
            "missing Shape Picker category header {header:?}"
        );
    }

    // Select `powerline` recipe via keyboard/state navigation and verify staged preview isolation.
    let pl_row = shape_picker_row_index("powerline");
    app.shape_picker.select_row(pl_row);
    app.refresh_shape_picker_preview();
    let _ = run_headless_events(&mut app, 100, 34, &[]);
    assert_eq!(
        app.config, original_cfg,
        "config must stay untouched while staging"
    );
    assert!(!app.is_dirty());
    assert!(!app.history.can_undo());
    assert_eq!(
        app.effective_preview_config().globals.cap_join,
        CapJoinMode::Chained
    );
    assert_eq!(
        app.effective_preview_config().globals.default_separator,
        find_cap_shape("powerline")
            .expect("powerline")
            .default_separator
            .map(str::to_owned)
    );

    // Toggle Keep Spacing via `s` key -> staged preview preserves custom padding & separator.
    let _ = run_headless_events(&mut app, 100, 34, &[key(KeyCode::Char('s'))]);
    assert!(app.shape_picker.keep_spacing);
    assert_eq!(
        app.effective_preview_config().globals.default_padding.left,
        3
    );
    assert_eq!(
        app.effective_preview_config().globals.default_padding.right,
        4
    );
    assert_eq!(
        app.effective_preview_config()
            .globals
            .default_separator
            .as_deref(),
        Some(" :: ")
    );

    // Toggle Keep Spacing back OFF via mouse click on keep_spacing_rect.
    let keep_r = app.shape_picker.layout_rects.keep_spacing_rect;
    let _ = run_headless_events(&mut app, 100, 34, &[click_rect_center(keep_r)]);
    assert!(!app.shape_picker.keep_spacing);

    // Fixed-slot footer button parity when focusing Apply / Cancel.
    let apply_before = app.shape_picker.layout_rects.apply_rect;
    let cancel_before = app.shape_picker.layout_rects.cancel_rect;
    let _ = run_headless_events(&mut app, 100, 34, &[key(KeyCode::Tab)]);
    assert_eq!(app.shape_picker.footer_focus, ShapePickerFooterFocus::Apply);
    assert_eq!(app.shape_picker.layout_rects.apply_rect, apply_before);
    assert_eq!(app.shape_picker.layout_rects.cancel_rect, cancel_before);
    let _ = run_headless_events(&mut app, 100, 34, &[key(KeyCode::Right)]);
    assert_eq!(
        app.shape_picker.footer_focus,
        ShapePickerFooterFocus::Cancel
    );
    assert_eq!(app.shape_picker.layout_rects.apply_rect, apply_before);
    assert_eq!(app.shape_picker.layout_rects.cancel_rect, cancel_before);

    // Cancel via Esc -> zero mutation, zero undo history, preview restored.
    let _ = run_headless_events(&mut app, 100, 34, &[key(KeyCode::Esc)]);
    assert!(!app.shape_picker.open);
    assert_eq!(app.config, original_cfg);
    assert_eq!(app.effective_preview_config(), &original_cfg);
    assert!(!app.history.can_undo());

    // Cancel via top-right close pill click -> zero mutation.
    app.open_shape_picker();
    let _ = run_headless_events(&mut app, 100, 34, &[]);
    let close_r = app.shape_picker.layout_rects.close_button_rect;
    let _ = run_headless_events(&mut app, 100, 34, &[click_rect_center(close_r)]);
    assert!(!app.shape_picker.open);
    assert_eq!(app.config, original_cfg);
    assert!(!app.history.can_undo());

    // Re-open, browse to `powerline`, enable Keep Spacing, click `( Apply )` -> single-undo commit.
    app.open_shape_picker();
    app.shape_picker.select_row(pl_row);
    app.refresh_shape_picker_preview();
    let _ = run_headless_events(&mut app, 100, 34, &[key(KeyCode::Char('s'))]);
    let apply_r = app.shape_picker.layout_rects.apply_rect;
    let _ = run_headless_events(&mut app, 100, 34, &[click_rect_center(apply_r)]);
    assert!(!app.shape_picker.open);
    assert_eq!(app.config.globals.cap_join, CapJoinMode::Chained);
    assert_eq!(app.config.globals.default_padding.left, 3);
    assert_eq!(
        app.config.globals.default_separator.as_deref(),
        Some(" :: ")
    );
    assert!(app.history.can_undo());

    // Single Ctrl+Z reverts the entire recipe application cleanly.
    let _ = run_headless_events(&mut app, 100, 34, &[ctrl_key('z')]);
    assert_eq!(app.config, original_cfg);
    assert!(!app.history.can_undo());

    // Re-open, press Enter on `pill` -> commits in one undoable step.
    app.open_shape_picker();
    let pill_row = shape_picker_row_index("pill");
    app.shape_picker.select_row(pill_row);
    app.refresh_shape_picker_preview();
    let _ = run_headless_events(&mut app, 100, 34, &[key(KeyCode::Enter)]);
    assert!(!app.shape_picker.open);
    assert_eq!(
        detect_cap_shape(&app.config.globals).map(|r| r.id),
        Some("pill")
    );
    let _ = run_headless_events(&mut app, 100, 34, &[ctrl_key('z')]);
    assert_eq!(app.config, original_cfg);
}

// ---------------------------------------------------------------------------
// Task 1.2: SymbolPicker GlobalCap Apply Mode & Themes Surface swatches
// ---------------------------------------------------------------------------

#[test]
fn symbol_picker_global_cap_apply_mode_keyboard_mouse_live_preview_and_undo() {
    let mut app = test_app(NerdFontMode::On);
    let original_cfg = app.config.clone();

    // 1. Open SymbolPicker on GlobalCap Start -> Apply Mode bar visible with 4 pills.
    app.open_symbol_picker(
        SymbolPickerTarget::GlobalCap {
            side: CapSide::Start,
            title: "Global Start Cap".to_owned(),
        },
        None,
    );
    let buf = run_headless_events(&mut app, 100, 30, &[]);
    assert_eq!(app.symbol_picker.layout_rects.apply_mode_rects.len(), 4);
    assert!(buffer_text(&buf).contains("Apply:"));

    // Move to first symbol in Caps tab (`Round Left Pill` = U+E0B6).
    let _ = run_headless_events(&mut app, 100, 30, &[key(KeyCode::Right)]);
    let staged_sym = app
        .symbol_picker
        .staged_value
        .clone()
        .expect("staged glyph");

    // Keyboard `m` cycles ThisEdge -> MirrorPair -> CutoutBoth -> Chained -> ThisEdge
    // and updates live preview without mutating config or history.
    assert_eq!(app.symbol_picker.apply_mode, SymbolApplyMode::ThisEdge);
    assert_eq!(
        app.effective_preview_config().globals.start_cap.as_deref(),
        Some(staged_sym.as_str())
    );
    assert_eq!(app.config, original_cfg);

    let _ = run_headless_events(&mut app, 100, 30, &[key(KeyCode::Char('m'))]);
    assert_eq!(app.symbol_picker.apply_mode, SymbolApplyMode::MirrorPair);
    assert_eq!(
        app.effective_preview_config().globals.start_cap.as_deref(),
        Some(staged_sym.as_str())
    );
    assert_eq!(
        app.effective_preview_config().globals.end_cap.as_deref(),
        Some(mirror_cap_str(&staged_sym).as_str())
    );
    assert_eq!(
        app.effective_preview_config().globals.cap_join,
        CapJoinMode::Standalone
    );
    assert_eq!(app.config, original_cfg);
    assert!(!app.history.can_undo());

    let _ = run_headless_events(&mut app, 100, 30, &[key(KeyCode::Char('m'))]);
    assert_eq!(app.symbol_picker.apply_mode, SymbolApplyMode::CutoutBoth);
    assert_eq!(
        app.effective_preview_config().globals.start_cap.as_deref(),
        Some(staged_sym.as_str())
    );
    assert_eq!(
        app.effective_preview_config().globals.end_cap.as_deref(),
        Some(staged_sym.as_str())
    );

    let _ = run_headless_events(&mut app, 100, 30, &[key(KeyCode::Char('m'))]);
    assert_eq!(app.symbol_picker.apply_mode, SymbolApplyMode::Chained);
    assert_eq!(app.effective_preview_config().globals.start_cap, None);
    assert_eq!(
        app.effective_preview_config().globals.end_cap.as_deref(),
        Some(staged_sym.as_str())
    );
    assert_eq!(
        app.effective_preview_config().globals.cap_join,
        CapJoinMode::Chained
    );

    let _ = run_headless_events(&mut app, 100, 30, &[key(KeyCode::Char('m'))]);
    assert_eq!(app.symbol_picker.apply_mode, SymbolApplyMode::ThisEdge);

    // `m` inside Search mode types literal 'm' instead of cycling Apply Mode.
    let _ = run_headless_events(
        &mut app,
        100,
        30,
        &[key(KeyCode::Char('/')), key(KeyCode::Char('m'))],
    );
    assert_eq!(app.symbol_picker.input_mode, SymbolPickerInputMode::Search);
    assert_eq!(app.symbol_picker.search_query, "m");
    assert_eq!(app.symbol_picker.apply_mode, SymbolApplyMode::ThisEdge);
    let _ = run_headless_events(&mut app, 100, 30, &[key(KeyCode::Esc)]);
    assert_eq!(app.symbol_picker.input_mode, SymbolPickerInputMode::Browse);

    // Mouse click on `Mirror Pair` pill and verify live preview & single-undo commit.
    let mirror_r = app
        .symbol_picker
        .layout_rects
        .apply_mode_rects
        .iter()
        .find(|(m, _)| *m == SymbolApplyMode::MirrorPair)
        .expect("MirrorPair rect")
        .1;
    let _ = run_headless_events(&mut app, 100, 30, &[click_rect_center(mirror_r)]);
    assert_eq!(app.symbol_picker.apply_mode, SymbolApplyMode::MirrorPair);
    let apply_r = app.symbol_picker.layout_rects.apply_rect;
    let _ = run_headless_events(&mut app, 100, 30, &[click_rect_center(apply_r)]);
    assert!(!app.symbol_picker.open);
    let expected_end = mirror_cap_str(&app.config.globals.start_cap.clone().unwrap());
    assert_eq!(
        app.config.globals.end_cap.as_deref(),
        Some(expected_end.as_str())
    );
    assert!(app.history.can_undo());

    // Single undo reverts both start_cap and end_cap atomically.
    let _ = run_headless_events(&mut app, 100, 30, &[ctrl_key('z')]);
    assert_eq!(app.config, original_cfg);
    assert!(!app.history.can_undo());

    // Cancel isolation on Chained mode.
    app.open_symbol_picker(
        SymbolPickerTarget::GlobalCap {
            side: CapSide::End,
            title: "Global End Cap".to_owned(),
        },
        None,
    );
    let _ = run_headless_events(&mut app, 100, 30, &[key(KeyCode::Right)]);
    let chained_r = app
        .symbol_picker
        .layout_rects
        .apply_mode_rects
        .iter()
        .find(|(m, _)| *m == SymbolApplyMode::Chained)
        .expect("Chained rect")
        .1;
    let _ = run_headless_events(
        &mut app,
        100,
        30,
        &[click_rect_center(chained_r), key(KeyCode::Esc)],
    );
    assert!(!app.symbol_picker.open);
    assert_eq!(app.config, original_cfg);
    assert!(!app.history.can_undo());

    // 2. Non-GlobalCap targets MUST hide the Apply Mode bar completely.
    for target in [
        SymbolPickerTarget::InspectorWidgetCap {
            side: CapSide::Start,
            title: "Widget Start Cap".to_owned(),
        },
        SymbolPickerTarget::InspectorWidgetSeparator {
            title: "Widget Separator".to_owned(),
        },
        SymbolPickerTarget::InspectorOptionGlyph {
            key: "icon".to_owned(),
            label: "Widget Icon".to_owned(),
            allows_default: true,
        },
        SymbolPickerTarget::GlobalDefaultSeparator {
            title: "Default Separator".to_owned(),
        },
    ] {
        app.open_symbol_picker(target.clone(), None);
        let buf_non = run_headless_events(&mut app, 100, 30, &[]);
        assert!(
            app.symbol_picker.layout_rects.apply_mode_rects.is_empty(),
            "non-GlobalCap target {target:?} must hide apply_mode_rects"
        );
        let modal_text = rect_text(&buf_non, app.symbol_picker.layout_rects.window_rect);
        assert!(
            !modal_text.contains("Apply:"),
            "non-GlobalCap target {target:?} must not render Apply Mode bar"
        );
        app.cancel_symbol_picker();
    }
}

#[test]
fn themes_detail_surface_swatches_and_orthogonal_layout_color_live_preview() {
    for nf_mode in [NerdFontMode::On, NerdFontMode::Off] {
        let mut app = test_app(nf_mode);
        app.set_tab(WorkbenchTab::Themes);

        // Verify Surface & Surface Alt swatches render on Themes detail pane at 120x35.
        for preset_id in ["kanagawa-wave", "catppuccin-pilled", "kanagawa-powerline"] {
            let idx = app
                .themes
                .catalog
                .presets
                .iter()
                .position(|p| p.id == preset_id)
                .unwrap_or_else(|| panic!("missing built-in preset {preset_id}"));
            app.themes.selected_preset = idx;
            let buf = run_headless_events(&mut app, 120, 35, &[]);
            if nf_mode == NerdFontMode::Off {
                assert_no_bmp_pua(&buf, &format!("themes details {preset_id} NF off"));
            }
            let text = buffer_text(&buf);
            assert!(
                text.contains("Surface: \u{25cf}"),
                "{preset_id} ({nf_mode:?}) missing Surface swatch"
            );
            assert!(
                text.contains("Surface Alt: \u{25cf}"),
                "{preset_id} ({nf_mode:?}) missing Surface Alt swatch"
            );

            let pal = app.themes.catalog.presets[idx]
                .visual_globals
                .palette
                .as_ref()
                .expect("palette");
            let expected_surface =
                color_spec_to_ratatui(pal.surface.expect("surface"), app.resolved_color_level())
                    .expect("ratatui surface");
            let expected_alt = color_spec_to_ratatui(
                pal.surface_alt.expect("surface_alt"),
                app.resolved_color_level(),
            )
            .expect("ratatui surface_alt");
            let has_surface_fg = (0..buf.area.height).any(|y| {
                (0..buf.area.width).any(|x| {
                    buf[(x, y)].symbol() == "\u{25cf}" && buf[(x, y)].fg == expected_surface
                })
            });
            let has_alt_fg = (0..buf.area.height).any(|y| {
                (0..buf.area.width)
                    .any(|x| buf[(x, y)].symbol() == "\u{25cf}" && buf[(x, y)].fg == expected_alt)
            });
            assert!(
                has_surface_fg,
                "{preset_id}: missing colored surface swatch dot"
            );
            assert!(
                has_alt_fg,
                "{preset_id}: missing colored surface_alt swatch dot"
            );
        }
    }

    // Orthogonal `pilled` / `powerline` layout x `Color` preset live preview.
    let mut app = test_app(NerdFontMode::On);
    app.set_tab(WorkbenchTab::Themes);
    app.themes.apply_mode = ThemeApplyMode::LinesOnly;

    let color_idx = app
        .themes
        .catalog
        .presets
        .iter()
        .position(|p| p.id == "kanagawa-wave")
        .expect("kanagawa-wave");
    let expected_kw_surface = app.themes.catalog.presets[color_idx]
        .visual_globals
        .palette
        .as_ref()
        .unwrap()
        .surface;

    for layout_id in ["pilled", "powerline"] {
        let layout_idx = app
            .themes
            .catalog
            .presets
            .iter()
            .position(|p| p.id == layout_id)
            .unwrap_or_else(|| panic!("missing layout preset {layout_id}"));
        app.themes.selected_preset = layout_idx;
        let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Enter)]);
        let after_layout = app.config.clone();

        // Stage Color preset `kanagawa-wave` without mutating config.
        app.themes.selected_preset = color_idx;
        let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char(' '))]);
        assert_eq!(
            app.config, after_layout,
            "staged color preview must not mutate config"
        );

        let preview = app.effective_preview_config();
        assert_eq!(
            preview.globals.start_cap, after_layout.globals.start_cap,
            "{layout_id}: Color preview must preserve layout start_cap"
        );
        assert_eq!(
            preview.globals.end_cap, after_layout.globals.end_cap,
            "{layout_id}: Color preview must preserve layout end_cap"
        );
        assert_eq!(
            preview.globals.cap_join, after_layout.globals.cap_join,
            "{layout_id}: Color preview must preserve layout cap_join"
        );
        assert_eq!(
            preview.globals.palette.as_ref().and_then(|p| p.surface),
            expected_kw_surface,
            "{layout_id}: Color preview must apply kanagawa-wave surface"
        );
    }
}

// ---------------------------------------------------------------------------
// Task 1.3: Full 9-size responsive matrix under NerdFontMode::On and Off
// ---------------------------------------------------------------------------

#[test]
fn wave3_cap_style_screens_pass_nine_size_matrix_on_and_off() {
    let shape_idx = settings_row_index(&SettingsRow::GlobalCapShape);

    for nerd_font in [NerdFontMode::On, NerdFontMode::Off] {
        for (w, h) in CANONICAL_SIZES {
            let ctx = format!("{w}x{h} nf={nerd_font:?}");

            // 1. Settings modal scrolled to Element Shape / Capsule Fill / Cap Join.
            let mut app_settings = test_app(nerd_font);
            app_settings.open_settings();
            app_settings.settings.selected_row = shape_idx;
            let buf_s = run_headless_events(&mut app_settings, w, h, &[]);
            let s_win = app_settings.settings.window_rect;
            assert!(
                s_win.width > 0 && s_win.height > 0,
                "settings {ctx}: empty window"
            );
            assert_rounded_border(&buf_s, s_win, &format!("settings {ctx}"));
            let s_text = rect_text(&buf_s, s_win);
            assert!(
                !s_text.contains("Powerline (E8)"),
                "settings {ctx}: stale Powerline (E8)"
            );
            assert_no_bracket_button_chrome(&s_text, &format!("settings {ctx}"));
            if nerd_font == NerdFontMode::Off {
                assert_no_bmp_pua(&buf_s, &format!("settings {ctx}"));
            }
            if app_settings.settings.close_button_rect.width > 0 {
                assert!(
                    rect_inside(app_settings.settings.close_button_rect, s_win),
                    "settings {ctx}: close_button_rect out of bounds"
                );
            }
            let s_rows: Vec<(&str, Rect)> = app_settings
                .settings
                .row_rects
                .iter()
                .map(|(_, r)| ("row", *r))
                .collect();
            assert_pairwise_disjoint(&s_rows, &format!("settings rows {ctx}"));
            for (_, r) in &s_rows {
                assert!(
                    rect_inside(*r, s_win),
                    "settings {ctx}: row {r:?} outside {s_win:?}"
                );
            }
            if app_settings.settings.cap_shape_prev_rect.width > 0
                && app_settings.settings.cap_shape_next_rect.width > 0
            {
                assert_pairwise_disjoint(
                    &[
                        ("cap_shape_prev", app_settings.settings.cap_shape_prev_rect),
                        ("cap_shape_next", app_settings.settings.cap_shape_next_rect),
                    ],
                    &format!("settings cap_shape stepper {ctx}"),
                );
            }

            // 2. Element Shape Picker modal.
            let mut app_shape = test_app(nerd_font);
            app_shape.open_shape_picker();
            let buf_sp = run_headless_events(&mut app_shape, w, h, &[]);
            let sp_rects = app_shape.shape_picker.layout_rects.clone();
            let sp_win = sp_rects.window_rect;
            assert!(
                sp_win.width >= 10 && sp_win.height >= 6,
                "shape_picker {ctx}: too small"
            );
            assert_rounded_border(&buf_sp, sp_win, &format!("shape_picker {ctx}"));
            assert_no_bracket_button_chrome(
                &rect_text(&buf_sp, sp_win),
                &format!("shape_picker {ctx}"),
            );
            if nerd_font == NerdFontMode::Off {
                assert_no_bmp_pua(&buf_sp, &format!("shape_picker {ctx}"));
            }
            if h >= 20 {
                let layout = app_shape.last_layout.as_ref().expect("layout");
                assert!(
                    !rects_overlap(sp_win, layout.bottom_bar),
                    "shape_picker {ctx}: overlapped [4] Live Preview"
                );
            }
            let mut sp_controls: Vec<(&str, Rect)> = Vec::new();
            if sp_rects.close_button_rect.width > 0 {
                sp_controls.push(("close", sp_rects.close_button_rect));
            }
            if sp_rects.keep_spacing_rect.width > 0 {
                sp_controls.push(("keep_spacing", sp_rects.keep_spacing_rect));
            }
            if sp_rects.apply_rect.width > 0 {
                sp_controls.push(("apply", sp_rects.apply_rect));
            }
            if sp_rects.cancel_rect.width > 0 {
                sp_controls.push(("cancel", sp_rects.cancel_rect));
            }
            for (_, r) in &sp_rects.row_rects {
                sp_controls.push(("row", *r));
            }
            assert_pairwise_disjoint(&sp_controls, &format!("shape_picker {ctx}"));
            for (name, r) in &sp_controls {
                assert!(
                    rect_inside(*r, sp_win),
                    "shape_picker {ctx}: {name} {r:?} outside {sp_win:?}"
                );
            }
            // Fixed-slot button parity across focus changes.
            let apply_0 = sp_rects.apply_rect;
            let cancel_0 = sp_rects.cancel_rect;
            let _ = run_headless_events(&mut app_shape, w, h, &[key(KeyCode::Tab)]);
            assert_eq!(app_shape.shape_picker.layout_rects.apply_rect, apply_0);
            assert_eq!(app_shape.shape_picker.layout_rects.cancel_rect, cancel_0);

            // 3. SymbolPicker targeting GlobalCap (with Apply Mode bar).
            let mut app_sym = test_app(nerd_font);
            app_sym.open_symbol_picker(
                SymbolPickerTarget::GlobalCap {
                    side: CapSide::Start,
                    title: "Global Start Cap".to_owned(),
                },
                None,
            );
            let buf_sym = run_headless_events(&mut app_sym, w, h, &[]);
            let sym_rects = app_sym.symbol_picker.layout_rects.clone();
            let sym_win = sym_rects.window_rect;
            assert!(
                sym_win.width >= 10 && sym_win.height >= 6,
                "symbol_picker {ctx}: too small"
            );
            assert_rounded_border(&buf_sym, sym_win, &format!("symbol_picker {ctx}"));
            assert_no_bracket_button_chrome(
                &rect_text(&buf_sym, sym_win),
                &format!("symbol_picker {ctx}"),
            );
            if nerd_font == NerdFontMode::Off {
                assert_no_bmp_pua(&buf_sym, &format!("symbol_picker {ctx}"));
                assert!(
                    !contains_bmp_pua(&rect_text(&buf_sym, sym_win)),
                    "symbol_picker {ctx}: BMP PUA leaked inside modal"
                );
            }
            let mut sym_controls: Vec<(&str, Rect)> = Vec::new();
            if sym_rects.close_button_rect.width > 0 {
                sym_controls.push(("close", sym_rects.close_button_rect));
            }
            for (_, r) in &sym_rects.tab_rects {
                sym_controls.push(("tab", *r));
            }
            for (_, r) in &sym_rects.apply_mode_rects {
                sym_controls.push(("apply_mode", *r));
            }
            for (_, r) in &sym_rects.grid_cell_rects {
                sym_controls.push(("cell", *r));
            }
            if sym_rects.default_rect.width > 0 {
                sym_controls.push(("default", sym_rects.default_rect));
            }
            if sym_rects.none_rect.width > 0 {
                sym_controls.push(("none", sym_rects.none_rect));
            }
            if sym_rects.apply_rect.width > 0 {
                sym_controls.push(("apply", sym_rects.apply_rect));
            }
            if sym_rects.cancel_rect.width > 0 {
                sym_controls.push(("cancel", sym_rects.cancel_rect));
            }
            assert_pairwise_disjoint(&sym_controls, &format!("symbol_picker {ctx}"));
            for (name, r) in &sym_controls {
                assert!(
                    rect_inside(*r, sym_win),
                    "symbol_picker {ctx}: {name} {r:?} outside {sym_win:?}"
                );
            }
            if !sym_rects.apply_mode_rects.is_empty() {
                let am_y = sym_rects.apply_mode_rects[0].1.y;
                for (m, r) in &sym_rects.apply_mode_rects {
                    assert_eq!(
                        r.y, am_y,
                        "symbol_picker {ctx}: apply_mode {m:?} misaligned row"
                    );
                }
            }

            // 4. Themes tab with surface-backed compound preset selected.
            let mut app_themes = test_app(nerd_font);
            app_themes.set_tab(WorkbenchTab::Themes);
            let pill_idx = app_themes
                .themes
                .catalog
                .presets
                .iter()
                .position(|p| p.id == "catppuccin-pilled")
                .expect("catppuccin-pilled");
            app_themes.themes.selected_preset = pill_idx;
            let buf_th = run_headless_events(&mut app_themes, w, h, &[]);
            assert_no_bracket_button_chrome(&buffer_text(&buf_th), &format!("themes {ctx}"));
            if nerd_font == NerdFontMode::Off {
                assert_no_bmp_pua(&buf_th, &format!("themes {ctx}"));
            }
            let th_action_rects = [
                ("apply", app_themes.themes.apply_button_rect),
                ("revert", app_themes.themes.revert_button_rect),
                ("reload", app_themes.themes.reload_button_rect),
                ("export", app_themes.themes.export_button_rect),
                ("import", app_themes.themes.import_button_rect),
                ("bg", app_themes.themes.bg_toggle_rect),
            ];
            assert_pairwise_disjoint(&th_action_rects, &format!("themes actions {ctx}"));
            let filter_rects: Vec<(&str, Rect)> = app_themes
                .themes
                .filter_rects
                .iter()
                .map(|(_, r)| ("filter", *r))
                .collect();
            assert_pairwise_disjoint(&filter_rects, &format!("themes filters {ctx}"));
            let scope_rects: Vec<(&str, Rect)> = app_themes
                .themes
                .scope_rects
                .iter()
                .map(|(_, r)| ("scope", *r))
                .collect();
            assert_pairwise_disjoint(&scope_rects, &format!("themes scope {ctx}"));
            for (name, r) in th_action_rects
                .iter()
                .chain(filter_rects.iter())
                .chain(scope_rects.iter())
            {
                assert!(
                    r.right() <= w && r.bottom() <= h,
                    "themes {ctx}: {name} {r:?} exceeds viewport"
                );
            }
        }
    }
}
