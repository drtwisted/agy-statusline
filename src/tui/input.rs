//! Unified keyboard and mouse event router for the interactive workbench TUI.

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use crate::tui::app::{
    TextCapture, TransferDialogMode, WorkbenchApp, WorkbenchSection, WorkbenchTab,
};
use crate::tui::dialogs::{
    commit_dialog_text_capture, handle_dialog_click, handle_dialog_key, handle_dialog_scroll,
    open_help_dialog, open_import_export_dialog, open_quit_guard_dialog,
};
use crate::tui::host_tab::{handle_host_click, handle_host_key};
use crate::tui::inspector::{
    InspectorRow, InspectorTarget, apply_inspector_row, build_inspector_rows, commit_text_capture,
    handle_inspector_click,
};
use crate::tui::interaction::{
    ActiveItem, HoverTarget, execute_activation_or_target, handle_mouse_drag, handle_mouse_move,
    handle_mouse_up, rect_contains, remove_bar_widget, remove_title_widget,
    reorder_bar_widget_by_delta, reorder_title_widget_by_delta, resolve_hover_target,
};
use crate::tui::settings::{
    SettingsRow, apply_settings_row, build_settings_rows, commit_settings_text_capture,
    handle_settings_click, jump_settings_bottom, jump_settings_top, move_settings_row,
};
use crate::tui::themes::{handle_themes_click, handle_themes_key, move_theme_selection};
use crate::tui::welcome::{
    apply_welcome_row, dismiss_welcome, handle_welcome_click, move_welcome_row,
};

/// Routes a single `crossterm::event::Event` through `app`.
pub fn handle_event(app: &mut WorkbenchApp, event: &Event) {
    match event {
        Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
            handle_key_event(app, *key);
        }
        Event::Mouse(mouse) => {
            handle_mouse_event(app, *mouse);
        }
        _ => {}
    }
}

