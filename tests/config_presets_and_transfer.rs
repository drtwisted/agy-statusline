use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::config::{
    BasicColor, CURRENT_SCHEMA_VERSION, ColorLevel, ColorSpec, Config, HideCondition, ImportMode,
    ImportSafetyWarning, LOCAL_METADATA_KEY, LineConfig, MigrationError, NumberFormatConfig,
    NumberFormatMode, PaddingSpec, PresetApplyOptions, PresetApplyScope, PresetNotice,
    PresetSource, TitleConfig, TransferError, VisualGlobals, WidgetInstance, apply_preset,
    builtin_presets, export_portable, import_config, inspect_import_safety, list_presets,
    presets_dir_for_config, widget_ids,
};
use serde_json::{Value, json};

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let seq = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "agy_statusline_presets_transfer_{label}_{}_{seq}",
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
fn six_builtin_presets_including_nerd_font_are_canonical_and_deterministic() {
    let catalog = list_presets(None);
    assert!(catalog.diagnostics.is_empty());
    assert_eq!(catalog.presets.len(), 6);

    let ids: Vec<&str> = catalog.presets.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "default",
            "minimal",
            "compact",
            "detailed",
            "high-contrast",
            "nerd-font",
        ]
    );

    for preset in &catalog.presets {
        assert_eq!(preset.source, PresetSource::BuiltIn);
        assert!(!preset.lines.is_empty());
        for widget in preset
            .lines
            .iter()
            .flat_map(|line| line.widgets.iter())
            .chain(preset.title.iter().flat_map(|t| t.widgets.iter()))
        {
            assert!(
                widget_ids::is_canonical(&widget.widget_type),
                "preset '{}' contains non-canonical widget '{}'",
                preset.id,
                widget.widget_type
            );
        }
    }

    // Default preset matches Config::default().
    let default_preset = catalog.get("default").expect("default preset exists");
    let default_cfg = Config::default();
    assert_eq!(default_preset.lines, default_cfg.lines);
    assert_eq!(default_preset.title.as_ref(), Some(&default_cfg.title));
    assert_eq!(
        default_preset.visual_globals,
        VisualGlobals::from(&default_cfg.globals)
    );

    // First five presets remain ASCII-safe and untagged with "nerd-font".
    for preset in &catalog.presets[..5] {
        assert!(!preset.tags.iter().any(|t| t == "nerd-font"));
        if let Some(sep) = &preset.visual_globals.default_separator {
            assert!(sep.is_ascii());
        }
    }

    // nerd-font preset is explicitly tagged and carries Nerd Font icons.
    let nerd_font = catalog.get("nerd-font").expect("nerd-font preset exists");
    assert!(nerd_font.tags.iter().any(|t| t == "nerd-font"));
    let has_nerd_icon = nerd_font
        .lines
        .iter()
        .flat_map(|l| l.widgets.iter())
        .any(|w| {
            w.options
                .get("icon")
                .and_then(Value::as_str)
                .is_some_and(|icon| !icon.is_ascii())
        });
    assert!(has_nerd_icon);
}

