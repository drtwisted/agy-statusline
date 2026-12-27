use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::config::{
    BasicColor, CURRENT_SCHEMA_VERSION, CapJoinMode, CapsuleFillMode, CenterMode, ColorLevel,
    ColorSpec, Config, HideCondition, ImportMode, ImportSafetyWarning, LOCAL_METADATA_KEY,
    LineConfig, MigrationError, NerdFontMode, NumberFormatConfig, NumberFormatMode, PaddingSpec,
    Preset, PresetApplyOptions, PresetApplyScope, PresetNotice, PresetSource, ShareableTheme,
    ThemeExportOptions, ThemeKind, ThemePalette, TitleConfig, TransferError, VisualGlobals,
    WidgetInstance, apply_preset, builtin_presets, decode_theme, encode_theme_share,
    export_portable, export_theme_json, import_config, inspect_import_safety, list_presets,
    presets_dir_for_config, save_theme_preset, widget_ids,
};
use agy_statusline::render::{
    DEFAULT_CAPSULE_SURFACE_ALT_BG, DEFAULT_CAPSULE_SURFACE_BG, RenderEngine, RenderOptions,
};
use agy_statusline::widgets::{MockScenario, WidgetCategory};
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

const EXPECTED_BUILTIN_IDS: [&str; 31] = [
    "default",
    "minimal",
    "compact",
    "detailed",
    "powerline",
    "nerd-font",
    "pilled",
    "kanagawa-wave",
    "kanagawa-dragon",
    "kanagawa-lotus",
    "catppuccin-mocha",
    "catppuccin-macchiato",
    "catppuccin-latte",
    "tokyo-night",
    "tokyo-night-storm",
    "gruvbox-dark",
    "gruvbox-light",
    "rose-pine",
    "rose-pine-moon",
    "nord",
    "dracula",
    "everforest-dark",
    "one-dark",
    "high-contrast",
    "kanagawa-powerline",
    "tokyo-night-detailed",
    "catppuccin-compact",
    "catppuccin-pilled",
    "tokyo-night-pilled",
    "kanagawa-pilled",
    "center-pilled",
];

