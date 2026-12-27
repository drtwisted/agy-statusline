mod harness;

use agy_statusline::config::{
    BasicColor, CapJoinMode, CapsuleFillMode, ColorLevel, ColorSpec, Config, GlobalConfig,
    MergeMode, NerdFontMode, PaddingSpec, PresetApplyOptions, PresetApplyScope, ThemeKind,
    ThemePalette, WidgetInstance, apply_preset, builtin_presets, widget_ids,
};
use agy_statusline::render::{
    ANSI_RESET, CapSide, ColorEnv, DEFAULT_CAPSULE_SURFACE_ALT_BG, DEFAULT_CAPSULE_SURFACE_BG,
    EffectivePadding, InheritedColors, OSC8_CLOSE, RenderEngine, RenderOptions, ResolvedCap,
    ResolvedColorLevel, ResolvedStyle, SeparatorRenderer, SeparatorSlotContext, SpanStyleContext,
    StandardSeparatorRenderer, TruncateResult, ansi256_to_rgb, contains_solid_cap_glyph,
    cutout_fg_for_globals, display_width, display_width_plain, downsample_color,
    effective_merge_mode, format_styled_text, grapheme_width, is_capsule_mode_active,
    is_inward_cutout_cap, outer_bar_bg, resolve_cap_for_slot_on_side, resolve_cap_style_for_symbol,
    resolve_color_level, resolve_element_bg, resolve_separator_style,
    resolve_separator_style_for_capsule_mode, resolve_slot_padding, resolve_span_style,
    resolve_span_style_with_context, resolve_widget_base_style,
    resolve_widget_base_style_with_context, rgb_to_ansi256, rgb_to_basic16, strip_ansi,
    suppresses_separator, thin_divider_for_solid_cap, truncate_to_width, write_osc8_open,
    write_sgr_open,
};
use agy_statusline::widgets::{
    MockScenario, OutputSpan, RenderedSegment, Severity, WidgetCategory,
};

#[test]
fn styled_ansi_and_osc8_emit_zero_width_overhead_across_all_color_levels() {
    let samples = [
        ("ready", 5usize),
        ("\u{e0a0} main \u{e0b1}", 8),
        ("你好世界", 8),
        ("👨‍👩‍👧‍👦 ⚙️ 1️⃣ 🇺🇸", 11),
        ("cafe\u{0301}", 4),
    ];

    let levels = [
        ResolvedColorLevel::None,
        ResolvedColorLevel::Basic16,
        ResolvedColorLevel::Ansi256,
        ResolvedColorLevel::Truecolor,
    ];

    let fg = Some(ColorSpec::Rgb {
        r: 255,
        g: 85,
        b: 0,
    });
    let bg = Some(ColorSpec::Ansi256(240));

    for (plain, expected_width) in samples {
        assert_eq!(display_width_plain(plain), expected_width);

        for level in levels {
            let styled = format_styled_text(
                plain,
                fg,
                bg,
                true,
                true,
                Some("https://github.com/org/repo"),
                level,
            );

            assert_eq!(strip_ansi(&styled), plain);
            assert_eq!(strip_ansi(&styled), harness::strip_ansi(&styled));
            assert_eq!(display_width(&styled), expected_width);

            if level == ResolvedColorLevel::None {
                assert!(!styled.contains("\x1b["));
                assert!(styled.contains("\x1b]8;;https://github.com/org/repo\x1b\\"));
                assert!(styled.ends_with(OSC8_CLOSE));
            } else {
                assert!(styled.contains(ANSI_RESET));
                assert!(styled.ends_with(OSC8_CLOSE));
            }
        }
    }
}

#[test]
fn strip_ansi_matches_harness_on_mixed_escape_sequences() {
    let inputs = [
        "\x1b[38;2;12;34;56mrgb\x1b[0m \x1b]8;;https://a.test\x1b\\link\x1b]8;;\x1b\\",
        "\x1b]0;title\x07\x1bP1$q\x1b\\\x1b_apc\x1b\\\x1b(B\x1b7\u{e0a0} 你好 👨‍👩‍👧‍👦\x1b8",
        "plain ASCII without escapes",
    ];

    for input in inputs {
        assert_eq!(strip_ansi(input), harness::strip_ansi(input));
    }

    assert_eq!(grapheme_width("\u{e0a0}"), 1);
    assert_eq!(grapheme_width("👨‍👩‍👧‍👦"), 2);
    assert_eq!(grapheme_width("\u{0301}"), 0);
    assert_eq!(grapheme_width("\x07"), 0);
}

#[test]
fn truncation_enforces_exact_column_budgets_without_splitting_graphemes() {
    let text = "👨‍👩‍👧‍👦你好abc"; // 2 + 2 + 2 + 3 = 9 cells
    assert_eq!(display_width_plain(text), 9);

    let full = truncate_to_width(text, 9);
    assert_eq!(
        full,
        TruncateResult {
            text: text.to_owned(),
            width: 9,
            truncated: false,
        }
    );

    let budget_6 = truncate_to_width(text, 6);
    assert!(budget_6.truncated);
    assert!(budget_6.text.ends_with("..."));
    assert_eq!(budget_6.text, "👨‍👩‍👧‍👦...");
    assert_eq!(budget_6.width, 5);
    assert_eq!(display_width_plain(&budget_6.text), budget_6.width);

    let budget_3 = truncate_to_width(text, 3);
    assert!(budget_3.truncated);
    assert!(!budget_3.text.ends_with("..."));
    assert_eq!(budget_3.text, "👨‍👩‍👧‍👦");
    assert_eq!(budget_3.width, 2);

    let budget_1 = truncate_to_width(text, 1);
    assert!(budget_1.truncated);
    assert_eq!(budget_1.text, "");
    assert_eq!(budget_1.width, 0);

    let budget_0 = truncate_to_width(text, 0);
    assert_eq!(
        budget_0,
        TruncateResult {
            text: String::new(),
            width: 0,
            truncated: true,
        }
    );
}

