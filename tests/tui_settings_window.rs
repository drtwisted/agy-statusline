mod harness;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::config::{
    BasicColor, ColorLevel, ColorSpec, Config, ConfigStatus, LOCAL_METADATA_KEY, NerdFontMode,
    NumberFormatMode, SaveOptions, export_portable, load_config, save_config,
};
use agy_statusline::render::RenderOptions;
use agy_statusline::tui::settings::{SettingsRow, build_settings_rows};
use agy_statusline::tui::{
    GlobalColorSlot, LayoutMode, TuiIcons, WorkbenchApp, WorkbenchPrefs,
    run_headless_events,
};
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use serde_json::{Value, json};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

fn unique_temp_dir(label: &str) -> PathBuf {
    let id = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "agy-statusline-tui-settings-{label}-{}-{id}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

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

fn row_index(target: &SettingsRow) -> usize {
    build_settings_rows()
        .iter()
        .position(|r| r == target)
        .expect("settings row present")
}

fn navigate_to_row_events(from_row: usize, target_row: usize) -> Vec<Event> {
    let rows = build_settings_rows();
    let mut cur = from_row;
    let mut events = Vec::new();
    let forward = target_row >= from_row;
    while cur != target_row {
        if forward {
            events.push(key(KeyCode::Char('j')));
            cur += 1;
            while cur < rows.len() && !rows[cur].is_interactive() {
                cur += 1;
            }
        } else {
            events.push(key(KeyCode::Char('k')));
            cur = cur.saturating_sub(1);
            while cur > 0 && !rows[cur].is_interactive() {
                cur -= 1;
            }
        }
    }
    events
}

#[test]
fn settings_entry_dismissal_footer_hint_and_close_buttons() {
    let mut app = default_app();
    let initial_buf = run_headless_events(&mut app, 120, 35, &[]);
    let initial_text = harness::buffer_text(&initial_buf);
    assert!(initial_text.contains(" Settings "));
    assert!(!initial_text.contains("[Settings]"));
    assert!(initial_text.contains(", Settings"));
    assert!(!app.settings.open);

    // 1. Open via ',' hotkey and verify Bottom Status Line preview stays visible below Settings.
    let open_buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char(','))]);
    assert!(app.settings.open);
    assert!(!app.should_quit);
    let open_text = harness::buffer_text(&open_buf);
    assert!(open_text.contains("Settings"));
    assert!(open_text.contains("( \u{00d7} Close )"));
    assert!(open_text.contains('╭') && open_text.contains('╯'));
    assert!(open_text.contains("4 Live Preview"));
    let layout = app.last_layout.as_ref().expect("layout");
    assert!(app.settings.window_rect.bottom() <= layout.bottom_bar.y);

    // 2. Close via ',' toggle without quitting.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char(','))]);
    assert!(!app.settings.open);
    assert!(!app.should_quit);

    // 3. Re-open by clicking [Settings] in top_strip_row1, then close by clicking header [Close].
    let settings_btn = app.last_layout.as_ref().unwrap().settings_button_rect;
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            settings_btn.x,
            settings_btn.y,
        )],
    );
    assert!(app.settings.open);

    let close_btn = app.settings.close_button_rect;
    assert!(close_btn.width > 0);
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            close_btn.x,
            close_btn.y,
        )],
    );
    assert!(!app.settings.open);
    assert!(!app.should_quit);

    // 4. Open via [Settings] click, dismiss via Esc without quitting.
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                settings_btn.x,
                settings_btn.y,
            ),
            key(KeyCode::Esc),
        ],
    );
    assert!(!app.settings.open);
    assert!(!app.should_quit);

    // 5. Open via ',', jump to bottom 'G' (ActionClose), press Enter to close.
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Char(',')),
            key(KeyCode::Char('G')),
            key(KeyCode::Enter),
        ],
    );
    assert!(!app.settings.open);
    assert!(!app.should_quit);
}

