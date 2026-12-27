mod harness;

use agy_statusline::config::{
    ColorSpec, Config, ConfigStatus, HideCondition, WidgetInstance, widget_ids,
};
use agy_statusline::render::RenderOptions;
use agy_statusline::tui::inspector::{ColorSlot, InspectorRow, TriBoolField, build_inspector_rows};
use agy_statusline::tui::{
    ActiveItem, LayoutMode, WorkbenchApp, WorkbenchPrefs, WorkbenchSection, WorkbenchTab,
    render_workbench_frame, run_headless_events,
};
use agy_statusline::widgets::MockScenario;
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use serde_json::json;

fn default_app() -> WorkbenchApp {
    let mut app = WorkbenchApp::new(
        Config::default(),
        None,
        ConfigStatus::DefaultNewFile,
        RenderOptions::default(),
    );
    app.welcome.open = false;
    app
}

fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn ctrl_key(ch: char) -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL))
}

fn mouse(kind: MouseEventKind, column: u16, row: u16) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    })
}

#[test]
fn gallery_search_category_filtering_and_live_mock_updates() {
    let mut app = default_app();
    let initial_buf = run_headless_events(&mut app, 160, 45, &[]);
    let initial_text = harness::buffer_text(&initial_buf);
    assert!(initial_text.contains("1 \u{00b7} Agent State"));
    assert!(initial_text.contains("\u{2315}"));
    assert!(initial_text.contains('╭') && initial_text.contains('╯'));
    assert!(initial_text.contains("WORKING"));

    // Activate '/' search and type "git".
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('/')),
            key(KeyCode::Char('g')),
            key(KeyCode::Char('i')),
            key(KeyCode::Char('t')),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.gallery.search_query, "git");
    assert_eq!(app.gallery.tile_rects.len(), 5);
    assert!(
        app.gallery
            .tile_rects
            .iter()
            .all(|(id, _)| id.starts_with("git_"))
    );

    // Clear search, then click [Git] category chip -> only Git VCS widgets remain.
    app.gallery.search_query.clear();
    let _ = run_headless_events(&mut app, 160, 45, &[]);
    let git_chip = app
        .gallery
        .category_rects
        .iter()
        .find(|(cat, _)| *cat == Some(agy_statusline::widgets::WidgetCategory::GitVcs))
        .expect("Git chip rect")
        .1;
    let git_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            git_chip.x,
            git_chip.y,
        )],
    );
    assert_eq!(app.gallery.tile_rects.len(), 5);
    assert!(harness::buffer_text(&git_buf).contains("Git Status"));

    // Click [All] to restore all 33 widgets, then switch MockScenario to Error.
    let all_chip = app
        .gallery
        .category_rects
        .iter()
        .find(|(cat, _)| cat.is_none())
        .expect("All chip rect")
        .1;
    let err_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                all_chip.x,
                all_chip.y,
            ),
            key(KeyCode::Char('m')),
            key(KeyCode::Char('m')),
            key(KeyCode::Char('m')),
        ],
    );
    assert_eq!(app.mock_scenario, MockScenario::Error);
    let err_text = harness::buffer_text(&err_buf);
    assert!(err_text.contains("ERROR"));
}

#[test]
fn inspector_edits_options_colors_e7_hide_rules_and_v2_slots_with_undo() {
    let mut app = default_app();
    let _ = run_headless_events(&mut app, 160, 45, &[]);

    // Select widget 3 (`git_status`) via BottomBar navigation ('4', 'l' x3).
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('4')),
            key(KeyCode::Char('l')),
            key(KeyCode::Char('l')),
            key(KeyCode::Char('l')),
        ],
    );
    assert_eq!(app.selected_bar_widget, Some((0, 3)));

    // Focus Inspector ('3') and jump to bottom ('G') to verify v2 read-only extension slots.
    let buf = run_headless_events(
        &mut app,
        160,
        45,
        &[key(KeyCode::Char('3')), key(KeyCode::Char('G'))],
    );
    let text = harness::buffer_text(&buf);
    assert!(text.contains("Gradient (E4)"));
    assert!(!text.contains("Powerline (E8)"));
    assert!(text.contains("Custom Command (D4)"));

    let rows = build_inspector_rows(&app);

    let find_row = |pred: fn(&InspectorRow) -> bool| -> usize {
        rows.iter().position(pred).expect("expected inspector row")
    };

    // Bold toggle.
    let bold_row = find_row(|r| {
        matches!(
            r,
            InspectorRow::CommonTriBool {
                field: TriBoolField::Bold,
                ..
            }
        )
    });
    app.inspector.selected_row = bold_row;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert_eq!(app.config.lines[0].widgets[3].bold, Some(true));

    // Single compact ColorRow for Foreground: open Visual Color Picker -> Basic 16 Swatch.
    let fg_row = find_row(|r| {
        matches!(
            r,
            InspectorRow::ColorRow {
                slot: ColorSlot::Fg,
                ..
            }
        )
    });
    assert_eq!(
        rows.iter()
            .filter(|r| matches!(r, InspectorRow::ColorRow { .. }))
            .count(),
        4
    );
    app.inspector.selected_row = fg_row;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Right),
            key(KeyCode::Enter),
        ],
    );
    assert!(matches!(
        app.config.lines[0].widgets[3].fg,
        Some(ColorSpec::Basic(_))
    ));

    // Re-open picker -> switch to 256 Grid ('2'), step right, apply.
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Char('2')),
            key(KeyCode::Right),
            key(KeyCode::Enter),
        ],
    );
    assert!(matches!(
        app.config.lines[0].widgets[3].fg,
        Some(ColorSpec::Ansi256(_))
    ));

    // Re-open picker -> press '#' quick-hex, enter #ff5500, commit hex, then Enter to apply.
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Char('#')),
            key(KeyCode::Char('f')),
            key(KeyCode::Char('f')),
            key(KeyCode::Char('5')),
            key(KeyCode::Char('5')),
            key(KeyCode::Char('0')),
            key(KeyCode::Char('0')),
            key(KeyCode::Enter),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(
        app.config.lines[0].widgets[3].fg,
        Some(ColorSpec::Rgb {
            r: 0xff,
            g: 0x55,
            b: 0x00,
        })
    );

    // Direct Backspace on ColorRow clears fg back to None with undo support, then Ctrl+Z restores it.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Backspace)]);
    assert_eq!(app.config.lines[0].widgets[3].fg, None);
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(
        app.config.lines[0].widgets[3].fg,
        Some(ColorSpec::Rgb {
            r: 0xff,
            g: 0x55,
            b: 0x00,
        })
    );

    // Toggle a schema Bool option (`show_branch` or first OptionBool).
    let bool_row = find_row(|r| matches!(r, InspectorRow::OptionBool { .. }));
    app.inspector.selected_row = bool_row;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert!(!app.config.lines[0].widgets[3].options.is_empty());

    // Toggle E7 hide_when (`NoVcs`).
    let hide_row = find_row(|r| {
        matches!(
            r,
            InspectorRow::HideConditionRow {
                condition: HideCondition::NoVcs
            }
        )
    });
    app.inspector.selected_row = hide_row;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert!(
        !app.config.lines[0].widgets[3]
            .hide_when
            .contains(&HideCondition::NoVcs)
    );

    // Undo restores NoVcs.
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert!(
        app.config.lines[0].widgets[3]
            .hide_when
            .contains(&HideCondition::NoVcs)
    );
}

