mod harness;

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::cli::CliEnv;
use agy_statusline::config::{
    ColorLevel, ColorSpec, Config, ConfigStatus, LOCAL_METADATA_KEY, NerdFontMode,
    NumberFormatMode, SaveOptions, ThemeKind, export_portable, load_config, palette_kanagawa_wave,
    save_config, widget_ids,
};
use agy_statusline::host::displaced_hooks_sidecar_path;
use agy_statusline::tui::dialogs::{execute_import_export, open_import_export_dialog};
use agy_statusline::tui::host_tab::{HostTabRow, build_host_tab_rows};
use agy_statusline::tui::inspector::{ColorSlot, InspectorRow, TriBoolField, build_inspector_rows};
use agy_statusline::tui::settings::{SettingsRow, build_settings_rows};
use agy_statusline::tui::welcome::{WelcomeRow, build_welcome_rows};
use agy_statusline::tui::{
    ActiveDialog, ActiveItem, GlobalColorSlot, LayoutMode, PreviewDockMode, ThemeApplyMode,
    ThemeFilterKind, TransferDialogMode, TuiIcons, WorkbenchApp, WorkbenchLayout, WorkbenchPrefs,
    WorkbenchSection, WorkbenchTab, render_workbench_frame, run_headless_events,
};
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use serde_json::{Value, json};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let id = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "agy-statusline-tui-e2e-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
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
        .with_var(
            "XDG_CONFIG_HOME",
            home_dir.join(".config").to_string_lossy().as_ref(),
        )
        .with_var(
            "XDG_CACHE_HOME",
            home_dir.join(".cache").to_string_lossy().as_ref(),
        )
        .with_var("COLORTERM", "truecolor")
        .with_var("TERM", "xterm-256color")
        .with_var("PATH", "")
        .with_current_exe(home_dir.join("bin").join(exe_name))
}

const fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

const fn ctrl_key(ch: char) -> Event {
    Event::Key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL))
}

const fn mouse(kind: MouseEventKind, column: u16, row: u16) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    })
}

const fn click_rect_center(rect: Rect) -> Event {
    mouse(
        MouseEventKind::Down(MouseButton::Left),
        rect.x + rect.width / 2,
        rect.y + rect.height / 2,
    )
}

fn settings_row_index(target: &SettingsRow) -> usize {
    build_settings_rows()
        .iter()
        .position(|r| r == target)
        .expect("settings row present")
}

fn settings_nav_events(from_row: usize, target_row: usize) -> Vec<Event> {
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
fn e2e_journey_first_launch_welcome_to_settings_save_and_relaunch() {
    let tmp = TempDirGuard::new("journey1-onboarding");
    let cfg_path = tmp
        .path()
        .join(".config")
        .join("agy-statusline")
        .join("settings.json");
    let env = isolated_env(tmp.path());

    // 1. Fresh first launch opens Welcome with unchecked "Don't show again".
    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(app.welcome.open);
    assert!(!app.welcome.dont_show_again);
    assert_eq!(app.config_status, ConfigStatus::DefaultNewFile);

    let welcome_buf = run_headless_events(&mut app, 120, 35, &[]);
    let welcome_text = harness::buffer_text(&welcome_buf);
    assert!(welcome_text.contains("Welcome to agy-statusline Live Workbench"));
    assert!(
        welcome_text.contains("Don't show again")
            && welcome_text.contains("(\u{25cb}\u{2500}) Off")
    );
    assert!(welcome_text.contains("Starter Preset"));
    assert!(!welcome_text.contains("Starter Preset:"));
    assert!(welcome_text.contains('╭') && welcome_text.contains('╯'));

    // 2. Pick starter preset ("Compact") -> verify live preview without mutating config.
    let welcome_rows = build_welcome_rows();
    let preset_idx = welcome_rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StarterPreset))
        .expect("StarterPreset row");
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

    // 3. Check "Don't show again" and click [Start Editing] to dismiss Welcome.
    let dismiss_idx = welcome_rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::DontShowAgain))
        .expect("DontShowAgain row");
    let start_idx = welcome_rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StartEditing))
        .expect("StartEditing row");
    let dismiss_rect = app
        .welcome
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == dismiss_idx)
        .expect("dismiss rect")
        .1;
    let start_rect = app
        .welcome
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == start_idx)
        .expect("start rect")
        .1;

    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            click_rect_center(dismiss_rect),
            click_rect_center(start_rect),
        ],
    );
    assert!(!app.welcome.open);
    assert!(app.prefs().welcome_dismissed);
    assert_ne!(app.config.lines, original_cfg.lines);
    assert!(app.is_dirty());

    // 4. Open dedicated Settings via ',' -> verify synced _local.workbench prefs and edit E9 globals.
    let settings_buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char(','))]);
    assert!(app.settings.open);
    let settings_text = harness::buffer_text(&settings_buf);
    assert!(
        settings_text.contains("Don't show welcome window on startup")
            && settings_text.contains("(\u{2500}\u{25cf}) On")
    );
    assert!(settings_text.contains("Enable experimental mouse drag-and-drop"));

    // Toggle hover_feedback -> false, edit E9 separator, padding left/right, color level, global bold, minimalist, and global fg.
    let mut events = settings_nav_events(
        settings_row_index(&SettingsRow::PrefWelcomeDismissed),
        settings_row_index(&SettingsRow::PrefHoverFeedback),
    );
    events.push(key(KeyCode::Char(' '))); // true -> false
    events.extend(settings_nav_events(
        settings_row_index(&SettingsRow::PrefHoverFeedback),
        settings_row_index(&SettingsRow::GlobalDefaultSeparator),
    ));
    events.push(key(KeyCode::Char('l'))); // -> Some(" | ")
    events.push(key(KeyCode::Char('l'))); // -> Some(" · ")
    events.extend(settings_nav_events(
        settings_row_index(&SettingsRow::GlobalDefaultSeparator),
        settings_row_index(&SettingsRow::GlobalPaddingLeft),
    ));
    events.push(key(KeyCode::Char('+')));
    events.push(key(KeyCode::Char('j'))); // GlobalPaddingRight
    events.push(key(KeyCode::Char('-')));
    events.extend(settings_nav_events(
        settings_row_index(&SettingsRow::GlobalPaddingRight),
        settings_row_index(&SettingsRow::GlobalColorLevel),
    ));
    events.push(key(KeyCode::Char('l'))); // Auto -> None
    events.push(key(KeyCode::Char('j'))); // NumberFormatMode
    events.push(key(KeyCode::Char('l'))); // Compact -> Precise
    events.push(key(KeyCode::Char('j'))); // NumberFormatDecimals
    events.push(key(KeyCode::Char('+'))); // None -> Some(0)
    events.push(key(KeyCode::Char('j'))); // GlobalBold
    events.push(key(KeyCode::Char(' '))); // false -> true
    events.push(key(KeyCode::Char('j'))); // GlobalMinimalist
    events.push(key(KeyCode::Char(' '))); // true (from Compact) -> false so separator renders
    events.extend(settings_nav_events(
        settings_row_index(&SettingsRow::GlobalMinimalist),
        settings_row_index(&SettingsRow::GlobalColorRow {
            slot: GlobalColorSlot::Fg,
        }),
    ));
    events.push(key(KeyCode::Enter)); // open Visual Color Picker on top of Settings
    events.push(key(KeyCode::Right)); // Swatches: Black -> Red
    events.push(key(KeyCode::Enter)); // apply Red and return to Settings

    let edited_buf = run_headless_events(&mut app, 120, 35, &events);
    let edited_text = harness::buffer_text(&edited_buf);
    assert!(edited_text.contains('·'));
    assert!(!app.config.globals.minimalist);
    assert_eq!(
        app.prefs(),
        WorkbenchPrefs {
            welcome_dismissed: true,
            drag_and_drop: false,
            hover_feedback: false,
        }
    );
    assert_eq!(app.config.globals.default_separator.as_deref(), Some(" · "));
    assert_eq!(app.config.globals.color_level, ColorLevel::None);
    assert_eq!(
        app.config.globals.number_format.mode,
        NumberFormatMode::Precise
    );
    assert_eq!(app.config.globals.number_format.decimals, Some(0));
    assert!(app.config.globals.global_bold);
    assert!(matches!(app.config.globals.fg, Some(ColorSpec::Basic(_))));

    // 5. Close Settings with Esc and save via Ctrl+S.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Esc), ctrl_key('s')]);
    assert!(!app.settings.open);
    assert!(!app.is_dirty());
    assert!(cfg_path.exists());
    let saved_config = app.config.clone();

    // 6. Relaunch from the same config path -> skips Welcome & restores exact state.
    let relaunched = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!relaunched.welcome.open);
    assert_eq!(relaunched.config_status, ConfigStatus::Healthy);
    assert_eq!(relaunched.config, saved_config);
    assert_eq!(
        relaunched.prefs(),
        WorkbenchPrefs {
            welcome_dismissed: true,
            drag_and_drop: false,
            hover_feedback: false,
        }
    );

    // 7. Portable export strips `_local` completely.
    let portable_json = export_portable(&relaunched.config).expect("export_portable");
    let portable_val: Value = serde_json::from_str(&portable_json).expect("parse portable");
    assert!(portable_val.get(LOCAL_METADATA_KEY).is_none());
    assert!(!portable_json.contains("welcome_dismissed"));
    assert!(!portable_json.contains("hover_feedback"));
    assert_eq!(portable_val["globals"]["default_separator"], json!(" · "));
}

#[test]
fn e2e_journey_keyboard_mouse_click_activate_place_swap_inspector_undo_and_save() {
    let tmp = TempDirGuard::new("journey2-editing");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());

    let mut initial_cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut initial_cfg);
    save_config(&cfg_path, &initial_cfg, SaveOptions::default()).expect("seed config");

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!app.welcome.open);
    let _ = run_headless_events(&mut app, 160, 45, &[]);

    // 1. Section quick focus ('1'..'4').
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('1'))]);
    assert_eq!(app.focused_section, WorkbenchSection::TopStrip);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    assert_eq!(app.focused_section, WorkbenchSection::Inspector);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('4'))]);
    assert_eq!(app.focused_section, WorkbenchSection::BottomBar);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('2'))]);
    assert_eq!(app.focused_section, WorkbenchSection::MainPane);

    // 2. Vim hjkl gallery browse (all four directions) and '/' search.
    assert_eq!(app.gallery.selected_index, 0);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    assert_eq!(app.gallery.selected_index, 1);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('j'))]);
    assert_eq!(app.gallery.selected_index, 4);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('h'))]);
    assert_eq!(app.gallery.selected_index, 3);
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('k'))]);
    assert_eq!(app.gallery.selected_index, 0);

    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Char('/')),
            key(KeyCode::Char('m')),
            key(KeyCode::Char('e')),
            key(KeyCode::Char('m')),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(app.gallery.search_query, "mem");
    assert!(
        app.gallery
            .tile_rects
            .iter()
            .any(|(id, _)| id == widget_ids::MEMORY)
    );

    // 3. Click-activate gallery widget (`memory`) -> hover & click bottom bar empty slot -> [PLACE].
    let mem_tile = app
        .gallery
        .tile_rects
        .iter()
        .find(|(id, _)| id == widget_ids::MEMORY)
        .expect("memory tile")
        .1;
    let line_rect = app.last_layout.as_ref().unwrap().preview_line_rects[0];
    let empty_col = line_rect.right().saturating_sub(2);
    let place_hover_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                mem_tile.x + 1,
                mem_tile.y + 1,
            ),
            mouse(MouseEventKind::Moved, empty_col, line_rect.y),
        ],
    );
    assert_eq!(
        app.interaction.active,
        Some(ActiveItem::GalleryWidget {
            widget_type: widget_ids::MEMORY.to_owned(),
        })
    );
    let place_hover_text = harness::buffer_text(&place_hover_buf);
    assert!(place_hover_text.contains(" ACTIVE "));
    assert!(place_hover_text.contains(" PLACE "));

    let count_before_place = app.config.lines[0].widgets.len();
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            empty_col,
            line_rect.y,
        )],
    );
    assert!(app.interaction.active.is_none());
    assert_eq!(app.config.lines[0].widgets.len(), count_before_place + 1);
    assert_eq!(
        app.config.lines[0].widgets.last().unwrap().widget_type,
        widget_ids::MEMORY
    );

    // Clear search to restore full gallery.
    app.gallery.search_query.clear();
    let _ = run_headless_events(&mut app, 160, 45, &[]);

    // 4. Click-activate bar widget A -> hover & click bar widget B -> swaps positions.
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

    let swap_hover_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            mouse(MouseEventKind::Down(MouseButton::Left), col0, line_rect.y),
            mouse(MouseEventKind::Moved, col2, line_rect.y),
        ],
    );
    assert!(harness::buffer_text(&swap_hover_buf).contains(" SWAP "));

    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            col2,
            line_rect.y,
        )],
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

    // 5. Deselect via re-click AND via Esc without mutating config/history/layout.
    let config_before_deselect = app.config.clone();
    let undo_before_deselect = app.history.undo_len();

    // Activate via first click, verify active, then re-click to deselect.
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            col0,
            line_rect.y,
        )],
    );
    assert!(app.interaction.active.is_some());
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            col0,
            line_rect.y,
        )],
    );
    assert!(app.interaction.active.is_none());
    assert_eq!(app.config, config_before_deselect);
    assert_eq!(app.history.undo_len(), undo_before_deselect);

    // Activate via click, verify active, then press Esc to deselect.
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            col0,
            line_rect.y,
        )],
    );
    assert!(app.interaction.active.is_some());
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Esc)]);
    assert!(app.interaction.active.is_none());
    assert_eq!(app.config, config_before_deselect);
    assert_eq!(app.history.undo_len(), undo_before_deselect);

    // 6. Select `git_status` on the bottom bar and edit Inspector option & color unconditionally.
    let git_idx = app.config.lines[0]
        .widgets
        .iter()
        .position(|w| w.widget_type == widget_ids::GIT_STATUS)
        .expect("git_status widget present on line 0");
    let git_span = app.last_rendered_status.lines[0]
        .widget_spans
        .iter()
        .find(|s| s.widget_index == git_idx)
        .expect("git_status rendered span")
        .clone();
    let git_col = line_rect.x + u16::try_from(git_span.start_col).unwrap();
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                git_col,
                line_rect.y,
            ),
            key(KeyCode::Esc), // clear active click state while keeping bar widget selected
            key(KeyCode::Char('3')),
        ],
    );
    let target_idx = app.selected_bar_widget.expect("selected bar widget").1;
    assert_eq!(target_idx, git_idx);
    assert_eq!(
        app.config.lines[0].widgets[target_idx].widget_type,
        widget_ids::GIT_STATUS
    );
    let rows = build_inspector_rows(&app);

    let bold_row = rows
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
    app.inspector.selected_row = bold_row;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert_eq!(app.config.lines[0].widgets[target_idx].bold, Some(true));

    let opt_bool_row = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionBool { .. }))
        .expect("OptionBool row");
    let options_before = app.config.lines[0].widgets[target_idx].options.clone();
    app.inspector.selected_row = opt_bool_row;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert_ne!(
        app.config.lines[0].widgets[target_idx].options,
        options_before
    );
    assert!(!app.config.lines[0].widgets[target_idx].options.is_empty());

    let fg_row = rows
        .iter()
        .position(|r| {
            matches!(
                r,
                InspectorRow::ColorRow {
                    slot: ColorSlot::Fg,
                    ..
                }
            )
        })
        .expect("Fg ColorRow");
    app.inspector.selected_row = fg_row;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
            key(KeyCode::Char('#')),
            key(KeyCode::Char('1')),
            key(KeyCode::Char('2')),
            key(KeyCode::Char('a')),
            key(KeyCode::Char('b')),
            key(KeyCode::Char('3')),
            key(KeyCode::Char('4')),
            key(KeyCode::Enter),
            key(KeyCode::Enter),
        ],
    );
    assert_eq!(
        app.config.lines[0].widgets[target_idx].fg,
        Some(ColorSpec::Rgb {
            r: 0x12,
            g: 0xab,
            b: 0x34,
        })
    );

    // 7. Ctrl+Z / Ctrl+Y undo/redo, then Ctrl+S save & disk reload verification.
    let before_undo_cfg = app.config.clone();
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_ne!(app.config, before_undo_cfg);
    assert!(app.config.lines[0].widgets[target_idx].fg.is_none());

    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('y')]);
    assert_eq!(app.config, before_undo_cfg);

    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('s')]);
    assert!(!app.is_dirty());
    let reloaded = load_config(&cfg_path);
    assert_eq!(reloaded.status, ConfigStatus::Healthy);
    assert_eq!(reloaded.config, app.config);
}

