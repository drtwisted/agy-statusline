use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::config::{
    BasicColor, CURRENT_SCHEMA_VERSION, ColorSpec, Config, ConfigDiagnosticKind, ConfigStatus,
    DEGRADED_CONFIG_BADGE, LineConfig, NerdFontMode, SaveError, SaveOptions, ThemePalette,
    WidgetInstance, load_config, presets_dir_for_config, resolve_config_path_with_env, save_config,
    widget_ids,
};
use agy_statusline::widgets::WidgetCategory;
use serde_json::json;

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let seq = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "agy_statusline_persistence_{label}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create integration temp dir");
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

#[test]
fn path_precedence_and_presets_sibling_integration() {
    let env = |key: &str| -> Option<OsString> {
        match key {
            "AGY_STATUSLINE_CONFIG" => Some(OsString::from("/env/agy/settings.json")),
            "XDG_CONFIG_HOME" => Some(OsString::from("/xdg/config")),
            "HOME" => Some(OsString::from("/home/dev")),
            "APPDATA" => Some(OsString::from("C:\\Users\\dev\\AppData\\Roaming")),
            _ => None,
        }
    };

    let cli_path = Path::new("/explicit/dir/custom.json");
    let resolved = resolve_config_path_with_env(Some(cli_path), env, false).unwrap();
    assert_eq!(resolved, PathBuf::from("/explicit/dir/custom.json"));
    assert_eq!(
        presets_dir_for_config(&resolved),
        PathBuf::from("/explicit/dir/presets")
    );

    let env_resolved = resolve_config_path_with_env(None, env, false).unwrap();
    assert_eq!(env_resolved, PathBuf::from("/env/agy/settings.json"));
    assert_eq!(
        presets_dir_for_config(&env_resolved),
        PathBuf::from("/env/agy/presets")
    );
}

#[test]
fn save_and_load_healthy_v1_round_trips_atomically() {
    let temp = TempDirGuard::new("healthy_roundtrip");
    let config_path = temp.path().join("nested/agy-statusline/settings.json");

    let mut cfg = Config::default();
    cfg.globals.minimalist = true;
    cfg.lines = vec![LineConfig {
        widgets: vec![
            WidgetInstance::new(widget_ids::MODEL),
            WidgetInstance::new(widget_ids::COST),
        ],
        ..Default::default()
    }];

    let outcome =
        save_config(&config_path, &cfg, SaveOptions::default()).expect("save should work");
    assert_eq!(outcome.path, config_path);
    assert_eq!(outcome.backup_path, None);

    let loaded = load_config(&config_path);
    assert_eq!(loaded.status, ConfigStatus::Healthy);
    assert_eq!(loaded.path, config_path);
    assert_eq!(loaded.config, cfg);

    // Ensure no temporary files remain in the config directory.
    let parent = config_path.parent().expect("parent exists");
    let entries: Vec<_> = fs::read_dir(parent)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["settings.json"]);
}

#[test]
fn legacy_v0_file_migrates_with_backup_and_preserves_unknown_fields() {
    let temp = TempDirGuard::new("v0_migration");
    let config_path = temp.path().join("settings.json");

    let legacy_json = r#"{
  "lines": [
    [
      { "type": "agent_state", "future_widget_opt": 42 },
      { "type": "model" }
    ]
  ],
  "globals": {
    "minimalist": true,
    "future_global_flag": "keep-me"
  },
  "future_root_extension": { "enabled": true }
}
"#;
    fs::write(&config_path, legacy_json).expect("write legacy config");

    let loaded = load_config(&config_path);
    let backup_path = match &loaded.status {
        ConfigStatus::Migrated {
            from_version,
            backup_path,
        } => {
            assert_eq!(*from_version, 0);
            backup_path.clone()
        }
        other => panic!("expected Migrated status, got {other:?}"),
    };

    assert_eq!(backup_path, temp.path().join("settings.json.v0.bak"));
    assert_eq!(
        fs::read_to_string(&backup_path).expect("read backup"),
        legacy_json
    );
    assert_eq!(loaded.config.schema_version, CURRENT_SCHEMA_VERSION);
    assert_eq!(loaded.config.lines.len(), 1);
    assert_eq!(loaded.config.lines[0].widgets.len(), 2);
    assert!(loaded.config.globals.minimalist);
    assert_eq!(
        loaded.config.extra.get("future_root_extension"),
        Some(&json!({ "enabled": true }))
    );

    // Subsequent load should be Healthy and require no further migration.
    let reloaded = load_config(&config_path);
    assert_eq!(reloaded.status, ConfigStatus::Healthy);
    assert_eq!(reloaded.config, loaded.config);

    // If another v0 file is written when settings.json.v0.bak already exists,
    // a timestamped sibling backup is created without clobbering the first backup.
    let second_legacy = r#"{ "schemaVersion": 0, "lines": [[{ "type": "cwd" }]] }"#;
    fs::write(&config_path, second_legacy).expect("write second legacy config");
    let second_load = load_config(&config_path);
    match second_load.status {
        ConfigStatus::Migrated {
            from_version: 0,
            backup_path: second_backup,
        } => {
            assert_ne!(second_backup, backup_path);
            let name = second_backup
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            assert!(name.starts_with("settings.json.v0."));
            assert!(name.ends_with(".bak"));
            assert_eq!(fs::read_to_string(&second_backup).unwrap(), second_legacy);
            assert_eq!(fs::read_to_string(&backup_path).unwrap(), legacy_json);
        }
        other => panic!("expected second Migrated status, got {other:?}"),
    }
}