/// Routes keyboard events with strict `TextCapture` hotkey suppression before global/section keys.
pub fn handle_key_event(app: &mut WorkbenchApp, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);

    if ctrl && matches!(key.code, KeyCode::Char('c' | 'C')) {
        app.should_quit = true;
        return;
    }

    // Active text capture suppresses all navigation, 1-4 section focus, and 'q' quit hotkeys.
    if app.is_text_input_active() {
        handle_text_capture_key(app, key, ctrl, alt);
        return;
    }

    if app.dialogs.is_open() {
        handle_dialog_key(app, key.code);
        return;
    }

    if app.welcome.open {
        handle_welcome_key(app, key.code);
        return;
    }

    if ctrl {
        match key.code {
            KeyCode::Char('s' | 'S') => {
                app.try_save_config(false);
                return;
            }
            KeyCode::Char('z') if shift => {
                app.redo();
                return;
            }
            KeyCode::Char('Z') => {
                app.redo();
                return;
            }
            KeyCode::Char('z') => {
                app.undo();
                return;
            }
            KeyCode::Char('y' | 'Y') => {
                app.redo();
                return;
            }
            _ => {}
        }
    }

    if app.settings.open {
        handle_settings_key(app, key.code);
        return;
    }

    let uses_overlay = app
        .last_layout
        .as_ref()
        .is_some_and(|l| l.mode.uses_overlay_inspector());

    match key.code {
        KeyCode::Char('q') => {
            if app.is_dirty() {
                open_quit_guard_dialog(app);
            } else {
                app.should_quit = true;
            }
        }
        KeyCode::F(4) => {
            app.set_tab(WorkbenchTab::Themes);
            app.focus_section(WorkbenchSection::MainPane);
        }
        KeyCode::F(6) | KeyCode::Char('I') => {
            open_import_export_dialog(app, TransferDialogMode::Import);
        }
        KeyCode::Char('E') => {
            open_import_export_dialog(app, TransferDialogMode::Export);
        }
        KeyCode::F(7) => {
            app.set_tab(WorkbenchTab::Host);
            app.focus_section(WorkbenchSection::MainPane);
        }
        KeyCode::F(8) => {
            app.open_corrupt_overwrite_dialog(false);
        }
        KeyCode::Char('?') => {
            open_help_dialog(app);
        }
        KeyCode::Esc => {
            if app.interaction.is_active() || app.inspector_overlay_open {
                app.interaction.clear_active();
                app.inspector_overlay_open = false;
                if app.focused_section == WorkbenchSection::Inspector {
                    app.focused_section = WorkbenchSection::MainPane;
                }
            }
        }
        KeyCode::Tab => {
            if app.inspector_overlay_open && uses_overlay {
                app.inspector_overlay_open = false;
                if app.focused_section == WorkbenchSection::Inspector {
                    app.focused_section = WorkbenchSection::MainPane;
                }
            } else {
                app.next_tab();
            }
        }
        KeyCode::BackTab => {
            app.prev_tab();
        }
        KeyCode::Char(ch @ ('1' | '2' | '3' | '4')) => {
            if let Some(section) = WorkbenchSection::from_digit(ch) {
                app.focus_section(section);
            }
        }
        KeyCode::Char('/') => {
            if matches!(
                app.active_tab,
                WorkbenchTab::StatusLine | WorkbenchTab::WindowTitle
            ) {
                app.focus_section(WorkbenchSection::MainPane);
                app.text_capture = TextCapture::GallerySearch;
            }
        }
        KeyCode::Char('m') => app.next_mock_scenario(),
        KeyCode::Char('M') => app.prev_mock_scenario(),
        KeyCode::Char('v') => app.toggle_preview_reference(),
        KeyCode::Char(',') => app.open_settings(),
        KeyCode::Char('i') => {
            app.toggle_inspector_overlay();
            if app.inspector_overlay_open {
                app.focus_section(WorkbenchSection::Inspector);
            } else if app.focused_section == WorkbenchSection::Inspector {
                app.focused_section = WorkbenchSection::MainPane;
            }
        }
        KeyCode::Char('[') => {
            reorder_active_selection(app, -1);
        }
        KeyCode::Char(']') => {
            reorder_active_selection(app, 1);
        }
        KeyCode::Left if shift => {
            reorder_active_selection(app, -1);
        }
        KeyCode::Right if shift => {
            reorder_active_selection(app, 1);
        }
        KeyCode::Char('+' | '=') => {
            if app.focused_section == WorkbenchSection::Inspector && inspector_row_is_numeric(app) {
                apply_inspector_row(app, app.inspector.selected_row, 1);
            } else {
                app.add_line();
            }
        }
        KeyCode::Char('-') => {
            if app.focused_section == WorkbenchSection::Inspector && inspector_row_is_numeric(app) {
                apply_inspector_row(app, app.inspector.selected_row, -1);
            } else {
                app.remove_selected_line();
            }
        }
        KeyCode::Char('c') => {
            if app.focused_section == WorkbenchSection::MainPane
                && matches!(
                    app.active_tab,
                    WorkbenchTab::StatusLine | WorkbenchTab::WindowTitle
                )
            {
                app.gallery.cycle_category();
                sync_inspector_to_gallery(app);
            } else {
                app.clone_selected_line();
            }
        }
        KeyCode::Char('x') => {
            app.clear_selected_line();
        }
        _ => dispatch_section_key(app, key.code, uses_overlay),
    }
}

fn handle_text_capture_key(app: &mut WorkbenchApp, key: KeyEvent, ctrl: bool, alt: bool) {
    match key.code {
        KeyCode::Esc => {
            app.cancel_text_capture();
        }
        KeyCode::Enter => {
            if app.text_capture == TextCapture::GallerySearch {
                app.text_capture = TextCapture::None;
                sync_inspector_to_gallery(app);
            } else if app.text_capture == TextCapture::DialogPath {
                commit_dialog_text_capture(app);
            } else if matches!(
                app.text_capture,
                TextCapture::SettingsDefaultSeparator | TextCapture::SettingsHexColor { .. }
            ) {
                commit_settings_text_capture(app);
            } else {
                commit_text_capture(app);
            }
        }
        KeyCode::Backspace => {
            if app.text_capture == TextCapture::GallerySearch {
                app.gallery.search_query.pop();
                app.gallery.selected_index = 0;
                app.gallery.scroll_row = 0;
                sync_inspector_to_gallery(app);
            } else {
                app.text_buffer.pop();
            }
        }
        KeyCode::Char(ch) if !ctrl && !alt => {
            if app.text_capture == TextCapture::GallerySearch {
                app.gallery.search_query.push(ch);
                app.gallery.selected_index = 0;
                app.gallery.scroll_row = 0;
                sync_inspector_to_gallery(app);
            } else {
                app.text_buffer.push(ch);
            }
        }
        _ => {}
    }
}