#[test]
fn settings_local_workbench_prefs_caveat_persistence_and_portable_stripping() {
    let tmp = unique_temp_dir("prefs");
    let cfg_path = tmp.join("settings.json");

    let mut cfg = Config::default();
    cfg.extra.insert(
        LOCAL_METADATA_KEY.to_owned(),
        json!({ "sibling_note": "preserve-me" }),
    );
    let mut app = WorkbenchApp::new(
        cfg,
        Some(cfg_path.clone()),
        ConfigStatus::DefaultNewFile,
        RenderOptions::default(),
    );
    app.welcome.open = false;

    // Open Settings and verify caveat text alongside experimental drag-and-drop checkbox.
    let open_buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char(','))]);
    let open_text = harness::buffer_text(&open_buf);
    assert!(open_text.contains("Don't show welcome window on startup"));
    assert!(open_text.contains("Enable experimental mouse drag-and-drop"));
    assert!(open_text.contains("flaky"));
    assert!(open_text.contains("terminals"));
    assert!(open_text.contains("tmux"));
    assert!(open_text.contains("SSH"));
    assert!(open_text.contains("Mouse hover feedback"));

    // Toggle welcome_dismissed (row 1), drag_and_drop (row 2), and hover_feedback (row 4).
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Char(' ')), // toggle welcome_dismissed -> true
            key(KeyCode::Char('j')), // -> drag_and_drop
            key(KeyCode::Enter),     // toggle drag_and_drop -> true
            key(KeyCode::Char('j')), // skips InfoNote -> hover_feedback
            key(KeyCode::Char(' ')), // toggle hover_feedback -> false
        ],
    );

    assert_eq!(
        app.prefs(),
        WorkbenchPrefs {
            welcome_dismissed: true,
            drag_and_drop: true,
            hover_feedback: false,
        }
    );

    // Save to disk, reload, and verify `_local.workbench` and sibling `_local` keys persist.
    save_config(&cfg_path, &app.config, SaveOptions::default()).expect("save config");
    let loaded = load_config(&cfg_path);
    assert_eq!(
        WorkbenchPrefs::from_config(&loaded.config),
        WorkbenchPrefs {
            welcome_dismissed: true,
            drag_and_drop: true,
            hover_feedback: false,
        }
    );
    assert_eq!(
        loaded.config.extra[LOCAL_METADATA_KEY]["sibling_note"],
        json!("preserve-me")
    );

    // Portable export must strip `_local` completely.
    let portable = export_portable(&loaded.config).expect("export portable");
    let portable_val: Value = serde_json::from_str(&portable).expect("parse portable json");
    assert!(portable_val.get(LOCAL_METADATA_KEY).is_none());
    assert!(!portable.contains("welcome_dismissed"));
    assert!(!portable.contains("drag_and_drop"));
    assert!(!portable.contains("hover_feedback"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn settings_e9_global_styling_updates_live_preview_and_supports_undo_redo() {
    let mut app = default_app();
    let initial_buf = run_headless_events(&mut app, 160, 45, &[]);
    let preview_y = usize::from(app.last_layout.as_ref().unwrap().preview_line_rects[0].y);
    let initial_preview = harness::buffer_lines(&initial_buf)[preview_y].clone();
    assert!(initial_preview.contains('|'));

    // Open Settings and change default_separator via preset stepping ('l') and minimalist toggle.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char(','))]);
    let mut events = navigate_to_row_events(1, row_index(&SettingsRow::GlobalDefaultSeparator));
    events.push(key(KeyCode::Char('l'))); // " | " -> " · "
    let sep_buf = run_headless_events(&mut app, 160, 45, &events);
    assert_eq!(app.config.globals.default_separator.as_deref(), Some(" · "));
    assert!(app.is_dirty());
    let sep_text = harness::buffer_text(&sep_buf);
    assert!(sep_text.contains(" \u{2022}"));
    let updated_preview = &harness::buffer_lines(&sep_buf)[preview_y];
    assert_ne!(updated_preview, &initial_preview);
    assert!(updated_preview.contains('·'));

    // Edit padding left (+1), padding right (-1), color level, number format, bold, minimalist, inherit_colors.
    let mut events2 = navigate_to_row_events(
        row_index(&SettingsRow::GlobalDefaultSeparator),
        row_index(&SettingsRow::GlobalPaddingLeft),
    );
    events2.push(key(KeyCode::Char('+'))); // left: 1 -> 2
    events2.push(key(KeyCode::Char('j'))); // GlobalPaddingRight
    events2.push(key(KeyCode::Char('-'))); // right: 1 -> 0
    events2.extend(navigate_to_row_events(
        row_index(&SettingsRow::GlobalPaddingRight),
        row_index(&SettingsRow::GlobalColorLevel),
    ));
    events2.push(key(KeyCode::Char('l'))); // Auto -> None
    events2.push(key(KeyCode::Char('j'))); // NumberFormatMode
    events2.push(key(KeyCode::Char('l'))); // Compact -> Precise
    events2.push(key(KeyCode::Char('j'))); // NumberFormatDecimals
    events2.push(key(KeyCode::Char('+'))); // None -> Some(0)
    events2.push(key(KeyCode::Char('j'))); // GlobalBold
    events2.push(key(KeyCode::Char(' '))); // false -> true
    events2.push(key(KeyCode::Char('j'))); // GlobalMinimalist
    events2.push(key(KeyCode::Char(' '))); // false -> true
    events2.push(key(KeyCode::Char('j'))); // GlobalInheritColors
    events2.push(key(KeyCode::Char(' '))); // false -> true

    let styled_buf = run_headless_events(&mut app, 160, 45, &events2);
    assert_eq!(app.config.globals.default_padding.left, 2);
    assert_eq!(app.config.globals.default_padding.right, 0);
    assert_eq!(app.config.globals.color_level, ColorLevel::None);
    assert_eq!(
        app.config.globals.number_format.mode,
        NumberFormatMode::Precise
    );
    assert_eq!(app.config.globals.number_format.decimals, Some(0));
    assert!(app.config.globals.global_bold);
    assert!(app.config.globals.minimalist);
    assert!(app.config.globals.inherit_colors);

    let minimalist_preview = &harness::buffer_lines(&styled_buf)[preview_y];
    assert_ne!(minimalist_preview, updated_preview);

    // Ctrl+Z undoes inherit_colors -> minimalist -> ... while Settings stays open!
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z'), ctrl_key('z')]);
    assert!(app.settings.open);
    assert!(!app.config.globals.inherit_colors);
    assert!(!app.config.globals.minimalist);

    // Ctrl+Y redoes minimalist.
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('y')]);
    assert!(app.config.globals.minimalist);
    assert!(!app.config.globals.inherit_colors);
}

