//! Interactive Live Workbench TUI powered by Ratatui and Crossterm (Round 8).
//!
//! All `ratatui` and `crossterm` terminal setup (raw mode, alternate screen, mouse capture)
//! MUST remain strictly isolated within this module and never execute during piped invocations.

use std::io;

/// Placeholder entrypoint for the interactive workbench TUI (implemented in Round 8).
///
/// In Phase 1, this stub does not modify terminal state (no raw mode, alternate screen,
/// or mouse capture).
pub fn run_workbench() -> io::Result<()> {
    Ok(())
}
