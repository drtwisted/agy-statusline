mod harness;

use std::collections::BTreeMap;

use agy_statusline::config::{
    BasicColor, CapJoinMode, CapsuleFillMode, CenterMode, ColorLevel, ColorSpec, Config,
    GlobalConfig, HideCondition, LineConfig, MergeMode, PaddingSpec, ThemePalette, WidgetInstance,
    builtin_presets, widget_ids,
};
use agy_statusline::ingest::{PayloadDecodeStatus, RenderContext, StdinPayload};
use agy_statusline::render::{
    ColorEnv, RenderOptions, RenderPostProcessor, RenderedLine, ResolvedColorLevel,
    ResolvedSeparator, ResolvedStyle, SeparatorRenderer, SeparatorSlotContext, StyledRun,
    display_width, display_width_plain, render_status_line, render_status_line_with_hooks,
    strip_ansi,
};
use agy_statusline::widgets::{
    OutputSpan, RenderEvalOptions, RenderedSegment, Widget, WidgetCapabilities, WidgetCategory,
    WidgetDescriptor, WidgetOutput, WidgetRegistry,
};
use serde_json::json;

fn custom_text(id: Option<&str>, text: &str) -> WidgetInstance {
    let mut inst = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
    inst.id = id.map(str::to_owned);
    inst.options.insert("text".to_owned(), json!(text));
    inst
}

fn explicit_sep(text: &str) -> WidgetInstance {
    let mut inst = WidgetInstance::new(widget_ids::SEPARATOR);
    inst.options.insert("text".to_owned(), json!(text));
    inst
}

struct MultiSpanEmojiWidget;

static MULTI_SPAN_DESC: WidgetDescriptor = WidgetDescriptor {
    id: "test_multi_span",
    display_name: "Test Multi Span",
    description: "Test widget emitting colored icon + CJK/emoji text.",
    category: WidgetCategory::LayoutComposition,
    keywords: &[],
    options: &[],
    supported_hide_conditions: &[],
    capabilities: WidgetCapabilities::NONE,
};

impl Widget for MultiSpanEmojiWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &MULTI_SPAN_DESC
    }

    fn render(
        &self,
        _ctx: &RenderContext,
        instance: &WidgetInstance,
        _globals: &GlobalConfig,
        _eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let icon = instance
            .options
            .get("icon")
            .and_then(|v| v.as_str())
            .unwrap_or("🌿");
        let label = instance
            .options
            .get("label")
            .and_then(|v| v.as_str())
            .unwrap_or("👨‍👩‍👧‍👦你好世界");
        WidgetOutput::Visible(RenderedSegment::new(vec![
            OutputSpan::icon(icon).with_fg(ColorSpec::Basic(BasicColor::Green)),
            OutputSpan::normal(" "),
            OutputSpan::value(label)
                .with_fg(ColorSpec::Basic(BasicColor::Cyan))
                .with_hyperlink("https://example.com/item"),
        ]))
    }
}

struct CustomArrowSeparator;

impl SeparatorRenderer for CustomArrowSeparator {
    fn render_separator(&self, ctx: &SeparatorSlotContext<'_>) -> Option<ResolvedSeparator> {
        let style = ResolvedStyle {
            fg: Some(ColorSpec::Basic(BasicColor::Yellow)),
            bg: ctx.left_style.bg,
            bold: true,
            dim: false,
        };
        Some(ResolvedSeparator::new(" ◆ ", style))
    }
}