#[test]
fn settings_global_fg_bg_colors_16_256_truecolor_invalid_hex_and_clear() {
    let mut app = default_app();
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char(','))]);

    let fg_row = row_index(&SettingsRow::GlobalColorRow {
        slot: GlobalColorSlot::Fg,
    });
    let bg_row = row_index(&SettingsRow::GlobalColorRow {
        slot: GlobalColorSlot::Bg,
    });

    // Navigate to GlobalColorRow(Fg), open Visual Color Picker on top of Settings, pick Basic16 Red.
    let mut events = navigate_to_row_events(1, fg_row);
    events.push(key(KeyCode::Enter)); // opens Visual Color Picker modal on top of Settings
    events.push(key(KeyCode::Right)); // Swatches: Black -> Red
    events.push(key(KeyCode::Enter)); // applies Red and returns cleanly to Settings
    let _ = run_headless_events(&mut app, 160, 45, &events);
    assert!(app.settings.open);
    assert!(!app.color_picker.open);
    assert_eq!(
        app.config.globals.fg,
        Some(ColorSpec::Basic(BasicColor::Red))
    );

    // Move to GlobalColorRow(Bg), open picker, switch to 256 Grid ('2'), step right, apply.
    let mut events = navigate_to_row_events(fg_row, bg_row);
    events.push(key(KeyCode::Enter));
    events.push(key(KeyCode::Char('2')));
    events.push(key(KeyCode::Right));
    events.push(key(KeyCode::Enter));
    let _ = run_headless_events(&mut app, 160, 45, &events);
    assert!(app.settings.open);
    assert!(matches!(app.config.globals.bg, Some(ColorSpec::Ansi256(_))));

    // Move back to Fg, open picker, try invalid '#' quick-hex (shows error, does NOT mutate), then valid #a1b2c3.
    let mut events = navigate_to_row_events(bg_row, fg_row);
    events.push(key(KeyCode::Enter));
    events.push(key(KeyCode::Char('#')));
    events.push(key(KeyCode::Char('z')));
    events.push(key(KeyCode::Char('z')));
    events.push(key(KeyCode::Enter)); // invalid hex!
    let err_buf = run_headless_events(&mut app, 160, 45, &events);
    assert!(app.color_picker.open);
    assert!(app.color_picker.hex_error.is_some());
    assert!(harness::buffer_text(&err_buf).contains("Expected #RRGGBB"));
    assert_eq!(
        app.config.globals.fg,
        Some(ColorSpec::Basic(BasicColor::Red))
    );

    // Cancel invalid hex capture (Esc), re-open '#', commit #a1b2c3, and apply with Enter.
    let valid_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Esc),
            key(KeyCode::Char('#')),
            key(KeyCode::Char('a')),
            key(KeyCode::Char('1')),
            key(KeyCode::Char('b')),
            key(KeyCode::Char('2')),
            key(KeyCode::Char('c')),
            key(KeyCode::Char('3')),
            key(KeyCode::Enter),
            key(KeyCode::Enter),
        ],
    );
    assert!(!app.color_picker.open);
    assert!(app.settings.open);
    assert_eq!(
        app.config.globals.fg,
        Some(ColorSpec::Rgb {
            r: 0xa1,
            g: 0xb2,
            b: 0xc3
        })
    );
    let valid_text = harness::buffer_text(&valid_buf);
    assert!(valid_text.contains("#a1b2c3"));
    assert!(valid_text.contains("( Pick )"));
    assert!(valid_text.contains("( × )"));

    // Clear Global fg via Backspace on GlobalColorRow(Fg), and clear Global bg by clicking its `( × )` pill.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Backspace)]);
    assert_eq!(app.config.globals.fg, None);

    let bg_clear_rect = app
        .settings
        .color_clear_rects
        .iter()
        .find(|(slot, _)| *slot == GlobalColorSlot::Bg)
        .expect("bg clear pill rect")
        .1;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            bg_clear_rect.x + 1,
            bg_clear_rect.y,
        )],
    );
    assert_eq!(app.config.globals.bg, None);
    assert!(app.settings.open);
    assert!(!app.color_picker.open);
}

