# Design

## Context

See `proposal.md` for motivation and parent architecture context in `openspec/changes/agy-statusline-architecture/`.

`agy-statusline` must operate as a single unified binary serving two contrasting workloads:
1. **Piped render mode** (`statusLine` and `--title`): spawned by Antigravity CLI via `sh -c` (`cmd /c` on Windows) up to once every 300ms, hard-timed-out at 5s, with a 30-consecutive-non-zero-exit circuit breaker.
2. **Interactive Live Workbench TUI**: split-pane mouse-and-keyboard visual configurator with a multi-column live-preview widget gallery, live property inspector, bottom clickable status bar preview, and top window title preview.

Local environment inspection confirms `rustc 1.92.0` and `cargo` are installed on the development machine alongside `bun 1.3.14` and `node v23.9.0`. The stakeholder has locked in **Rust + Ratatui + Crossterm** as the implementation stack and selected **GitHub Releases + curl/PowerShell installer**, **Homebrew tap/formula**, and **`cargo install`** as the v1 distribution channels.

## Goals / Non-Goals

**Goals:**
- Lock in the Rust toolchain, crate structure, module boundaries (mapping 1:1 to Rounds 2–8), and shared core dependencies so Rounds 2–8 design against concrete types and crates.
- Guarantee `<20ms` p95 piped cold-start latency (targeting ~2–5ms) and strict isolation between piped mode and TUI terminal setup.
- Establish a deterministic Payload Replay, Visual/Width Snapshot, Headless TUI Backend, and Cold-Start Benchmark harness in Round 1 before any feature round writes code.
- Define a reproducible cross-platform release pipeline targeting macOS (arm64/x64), Linux (musl x64/arm64), and Windows (MSVC x64).
- Decompose Round 1 into 3 atomic Phase Implementation OpenSpec changes (`round-1-phase-1-*` through `round-1-phase-3-*`).

**Non-Goals:**
- Implementing domain logic belonging to Rounds 2–8 (config schema/migrations, Git/transcript collectors, host `settings.json` bridge, built-in widgets, ANSI layout engine, CLI subcommands, or TUI views).
- Supporting npm/bunx launcher wrappers in v1 (explicitly excluded from v1 channels; can be added later without architectural changes).
- Integrating C-linked native libraries (such as `libgit2` or OpenSSL) that complicate static musl cross-compilation.

## Decisions

### Decision 1: Implementation Stack — Rust + Ratatui + Crossterm
- **Choice:** Rust (Edition 2024, MSRV `1.85.0`) with `ratatui` + `crossterm` for the interactive TUI, compiled into a single `agy-statusline` binary crate (`src/lib.rs` + `src/main.rs`).
- **Rationale:**
  - **Cold-start:** Compiled Rust binaries cold-start in ~2–5ms on macOS/Linux/Windows, leaving huge headroom under the `<20ms` budget and Antigravity's 300ms repaint throttle.
  - **Mouse-first split-pane TUI:** Ratatui's immediate-mode cell grid and `Rect`-based layout make split panes, multi-column galleries, live property inspectors, and exact coordinate hit-testing straightforward and flicker-free. `crossterm` provides mature SGR mouse tracking (click, scroll, drag, hover) across macOS, Linux, and Windows terminals.
  - **Testability:** `ratatui::backend::TestBackend` allows deterministic cell-by-cell frame and mouse-interaction snapshot tests in CI without a PTY.
  - **Unicode accuracy:** `unicode-width` + `unicode-segmentation` provide exact grapheme-cluster terminal cell width calculations needed by Round 6 (`terminal_width` truncation).
  - **Zero runtime deps:** Single ~3–6MB executable with pure-Rust dependencies.
- **Alternatives Considered:**
  - *TypeScript + Bun compiled binary:* Fast iteration, but ~50–90MB executable size, ~20–40ms cold-start overhead, and less mature mouse-driven split-pane TUI primitives.
  - *Go + Bubble Tea / Lip Gloss:* Strong static binary (~5–10ms cold-start), but requires installing Go toolchain and Bubble Tea's string-concatenation rendering requires manual bounding-box tracking (e.g. `bubblezone`) for mouse hit-testing compared to Ratatui's native `Rect` grid.