#[test]
fn thirtyone_builtin_presets_are_canonical_and_deterministic() {
    let catalog = list_presets(None);
    assert!(catalog.diagnostics.is_empty());
    assert_eq!(catalog.presets.len(), 31);

    let ids: Vec<&str> = catalog.presets.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, EXPECTED_BUILTIN_IDS);

    for preset in &catalog.presets {
        assert_eq!(preset.source, PresetSource::BuiltIn);
        if preset.kind == ThemeKind::Color {
            assert!(
                preset.lines.is_empty(),
                "color preset '{}' must have empty lines",
                preset.id
            );
            assert!(preset.title.is_none());
            assert!(preset.visual_globals.palette.is_some());
        } else {
            assert!(
                !preset.lines.is_empty(),
                "non-color preset '{}' must define lines",
                preset.id
            );
        }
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

    // First four layout presets remain ASCII-safe and untagged with "nerd-font".
    for preset in &catalog.presets[..4] {
        assert!(!preset.tags.iter().any(|t| t == "nerd-font"));
        if let Some(sep) = &preset.visual_globals.default_separator {
            assert!(sep.is_ascii());
        }
    }

    // powerline layout uses chained \u{e0b0} transitions with zero hardcoded bg or options.icon.
    let powerline = catalog.get("powerline").expect("powerline preset exists");
    assert_eq!(powerline.kind, ThemeKind::Layout);
    assert!(powerline.tags.iter().any(|t| t == "powerline"));
    assert_eq!(powerline.visual_globals.cap_join, CapJoinMode::Chained);
    assert_eq!(powerline.visual_globals.start_cap, None);
    assert_eq!(
        powerline.visual_globals.end_cap.as_deref(),
        Some("\u{e0b0}")
    );
    assert_eq!(
        powerline.visual_globals.default_padding,
        PaddingSpec::uniform(1)
    );
    assert_eq!(powerline.visual_globals.default_separator, None);
    assert_eq!(
        powerline.visual_globals.capsule_fill,
        CapsuleFillMode::Auto
    );
    assert!(
        powerline
            .lines
            .iter()
            .flat_map(|l| l.widgets.iter())
            .all(|w| !w.options.contains_key("icon") && w.bg.is_none())
    );

    // All 5 pilled and 2 powerline presets must leave every widget's bg unset.
    for id in [
        "powerline",
        "kanagawa-powerline",
        "pilled",
        "catppuccin-pilled",
        "tokyo-night-pilled",
        "kanagawa-pilled",
        "center-pilled",
    ] {
        let preset = catalog.get(id).expect("surface-backed preset exists");
        assert!(
            preset
                .lines
                .iter()
                .flat_map(|l| l.widgets.iter())
                .all(|w| w.bg.is_none()),
            "preset '{id}' must not stamp hardcoded per-widget bg overrides"
        );
    }

    // nerd-font preset is reclassified to Layout, explicitly tagged, and keeps Nerd Font icons.
    let nerd_font = catalog.get("nerd-font").expect("nerd-font preset exists");
    assert_eq!(nerd_font.kind, ThemeKind::Layout);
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
    // Override existing built-in "minimal" and color built-in "kanagawa-wave".
    fs::write(
        presets_dir.join("minimal.json"),
        r#"{
            "id": "minimal",
            "name": "Minimal Override",
            "kind": "layout",
            "lines": [{ "widgets": [{ "type": "cwd" }] }]
        }"#,
    )
    .unwrap();
    fs::write(
        presets_dir.join("kanagawa-wave.json"),
        r##"{
            "id": "kanagawa-wave",
            "name": "Kanagawa Wave Override",
            "kind": "color",
            "palette": {
                "fg": "#eaeaea",
                "bg": "#111111"
            }
        }"##,
    )
    .unwrap();

    // Even an exported portable config dropped into presets/ loads cleanly.
    let exported = export_portable(&Config::default()).unwrap();
    fs::write(presets_dir.join("alpha-exported.json"), exported).unwrap();

    let catalog = list_presets(Some(&presets_dir));
    assert_eq!(catalog.diagnostics.len(), 1);
    assert_eq!(catalog.diagnostics[0].path, presets_dir.join("bad.json"));

    let ids: Vec<&str> = catalog.presets.iter().map(|p| p.id.as_str()).collect();
    let mut expected_ids = EXPECTED_BUILTIN_IDS.to_vec();
    expected_ids.extend(["alpha-exported", "my-theme"]);
    assert_eq!(ids, expected_ids);

    let minimal = catalog.get("minimal").unwrap();
    assert_eq!(
        minimal.source,
        PresetSource::User {
            path: presets_dir.join("minimal.json")
        }
    );
    assert_eq!(minimal.name, "Minimal Override");
    assert_eq!(minimal.lines[0].widgets[0].widget_type, widget_ids::CWD);

    let kanagawa = catalog.get("kanagawa-wave").unwrap();
    assert_eq!(
        kanagawa.source,
        PresetSource::User {
            path: presets_dir.join("kanagawa-wave.json")
        }
    );
    assert_eq!(kanagawa.name, "Kanagawa Wave Override");
    assert_eq!(kanagawa.kind, ThemeKind::Color);
    assert!(kanagawa.lines.is_empty());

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

#[test]
fn builtin_kinds_and_by_kind_filter_preserve_catalog_order() {
    let catalog = list_presets(None);

    let layout_ids: Vec<&str> = catalog
        .by_kind(ThemeKind::Layout)
        .into_iter()
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(
        layout_ids,
        vec![
            "default",
            "minimal",
            "compact",
            "detailed",
            "powerline",
            "nerd-font",
            "pilled",
        ]
    );

    let color_ids: Vec<&str> = catalog
        .by_kind(ThemeKind::Color)
        .into_iter()
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(color_ids, &EXPECTED_BUILTIN_IDS[7..23]);

    let compound_ids: Vec<&str> = catalog
        .by_kind(ThemeKind::Compound)
        .into_iter()
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(
        compound_ids,
        vec![
            "high-contrast",
            "kanagawa-powerline",
            "tokyo-night-detailed",
            "catppuccin-compact",
            "catppuccin-pilled",
            "tokyo-night-pilled",
            "kanagawa-pilled",
            "center-pilled",
        ]
    );
}