#[test]
fn e2e_journey_themes_preview_revert_apply_and_undo() {
    let tmp = TempDirGuard::new("journey3-themes");
    let cfg_dir = tmp.path().join(".config").join("agy-statusline");
    let cfg_path = cfg_dir.join("settings.json");
    let presets_dir = cfg_dir.join("presets");
    fs::create_dir_all(&presets_dir).expect("create presets dir");

    fs::write(
        presets_dir.join("nordic.json"),
        serde_json::to_string_pretty(&json!({
            "id": "nordic",
            "name": "Nordic",
            "description": "Nordic custom preset",
            "tags": ["custom"],
            "lines": [{ "widgets": [{ "type": "agent_state" }, { "type": "model" }] }],
            "title": {
                "widgets": [{ "type": "agent_state" }, { "type": "model" }],
                "separator": " :: ",
                "max_length": 64
            },
            "visual_globals": {
                "default_padding": { "left": 1, "right": 1 },
                "default_separator": " · ",
                "inherit_colors": false,
                "global_bold": true,
                "minimalist": false
            }
        }))
        .expect("serialize preset"),
    )
    .expect("write preset");

    let mut cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        hover_feedback: true,
        drag_and_drop: false,
    }
    .write_to_config(&mut cfg);
    cfg.extra
        .insert(LOCAL_METADATA_KEY.to_owned(), json!({ "workbench": { "welcome_dismissed": true, "hover_feedback": true, "drag_and_drop": false }, "keep": 42 }));
    save_config(&cfg_path, &cfg, SaveOptions::default()).expect("seed config");

    let env = isolated_env(tmp.path());
    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    let original = app.config.clone();

    // 1. Open [Themes] via F4 -> live preview active with PREVIEW: ... pill, config clean.
    let f4_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(4))]);
    assert_eq!(app.active_tab, WorkbenchTab::Themes);
    assert!(harness::buffer_text(&f4_buf).contains(" PREVIEW:"));
    assert_eq!(app.config, original);
    assert!(!app.is_dirty());

    // Hover Nordic preset -> updates [PREVIEW: Nordic] non-destructively.
    let nordic_idx = app
        .themes
        .catalog
        .presets
        .iter()
        .position(|p| p.id == "nordic")
        .expect("nordic preset");
    if !app
        .themes
        .preset_rects
        .iter()
        .any(|(idx, _)| *idx == nordic_idx)
    {
        let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::End)]);
    }
    let nordic_rect = app
        .themes
        .preset_rects
        .iter()
        .find(|(idx, _)| *idx == nordic_idx)
        .expect("nordic rect")
        .1;
    let preview_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[mouse(
            MouseEventKind::Moved,
            nordic_rect.x + 2,
            nordic_rect.y,
        )],
    );
    assert!(harness::buffer_text(&preview_buf).contains(" PREVIEW: Nordic "));
    assert_eq!(app.config, original);
    assert!(!app.is_dirty());

    // 2. Switch tab -> auto-reverts immediately without dirtying config.
    let left_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Tab)]);
    assert_ne!(app.active_tab, WorkbenchTab::Themes);
    assert!(app.themes.staged_preview.is_none());
    assert!(!harness::buffer_text(&left_buf).contains(" PREVIEW:"));
    assert_eq!(app.effective_preview_config(), &original);
    assert!(!app.is_dirty());

    // 3. Return to [Themes], pick Full scope, select Nordic, and Apply -> preserves `_local`.
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(4))]);
    if !app
        .themes
        .preset_rects
        .iter()
        .any(|(idx, _)| *idx == nordic_idx)
    {
        let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::End)]);
    }
    let full_scope_rect = app
        .themes
        .scope_rects
        .iter()
        .find(|(mode, _)| *mode == ThemeApplyMode::Full)
        .expect("Full scope rect")
        .1;
    let nordic_rect2 = app
        .themes
        .preset_rects
        .iter()
        .find(|(idx, _)| *idx == nordic_idx)
        .expect("nordic rect 2")
        .1;
    let applied_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            click_rect_center(full_scope_rect),
            click_rect_center(nordic_rect2),
            key(KeyCode::Enter),
        ],
    );
    assert!(!harness::buffer_text(&applied_buf).contains(" PREVIEW:"));
    assert!(app.is_dirty());
    assert_eq!(app.config.title.separator.as_deref(), Some(" :: "));
    assert_eq!(app.config.globals.default_separator.as_deref(), Some(" · "));
    assert!(app.config.globals.global_bold);
    assert!(app.prefs().welcome_dismissed);
    assert_eq!(app.config.extra[LOCAL_METADATA_KEY]["keep"], json!(42));

    // 4. Ctrl+Z reverts theme application back to original.
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert_eq!(app.config, original);

    // 5. Return to [Themes], exercise f/F kind filter tabs with live counts (32 total),
    //    5-dot swatches, `b` Theme BG toggle + undo, and kind-aware Color apply.
    let f4_again = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(4))]);
    let f4_again_text = harness::buffer_text(&f4_again);
    assert!(f4_again_text.contains(" \u{25cf} All (32) "));
    assert!(f4_again_text.contains(" Layout (7) "));
    assert!(f4_again_text.contains(" Color (16) "));
    assert!(f4_again_text.contains(" Compound (9) "));

    // Cycle `f` twice: All -> Layout -> Color; verify 5-dot swatches and `[3] Theme Details`.
    let color_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[key(KeyCode::Char('f')), key(KeyCode::Char('f'))],
    );
    assert_eq!(app.themes.filter_kind, ThemeFilterKind::Color);
    assert!(
        app.themes
            .preset_rects
            .iter()
            .all(|(idx, _)| app.themes.catalog.presets[*idx].kind == ThemeKind::Color)
    );
    let color_text = harness::buffer_text(&color_buf);
    assert!(color_text.contains("● ● ● ● ●"));
    assert!(color_text.contains("\u{2500}\u{2500} Palette Swatches"));

    // Toggle Theme BG live with `b`, undo via Ctrl+Z, redo via Ctrl+Y, and undo again via Ctrl+Z,
    // then apply Kanagawa Wave (`LinesOnly`).
    let solid_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('b'))]);
    assert!(app.config.globals.use_theme_bg);
    assert!(app.effective_preview_config().globals.use_theme_bg);
    assert!(harness::buffer_text(&solid_buf).contains("BG: (\u{2500}\u{25cf}) Solid"));
    let undo_buf = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert!(!app.config.globals.use_theme_bg);
    assert!(!app.effective_preview_config().globals.use_theme_bg);
    assert!(harness::buffer_text(&undo_buf).contains("BG: (\u{25cb}\u{2500}) Transparent"));
    let redo_buf = run_headless_events(&mut app, 160, 45, &[ctrl_key('y')]);
    assert!(app.config.globals.use_theme_bg);
    assert!(app.effective_preview_config().globals.use_theme_bg);
    assert!(harness::buffer_text(&redo_buf).contains("BG: (\u{2500}\u{25cf}) Solid"));
    let undo_again_buf = run_headless_events(&mut app, 160, 45, &[ctrl_key('z')]);
    assert!(!app.config.globals.use_theme_bg);
    assert!(!app.effective_preview_config().globals.use_theme_bg);
    assert!(harness::buffer_text(&undo_again_buf).contains("BG: (\u{25cb}\u{2500}) Transparent"));

    // Select Kanagawa Wave and Apply -> preserves lines & title with zero TitlePreserved notice.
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
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[click_rect_center(kw_rect), key(KeyCode::Enter)],
    );
    assert!(app.themes.last_notice.is_none());
    assert_eq!(app.config.lines, original.lines);
    assert_eq!(app.config.title, original.title);
    assert_eq!(app.config.globals.palette, Some(palette_kanagawa_wave()));
    assert_eq!(app.config.extra[LOCAL_METADATA_KEY]["keep"], json!(42));
}