#[test]
fn user_presets_directory_supports_additions_overrides_and_malformed_diagnostics() {
    let temp = TempDirGuard::new("user_presets");
    let config_path = temp.path().join("agy-statusline/settings.json");
    let presets_dir = presets_dir_for_config(&config_path);
    fs::create_dir_all(&presets_dir).unwrap();

    // Non-.json file must be ignored silently.
    fs::write(presets_dir.join("notes.txt"), "human notes").unwrap();
    // Broken JSON must yield a non-fatal diagnostic without breaking other presets.
    fs::write(presets_dir.join("bad.json"), "{ not valid json").unwrap();
    // New user preset using exported config's "globals" key.
    fs::write(
        presets_dir.join("my-theme.json"),
        r#"{
            "name": "My Theme",
            "description": "Custom user theme",
            "tags": ["custom", "1-line"],
            "lines": [{ "widgets": [{ "type": "agent_state" }, { "type": "model" }] }],
            "globals": {
                "default_padding": { "left": 2, "right": 1 },
                "default_separator": " :: ",
                "minimalist": true
            }
        }"#,
    )
    .unwrap();
    // Override existing built-in "minimal".
    fs::write(
        presets_dir.join("minimal.json"),
        r#"{
            "id": "minimal",
            "name": "Minimal Override",
            "lines": [{ "widgets": [{ "type": "cwd" }] }]
        }"#,
    )
    .unwrap();

    // Even an exported portable config dropped into presets/ loads cleanly.
    let exported = export_portable(&Config::default()).unwrap();
    fs::write(presets_dir.join("alpha-exported.json"), exported).unwrap();

    let catalog = list_presets(Some(&presets_dir));
    assert_eq!(catalog.diagnostics.len(), 1);
    assert_eq!(catalog.diagnostics[0].path, presets_dir.join("bad.json"));

    let ids: Vec<&str> = catalog.presets.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "default",
            "minimal",
            "compact",
            "detailed",
            "high-contrast",
            "nerd-font",
            "alpha-exported",
            "my-theme",
        ]
    );

    let minimal = catalog.get("minimal").unwrap();
    assert_eq!(
        minimal.source,
        PresetSource::User {
            path: presets_dir.join("minimal.json")
        }
    );
    assert_eq!(minimal.name, "Minimal Override");
    assert_eq!(minimal.lines[0].widgets[0].widget_type, widget_ids::CWD);

    let my_theme = catalog.get("my-theme").unwrap();
    assert_eq!(
        my_theme.source,
        PresetSource::User {
            path: presets_dir.join("my-theme.json")
        }
    );
    assert_eq!(
        my_theme.visual_globals.default_padding,
        PaddingSpec::new(2, 1)
    );
    assert_eq!(
        my_theme.visual_globals.default_separator.as_deref(),
        Some(" :: ")
    );
    assert!(my_theme.visual_globals.minimalist);

    // Other built-ins stay untouched.
    assert_eq!(
        catalog.get("detailed").unwrap().source,
        PresetSource::BuiltIn
    );
}

#[test]
fn apply_preset_preserves_title_with_notice_unless_include_title_enabled() {
    let mut custom = Config {
        title: TitleConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::CWD),
                WidgetInstance::new(widget_ids::GIT_STATUS),
            ],
            separator: Some(" @ ".to_owned()),
            max_length: Some(50),
            extra: BTreeMap::new(),
        },
        ..Config::default()
    };
    custom.globals.color_level = ColorLevel::Truecolor;
    custom.globals.number_format = NumberFormatConfig {
        mode: NumberFormatMode::Whole,
        decimals: Some(0),
    };
    custom
        .globals
        .extra
        .insert("user_flag".to_owned(), json!("keep"));
    custom
        .extra
        .insert("custom_root".to_owned(), json!({ "keep": true }));

    let detailed = builtin_presets()
        .into_iter()
        .find(|p| p.id == "detailed")
        .unwrap();

    // Default options: preserve title + emit TitlePreserved notice; preserve non-visual prefs.
    let res = apply_preset(&custom, &detailed, PresetApplyOptions::default());
    assert_eq!(res.config.lines, detailed.lines);
    assert_eq!(res.config.title, custom.title);
    assert_eq!(res.config.globals.color_level, ColorLevel::Truecolor);
    assert_eq!(
        res.config.globals.number_format,
        custom.globals.number_format
    );
    assert_eq!(res.config.globals.extra, custom.globals.extra);
    assert_eq!(res.config.extra, custom.extra);
    assert_eq!(res.notices.len(), 1);
    assert!(matches!(
        &res.notices[0],
        PresetNotice::TitlePreserved { preset_id, message }
            if preset_id == "detailed" && message.contains("title")
    ));

    // Explicit include_title: true replaces title and emits no notice.
    let res_title = apply_preset(
        &custom,
        &detailed,
        PresetApplyOptions {
            scope: PresetApplyScope::LayoutAndVisual,
            include_title: true,
        },
    );
    assert_eq!(res_title.config.title, detailed.title.clone().unwrap());
    assert!(res_title.notices.is_empty());

    // VisualOnly preserves lines, FullReset clears non-visual preferences & extra.
    let compact = builtin_presets()
        .into_iter()
        .find(|p| p.id == "compact")
        .unwrap();
    let visual = apply_preset(
        &custom,
        &compact,
        PresetApplyOptions {
            scope: PresetApplyScope::VisualOnly,
            include_title: false,
        },
    );
    assert_eq!(visual.config.lines, custom.lines);
    assert_eq!(
        visual.config.globals.default_padding,
        PaddingSpec::uniform(0)
    );
    assert_eq!(visual.config.title, custom.title);
    assert_eq!(visual.notices.len(), 1);

    let full = apply_preset(
        &custom,
        &compact,
        PresetApplyOptions {
            scope: PresetApplyScope::FullReset,
            include_title: true,
        },
    );
    assert_eq!(full.config.lines, compact.lines);
    assert_eq!(full.config.globals.color_level, ColorLevel::Auto);
    assert_eq!(
        full.config.globals.number_format,
        NumberFormatConfig::default()
    );
    assert!(full.config.globals.extra.is_empty());
    assert!(full.config.extra.is_empty());
    assert_eq!(full.config.title, compact.title.unwrap());
    assert!(full.notices.is_empty());
}

