# Design

## Context

See `proposal.md` for motivation and scope, and `openspec/changes/epic-1-quota-labels/design.md` (Decisions D-001, D-002, D-004) for epic-level boundaries.

Codebase audit of the current implementation (`src/config/schema.rs`, `src/widgets/contract.rs`, `src/widgets/catalog/*.rs`, `src/tui/inspector.rs`) surfaced four structural facts that govern Wave 1's design:
1. `WidgetInstance` has no top-level `label` field; only 4 of 33 widgets read `options.label`.
2. Two of those 4 widgets (`context_window`, `session_clock`) use `options.label` as a decorative prefix label, whereas the other two (`tool_confirmation`, `link`) use `options.label` as **primary visible content** (`OutputSpan::value`) that must remain visible even in `raw` mode.
3. `tokens` already requires **instance/mode-aware** default labels in Wave 1 (`"tok"`, `"in"`, `"out"`, `"cached"`, and `""` in `split` mode), matching `quota`'s upcoming Wave 2 requirement (`"5h"`, `"7d"`, `"quota"`).
4. `commit_text_capture` in `src/tui/inspector.rs` unconditionally deletes the option key when `val.is_empty()`, preventing users from clearing any text field whose default is non-empty (e.g., `cli_version.prefix = "v"` or any non-empty default widget label).

## Goals / Non-Goals

**Goals:**
- Define a single, backward-compatible `WidgetInstance.label: Option<String>` contract and shared resolution helper used across all label-capable widgets and the Property Inspector.
- Support instance/mode-aware default labels through `Widget::default_label(&self, instance)` so Wave 1 (`tokens`) and Wave 2 (`quota`) share one source of truth between rendering and TUI Inspector display.
- Migrate all 33 built-in widgets cleanly: remove non-configurable hardcoded prefixes (`RAM `, `sub `, `wt `, `tok `, `in `, `out `, `cached `), prevent raw `payload.product` leaks by default in `cli_version`, retire duplicate `options.label` Inspector entries on `context_window` and `session_clock`, and preserve `tool_confirmation`/`link` content semantics.
- Fix TUI Inspector Common Styling label editing/resetting and generic `OptionText` empty-string override persistence.

**Non-Goals:**
- Implementing Wave 2's `quota` `window` (`5h`/`weekly`/`any`), Gemini/3P family matching, or real-shape mock/fixture overhaul (deferred to `epic-1-quota-labels-wave-2-quota-modes`).
- Adding template/format strings (e.g. `"{label}: {value}"`) or changing `schemaVersion: 1`.
- Modifying `SpanRole::Label` ANSI rendering rules in `src/render/style.rs`.

## Architecture & Label Resolution Pipeline

```text
+----------------------------------------------------------------------+
|  WidgetInstance (schemaVersion: 1)                                   |
|    label: Option<String>   (None = omit | Some("") = explicit hide)  |
|    options["label"]: Value (legacy v1 fallback for prefix widgets)   |
+----------------------------------+-----------------------------------+
                                   |
                                   v
+----------------------------------------------------------------------+
|  Widget Contract & Shared Helper (src/widgets/contract.rs + catalog) |
|    WidgetCapabilities.supports_label: bool                           |
|    Widget::default_label(&self, instance) -> &'static str            |
|                                                                      |
|    resolve_widget_label(widget, instance, globals):                  |
|      1. if effective_raw(instance, globals) -> None                  |
|      2. if let Some(raw) = &instance.label  -> sanitize_non_empty(raw)|
|      3. if let Some(raw) = options["label"] -> sanitize_non_empty(raw)|
|      4. else -> sanitize_non_empty(widget.default_label(instance))   |
+----------------------------------+-----------------------------------+
                                   |
             +---------------------+---------------------+
             v                                           v
+------------------------------+         +------------------------------+
|  33-Widget Catalog           |         |  TUI Property Inspector      |
|  - 27 data widgets:          |         |  - Common Styling:           |
|    supports_label = true     |         |    * label: [ctx (default)]  |
|    push_label_prefix(...)    |         |      / [(hidden)] / [custom] |
|  - 6 content/layout widgets: |         |    * [Reset label]           |
|    supports_label = false    |         |  - OptionText fix:           |
|    (tool_confirmation, link, |         |    remove key ONLY when      |
|     custom_text/symbol,      |         |    val == default            |
|     separator, flex_spacer)  |         +------------------------------+
+------------------------------+
```

## Decisions

