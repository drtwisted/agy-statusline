# Design

## Context

See `proposal.md` for motivation and scope triage.

Today in `agy-statusline`:
- `WidgetInstance` (`src/config/schema.rs`) defines common visual fields (`fg`, `bg`, `bold`, `dim`, `dim_parens`, `raw`, `merge`, `number_format`, `hide_when`, `priority`, `options`) with no universal `label` field.
- Only 4 of 33 built-in widgets expose a per-widget `options.label` (`context_window`, `session_clock`, `tool_confirmation`, `link`), while other widgets either hardcode static prefixes/suffixes (`RAM `, `sub `, `wt `, `tok `, `in:`, `out:`, ` left`, `c`) or leak raw JSON payload keys (`quota` prints `bucket.key`, `cli_version` prints `payload.product`).
- In `src/tui/inspector.rs`, committing an empty `OptionText` buffer removes the key from `instance.options`, which makes it impossible to clear a non-empty default label from the TUI.
- Real Antigravity CLI `stdin` payloads (`agy-stdin.json`) report family+window quota keys (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`) alongside display-style `model.id` strings (`"Gemini 4 Hydrogen (High)"`), causing `QuotaWidget`'s exact `model.id` lookup to miss and fall back to `lowest_remaining` (often `gemini-weekly`).

## Goals / Non-Goals

**Goals:**
- Establish a single, backward-compatible widget label contract (`WidgetInstance.label`) across schema, widget catalog, renderer/spans, and TUI Inspector.
- Eliminate raw payload key leaks and non-configurable hardcoded labels across built-in widgets while preserving short, readable out-of-the-box defaults.
- Support real Antigravity CLI 5-hour and weekly quota limits inside the existing `quota` widget via orthogonal `window` and active-model family matching.
- Decompose delivery cleanly into two sequential Tier 2 Wave investigations so Wave 2 builds directly on Wave 1's settled label contract.

**Non-Goals:**
- Breaking `schemaVersion: 1` compatibility or removing support for legacy `options.label` or legacy exact-model-ID `quota` payloads.
- Adding a full format-template language (e.g., `"{label} {value} ({reset})"`) in this epic.
- Adding standalone `quota_5h` / `quota_weekly` widget types, `used %` inversion, or inline progress bars to `quota` in this epic.

## Architecture & Wave Boundaries

```text
+-----------------------------------------------------------------------+
|                    epic-1-quota-labels (Tier 1)                       |
+-----------------------------------------------------------------------+
         |                                              |
         v                                              v
+-----------------------------------+   +-------------------------------+
| Wave 1: widget-labels             |   | Wave 2: quota-modes           |
| epic-1-quota-labels-wave-1-       |   | epic-1-quota-labels-wave-2-   |
|   widget-labels                   |   |   quota-modes                 |
+-----------------------------------+   +-------------------------------+
| - WidgetInstance.label (schema)   |   | Depends on Wave 1 label API   |
| - Shared label resolution helper  |-->| - Quota `window` (5h/weekly/  |
|   (label > options.label > def)   |   |   any) + Gemini/3P family     |
| - TUI Inspector Common Styling    |   |   matching & exact fallback   |
|   + empty-string persistence fix  |   | - Human quota labels ("5h",   |
| - 33-widget catalog label audit   |   |   "7d", "quota")              |
|   (remove raw leaks & hardcodes)  |   | - Real-shape mocks & fixtures |
|                                   |   | - Presets, TUI & E2E tests    |
+-----------------------------------+   +-------------------------------+
```

## Decisions

### Decision 1: Short human default labels with explicit empty-string hide (D-001)
- **Choice:** Widgets declare short human-readable default labels (or `""` where value-only is clearest) that users can override to any string or clear to `""` to hide without turning on `raw`. Raw JSON payload keys are never printed by default.
- **Rationale:** Keeps default status bars immediately legible (e.g., `5h 78.7% (9m)`, `ctx 25.2%`, `RAM 8.0/16.0 GiB`) while giving users full control to rename or strip labels cleanly.
- **Alternatives Considered:**
  - *Value-only by default with opt-in label:* Cleaner on minimal setups, but ambiguous when showing multiple percentages (`25.2%` vs `78.7%`) out of the box.
  - *Full format template strings:* Maximum flexibility, but heavier TUI UX and documentation overhead; kept as a clean future extension seam.

### Decision 2: Universal `WidgetInstance.label` with `options.label` fallback (D-002)
- **Choice:** Add `pub label: Option<String>` to `WidgetInstance` (serialized only when `Some(...)`, including `Some("")`), exposed in TUI Inspector "Common Styling" for every widget, resolved with precedence `instance.label` -> legacy `instance.options["label"]` -> widget's short human default.
- **Rationale:** Provides uniform label configuration across all 33 built-in widgets (and v2 custom widgets) in one predictable Inspector section while preserving backward compatibility for existing configs using `options.label`.
- **Alternatives Considered:**
  - *Per-widget `options.label` only:* Avoids touching `WidgetInstance`, but forces duplicating `OptionDescriptor` boilerplate across widgets and leaves widgets like `model` or `cost` without uniform label support.

### Decision 3: Orthogonal `window` option & family matching inside `quota` (D-003)
- **Choice:** Keep 5-hour and weekly rate limits inside the existing `quota` widget by adding an orthogonal `window` option (`"5h"` default, `"weekly"`, `"any"`) and active-model family matching (`gemini-*` vs `3p-*`, with backward-compatible exact `model.id` fallback), while retaining remaining percentage/amount and optional reset countdown rendering.
- **Rationale:** Matches real Antigravity CLI payloads (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`) cleanly, composes with all four existing `selection` modes (`active_model`, `lowest_remaining`, `specific`, `all`), and avoids inflating the widget catalog with near-duplicate widget types.
- **Alternatives Considered:**
  - *Dedicated `quota_5h` / `quota_weekly` widget types:* Faster one-click discovery in the gallery, but duplicates all quota options and severity logic.
  - *Adding `used %` and inline progress bar modes:* Useful later, but expands scope unnecessarily for this epic; cleanly additive later.

