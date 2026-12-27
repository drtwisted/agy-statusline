mod harness;

use std::path::PathBuf;

use agy_statusline::config::{
    BasicColor, ColorLevel, ColorSpec, Config, LineConfig, NerdFontMode, PresetApplyOptions,
    PresetApplyScope, ThemeKind, ThemePalette, TitleConfig, WidgetInstance, apply_preset,
    builtin_presets, widget_ids,
};
use agy_statusline::ingest::{
    PayloadDecodeStatus, RenderContext, StdinPayload, decode_stdin_payload,
};
use agy_statusline::render::{
    OSC8_CLOSE, RenderEngine, RenderOptions, RenderedStatusLine, RenderedTitle, display_width,
    display_width_plain, strip_ansi,
};
use agy_statusline::widgets::{MOCK_NOW_EPOCH_MS, MockScenario, WidgetCategory};
use serde_json::json;

fn deterministic_options() -> RenderOptions {
    RenderOptions::default()
        .with_color_level(ColorLevel::Truecolor)
        .with_home_dir("/Users/dev")
}

fn snapshot_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots/render_engine")
        .join(name)
}

fn escape_visible_ansi(input: &str) -> String {
    input.replace('\x1b', "<ESC>")
}

fn format_render_snapshot(status: &RenderedStatusLine, title: &RenderedTitle) -> String {
    format!(
        "[plain]\n{}\n\n[ansi]\n{}\n\n[title]\n{}\n",
        status.to_plain_string(),
        escape_visible_ansi(&status.to_ansi_string()),
        title.text
    )
}

fn assert_status_invariants(
    label: &str,
    config: &Config,
    rendered: &RenderedStatusLine,
    expected_max_width: Option<usize>,
) {
    assert_eq!(
        rendered.lines.len(),
        config.lines.len(),
        "{label}: rendered line count must match config.lines"
    );

    if let Some(max_w) = expected_max_width {
        harness::assert_lines_fit_width(&rendered.to_ansi_string(), max_w)
            .unwrap_or_else(|err| panic!("{label}: harness width check failed: {err}"));
    }

    for (line_idx, line) in rendered.lines.iter().enumerate() {
        assert_eq!(line.line_index, line_idx, "{label}: line_index mismatch");
        assert_eq!(
            strip_ansi(&line.ansi),
            line.plain,
            "{label}: strip_ansi(&ansi) must equal plain on line {line_idx}"
        );
        assert_eq!(
            display_width(&line.ansi),
            line.display_width,
            "{label}: display_width(&ansi) mismatch on line {line_idx}"
        );
        assert_eq!(
            display_width_plain(&line.plain),
            line.display_width,
            "{label}: display_width_plain(&plain) mismatch on line {line_idx}"
        );

        if let Some(max_w) = expected_max_width {
            assert!(
                line.display_width <= max_w,
                "{label}: line {line_idx} exceeded max width ({} > {max_w}): {:?}",
                line.display_width,
                line.plain
            );
        }

        // Verify monotonic contiguous StyledRuns tiling [0, line.display_width).
        let mut cursor = 0usize;
        for (run_idx, run) in line.styled_runs.iter().enumerate() {
            assert!(
                !run.text.is_empty(),
                "{label}: empty styled_run at ({line_idx}, {run_idx})"
            );
            assert_eq!(
                run.start_col, cursor,
                "{label}: non-contiguous styled_run at ({line_idx}, {run_idx})"
            );
            assert_eq!(
                run.width(),
                display_width_plain(&run.text),
                "{label}: styled_run width mismatch at ({line_idx}, {run_idx})"
            );
            cursor = run.end_col;
        }
        assert_eq!(
            cursor, line.display_width,
            "{label}: styled_runs did not tile [0, display_width) on line {line_idx}"
        );

        // Verify WidgetHitSpan validity and ordering.
        let mut prev_span_end = 0usize;
        for span in &line.widget_spans {
            assert_eq!(span.line_index, line_idx);
            let inst = config
                .lines
                .get(line_idx)
                .and_then(|cfg_line| cfg_line.widgets.get(span.widget_index))
                .unwrap_or_else(|| {
                    panic!(
                        "{label}: hit span references missing widget ({line_idx}, {})",
                        span.widget_index
                    )
                });
            assert_eq!(
                span.widget_type, inst.widget_type,
                "{label}: widget_type mismatch"
            );
            assert_eq!(span.widget_id, inst.id, "{label}: widget_id mismatch");
            assert!(
                span.start_col < span.end_col && span.end_col <= line.display_width,
                "{label}: invalid hit span bounds {:?} on line {line_idx} (width {})",
                span,
                line.display_width
            );
            assert!(
                span.start_col >= prev_span_end,
                "{label}: overlapping or out-of-order hit spans on line {line_idx}"
            );
            prev_span_end = span.end_col;
        }

        // Verify column-by-column hit_test across [0, line.display_width) and out-of-bounds.
        for col in 0..line.display_width {
            let expected = line
                .widget_spans
                .iter()
                .find(|span| col >= span.start_col && col < span.end_col);
            let actual = rendered.hit_test(line_idx, col);
            assert_eq!(
                actual, expected,
                "{label}: hit_test({line_idx}, {col}) mismatch"
            );

            let covering_run = line
                .styled_runs
                .iter()
                .find(|run| col >= run.start_col && col < run.end_col);
            if let Some(run) = covering_run {
                assert_eq!(
                    run.widget_index,
                    expected.map(|s| s.widget_index),
                    "{label}: run widget_index disagrees with hit_test at ({line_idx}, {col})"
                );
            }
        }

        assert!(
            rendered.hit_test(line_idx, line.display_width).is_none(),
            "{label}: hit_test at display_width must be None"
        );
        assert!(
            rendered
                .hit_test(line_idx, line.display_width + 5)
                .is_none(),
            "{label}: hit_test past display_width must be None"
        );
    }

    assert!(
        rendered.hit_test(rendered.lines.len(), 0).is_none(),
        "{label}: hit_test on out-of-bounds line_index must be None"
    );
}