#[test]
fn e2e_journey_host_lifecycle_import_v2_safety_and_f8_corrupt_recovery() {
    let tmp = TempDirGuard::new("journey4-host-import-f8");
    let cfg_dir = tmp.path().join(".config").join("agy-statusline");
    let cfg_path = cfg_dir.join("settings.json");
    let host_dir = tmp.path().join(".gemini").join("antigravity-cli");
    let host_settings_path = host_dir.join("settings.json");
    let import_v2_path = tmp.path().join("import_v2.json");
    fs::create_dir_all(&cfg_dir).expect("create cfg dir");
    fs::create_dir_all(&host_dir).expect("create host dir");

    let mut cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).expect("seed config");

    let env = isolated_env(tmp.path());
    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);

    // 1. [Host: agy] inspect -> install -> configure padding & stack_with_default -> uninstall.
    let host_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::F(7))]);
    assert_eq!(app.active_tab, WorkbenchTab::Host);
    let host_text = harness::buffer_text(&host_buf);
    assert!(host_text.contains("Doctor"));
    assert!(host_text.contains("statusLine"));

    let rows = build_host_tab_rows(&app);
    let find_host_rect = |app: &WorkbenchApp, target: HostTabRow| {
        let idx = rows.iter().position(|r| *r == target).expect("host row");
        app.host_tab
            .row_rects
            .iter()
            .find(|(i, _)| *i == idx)
            .expect("host row rect")
            .1
    };

    // Install statusLine hook (clean host settings -> installs directly).
    let sl_install_rect = find_host_rect(&app, HostTabRow::StatusLineInstall);
    let _ = run_headless_events(&mut app, 160, 45, &[click_rect_center(sl_install_rect)]);
    let after_install: Value =
        serde_json::from_str(&fs::read_to_string(&host_settings_path).expect("read host"))
            .expect("parse host");
    assert!(
        after_install["statusLine"]["command"]
            .as_str()
            .expect("statusLine command")
            .contains("agy-statusline")
    );

    // Configure padding (+2) and stack_with_default (true).
    let pad_rect = find_host_rect(&app, HostTabRow::StatusLinePadding);
    let stack_rect = find_host_rect(&app, HostTabRow::StatusLineStackWithDefault);
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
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
        ],
    );
    let after_cfg: Value =
        serde_json::from_str(&fs::read_to_string(&host_settings_path).expect("read host"))
            .expect("parse host");
    assert_eq!(after_cfg["statusLine"]["padding"], json!(2));
    assert_eq!(after_cfg["statusLine"]["stack_with_default"], json!(true));

    // Uninstall statusLine hook cleanly.
    let sl_uninstall_rect = find_host_rect(&app, HostTabRow::StatusLineUninstall);
    let _ = run_headless_events(&mut app, 160, 45, &[click_rect_center(sl_uninstall_rect)]);
    let after_uninstall: Value =
        serde_json::from_str(&fs::read_to_string(&host_settings_path).expect("read host"))
            .expect("parse host");
    assert!(after_uninstall.get("statusLine").is_none());
    assert!(!displaced_hooks_sidecar_path(&cfg_dir).exists());

    // 2. Import modal with v2 `custom_command` payload -> blocks until confirmed.
    fs::write(
        &import_v2_path,
        serde_json::to_string_pretty(&json!({
            "schemaVersion": 1,
            "lines": [{
                "widgets": [{
                    "type": "custom_command",
                    "options": { "command": "echo safe-probe" }
                }]
            }],
            "custom_commands": {
                "probe": { "command": "echo registered-probe" }
            }
        }))
        .expect("serialize v2 import"),
    )
    .expect("write v2 import");

    let config_before_import = app.config.clone();
    open_import_export_dialog(&mut app, TransferDialogMode::Import);
    if let ActiveDialog::ImportExport(ref mut dlg) = app.dialogs.active {
        dlg.path_input = import_v2_path.display().to_string();
    }
    assert!(!execute_import_export(&mut app));
    let safety_buf = run_headless_events(&mut app, 120, 35, &[]);
    let safety_text = harness::buffer_text(&safety_buf);
    assert!(safety_text.contains("Import Safety Confirmation"));
    assert!(safety_text.contains("lines[0].widgets[0]"));
    assert!(safety_text.contains("custom_commands"));
    assert_eq!(app.config, config_before_import);

    // Canceling leaves config unchanged; confirming applies onto undo stack.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Esc), key(KeyCode::Esc)]);
    assert_eq!(app.config, config_before_import);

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

    // 3. F8 corrupt-config `.corrupt.<timestamp>.bak` recovery flow.
    let bad_dir = tmp.path().join("corrupt-case");
    fs::create_dir_all(&bad_dir).expect("create bad dir");
    let bad_cfg_path = bad_dir.join("settings.json");
    let raw_corrupt = "{invalid json ::: broken";
    fs::write(&bad_cfg_path, raw_corrupt).expect("write corrupt config");

    let mut degraded = WorkbenchApp::from_env(Some(&bad_cfg_path), &env);
    assert!(degraded.config_status.is_degraded());
    assert!(!degraded.welcome.open);

    // F8 opens recovery dialog without touching the corrupt file on disk.
    let f8_buf = run_headless_events(&mut degraded, 120, 35, &[key(KeyCode::F(8))]);
    let f8_text = harness::buffer_text(&f8_buf);
    assert!(f8_text.contains("Backup to .corrupt.*.bak & Save"));
    assert_eq!(fs::read_to_string(&bad_cfg_path).unwrap(), raw_corrupt);

    // Confirm Backup & Save -> preserves original bytes in .corrupt.<ts>.bak and writes healthy config.
    let _ = run_headless_events(&mut degraded, 120, 35, &[key(KeyCode::Enter)]);
    assert!(!degraded.config_status.is_degraded());
    assert!(!degraded.is_dirty());
    assert_eq!(load_config(&bad_cfg_path).status, ConfigStatus::Healthy);

    let backup_entry = fs::read_dir(&bad_dir)
        .expect("read bad dir")
        .filter_map(Result::ok)
        .find(|entry| entry.file_name().to_string_lossy().contains(".corrupt."))
        .expect("corrupt backup file created");
    assert!(backup_entry.file_name().to_string_lossy().ends_with(".bak"));
    assert_eq!(
        fs::read_to_string(backup_entry.path()).expect("read backup"),
        raw_corrupt
    );
}

const fn rects_overlap(a: Rect, b: Rect) -> bool {
    if a.width == 0 || a.height == 0 || b.width == 0 || b.height == 0 {
        return false;
    }
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

const fn rect_within(inner: Rect, outer: Rect) -> bool {
    if inner.width == 0 || inner.height == 0 {
        return true;
    }
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

fn assert_layout_non_overlapping(layout: &WorkbenchLayout, expected_mode: LayoutMode) {
    assert_eq!(layout.mode, expected_mode);
    assert_eq!(layout.top_strip.y, 0);
    assert_eq!(layout.top_strip.height, 1);
    assert_eq!(
        layout.middle_area.y,
        1 + u16::from(layout.degraded_banner.is_some())
    );
    assert!(layout.middle_area.height >= 3);

    let mut bands = vec![
        layout.top_strip,
        layout.middle_area,
        layout.bottom_bar,
        layout.footer,
    ];
    if let Some(banner) = layout.degraded_banner {
        assert_eq!(banner.y, 1);
        bands.push(banner);
    }

    for rect in &bands {
        assert!(
            rect_within(*rect, layout.area),
            "band {rect:?} escapes viewport {:?}",
            layout.area
        );
    }
    for i in 0..bands.len() {
        for j in (i + 1)..bands.len() {
            assert!(
                !rects_overlap(bands[i], bands[j]),
                "overlap between {:?} and {:?} in viewport {:?}",
                bands[i],
                bands[j],
                layout.area
            );
        }
    }

    assert!(rect_within(layout.main_pane, layout.middle_area));
    if layout.mode.is_split() {
        let insp = layout.inspector_pane.expect("split mode has inspector");
        assert!(rect_within(insp, layout.middle_area));
        assert!(
            !rects_overlap(layout.main_pane, insp),
            "main_pane {:?} overlaps split inspector {:?}",
            layout.main_pane,
            insp
        );
    } else if let Some(insp) = layout.inspector_pane {
        assert!(rect_within(insp, layout.middle_area));
    }

    let mut row1_rects: Vec<Rect> = layout.tab_rects.iter().map(|(_, r)| *r).collect();
    row1_rects.push(layout.settings_button_rect);
    for rect in &row1_rects {
        assert!(rect_within(*rect, layout.top_strip));
    }
    for i in 0..row1_rects.len() {
        for j in (i + 1)..row1_rects.len() {
            assert!(
                !rects_overlap(row1_rects[i], row1_rects[j]),
                "top_strip overlap at {:?}",
                layout.area
            );
        }
    }

    let mut header_rects = vec![
        layout.mock_prev_rect,
        layout.mock_badge_rect,
        layout.mock_next_rect,
        layout.ref_toggle_rect,
    ];
    header_rects.extend(layout.line_action_rects.iter().map(|(_, r)| *r));
    for rect in &header_rects {
        assert!(rect_within(*rect, layout.bottom_header));
    }
    for i in 0..header_rects.len() {
        for j in (i + 1)..header_rects.len() {
            assert!(
                !rects_overlap(header_rects[i], header_rects[j]),
                "bottom_header overlap at {:?}",
                layout.area
            );
        }
    }

    match layout.preview_mode {
        PreviewDockMode::StatusLine { .. } => {
            assert!(layout.title_preview_rect.is_none());
        }
        PreviewDockMode::WindowTitle { .. } => {
            assert!(layout.preview_line_rects.is_empty());
            assert!(layout.line_action_rects.is_empty());
        }
    }

    let mut inner_rects = Vec::new();
    if let Some(title_rect) = layout.title_preview_rect {
        inner_rects.push(title_rect);
    }
    if let Some(div_rect) = layout.ref_divider_rect {
        inner_rects.push(div_rect);
    }
    inner_rects.extend(layout.ref_preview_rects.iter().copied());
    inner_rects.extend(layout.preview_line_rects.iter().copied());
    for rect in &inner_rects {
        assert!(rect_within(*rect, layout.preview_inner));
    }
    for i in 0..inner_rects.len() {
        for j in (i + 1)..inner_rects.len() {
            assert!(!rects_overlap(inner_rects[i], inner_rects[j]));
        }
    }
}

#[test]
fn e2e_responsive_viewport_matrix_across_all_screens_and_modals() {
    let tmp = TempDirGuard::new("viewport-matrix");
    let cfg_path = tmp.path().join("settings.json");
    let bad_cfg_path = tmp.path().join("bad_settings.json");
    fs::write(&bad_cfg_path, "{malformed").expect("write malformed");
    let env = isolated_env(tmp.path());

    let viewports = [
        (160, 45, LayoutMode::WideSplit),
        (120, 35, LayoutMode::MediumSplit),
        (80, 24, LayoutMode::NarrowOverlay),
        (60, 20, LayoutMode::CompactOverlay),
        (40, 12, LayoutMode::CompactOverlay),
        (36, 10, LayoutMode::TooSmall),
    ];

    for &(w, h, expected_mode) in &viewports {
        let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
        let mut terminal = harness::create_test_terminal(w, h);

        // 1. Welcome modal
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw Welcome");
        let text = harness::buffer_text(terminal.backend().buffer());
        if expected_mode == LayoutMode::TooSmall {
            assert_eq!(app.last_layout.as_ref().unwrap().mode, LayoutMode::TooSmall);
            assert!(text.contains("Terminal too small"));
            assert!(text.contains("40x12"));
        } else {
            let layout = app.last_layout.as_ref().unwrap();
            assert_layout_non_overlapping(layout, expected_mode);
            assert!(rect_within(app.welcome.window_rect, layout.middle_area));
            assert!(app.welcome.window_rect.width > 0 && app.welcome.window_rect.height > 0);
            assert!(text.contains("Welcome"));
        }

        // Dismiss Welcome and check all 4 main tabs (including Themes kind filters).
        app.welcome.open = false;
        for tab in [
            WorkbenchTab::StatusLine,
            WorkbenchTab::WindowTitle,
            WorkbenchTab::Themes,
            WorkbenchTab::Host,
        ] {
            app.set_tab(tab);
            terminal
                .draw(|f| render_workbench_frame(f, &mut app))
                .expect("draw tab");
            let tab_text = harness::buffer_text(terminal.backend().buffer());
            let layout = app.last_layout.as_ref().unwrap();
            if expected_mode == LayoutMode::TooSmall {
                assert_eq!(layout.mode, LayoutMode::TooSmall);
                assert!(tab_text.contains("Terminal too small"));
            } else {
                assert_layout_non_overlapping(layout, expected_mode);
                assert!(tab_text.contains(" 1 "));
                assert!(tab_text.contains(" 2 "));
                assert!(
                    tab_text.contains('╭')
                        && tab_text.contains('╮')
                        && tab_text.contains('╰')
                        && tab_text.contains('╯')
                );
                assert!(
                    !tab_text.contains('┌')
                        && !tab_text.contains('┐')
                        && !tab_text.contains('└')
                        && !tab_text.contains('┘')
                );
                assert!(!tab_text.contains("Wide Split (3-col)"));
                assert!(!tab_text.contains("Medium Split (2-col)"));
                assert!(!tab_text.contains("Narrow Overlay (2-col)"));
                assert!(!tab_text.contains("Compact Overlay (1-col)"));
                if tab == WorkbenchTab::WindowTitle {
                    assert!(layout.title_preview_rect.is_some());
                    assert!(layout.preview_line_rects.is_empty());
                    assert!(tab_text.contains("Title:"));
                    assert!(tab_text.contains("4 Title") || tab_text.contains("4 "));
                } else {
                    assert!(layout.title_preview_rect.is_none());
                    assert!(!layout.preview_line_rects.is_empty());
                    let bottom_lines = harness::buffer_lines(terminal.backend().buffer());
                    let bottom_text: String = (layout.bottom_bar.y..layout.bottom_bar.bottom())
                        .map(|y| bottom_lines[usize::from(y)].as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    assert!(!bottom_text.contains("Title:"));
                    if w >= 60 {
                        assert!(
                            bottom_text.contains("4 Live Preview")
                                || bottom_text.contains("4 Preview")
                        );
                    } else {
                        assert!(bottom_text.contains("4 "));
                    }
                }
            }
        }
        app.set_tab(WorkbenchTab::StatusLine);

        // 2. Settings modal (',')
        let settings_buf = run_headless_events(&mut app, w, h, &[key(KeyCode::Char(','))]);
        let settings_text = harness::buffer_text(&settings_buf);
        if expected_mode == LayoutMode::TooSmall {
            assert!(settings_text.contains("Terminal too small"));
        } else {
            let layout = app.last_layout.as_ref().unwrap();
            assert_layout_non_overlapping(layout, expected_mode);
            assert!(rect_within(app.settings.window_rect, layout.middle_area));
            assert!(app.settings.window_rect.width > 0 && app.settings.window_rect.height > 0);
            assert!(settings_text.contains("Settings"));
        }
        let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Esc)]);

        // 3. Help modal ('?')
        let help_buf = run_headless_events(&mut app, w, h, &[key(KeyCode::Char('?'))]);
        let help_text = harness::buffer_text(&help_buf);
        if expected_mode == LayoutMode::TooSmall {
            assert!(help_text.contains("Terminal too small"));
        } else {
            let layout = app.last_layout.as_ref().unwrap();
            assert_layout_non_overlapping(layout, expected_mode);
            if let ActiveDialog::Help(ref dlg) = app.dialogs.active {
                assert!(rect_within(dlg.window_rect, layout.area));
                assert!(dlg.window_rect.width > 0 && dlg.window_rect.height > 0);
            } else {
                panic!("expected Help dialog");
            }
            assert!(help_text.contains("Help"));
        }
        let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Esc)]);

        // 4. Import/Export modal ('E')
        let ie_buf = run_headless_events(&mut app, w, h, &[key(KeyCode::Char('E'))]);
        let ie_text = harness::buffer_text(&ie_buf);
        if expected_mode == LayoutMode::TooSmall {
            assert!(ie_text.contains("Terminal too small"));
        } else {
            let layout = app.last_layout.as_ref().unwrap();
            assert_layout_non_overlapping(layout, expected_mode);
            if let ActiveDialog::ImportExport(ref dlg) = app.dialogs.active {
                assert!(rect_within(dlg.window_rect, layout.area));
                assert!(dlg.window_rect.width > 0 && dlg.window_rect.height > 0);
            } else {
                panic!("expected ImportExport dialog");
            }
            assert!(ie_text.contains("Portable JSON"));
        }
        let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Esc)]);

        // 5. Quit Guard modal ('+' then 'q')
        let qg_buf = run_headless_events(
            &mut app,
            w,
            h,
            &[key(KeyCode::Char('+')), key(KeyCode::Char('q'))],
        );
        let qg_text = harness::buffer_text(&qg_buf);
        if expected_mode == LayoutMode::TooSmall {
            assert!(qg_text.contains("Terminal too small"));
        } else {
            let layout = app.last_layout.as_ref().unwrap();
            assert_layout_non_overlapping(layout, expected_mode);
            if let ActiveDialog::QuitGuard(ref dlg) = app.dialogs.active {
                assert!(rect_within(dlg.window_rect, layout.area));
                assert!(dlg.window_rect.width > 0 && dlg.window_rect.height > 0);
            } else {
                panic!("expected QuitGuard dialog");
            }
            assert!(qg_text.contains("Save & Quit"));
        }

        // 6. CorruptOverwrite (F8) modal on degraded config
        let mut degraded = WorkbenchApp::from_env(Some(&bad_cfg_path), &env);
        let f8_buf = run_headless_events(&mut degraded, w, h, &[key(KeyCode::F(8))]);
        let f8_text = harness::buffer_text(&f8_buf);
        if expected_mode == LayoutMode::TooSmall {
            assert!(f8_text.contains("Terminal too small"));
        } else {
            let layout = degraded.last_layout.as_ref().unwrap();
            assert_layout_non_overlapping(layout, expected_mode);
            if let ActiveDialog::CorruptOverwrite(ref dlg) = degraded.dialogs.active {
                assert!(rect_within(dlg.window_rect, layout.area));
                assert!(dlg.window_rect.width > 0 && dlg.window_rect.height > 0);
            } else {
                panic!("expected CorruptOverwrite dialog");
            }
            assert!(f8_text.contains(".corrupt."));
        }
    }

    // Minimum 40x12 viewport: non-overlapping, adaptive Title: collapses on non-WindowTitle
    // tabs while staying visible on WindowTitle, and Mock cycle controls remain clickable.
    {
        let mut min_app = WorkbenchApp::from_env(Some(&cfg_path), &env);
        min_app.welcome.open = false;
        let mut min_term = harness::create_test_terminal(40, 12);
        for tab in [
            WorkbenchTab::StatusLine,
            WorkbenchTab::WindowTitle,
            WorkbenchTab::Themes,
            WorkbenchTab::Host,
        ] {
            min_app.set_tab(tab);
            min_term
                .draw(|f| render_workbench_frame(f, &mut min_app))
                .expect("draw 40x12");
            let layout = min_app.last_layout.as_ref().unwrap();
            assert_layout_non_overlapping(layout, LayoutMode::CompactOverlay);
            let text = harness::buffer_text(min_term.backend().buffer());
            if tab == WorkbenchTab::WindowTitle {
                assert!(layout.title_preview_rect.is_some());
                assert!(text.contains("Title:"));
            } else {
                assert!(layout.title_preview_rect.is_none());
                assert!(!text.contains("Title:"));
            }
        }

        // Clicking mock_next_rect at 40x12 cycles scenario cleanly.
        let next_rect = min_app.last_layout.as_ref().unwrap().mock_next_rect;
        let before = min_app.mock_scenario;
        let _ = run_headless_events(
            &mut min_app,
            40,
            12,
            &[mouse(
                MouseEventKind::Down(MouseButton::Left),
                next_rect.x,
                next_rect.y,
            )],
        );
        assert_ne!(min_app.mock_scenario, before);

        // Degraded config at 40x12 keeps F8 banner at row 1 and middle_area.height >= 3.
        let mut deg_min = WorkbenchApp::from_env(Some(&bad_cfg_path), &env);
        min_term
            .draw(|f| render_workbench_frame(f, &mut deg_min))
            .expect("draw degraded 40x12");
        assert_layout_non_overlapping(
            deg_min.last_layout.as_ref().unwrap(),
            LayoutMode::CompactOverlay,
        );
    }

    // Narrow 80x24 Inspector overlay toggle/dismiss keeping Top Title and Bottom Status Line visible.
    let mut narrow_app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    narrow_app.welcome.open = false;
    let closed_buf = run_headless_events(&mut narrow_app, 80, 24, &[]);
    assert_eq!(
        narrow_app.last_layout.as_ref().unwrap().mode,
        LayoutMode::NarrowOverlay
    );
    assert!(!narrow_app.inspector_overlay_open);
    assert!(
        narrow_app
            .last_layout
            .as_ref()
            .unwrap()
            .inspector_pane
            .is_none()
    );
    let closed_text = harness::buffer_text(&closed_buf);
    assert!(!closed_text.contains("Title:"));
    assert!(closed_text.contains("4 Live Preview"));

    let open_buf = run_headless_events(&mut narrow_app, 80, 24, &[key(KeyCode::Char('i'))]);
    assert!(narrow_app.inspector_overlay_open);
    let open_layout = narrow_app.last_layout.as_ref().unwrap();
    let insp_rect = open_layout.inspector_pane.expect("overlay inspector rect");
    assert!(rect_within(insp_rect, open_layout.middle_area));
    let open_text = harness::buffer_text(&open_buf);
    assert!(open_text.contains("3 Inspector Overlay"));
    assert!(!open_text.contains("Title:"));
    assert!(open_text.contains("4 Live Preview"));

    let dismissed_buf = run_headless_events(&mut narrow_app, 80, 24, &[key(KeyCode::Esc)]);
    assert!(!narrow_app.inspector_overlay_open);
    assert!(
        narrow_app
            .last_layout
            .as_ref()
            .unwrap()
            .inspector_pane
            .is_none()
    );
    let dismissed_text = harness::buffer_text(&dismissed_buf);
    assert!(!dismissed_text.contains("3 Inspector Overlay"));
    assert!(!dismissed_text.contains("Title:"));
    assert!(dismissed_text.contains("4 Live Preview"));
}