#[test]
fn unsupported_future_schema_version_degrades_without_touching_disk() {
    let temp = TempDirGuard::new("future_version");
    let config_path = temp.path().join("settings.json");
    let future_payload = "{\n  \"schemaVersion\": 99,\n  \"lines\": []\n}\n";
    fs::write(&config_path, future_payload).expect("write future config");

    let loaded = load_config(&config_path);
    assert_eq!(loaded.config, Config::default());
    assert_eq!(loaded.status.piped_badge(), Some(DEGRADED_CONFIG_BADGE));
    match loaded.status {
        ConfigStatus::Degraded(diag) => {
            assert_eq!(diag.path, config_path);
            assert_eq!(
                diag.kind,
                ConfigDiagnosticKind::UnsupportedVersion {
                    found: 99,
                    max_supported: CURRENT_SCHEMA_VERSION,
                }
            );
            assert!(diag.requires_overwrite_confirmation);
            assert_eq!(diag.piped_badge, "[!CFG]");
        }
        other => panic!("expected Degraded status, got {other:?}"),
    }

    // Disk file must remain byte-for-byte untouched.
    assert_eq!(fs::read_to_string(&config_path).unwrap(), future_payload);
}

#[test]
fn malformed_json_degrades_safely_and_guards_overwrite_until_confirmed() {
    let temp = TempDirGuard::new("malformed_json");
    let config_path = temp.path().join("settings.json");
    let broken_bytes = b"{ \"schemaVersion\": 1, \"lines\": [ ";
    fs::write(&config_path, broken_bytes).expect("write truncated JSON");

    let loaded = load_config(&config_path);
    assert_eq!(loaded.config, Config::default());
    assert!(loaded.status.is_degraded());
    assert_eq!(loaded.status.piped_badge(), Some("[!CFG]"));
    match &loaded.status {
        ConfigStatus::Degraded(diag) => {
            assert_eq!(diag.kind, ConfigDiagnosticKind::ParseError);
            assert!(diag.requires_overwrite_confirmation);
            assert_eq!(diag.piped_badge, "[!CFG]");
        }
        other => panic!("expected Degraded status, got {other:?}"),
    }
    assert_eq!(fs::read(&config_path).unwrap(), broken_bytes);

    // Unconfirmed save must fail and leave the broken file untouched.
    let new_cfg = Config::default();
    let unconfirmed = save_config(&config_path, &new_cfg, SaveOptions::default());
    match unconfirmed {
        Err(SaveError::OverwriteConfirmationRequired(diag)) => {
            assert_eq!(diag.kind, ConfigDiagnosticKind::ParseError);
            assert!(diag.requires_overwrite_confirmation);
            assert_eq!(diag.piped_badge, "[!CFG]");
        }
        other => panic!("expected OverwriteConfirmationRequired, got {other:?}"),
    }
    assert_eq!(fs::read(&config_path).unwrap(), broken_bytes);

    // Confirmed save writes .corrupt.<timestamp>.bak with exact original bytes and replaces file.
    let confirmed = save_config(
        &config_path,
        &new_cfg,
        SaveOptions {
            allow_overwrite_corrupt: true,
        },
    )
    .expect("confirmed overwrite should succeed");

    let backup_path = confirmed.backup_path.expect("corrupt backup must exist");
    let backup_name = backup_path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(backup_name.starts_with("settings.json.corrupt."));
    assert!(backup_name.ends_with(".bak"));
    assert_eq!(fs::read(&backup_path).unwrap(), broken_bytes);

    let reloaded = load_config(&config_path);
    assert_eq!(reloaded.status, ConfigStatus::Healthy);
    assert_eq!(reloaded.config, new_cfg);
}

