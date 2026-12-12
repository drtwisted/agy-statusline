## MODIFIED Requirements

### Requirement: Control mode and flag widgets (A10)
The widget catalog SHALL provide `modes`, `cycle_mode`, `sandbox`, and `vim_mode` widgets surfacing Antigravity cycle mode, sandbox policy, and Vim editing state both as standalone tiles and as a configurable combined pill.

#### Scenario: Rendering standalone vim_mode, cycle_mode, sandbox, and composite modes
- **WHEN** `vim_mode` renders with `vim.enabled == false` vs. `true` (`"NORMAL"`) or omitted `vim.enabled` with non-empty `vim.mode`, and `cycle_mode`, `sandbox`, and `modes` render against populated string/object `sandbox` payloads (`"workspace-write"`, `"read-only"`, `{"enabled": false}`, `{"enabled": true, "mode": "read-only"}`) and omitted mode fields
- **THEN** `vim_mode` reports `is_empty`/`is_default_value` when `vim.enabled == false` (or when both `enabled` and `mode` are absent) and renders the active Vim mode when `vim.enabled == true` or when `vim.enabled` is omitted with a non-empty `vim.mode`, while `cycle_mode`, `sandbox`, and `modes` format active flags (mapping `{"enabled": false}` to `"off"` with `Normal` severity and `{"enabled": true}` without a mode string to `"on"`) and respect `raw`/`minimalist` and `hide_when`
