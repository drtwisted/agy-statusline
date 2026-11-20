# Proposal

## Why

The widget catalog is the heart of `agy-statusline`: it translates Antigravity-native signals, Git metadata, and utility elements into renderable segments, while also supplying self-describing metadata, live property schemas, and realistic mock previews that power the Round 8 live-workbench TUI.

## What Changes

- **Round 5 Investigation Scope (Element 5 — Widget System & Built-in Catalog):**
  - Design the **Widget Contract & Registry**:
    - Unified widget interface: unique ID, display name, category, search keywords, declared data dependencies (for lazy collection in Round 3), typed option schema (so Round 8's Inspector renders live controls cleanly), conditional hide predicates (`E7`), plain-text vs. styled rendering output (so every widget works in both `statusLine` and `--title`), and mock preview providers across Antigravity states.
  - Specify the **v1 Built-in Widget Catalog**:
    - **Antigravity-Native (`A1`–`A13`):** Agent State (`A1`), Tool Confirmation Alert (`A2`), Model & Effort (`A3`), Context Window & % (`A4`), Context Progress Bar (`A5`), Token Counts (`A6`), Quota & Reset Timers (`A7`), Session Cost (`A8`), Active Agent & Multi-Agent Activity (`A9`: active agent, subagents, tasks, artifacts, pending inputs), Modes & Flags (`A10`: cycle mode, sandbox, vim), Account & Session Info (`A11`: email, plan tier, conversation title/id, CLI version), Current Working Dir (`A12`: `~`, fish-style, segments, project vs current dir), Terminal Width (`A13`).
    - **Transcript (`B1`):** Session Clock (elapsed time from line-1 peek).
    - **Git (`C1`–`C3`):** Core Git (`C1`), Git Worktree (`C2`), Git Remotes + OSC 8 links (`C3`).
    - **Custom, Layout & System (`D1`–`D3`, `D5`):** Custom Text & Custom Symbol (`D1`), Manual & Flex Separators (`D2`), Clickable Link (`D3`), System Memory Usage (`D5`).
  - Design **Conditional Hiding (`E7`)**: unified hide checklist per widget family (`zero`, `no-vcs`, `no-data`, `empty`, `default-value`, `idle`, `merge-target-hidden`).
  - Design **Mock State Scenarios**: canonical sample payloads (`idle`, `working`, `tool_confirm`, `high_context`, `error`) so both the Gallery tiles and bottom Status/Title bars preview accurately in Round 8.
  - Keep registry extension points clean for v2 widgets (`B2`–`B5`, `C4` Git PR/CI, `D4` Custom Command).
- **Handoff Output:** This investigation change will decompose its work into atomic implementation OpenSpec changes named `round-5-phase-<number>-<phase-title>`.

## Capabilities

### New Capabilities
- `widget-system`: Pluggable widget interface, option metadata for TUI inspection, conditional hiding rules, mock preview scenarios, and the complete v1 Antigravity/Git/utility widget catalog.

### Modified Capabilities

## Impact

- Parent architecture reference: `openspec/changes/agy-statusline-architecture/`.
- Depends on: Rounds 1 (stack), 2 (config schema), and 3 (data context/collectors).
- Consumed by: Rounds 6 (Layout & Rendering Engine) and 8 (Interactive Workbench TUI Gallery & Inspector).
- **Open Questions to Investigate:**
  1. Granularity of composite families (`A6`, `A9`, `A10`, `A11`, `C1`–`C3`): which signals should be standalone widgets vs. configurable modes/sub-fields of one widget so the gallery stays scannable?
  2. How should widget option schemas be declared so Round 8's Inspector can edit them generically (booleans, enums, numbers, colors, glyphs, hide checklists) without bespoke UI code for every widget?
  3. How should `A7` (Quota) handle dynamic/unknown bucket IDs in Antigravity's `quota` map (e.g. "auto/lowest remaining", "specific bucket", "all buckets")?
  4. Which widgets support clickable OSC 8 hyperlinks (`C1`, `C3`, `D3`) and how do those degrade cleanly in `--title` plain-text mode?
