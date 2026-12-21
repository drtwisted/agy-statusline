# Spec Delta

## MODIFIED Requirements

### Requirement: Real-shape Antigravity mocks, live replay fixture, and preset preservation
Built-in `MockScenario` contexts SHALL expose Google Gemini Neon, Carbon, and Helium models alongside realistic 4-bucket Antigravity quota maps (`gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`), the replay fixture corpus SHALL preserve all 11 legacy fixtures plus `antigravity_live_quota.json`, and `Config::default()` SHALL remain unchanged while `detailed` showcases `quota`'s default `window: "5h"` output.

#### Scenario: Previewing and replaying live Antigravity quota payloads across mocks and CLI
- **WHEN** all five `MockScenario` states, the `detailed` preset, and `antigravity_live_quota.json` are rendered through the widget registry, layout engine, and piped CLI
- **THEN** all five Gemini mock scenarios select `gemini-5h` (preserving warning/critical quota states in `HighContext` and `Error`), targeted unit tests verify `3p-5h` routing for third-party models, `detailed` renders `"5h"` cleanly, and all 11 legacy fixtures continue passing regression checks
