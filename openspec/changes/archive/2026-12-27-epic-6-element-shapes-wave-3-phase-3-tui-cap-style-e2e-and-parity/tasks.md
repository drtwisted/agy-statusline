# Tasks

## 1. Headless `TestBackend` E2E Verification & Responsive / NF-Off Parity

- [x] 1.1 Create `tests/tui_cap_style.rs` with E2E tests covering Settings `Element Shape`, `Capsule Fill`, and `Cap Join` inline stepping (keyboard + mouse), Element Shape Picker modal (open, browse across all 5 groups, `Keep Spacing` toggle, live staged preview in `[4] Live Preview` without mutating `config`, `Esc`/close cancel with zero history, and `( Apply )`/`Enter` single-undo commit), and absence of `Powerline (E8)` in Settings and Inspector (`cargo test --test tui_cap_style`).
- [x] 1.2 Add E2E tests in `tests/tui_cap_style.rs` covering `SymbolPicker` `GlobalCap` `Apply Mode` (`This Edge` | `Mirror Pair` | `Cutout Both` | `Chained` via `m` and click on `apply_mode_rects`, live staged preview, single-undo commit, cancel isolation, and hidden on non-`GlobalCap` targets) and `Themes` detail pane `Surface` / `Surface Alt` swatches + orthogonal `pilled`/`powerline` × `Color` live preview (`cargo test --test tui_cap_style`).
- [x] 1.3 Add full 9-size responsive matrix E2E test in `tests/tui_cap_style.rs` across `(160, 45)`, `(120, 35)`, `(96, 24)`, `(80, 24)`, `(76, 24)`, `(75, 24)`, `(60, 20)`, `(40, 16)`, and `(40, 12)` under both `NerdFontMode::On` and `NerdFontMode::Off` for Settings, Element Shape Picker modal, `SymbolPicker` (`GlobalCap`), and `Themes`, asserting zero panics, zero overlapping hit rects, zero square-bracket chrome, and zero BMP PUA (`U+E000..=U+F8FF`) when Off (fixing any genuine layout/PUA edge-case bug if uncovered) (`cargo test --test tui_cap_style`).
- [x] 1.4 Run full workspace verification (`cargo test --lib tui::style`, `cargo test --lib tui::icons`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate --specs --strict --report findings`) and confirm zero errors or warnings.

## Workflow follow-up

- Run independent Step 2 verification and strict decision validation (`decisions.py validate --change epic-6-element-shapes-wave-3-phase-3-tui-cap-style-e2e-and-parity --strict`).
- Sync Phase 3 specs, archive Phase 3, sync Phase 3 decisions, tick task `2.3` in parent Wave 3, then validate, sync specs, archive, and sync decisions for `epic-6-element-shapes-wave-3-tui-cap-style-ux`.