#[test]
fn narrow_80x24_inspector_opens_as_overlay_preserving_title_and_bottom_and_dismisses_with_esc_or_tab()
 {
    let mut app = default_app();
    let closed_buf = run_headless_events(&mut app, 80, 24, &[]);
    assert_eq!(
        app.last_layout.as_ref().unwrap().mode,
        LayoutMode::NarrowOverlay
    );
    assert!(!app.inspector_overlay_open);
    let closed_text = harness::buffer_text(&closed_buf);
    assert!(closed_text.contains("4 Live Preview"));
    assert!(!closed_text.contains("Title:"));

    // Select a Gallery widget with Enter -> overlay opens, Live Preview & Reference stay visible.
    let open_buf = run_headless_events(
        &mut app,
        80,
        24,
        &[key(KeyCode::Char('v')), key(KeyCode::Enter)],
    );
    assert!(app.inspector_overlay_open);
    let open_text = harness::buffer_text(&open_buf);
    assert!(open_text.contains("3 Inspector Overlay"));
    assert!(open_text.contains("Ref Title │"));
    assert!(open_text.contains("4 Live Preview"));

    // Dismiss with Tab.
    let after_tab = run_headless_events(&mut app, 80, 24, &[key(KeyCode::Tab)]);
    assert!(!app.inspector_overlay_open);
    assert!(!harness::buffer_text(&after_tab).contains("3 Inspector Overlay"));
    assert_eq!(app.active_tab, WorkbenchTab::StatusLine);

    // Click a widget on the Bottom Preview Bar -> overlay opens; Esc dismisses it.
    let line_rect = app.last_layout.as_ref().unwrap().preview_line_rects[0];
    let span0 = app.last_rendered_status.lines[0].widget_spans[0].clone();
    let open_from_bar = run_headless_events(
        &mut app,
        80,
        24,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            line_rect.x + u16::try_from(span0.start_col).unwrap(),
            line_rect.y,
        )],
    );
    assert!(app.inspector_overlay_open);
    assert!(harness::buffer_text(&open_from_bar).contains("3 Inspector Overlay"));

    let after_esc = run_headless_events(&mut app, 80, 24, &[key(KeyCode::Esc)]);
    assert!(!app.inspector_overlay_open);
    assert!(app.interaction.active.is_none());
    assert!(!harness::buffer_text(&after_esc).contains("3 Inspector Overlay"));
}

#[test]
fn window_title_tab_edits_widgets_separator_and_max_length_with_live_preview_and_undo() {
    let mut app = default_app();
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Tab)]);
    assert_eq!(app.active_tab, WorkbenchTab::WindowTitle);

    // Select a Gallery widget (`model`) and add to Window Title via Inspector action.
    app.inspector
        .inspect_gallery_widget(widget_ids::MODEL.to_owned());
    let rows = build_inspector_rows(&app);
    let add_title_row = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::ActionAddToTitle))
        .expect("ActionAddToTitle");
    let orig_len = app.config.title.widgets.len();
    app.inspector.selected_row = add_title_row;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[key(KeyCode::Char('3')), key(KeyCode::Enter)],
    );
    assert_eq!(app.config.title.widgets.len(), orig_len + 1);

    // Reorder title widget with '['.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('['))]);
    assert_eq!(
        app.config.title.widgets[orig_len - 1].widget_type,
        widget_ids::MODEL
    );

    // Edit title.separator -> Top Title preview reflects " :: ".
    let rows2 = build_inspector_rows(&app);
    let sep_row = rows2
        .iter()
        .position(|r| matches!(r, InspectorRow::TitleSeparator))
        .expect("TitleSeparator");
    app.inspector.selected_row = sep_row;
    let title_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Char(' ')),
            key(KeyCode::Char(':')),
            key(KeyCode::Char(':')),
            key(KeyCode::Char(' ')),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.config.title.separator.as_deref(), Some(" :: "));
    let title_y = app
        .last_layout
        .as_ref()
        .unwrap()
        .title_preview_rect
        .expect("title_preview_rect at 160x45")
        .y;
    let title_row = &harness::buffer_lines(&title_buf)[usize::from(title_y)];
    assert!(title_row.contains(" :: "));

    // Edit title.max_length -> truncated Top Title updates immediately, Ctrl+Z undoes.
    let rows3 = build_inspector_rows(&app);
    let max_row = rows3
        .iter()
        .position(|r| matches!(r, InspectorRow::TitleMaxLength))
        .expect("TitleMaxLength");
    app.inspector.selected_row = max_row;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('h'))]);
    assert_eq!(app.config.title.max_length, Some(75));
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(app.config.title.max_length, Some(80));
}

#[test]
fn click_activate_hover_swap_place_deselect_and_inspector_click_while_active() {
    let mut app = default_app();
    let _ = run_headless_events(&mut app, 160, 45, &[]);

    let line_rect = app.last_layout.as_ref().unwrap().preview_line_rects[0];
    let span0 = app.last_rendered_status.lines[0].widget_spans[0].clone();
    let span2 = app.last_rendered_status.lines[0].widget_spans[2].clone();
    let w0_orig = app.config.lines[0].widgets[span0.widget_index]
        .widget_type
        .clone();
    let w2_orig = app.config.lines[0].widgets[span2.widget_index]
        .widget_type
        .clone();

    let col0 = line_rect.x + u16::try_from(span0.start_col).unwrap();
    let col2 = line_rect.x + u16::try_from(span2.start_col).unwrap();
    let row = line_rect.y;

    // 1. Click widget A -> activates (ACTIVE pill shown, no SWAP/PLACE);
    //    hover widget B -> shows SWAP pill; click B -> swaps with undo.
    let active_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(MouseEventKind::Down(MouseButton::Left), col0, row)],
    );
    let active_text = harness::buffer_text(&active_buf);
    assert!(active_text.contains(" ACTIVE "));
    assert!(!active_text.contains(" SWAP "));
    assert!(!active_text.contains(" PLACE "));
    assert_eq!(
        app.interaction.active,
        Some(ActiveItem::BarWidget {
            line_index: 0,
            widget_index: span0.widget_index,
        })
    );

    let hovered_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(MouseEventKind::Moved, col2, row)],
    );
    assert!(harness::buffer_text(&hovered_buf).contains(" SWAP "));

    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(MouseEventKind::Down(MouseButton::Left), col2, row)],
    );
    assert!(app.interaction.active.is_none());
    assert_eq!(
        app.config.lines[0].widgets[span0.widget_index].widget_type,
        w2_orig
    );
    assert_eq!(
        app.config.lines[0].widgets[span2.widget_index].widget_type,
        w0_orig
    );
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(
        app.config.lines[0].widgets[span0.widget_index].widget_type,
        w0_orig
    );

    // 2. Activate a gallery tile, hover an empty trailing slot -> [PLACE], click -> places widget.
    let tile_rect = app
        .gallery
        .tile_rects
        .iter()
        .find(|(id, _)| id == widget_ids::MEMORY)
        .expect("memory tile")
        .1;
    let empty_col = line_rect.right().saturating_sub(2);
    let place_hover_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                tile_rect.x + 1,
                tile_rect.y + 1,
            ),
            mouse(MouseEventKind::Moved, empty_col, row),
        ],
    );
    assert!(harness::buffer_text(&place_hover_buf).contains(" PLACE "));

    let count_before = app.config.lines[0].widgets.len();
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            empty_col,
            row,
        )],
    );
    assert_eq!(app.config.lines[0].widgets.len(), count_before + 1);
    assert_eq!(
        app.config.lines[0].widgets.last().unwrap().widget_type,
        widget_ids::MEMORY
    );

    // 3. Re-clicking active element or pressing Esc deselects without mutating Config.
    let undo_before = app.history.undo_len();
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            mouse(MouseEventKind::Down(MouseButton::Left), col0, row),
            mouse(MouseEventKind::Down(MouseButton::Left), col0, row),
        ],
    );
    assert!(app.interaction.active.is_none());
    assert_eq!(app.history.undo_len(), undo_before);

    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            mouse(MouseEventKind::Down(MouseButton::Left), col0, row),
            key(KeyCode::Esc),
        ],
    );
    assert!(app.interaction.active.is_none());
    assert_eq!(app.history.undo_len(), undo_before);

    // 4. Clicking Property Inspector control while a widget is active applies Inspector control
    // without triggering a swap or placement!
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(MouseEventKind::Down(MouseButton::Left), col0, row)],
    );
    assert!(app.interaction.active.is_some());
    let rows = build_inspector_rows(&app);
    let bold_row_idx = rows
        .iter()
        .position(|r| {
            matches!(
                r,
                InspectorRow::CommonTriBool {
                    field: TriBoolField::Bold,
                    ..
                }
            )
        })
        .expect("bold row");
    let bold_rect = app
        .inspector
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == bold_row_idx)
        .expect("bold row rect")
        .1;

    let order_before: Vec<String> = app.config.lines[0]
        .widgets
        .iter()
        .map(|w| w.widget_type.clone())
        .collect();
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            bold_rect.x + 1,
            bold_rect.y,
        )],
    );
    let order_after: Vec<String> = app.config.lines[0]
        .widgets
        .iter()
        .map(|w| w.widget_type.clone())
        .collect();
    assert_eq!(order_after, order_before);
    assert_eq!(
        app.config.lines[0].widgets[span0.widget_index].bold,
        Some(true)
    );
}