### Decision 1: Dynamic `Widget::default_label` trait method and `supports_label` capability (D-001)
- **Choice:** Add `fn default_label(&self, _instance: &WidgetInstance) -> &'static str { "" }` on the `Widget` trait, add `pub supports_label: bool` to `WidgetCapabilities`, and provide shared helpers (`resolve_widget_label` and `push_label_prefix`) implementing `instance.label -> instance.options["label"] -> widget.default_label(instance)` with ASCII control-character sanitization and suppression under `effective_raw(instance, globals) == true`.
- **Rationale:** Both Wave 1 (`tokens` switching across `"tok"`, `"in"`, `"out"`, `"cached"`, `""`) and Wave 2 (`quota` switching across `"5h"`, `"7d"`, `"quota"`) need instance-aware defaults, and the TUI Inspector must query the exact same default to render `(default)` badges and distinguish explicit empty overrides (`Some("")`) from defaults (`None`).
- **Alternatives Considered:**
  - *Static `default_label: &'static str` field on `WidgetDescriptor`:* Cannot reflect instance options (`tokens.mode` or `quota.window`), forcing duplicated mode logic in the Inspector.
  - *Per-widget custom resolution without a shared helper:* Risks subtle divergence in `Some("")` handling, sanitization, or legacy `options.label` precedence.

### Decision 2: Complete 33-widget default label table and content-label boundaries (D-002)
- **Choice:** Classify all 33 built-in widgets deterministically:
  - **Non-empty defaults (`supports_label: true`, 5 widgets):**
    - `context_window`: `"ctx"` (retains `" left"` suffix only in `display: "remaining"` when `!raw_mode`)
    - `memory`: `"RAM"`
    - `subagents`: `"sub"`
    - `git_worktree`: `"wt"`
    - `tokens`: mode-aware — `"tok"` (`total`), `"in"` (`input`), `"out"` (`output`), `"cached"` (`cached`), and `""` (`split`, keeping inner `in:`/`out:` sub-tokens when `!raw_mode` and allowing an optional outer custom label prefix)
  - **Empty (`""`) default (`supports_label: true`, 22 data widgets):**
    - `agent_state`, `activity`, `tasks`, `modes`, `cycle_mode`, `sandbox`, `vim_mode`, `conversation_title`, `account`, `cli_version`, `session_info`, `session_clock`, `cwd`, `terminal_width`, `model`, `context_bar`, `quota` (Wave 1 interim `""` with explicit `WidgetInstance.label` support; Wave 2 upgrades `quota` to window-aware `"5h"` / `"7d"` / `"quota"` defaults), `cost`, `git_status`, `git_branch`, `git_changes`, `git_remote`.
    - For `cli_version`: default renders `v2.4.0` with no raw `payload.product` prefix; when `instance.label` is explicitly `Some(...)`, it takes precedence over opt-in `show_product` (while `show_product: true` remains backward-compatible when `label` is `None`).
    - For `quota` in Wave 1: if `instance.label` is `Some(...)` (or legacy `options.label` is set), emit the resolved label via the shared contract instead of the raw bucket key on single-bucket rendering while preserving existing Wave 5 tests until Wave 2's full quota overhaul.
  - **Primary content / structural layout (`supports_label: false`, 6 widgets):**
    - `tool_confirmation` (`options.label` = `"Alert Label"`, default `"CONFIRM"`, emitted as `OutputSpan::value` even in `raw` mode)
    - `link` (`options.label` = `"Visible Label"`, default `""`, emitted as clickable `OutputSpan::value` even in `raw` mode)
    - `custom_text`, `custom_symbol`, `separator`, `flex_spacer`
- **Rationale:** Preserves concise, readable defaults for ambiguous numeric/short widgets, eliminates hardcoded non-configurable prefixes across the catalog, and avoids breaking `raw` mode on content widgets whose primary text happens to be named `label`.
- **Alternatives Considered:**
  - *Routing `tool_confirmation` and `link` through `WidgetInstance.label`:* Conflicts with `raw = true` suppressing decorative labels and conflates prefix labels with primary content.
  - *Removing `tokens` split-mode `in:`/`out:` sub-labels:* Makes split token counts indistinguishable without `raw` mode.

### Decision 3: Retire per-widget `options.label` from Inspector for `context_window` and `session_clock` (D-003)
- **Choice:** Remove the `label` `OptionDescriptor` from `CONTEXT_WINDOW_OPTIONS` and `SESSION_CLOCK_OPTIONS` so the Inspector renders only the single Common Styling `label` row, while retaining runtime fallback to `instance.options["label"]` when `instance.label` is `None`. When the user edits or resets the Common Styling `label` in the Inspector, remove any legacy `instance.options["label"]` key so configuration normalizes cleanly to `WidgetInstance.label`. Keep `options.label` in `TOOL_CONFIRM_OPTIONS` and `LINK_OPTIONS`.
- **Rationale:** Prevents duplicate, conflicting "Label" inputs in the TUI Inspector while guaranteeing zero breakage for existing `schemaVersion: 1` config files.
- **Alternatives Considered:**
  - *Keeping `options.label` visible in Widget Options alongside Common Styling `label`:* Confusing UX with two competing text fields for the same visual slot.