#[test]
fn portable_export_strips_local_metadata_and_round_trips_via_replace() {
    let mut cfg = Config::default();
    cfg.globals.minimalist = true;
    cfg.extra.insert(
        LOCAL_METADATA_KEY.to_owned(),
        json!({ "hostname": "workstation", "pid": 999 }),
    );
    cfg.extra
        .insert("portable_tag".to_owned(), json!("team-v1"));

    let exported = export_portable(&cfg).expect("export should succeed");
    assert!(exported.ends_with('\n'));

    let raw: Value = serde_json::from_str(&exported).unwrap();
    assert_eq!(raw["schemaVersion"], json!(CURRENT_SCHEMA_VERSION));
    assert!(raw.get(LOCAL_METADATA_KEY).is_none());
    assert_eq!(raw["portable_tag"], json!("team-v1"));

    let imported = import_config(&Config::default(), &exported, ImportMode::Replace)
        .expect("re-importing exported config should succeed");
    assert_eq!(imported.migrated_from, None);
    assert!(imported.safety_warnings.is_empty());
    assert!(imported.config.globals.minimalist);
    assert!(!imported.config.extra.contains_key(LOCAL_METADATA_KEY));
    assert_eq!(
        imported.config.extra.get("portable_tag"),
        Some(&json!("team-v1"))
    );
}