#[test]
fn color_level_detection_and_downsampling_pipeline_cover_all_targets() {
    assert_eq!(
        resolve_color_level(
            ColorLevel::Auto,
            &ColorEnv {
                no_color: Some("1".to_owned()),
                colorterm: Some("truecolor".to_owned()),
                term: Some("xterm-256color".to_owned()),
            },
        ),
        ResolvedColorLevel::None
    );
    assert_eq!(
        resolve_color_level(
            ColorLevel::Auto,
            &ColorEnv {
                no_color: None,
                colorterm: None,
                term: Some("dumb".to_owned()),
            },
        ),
        ResolvedColorLevel::None
    );
    assert_eq!(
        resolve_color_level(
            ColorLevel::Auto,
            &ColorEnv {
                no_color: None,
                colorterm: Some("truecolor".to_owned()),
                term: Some("xterm-256color".to_owned()),
            },
        ),
        ResolvedColorLevel::Truecolor
    );
    assert_eq!(
        resolve_color_level(
            ColorLevel::Auto,
            &ColorEnv {
                no_color: None,
                colorterm: None,
                term: Some("xterm-256color".to_owned()),
            },
        ),
        ResolvedColorLevel::Ansi256
    );
    assert_eq!(
        resolve_color_level(ColorLevel::Auto, &ColorEnv::default()),
        ResolvedColorLevel::Basic16
    );

    let orange = ColorSpec::Rgb {
        r: 255,
        g: 85,
        b: 0,
    };
    let idx = rgb_to_ansi256(255, 85, 0);
    assert_eq!(idx, 202);
    assert_eq!(ansi256_to_rgb(idx), (255, 95, 0));
    assert_eq!(rgb_to_basic16(255, 85, 0), BasicColor::BrightRed);
    assert_eq!(
        downsample_color(orange, ResolvedColorLevel::Ansi256),
        Some(ColorSpec::Ansi256(202))
    );
    assert_eq!(
        downsample_color(orange, ResolvedColorLevel::Basic16),
        Some(ColorSpec::Basic(BasicColor::BrightRed))
    );

    let mut buf = String::new();
    assert!(write_osc8_open(&mut buf, "https://example.com\x07/a"));
    assert!(write_sgr_open(
        &mut buf,
        Some(orange),
        Some(ColorSpec::Ansi256(240)),
        true,
        false,
        ResolvedColorLevel::Truecolor,
    ));
    buf.push_str("hi");
    buf.push_str(ANSI_RESET);
    buf.push_str(OSC8_CLOSE);
    assert_eq!(
        buf,
        "\x1b]8;;https://example.com/a\x1b\\\x1b[1;38;2;255;85;0;48;5;240mhi\x1b[0m\x1b]8;;\x1b\\"
    );
}

#[test]
fn style_cascade_honors_dim_parens_inherit_colors_and_high_contrast_preset() {
    // 1. dim_parens + inherit_colors across consecutive widgets
    let globals = GlobalConfig {
        inherit_colors: true,
        global_bold: false,
        fg: Some(ColorSpec::Basic(BasicColor::White)),
        bg: Some(ColorSpec::Basic(BasicColor::Black)),
        ..GlobalConfig::default()
    };

    let mut first = WidgetInstance::new("agent_state");
    first.fg = Some(ColorSpec::Basic(BasicColor::BrightCyan));
    let first_seg = RenderedSegment::new(vec![OutputSpan::value("idle")]);
    let inherited_after_first =
        InheritedColors::default().advance(&first, Some(&first_seg), &globals);

    let mut second = WidgetInstance::new("git_status");
    second.dim_parens = Some(true);

    let value_span = OutputSpan::value("main").with_fg(ColorSpec::Basic(BasicColor::Green));
    let paren_span = OutputSpan::paren("(");
    let muted_span = OutputSpan::muted("ahead 1");

    // Inherited BrightCyan wins over span hint Green; Value is not dimmed by dim_parens
    let second_value_style =
        resolve_span_style(&value_span, &second, &globals, inherited_after_first);
    assert_eq!(
        second_value_style,
        ResolvedStyle {
            fg: Some(ColorSpec::Basic(BasicColor::BrightCyan)),
            bg: Some(ColorSpec::Basic(BasicColor::Black)),
            bold: false,
            dim: false,
        }
    );

    let second_paren_style =
        resolve_span_style(&paren_span, &second, &globals, inherited_after_first);
    assert!(second_paren_style.dim);
    assert_eq!(
        second_paren_style.fg,
        Some(ColorSpec::Basic(BasicColor::BrightCyan))
    );

    let second_muted_style =
        resolve_span_style(&muted_span, &second, &globals, inherited_after_first);
    assert!(second_muted_style.dim);

    // 2. High-contrast preset suppresses dim across Muted and Paren spans
    let presets = builtin_presets();
    let hc = presets
        .iter()
        .find(|p| p.id == "high-contrast")
        .expect("high-contrast preset exists");
    let mut hc_globals = GlobalConfig::default();
    hc.visual_globals.apply_to(&mut hc_globals);

    for widget in &hc.lines[0].widgets {
        if widget.widget_type == "flex_spacer" {
            continue;
        }
        let base = resolve_widget_base_style(widget, &hc_globals, InheritedColors::default());
        assert!(base.bold);
        assert!(!base.dim);
        assert_eq!(base.fg, widget.fg);

        let paren_resolved =
            resolve_span_style(&paren_span, widget, &hc_globals, InheritedColors::default());
        let muted_resolved =
            resolve_span_style(&muted_span, widget, &hc_globals, InheritedColors::default());
        assert!(!paren_resolved.dim);
        assert!(!muted_resolved.dim);
        assert!(paren_resolved.bold);
    }

    let hc_sep = resolve_separator_style(&hc_globals);
    assert_eq!(hc_sep.fg, Some(ColorSpec::Basic(BasicColor::BrightWhite)));
    assert_eq!(hc_sep.bg, Some(ColorSpec::Basic(BasicColor::Black)));
    assert!(hc_sep.bold);
    assert!(!hc_sep.dim);
}