#[test]
fn opt_in_drag_and_drop_and_hovered_pane_scroll_routing() {
    let mut app = default_app();
    let _ = run_headless_events(&mut app, 120, 30, &[]);

    let line_rect = app.last_layout.as_ref().unwrap().preview_line_rects[0];
    let span0 = app.last_rendered_status.lines[0].widget_spans[0].clone();
    let span2 = app.last_rendered_status.lines[0].widget_spans[2].clone();
    let col0 = line_rect.x + u16::try_from(span0.start_col).unwrap();
    let col2 = line_rect.x + u16::try_from(span2.start_col).unwrap();
    let row = line_rect.y;
    let orig_order: Vec<String> = app.config.lines[0]
        .widgets
        .iter()
        .map(|w| w.widget_type.clone())
        .collect();

    // Default drag_and_drop == false -> Drag + Up leaves widget order unchanged.
    let _ = run_headless_events(
        &mut app,
        120,
        30,
        &[
            mouse(MouseEventKind::Down(MouseButton::Left), col0, row),
            mouse(MouseEventKind::Drag(MouseButton::Left), col2, row),
            mouse(MouseEventKind::Up(MouseButton::Left), col2, row),
        ],
    );
    let after_disabled: Vec<String> = app.config.lines[0]
        .widgets
        .iter()
        .map(|w| w.widget_type.clone())
        .collect();
    assert_eq!(after_disabled, orig_order);
    app.interaction.clear_active();

    // Opt in -> Drag + Up swaps widgets with undo.
    app.set_prefs(WorkbenchPrefs {
        drag_and_drop: true,
        ..WorkbenchPrefs::default()
    });
    let _ = run_headless_events(
        &mut app,
        120,
        30,
        &[
            mouse(MouseEventKind::Down(MouseButton::Left), col0, row),
            mouse(MouseEventKind::Drag(MouseButton::Left), col2, row),
            mouse(MouseEventKind::Up(MouseButton::Left), col2, row),
        ],
    );
    assert_eq!(
        app.config.lines[0].widgets[span0.widget_index].widget_type,
        orig_order[span2.widget_index]
    );
    assert_eq!(
        app.config.lines[0].widgets[span2.widget_index].widget_type,
        orig_order[span0.widget_index]
    );

    // Hovered-pane scroll routing: scroll Gallery only, then Inspector only.
    let layout = app.last_layout.as_ref().unwrap().clone();
    let main_pt = (layout.main_pane.x + 2, layout.main_pane.y + 4);
    let insp = layout.inspector_pane.unwrap();
    let insp_pt = (insp.x + 2, insp.y + 4);

    let _ = run_headless_events(
        &mut app,
        120,
        30,
        &[mouse(MouseEventKind::ScrollDown, main_pt.0, main_pt.1)],
    );
    let gallery_scroll_after_main = app.gallery.scroll_row;
    assert!(gallery_scroll_after_main > 0);
    assert_eq!(app.inspector.scroll_offset, 0);

    let _ = run_headless_events(
        &mut app,
        120,
        30,
        &[mouse(MouseEventKind::ScrollDown, insp_pt.0, insp_pt.1)],
    );
    assert!(app.inspector.scroll_offset > 0);
    assert_eq!(app.gallery.scroll_row, gallery_scroll_after_main);
}

#[test]
fn vim_hjkl_number_focus_brackets_and_text_input_hotkey_suppression() {
    let mut app = default_app();
    let mut terminal = harness::create_test_terminal(160, 45);
    terminal
        .draw(|f| render_workbench_frame(f, &mut app))
        .expect("initial draw");

    // 2 -> Gallery, l -> right, j -> down (3-col grid -> index 4), 4 -> BottomBar, ] -> shift right.
    let orig0 = app.config.lines[0].widgets[0].widget_type.clone();
    let orig1 = app.config.lines[0].widgets[1].widget_type.clone();

    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('2')),
            key(KeyCode::Char('l')),
            key(KeyCode::Char('j')),
        ],
    );
    assert_eq!(app.focused_section, WorkbenchSection::MainPane);
    assert_eq!(app.gallery.selected_index, 4);

    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[key(KeyCode::Char('4')), key(KeyCode::Char(']'))],
    );
    assert_eq!(app.focused_section, WorkbenchSection::BottomBar);
    assert_eq!(app.config.lines[0].widgets[0].widget_type, orig1);
    assert_eq!(app.config.lines[0].widgets[1].widget_type, orig0);

    // '/' search captures h/j/k/l/q/1-4 literally without navigating or quitting.
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('/')),
            key(KeyCode::Char('h')),
            key(KeyCode::Char('j')),
            key(KeyCode::Char('k')),
            key(KeyCode::Char('l')),
            key(KeyCode::Char('q')),
            key(KeyCode::Char('1')),
            key(KeyCode::Char('2')),
            key(KeyCode::Char('3')),
            key(KeyCode::Char('4')),
        ],
    );
    assert_eq!(app.gallery.search_query, "hjklq1234");
    assert!(!app.should_quit);
    assert_eq!(app.focused_section, WorkbenchSection::MainPane);

    // Exit search, switch to WindowTitle tab, capture title.separator -> h/j/k/l/q/1 insert literally.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Esc), key(KeyCode::Tab)]);
    app.inspector.inspect_title_settings();
    let rows = build_inspector_rows(&app);
    let sep_row = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::TitleSeparator))
        .expect("TitleSeparator");
    app.inspector.selected_row = sep_row;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('3')),
            key(KeyCode::Enter),
            key(KeyCode::Char('h')),
            key(KeyCode::Char('q')),
            key(KeyCode::Char('1')),
            key(KeyCode::Enter),
        ],
    );
    assert!(!app.should_quit);
    assert_eq!(app.focused_section, WorkbenchSection::Inspector);
    assert_eq!(app.config.title.separator.as_deref(), Some(" - hq1"));
}

#[test]
fn shift_arrow_reordering_and_hover_feedback_preference_suppression() {
    let mut app = default_app();
    let _ = run_headless_events(&mut app, 160, 45, &[]);

    let orig0 = app.config.lines[0].widgets[0].widget_type.clone();
    let orig1 = app.config.lines[0].widgets[1].widget_type.clone();

    // Focus BottomBar and reorder widget 0 right and left with Shift+Right / Shift+Left.
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('4')),
            Event::Key(KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT)),
        ],
    );
    assert_eq!(app.config.lines[0].widgets[0].widget_type, orig1);
    assert_eq!(app.config.lines[0].widgets[1].widget_type, orig0);
    assert_eq!(app.selected_bar_widget, Some((0, 1)));

    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[Event::Key(KeyEvent::new(
            KeyCode::Left,
            KeyModifiers::SHIFT,
        ))],
    );
    assert_eq!(app.config.lines[0].widgets[0].widget_type, orig0);
    assert_eq!(app.config.lines[0].widgets[1].widget_type, orig1);
    assert_eq!(app.selected_bar_widget, Some((0, 0)));

    // Disable hover_feedback -> [SWAP] and [PLACE] indicators are suppressed while [ACTIVE] stays.
    app.set_prefs(WorkbenchPrefs {
        hover_feedback: false,
        ..WorkbenchPrefs::default()
    });
    let line_rect = app.last_layout.as_ref().unwrap().preview_line_rects[0];
    let span0 = app.last_rendered_status.lines[0].widget_spans[0].clone();
    let span2 = app.last_rendered_status.lines[0].widget_spans[2].clone();
    let col0 = line_rect.x + u16::try_from(span0.start_col).unwrap();
    let col2 = line_rect.x + u16::try_from(span2.start_col).unwrap();
    let empty_col = line_rect.right().saturating_sub(2);
    let row = line_rect.y;

    let hover_swap_suppressed = run_headless_events(
        &mut app,
        160,
        45,
        &[
            mouse(MouseEventKind::Down(MouseButton::Left), col0, row),
            mouse(MouseEventKind::Moved, col2, row),
        ],
    );
    let swap_text = harness::buffer_text(&hover_swap_suppressed);
    assert!(swap_text.contains(" ACTIVE "));
    assert!(!swap_text.contains(" SWAP "));
    assert!(!swap_text.contains(" PLACE "));

    let hover_place_suppressed = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(MouseEventKind::Moved, empty_col, row)],
    );
    let place_text = harness::buffer_text(&hover_place_suppressed);
    assert!(place_text.contains(" ACTIVE "));
    assert!(!place_text.contains(" PLACE "));
    assert!(!place_text.contains(" SWAP "));
}

