# Spec Delta

## ADDED Requirements

### Requirement: Built-in catalog label capability classification and shared prefix resolution
All 33 built-in widgets SHALL classify `WidgetCapabilities.supports_label` deterministically—`true` on the 27 data widgets and `false` on the 6 content/layout widgets (`tool_confirmation`, `link`, `custom_text`, `custom_symbol`, `separator`, `flex_spacer`)—and every label-capable data widget SHALL emit its prefix label solely through the shared label helper.

#### Scenario: Auditing supports_label classification across all 33 built-in widgets
- **WHEN** the default widget registry is queried across all 33 canonical widget IDs
- **THEN** exactly 27 data widgets report `capabilities.supports_label == true` and exactly 6 content/layout widgets (`tool_confirmation`, `link`, `custom_text`, `custom_symbol`, `separator`, `flex_spacer`) report `capabilities.supports_label == false`

#### Scenario: Custom labels, explicit hiding, legacy fallback, and raw suppression across data widgets
- **WHEN** any of the 27 label-capable built-in widgets renders with a custom `WidgetInstance.label`, with `WidgetInstance.label = Some("")`, with legacy `options.label`, and with `raw = true`
- **THEN** custom `WidgetInstance.label` emits a sanitized `SpanRole::Label` prefix plus `" "` spacer, `Some("")` suppresses the prefix label without enabling raw mode, legacy `options.label` acts as fallback when `instance.label` is `None`, and `raw = true` suppresses the prefix label

### Requirement: Non-empty and mode-aware default labels across the built-in catalog
Built-in widgets with concise default prefixes SHALL report them via `Widget::default_label`—`context_window` (`"ctx"`), `memory` (`"RAM"`), `subagents` (`"sub"`), `git_worktree` (`"wt"`), and mode-aware `tokens` (`"tok"`, `"in"`, `"out"`, `"cached"`, or `""` in `split` mode)—while all other data widgets default to `""`.

#### Scenario: Rendering default, renamed, and hidden labels on non-empty-default widgets
- **WHEN** `context_window`, `memory`, `subagents`, and `git_worktree` render with default configuration, with a custom `WidgetInstance.label`, and with `WidgetInstance.label = Some("")`
- **THEN** default configuration emits `"ctx "`, `"RAM "`, `"sub "`, and `"wt "` (retaining `" left"` on `context_window` remaining mode when not raw), custom `label` replaces the default prefix, and `Some("")` omits the prefix while preserving icons and normal formatting

#### Scenario: Rendering mode-aware tokens default labels and split-mode inner tokens
- **WHEN** `tokens` renders across `total`, `input`, `output`, `cached`, and `split` modes with default configuration, with `WidgetInstance.label = Some("T")`, with `WidgetInstance.label = Some("")`, and with `raw = true`
- **THEN** `default_label` returns `"tok"`, `"in"`, `"out"`, `"cached"`, and `""` respectively, custom `label` prefixes all five modes (including outer `"T "` before `in:`/`out:` in `split` mode), `Some("")` hides the outer prefix without removing `split` inner `in:`/`out:` labels, and `raw = true` suppresses both outer prefix and `split` inner labels

### Requirement: Legacy options.label retirement and special-case data/content widget semantics
`context_window` and `session_clock` SHALL retire `options.label` from their static `OptionDescriptor` lists while retaining runtime fallback to `instance.options["label"]`, `cli_version` SHALL default to no product prefix with explicit labels overriding `show_product`, `quota` SHALL honor explicit labels in Wave 1 without breaking Wave 5 defaults, and `tool_confirmation` and `link` SHALL preserve `options.label` as primary `OutputSpan::value` content.

#### Scenario: Retiring duplicate options.label descriptors while preserving runtime fallback
- **WHEN** `context_window` and `session_clock` descriptors are inspected and instances configured only with legacy `options.label` are rendered
- **THEN** neither descriptor publishes an option with key `"label"`, while runtime rendering still honors legacy `options.label` whenever `WidgetInstance.label` is `None`

#### Scenario: Precedence between cli_version explicit label and opt-in show_product
- **WHEN** `cli_version` renders with default options, with `show_product = true` and `label = None`, with `show_product = true` and `label = Some("agy")`, and with `show_product = true` and `label = Some("")`
- **THEN** default renders `v<version>` without `payload.product`, `show_product = true` with `label = None` prepends `<product> `, `label = Some("agy")` renders `agy v<version>` without `<product>`, and `label = Some("")` renders `v<version>` without `<product>`

#### Scenario: Interim Wave 1 quota label override and preserved Wave 5 defaults
- **WHEN** `quota` renders with `label = None` versus with an explicit `WidgetInstance.label` (such as `Some("5h")`) on single-bucket rendering including `active_model` fallback
- **THEN** `label = None` preserves Wave 5 bucket rendering verbatim, whereas an explicit `WidgetInstance.label` emits the resolved prefix label via the shared helper and suppresses the auto fallback raw bucket key on single-bucket rendering

#### Scenario: Preserving tool_confirmation and link primary content text under raw mode
- **WHEN** `tool_confirmation` and `link` render with `options.label` configured alongside `WidgetInstance.label = Some("IGNORED")` and `raw = true`
- **THEN** `WidgetInstance.label` is ignored (`supports_label == false`), and `options.label` renders as primary `OutputSpan::value` content even when `raw = true`
