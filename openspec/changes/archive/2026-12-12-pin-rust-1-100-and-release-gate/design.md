# Design

## Context

See `proposal.md` for motivation. Currently the repository has no `rust-toolchain.toml`, `Cargo.toml` sets `version = "0.1.0"` and `rust-version = "1.85.0"` (with `v0.1.0` already tagged in git), `.github/workflows/ci.yml` and `.github/workflows/release.yml` both use `dtolnay/rust-toolchain@stable`, and `release.yml` jumps directly from `validate` to `build` without running `fmt`, `clippy`, `test`, or `verify-packaging.sh`.

## Goals / Non-Goals

**Goals:**
- Ensure local development, CI, and Release workflows all use the exact same Rust `1.100.0` toolchain (`rustc`, `rustfmt`, `clippy`).
- Fix `clippy::unnecessary_sort_by` in `src/host/io.rs:473` and any other Rust `1.100.0` Clippy warnings across all targets.
- Gate tagged releases on `fmt`, `clippy --all-targets -- -D warnings`, `test --all-targets`, and `verify-packaging.sh` before compiling release archives.
- Advance the crate version to `0.2.0` and `rust-version` to `1.100.0`.

**Non-Goals:**
- Changing runtime behavior of `agy-statusline` or its backup retention logic (the `sort_by_key` refactor preserves exact descending `(unix_ts, seq)` ordering).
- Adding a separate `msrv` CI matrix job (redundant while MSRV equals the pinned `1.100.0` toolchain).
- Updating example/mock `0.1.0` strings in `README.md` or `scripts/verify-packaging.sh` (those test/document generic tag handling, not the current crate version).

## Decisions

1. **Pin toolchain via `rust-toolchain.toml` (`channel = "1.100.0"`) and switch workflows to `dtolnay/rust-toolchain@master`**
   - *Rationale:* `dtolnay/rust-toolchain@stable` forces the floating `stable` channel regardless of `rust-toolchain.toml`. Switching to `dtolnay/rust-toolchain@master` without `@stable` reads `rust-toolchain.toml` automatically, keeping local, CI, and Release in lockstep.
   - *Alternative:* Hardcoding `toolchain: "1.100.0"` in every workflow file — rejected because it duplicates the version across multiple YAML jobs and drifts from local developer setups.

2. **Raise MSRV (`Cargo.toml` `rust-version`) to `1.100.0` without a separate MSRV job**
   - *Rationale:* Aligning MSRV with the pinned `1.100.0` toolchain means the standard CI `check-and-test` job already validates MSRV on all three OSes. If MSRV and the pinned toolchain diverge in the future, a dedicated MSRV job setting `RUSTUP_TOOLCHAIN` can be added then.

3. **Run `quality-gate` on `ubuntu-latest` in `release.yml` before `build`**
   - *Rationale:* Running `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `./scripts/verify-packaging.sh` on a single fast Linux runner (`needs: validate`, `build` `needs: [validate, quality-gate]`) blocks broken releases without tripling tag-build runner minutes (3-OS coverage is already enforced on `main` and PRs by `ci.yml`).
   - *Alternative:* Full 3-OS matrix in `release.yml` — rejected as redundant overhead on tag pushes.

4. **Replace `backups.sort_by(...)` with `backups.sort_by_key(|a| std::cmp::Reverse((a.unix_ts, a.seq)))`**
   - *Rationale:* Both `unix_ts` and `seq` are `u64` (`Copy`), so `Reverse((a.unix_ts, a.seq))` produces the exact same descending `(unix_ts, seq)` order while satisfying `clippy::unnecessary_sort_by`.

## Risks / Trade-offs

- **Higher source-build requirement (`cargo install`)** → Users compiling from source via `cargo install` need Rust `>= 1.100.0`; prebuilt binary users (GitHub Releases, Homebrew, `install.sh` / `install.ps1`) are unaffected.
- **Explicit toolchain bumps required** → Pinning `1.100.0` prevents surprise Clippy breakages, at the cost of intentionally updating `rust-toolchain.toml` when adopting newer Rust releases.
- **Unverified `cargo package` allowlist check** → `Cargo.toml` uses an explicit `include` allowlist (`src/**`, `Cargo.toml`, `Cargo.lock`, `README.md`, `LICENSE`), so `rust-toolchain.toml` will not be packaged; `verify-packaging.sh` will confirm this during implementation.