#[test]
fn inspector_label_gating_dynamic_tokens_badge_and_editing_with_undo() {
    let mut app = default_app();

    // Verify supports_label gating and zero duplicate options.label rows.
    for id in [
        widget_ids::CONTEXT_WINDOW,
        widget_ids::MEMORY,
        widget_ids::MODEL,
        widget_ids::TOKENS,
        widget_ids::SESSION_CLOCK,
    ] {
        app.inspector.inspect_gallery_widget(id.to_owned());
        let rows = build_inspector_rows(&app);
        assert!(
            rows.contains(&InspectorRow::CommonLabel),
            "{id} CommonLabel"
        );
        assert!(
            rows.contains(&InspectorRow::CommonLabelReset),
            "{id} CommonLabelReset"
        );
        assert!(
            !rows
                .iter()
                .any(|r| matches!(r, InspectorRow::OptionText { key: "label", .. })),
            "{id} should not expose duplicate options.label"
        );
    }

    for id in [
        widget_ids::TOOL_CONFIRMATION,
        widget_ids::LINK,
        widget_ids::CUSTOM_TEXT,
        widget_ids::CUSTOM_SYMBOL,
        widget_ids::SEPARATOR,
        widget_ids::FLEX_SPACER,
    ] {
        app.inspector.inspect_gallery_widget(id.to_owned());
        let rows = build_inspector_rows(&app);
        assert!(
            !rows.contains(&InspectorRow::CommonLabel),
            "{id} must omit CommonLabel"
        );
        assert!(
            !rows.contains(&InspectorRow::CommonLabelReset),
            "{id} must omit CommonLabelReset"
        );
    }

    // Dynamic `tokens` default label badge updates live as mode cycles.
    app.inspector
        .inspect_gallery_widget(widget_ids::TOKENS.to_owned());
    let tok_rows = build_inspector_rows(&app);
    let mode_row = tok_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionEnum { key: "mode", .. }))
        .expect("tokens mode row");

    let split_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    let split_text = harness::buffer_text(&split_buf);
    assert!(split_text.contains("label ") && split_text.contains("(none)"));

    app.inspector.selected_row = mode_row;
    for expected_badge in [
        "tok (default)",
        "in (default)",
        "out (default)",
        "cached (default)",
    ] {
        let buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
        assert!(
            harness::buffer_text(&buf).contains(expected_badge),
            "expected {expected_badge} in:\n{}",
            harness::buffer_text(&buf)
        );
    }

    // Edit, hide (""), and reset a non-empty-default bar widget (`context_window`) with undo/redo.
    app.config.lines[0].widgets = vec![WidgetInstance::new(widget_ids::CONTEXT_WINDOW)];
    app.inspector.inspect_bar_widget(0, 0);
    let cw_rows = build_inspector_rows(&app);
    let label_row = cw_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabel))
        .expect("CommonLabel row");
    let reset_row = cw_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabelReset))
        .expect("CommonLabelReset row");

    let init_buf = run_headless_events(&mut app, 160, 45, &[]);
    assert!(harness::buffer_text(&init_buf).contains("ctx (default)"));

    // Open label editor (pre-filled "ctx"), verify ctx_ active capture, replace with "CTX".
    app.inspector.selected_row = label_row;
    let capturing_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert!(harness::buffer_text(&capturing_buf).contains("ctx_"));

    let custom_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Char('C')),
            key(KeyCode::Char('T')),
            key(KeyCode::Char('X')),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some("CTX"));
    assert!(harness::buffer_text(&custom_buf).contains("CTX"));

    // Clear label to "" -> persists Some(""), displays (hidden), raw stays None.
    app.inspector.selected_row = label_row;
    let hidden_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some(""));
    assert_eq!(app.config.lines[0].widgets[0].raw, None);
    assert!(harness::buffer_text(&hidden_buf).contains("(hidden)"));

    // Pressing 'l' on ( Reset label ) is a no-op; Enter resets label to None.
    app.inspector.selected_row = reset_row;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some(""));
    let reset_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert_eq!(app.config.lines[0].widgets[0].label, None);
    assert!(harness::buffer_text(&reset_buf).contains("ctx (default)"));

    // Undo / redo steps cleanly across reset -> hidden -> custom.
    let undo1 = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some(""));
    assert!(harness::buffer_text(&undo1).contains("(hidden)"));

    let undo2 = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some("CTX"));
    assert!(harness::buffer_text(&undo2).contains("CTX"));

    let redo1 = run_headless_events(&mut app, 160, 45, &[ctrl_key('y')]);
    assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some(""));
    assert!(harness::buffer_text(&redo1).contains("(hidden)"));
}

#[test]
fn inspector_legacy_options_label_cleanup_and_cli_version_prefix_empty_override() {
    let mut app = default_app();

    let mut legacy_cw = WidgetInstance::new(widget_ids::CONTEXT_WINDOW);
    legacy_cw.options.insert("label".to_owned(), json!("old"));
    let mut legacy_clock = WidgetInstance::new(widget_ids::SESSION_CLOCK);
    legacy_clock
        .options
        .insert("label".to_owned(), json!("clk"));
    let model_inst = WidgetInstance::new(widget_ids::MODEL);
    let cli_ver_inst = WidgetInstance::new(widget_ids::CLI_VERSION);

    app.config.lines[0].widgets = vec![legacy_cw, legacy_clock, model_inst, cli_ver_inst];

    // 1. Legacy context_window: pre-fills "old", cleans up options["label"] on edit.
    app.inspector.inspect_bar_widget(0, 0);
    let cw_rows = build_inspector_rows(&app);
    let cw_label_row = cw_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabel))
        .expect("CommonLabel");
    let cw_init = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    let cw_init_text = harness::buffer_text(&cw_init);
    assert!(cw_init_text.contains("label ") && cw_init_text.contains(" old"));

    app.inspector.selected_row = cw_label_row;
    let cw_edited = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Char('C')),
            key(KeyCode::Char('W')),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.config.lines[0].widgets[0].label.as_deref(), Some("CW"));
    assert!(!app.config.lines[0].widgets[0].options.contains_key("label"));
    assert!(harness::buffer_text(&cw_edited).contains(" CW"));

    // 2. Legacy session_clock: ( Reset label ) removes options["label"] and leaves label = None.
    app.inspector.inspect_bar_widget(0, 1);
    let sc_rows = build_inspector_rows(&app);
    let sc_reset_row = sc_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabelReset))
        .expect("CommonLabelReset");
    app.inspector.selected_row = sc_reset_row;
    let sc_reset = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert_eq!(app.config.lines[0].widgets[1].label, None);
    assert!(!app.config.lines[0].widgets[1].options.contains_key("label"));
    assert!(harness::buffer_text(&sc_reset).contains("(none)"));

    // 3. Empty-default widget (`model`): "AI" -> Some("AI"), clearing to "" -> None.
    app.inspector.inspect_bar_widget(0, 2);
    let m_rows = build_inspector_rows(&app);
    let m_label_row = m_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabel))
        .expect("CommonLabel");
    app.inspector.selected_row = m_label_row;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Char('A')),
            key(KeyCode::Char('I')),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.config.lines[0].widgets[2].label.as_deref(), Some("AI"));
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Backspace),
            key(KeyCode::Backspace),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.config.lines[0].widgets[2].label, None);

    // 4. `cli_version.prefix` (default "v"): clearing stores Some(""), restoring "v" removes key.
    app.inspector.inspect_bar_widget(0, 3);
    let cv_rows = build_inspector_rows(&app);
    let prefix_row = cv_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionText { key: "prefix", .. }))
        .expect("prefix OptionText row");
    app.inspector.selected_row = prefix_row;
    let cleared_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Backspace),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(
        app.config.lines[0].widgets[3].options.get("prefix"),
        Some(&json!(""))
    );
    let cleared_text = harness::buffer_text(&cleared_buf);
    assert!(cleared_text.contains("Prefix") && cleared_text.contains("(v)"));

    let restored_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Char('v')),
            key(KeyCode::Enter),
        ],
    );
    assert!(
        !app.config.lines[0].widgets[3]
            .options
            .contains_key("prefix")
    );
    let restored_text = harness::buffer_text(&restored_buf);
    assert!(restored_text.contains("Prefix") && restored_text.contains(" v"));
}

