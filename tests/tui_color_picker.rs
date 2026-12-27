mod harness;

use agy_statusline::config::{BasicColor, ColorSpec, Config, ConfigStatus, NerdFontMode};
use agy_statusline::render::RenderOptions;
use agy_statusline::tui::color_picker::{ColorPickerTab, ColorPickerTarget};
use agy_statusline::tui::{GlobalColorSlot, TuiIcons, WorkbenchApp, run_headless_events};
use ratatui::style::Color;

fn open_swatch_picker_app(nerd_font: NerdFontMode) -> WorkbenchApp {
    let mut cfg = Config::default();
    cfg.globals.nerd_font = nerd_font;
    let mut app = WorkbenchApp::new(
        cfg,
        None,
        ConfigStatus::DefaultNewFile,
        RenderOptions::default(),
    );
    app.welcome.open = false;
    app.open_color_picker(
        ColorPickerTarget::Settings {
            slot: GlobalColorSlot::Fg,
            title: "Global Foreground".to_owned(),
        },
        Some(ColorSpec::Basic(BasicColor::Cyan)),
    );
    app.color_picker.set_tab(ColorPickerTab::Swatches);
    app
}

#[test]
fn color_picker_tight_caps_and_hit_rects_across_viewports_and_nerd_font_modes() {
    let nf_icons = TuiIcons::for_nerd_font(true);
    let viewports = [(160, 45), (120, 35), (80, 24), (60, 20), (40, 12)];

    for (w, h) in viewports {
        let mut app_off = open_swatch_picker_app(NerdFontMode::Off);
        let buf_off = run_headless_events(&mut app_off, w, h, &[]);
        let off_tabs = app_off.color_picker.layout_rects.tab_rects;
        let off_swatches = app_off.color_picker.layout_rects.swatch_rects.clone();
        let off_modal = app_off.color_picker.layout_rects.window_rect;
        let off_modal_text: String = (off_modal.y..off_modal.bottom())
            .map(|y| {
                (off_modal.x..off_modal.right())
                    .map(|x| buf_off[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        assert!(
            !off_modal_text.contains(nf_icons.pill_left)
                && !off_modal_text.contains(nf_icons.pill_right),
            "unexpected Nerd Font pill cap in OFF mode at {w}x{h}"
        );

        let mut app_on = open_swatch_picker_app(NerdFontMode::On);
        let buf_on = run_headless_events(&mut app_on, w, h, &[]);
        let on_tabs = app_on.color_picker.layout_rects.tab_rects;
        let on_swatches = app_on.color_picker.layout_rects.swatch_rects.clone();
        assert_eq!(on_tabs, off_tabs, "tab rect parity mismatch at {w}x{h}");
        assert_eq!(
            on_swatches, off_swatches,
            "swatch rect parity mismatch at {w}x{h}"
        );

        // Active tab (`Swatches`) has tight rounded caps; inactive tabs stay plain padded text.
        let (_, sw_tab_r) = on_tabs[0];
        assert_eq!(
            buf_on[(sw_tab_r.x, sw_tab_r.y)].symbol(),
            nf_icons.pill_left
        );
        assert_eq!(
            buf_on[(sw_tab_r.right() - 1, sw_tab_r.y)].symbol(),
            nf_icons.pill_right
        );
        for &(_, inactive_r) in &on_tabs[1..] {
            if inactive_r.width > 0 {
                assert_eq!(buf_on[(inactive_r.x, inactive_r.y)].symbol(), " ");
                assert_eq!(buf_on[(inactive_r.right() - 1, inactive_r.y)].symbol(), " ");
            }
        }

        // Every solid-fill swatch chip (active Cyan and unselected DarkGray) gets tight caps.
        assert!(
            !on_swatches.is_empty(),
            "expected swatches rendered at {w}x{h}"
        );
        let mut saw_cyan = false;
        let mut saw_darkgray = false;
        for &(_, _, chip_r) in &on_swatches {
            assert_eq!(
                buf_on[(chip_r.x, chip_r.y)].symbol(),
                nf_icons.pill_left,
                "missing left swatch cap at {w}x{h} {chip_r:?}"
            );
            assert_eq!(
                buf_on[(chip_r.right() - 1, chip_r.y)].symbol(),
                nf_icons.pill_right,
                "missing right swatch cap at {w}x{h} {chip_r:?}"
            );
            match buf_on[(chip_r.x, chip_r.y)].fg {
                Color::Cyan => saw_cyan = true,
                Color::DarkGray => saw_darkgray = true,
                _ => {}
            }
        }
        assert!(
            saw_darkgray,
            "expected unselected DarkGray swatch cap at {w}x{h}"
        );
        if h >= 20 {
            assert!(saw_cyan, "expected active Cyan swatch cap at {w}x{h}");
        }
    }
}
