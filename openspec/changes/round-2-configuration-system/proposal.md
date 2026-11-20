# Proposal

## Why

The piped renderer, interactive workbench TUI, and host integration utilities all depend on a single, versioned, fault-tolerant configuration contract. Because Antigravity CLI disables a custom status line after 30 consecutive non-zero exits, malformed or outdated config files must never crash the renderer or silently overwrite user data.

## What Changes

- **Round 2 Investigation Scope (Element 2 — Configuration System & Schema):**
  - Define the persistent configuration file location (e.g. XDG-aware `~/.config/agy-statusline/settings.json` plus `--config <path>` override) and full JSON schema covering:
    - Multi-line status bar definitions (`E1`), widget instances and per-widget options/styling (`E5`), conditional hiding rules (`E7`), number formatting (`E6`), and global overrides (`E9`).
    - Dedicated plain-text Window Title widget strip configuration (`E10`).
    - Built-in theme/preset definitions (`F4`) and zero-config default layout.
  - Design schema versioning, automatic migrations with pre-migration backups, and atomic symlink-preserving saves.
  - Design **Safe Config Recovery (`F8`)**: invalid/unreadable config falls back to in-memory defaults without overwriting disk, surfaces a warning badge in piped output, and requires explicit overwrite confirmation in the TUI.
  - Design **Config Import & Export (`F6`)**: portable JSON export (stripping machine-local metadata) and Replace vs. Merge import semantics, reserving safety-confirmation hooks for future v2 Custom Commands (`D4`).
  - Reserve forward-compatible schema fields for v2 features (`E4` Gradients, `E8` Powerline, `D4` Custom Commands, `C4` Git PR/CI, `B2`–`B5` transcript widgets).
- **Handoff Output:** This investigation change will decompose its work into atomic implementation OpenSpec changes named `round-2-phase-<number>-<phase-title>`.

## Capabilities

### New Capabilities
- `configuration-system`: Versioned user settings schema, zero-config defaults, migrations, atomic persistence, safe degraded-mode recovery, built-in presets, and portable import/export.

### Modified Capabilities

## Impact

- Parent architecture reference: `openspec/changes/agy-statusline-architecture/`.
- Depends on: Round 1 (chosen language/serialization libraries and test harness).
- Consumed by: Rounds 5 (Widget System), 6 (Layout & Rendering Engine), 7 (CLI Entrypoint), and 8 (Interactive Workbench TUI).
- **Open Questions to Investigate:**
  1. Exact JSON schema structure for lines, widgets, per-widget typed options, hide rules, global overrides, and the `--title` strip.
  2. How should `merge` import distinguish "explicitly omitted" vs. "explicitly reset to default" keys?
  3. How should built-in themes/presets be stored (embedded data vs. user-overridable files) and applied without losing unrelated global preferences?
  4. What exact degraded-mode warning indicator should render when config parsing fails?