#[test]
fn orthogonal_powerline_nerd_font_and_compound_showcases_compose_cleanly() {
    let catalog = list_presets(None);
    let kanagawa = catalog.get("kanagawa-wave").unwrap();
    let powerline = catalog.get("powerline").unwrap();
    let nerd_font = catalog.get("nerd-font").unwrap();

    let mut base = Config::default();
    base.globals.use_theme_bg = true;
    base.globals.nerd_font = NerdFontMode::On;
    base.globals.color_level = ColorLevel::Truecolor;
    base.globals.number_format = NumberFormatConfig {
        mode: NumberFormatMode::Precise,
        decimals: Some(2),
    };
    base.extra
        .insert(LOCAL_METADATA_KEY.to_owned(), json!({ "host": "dev" }));

    let with_color = apply_preset(&base, kanagawa, PresetApplyOptions::default());
    assert!(with_color.notices.is_empty());
    let expected_palette = kanagawa.visual_globals.palette.clone();
    assert_eq!(with_color.config.globals.palette, expected_palette);

    let with_powerline = apply_preset(&with_color.config, powerline, PresetApplyOptions::default());
    assert_eq!(with_powerline.config.lines, powerline.lines);
    assert_eq!(with_powerline.config.globals.default_separator, None);
    assert_eq!(
        with_powerline.config.globals.default_padding,
        PaddingSpec::uniform(1)
    );
    assert_eq!(
        with_powerline.config.globals.end_cap.as_deref(),
        Some("\u{e0b0}")
    );
    assert_eq!(
        with_powerline.config.globals.cap_join,
        CapJoinMode::Chained
    );
    assert_eq!(with_powerline.config.globals.palette, expected_palette);
    assert!(
        with_powerline
            .config
            .lines
            .iter()
            .flat_map(|l| l.widgets.iter())
            .all(|w| !w.options.contains_key("icon") && w.bg.is_none())
    );

    let with_nerd_font = apply_preset(&with_color.config, nerd_font, PresetApplyOptions::default());
    assert_eq!(with_nerd_font.config.lines, nerd_font.lines);
    assert_eq!(with_nerd_font.config.globals.palette, expected_palette);
    assert!(
        with_nerd_font
            .config
            .lines
            .iter()
            .flat_map(|l| l.widgets.iter())
            .any(|w| w.options.contains_key("icon"))
    );

    for (compound_id, layout_id, color_id) in [
        ("kanagawa-powerline", "powerline", "kanagawa-wave"),
        ("tokyo-night-detailed", "detailed", "tokyo-night"),
        ("catppuccin-compact", "compact", "catppuccin-mocha"),
    ] {
        let compound = catalog.get(compound_id).unwrap();
        let expected_layout = catalog.get(layout_id).unwrap();
        let expected_color = catalog.get(color_id).unwrap();

        let res = apply_preset(&base, compound, PresetApplyOptions::default());
        assert_eq!(res.config.lines, expected_layout.lines);
        assert_eq!(
            res.config.globals.default_separator,
            expected_layout.visual_globals.default_separator
        );
        assert_eq!(
            res.config.globals.default_padding,
            expected_layout.visual_globals.default_padding
        );
        assert_eq!(
            res.config.globals.minimalist,
            expected_layout.visual_globals.minimalist
        );
        assert_eq!(
            res.config.globals.palette,
            expected_color.visual_globals.palette
        );
        assert!(res.config.globals.use_theme_bg);
        assert_eq!(res.config.globals.nerd_font, NerdFontMode::On);
        assert_eq!(res.config.globals.color_level, ColorLevel::Truecolor);
        assert_eq!(res.config.globals.number_format, base.globals.number_format);
        assert_eq!(res.config.extra, base.extra);
    }
}

