# Spec Delta

## ADDED Requirements

### Requirement: Authoritative Option A TUI UX guideline precedence
`openspec/specs/tui-rounded-design-system/spec.md` SHALL serve as the authoritative normative specification for workbench TUI visual chrome, overriding any legacy square-bracket (`[Label]`) phrasing retained as historical record in earlier wave specifications.

#### Scenario: Resolving visual chrome conflicts against historical specs
- **WHEN** a contributor or agent reads an older TUI spec (`tui-decluttered-chrome-and-theme-browser`, `interactive-workbench-tui`, `tui-welcome-themes-host-and-dialogs`, `tui-gallery-inspector-and-interaction`, `tui-settings-window`, `tui-shell-state-and-layout`, `tui-e2e-verification`, or `tui-visual-color-picker`) mentioning `[Brackets]` alongside `tui-rounded-design-system`
- **THEN** `tui-rounded-design-system` explicitly governs all visual chrome (rounded `╭─╮╰─╯` borders, tight `U+E0B6`/`U+E0B4` caps with `label + 2` width parity and `cap_bg` blending, right-capped selected rows with contrast lifting, split-edge flush-left/flush-right form rows with dimmed `·` leaders, color-coded semantic boolean/tri-state controls, Nerd Font Off PUA-free fallbacks, and zero square-bracket chrome) without requiring edits to historical wave specs

### Requirement: Conditional OpenSpec TUI workflow configuration
`openspec/config.yaml` SHALL define concise project `context` pointing to the authoritative TUI UX references (`AGENTS.md`, `docs/tui-ux-guidelines.md`, `openspec/specs/tui-rounded-design-system/spec.md`) and conditional per-artifact `rules` (`proposal`, `specs`, `design`, `tasks`) prefixed with `"When touching src/tui/..."`.

#### Scenario: Enforcing TUI design-system rules conditionally in OpenSpec
- **WHEN** OpenSpec generates artifact instructions for `proposal`, `specs`, `design`, or `tasks`
- **THEN** `openspec/config.yaml` parses cleanly as valid YAML with concise `context` (<12 lines) and `"When touching src/tui/..."` rules covering Option A rounded borders, tight `label + 2` pill caps & `cap_bg` blending, right-capped selected rows with `lift_selected_row_contrast`, split-edge form rows with dimmed `·` leaders, Nerd Font Off PUA-free parity, and headless `TestBackend` verification across `160x45`..`40x12`

### Requirement: Aligned module-level rustdoc for TUI design-system primitives
Module-level rustdoc in `src/tui/style.rs` and `src/tui/icons.rs` SHALL document the canonical Option A design-system terminology, all 16 public `style.rs` primitives, `TuiIcons` entrypoints, and Nerd Font Off PUA-free fallback invariants without altering runtime behavior.

#### Scenario: Reviewing in-code documentation for style and icon primitives
- **WHEN** a contributor inspects module-level rustdoc in `src/tui/style.rs` and `src/tui/icons.rs` and runs unit tests and clippy
- **THEN** both modules document the canonical Option A terms, primitive inventory, and PUA-free fallback guarantees cleanly, and `cargo test --lib tui::style`, `cargo test --lib tui::icons`, and `cargo clippy --all-targets -- -D warnings` pass with zero warnings
