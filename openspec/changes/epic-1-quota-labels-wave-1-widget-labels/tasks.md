# Tasks

## 1. Wave 1 Phase Handoff Scaffolding

- [x] 1.1 Scaffold proposal-only Tier 3 Phase handoff changes (`epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract`, `epic-1-quota-labels-wave-1-phase-2-catalog-label-migration`, and `epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override`) via `openspec new change` and verify all three appear with `proposal` done and `isPlanningComplete: false` in `openspec list --json` and `openspec status --change <phase> --json`.

## 2. Phase Planning and Execution Tracking

- [ ] 2.1 Plan, implement, verify, and archive `epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract` (`WidgetInstance.label` schema field & serde tests, `WidgetCapabilities.supports_label`, `Widget::default_label`, and shared label resolution/prefix helpers); verify with `cargo test --lib config::schema widgets::contract` and `cargo test --test config_persistence --test widget_contract_and_mocks`.
- [ ] 2.2 Plan, implement, verify, and archive `epic-1-quota-labels-wave-1-phase-2-catalog-label-migration` (migrate all 33 built-in widgets across `src/widgets/catalog/*.rs` to the shared label contract, remove hardcoded prefixes and raw product default leaks, retire duplicate `options.label` descriptors on `context_window` and `session_clock`, and preserve `tool_confirmation`/`link` content semantics); verify with `cargo test --lib widgets::catalog` and `cargo test --test widgets_agent_session_env --test widgets_model_budget --test widgets_git_layout_and_catalog`.
- [ ] 2.3 Plan, implement, verify, and archive `epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override` (Common Styling `label` & `[Reset label]` Inspector controls, legacy `options.label` cleanup on edit/reset, universal `OptionText` empty-string override persistence fix in `commit_text_capture`, and Inspector/TUI E2E tests); verify with `cargo test --lib tui::inspector` and `cargo test --test tui_gallery_inspector --test tui_e2e_verification` plus full `cargo test`.

## Workflow follow-up

- Execute `epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract`, `epic-1-quota-labels-wave-1-phase-2-catalog-label-migration`, and `epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override` sequentially via `apply-wave`.
- Once all three phases are archived and `2.1`–`2.3` are checked, validate `epic-1-quota-labels-wave-1-widget-labels` strictly, sync specs (`widget-configurable-labels`, `config-schema-and-defaults`, `widget-system`, `tui-gallery-inspector-and-interaction`), run `decisions.py sync --change epic-1-quota-labels-wave-1-widget-labels`, and archive `epic-1-quota-labels-wave-1-widget-labels`.