fn assert_title_invariants(label: &str, config: &Config, title: &RenderedTitle) {
    harness::assert_plain_text_title(&title.text)
        .unwrap_or_else(|err| panic!("{label}: title purity failed: {err}"));
    assert_eq!(
        title.display_width,
        display_width_plain(&title.text),
        "{label}: title display_width mismatch"
    );
    if let Some(max_len) = config.title.max_length {
        assert!(
            title.display_width <= max_len,
            "{label}: title exceeded max_length ({} > {max_len}): {:?}",
            title.display_width,
            title.text
        );
    }
}

#[test]
fn matrix_all_presets_across_all_mock_scenarios_and_widths() {
    let engine = RenderEngine::with_builtins();
    let presets = builtin_presets();
    assert_eq!(presets.len(), 31);

    let widths = [Some(40usize), Some(80), Some(160), None];
    let base = Config::default();

    for preset in &presets {
        let config = apply_preset(
            &base,
            preset,
            PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: true,
            },
        )
        .config;

        for &scenario in MockScenario::ALL {
            for width in widths {
                let mut ctx = scenario.build_context();
                let mut opts = deterministic_options();
                match width {
                    Some(w) => {
                        opts = opts.with_terminal_width(w);
                    }
                    None => {
                        // Clear payload terminal_width so unbounded mode is genuinely exercised.
                        ctx.payload.terminal_width = None;
                    }
                }

                let label = format!(
                    "preset={} scenario={} width={width:?}",
                    preset.id,
                    scenario.id()
                );
                let rendered = engine.render_status_line(&config, &ctx, &opts);
                assert_status_invariants(&label, &config, &rendered, width);

                let title = engine.render_title(&config, &ctx, &opts);
                assert_title_invariants(&label, &config, &title);
            }
        }
    }
}

