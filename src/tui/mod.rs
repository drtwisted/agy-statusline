//! Interactive Live Workbench TUI powered by Ratatui and Crossterm (Wave 8).
//!
//! All `ratatui` and `crossterm` terminal setup (raw mode, alternate screen, mouse capture)
//! MUST remain strictly isolated within this module and never execute during piped invocations.

pub mod app;
pub mod chrome;
pub mod layout;
pub mod render_bridge;

use std::io::{self, Write as _};
use std::panic::{self, PanicHookInfo};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossterm::ExecutableCommand as _;
use crossterm::cursor::{Hide, Show};
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    MouseButton, MouseEventKind,
};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::backend::{CrosstermBackend, TestBackend};
use ratatui::buffer::Buffer;
use ratatui::{Frame, Terminal};

use crate::cli::CliEnv;

pub use app::{
    HISTORY_LIMIT, HistoryStack, LineAction, WorkbenchApp, WorkbenchPrefs, WorkbenchSection,
    WorkbenchTab,
};
pub use layout::{LayoutMode, MIN_VIEWPORT_HEIGHT, MIN_VIEWPORT_WIDTH, WorkbenchLayout};
pub use render_bridge::{
    basic_color_to_ratatui, color_spec_to_ratatui, rendered_line_to_ratatui_line,
    rendered_status_line_to_ratatui_lines, styled_run_to_span,
};

type PanicHook = Box<dyn Fn(&PanicHookInfo<'_>) + Sync + Send + 'static>;

/// Abstraction over terminal raw-mode / alternate-screen / mouse-capture setup and teardown.
///
/// Allows unit tests to verify RAII teardown ordering and panic safety without touching an OS TTY.
pub trait TerminalLifecycle: Send + Sync + 'static {
    /// Enters raw mode, alternate screen, SGR mouse capture, and hides the cursor.
    fn enter(&mut self) -> io::Result<()>;

    /// Restores cursor visibility, disables mouse capture, leaves alternate screen, and disables
    /// raw mode. Must be safe and best-effort even during panic unwinding.
    fn teardown(&self) -> io::Result<()>;
}

/// Production [`TerminalLifecycle`] backed by `crossterm` on `stdout`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CrosstermLifecycle;

impl TerminalLifecycle for CrosstermLifecycle {
    fn enter(&mut self) -> io::Result<()> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        let setup_res = stdout
            .execute(EnterAlternateScreen)
            .and_then(|out| out.execute(EnableMouseCapture))
            .and_then(|out| out.execute(Hide))
            .and_then(|out| out.flush());

        if let Err(err) = setup_res {
            let _ = self.teardown();
            return Err(err);
        }
        Ok(())
    }

    fn teardown(&self) -> io::Result<()> {
        let mut stdout = io::stdout();
        let show_res = stdout.execute(Show).map(|_| ());
        let mouse_res = stdout.execute(DisableMouseCapture).map(|_| ());
        let screen_res = stdout.execute(LeaveAlternateScreen).map(|_| ());
        let flush_res = stdout.flush();
        let raw_res = disable_raw_mode();

        show_res
            .and(mouse_res)
            .and(screen_res)
            .and(flush_res)
            .and(raw_res)
    }
}

/// Panic-safe RAII guard managing terminal raw mode, alternate screen, SGR mouse capture, and
/// cursor visibility.
pub struct TerminalGuard<L: TerminalLifecycle = CrosstermLifecycle> {
    lifecycle: Arc<L>,
    active: Arc<AtomicBool>,
    prev_hook: Arc<Mutex<Option<PanicHook>>>,
}

impl TerminalGuard<CrosstermLifecycle> {
    /// Enters interactive terminal mode on `stdout` and arms the panic-safe RAII guard.
    ///
    /// # Errors
    ///
    /// Returns any I/O error raised while enabling raw mode, alternate screen, or mouse capture.
    pub fn enter() -> io::Result<Self> {
        Self::enter_with(CrosstermLifecycle)
    }
}

impl<L: TerminalLifecycle> TerminalGuard<L> {
    /// Enters interactive terminal mode using a custom [`TerminalLifecycle`] implementation.
    ///
    /// # Errors
    ///
    /// Returns any error returned by [`TerminalLifecycle::enter`].
    pub fn enter_with(mut lifecycle: L) -> io::Result<Self> {
        lifecycle.enter()?;

        let lifecycle = Arc::new(lifecycle);
        let active = Arc::new(AtomicBool::new(true));
        let prev_hook: Arc<Mutex<Option<PanicHook>>> =
            Arc::new(Mutex::new(Some(panic::take_hook())));

        let hook_lifecycle = Arc::clone(&lifecycle);
        let hook_active = Arc::clone(&active);
        let hook_prev = Arc::clone(&prev_hook);

        panic::set_hook(Box::new(move |info| {
            if hook_active.swap(false, Ordering::SeqCst) {
                let _ = hook_lifecycle.teardown();
            }
            let guard = hook_prev.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = guard.as_ref() {
                prev(info);
            }
        }));

        Ok(Self {
            lifecycle,
            active,
            prev_hook,
        })
    }

