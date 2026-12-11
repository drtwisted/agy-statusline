//! `agy-statusline` library root.
//!
//! Module boundaries map 1:1 to Rounds 2–8 of the architecture:
//! - [`config`]: Round 2 — configuration schema, defaults, migrations, safe recovery, presets.
//! - [`ingest`]: Round 3 — stdin JSON adapter, line-1 transcript peek, Git/memory collectors, TTL cache.
//! - [`host`]: Round 4 — atomic Antigravity CLI `settings.json` bridge (`statusLine` + `title`).
//! - [`widgets`]: Round 5 — widget trait, option schemas, mock scenarios, built-in widget catalog.
//! - [`render`]: Round 6 — multi-line ANSI engine, width truncation, plain-text `--title`, hit spans.
//! - [`cli`]: Round 7 — CLI routing, flags/subcommands, zero-crash piped panic guard.
//! - [`tui`]: Round 8 — isolated Ratatui + Crossterm interactive workbench TUI.

pub mod cli;
pub mod config;
pub mod host;
pub mod ingest;
pub mod render;
pub mod tui;
pub mod widgets;
