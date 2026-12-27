mod harness;

use agy_statusline::config::{Config, ConfigStatus, NerdFontMode};
use agy_statusline::render::RenderOptions;
use agy_statusline::tui::symbol_picker::{
    CapSide, SymbolPickerFooterFocus, SymbolPickerInputMode, SymbolPickerTab, SymbolPickerTarget,
    contains_bmp_pua,
};
use agy_statusline::tui::{InspectorTarget, TuiIcons, WorkbenchApp, run_headless_events};
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

const CANONICAL_VIEWPORTS: [(u16, u16); 9] = [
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

fn click(x: u16, y: u16) -> Event {
    Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    })
}

fn click_rect_center(r: Rect) -> Event {
    click(r.x + r.width / 2, r.y + r.height / 2)
}

fn make_app(nerd_font: NerdFontMode) -> WorkbenchApp {
    let mut cfg = Config::default();
    cfg.globals.nerd_font = nerd_font;
    let mut app = WorkbenchApp::new(
        cfg,
        None,
        ConfigStatus::DefaultNewFile,
        RenderOptions::default(),
    );
    app.welcome.open = false;
    app.inspector.target = Some(InspectorTarget::StatusLineWidget {
        line_index: 0,
        widget_index: 0,
    });
    app
}

fn rect_text(buf: &Buffer, rect: Rect) -> String {
    (rect.y..rect.bottom())
        .map(|y| {
            (rect.x..rect.right())
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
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

#[test]
fn symbol_picker_smart_default_tabs_and_nerd_font_off_pua_free_parity_across_viewports() {
    let nf_icons = TuiIcons::for_nerd_font(true);

    for (w, h) in CANONICAL_VIEWPORTS {
        // 1. Cap target opens on Caps in both Nerd Font ON and OFF.
        let mut app_cap_on = make_app(NerdFontMode::On);
        app_cap_on.open_symbol_picker(
            SymbolPickerTarget::InspectorWidgetCap {
                side: CapSide::Start,
                title: "Start Cap".to_owned(),
            },
            None,
        );
        assert_eq!(app_cap_on.symbol_picker.active_tab, SymbolPickerTab::Caps);
        let buf_on = run_headless_events(&mut app_cap_on, w, h, &[]);
        let rects_on = app_cap_on.symbol_picker.layout_rects.clone();
        let modal_on = rects_on.window_rect;
        assert!(modal_on.width >= 10 && modal_on.height >= 6, "at {w}x{h}");

        // Rounded Option A corners intact.
        assert_eq!(buf_on[(modal_on.x, modal_on.y)].symbol(), "╭");
        assert_eq!(buf_on[(modal_on.right() - 1, modal_on.y)].symbol(), "╮");
        assert_eq!(buf_on[(modal_on.x, modal_on.bottom() - 1)].symbol(), "╰");
        assert_eq!(
            buf_on[(modal_on.right() - 1, modal_on.bottom() - 1)].symbol(),
            "╯"
        );

        // [4] Live Preview stays uncovered on standard heights (>= 20).
        if h >= 20 {
            let layout = app_cap_on.last_layout.as_ref().expect("layout");
            assert!(
                !rects_overlap(modal_on, layout.bottom_bar),
                "modal overlapped [4] Live Preview at {w}x{h}"
            );
        }

        // All 4 tabs visible in Nerd Font ON (unless tight width clips last tab on 40 cols).
        if w >= 60 {
            assert_eq!(rects_on.tab_rects.len(), 4, "expected 4 tabs at {w}x{h}");
            assert_eq!(rects_on.tab_rects[1].0, SymbolPickerTab::NerdFont);
        }

        // Active tab (`Caps`) has tight rounded pill caps in Nerd Font ON.
        let (first_tab, first_tab_r) = rects_on.tab_rects[0];
        assert_eq!(first_tab, SymbolPickerTab::Caps);
        assert_eq!(
            buf_on[(first_tab_r.x, first_tab_r.y)].symbol(),
            nf_icons.pill_left
        );
        assert_eq!(
            buf_on[(first_tab_r.right() - 1, first_tab_r.y)].symbol(),
            nf_icons.pill_right
        );

        // Zero square-bracket chrome on modal border, tab bar, and footer action buttons.
        let top_border = rect_text(
            &buf_on,
            Rect::new(modal_on.x, modal_on.y, modal_on.width, 1),
        );
        assert!(!top_border.contains("[× Close]"));
        let footer_y = modal_on.bottom().saturating_sub(2);
        let footer_row = rect_text(&buf_on, Rect::new(modal_on.x, footer_y, modal_on.width, 1));
        for forbidden in [
            "[Default]",
            "[None]",
            "[Apply]",
            "[Cancel]",
            "[Def]",
            "[Esc]",
        ] {
            assert!(
                !footer_row.contains(forbidden),
                "found square-bracket chrome {forbidden} at {w}x{h}"
            );
        }

        // 2. Nerd Font OFF: icon target opens on Emoji, hides Nerd Font tab, emits zero BMP PUA.
        let mut app_off = make_app(NerdFontMode::Off);
        app_off.open_symbol_picker(
            SymbolPickerTarget::InspectorOptionGlyph {
                key: "icon".to_owned(),
                label: "Model · Icon".to_owned(),
                allows_default: true,
            },
            None,
        );
        assert_eq!(app_off.symbol_picker.active_tab, SymbolPickerTab::Emoji);

        for &tab in SymbolPickerTab::visible_tabs(false) {
            app_off.symbol_picker.set_tab(tab, false);
            let buf_off = run_headless_events(&mut app_off, w, h, &[]);
            let rects_off = app_off.symbol_picker.layout_rects.clone();
            assert!(
                !rects_off
                    .tab_rects
                    .iter()
                    .any(|(t, _)| *t == SymbolPickerTab::NerdFont),
                "NerdFont tab leaked in OFF mode at {w}x{h}"
            );
            let modal_text = rect_text(&buf_off, rects_off.window_rect);
            assert!(
                !contains_bmp_pua(&modal_text),
                "BMP PUA leaked in OFF mode on tab {tab:?} at {w}x{h}: {modal_text:?}"
            );
        }
    }
}

#[test]
fn symbol_picker_emoji_grid_has_uniform_non_overlapping_cells_and_intact_borders() {
    for (w, h) in CANONICAL_VIEWPORTS {
        let mut app = make_app(NerdFontMode::On);
        app.open_symbol_picker(
            SymbolPickerTarget::InspectorOptionGlyph {
                key: "icon".to_owned(),
                label: "Widget Icon".to_owned(),
                allows_default: true,
            },
            None,
        );
        app.symbol_picker.set_tab(SymbolPickerTab::Emoji, true);
        let buf = run_headless_events(&mut app, w, h, &[]);
        let rects = &app.symbol_picker.layout_rects;
        let modal = rects.window_rect;

        assert!(
            !rects.grid_cell_rects.is_empty(),
            "expected visible emoji cells at {w}x{h}"
        );
        let expected_cell_w = rects.grid_cell_rects[0].1.width;
        assert!(expected_cell_w >= 4, "cell_w too narrow at {w}x{h}");

        for (i, &(_, cell_r)) in rects.grid_cell_rects.iter().enumerate() {
            assert_eq!(
                cell_r.width, expected_cell_w,
                "non-uniform emoji cell width at {w}x{h}"
            );
            assert!(
                cell_r.x > modal.x && cell_r.right() < modal.right(),
                "emoji cell drifted into modal border at {w}x{h}: {cell_r:?} vs {modal:?}"
            );
            for &(_, other_r) in &rects.grid_cell_rects[(i + 1)..] {
                assert!(
                    !rects_overlap(cell_r, other_r),
                    "overlapping grid cells at {w}x{h}: {cell_r:?} vs {other_r:?}"
                );
            }
        }

        // Right vertical border stays intact on every inner row (no 2-cell emoji spillover).
        for y in (modal.y + 1)..(modal.bottom() - 1) {
            assert_eq!(
                buf[(modal.right() - 1, y)].symbol(),
                "│",
                "right modal border corrupted at row {y} on {w}x{h}"
            );
        }
    }
}

#[test]
fn symbol_picker_live_staging_single_undo_cancel_and_fixed_slot_footer_buttons() {
    let mut app = make_app(NerdFontMode::On);
    let original_start_cap = app.config.lines[0].widgets[0].start_cap.clone();
    assert!(!app.is_dirty());
    assert!(!app.history.can_undo());

    // Open picker for placed widget start_cap.
    app.open_symbol_picker(
        SymbolPickerTarget::InspectorWidgetCap {
            side: CapSide::Start,
            title: "Model · Start Cap".to_owned(),
        },
        original_start_cap.clone(),
    );
    let _ = run_headless_events(&mut app, 120, 35, &[]);

    // Measure footer button rects when Grid is focused vs when Apply is focused -> zero shift!
    let rects_unfocused = app.symbol_picker.layout_rects.clone();
    app.symbol_picker.footer_focus = SymbolPickerFooterFocus::Apply;
    let _ = run_headless_events(&mut app, 120, 35, &[]);
    let rects_focused = app.symbol_picker.layout_rects.clone();
    assert_eq!(rects_unfocused.default_rect, rects_focused.default_rect);
    assert_eq!(rects_unfocused.none_rect, rects_focused.none_rect);
    assert_eq!(rects_unfocused.apply_rect, rects_focused.apply_rect);
    assert_eq!(rects_unfocused.cancel_rect, rects_focused.cancel_rect);
    app.symbol_picker.footer_focus = SymbolPickerFooterFocus::Grid;

    // Move across multiple symbols: effective_preview_config updates, but config stays untouched!
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Right), key(KeyCode::Right)],
    );
    let staged = app.symbol_picker.staged_value.clone();
    assert!(staged.is_some());
    assert_eq!(
        app.effective_preview_config().lines[0].widgets[0].start_cap,
        staged
    );
    assert_eq!(app.config.lines[0].widgets[0].start_cap, original_start_cap);
    assert!(!app.is_dirty());
    assert!(!app.history.can_undo());

    // Confirm via ( Apply ) button click -> single undoable HistoryStack commit.
    let apply_r = app.symbol_picker.layout_rects.apply_rect;
    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(apply_r)]);
    assert!(!app.symbol_picker.open);
    assert_eq!(app.config.lines[0].widgets[0].start_cap, staged);
    assert!(app.is_dirty());
    assert!(app.history.can_undo());

    // Single Ctrl+Z reverts completely.
    let _ = run_headless_events(&mut app, 120, 35, &[ctrl_key('z')]);
    assert_eq!(app.config.lines[0].widgets[0].start_cap, original_start_cap);
    assert!(!app.history.can_undo());

    // Open again, preview a change, then cancel via Esc -> zero history entries, original restored.
    app.open_symbol_picker(
        SymbolPickerTarget::InspectorWidgetCap {
            side: CapSide::Start,
            title: "Model · Start Cap".to_owned(),
        },
        original_start_cap.clone(),
    );
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Right), key(KeyCode::Esc)]);
    assert!(!app.symbol_picker.open);
    assert_eq!(app.config.lines[0].widgets[0].start_cap, original_start_cap);
    assert_eq!(
        app.effective_preview_config().lines[0].widgets[0].start_cap,
        original_start_cap
    );
    assert!(!app.history.can_undo());
}

