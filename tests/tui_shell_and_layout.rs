mod harness;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::cli::CliEnv;
use agy_statusline::config::{
    Config, ConfigStatus, LOCAL_METADATA_KEY, SaveOptions, export_portable, save_config,
};
use agy_statusline::render::RenderOptions;
use agy_statusline::tui::{
    LayoutMode, LineAction, WorkbenchApp, WorkbenchPrefs, WorkbenchTab, render_workbench_frame,
    run_headless_events,
};
use agy_statusline::widgets::MockScenario;
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use serde_json::{Value, json};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

fn unique_temp_dir(label: &str) -> PathBuf {
    let id = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "agy-statusline-tui-shell-{label}-{}-{id}",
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

#[test]
fn responsive_viewports_render_expected_breakpoints_and_resize_guard() {
    let mut app = default_app();

    // 160x45 -> WideSplit (3-col, split inspector)
    {
        let mut terminal = harness::create_test_terminal(160, 45);
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw 160x45");
        let layout = app.last_layout.as_ref().expect("layout stored");
        assert_eq!(layout.mode, LayoutMode::WideSplit);
        assert_eq!(layout.gallery_columns, 3);
        assert!(layout.inspector_pane.is_some());

        let text = harness::buffer_text(terminal.backend().buffer());
        assert!(text.contains("Wide Split (3-col)"));
        assert!(text.contains("[3] Property Inspector"));
        assert!(text.contains("Title:"));
        assert!(text.contains("[4] Live Preview"));
    }

    // 120x35 -> MediumSplit (2-col, split inspector >= 38 cols)
    {
        let mut terminal = harness::create_test_terminal(120, 35);
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw 120x35");
        let layout = app.last_layout.as_ref().expect("layout stored");
        assert_eq!(layout.mode, LayoutMode::MediumSplit);
        assert_eq!(layout.gallery_columns, 2);
        let insp = layout.inspector_pane.expect("medium split has inspector");
        assert!(insp.width >= 38);

        let text = harness::buffer_text(terminal.backend().buffer());
        assert!(text.contains("Medium Split (2-col)"));
        assert!(text.contains("[3] Property Inspector"));
    }

    // 80x24 -> NarrowOverlay (2-col, overlay inspector toggled on demand)
    {
        let mut terminal = harness::create_test_terminal(80, 24);
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw 80x24 closed");
        let layout = app.last_layout.as_ref().expect("layout stored");
        assert_eq!(layout.mode, LayoutMode::NarrowOverlay);
        assert_eq!(layout.gallery_columns, 2);
        assert!(layout.inspector_pane.is_none());

        let text_closed = harness::buffer_text(terminal.backend().buffer());
        assert!(text_closed.contains("Narrow Overlay (2-col)"));
        assert!(text_closed.contains("Title:"));
        assert!(text_closed.contains("[4] Live Preview"));

        // Toggle overlay open with 'i', then dismiss with Esc.
        let open_buf = run_headless_events(
            &mut app,
            80,
            24,
            &[Event::Key(KeyEvent::new(
                KeyCode::Char('i'),
                KeyModifiers::NONE,
            ))],
        );
        assert!(app.inspector_overlay_open);
        assert!(app.last_layout.as_ref().unwrap().inspector_pane.is_some());
        assert!(harness::buffer_text(&open_buf).contains("[3] Inspector Overlay"));

        let closed_buf = run_headless_events(
            &mut app,
            80,
            24,
            &[Event::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE))],
        );
        assert!(!app.inspector_overlay_open);
        assert!(!harness::buffer_text(&closed_buf).contains("[3] Inspector Overlay"));
    }

    // 60x20 -> CompactOverlay (1-col, overlay inspector)
    {
        let mut terminal = harness::create_test_terminal(60, 20);
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw 60x20");
        let layout = app.last_layout.as_ref().expect("layout stored");
        assert_eq!(layout.mode, LayoutMode::CompactOverlay);
        assert_eq!(layout.gallery_columns, 1);

        let lines = harness::buffer_lines(terminal.backend().buffer());
        assert_eq!(lines.len(), 20);
        let text = lines.join("\n");
        assert!(text.contains("Title:"));
        assert!(text.contains("[+Line] [-Line] [Clone] [Clear]"));
    }

    // 36x10 -> TooSmall resize guard
    {
        let mut terminal = harness::create_test_terminal(36, 10);
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw 36x10");
        let layout = app.last_layout.as_ref().expect("layout stored");
        assert_eq!(layout.mode, LayoutMode::TooSmall);

        let text = harness::buffer_text(terminal.backend().buffer());
        assert!(text.contains("Terminal too small (36x10)"));
        assert!(text.contains("40x12"));
    }
}