#[test]
fn matrix_all_presets_across_all_payload_fixtures() {
    let engine = RenderEngine::with_builtins();
    let presets = builtin_presets();
    assert_eq!(presets.len(), 31);
    let fixtures = harness::all_payload_fixture_names();
    assert_eq!(fixtures.len(), 12);

    let base = Config::default();

    for preset in &presets {
        let config = apply_preset(
            &base,
            preset,
            PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: true,
            },
        )
        .config;

        for &fixture_name in fixtures {
            let bytes = harness::read_payload_fixture(fixture_name);
            let ctx =
                RenderContext::from_decode_result(decode_stdin_payload(&bytes), MOCK_NOW_EPOCH_MS);

            // Native fixture width (bounded if payload specifies terminal_width, else unbounded)
            let native_opts = deterministic_options();
            let native_width = native_opts.resolve_terminal_width(&ctx);
            let native_label = format!(
                "preset={} fixture={fixture_name} native={native_width:?}",
                preset.id
            );
            let native_status = engine.render_status_line(&config, &ctx, &native_opts);
            assert_status_invariants(&native_label, &config, &native_status, native_width);
            let native_title = engine.render_title(&config, &ctx, &native_opts);
            assert_title_invariants(&native_label, &config, &native_title);

            // Explicit narrow, standard, and wide overrides
            for w in [40usize, 80, 160] {
                let opts = deterministic_options().with_terminal_width(w);
                let label = format!("preset={} fixture={fixture_name} width={w}", preset.id);
                let status = engine.render_status_line(&config, &ctx, &opts);
                assert_status_invariants(&label, &config, &status, Some(w));
            }
        }
    }
}

#[test]
fn osc8_hyperlinks_emit_in_status_line_with_zero_width_and_degrade_cleanly_in_title() {
    let engine = RenderEngine::with_builtins();
    let ctx = MockScenario::Working.build_context();

    let mut link_inst = WidgetInstance::new(widget_ids::LINK);
    link_inst.id = Some("repo_link".to_owned());
    link_inst.options.insert(
        "url".to_owned(),
        json!("https://github.com/drtwisted/agy-statusline"),
    );
    link_inst
        .options
        .insert("label".to_owned(), json!("Repository"));

    let mut remote_inst = WidgetInstance::new(widget_ids::GIT_REMOTE);
    remote_inst.id = Some("remote".to_owned());

    let mut title_link = WidgetInstance::new(widget_ids::LINK);
    title_link.options.insert(
        "url".to_owned(),
        json!("https://github.com/drtwisted/agy-statusline"),
    );
    title_link
        .options
        .insert("label".to_owned(), json!("Repository"));

    let config = Config {
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                link_inst,
                remote_inst,
            ],
            ..LineConfig::default()
        }],
        title: TitleConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                title_link,
                WidgetInstance::new(widget_ids::GIT_REMOTE),
            ],
            separator: Some(" - ".to_owned()),
            max_length: Some(80),
            ..TitleConfig::default()
        },
        ..Config::default()
    };

    let opts = deterministic_options().with_terminal_width(120);
    let status = engine.render_status_line(&config, &ctx, &opts);
    assert_status_invariants("osc8_status", &config, &status, Some(120));

    let line = &status.lines[0];
    assert!(
        line.ansi
            .contains("\x1b]8;;https://github.com/drtwisted/agy-statusline\x1b\\"),
        "expected OSC 8 open sequence in ANSI output: {:?}",
        line.ansi
    );
    assert!(
        line.ansi.contains(OSC8_CLOSE),
        "expected OSC 8 close sequence in ANSI output: {:?}",
        line.ansi
    );
    assert!(!line.plain.contains("https://"));
    assert!(!line.plain.contains('\x1b'));
    assert!(line.plain.contains("Repository"));

    let link_span = line
        .widget_spans
        .iter()
        .find(|s| s.widget_id.as_deref() == Some("repo_link"))
        .expect("repo_link hit span must exist");
    for col in link_span.start_col..link_span.end_col {
        assert_eq!(
            status.hit_test(0, col).and_then(|s| s.widget_id.as_deref()),
            Some("repo_link")
        );
    }

    let title = engine.render_title(&config, &ctx, &opts);
    assert_title_invariants("osc8_title", &config, &title);
    assert!(title.text.contains("Repository"));
    assert!(!title.text.contains("https://"));
    assert!(!title.text.contains('\x1b'));
}