#[test]
fn orthogonal_layout_and_color_preset_composition_preserves_user_preferences() {
    let palette = ThemePalette {
        fg: Some(ColorSpec::Rgb {
            r: 0xc0,
            g: 0xca,
            b: 0xf5,
        }),
        bg: Some(ColorSpec::Rgb {
            r: 0x1a,
            g: 0x1b,
            b: 0x26,
        }),
        surface: Some(ColorSpec::Rgb {
            r: 0x29,
            g: 0x2e,
            b: 0x42,
        }),
        surface_alt: Some(ColorSpec::Rgb {
            r: 0x36,
            g: 0x3c,
            b: 0x56,
        }),
        muted: Some(ColorSpec::Ansi256(245)),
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
            ColorSpec::Basic(BasicColor::BrightMagenta),
        )]),
    };

    let color_preset = Preset {
        id: "tokyo-night".to_owned(),
        name: "Tokyo Night".to_owned(),
        description: "Color palette theme".to_owned(),
        tags: vec!["color".to_owned()],
        kind: ThemeKind::Color,
        source: PresetSource::BuiltIn,
        lines: Vec::new(),
        title: None,
        visual_globals: VisualGlobals {
            fg: Some(ColorSpec::Basic(BasicColor::White)),
            bg: Some(ColorSpec::Basic(BasicColor::Black)),
            inherit_colors: true,
            global_bold: false,
            palette: Some(palette.clone()),
            ..VisualGlobals::default()
        },
    };

    let mut custom = Config {
        lines: vec![LineConfig {
            widgets: vec![WidgetInstance::new(widget_ids::CWD)],
            ..Default::default()
        }],
        title: TitleConfig {
            widgets: vec![WidgetInstance::new(widget_ids::MODEL)],
            separator: Some(" :: ".to_owned()),
            max_length: Some(60),
            extra: BTreeMap::new(),
        },
        ..Config::default()
    };
    custom.globals.default_separator = Some(" -> ".to_owned());
    custom.globals.default_padding = PaddingSpec::new(2, 2);
    custom.globals.use_theme_bg = true;
    custom.globals.nerd_font = NerdFontMode::On;
    custom.globals.color_level = ColorLevel::Truecolor;
    custom.globals.number_format = NumberFormatConfig {
        mode: NumberFormatMode::Precise,
        decimals: Some(2),
    };

    // Applying a color preset preserves lines, title, structural globals, and user preferences,
    // and emits no TitlePreserved notice.
    let color_res = apply_preset(&custom, &color_preset, PresetApplyOptions::default());
    assert!(color_res.notices.is_empty());
    assert_eq!(color_res.config.lines, custom.lines);
    assert_eq!(color_res.config.title, custom.title);
    assert_eq!(
        color_res.config.globals.default_separator.as_deref(),
        Some(" -> ")
    );
    assert_eq!(
        color_res.config.globals.default_padding,
        PaddingSpec::new(2, 2)
    );
    assert_eq!(color_res.config.globals.palette, Some(palette.clone()));
    assert!(color_res.config.globals.use_theme_bg);
    assert_eq!(color_res.config.globals.nerd_font, NerdFontMode::On);
    assert_eq!(color_res.config.globals.color_level, ColorLevel::Truecolor);
    assert_eq!(
        color_res.config.globals.number_format,
        custom.globals.number_format
    );

    // Applying `detailed` (ThemeKind::Layout) afterwards preserves active palette/colors and prefs,
    // while emitting a TitlePreserved notice.
    let detailed = list_presets(None).get("detailed").unwrap().clone();
    let layout_res = apply_preset(&color_res.config, &detailed, PresetApplyOptions::default());
    assert_eq!(layout_res.config.lines, detailed.lines);
    assert_eq!(layout_res.config.title, custom.title);
    assert_eq!(layout_res.config.globals.palette, Some(palette));
    assert_eq!(
        layout_res.config.globals.fg,
        Some(ColorSpec::Basic(BasicColor::White))
    );
    assert_eq!(
        layout_res.config.globals.bg,
        Some(ColorSpec::Basic(BasicColor::Black))
    );
    assert!(layout_res.config.globals.use_theme_bg);
    assert_eq!(layout_res.config.globals.nerd_font, NerdFontMode::On);
    assert_eq!(layout_res.config.globals.color_level, ColorLevel::Truecolor);
    assert_eq!(
        layout_res.config.globals.number_format,
        custom.globals.number_format
    );
    assert_eq!(layout_res.notices.len(), 1);
    assert!(matches!(
        &layout_res.notices[0],
        PresetNotice::TitlePreserved { preset_id, .. } if preset_id == "detailed"
    ));

    // Orthogonal Layout + Color composition for capsule_fill, cap_join, surface, and surface_alt.
    let mut shaped_layout = detailed;
    shaped_layout.id = "shaped-layout".to_owned();
    shaped_layout.visual_globals.start_cap = Some("\u{e0b0}".to_owned());
    shaped_layout.visual_globals.end_cap = Some("\u{e0b0}".to_owned());
    shaped_layout.visual_globals.center_mode = CenterMode::Mirror;
    shaped_layout.visual_globals.capsule_fill = CapsuleFillMode::On;
    shaped_layout.visual_globals.cap_join = CapJoinMode::Chained;

    let mut shaped_color = color_preset;
    shaped_color.visual_globals.capsule_fill = CapsuleFillMode::Off;
    shaped_color.visual_globals.cap_join = CapJoinMode::Standalone;

    let after_shaped_layout = apply_preset(&custom, &shaped_layout, PresetApplyOptions::default());
    let shaped_both = apply_preset(
        &after_shaped_layout.config,
        &shaped_color,
        PresetApplyOptions::default(),
    );
    assert_eq!(
        shaped_both.config.globals.capsule_fill,
        CapsuleFillMode::On
    );
    assert_eq!(shaped_both.config.globals.cap_join, CapJoinMode::Chained);
    assert_eq!(
        shaped_both.config.globals.center_mode,
        CenterMode::Mirror
    );
    assert_eq!(
        shaped_both
            .config
            .globals
            .palette
            .as_ref()
            .and_then(|p| p.surface),
        Some(ColorSpec::Rgb {
            r: 0x29,
            g: 0x2e,
            b: 0x42,
        })
    );
    assert_eq!(
        shaped_both
            .config
            .globals
            .palette
            .as_ref()
            .and_then(|p| p.surface_alt),
        Some(ColorSpec::Rgb {
            r: 0x36,
            g: 0x3c,
            b: 0x56,
        })
    );
    assert!(shaped_both.config.globals.use_theme_bg);
    assert_eq!(shaped_both.config.globals.nerd_font, NerdFontMode::On);
    assert_eq!(shaped_both.config.globals.color_level, ColorLevel::Truecolor);
}