fn run_binary_piped_isolated(
    args: &[&str],
    stdin_bytes: &[u8],
    home_dir: &Path,
    cfg_path: &Path,
) -> harness::PipedRunResult {
    let bin = env!("CARGO_BIN_EXE_agy-statusline");
    let mut cmd = Command::new(bin);
    cmd.env_clear()
        .env("HOME", home_dir)
        .env("USERPROFILE", home_dir)
        .env("XDG_CONFIG_HOME", home_dir.join(".config"))
        .env("XDG_CACHE_HOME", home_dir.join(".cache"))
        .env("AGY_STATUSLINE_CONFIG", cfg_path)
        .env(
            "AGY_STATUSLINE_HOST_SETTINGS",
            home_dir.join(".gemini/antigravity-cli/settings.json"),
        )
        .env("COLORTERM", "truecolor")
        .env("TERM", "xterm-256color")
        .env("PATH", "")
        .env("AGY_STATUSLINE_NERD_FONT", "0")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .unwrap_or_else(|err| panic!("failed to spawn {bin}: {err}"));
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(stdin_bytes).expect("write stdin");
    }
    let output = child.wait_with_output().expect("wait output");
    harness::PipedRunResult {
        exit_code: output.status.code(),
        stdout: String::from_utf8(output.stdout).expect("stdout utf8"),
        stderr: String::from_utf8(output.stderr).expect("stderr utf8"),
        duration: std::time::Duration::ZERO,
    }
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read src dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// Strips `//` line comments and nested `/* ... */` block comments while preserving string
/// and raw-string literals so doc-comment mentions do not trigger false positives.
fn strip_rust_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    while i < bytes.len() {
        // Line comment
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment (supports nesting)
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let mut depth = 1usize;
            i += 2;
            while i < bytes.len() && depth > 0 {
                if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if bytes[i] == b'\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
            continue;
        }
        // Raw string literal r#"..."# or br#"..."#
        if (bytes[i] == b'r' || (bytes[i] == b'b' && i + 1 < bytes.len() && bytes[i + 1] == b'r'))
            && let Some((raw_end, _)) = match_raw_string_start(bytes, i)
        {
            let mut j = i;
            let hashes = if bytes[i] == b'b' {
                raw_end - i - 3
            } else {
                raw_end - i - 2
            };
            while j < raw_end {
                out.push(bytes[j] as char);
                j += 1;
            }
            i = raw_end;
            while i < bytes.len() {
                if bytes[i] == b'"'
                    && i + hashes < bytes.len()
                    && bytes[i + 1..=i + hashes].iter().all(|&b| b == b'#')
                {
                    for k in 0..=hashes {
                        out.push(bytes[i + k] as char);
                    }
                    i += hashes + 1;
                    break;
                }
                let ch = src[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
            continue;
        }
        // Character or byte literal ('x', '"', '\'', '\x22', '\u{22}', b'"', etc.),
        // carefully distinguished from Rust lifetimes ('a, 'static).
        if bytes[i] == b'\''
            && let Some(char_end) = match_char_or_byte_literal_end(src, i)
        {
            out.push_str(&src[i..char_end]);
            i = char_end;
            continue;
        }
        // Standard string literal "..."
        if bytes[i] == b'"' {
            out.push('"');
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    let ch1 = src[i..].chars().next().unwrap();
                    out.push(ch1);
                    i += ch1.len_utf8();
                    if i < bytes.len() {
                        let ch2 = src[i..].chars().next().unwrap();
                        out.push(ch2);
                        i += ch2.len_utf8();
                    }
                    continue;
                }
                let ch = src[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
                if ch == '"' {
                    break;
                }
            }
            continue;
        }
        let ch = src[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn match_raw_string_start(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    let mut j = if bytes[start] == b'b' {
        start + 2
    } else {
        start + 1
    };
    while j < bytes.len() && bytes[j] == b'#' {
        j += 1;
    }
    if j < bytes.len() && bytes[j] == b'"' {
        Some((j + 1, j))
    } else {
        None
    }
}

/// If `src[start..]` begins with a Rust character literal (`'a'`, `'"'`, `'\''`, `'\x22'`,
/// `'\u{22}'`, etc. — also covers the `'...'` portion of `b'...'`), returns the byte index
/// immediately after the closing `'`. Returns `None` for lifetimes (`'a`, `'static`).
fn match_char_or_byte_literal_end(src: &str, start: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    if bytes.get(start) != Some(&b'\'') {
        return None;
    }
    let after_open = start + 1;
    let first = *bytes.get(after_open)?;
    if first == b'\\' {
        // Escaped character/byte literal: '\'', '\"', '\n', '\x7f', '\u{1f600}', etc.
        // Skip the backslash and escaped byte, then locate closing '\'' on the same line.
        let mut j = after_open + 2;
        let limit = (after_open + 20).min(bytes.len());
        while j < limit {
            if bytes[j] == b'\'' {
                return Some(j + 1);
            }
            if bytes[j] == b'\n' || bytes[j] == b'\r' {
                return None;
            }
            j += 1;
        }
        None
    } else if first != b'\'' && first != b'\n' && first != b'\r' {
        // Single unescaped scalar followed immediately by closing '\''.
        let ch = src[after_open..].chars().next()?;
        let close_idx = after_open + ch.len_utf8();
        if bytes.get(close_idx) == Some(&b'\'') {
            Some(close_idx + 1)
        } else {
            None
        }
    } else {
        None
    }
}

#[test]
fn e2e_piped_mode_terminal_isolation_and_tui_crate_boundary() {
    let tmp = TempDirGuard::new("piped-isolation");
    let healthy_cfg = tmp.path().join("healthy.json");
    let degraded_cfg = tmp.path().join("degraded.json");
    save_config(&healthy_cfg, &Config::default(), SaveOptions::default())
        .expect("write healthy config");
    fs::write(&degraded_cfg, "{corrupt json").expect("write degraded config");

    let payload = harness::read_payload_fixture("working.json");
    let forbidden_sequences = [
        "\x1b[?1049",
        "\x1b[?1000",
        "\x1b[?1002",
        "\x1b[?1003",
        "\x1b[?1006",
        "\x1b[?25l",
    ];

    let scenarios: [(&str, &[&str], &Path); 4] = [
        ("piped statusLine healthy", &[], &healthy_cfg),
        ("piped statusLine degraded", &[], &degraded_cfg),
        ("piped --title healthy", &["--title"], &healthy_cfg),
        ("piped --title degraded", &["--title"], &degraded_cfg),
    ];

    for (label, args, cfg) in scenarios {
        let res = run_binary_piped_isolated(args, &payload, tmp.path(), cfg);
        assert_eq!(
            res.exit_code,
            Some(0),
            "{label} failed with stderr: {}",
            res.stderr
        );
        assert!(
            !res.stdout.trim().is_empty(),
            "{label} produced empty stdout"
        );
        for seq in forbidden_sequences {
            assert!(
                !res.stdout.contains(seq),
                "{label} stdout contained forbidden TUI escape {seq:?}: {:?}",
                res.stdout
            );
            assert!(
                !res.stderr.contains(seq),
                "{label} stderr contained forbidden TUI escape {seq:?}: {:?}",
                res.stderr
            );
        }
        harness::assert_no_terminal_control_sequences(&res.stdout)
            .unwrap_or_else(|e| panic!("{label} stdout control seq error: {e}"));
        harness::assert_no_terminal_control_sequences(&res.stderr)
            .unwrap_or_else(|e| panic!("{label} stderr control seq error: {e}"));
        if args == ["--title"] {
            harness::assert_plain_text_title(&res.stdout)
                .unwrap_or_else(|e| panic!("{label} plain title error: {e}"));
        }
    }

    // Self-test for `strip_rust_comments`: verifies char/byte/string/raw-string literals and
    // lifetimes stay synchronized while `//` and nested `/* /* ... */ */` comments are stripped.
    let probe_src = r#"
// comment mentioning ratatui and crossterm
/* outer /* nested crossterm::event */ still comment ratatui::Terminal */
fn demo<'a>(_x: &'static str) {
    let q = '"';
    let b = b'"';
    let esc = '\'';
    let besc = b'\'';
    let hex = '\x22';
    let uni = '\u{22}';
    let s = "/*";
    let t = "//";
    use ratatui::Terminal;
    use crossterm::event;
    let _ = (q, b, esc, besc, hex, uni, s, t);
}
"#;
    let stripped_probe = strip_rust_comments(probe_src);
    assert!(
        !stripped_probe.contains("comment mentioning"),
        "line comment was not stripped: {stripped_probe}"
    );
    assert!(
        !stripped_probe.contains("nested crossterm"),
        "nested block comment was not stripped: {stripped_probe}"
    );
    assert!(
        stripped_probe.contains("use ratatui::Terminal;"),
        "quote sync broke after char/byte/string literals: {stripped_probe}"
    );
    assert!(
        stripped_probe.contains("use crossterm::event;"),
        "quote sync broke after char/byte/string literals: {stripped_probe}"
    );

    // Static TUI crate boundary check: zero non-comment `ratatui` / `crossterm` references outside `src/tui/`.
    let src_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let tui_root = src_root.join("tui");
    let mut rs_files = Vec::new();
    collect_rs_files(&src_root, &mut rs_files);
    assert!(!rs_files.is_empty());

    let mut checked_non_tui_files = 0usize;
    for path in rs_files {
        if path.starts_with(&tui_root) {
            continue;
        }
        checked_non_tui_files += 1;
        let raw = fs::read_to_string(&path).expect("read src file");
        let code = strip_rust_comments(&raw);
        for forbidden in ["ratatui", "crossterm"] {
            assert!(
                !code.contains(forbidden),
                "TUI crate boundary violation: {path:?} references `{forbidden}` outside src/tui/"
            );
        }
    }
    assert!(checked_non_tui_files > 0);
}

#[test]
fn e2e_journey_inspector_label_empty_override_reset_and_save_reload() {
    use agy_statusline::config::WidgetInstance;

    let tmp = TempDirGuard::new("journey-inspector-labels");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());

    let mut initial_cfg = Config::default();
    initial_cfg.lines[0].widgets = vec![
        WidgetInstance::new(widget_ids::CONTEXT_WINDOW),
        WidgetInstance::new(widget_ids::MEMORY),
        WidgetInstance::new(widget_ids::CLI_VERSION),
    ];
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut initial_cfg);
    save_config(&cfg_path, &initial_cfg, SaveOptions::default()).expect("seed config");

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!app.welcome.open);

    // 1. Inspect `context_window` (#0): default `ctx (default)`, edit to `"CTX"`.
    app.inspector.inspect_bar_widget(0, 0);
    let init_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    let init_text = harness::buffer_text(&init_buf);
    assert!(init_text.contains("ctx (default)"));
    assert!(init_text.contains("ctx "));

    let cw_rows = build_inspector_rows(&app);
    let cw_label_row = cw_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabel))
        .expect("CommonLabel row");
    app.inspector.selected_row = cw_label_row;
    let cw_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Enter),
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
    let cw_text = harness::buffer_text(&cw_buf);
    assert!(cw_text.contains("label ") && cw_text.contains("CTX"));
    assert!(cw_text.contains("CTX "));
    assert!(app.last_rendered_status.lines[0].plain.contains("CTX "));
    assert!(!app.last_rendered_status.lines[0].plain.contains("ctx "));

    // 2. Inspect `memory` (#1): default `RAM (default)`, clear to `""` to hide label.
    app.inspector.inspect_bar_widget(0, 1);
    let mem_rows = build_inspector_rows(&app);
    let mem_label_row = mem_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabel))
        .expect("CommonLabel row");
    let mem_init_buf = run_headless_events(&mut app, 160, 45, &[]);
    assert!(harness::buffer_text(&mem_init_buf).contains("RAM (default)"));
    assert!(app.last_rendered_status.lines[0].plain.contains("RAM "));

    app.inspector.selected_row = mem_label_row;
    let mem_hidden_buf = run_headless_events(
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
    assert_eq!(app.config.lines[0].widgets[1].label.as_deref(), Some(""));
    let mem_hidden_text = harness::buffer_text(&mem_hidden_buf);
    assert!(mem_hidden_text.contains("(hidden)"));
    assert!(!app.last_rendered_status.lines[0].plain.contains("RAM"));

    // 3. Inspect `cli_version` (#2): clear `prefix` ("v") to `""`, live preview switches v2.4.0 -> 2.4.0.
    app.inspector.inspect_bar_widget(0, 2);
    let cv_rows = build_inspector_rows(&app);
    let prefix_row = cv_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionText { key: "prefix", .. }))
        .expect("cli_version prefix OptionText row");
    assert!(app.last_rendered_status.lines[0].plain.contains("v2.4.0"));

    app.inspector.selected_row = prefix_row;
    let cv_cleared_buf = run_headless_events(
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
        app.config.lines[0].widgets[2].options.get("prefix"),
        Some(&json!(""))
    );
    let cv_cleared_text = harness::buffer_text(&cv_cleared_buf);
    assert!(cv_cleared_text.contains("Prefix") && cv_cleared_text.contains("(v)"));
    assert!(app.last_rendered_status.lines[0].plain.contains("2.4.0"));
    assert!(!app.last_rendered_status.lines[0].plain.contains("v2.4.0"));

    // 4. Save via Ctrl+S, inspect serialized JSON, and relaunch from disk.
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('s')]);
    assert!(!app.is_dirty());
    let raw_json: Value =
        serde_json::from_str(&fs::read_to_string(&cfg_path).expect("read saved json"))
            .expect("parse saved json");
    assert_eq!(raw_json["lines"][0]["widgets"][0]["label"], json!("CTX"));
    assert_eq!(raw_json["lines"][0]["widgets"][1]["label"], json!(""));
    assert_eq!(
        raw_json["lines"][0]["widgets"][2]["options"]["prefix"],
        json!("")
    );

    let mut relaunched = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!relaunched.welcome.open);
    assert_eq!(relaunched.config, app.config);
    let _ = run_headless_events(&mut relaunched, 160, 45, &[]);
    assert!(
        relaunched.last_rendered_status.lines[0]
            .plain
            .contains("CTX ")
    );
    assert!(
        !relaunched.last_rendered_status.lines[0]
            .plain
            .contains("RAM")
    );
    assert!(
        relaunched.last_rendered_status.lines[0]
            .plain
            .contains("2.4.0")
    );
    assert!(
        !relaunched.last_rendered_status.lines[0]
            .plain
            .contains("v2.4.0")
    );

    // 5. Activate [Reset label] on `context_window` and `memory`, save, and verify clean reload.
    relaunched.inspector.inspect_bar_widget(0, 0);
    let r_cw_rows = build_inspector_rows(&relaunched);
    let r_cw_reset = r_cw_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabelReset))
        .expect("CommonLabelReset");
    relaunched.inspector.selected_row = r_cw_reset;
    let reset_cw_buf = run_headless_events(
        &mut relaunched,
        160,
        45,
        &[key(KeyCode::Char('3')), key(KeyCode::Enter)],
    );
    assert_eq!(relaunched.config.lines[0].widgets[0].label, None);
    assert!(harness::buffer_text(&reset_cw_buf).contains("ctx (default)"));
    assert!(
        relaunched.last_rendered_status.lines[0]
            .plain
            .contains("ctx ")
    );

    relaunched.inspector.inspect_bar_widget(0, 1);
    let r_mem_rows = build_inspector_rows(&relaunched);
    let r_mem_reset = r_mem_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabelReset))
        .expect("CommonLabelReset");
    relaunched.inspector.selected_row = r_mem_reset;
    let reset_mem_buf = run_headless_events(&mut relaunched, 160, 45, &[key(KeyCode::Enter)]);
    assert_eq!(relaunched.config.lines[0].widgets[1].label, None);
    assert!(harness::buffer_text(&reset_mem_buf).contains("RAM (default)"));
    assert!(
        relaunched.last_rendered_status.lines[0]
            .plain
            .contains("RAM ")
    );

    let _ = run_headless_events(&mut relaunched, 160, 45, &[ctrl_key('s')]);
    let reloaded = load_config(&cfg_path);
    assert_eq!(reloaded.status, ConfigStatus::Healthy);
    assert_eq!(reloaded.config, relaunched.config);
    let reset_json: Value =
        serde_json::from_str(&fs::read_to_string(&cfg_path).expect("read reset json"))
            .expect("parse reset json");
    assert!(reset_json["lines"][0]["widgets"][0].get("label").is_none());
    assert!(reset_json["lines"][0]["widgets"][1].get("label").is_none());
}