#[test]
fn inspector_quota_notice_footer_and_dynamic_default_label_transitions() {
    fn inspector_norm_text(app: &WorkbenchApp, buf: &ratatui::buffer::Buffer) -> String {
        let rect = app
            .last_layout
            .as_ref()
            .and_then(|l| l.inspector_pane)
            .expect("inspector_pane rect");
        let mut words = Vec::new();
        for y in rect.top().saturating_add(1)..rect.bottom().saturating_sub(1) {
            let mut line = String::new();
            for x in rect.left().saturating_add(1)..rect.right().saturating_sub(1) {
                line.push_str(buf[(x, y)].symbol());
            }
            words.extend(line.split_whitespace().map(str::to_owned));
        }
        words.join(" ")
    }

    let mut app = default_app();
    app.inspector
        .inspect_gallery_widget(widget_ids::QUOTA.to_owned());
    let rows = build_inspector_rows(&app);

    let selection_row = rows
        .iter()
        .position(|r| {
            matches!(
                r,
                InspectorRow::OptionEnum {
                    key: "selection",
                    ..
                }
            )
        })
        .expect("quota selection row");
    let window_row = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionEnum { key: "window", .. }))
        .expect("quota window row");
    let label_row = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabel))
        .expect("quota CommonLabel row");

    // Focus Inspector and select `window` row: full quota.window notice renders + label [5h (default)].
    app.inspector.selected_row = window_row;
    let buf_5h = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    let text_5h = harness::buffer_text(&buf_5h);
    let norm_5h = inspector_norm_text(&app, &buf_5h);
    assert!(norm_5h.contains(
        "\"5h\"/\"weekly\" filter matching windows and hide if absent on windowed payloads; \"any\" picks lowest remaining in active family."
    ));
    assert!(text_5h.contains("5h (default)"));
    assert!(text_5h.contains("5h 84% (3h15m)"));

    // Step `window` -> "weekly": notice stays visible, CommonLabel updates to 7d (default).
    let buf_weekly = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    let text_weekly = harness::buffer_text(&buf_weekly);
    let norm_weekly = inspector_norm_text(&app, &buf_weekly);
    assert!(norm_weekly.contains(
        "\"5h\"/\"weekly\" filter matching windows and hide if absent on windowed payloads; \"any\" picks lowest remaining in active family."
    ));
    assert!(text_weekly.contains("7d (default)"));
    assert!(text_weekly.contains("7d 79% (4d)"));

    // Step `window` -> "any": CommonLabel updates to quota (default).
    let buf_any = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    let text_any = harness::buffer_text(&buf_any);
    let norm_any = inspector_norm_text(&app, &buf_any);
    assert!(norm_any.contains(
        "\"5h\"/\"weekly\" filter matching windows and hide if absent on windowed payloads; \"any\" picks lowest remaining in active family."
    ));
    assert!(text_any.contains("quota (default)"));
    assert!(text_any.contains("quota 79% (4d)"));

    // Switch `selection` -> "all" with `window`="any": CommonLabel updates to (none).
    app.inspector.selected_row = selection_row;
    let buf_all = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('h'))]);
    let text_all = harness::buffer_text(&buf_all);
    let norm_all = inspector_norm_text(&app, &buf_all);
    assert!(norm_all.contains("How quota buckets are chosen from payload.quota."));
    assert!(text_all.contains("(none)"));

    // Move selection onto CommonLabel -> footer displays label override/hide/reset guidance.
    app.inspector.selected_row = label_row;
    let buf_label = run_headless_events(&mut app, 160, 45, &[]);
    let norm_label = inspector_norm_text(&app, &buf_label);
    assert!(norm_label.contains(
        "Override display label; submit empty text to hide default label (Reset restores default)."
    ));
}

#[test]
fn inspector_draft_vs_placed_headers_and_duplicate_action_pair_5h_and_weekly_quota() {
    let mut app = default_app();
    app.config.lines[0].widgets = vec![
        WidgetInstance::new(widget_ids::AGENT_STATE),
        WidgetInstance::new(widget_ids::QUOTA),
    ];
    app.config.title.widgets = vec![WidgetInstance::new(widget_ids::MODEL)];

    // 1. Gallery draft displays `Draft: Quota (Gallery)`.
    app.inspector
        .inspect_gallery_widget(widget_ids::QUOTA.to_owned());
    let draft_buf = run_headless_events(&mut app, 160, 45, &[]);
    assert!(harness::buffer_text(&draft_buf).contains("Draft: Quota (Gallery)"));

    // 2. Placed bar `quota` displays `Placed: Quota (Line 1 #2)` and `[+ Duplicate]`.
    app.select_line(0);
    app.selected_bar_widget = Some((0, 1));
    app.inspector.inspect_bar_widget(0, 1);
    let placed_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    let placed_text = harness::buffer_text(&placed_buf);
    assert!(placed_text.contains("Placed: Quota (Line 1 #2)"));
    assert!(placed_text.contains("+ Duplicate"));
    assert!(!placed_text.contains("( + Duplicate )"));
    assert!(!placed_text.contains("[Apply]"));

    // Selected row 0 is `[+ Duplicate]`; Enter inserts clone at slot #3 and advances focus.
    let dup_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert_eq!(app.config.lines[0].widgets.len(), 3);
    assert_eq!(
        app.config.lines[0].widgets[2].widget_type,
        widget_ids::QUOTA
    );
    assert_eq!(app.selected_bar_widget, Some((0, 2)));
    assert!(harness::buffer_text(&dup_buf).contains("Placed: Quota (Line 1 #3)"));

    // Switch the duplicated copy's `window` -> "weekly" so 5h and 7d appear side-by-side.
    let rows = build_inspector_rows(&app);
    let window_row = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionEnum { key: "window", .. }))
        .expect("quota window row");
    app.inspector.selected_row = window_row;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    assert!(
        app.last_rendered_status.lines[0]
            .plain
            .contains("5h 84% (3h15m)")
    );
    assert!(
        app.last_rendered_status.lines[0]
            .plain
            .contains("7d 79% (4d)")
    );

    // Ctrl+Z undoes the window edit, then undoes the duplication.
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(app.config.lines[0].widgets.len(), 3);
    assert!(
        !app.last_rendered_status.lines[0]
            .plain
            .contains("7d 79% (4d)")
    );
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(app.config.lines[0].widgets.len(), 2);

    // 3. Placed title widget displays `Placed: Model (Title #1)` and duplicates at #2.
    app.selected_title_widget = Some(0);
    app.inspector.inspect_title_widget(0);
    let title_buf = run_headless_events(&mut app, 160, 45, &[]);
    let title_text = harness::buffer_text(&title_buf);
    assert!(title_text.contains("Placed: Model (Title #1)"));
    assert!(title_text.contains("+ Duplicate"));

    let dup_title_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert_eq!(app.config.title.widgets.len(), 2);
    assert_eq!(app.selected_title_widget, Some(1));
    assert!(harness::buffer_text(&dup_title_buf).contains("Placed: Model (Title #2)"));

    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(app.config.title.widgets.len(), 1);
}