#[test]
fn user_presets_support_color_only_legacy_compound_and_top_level_or_nested_palette() {
    let temp = TempDirGuard::new("user_color_and_legacy");
    let presets_dir = temp.path().join("presets");
    fs::create_dir_all(&presets_dir).unwrap();

    fs::write(
        presets_dir.join("legacy.json"),
        r#"{
            "lines": [{ "widgets": [{ "type": "agent_state" }, { "type": "cwd" }] }]
        }"#,
    )
    .unwrap();
    fs::write(
        presets_dir.join("my-colors.json"),
        r##"{
            "name": "My Colors",
            "kind": "color",
            "palette": {
                "fg": "#d8dee9",
                "bg": "#2e3440",
                "warning": "bright_yellow",
                "widgets": { "model": "bright_cyan" }
            }
        }"##,
    )
    .unwrap();
    fs::write(
        presets_dir.join("nested-globals-color.json"),
        r#"{
            "kind": "color",
            "globals": {
                "palette": {
                    "success": "green"
                }
            }
        }"#,
    )
    .unwrap();
    fs::write(
        presets_dir.join("missing-lines.json"),
        r#"{
            "name": "Missing Lines Compound"
        }"#,
    )
    .unwrap();

    let catalog = list_presets(Some(&presets_dir));
    assert_eq!(catalog.diagnostics.len(), 1);
    assert_eq!(
        catalog.diagnostics[0].path,
        presets_dir.join("missing-lines.json")
    );

    let legacy = catalog.get("legacy").expect("legacy preset loaded");
    assert_eq!(legacy.kind, ThemeKind::Compound);
    assert_eq!(legacy.lines.len(), 1);

    let my_colors = catalog.get("my-colors").expect("my-colors preset loaded");
    assert_eq!(my_colors.kind, ThemeKind::Color);
    assert!(my_colors.lines.is_empty());
    assert_eq!(
        my_colors
            .visual_globals
            .palette
            .as_ref()
            .and_then(|p| p.warning),
        Some(ColorSpec::Basic(BasicColor::BrightYellow))
    );

    let color_ids: Vec<&str> = catalog
        .by_kind(ThemeKind::Color)
        .into_iter()
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(color_ids.len(), 18);
    assert_eq!(&color_ids[16..], ["my-colors", "nested-globals-color"]);
}