#[test]
fn e2e_journey_quota_window_notice_footer_dynamic_label_save_and_reload() {
    use agy_statusline::config::WidgetInstance;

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

    let tmp = TempDirGuard::new("journey-quota-inspector");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());

    let mut initial_cfg = Config::default();
    initial_cfg.lines[0].widgets = vec![
        WidgetInstance::new(widget_ids::AGENT_STATE),
        WidgetInstance::new(widget_ids::QUOTA),
    ];
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut initial_cfg);
    save_config(&cfg_path, &initial_cfg, SaveOptions::default()).expect("seed config");

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!app.welcome.open);

    // Inspect `quota` on line 0 #1 and focus Inspector ('3').
    app.inspector.inspect_bar_widget(0, 1);
    let rows = build_inspector_rows(&app);
    let window_row = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionEnum { key: "window", .. }))
        .expect("quota window row");
    let label_row = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::CommonLabel))
        .expect("quota CommonLabel row");

    app.inspector.selected_row = window_row;
    let init_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    let init_text = harness::buffer_text(&init_buf);
    let init_norm = inspector_norm_text(&app, &init_buf);
    assert!(init_norm.contains(
        "\"5h\"/\"weekly\" filter matching windows and hide if absent on windowed payloads; \"any\" picks lowest remaining in active family."
    ));
    assert!(init_text.contains("5h (default)"));
    assert!(
        app.last_rendered_status.lines[0]
            .plain
            .contains("5h 84% (3h15m)")
    );

    // Toggle window -> "weekly": notice remains, CommonLabel updates to 7d (default), preview -> 7d 79% (4d).
    let weekly_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('l'))]);
    let weekly_text = harness::buffer_text(&weekly_buf);
    let weekly_norm = inspector_norm_text(&app, &weekly_buf);
    assert_eq!(
        app.config.lines[0].widgets[1]
            .options
            .get("window")
            .and_then(Value::as_str),
        Some("weekly")
    );
    assert!(weekly_norm.contains(
        "\"5h\"/\"weekly\" filter matching windows and hide if absent on windowed payloads; \"any\" picks lowest remaining in active family."
    ));
    assert!(weekly_text.contains("7d (default)"));
    assert!(
        app.last_rendered_status.lines[0]
            .plain
            .contains("7d 79% (4d)")
    );

    // Move to CommonLabel -> footer explains label override/hide; clear to "" to hide label.
    app.inspector.selected_row = label_row;
    let label_focus_buf = run_headless_events(&mut app, 160, 45, &[]);
    let label_focus_norm = inspector_norm_text(&app, &label_focus_buf);
    assert!(label_focus_norm.contains(
        "Override display label; submit empty text to hide default label (Reset restores default)."
    ));
    let hidden_buf = run_headless_events(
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
    assert_eq!(app.config.lines[0].widgets[1].label.as_deref(), Some(""));
    assert!(harness::buffer_text(&hidden_buf).contains("(hidden)"));
    assert!(app.last_rendered_status.lines[0].plain.contains("79% (4d)"));
    assert!(!app.last_rendered_status.lines[0].plain.contains("7d "));

    // Save via Ctrl+S, verify disk JSON, and relaunch.
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('s')]);
    assert!(!app.is_dirty());
    let saved_json: Value =
        serde_json::from_str(&fs::read_to_string(&cfg_path).expect("read saved json"))
            .expect("parse saved json");
    assert_eq!(
        saved_json["lines"][0]["widgets"][1]["options"]["window"],
        json!("weekly")
    );
    assert_eq!(saved_json["lines"][0]["widgets"][1]["label"], json!(""));

    let mut relaunched = WorkbenchApp::from_env(Some(&cfg_path), &env);
    let _ = run_headless_events(&mut relaunched, 160, 45, &[]);
    assert!(
        relaunched.last_rendered_status.lines[0]
            .plain
            .contains("79% (4d)")
    );
    assert!(
        !relaunched.last_rendered_status.lines[0]
            .plain
            .contains("7d ")
    );
}

