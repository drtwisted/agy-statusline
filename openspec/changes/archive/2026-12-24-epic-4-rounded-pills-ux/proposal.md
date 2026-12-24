# Proposal

## Why

The workbench TUI already introduced Option A rounded borders and soft pills (`epic-3-ux-and-agents`), yet rounded Nerd Font pill caps (`U+E0B6` / `U+E0B4`) and form layouts remain inconsistent: `soft_pill_spans` pads extra spaces *inside* the caps (`cap + " label " + cap`), most active selectors (Gallery widget category tabs, Color Picker tabs and swatches, Themes kind tabs and apply scope, Mock scenario badge, Title/Bar Ref switch, preview toolbar buttons `+Line`/`-Line`/`Clone`/`Clear`, Import/Export and Welcome selectors) omit rounded caps altogether, selected action buttons in dialogs and list views merely slap a rectangular background onto `( Label )` instead of becoming rounded-capped pills, selected list rows terminate in a hard rectangular block instead of a right-side rounded cap, form rows render inline `Label: <control>` instead of the Option A mockup layout (flush-left labels and flush-right controls), and accumulated Option A UI/UX conventions live scattered across historical specs and code rather than a durable guideline set that subsequent implementers automatically follow.

## What Changes

- Establish the Tier 1 epic (`epic-4-rounded-pills-ux`) governing tight Nerd Font rounded pill caps, full-width right-capped selected item highlights, and canonical UI/UX guideline codification across the repository and OpenSpec workflow.
- Lock the epic scope partition grounded in the existing `src/tui/` architecture (`style.rs`, `icons.rs`, `chrome.rs`, `layout.rs`, `gallery.rs`, `themes.rs`, `color_picker.rs`, `inspector.rs`, `settings.rs`, `host_tab.rs`, `welcome.rs`, `dialogs.rs`):
  - **In-Scope:**
    - **Tight Rounded Pill Caps (No Extra Inner Spaces):** Update `soft_pill_spans` and `soft_pill_width` so Nerd Font capped pills render `<U+E0B6><label><U+E0B4>` (width `display_width(label) + 2`), matching the exact cell width of the UTF-8 fallback `" <label> "` with zero extra inner whitespace and zero horizontal jitter between active and inactive states.
    - **Uniform Rounded Caps Across All Active Selectors, Toolbar Buttons, Swatch Chips & Badges:** Apply tight `U+E0B6`/`U+E0B4` caps (when Nerd Font is enabled) across:
      - Top navigation strip active tabs, `1` focus pill, active `Settings` pill, and `ACTIVE`/`SWAP`/`PLACE`/`PREVIEW` header badges.
      - Preview toolbar (`4 Live Preview` / `4 Title Preview`): Mock scenario selector badge, `Title Ref` / `Bar Ref` switch pill, and all preview toolbar buttons (`+Line`, `-Line`, `Clone`, `Clear` and compact forms).
      - Widget Gallery category filter tabs (`All`, `Agent`, `Modes`, `Session`, `Host`, `Model`, `Budget`, `Git`, `Layout`) and `ACTIVE` tile badge.
      - Visual Color Picker modal tab strip (`Swatches`, `256 Grid`, `Truecolor`) and swatch chips.
      - Themes tab kind filter tabs (`All`, `Layout`, `Color`, `Compound`) and apply scope selector (`Both`, `Status Line`, `Window Title`).
      - Remaining solid-fill active selectors and chips across the TUI (Import/Export `Mode` & `Import Mode`, Welcome `Starter Preset` & `Starter Color` selector pills, Window Title strip widget chips), with explicit `cap_bg` blending when a capped pill sits inside a `Color::DarkGray` selected row.
    - **Selected Action Buttons as Tight Rounded-Capped Pills:** Replace plain background-highlighted `( Label )` buttons with tight rounded-capped pills (`<U+E0B6>Label<U+E0B4>` under Nerd Font ON; `" Label "` solid pill under Nerd Font OFF, dropping parentheses when selected and blending `cap_bg` inside selected rows) across both modal dialog action rows (`Quit Guard`, `Import/Export`, `F8 Corrupt Overwrite`, `Host Force Overwrite`, `Help`) and selected list action-button rows (`Inspector`, `Settings`, `Host`, `Welcome`), while keeping *unselected* action buttons as unboxed `( Label )`.
    - **Full-Width Right-Capped Selected Item Highlights:** Introduce a shared selected-row highlight primitive (`src/tui/style.rs`) that fills `0..(width - 1)` with `Color::DarkGray`, applies contrast lifting (`lift_selected_row_contrast`), and places `U+E0B4` (`fg: DarkGray, bg: Reset`) on the final column (`width - 1`) when Nerd Font is enabled (falling back to a clean full-width rectangular highlight when Nerd Font is Off), rolled out consistently across Property Inspector, Settings, Themes, Host, Welcome, and Import/Export dialog rows.
    - **Split-Edge Form Row Alignment (Flush-Left Labels, Flush-Right Controls):** Introduce a shared form-row layout primitive (`src/tui/style.rs`) aligning property labels flush-left and interactive controls/values (switches, steppers, color swatches + `( Pick )` / `( × )`, text values, tri-state indicators) flush-right across Property Inspector, Settings, Welcome, Host, and Dialog form rows—leaving room for the right-side selection cap on selected rows and compacting gracefully on narrow viewports (`40x12`) with exact mouse hit-rect alignment.
    - **Three-Layer UI/UX Guideline Codification:** Capture both the new rules (tight rounded caps, selected rounded-capped buttons, right-capped row highlights, split-edge flush-left/flush-right form alignment, nested `cap_bg` blending, selected-row contrast lifting) and all existing Option A TUI guidelines (rounded borders, zero square-bracket chrome, unboxed `( action )` unselected pills, `‹ ›` steppers, `·` dividers/footers, semantic color-coded switches/check-circles/tri-state `◐`, 1-cell BMP PUA Nerd Font + UTF-8 fallback parity, viewport responsiveness `160x45`..`40x12`, mouse hit-rect parity, non-destructive live preview & single-undo discipline) across:
      1. `openspec/specs/tui-rounded-design-system/spec.md` (normative durable spec),
      2. Repo-root `AGENTS.md` (and optional detailed reference doc if warranted) so every coding agent automatically loads the UI/UX rules, and
      3. `openspec/config.yaml` (`context` and artifact `rules`) so every future OpenSpec proposal, spec, design, and task enforces alignment automatically.
  - **Deferred (behind clean extension seams):**
    - User-configurable pill cap shapes (e.g., powerline triangles or angled slashes in TUI chrome) — preserved behind `TuiIcons::{pill_left, pill_right}`.
    - Converting *unselected* unboxed transparent `( action )` text pills (`( ✓ Apply )`, `( × Close )`, `( × Cancel )`) to solid-fill capped pills — preserved behind `action_pill_span` if revisited later.
    - Custom TUI chrome color themes (replacing ratatui `Cyan`/`Green`/`DarkGray` chrome tokens) — preserved behind centralized helpers in `src/tui/style.rs`.
  - **Dropped:**
    - Rendering BMP PUA rounded caps (`U+E0B6`/`U+E0B4`) unconditionally when Nerd Font mode is `Off` (would violate the PUA-free UTF-8 baseline guarantee).
    - Extra padding spaces inside rounded pill caps (`<cap> <label> <cap>`).
    - Content-hugging ragged-right selected-row highlights.
  - **Deferred Technical Decisions:**
    - Exact `soft_pill_spans` / `soft_pill_spans_on_bg` API ergonomics, handling of `mock_badge_rect` fixed centering vs dynamic pill width, narrow-width (`40x12`) clamping for capped `ref_toggle_rect` and toolbar buttons, selected-button horizontal width transition (`( Label )` vs `<capL>Label<capR>`) and hit-rect stability, and split-edge form-row minimum gap/truncation rules (including right-aligned color clear hit rects and stepper split-click bounds) (resolved in Wave 1).
    - Exact structure and conciseness budget of repo-root `AGENTS.md` vs companion `docs/tui-ux-guidelines.md`, exact `openspec/config.yaml` `context`/`rules` wording, and checklist/guardrail coverage for future implementers and verifiers (resolved in Wave 2).
