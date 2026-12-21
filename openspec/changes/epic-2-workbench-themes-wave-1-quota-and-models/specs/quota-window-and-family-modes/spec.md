# Spec Delta

## MODIFIED Requirements

### Requirement: Orthogonal quota window filtering with legacy fallback
The `quota` widget SHALL expose `window` (`"5h"` default, `"weekly"`, `"any"`), classify case-insensitive `5h`/`5hr`/`5hour` and `weekly`/`7d`/`week` tokens across delimiters (`-`, `_`, `/`, `:`, space), bare keys, and optional bucket metadata (`window`/`period`/`interval`), bypass filtering for `selection: "specific"`, and prevent `window: "5h"` from selecting any bucket with `reset_in_seconds > 18_000`.

#### Scenario: Filtering windowed payloads across 5h, weekly, any, and missing windows
- **WHEN** `quota` evaluates a payload containing `gemini-5h`, `gemini-weekly`, `3p-5h`, and `3p-weekly` (or underscored/delimited/metadata-tagged equivalents) under `window: "5h"`, `window: "weekly"`, `window: "any"`, and evaluates a payload containing only `gemini-weekly` under `window: "5h"`
- **THEN** `"5h"` restricts candidates to 5-hour buckets whose `reset_in_seconds` is absent or `<= 18_000`, `"weekly"` restricts candidates to weekly buckets, `"any"` includes all buckets, and the missing-5h windowed payload returns `Hidden` (`no_data`) instead of showing weekly quota under a `"5h"` label

#### Scenario: Preserving legacy windowless payloads and specific bucket lookup
- **WHEN** `quota` renders a legacy payload with only exact-model-ID keys (such as `claude-opus-4-1`, `gemini-2.5-pro` with `reset_in_seconds <= 18_000` or `None`) under default `window: "5h"`, renders a windowless payload containing a `reset_in_seconds: 432_000` bucket under `window: "5h"` vs. `"weekly"`, or renders `selection: "specific"` with `bucket: "gemini-weekly"` while `window: "5h"`
- **THEN** legacy `<= 18_000s` (and `None`) buckets remain eligible without hiding, the `432_000s` bucket is excluded under `window: "5h"` (hiding as `no_data` if no `<= 18_000s` bucket exists) and preferred under `window: "weekly"`, and `selection: "specific"` resolves `"gemini-weekly"` directly regardless of `window`

### Requirement: Active-model family matching with deterministic fallback
Under `selection: "active_model"`, `quota` SHALL match exact or case-insensitive `payload.model.id` keys first, then classify `model.id` (falling back to `model.display_name`) into `"gemini"` when containing `"gemini"`, `"neon"`, `"carbon"`, `"helium"`, or `"hydrogen"` (case-insensitive) or `"3p"` otherwise, matching family prefixes across `-`, `_`, `/`, and `:` delimiters before falling back to lowest remaining.

#### Scenario: Resolving Gemini and 3P models against live Antigravity quota buckets
- **WHEN** `quota` renders with `selection: "active_model"` and `window: "5h"` for `"Gemini 4 Hydrogen (Low)"`, `"Gemini Neon"`, `"carbon-medium"`, and `"claude-opus-4-1"` against hyphenated (`gemini-5h`, `3p-5h`) or underscored (`gemini_5h`, `3p_5h`) buckets
- **THEN** every Gemini/Neon/Carbon/Helium/Hydrogen model selects the `gemini` 5h bucket and the Claude model selects the `3p` 5h bucket cleanly without falling back to unrelated buckets

#### Scenario: Selecting the tightest active-family bucket under window any
- **WHEN** `quota` renders with `selection: "active_model"` and `window: "any"` for a Gemini model with `gemini-5h` at `79.4%` and `gemini-weekly` at `75.7%`
- **THEN** it selects `gemini-weekly` (`75.7%`), choosing the lowest-remaining non-disabled bucket within the active model's family

#### Scenario: Falling back deterministically when model metadata is absent
- **WHEN** `quota` renders with `selection: "active_model"` and `payload.model` is omitted
- **THEN** it falls back to the lowest-remaining non-disabled bucket in the filtered window candidate pool with deterministic key tie-breaking

### Requirement: Real-shape Antigravity mocks, live replay fixture, and preset preservation
Built-in `MockScenario` contexts SHALL expose Google Gemini Neon, Carbon, and Helium models alongside realistic 4-bucket Antigravity quota maps (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`), the replay fixture corpus SHALL preserve all 11 legacy fixtures plus `antigravity_live_quota.json`, and `Config::default()` SHALL remain unchanged while `detailed` showcases `quota`'s default `window: "5h"` output.

#### Scenario: Previewing and replaying live Antigravity quota payloads across mocks and CLI
- **WHEN** all five `MockScenario` states, the `detailed` preset, and `antigravity_live_quota.json` are rendered through the widget registry, layout engine, and piped CLI
- **THEN** all five Gemini mock scenarios select `gemini-5h` (preserving warning/critical quota states in `HighContext` and `Error`), targeted unit tests verify `3p-5h` routing for third-party models, `detailed` renders `"5h"` cleanly, and all 11 legacy fixtures continue passing regression checks