#[test]
fn e2e_journey_inspector_duplicate_quota_pairs_5h_and_weekly_save_and_reload() {
    use agy_statusline::config::WidgetInstance;

    let tmp = TempDirGuard::new("journey-duplicate-quota");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());

    let mut initial_cfg = Config::default();
    initial_cfg.lines[0].widgets = vec![
        WidgetInstance::new(widget_ids::AGENT_STATE),
        WidgetInstance::new(widget_ids::QUOTA),
    ];
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut initial_cfg);
    save_config(&cfg_path, &initial_cfg, SaveOptions::default()).expect("seed config");

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    app.inspector
        .inspect_gallery_widget(widget_ids::QUOTA.to_owned());
    let draft_buf = run_headless_events(&mut app, 160, 45, &[]);
    assert!(harness::buffer_text(&draft_buf).contains("Draft: Quota (Gallery)"));

    // Inspect placed `quota` on line 0 #1, duplicate via `[+ Duplicate]`, and set copy to `weekly`.
    app.select_line(0);
    app.selected_bar_widget = Some((0, 1));
    app.inspector.inspect_bar_widget(0, 1);
    let placed_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    let placed_text = harness::buffer_text(&placed_buf);
    assert!(placed_text.contains("Placed: Quota (Line 1 #2)"));
    assert!(placed_text.contains("+ Duplicate"));
    assert!(!placed_text.contains("( + Duplicate )"));

    let dup_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Enter)]);
    assert!(harness::buffer_text(&dup_buf).contains("Placed: Quota (Line 1 #3)"));
    assert_eq!(app.config.lines[0].widgets.len(), 3);
    assert_eq!(app.selected_bar_widget, Some((0, 2)));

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

    // Save with Ctrl+S and relaunch to confirm both quota instances persist cleanly.
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('s')]);
    assert!(!app.is_dirty());

    let mut relaunched = WorkbenchApp::from_env(Some(&cfg_path), &env);
    let _ = run_headless_events(&mut relaunched, 160, 45, &[]);
    assert_eq!(relaunched.config.lines[0].widgets.len(), 3);
    assert!(
        relaunched.last_rendered_status.lines[0]
            .plain
            .contains("5h 84% (3h15m)")
    );
    assert!(
        relaunched.last_rendered_status.lines[0]
            .plain
            .contains("7d 79% (4d)")
    );
}

#[test]
fn e2e_journey_nerd_font_chrome_and_welcome_layout_color_composition() {
    let tmp = TempDirGuard::new("journey-nf-welcome-compose");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());
    let nf_icons = TuiIcons::for_nerd_font(true);

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(app.welcome.open);
    let original = app.config.clone();

    // Welcome begins in UTF-8 rounded mode with StarterPreset and StarterColor at Keep Current.
    let ascii_welcome = run_headless_events(&mut app, 160, 45, &[]);
    let ascii_welcome_text = harness::buffer_text(&ascii_welcome);
    assert!(
        ascii_welcome_text.contains("Starter Preset")
            && ascii_welcome_text.contains("\u{2039} Keep Current \u{203a}")
    );
    assert!(
        ascii_welcome_text.contains("Starter Color")
            && ascii_welcome_text.contains("\u{2039} Keep Current \u{203a}")
    );
    assert!(!ascii_welcome_text.contains(nf_icons.tab_status_line));

    let rows = build_welcome_rows();
    let preset_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StarterPreset))
        .unwrap();
    let color_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StarterColor))
        .unwrap();
    let nf_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::NerdFont))
        .unwrap();
    let start_idx = rows
        .iter()
        .position(|r| matches!(r, WelcomeRow::StartEditing))
        .unwrap();

    // Choose Detailed (index 4) + Kanagawa Wave (index 1) + Nerd Font On.
    app.welcome.selected_row = preset_idx;
    let _ = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::Right),
            key(KeyCode::Right),
            key(KeyCode::Right),
            key(KeyCode::Right),
        ],
    );
    app.welcome.selected_row = color_idx;
    let _ = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Right)]);
    app.welcome.selected_row = nf_idx;
    let nf_welcome = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Right)]);
    let nf_welcome_text = harness::buffer_text(&nf_welcome);
    assert!(nf_welcome_text.contains(&format!(
        "{}PREVIEW: Detailed + Kanagawa Wave{}",
        nf_icons.pill_left, nf_icons.pill_right
    )));
    assert!(nf_welcome_text.contains(nf_icons.tab_status_line));
    assert!(nf_welcome_text.contains(nf_icons.swatch_dot));
    assert!(nf_welcome_text.contains(nf_icons.toggle_off));

    // Dismiss Welcome -> commits Detailed + Kanagawa Wave atomically with NerdFontMode::On.
    let start_rect = app
        .welcome
        .row_rects
        .iter()
        .find(|(idx, _)| *idx == start_idx)
        .unwrap()
        .1;
    let main_nf_buf = run_headless_events(&mut app, 160, 45, &[click_rect_center(start_rect)]);
    assert!(!app.welcome.open);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::On);
    assert_eq!(app.config.globals.palette, Some(palette_kanagawa_wave()));
    assert_ne!(app.config.lines, original.lines);
    let main_nf_text = harness::buffer_text(&main_nf_buf);
    assert!(main_nf_text.contains(nf_icons.tab_status_line));
    assert!(main_nf_text.contains(nf_icons.tab_settings));
    assert!(main_nf_text.contains(nf_icons.search));

    // Check [Themes] in Nerd Font mode shows `● ● ● ● ●` swatches and Nerd Font pointer.
    let themes_nf_buf = run_headless_events(
        &mut app,
        160,
        45,
        &[
            key(KeyCode::F(4)),
            key(KeyCode::Char('f')),
            key(KeyCode::Char('f')),
        ],
    );
    let themes_nf_text = harness::buffer_text(&themes_nf_buf);
    assert!(themes_nf_text.contains(nf_icons.pointer));
    assert!(themes_nf_text.contains(&format!(
        "{} {} {} {} {}",
        nf_icons.swatch_dot,
        nf_icons.swatch_dot,
        nf_icons.swatch_dot,
        nf_icons.swatch_dot,
        nf_icons.swatch_dot
    )));

    // Switch Nerd Font -> Off via Settings (',') -> restores ASCII chrome parity everywhere.
    let mut off_events = vec![key(KeyCode::Char(','))];
    off_events.extend(settings_nav_events(
        settings_row_index(&SettingsRow::PrefWelcomeDismissed),
        settings_row_index(&SettingsRow::GlobalNerdFont),
    ));
    off_events.push(key(KeyCode::Char('l'))); // On -> Off
    off_events.push(key(KeyCode::Esc));
    let ascii_themes_buf = run_headless_events(&mut app, 160, 45, &off_events);
    assert_eq!(app.config.globals.nerd_font, NerdFontMode::Off);
    assert!(!app.resolved_nerd_font());
    let ascii_themes_text = harness::buffer_text(&ascii_themes_buf);
    assert!(!ascii_themes_text.contains(nf_icons.tab_status_line));
    assert!(!ascii_themes_text.contains(nf_icons.pointer));
    assert!(ascii_themes_text.contains(TuiIcons::for_nerd_font(false).pointer));
    assert!(ascii_themes_text.contains("● ● ● ● ●"));
}

#[test]
fn e2e_journey_inspector_three_state_icon_nerd_font_save_reload_and_restore() {
    use agy_statusline::config::WidgetInstance;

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

    let tmp = TempDirGuard::new("journey-three-state-icon");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());

    let mut initial_cfg = Config::default();
    initial_cfg.globals.nerd_font = NerdFontMode::On;
    initial_cfg.lines[0].widgets = vec![
        WidgetInstance::new(widget_ids::AGENT_STATE),
        WidgetInstance::new(widget_ids::MODEL),
    ];
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut initial_cfg);
    save_config(&cfg_path, &initial_cfg, SaveOptions::default()).expect("seed config");

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!app.welcome.open);

    // 1. Under NerdFontMode::On, `agent_state` starts with Default (\u{f135}) and `model` with \u{f2db}.
    app.inspector.inspect_bar_widget(0, 0);
    let rows = build_inspector_rows(&app);
    let icon_row = rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionGlyph { key: "icon", .. }))
        .expect("agent_state icon row");
    app.inspector.selected_row = icon_row;

    let init_buf = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
    let init_insp = inspector_pane_text(&app, &init_buf);
    assert!(
        init_insp.contains("Icon") && init_insp.contains("\u{2039} Default (\u{f135}) \u{203a}")
    );
    assert!(init_insp.contains("\u{f135} WORKING"));
    assert!(app.last_rendered_status.lines[0].plain.contains('\u{f135}'));
    assert!(app.last_rendered_status.lines[0].plain.contains('\u{f2db}'));

    // 2. Step `Icon` to `None` -> removes Nerd Font icon from both Inspector preview and Live Preview.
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
    assert!(app.last_rendered_status.lines[0].plain.contains('\u{f2db}'));

    // 3. Save via Ctrl+S, inspect serialized JSON, and reload from disk.
    let _ = run_headless_events(&mut app, 160, 45, &[ctrl_key('s')]);
    assert!(!app.is_dirty());
    let saved_json: Value =
        serde_json::from_str(&fs::read_to_string(&cfg_path).expect("read saved json"))
            .expect("parse saved json");
    assert_eq!(
        saved_json["lines"][0]["widgets"][0]["options"]["icon"],
        json!("")
    );
    assert!(
        saved_json["lines"][0]["widgets"][1]
            .get("options")
            .and_then(|o| o.get("icon"))
            .is_none()
    );

    let mut relaunched = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!relaunched.welcome.open);
    assert_eq!(relaunched.config, app.config);

    // Inspect reloaded `agent_state`: still `None`, still suppresses \u{f135} in both previews.
    relaunched.inspector.inspect_bar_widget(0, 0);
    let r_rows = build_inspector_rows(&relaunched);
    let r_icon_row = r_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionGlyph { key: "icon", .. }))
        .expect("reloaded icon row");
    relaunched.inspector.selected_row = r_icon_row;
    let reloaded_as_buf = run_headless_events(&mut relaunched, 160, 45, &[key(KeyCode::Char('3'))]);
    let reloaded_as_insp = inspector_pane_text(&relaunched, &reloaded_as_buf);
    assert!(reloaded_as_insp.contains("\u{2039} None \u{203a}"));
    assert!(!reloaded_as_insp.contains('\u{f135}'));
    assert!(
        !relaunched.last_rendered_status.lines[0]
            .plain
            .contains('\u{f135}')
    );
    assert!(
        relaunched.last_rendered_status.lines[0]
            .plain
            .contains('\u{f2db}')
    );

    // Inspect reloaded `model` (omitted `options["icon"]`): shows `Default (\u{f2db})`.
    relaunched.inspector.inspect_bar_widget(0, 1);
    let m_rows = build_inspector_rows(&relaunched);
    relaunched.inspector.selected_row = m_rows
        .iter()
        .position(|r| matches!(r, InspectorRow::OptionGlyph { key: "icon", .. }))
        .expect("model icon row");
    let reloaded_model_buf = run_headless_events(&mut relaunched, 160, 45, &[]);
    assert!(
        inspector_pane_text(&relaunched, &reloaded_model_buf)
            .contains("\u{2039} Default (\u{f2db}) \u{203a}")
    );

    // 4. Step `agent_state` back from `None` -> `Default` ('h') -> restores \u{f135} cleanly.
    relaunched.inspector.inspect_bar_widget(0, 0);
    relaunched.inspector.selected_row = r_icon_row;
    let restored_buf = run_headless_events(&mut relaunched, 160, 45, &[key(KeyCode::Char('h'))]);
    assert!(
        !relaunched.config.lines[0].widgets[0]
            .options
            .contains_key("icon")
    );
    let restored_insp = inspector_pane_text(&relaunched, &restored_buf);
    assert!(
        restored_insp.contains("Icon")
            && restored_insp.contains("\u{2039} Default (\u{f135}) \u{203a}")
    );
    assert!(restored_insp.contains("\u{f135} WORKING"));
    assert!(
        relaunched.last_rendered_status.lines[0]
            .plain
            .contains('\u{f135}')
    );

    // Save and confirm omitted icon persists cleanly.
    let _ = run_headless_events(&mut relaunched, 160, 45, &[ctrl_key('s')]);
    let reloaded_cfg = load_config(&cfg_path);
    assert_eq!(reloaded_cfg.status, ConfigStatus::Healthy);
    assert!(
        !reloaded_cfg.config.lines[0].widgets[0]
            .options
            .contains_key("icon")
    );
}

