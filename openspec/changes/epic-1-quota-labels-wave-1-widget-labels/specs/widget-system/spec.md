# Spec Delta

## ADDED Requirements

### Requirement: Configurable display label capability and mode-aware defaults
The widget contract SHALL allow each widget to declare label support via capability metadata and compute an instance-aware default display label, with built-in data widgets resolving `instance.label`, legacy `options.label`, and the default label uniformly via a shared helper that suppresses decorative labels in raw mode.

#### Scenario: Resolving default and overridden labels across built-in and custom widgets
- **WHEN** a label-capable built-in or custom widget renders with default configuration, a custom `WidgetInstance.label`, an explicit `WidgetInstance.label = Some("")`, or `raw = true`
- **THEN** default configuration uses `Widget::default_label(instance)`, custom `label` overrides it, `Some("")` hides the label while preserving icons and normal formatting, and `raw = true` suppresses the decorative label span
