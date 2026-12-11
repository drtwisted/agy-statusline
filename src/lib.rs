//! `agy-statusline` library root.
//!
//! Module boundaries map 1:1 to Waves 2–8 of the architecture:
//! - [`config`]: Wave 2 — configuration schema, defaults, migrations, safe recovery, presets.
//! - [`ingest`]: Wave 3 — stdin JSON adapter, line-1 transcript peek, Git/memory collectors, TTL cache.
//! - [`host`]: Wave 4 — atomic Antigravity CLI `settings.json` bridge (`statusLine` + `title`).
//! - [`widgets`]: Wave 5 — widget trait, option schemas, mock scenarios, built-in widget catalog.
//! - [`render`]: Wave 6 — multi-line ANSI engine, width truncation, plain-text `--title`, hit spans.
//! - [`cli`]: Wave 7 — CLI routing, flags/subcommands, zero-crash piped panic guard.
//! - [`tui`]: Wave 8 — isolated Ratatui + Crossterm interactive workbench TUI.

pub mod cli;
pub mod config;
pub mod host;
pub mod ingest;
pub mod render;
pub mod tui;
pub mod widgets;