#[test]
fn e2e_separated_live_preview_reference_toggle_and_themes_auto_reveal_matrix() {
    let tmp = TempDirGuard::new("separated-preview-e2e");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());

    let mut cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).expect("seed config");

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    assert!(!app.welcome.open);
    assert!(!app.show_preview_reference);

    // Toggle Reference via 'v' on StatusLine -> renders Ref Title │ without populating title_bar_spans.
    let sl_ref_buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('v'))]);
    assert!(harness::buffer_text(&sl_ref_buf).contains("Ref Title │"));
    assert!(app.title_bar_spans.is_empty());

    // Switch to WindowTitle -> shows clickable Title: and dimmed Ref Bar │ ..., and click ref_toggle_rect to turn OFF.
    let wt_ref_buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Tab)]);
    let wt_ref_text = harness::buffer_text(&wt_ref_buf);
    assert!(wt_ref_text.contains("4 Title Preview"));
    assert!(wt_ref_text.contains("Title:"));
    assert!(wt_ref_text.contains("Ref Bar │"));
    assert!(!app.title_bar_spans.is_empty());

    let ref_btn = app.last_layout.as_ref().unwrap().ref_toggle_rect;
    let wt_off_buf = run_headless_events(&mut app, 120, 35, &[click_rect_center(ref_btn)]);
    assert!(!app.show_preview_reference);
    assert!(!harness::buffer_text(&wt_off_buf).contains("Ref Bar │"));

    // Verify non-overlapping geometry with Reference ON and OFF across all canonical viewports.
    for (w, h, mode) in [
        (160, 45, LayoutMode::WideSplit),
        (120, 35, LayoutMode::MediumSplit),
        (80, 24, LayoutMode::NarrowOverlay),
        (60, 20, LayoutMode::CompactOverlay),
        (40, 12, LayoutMode::CompactOverlay),
    ] {
        for tab in [WorkbenchTab::StatusLine, WorkbenchTab::WindowTitle] {
            app.set_tab(tab);
            for ref_on in [false, true] {
                app.show_preview_reference = ref_on;
                let _ = run_headless_events(&mut app, w, h, &[]);
                assert_layout_non_overlapping(app.last_layout.as_ref().unwrap(), mode);
            }
        }
    }

    // Verify [Themes] auto-reveal on LinesAndTitle and automatic revert when leaving Themes.
    app.show_preview_reference = false;
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::F(4))]);
    let paired_idx = app
        .themes
        .catalog
        .presets
        .iter()
        .position(|p| p.title.is_some())
        .expect("paired title preset");
    app.themes.selected_preset = paired_idx;
    let lt_rect = app
        .themes
        .scope_rects
        .iter()
        .find(|(m, _)| *m == ThemeApplyMode::LinesAndTitle)
        .unwrap()
        .1;
    let auto_buf = run_headless_events(&mut app, 120, 35, &[click_rect_center(lt_rect)]);
    assert!(harness::buffer_text(&auto_buf).contains("● Title Ref (auto)"));
    assert!(harness::buffer_text(&auto_buf).contains("Ref Title │"));
    let left_buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Tab)]);
    assert!(!harness::buffer_text(&left_buf).contains("Ref Title │"));
}

#[test]
fn e2e_option_a_rounded_chrome_nerd_font_parity_across_viewport_matrix() {
    let tmp = TempDirGuard::new("option-a-matrix");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());

    let mut cfg = Config::default();
    WorkbenchPrefs {
        welcome_dismissed: true,
        ..WorkbenchPrefs::default()
    }
    .write_to_config(&mut cfg);
    save_config(&cfg_path, &cfg, SaveOptions::default()).expect("seed config");

    let viewports = [
        (40, 12, LayoutMode::CompactOverlay),
        (60, 20, LayoutMode::CompactOverlay),
        (80, 24, LayoutMode::NarrowOverlay),
        (120, 35, LayoutMode::MediumSplit),
        (160, 45, LayoutMode::WideSplit),
    ];

    for nerd_mode in [NerdFontMode::Off, NerdFontMode::On] {
        let nf_icons = TuiIcons::for_nerd_font(true);
        for &(w, h, expected_mode) in &viewports {
            let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
            app.config.globals.nerd_font = nerd_mode;
            app.welcome.open = false;

            for tab in [
                WorkbenchTab::StatusLine,
                WorkbenchTab::WindowTitle,
                WorkbenchTab::Themes,
                WorkbenchTab::Host,
            ] {
                app.set_tab(tab);
                let buf = run_headless_events(&mut app, w, h, &[]);
                let layout = app.last_layout.as_ref().expect("layout");
                assert_layout_non_overlapping(layout, expected_mode);
                assert!(layout.middle_area.height >= 3);

                let text = harness::buffer_text(&buf);
                assert!(
                    text.contains('╭')
                        && text.contains('╮')
                        && text.contains('╰')
                        && text.contains('╯'),
                    "expected rounded borders at {w}x{h} {tab:?} {nerd_mode:?}"
                );
                assert!(
                    !text.contains('┌')
                        && !text.contains('┐')
                        && !text.contains('└')
                        && !text.contains('┘'),
                    "unexpected plain sharp corners at {w}x{h} {tab:?} {nerd_mode:?}"
                );

                // Footer uses middle-dot `·` separators on wide enough viewports.
                if w >= 60 {
                    let footer_row = &harness::buffer_lines(&buf)[usize::from(layout.footer.y)];
                    assert!(
                        footer_row.contains(" \u{00b7} "),
                        "expected ·-delimited footer at {w}x{h}, got: {footer_row:?}"
                    );
                }

                // Active tab renders 1-cell Nerd Font rounded pill caps when `show_tab_icons` is true.
                let active_rect = layout
                    .tab_rects
                    .iter()
                    .find(|(t, _)| *t == tab)
                    .expect("active tab rect")
                    .1;
                if layout.show_tab_icons && active_rect.width >= 4 {
                    assert_eq!(
                        buf[(active_rect.x, active_rect.y)].symbol(),
                        nf_icons.pill_left,
                        "expected left Nerd Font pill cap on {tab:?} at {w}x{h}"
                    );
                    assert_eq!(
                        buf[(active_rect.right() - 1, active_rect.y)].symbol(),
                        nf_icons.pill_right,
                        "expected right Nerd Font pill cap on {tab:?} at {w}x{h}"
                    );
                }
            }

            // Clicking the rightmost edge of Settings button opens Settings cleanly in both modes.
            let settings_rect = app.last_layout.as_ref().unwrap().settings_button_rect;
            if settings_rect.width > 0 {
                let _ = run_headless_events(
                    &mut app,
                    w,
                    h,
                    &[mouse(
                        MouseEventKind::Down(MouseButton::Left),
                        settings_rect.right().saturating_sub(1),
                        settings_rect.y,
                    )],
                );
                assert!(
                    app.settings.open,
                    "clicking Settings right edge failed at {w}x{h} {nerd_mode:?}"
                );
            }
        }
    }
}

#[test]
fn e2e_visual_color_picker_inspector_and_settings_full_workflow() {
    use agy_statusline::tui::ColorPickerTab;

    let tmp = TempDirGuard::new("visual-color-picker-e2e");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());

    let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
    app.welcome.open = false;
    // Attach Kanagawa Wave palette so Swatches tab exposes Theme Palette swatches.
    app.config.globals.palette = Some(palette_kanagawa_wave());
    app.mark_saved();
    app.history.clear();

    // 1. Inspect placed status-line widget 0 and locate its single Foreground ColorRow.
    app.inspector.inspect_bar_widget(0, 0);
    app.focus_section(WorkbenchSection::Inspector);
    let rows = build_inspector_rows(&app);
    let fg_row = rows
        .iter()
        .position(|r| {
            matches!(
                r,
                InspectorRow::ColorRow {
                    slot: ColorSlot::Fg,
                    ..
                }
            )
        })
        .expect("Foreground ColorRow");
    app.inspector.selected_row = fg_row;
    let initial_buf = run_headless_events(&mut app, 120, 35, &[]);
    let initial_text = harness::buffer_text(&initial_buf);
    assert!(initial_text.contains("Foreground"));
    assert!(initial_text.contains("Inherit"));
    assert!(initial_text.contains("( Pick )"));
    assert!(initial_text.contains("( × )"));

    // 2. Open Visual Color Picker from Inspector row via Enter -> browse Swatches -> live preview updates
    //    without dirtying config or adding undo entries -> Esc reverts cleanly.
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Enter), key(KeyCode::Right)],
    );
    assert!(app.color_picker.open);
    assert_eq!(app.color_picker.active_tab, ColorPickerTab::Swatches);
    assert!(
        app.effective_preview_config().lines[0].widgets[0]
            .fg
            .is_some()
    );
    assert_eq!(app.config.lines[0].widgets[0].fg, None);
    assert!(!app.is_dirty());
    assert_eq!(app.history.undo_len(), 0);

    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Esc)]);
    assert!(!app.color_picker.open);
    assert_eq!(app.effective_preview_config().lines[0].widgets[0].fg, None);
    assert_eq!(app.config.lines[0].widgets[0].fg, None);
    assert!(!app.is_dirty());
    assert_eq!(app.history.undo_len(), 0);

    // 3. Re-open from Inspector, test 256 Grid 2D click (cell 196), Truecolor HSL canvas + Hue click,
    //    invalid '#' quick-hex error, then valid '#89b4fa' + Enter single-undo apply.
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[key(KeyCode::Enter), key(KeyCode::Char('2'))],
    );
    assert_eq!(app.color_picker.active_tab, ColorPickerTab::Grid256);
    let (_, cell_196) = app
        .color_picker
        .layout_rects
        .grid_cell_rects
        .iter()
        .copied()
        .find(|(idx, _)| *idx == 196)
        .expect("xterm-256 cell 196");
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            cell_196.x,
            cell_196.y,
        )],
    );
    assert_eq!(
        app.effective_preview_config().lines[0].widgets[0].fg,
        Some(ColorSpec::Ansi256(196))
    );

    // Switch to Truecolor ('3'), click S×L canvas & Hue slider, then test '#' invalid & valid hex.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char('3'))]);
    assert_eq!(app.color_picker.active_tab, ColorPickerTab::Truecolor);
    let sl_rect = app.color_picker.layout_rects.sl_canvas_rect;
    let hue_rect = app.color_picker.layout_rects.hue_slider_rect;
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                sl_rect.x + sl_rect.width / 2,
                sl_rect.y + sl_rect.height / 2,
            ),
            mouse(
                MouseEventKind::Down(MouseButton::Left),
                hue_rect.x + hue_rect.width / 3,
                hue_rect.y,
            ),
        ],
    );
    assert!(matches!(
        app.effective_preview_config().lines[0].widgets[0].fg,
        Some(ColorSpec::Rgb { .. })
    ));

    // Invalid hex '#xyz' shows inline error without closing modal; Esc exits hex capture; '#89b4fa' applies in 1 undo step.
    let err_buf = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Char('#')),
            key(KeyCode::Char('x')),
            key(KeyCode::Char('y')),
            key(KeyCode::Char('z')),
            key(KeyCode::Enter),
        ],
    );
    assert!(app.color_picker.hex_error.is_some());
    assert!(harness::buffer_text(&err_buf).contains("Expected #RRGGBB"));

    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[
            key(KeyCode::Esc),
            key(KeyCode::Char('#')),
            key(KeyCode::Char('8')),
            key(KeyCode::Char('9')),
            key(KeyCode::Char('b')),
            key(KeyCode::Char('4')),
            key(KeyCode::Char('f')),
            key(KeyCode::Char('a')),
            key(KeyCode::Enter),
            key(KeyCode::Enter),
        ],
    );
    assert!(!app.color_picker.open);
    assert_eq!(
        app.config.lines[0].widgets[0].fg,
        Some(ColorSpec::Rgb {
            r: 0x89,
            g: 0xb4,
            b: 0xfa,
        })
    );
    assert_eq!(app.history.undo_len(), 1);

    // 4. Undo / Redo, then direct click on Inspector `( × )` pill clears fg as an undoable edit.
    let _ = run_headless_events(&mut app, 120, 35, &[ctrl_key('z')]);
    assert_eq!(app.config.lines[0].widgets[0].fg, None);
    let _ = run_headless_events(&mut app, 120, 35, &[ctrl_key('y')]);
    assert_eq!(
        app.config.lines[0].widgets[0].fg,
        Some(ColorSpec::Rgb {
            r: 0x89,
            g: 0xb4,
            b: 0xfa,
        })
    );

    let fg_clear_rect = app
        .inspector
        .color_clear_rects
        .iter()
        .find(|(idx, _)| *idx == fg_row)
        .expect("Inspector fg clear pill rect")
        .1;
    let _ = run_headless_events(
        &mut app,
        120,
        35,
        &[mouse(
            MouseEventKind::Down(MouseButton::Left),
            fg_clear_rect.x + 1,
            fg_clear_rect.y,
        )],
    );
    assert_eq!(app.config.lines[0].widgets[0].fg, None);
    assert_eq!(app.history.undo_len(), 2);

    // 5. Open Settings (','), open Visual Color Picker on top of Settings from Global Foreground row,
    //    apply a color, return cleanly to Settings, and clear via Backspace.
    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Char(','))]);
    assert!(app.settings.open);
    let settings_fg_row = settings_row_index(&SettingsRow::GlobalColorRow {
        slot: GlobalColorSlot::Fg,
    });
    let mut nav = settings_nav_events(1, settings_fg_row);
    nav.push(key(KeyCode::Enter));
    nav.push(key(KeyCode::Right));
    nav.push(key(KeyCode::Enter));
    let _ = run_headless_events(&mut app, 120, 35, &nav);
    assert!(app.settings.open);
    assert!(!app.color_picker.open);
    assert!(app.config.globals.fg.is_some());

    let _ = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Backspace)]);
    assert_eq!(app.config.globals.fg, None);
    assert!(app.settings.open);
}

