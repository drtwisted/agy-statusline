use std::collections::{BTreeMap, BTreeSet};

use agy_statusline::config::{
    BasicColor, CURRENT_SCHEMA_VERSION, ColorLevel, ColorSpec, Config, HideCondition, MergeMode,
    NerdFontMode, NumberFormatConfig, NumberFormatMode, PaddingSpec, ThemePalette, widget_ids,
};
use agy_statusline::widgets::WidgetCategory;
use serde_json::json;

#[test]
fn canonical_widget_ids_are_unique_and_snake_case() {
    assert_eq!(widget_ids::ALL.len(), 33);
    let unique: BTreeSet<&str> = widget_ids::ALL.iter().copied().collect();
    assert_eq!(unique.len(), widget_ids::ALL.len());

    let legacy_22 = [
        widget_ids::AGENT_STATE,
        widget_ids::TOOL_CONFIRMATION,
        widget_ids::MODEL,
        widget_ids::CONTEXT_WINDOW,
        widget_ids::CONTEXT_BAR,
        widget_ids::TOKENS,
        widget_ids::QUOTA,
        widget_ids::COST,
        widget_ids::ACTIVITY,
        widget_ids::MODES,
        widget_ids::SESSION_INFO,
        widget_ids::CWD,
        widget_ids::TERMINAL_WIDTH,
        widget_ids::SESSION_CLOCK,
        widget_ids::GIT_STATUS,
        widget_ids::GIT_WORKTREE,
        widget_ids::GIT_REMOTE,
        widget_ids::CUSTOM_TEXT,
        widget_ids::SEPARATOR,
        widget_ids::FLEX_SPACER,
        widget_ids::LINK,
        widget_ids::MEMORY,
    ];
    for id in legacy_22 {
        assert!(widget_ids::is_canonical(id), "missing legacy ID: {id}");
    }

    let added_11 = [
        widget_ids::SUBAGENTS,
        widget_ids::TASKS,
        widget_ids::CYCLE_MODE,
        widget_ids::SANDBOX,
        widget_ids::VIM_MODE,
        widget_ids::CONVERSATION_TITLE,
        widget_ids::ACCOUNT,
        widget_ids::CLI_VERSION,
        widget_ids::GIT_BRANCH,
        widget_ids::GIT_CHANGES,
        widget_ids::CUSTOM_SYMBOL,
    ];
    for id in added_11 {
        assert!(widget_ids::is_canonical(id), "missing new ID: {id}");
    }

    for id in widget_ids::ALL {
        assert!(!id.is_empty());
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit()),
            "widget ID must be snake_case: {id}"
        );
        assert!(widget_ids::is_canonical(id));
    }

    assert!(!widget_ids::is_canonical("custom_command"));
}

#[test]
fn zero_config_default_matches_expected_layout_and_round_trips() {
    let cfg = Config::default();

    assert_eq!(cfg.schema_version, CURRENT_SCHEMA_VERSION);
    assert_eq!(cfg.lines.len(), 1);

    let line_types: Vec<&str> = cfg.lines[0]
        .widgets
        .iter()
        .map(|w| w.widget_type.as_str())
        .collect();
    assert_eq!(
        line_types,
        vec![
            widget_ids::AGENT_STATE,
            widget_ids::TOOL_CONFIRMATION,
            widget_ids::CWD,
            widget_ids::GIT_STATUS,
            widget_ids::FLEX_SPACER,
            widget_ids::MODEL,
            widget_ids::CONTEXT_WINDOW,
            widget_ids::COST,
        ]
    );
    assert_eq!(
        cfg.lines[0].widgets[1].hide_when,
        vec![HideCondition::DefaultValue]
    );
    assert_eq!(
        cfg.lines[0].widgets[3].hide_when,
        vec![HideCondition::NoVcs]
    );
    assert_eq!(cfg.lines[0].widgets[7].hide_when, vec![HideCondition::Zero]);

    let title_types: Vec<&str> = cfg
        .title
        .widgets
        .iter()
        .map(|w| w.widget_type.as_str())
        .collect();
    assert_eq!(
        title_types,
        vec![widget_ids::AGENT_STATE, widget_ids::CWD, widget_ids::MODEL]
    );
    assert_eq!(cfg.title.separator.as_deref(), Some(" - "));
    assert_eq!(cfg.title.max_length, Some(80));

    assert_eq!(cfg.globals.default_padding, PaddingSpec::uniform(1));
    assert_eq!(cfg.globals.default_separator.as_deref(), Some(" | "));
    assert!(!cfg.globals.inherit_colors);
    assert!(!cfg.globals.global_bold);
    assert!(!cfg.globals.minimalist);
    assert_eq!(cfg.globals.fg, None);
    assert_eq!(cfg.globals.bg, None);
    assert_eq!(cfg.globals.color_level, ColorLevel::Auto);
    assert_eq!(
        cfg.globals.number_format,
        NumberFormatConfig {
            mode: NumberFormatMode::Compact,
            decimals: None,
        }
    );
    assert_eq!(cfg.globals.nerd_font, NerdFontMode::Auto);
    assert!(!cfg.globals.use_theme_bg);
    assert_eq!(cfg.globals.palette, None);

    for widget in cfg
        .lines
        .iter()
        .flat_map(|line| line.widgets.iter())
        .chain(cfg.title.widgets.iter())
    {
        assert!(widget_ids::is_canonical(&widget.widget_type));
    }

    let serialized = serde_json::to_string_pretty(&cfg).expect("serialize default config");
    let serialized_val: serde_json::Value =
        serde_json::from_str(&serialized).expect("parse serialized default config");
    assert!(serialized_val["globals"].get("palette").is_none());
    let deserialized: Config =
        serde_json::from_str(&serialized).expect("deserialize default config");
    assert_eq!(deserialized, cfg);
}