#[test]
fn settings_inline_text_capture_suppresses_hotkeys_and_esc_keeps_settings_open() {
    let mut app = default_app();
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char(','))]);

    // Move to GlobalDefaultSeparator and activate Symbol Picker (`Enter`) then Custom input (`c`).
    let mut events = navigate_to_row_events(1, row_index(&SettingsRow::GlobalDefaultSeparator));
    events.push(key(KeyCode::Enter));
    let _ = run_headless_events(&mut app, 120, 35, &events);
    assert!(app.symbol_picker.open);

    // Enter custom input mode and type literal h, j, k, l, 1, 2, 3, 4, ',', q — must not quit or close Settings.
    let mut char_events = vec![key(KeyCode::Char('c'))];
    for ch in ['h', 'j', 'k', 'l', '1', '2', '3', '4', ',', 'q'] {
        char_events.push(key(KeyCode::Char(ch)));
    }
    let _ = run_headless_events(&mut app, 120, 35, &char_events);
    assert!(app.settings.open);
    assert!(app.symbol_picker.open);
    assert!(!app.should_quit);
    assert!(app.symbol_picker.custom_buffer.ends_with("hjkl1234,q"));

    // First Esc exits custom input; second Esc closes Symbol Picker WITHOUT closing Settings.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Esc), key(KeyCode::Esc)]);
    assert!(!app.symbol_picker.open);
    assert!(app.settings.open);
    assert_eq!(app.config.globals.default_separator.as_deref(), Some(" | "));

    // Re-open Symbol Picker, enter custom mode, clear with Backspaces, type " => ", commit & Apply.
    let mut commit_events = vec![key(KeyCode::Enter), key(KeyCode::Char('c'))];
    for _ in 0..3 {
        commit_events.push(key(KeyCode::Backspace));
    }
    for ch in [' ', '=', '>', ' '] {
        commit_events.push(key(KeyCode::Char(ch)));
    }
    commit_events.push(key(KeyCode::Enter));
    commit_events.push(key(KeyCode::Enter));
    let _ = run_headless_events(&mut app, 120, 35, &commit_events);
    assert!(!app.symbol_picker.open);
    assert!(app.settings.open);
    assert_eq!(
        app.config.globals.default_separator.as_deref(),
        Some(" => ")
    );
}