#[test]
fn inspector_three_state_icon_stepping_nerd_font_suppression_and_undo_redo() {
    use agy_statusline::config::NerdFontMode;

    fn inspector_pane_text(app: &WorkbenchApp, buf: &ratatui::buffer::Buffer) -> String {
        let rect = app
            .last_layout
            .as_ref()
            .and_then(|l| l.inspector_pane)
            .expect("inspector_pane rect");
        let mut out = String::new();
        for y in rect.top()..rect.bottom() {
            let mut row = String::new();
            for x in rect.left()..rect.right() {
                row.push_str(buf[(x, y)].symbol());
            }
            out.push_str(row.trim_end());
            out.push('\n');
        }
        out
    }

    let mut app = default_app();
    app.config.globals.nerd_font = NerdFontMode::On;
    app.config.lines[0].widgets = vec![
        WidgetInstance::new(widget_ids::AGENT_STATE),
        WidgetInstance::new(widget_ids::CONTEXT_BAR),
        WidgetInstance::new(widget_ids::CUSTOM_SYMBOL),
    ];

    // 1. Inspect `agent_state` with NerdFontMode::On -> Default (\u{f135}) shown in Inspector and previews.
    app.inspector.inspect_bar_widget(0, 0);
    let rows = build_inspector_rows(&app);
    let icon_row = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionGlyph { key: "icon", .. }))
        .expect("agent_state icon row");
    app.inspector.selected_row = icon_row;

    let default_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    let default_insp = inspector_pane_text(&app, &default_buf);
    assert!(
        default_insp.contains("Icon")
            && default_insp.contains("\u{2039} Default (\u{f135}) \u{203a}")
    );
    assert!(default_insp.contains("\u{f135} WORKING"));
    assert!(default_insp.contains("Default uses Nerd Font glyph when enabled"));
    assert!(app.last_rendered_status.lines[0].plain.contains('\u{f135}'));

    // 2. Step Default -> None ('l'): stores explicit "", suppresses \u{f135} in both previews.
    let none_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    assert_eq!(
        app.config.lines[0].widgets[0].options.get("icon"),
        Some(&json!(""))
    );
    let none_insp = inspector_pane_text(&app, &none_buf);
    assert!(none_insp.contains("Icon") && none_insp.contains("\u{2039} None \u{203a}"));
    assert!(!none_insp.contains('\u{f135}'));
    assert!(none_insp.contains("WORKING"));
    assert!(!app.last_rendered_status.lines[0].plain.contains('\u{f135}'));

    // 3. Step None -> Custom("●") ('l'): stores "●", renders ● WORKING in both previews.
    let custom_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    assert_eq!(
        app.config.lines[0].widgets[0].options.get("icon"),
        Some(&json!("●"))
    );
    let custom_insp = inspector_pane_text(&app, &custom_buf);
    assert!(custom_insp.contains("Icon") && custom_insp.contains("\u{2039} ● \u{203a}"));
    assert!(custom_insp.contains("● WORKING"));
    assert!(!custom_insp.contains('\u{f135}'));
    assert!(
        app.last_rendered_status.lines[0]
            .plain
            .contains("● WORKING")
    );
    assert!(!app.last_rendered_status.lines[0].plain.contains('\u{f135}'));

    // 4. Step backward twice ('h', 'h'): Custom -> None -> Default restores \u{f135}.
    let back_none_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('h'))]);
    assert_eq!(
        app.config.lines[0].widgets[0].options.get("icon"),
        Some(&json!(""))
    );
    assert!(inspector_pane_text(&app, &back_none_buf).contains("\u{2039} None \u{203a}"));
    assert!(!app.last_rendered_status.lines[0].plain.contains('\u{f135}'));

    let back_default_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('h'))]);
    assert!(!app.config.lines[0].widgets[0].options.contains_key("icon"));
    let back_default_insp = inspector_pane_text(&app, &back_default_buf);
    assert!(back_default_insp.contains("\u{2039} Default (\u{f135}) \u{203a}"));
    assert!(back_default_insp.contains("\u{f135} WORKING"));
    assert!(app.last_rendered_status.lines[0].plain.contains('\u{f135}'));

    // 5. Undo / redo cleanly moves between Default <-> None <-> Custom.
    let undo_none = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(
        app.config.lines[0].widgets[0].options.get("icon"),
        Some(&json!(""))
    );
    assert!(inspector_pane_text(&app, &undo_none).contains("\u{2039} None \u{203a}"));
    assert!(!app.last_rendered_status.lines[0].plain.contains('\u{f135}'));

    let undo_custom = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(
        app.config.lines[0].widgets[0].options.get("icon"),
        Some(&json!("●"))
    );
    assert!(inspector_pane_text(&app, &undo_custom).contains("\u{2039} ● \u{203a}"));

    let redo_none = run_headless_events(&mut app, 160, 45, &[ctrl_key('y')]);
    assert_eq!(
        app.config.lines[0].widgets[0].options.get("icon"),
        Some(&json!(""))
    );
    assert!(inspector_pane_text(&app, &redo_none).contains("\u{2039} None \u{203a}"));

    let redo_default = run_headless_events(&mut app, 160, 45, &[ctrl_key('y')]);
    assert!(!app.config.lines[0].widgets[0].options.contains_key("icon"));
    assert!(
        inspector_pane_text(&app, &redo_default).contains("\u{2039} Default (\u{f135}) \u{203a}")
    );
    assert!(app.last_rendered_status.lines[0].plain.contains('\u{f135}'));

    // 6. `context_bar` (no default_nerd_icon) shows `Default` even with NerdFontMode::On;
    //    `agent_state` under NerdFontMode::Off also shows `Default`.
    app.inspector.inspect_bar_widget(0, 1);
    let cb_rows = build_inspector_rows(&app);
    app.inspector.selected_row = cb_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionGlyph { key: "icon", .. }))
        .expect("context_bar icon row");
    let cb_buf = run_headless_events(&mut app, 160, 45, &[]);
    assert!(inspector_pane_text(&app, &cb_buf).contains("\u{2039} Default \u{203a}"));

    app.config.globals.nerd_font = NerdFontMode::Off;
    app.inspector.inspect_bar_widget(0, 0);
    app.inspector.selected_row = icon_row;
    let nf_off_buf = run_headless_events(&mut app, 160, 45, &[]);
    assert!(inspector_pane_text(&app, &nf_off_buf).contains("\u{2039} Default \u{203a}"));

    // 7. Non-icon OptionGlyph (`custom_symbol`) preserves legacy cycling behavior.
    app.inspector.inspect_bar_widget(0, 2);
    let sym_rows = build_inspector_rows(&app);
    app.inspector.selected_row = sym_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionGlyph { key: "symbol", .. }))
        .expect("custom_symbol symbol row");
    let sym_buf = run_headless_events(&mut app, 160, 45, &[]);
    let sym_insp = inspector_pane_text(&app, &sym_buf);
    assert!(sym_insp.contains("Symbol") && sym_insp.contains("\u{2039} * \u{203a}"));
    let sym_step_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    assert_eq!(
        app.config.lines[0].widgets[2].options.get("symbol"),
        Some(&json!("|"))
    );
    let sym_step_insp = inspector_pane_text(&app, &sym_step_buf);
    assert!(sym_step_insp.contains("Symbol") && sym_step_insp.contains("\u{2039} | \u{203a}"));
}

#[test]
fn readonly_reference_rows_ignore_clicks_and_hovers_across_status_line_and_window_title() {
    let mut app = default_app();
    // StatusLine with Reference ON: Ref Title │ row is read-only.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('v'))]);
    let ref_title_rect = app.last_layout.as_ref().unwrap().ref_preview_rects[0];
    let tile_rect = app
        .gallery
        .tile_rects
        .iter()
        .find(|(id, _)| id == widget_ids::MEMORY)
        .expect("memory tile")
        .1;
    let title_before = app.config.title.clone();

    // Activate a Gallery tile, then hover and click inside Ref Title │ -> must NOT place or clear active.
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                tile_rect.x + 1,
                tile_rect.y + 1,
            ),
            mouse(
                MouseEventKind::Moved,
                ref_title_rect.x + 12,
                ref_title_rect.y,
            ),
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                ref_title_rect.x + 12,
                ref_title_rect.y,
            ),
        ],
    );
    assert_eq!(
        app.interaction.active,
        Some(ActiveItem::GalleryWidget {
            widget_type: widget_ids::MEMORY.to_owned(),
        })
    );
    assert_eq!(app.config.title, title_before);
    assert!(app.title_bar_spans.is_empty());

    // Switch to WindowTitle with Reference ON: Ref Bar │ row is read-only.
    app.set_tab(WorkbenchTab::WindowTitle);
    let _ = run_headless_events(&mut app, 160, 45, &[]);
    let ref_bar_rect = app.last_layout.as_ref().unwrap().ref_preview_rects[0];
    let lines_before = app.config.lines.clone();
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            mouse(MouseEventKind::Moved, ref_bar_rect.x + 12, ref_bar_rect.y),
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                ref_bar_rect.x + 12,
                ref_bar_rect.y,
            ),
        ],
    );
    assert_eq!(app.config.lines, lines_before);
    assert!(app.interaction.is_active());
}