#[test]
fn e2e_visual_color_picker_downsampling_and_multi_viewport_matrix() {
    use agy_statusline::tui::ColorPickerTab;

    let tmp = TempDirGuard::new("visual-color-picker-viewports");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());

    // 1. Verify Basic16 and None (NO_COLOR) downsampling notices in modal footer.
    for (level, expected_snippet) in [
        (ColorLevel::Basic16, "Basic16:"),
        (ColorLevel::None, "NO_COLOR"),
    ] {
        let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
        app.welcome.open = false;
        app.config.globals.color_level = level;
        app.config.globals.fg = Some(ColorSpec::Rgb {
            r: 0x89,
            g: 0xb4,
            b: 0xfa,
        });
        app.open_settings();
        app.settings.selected_row = settings_row_index(&SettingsRow::GlobalColorRow {
            slot: GlobalColorSlot::Fg,
        });
        let buf = run_headless_events(&mut app, 120, 35, &[key(KeyCode::Enter)]);
        assert!(app.color_picker.open);
        // Low-color terminals default initial tab to Swatches.
        assert_eq!(app.color_picker.active_tab, ColorPickerTab::Swatches);
        let text = harness::buffer_text(&buf);
        assert!(
            text.contains(expected_snippet),
            "expected {expected_snippet:?} in footer for {level:?}, got:\n{text}"
        );
    }

    // 2. Zero-overlap, panic-free rendering across all 5 viewports and all 3 tabs.
    let viewports = [(40, 12), (60, 20), (80, 24), (120, 35), (160, 45)];
    for (w, h) in viewports {
        let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
        app.welcome.open = false;
        app.config.globals.palette = Some(palette_kanagawa_wave());
        app.open_settings();
        app.settings.selected_row = settings_row_index(&SettingsRow::GlobalColorRow {
            slot: GlobalColorSlot::Fg,
        });
        let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Enter)]);
        assert!(app.color_picker.open);

        for tab_key in ['1', '2', '3'] {
            let buf = run_headless_events(&mut app, w, h, &[key(KeyCode::Char(tab_key))]);
            let layout = app.last_layout.as_ref().expect("layout");
            let modal = app.color_picker.layout_rects.window_rect;
            assert!(
                modal.width > 0 && modal.height > 0,
                "empty picker modal rect at {w}x{h} tab {tab_key}"
            );
            assert!(
                modal.right() <= w && modal.bottom() <= h,
                "picker modal {modal:?} exceeds frame {w}x{h} on tab {tab_key}"
            );
            if layout.middle_area.height >= 12 {
                assert!(
                    !rects_overlap(modal, layout.bottom_bar),
                    "picker modal {modal:?} overlaps [4] Live Preview {:?} at {w}x{h} tab {tab_key}",
                    layout.bottom_bar
                );
            }
            let text = harness::buffer_text(&buf);
            assert!(
                text.contains('╭')
                    && text.contains('╮')
                    && text.contains('╰')
                    && text.contains('╯'),
                "expected rounded picker borders at {w}x{h} tab {tab_key}"
            );
        }
    }
}

#[test]
fn e2e_phase3_split_edge_forms_right_capped_rows_and_action_buttons_across_viewports() {
    use agy_statusline::config::{BasicColor, ColorSpec, HideCondition, WidgetInstance};
    use agy_statusline::tui::{ActiveDialog, ColorSlot, InspectorRow, SettingsRow};
    use ratatui::style::Color;

    let tmp = TempDirGuard::new("phase3-e2e-matrix");
    let cfg_path = tmp.path().join("settings.json");
    let env = isolated_env(tmp.path());

    let contains_bmp_pua = |s: &str| s.chars().any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c));

    // 1. Inspector split-edge alignment, zero horizontal jitter across selection, right-capped rows,
    //    and exact right-aligned `( × )` color-clear hit rect.
    for nf_mode in [NerdFontMode::On, NerdFontMode::Off] {
        let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
        app.welcome.open = false;
        app.config.globals.nerd_font = nf_mode;
        let mut gs = WidgetInstance::new(widget_ids::GIT_STATUS);
        gs.fg = Some(ColorSpec::Basic(BasicColor::Cyan));
        app.config.lines[0].widgets = vec![gs];
        app.inspector.inspect_bar_widget(0, 0);

        let rows = build_inspector_rows(&app);
        let fg_idx = rows
            .iter()
            .position(|r| {
                matches!(
                    r,
                    InspectorRow::ColorRow {
                        slot: ColorSlot::Fg,
                        ..
                    }
                )
            })
            .expect("Fg row");
        let hide_idx = rows
            .iter()
            .position(|r| {
                matches!(
                    r,
                    InspectorRow::HideConditionRow {
                        condition: HideCondition::NoVcs
                    }
                )
            })
            .expect("NoVcs row");

        // Render with Fg unselected, then Fg selected -> clear rect x must stay identical (zero jitter).
        app.inspector.selected_row = 0;
        let buf_unsel = run_headless_events(&mut app, 160, 45, &[key(KeyCode::Char('3'))]);
        let clear_unsel = app
            .inspector
            .color_clear_rects
            .iter()
            .find(|(idx, _)| *idx == fg_idx)
            .expect("unselected fg clear rect")
            .1;
        let fg_rect_unsel = app
            .inspector
            .row_rects
            .iter()
            .find(|(idx, _)| *idx == fg_idx)
            .expect("fg row rect")
            .1;
        let fg_unsel_text: String = (fg_rect_unsel.x..fg_rect_unsel.right())
            .map(|x| buf_unsel[(x, fg_rect_unsel.y)].symbol())
            .collect();
        assert!(
            fg_unsel_text.contains('·'),
            "unselected form row needs dot leader: {fg_unsel_text:?}"
        );

        app.inspector.selected_row = fg_idx;
        let buf_sel = run_headless_events(&mut app, 160, 45, &[]);
        let clear_sel = app
            .inspector
            .color_clear_rects
            .iter()
            .find(|(idx, _)| *idx == fg_idx)
            .expect("selected fg clear rect")
            .1;
        assert_eq!(
            clear_unsel.x, clear_sel.x,
            "right-aligned control must not shift on selection ({nf_mode:?})"
        );
        let fg_sel_text: String = (fg_rect_unsel.x..fg_rect_unsel.right())
            .map(|x| buf_sel[(x, fg_rect_unsel.y)].symbol())
            .collect();
        assert!(
            !fg_sel_text.contains('·'),
            "selected form row must omit dot leaders: {fg_sel_text:?}"
        );
        if nf_mode == NerdFontMode::On {
            let cap = &buf_sel[(fg_rect_unsel.right() - 1, fg_rect_unsel.y)];
            assert_eq!(cap.symbol(), "\u{e0b4}");
            assert_eq!(cap.fg, Color::DarkGray);
            assert_eq!(cap.bg, Color::Reset);
        } else {
            assert!(!contains_bmp_pua(&harness::buffer_text(&buf_sel)));
        }

        // Clicking the right-aligned `( × )` hit rect clears fg color cleanly.
        let _ = run_headless_events(&mut app, 160, 45, &[click_rect_center(clear_sel)]);
        assert_eq!(app.config.lines[0].widgets[0].fg, None);

        // Verify flush-right checklist check-circle on HideConditionRow.
        if let Some((_, hide_rect)) = app
            .inspector
            .row_rects
            .iter()
            .find(|(i, _)| *i == hide_idx)
            .copied()
        {
            let hide_text: String = (hide_rect.x..hide_rect.right())
                .map(|x| buf_sel[(x, hide_rect.y)].symbol())
                .collect();
            assert!(hide_text.contains("hide_when: no_vcs") && hide_text.contains('·'));
        }
    }

    // 2. Settings color-clear hit rect accuracy under right alignment.
    {
        let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
        app.welcome.open = false;
        app.config.globals.nerd_font = NerdFontMode::On;
        app.config.globals.fg = Some(ColorSpec::Basic(BasicColor::Yellow));
        app.open_settings();
        app.settings.selected_row = settings_row_index(&SettingsRow::GlobalColorRow {
            slot: GlobalColorSlot::Fg,
        });
        let _ = run_headless_events(&mut app, 120, 35, &[]);
        let fg_clear = app
            .settings
            .color_clear_rects
            .iter()
            .find(|(slot, _)| *slot == GlobalColorSlot::Fg)
            .expect("settings fg clear rect")
            .1;
        let _ = run_headless_events(&mut app, 120, 35, &[click_rect_center(fg_clear)]);
        assert_eq!(app.config.globals.fg, None);
    }

    // 3. All 5 viewports x both NerdFont modes across Welcome, Settings, Host, QuitGuard, ImportExport, Help.
    let viewports = [(160, 45), (120, 35), (80, 24), (60, 20), (40, 12)];
    for (w, h) in viewports {
        for nf_mode in [NerdFontMode::On, NerdFontMode::Off] {
            let mut app = WorkbenchApp::from_env(Some(&cfg_path), &env);
            app.config.globals.nerd_font = nf_mode;

            // Welcome modal
            let welcome_buf = run_headless_events(&mut app, w, h, &[]);
            if nf_mode == NerdFontMode::Off {
                assert!(
                    !contains_bmp_pua(&harness::buffer_text(&welcome_buf)),
                    "PUA leak in Welcome at {w}x{h}"
                );
            }
            app.welcome.open = false;

            // Settings modal
            let settings_buf = run_headless_events(&mut app, w, h, &[key(KeyCode::Char(','))]);
            assert!(app.settings.open);
            if nf_mode == NerdFontMode::Off {
                assert!(
                    !contains_bmp_pua(&harness::buffer_text(&settings_buf)),
                    "PUA leak in Settings at {w}x{h}"
                );
            }
            let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Esc)]);

            // Host tab
            let host_buf = run_headless_events(&mut app, w, h, &[key(KeyCode::F(7))]);
            if nf_mode == NerdFontMode::Off {
                assert!(
                    !contains_bmp_pua(&harness::buffer_text(&host_buf)),
                    "PUA leak in Host at {w}x{h}"
                );
            }

            // Import/Export modal
            let ie_buf = run_headless_events(&mut app, w, h, &[key(KeyCode::Char('I'))]);
            assert!(matches!(app.dialogs.active, ActiveDialog::ImportExport(_)));
            if nf_mode == NerdFontMode::Off {
                assert!(
                    !contains_bmp_pua(&harness::buffer_text(&ie_buf)),
                    "PUA leak in ImportExport at {w}x{h}"
                );
            }
            let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Esc)]);

            // Help modal & tight Close button click
            let help_buf = run_headless_events(&mut app, w, h, &[key(KeyCode::Char('?'))]);
            if nf_mode == NerdFontMode::Off {
                assert!(
                    !contains_bmp_pua(&harness::buffer_text(&help_buf)),
                    "PUA leak in Help at {w}x{h}"
                );
            }
            if let ActiveDialog::Help(ref d) = app.dialogs.active
                && d.close_action_rect.width > 0
            {
                let close_rect = d.close_action_rect;
                let _ = run_headless_events(&mut app, w, h, &[click_rect_center(close_rect)]);
                assert!(
                    !app.dialogs.is_open(),
                    "Help close button click failed at {w}x{h}"
                );
            } else {
                let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Esc)]);
            }

            // QuitGuard modal: fixed slot x-stability when moving selection
            app.add_line();
            let qg_buf0 = run_headless_events(&mut app, w, h, &[key(KeyCode::Char('q'))]);
            if nf_mode == NerdFontMode::Off {
                assert!(
                    !contains_bmp_pua(&harness::buffer_text(&qg_buf0)),
                    "PUA leak in QuitGuard at {w}x{h}"
                );
            }
            let rects0 = match &app.dialogs.active {
                ActiveDialog::QuitGuard(d) => d.action_rects,
                _ => panic!("expected QuitGuard at {w}x{h}"),
            };
            let _ = run_headless_events(&mut app, w, h, &[key(KeyCode::Right)]);
            let rects1 = match &app.dialogs.active {
                ActiveDialog::QuitGuard(d) => d.action_rects,
                _ => panic!("expected QuitGuard after Right at {w}x{h}"),
            };
            assert_eq!(
                rects0, rects1,
                "QuitGuard button slots shifted at {w}x{h} ({nf_mode:?})"
            );
        }
    }
}