#[test]
fn merge_boundaries_and_slot_padding_handle_all_merge_modes() {
    let mut w_off = WidgetInstance::new("cwd");
    let mut w_merge = WidgetInstance::new("git_status");
    w_merge.merge = Some(MergeMode::Merge);
    let mut w_nopad = WidgetInstance::new("git_worktree");
    w_nopad.merge = Some(MergeMode::MergeNoPadding);

    assert_eq!(effective_merge_mode(&w_off), MergeMode::Off);
    assert_eq!(effective_merge_mode(&w_merge), MergeMode::Merge);
    assert_eq!(effective_merge_mode(&w_nopad), MergeMode::MergeNoPadding);

    assert!(!suppresses_separator(MergeMode::Off));
    assert!(suppresses_separator(MergeMode::Merge));
    assert!(suppresses_separator(MergeMode::MergeNoPadding));

    let default_pad = PaddingSpec::new(1, 2);
    assert_eq!(
        resolve_slot_padding(default_pad, MergeMode::Off, MergeMode::Merge),
        EffectivePadding::new(1, 2)
    );
    assert_eq!(
        resolve_slot_padding(default_pad, MergeMode::Merge, MergeMode::MergeNoPadding),
        EffectivePadding::new(1, 0)
    );
    assert_eq!(
        resolve_slot_padding(default_pad, MergeMode::MergeNoPadding, MergeMode::Off),
        EffectivePadding::new(0, 2)
    );
    assert_eq!(
        resolve_slot_padding(
            default_pad,
            MergeMode::MergeNoPadding,
            MergeMode::MergeNoPadding,
        ),
        EffectivePadding::new(0, 0)
    );

    w_off.merge = Some(MergeMode::Off);
    assert_eq!(effective_merge_mode(&w_off), MergeMode::Off);
}

#[test]
fn palette_style_cascade_resolves_roles_severities_accents_theme_bg_and_separators() {
    let mut palette = ThemePalette {
        fg: Some(ColorSpec::Basic(BasicColor::White)),
        bg: Some(ColorSpec::Basic(BasicColor::Black)),
        muted: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
        separator: Some(ColorSpec::Basic(BasicColor::Blue)),
        info: Some(ColorSpec::Basic(BasicColor::Cyan)),
        success: Some(ColorSpec::Basic(BasicColor::Green)),
        warning: Some(ColorSpec::Basic(BasicColor::Yellow)),
        critical: Some(ColorSpec::Basic(BasicColor::Red)),
        ..ThemePalette::default()
    };
    palette.categories.insert(
        WidgetCategory::ModelContext.id().to_owned(),
        ColorSpec::Basic(BasicColor::Magenta),
    );
    palette.widgets.insert(
        "context_usage".to_owned(),
        ColorSpec::Basic(BasicColor::BrightCyan),
    );

    let mut globals = GlobalConfig {
        fg: Some(ColorSpec::Basic(BasicColor::BrightWhite)),
        bg: None,
        use_theme_bg: false,
        palette: Some(palette),
        ..GlobalConfig::default()
    };

    let ctx_normal = SpanStyleContext::new(
        "context_usage",
        Some(WidgetCategory::ModelContext),
        Severity::Normal,
    );
    let ctx_warning = SpanStyleContext::new(
        "context_usage",
        Some(WidgetCategory::ModelContext),
        Severity::Warning,
    );
    let ctx_cat = SpanStyleContext::new(
        "model",
        Some(WidgetCategory::ModelContext),
        Severity::Normal,
    );

    let inst = WidgetInstance::new("context_usage");
    let model_inst = WidgetInstance::new("model");

    // use_theme_bg = false keeps bg transparent (None) across spans, widget base, and separators
    assert_eq!(
        resolve_widget_base_style_with_context(
            &inst,
            &globals,
            InheritedColors::default(),
            ctx_normal,
        ),
        ResolvedStyle {
            fg: Some(ColorSpec::Basic(BasicColor::BrightCyan)),
            bg: None,
            bold: false,
            dim: false,
        }
    );
    assert_eq!(
        resolve_separator_style(&globals),
        ResolvedStyle {
            fg: Some(ColorSpec::Basic(BasicColor::Blue)),
            bg: None,
            bold: false,
            dim: false,
        }
    );

    // use_theme_bg = true activates palette.bg
    globals.use_theme_bg = true;
    assert_eq!(
        resolve_widget_base_style_with_context(
            &inst,
            &globals,
            InheritedColors::default(),
            ctx_warning,
        ),
        ResolvedStyle {
            fg: Some(ColorSpec::Basic(BasicColor::Yellow)),
            bg: Some(ColorSpec::Basic(BasicColor::Black)),
            bold: false,
            dim: false,
        }
    );
    assert_eq!(
        resolve_separator_style(&globals).bg,
        Some(ColorSpec::Basic(BasicColor::Black))
    );

    // Category accent applies when widget has no specific entry in palette.widgets
    assert_eq!(
        resolve_span_style_with_context(
            &OutputSpan::value("sonnet"),
            &model_inst,
            &globals,
            InheritedColors::default(),
            ctx_cat,
        )
        .fg,
        Some(ColorSpec::Basic(BasicColor::Magenta))
    );

    // Explicit instance.fg and span.fg_hint override palette colors
    let hinted_span = OutputSpan::value("85%").with_fg(ColorSpec::Basic(BasicColor::BrightGreen));
    assert_eq!(
        resolve_span_style_with_context(
            &hinted_span,
            &inst,
            &globals,
            InheritedColors::default(),
            ctx_warning,
        )
        .fg,
        Some(ColorSpec::Basic(BasicColor::BrightGreen))
    );

    let mut inst_override = WidgetInstance::new("context_usage");
    inst_override.fg = Some(ColorSpec::Basic(BasicColor::BrightYellow));
    inst_override.bg = Some(ColorSpec::Basic(BasicColor::Red));
    let resolved_override = resolve_span_style_with_context(
        &hinted_span,
        &inst_override,
        &globals,
        InheritedColors::default(),
        ctx_warning,
    );
    assert_eq!(
        resolved_override.fg,
        Some(ColorSpec::Basic(BasicColor::BrightYellow))
    );
    assert_eq!(
        resolved_override.bg,
        Some(ColorSpec::Basic(BasicColor::Red))
    );

    // Legacy resolve_span_style delegates with widget_type, None category, Severity::Normal
    let legacy_resolved = resolve_span_style(
        &OutputSpan::value("42%"),
        &inst,
        &globals,
        InheritedColors::default(),
    );
    assert_eq!(
        legacy_resolved.fg,
        Some(ColorSpec::Basic(BasicColor::BrightCyan))
    );
    assert_eq!(
        legacy_resolved.bg,
        Some(ColorSpec::Basic(BasicColor::Black))
    );
}

fn expected_basic_bg_sgr_code(color: BasicColor) -> u8 {
    match color {
        BasicColor::Black => 40,
        BasicColor::Red => 41,
        BasicColor::Green => 42,
        BasicColor::Yellow => 43,
        BasicColor::Blue => 44,
        BasicColor::Magenta => 45,
        BasicColor::Cyan => 46,
        BasicColor::White => 47,
        BasicColor::BrightBlack => 100,
        BasicColor::BrightRed => 101,
        BasicColor::BrightGreen => 102,
        BasicColor::BrightYellow => 103,
        BasicColor::BrightBlue => 104,
        BasicColor::BrightMagenta => 105,
        BasicColor::BrightCyan => 106,
        BasicColor::BrightWhite => 107,
    }
}