#[test]
fn mock_scenario_switching_updates_title_and_bottom_previews_simultaneously() {
    let mut app = default_app();

    // Initial render in Working scenario
    let working_buf = run_headless_events(&mut app, 120, 35, &[]);
    let working_lines = harness::buffer_lines(&working_buf);
    let working_title = &working_lines[0];
    let working_bottom_y = app.last_layout.as_ref().unwrap().preview_line_rects[0].y;
    let working_bottom = &working_lines[usize::from(working_bottom_y)];
    assert!(working_title.contains("WORKING"));
    assert!(working_bottom.contains("WORKING"));

    // Switch to HighContext ('m' advances Working -> ToolConfirm -> HighContext)
    let high_ctx_buf = run_headless_events(
        &mut app,
        120,
        35,
        &[
            Event::Key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE)),
            Event::Key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE)),
        ],
    );
    assert_eq!(app.mock_scenario, MockScenario::HighContext);
    let high_lines = harness::buffer_lines(&high_ctx_buf);
    let high_title = &high_lines[0];
    let high_bottom =
        &high_lines[usize::from(app.last_layout.as_ref().unwrap().preview_line_rects[0].y)];
    assert_ne!(high_title, working_title);
    assert_ne!(high_bottom, working_bottom);
    assert_eq!(
        high_title.strip_prefix("Title: ").unwrap_or(""),
        app.last_rendered_title.text
    );
    assert!(high_bottom.contains(&app.last_rendered_status.lines[0].plain));

    // Switch to Error via mouse click on [Error] in top strip
    let error_rect = app
        .last_layout
        .as_ref()
        .unwrap()
        .mock_rects
        .iter()
        .find(|(s, _)| *s == MockScenario::Error)
        .expect("error mock rect")
        .1;
    let err_buf = run_headless_events(
        &mut app,
        120,
        35,
        &[Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: error_rect.x,
            row: error_rect.y,
            modifiers: KeyModifiers::NONE,
        })],
    );
    assert_eq!(app.mock_scenario, MockScenario::Error);
    let err_lines = harness::buffer_lines(&err_buf);
    let err_title = &err_lines[0];
    let err_bottom =
        &err_lines[usize::from(app.last_layout.as_ref().unwrap().preview_line_rects[0].y)];
    assert!(err_title.contains("ERROR"));
    assert!(err_bottom.contains("ERROR"));
}