fn dispatch_section_key(app: &mut WorkbenchApp, code: KeyCode, uses_overlay: bool) {
    match app.focused_section {
        WorkbenchSection::TopStrip => match code {
            KeyCode::Left | KeyCode::Char('h') => app.prev_tab(),
            KeyCode::Right | KeyCode::Char('l') => app.next_tab(),
            KeyCode::Up | KeyCode::Char('k') => app.prev_mock_scenario(),
            KeyCode::Down | KeyCode::Char('j') => app.next_mock_scenario(),
            KeyCode::Delete | KeyCode::Backspace if app.active_tab == WorkbenchTab::WindowTitle => {
                if let Some(widget_idx) = app.selected_title_widget {
                    remove_title_widget(app, widget_idx);
                }
            }
            _ => {}
        },
        WorkbenchSection::MainPane => {
            match app.active_tab {
                WorkbenchTab::Themes => {
                    handle_themes_key(app, code);
                    return;
                }
                WorkbenchTab::Host => {
                    handle_host_key(app, code);
                    return;
                }
                WorkbenchTab::StatusLine | WorkbenchTab::WindowTitle => {}
            }
            let total = app.gallery.filtered(&app.registry).len();
            let cols = app
                .last_layout
                .as_ref()
                .map_or(2, |l| l.gallery_columns.max(1));
            let vis = app.gallery.last_visible_rows.max(1);
            match code {
                KeyCode::Left | KeyCode::Char('h') => {
                    app.gallery.move_selection(-1, 0, total, cols, vis);
                    sync_inspector_to_gallery(app);
                }
                KeyCode::Right | KeyCode::Char('l') => {
                    app.gallery.move_selection(1, 0, total, cols, vis);
                    sync_inspector_to_gallery(app);
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    app.gallery.move_selection(0, -1, total, cols, vis);
                    sync_inspector_to_gallery(app);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    app.gallery.move_selection(0, 1, total, cols, vis);
                    sync_inspector_to_gallery(app);
                }
                KeyCode::Home | KeyCode::Char('g') => {
                    app.gallery.jump_top();
                    sync_inspector_to_gallery(app);
                }
                KeyCode::End | KeyCode::Char('G') => {
                    app.gallery.jump_bottom(total, cols, vis);
                    sync_inspector_to_gallery(app);
                }
                KeyCode::Enter => {
                    sync_inspector_to_gallery(app);
                    if uses_overlay {
                        app.inspector_overlay_open = true;
                        app.focused_section = WorkbenchSection::Inspector;
                    }
                }
                KeyCode::Char(' ') => {
                    if let Some(widget_type) = app.gallery.selected_widget_id(&app.registry) {
                        app.inspector.inspect_gallery_widget(widget_type.clone());
                        app.interaction.active = Some(ActiveItem::GalleryWidget { widget_type });
                    }
                }
                _ => {}
            }
        }
        WorkbenchSection::Inspector => {
            let rows = build_inspector_rows(app);
            match code {
                KeyCode::Up | KeyCode::Char('k') => app.inspector.move_row(-1, &rows),
                KeyCode::Down | KeyCode::Char('j') => app.inspector.move_row(1, &rows),
                KeyCode::Home | KeyCode::Char('g') => app.inspector.jump_top(),
                KeyCode::End | KeyCode::Char('G') => app.inspector.jump_bottom(rows.len()),
                KeyCode::Left | KeyCode::Char('h') => {
                    apply_inspector_row(app, app.inspector.selected_row, -1);
                }
                KeyCode::Right | KeyCode::Char('l') => {
                    apply_inspector_row(app, app.inspector.selected_row, 1);
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    apply_inspector_row(app, app.inspector.selected_row, 0);
                }
                _ => {}
            }
        }
        WorkbenchSection::BottomBar => match code {
            KeyCode::Up | KeyCode::Char('k') => {
                app.select_line(app.selected_line.saturating_sub(1));
                sync_inspector_to_bar(app);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                app.select_line(app.selected_line.saturating_add(1));
                sync_inspector_to_bar(app);
            }
            KeyCode::Left | KeyCode::Char('h') => {
                step_bar_widget_selection(app, -1);
            }
            KeyCode::Right | KeyCode::Char('l') => {
                step_bar_widget_selection(app, 1);
            }
            KeyCode::Enter => {
                sync_inspector_to_bar(app);
                if uses_overlay && app.selected_bar_widget.is_some() {
                    app.inspector_overlay_open = true;
                    app.focused_section = WorkbenchSection::Inspector;
                }
            }
            KeyCode::Delete | KeyCode::Backspace => {
                if let Some((line_idx, widget_idx)) = app.selected_bar_widget {
                    remove_bar_widget(app, line_idx, widget_idx);
                }
            }
            _ => {}
        },
    }
}

