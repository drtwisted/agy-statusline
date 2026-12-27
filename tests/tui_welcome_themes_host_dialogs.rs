mod harness;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::cli::CliEnv;
use agy_statusline::config::{
    BasicColor, ColorSpec, Config, ConfigStatus, LOCAL_METADATA_KEY, NerdFontMode, SaveOptions,
    ThemeKind, load_config, palette_kanagawa_wave, save_config,
};
use agy_statusline::host::displaced_hooks_sidecar_path;
use agy_statusline::render::ResolvedColorLevel;
use agy_statusline::tui::dialogs::{execute_import_export, open_import_export_dialog};
use agy_statusline::tui::host_tab::{HostTabRow, build_host_tab_rows};
use agy_statusline::tui::welcome::{WelcomeRow, build_welcome_rows};
use agy_statusline::tui::{
    ActiveDialog, CorruptOverwriteDialog, ThemeApplyMode, ThemeFilterKind, TransferDialogMode,
    TuiIcons, WorkbenchApp, WorkbenchPrefs, WorkbenchTab, color_spec_to_ratatui,
    render_workbench_frame, run_headless_events,
};
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use serde_json::{Value, json};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

fn unique_temp_dir(label: &str) -> PathBuf {
    let id = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "agy-statusline-tui-p4-{label}-{}-{id}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn isolated_env(home_dir: &Path) -> CliEnv {
    let exe_name = if cfg!(windows) {
        "agy-statusline.exe"
    } else {
        "agy-statusline"
    };
    CliEnv::default()
        .with_var("HOME", home_dir.to_string_lossy().as_ref())
        .with_var("USERPROFILE", home_dir.to_string_lossy().as_ref())
        .with_var("COLORTERM", "truecolor")
        .with_var("TERM", "xterm-256color")
        .with_var("PATH", "")
        .with_current_exe(home_dir.join("bin").join(exe_name))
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

fn click_rect_center(rect: ratatui::layout::Rect) -> Event {
    mouse(
        MouseEventKind::Down(MouseButton::Left),
        rect.x + rect.width / 2,
        rect.y + rect.height / 2,
    )
}

#[test]
fn welcome_startup_live_preview_hooks_and_suppression_across_relaunch() {
    let dir = unique_temp_dir("welcome-startup");
    let cfg_path = dir
        .join(".config")
        .join("agy-statusline")
        .join("settings.json");
    let env = isolated_env(&dir);

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(app.welcome.open);
    assert!(!app.welcome.dont_show_again);

    let initial_buf = run_headless_events(&mut app, 120, 35, &[]);
    let initial_text = harness::buffer_text(&initial_buf);
    assert!(initial_text.contains("Welcome to agy-statusline Live Workbench"));
    assert!(initial_text.contains("Starter Preset"));
    assert!(!initial_text.contains("Starter Preset:"));
    assert!(
        initial_text.contains("Don't show again")
            && initial_text.contains("(\u{25cb}\u{2500}) Off")
    );
    assert!(initial_text.contains('╭') && initial_text.contains('╯'));
    assert!(initial_text.contains("flaky"));
    assert!(initial_text.contains("tmux"));
    assert!(initial_text.contains("SSH"));
    assert!(initial_text.contains("Install agy statusLine hook"));
    assert!(initial_text.contains("Install agy title hook"));
    // Main chrome must NOT repeat a redundant Welcome launcher.
    assert!(!initial_text.contains("[Welcome]"));

    // Toggle statusLine hook directly from Welcome.
    let rows = build_welcome_rows();
    let sl_hook_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::HookStatusLine))
        .unwrap();
    let sl_rect = app
        .welcome
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == sl_hook_idx)
        .expect("statusLine hook row rect")
        .1;
    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(sl_rect)]);
    assert_eq!(app.welcome.status_line_hook_installed, Some(true));
    let host_settings_path = dir
        .join(".gemini")
        .join("antigravity-cli")
        .join("settings.json");
    assert!(host_settings_path.exists());

    // Select starter preset "Compact" (index 3: 0=Keep Current, 1=Default, 2=Minimal, 3=Compact).
    let preset_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StarterPreset))
        .unwrap();
    app.welcome.selected_row = preset_idx;
    let original_cfg = app.config.clone();
    let preview_buf = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Right),
            key(KeyCode::Right),
            key(KeyCode::Right),
        ],
    );
    assert!(app.welcome.staged_preview.is_some());
    assert_eq!(app.config, original_cfg);
    assert!(harness::buffer_text(&preview_buf).contains(" PREVIEW:"));

    // Navigate to "Don't show again", check it, then move to [Start Editing] and press Enter.
    let dismiss_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::DontShowAgain))
        .unwrap();
    let dismiss_rect = app
        .welcome
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == dismiss_idx)
        .unwrap()
        .1;
    let start_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StartEditing))
        .unwrap();
    let start_rect = app
        .welcome
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == start_idx)
        .unwrap()
        .1;

    let after_dismiss_buf = run_headless_events(
        &mut app,
        120,
        35,
        &[
            click_rect_center(dismiss_rect),
            click_rect_center(start_rect),
        ],
    );
    assert!(!app.welcome.open);
    assert!(!harness::buffer_text(&after_dismiss_buf).contains("[Welcome]"));
    assert!(app.prefs().welcome_dismissed);
    assert!(app.is_dirty());

    // Undo starter preset keeps `_local.workbench` intact.
    let _ = run_headless_events(&mut app, 120, 35, &[ctrl_key('z')]);
    assert_eq!(app.config.lines, original_cfg.lines);
    assert!(app.prefs().welcome_dismissed);

    // Relaunching from the same config path skips Welcome because welcome_dismissed persisted.
    let mut relaunched = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!relaunched.welcome.open);

    // Re-enabling Welcome via Settings (',') and saving restores Welcome on the next launch.
    let _ = run_headless_events(
        &mut relaunched,
        120,
        35,
        &[
            key(KeyCode::Char(',')),
            key(KeyCode::Char(' ')), // PrefWelcomeDismissed -> false
            key(KeyCode::Esc),
            ctrl_key('s'),
        ],
    );
    assert!(!relaunched.prefs().welcome_dismissed);
    let reopened = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(reopened.welcome.open);
    assert!(!reopened.welcome.dont_show_again);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn themes_tab_live_previews_hovers_auto_reverts_and_applies_with_diagnostics() {
    let dir = unique_temp_dir("themes");
    let cfg_dir = dir.join(".config").join("agy-statusline");
    let cfg_path = cfg_dir.join("settings.json");
    let presets_dir = cfg_dir.join("presets");
    fs::create_dir_all(&presets_dir).unwrap();

    // Write one malformed preset and one valid user preset.
    fs::write(presets_dir.join("broken.json"), "{not valid json").unwrap();
    fs::write(
        presets_dir.join("ocean.json"),
        serde_json::to_string_pretty(&json!({
            "id": "ocean",
            "name": "Ocean",
            "description": "Custom ocean theme",
            "tags": ["custom"],
            "lines": [{ "widgets": [{ "type": "agent_state" }, { "type": "model" }] }],
            "title": {
                "widgets": [{ "type": "agent_state" }, { "type": "model" }],
                "separator": " :: ",
                "max_length": 60
            },
            "visual_globals": {
                "default_padding": { "left": 1, "right": 1 },
                "default_separator": " ~ ",
                "inherit_colors": false,
                "global_bold": true,
                "minimalist": false
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let mut cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).unwrap();

    let env = isolated_env(&dir);
    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!app.welcome.open);
    let original = app.config.clone();

    // Open Themes via F4 -> shows presets and non-fatal PresetDiagnostic warning.
    let f4_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(4))]);
    let f4_text = harness::buffer_text(&f4_buf);
    assert_eq!(app.active_tab, WorkbenchTab::Themes);
    assert!(f4_text.contains(" PREVIEW:"));
    assert!(f4_text.contains("Ocean"));
    assert!(f4_text.contains("broken.json"));
    assert_eq!(app.config, original);
    assert!(!app.is_dirty());

    // Hover over the "Ocean" user preset row -> live previews Ocean without mutating config.
    let ocean_idx = app
        .themes
        .catalog
        .presets
        .iter()
        .position(|p| p.id == "ocean")
        .expect("ocean preset");
    if !app
        .themes
        .preset_rects
        .iter()
        .any(|(idx, _)| *idx == ocean_idx)
    {
        let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::End)]);
    }
    let ocean_rect = app
        .themes
        .preset_rects
        .iter()
        .find(|(idx, _)| *idx == ocean_idx)
        .expect("ocean rect")
        .1;
    let hover_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(MouseEventKind::Moved, ocean_rect.x + 2, ocean_rect.y)],
    );
    assert!(harness::buffer_text(&hover_buf).contains(" PREVIEW: Ocean "));
    assert_eq!(app.config, original);
    assert!(!app.is_dirty());

    // Switch away with Tab -> auto-reverts immediately.
    let left_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Tab)]);
    assert_ne!(app.active_tab, WorkbenchTab::Themes);
    assert!(app.themes.staged_preview.is_none());
    assert!(!harness::buffer_text(&left_buf).contains(" PREVIEW:"));
    assert_eq!(app.effective_preview_config(), &original);

    // Return via F4, select Ocean and `Lines + Title` scope, then Apply with Enter.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(4))]);
    if !app
        .themes
        .preset_rects
        .iter()
        .any(|(idx, _)| *idx == ocean_idx)
    {
        let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::End)]);
    }
    let scope_rect = app
        .themes
        .scope_rects
        .iter()
        .find(|(m, _)| *m == ThemeApplyMode::LinesAndTitle)
        .unwrap()
        .1;
    let ocean_rect2 = app
        .themes
        .preset_rects
        .iter()
        .find(|(idx, _)| *idx == ocean_idx)
        .unwrap()
        .1;
    let applied_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            click_rect_center(scope_rect),
            click_rect_center(ocean_rect2),
            key(KeyCode::Enter),
        ],
    );
    assert!(!harness::buffer_text(&applied_buf).contains(" PREVIEW:"));
    assert!(app.prefs().welcome_dismissed);
    assert_eq!(app.config.title.separator.as_deref(), Some(" :: "));
    assert_ne!(app.config.lines, original.lines);

    // Ctrl+Z undoes theme apply cleanly.
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(app.config, original);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn host_tab_manages_hooks_options_external_conflict_restore_and_diagnostics() {
    let dir = unique_temp_dir("host-tab");
    let cfg_dir = dir.join(".config").join("agy-statusline");
    let cfg_path = cfg_dir.join("settings.json");
    let host_dir = dir.join(".gemini").join("antigravity-cli");
    let host_settings_path = host_dir.join("settings.json");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&host_dir).unwrap();

    let mut cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).unwrap();

    // Seed external third-party statusLine hook in host settings.json.
    let external_block = json!({
        "type": "command",
        "command": "external-bar --fast"
    });
    fs::write(
        &host_settings_path,
        serde_json::to_string_pretty(&json!({ "statusLine": external_block })).unwrap(),
    )
    .unwrap();

    let env = isolated_env(&dir);
    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    let host_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(7))]);
    let host_text = harness::buffer_text(&host_buf);
    assert_eq!(app.active_tab, WorkbenchTab::Host);
    assert!(host_text.contains("external-bar --fast"));
    assert!(host_text.contains("Doctor"));

    let rows = build_host_tab_rows(&app);
    // Initial focus on [Host: agy] must land directly on the first interactive row (StatusLineInstall).
    assert_eq!(
        rows.get(app.host_tab.selected_row),
        Some(&HostTabRow::StatusLineInstall)
    );
    let find_row_rect = |app: &WorkbenchApp, target: HostTabRow| {
        let idx = rows.iter().position(|r| *r == target).unwrap();
        app.host_tab
            .row_rects
            .iter()
            .find(|(i, _)| *i == idx)
            .expect("host row rect")
            .1
    };

    // Pressing Enter immediately (without pressing j first) activates StatusLineInstall -> External Hook Conflict modal.
    let conflict_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert!(matches!(
        app.dialogs.active,
        ActiveDialog::HostForceOverwrite(_)
    ));
    assert!(harness::buffer_text(&conflict_buf).contains("External Hook Conflict"));
    let disk_before: Value =
        serde_json::from_str(&fs::read_to_string(&host_settings_path).unwrap()).unwrap();
    assert_eq!(disk_before["statusLine"], external_block);

    // Confirm Force Overwrite via Left + Enter (selected_action 1 -> 0).
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[key(KeyCode::Left), key(KeyCode::Enter)],
    );
    assert!(!app.dialogs.is_open());
    assert!(displaced_hooks_sidecar_path(&cfg_dir).exists());

    // Adjust padding and toggle stack_with_default, and install title hook too.
    let pad_rect = find_row_rect(&app, HostTabRow::StatusLinePadding);
    let stack_rect = find_row_rect(&app, HostTabRow::StatusLineStackWithDefault);
    let title_install_rect = find_row_rect(&app, HostTabRow::TitleInstall);
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            // Right half of padding row increments padding by +1 twice.
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                pad_rect.right().saturating_sub(1),
                pad_rect.y,
            ),
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                pad_rect.right().saturating_sub(1),
                pad_rect.y,
            ),
            click_rect_center(stack_rect),
            click_rect_center(title_install_rect),
        ],
    );

    let disk_installed: Value =
        serde_json::from_str(&fs::read_to_string(&host_settings_path).unwrap()).unwrap();
    assert_eq!(disk_installed["statusLine"]["padding"], json!(2));
    assert_eq!(
        disk_installed["statusLine"]["stack_with_default"],
        json!(true)
    );
    assert!(
        disk_installed["title"]["command"]
            .as_str()
            .unwrap()
            .contains("--title")
    );

    // Uninstall & Restore Previous restores exact external statusLine block.
    let restore_rect = find_row_rect(&app, HostTabRow::StatusLineRestorePrevious);
    let _ = run_headless_events(&mut app, 160, 45, &[click_rect_center(restore_rect)]);
    let disk_restored: Value =
        serde_json::from_str(&fs::read_to_string(&host_settings_path).unwrap()).unwrap();
    assert_eq!(disk_restored["statusLine"], external_block);

    // Plain uninstall (without restore_previous) on title hook removes title cleanly from settings.json.
    let title_uninstall_rect = find_row_rect(&app, HostTabRow::TitleUninstall);
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[click_rect_center(title_uninstall_rect)],
    );
    let disk_after_title_uninstall: Value =
        serde_json::from_str(&fs::read_to_string(&host_settings_path).unwrap()).unwrap();
    assert!(disk_after_title_uninstall.get("title").is_none());
    assert_eq!(disk_after_title_uninstall["statusLine"], external_block);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn host_tab_surfaces_stale_hook_warning_and_repoints_to_current_exe_on_activate() {
    let dir = unique_temp_dir("host-stale-repoint");
    let cfg_dir = dir.join(".config").join("agy-statusline");
    let cfg_path = cfg_dir.join("settings.json");
    let host_dir = dir.join(".gemini").join("antigravity-cli");
    let host_settings_path = host_dir.join("settings.json");
    let old_dir = dir.join("old_bin");
    let new_dir = dir.join("new_bin");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&host_dir).unwrap();
    fs::create_dir_all(&old_dir).unwrap();
    fs::create_dir_all(&new_dir).unwrap();

    let binary_name = if cfg!(windows) {
        "agy-statusline.exe"
    } else {
        "agy-statusline"
    };
    let old_bin = old_dir.join(binary_name);
    let new_bin = new_dir.join(binary_name);
    fs::write(&old_bin, b"#!/bin/sh\n").unwrap();
    fs::write(&new_bin, b"#!/bin/sh\n# active build\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&old_bin, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(&new_bin, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let mut cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).unwrap();

    fs::write(
        &host_settings_path,
        serde_json::to_string_pretty(&json!({
            "statusLine": {
                "type": "command",
                "command": "agy-statusline",
                "enabled": true
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let env = CliEnv::default()
        .with_var("HOME", dir.to_string_lossy().as_ref())
        .with_var("USERPROFILE", dir.to_string_lossy().as_ref())
        .with_var("COLORTERM", "truecolor")
        .with_var("TERM", "xterm-256color")
        .with_var("PATH", old_dir.to_string_lossy().as_ref())
        .with_current_exe(new_bin.clone());

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    let stale_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(7))]);
    let stale_text = harness::buffer_text(&stale_buf);
    assert!(stale_text.contains("hook.command_stale"));
    assert!(stale_text.contains("Point statusLine Hook to Current Binary"));
    assert!(!stale_text.contains("( Point statusLine Hook to Current Binary )"));
    let details_rect = app
        .last_layout
        .as_ref()
        .and_then(|l| l.inspector_pane)
        .expect("host details pane rect");
    let mut unwrapped_details = String::new();
    for y in details_rect.top().saturating_add(1)..details_rect.bottom().saturating_sub(1) {
        let mut line = String::new();
        for x in details_rect.left().saturating_add(1)..details_rect.right().saturating_sub(1) {
            line.push_str(stale_buf[(x, y)].symbol());
        }
        unwrapped_details.push_str(line.trim_end());
    }
    assert!(unwrapped_details.contains(&new_bin.display().to_string()));

    // First interactive row is StatusLineInstall -> Enter repoints statusLine to `new_bin` absolute path.
    let refreshed_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    let refreshed_text = harness::buffer_text(&refreshed_buf);
    assert!(!refreshed_text.contains("hook.command_stale"));
    assert!(refreshed_text.contains("\u{2713} Install / Update statusLine Hook"));

    let disk: Value =
        serde_json::from_str(&fs::read_to_string(&host_settings_path).unwrap()).unwrap();
    assert!(
        disk["statusLine"]["command"]
            .as_str()
            .unwrap()
            .contains(&new_bin.display().to_string())
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn import_export_v2_safety_confirmation_f8_recovery_quit_guard_and_help() {
    let dir = unique_temp_dir("dialogs");
    let cfg_path = dir.join("settings.json");
    let export_path = dir.join("portable.json");
    let import_v2_path = dir.join("import_v2.json");

    let mut cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).unwrap();

    let env = isolated_env(&dir);
    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);

    // 1. Export portable JSON via 'E' modal.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('E'))]);
    assert!(matches!(
        app.dialogs.active,
        ActiveDialog::ImportExport(ref d) if d.mode == TransferDialogMode::Export
    ));
    let mut events = vec![key(KeyCode::Enter)]; // enter DialogPath capture
    for ch in export_path.display().to_string().chars() {
        events.push(key(KeyCode::Char(ch)));
    }
    events.push(key(KeyCode::Enter)); // commit path & advance to [Export]
    events.push(key(KeyCode::Enter)); // execute export
    let _ = run_headless_events(&mut app, 120, 35, &events);
    assert!(!app.dialogs.is_open());

    let exported_str = fs::read_to_string(&export_path).unwrap();
    let exported_val: Value = serde_json::from_str(&exported_str).unwrap();
    assert_eq!(exported_val["schemaVersion"], json!(1));
    assert!(exported_val.get(LOCAL_METADATA_KEY).is_none());

    // 2. Import payload with v2 custom_command -> refuses to mutate until safety list confirmed.
    fs::write(
        &import_v2_path,
        serde_json::to_string_pretty(&json!({
            "schemaVersion": 1,
            "lines": [{
                "widgets": [{
                    "type": "custom_command",
                    "options": { "command": "rm -rf /tmp/never" }
                }]
            }],
            "custom_commands": { "foo": { "command": "echo hi" } }
        }))
        .unwrap(),
    )
    .unwrap();

    let original_before_import = app.config.clone();
    open_import_export_dialog(&mut app, TransferDialogMode::Import);
    if let ActiveDialog::ImportExport(ref mut d) = app.dialogs.active {
        d.path_input = import_v2_path.display().to_string();
    }
    assert!(!execute_import_export(&mut app));
    let safety_buf = run_headless_events(&mut app, 120, 35, &[]);
    let safety_text = harness::buffer_text(&safety_buf);
    assert!(safety_text.contains("Import Safety Confirmation"));
    assert!(safety_text.contains("lines[0].widgets[0]"));
    assert!(safety_text.contains("custom_commands"));
    assert_eq!(app.config, original_before_import);

    // Cancel safety prompt -> config remains unchanged; re-run & confirm -> applies onto undo stack.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Esc), key(KeyCode::Esc)]);
    assert_eq!(app.config, original_before_import);

    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('I'))]);
    let mut imp_events = vec![key(KeyCode::Enter)];
    for ch in import_v2_path.display().to_string().chars() {
        imp_events.push(key(KeyCode::Char(ch)));
    }
    imp_events.push(key(KeyCode::Enter));
    imp_events.push(key(KeyCode::Enter));
    let _ = run_headless_events(&mut app, 120, 35, &imp_events);
    assert!(matches!(app.dialogs.active, ActiveDialog::ImportExport(_)));
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Left), key(KeyCode::Enter)],
    );
    assert!(!app.dialogs.is_open());
    assert_eq!(app.config.lines[0].widgets[0].widget_type, "custom_command");
    assert!(app.is_dirty());

    // 3. Help overlay ('?') documents mouse & keyboard controls and closes on '?'.
    let help_buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('?'))]);
    let help_text = harness::buffer_text(&help_buf);
    assert!(help_text.contains("Workbench Help"));
    assert!(help_text.contains("Mouse Controls"));
    assert!(help_text.contains("hjkl"));
    assert!(help_text.contains("1-4"));
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('?'))]);
    assert!(!app.dialogs.is_open());

    // 4. Dirty Quit Guard: Cancel stays open, Save & Quit saves and exits.
    let quit_buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('q'))]);
    assert!(!app.should_quit);
    let quit_text = harness::buffer_text(&quit_buf);
    assert!(quit_text.contains("Save & Quit") && !quit_text.contains("( Save & Quit )"));
    assert!(quit_text.contains("( Discard & Quit )"));
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Esc)]);
    assert!(!app.should_quit);
    assert!(!app.dialogs.is_open());

    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Char('q')), key(KeyCode::Char('s'))],
    );
    assert!(app.should_quit);
    assert!(!app.is_dirty());
    assert_eq!(load_config(&cfg_path).status, ConfigStatus::Healthy);

    // 5. Degraded F8 recovery flow: Cancel keeps corrupt file, Export Copy opens Export,
    //    Backup & Save writes .corrupt.<ts>.bak and saves cleanly.
    let bad_path = dir.join("bad_settings.json");
    let raw_bad = "{corrupt json";
    fs::write(&bad_path, raw_bad).unwrap();
    let mut degraded_app = WorkbenchApp::from_env(Some(&bad_path), &env);
    assert!(!degraded_app.welcome.open);
    assert!(degraded_app.config_status.is_degraded());

    // Ctrl+S opens F8 modal without modifying corrupt file.
    let f8_buf = run_headless_events(&mut degraded_app, 120, 35, &[ctrl_key('s')]);
    let f8_text = harness::buffer_text(&f8_buf);
    assert!(f8_text.contains("Backup to .corrupt.*.bak & Save"));
    assert!(f8_text.contains("Export Copy Instead"));
    assert_eq!(fs::read_to_string(&bad_path).unwrap(), raw_bad);

    // Cancel keeps corrupt file & banner visible.
    let cancel_buf = run_headless_events(&mut degraded_app, 120, 35, &[key(KeyCode::Esc)]);
    assert!(harness::buffer_text(&cancel_buf).contains("F8 RECOVERY"));
    assert_eq!(fs::read_to_string(&bad_path).unwrap(), raw_bad);

    // F8 -> [Export Copy Instead] opens Export modal.
    let _ = run_headless_events(
        &mut degraded_app,
        120,
        35,
        &[key(KeyCode::F(8)), key(KeyCode::Right), key(KeyCode::Enter)],
    );
    assert!(matches!(
        degraded_app.dialogs.active,
        ActiveDialog::ImportExport(ref d) if d.mode == TransferDialogMode::Export
    ));
    let _ = run_headless_events(&mut degraded_app, 120, 35, &[key(KeyCode::Esc)]);

    // Dirty Quit Guard -> [Save & Quit] chains into CorruptOverwrite(quit_after_save: true),
    // and confirming Backup & Save creates .corrupt.*.bak, saves healthy config, and quits!
    let _ = run_headless_events(
        &mut degraded_app,
        120,
        35,
        &[
            key(KeyCode::Char('+')),
            key(KeyCode::Char('q')),
            key(KeyCode::Char('s')),
        ],
    );
    assert!(matches!(
        degraded_app.dialogs.active,
        ActiveDialog::CorruptOverwrite(CorruptOverwriteDialog {
            quit_after_save: true,
            ..
        })
    ));
    let _ = run_headless_events(&mut degraded_app, 120, 35, &[key(KeyCode::Enter)]);
    assert!(degraded_app.should_quit);
    assert!(!degraded_app.config_status.is_degraded());
    assert_eq!(load_config(&bad_path).status, ConfigStatus::Healthy);
    assert!(
        fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains(".corrupt."))
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn import_merge_mode_preserves_fields_requires_v2_confirmation_and_discard_quit_leaves_disk_untouched()
 {
    let dir = unique_temp_dir("merge-and-discard");
    let cfg_path = dir.join("settings.json");
    let merge_patch_path = dir.join("merge_patch.json");

    let mut cfg = Config::default();
    cfg.globals.minimalist = true;
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).unwrap();
    let initial_disk_bytes = fs::read(&cfg_path).unwrap();

    // Partial RFC 7396 merge patch including a v2 custom_command widget.
    fs::write(
        &merge_patch_path,
        serde_json::to_string_pretty(&json!({
            "schemaVersion": 1,
            "globals": { "global_bold": true },
            "title": {
                "widgets": [{
                    "type": "custom_command",
                    "options": { "command": "echo merge-probe" }
                }],
                "separator": " :: "
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let env = isolated_env(&dir);
    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    let original = app.config.clone();

    // Open Import modal ('I'), switch strategy to Merge (row 2 -> Up -> Right), enter path, run Import.
    let mut events = vec![
        key(KeyCode::Char('I')),
        key(KeyCode::Up),    // selected_row: 2 -> 1 (Import Mode)
        key(KeyCode::Right), // Replace -> Merge
        key(KeyCode::Down),  // selected_row: 1 -> 2 (File Path)
        key(KeyCode::Enter), // enter DialogPath capture
    ];
    for ch in merge_patch_path.display().to_string().chars() {
        events.push(key(KeyCode::Char(ch)));
    }
    events.push(key(KeyCode::Enter)); // commit path & advance to [Import]
    events.push(key(KeyCode::Enter)); // execute import

    let safety_buf = run_headless_events(&mut app, 120, 35, &events);
    let safety_text = harness::buffer_text(&safety_buf);
    assert!(safety_text.contains("Import Safety Confirmation"));
    assert!(safety_text.contains("title.widgets[0]"));
    assert_eq!(app.config, original);

    // Explicitly confirm Merge import -> merges globals/title while preserving lines, minimalist, and _local.
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Left), key(KeyCode::Enter)],
    );
    assert!(!app.dialogs.is_open());
    assert!(app.config.globals.global_bold);
    assert!(app.config.globals.minimalist);
    assert_eq!(app.config.title.separator.as_deref(), Some(" :: "));
    assert_eq!(app.config.title.widgets[0].widget_type, "custom_command");
    assert_eq!(app.config.lines, original.lines);
    assert!(app.prefs().welcome_dismissed);
    assert!(app.is_dirty());

    // Ctrl+Z undoes the Merge import back to original, then make a dirty edit and [Discard & Quit].
    let _ = run_headless_events(&mut app, 120, 35, &[ctrl_key('z'), key(KeyCode::Char('+'))]);
    assert!(app.is_dirty());

    // Press 'q' to open Quit Guard, then click [Discard & Quit] (action_rects[1]).
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('q'))]);
    let discard_rect = match app.dialogs.active {
        ActiveDialog::QuitGuard(ref dlg) => dlg.action_rects[1],
        ref other => panic!("expected QuitGuard, got {other:?}"),
    };
    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(discard_rect)]);
    assert!(app.should_quit);
    assert_eq!(fs::read(&cfg_path).unwrap(), initial_disk_bytes);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn responsive_viewports_render_all_tabs_and_modals_without_panics() {
    let dir = unique_temp_dir("responsive");
    let cfg_path = dir.join("settings.json");
    let env = isolated_env(&dir);

    let viewports = [(160, 45), (120, 35), (80, 24), (60, 20), (40, 12), (36, 10)];

    for &(w, h) in &viewports {
        let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);

        // Welcome open
        let mut terminal = harness::create_test_terminal(w, h);
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw welcome");

        // Dismiss Welcome, render Themes, Host, Help, ImportExport, QuitGuard
        app.welcome.open = false;
        app.set_tab(WorkbenchTab::Themes);
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw themes");

        app.set_tab(WorkbenchTab::Host);
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw host");

        let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Char('?'))]);
        let _ = run_headless_events(
            &mut app,
            w,
            h,
            &[key(KeyCode::Esc), key(KeyCode::Char('E'))],
        );
        let _ = run_headless_events(
            &mut app,
            w,
            h,
            &[
                key(KeyCode::Esc),
                key(KeyCode::Char('+')),
                key(KeyCode::Char('q')),
            ],
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn welcome_nerd_font_selector_updates_chrome_staged_preview_and_host_badges() {
    let dir = unique_temp_dir("welcome-nf");
    let cfg_path = dir
        .join(".config")
        .join("agy-statusline")
        .join("settings.json");
    let env = isolated_env(&dir);
    let nf_icons = TuiIcons::for_nerd_font(true);

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(app.welcome.open);

    // Default RenderOptions + Auto renders UTF-8 rounded controls (no Nerd Font glyphs) in Welcome & top bar.
    let ascii_buf = run_headless_events(&mut app, 120, 35, &[]);
    let ascii_text = harness::buffer_text(&ascii_buf);
    assert!(ascii_text.contains("Nerd Font") && ascii_text.contains("\u{2039} Auto \u{203a}"));
    assert!(!ascii_text.contains("Nerd Font:"));
    assert!(!ascii_text.contains(nf_icons.tab_status_line));

    // Pick a StarterPreset first ("Default"), then click right half of WelcomeRow::NerdFont -> On.
    let rows = build_welcome_rows();
    let preset_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StarterPreset))
        .unwrap();
    let nf_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::NerdFont))
        .unwrap();
    let start_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StartEditing))
        .unwrap();

    app.welcome.selected_row = preset_idx;
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Right)]);
    assert!(app.welcome.staged_preview.is_some());

    let nf_rect = app
        .welcome
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == nf_idx)
        .expect("Welcome NerdFont rect")
        .1;
    let nf_buf = run_headless_events(
        &mut app,
        120,
        35,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            nf_rect.right().saturating_sub(2),
            nf_rect.y,
        )],
    );
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::On);
    assert_eq!(
        app.effective_preview_config().globals.nerd_font,
        NerdFontMode::On
    );
    assert!(app.resolved_nerd_font());
    let nf_text = harness::buffer_text(&nf_buf);
    assert!(nf_text.contains("Nerd Font") && nf_text.contains("\u{2039} On \u{203a}"));
    assert!(nf_text.contains(nf_icons.toggle_off));
    assert!(nf_text.contains(nf_icons.tab_status_line));

    // Dismiss Welcome via [Start Editing] -> NerdFontMode::On remains active.
    let start_rect = app
        .welcome
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == start_idx)
        .unwrap()
        .1;
    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(start_rect)]);
    assert!(!app.welcome.open);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::On);

    // Inspector color swatch dot & checkboxes render in Nerd Font mode when a color is set.
    app.config.lines[0].widgets[0].fg = Some(ColorSpec::Basic(BasicColor::Cyan));
    app.inspector.inspect_bar_widget(0, 0);
    let insp_buf = run_headless_events(&mut app, 160, 45, &[]);
    let insp_text = harness::buffer_text(&insp_buf);
    assert!(insp_text.contains(nf_icons.swatch_dot));
    assert!(insp_text.contains(nf_icons.search));

    // Verify [Themes] and [Host: agy] render Nerd Font icons without border drift.
    let themes_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(4))]);
    let themes_text = harness::buffer_text(&themes_buf);
    assert!(themes_text.contains(nf_icons.pointer));
    assert!(themes_text.contains(nf_icons.tab_themes));

    let host_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(7))]);
    let host_text = harness::buffer_text(&host_buf);
    assert!(host_text.contains(nf_icons.tab_host));
    assert!(host_text.contains(nf_icons.toggle_off));
    assert!(
        host_text.contains(nf_icons.status_ok)
            || host_text.contains(nf_icons.status_warn)
            || host_text.contains(nf_icons.status_error)
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn themes_kind_filtering_five_dot_swatches_bg_toggle_and_color_apply() {
    let dir = unique_temp_dir("themes-3kind");
    let cfg_path = dir
        .join(".config")
        .join("agy-statusline")
        .join("settings.json");
    let env = isolated_env(&dir);

    let mut cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).unwrap();

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    let original = app.config.clone();

    // Open [Themes] via F4 -> shows live soft-pill filter tabs & counts.
    let init_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(4))]);
    let init_text = harness::buffer_text(&init_buf);
    assert_eq!(app.themes.filter_kind, ThemeFilterKind::All);
    assert!(init_text.contains(" \u{25cf} All (31) "));
    assert!(init_text.contains(" Layout (7) "));
    assert!(init_text.contains(" Color (16) "));
    assert!(init_text.contains(" Compound (8) "));
    assert!(init_text.contains("BG: (\u{25cb}\u{2500}) Transparent"));

    // Verify `h`/`l`/`s` still cycle apply scope while `f`/`F` cycle kind filters.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('s'))]);
    assert_eq!(app.themes.apply_mode, ThemeApplyMode::LinesAndTitle);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('h'))]);
    assert_eq!(app.themes.apply_mode, ThemeApplyMode::LinesOnly);

    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('f'))]);
    assert_eq!(app.themes.filter_kind, ThemeFilterKind::Layout);
    assert!(
        app.themes
            .preset_rects
            .iter()
            .all(|(idx, _)| app.themes.catalog.presets[*idx].kind == ThemeKind::Layout)
    );

    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('F'))]);
    assert_eq!(app.themes.filter_kind, ThemeFilterKind::All);

    // Click `[Color (16)]` filter pill -> filters to 16 Color themes and renders 5-dot swatches.
    let color_filter_rect = app
        .themes
        .filter_rects
        .iter()
        .find(|(k, _)| *k == ThemeFilterKind::Color)
        .expect("Color filter pill rect")
        .1;
    let color_buf = run_headless_events(&mut app, 160, 45, &[click_rect_center(color_filter_rect)]);
    let color_text = harness::buffer_text(&color_buf);
    assert_eq!(app.themes.filter_kind, ThemeFilterKind::Color);
    assert_eq!(app.themes.preset_rects.len(), 16);
    assert!(
        app.themes
            .preset_rects
            .iter()
            .all(|(idx, _)| app.themes.catalog.presets[*idx].kind == ThemeKind::Color)
    );
    assert!(color_text.contains("Color "));
    assert!(color_text.contains("● ● ● ● ●"));
    assert!(color_text.contains("\u{2500}\u{2500} Palette Swatches"));
    assert!(color_text.contains("FG:"));
    assert!(color_text.contains("BG:"));
    assert!(color_text.contains("Crit:"));

    // Locate Kanagawa Wave row and verify its swatch dot cell carries the Kanagawa Wave fg color.
    let kw_idx = app
        .themes
        .catalog
        .presets
        .iter()
        .position(|p| p.id == "kanagawa-wave")
        .expect("kanagawa-wave preset");
    let kw_rect = app
        .themes
        .preset_rects
        .iter()
        .find(|(idx, _)| *idx == kw_idx)
        .expect("kanagawa-wave rect")
        .1;
    let kw_palette = palette_kanagawa_wave();
    let expected_kw_fg =
        color_spec_to_ratatui(kw_palette.fg.unwrap(), ResolvedColorLevel::Truecolor).unwrap();
    let expected_kw_bg =
        color_spec_to_ratatui(kw_palette.bg.unwrap(), ResolvedColorLevel::Truecolor).unwrap();
    let dot_cols: Vec<u16> = (kw_rect.x..kw_rect.right())
        .filter(|&x| {
            color_buf[(x, kw_rect.y)].symbol() == TuiIcons::for_nerd_font(false).swatch_dot
        })
        .collect();
    assert_eq!(
        dot_cols.len(),
        5,
        "expected 5 swatch dots on Kanagawa Wave row"
    );
    assert_eq!(color_buf[(dot_cols[0], kw_rect.y)].fg, expected_kw_fg);

    // Press `b` -> toggles Theme BG to Solid, updates staged preview, and paints swatch bg.
    let solid_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('b'))]);
    assert!(app.config.globals.use_theme_bg);
    assert!(
        app.effective_preview_config().globals.use_theme_bg,
        "staged preview must reflect Solid Theme BG immediately"
    );
    assert!(harness::buffer_text(&solid_buf).contains("BG: (\u{2500}\u{25cf}) Solid"));
    assert_eq!(solid_buf[(dot_cols[0], kw_rect.y)].bg, expected_kw_bg);

    // Ctrl+Z undoes Theme BG, Ctrl+Y redoes it, clicking bg_toggle_rect toggles back to Transparent.
    let undo_buf = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert!(!app.config.globals.use_theme_bg);
    assert!(
        !app.effective_preview_config().globals.use_theme_bg,
        "staged preview must reflect undone Transparent Theme BG immediately"
    );
    assert!(harness::buffer_text(&undo_buf).contains("BG: (\u{25cb}\u{2500}) Transparent"));
    let redo_buf = run_headless_events(&mut app, 160, 45, &[ctrl_key('y')]);
    assert!(app.config.globals.use_theme_bg);
    assert!(
        app.effective_preview_config().globals.use_theme_bg,
        "staged preview must reflect redone Solid Theme BG immediately"
    );
    assert!(harness::buffer_text(&redo_buf).contains("BG: (\u{2500}\u{25cf}) Solid"));
    let bg_rect = app.themes.bg_toggle_rect;
    let toggle_buf = run_headless_events(&mut app, 160, 45, &[click_rect_center(bg_rect)]);
    assert!(!app.config.globals.use_theme_bg);
    assert!(!app.effective_preview_config().globals.use_theme_bg);
    assert!(harness::buffer_text(&toggle_buf).contains("BG: (\u{25cb}\u{2500}) Transparent"));

    // Enable Nerd Font (`On`) and refresh staged preview -> swatch dots render using `●` (`\u{25cf}`).
    app.config.globals.nerd_font = NerdFontMode::On;
    let nf_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char(' '))]);
    let nf_icons = TuiIcons::for_nerd_font(true);
    assert!(harness::buffer_text(&nf_buf).contains(&format!(
        "{} {} {} {} {}",
        nf_icons.swatch_dot,
        nf_icons.swatch_dot,
        nf_icons.swatch_dot,
        nf_icons.swatch_dot,
        nf_icons.swatch_dot
    )));

    // Reset Nerd Font and apply Kanagawa Wave (`ThemeKind::Color`) -> preserves lines & title,
    // emits NO TitlePreserved notice, and updates palette cleanly.
    app.config.globals.nerd_font = NerdFontMode::Auto;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char(' ')),
            click_rect_center(kw_rect),
            key(KeyCode::Enter),
        ],
    );
    assert!(app.themes.last_notice.is_none());
    assert_eq!(app.config.lines, original.lines);
    assert_eq!(app.config.title, original.title);
    assert_eq!(app.config.globals.palette, Some(kw_palette));

    // Help (`?`) documents `[Themes]` shortcuts `f / F` and `b`.
    let help_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('?'))]);
    let help_text = harness::buffer_text(&help_buf);
    assert!(help_text.contains("f / F"));
    assert!(help_text.contains("b: Theme BG"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn welcome_composes_starter_layout_and_color_live_and_commits_atomically() {
    let dir = unique_temp_dir("welcome-compose");
    let cfg_path = dir
        .join(".config")
        .join("agy-statusline")
        .join("settings.json");
    let env = isolated_env(&dir);

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(app.welcome.open);
    let original = app.config.clone();

    let rows = build_welcome_rows();
    let preset_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StarterPreset))
        .unwrap();
    let color_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StarterColor))
        .unwrap();
    let start_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StartEditing))
        .unwrap();

    // Pick StarterPreset = Compact (3) and StarterColor = Kanagawa Wave (1).
    app.welcome.selected_row = preset_idx;
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Right),
            key(KeyCode::Right),
            key(KeyCode::Right),
        ],
    );
    app.welcome.selected_row = color_idx;
    let composed_buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Right)]);
    let composed_text = harness::buffer_text(&composed_buf);
    assert!(
        composed_text.contains("Starter Preset")
            && composed_text.contains("\u{2039} Compact \u{203a}")
    );
    assert!(
        composed_text.contains("Starter Color")
            && composed_text.contains("\u{2039} Kanagawa Wave \u{203a}")
    );
    assert!(composed_text.contains(" PREVIEW: Compact + Kanagawa Wave "));
    assert_eq!(app.config, original);
    assert_eq!(
        app.effective_preview_config().globals.palette,
        Some(palette_kanagawa_wave())
    );
    assert_ne!(app.effective_preview_config().lines, original.lines);

    // Confirm [Start Editing] -> commits both layout and color atomically in one undoable step.
    let start_rect = app
        .welcome
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == start_idx)
        .unwrap()
        .1;
    let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(start_rect)]);
    assert!(!app.welcome.open);
    assert_eq!(app.config.globals.palette, Some(palette_kanagawa_wave()));
    assert_ne!(app.config.lines, original.lines);

    // Single Ctrl+Z undoes both starter layout and starter color together.
    let _ = run_headless_events(&mut app, 120, 35, &[ctrl_key('z')]);
    assert_eq!(app.config.lines, original.lines);
    assert_eq!(app.config.globals.palette, original.globals.palette);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn themes_auto_reveals_title_ref_on_title_affecting_scopes_and_reverts_cleanly() {
    let dir = unique_temp_dir("themes-auto-ref");
    let cfg_path = dir
        .join(".config")
        .join("agy-statusline")
        .join("settings.json");
    let env = isolated_env(&dir);

    let mut cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).unwrap();

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!app.welcome.open);
    assert!(!app.show_preview_reference);

    // Open [Themes] via F4 with default LinesOnly scope -> no Ref Title.
    let f4_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(4))]);
    assert_eq!(app.themes.apply_mode, ThemeApplyMode::LinesOnly);
    assert!(!harness::buffer_text(&f4_buf).contains("Ref Title │"));
    assert!(harness::buffer_text(&f4_buf).contains("○ Title Ref"));

    // Select a built-in preset with a paired title and switch scope to Lines + Title -> auto-reveals.
    let paired_idx = app
        .themes
        .catalog
        .presets
        .iter()
        .position(|p| p.title.is_some())
        .expect("paired title preset");
    app.themes.selected_preset = paired_idx;
    let scope_lt = app
        .themes
        .scope_rects
        .iter()
        .find(|(m, _)| *m == ThemeApplyMode::LinesAndTitle)
        .unwrap()
        .1;
    let auto_buf = run_headless_events(&mut app, 160, 45, &[click_rect_center(scope_lt)]);
    let auto_text = harness::buffer_text(&auto_buf);
    assert!(auto_text.contains("● Title Ref (auto)"));
    assert!(auto_text.contains("Ref Title │"));
    assert!(!app.show_preview_reference);

    // Switching to a Color-only preset without paired title collapses auto-ref.
    let color_idx = app
        .themes
        .catalog
        .presets
        .iter()
        .position(|p| p.title.is_none())
        .expect("color-only preset");
    app.themes.selected_preset = color_idx;
    let color_buf = run_headless_events(&mut app, 160, 45, &[]);
    assert!(!harness::buffer_text(&color_buf).contains("Ref Title │"));

    // Back to paired preset under Full scope -> auto-reveals again; clicking ref_toggle_rect suppresses it.
    app.themes.selected_preset = paired_idx;
    let scope_full = app
        .themes
        .scope_rects
        .iter()
        .find(|(m, _)| *m == ThemeApplyMode::Full)
        .unwrap()
        .1;
    let full_buf = run_headless_events(&mut app, 160, 45, &[click_rect_center(scope_full)]);
    assert!(harness::buffer_text(&full_buf).contains("● Title Ref (auto)"));

    let ref_btn = app.last_layout.as_ref().unwrap().ref_toggle_rect;
    let suppressed_buf = run_headless_events(&mut app, 160, 45, &[click_rect_center(ref_btn)]);
    assert!(app.themes_auto_ref_suppressed);
    assert!(!harness::buffer_text(&suppressed_buf).contains("Ref Title │"));

    // Changing apply_mode resets suppression, and leaving Themes collapses back to manual OFF.
    let scope_lt2 = app
        .themes
        .scope_rects
        .iter()
        .find(|(m, _)| *m == ThemeApplyMode::LinesAndTitle)
        .unwrap()
        .1;
    let unsuppressed_buf = run_headless_events(&mut app, 160, 45, &[click_rect_center(scope_lt2)]);
    assert!(!app.themes_auto_ref_suppressed);
    assert!(harness::buffer_text(&unsuppressed_buf).contains("● Title Ref (auto)"));

    let left_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Tab)]);
    assert_ne!(app.active_tab, WorkbenchTab::Themes);
    assert!(!harness::buffer_text(&left_buf).contains("Ref Title │"));

    let _ = fs::remove_dir_all(&dir);
}