- Define a **3-tier OpenSpec planning cascade**:
  1. This root epic change (`epic-4-rounded-pills-ux`)
  2. Two dependency-ordered **Wave Investigation OpenSpec handoffs**:
     - `epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights`
     - `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines`
  3. Atomic **Phase Implementation OpenSpec changes** generated just-in-time by each wave, strictly named `epic-4-rounded-pills-ux-wave-<W>-phase-<P>-<phase-slug>`.

## Capabilities

### New Capabilities
- `tui-rounded-pills-roadmap`: Cross-cutting contract for tight Nerd Font rounded pill caps (`U+E0B6`/`U+E0B4` with no extra inner spaces and `label + 2` width parity), uniform cap coverage across all solid-fill active selectors, toolbar buttons, swatch chips, and badges, full-width right-capped selected item highlights (`U+E0B4` on the final column with contrast lifting and nested `cap_bg` blending), Nerd Font Off UTF-8 fallback parity, three-layer UI/UX guideline codification (`openspec/specs/`, `AGENTS.md`, `openspec/config.yaml`), and the `epic-4-rounded-pills-ux` Wave-to-Phase cascade convention.

### Modified Capabilities

## Impact

- Creates the `epic-4-rounded-pills-ux` OpenSpec planning hierarchy in `openspec/changes/`.
- Produces 2 downstream proposal-only Wave Investigation handoffs:
  - `epic-4-rounded-pills-ux-wave-1-rounded-caps-and-highlights`
  - `epic-4-rounded-pills-ux-wave-2-tui-ux-guidelines`
- Downstream Wave 1 phases will modify `src/tui/` (`style.rs`, `layout.rs`, `chrome.rs`, `gallery.rs`, `themes.rs`, `color_picker.rs`, `inspector.rs`, `settings.rs`, `host_tab.rs`, `welcome.rs`, `dialogs.rs`) and TUI unit/integration/E2E tests via `apply-wave`.
- Downstream Wave 2 phases will update `openspec/specs/tui-rounded-design-system/spec.md`, `openspec/config.yaml`, repo-root `AGENTS.md` (and companion UX guideline doc if decided in Wave 2), and `src/tui/style.rs` rustdoc via `apply-wave`.