#[test]
fn portable_export_and_import_preserve_palette_use_theme_bg_and_nerd_font() {
    let mut cfg = Config::default();
    cfg.globals.nerd_font = NerdFontMode::On;
    cfg.globals.use_theme_bg = true;
    cfg.globals.palette = Some(ThemePalette {
        fg: Some(ColorSpec::Rgb {
            r: 0xeb,
            g: 0xdb,
            b: 0xb2,
        }),
        bg: Some(ColorSpec::Rgb {
            r: 0x28,
            g: 0x28,
            b: 0x28,
        }),
        categories: BTreeMap::from([(
            WidgetCategory::UsageBudget.id().to_owned(),
            ColorSpec::Basic(BasicColor::BrightYellow),
        )]),
        widgets: BTreeMap::from([(
            widget_ids::QUOTA.to_owned(),
            ColorSpec::Basic(BasicColor::BrightGreen),
        )]),
        ..ThemePalette::default()
    });
    cfg.extra.insert(
        LOCAL_METADATA_KEY.to_owned(),
        json!({ "machine": "local-only" }),
    );

    let exported = export_portable(&cfg).expect("export portable theme config");
    let raw: Value = serde_json::from_str(&exported).unwrap();
    assert!(raw.get(LOCAL_METADATA_KEY).is_none());
    assert_eq!(raw["globals"]["nerd_font"], json!("on"));
    assert_eq!(raw["globals"]["use_theme_bg"], json!(true));
    assert!(raw["globals"]["palette"].is_object());

    let imported = import_config(&Config::default(), &exported, ImportMode::Replace)
        .expect("import exported theme config");
    assert_eq!(imported.config.globals.palette, cfg.globals.palette);
    assert!(imported.config.globals.use_theme_bg);
    assert_eq!(imported.config.globals.nerd_font, NerdFontMode::On);
    assert!(!imported.config.extra.contains_key(LOCAL_METADATA_KEY));

    // RFC 7396 Merge can clear palette with null while preserving nerd_font/use_theme_bg.
    let reset_patch = r#"{ "globals": { "palette": null } }"#;
    let merged = import_config(&imported.config, reset_patch, ImportMode::Merge)
        .expect("merge null palette reset");
    assert_eq!(merged.config.globals.palette, None);
    assert!(merged.config.globals.use_theme_bg);
    assert_eq!(merged.config.globals.nerd_font, NerdFontMode::On);
}

