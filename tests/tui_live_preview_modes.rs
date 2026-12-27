mod harness;

use agy_statusline::config::{
    Config, ConfigStatus, HideCondition, LineConfig, NerdFontMode, WidgetInstance, widget_ids,
};
use agy_statusline::render::RenderOptions;
use agy_statusline::tui::symbol_picker::{CapSide, SymbolPickerTarget, contains_bmp_pua};
use agy_statusline::tui::{
    InspectorTarget, WorkbenchApp, WorkbenchSection, WorkbenchTab, run_headless_events,
};
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use serde_json::json;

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

fn rect_within(inner: Rect, outer: Rect) -> bool {
    if inner.width == 0 || inner.height == 0 {
        return true;
    }
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

/// Builds a deterministic test config containing:
/// - 0: visible `custom_text` ("LEFT")
/// - 1: explicit `separator` (`" | "`)
/// - 2: `hide_when`-hidden `tool_confirmation` (`Working` mock has no pending confirmation)
/// - 3: `flex_spacer`
/// - 4: visible `custom_text` ("RIGHT")
fn make_edit_mode_app(nerd_font: NerdFontMode) -> WorkbenchApp {
    let mut left = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
    left.options.insert("text".to_owned(), json!("LEFT"));

    let mut sep = WidgetInstance::new(widget_ids::SEPARATOR);
    sep.options.insert("text".to_owned(), json!(" | "));

    let mut hidden_confirm = WidgetInstance::new(widget_ids::TOOL_CONFIRMATION);
    hidden_confirm.hide_when = vec![HideCondition::Empty];

    let flex = WidgetInstance::new(widget_ids::FLEX_SPACER);

    let mut right = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
    right.options.insert("text".to_owned(), json!("RIGHT"));

    let mut cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![left, sep, hidden_confirm, flex, right],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    cfg.globals.nerd_font = nerd_font;

    let mut app = WorkbenchApp::new(
        cfg,
        None,
        ConfigStatus::DefaultNewFile,
        RenderOptions::default(),
    );
    app.welcome.open = false;
    app
}

fn click_rendered_widget(app: &WorkbenchApp, line_index: usize, widget_index: usize) -> Event {
    let layout = app.last_layout.as_ref().expect("layout drawn");
    let line_rect = layout.preview_line_rects[line_index];
    let span = app.last_rendered_status.lines[line_index]
        .widget_spans
        .iter()
        .find(|s| s.widget_index == widget_index)
        .unwrap_or_else(|| {
            panic!(
                "missing WidgetHitSpan for line {line_index} widget {widget_index}; spans={:?}",
                app.last_rendered_status.lines[line_index].widget_spans
            )
        });
    assert!(span.width() > 0, "expected non-empty span for {span:?}");
    let col = line_rect
        .x
        .saturating_add(u16::try_from(span.start_col).expect("u16 col"));
    click(col, line_rect.y)
}

#[test]
fn live_preview_edit_and_in_use_toggle_header_geometry_and_pua_parity_across_all_canonical_sizes() {
    for nerd_font in [NerdFontMode::On, NerdFontMode::Off] {
        for (w, h) in CANONICAL_VIEWPORTS {
            let mut app = make_edit_mode_app(nerd_font);
            assert!(
                app.preview_edit_mode,
                "default preview_edit_mode must be true"
            );

            // Initial Edit mode draw.
            let edit_buf = run_headless_events(&mut app, w, h, &[]);
            let edit_text = harness::buffer_text(&edit_buf);
            let layout = app.last_layout.as_ref().expect("layout").clone();

            // Verify zero BMP PUA under NerdFontMode::Off across the entire terminal buffer.
            if nerd_font == NerdFontMode::Off {
                assert!(
                    !contains_bmp_pua(&edit_text),
                    "BMP PUA leaked under NerdFontMode::Off at {w}x{h} (Edit mode):\n{edit_text}"
                );
            }

            // Zero legacy square-bracket chrome in header.
            assert!(!edit_text.contains("[● Edit]"));
            assert!(!edit_text.contains("[○ In Use]"));
            assert!(!edit_text.contains("[+Line]"));
            assert!(!edit_text.contains("[+L]"));

            // Verify all bottom_header hit rects stay inside bottom_header with zero pairwise overlap.
            assert!(
                layout.edit_mode_toggle_rect.width > 0,
                "edit_mode_toggle_rect missing at {w}x{h}"
            );
            let mut header_rects = vec![
                layout.mock_prev_rect,
                layout.mock_badge_rect,
                layout.mock_next_rect,
                layout.ref_toggle_rect,
                layout.edit_mode_toggle_rect,
            ];
            header_rects.extend(layout.line_action_rects.iter().map(|(_, r)| *r));
            for r in &header_rects {
                assert!(
                    rect_within(*r, layout.bottom_header),
                    "header rect {r:?} outside {:?} at {w}x{h}",
                    layout.bottom_header
                );
            }
            for i in 0..header_rects.len() {
                for j in (i + 1)..header_rects.len() {
                    assert!(
                        !rects_overlap(header_rects[i], header_rects[j]),
                        "header rect overlap {:?} vs {:?} at {w}x{h}",
                        header_rects[i],
                        header_rects[j]
                    );
                }
            }

            // Edit mode exposes flex guide + hidden-widget & separator chips (on wide widths >= 60).
            let status_plain_edit = app.last_rendered_status.lines[0].plain.clone();
            assert!(
                app.last_rendered_status.lines[0].display_width
                    <= usize::from(layout.preview_inner.width),
                "status line overflowed preview_inner at {w}x{h}"
            );
            if w >= 60 {
                assert!(
                    status_plain_edit.contains("\u{25cc} confirm"),
                    "expected hidden confirm ghost chip at {w}x{h}: {status_plain_edit:?}"
                );
                assert!(
                    status_plain_edit.contains("\u{25cc} sep"),
                    "expected explicit separator chip at {w}x{h}: {status_plain_edit:?}"
                );
                assert!(
                    status_plain_edit.contains("flex") || status_plain_edit.contains('\u{2194}'),
                    "expected flex guide at {w}x{h}: {status_plain_edit:?}"
                );
            }

            // Toggle to In-Use mode via hotkey 'e'.
            let in_use_buf = run_headless_events(&mut app, w, h, &[key(KeyCode::Char('e'))]);
            assert!(!app.preview_edit_mode);
            let in_use_text = harness::buffer_text(&in_use_buf);
            if nerd_font == NerdFontMode::Off {
                assert!(
                    !contains_bmp_pua(&in_use_text),
                    "BMP PUA leaked under NerdFontMode::Off at {w}x{h} (In-Use mode)"
                );
            }
            let status_plain_in_use = app.last_rendered_status.lines[0].plain.clone();
            assert!(
                !status_plain_in_use.contains('\u{25cc}'),
                "In-Use mode must hide ghost chips at {w}x{h}: {status_plain_in_use:?}"
            );
            assert!(
                !status_plain_in_use.contains("flex") && !status_plain_in_use.contains('\u{2194}'),
                "In-Use mode must hide flex guides at {w}x{h}: {status_plain_in_use:?}"
            );

            // Toggle back to Edit mode via clicking layout.edit_mode_toggle_rect.
            let toggle_rect = app.last_layout.as_ref().unwrap().edit_mode_toggle_rect;
            let _ = run_headless_events(&mut app, w, h, &[click(toggle_rect.x, toggle_rect.y)]);
            assert!(
                app.preview_edit_mode,
                "clicking edit_mode_toggle_rect must restore Edit mode at {w}x{h}"
            );
            assert!(
                app.last_rendered_status.lines[0].display_width
                    <= usize::from(layout.preview_inner.width)
            );
        }
    }
}

#[test]
fn hotkey_e_is_suppressed_in_text_capture_modals_and_window_title_and_ref_bar_stays_in_use() {
    let mut app = make_edit_mode_app(NerdFontMode::Off);
    let _ = run_headless_events(&mut app, 120, 35, &[]);
    assert!(app.preview_edit_mode);

    // 1. TextCapture ('/' Gallery search) captures literal 'e' without toggling preview_edit_mode.
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Char('/')),
            key(KeyCode::Char('e')),
            key(KeyCode::Esc),
        ],
    );
    assert_eq!(app.gallery.search_query, "e");
    assert!(app.preview_edit_mode);

    // 2. Settings modal traps 'e'.
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Char(',')),
            key(KeyCode::Char('e')),
            key(KeyCode::Esc),
        ],
    );
    assert!(app.preview_edit_mode);

    // 3. Help dialog traps 'e'.
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Char('?')),
            key(KeyCode::Char('e')),
            key(KeyCode::Esc),
        ],
    );
    assert!(app.preview_edit_mode);

    // 4. Symbol Picker modal traps 'e'.
    app.open_symbol_picker(
        SymbolPickerTarget::GlobalCap {
            side: CapSide::Start,
            title: "Start Cap".to_owned(),
        },
        None,
    );
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Char('e')), key(KeyCode::Esc)],
    );
    assert!(app.preview_edit_mode);

    // 5. WindowTitle tab hides edit_mode_toggle_rect, ignores 'e', and keeps Ref Bar at edit_mode=false.
    app.set_tab(WorkbenchTab::WindowTitle);
    app.show_preview_reference = true;
    let buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('e'))]);
    let text = harness::buffer_text(&buf);
    let layout = app.last_layout.as_ref().unwrap();
    assert_eq!(layout.edit_mode_toggle_rect.width, 0);
    assert!(
        app.preview_edit_mode,
        "'e' must not toggle on WindowTitle tab"
    );
    assert!(text.contains("Ref Bar │"));
    assert!(
        !app.last_rendered_status.lines[0].plain.contains('\u{25cc}'),
        "WindowTitle Ref Bar must render at edit_mode=false: {:?}",
        app.last_rendered_status.lines[0].plain
    );
    assert!(
        !app.last_rendered_status.lines[0].plain.contains("flex"),
        "WindowTitle Ref Bar must not show flex guides: {:?}",
        app.last_rendered_status.lines[0].plain
    );
    assert!(
        !app.last_rendered_title.text.contains('\u{25cc}'),
        "Title preview must stay edit_mode=false"
    );
}

