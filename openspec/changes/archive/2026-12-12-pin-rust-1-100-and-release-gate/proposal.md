# Proposal

## Why

The `Clippy & Test` CI jobs fail on `src/host/io.rs:473` because `.github/workflows/ci.yml` tracks the floating `dtolnay/rust-toolchain@stable` channel (now Rust `1.100.0`), which introduced a `clippy::unnecessary_sort_by` lint promoted to an error by `-D warnings`, while `.github/workflows/release.yml` succeeds because it never runs Clippy, tests, or packaging verification before building release artifacts. Additionally, `v0.1.0` is already tagged, so a minor version bump is needed for the next release.

## What Changes

- Fix the `clippy::unnecessary_sort_by` lint in `src/host/io.rs:473` (replacing `backups.sort_by(...)` with `backups.sort_by_key(|a| std::cmp::Reverse((a.unix_ts, a.seq)))`) and resolve any additional Rust `1.100.0` Clippy warnings across all targets.
- Pin the workspace Rust toolchain to `1.100.0` via a root `rust-toolchain.toml` (with `rustfmt` and `clippy` components) and update `dtolnay/rust-toolchain` usage in `.github/workflows/ci.yml` and `.github/workflows/release.yml` to honor the pinned toolchain instead of floating `@stable`.
- **BREAKING (MSRV):** Upgrade `package.rust-version` (MSRV) in `Cargo.toml` from `1.85.0` to `1.100.0` to match the pinned toolchain.
- Bump `package.version` in `Cargo.toml` (and `Cargo.lock`) from `0.1.0` to `0.2.0`.
- Add a pre-build `quality-gate` job in `.github/workflows/release.yml` (running `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `./scripts/verify-packaging.sh` on `ubuntu-latest`) so release builds cannot proceed from an unverified or lint-failing commit.

## Capabilities

### New Capabilities

_(none)_

### Modified Capabilities

- `rust-workspace-and-ci`: Raise the crate MSRV from `1.85.0` to `1.100.0` and pin the CI/workspace Rust toolchain via `rust-toolchain.toml` so local and CI builds use the identical compiler, `rustfmt`, and `clippy` versions.
- `release-packaging-channels`: Require the release workflow to run a pre-build quality gate (`fmt`, `clippy --all-targets -- -D warnings`, `test --all-targets`, and packaging verification) using the pinned toolchain before building release archives.

## Impact

- `src/host/io.rs`: Backup sorting line updated to `sort_by_key` with `std::cmp::Reverse`.
- `rust-toolchain.toml`: New root toolchain pin (`1.100.0`).
- `Cargo.toml` & `Cargo.lock`: `version` bumped to `0.2.0` and `rust-version` bumped to `1.100.0`.
- `.github/workflows/ci.yml`: Switch `dtolnay/rust-toolchain@stable` to `dtolnay/rust-toolchain@master` so `rust-toolchain.toml` governs the toolchain.
- `.github/workflows/release.yml`: Switch `dtolnay/rust-toolchain@stable` to `dtolnay/rust-toolchain@master` and add a `quality-gate` job between `validate` and `build`.