#[test]
fn shareable_theme_round_trips_capsule_fill_cap_join_and_surfaces_in_json_and_share_string() {
    let mut cfg = Config::default();
    cfg.extra
        .insert(LOCAL_METADATA_KEY.to_owned(), json!({ "host": "local" }));
    cfg.globals.start_cap = Some("\u{e0b0}".to_owned());
    cfg.globals.end_cap = Some("\u{e0b0}".to_owned());
    cfg.globals.center_mode = CenterMode::Mirror;
    cfg.globals.capsule_fill = CapsuleFillMode::On;
    cfg.globals.cap_join = CapJoinMode::Chained;
    cfg.globals.start_cap_fg = Some(ColorSpec::Basic(BasicColor::BrightBlue));
    cfg.globals.end_cap_fg = Some(ColorSpec::Basic(BasicColor::BrightCyan));
    cfg.globals.palette = Some(ThemePalette {
        fg: Some(ColorSpec::Rgb {
            r: 0xdc,
            g: 0xd7,
            b: 0xba,
        }),
        bg: Some(ColorSpec::Rgb {
            r: 0x1f,
            g: 0x1f,
            b: 0x28,
        }),
        surface: Some(ColorSpec::Rgb {
            r: 0x2a,
            g: 0x2a,
            b: 0x37,
        }),
        surface_alt: Some(ColorSpec::Rgb {
            r: 0x36,
            g: 0x36,
            b: 0x46,
        }),
        ..ThemePalette::default()
    });

    // Compound theme round-trip (.json + agyt1z: + list_presets).
    let compound = ShareableTheme::from_config(
        &cfg,
        &ThemeExportOptions {
            id: Some("chained-kanagawa".to_owned()),
            name: Some("Chained Kanagawa".to_owned()),
            description: Some("Chained powerline surfaces".to_owned()),
            tags: vec!["chained".to_owned()],
            kind: ThemeKind::Compound,
            include_title: true,
        },
    );
    let json_text = export_theme_json(&compound).expect("export compound json");
    let raw_json: Value = serde_json::from_str(&json_text).unwrap();
    assert!(raw_json.get(LOCAL_METADATA_KEY).is_none());
    assert!(raw_json.get("source").is_none());
    assert_eq!(raw_json["visual_globals"]["capsule_fill"], json!("on"));
    assert_eq!(raw_json["visual_globals"]["cap_join"], json!("chained"));
    assert_eq!(
        raw_json["visual_globals"]["palette"]["surface"],
        json!("#2a2a37")
    );
    assert_eq!(
        raw_json["visual_globals"]["palette"]["surface_alt"],
        json!("#363646")
    );

    assert_eq!(decode_theme(&json_text).unwrap().theme, compound);
    let token = encode_theme_share(&compound).expect("encode compound share");
    assert_eq!(decode_theme(&token).unwrap().theme, compound);

    let temp = TempDirGuard::new("share_surfaces_list_presets");
    save_theme_preset(temp.path(), &compound, false).expect("save preset");
    let catalog = list_presets(Some(temp.path()));
    assert!(catalog.diagnostics.is_empty());
    let loaded = catalog.get("chained-kanagawa").expect("loaded preset");
    assert_eq!(loaded.visual_globals, compound.visual_globals);
    assert_eq!(loaded.lines, compound.lines);
    assert_eq!(loaded.title, compound.title);

    // Color theme omits lines/title while preserving surface & surface_alt.
    let color_only = ShareableTheme::from_config(
        &cfg,
        &ThemeExportOptions {
            id: Some("surface-colors".to_owned()),
            name: Some("Surface Colors".to_owned()),
            kind: ThemeKind::Color,
            include_title: true,
            ..Default::default()
        },
    );
    let color_json = export_theme_json(&color_only).expect("export color json");
    let color_val: Value = serde_json::from_str(&color_json).unwrap();
    assert!(color_val.get("lines").is_none());
    assert!(color_val.get("title").is_none());
    assert_eq!(
        color_val["visual_globals"]["palette"]["surface"],
        json!("#2a2a37")
    );
    assert_eq!(
        color_val["visual_globals"]["palette"]["surface_alt"],
        json!("#363646")
    );
    assert_eq!(
        decode_theme(&encode_theme_share(&color_only).unwrap())
            .unwrap()
            .theme,
        color_only
    );
}