struct FixedTextSeparator(&'static str);

impl SeparatorRenderer for FixedTextSeparator {
    fn render_separator(&self, _ctx: &SeparatorSlotContext<'_>) -> Option<ResolvedSeparator> {
        Some(ResolvedSeparator::new(self.0, ResolvedStyle::NONE))
    }
}

struct GradientAndAlignPostProcessor;

impl RenderPostProcessor for GradientAndAlignPostProcessor {
    fn process(&self, _config: &Config, lines: &mut [RenderedLine]) {
        let max_width = lines
            .iter()
            .map(|line| line.display_width)
            .max()
            .unwrap_or(0);

        for (idx, line) in lines.iter_mut().enumerate() {
            for (run_idx, run) in line.styled_runs.iter_mut().enumerate() {
                if run.widget_index.is_some() {
                    run.fg = Some(ColorSpec::Rgb {
                        r: 40 + (run_idx as u8 * 20),
                        g: 180,
                        b: 255 - (idx as u8 * 40),
                    });
                }
            }
            if line.display_width > 0 && line.display_width < max_width {
                let pad = max_width - line.display_width;
                line.styled_runs.push(StyledRun::from_style(
                    " ".repeat(pad),
                    ResolvedStyle::NONE,
                    None,
                    None,
                ));
            }
        }
    }
}

#[test]
fn multiline_layout_preserves_all_hidden_lines_and_produces_consistent_ansi_and_plain() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = RenderContext::new(
        StdinPayload {
            agent_state: Some("WORKING".to_owned()),
            cwd: Some("/Users/alice/repo".to_owned()),
            model: Some(agy_statusline::ingest::ModelPayload {
                id: Some("claude-sonnet".to_owned()),
                display_name: Some("Sonnet".to_owned()),
                ..Default::default()
            }),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        1_700_000_000_000,
    );

    let mut hidden_git = WidgetInstance::new(widget_ids::GIT_STATUS);
    hidden_git.hide_when = vec![HideCondition::NoVcs];
    let mut hidden_cost = WidgetInstance::new(widget_ids::COST);
    hidden_cost.hide_when = vec![HideCondition::Zero];

    let config = Config {
        lines: vec![
            LineConfig {
                widgets: vec![
                    WidgetInstance::new(widget_ids::AGENT_STATE),
                    WidgetInstance::new(widget_ids::CWD),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    WidgetInstance::new(widget_ids::MODEL),
                ],
                extra: BTreeMap::new(),
            },
            LineConfig {
                widgets: vec![hidden_git, hidden_cost],
                extra: BTreeMap::new(),
            },
            LineConfig {
                widgets: vec![custom_text(Some("note"), "ready")],
                extra: BTreeMap::new(),
            },
        ],
        globals: GlobalConfig {
            color_level: ColorLevel::Truecolor,
            ..GlobalConfig::default()
        },
        ..Config::default()
    };

    let options = RenderOptions::default()
        .with_home_dir("/Users/alice")
        .with_terminal_width(70);
    let rendered = render_status_line(&config, &ctx, &registry, &options);

    assert_eq!(rendered.lines.len(), 3);
    assert_eq!(rendered.lines[0].line_index, 0);
    assert_eq!(rendered.lines[0].display_width, 70);
    assert!(rendered.lines[0].plain.contains("~/repo"));
    assert!(rendered.lines[0].plain.ends_with("Sonnet "));

    // All-hidden middle line stays empty with zero runs and zero spans.
    let mid = &rendered.lines[1];
    assert_eq!(mid.line_index, 1);
    assert_eq!(mid.plain, "");
    assert_eq!(mid.ansi, "");
    assert_eq!(mid.display_width, 0);
    assert!(mid.styled_runs.is_empty());
    assert!(mid.widget_spans.is_empty());

    assert_eq!(rendered.lines[2].line_index, 2);
    assert_eq!(rendered.lines[2].plain, " ready ");

    let full_ansi = rendered.to_ansi_string();
    let full_plain = rendered.to_plain_string();
    assert_eq!(harness::strip_ansi(&full_ansi), full_plain);
    assert_eq!(strip_ansi(&full_ansi), full_plain);
    assert_eq!(full_plain.matches('\n').count(), 2);
    assert!(full_plain.contains("\n\n ready "));
}

#[test]
fn width_resolution_precedence_flex_expansion_and_unbounded_fallback() {
    let registry = WidgetRegistry::with_builtins();
    let mut ctx = RenderContext::new(
        StdinPayload {
            terminal_width: Some(50),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        1_700_000_000_000,
    );

    let mut config = Config {
        lines: vec![LineConfig {
            widgets: vec![
                custom_text(Some("l"), "L"),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                custom_text(Some("m"), "M"),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                custom_text(Some("r"), "R"),
            ],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    config.globals.default_padding = PaddingSpec::uniform(0);

    // Override beats stdin and COLUMNS; 13 total width - 3 content = 10 spare -> 5 + 5 flex
    let from_override = render_status_line(
        &config,
        &ctx,
        &registry,
        &RenderOptions::default()
            .with_columns_env("30")
            .with_terminal_width(14),
    );
    // 14 - 3 = 11 spare across 2 spacers -> 6 left, 5 right
    assert_eq!(from_override.lines[0].display_width, 14);
    assert_eq!(from_override.lines[0].plain, "L      M     R");

    // Stdin beats COLUMNS when override is unset
    let from_stdin = render_status_line(
        &config,
        &ctx,
        &registry,
        &RenderOptions::default().with_columns_env("30"),
    );
    assert_eq!(from_stdin.lines[0].display_width, 50);

    // COLUMNS used when override and stdin are absent
    ctx.payload.terminal_width = None;
    let from_columns = render_status_line(
        &config,
        &ctx,
        &registry,
        &RenderOptions::default().with_columns_env("20"),
    );
    assert_eq!(from_columns.lines[0].display_width, 20);

    // Invalid / zero COLUMNS falls back to unbounded single-space flex spacers
    for bad in ["0", "-10", "not-a-number"] {
        let unbounded = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default().with_columns_env(bad),
        );
        assert_eq!(unbounded.lines[0].plain, "L M R");
        assert_eq!(unbounded.lines[0].display_width, 5);
    }
}

#[test]
fn overflow_cascade_handles_compact_40_col_rtl_ties_merge_dependents_and_grapheme_clipping() {
    let mut registry = WidgetRegistry::with_builtins();
    registry.register(MultiSpanEmojiWidget).unwrap();

    // 1) Built-in compact preset at 40 cols must never exceed 40 columns.
    let compact_preset = builtin_presets()
        .into_iter()
        .find(|p| p.id == "compact")
        .expect("compact preset");
    let mut compact_cfg = Config {
        lines: compact_preset.lines,
        ..Config::default()
    };
    compact_preset
        .visual_globals
        .apply_to(&mut compact_cfg.globals);

    let ctx = RenderContext::new(
        StdinPayload {
            agent_state: Some("WORKING".to_owned()),
            cwd: Some("/Users/shyguy/projects/very-deep-nested-workspace-name".to_owned()),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        1_700_000_000_000,
    );

    let compact_40 = render_status_line(
        &compact_cfg,
        &ctx,
        &registry,
        &RenderOptions::default()
            .with_home_dir("/Users/shyguy")
            .with_terminal_width(40),
    );
    assert!(compact_40.lines[0].display_width <= 40);
    assert_eq!(compact_40.lines[0].plain, "WORKING");
    assert!(!compact_40.lines[0].plain.ends_with(' '));
    assert_eq!(
        display_width(&compact_40.lines[0].ansi),
        compact_40.lines[0].display_width
    );

    // 2) Priority cascade + RTL tie-breaking + MergeTargetHidden dependent cascade
    let mut core = custom_text(Some("core"), "CORE");
    core.priority = Some(1);

    let mut target_low = custom_text(Some("target"), "TARGET_DROP");
    target_low.priority = Some(220);

    let mut dependent_high = custom_text(Some("dep"), "DEP");
    dependent_high.priority = Some(5);
    dependent_high.merge = Some(MergeMode::Merge);
    dependent_high.hide_when = vec![HideCondition::MergeTargetHidden];

    let mut tie_left = custom_text(Some("tie_l"), "TIE_L");
    let mut tie_right = custom_text(Some("tie_r"), "TIE_R");
    tie_left.priority = Some(150);
    tie_right.priority = Some(150);

    let mut cascade_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![core, target_low, dependent_high, tie_left, tie_right],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    cascade_cfg.globals.default_padding = PaddingSpec::uniform(0);
    cascade_cfg.globals.default_separator = Some("|".to_owned());

    // Total width: CORE(4) | TARGET_DROP(11) DEP(3) | TIE_L(5) | TIE_R(5) ->
    // 4 + 1 + 11 + 3 + 1 + 5 + 1 + 5 = 31.
    // At 18 cols: drops target_low (220), cascades dependent_high (MergeTargetHidden),
    // leaving CORE|TIE_L|TIE_R (16 <= 18).
    let after_cascade = render_status_line(
        &cascade_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(18),
    );
    assert_eq!(after_cascade.lines[0].plain, "CORE|TIE_L|TIE_R");

    // At 12 cols: also drops tie_right (150, rightmost) -> CORE|TIE_L (10 <= 12).
    let after_rtl = render_status_line(
        &cascade_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(12),
    );
    assert_eq!(after_rtl.lines[0].plain, "CORE|TIE_L");

    // 3) Style-preserving grapheme-boundary truncation across multi-span CJK/emoji widget.
    let mut emoji_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![WidgetInstance::new("test_multi_span")],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    emoji_cfg.globals.default_padding = PaddingSpec::uniform(1);
    emoji_cfg.globals.color_level = ColorLevel::Truecolor;

    // Content is "🌿 👨‍👩‍👧‍👦你好世界" (width 2+1+2+2+2+2 = 11), padding (1,1) = 2 -> total 13.
    // At width 10: padding (1,1) kept -> content_budget = 8 -> prefix_budget = 5 ->
    // "🌿 "(3) + "👨‍👩‍👧‍👦"(2) = 5 -> appends "..." in cyan (last kept span's style, hyperlink None).
    let trunc_10 = render_status_line(
        &emoji_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(10),
    );
    let line_10 = &trunc_10.lines[0];
    assert_eq!(line_10.plain, " 🌿 👨‍👩‍👧‍👦... ");
    assert_eq!(line_10.display_width, 10);
    assert_eq!(display_width_plain(&line_10.plain), 10);
    assert!(line_10.widget_spans[0].truncated);
    // Ellipsis run has hyperlink == None and Cyan fg
    let ellipsis_run = line_10
        .styled_runs
        .iter()
        .find(|r| r.text == "...")
        .expect("ellipsis run");
    assert_eq!(ellipsis_run.fg, Some(ColorSpec::Basic(BasicColor::Cyan)));
    assert_eq!(ellipsis_run.hyperlink, None);

    // At width 2 (<= padding.total()): padding is stripped, hard-clipped to 2 cells ("🌿").
    let clip_2 = render_status_line(
        &emoji_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(2),
    );
    assert_eq!(clip_2.lines[0].plain, "🌿");
    assert_eq!(clip_2.lines[0].display_width, 2);
    assert!(clip_2.lines[0].widget_spans[0].truncated);

    // At width 1 (cannot fit 2-cell emoji): strips padding, returns empty string.
    let clip_1 = render_status_line(
        &emoji_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(1),
    );
    assert_eq!(clip_1.lines[0].plain, "");
    assert_eq!(clip_1.lines[0].display_width, 0);
    assert!(clip_1.lines[0].widget_spans[0].truncated);
}

#[test]
fn hit_testing_covers_every_column_across_padding_osc8_separators_and_flex_gaps() {
    let mut registry = WidgetRegistry::with_builtins();
    registry.register(MultiSpanEmojiWidget).unwrap();

    let ctx = RenderContext::default();
    let mut link = WidgetInstance::new(widget_ids::LINK);
    link.id = Some("docs-link".to_owned());
    link.options
        .insert("url".to_owned(), json!("https://example.com/docs"));
    link.options.insert("label".to_owned(), json!("Docs"));

    let mut hidden_git = WidgetInstance::new(widget_ids::GIT_STATUS);
    hidden_git.hide_when = vec![HideCondition::NoVcs];

    let mut right = custom_text(Some("right-chip"), "OK");
    right.merge = Some(MergeMode::Off);

    let config = Config {
        lines: vec![LineConfig {
            widgets: vec![
                hidden_git,
                link,
                explicit_sep("::"),
                custom_text(Some("mid"), "MID"),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                right,
            ],
            ..LineConfig::default()
        }],
        globals: GlobalConfig {
            default_padding: PaddingSpec::new(1, 2),
            color_level: ColorLevel::Auto,
            ..GlobalConfig::default()
        },
        ..Config::default()
    };

    // Layout at 30 cols:
    // - hidden_git (index 0): hidden
    // - link (index 1): " Docs  " -> [0, 7) (1 left pad + 4 "Docs" + 2 right pad)
    // - explicit_sep (index 2): "::" -> [7, 9) -> hit_test returns None
    // - mid (index 3): " MID  " -> [9, 15) (1 + 3 + 2)
    // - right (index 5): " OK  " -> 5 cols -> [25, 30)
    // - flex_spacer (index 4): 30 - 20 = 10 spaces -> [15, 25) -> hit_test returns None
    for level in [
        ColorLevel::None,
        ColorLevel::Basic16,
        ColorLevel::Ansi256,
        ColorLevel::Truecolor,
    ] {
        let rendered = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_terminal_width(30)
                .with_color_level(level)
                .with_color_env(ColorEnv::default()),
        );
        let line = &rendered.lines[0];
        assert_eq!(line.display_width, 30);
        assert_eq!(display_width(&line.ansi), 30);
        assert_eq!(line.plain, " Docs  :: MID             OK  ");

        // Verify styled_runs tile [0, display_width) monotonically without gaps or empty runs.
        let mut expected_col = 0usize;
        for run in &line.styled_runs {
            assert!(!run.text.is_empty());
            assert_eq!(run.start_col, expected_col);
            assert!(run.end_col > run.start_col);
            expected_col = run.end_col;
        }
        assert_eq!(expected_col, line.display_width);

        // Column-by-column hit-testing across the entire line
        for col in 0..7 {
            let hit = rendered.hit_test(0, col).expect("inside link span");
            assert_eq!(hit.line_index, 0);
            assert_eq!(hit.widget_index, 1);
            assert_eq!(hit.widget_id.as_deref(), Some("docs-link"));
            assert_eq!(hit.widget_type, widget_ids::LINK);
            assert_eq!((hit.start_col, hit.end_col), (0, 7));
        }
        for col in 7..9 {
            assert!(rendered.hit_test(0, col).is_none(), "separator col {col}");
        }
        for col in 9..15 {
            let hit = rendered.hit_test(0, col).expect("inside mid span");
            assert_eq!(hit.widget_index, 3);
            assert_eq!(hit.widget_id.as_deref(), Some("mid"));
            assert_eq!((hit.start_col, hit.end_col), (9, 15));
        }
        for col in 15..25 {
            assert!(rendered.hit_test(0, col).is_none(), "flex gap col {col}");
        }
        for col in 25..30 {
            let hit = rendered.hit_test(0, col).expect("inside right span");
            assert_eq!(hit.widget_index, 5);
            assert_eq!(hit.widget_id.as_deref(), Some("right-chip"));
            assert_eq!((hit.start_col, hit.end_col), (25, 30));
        }
        assert!(rendered.hit_test(0, 30).is_none());
        assert!(rendered.hit_test(1, 0).is_none());
    }

    // Verify OSC 8 level=None still emits hyperlink sequence cleanly
    let none_rendered = render_status_line(
        &config,
        &ctx,
        &registry,
        &RenderOptions::default()
            .with_terminal_width(30)
            .with_color_level(ColorLevel::None),
    );
    assert_eq!(
        none_rendered.resolve_color_level_check(),
        ResolvedColorLevel::None
    );
}

trait CheckColorExt {
    fn resolve_color_level_check(&self) -> ResolvedColorLevel;
}

impl CheckColorExt for agy_statusline::render::RenderedStatusLine {
    fn resolve_color_level_check(&self) -> ResolvedColorLevel {
        if self.lines[0].ansi.contains("\x1b[") {
            ResolvedColorLevel::Basic16
        } else {
            ResolvedColorLevel::None
        }
    }
}

#[test]
fn merge_modes_orphan_separator_pruning_and_inherit_colors() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = RenderContext::default();

    let mut base = custom_text(Some("base"), "BASE");
    base.fg = Some(ColorSpec::Basic(BasicColor::BrightMagenta));
    base.bg = Some(ColorSpec::Basic(BasicColor::Black));

    let mut merged = custom_text(Some("merged"), "M1");
    merged.merge = Some(MergeMode::Merge);

    let mut merged_no_pad = custom_text(Some("merged_np"), "M2");
    merged_no_pad.merge = Some(MergeMode::MergeNoPadding);

    let mut hidden_git = WidgetInstance::new(widget_ids::GIT_STATUS);
    hidden_git.hide_when = vec![HideCondition::NoVcs];

    let mut hidden_dep = custom_text(Some("dep"), "DEP");
    hidden_dep.merge = Some(MergeMode::Merge);
    hidden_dep.hide_when = vec![HideCondition::MergeTargetHidden];

    let mut config = Config {
        lines: vec![LineConfig {
            widgets: vec![
                explicit_sep("::"),
                base,
                explicit_sep("IGNORED_BEFORE_MERGE"),
                merged,
                merged_no_pad,
                explicit_sep("::"),
                hidden_git,
                hidden_dep,
                explicit_sep("!!"),
                custom_text(Some("tail"), "TAIL"),
                explicit_sep("::"),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                explicit_sep("::"),
                custom_text(Some("end"), "END"),
                explicit_sep("::"),
            ],
            ..LineConfig::default()
        }],
        globals: GlobalConfig {
            default_padding: PaddingSpec::uniform(1),
            inherit_colors: true,
            color_level: ColorLevel::Truecolor,
            ..GlobalConfig::default()
        },
        ..Config::default()
    };

    // Also verify flex-adjacent separator pruning on the left of flex_spacer:
    let rendered = render_status_line(&config, &ctx, &registry, &RenderOptions::default());
    let line = &rendered.lines[0];

    // Expected:
    // - leading "::" pruned
    // - BASE(" BASE ") + IGNORED_BEFORE_MERGE pruned because M1 merges
    // - M1(" M1") (right pad stripped by M2's MergeNoPadding)
    // - M2("M2 ") (left pad stripped by MergeNoPadding)
    // - "::" kept, hidden_git + hidden_dep suppressed, "!!" deduped into "::"
    // - TAIL(" TAIL ")
    // - flex_spacer(" ") (both surrounding "::" pruned)
    // - END(" END "), trailing "::" pruned
    assert_eq!(line.plain, " BASE  M1M2 :: TAIL   END ");
    assert_eq!(line.widget_spans.len(), 5);
    assert!(!line.widget_spans[0].merged_with_prev);
    assert!(line.widget_spans[1].merged_with_prev);
    assert!(line.widget_spans[2].merged_with_prev);
    assert!(!line.widget_spans[3].merged_with_prev);
    assert!(!line.widget_spans[4].merged_with_prev);

    let m2_run = line
        .styled_runs
        .iter()
        .find(|r| r.text == "M2")
        .expect("M2 run");
    assert_eq!(m2_run.fg, Some(ColorSpec::Basic(BasicColor::BrightMagenta)));
    assert_eq!(m2_run.bg, Some(ColorSpec::Basic(BasicColor::Black)));

    // Verify a trailing separator before FlexSpacer is also pruned when nothing sits between them
    config.lines[0].widgets = vec![
        custom_text(Some("l"), "L"),
        explicit_sep("::"),
        WidgetInstance::new(widget_ids::FLEX_SPACER),
        custom_text(Some("r"), "R"),
    ];
    let flex_pruned = render_status_line(&config, &ctx, &registry, &RenderOptions::default());
    assert_eq!(flex_pruned.lines[0].plain, " L   R ");
}

#[test]
fn custom_separator_renderer_and_post_processor_integrate_cleanly() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = RenderContext::default();

    let mut left = custom_text(Some("l"), "LEFT");
    left.bg = Some(ColorSpec::Basic(BasicColor::Blue));

    let config = Config {
        lines: vec![
            LineConfig {
                widgets: vec![left, custom_text(Some("r"), "RIGHT")],
                ..LineConfig::default()
            },
            LineConfig {
                widgets: vec![custom_text(Some("wide"), "SECOND_LINE_LONGER")],
                ..LineConfig::default()
            },
        ],
        globals: GlobalConfig {
            default_padding: PaddingSpec::uniform(0),
            color_level: ColorLevel::Truecolor,
            ..GlobalConfig::default()
        },
        ..Config::default()
    };

    let rendered = render_status_line_with_hooks(
        &config,
        &ctx,
        &registry,
        &RenderOptions::default(),
        &CustomArrowSeparator,
        &GradientAndAlignPostProcessor,
    );

    assert_eq!(rendered.lines.len(), 2);
    // Line 0 gets custom " ◆ " separator (4 + 3 + 5 = 12) then aligned to line 1 width (18) by post processor.
    assert_eq!(rendered.lines[0].display_width, 18);
    assert_eq!(rendered.lines[1].display_width, 18);
    assert_eq!(rendered.lines[0].plain, "LEFT ◆ RIGHT      ");
    assert_eq!(rendered.lines[1].plain, "SECOND_LINE_LONGER");

    // Verify custom separator style and post-processor RGB recoloring appear in both IR and ANSI.
    let sep_run = rendered.lines[0]
        .styled_runs
        .iter()
        .find(|r| r.text == " ◆ ")
        .expect("custom separator run");
    assert_eq!(sep_run.fg, Some(ColorSpec::Basic(BasicColor::Yellow)));
    assert_eq!(sep_run.bg, Some(ColorSpec::Basic(BasicColor::Blue)));
    assert!(sep_run.bold);

    let left_run = &rendered.lines[0].styled_runs[0];
    assert_eq!(
        left_run.fg,
        Some(ColorSpec::Rgb {
            r: 40,
            g: 180,
            b: 255
        })
    );
    assert!(rendered.lines[0].ansi.contains("38;2;40;180;255"));

    // Hit-testing ignores custom separator and post-processor alignment padding.
    assert_eq!(rendered.hit_test(0, 3).unwrap().widget_index, 0);
    assert!(rendered.hit_test(0, 4).is_none());
    assert!(rendered.hit_test(0, 6).is_none());
    assert_eq!(rendered.hit_test(0, 7).unwrap().widget_index, 1);
    assert_eq!(rendered.hit_test(0, 11).unwrap().widget_index, 1);
    assert!(rendered.hit_test(0, 12).is_none());
    assert!(rendered.hit_test(0, 17).is_none());
}

#[test]
fn custom_separator_renderer_width_accounts_for_flex_spare_and_overflow_thresholds() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = RenderContext::default();
    let wide_sep = FixedTextSeparator(" ◆ ◆ ");
    let narrow_sep = FixedTextSeparator("|");
    assert_eq!(display_width_plain(" ◆ ◆ "), 5);

    // 1) Wide custom separator reduces flex_spacer spare width accurately and shifts hit-test columns.
    let mut flex_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![
                custom_text(Some("left"), "LEFT"),
                custom_text(Some("mid"), "MID"),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                custom_text(Some("right"), "RIGHT"),
            ],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    flex_cfg.globals.default_padding = PaddingSpec::uniform(0);

    // Content = 4 + 3 + 5 = 12, custom sep " ◆ ◆ " = 5 -> 17 total before flex.
    // At terminal_width = 25, flex_spacer receives 25 - 17 = 8 spaces.
    let flex_rendered = render_status_line_with_hooks(
        &flex_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(25),
        &wide_sep,
        &agy_statusline::render::NoopPostProcessor,
    );
    let flex_line = &flex_rendered.lines[0];
    assert_eq!(flex_line.display_width, 25);
    assert_eq!(flex_line.plain, "LEFT ◆ ◆ MID        RIGHT");

    for col in 0..4 {
        assert_eq!(flex_rendered.hit_test(0, col).unwrap().widget_index, 0);
    }
    for col in 4..9 {
        assert!(
            flex_rendered.hit_test(0, col).is_none(),
            "custom sep col {col}"
        );
    }
    for col in 9..12 {
        assert_eq!(flex_rendered.hit_test(0, col).unwrap().widget_index, 1);
    }
    for col in 12..20 {
        assert!(
            flex_rendered.hit_test(0, col).is_none(),
            "flex spacer col {col}"
        );
    }
    for col in 20..25 {
        assert_eq!(flex_rendered.hit_test(0, col).unwrap().widget_index, 3);
    }
    assert!(flex_rendered.hit_test(0, 25).is_none());

    // 2) Custom separator display width dictates exact Stage 2 priority hiding and Stage 3 thresholds.
    let mut core = custom_text(Some("core"), "CORE_LONG");
    core.priority = Some(1);
    let mut opt = custom_text(Some("opt"), "OPT");
    opt.priority = Some(200);
    let mut tail = custom_text(Some("tail"), "TAIL");
    tail.priority = Some(10);

    let mut threshold_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![core, opt, tail],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    threshold_cfg.globals.default_padding = PaddingSpec::uniform(0);

    // At width = 18:
    // - Narrow "|" (width 1): 9 + 1 + 3 + 1 + 4 = 18 -> all 3 survive.
    // - Wide " ◆ ◆ " (width 5): 9 + 5 + 3 + 5 + 4 = 26 > 18 -> drops OPT (prio 200) -> 9 + 5 + 4 = 18 -> survives intact.
    let narrow_18 = render_status_line_with_hooks(
        &threshold_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(18),
        &narrow_sep,
        &agy_statusline::render::NoopPostProcessor,
    );
    assert_eq!(narrow_18.lines[0].plain, "CORE_LONG|OPT|TAIL");
    assert_eq!(narrow_18.lines[0].display_width, 18);
    assert_eq!(narrow_18.lines[0].widget_spans.len(), 3);

    let wide_18 = render_status_line_with_hooks(
        &threshold_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(18),
        &wide_sep,
        &agy_statusline::render::NoopPostProcessor,
    );
    assert_eq!(wide_18.lines[0].plain, "CORE_LONG ◆ ◆ TAIL");
    assert_eq!(wide_18.lines[0].display_width, 18);
    assert_eq!(wide_18.lines[0].widget_spans.len(), 2);
    assert!(!wide_18.lines[0].widget_spans[0].truncated);

    // At width = 17:
    // - Narrow "|" drops OPT -> 9 + 1 + 4 = 14 <= 17 (TAIL survives).
    // - Wide " ◆ ◆ " drops OPT -> 9 + 5 + 4 = 18 > 17 -> Stage 2 also drops TAIL -> CORE_LONG (9 <= 17).
    let narrow_17 = render_status_line_with_hooks(
        &threshold_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(17),
        &narrow_sep,
        &agy_statusline::render::NoopPostProcessor,
    );
    assert_eq!(narrow_17.lines[0].plain, "CORE_LONG|TAIL");
    assert_eq!(narrow_17.lines[0].display_width, 14);
    assert_eq!(narrow_17.lines[0].widget_spans.len(), 2);

    let wide_17 = render_status_line_with_hooks(
        &threshold_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(17),
        &wide_sep,
        &agy_statusline::render::NoopPostProcessor,
    );
    assert_eq!(wide_17.lines[0].plain, "CORE_LONG");
    assert_eq!(wide_17.lines[0].display_width, 9);
    assert_eq!(wide_17.lines[0].widget_spans.len(), 1);
    assert!(!wide_17.lines[0].widget_spans[0].truncated);
}

#[test]
fn stage3_truncation_keeps_leading_flex_spacer_collapsed_with_wide_graphemes() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = RenderContext::default();

    let mut low_left = custom_text(Some("low"), "LOW_LEFT");
    low_left.priority = Some(200);

    let mut right_short = custom_text(Some("right"), "🌿你好");
    right_short.priority = Some(1);

    let mut cfg_short = Config {
        lines: vec![LineConfig {
            widgets: vec![
                low_left.clone(),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                right_short,
            ],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    cfg_short.globals.default_padding = PaddingSpec::uniform(0);

    // At max_width = 1: low_left drops in Stage 2, Stage 3 cannot fit 2-cell "🌿",
    // and FlexSpacer must remain collapsed to 0 (no lone " " spacer run).
    let at_1 = render_status_line(
        &cfg_short,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(1),
    );
    assert_eq!(at_1.lines[0].plain, "");
    assert_eq!(at_1.lines[0].display_width, 0);
    assert!(at_1.lines[0].styled_runs.is_empty());
    assert_eq!(at_1.lines[0].widget_spans.len(), 1);
    assert!(at_1.lines[0].widget_spans[0].truncated);

    // At max_width = 4: prefix_budget = 1 cannot fit "🌿" -> "..." (width 3), zero leading spaces.
    let at_4 = render_status_line(
        &cfg_short,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(4),
    );
    assert_eq!(at_4.lines[0].plain, "...");
    assert_eq!(at_4.lines[0].display_width, 3);
    assert_eq!(at_4.lines[0].styled_runs.len(), 1);
    assert_eq!(at_4.lines[0].styled_runs[0].widget_index, Some(2));
    assert!(at_4.lines[0].widget_spans[0].truncated);

    // Wider right widget ("🌿你好世界", width 8) at max_width = 6:
    // prefix_budget = 3 keeps "🌿" (2) + "..." -> "🌿..." (width 5), zero leading flex spaces.
    let mut right_wide = custom_text(Some("right_wide"), "🌿你好世界");
    right_wide.priority = Some(1);
    let mut cfg_wide = Config {
        lines: vec![LineConfig {
            widgets: vec![
                low_left,
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                right_wide,
            ],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    cfg_wide.globals.default_padding = PaddingSpec::uniform(0);

    let at_6 = render_status_line(
        &cfg_wide,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(6),
    );
    assert_eq!(at_6.lines[0].plain, "🌿...");
    assert_eq!(at_6.lines[0].display_width, 5);
    assert_eq!(at_6.lines[0].styled_runs.len(), 1);
    assert_eq!(at_6.lines[0].styled_runs[0].widget_index, Some(2));
    assert!(at_6.lines[0].widget_spans[0].truncated);
}

#[test]
fn stage1_flex_collapses_to_zero_without_stage2_hiding_when_width_matches_exactly() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = RenderContext::default();

    let mut config = Config {
        lines: vec![LineConfig {
            widgets: vec![
                custom_text(Some("left"), "LEFT"),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                custom_text(Some("right"), "RIGHT"),
            ],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    config.globals.default_padding = PaddingSpec::uniform(0);

    // Exact match: 4 + 5 = 9 == terminal_width -> flex collapses to 0 with no spacer run.
    let exact = render_status_line(
        &config,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(9),
    );
    let line = &exact.lines[0];
    assert_eq!(line.plain, "LEFTRIGHT");
    assert_eq!(line.display_width, 9);
    assert_eq!(line.styled_runs.len(), 2);
    assert!(line.styled_runs.iter().all(|r| r.widget_index.is_some()));
    assert_eq!(line.widget_spans.len(), 2);
    assert!(!line.widget_spans[0].truncated);
    assert!(!line.widget_spans[1].truncated);
}

#[test]
fn merge_target_hidden_propagates_across_explicit_separator_on_init_and_stage2_overflow() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = RenderContext::default();

    // 1) Initial evaluation: [hidden_a, separator("::"), dep(MergeTargetHidden)] -> empty line.
    let mut hidden_a = WidgetInstance::new(widget_ids::GIT_STATUS);
    hidden_a.hide_when = vec![HideCondition::NoVcs];

    let mut dep_init = custom_text(Some("dep"), "DEP");
    dep_init.hide_when = vec![HideCondition::MergeTargetHidden];

    let mut init_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![hidden_a, explicit_sep("::"), dep_init],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    init_cfg.globals.default_padding = PaddingSpec::uniform(0);

    let init_rendered = render_status_line(&init_cfg, &ctx, &registry, &RenderOptions::default());
    assert_eq!(init_rendered.lines[0].plain, "");
    assert_eq!(init_rendered.lines[0].display_width, 0);
    assert!(init_rendered.lines[0].styled_runs.is_empty());
    assert!(init_rendered.lines[0].widget_spans.is_empty());

    // 2) Stage 2 overflow: [core(1), low_a(200), separator("::"), dep(10, MergeTargetHidden)].
    let mut core = custom_text(Some("core"), "CORE");
    core.priority = Some(1);

    let mut low_a = custom_text(Some("low_a"), "LOW_A");
    low_a.priority = Some(200);

    let mut dep_stage2 = custom_text(Some("dep"), "DEP");
    dep_stage2.priority = Some(10);
    dep_stage2.hide_when = vec![HideCondition::MergeTargetHidden];

    let mut stage2_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![core, low_a, explicit_sep("::"), dep_stage2],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    stage2_cfg.globals.default_padding = PaddingSpec::uniform(0);
    stage2_cfg.globals.default_separator = Some("|".to_owned());

    // Baseline when unbounded: all items appear ("CORE|LOW_A::DEP", width 15).
    let unbounded = render_status_line(&stage2_cfg, &ctx, &registry, &RenderOptions::default());
    assert_eq!(unbounded.lines[0].plain, "CORE|LOW_A::DEP");

    // At max_width = 10: low_a drops in Stage 2 -> dep cascades to hidden across "::" ->
    // explicit "::" is pruned -> only core survives.
    let overflowed = render_status_line(
        &stage2_cfg,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(10),
    );
    assert_eq!(overflowed.lines[0].plain, "CORE");
    assert_eq!(overflowed.lines[0].display_width, 4);
    assert_eq!(overflowed.lines[0].widget_spans.len(), 1);
    assert_eq!(overflowed.lines[0].widget_spans[0].widget_index, 0);
}

#[test]
fn stage2_merge_target_hidden_preserves_at_least_one_surviving_widget() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = RenderContext::default();

    let mut low = custom_text(Some("low"), "LOW_WIDGET");
    low.priority = Some(200);

    let mut dep = custom_text(Some("dep"), "DEP");
    dep.priority = Some(1);
    dep.hide_when = vec![HideCondition::MergeTargetHidden];

    let mut config = Config {
        lines: vec![LineConfig {
            widgets: vec![low, dep],
            ..LineConfig::default()
        }],
        ..Config::default()
    };
    config.globals.default_padding = PaddingSpec::uniform(0);
    config.globals.default_separator = Some("|".to_owned());

    // Total width = 10 + 1 + 3 = 14. At width 5, low drops, and survivor guard keeps dep.
    let rendered = render_status_line(
        &config,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(5),
    );
    assert_eq!(rendered.lines[0].plain, "DEP");
    assert_eq!(rendered.lines[0].display_width, 3);
    assert_eq!(rendered.lines[0].widget_spans.len(), 1);
    assert_eq!(rendered.lines[0].widget_spans[0].widget_index, 1);
    assert!(!rendered.lines[0].widget_spans[0].truncated);

    // Even when dep itself overflows (width 2), survivor guard still keeps dep for Stage 3 truncation.
    let truncated = render_status_line(
        &config,
        &ctx,
        &registry,
        &RenderOptions::default().with_terminal_width(2),
    );
    assert_eq!(truncated.lines[0].plain, "DE");
    assert_eq!(truncated.lines[0].display_width, 2);
    assert_eq!(truncated.lines[0].widget_spans.len(), 1);
    assert!(truncated.lines[0].widget_spans[0].truncated);
}

#[test]
fn layout_palette_cascade_wires_category_severity_roles_and_theme_bg() {
    let registry = WidgetRegistry::with_builtins();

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
        widget_ids::AGENT_STATE.to_owned(),
        ColorSpec::Basic(BasicColor::BrightGreen),
    );

    let mut overridden_cwd = WidgetInstance::new(widget_ids::CWD);
    overridden_cwd.fg = Some(ColorSpec::Basic(BasicColor::BrightYellow));

    let mut model_inst = WidgetInstance::new(widget_ids::MODEL);
    model_inst.label = Some("m:".to_owned());

    let mut config = Config {
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                model_inst,
                overridden_cwd,
            ],
            ..LineConfig::default()
        }],
        globals: GlobalConfig {
            default_padding: PaddingSpec::uniform(1),
            default_separator: Some("|".to_owned()),
            color_level: ColorLevel::Truecolor,
            use_theme_bg: false,
            palette: Some(palette),
            ..GlobalConfig::default()
        },
        ..Config::default()
    };

    let idle_ctx = RenderContext::new(
        StdinPayload {
            agent_state: Some("IDLE".to_owned()),
            cwd: Some("/Users/dev/app".to_owned()),
            model: Some(agy_statusline::ingest::ModelPayload {
                display_name: Some("Sonnet".to_owned()),
                effort: Some("high".to_owned()),
                ..Default::default()
            }),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        1_700_000_000_000,
    );

    // 1. use_theme_bg = false: transparent backgrounds across spans, padding, and separators
    let transparent = render_status_line(
        &config,
        &idle_ctx,
        &registry,
        &RenderOptions::default().with_home_dir("/Users/dev"),
    );
    let t_line = &transparent.lines[0];
    assert!(t_line.styled_runs.iter().all(|r| r.bg.is_none()));

    // Verify per-widget accent (`agent_state` -> BrightGreen), category fallback (`model` -> Magenta),
    // muted label/paren/effort (`m: `, `(`, `high`, `)` -> BrightBlack), separator (`|` -> Blue),
    // and explicit instance.fg override (`cwd` -> BrightYellow)
    let idle_val = t_line
        .styled_runs
        .iter()
        .find(|r| r.text == "IDLE")
        .expect("IDLE run");
    assert_eq!(idle_val.fg, Some(ColorSpec::Basic(BasicColor::BrightGreen)));

    let model_label = t_line
        .styled_runs
        .iter()
        .find(|r| r.text == "m:")
        .expect("model label run");
    assert_eq!(
        model_label.fg,
        Some(ColorSpec::Basic(BasicColor::BrightBlack))
    );

    let model_val = t_line
        .styled_runs
        .iter()
        .find(|r| r.text == "Sonnet")
        .expect("model value run");
    assert_eq!(model_val.fg, Some(ColorSpec::Basic(BasicColor::Magenta)));

    for muted_text in ["(", "high", ")"] {
        let run = t_line
            .styled_runs
            .iter()
            .find(|r| r.text == muted_text)
            .unwrap_or_else(|| panic!("missing {muted_text:?}"));
        assert_eq!(run.fg, Some(ColorSpec::Basic(BasicColor::BrightBlack)));
    }

    let sep_run = t_line
        .styled_runs
        .iter()
        .find(|r| r.text == "|")
        .expect("separator run");
    assert_eq!(sep_run.fg, Some(ColorSpec::Basic(BasicColor::Blue)));

    let cwd_run = t_line
        .styled_runs
        .iter()
        .find(|r| r.text == "~/app")
        .expect("cwd run");
    assert_eq!(cwd_run.fg, Some(ColorSpec::Basic(BasicColor::BrightYellow)));

    // 2. use_theme_bg = true + severity escalation (`Warning` and `Critical`)
    config.globals.use_theme_bg = true;

    let mut warn_ctx = idle_ctx.clone();
    warn_ctx.payload.agent_state = Some("TOOL_CONFIRM".to_owned());
    let warn_rendered = render_status_line(
        &config,
        &warn_ctx,
        &registry,
        &RenderOptions::default().with_home_dir("/Users/dev"),
    );
    let warn_line = &warn_rendered.lines[0];
    assert!(
        warn_line
            .styled_runs
            .iter()
            .all(|r| r.bg == Some(ColorSpec::Basic(BasicColor::Black)))
    );
    let confirm_run = warn_line
        .styled_runs
        .iter()
        .find(|r| r.text == "TOOL_CONFIRM")
        .expect("TOOL_CONFIRM run");
    assert_eq!(confirm_run.fg, Some(ColorSpec::Basic(BasicColor::Yellow)));

    let mut crit_ctx = idle_ctx;
    crit_ctx.payload.agent_state = Some("ERROR".to_owned());
    let crit_rendered = render_status_line(
        &config,
        &crit_ctx,
        &registry,
        &RenderOptions::default().with_home_dir("/Users/dev"),
    );
    let err_run = crit_rendered.lines[0]
        .styled_runs
        .iter()
        .find(|r| r.text == "ERROR")
        .expect("ERROR run");
    assert_eq!(err_run.fg, Some(ColorSpec::Basic(BasicColor::Red)));
}

#[test]
fn element_shapes_standalone_cutout_and_chained_powerline_end_to_end() {
    let registry = WidgetRegistry::with_builtins();
    let ctx = RenderContext::new(
        StdinPayload {
            agent_state: Some("WORKING".to_owned()),
            cwd: Some("/Users/dev/project".to_owned()),
            model: Some(agy_statusline::ingest::ModelPayload {
                display_name: Some("Sonnet".to_owned()),
                ..Default::default()
            }),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        1_700_000_000_000,
    );

    let mocha = builtin_presets()
        .into_iter()
        .find(|p| p.id == "catppuccin-mocha")
        .expect("catppuccin-mocha palette")
        .visual_globals
        .palette
        .expect("mocha palette");
    let mocha_bg = mocha.bg.expect("mocha bg");
    let mocha_surface = mocha.surface.expect("mocha surface");
    let mocha_surface_alt = mocha.surface_alt.expect("mocha surface_alt");
    let mocha_sep = mocha.separator.expect("mocha separator");

    // 1) Standalone solid pills with transparent bar vs use_theme_bg
    let mut standalone_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![
                custom_text(Some("a"), "ALPHA"),
                custom_text(Some("b"), "BETA"),
            ],
            ..LineConfig::default()
        }],
        globals: GlobalConfig {
            default_padding: PaddingSpec::uniform(1),
            default_separator: Some(" ".to_owned()),
            start_cap: Some("\u{e0b6}".to_owned()),
            end_cap: Some("\u{e0b4}".to_owned()),
            capsule_fill: CapsuleFillMode::Auto,
            color_level: ColorLevel::Truecolor,
            palette: Some(mocha.clone()),
            use_theme_bg: false,
            ..GlobalConfig::default()
        },
        ..Config::default()
    };

    let opts_on = RenderOptions::default()
        .with_nerd_font(true)
        .with_home_dir("/Users/dev");
    let standalone_transparent = render_status_line(&standalone_cfg, &ctx, &registry, &opts_on);
    let st_line = &standalone_transparent.lines[0];
    assert_eq!(
        st_line.plain,
        "\u{e0b6} ALPHA \u{e0b4} \u{e0b6} BETA \u{e0b4}"
    );
    assert_eq!(strip_ansi(&st_line.ansi), st_line.plain);
    assert_eq!(display_width(&st_line.ansi), st_line.display_width);
    assert_eq!(
        st_line
            .styled_runs
            .iter()
            .find(|r| r.text == "ALPHA")
            .unwrap()
            .bg,
        Some(mocha_surface)
    );
    let sep_between = st_line
        .styled_runs
        .iter()
        .find(|r| r.widget_index.is_none())
        .expect("separator between pills");
    assert_eq!(sep_between.bg, None);

    // Enable use_theme_bg: separators use mocha_bg, pills stay on mocha_surface
    standalone_cfg.globals.use_theme_bg = true;
    let standalone_themed = render_status_line(&standalone_cfg, &ctx, &registry, &opts_on);
    let sth_line = &standalone_themed.lines[0];
    assert_eq!(
        sth_line
            .styled_runs
            .iter()
            .find(|r| r.widget_index.is_none())
            .unwrap()
            .bg,
        Some(mocha_bg)
    );
    assert_eq!(
        sth_line
            .styled_runs
            .iter()
            .find(|r| r.text == "ALPHA")
            .unwrap()
            .bg,
        Some(mocha_surface)
    );

    // 2) Single-symbol parallelogram ribbon under center_mode: literal vs mirror
    let mut ribbon_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![
                custom_text(Some("l"), "LEFT"),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                custom_text(Some("r"), "RIGHT"),
            ],
            ..LineConfig::default()
        }],
        globals: GlobalConfig {
            default_padding: PaddingSpec::uniform(0),
            start_cap: Some("\u{e0b8}".to_owned()),
            end_cap: Some("\u{e0b8}".to_owned()),
            center_mode: CenterMode::Mirror,
            color_level: ColorLevel::Truecolor,
            palette: Some(mocha.clone()),
            use_theme_bg: true,
            ..GlobalConfig::default()
        },
        ..Config::default()
    };
    let ribbon_mir = render_status_line(
        &ribbon_cfg,
        &ctx,
        &registry,
        &opts_on.clone().with_terminal_width(30),
    );
    let rm_line = &ribbon_mir.lines[0];
    assert_eq!(rm_line.display_width, 30);
    assert!(rm_line.plain.starts_with("\u{e0b8}LEFT\u{e0b8}"));
    assert!(rm_line.plain.ends_with("\u{e0ba}RIGHT\u{e0ba}"));
    // Right-side leading U+E0BA is outward (fg=surface, bg=bar_bg), trailing U+E0BA is cutout (fg=bar_bg, bg=surface)
    let r_runs: Vec<_> = rm_line
        .styled_runs
        .iter()
        .filter(|r| r.widget_index == Some(2))
        .collect();
    assert_eq!(r_runs[0].fg, Some(mocha_surface));
    assert_eq!(r_runs[0].bg, Some(mocha_bg));
    assert_eq!(r_runs[2].fg, Some(mocha_bg));
    assert_eq!(r_runs[2].bg, Some(mocha_surface));

    // Literal keeps U+E0B8 on right side with inward leading cutout
    ribbon_cfg.globals.center_mode = CenterMode::Literal;
    let ribbon_lit = render_status_line(
        &ribbon_cfg,
        &ctx,
        &registry,
        &opts_on.clone().with_terminal_width(30),
    );
    assert!(ribbon_lit.lines[0].plain.ends_with("\u{e0b8}RIGHT\u{e0b8}"));
    let rl_runs: Vec<_> = ribbon_lit.lines[0]
        .styled_runs
        .iter()
        .filter(|r| r.widget_index == Some(2))
        .collect();
    assert_eq!(rl_runs[0].fg, Some(mocha_bg));
    assert_eq!(rl_runs[0].bg, Some(mocha_surface));

    // 3) Full chained Powerline bar with MergeMode, equal-bg pair, FlexSpacer, center_mode: mirror,
    //    edit_mode ghost chip, narrow-terminal truncation, and Nerd Font Off parity
    let mut merged_b = custom_text(Some("b"), "B");
    merged_b.merge = Some(MergeMode::Merge);
    let mut same1 = custom_text(Some("s1"), "S1");
    same1.bg = Some(ColorSpec::Basic(BasicColor::Blue));
    let mut same2 = custom_text(Some("s2"), "S2");
    same2.bg = Some(ColorSpec::Basic(BasicColor::Blue));
    let mut hidden_git = WidgetInstance::new(widget_ids::GIT_STATUS);
    hidden_git.hide_when = vec![HideCondition::NoVcs];

    let chained_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![
                custom_text(Some("a"), "A"),
                merged_b,
                custom_text(Some("c"), "C"),
                hidden_git,
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                same1,
                same2,
                custom_text(Some("r"), "R"),
            ],
            ..LineConfig::default()
        }],
        globals: GlobalConfig {
            default_padding: PaddingSpec::uniform(0),
            default_separator: Some(" | ".to_owned()),
            cap_join: CapJoinMode::Chained,
            start_cap: Some("\u{e0b6}".to_owned()),
            end_cap: Some("\u{e0b0}".to_owned()),
            center_mode: CenterMode::Mirror,
            color_level: ColorLevel::Truecolor,
            palette: Some(mocha),
            use_theme_bg: true,
            ..GlobalConfig::default()
        },
        ..Config::default()
    };

    // In-Use mode (Nerd Font On, width 40):
    // Left run: \u{e0b6}AB\u{e0b0}C\u{e0b0} (A+B merged on surface, C on surface_alt)
    // Right run (mirrored): \u{e0b2}S1\u{e0b3}S2\u{e0b2}R\u{e0b4} (S1==S2 Blue -> mirrored thin \u{e0b3}!)
    let chained_on = render_status_line(
        &chained_cfg,
        &ctx,
        &registry,
        &opts_on.clone().with_terminal_width(40),
    );
    let cl = &chained_on.lines[0];
    assert_eq!(cl.display_width, 40);
    assert_eq!(strip_ansi(&cl.ansi), cl.plain);
    assert!(cl.plain.starts_with("\u{e0b6}AB\u{e0b0}C\u{e0b0}"));
    assert!(cl.plain.ends_with("\u{e0b2}S1\u{e0b3}S2\u{e0b2}R\u{e0b4}"));
    let mir_thin = cl
        .styled_runs
        .iter()
        .find(|r| r.text == "\u{e0b3}")
        .expect("mirrored thin divider on equal-bg right run");
    assert_eq!(mir_thin.fg, Some(mocha_sep));
    assert_eq!(mir_thin.bg, Some(ColorSpec::Basic(BasicColor::Blue)));
    assert_eq!(mir_thin.widget_index, Some(5));

    // Right S2 -> R boundary points left (U+E0B2) with fg = R.bg (surface), bg = S2.bg (Blue)
    let s2_runs: Vec<_> = cl
        .styled_runs
        .iter()
        .filter(|r| r.widget_index == Some(6))
        .collect();
    let s2_bnd = s2_runs.last().unwrap();
    assert_eq!(s2_bnd.text, "\u{e0b2}");
    assert_eq!(s2_bnd.fg, Some(mocha_surface));
    assert_eq!(s2_bnd.bg, Some(ColorSpec::Basic(BasicColor::Blue)));

    // Verify A+B share surface and C gets surface_alt
    assert_eq!(
        cl.styled_runs.iter().find(|r| r.text == "A").unwrap().bg,
        Some(mocha_surface)
    );
    assert_eq!(
        cl.styled_runs.iter().find(|r| r.text == "B").unwrap().bg,
        Some(mocha_surface)
    );
    assert_eq!(
        cl.styled_runs.iter().find(|r| r.text == "C").unwrap().bg,
        Some(mocha_surface_alt)
    );

    // Edit mode: hidden_git becomes ghost chip breaking chained run cleanly with zero PUA in ghost
    let chained_edit = render_status_line(
        &chained_cfg,
        &ctx,
        &registry,
        &opts_on.clone().with_terminal_width(50).with_edit_mode(true),
    );
    let ce = &chained_edit.lines[0];
    assert_eq!(ce.display_width, 50);
    assert!(ce.plain.contains("\u{25cc} git"));
    assert!(ce.plain.contains("flex"));
    let mut prev_end = 0usize;
    for span in &ce.widget_spans {
        assert!(span.start_col >= prev_end);
        assert!(span.start_col < span.end_col);
        assert!(span.end_col <= ce.display_width);
        prev_end = span.end_col;
    }

    // Nerd Font Off: zero BMP PUA in plain & ansi; equal-bg S1/S2 gets "│" on Blue; monotonic hit spans
    let chained_off = render_status_line(
        &chained_cfg,
        &ctx,
        &registry,
        &RenderOptions::default()
            .with_nerd_font(false)
            .with_terminal_width(40),
    );
    let coff = &chained_off.lines[0];
    assert_eq!(coff.display_width, 40);
    assert!(
        !coff
            .plain
            .chars()
            .any(|c| matches!(c, '\u{e000}'..='\u{f8ff}')),
        "NF off emitted PUA in plain: {:?}",
        coff.plain
    );
    assert!(
        !coff
            .ansi
            .chars()
            .any(|c| matches!(c, '\u{e000}'..='\u{f8ff}')),
        "NF off emitted PUA in ansi: {:?}",
        coff.ansi
    );
    assert!(coff.plain.contains("S1│S2"));
    let mut prev_end_off = 0usize;
    for span in &coff.widget_spans {
        assert!(span.start_col >= prev_end_off);
        assert!(span.start_col < span.end_col);
        assert!(span.end_col <= coff.display_width);
        prev_end_off = span.end_col;
    }
}
