# Tasks

## 1. UTF-8 Rounded `TuiIcons` and Shared `tui::style` Primitives

- [x] 1.1 Update `src/tui/icons.rs` to add `toggle_on`, `toggle_off`, `tri_inherit`, `pill_left`, `pill_right`, and `toggle_switch(bool)`, migrate `TuiIcons::for_nerd_font(false)` to the UTF-8 rounded baseline (`(─●)`/`(○─)`, `◉`/`○`, `◐`, `●`, `▸`, `⌕`, `● OK`/`▲ WARN`/`× ERR`), update `TuiIcons::for_nerd_font(true)` to rounded 1-cell BMP PUA glyphs (`\u{f205}`/`\u{f204}`, `\u{f058}`/`\u{f10c}`, `\u{e0b6}`/`\u{e0b4}`), and update unit tests verifying 1-cell display widths and UTF-8 / Nerd Font invariants; verify `cargo test --lib tui::icons` passes.
- [x] 1.2 Create `src/tui/style.rs` (exported via `pub mod style;` in `src/tui/mod.rs`) implementing `rounded_block`, `rounded_block_plain`, `soft_pill_spans`, `soft_pill_width`, `action_pill_span`, `semantic_switch_spans`, `semantic_check_circle_span`, `semantic_tri_bool_span`, `section_divider_line`, and `stepper_text` with comprehensive unit tests verifying `BorderType::Rounded`, exact pill display widths under Nerd Font ON/OFF, and color-coded switch/check-circle/tri-bool spans; verify `cargo test --lib tui::style` passes.

## 2. Existing Test Alignment and Workspace Verification

- [x] 2.1 Audit and update any existing TUI unit/integration tests that explicitly asserted legacy strict-ASCII `TuiIcons` glyphs (`[x]`/`[ ]`, `>`, `*`, `/`, `OK`, or old square Nerd Font `\u{f046}`/`\u{f096}`) to match the upgraded UTF-8 / rounded BMP PUA `TuiIcons` contract, and verify `cargo test` and `cargo clippy --all-targets -- -D warnings` pass cleanly.

## Workflow follow-up

- Run independent Step 2 verification (`VERDICT: PASS`), sync `tui-rounded-design-system` and `tui-decluttered-chrome-and-theme-browser` specs, archive `epic-3-ux-and-agents-wave-2-phase-1-rounded-chrome-primitives`, run `decisions.py sync`, and tick Task `2.1` in `epic-3-ux-and-agents-wave-2-preview-separation-and-rounded-ui/tasks.md`.