#[test]
fn settings_modal_isolates_keyboard_clicks_scroll_and_v2_readonly_slots() {
    let mut app = default_app();
    let _ = run_headless_events(&mut app, 160, 45, &[]);

    let orig_gallery_idx = app.gallery.selected_index;
    let orig_gallery_scroll = app.gallery.scroll_row;
    let orig_insp_row = app.inspector.selected_row;
    let orig_insp_scroll = app.inspector.scroll_offset;
    let orig_bar_sel = app.selected_bar_widget;
    let orig_section = app.focused_section;
    let orig_lines_len = app.config.lines.len();
    let layout = app.last_layout.as_ref().unwrap().clone();
    let insp_rect = layout.inspector_pane.expect("split inspector");

    // Open Settings and send navigation/focus/quit/line keys, outside click, and outside scroll.
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char(',')),
            key(KeyCode::Char('4')),
            key(KeyCode::Char('3')),
            key(KeyCode::Char('1')),
            key(KeyCode::Char('q')),
            key(KeyCode::Char('l')), // toggles/steps inside settings? Row 1 is PrefWelcomeDismissed (checkbox, no-op or toggle on space/enter? Let's check!)
            key(KeyCode::Char('+')), // Row 1 is checkbox, so '+' must NOT add a line!
            key(KeyCode::Char('-')), // Row 1 is checkbox, so '-' must NOT remove a line!
            // Click outside Settings window (inside Inspector pane) -> absorbed!
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                insp_rect.right().saturating_sub(2),
                insp_rect.y + 3,
            ),
            // Scroll wheel outside Settings window (inside Inspector pane) -> absorbed!
            mouse(
                MouseEventKind::ScrollDown,
                insp_rect.right().saturating_sub(2),
                insp_rect.y + 3,
            ),
        ],
    );

    assert!(app.settings.open);
    assert!(!app.should_quit);
    assert_eq!(app.focused_section, orig_section);
    assert_eq!(app.gallery.selected_index, orig_gallery_idx);
    assert_eq!(app.gallery.scroll_row, orig_gallery_scroll);
    assert_eq!(app.inspector.selected_row, orig_insp_row);
    assert_eq!(app.inspector.scroll_offset, orig_insp_scroll);
    assert_eq!(app.selected_bar_widget, orig_bar_sel);
    assert_eq!(app.config.lines.len(), orig_lines_len);
    assert!(app.interaction.active.is_none());

    // Scroll wheel inside Settings window at 60x20 scrolls Settings without affecting background.
    let _ = run_headless_events(&mut app, 60, 20, &[]);
    let win = app.settings.window_rect;
    let _ = run_headless_events(
        &mut app,
        60,
        20,
        &[mouse(MouseEventKind::ScrollDown, win.x + 2, win.y + 2)],
    );
    assert!(app.settings.scroll_offset > 0);
    assert_eq!(app.gallery.scroll_row, orig_gallery_scroll);

    // Also verify mouse click on a Settings row mutates only Settings (e.g. GlobalPaddingLeft right half -> +1).
    let pad_left_idx = row_index(&SettingsRow::GlobalPaddingLeft);
    let _ = run_headless_events(&mut app, 160, 45, &navigate_to_row_events(1, pad_left_idx));
    let pad_rect = app
        .settings
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == pad_left_idx)
        .expect("GlobalPaddingLeft rect")
        .1;
    let before_pad = app.config.globals.default_padding.left;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            pad_rect.right().saturating_sub(2),
            pad_rect.y,
        )],
    );
    assert_eq!(app.config.globals.default_padding.left, before_pad + 1);

    // Jump to bottom and activate v2 Gradient (E4) & Powerline (E8) rows -> visible and non-mutating.
    let before_cfg = app.config.clone();
    let v2_buf = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Char('G')), // ActionClose
            key(KeyCode::Char('k')), // Powerline (E8)
            key(KeyCode::Enter),
            key(KeyCode::Char('k')), // Gradient (E4)
            key(KeyCode::Enter),
        ],
    );
    let v2_text = harness::buffer_text(&v2_buf);
    assert!(v2_text.contains("Gradient (E4)"));
    assert!(v2_text.contains("Powerline (E8)"));
    assert!(v2_text.contains("Coming in v2 (read-only)"));
    assert_eq!(app.config, before_cfg);
}

#[test]
fn settings_renders_cleanly_across_all_responsive_breakpoints_and_resize_guard() {
    let mut app = default_app();
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char(','))]);

    for (w, h) in [(160, 45), (120, 35), (80, 24), (60, 20)] {
        let buf = run_headless_events(&mut app, w, h, &[]);
        let layout = app.last_layout.as_ref().expect("layout");
        assert_ne!(layout.mode, LayoutMode::TooSmall);
        assert!(app.settings.window_rect.width > 0);
        assert!(app.settings.window_rect.bottom() <= layout.bottom_bar.y);
        assert!(app.settings.window_rect.y >= layout.middle_area.y);
        let text = harness::buffer_text(&buf);
        assert!(text.contains("Settings"));
        assert!(text.contains("( \u{00d7} Close )"));
        assert!(text.contains('╭') && text.contains('╯'));
        assert!(text.contains("4 Live Preview") || text.contains("4 Preview"));
    }

    // Below 40x12 displays resize guard even when settings.open is true.
    let small_buf = run_headless_events(&mut app, 36, 10, &[]);
    assert_eq!(app.last_layout.as_ref().unwrap().mode, LayoutMode::TooSmall);
    let small_text = harness::buffer_text(&small_buf);
    assert!(small_text.contains("Terminal too small (36x10)"));
    assert!(small_text.contains("40x12"));
}