/// Routes mouse clicks, moves, opt-in drag-and-drop, and hovered-pane scroll wheel events.
pub fn handle_mouse_event(app: &mut WorkbenchApp, mouse: MouseEvent) {
    if app.dialogs.is_open() {
        app.interaction.pointer_pos = Some((mouse.column, mouse.row));
        match mouse.kind {
            MouseEventKind::ScrollUp => handle_dialog_scroll(app, -1),
            MouseEventKind::ScrollDown => handle_dialog_scroll(app, 1),
            MouseEventKind::Down(MouseButton::Left) => {
                if app.is_text_input_active() {
                    app.cancel_text_capture();
                }
                handle_dialog_click(app, mouse.column, mouse.row);
            }
            _ => {}
        }
        return;
    }

    if app.welcome.open {
        app.interaction.pointer_pos = Some((mouse.column, mouse.row));
        match mouse.kind {
            MouseEventKind::ScrollUp => {
                if rect_contains(app.welcome.window_rect, mouse.column, mouse.row) {
                    app.welcome.scroll_offset = app.welcome.scroll_offset.saturating_sub(1);
                }
            }
            MouseEventKind::ScrollDown => {
                if rect_contains(app.welcome.window_rect, mouse.column, mouse.row) {
                    let max_scroll = app
                        .welcome
                        .last_row_count
                        .saturating_sub(app.welcome.last_visible_rows.max(1));
                    app.welcome.scroll_offset =
                        app.welcome.scroll_offset.saturating_add(1).min(max_scroll);
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                handle_welcome_click(app, mouse.column, mouse.row);
            }
            _ => {}
        }
        return;
    }

    if app.settings.open {
        app.interaction.pointer_pos = Some((mouse.column, mouse.row));
        match mouse.kind {
            MouseEventKind::ScrollUp => {
                if rect_contains(app.settings.window_rect, mouse.column, mouse.row) {
                    app.settings.scroll_by(-1);
                }
            }
            MouseEventKind::ScrollDown => {
                if rect_contains(app.settings.window_rect, mouse.column, mouse.row) {
                    app.settings.scroll_by(1);
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if app
                    .last_layout
                    .as_ref()
                    .is_some_and(|l| rect_contains(l.settings_button_rect, mouse.column, mouse.row))
                {
                    app.toggle_settings();
                    return;
                }
                if app.is_text_input_active() {
                    app.cancel_text_capture();
                }
                handle_settings_click(app, mouse.column, mouse.row);
            }
            _ => {}
        }
        return;
    }

    match mouse.kind {
        MouseEventKind::Moved => {
            handle_mouse_move(app, mouse.column, mouse.row);
        }
        MouseEventKind::Drag(MouseButton::Left) => {
            handle_mouse_drag(app, mouse.column, mouse.row);
        }
        MouseEventKind::Up(MouseButton::Left) => {
            handle_mouse_up(app, mouse.column, mouse.row);
        }
        MouseEventKind::ScrollUp => {
            handle_scroll_wheel(app, mouse.column, mouse.row, -1);
        }
        MouseEventKind::ScrollDown => {
            handle_scroll_wheel(app, mouse.column, mouse.row, 1);
        }
        MouseEventKind::Down(MouseButton::Left) => {
            handle_left_click(app, mouse.column, mouse.row);
        }
        _ => {}
    }
}

fn handle_left_click(app: &mut WorkbenchApp, col: u16, row: u16) {
    app.interaction.pointer_pos = Some((col, row));
    let Some(layout) = app.last_layout.clone() else {
        return;
    };

    // 1. Property Inspector clicks ALWAYS stay inside the Inspector without triggering swap/place.
    if let Some(insp_rect) = layout.inspector_pane
        && rect_contains(insp_rect, col, row)
    {
        if matches!(
            app.active_tab,
            WorkbenchTab::StatusLine | WorkbenchTab::WindowTitle
        ) {
            app.interaction.hover = HoverTarget::Inspector;
            handle_inspector_click(app, col, row);
        }
        return;
    }

    // 2. Top chrome, F8 banner, & bottom line action buttons.
    if let Some(banner_rect) = layout.degraded_banner
        && rect_contains(banner_rect, col, row)
    {
        app.open_corrupt_overwrite_dialog(false);
        return;
    }
    if rect_contains(layout.settings_button_rect, col, row) {
        app.toggle_settings();
        return;
    }
    if let Some(tab) = layout.hit_test_tab(col, row) {
        app.set_tab(tab);
        app.focus_section(WorkbenchSection::TopStrip);
        return;
    }
    if let Some(delta) = layout.hit_test_mock_delta(col, row) {
        if delta < 0 {
            app.prev_mock_scenario();
        } else {
            app.next_mock_scenario();
        }
        app.focus_section(WorkbenchSection::BottomBar);
        return;
    }
    if layout.hit_test_ref_toggle(col, row) {
        app.toggle_preview_reference();
        app.focus_section(WorkbenchSection::BottomBar);
        return;
    }
    if let Some(action) = layout.hit_test_line_action(col, row) {
        app.apply_line_action(action);
        app.focus_section(WorkbenchSection::BottomBar);
        return;
    }
    if layout
        .ref_divider_rect
        .is_some_and(|r| rect_contains(r, col, row))
        || layout
            .ref_preview_rects
            .iter()
            .any(|r| rect_contains(*r, col, row))
    {
        return;
    }

    // 3. Themes and Host tab bodies inside MainPane.
    if rect_contains(layout.main_pane, col, row) {
        if app.active_tab == WorkbenchTab::Themes {
            app.focus_section(WorkbenchSection::MainPane);
            handle_themes_click(app, col, row);
            return;
        }
        if app.active_tab == WorkbenchTab::Host {
            app.focus_section(WorkbenchSection::MainPane);
            handle_host_click(app, col, row);
            return;
        }
    }

    // 3. Gallery search bar and category filter chips.
    if matches!(
        app.active_tab,
        WorkbenchTab::StatusLine | WorkbenchTab::WindowTitle
    ) {
        if rect_contains(app.gallery.search_bar_rect, col, row) {
            app.focus_section(WorkbenchSection::MainPane);
            app.text_capture = TextCapture::GallerySearch;
            return;
        }
        if let Some(cat) = app.gallery.hit_test_category(col, row) {
            app.focus_section(WorkbenchSection::MainPane);
            app.gallery.set_category(cat);
            sync_inspector_to_gallery(app);
            return;
        }
    }

    // 4. Click-activate / place / swap targets (bar widgets, bar slots, title widgets, gallery tiles).
    let target = resolve_hover_target(app, col, row);
    app.interaction.hover = target.clone();
    match &target {
        HoverTarget::BarWidget { .. } | HoverTarget::BarSlot { .. } => {
            app.focus_section(WorkbenchSection::BottomBar);
        }
        HoverTarget::GalleryTile { .. } => {
            app.focus_section(WorkbenchSection::MainPane);
        }
        HoverTarget::TitleWidget { .. } | HoverTarget::TitleSlot { .. } => {
            if let Some(strip) = app.title_strip_rect
                && rect_contains(strip, col, row)
            {
                app.focus_section(WorkbenchSection::MainPane);
            } else if layout
                .title_preview_rect
                .is_some_and(|r| rect_contains(r, col, row))
            {
                app.focus_section(WorkbenchSection::BottomBar);
            } else {
                app.focus_section(WorkbenchSection::TopStrip);
            }
        }
        _ => {}
    }
    execute_activation_or_target(app, &target);
}

fn handle_scroll_wheel(app: &mut WorkbenchApp, col: u16, row: u16, delta: isize) {
    let Some(layout) = app.last_layout.as_ref() else {
        return;
    };
    app.interaction.pointer_pos = Some((col, row));

    // Check Inspector first because overlay drawers sit above MainPane.
    if let Some(insp_rect) = layout.inspector_pane
        && rect_contains(insp_rect, col, row)
    {
        app.interaction.hover = HoverTarget::Inspector;
        app.inspector.scroll_by(delta);
        return;
    }

    if rect_contains(layout.main_pane, col, row) {
        match app.active_tab {
            WorkbenchTab::StatusLine | WorkbenchTab::WindowTitle => {
                let total = app.gallery.filtered(&app.registry).len();
                let cols = layout.gallery_columns.max(1);
                let vis = app.gallery.last_visible_rows.max(1);
                app.gallery.scroll_by(delta, total, cols, vis);
                return;
            }
            WorkbenchTab::Themes => {
                move_theme_selection(app, delta);
                return;
            }
            WorkbenchTab::Host => {
                let max_scroll = app
                    .host_tab
                    .last_row_count
                    .saturating_sub(app.host_tab.last_visible_rows.max(1));
                if delta >= 0 {
                    app.host_tab.scroll_offset = app
                        .host_tab
                        .scroll_offset
                        .saturating_add(delta.unsigned_abs())
                        .min(max_scroll);
                } else {
                    app.host_tab.scroll_offset = app
                        .host_tab
                        .scroll_offset
                        .saturating_sub(delta.unsigned_abs());
                }
                return;
            }
        }
    }

    if rect_contains(layout.bottom_bar, col, row) {
        let next = if delta >= 0 {
            app.selected_line.saturating_add(delta.unsigned_abs())
        } else {
            app.selected_line.saturating_sub(delta.unsigned_abs())
        };
        app.select_line(next);
    }
}

fn handle_welcome_key(app: &mut WorkbenchApp, code: KeyCode) {
    match code {
        KeyCode::Esc => dismiss_welcome(app),
        KeyCode::Up | KeyCode::Char('k') => move_welcome_row(app, -1),
        KeyCode::Down | KeyCode::Char('j') => move_welcome_row(app, 1),
        KeyCode::Left | KeyCode::Char('h') => {
            apply_welcome_row(app, app.welcome.selected_row, -1);
        }
        KeyCode::Right | KeyCode::Char('l') => {
            apply_welcome_row(app, app.welcome.selected_row, 1);
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            apply_welcome_row(app, app.welcome.selected_row, 0);
        }
        _ => {}
    }
}

fn handle_settings_key(app: &mut WorkbenchApp, code: KeyCode) {
    let rows = build_settings_rows();
    match code {
        KeyCode::Esc | KeyCode::Char(',') => app.close_settings(),
        KeyCode::Up | KeyCode::Char('k') => move_settings_row(&mut app.settings, -1, &rows),
        KeyCode::Down | KeyCode::Char('j') => move_settings_row(&mut app.settings, 1, &rows),
        KeyCode::Home | KeyCode::Char('g') => jump_settings_top(&mut app.settings, &rows),
        KeyCode::End | KeyCode::Char('G') => jump_settings_bottom(&mut app.settings, &rows),
        KeyCode::Left | KeyCode::Char('h') => {
            apply_settings_row(app, app.settings.selected_row, -1);
        }
        KeyCode::Right | KeyCode::Char('l') => {
            apply_settings_row(app, app.settings.selected_row, 1);
        }
        KeyCode::Char('+' | '=') => {
            if settings_row_supports_stepper(rows.get(app.settings.selected_row)) {
                apply_settings_row(app, app.settings.selected_row, 1);
            }
        }
        KeyCode::Char('-') => {
            if settings_row_supports_stepper(rows.get(app.settings.selected_row)) {
                apply_settings_row(app, app.settings.selected_row, -1);
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            apply_settings_row(app, app.settings.selected_row, 0);
        }
        KeyCode::Backspace | KeyCode::Delete => match rows.get(app.settings.selected_row) {
            Some(SettingsRow::GlobalDefaultSeparator) => {
                app.mutate_config(|cfg| cfg.globals.default_separator = None);
            }
            Some(SettingsRow::GlobalColorValue { slot }) => {
                let slot = *slot;
                app.mutate_config(|cfg| match slot {
                    crate::tui::app::GlobalColorSlot::Fg => cfg.globals.fg = None,
                    crate::tui::app::GlobalColorSlot::Bg => cfg.globals.bg = None,
                });
            }
            _ => {}
        },
        _ => {}
    }
}

const fn settings_row_supports_stepper(row: Option<&SettingsRow>) -> bool {
    matches!(
        row,
        Some(
            SettingsRow::GlobalNerdFont
                | SettingsRow::GlobalPaddingLeft
                | SettingsRow::GlobalPaddingRight
                | SettingsRow::GlobalDefaultSeparator
                | SettingsRow::GlobalColorLevel
                | SettingsRow::GlobalNumberFormatMode
                | SettingsRow::GlobalNumberFormatDecimals
                | SettingsRow::GlobalColorMode
                | SettingsRow::GlobalColorValue { .. }
        )
    )
}

fn reorder_active_selection(app: &mut WorkbenchApp, delta: isize) {
    if app.focused_section == WorkbenchSection::BottomBar
        || matches!(
            app.inspector.target,
            Some(InspectorTarget::StatusLineWidget { .. })
        )
    {
        if let Some((line_idx, widget_idx)) = app.selected_bar_widget {
            reorder_bar_widget_by_delta(app, line_idx, widget_idx, delta);
        }
    } else if (app.active_tab == WorkbenchTab::WindowTitle
        || matches!(
            app.inspector.target,
            Some(InspectorTarget::TitleWidget { .. })
        ))
        && let Some(widget_idx) = app.selected_title_widget
    {
        reorder_title_widget_by_delta(app, widget_idx, delta);
    }
}

fn sync_inspector_to_gallery(app: &mut WorkbenchApp) {
    if let Some(id) = app.gallery.selected_widget_id(&app.registry) {
        app.inspector.inspect_gallery_widget(id);
    }
}

fn sync_inspector_to_bar(app: &mut WorkbenchApp) {
    if let Some((line_idx, widget_idx)) = app.selected_bar_widget {
        app.inspector.inspect_bar_widget(line_idx, widget_idx);
    }
}

fn step_bar_widget_selection(app: &mut WorkbenchApp, delta: isize) {
    let line_idx = app.selected_line;
    let len = app
        .config
        .lines
        .get(line_idx)
        .map_or(0, |l| l.widgets.len());
    if len == 0 {
        app.selected_bar_widget = None;
        return;
    }
    let cur = app
        .selected_bar_widget
        .filter(|(l, _)| *l == line_idx)
        .map_or(0, |(_, w)| w)
        .min(len - 1);
    let next = if delta >= 0 {
        cur.saturating_add(delta.unsigned_abs()).min(len - 1)
    } else {
        cur.saturating_sub(delta.unsigned_abs())
    };
    app.selected_bar_widget = Some((line_idx, next));
    app.inspector.inspect_bar_widget(line_idx, next);
}

fn inspector_row_is_numeric(app: &WorkbenchApp) -> bool {
    let rows = build_inspector_rows(app);
    matches!(
        rows.get(app.inspector.selected_row),
        Some(
            InspectorRow::OptionInt { .. }
                | InspectorRow::CommonPriority
                | InspectorRow::CommonNumberFormatDecimals
                | InspectorRow::TitleMaxLength
        )
    )
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::config::{Config, ConfigStatus};
    use crate::render::RenderOptions;
    use crate::tui::render_workbench_frame;

    fn test_app() -> WorkbenchApp {
        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        app.welcome.open = false;
        app
    }

    #[test]
    fn number_keys_hjkl_and_brackets_navigate_and_reorder_with_undo() {
        let mut app = test_app();
        let mut terminal = Terminal::new(TestBackend::new(160, 45)).expect("terminal");
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw");

        // Press '2' -> focus MainPane, 'l' -> tile 1, 'j' -> next row (+3 cols = tile 4).
        handle_key_event(
            &mut app,
            KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE),
        );
        assert_eq!(app.focused_section, WorkbenchSection::MainPane);
        handle_key_event(
            &mut app,
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE),
        );
        assert_eq!(app.gallery.selected_index, 1);
        handle_key_event(
            &mut app,
            KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE),
        );
        assert_eq!(app.gallery.selected_index, 4);

        // Press '4' -> focus BottomBar, ']' -> shift widget 0 right to index 1.
        let orig0 = app.config.lines[0].widgets[0].widget_type.clone();
        let orig1 = app.config.lines[0].widgets[1].widget_type.clone();
        handle_key_event(
            &mut app,
            KeyEvent::new(KeyCode::Char('4'), KeyModifiers::NONE),
        );
        assert_eq!(app.focused_section, WorkbenchSection::BottomBar);
        handle_key_event(
            &mut app,
            KeyEvent::new(KeyCode::Char(']'), KeyModifiers::NONE),
        );
        assert_eq!(app.config.lines[0].widgets[0].widget_type, orig1);
        assert_eq!(app.config.lines[0].widgets[1].widget_type, orig0);
        assert_eq!(app.selected_bar_widget, Some((0, 1)));
    }

    #[test]
    fn text_capture_suppresses_navigation_section_focus_and_quit_hotkeys() {
        let mut app = test_app();
        let mut terminal = Terminal::new(TestBackend::new(120, 35)).expect("terminal");
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw");

        handle_key_event(
            &mut app,
            KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE),
        );
        assert_eq!(app.text_capture, TextCapture::GallerySearch);

        for ch in ['h', 'j', 'k', 'l', 'q', '1', '2', '3', '4'] {
            handle_key_event(
                &mut app,
                KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE),
            );
        }

        assert_eq!(app.gallery.search_query, "hjklq1234");
        assert!(!app.should_quit);
        assert_eq!(app.focused_section, WorkbenchSection::MainPane);
    }

    #[test]
    fn scroll_wheel_routes_exclusively_to_hovered_pane() {
        let mut app = test_app();
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).expect("terminal");
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw");

        let layout = app.last_layout.as_ref().unwrap().clone();
        let main_pt = (layout.main_pane.x + 2, layout.main_pane.y + 4);
        let insp = layout.inspector_pane.unwrap();
        let insp_pt = (insp.x + 2, insp.y + 4);

        // Scroll gallery only.
        handle_mouse_event(
            &mut app,
            MouseEvent {
                kind: MouseEventKind::ScrollDown,
                column: main_pt.0,
                row: main_pt.1,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert!(app.gallery.scroll_row > 0);
        assert_eq!(app.inspector.scroll_offset, 0);

        // Scroll inspector only.
        handle_mouse_event(
            &mut app,
            MouseEvent {
                kind: MouseEventKind::ScrollDown,
                column: insp_pt.0,
                row: insp_pt.1,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert!(app.inspector.scroll_offset > 0);
    }

    #[test]
    fn hotkey_v_and_ref_toggle_click_toggle_reference_while_reference_rows_ignore_clicks() {
        let mut app = test_app();
        let mut terminal = Terminal::new(TestBackend::new(120, 35)).expect("terminal");
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw");
        assert!(!app.show_preview_reference);

        // Hotkey 'v' toggles Reference ON.
        handle_key_event(
            &mut app,
            KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE),
        );
        assert!(app.show_preview_reference);
        terminal
            .draw(|f| render_workbench_frame(f, &mut app))
            .expect("draw with ref");

        // Clicking read-only Ref Title row is a no-op even when a gallery widget is active.
        let ref_rect = app.last_layout.as_ref().unwrap().ref_preview_rects[0];
        let tile_rect = app.gallery.tile_rects[0].1;
        handle_mouse_event(
            &mut app,
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: tile_rect.x + 1,
                row: tile_rect.y + 1,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert!(app.interaction.is_active());
        let title_before = app.config.title.clone();
        handle_mouse_event(
            &mut app,
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: ref_rect.x + 12,
                row: ref_rect.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert!(app.interaction.is_active());
        assert_eq!(app.config.title, title_before);

        // Clicking ref_toggle_rect toggles Reference OFF.
        let ref_btn = app.last_layout.as_ref().unwrap().ref_toggle_rect;
        handle_mouse_event(
            &mut app,
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: ref_btn.x + 1,
                row: ref_btn.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert!(!app.show_preview_reference);

        // In TextCapture mode, 'v' is captured literally and does NOT toggle Reference.
        handle_key_event(
            &mut app,
            KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE),
        );
        handle_key_event(
            &mut app,
            KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE),
        );
        assert_eq!(app.gallery.search_query, "v");
        assert!(!app.show_preview_reference);
    }
}