#[test]
fn surface_backed_pilled_and_powerline_compose_with_all_color_palettes_and_new_widgets() {
    let catalog = list_presets(None);
    let engine = RenderEngine::with_builtins();
    let ctx = MockScenario::Working.build_context();
    let color_presets = catalog.by_kind(ThemeKind::Color);
    assert_eq!(color_presets.len(), 16);

    let pilled = catalog.get("pilled").expect("pilled preset");
    let powerline = catalog.get("powerline").expect("powerline preset");
    let opts = RenderOptions::default()
        .with_color_level(ColorLevel::Truecolor)
        .with_nerd_font(true)
        .with_home_dir("/Users/dev")
        .with_terminal_width(180);

    // Unstyled `pilled` (no palette) falls back to neutral Ansi256(237) even for a newly added widget.
    let mut unstyled_pilled = apply_preset(&Config::default(), pilled, PresetApplyOptions::default()).config;
    let mut new_widget = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
    new_widget.options.insert("text".to_owned(), json!("NEW"));
    unstyled_pilled.lines[0].widgets.push(new_widget.clone());
    assert!(
        unstyled_pilled.lines[0]
            .widgets
            .iter()
            .all(|w| w.bg.is_none())
    );
    let rendered_unstyled_pilled = engine.render_status_line(&unstyled_pilled, &ctx, &opts);
    let new_run = rendered_unstyled_pilled.lines[0]
        .styled_runs
        .iter()
        .find(|r| r.text.contains("NEW"))
        .expect("NEW widget run present in unstyled pilled");
    assert_eq!(new_run.bg, Some(DEFAULT_CAPSULE_SURFACE_BG));

    // Unstyled `powerline` (no palette) falls back to neutral Ansi256(237) / Ansi256(239).
    let mut unstyled_pl = apply_preset(&Config::default(), powerline, PresetApplyOptions::default()).config;
    unstyled_pl.lines[0].widgets.push(new_widget.clone());
    let rendered_unstyled_pl = engine.render_status_line(&unstyled_pl, &ctx, &opts);
    let pl_bgs: Vec<ColorSpec> = rendered_unstyled_pl.lines[0]
        .styled_runs
        .iter()
        .filter(|r| r.text.contains("WORKING") || r.text.contains("/Users/") || r.text.contains("NEW"))
        .filter_map(|r| r.bg)
        .collect();
    assert!(pl_bgs.contains(&DEFAULT_CAPSULE_SURFACE_BG));
    assert!(pl_bgs.contains(&DEFAULT_CAPSULE_SURFACE_ALT_BG));

    // Every Color preset composes orthogonally with both `pilled` and `powerline`,
    // and newly added widgets automatically inherit the active palette surface.
    for color in color_presets {
        let palette = color
            .visual_globals
            .palette
            .as_ref()
            .expect("color preset palette");
        let surface = palette.surface.expect("palette surface");
        let surface_alt = palette.surface_alt.expect("palette surface_alt");

        for layout in [pilled, powerline] {
            let layout_then_color = apply_preset(
                &apply_preset(&Config::default(), layout, PresetApplyOptions::default()).config,
                color,
                PresetApplyOptions::default(),
            )
            .config;
            let color_then_layout = apply_preset(
                &apply_preset(&Config::default(), color, PresetApplyOptions::default()).config,
                layout,
                PresetApplyOptions::default(),
            )
            .config;
            assert_eq!(
                layout_then_color, color_then_layout,
                "composition order mismatch for '{}' x '{}'",
                layout.id, color.id
            );
            assert!(
                layout_then_color
                    .lines
                    .iter()
                    .flat_map(|l| l.widgets.iter())
                    .all(|w| w.bg.is_none())
            );

            let mut with_new = layout_then_color;
            with_new.lines[0].widgets.push(new_widget.clone());
            let rendered = engine.render_status_line(&with_new, &ctx, &opts);
            let run = rendered.lines[0]
                .styled_runs
                .iter()
                .find(|r| r.text.contains("NEW"))
                .unwrap_or_else(|| {
                    panic!(
                        "NEW widget missing for '{}' x '{}': {:?}",
                        layout.id, color.id, rendered.lines[0].plain
                    )
                });
            if layout.id == "pilled" {
                assert_eq!(
                    run.bg,
                    Some(surface),
                    "pilled x '{}' NEW widget must inherit palette.surface",
                    color.id
                );
            } else {
                assert!(
                    run.bg == Some(surface) || run.bg == Some(surface_alt),
                    "powerline x '{}' NEW widget must inherit surface or surface_alt, got {:?}",
                    color.id,
                    run.bg
                );
            }
        }
    }
}