#[test]
fn settings_nerd_font_and_theme_bg_toggles_update_chrome_preview_and_undo_redo() {
    let mut app = default_app();
    let nf_icons = TuiIcons::for_nerd_font(true);

    // Default RenderOptions + NerdFontMode::Auto stays in UTF-8 rounded mode (no Nerd Font glyphs).
    let ascii_buf = run_headless_events(&mut app, 120, 35, &[]);
    let ascii_text = harness::buffer_text(&ascii_buf);
    assert!(!app.resolved_nerd_font());
    assert!(ascii_text.contains(" Status Line "));
    assert!(ascii_text.contains(" Settings "));
    assert!(!ascii_text.contains("[Status Line]"));
    assert!(!ascii_text.contains("[Settings]"));
    assert!(!ascii_text.contains(nf_icons.tab_status_line));
    assert!(!ascii_text.contains(nf_icons.search));

    // Open Settings and toggle GlobalNerdFont: Auto -> On.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char(','))]);
    let mut to_nf = navigate_to_row_events(1, row_index(&SettingsRow::GlobalNerdFont));
    to_nf.push(key(KeyCode::Char(' '))); // Auto -> On
    let nf_buf = run_headless_events(&mut app, 120, 35, &to_nf);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::On);
    assert!(app.resolved_nerd_font());
    assert!(app.is_dirty());

    let nf_text = harness::buffer_text(&nf_buf);
    assert!(nf_text.contains("Nerd Font") && nf_text.contains("\u{2039} On \u{203a}"));
    assert!(!nf_text.contains("Nerd Font:"));
    assert!(nf_text.contains(nf_icons.tab_status_line));
    assert!(nf_text.contains(nf_icons.tab_settings));
    assert!(nf_text.contains(nf_icons.search));
    assert!(nf_text.contains(nf_icons.toggle_off));
    assert!(nf_text.contains(nf_icons.pointer));

    // Step to GlobalUseThemeBg and toggle Transparent -> Solid.
    let bg_buf = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Char('j')), key(KeyCode::Char(' '))],
    );
    assert!(app.config.globals.use_theme_bg);
    let bg_text = harness::buffer_text(&bg_buf);
    assert!(bg_text.contains("Theme BG") && bg_text.contains(&format!("{} Solid", nf_icons.toggle_on)));

    // Undo Theme BG -> Transparent, then Undo Nerd Font -> Auto (reverts chrome back to UTF-8).
    let undo_bg_buf = run_headless_events(&mut app, 120, 35, &[ctrl_key('z')]);
    assert!(!app.config.globals.use_theme_bg);
    let undo_bg_text = harness::buffer_text(&undo_bg_buf);
    assert!(
        undo_bg_text.contains("Theme BG")
            && undo_bg_text.contains(&format!("{} Transparent", nf_icons.toggle_off))
    );
    assert!(app.resolved_nerd_font());

    let undo_nf_buf = run_headless_events(&mut app, 120, 35, &[ctrl_key('z')]);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::Auto);
    assert!(!app.resolved_nerd_font());
    let reverted_text = harness::buffer_text(&undo_nf_buf);
    assert!(reverted_text.contains("Nerd Font") && reverted_text.contains("\u{2039} Auto \u{203a}"));
    assert!(!reverted_text.contains(nf_icons.tab_status_line));

    // Redo Nerd Font -> On restores Nerd Font TUI chrome immediately.
    let redo_nf_buf = run_headless_events(&mut app, 120, 35, &[ctrl_key('y')]);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::On);
    assert!(harness::buffer_text(&redo_nf_buf).contains(nf_icons.tab_status_line));

    // NerdFontMode::Off suppresses Nerd Font even when host detection reports installed.
    app.render_options = RenderOptions::default().with_nerd_font_detected(true);
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Char('k')), // back to GlobalNerdFont
            key(KeyCode::Char('l')), // On -> Off
        ],
    );
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::Off);
    assert!(!app.resolved_nerd_font());

    // Cycling Off -> Auto picks up host detection (`true`).
    let auto_detected_buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('l'))]);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::Auto);
    assert!(app.resolved_nerd_font());
    assert!(harness::buffer_text(&auto_detected_buf).contains(nf_icons.tab_status_line));

    // Stepper keys (+ / = / -) cycle GlobalNerdFont: Auto -> On -> Off -> On -> Auto.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('+'))]);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::On);
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('='))]);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::Off);
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('-'))]);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::On);
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('-'))]);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::Auto);
}