#[test]
fn golden_snapshots_for_all_builtin_presets_on_working_scenario() {
    const LEGACY_SNAPSHOT_IDS: &[&str] = &[
        "default",
        "minimal",
        "compact",
        "detailed",
        "high-contrast",
        "nerd-font",
    ];
    let engine = RenderEngine::with_builtins();
    let ctx = MockScenario::Working.build_context();
    let opts = deterministic_options().with_terminal_width(100);
    let base = Config::default();

    let legacy_presets: Vec<_> = builtin_presets()
        .into_iter()
        .filter(|preset| LEGACY_SNAPSHOT_IDS.contains(&preset.id.as_str()))
        .collect();
    assert_eq!(legacy_presets.len(), LEGACY_SNAPSHOT_IDS.len());

    for preset in legacy_presets {
        let config = apply_preset(
            &base,
            &preset,
            PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: true,
            },
        )
        .config;

        let status = engine.render_status_line(&config, &ctx, &opts);
        let title = engine.render_title(&config, &ctx, &opts);
        assert_status_invariants(&format!("snap_{}", preset.id), &config, &status, Some(100));
        assert_title_invariants(&format!("snap_title_{}", preset.id), &config, &title);

        let snap = format_render_snapshot(&status, &title);
        harness::assert_golden(
            snapshot_path(&format!("preset_{}_working_100.snap", preset.id)),
            &snap,
        );
    }
}

#[test]
fn golden_snapshots_for_wave3_curated_themes_on_working_scenario() {
    let engine = RenderEngine::with_builtins();
    let presets = builtin_presets();
    let ctx = MockScenario::Working.build_context();
    let base = Config::default();

    let default_preset = presets
        .iter()
        .find(|p| p.id == "default")
        .expect("default preset");
    let default_cfg = apply_preset(
        &base,
        default_preset,
        PresetApplyOptions {
            scope: PresetApplyScope::LayoutAndVisual,
            include_title: true,
        },
    )
    .config;

    let cases = [
        (
            "powerline",
            ColorLevel::Truecolor,
            false,
            "preset_powerline_working_100.snap",
        ),
        (
            "kanagawa-wave",
            ColorLevel::Truecolor,
            false,
            "preset_kanagawa-wave_working_100.snap",
        ),
        (
            "kanagawa-lotus",
            ColorLevel::Truecolor,
            true,
            "preset_kanagawa-lotus_working_100.snap",
        ),
        (
            "catppuccin-latte",
            ColorLevel::Truecolor,
            false,
            "preset_catppuccin-latte_working_100.snap",
        ),
        (
            "gruvbox-light",
            ColorLevel::Truecolor,
            true,
            "preset_gruvbox-light_working_100.snap",
        ),
        (
            "kanagawa-powerline",
            ColorLevel::Truecolor,
            false,
            "preset_kanagawa-powerline_working_100.snap",
        ),
        (
            "kanagawa-powerline",
            ColorLevel::Ansi256,
            false,
            "preset_kanagawa-powerline_working_100_ansi256.snap",
        ),
        (
            "kanagawa-powerline",
            ColorLevel::Basic16,
            false,
            "preset_kanagawa-powerline_working_100_basic16.snap",
        ),
        (
            "tokyo-night-detailed",
            ColorLevel::Truecolor,
            false,
            "preset_tokyo-night-detailed_working_100.snap",
        ),
        (
            "catppuccin-compact",
            ColorLevel::Truecolor,
            false,
            "preset_catppuccin-compact_working_100.snap",
        ),
    ];

    for (preset_id, color_level, use_theme_bg, snap_file) in cases {
        let preset = presets
            .iter()
            .find(|p| p.id == preset_id)
            .unwrap_or_else(|| panic!("missing built-in preset {preset_id}"));

        let apply_target = match preset.kind {
            ThemeKind::Color => &default_cfg,
            ThemeKind::Layout | ThemeKind::Compound => &base,
        };
        let mut config = apply_preset(
            apply_target,
            preset,
            PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: true,
            },
        )
        .config;
        config.globals.use_theme_bg = use_theme_bg;

        let opts = deterministic_options()
            .with_color_level(color_level)
            .with_terminal_width(100);
        let status = engine.render_status_line(&config, &ctx, &opts);
        let title = engine.render_title(&config, &ctx, &opts);

        assert_status_invariants(&format!("wave3_{snap_file}"), &config, &status, Some(100));
        assert_title_invariants(&format!("wave3_title_{snap_file}"), &config, &title);

        let snap = format_render_snapshot(&status, &title);
        harness::assert_golden(snapshot_path(snap_file), &snap);
    }
}