### Decision 2: Single-Crate Module Architecture Mirroring Rounds 2–8
- **Choice:** Organize the repository as a single Rust binary+library crate (`agy-statusline`) with explicit module boundaries matching the 8 architectural rounds:
  ```text
  Cargo.toml
  rustfmt.toml
  src/
    main.rs          # Minimal entrypoint: calls cli::run(), installs top-level panic guard
    lib.rs           # Re-exports public modules for integration tests & benchmarks
    config/          # Round 2: schema, defaults, migrations, safe recovery, presets, import/export
    ingest/          # Round 3: stdin JSON adapter, B1 line-1 peek, Git C1-C3, D5 memory, TTL cache
    host/            # Round 4: atomic ~/.gemini/antigravity-cli/settings.json statusLine + title bridge
    widgets/         # Round 5: Widget trait, OptionSchema, MockScenario, built-in catalog, E7 hide rules
    render/          # Round 6: ANSI multi-line engine, width truncation, --title plain text, hit spans
    cli/             # Round 7: mode router, clap CLI flags/subcommands, zero-crash circuit-breaker guard
    tui/             # Round 8: Ratatui + Crossterm mouse-first Live Workbench TUI
  tests/
    fixtures/
      payloads/      # Canonical Antigravity stdin JSON fixtures
      transcripts/   # Canonical line-1 transcript.jsonl fixtures
    harness/         # Reusable subprocess replay, ANSI width/purity, golden snapshot & TestBackend helpers
    replay_smoke.rs  # Round 1 end-to-end piped smoke & harness self-tests
  scripts/
    bench-cold-start.sh
  .github/
    workflows/
      ci.yml         # fmt, clippy, test, cold-start check
      release.yml    # Cross-platform build, SHA256SUMS, installers, Homebrew, crates.io
  ```
- **Rationale:** Avoids multi-crate workspace compilation overhead and circular-dependency friction for a single cohesive binary while keeping clear architectural seams. Exposing `src/lib.rs` allows integration tests in `tests/` to exercise both subprocess binary behavior and internal pure functions.
- **Alternative Considered:** Multi-crate Cargo workspace (`crates/core`, `crates/tui`, `crates/cli`). Rejected for v1 because shared types (widget options, render spans, config schema) evolve tightly across Rounds 2–8; can be split later if a standalone library crate is ever published.

### Decision 3: Lazy TUI Isolation & Release Build Profile
- **Choice:**
  - Isolate all `ratatui` and `crossterm` terminal initialization strictly inside `src/tui/`. Piped execution paths (`src/cli/` -> `src/config/` -> `src/ingest/` -> `src/widgets/` -> `src/render/`) MUST NEVER touch `crossterm::terminal` raw mode, alternate screen, or mouse capture.
  - Use minimal crate features (`ratatui` with `default-features = false, features = ["crossterm"]`; `crossterm` without unused async event streams unless needed in Round 8; `clap` with `derive` only; pure-Rust deps throughout).
  - Configure `[profile.release]`:
    ```toml
    [profile.release]
    opt-level = "s"
    lto = "thin"
    codegen-units = 1
    strip = true
    panic = "unwind"
    ```
- **Rationale:**
  - `opt-level = "s"`, `lto = "thin"`, `codegen-units = 1`, and `strip = true` keep binary size small (~3–6MB) and page-fault startup latency minimal.
  - **`panic = "unwind"` is deliberately retained** (rather than `panic = "abort"`) so Round 7's top-level `std::panic::catch_unwind` circuit-breaker safeguard can catch unexpected panics during piped rendering and still exit `0`, preventing Antigravity CLI from disabling the status line after 30 failures.
- **Alternative Considered:** `panic = "abort"` for slightly smaller binary (~5–10% reduction). Rejected because it disables `catch_unwind` and directly conflicts with the architecture's zero-crash circuit-breaker requirement.

### Decision 4: Canonical Fixture Corpus, Replay/Snapshot Harness & Cold-Start Gate
- **Choice:**
  - **Fixture Corpus (`tests/fixtures/`):**
    - `payloads/idle.json` — standard idle session with model, context, quota, workspace, Git VCS, `terminal_width: 120`
    - `payloads/working.json` — active agent state (`WORKING`), subagents running, artifact/task counts
    - `payloads/tool_use.json` — active tool execution with effort level and cost tracking
    - `payloads/tool_confirmation_pending.json` — `tool_confirmation_pending: true`, `pending_input_count: 1`, vim mode active
    - `payloads/error.json` — error/degraded agent state with high context usage (`exceeds_200k_tokens: true`)
    - `payloads/narrow_terminal_40.json` — `terminal_width: 40` stressing responsive truncation
    - `payloads/wide_terminal_160.json` — `terminal_width: 160` verifying flex spacing and full widget expansion
    - `payloads/minimal_omitted_fields.json` — minimal payload omitting `model`, `vcs`, `cost`, `quota`, `vim`, `conversation_title`, `transcript_path`
    - `payloads/non_git_vcs_jj.json` & `payloads/non_git_vcs_hg.json` — `vcs.type` set to `"jj"` / `"hg"` plus unknown forward-compatible extra fields
    - `payloads/quota_buckets_and_cost.json` — multiple quota buckets (active, low, disabled, reset timers) and `cost` (`total_usd`, `subagent_usd`, `estimated`)
    - `transcripts/valid_line1.jsonl`, `transcripts/empty.jsonl`, `transcripts/malformed_line1.jsonl`
  - **Replay & Snapshot Harness (`tests/harness/mod.rs`):**
    - `run_piped(args, fixture_bytes)` spawns the compiled `agy-statusline` binary (`env!("CARGO_BIN_EXE_agy-statusline")`) with piped `stdin`/`stdout`/`stderr`, returning `{ exit_code, stdout, stderr, duration }`.
    - `strip_ansi(&str)` + `display_width(&str)` using `unicode-width` + `unicode-segmentation` to assert every rendered line fits within `terminal_width`.
    - `assert_plain_text_title(&str)` verifying single-line output (`!contains('\n')` after trailing newline strip) and zero ANSI CSI/OSC or C0 control characters.
    - `assert_golden(snapshot_path, actual)` deterministic golden-file comparison with `UPDATE_SNAPSHOTS=1` opt-in update mode (avoids heavy external snapshot macros until needed, or pairs cleanly with `insta`).
    - `create_test_terminal(width, height)` helper wrapping `ratatui::Terminal<TestBackend>` for Round 8 headless TUI frame assertions.
  - **Cold-Start Benchmark Gate (`scripts/bench-cold-start.sh`):**
    - Builds `--release`, warms OS page cache (5 warmup runs), executes 50 timed piped invocations (using `hyperfine` when available or a small Rust/Python high-resolution timer fallback), computes p50/p95/max, and fails non-zero if `p95 >= 20ms`.