fn sgr_sequences(ansi: &str) -> Vec<&str> {
    let mut seqs = Vec::new();
    let bytes = ansi.as_bytes();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == 0x1b && bytes[i + 1] == b'[' {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j] != b'm' {
                j += 1;
            }
            if j < bytes.len() {
                seqs.push(&ansi[i + 2..j]);
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    seqs
}

fn has_basic_bg_sgr(ansi: &str, code: Option<u8>) -> bool {
    sgr_sequences(ansi).into_iter().any(|params| {
        let parts: Vec<&str> = params.split(';').collect();
        let mut idx = 0usize;
        while idx < parts.len() {
            match parts[idx] {
                "38" | "48" => {
                    // Skip 256-color (5;n) or truecolor (2;r;g;b) parameter groups so RGB channels
                    // like `40` or `100` are never misidentified as Basic16 background codes.
                    if parts.get(idx + 1) == Some(&"5") {
                        idx += 3;
                        continue;
                    }
                    if parts.get(idx + 1) == Some(&"2") {
                        idx += 5;
                        continue;
                    }
                    idx += 1;
                }
                token => {
                    if let Ok(num) = token.parse::<u8>() {
                        let is_basic_bg = matches!(num, 40..=47 | 100..=107);
                        if is_basic_bg && code.is_none_or(|expected| num == expected) {
                            return true;
                        }
                    }
                    idx += 1;
                }
            }
        }
        false
    })
}

#[test]
fn all_color_and_compound_palettes_avoid_fg_bg_collapse_at_ansi256_and_basic16() {
    let presets = builtin_presets();
    let palette_presets: Vec<_> = presets
        .iter()
        .filter(|p| matches!(p.kind, ThemeKind::Color | ThemeKind::Compound))
        .filter(|p| p.visual_globals.palette.is_some())
        .collect();

    // 16 Color presets + 7 palette-bearing Compound showcases (`kanagawa-powerline`,
    // `tokyo-night-detailed`, `catppuccin-compact`, `catppuccin-pilled`, `tokyo-night-pilled`,
    // `kanagawa-pilled`, `center-pilled`).
    assert_eq!(palette_presets.len(), 23);

    for preset in palette_presets {
        let palette = preset
            .visual_globals
            .palette
            .as_ref()
            .expect("filtered to presets with palettes");
        let bg = palette.bg.expect("built-in palette must define bg");

        let tokens = [
            ("fg", palette.fg.expect("fg")),
            ("info", palette.info.expect("info")),
            ("success", palette.success.expect("success")),
            ("warning", palette.warning.expect("warning")),
            ("critical", palette.critical.expect("critical")),
        ];

        for level in [ResolvedColorLevel::Ansi256, ResolvedColorLevel::Basic16] {
            let down_bg = downsample_color(bg, level).expect("downsampled bg");
            for (token_name, token_color) in tokens {
                let down_token = downsample_color(token_color, level).expect("downsampled token");
                assert_ne!(
                    down_token, down_bg,
                    "preset '{}' collapsed token '{token_name}' ({token_color:?}) onto bg ({bg:?}) at {level:?} -> {down_bg:?}",
                    preset.id
                );
            }
        }
    }

    // Also verify `high-contrast` (non-palette Compound preset) keeps all widget fg tokens
    // distinct from its globals.bg across Ansi256 and Basic16.
    let hc = presets
        .iter()
        .find(|p| p.id == "high-contrast")
        .expect("high-contrast preset");
    let hc_bg = hc.visual_globals.bg.expect("high-contrast bg");
    for level in [ResolvedColorLevel::Ansi256, ResolvedColorLevel::Basic16] {
        let down_bg = downsample_color(hc_bg, level).expect("hc bg");
        let down_fg = downsample_color(hc.visual_globals.fg.expect("hc fg"), level).expect("hc fg");
        assert_ne!(down_fg, down_bg);
        for widget in &hc.lines[0].widgets {
            if let Some(wfg) = widget.fg {
                assert_ne!(
                    downsample_color(wfg, level).expect("widget fg"),
                    down_bg,
                    "high-contrast widget '{}' collapsed onto bg at {level:?}",
                    widget.widget_type
                );
            }
        }
    }
}

#[test]
fn all_color_and_compound_themes_render_across_color_levels_and_theme_bg_modes() {
    let engine = RenderEngine::with_builtins();
    let presets = builtin_presets();
    let default_preset = presets
        .iter()
        .find(|p| p.id == "default")
        .expect("default layout preset");
    let default_cfg = apply_preset(
        &Config::default(),
        default_preset,
        PresetApplyOptions {
            scope: PresetApplyScope::LayoutAndVisual,
            include_title: true,
        },
    )
    .config;

    let color_and_compound: Vec<_> = presets
        .iter()
        .filter(|p| matches!(p.kind, ThemeKind::Color | ThemeKind::Compound))
        .collect();
    assert_eq!(color_and_compound.len(), 24);

    let ctx = MockScenario::Working.build_context();
    let levels = [
        (ColorLevel::Truecolor, ResolvedColorLevel::Truecolor),
        (ColorLevel::Ansi256, ResolvedColorLevel::Ansi256),
        (ColorLevel::Basic16, ResolvedColorLevel::Basic16),
        (ColorLevel::None, ResolvedColorLevel::None),
    ];

    for preset in color_and_compound {
        let base_cfg = match preset.kind {
            ThemeKind::Color => {
                apply_preset(
                    &default_cfg,
                    preset,
                    PresetApplyOptions {
                        scope: PresetApplyScope::LayoutAndVisual,
                        include_title: false,
                    },
                )
                .config
            }
            ThemeKind::Compound => {
                apply_preset(
                    &Config::default(),
                    preset,
                    PresetApplyOptions {
                        scope: PresetApplyScope::LayoutAndVisual,
                        include_title: true,
                    },
                )
                .config
            }
            ThemeKind::Layout => unreachable!(),
        };

        let mut baseline_plain: Option<Vec<String>> = None;
        let mut baseline_widths: Option<Vec<usize>> = None;

        for use_theme_bg in [false, true] {
            let mut cfg = base_cfg.clone();
            cfg.globals.use_theme_bg = use_theme_bg;

            for (color_level, resolved_level) in levels {
                let opts = RenderOptions::default()
                    .with_color_level(color_level)
                    .with_home_dir("/Users/dev")
                    .with_terminal_width(120);
                let rendered = engine.render_status_line(&cfg, &ctx, &opts);
                assert_eq!(rendered.lines.len(), cfg.lines.len());

                let plains: Vec<String> = rendered.lines.iter().map(|l| l.plain.clone()).collect();
                let widths: Vec<usize> = rendered.lines.iter().map(|l| l.display_width).collect();
                if let Some(expected_plain) = &baseline_plain {
                    assert_eq!(
                        &plains, expected_plain,
                        "plain text parity failed for '{}' (use_theme_bg={use_theme_bg}, level={color_level:?})",
                        preset.id
                    );
                } else {
                    baseline_plain = Some(plains);
                }
                if let Some(expected_widths) = &baseline_widths {
                    assert_eq!(
                        &widths, expected_widths,
                        "display_width parity failed for '{}' (use_theme_bg={use_theme_bg}, level={color_level:?})",
                        preset.id
                    );
                } else {
                    baseline_widths = Some(widths);
                }

                for (line_idx, line) in rendered.lines.iter().enumerate() {
                    assert_eq!(strip_ansi(&line.ansi), line.plain);
                    assert_eq!(display_width(&line.ansi), line.display_width);
                    assert_eq!(display_width_plain(&line.plain), line.display_width);
                    assert!(line.display_width <= 120);

                    for col in 0..line.display_width {
                        let expected = line
                            .widget_spans
                            .iter()
                            .find(|s| col >= s.start_col && col < s.end_col);
                        assert_eq!(
                            rendered.hit_test(line_idx, col),
                            expected,
                            "hit_test mismatch for '{}' ({color_level:?}, use_theme_bg={use_theme_bg}) at ({line_idx}, {col})",
                            preset.id
                        );
                    }
                    assert!(rendered.hit_test(line_idx, line.display_width).is_none());
                }

                let full_ansi = rendered.to_ansi_string();
                if resolved_level == ResolvedColorLevel::None {
                    assert!(
                        !full_ansi.contains("\x1b["),
                        "ColorLevel::None emitted SGR escape for '{}' (use_theme_bg={use_theme_bg}): {full_ansi:?}",
                        preset.id
                    );
                    continue;
                }

                if let Some(palette) = &cfg.globals.palette {
                    let bg = palette.bg.expect("palette.bg");
                    let has_solid_caps = cfg
                        .globals
                        .start_cap
                        .as_deref()
                        .is_some_and(contains_solid_cap_glyph)
                        || cfg
                            .globals
                            .end_cap
                            .as_deref()
                            .is_some_and(contains_solid_cap_glyph);
                    let has_capsule_surface = is_capsule_mode_active(&cfg.globals, has_solid_caps)
                        || cfg
                            .lines
                            .iter()
                            .flat_map(|line| line.widgets.iter())
                            .any(|w| w.bg.is_some());
                    if !use_theme_bg && !has_capsule_surface {
                        assert!(
                            !full_ansi.contains(";48;") && !full_ansi.contains("[48;"),
                            "use_theme_bg=false emitted 48; bg escape for '{}': {full_ansi:?}",
                            preset.id
                        );
                        assert!(
                            !has_basic_bg_sgr(&full_ansi, None),
                            "use_theme_bg=false emitted Basic16 bg escape for '{}': {full_ansi:?}",
                            preset.id
                        );
                        for line in &rendered.lines {
                            assert!(line.styled_runs.iter().all(|r| r.bg.is_none()));
                        }
                    } else if !use_theme_bg && has_capsule_surface {
                        let down_palette_bg =
                            downsample_color(bg, resolved_level).expect("downsampled palette bg");
                        let is_chained = cfg.globals.cap_join == CapJoinMode::Chained;
                        // Capsule/Powerline surfaces stay filled while outer bar palette bg stays unpainted.
                        for line in &rendered.lines {
                            assert!(
                                line.styled_runs.iter().any(|r| r.bg.is_some()),
                                "expected capsule/powerline surface bg run for '{}' (level={resolved_level:?})",
                                preset.id
                            );
                            assert!(
                                line.styled_runs
                                    .iter()
                                    .all(|r| r.bg != Some(down_palette_bg)),
                                "use_theme_bg=false unexpectedly painted outer bar palette bg for '{}' (level={resolved_level:?})",
                                preset.id
                            );
                            if !is_chained {
                                assert!(
                                    line.styled_runs
                                        .iter()
                                        .any(|r| r.text == " " && r.bg.is_none()),
                                    "expected transparent separator/flex gap for '{}' with use_theme_bg=false (level={resolved_level:?})",
                                    preset.id
                                );
                            }
                        }
                    } else {
                        match resolved_level {
                            ResolvedColorLevel::Truecolor => assert!(
                                full_ansi.contains(";48;2;") || full_ansi.contains("[48;2;"),
                                "use_theme_bg=true missing 48;2; bg escape for '{}' at Truecolor: {full_ansi:?}",
                                preset.id
                            ),
                            ResolvedColorLevel::Ansi256 => assert!(
                                full_ansi.contains(";48;5;") || full_ansi.contains("[48;5;"),
                                "use_theme_bg=true missing 48;5; bg escape for '{}' at Ansi256: {full_ansi:?}",
                                preset.id
                            ),
                            ResolvedColorLevel::Basic16 => {
                                let ColorSpec::Basic(expected_basic_bg) =
                                    downsample_color(bg, ResolvedColorLevel::Basic16)
                                        .expect("basic16 bg")
                                else {
                                    unreachable!();
                                };
                                let expected_code = expected_basic_bg_sgr_code(expected_basic_bg);
                                assert!(
                                    has_basic_bg_sgr(&full_ansi, Some(expected_code)),
                                    "use_theme_bg=true missing Basic16 bg code {expected_code} for '{}': {full_ansi:?}",
                                    preset.id
                                );
                            }
                            ResolvedColorLevel::None => unreachable!(),
                        }
                    }
                } else {
                    // `high-contrast` uses globals.bg = Black directly.
                    assert!(
                        has_basic_bg_sgr(&full_ansi, Some(40)),
                        "high-contrast missing Black (40) bg code at {resolved_level:?}: {full_ansi:?}"
                    );
                }
            }
        }
    }
}

fn srgb_linear(channel: u8) -> f64 {
    let s = f64::from(channel) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn wcag_contrast_ratio(a: ColorSpec, b: ColorSpec) -> f64 {
    let luminance = |color: ColorSpec| -> f64 {
        let (r, g, b) = match color {
            ColorSpec::Rgb { r, g, b } => (r, g, b),
            ColorSpec::Ansi256(idx) => ansi256_to_rgb(idx),
            other => panic!("expected RGB/Ansi256 color for contrast check, got {other:?}"),
        };
        0.2126 * srgb_linear(r) + 0.7152 * srgb_linear(g) + 0.0722 * srgb_linear(b)
    };
    let la = luminance(a);
    let lb = luminance(b);
    let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

#[test]
fn pilled_themes_verify_contrast_downsampling_mirroring_and_nerd_font_off_zero_pua() {
    let engine = RenderEngine::with_builtins();
    let presets = builtin_presets();
    let ctx = MockScenario::Working.build_context();
    let themed_ids = [
        "pilled",
        "catppuccin-pilled",
        "tokyo-night-pilled",
        "kanagawa-pilled",
        "center-pilled",
        "powerline",
        "kanagawa-powerline",
    ];

    for id in themed_ids {
        let preset = presets
            .iter()
            .find(|p| p.id == id)
            .unwrap_or_else(|| panic!("missing preset '{id}'"));
        assert!(
            preset
                .lines
                .iter()
                .flat_map(|l| l.widgets.iter())
                .all(|w| w.bg.is_none()),
            "preset '{id}' must rely on surface fills with zero hardcoded widget bg overrides"
        );
        let is_chained = preset.visual_globals.cap_join == CapJoinMode::Chained;

        let surfaces: Vec<(&str, ColorSpec)> = match &preset.visual_globals.palette {
            Some(palette) => {
                let surface = palette.surface.expect("palette.surface");
                if is_chained {
                    vec![
                        ("surface", surface),
                        (
                            "surface_alt",
                            palette.surface_alt.expect("palette.surface_alt"),
                        ),
                    ]
                } else {
                    vec![("surface", surface)]
                }
            }
            None => {
                if is_chained {
                    vec![
                        ("default_surface", DEFAULT_CAPSULE_SURFACE_BG),
                        ("default_surface_alt", DEFAULT_CAPSULE_SURFACE_ALT_BG),
                    ]
                } else {
                    vec![("default_surface", DEFAULT_CAPSULE_SURFACE_BG)]
                }
            }
        };

        // Verify WCAG contrast + downsampling non-collapse against active surface fill(s).
        if let Some(palette) = &preset.visual_globals.palette {
            let fg = palette.fg.expect("fg");
            let mut checked_tokens = vec![
                ("fg", fg),
                ("info", palette.info.expect("info")),
                ("success", palette.success.expect("success")),
                ("warning", palette.warning.expect("warning")),
                ("critical", palette.critical.expect("critical")),
            ];
            for widget in preset.lines.iter().flat_map(|l| l.widgets.iter()) {
                if widget.widget_type == widget_ids::FLEX_SPACER {
                    continue;
                }
                if let Some(&accent) = palette.widgets.get(&widget.widget_type) {
                    checked_tokens.push((widget.widget_type.as_str(), accent));
                }
            }

            for (surface_name, pill_bg) in &surfaces {
                let fg_ratio = wcag_contrast_ratio(fg, *pill_bg);
                assert!(
                    fg_ratio >= 4.5,
                    "preset '{id}' primary fg contrast {fg_ratio:.2}:1 < 4.5:1 on {surface_name} {pill_bg:?}"
                );

                for (token_name, token_color) in &checked_tokens {
                    if *token_name != "fg" {
                        let ratio = wcag_contrast_ratio(*token_color, *pill_bg);
                        assert!(
                            ratio >= 3.0,
                            "preset '{id}' token '{token_name}' contrast {ratio:.2}:1 < 3.0:1 on {surface_name} {pill_bg:?}"
                        );
                    }
                    for level in [
                        ResolvedColorLevel::Truecolor,
                        ResolvedColorLevel::Ansi256,
                        ResolvedColorLevel::Basic16,
                    ] {
                        let down_fg =
                            downsample_color(*token_color, level).expect("downsampled fg");
                        let down_bg =
                            downsample_color(*pill_bg, level).expect("downsampled pill bg");
                        assert_ne!(
                            down_fg, down_bg,
                            "preset '{id}' token '{token_name}' collapsed onto {surface_name} at {level:?}"
                        );
                    }
                }
            }
        } else {
            // Neutral `pilled` / `powerline` fallback surfaces stay dark and distinct from Basic16 white.
            for (surface_name, pill_bg) in &surfaces {
                for level in [
                    ResolvedColorLevel::Truecolor,
                    ResolvedColorLevel::Ansi256,
                    ResolvedColorLevel::Basic16,
                ] {
                    let down_bg = downsample_color(*pill_bg, level).expect("downsampled pill bg");
                    let down_white =
                        downsample_color(ColorSpec::Basic(BasicColor::BrightWhite), level)
                            .expect("downsampled white");
                    assert_ne!(
                        down_white, down_bg,
                        "preset '{id}' BrightWhite collapsed onto {surface_name} at {level:?}"
                    );
                }
            }
        }

        // Verify full render across color levels, use_theme_bg modes, and Nerd Font On/Off.
        let mut base_cfg = apply_preset(
            &Config::default(),
            preset,
            PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: true,
            },
        )
        .config;

        for use_theme_bg in [false, true] {
            base_cfg.globals.use_theme_bg = use_theme_bg;
            for nf_mode in [NerdFontMode::On, NerdFontMode::Off] {
                base_cfg.globals.nerd_font = nf_mode;
                for level in [
                    ColorLevel::Truecolor,
                    ColorLevel::Ansi256,
                    ColorLevel::Basic16,
                    ColorLevel::None,
                ] {
                    let opts = RenderOptions::default()
                        .with_color_level(level)
                        .with_home_dir("/Users/dev")
                        .with_terminal_width(160);
                    let rendered = engine.render_status_line(&base_cfg, &ctx, &opts);
                    assert_eq!(rendered.lines.len(), 1);
                    let line = &rendered.lines[0];
                    assert_eq!(strip_ansi(&line.ansi), line.plain);
                    assert_eq!(display_width(&line.ansi), line.display_width);
                    assert_eq!(display_width_plain(&line.plain), line.display_width);
                    assert!(line.display_width <= 160);

                    let full_ansi = rendered.to_ansi_string();
                    if level == ColorLevel::None {
                        assert!(
                            !full_ansi.contains("\x1b["),
                            "ColorLevel::None emitted ANSI for '{id}'"
                        );
                    }

                    if nf_mode == NerdFontMode::Off {
                        assert!(
                            !line
                                .plain
                                .chars()
                                .any(|c| matches!(c, '\u{e000}'..='\u{f8ff}')),
                            "NerdFontMode::Off emitted BMP PUA for '{id}': {:?}",
                            line.plain
                        );
                    } else if id == "center-pilled" {
                        assert!(
                            line.plain.contains('\u{e0b6}') && line.plain.contains('\u{e0b0}'),
                            "center-pilled missing left directional caps: {:?}",
                            line.plain
                        );
                        assert!(
                            line.plain.contains('\u{e0b2}') && line.plain.contains('\u{e0b4}'),
                            "center-pilled missing mirrored right caps: {:?}",
                            line.plain
                        );
                    } else if is_chained {
                        assert!(
                            line.plain.contains('\u{e0b0}') && !line.plain.contains('\u{e0b1}'),
                            "chained powerline preset '{id}' must emit U+E0B0 without legacy U+E0B1: {:?}",
                            line.plain
                        );
                    } else {
                        assert!(
                            line.plain.contains('\u{e0b6}') && line.plain.contains('\u{e0b4}'),
                            "pilled preset '{id}' missing rounded caps: {:?}",
                            line.plain
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn capsule_surface_resolution_and_separator_isolation_across_dark_light_palettes_and_legacy() {
    let presets = builtin_presets();

    // Test both dark (catppuccin-mocha) and light (catppuccin-latte) built-in palettes
    for preset_id in ["catppuccin-mocha", "catppuccin-latte"] {
        let preset = presets
            .iter()
            .find(|p| p.id == preset_id)
            .unwrap_or_else(|| panic!("missing palette preset '{preset_id}'"));
        let palette = preset
            .visual_globals
            .palette
            .clone()
            .expect("palette present");
        let palette_bg = palette.bg.expect("palette.bg");
        let surface = palette.surface.expect("palette.surface");
        let surface_alt = palette.surface_alt.expect("palette.surface_alt");
        assert_ne!(surface, palette_bg);
        assert_ne!(surface_alt, palette_bg);
        assert_ne!(surface, surface_alt);

        let inst = WidgetInstance::new("git_status");
        let span = OutputSpan::value("main");
        let base_ctx =
            SpanStyleContext::new("git_status", Some(WidgetCategory::GitVcs), Severity::Normal);
        let capsule_even = base_ctx.with_capsule_surface(true, false);
        let capsule_odd = base_ctx.with_capsule_surface(true, true);

        for use_theme_bg in [false, true] {
            let expected_bar_bg = use_theme_bg.then_some(palette_bg);
            let mut globals = GlobalConfig {
                palette: Some(palette.clone()),
                use_theme_bg,
                default_separator: Some(" | ".to_owned()),
                ..GlobalConfig::default()
            };

            // 1. Default capsule mode fills widgets with palette.surface / surface_alt
            assert_eq!(
                resolve_widget_base_style_with_context(
                    &inst,
                    &globals,
                    InheritedColors::default(),
                    capsule_even,
                )
                .bg,
                Some(surface)
            );
            assert_eq!(
                resolve_span_style_with_context(
                    &span,
                    &inst,
                    &globals,
                    InheritedColors::default(),
                    capsule_odd,
                )
                .bg,
                Some(surface_alt)
            );

            // 2. globals.bg overrides element surface in capsule mode (even when use_theme_bg=true)
            //    while separator gaps stay strictly isolated to outer_bar_bg.
            let custom_bg = ColorSpec::Ansi256(60);
            globals.bg = Some(custom_bg);
            assert_eq!(
                resolve_element_bg(&inst, &globals, InheritedColors::default(), true, false),
                Some(custom_bg)
            );
            assert_eq!(outer_bar_bg(&globals), expected_bar_bg);
            assert_eq!(
                resolve_separator_style_for_capsule_mode(&globals, true).bg,
                expected_bar_bg
            );

            // StandardSeparatorRenderer isolates default, override, and uncolored explicit separators
            let right = WidgetInstance::new("cwd");
            let explicit_sep = WidgetInstance::new("separator");
            let explicit_seg = RenderedSegment::separator(vec![OutputSpan::muted("::")]);
            let slot_ctx = SeparatorSlotContext {
                line_index: 0,
                globals: &globals,
                explicit_widget_index: None,
                explicit_instance: None,
                explicit_segment: None,
                left_widget_index: 0,
                left_instance: &inst,
                left_style: ResolvedStyle::NONE,
                right_widget_index: 1,
                right_instance: &right,
                right_style: ResolvedStyle::NONE,
                nerd_font: true,
                capsule_mode: true,
            };
            assert_eq!(
                StandardSeparatorRenderer
                    .render_separator(&slot_ctx)
                    .expect("default sep")
                    .style
                    .bg,
                expected_bar_bg
            );
            assert_eq!(
                StandardSeparatorRenderer
                    .render_separator(&SeparatorSlotContext {
                        explicit_widget_index: Some(1),
                        explicit_instance: Some(&explicit_sep),
                        explicit_segment: Some(&explicit_seg),
                        right_widget_index: 2,
                        ..slot_ctx
                    })
                    .expect("explicit sep")
                    .style
                    .bg,
                expected_bar_bg
            );
        }
    }

    // Bare config (no palette) falls back to Ansi256(237) / Ansi256(239) in capsule mode
    let bare_globals = GlobalConfig::default();
    let inst = WidgetInstance::new("model");
    assert_eq!(
        resolve_element_bg(
            &inst,
            &bare_globals,
            InheritedColors::default(),
            true,
            false
        ),
        Some(DEFAULT_CAPSULE_SURFACE_BG)
    );
    assert_eq!(
        resolve_element_bg(&inst, &bare_globals, InheritedColors::default(), true, true),
        Some(DEFAULT_CAPSULE_SURFACE_ALT_BG)
    );

    // Outline brackets under auto keep capsule mode inactive; capsule_fill: on activates it
    assert!(!contains_solid_cap_glyph("("));
    assert!(!contains_solid_cap_glyph(")"));
    assert!(!is_capsule_mode_active(&bare_globals, false));
    assert!(is_capsule_mode_active(
        &GlobalConfig {
            capsule_fill: CapsuleFillMode::On,
            ..GlobalConfig::default()
        },
        false
    ));
    assert!(is_capsule_mode_active(
        &GlobalConfig {
            cap_join: CapJoinMode::Chained,
            capsule_fill: CapsuleFillMode::Off,
            ..GlobalConfig::default()
        },
        false
    ));

    // Legacy `high-contrast` preset (no solid caps, globals.bg = Black) stays pixel-identical
    let hc = presets
        .iter()
        .find(|p| p.id == "high-contrast")
        .expect("high-contrast preset");
    let mut hc_globals = GlobalConfig::default();
    hc.visual_globals.apply_to(&mut hc_globals);
    let hc_has_solid = hc_globals
        .start_cap
        .as_deref()
        .is_some_and(contains_solid_cap_glyph)
        || hc_globals
            .end_cap
            .as_deref()
            .is_some_and(contains_solid_cap_glyph);
    assert!(!hc_has_solid);
    assert!(!is_capsule_mode_active(&hc_globals, hc_has_solid));
    assert_eq!(
        resolve_separator_style(&hc_globals).bg,
        Some(ColorSpec::Basic(BasicColor::Black))
    );
    assert_eq!(
        resolve_element_bg(
            &hc.lines[0].widgets[0],
            &hc_globals,
            InheritedColors::default(),
            false,
            false,
        ),
        Some(ColorSpec::Basic(BasicColor::Black))
    );
}

#[test]
fn outward_pills_inward_cutout_ribbons_parallelograms_mirror_and_nerd_font_off_parity() {
    let presets = builtin_presets();
    let mocha = presets
        .iter()
        .find(|p| p.id == "catppuccin-mocha")
        .expect("catppuccin-mocha");
    let palette = mocha.visual_globals.palette.clone().expect("palette");
    let palette_bg = palette.bg.expect("palette.bg");
    let surface = palette.surface.expect("palette.surface");
    let fg = palette.fg.expect("palette.fg");

    let widget_style = ResolvedStyle {
        fg: Some(fg),
        bg: Some(surface),
        bold: false,
        dim: false,
    };

    for use_theme_bg in [false, true] {
        let globals = GlobalConfig {
            palette: Some(palette.clone()),
            use_theme_bg,
            ..GlobalConfig::default()
        };
        let expected_bar_bg = use_theme_bg.then_some(palette_bg);

        // Outward pill caps: U+E0B6 on Start, U+E0B4 on End -> fg = surface, bg = outer_bar_bg
        assert!(!is_inward_cutout_cap("\u{e0b6}", CapSide::Start));
        assert!(!is_inward_cutout_cap("\u{e0b4}", CapSide::End));
        assert_eq!(
            resolve_cap_style_for_symbol("\u{e0b6}", CapSide::Start, None, &globals, widget_style),
            ResolvedStyle {
                fg: Some(surface),
                bg: expected_bar_bg,
                bold: false,
                dim: false,
            }
        );

        // Inward cutout ribbon (U+E0B0 on Start, U+E0B0 on End) and parallelogram (U+E0B8 / U+E0BC)
        for glyph in ["\u{e0b0}", "\u{e0b8}", "\u{e0bc}"] {
            assert!(is_inward_cutout_cap(glyph, CapSide::Start));
            assert!(!is_inward_cutout_cap(glyph, CapSide::End));

            // Start cuts inward: fg = cutout_fg (palette.bg), bg = surface
            let start_cap = resolve_cap_for_slot_on_side(
                glyph,
                CapSide::Start,
                None,
                &globals,
                widget_style,
                false,
                true,
            )
            .expect("start cutout cap");
            assert_eq!(start_cap.text, glyph);
            assert_eq!(
                start_cap.style,
                ResolvedStyle {
                    fg: Some(palette_bg),
                    bg: Some(surface),
                    bold: false,
                    dim: false,
                }
            );

            // End protrudes outward: fg = surface, bg = outer_bar_bg
            let end_cap = resolve_cap_for_slot_on_side(
                glyph,
                CapSide::End,
                None,
                &globals,
                widget_style,
                false,
                true,
            )
            .expect("end outward cap");
            assert_eq!(end_cap.text, glyph);
            assert_eq!(
                end_cap.style,
                ResolvedStyle {
                    fg: Some(surface),
                    bg: expected_bar_bg,
                    bold: false,
                    dim: false,
                }
            );

            // Post-mirror evaluation (right half of CenterMode::Mirror):
            // Raw glyph mirrored onto Start becomes outward; mirrored onto End becomes inward cutout!
            let mirrored_start = resolve_cap_for_slot_on_side(
                glyph,
                CapSide::Start,
                None,
                &globals,
                widget_style,
                true,
                true,
            )
            .expect("mirrored start");
            assert_eq!(mirrored_start.style.fg, Some(surface));
            assert_eq!(mirrored_start.style.bg, expected_bar_bg);

            let mirrored_end = resolve_cap_for_slot_on_side(
                glyph,
                CapSide::End,
                None,
                &globals,
                widget_style,
                true,
                true,
            )
            .expect("mirrored end");
            assert_eq!(mirrored_end.style.fg, Some(palette_bg));
            assert_eq!(mirrored_end.style.bg, Some(surface));

            // Nerd Font Off degrades solid PUA outward & inward caps to 1-cell widget.bg space with zero PUA
            for side in [CapSide::Start, CapSide::End] {
                let degraded = resolve_cap_for_slot_on_side(
                    glyph,
                    side,
                    None,
                    &globals,
                    widget_style,
                    false,
                    false,
                )
                .expect("NF off solid cap degrades to space");
                assert_eq!(
                    degraded,
                    ResolvedCap::new(
                        " ",
                        ResolvedStyle {
                            fg: Some(fg),
                            bg: Some(surface),
                            bold: false,
                            dim: false,
                        }
                    )
                );
                assert!(
                    !degraded
                        .text
                        .chars()
                        .any(|c| matches!(c, '\u{e000}'..='\u{f8ff}'))
                );
            }
        }
    }

    // Transparent bar without palette falls back to BasicColor::Black for cutout fg
    assert_eq!(
        cutout_fg_for_globals(&GlobalConfig::default()),
        ColorSpec::Basic(BasicColor::Black)
    );
    assert_eq!(thin_divider_for_solid_cap("\u{e0b0}"), "\u{e0b1}");
    assert_eq!(thin_divider_for_solid_cap("\u{e0bc}"), "\u{e0bd}");
    assert_eq!(thin_divider_for_solid_cap("▌"), "│");
}