    /// Returns `true` if teardown has not yet executed.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }
}

impl<L: TerminalLifecycle> Drop for TerminalGuard<L> {
    fn drop(&mut self) {
        if self.active.swap(false, Ordering::SeqCst) {
            let _ = self.lifecycle.teardown();
        }
        if !std::thread::panicking() {
            let prev = self
                .prev_hook
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            if let Some(prev) = prev {
                let _ = panic::take_hook();
                panic::set_hook(prev);
            }
        }
    }
}

/// Launches the interactive Live Workbench TUI using optional `--config` override and [`CliEnv`].
///
/// # Errors
///
/// Returns an [`io::Error`] if terminal initialization, event polling, or rendering fails.
pub fn run_workbench(config_override: Option<&Path>, env: &CliEnv) -> io::Result<()> {
    let mut app = WorkbenchApp::from_env(config_override, env);
    let _guard = TerminalGuard::enter()?;
    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend)?;

    while !app.should_quit {
        terminal.draw(|frame| render_workbench_frame(frame, &mut app))?;
        if event::poll(Duration::from_millis(100))? {
            let ev = event::read()?;
            handle_event(&mut app, &ev);
        }
    }

    Ok(())
}

/// Computes layout, refreshes live previews for the active mock scenario, and renders one frame.
pub fn render_workbench_frame(frame: &mut Frame<'_>, app: &mut WorkbenchApp) {
    let area = frame.area();
    let prelim = WorkbenchLayout::compute(
        area,
        app.config_status.is_degraded(),
        app.inspector_overlay_open,
        app.config.lines.len().max(1),
    );
    app.refresh_previews(prelim.preview_inner.width.max(1));
    let layout = WorkbenchLayout::compute(
        area,
        app.config_status.is_degraded(),
        app.inspector_overlay_open,
        app.last_rendered_status.lines.len().max(1),
    );
    app.last_layout = Some(layout.clone());
    chrome::render_chrome(frame, app, &layout);
}

/// Applies a single `crossterm::event::Event` to `app`.
pub fn handle_event(app: &mut WorkbenchApp, event: &Event) {
    match event {
        Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
            handle_key_event(app, *key);
        }
        Event::Mouse(mouse) if mouse.kind == MouseEventKind::Down(MouseButton::Left) => {
            handle_left_click(app, mouse.column, mouse.row);
        }
        _ => {}
    }
}