#[test]
fn golden_snapshots_for_wave3_pilled_themes_on_working_scenario() {
    let engine = RenderEngine::with_builtins();
    let presets = builtin_presets();
    let ctx = MockScenario::Working.build_context();
    let base = Config::default();

    let cases = [
        ("pilled", NerdFontMode::On, "preset_pilled_working_160.snap"),
        (
            "pilled",
            NerdFontMode::Off,
            "preset_pilled_working_160_nfoff.snap",
        ),
        (
            "catppuccin-pilled",
            NerdFontMode::On,
            "preset_catppuccin-pilled_working_160.snap",
        ),
        (
            "catppuccin-pilled",
            NerdFontMode::Off,
            "preset_catppuccin-pilled_working_160_nfoff.snap",
        ),
        (
            "tokyo-night-pilled",
            NerdFontMode::On,
            "preset_tokyo-night-pilled_working_160.snap",
        ),
        (
            "tokyo-night-pilled",
            NerdFontMode::Off,
            "preset_tokyo-night-pilled_working_160_nfoff.snap",
        ),
        (
            "kanagawa-pilled",
            NerdFontMode::On,
            "preset_kanagawa-pilled_working_160.snap",
        ),
        (
            "kanagawa-pilled",
            NerdFontMode::Off,
            "preset_kanagawa-pilled_working_160_nfoff.snap",
        ),
        (
            "center-pilled",
            NerdFontMode::On,
            "preset_center-pilled_working_160.snap",
        ),
        (
            "center-pilled",
            NerdFontMode::Off,
            "preset_center-pilled_working_160_nfoff.snap",
        ),
    ];

    for (preset_id, nf_mode, snap_file) in cases {
        let preset = presets
            .iter()
            .find(|p| p.id == preset_id)
            .unwrap_or_else(|| panic!("missing built-in preset {preset_id}"));

        let mut config = apply_preset(
            &base,
            preset,
            PresetApplyOptions {
                scope: PresetApplyScope::LayoutAndVisual,
                include_title: true,
            },
        )
        .config;
        config.globals.nerd_font = nf_mode;

        let opts = deterministic_options()
            .with_color_level(ColorLevel::Truecolor)
            .with_terminal_width(160);
        let status = engine.render_status_line(&config, &ctx, &opts);
        let title = engine.render_title(&config, &ctx, &opts);

        assert_status_invariants(&format!("pilled_{snap_file}"), &config, &status, Some(160));
        assert_title_invariants(&format!("pilled_title_{snap_file}"), &config, &title);

        let plain = status.to_plain_string();
        if nf_mode == NerdFontMode::Off {
            assert!(
                !plain.chars().any(|c| matches!(c, '\u{e000}'..='\u{f8ff}')),
                "Nerd Font Off snapshot '{snap_file}' emitted PUA: {plain:?}"
            );
        } else if preset_id == "center-pilled" {
            assert!(plain.contains('\u{e0b6}') && plain.contains('\u{e0b0}'));
            assert!(plain.contains('\u{e0b2}') && plain.contains('\u{e0b4}'));
        } else {
            assert!(plain.contains('\u{e0b6}') && plain.contains('\u{e0b4}'));
        }

        let snap = format_render_snapshot(&status, &title);
        harness::assert_golden(snapshot_path(snap_file), &snap);
    }
}