- **Rationale:** Having fixtures, subprocess replay assertions, width checks, and headless TUI helpers ready in Round 1 guarantees that every subsequent round (Rounds 2–8) ships with realistic, deterministic regression tests from day one.

### Decision 5: Cross-Platform Packaging & Distribution Channels
- **Choice:** Support three v1 channels from a single tag-triggered (`v*`) GitHub Actions release workflow:
  1. **GitHub Releases Prebuilt Binaries + Installers:**
     - Target matrix: `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, `x86_64-pc-windows-msvc`.
     - Packaged via `cargo-dist` (or declarative matrix workflow) emitting `.tar.gz` (Unix) / `.zip` (Windows), `SHA256SUMS.txt`, `install.sh` (curl), and `install.ps1` (PowerShell).
  2. **Homebrew Tap Formula (`brew install <tap>/agy-statusline`):**
     - Automatically generated/updated from release archive URLs and SHA256 checksums for macOS arm64/x64 and Linux x64/arm64.
  3. **`cargo install agy-statusline`:**
     - Complete `Cargo.toml` registry metadata (`description`, `license`, `repository`, `readme`, `keywords`, `categories`, `rust-version`) verified via `cargo package --locked --allow-dirty` dry-run in CI.
- **Rationale:** Covers zero-toolchain users (install script / Homebrew) and Rust developers (`cargo install`) with pure-Rust static Linux musl binaries and no npm runtime dependency.

### Decision 6: Atomic Phase Decomposition (Round 1 -> Phases 1–3)
Decompose Round 1 implementation into three small, sequential, independently testable OpenSpec changes:
1. **`round-1-phase-1-rust-workspace-and-ci`** — Rust crate initialization (`Cargo.toml`, MSRV, release profile with `panic = "unwind"`, `rustfmt.toml`, clippy lints), module skeleton for Rounds 2–8, minimal zero-crash piped stub binary (`--version`, piped stdin -> exit `0` without TUI init), and GitHub Actions CI (`fmt`, `clippy`, `test`).
2. **`round-1-phase-2-payload-replay-harness`** — Canonical Antigravity JSON payload & `transcript.jsonl` fixture corpus (`tests/fixtures/`), subprocess payload-replay + ANSI width/title purity + golden snapshot + Ratatui `TestBackend` harness (`tests/harness/`), smoke tests, and reproducible `<20ms` cold-start benchmark script.
3. **`round-1-phase-3-release-packaging-channels`** — Cross-platform release workflow (`aarch64/x86_64` macOS, `x86_64/aarch64` Linux musl, `x86_64` Windows MSVC), `SHA256SUMS.txt`, `install.sh`/`install.ps1` installers, Homebrew formula generation, and `cargo package` / crates.io metadata verification.

## Risks / Trade-offs

- **Static musl cross-compilation breakage from C deps** -> Mitigated by enforcing pure-Rust crates only (no `openssl-sys`, no `libgit2-sys`; Git queries in Round 3 shell out to `git` with strict timeouts).
- **Binary bloat or slower compile times from Ratatui/Crossterm** -> Mitigated by `default-features = false`, release `lto = "thin"` + `strip = true`, and keeping TUI logic strictly inside `src/tui/`.
- **CI runner variance on `<20ms` cold-start benchmark** -> Mitigated by running the hard `<20ms` p95 gate on dedicated local/release benchmarks with 5 warmup runs and recording p50/p95 diagnostics in CI (with a generous CI-noise warning threshold vs. strict local release target).
- **Unsigned macOS/Windows binaries triggering OS warnings** -> Mitigated in v1 by publishing `SHA256SUMS.txt`, Homebrew tap installation (avoids browser quarantine flag), and `cargo install`; signing/notarization can be added to `release.yml` later once developer certificates are provisioned.