#[test]
fn import_replace_and_rfc7396_merge_cover_all_patch_and_version_cases() {
    let mut active = Config::default();
    active.globals.default_separator = Some(" :: ".to_owned());
    active.globals.default_padding = PaddingSpec::new(2, 0);
    active.globals.global_bold = true;
    active.globals.fg = Some(ColorSpec::Basic(BasicColor::BrightYellow));
    active.title.max_length = Some(120);
    active.lines = vec![LineConfig {
        widgets: vec![
            WidgetInstance::new(widget_ids::AGENT_STATE),
            WidgetInstance::new(widget_ids::CWD),
            WidgetInstance::new(widget_ids::GIT_STATUS),
        ],
        ..Default::default()
    }];

    // RFC 7396 Merge: omitted keys stay untouched, explicit default overwrites, null resets,
    // and _local from patch is stripped.
    let merge_json = r#"{
        "_local": { "should_not": "appear" },
        "globals": {
            "global_bold": false,
            "fg": null,
            "default_padding": null
        },
        "title": {
            "max_length": null
        }
    }"#;
    let merged = import_config(&active, merge_json, ImportMode::Merge).expect("merge succeeds");
    assert_eq!(merged.migrated_from, None);
    assert!(!merged.config.extra.contains_key(LOCAL_METADATA_KEY));
    assert_eq!(
        merged.config.globals.default_separator.as_deref(),
        Some(" :: ")
    );
    assert!(!merged.config.globals.global_bold);
    assert_eq!(merged.config.globals.fg, None);
    assert_eq!(
        merged.config.globals.default_padding,
        PaddingSpec::uniform(1)
    );
    assert_eq!(merged.config.title.max_length, Some(80));
    assert_eq!(merged.config.lines, active.lines);

    // Wholesale array replacement when lines / hide_when are present in Merge mode.
    let array_patch = r#"{
        "lines": [
            {
                "widgets": [
                    { "type": "model", "hide_when": ["no_data"] }
                ]
            }
        ]
    }"#;
    let merged_arrays =
        import_config(&active, array_patch, ImportMode::Merge).expect("array merge succeeds");
    assert_eq!(merged_arrays.config.lines.len(), 1);
    assert_eq!(merged_arrays.config.lines[0].widgets.len(), 1);
    assert_eq!(
        merged_arrays.config.lines[0].widgets[0].widget_type,
        widget_ids::MODEL
    );
    assert_eq!(
        merged_arrays.config.lines[0].widgets[0].hide_when,
        vec![HideCondition::NoData]
    );

    // Legacy v0 Replace migrates and replaces full config.
    let legacy_replace = r#"{
        "lines": [[{ "type": "cost" }]]
    }"#;
    let replaced =
        import_config(&active, legacy_replace, ImportMode::Replace).expect("v0 replace succeeds");
    assert_eq!(replaced.migrated_from, Some(0));
    assert_eq!(replaced.config.lines.len(), 1);
    assert_eq!(
        replaced.config.lines[0].widgets[0].widget_type,
        widget_ids::COST
    );
    assert_eq!(
        replaced.config.globals.default_separator.as_deref(),
        Some(" | ")
    );

    // Future schemaVersion rejected in both Replace and Merge modes.
    for mode in [ImportMode::Replace, ImportMode::Merge] {
        let err = import_config(&active, r#"{ "schemaVersion": 42 }"#, mode)
            .expect_err("future version must fail");
        assert!(matches!(
            err,
            TransferError::Migration(MigrationError::UnsupportedVersion {
                found: 42,
                max_supported: 1
            })
        ));
    }
}

#[test]
fn pre_import_safety_inspection_flags_custom_commands_in_lines_title_and_root() {
    let payload = r#"{
        "schemaVersion": 1,
        "lines": [
            {
                "widgets": [
                    { "type": "cwd" },
                    { "type": "custom_command", "options": { "command": "git rev-parse --short HEAD" } }
                ]
            }
        ],
        "title": {
            "widgets": [
                { "type": "custom_command", "options": { "command": "whoami" } }
            ]
        },
        "custom_commands": [
            { "name": "who", "command": "whoami" }
        ]
    }"#;

    let raw: Value = serde_json::from_str(payload).unwrap();
    let inspected: Vec<ImportSafetyWarning> = inspect_import_safety(&raw);
    assert_eq!(inspected.len(), 3);
    assert_eq!(inspected[0].location, "lines[0].widgets[1]");
    assert_eq!(inspected[0].widget_type, "custom_command");
    assert!(inspected[0].summary.contains("git rev-parse"));
    assert_eq!(inspected[1].location, "title.widgets[0]");
    assert_eq!(inspected[1].widget_type, "custom_command");
    assert_eq!(inspected[2].location, "custom_commands");
    assert_eq!(inspected[2].widget_type, "custom_command");

    let imported = import_config(&Config::default(), payload, ImportMode::Merge)
        .expect("import with custom_command metadata parses cleanly with warnings");
    assert_eq!(imported.safety_warnings, inspected);
}