#[test]
fn option_a_settings_rounded_modal_and_all_seven_semantic_switches() {
    use ratatui::style::{Color, Modifier};

    let mut app = default_app();
    let open_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char(','))]);
    let text = harness::buffer_text(&open_buf);

    // Rounded modal corners, soft close pill, hairline section dividers, and ‹ › steppers.
    let win = app.settings.window_rect;
    assert_eq!(open_buf[(win.x, win.y)].symbol(), "╭");
    assert_eq!(open_buf[(win.right() - 1, win.y)].symbol(), "╮");
    assert_eq!(open_buf[(win.x, win.bottom() - 1)].symbol(), "╰");
    assert_eq!(open_buf[(win.right() - 1, win.bottom() - 1)].symbol(), "╯");
    assert!(text.contains("( \u{00d7} Close )"));
    assert!(text.contains("\u{2500}\u{2500} Workbench Preferences"));
    assert!(text.contains("\u{2500}\u{2500} Global Status Line Styling (E9)"));
    assert!(text.contains("\u{2039} Auto \u{203a}"));

    // Verify all 7 binary toggles render as color-coded semantic switches and toggle cleanly.
    let all_seven = [
        SettingsRow::PrefWelcomeDismissed,
        SettingsRow::PrefDragAndDrop,
        SettingsRow::PrefHoverFeedback,
        SettingsRow::GlobalUseThemeBg,
        SettingsRow::GlobalBold,
        SettingsRow::GlobalMinimalist,
        SettingsRow::GlobalInheritColors,
    ];
    for target in &all_seven {
        let idx = row_index(target);
        app.settings.selected_row = idx;
        let before_buf = run_headless_events(&mut app, 160, 45, &[]);
        let row_rect = app
            .settings
            .row_rects
            .iter()
            .find(|(i, _)| *i == idx)
            .expect("settings binary row rect")
            .1;
        let before_row: String = (row_rect.x..row_rect.right())
            .map(|x| before_buf[(x, row_rect.y)].symbol())
            .collect();
        let was_on = before_row.contains("(\u{2500}\u{25cf})");
        let was_off = before_row.contains("(\u{25cb}\u{2500})");
        assert!(
            was_on ^ was_off,
            "expected semantic switch glyph on {target:?}, got: {before_row:?}"
        );

        let after_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char(' '))]);
        let after_row: String = (row_rect.x..row_rect.right())
            .map(|x| after_buf[(x, row_rect.y)].symbol())
            .collect();
        if was_off {
            assert!(after_row.contains("(\u{2500}\u{25cf})"), "expected ON on {target:?}");
            let dot_x = (row_rect.x..row_rect.right())
                .find(|&x| after_buf[(x, row_rect.y)].symbol() == "\u{25cf}")
                .expect("● glyph");
            assert_eq!(after_buf[(dot_x, row_rect.y)].fg, Color::Green);
            assert!(
                after_buf[(dot_x, row_rect.y)]
                    .modifier
                    .contains(Modifier::BOLD)
            );
        } else {
            assert!(after_row.contains("(\u{25cb}\u{2500})"), "expected OFF on {target:?}");
        }
    }

    // Also verify Nerd Font mode renders 1-cell Nerd Font toggle glyphs (\u{f205}/\u{f204}).
    app.config.globals.nerd_font = NerdFontMode::On;
    let nf_icons = TuiIcons::for_nerd_font(true);
    let nf_buf = run_headless_events(&mut app, 160, 45, &[]);
    let nf_text = harness::buffer_text(&nf_buf);
    assert!(nf_text.contains(nf_icons.toggle_on));
    assert!(nf_text.contains(nf_icons.toggle_off));
}