#[test]
fn option_a_rounded_gallery_and_semantic_inspector_controls_with_colors() {
    use agy_statusline::config::NerdFontMode;
    use agy_statusline::tui::TuiIcons;
    use ratatui::style::{Color, Modifier};

    let mut app = default_app();
    // Place `git_status` (exposes OptionBool, OptionMultiSelectItem, CommonTriBool, HideConditionRow).
    app.config.lines[0].widgets = vec![WidgetInstance::new(widget_ids::GIT_STATUS)];
    app.inspector.inspect_bar_widget(0, 0);

    // 1. Verify Gallery rounded cards, `⌕` search, soft pill category bar, and Window Title Strip.
    let buf_sl = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    let text_sl = harness::buffer_text(&buf_sl);
    assert!(
        text_sl.contains('╭')
            && text_sl.contains('╮')
            && text_sl.contains('╰')
            && text_sl.contains('╯')
    );
    assert!(
        !text_sl.contains('┌')
            && !text_sl.contains('┐')
            && !text_sl.contains('└')
            && !text_sl.contains('┘')
    );
    assert!(text_sl.contains("\u{2315} Search (/):"));
    assert!(text_sl.contains("\u{25cf} All"));
    assert!(text_sl.contains("\u{2500}\u{2500} Git Status Options"));
    assert!(text_sl.contains("\u{2500}\u{2500} Common Styling"));
    assert!(text_sl.contains("+ Duplicate"));
    assert!(!text_sl.contains("( + Duplicate )"));
    assert!(text_sl.contains("( \u{00d7} Remove )"));

    // Verify OptionBool renders color-coded semantic switch (`(─●) On` in green+bold vs `(○─) Off`).
    let rows = build_inspector_rows(&app);
    let bool_idx = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionBool { .. }))
        .expect("OptionBool row");
    let bool_rect = app
        .inspector
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == bool_idx)
        .expect("OptionBool rect")
        .1;
    let bool_row_text: String = (bool_rect.x..bool_rect.right())
        .map(|x| buf_sl[(x, bool_rect.y)].symbol())
        .collect();
    assert!(
        bool_row_text.contains("(\u{2500}\u{25cf}) On")
            || bool_row_text.contains("(\u{25cb}\u{2500}) Off"),
        "expected semantic switch in row: {bool_row_text:?}"
    );
    // Toggle OptionBool and verify color-coded green+bold ON vs dark-gray OFF.
    app.inspector.selected_row = bool_idx;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('2'))]); // unfocus row highlight
    let buf_unfocused = run_headless_events(&mut app, 160, 45, &[]);
    let on_col = (bool_rect.x..bool_rect.right())
        .find(|&x| buf_unfocused[(x, bool_rect.y)].symbol() == "\u{25cf}");
    if let Some(x) = on_col {
        assert_eq!(buf_unfocused[(x, bool_rect.y)].fg, Color::Green);
        assert!(
            buf_unfocused[(x, bool_rect.y)]
                .modifier
                .contains(Modifier::BOLD)
        );
    }

    // Verify CommonTriBool (`◐ Inherit` -> `● On` green+bold -> `○ Off` dark gray).
    let bold_idx = rows
        .iter()
        .position(|r| {
            matches!(
                r,
                InspectorRow::CommonTriBool {
                    field: TriBoolField::Bold,
                    ..
                }
            )
        })
        .expect("Bold row");
    app.inspector.selected_row = bold_idx;
    let tri_inherit_buf = run_headless_events(&mut app, 160, 45, &[]);
    let bold_rect = app
        .inspector
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == bold_idx)
        .expect("Bold rect")
        .1;
    let inherit_text: String = (bold_rect.x..bold_rect.right())
        .map(|x| tri_inherit_buf[(x, bold_rect.y)].symbol())
        .collect();
    assert!(inherit_text.contains("\u{25d0} Inherit"));

    // Cycle Bold -> Some(true) (`● On` green+bold) -> Some(false) (`○ Off` dark gray).
    let tri_on_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('3')),
            key(KeyCode::Enter),
            key(KeyCode::Char('2')),
        ],
    );
    let on_x = (bold_rect.x..bold_rect.right())
        .find(|&x| tri_on_buf[(x, bold_rect.y)].symbol() == "\u{25cf}")
        .expect("● glyph on Bold=On");
    assert_eq!(tri_on_buf[(on_x, bold_rect.y)].fg, Color::Green);
    assert!(
        tri_on_buf[(on_x, bold_rect.y)]
            .modifier
            .contains(Modifier::BOLD)
    );

    let tri_off_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('3')),
            key(KeyCode::Enter),
            key(KeyCode::Char('2')),
        ],
    );
    let off_x = (bold_rect.x..bold_rect.right())
        .find(|&x| tri_off_buf[(x, bold_rect.y)].symbol() == "\u{25cb}")
        .expect("○ glyph on Bold=Off");
    assert_eq!(tri_off_buf[(off_x, bold_rect.y)].fg, Color::Gray);

    // Verify HideConditionRow check-circles (`◉` green+bold vs `○` dark gray) and Nerd Font glyphs.
    let hide_idx = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::HideConditionRow { .. }))
        .expect("HideConditionRow");
    app.inspector.selected_row = hide_idx;
    let hide_buf = run_headless_events(&mut app, 160, 45, &[]);
    let hide_text = harness::buffer_text(&hide_buf);
    assert!(hide_text.contains('\u{25c9}') || hide_text.contains('\u{25cb}'));

    // Verify Window Title Strip renders rounded corners and soft pills without square-bracket chips.
    app.set_tab(WorkbenchTab::WindowTitle);
    let wt_buf = run_headless_events(&mut app, 160, 45, &[]);
    let wt_text = harness::buffer_text(&wt_buf);
    assert!(wt_text.contains("Window Title Strip"));
    assert!(wt_text.contains('╭') && wt_text.contains('╯'));
    assert!(!wt_text.contains("[1:"));

    // Verify NerdFontMode::On renders Nerd Font switch & check-circle glyphs in Inspector.
    app.set_tab(WorkbenchTab::StatusLine);
    app.config.globals.nerd_font = NerdFontMode::On;
    app.inspector.selected_row = bool_idx;
    let nf_icons = TuiIcons::for_nerd_font(true);
    let nf_buf = run_headless_events(&mut app, 160, 45, &[]);
    let nf_text = harness::buffer_text(&nf_buf);
    assert!(nf_text.contains(nf_icons.toggle_on) || nf_text.contains(nf_icons.toggle_off));
}