#[test]
fn edit_mode_full_interaction_parity_inspect_swap_reorder_and_delete_for_flex_hidden_and_separator()
{
    let mut app = make_edit_mode_app(NerdFontMode::On);
    let _ = run_headless_events(&mut app, 120, 35, &[]);
    assert!(app.preview_edit_mode);

    // Line 0 initial widgets: [0: custom_text("LEFT"), 1: separator, 2: tool_confirmation (hidden), 3: flex_spacer, 4: custom_text("RIGHT")]
    let initial_types = || -> Vec<String> {
        app.config.lines[0]
            .widgets
            .iter()
            .map(|w| w.widget_type.clone())
            .collect()
    };
    assert_eq!(
        initial_types(),
        vec![
            widget_ids::CUSTOM_TEXT,
            widget_ids::SEPARATOR,
            widget_ids::TOOL_CONFIRMATION,
            widget_ids::FLEX_SPACER,
            widget_ids::CUSTOM_TEXT,
        ]
    );

    // 1. Click-to-inspect each Edit-mode item (explicit separator #1, hidden widget #2, flex_spacer #3).
    for (idx, expected_type) in [
        (1usize, widget_ids::SEPARATOR),
        (2usize, widget_ids::TOOL_CONFIRMATION),
        (3usize, widget_ids::FLEX_SPACER),
    ] {
        // Clear active interaction so each click is a clean inspect click.
        let click_ev = click_rendered_widget(&app, 0, idx);
        let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Esc), click_ev]);
        assert_eq!(app.selected_bar_widget, Some((0, idx)));
        assert_eq!(
            app.inspector.target,
            Some(InspectorTarget::StatusLineWidget {
                line_index: 0,
                widget_index: idx,
            })
        );
        assert_eq!(app.config.lines[0].widgets[idx].widget_type, expected_type);
    }

    // 2. Click-to-swap: swap flex_spacer (#3) with hidden tool_confirmation (#2), then undo.
    let click_flex = click_rendered_widget(&app, 0, 3);
    let click_hidden = click_rendered_widget(&app, 0, 2);
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Esc), click_flex, click_hidden],
    );
    assert_eq!(
        app.config.lines[0].widgets[2].widget_type,
        widget_ids::FLEX_SPACER
    );
    assert_eq!(
        app.config.lines[0].widgets[3].widget_type,
        widget_ids::TOOL_CONFIRMATION
    );
    let _ = run_headless_events(&mut app, 120, 35, &[ctrl_key('z')]);
    assert_eq!(
        app.config.lines[0].widgets[3].widget_type,
        widget_ids::FLEX_SPACER
    );
    assert_eq!(
        app.config.lines[0].widgets[2].widget_type,
        widget_ids::TOOL_CONFIRMATION
    );

    // 3. '[' / ']' reorder on explicit separator (#1) -> shift right to #2, then back left to #1.
    let click_sep = click_rendered_widget(&app, 0, 1);
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Esc), click_sep, key(KeyCode::Char(']'))],
    );
    assert_eq!(
        app.config.lines[0].widgets[2].widget_type,
        widget_ids::SEPARATOR
    );
    assert_eq!(app.selected_bar_widget, Some((0, 2)));
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('['))]);
    assert_eq!(
        app.config.lines[0].widgets[1].widget_type,
        widget_ids::SEPARATOR
    );
    assert_eq!(app.selected_bar_widget, Some((0, 1)));

    // 4. Delete parity (undoable) for flex_spacer, hidden widget, and explicit separator.
    for (widget_idx, removed_type) in [
        (3usize, widget_ids::FLEX_SPACER),
        (2usize, widget_ids::TOOL_CONFIRMATION),
        (1usize, widget_ids::SEPARATOR),
    ] {
        let len_before = app.config.lines[0].widgets.len();
        let click_ev = click_rendered_widget(&app, 0, widget_idx);
        let _ = run_headless_events(
            &mut app,
            120,
            35,
            &[key(KeyCode::Esc), click_ev, key(KeyCode::Delete)],
        );
        assert_eq!(app.focused_section, WorkbenchSection::BottomBar);
        assert_eq!(app.config.lines[0].widgets.len(), len_before - 1);
        assert!(
            !app.config.lines[0]
                .widgets
                .iter()
                .any(|w| w.widget_type == removed_type),
            "{removed_type} should have been deleted"
        );
    }

    // Undo all 3 deletes -> all 3 Edit-mode items return immediately!
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[ctrl_key('z'), ctrl_key('z'), ctrl_key('z')],
    );
    assert_eq!(app.config.lines[0].widgets.len(), 5);
    assert!(
        app.last_rendered_status.lines[0]
            .plain
            .contains("\u{25cc} sep")
    );
    assert!(
        app.last_rendered_status.lines[0]
            .plain
            .contains("\u{25cc} confirm")
    );
    assert!(app.last_rendered_status.lines[0].plain.contains("flex"));

    // 5. Switch to In-Use mode via 'e' -> all edit-only guides and chips disappear immediately.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('e'))]);
    assert!(!app.preview_edit_mode);
    let in_use_plain = &app.last_rendered_status.lines[0].plain;
    assert!(!in_use_plain.contains('\u{25cc}'));
    assert!(!in_use_plain.contains("flex"));
    assert!(!in_use_plain.contains('\u{2194}'));
    assert!(in_use_plain.contains("LEFT"));
    assert!(in_use_plain.contains("RIGHT"));
}