#[test]
fn symbol_picker_search_custom_default_none_and_mouse_interactions() {
    let mut app = make_app(NerdFontMode::On);
    app.open_symbol_picker(
        SymbolPickerTarget::GlobalDefaultSeparator {
            title: "Default Separator".to_owned(),
        },
        app.config.globals.default_separator.clone(),
    );
    let _ = run_headless_events(&mut app, 120, 35, &[]);

    // 1. Click search bar, type "rocket", verify text input active & filtered results.
    let search_r = app.symbol_picker.layout_rects.search_bar_rect;
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            click_rect_center(search_r),
            key(KeyCode::Char('r')),
            key(KeyCode::Char('o')),
            key(KeyCode::Char('c')),
            key(KeyCode::Char('k')),
            key(KeyCode::Char('e')),
            key(KeyCode::Char('t')),
        ],
    );
    assert_eq!(app.symbol_picker.input_mode, SymbolPickerInputMode::Search);
    assert!(app.is_text_input_active());
    assert!(!app.symbol_picker.filtered_entries(true).is_empty());

    // Esc clears search and exits search mode without closing modal.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Esc)]);
    assert!(app.symbol_picker.open);
    assert_eq!(app.symbol_picker.input_mode, SymbolPickerInputMode::Browse);
    assert!(app.symbol_picker.search_query.is_empty());

    // 2. Click ( None ) -> stages None; click ( Default ) -> stages Some(" | ").
    let none_r = app.symbol_picker.layout_rects.none_rect;
    let def_r = app.symbol_picker.layout_rects.default_rect;
    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(none_r)]);
    assert_eq!(app.symbol_picker.staged_value, None);
    assert_eq!(
        app.effective_preview_config().globals.default_separator,
        None
    );

    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(def_r)]);
    assert_eq!(
        app.symbol_picker.staged_value,
        Config::default().globals.default_separator
    );

    // 3. Click Custom bar, enter " :: ", commit with Enter, then apply with Enter.
    let custom_r = app.symbol_picker.layout_rects.custom_input_rect;
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            click_rect_center(custom_r),
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Char(':')),
            key(KeyCode::Char(':')),
            key(KeyCode::Enter),
            key(KeyCode::Enter),
        ],
    );
    assert!(!app.symbol_picker.open);
    assert_eq!(app.config.globals.default_separator.as_deref(), Some("::"));

    // 4. Open again, click tab pill -> switches tab; double-click cell -> commits; close button cancels.
    app.open_symbol_picker(
        SymbolPickerTarget::GlobalCap {
            side: CapSide::End,
            title: "Global End Cap".to_owned(),
        },
        None,
    );
    let _ = run_headless_events(&mut app, 120, 35, &[]);
    let symbols_tab_r = app
        .symbol_picker
        .layout_rects
        .tab_rects
        .iter()
        .find(|(t, _)| *t == SymbolPickerTab::Symbols)
        .expect("Symbols tab rect")
        .1;
    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(symbols_tab_r)]);
    assert_eq!(app.symbol_picker.active_tab, SymbolPickerTab::Symbols);

    let cell0_r = app.symbol_picker.layout_rects.grid_cell_rects[0].1;
    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(cell0_r)]);
    assert!(app.symbol_picker.open, "first click stages without closing");
    let expected_glyph = app.symbol_picker.staged_value.clone();
    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(cell0_r)]);
    assert!(!app.symbol_picker.open, "double-click commits and closes");
    assert_eq!(app.config.globals.end_cap, expected_glyph);

    // Clicking top-right close pill cancels cleanly.
    app.open_symbol_picker(
        SymbolPickerTarget::InspectorWidgetSeparator {
            title: "Widget Separator".to_owned(),
        },
        None,
    );
    let _ = run_headless_events(&mut app, 120, 35, &[]);
    let close_r = app.symbol_picker.layout_rects.close_button_rect;
    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(close_r)]);
    assert!(!app.symbol_picker.open);
}