#[test]
fn golden_snapshots_for_narrow_40_wide_160_and_osc8_hyperlink() {
    let engine = RenderEngine::with_builtins();
    let presets = builtin_presets();
    let base = Config::default();

    let default_cfg = apply_preset(
        &base,
        presets
            .iter()
            .find(|p| p.id == "default")
            .expect("default preset"),
        PresetApplyOptions {
            scope: PresetApplyScope::LayoutAndVisual,
            include_title: true,
        },
    )
    .config;
    let compact_cfg = apply_preset(
        &base,
        presets
            .iter()
            .find(|p| p.id == "compact")
            .expect("compact preset"),
        PresetApplyOptions {
            scope: PresetApplyScope::LayoutAndVisual,
            include_title: true,
        },
    )
    .config;

    for (fixture_name, stem, expected_w) in [
        ("narrow_terminal_40.json", "narrow_40", 40usize),
        ("wide_terminal_160.json", "wide_160", 160usize),
    ] {
        let bytes = harness::read_payload_fixture(fixture_name);
        let ctx =
            RenderContext::from_decode_result(decode_stdin_payload(&bytes), MOCK_NOW_EPOCH_MS);
        let opts = deterministic_options();
        assert_eq!(opts.resolve_terminal_width(&ctx), Some(expected_w));

        for (preset_id, cfg) in [("default", &default_cfg), ("compact", &compact_cfg)] {
            let status = engine.render_status_line(cfg, &ctx, &opts);
            let title = engine.render_title(cfg, &ctx, &opts);
            assert_status_invariants(
                &format!("{stem}_{preset_id}"),
                cfg,
                &status,
                Some(expected_w),
            );
            assert_title_invariants(&format!("{stem}_{preset_id}_title"), cfg, &title);

            let snap = format_render_snapshot(&status, &title);
            harness::assert_golden(
                snapshot_path(&format!("fixture_{stem}_{preset_id}.snap")),
                &snap,
            );
        }
    }

    // OSC 8 hyperlink snapshot
    let ctx = MockScenario::Working.build_context();
    let mut link_inst = WidgetInstance::new(widget_ids::LINK);
    link_inst.options.insert(
        "url".to_owned(),
        json!("https://github.com/drtwisted/agy-statusline"),
    );
    link_inst.options.insert("label".to_owned(), json!("Repo"));

    let mut title_link = WidgetInstance::new(widget_ids::LINK);
    title_link.options.insert(
        "url".to_owned(),
        json!("https://github.com/drtwisted/agy-statusline"),
    );
    title_link.options.insert("label".to_owned(), json!("Repo"));

    let osc_cfg = Config {
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                link_inst,
                WidgetInstance::new(widget_ids::GIT_REMOTE),
            ],
            ..LineConfig::default()
        }],
        title: TitleConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                title_link,
                WidgetInstance::new(widget_ids::GIT_REMOTE),
            ],
            separator: Some(" - ".to_owned()),
            max_length: Some(80),
            ..TitleConfig::default()
        },
        ..Config::default()
    };
    let opts = deterministic_options().with_terminal_width(100);
    let status = engine.render_status_line(&osc_cfg, &ctx, &opts);
    let title = engine.render_title(&osc_cfg, &ctx, &opts);
    assert_status_invariants("osc8_snap", &osc_cfg, &status, Some(100));
    assert_title_invariants("osc8_snap_title", &osc_cfg, &title);

    harness::assert_golden(
        snapshot_path("osc8_hyperlink_working.snap"),
        &format_render_snapshot(&status, &title),
    );
}