### Decision 4: Two-wave sequential decomposition under `epic-1-quota-labels` (D-004)
- **Choice:** Split delivery into:
  1. `epic-1-quota-labels-wave-1-widget-labels` (universal `WidgetInstance.label`, Inspector empty-string fix, catalog-wide label audit)
  2. `epic-1-quota-labels-wave-2-quota-modes` (`quota` `window`/family modes, human default labels, real-shape mocks/fixtures, presets, TUI & E2E verification)
- **Rationale:** Wave 2's quota human labels (`"5h"`, `"7d"`, `"quota"`) and Inspector editing rely directly on Wave 1's label resolution contract and empty-string persistence fix. Separating them keeps each wave small, independently reviewable, and cleanly decomposable into 2–3 Tier 3 phases.
- **Alternatives Considered:**
  - *Single monolithic wave:* Mixes schema/TUI/33-widget label migration with quota bucket resolution and fixture/preset overhauls.
  - *Legacy `wave-9-*` naming:* Violates the current `epic-<E>-<short-name>` -> `<epic>-wave-<W>-*` naming contract.

## Risks / Trade-offs

- **[Existing snapshots/tests assert legacy hardcoded labels or legacy mock quota keys]** → Wave 1 and Wave 2 preserve backward-compatible fallback paths (`options.label`, exact `model.id` matching) and explicitly scope test/golden updates per phase.
- **[`WidgetInstance.label = Some("")` could be accidentally stripped by serde or Inspector save logic]** → Use `skip_serializing_if = "Option::is_none"` (never skip empty strings inside `Some`) and explicitly fix `commit_text_capture` in Wave 1 with dedicated round-trip tests.
- **[Model-family heuristic might misclassify novel third-party or Gemini model strings]** → Resolve exact classification and fallback precedence explicitly in Wave 2 before coding, always keeping deterministic fallback to exact `model.id` and lowest-remaining in the selected window.
- **[`tokens` split mode has multiple inner sub-labels (`in:`, `out:`, `cached:`)]** → Decide in Wave 1 how `WidgetInstance.label` interacts with composite sub-labels (e.g., outer prefix label vs inner format tokens) without breaking `raw` mode.

## Open Questions (Deferred to Specific Waves)

- **Deferred to Wave 1 (`epic-1-quota-labels-wave-1-widget-labels`):**
  1. Exact default label table across all 33 built-in widgets (including whether `tokens` split mode keeps inner `in:`/`out:` tokens alongside an optional outer label, and how `tool_confirmation` / `link` / `custom_text` interact with `WidgetInstance.label`).
  2. Whether `WidgetDescriptor` gains a static `default_label: &'static str` field or widgets resolve dynamic mode-aware defaults (e.g., `quota` returning `"5h"` vs `"7d"` based on `window`) through a shared helper/trait method.
  3. Exact TUI Inspector UX for resetting a customized `label` back to default (`None`) vs clearing to empty (`Some("")`).
- **Deferred to Wave 2 (`epic-1-quota-labels-wave-2-quota-modes`):**
  1. Exact model-family classification rules (`gemini-*` vs `3p-*` vs unknown/missing `model.id`) and window suffix parsing (`-5h`, `-weekly`, future suffixes).
  2. Human label rendering in `selection: "all"` mode when multiple buckets appear on one line (e.g., shortened family/window tags vs raw keys vs `show_bucket_name` interaction).
  3. Whether `Config::default()` or built-in presets should update their `quota` widget instances to showcase `window: "5h"`.