#[test]
fn validation_error_also_requires_overwrite_confirmation() {
    let temp = TempDirGuard::new("validation_error");
    let config_path = temp.path().join("settings.json");
    let invalid_schema = r#"{ "schemaVersion": 1, "lines": "not-an-array" }"#;
    fs::write(&config_path, invalid_schema).expect("write invalid schema");

    let loaded = load_config(&config_path);
    assert!(matches!(
        loaded.status,
        ConfigStatus::Degraded(ref d) if d.kind == ConfigDiagnosticKind::ValidationError
    ));

    let save_err = save_config(&config_path, &Config::default(), SaveOptions::default())
        .expect_err("unconfirmed save over invalid schema must fail");
    assert!(matches!(
        save_err,
        SaveError::OverwriteConfirmationRequired(ref d)
            if d.kind == ConfigDiagnosticKind::ValidationError
    ));
    assert_eq!(fs::read_to_string(&config_path).unwrap(), invalid_schema);
}

#[cfg(unix)]
#[test]
fn save_config_preserves_existing_relative_and_chained_symlinks() {
    use std::os::unix::fs::symlink;

    let temp = TempDirGuard::new("unix_existing_symlink");
    let dotfiles_dir = temp.path().join("dotfiles");
    let config_dir = temp.path().join("home/.config/agy-statusline");
    fs::create_dir_all(&dotfiles_dir).unwrap();
    fs::create_dir_all(&config_dir).unwrap();

    let real_target = dotfiles_dir.join("settings.json");
    let initial = Config::default();
    save_config(&real_target, &initial, SaveOptions::default()).unwrap();

    let intermediate_link = config_dir.join("intermediate.json");
    symlink("../../../dotfiles/settings.json", &intermediate_link).unwrap();
    let config_link = config_dir.join("settings.json");
    symlink("intermediate.json", &config_link).unwrap();

    let mut updated = Config::default();
    updated.globals.global_bold = true;

    let outcome = save_config(&config_link, &updated, SaveOptions::default())
        .expect("save through symlink chain");

    assert!(
        fs::symlink_metadata(&config_link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "top-level symlink must remain a symlink"
    );
    assert!(
        fs::symlink_metadata(&intermediate_link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "intermediate symlink must remain a symlink"
    );
    assert_eq!(
        fs::canonicalize(&outcome.path).unwrap(),
        fs::canonicalize(&real_target).unwrap()
    );

    let reloaded = load_config(&config_link);
    assert_eq!(reloaded.status, ConfigStatus::Healthy);
    assert!(reloaded.config.globals.global_bold);
}

#[cfg(unix)]
#[test]
fn load_and_save_handle_dangling_symlink_without_replacing_link() {
    use std::os::unix::fs::symlink;

    let temp = TempDirGuard::new("unix_dangling_symlink");
    let dotfiles_dir = temp.path().join("dotfiles");
    let config_dir = temp.path().join("config");
    fs::create_dir_all(&dotfiles_dir).unwrap();
    fs::create_dir_all(&config_dir).unwrap();

    let target = dotfiles_dir.join("settings.json");
    let symlink_path = config_dir.join("settings.json");
    symlink("../dotfiles/settings.json", &symlink_path).unwrap();

    // Loading a dangling symlink enters DefaultNewFile without creating files.
    let initial_load = load_config(&symlink_path);
    assert_eq!(initial_load.status, ConfigStatus::DefaultNewFile);
    assert!(!target.exists());

    // Saving through the dangling symlink creates the target and preserves the symlink.
    let mut cfg = Config::default();
    cfg.globals.inherit_colors = true;
    save_config(&symlink_path, &cfg, SaveOptions::default()).expect("save dangling symlink");

    assert!(
        fs::symlink_metadata(&symlink_path)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(target.exists());

    let loaded = load_config(&symlink_path);
    assert_eq!(loaded.status, ConfigStatus::Healthy);
    assert!(loaded.config.globals.inherit_colors);
}

#[test]
fn save_and_load_preserves_widget_labels_empty_override_and_legacy_options() {
    let temp = TempDirGuard::new("widget_label_roundtrip");
    let config_path = temp.path().join("settings.json");

    let mut labeled_with_extra = WidgetInstance::new(widget_ids::QUOTA).with_label("5h");
    labeled_with_extra
        .extra
        .insert("future_field".to_owned(), json!("keep"));

    let cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::MODEL),
                WidgetInstance::new(widget_ids::CONTEXT_WINDOW).with_label(""),
                labeled_with_extra.clone(),
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    save_config(&config_path, &cfg, SaveOptions::default()).expect("save labeled config");
    let raw_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    let widgets_json = raw_json["lines"][0]["widgets"].as_array().unwrap();
    assert!(widgets_json[0].get("label").is_none());
    assert_eq!(widgets_json[1].get("label"), Some(&json!("")));
    assert_eq!(widgets_json[2].get("label"), Some(&json!("5h")));
    assert_eq!(widgets_json[2].get("future_field"), Some(&json!("keep")));

    let loaded = load_config(&config_path);
    assert_eq!(loaded.status, ConfigStatus::Healthy);
    assert_eq!(loaded.config, cfg);
    assert_eq!(loaded.config.lines[0].widgets[0].label, None);
    assert_eq!(loaded.config.lines[0].widgets[1].label.as_deref(), Some(""));
    assert_eq!(
        loaded.config.lines[0].widgets[2].label.as_deref(),
        Some("5h")
    );

    let legacy_path = temp.path().join("legacy_settings.json");
    let legacy_payload = json!({
        "schemaVersion": 1,
        "lines": [
            {
                "widgets": [
                    {
                        "type": "session_clock",
                        "options": {
                            "label": "elapsed"
                        }
                    }
                ]
            }
        ]
    });
    fs::write(
        &legacy_path,
        serde_json::to_string_pretty(&legacy_payload).unwrap(),
    )
    .unwrap();

    let legacy_loaded = load_config(&legacy_path);
    assert_eq!(legacy_loaded.status, ConfigStatus::Healthy);
    let legacy_widget = &legacy_loaded.config.lines[0].widgets[0];
    assert_eq!(legacy_widget.label, None);
    assert_eq!(legacy_widget.options.get("label"), Some(&json!("elapsed")));
}

#[test]
fn save_and_load_preserves_palette_use_theme_bg_and_nerd_font_atomically() {
    let temp = TempDirGuard::new("theme_palette_roundtrip");
    let config_path = temp.path().join("settings.json");

    let mut cfg = Config::default();
    cfg.globals.nerd_font = NerdFontMode::On;
    cfg.globals.use_theme_bg = true;
    cfg.globals.palette = Some(ThemePalette {
        fg: Some(ColorSpec::Rgb {
            r: 0xd8,
            g: 0xde,
            b: 0xe9,
        }),
        bg: Some(ColorSpec::Rgb {
            r: 0x2e,
            g: 0x34,
            b: 0x40,
        }),
        surface: Some(ColorSpec::Rgb {
            r: 0x3b,
            g: 0x42,
            b: 0x52,
        }),
        surface_alt: Some(ColorSpec::Rgb {
            r: 0x43,
            g: 0x4c,
            b: 0x5e,
        }),
        muted: Some(ColorSpec::Ansi256(243)),
        separator: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
        info: Some(ColorSpec::Basic(BasicColor::Cyan)),
        success: Some(ColorSpec::Basic(BasicColor::Green)),
        warning: Some(ColorSpec::Basic(BasicColor::Yellow)),
        critical: Some(ColorSpec::Basic(BasicColor::Red)),
        categories: BTreeMap::from([(
            WidgetCategory::GitVcs.id().to_owned(),
            ColorSpec::Basic(BasicColor::BrightGreen),
        )]),
        widgets: BTreeMap::from([(
            widget_ids::MODEL.to_owned(),
            ColorSpec::Basic(BasicColor::BrightCyan),
        )]),
    });

    save_config(&config_path, &cfg, SaveOptions::default()).expect("save theme config");

    let loaded = load_config(&config_path);
    assert_eq!(loaded.status, ConfigStatus::Healthy);
    assert_eq!(loaded.config, cfg);

    // Invalid ColorSpec inside palette on disk must degrade safely without touching the file.
    let invalid_path = temp.path().join("invalid_palette.json");
    let invalid_raw = r##"{
  "schemaVersion": 1,
  "globals": {
    "palette": {
      "fg": "#badhex"
    }
  }
}"##;
    fs::write(&invalid_path, invalid_raw).expect("write invalid palette config");
    let invalid_loaded = load_config(&invalid_path);
    assert!(matches!(
        invalid_loaded.status,
        ConfigStatus::Degraded(ref diag) if diag.kind == ConfigDiagnosticKind::ValidationError
    ));
    assert_eq!(fs::read_to_string(&invalid_path).unwrap(), invalid_raw);
}