#[test]
fn render_engine_applies_palette_cascade_with_theme_bg_toggle_and_preserves_none_baseline() {
    let engine = RenderEngine::with_builtins();
    let opts = deterministic_options().with_terminal_width(100);

    let mut cwd_override = WidgetInstance::new(widget_ids::CWD);
    cwd_override.fg = Some(ColorSpec::Basic(BasicColor::BrightYellow));

    let base_config = Config {
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::MODEL),
                cwd_override,
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                WidgetInstance::new(widget_ids::TERMINAL_WIDTH),
            ],
            ..LineConfig::default()
        }],
        ..Config::default()
    };

    let ctx = RenderContext::new(
        StdinPayload {
            agent_state: Some("ERROR".to_owned()),
            cwd: Some("/Users/dev/project".to_owned()),
            terminal_width: Some(100),
            model: Some(agy_statusline::ingest::ModelPayload {
                display_name: Some("Opus".to_owned()),
                effort: Some("high".to_owned()),
                ..Default::default()
            }),
            ..StdinPayload::default()
        },
        PayloadDecodeStatus::Valid,
        MOCK_NOW_EPOCH_MS,
    );

    // 1. Baseline with palette = None matches un-themed rendering identically
    let baseline_a = engine.render_status_line(&base_config, &ctx, &opts);
    assert_status_invariants("palette_none", &base_config, &baseline_a, Some(100));
    assert!(
        baseline_a.lines[0]
            .styled_runs
            .iter()
            .all(|r| r.bg.is_none())
    );

    // 2. Active ThemePalette with use_theme_bg = false keeps backgrounds transparent
    let mut palette = ThemePalette {
        fg: Some(ColorSpec::Basic(BasicColor::White)),
        bg: Some(ColorSpec::Basic(BasicColor::Black)),
        muted: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
        separator: Some(ColorSpec::Basic(BasicColor::Blue)),
        critical: Some(ColorSpec::Basic(BasicColor::Red)),
        ..ThemePalette::default()
    };
    palette.categories.insert(
        WidgetCategory::ModelContext.id().to_owned(),
        ColorSpec::Basic(BasicColor::Cyan),
    );
    palette.widgets.insert(
        widget_ids::TERMINAL_WIDTH.to_owned(),
        ColorSpec::Basic(BasicColor::Green),
    );

    let mut themed_transparent = base_config.clone();
    themed_transparent.globals.palette = Some(palette);
    themed_transparent.globals.use_theme_bg = false;

    let trans_out = engine.render_status_line(&themed_transparent, &ctx, &opts);
    assert_status_invariants(
        "palette_transparent",
        &themed_transparent,
        &trans_out,
        Some(100),
    );
    assert!(
        trans_out.lines[0]
            .styled_runs
            .iter()
            .all(|r| r.bg.is_none())
    );

    let err_run = trans_out.lines[0]
        .styled_runs
        .iter()
        .find(|r| r.text == "ERROR")
        .expect("ERROR run");
    assert_eq!(err_run.fg, Some(ColorSpec::Basic(BasicColor::Red)));

    let model_run = trans_out.lines[0]
        .styled_runs
        .iter()
        .find(|r| r.text == "Opus")
        .expect("Opus run");
    assert_eq!(model_run.fg, Some(ColorSpec::Basic(BasicColor::Cyan)));

    let effort_run = trans_out.lines[0]
        .styled_runs
        .iter()
        .find(|r| r.text == "high")
        .expect("high effort run");
    assert_eq!(
        effort_run.fg,
        Some(ColorSpec::Basic(BasicColor::BrightBlack))
    );

    let cwd_run = trans_out.lines[0]
        .styled_runs
        .iter()
        .find(|r| r.text == "~/project")
        .expect("cwd run");
    assert_eq!(cwd_run.fg, Some(ColorSpec::Basic(BasicColor::BrightYellow)));

    let term_w_run = trans_out.lines[0]
        .styled_runs
        .iter()
        .find(|r| r.text.contains("100"))
        .expect("terminal_width run");
    assert_eq!(term_w_run.fg, Some(ColorSpec::Basic(BasicColor::Green)));

    // 3. use_theme_bg = true fills widget spans, padding, and separators with palette.bg
    // while leaving FlexSpacer gaps transparent (ResolvedStyle::NONE)
    let mut themed_bg = themed_transparent;
    themed_bg.globals.use_theme_bg = true;
    let bg_out = engine.render_status_line(&themed_bg, &ctx, &opts);
    assert_status_invariants("palette_theme_bg", &themed_bg, &bg_out, Some(100));

    let line = &bg_out.lines[0];
    assert!(line.ansi.contains(";40m") || line.ansi.contains("[40m"));
    for run in &line.styled_runs {
        if run.widget_index.is_some() || run.text == " | " {
            assert_eq!(
                run.bg,
                Some(ColorSpec::Basic(BasicColor::Black)),
                "expected theme bg on run {:?}",
                run.text
            );
        } else {
            // FlexSpacer gap stays unstyled (ResolvedStyle::NONE)
            assert_eq!(run.bg, None);
        }
    }
}