#[test]
fn settings_caps_cap_colors_center_mode_symbol_picker_undo_and_pua_free_parity() {
    use agy_statusline::config::{CenterMode, NerdFontMode};
    use agy_statusline::tui::symbol_picker::{CapSide, SymbolPickerTab};

    let mut app = default_app();
    app.config.globals.nerd_font = NerdFontMode::On;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char(','))]);
    assert!(app.settings.open);

    // 1. Default Separator: `l` still cycles presets without opening Symbol Picker.
    app.settings.selected_row = row_index(&SettingsRow::GlobalDefaultSeparator);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    assert!(!app.symbol_picker.open);
    assert_eq!(app.config.globals.default_separator.as_deref(), Some(" · "));

    // 2. Global Start Cap via Symbol Picker: opens on Caps tab, live-stages in [4], commits with undo,
    // and Backspace clears back to None.
    app.settings.selected_row = row_index(&SettingsRow::GlobalCap {
        side: CapSide::Start,
        label: "Start Cap",
    });
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert!(app.symbol_picker.open);
    assert_eq!(app.symbol_picker.active_tab, SymbolPickerTab::Caps);
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('c')),
            key(KeyCode::Char('(')),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.config.globals.start_cap, None);
    assert!(app.last_rendered_status.lines[0].plain.contains('('));
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert!(!app.symbol_picker.open);
    assert_eq!(app.config.globals.start_cap.as_deref(), Some("("));
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Backspace)]);
    assert_eq!(app.config.globals.start_cap, None);
    assert!(app.undo());
    assert_eq!(app.config.globals.start_cap.as_deref(), Some("("));

    // 3. Global End Cap via Symbol Picker + Delete clear.
    app.settings.selected_row = row_index(&SettingsRow::GlobalCap {
        side: CapSide::End,
        label: "End Cap",
    });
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
    assert_eq!(app.config.globals.end_cap.as_deref(), Some(")"));
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Delete)]);
    assert_eq!(app.config.globals.end_cap, None);

    // 4. Center Mode stepper (`Off -> Literal -> Mirror -> Off`) via l/h/+/-/Enter + undo/redo.
    app.settings.selected_row = row_index(&SettingsRow::GlobalCenterMode);
    assert_eq!(app.config.globals.center_mode, CenterMode::Off);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    assert_eq!(app.config.globals.center_mode, CenterMode::Literal);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('+'))]);
    assert_eq!(app.config.globals.center_mode, CenterMode::Mirror);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('-'))]);
    assert_eq!(app.config.globals.center_mode, CenterMode::Literal);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('h'))]);
    assert_eq!(app.config.globals.center_mode, CenterMode::Off);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert_eq!(app.config.globals.center_mode, CenterMode::Literal);
    assert!(app.undo());
    assert_eq!(app.config.globals.center_mode, CenterMode::Off);
    assert!(app.redo());
    assert_eq!(app.config.globals.center_mode, CenterMode::Literal);

    // 5. Global Start Cap Color & End Cap Color: Visual Color Picker + `( × )` clear click + undo.
    for slot in [GlobalColorSlot::StartCapFg, GlobalColorSlot::EndCapFg] {
        let idx = row_index(&SettingsRow::GlobalColorRow { slot });
        app.settings.selected_row = idx;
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
        let _ = run_headless_events(&mut app, 160, 45, &[]);
        let clear_rect = app
            .settings
            .color_clear_rects
            .iter()
            .find(|(s, _)| *s == slot)
            .expect("global cap color clear rect")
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
        match slot {
            GlobalColorSlot::StartCapFg => {
                assert_eq!(app.config.globals.start_cap_fg, None);
                assert!(app.undo());
                assert!(app.config.globals.start_cap_fg.is_some());
            }
            GlobalColorSlot::EndCapFg => {
                assert_eq!(app.config.globals.end_cap_fg, None);
                assert!(app.undo());
                assert!(app.config.globals.end_cap_fg.is_some());
            }
            _ => unreachable!(),
        }
    }

    // 6. Responsive viewports & Nerd Font Off PUA-free parity with stored PUA caps/separator.
    let sizes: &[(u16, u16)] = &[
        (160, 45),
        (120, 35),
        (80, 24),
        (60, 20),
        (40, 16),
        (40, 12),
    ];
    for &(w, h) in sizes {
        for nf in [NerdFontMode::On, NerdFontMode::Off] {
            let mut vp_app = default_app();
            vp_app.config.globals.nerd_font = nf;
            vp_app.config.globals.start_cap = Some("\u{e0b6}".to_owned());
            vp_app.config.globals.end_cap = Some("\u{e0b4}".to_owned());
            vp_app.config.globals.default_separator = Some("\u{e0b1}".to_owned());
            vp_app.open_settings();
            vp_app.settings.selected_row = row_index(&SettingsRow::GlobalCenterMode);
            let buf = run_headless_events(&mut vp_app, w, h, &[]);
            let text = harness::buffer_text(&buf);
            assert!(
                !text.contains("[Pick]") && !text.contains("[× Close]"),
                "zero square-bracket chrome in Settings at {w}x{h}"
            );
            if nf == NerdFontMode::Off {
                assert!(
                    !text
                        .chars()
                        .any(|ch| matches!(ch, '\u{e000}'..='\u{f8ff}')),
                    "zero BMP PUA codepoints in Settings under NerdFontMode::Off at {w}x{h}"
                );
            }
        }
    }
}
