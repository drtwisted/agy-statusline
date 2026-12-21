mod harness;

use agy_statusline::config::{
    BasicColor, ColorLevel, ColorSpec, GlobalConfig, MergeMode, PaddingSpec, ThemePalette,
    WidgetInstance, builtin_presets,
};
use agy_statusline::render::{
    ANSI_RESET, ColorEnv, EffectivePadding, InheritedColors, OSC8_CLOSE, ResolvedColorLevel,
    ResolvedStyle, SpanStyleContext, TruncateResult, ansi256_to_rgb, display_width,
    display_width_plain, downsample_color, effective_merge_mode, format_styled_text,
    grapheme_width, resolve_color_level, resolve_separator_style, resolve_slot_padding,
    resolve_span_style, resolve_span_style_with_context, resolve_widget_base_style,
    resolve_widget_base_style_with_context, rgb_to_ansi256, rgb_to_basic16, strip_ansi,
    suppresses_separator, truncate_to_width, write_osc8_open, write_sgr_open,
};
use agy_statusline::widgets::{OutputSpan, RenderedSegment, Severity, WidgetCategory};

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