#[test]
fn render_engine_nerd_font_modes_suppression_and_title_pua_safeguard() {
    let engine = RenderEngine::with_builtins();
    let ctx = MockScenario::Working.build_context();

    let mut suppressed_cwd = WidgetInstance::new(widget_ids::CWD);
    suppressed_cwd.options.insert("icon".to_owned(), json!(""));

    let make_cfg = |mode: NerdFontMode, suppress_cwd: bool| Config {
        globals: agy_statusline::config::GlobalConfig {
            nerd_font: mode,
            ..Default::default()
        },
        lines: vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::MODEL),
                if suppress_cwd {
                    suppressed_cwd.clone()
                } else {
                    WidgetInstance::new(widget_ids::CWD)
                },
                WidgetInstance::new(widget_ids::GIT_STATUS),
            ],
            ..LineConfig::default()
        }],
        title: TitleConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE),
                WidgetInstance::new(widget_ids::CWD),
                WidgetInstance::new(widget_ids::GIT_STATUS),
            ],
            separator: Some(" - ".to_owned()),
            max_length: None,
            ..TitleConfig::default()
        },
        ..Config::default()
    };

    let has_bmp_pua = |s: &str| s.chars().any(|c| ('\u{E000}'..='\u{F8FF}').contains(&c));

    let base_opts = || deterministic_options().with_terminal_width(200);

    // 1. Auto + default options (detected = None) -> false, zero PUA glyphs.
    let auto_cfg = make_cfg(NerdFontMode::Auto, false);
    let default_status = engine.render_status_line(&auto_cfg, &ctx, &base_opts());
    assert!(!has_bmp_pua(&default_status.to_plain_string()));
    assert!(default_status.to_plain_string().contains("> WORKING"));

    // 2. Auto + detected = true -> status line gets BMP icons + agent indicator dedup; title stays PUA-free.
    let detected_opts = base_opts().with_nerd_font_detected(true);
    let detected_status = engine.render_status_line(&auto_cfg, &ctx, &detected_opts);
    let detected_plain = detected_status.to_plain_string();
    assert!(detected_plain.contains("\u{f135} WORKING"));
    assert!(!detected_plain.contains("> WORKING"));
    assert!(detected_plain.contains("\u{f2db}"));
    assert!(detected_plain.contains("\u{f07b}"));
    assert!(detected_plain.contains("\u{e0a0}"));
    assert_status_invariants("nf_detected", &auto_cfg, &detected_status, Some(200));

    let detected_title = engine.render_title(&auto_cfg, &ctx, &detected_opts);
    assert!(!has_bmp_pua(&detected_title.text));
    assert!(detected_title.text.contains("> WORKING"));

    // 3. NerdFontMode::On + nerd_font_override=Some(true) -> title still emits zero PUA glyphs.
    let on_cfg = make_cfg(NerdFontMode::On, false);
    let force_on_opts = base_opts().with_nerd_font(true);
    let on_status = engine.render_status_line(&on_cfg, &ctx, &base_opts());
    assert!(on_status.to_plain_string().contains("\u{f135} WORKING"));
    let on_title = engine.render_title(&on_cfg, &ctx, &force_on_opts);
    assert!(!has_bmp_pua(&on_title.text));
    assert!(on_title.text.contains("> WORKING"));

    // 4. nerd_font_override=Some(false) overrides NerdFontMode::On.
    let force_off_opts = base_opts().with_nerd_font(false);
    let forced_off_status = engine.render_status_line(&on_cfg, &ctx, &force_off_opts);
    assert!(!has_bmp_pua(&forced_off_status.to_plain_string()));
    assert!(forced_off_status.to_plain_string().contains("> WORKING"));

    // 5. Explicit options.icon="" suppresses cwd icon while other widgets keep Nerd Font icons.
    let suppressed_cfg = make_cfg(NerdFontMode::On, true);
    let suppressed_status = engine.render_status_line(&suppressed_cfg, &ctx, &base_opts());
    let suppressed_plain = suppressed_status.to_plain_string();
    assert!(suppressed_plain.contains("\u{f135} WORKING"));
    assert!(!suppressed_plain.contains('\u{f07b}'));
}
