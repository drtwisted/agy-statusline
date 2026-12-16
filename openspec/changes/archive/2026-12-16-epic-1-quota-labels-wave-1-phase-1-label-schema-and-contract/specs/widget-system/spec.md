# Spec Delta

## ADDED Requirements

### Requirement: Widget label capability metadata, default_label hook, and shared resolution helpers
`WidgetCapabilities` SHALL expose a `supports_label` boolean flag (defaulting to `false` in `WidgetCapabilities::NONE`), `Widget` SHALL provide a `default_label(&self, instance: &WidgetInstance) -> &'static str` method defaulting to `""`, and the widget contract SHALL provide shared `resolve_widget_label` and `push_label_prefix` helpers enforcing `supports_label` gating, raw-mode suppression, deterministic precedence, and ASCII control-character sanitization.

#### Scenario: Resolving label precedence and explicit empty-string hiding
- **WHEN** a label-capable widget with `default_label == "ctx"` is evaluated via `resolve_widget_label` with `instance.label = Some("C")`, with `instance.label = Some("")` alongside `options.label = "old"`, with `instance.label = None` and `options.label = "old"`, with `instance.label = None` and `options.label = ""`, with non-string `options.label`, and with both unset
- **THEN** `resolve_widget_label` returns `Some("C")`, `None`, `Some("old")`, `None`, `Some("ctx")`, and `Some("ctx")` respectively, and `push_label_prefix` emits `SpanRole::Label` followed by a single `" "` `SpanRole::Normal` spacer whenever a label resolves

#### Scenario: Suppressing decorative labels under raw mode or unsupported capability
- **WHEN** `resolve_widget_label` or `push_label_prefix` is called with `effective_raw(instance, globals) == true` (via `instance.raw = Some(true)` or `globals.minimalist = true` without `instance.raw = Some(false)`) or on a widget whose `capabilities.supports_label` is `false`
- **THEN** `resolve_widget_label` returns `None` and `push_label_prefix` appends no spans

#### Scenario: Sanitizing control characters and blank labels
- **WHEN** a label-capable widget resolves a custom label containing ASCII control or ANSI escape bytes (such as `"\x1b[31mGPU\x07\n"`), surrounding whitespace (`"  mem  "`), or only whitespace/control bytes (`" \x1b\t\n "`)
- **THEN** control bytes are stripped and whitespace trimmed (`Some("[31mGPU")`, `Some("mem")`), while whitespace-only or control-only inputs resolve to `None` without falling back to `options.label` or `default_label`

#### Scenario: Supporting dynamic instance-aware defaults on custom widgets
- **WHEN** a registered custom v2 widget overrides `default_label(&self, instance)` based on `instance.options` and sets `capabilities.supports_label = true`
- **THEN** `default_label` and `resolve_widget_label` reflect the instance's option-driven default dynamically and honor `instance.label` overrides and `raw` suppression identically to built-in widgets
