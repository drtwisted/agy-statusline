//! Interactive Live Workbench TUI powered by Ratatui and Crossterm (Wave 8).
//!
//! All `ratatui` and `crossterm` terminal setup (raw mode, alternate screen, mouse capture)
//! MUST remain strictly isolated within this module and never execute during piped invocations.

pub mod app;
pub mod chrome;
pub mod color_picker;
pub mod dialogs;
pub mod gallery;
pub mod host_tab;
pub mod icons;
pub mod input;
pub mod inspector;
pub mod interaction;
pub mod layout;
pub mod render_bridge;
pub mod settings;
pub mod shape_picker;
pub mod style;
pub mod symbol_picker;
pub mod theme_dialogs;
pub mod themes;
pub mod welcome;

use std::io::{self, Write as _};
use std::panic::{self, PanicHookInfo};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossterm::ExecutableCommand as _;
use crossterm::cursor::{Hide, Show};
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::backend::{CrosstermBackend, TestBackend};
use ratatui::buffer::Buffer;
use ratatui::{Frame, Terminal};

use crate::cli::CliEnv;

pub use app::{
    ActiveDialog, CorruptOverwriteDialog, DialogState, GlobalColorSlot, HISTORY_LIMIT, HelpDialog,
    HistoryStack, HostConflictAction, HostForceOverwriteDialog, HostTabState, ImportExportDialog,
    LineAction, PendingImportConfirmation, PreviewDockMode, QuitGuardDialog, SettingsState,
    TextCapture, ThemeApplyMode, ThemeFilterKind, ThemesState, TransferDialogMode, WelcomeState,
    WorkbenchApp, WorkbenchPrefs, WorkbenchSection, WorkbenchTab,
};
pub use color_picker::{
    ASSUMED_DARK_BG_RGB, ASSUMED_LIGHT_FG_RGB, ColorPickerLayoutRects, ColorPickerState,
    ColorPickerTab, ColorPickerTarget, ContrastGrade, ContrastReadout, ContrastSource, Grid256Row,
    SwatchGroup, SwatchItem, TruecolorFocus, compute_picker_modal_rect, map_hue_slider_click,
    map_sl_canvas_click, render_color_picker_modal,
};
pub use gallery::GalleryState;
pub use icons::TuiIcons;
pub use inspector::{ColorSlot, InspectorRow, InspectorState, InspectorTarget};
pub use interaction::{ActiveItem, BarHit, CellFeedback, HoverTarget, InteractionState, TitleHit};
pub use layout::{LayoutMode, MIN_VIEWPORT_HEIGHT, MIN_VIEWPORT_WIDTH, WorkbenchLayout};
pub use render_bridge::{
    basic_color_to_ratatui, color_spec_to_ratatui, rendered_line_to_ratatui_line,
    rendered_status_line_to_ratatui_lines, styled_run_to_span,
};
pub use settings::SettingsRow;
pub use shape_picker::{
    ShapePickerFooterFocus, ShapePickerLayoutRects, ShapePickerRow, ShapePickerState,
    build_shape_picker_rows, format_recipe_preview, render_shape_picker_modal,
};
pub use symbol_picker::{
    CapSide, SymbolApplyMode, SymbolEntry, SymbolPickerFooterFocus, SymbolPickerInputMode,
    SymbolPickerLayoutRects, SymbolPickerState, SymbolPickerTab, SymbolPickerTarget,
    apply_global_cap_with_mode, render_symbol_picker_modal,
};
pub use theme_dialogs::{
    PendingThemeSafetyConfirmation, ThemeExportDialog, ThemeExportSource, ThemeImportDialog,
    encode_osc52_clipboard, encode_standard_base64,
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
            let osc52_sequences = app.take_pending_osc52();
            if !osc52_sequences.is_empty() {
                let mut stdout = io::stdout();
                for seq in osc52_sequences {
                    stdout.write_all(seq.as_bytes())?;
                }
                stdout.flush()?;
            }
        }
    }

    Ok(())
}

/// Computes layout, refreshes live previews for the active mock scenario, and renders one frame.
pub fn render_workbench_frame(frame: &mut Frame<'_>, app: &mut WorkbenchApp) {
    let area = frame.area();
    let preview_mode = app.preview_dock_mode();
    let nerd_font = app.resolved_nerd_font();
    let prelim = WorkbenchLayout::compute_for_frame(
        area,
        app.config_status.is_degraded(),
        app.inspector_overlay_open,
        app.effective_preview_config().lines.len().max(1),
        preview_mode,
        nerd_font,
    );
    app.refresh_previews(prelim.preview_inner.width.max(1));
    let layout = WorkbenchLayout::compute_for_frame(
        area,
        app.config_status.is_degraded(),
        app.inspector_overlay_open,
        app.last_rendered_status.lines.len().max(1),
        preview_mode,
        nerd_font,
    );
    app.last_layout = Some(layout.clone());
    chrome::render_chrome(frame, app, &layout);
}

/// Applies a single `crossterm::event::Event` to `app`.
pub fn handle_event(app: &mut WorkbenchApp, event: &Event) {
    input::handle_event(app, event);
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

    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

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
        app.welcome.open = false;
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
        // Dirty quit guard intercepts 'q' before discarding.
        assert!(!app.should_quit);
        assert!(matches!(app.dialogs.active, ActiveDialog::QuitGuard(_)));

        let _ = run_headless_events(
            &mut app,
            120,
            35,
            &[Event::Key(KeyEvent::new(
                KeyCode::Char('d'),
                KeyModifiers::NONE,
            ))],
        );
        assert!(app.should_quit);
    }
}