fn handle_key_event(app: &mut WorkbenchApp, key: crossterm::event::KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);

    if ctrl {
        match key.code {
            KeyCode::Char('c' | 'C') => {
                app.should_quit = true;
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

    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Esc => {
            if app.inspector_overlay_open {
                app.inspector_overlay_open = false;
            }
        }
        KeyCode::Char(ch @ ('1' | '2' | '3' | '4')) => {
            if let Some(section) = WorkbenchSection::from_digit(ch) {
                app.focus_section(section);
            }
        }
        KeyCode::Tab => app.next_tab(),
        KeyCode::BackTab => app.prev_tab(),
        KeyCode::Char('m') => app.next_mock_scenario(),
        KeyCode::Char('M') => app.prev_mock_scenario(),
        KeyCode::Char('i') => app.toggle_inspector_overlay(),
        KeyCode::Char('+' | '=') => {
            app.add_line();
        }
        KeyCode::Char('-') => {
            app.remove_selected_line();
        }
        KeyCode::Char('c') => {
            app.clone_selected_line();
        }
        KeyCode::Char('x') => {
            app.clear_selected_line();
        }
        KeyCode::Up | KeyCode::Char('k') if app.focused_section == WorkbenchSection::BottomBar => {
            app.select_line(app.selected_line.saturating_sub(1));
        }
        KeyCode::Down | KeyCode::Char('j')
            if app.focused_section == WorkbenchSection::BottomBar =>
        {
            app.select_line(app.selected_line.saturating_add(1));
        }
        _ => {}
    }
}

fn handle_left_click(app: &mut WorkbenchApp, col: u16, row: u16) {
    let Some(layout) = app.last_layout.clone() else {
        return;
    };

    if let Some(tab) = layout.hit_test_tab(col, row) {
        app.set_tab(tab);
        app.focus_section(WorkbenchSection::TopStrip);
        return;
    }

    if let Some(scenario) = layout.hit_test_mock(col, row) {
        app.set_mock_scenario(scenario);
        app.focus_section(WorkbenchSection::TopStrip);
        return;
    }

    if let Some(action) = layout.hit_test_line_action(col, row) {
        app.apply_line_action(action);
        app.focus_section(WorkbenchSection::BottomBar);
        return;
    }

    for (idx, line_rect) in layout.preview_line_rects.iter().enumerate() {
        if col >= line_rect.x
            && col < line_rect.right()
            && row >= line_rect.y
            && row < line_rect.bottom()
        {
            app.select_line(idx);
            app.focus_section(WorkbenchSection::BottomBar);
            break;
        }
    }
}

/// Deterministically renders `app` into a [`TestBackend`] of `(width, height)`, processes
/// `events`, re-renders after each event, and returns the final frame [`Buffer`].
///
/// # Panics
///
/// Panics only if Ratatui's in-memory `TestBackend` fails to initialize or draw.
#[must_use]
pub fn run_headless_events(
    app: &mut WorkbenchApp,
    width: u16,
    height: u16,
    events: &[Event],
) -> Buffer {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("TestBackend initialization must not fail");
    terminal
        .draw(|frame| render_workbench_frame(frame, app))
        .expect("initial TestBackend draw must not fail");

    for ev in events {
        handle_event(app, ev);
        terminal
            .draw(|frame| render_workbench_frame(frame, app))
            .expect("TestBackend draw after event must not fail");
        if app.should_quit {
            break;
        }
    }

    terminal.backend().buffer().clone()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use crossterm::event::KeyEvent;

    use super::*;
    use crate::config::{Config, ConfigStatus};
    use crate::render::RenderOptions;
    use crate::widgets::MockScenario;

    static PANIC_HOOK_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum LifecycleStep {
        Enter,
        Teardown,
    }

    #[derive(Clone, Default)]
    struct RecordingLifecycle {
        steps: Arc<Mutex<Vec<LifecycleStep>>>,
        fail_enter: bool,
    }

    impl TerminalLifecycle for RecordingLifecycle {
        fn enter(&mut self) -> io::Result<()> {
            self.steps.lock().unwrap().push(LifecycleStep::Enter);
            if self.fail_enter {
                return Err(io::Error::other("simulated enter failure"));
            }
            Ok(())
        }

        fn teardown(&self) -> io::Result<()> {
            self.steps.lock().unwrap().push(LifecycleStep::Teardown);
            Ok(())
        }
    }

    #[test]
    fn terminal_guard_tears_down_cleanly_on_normal_drop_and_restores_hook() {
        let _test_guard = PANIC_HOOK_TEST_LOCK.lock().unwrap();
        let lifecycle = RecordingLifecycle::default();
        let steps = Arc::clone(&lifecycle.steps);

        {
            let guard = TerminalGuard::enter_with(lifecycle).expect("enter guard");
            assert!(guard.is_active());
            assert_eq!(*steps.lock().unwrap(), vec![LifecycleStep::Enter]);
        }

        assert_eq!(
            *steps.lock().unwrap(),
            vec![LifecycleStep::Enter, LifecycleStep::Teardown]
        );
    }

    #[test]
    fn terminal_guard_runs_teardown_once_when_panic_unwinds() {
        let _test_guard = PANIC_HOOK_TEST_LOCK.lock().unwrap();
        let lifecycle = RecordingLifecycle::default();
        let steps = Arc::clone(&lifecycle.steps);

        // Temporarily replace the panic hook with a silent no-op so test output stays clean,
        // and verify our TerminalGuard restores it after unwinding.
        let orig_hook = panic::take_hook();
        panic::set_hook(Box::new(|_| {}));

        let res = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            let _guard = TerminalGuard::enter_with(lifecycle).expect("enter guard");
            panic!("simulated TUI panic");
        }));
        assert!(res.is_err());

        assert_eq!(
            *steps.lock().unwrap(),
            vec![LifecycleStep::Enter, LifecycleStep::Teardown]
        );

        let _ = panic::take_hook();
        panic::set_hook(orig_hook);
    }

    #[test]
    fn terminal_guard_does_not_arm_when_enter_fails() {
        let _test_guard = PANIC_HOOK_TEST_LOCK.lock().unwrap();
        let lifecycle = RecordingLifecycle {
            steps: Arc::new(Mutex::new(Vec::new())),
            fail_enter: true,
        };
        let steps = Arc::clone(&lifecycle.steps);

        let err = TerminalGuard::enter_with(lifecycle).err();
        assert!(err.is_some());
        assert_eq!(*steps.lock().unwrap(), vec![LifecycleStep::Enter]);
    }

    #[test]
    fn headless_events_route_tabs_focus_mocks_undo_redo_and_quit() {
        let mut app = WorkbenchApp::new(
            Config::default(),
            None,
            ConfigStatus::DefaultNewFile,
            RenderOptions::default(),
        );
        let events = [
            Event::Key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)),
            Event::Key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::NONE)),
            Event::Key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE)),
            Event::Key(KeyEvent::new(KeyCode::Char('+'), KeyModifiers::NONE)),
            Event::Key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL)),
            Event::Key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL)),
            Event::Key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)),
        ];

        let buf = run_headless_events(&mut app, 120, 35, &events);
        assert_eq!(buf.area.width, 120);
        assert_eq!(buf.area.height, 35);
        assert_eq!(app.active_tab, WorkbenchTab::WindowTitle);
        assert_eq!(app.focused_section, WorkbenchSection::BottomBar);
        assert_eq!(app.mock_scenario, MockScenario::ToolConfirm);
        assert_eq!(app.config.lines.len(), 2);
        assert!(app.should_quit);
    }
}