#[test]
fn line_actions_and_undo_redo_work_via_mouse_and_keyboard() {
    let mut app = default_app();
    assert_eq!(app.config.lines.len(), 1);
    assert!(!app.is_dirty());

    // Initial draw populates hit rects
    let _ = run_headless_events(&mut app, 120, 35, &[]);

    let find_btn = |app: &WorkbenchApp, target: LineAction| {
        app.last_layout
            .as_ref()
            .unwrap()
            .line_action_rects
            .iter()
            .find(|(a, _)| *a == target)
            .expect("line action rect")
            .1
    };

    // Click [+Line] -> 2 lines, dirty
    let add_rect = find_btn(&app, LineAction::AddLine);
    let buf_added = run_headless_events(
        &mut app,
        120,
        35,
        &[Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: add_rect.x,
            row: add_rect.y,
            modifiers: KeyModifiers::NONE,
        })],
    );
    assert_eq!(app.config.lines.len(), 2);
    assert_eq!(app.selected_line, 1);
    assert!(app.is_dirty());
    assert!(harness::buffer_text(&buf_added).contains(" *"));

    // Select line 0, click [Clone] -> 3 lines
    app.select_line(0);
    let clone_rect = find_btn(&app, LineAction::CloneLine);
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: clone_rect.x,
            row: clone_rect.y,
            modifiers: KeyModifiers::NONE,
        })],
    );
    assert_eq!(app.config.lines.len(), 3);
    assert_eq!(app.config.lines[0], app.config.lines[1]);

    // Click [Clear] -> line 1 cleared
    let clear_rect = find_btn(&app, LineAction::ClearLine);
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: clear_rect.x,
            row: clear_rect.y,
            modifiers: KeyModifiers::NONE,
        })],
    );
    assert!(app.config.lines[app.selected_line].widgets.is_empty());

    // Click [-Line] -> back to 2 lines
    let remove_rect = find_btn(&app, LineAction::RemoveLine);
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: remove_rect.x,
            row: remove_rect.y,
            modifiers: KeyModifiers::NONE,
        })],
    );
    assert_eq!(app.config.lines.len(), 2);

    // Undo twice restores 3 lines with cloned widgets intact; Redo re-applies.
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            Event::Key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL)),
            Event::Key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL)),
        ],
    );
    assert_eq!(app.config.lines.len(), 3);
    assert!(!app.config.lines[1].widgets.is_empty());

    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[Event::Key(KeyEvent::new(
            KeyCode::Char('y'),
            KeyModifiers::CONTROL,
        ))],
    );
    assert!(app.config.lines[1].widgets.is_empty());
}

#[test]
fn local_workbench_prefs_persist_via_config_and_strip_on_portable_export() {
    let dir = unique_temp_dir("prefs-roundtrip");
    let cfg_path = dir.join("settings.json");

    let mut cfg = Config::default();
    cfg.extra
        .insert(LOCAL_METADATA_KEY.to_owned(), json!({"custom": "kept"}));
    let prefs = WorkbenchPrefs {
        welcome_dismissed: true,
        drag_and_drop: true,
        hover_feedback: false,
    };
    prefs.write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).expect("save config");

    let env = CliEnv::default().with_var("TERM", "xterm-256color");
    let app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert_eq!(app.config_status, ConfigStatus::Healthy);
    assert_eq!(app.prefs(), prefs);
    assert_eq!(
        app.config.extra[LOCAL_METADATA_KEY]["custom"],
        json!("kept")
    );

    let portable = export_portable(&app.config).expect("portable export");
    let portable_json: Value = serde_json::from_str(&portable).expect("parse portable json");
    assert!(portable_json.get(LOCAL_METADATA_KEY).is_none());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn degraded_config_displays_persistent_f8_banner_and_fallback_preview_without_mutating_disk() {
    let dir = unique_temp_dir("degraded-banner");
    let bad_path = dir.join("corrupt.json");
    let raw_corrupt = "{broken json payload";
    fs::write(&bad_path, raw_corrupt).expect("write corrupt config");

    let env = CliEnv::default()
        .with_var("COLORTERM", "truecolor")
        .with_var("TERM", "xterm-256color");
    let mut app = WorkbenchApp::from_env(Some(&bad_path), &env);
    assert!(app.config_status.is_degraded());

    // Switch tab via click to confirm banner persists across tabs and views.
    let buf = run_headless_events(&mut app, 120, 35, &[]);
    let themes_rect = app
        .last_layout
        .as_ref()
        .unwrap()
        .tab_rects
        .iter()
        .find(|(t, _)| *t == WorkbenchTab::Themes)
        .expect("themes tab rect")
        .1;
    let buf_after = run_headless_events(
        &mut app,
        120,
        35,
        &[Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: themes_rect.x,
            row: themes_rect.y,
            modifiers: KeyModifiers::NONE,
        })],
    );

    for rendered in [buf, buf_after] {
        let text = harness::buffer_text(&rendered);
        assert!(text.contains("F8 RECOVERY"));
        assert!(text.contains("Title:"));
        assert!(text.contains("WORKING"));
    }
    assert_eq!(app.active_tab, WorkbenchTab::Themes);
    assert_eq!(
        fs::read_to_string(&bad_path).expect("read corrupt config"),
        raw_corrupt
    );

    let _ = fs::remove_dir_all(&dir);
}
