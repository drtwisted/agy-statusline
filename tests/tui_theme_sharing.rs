//! Headless `TestBackend` integration tests for `Themes` tab Export (`y`) / Import (`p`) controls
//! and Option A rounded Theme Export / Theme Import modals (Wave 3 Phase 3).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde_json::json;

use agy_statusline::config::{
    Config, ConfigStatus, LOCAL_METADATA_KEY, NerdFontMode, ShareableTheme, ThemeExportOptions,
    ThemeKind, decode_theme, encode_theme_share, export_theme_json,
};
use agy_statusline::host::CommandEnv;
use agy_statusline::render::RenderOptions;
use agy_statusline::tui::{
    ActiveDialog, ThemeExportSource, ThemeFilterKind, WorkbenchApp, WorkbenchPrefs, WorkbenchTab,
    encode_osc52_clipboard, run_headless_events,
};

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

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "agy-statusline-tui-theme-sharing-{label}-{}-{id}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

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

fn type_events(text: &str) -> Vec<Event> {
    text.chars().map(|ch| key(KeyCode::Char(ch))).collect()
}

fn test_app(dir: &Path, nerd_font: NerdFontMode) -> WorkbenchApp {
    let presets_dir = dir.join("presets");
    fs::create_dir_all(&presets_dir).expect("create presets dir");
    let mut cfg = Config::default();
    cfg.globals.nerd_font = nerd_font;
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    if let Some(local) = cfg
        .extra
        .get_mut(LOCAL_METADATA_KEY)
        .and_then(serde_json::Value::as_object_mut)
    {
        local.insert("custom_marker".to_owned(), json!("preserve-me"));
    }

    let mut app = WorkbenchApp::new(
        cfg,
        Some(dir.join("settings.json")),
        ConfigStatus::Healthy,
        RenderOptions::default(),
    )
    .with_host_paths(
        None,
        None,
        Some(presets_dir),
        CommandEnv {
            path_env: None,
            current_exe: None,
            is_windows: false,
        },
        None,
    );
    app.set_tab(WorkbenchTab::Themes);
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
    if a.width == 0 || a.height == 0 || b.width == 0 || b.height == 0 {
        return false;
    }
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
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

#[test]
fn themes_action_row_and_both_modals_pass_nine_size_matrix_on_and_off() {
    let dir = temp_dir("matrix");

    for nerd_font in [NerdFontMode::On, NerdFontMode::Off] {
        for (w, h) in CANONICAL_SIZES {
            let ctx = format!("{w}x{h} nf={nerd_font:?}");
            let mut app = test_app(&dir, nerd_font);

            // 1. Themes tab action row: all 6 controls non-empty, inside row, zero overlap.
            let buf = run_headless_events(&mut app, w, h, &[]);
            if nerd_font == NerdFontMode::Off {
                assert_no_bmp_pua(&buf, &format!("themes {ctx}"));
            }
            let action_rects = [
                ("apply", app.themes.apply_button_rect),
                ("revert", app.themes.revert_button_rect),
                ("reload", app.themes.reload_button_rect),
                ("export", app.themes.export_button_rect),
                ("import", app.themes.import_button_rect),
                ("bg", app.themes.bg_toggle_rect),
            ];
            assert_pairwise_disjoint(&action_rects, &format!("themes action row {ctx}"));
            let row_y = app.themes.apply_button_rect.y;
            for (name, r) in action_rects {
                assert_eq!(r.y, row_y, "{ctx}: {name} not on same row");
                assert!(r.right() <= w, "{ctx}: {name} exceeds viewport width");
            }

            // 2. Click Export button -> opens ThemeExport modal; check rounded border, fixed slots, zero overlap.
            let exp_r = app.themes.export_button_rect;
            let buf_exp = run_headless_events(&mut app, w, h, &[left_click(exp_r.x, exp_r.y)]);
            if nerd_font == NerdFontMode::Off {
                assert_no_bmp_pua(&buf_exp, &format!("export modal {ctx}"));
            }
            let (exp_win, exp_actions_0) = match &app.dialogs.active {
                ActiveDialog::ThemeExport(d) => (d.window_rect, d.action_rects),
                other => panic!("{ctx}: expected ThemeExport after click, got {other:?}"),
            };
            assert_rounded_border(&buf_exp, exp_win, &format!("export modal {ctx}"));
            assert_pairwise_disjoint(
                &[
                    ("copy", exp_actions_0[0]),
                    ("save", exp_actions_0[1]),
                    ("close", exp_actions_0[2]),
                ],
                &format!("export buttons {ctx}"),
            );

            // Fixed-slot button parity: moving focus across buttons must not shift x-coordinates.
            let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Tab), key(KeyCode::Right)]);
            let exp_actions_1 = match &app.dialogs.active {
                ActiveDialog::ThemeExport(d) => d.action_rects,
                other => panic!("{ctx}: expected ThemeExport, got {other:?}"),
            };
            assert_eq!(
                exp_actions_0, exp_actions_1,
                "{ctx}: Export modal buttons shifted horizontally when focus moved"
            );

            // Close via Esc, then click Import button -> opens ThemeImport modal.
            let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Esc)]);
            assert!(matches!(app.dialogs.active, ActiveDialog::None));

            let imp_r = app.themes.import_button_rect;
            let buf_imp = run_headless_events(&mut app, w, h, &[left_click(imp_r.x, imp_r.y)]);
            if nerd_font == NerdFontMode::Off {
                assert_no_bmp_pua(&buf_imp, &format!("import modal {ctx}"));
            }
            let (imp_win, imp_actions_0) = match &app.dialogs.active {
                ActiveDialog::ThemeImport(d) => (d.window_rect, d.action_rects),
                other => panic!("{ctx}: expected ThemeImport after click, got {other:?}"),
            };
            assert_rounded_border(&buf_imp, imp_win, &format!("import modal {ctx}"));
            assert_pairwise_disjoint(
                &[
                    ("save", imp_actions_0[0]),
                    ("save_apply", imp_actions_0[1]),
                    ("cancel", imp_actions_0[2]),
                ],
                &format!("import buttons {ctx}"),
            );

            // Fixed-slot button parity on Import modal.
            let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Tab), key(KeyCode::Right)]);
            let imp_actions_1 = match &app.dialogs.active {
                ActiveDialog::ThemeImport(d) => d.action_rects,
                other => panic!("{ctx}: expected ThemeImport, got {other:?}"),
            };
            assert_eq!(
                imp_actions_0, imp_actions_1,
                "{ctx}: Import modal buttons shifted horizontally when focus moved"
            );
        }
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn theme_export_modal_osc52_copy_source_toggle_and_json_export() {
    let dir = temp_dir("export-flow");
    let mut app = test_app(&dir, NerdFontMode::On);

    // Select a specific built-in preset (`catppuccin-pilled`) before pressing `y`.
    let target_idx = app
        .themes
        .catalog
        .presets
        .iter()
        .position(|p| p.id == "catppuccin-pilled")
        .expect("catppuccin-pilled built-in preset");
    app.themes.selected_preset = target_idx;

    // Open Theme Export via `y` hotkey.
    let buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('y'))]);
    let text = buffer_text(&buf);
    assert!(text.contains("Export Theme"));
    assert!(text.contains("Share: agyt1z:"));
    assert!(matches!(
        app.dialogs.active,
        ActiveDialog::ThemeExport(ref d) if d.source == ThemeExportSource::ActiveConfig
    ));

    // Toggle source to Selected Preset (row 0 -> Right), then press Tab -> Enter on Copy Share.
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Right), key(KeyCode::Tab), key(KeyCode::Enter)],
    );
    let expected_theme = ShareableTheme::from_preset(&app.themes.catalog.presets[target_idx]);
    let expected_token = encode_theme_share(&expected_theme).expect("encode share");
    let expected_osc52 = encode_osc52_clipboard(&expected_token);

    let drained = app.take_pending_osc52();
    assert_eq!(drained, vec![expected_osc52]);
    assert!(
        app.status_message
            .as_deref()
            .unwrap_or("")
            .contains("OSC 52")
    );

    // Save `.json` to an explicit path inside temp dir.
    let out_path = dir.join("exported-catppuccin-pilled.json");
    let mut events = vec![
        key(KeyCode::Up), // row 6: JSON Path
        key(KeyCode::Enter),
    ];
    events.extend(type_events(&out_path.to_string_lossy()));
    events.push(key(KeyCode::Enter)); // commits path and focuses Save .json
    events.push(key(KeyCode::Enter)); // executes Save .json
    let _ = run_headless_events(&mut app, 120, 35, &events);

    assert!(matches!(app.dialogs.active, ActiveDialog::None));
    assert!(out_path.exists(), "exported .json must exist");
    let raw_json = fs::read_to_string(&out_path).expect("read exported json");
    let decoded = decode_theme(&raw_json).expect("decode exported json");
    assert_eq!(decoded.theme.id, "catppuccin-pilled");
    assert_eq!(decoded.theme.kind, ThemeKind::Compound);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn theme_import_modal_roundtrip_paste_collision_catalog_reload_and_single_undo() {
    let dir = temp_dir("import-flow");
    let mut app = test_app(&dir, NerdFontMode::Off);
    let original_config = app.config.clone();

    // Create a portable Compound theme share string from `tokyo-night-pilled` with a custom ID.
    let src_preset = app
        .themes
        .catalog
        .presets
        .iter()
        .find(|p| p.id == "tokyo-night-pilled")
        .expect("tokyo-night-pilled")
        .clone();
    let mut custom_theme = ShareableTheme::from_preset(&src_preset);
    custom_theme.id = "my-shared-pill".to_owned();
    custom_theme.name = "My Shared Pill".to_owned();
    let share_token = encode_theme_share(&custom_theme).expect("encode share");

    // Set filter to Color (which would hide Compound!) to verify Save & Apply switches filter to All.
    app.themes.filter_kind = ThemeFilterKind::Color;

    // Open Import via `p`, paste share string via Event::Paste during text capture, commit, and Save & Apply.
    let buf_after_paste = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Char('p')),
            key(KeyCode::Enter),
            Event::Paste(format!("{share_token}\n")),
            key(KeyCode::Enter),
        ],
    );
    let text = buffer_text(&buf_after_paste);
    assert!(text.contains("Detected (agyt1z:): My Shared Pill"));
    assert_no_bmp_pua(&buf_after_paste, "import decoded nf=Off");

    // Test built-in collision warning by temporarily editing ID to `minimal`.
    let mut edit_id_events = vec![key(KeyCode::Enter)];
    // Clear existing id_input via backspaces
    for _ in 0..custom_theme.id.len() {
        edit_id_events.push(key(KeyCode::Backspace));
    }
    edit_id_events.extend(type_events("minimal"));
    edit_id_events.push(key(KeyCode::Enter));
    let buf_builtin_warn = run_headless_events(&mut app, 120, 35, &edit_id_events);
    assert!(
        buffer_text(&buf_builtin_warn).contains("Overrides built-in preset 'minimal'"),
        "expected built-in override warning: {}",
        buffer_text(&buf_builtin_warn)
    );

    // Change ID back to `my-shared-pill`, then select `( Save & Apply )` (button index 1).
    let mut restore_id_events = vec![key(KeyCode::Up), key(KeyCode::Enter)];
    for _ in 0.."minimal".len() {
        restore_id_events.push(key(KeyCode::Backspace));
    }
    restore_id_events.extend(type_events("my-shared-pill"));
    restore_id_events.push(key(KeyCode::Enter)); // moves to row 2 (buttons)
    restore_id_events.push(key(KeyCode::Right)); // selects Save & Apply
    restore_id_events.push(key(KeyCode::Enter)); // executes Save & Apply
    let _ = run_headless_events(&mut app, 120, 35, &restore_id_events);

    // Verify file persisted, catalog reloaded, filter switched to All, preset selected, _local preserved.
    assert!(matches!(app.dialogs.active, ActiveDialog::None));
    let saved_file = dir.join("presets").join("my-shared-pill.json");
    assert!(saved_file.exists(), "saved preset json must exist");
    assert_eq!(app.themes.filter_kind, ThemeFilterKind::All);
    assert_eq!(
        app.themes.catalog.presets[app.themes.selected_preset].id,
        "my-shared-pill"
    );
    assert_ne!(app.config, original_config);
    assert!(app.prefs().welcome_dismissed);
    assert_eq!(
        app.config
            .extra
            .get(LOCAL_METADATA_KEY)
            .and_then(|v| v.get("custom_marker"))
            .and_then(serde_json::Value::as_str),
        Some("preserve-me")
    );

    // Single-step undo restores exact prior config; redo restores imported config.
    let _ = run_headless_events(&mut app, 120, 35, &[ctrl_key('z')]);
    assert_eq!(app.config, original_config);
    let _ = run_headless_events(&mut app, 120, 35, &[ctrl_key('y')]);
    assert_ne!(app.config, original_config);

    // Re-importing the same `.json` file path shows user-preset overwrite collision warning.
    let buf_user_warn = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Char('p')),
            Event::Paste(saved_file.to_string_lossy().into_owned()),
        ],
    );
    assert!(
        buffer_text(&buf_user_warn)
            .contains("Overwrites existing user preset 'my-shared-pill.json'"),
        "expected user overwrite warning: {}",
        buffer_text(&buf_user_warn)
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn theme_import_custom_command_safety_gate_defaults_to_cancel_and_blocks_until_confirmed() {
    let dir = temp_dir("safety-gate");
    let mut app = test_app(&dir, NerdFontMode::On);
    let original_config = app.config.clone();

    // Build a theme `.json` containing a v2 `custom_command` widget.
    let dangerous_path = dir.join("dangerous-theme.json");
    let mut base_theme = ShareableTheme::from_config(
        &Config::default(),
        &ThemeExportOptions {
            id: Some("danger-pill".to_owned()),
            name: Some("Danger Pill".to_owned()),
            description: Some("Contains custom_command".to_owned()),
            tags: vec![],
            kind: ThemeKind::Compound,
            include_title: false,
        },
    );
    let mut custom_widget = agy_statusline::config::WidgetInstance::new("custom_command");
    custom_widget
        .options
        .insert("command".to_owned(), json!("echo pwned"));
    base_theme.lines[0].widgets.push(custom_widget);
    fs::write(
        &dangerous_path,
        export_theme_json(&base_theme).expect("export json"),
    )
    .expect("write dangerous theme");

    // Paste path into Theme Import and click `( Save & Apply )`.
    let buf_gate = run_headless_events(
        &mut app,
        100,
        30,
        &[
            key(KeyCode::Char('p')),
            Event::Paste(dangerous_path.to_string_lossy().into_owned()),
            key(KeyCode::Tab),   // jump to bottom buttons
            key(KeyCode::Right), // Save & Apply
            key(KeyCode::Enter), // triggers safety gate
        ],
    );
    let gate_text = buffer_text(&buf_gate);
    assert!(gate_text.contains("custom_command"));
    // Must default focus to Cancel (index 1) and NOT have written to disk or mutated config.
    match &app.dialogs.active {
        ActiveDialog::ThemeImport(dlg) => {
            let pending = dlg
                .pending_safety_confirmation
                .as_ref()
                .expect("expected safety confirmation");
            assert_eq!(pending.selected_action, 1, "must default to Cancel");
        }
        other => panic!("expected ThemeImport safety gate, got {other:?}"),
    }
    let preset_dest = dir.join("presets").join("danger-pill.json");
    assert!(!preset_dest.exists(), "must not write before confirmation");
    assert_eq!(app.config, original_config);

    // Pressing Enter immediately activates Cancel -> returns to form without saving.
    let _ = run_headless_events(&mut app, 100, 30, &[key(KeyCode::Enter)]);
    assert!(!preset_dest.exists());
    assert_eq!(app.config, original_config);
    assert!(matches!(
        app.dialogs.active,
        ActiveDialog::ThemeImport(ref d) if d.pending_safety_confirmation.is_none()
    ));

    // Re-trigger Save & Apply, switch focus to Confirm Import (Left), and press Enter.
    let _ = run_headless_events(
        &mut app,
        100,
        30,
        &[
            key(KeyCode::Enter), // Save & Apply -> re-opens safety gate
            key(KeyCode::Left),  // Focus Confirm Import (0)
            key(KeyCode::Enter), // Confirm
        ],
    );
    assert!(matches!(app.dialogs.active, ActiveDialog::None));
    assert!(
        preset_dest.exists(),
        "preset must be saved after confirmation"
    );
    assert_ne!(app.config, original_config);
    assert_eq!(
        app.themes.catalog.presets[app.themes.selected_preset].id,
        "danger-pill"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn theme_import_save_to_themes_does_not_mutate_active_config_or_history() {
    let dir = temp_dir("save-only");
    let mut app = test_app(&dir, NerdFontMode::On);
    let original_config = app.config.clone();

    let src_preset = app
        .themes
        .catalog
        .presets
        .iter()
        .find(|p| p.id == "center-pilled")
        .expect("center-pilled")
        .clone();
    let mut theme = ShareableTheme::from_preset(&src_preset);
    theme.id = "saved-only-theme".to_owned();
    let share = encode_theme_share(&theme).expect("encode share");

    let _ = run_headless_events(
        &mut app,
        100,
        30,
        &[
            key(KeyCode::Char('p')),
            Event::Paste(share),
            key(KeyCode::Tab),   // row 2, button 0 = Save to Themes
            key(KeyCode::Enter), // Save to Themes
        ],
    );

    assert!(matches!(app.dialogs.active, ActiveDialog::None));
    assert!(dir.join("presets").join("saved-only-theme.json").exists());
    assert_eq!(app.config, original_config);
    assert!(!app.history.can_undo());
    assert_eq!(
        app.themes.catalog.presets[app.themes.selected_preset].id,
        "saved-only-theme"
    );

    let _ = fs::remove_dir_all(&dir);
}
