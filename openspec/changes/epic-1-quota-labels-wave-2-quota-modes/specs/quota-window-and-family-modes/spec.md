# Spec Delta

## Purpose

Defines orthogonal rate-limit window filtering (`5h`, `weekly`, `any`), active-model family matching (`gemini-*` vs `3p-*`) with backward-compatible exact-ID fallback, single-mention human default labels, multi-bucket tag modes, real-shape mocks/fixtures, TUI Inspector option notices, and Wave 2's two-phase atomic decomposition.

## ADDED Requirements

### Requirement: Orthogonal quota window filtering with legacy fallback
The `quota` widget SHALL expose an orthogonal `window` option supporting `"5h"` (default), `"weekly"`, and `"any"`; it SHALL classify case-insensitive `-5h` and `-weekly`/`-7d` suffixes, bypass window filtering for `selection: "specific"`, hide as `no_data` when a windowed payload lacks the requested window, and retain all buckets when no key carries a recognized window suffix.

#### Scenario: Filtering windowed payloads across 5h, weekly, any, and missing windows
- **WHEN** `quota` evaluates a payload containing `gemini-5h`, `gemini-weekly`, `3p-5h`, and `3p-weekly` under `window: "5h"`, `window: "weekly"`, `window: "any"`, and evaluates a payload containing only `gemini-weekly` under `window: "5h"`
- **THEN** `"5h"` restricts candidates to `*-5h`, `"weekly"` restricts candidates to `*-weekly`/`*-7d`, `"any"` includes all buckets, and the missing-5h windowed payload returns `Hidden` (`no_data`) instead of showing weekly quota under a `"5h"` label

#### Scenario: Preserving legacy windowless payloads and specific bucket lookup
- **WHEN** `quota` renders a legacy payload with only exact-model-ID keys (such as `claude-opus-4-1`, `gemini-2.5-pro`) under default `window: "5h"`, or renders a windowed payload with `selection: "specific"` and `bucket: "gemini-weekly"` while `window: "5h"`
- **THEN** the legacy payload retains all buckets without hiding, and `selection: "specific"` resolves `"gemini-weekly"` directly regardless of `window`

### Requirement: Active-model family matching with deterministic fallback
Under `selection: "active_model"`, the `quota` widget SHALL first match exact or case-insensitive `payload.model.id` keys within the candidate pool, then classify `model.id` (falling back to `model.display_name`) into the `"gemini"` family when it contains `"gemini"` (case-insensitive) or `"3p"` for any other non-empty model string, and finally fall back to the lowest-remaining non-disabled bucket deterministically.

#### Scenario: Resolving Gemini and 3P models against live Antigravity quota buckets
- **WHEN** `quota` renders with `selection: "active_model"` and `window: "5h"` for `model.id: "Gemini 4 Hydrogen (Low)"` versus `model.id: "claude-opus-4-1"` against buckets `{gemini-5h, gemini-weekly, 3p-5h, 3p-weekly}`
- **THEN** the Gemini model selects `gemini-5h` and the Claude model selects `3p-5h` cleanly without falling back to unrelated buckets

#### Scenario: Selecting the tightest active-family bucket under window any
- **WHEN** `quota` renders with `selection: "active_model"` and `window: "any"` for a Gemini model with `gemini-5h` at `79.4%` and `gemini-weekly` at `75.7%`
- **THEN** it selects `gemini-weekly` (`75.7%`), choosing the lowest-remaining non-disabled bucket within the active model's family

#### Scenario: Falling back deterministically when model metadata is absent
- **WHEN** `quota` renders with `selection: "active_model"` and `payload.model` is omitted
- **THEN** it falls back to the lowest-remaining non-disabled bucket in the filtered window candidate pool with deterministic key tie-breaking

### Requirement: Single-mention human default labels and show_bucket_name modes
`QuotaWidget::default_label` SHALL return `"5h"` for `window: "5h"` and `"7d"` for `window: "weekly"` across `active_model`, `lowest_remaining`, and `all` modes, `""` for `all` with `window: "any"`, `"quota"` for single-bucket `window: "any"`, and suffix-derived `"5h"`/`"7d"`/`"quota"` for `specific`; `show_bucket_name` SHALL support `"auto"`, `"human"`, `"raw"` (aliasing legacy `"always"`), and `"never"`, never leaking raw JSON keys by default.

#### Scenario: Rendering single-mention default labels and family-only tags in all mode
- **WHEN** `quota` renders a live 4-bucket Antigravity payload with `selection: "all"` and default `show_bucket_name: "auto"` under `window: "5h"`, `window: "weekly"`, `window: "any"`, and `window: "5h"` with `label: ""`
- **THEN** `window: "5h"` emits outer label `"5h"` once with family-only tags (`5h 3P 100% | Gemini 79.4% (0s)`), `window: "weekly"` emits `"7d"` once with family-only tags, `window: "any"` omits the outer label and emits `<Family> <Window>` tags (`3P 5h ... | Gemini 5h ...`), and `label: ""` hides the outer `"5h"` prefix cleanly

#### Scenario: Switching show_bucket_name across auto, human, raw, legacy always, and never
- **WHEN** `quota` renders single-bucket and multi-bucket selections under `show_bucket_name` set to `"auto"`, `"human"`, `"raw"`, legacy `"always"`, and `"never"`
- **THEN** `"auto"` omits per-bucket tags on single buckets (even on fallback) and uses humanized tags in `"all"`, `"human"` always emits full humanized `<Family> <Window>` tags, `"raw"` and legacy `"always"` emit raw sanitized keys with `": "`, and `"never"` suppresses per-bucket tags everywhere

### Requirement: Real-shape Antigravity mocks, live replay fixture, and preset preservation
Built-in `MockScenario` contexts SHALL expose realistic 4-bucket Antigravity quota maps (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`), the replay fixture corpus SHALL add a 12th canonical fixture `antigravity_live_quota.json` while preserving all 11 legacy fixtures, and `Config::default()` SHALL remain unchanged while the `detailed` preset showcases `quota`'s default `window: "5h"` output.

#### Scenario: Previewing and replaying live Antigravity quota payloads across mocks and CLI
- **WHEN** all five `MockScenario` states, the `detailed` preset, and `antigravity_live_quota.json` are rendered through the widget registry, layout engine, and piped CLI
- **THEN** Gemini scenarios select `gemini-5h`, Claude scenarios select `3p-5h`, `detailed` renders the `"5h"` default label cleanly, and all 11 legacy fixtures continue to pass regression checks

### Requirement: Wave 2 two-phase atomic decomposition
`epic-1-quota-labels-wave-2-quota-modes` SHALL decompose into two sequential atomic Tier 3 phase handoffs named `epic-1-quota-labels-wave-2-phase-1-quota-window-family-and-labels` and `epic-1-quota-labels-wave-2-phase-2-mocks-fixtures-presets-and-e2e`.

#### Scenario: Reviewing scaffolded Wave 2 Tier 3 phase handoffs
- **WHEN** Tier 2 planning for `epic-1-quota-labels-wave-2-quota-modes` completes
- **THEN** both phase directories exist as proposal-only handoffs (`isPlanningComplete: false`) referencing `openspec/changes/epic-1-quota-labels-wave-2-quota-modes/` in dependency order