### Decision 4: TUI Inspector Common Styling `label` + `[Reset label]` and universal `OptionText` fix (D-004)
- **Choice:**
  - In `src/tui/inspector.rs`, add `InspectorRow::CommonLabel` and `InspectorRow::CommonLabelReset` in the **Common Styling** section whenever `descriptor.capabilities.supports_label` is `true`, mirroring `[Clear fg]` / `[Clear bg]`.
  - Display state clearly in `CommonLabel`:
    - `instance.label == None` and no legacy `options["label"]`: `[<default> (default)]` when `default != ""` or `[(none)]` when `default == ""`.
    - Effective label explicitly empty (`Some("")` when `default != ""`): `[(hidden)]`.
    - Custom value (from `instance.label` or legacy `options["label"]`): `[<value>]`.
  - Opening text capture pre-fills `app.text_buffer` with the current effective label text. On commit:
    - Always remove legacy `instance.options.remove("label")` for label-capable widgets.
    - If `val == default` -> `instance.label = None`.
    - Else (including `val.is_empty()` when `!default.is_empty()`) -> `instance.label = Some(val)`.
  - Activating `CommonLabelReset` (`[Reset label]`) sets `instance.label = None` and removes `instance.options["label"]` via undoable `mutate_inspected_widget`.
  - Apply the exact same `val == default` persistence rule to `InspectorRow::OptionText` in `commit_text_capture` (remove option key only when `val == default`; otherwise store `Value::String(val)` including `""`).
- **Rationale:** Gives both keyboard and mouse users an unambiguous, discoverable way to distinguish "hide default label (`Some("")`)" from "reset to widget default (`None`)", and fixes empty-string persistence for all `OptionText` fields with non-empty defaults (such as `cli_version.prefix`).
- **Alternatives Considered:**
  - *Keyboard-only reset hotkey without an Inspector row:* Harder to discover and inconsistent with the mouse-clickable `[Clear fg]`/`[Clear bg]` controls.
  - *Fixing only `CommonLabel` and leaving `OptionText` unchanged:* Leaves `cli_version.prefix` unable to be cleared to `""` from the TUI.

### Decision 5: Atomic three-phase decomposition for Wave 1 (D-005)
- **Choice:** Split implementation into three sequential, independently testable Tier 3 phases under `epic-1-quota-labels-wave-1`:
  1. `epic-1-quota-labels-wave-1-phase-1-label-schema-and-contract` — `WidgetInstance.label` schema field + serde tests, `WidgetCapabilities.supports_label`, `Widget::default_label`, and shared label resolution/prefix helpers.
  2. `epic-1-quota-labels-wave-1-phase-2-catalog-label-migration` — Migrate all 33 built-in widgets across `src/widgets/catalog/*.rs`, retire duplicate `options.label` descriptors on `context_window`/`session_clock`, and add exhaustive catalog label tests.
  3. `epic-1-quota-labels-wave-1-phase-3-inspector-label-and-empty-override` — Add Common Styling `label` / `[Reset label]` rows and state badges in `src/tui/inspector.rs`, fix `commit_text_capture` empty-string persistence for `CommonLabel` and `OptionText`, and add Inspector unit & TUI E2E tests.
- **Rationale:** Keeps each phase small, focused on a single architectural layer (schema/contract -> catalog -> TUI Inspector), and verifiable with targeted `cargo test` commands before advancing.
- **Alternatives Considered:**
  - *Single phase for all of Wave 1:* Mixes schema, 33 widgets, and TUI state/input into one oversized diff.
  - *Splitting catalog migration into 5+ per-file phases:* Unnecessary overhead for uniform adoption of one shared helper.

## Risks / Trade-offs

- **[`WidgetInstance` struct literal tests across crates/tests may fail to compile when adding `label: Option<String>`]** → Prefer `WidgetInstance::new(...)` (already used across most tests) and update any struct-literal sites in Phase 1 so `cargo test` stays green at every phase boundary.
- **[`context_window` / `session_clock` option descriptor count or key assertions in existing TUI/catalog tests]** → Inspect and update affected tests in Phase 2/Phase 3 where they assert `CONTEXT_WINDOW_OPTIONS` / `SESSION_CLOCK_OPTIONS` contents or Inspector row counts.
- **[`tokens` mode switch in Inspector while `label` is `None`]** → Because `CommonLabel` queries `widget.default_label(instance)` dynamically on each render/commit, switching `tokens.mode` immediately updates the displayed `(default)` label in the Inspector without stale state.
- **[`quota` interim behavior in Wave 1 vs Wave 2]** → Keeping `quota`'s Wave 1 default as `""` (while honoring explicit `instance.label` overrides) keeps all Wave 5 `quota` tests intact during Wave 1 and gives Wave 2 a clean, settled label API to attach `"5h"` / `"7d"` / `"quota"` defaults.