#[test]
fn inspector_preview_borderless_margins_and_compaction_across_viewports() {
    use agy_statusline::config::NerdFontMode;
    use agy_statusline::tui::symbol_picker::CapSide;

    let sizes: &[(u16, u16)] = &[(160, 45), (120, 35), (80, 24), (60, 20), (40, 16), (40, 12)];

    for &(w, h) in sizes {
        for nf in [NerdFontMode::On, NerdFontMode::Off] {
            let mut app = default_app();
            app.config.globals.nerd_font = nf;
            // Store PUA caps on the widget to prove NerdFontMode::Off emits zero PUA codepoints.
            app.config.lines[0].widgets[0].start_cap = Some("\u{e0b6}".to_owned());
            app.config.lines[0].widgets[0].end_cap = Some("\u{e0b4}".to_owned());
            app.config.lines[0].widgets[0].separator = Some("\u{e0b1}".to_owned());
            app.inspector.inspect_bar_widget(0, 0);
            let rows = build_inspector_rows(&app);
            let start_cap_idx = rows
                .iter()
                .position(|r| {
                    matches!(
                        r,
                        InspectorRow::CommonCap {
                            side: CapSide::Start,
                            ..
                        }
                    )
                })
                .expect("Start Cap row");
            app.inspector.selected_row = start_cap_idx;
            app.inspector_overlay_open = w < 100;

            let buf = run_headless_events(&mut app, w, h, &[]);
            let layout = app.last_layout.as_ref().expect("layout");
            let insp_rect = layout.inspector_pane.expect("inspector pane");
            let inner_x = insp_rect.x + 1;
            let inner_y = insp_rect.y + 1;
            let inner_w = insp_rect.width.saturating_sub(2);
            let inner_h = insp_rect.height.saturating_sub(2);

            let row_str = |y: u16| -> String {
                (inner_x..inner_x + inner_w)
                    .map(|x| buf[(x, y)].symbol())
                    .collect()
            };

            if inner_h >= 10 {
                // Row 0: header, Row 1: blank, Row 2: 2-col inset preview, Row 3: blank.
                assert!(
                    row_str(inner_y).contains("Placed:"),
                    "header missing at {w}x{h}"
                );
                assert!(
                    row_str(inner_y + 1).trim().is_empty(),
                    "expected blank top margin at {w}x{h}, got {:?}",
                    row_str(inner_y + 1)
                );
                let preview_row = row_str(inner_y + 2);
                if inner_w >= 8 {
                    assert!(
                        preview_row.starts_with("  "),
                        "expected 2-col left inset at {w}x{h}, got {:?}",
                        preview_row
                    );
                }
                assert!(
                    row_str(inner_y + 3).trim().is_empty(),
                    "expected blank bottom margin at {w}x{h}, got {:?}",
                    row_str(inner_y + 3)
                );
                assert!(
                    app.inspector
                        .row_rects
                        .iter()
                        .all(|(_, r)| r.y >= inner_y + 4),
                    "row_rects must start below 4-row padded preview at {w}x{h}"
                );
            } else if inner_h >= 6 {
                assert!(
                    app.inspector
                        .row_rects
                        .iter()
                        .all(|(_, r)| r.y >= inner_y + 3),
                    "row_rects must start below 3-row compacted preview at {w}x{h}"
                );
            }

            let full_text = harness::buffer_text(&buf);
            assert!(
                !full_text.contains("[Pick]") && !full_text.contains("[×]"),
                "no legacy square-bracket chrome at {w}x{h}"
            );
            if nf == NerdFontMode::Off {
                assert!(
                    !full_text
                        .chars()
                        .any(|ch| matches!(ch, '\u{e000}'..='\u{f8ff}')),
                    "zero BMP PUA codepoints allowed under NerdFontMode::Off at {w}x{h}"
                );
            }
        }
    }
}

#[test]
fn inspector_symbol_picker_caps_separator_cap_colors_live_preview_and_undo() {
    use agy_statusline::config::NerdFontMode;
    use agy_statusline::tui::symbol_picker::{CapSide, SymbolPickerTab};

    let mut app = default_app();
    app.config.globals.nerd_font = NerdFontMode::On;
    app.inspector.inspect_bar_widget(0, 0);
    let rows = build_inspector_rows(&app);

    let find_row = |pred: &dyn Fn(&InspectorRow) -> bool| -> usize {
        rows.iter().position(pred).expect("expected InspectorRow")
    };

    let icon_row = find_row(&|r| matches!(r, InspectorRow::OptionGlyph { key: "icon", .. }));
    let start_cap_row = find_row(&|r| {
        matches!(
            r,
            InspectorRow::CommonCap {
                side: CapSide::Start,
                ..
            }
        )
    });
    let end_cap_row = find_row(&|r| {
        matches!(
            r,
            InspectorRow::CommonCap {
                side: CapSide::End,
                ..
            }
        )
    });
    let sep_row = find_row(&|r| matches!(r, InspectorRow::CommonSeparator));
    let start_cap_fg_row = find_row(&|r| {
        matches!(
            r,
            InspectorRow::ColorRow {
                slot: ColorSlot::StartCapFg,
                ..
            }
        )
    });
    let end_cap_fg_row = find_row(&|r| {
        matches!(
            r,
            InspectorRow::ColorRow {
                slot: ColorSlot::EndCapFg,
                ..
            }
        )
    });

    // 1. Fast preset stepping (`l`) on OptionGlyph does NOT open Symbol Picker.
    app.inspector.selected_row = icon_row;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[key(KeyCode::Char('3')), key(KeyCode::Char('l'))],
    );
    assert!(!app.symbol_picker.open);
    assert_eq!(
        app.config.lines[0].widgets[0].options.get("icon"),
        Some(&serde_json::json!(""))
    );

    // 2. Activating OptionGlyph (`Enter`) opens Symbol Picker on NerdFont tab; commit & undo.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert!(app.symbol_picker.open);
    assert_eq!(app.symbol_picker.active_tab, SymbolPickerTab::NerdFont);
    // Stage a custom symbol -> live preview updates WITHOUT mutating config.
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('c')),
            key(KeyCode::Char('!')),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(
        app.config.lines[0].widgets[0].options.get("icon"),
        Some(&serde_json::json!(""))
    );
    assert!(app.last_rendered_status.lines[0].plain.contains("! "));
    // Confirm commits to config as a single undoable edit.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert!(!app.symbol_picker.open);
    assert_eq!(
        app.config.lines[0].widgets[0].options.get("icon"),
        Some(&serde_json::json!("!"))
    );
    assert!(app.undo());
    assert_eq!(
        app.config.lines[0].widgets[0].options.get("icon"),
        Some(&serde_json::json!(""))
    );

    // 3. Start Cap via Symbol Picker: opens on Caps tab, stages live in both Inspector & [4],
    // commits, and Backspace clears back to None (inherit global).
    app.inspector.selected_row = start_cap_row;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert!(app.symbol_picker.open);
    assert_eq!(app.symbol_picker.active_tab, SymbolPickerTab::Caps);
    let staged_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('c')),
            key(KeyCode::Char('(')),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.config.lines[0].widgets[0].start_cap, None);
    assert!(app.last_rendered_status.lines[0].plain.contains('('));
    let insp_rect = app
        .last_layout
        .as_ref()
        .and_then(|l| l.inspector_pane)
        .expect("inspector pane");
    let mut staged_insp = String::new();
    for y in insp_rect.y..insp_rect.bottom() {
        for x in insp_rect.x..insp_rect.right() {
            staged_insp.push_str(staged_buf[(x, y)].symbol());
        }
    }
    assert!(staged_insp.contains('('));
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert_eq!(
        app.config.lines[0].widgets[0].start_cap.as_deref(),
        Some("(")
    );
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Backspace)]);
    assert_eq!(app.config.lines[0].widgets[0].start_cap, None);
    assert!(app.undo());
    assert_eq!(
        app.config.lines[0].widgets[0].start_cap.as_deref(),
        Some("(")
    );

    // 4. End Cap & Separator open Symbol Picker on Caps tab and clear via Delete.
    app.inspector.selected_row = end_cap_row;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Char('c')),
            key(KeyCode::Char(')')),
            key(KeyCode::Enter),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.config.lines[0].widgets[0].end_cap.as_deref(), Some(")"));
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Delete)]);
    assert_eq!(app.config.lines[0].widgets[0].end_cap, None);

    app.inspector.selected_row = sep_row;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Char('c')),
            key(KeyCode::Char('/')),
            key(KeyCode::Enter),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(
        app.config.lines[0].widgets[0].separator.as_deref(),
        Some("/")
    );
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Backspace)]);
    assert_eq!(app.config.lines[0].widgets[0].separator, None);

    // 5. Start Cap Color & End Cap Color open Visual Color Picker and `( × )` clear rect aligns.
    app.inspector.selected_row = start_cap_fg_row;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Right),
            key(KeyCode::Enter),
        ],
    );
    assert!(app.config.lines[0].widgets[0].start_cap_fg.is_some());
    let _ = run_headless_events(&mut app, 160, 45, &[]);
    let clear_rect = app
        .inspector
        .color_clear_rects
        .iter()
        .find(|(idx, _)| *idx == start_cap_fg_row)
        .expect("StartCapFg clear rect")
        .1;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            clear_rect.x + 1,
            clear_rect.y,
        )],
    );
    assert_eq!(app.config.lines[0].widgets[0].start_cap_fg, None);
    assert!(app.undo());
    assert!(app.config.lines[0].widgets[0].start_cap_fg.is_some());

    app.inspector.selected_row = end_cap_fg_row;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Right),
            key(KeyCode::Enter),
        ],
    );
    assert!(app.config.lines[0].widgets[0].end_cap_fg.is_some());
    assert!(app.undo());
    assert_eq!(app.config.lines[0].widgets[0].end_cap_fg, None);
}
