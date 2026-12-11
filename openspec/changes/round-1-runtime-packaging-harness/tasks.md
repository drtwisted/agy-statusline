# Tasks

## 1. Round 1 Phase Handoff Scaffolding

- [x] 1.1 Scaffold all 3 atomic Round 1 Phase Implementation OpenSpec changes (`round-1-phase-1-rust-workspace-and-ci`, `round-1-phase-2-payload-replay-harness`, `round-1-phase-3-release-packaging-channels`) with handoff `proposal.md` documents and verify they appear cleanly in `openspec list --json`

## 2. Phase Planning and Execution Tracking

- [x] 2.1 Plan and implement `round-1-phase-1-rust-workspace-and-ci` (Rust crate, module skeleton for Rounds 2–8, release profile with `panic = "unwind"`, zero-crash piped stub binary, and CI check workflow); verify with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `openspec validate round-1-phase-1-rust-workspace-and-ci`
- [ ] 2.2 Plan and implement `round-1-phase-2-payload-replay-harness` (canonical Antigravity JSON payload + `transcript.jsonl` fixture corpus, subprocess replay + ANSI width/title purity + golden snapshot + Ratatui `TestBackend` harness, and `<20ms` cold-start benchmark script); verify with `cargo test --test replay_smoke` and `./scripts/bench-cold-start.sh`
- [ ] 2.3 Plan and implement `round-1-phase-3-release-packaging-channels` (cross-platform GitHub Releases matrix for macOS arm64/x64, Linux musl x64/arm64, Windows MSVC x64, `SHA256SUMS.txt`, `install.sh`/`install.ps1`, Homebrew formula, and crates.io metadata); verify with `cargo package --list` / dry-run packaging checks and `openspec validate round-1-phase-3-release-packaging-channels`

## Workflow follow-up

- Execute `round-1-phase-1-rust-workspace-and-ci`, `round-1-phase-2-payload-replay-harness`, and `round-1-phase-3-release-packaging-channels` sequentially via `/openspec-propose` / `/openspec-apply-change` and archive each upon completion.
- Sync `runtime-packaging-harness` specs to `openspec/specs/` and archive `round-1-runtime-packaging-harness` once all 3 phases are complete.