#[test]
fn public_reexports_support_all_value_types() {
    let color = ColorSpec::from(BasicColor::BrightGreen);
    assert_eq!(serde_json::to_string(&color).unwrap(), "\"bright_green\"");
    assert_eq!(
        serde_json::from_str::<MergeMode>("\"merge_no_padding\"").unwrap(),
        MergeMode::MergeNoPadding
    );
    assert_eq!(
        serde_json::from_str::<NerdFontMode>("\"on\"").unwrap(),
        NerdFontMode::On
    );
}

#[test]
fn theme_palette_use_theme_bg_and_nerd_font_round_trip_and_reject_invalid_colors() {
    let legacy_v1: Config = serde_json::from_value(json!({
        "schemaVersion": 1,
        "lines": [{ "widgets": [{ "type": "cwd" }] }],
        "globals": {
            "default_separator": " :: "
        }
    }))
    .expect("legacy v1 config without theme palette fields should deserialize");
    assert_eq!(legacy_v1.globals.palette, None);
    assert!(!legacy_v1.globals.use_theme_bg);
    assert_eq!(legacy_v1.globals.nerd_font, NerdFontMode::Auto);

    let mut cfg = Config::default();
    cfg.globals.nerd_font = NerdFontMode::On;
    cfg.globals.use_theme_bg = true;
    cfg.globals.palette = Some(ThemePalette {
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
        muted: Some(ColorSpec::Ansi256(244)),
        separator: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
        info: Some(ColorSpec::Basic(BasicColor::BrightBlue)),
        success: Some(ColorSpec::Basic(BasicColor::BrightGreen)),
        warning: Some(ColorSpec::Basic(BasicColor::BrightYellow)),
        critical: Some(ColorSpec::Basic(BasicColor::BrightRed)),
        categories: BTreeMap::from([
            (
                WidgetCategory::GitVcs.id().to_owned(),
                ColorSpec::Basic(BasicColor::Green),
            ),
            (
                WidgetCategory::ModelContext.id().to_owned(),
                ColorSpec::Ansi256(141),
            ),
        ]),
        widgets: BTreeMap::from([
            (
                widget_ids::AGENT_STATE.to_owned(),
                ColorSpec::Basic(BasicColor::Cyan),
            ),
            (
                widget_ids::COST.to_owned(),
                ColorSpec::Basic(BasicColor::Yellow),
            ),
        ]),
    });

    let serialized = serde_json::to_value(&cfg).expect("serialize full theme config");
    assert_eq!(serialized["schemaVersion"], json!(1));
    assert_eq!(serialized["globals"]["nerd_font"], json!("on"));
    assert_eq!(serialized["globals"]["use_theme_bg"], json!(true));

    let round_tripped: Config =
        serde_json::from_value(serialized).expect("deserialize full theme config");
    assert_eq!(round_tripped, cfg);

    let invalid_json = json!({
        "schemaVersion": 1,
        "globals": {
            "palette": {
                "widgets": {
                    "model": "not_a_valid_color"
                }
            }
        }
    });
    assert!(serde_json::from_value::<Config>(invalid_json).is_err());
}
