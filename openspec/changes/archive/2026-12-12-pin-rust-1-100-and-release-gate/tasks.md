# Tasks

## 1. Toolchain Pinning & Crate Metadata

- [x] 1.1 Create `rust-toolchain.toml` pinning `channel = "1.100.0"` with `components = ["rustfmt", "clippy"]` and verify `rustc --version` reports `1.100.0`
- [x] 1.2 Update `Cargo.toml` to `version = "0.2.0"` and `rust-version = "1.100.0"`, refresh `Cargo.lock` (`cargo check --all-targets`), and verify `cargo package --list --locked --allow-dirty` excludes `rust-toolchain.toml`

## 2. Clippy & Code Fix

- [x] 2.1 Replace `backups.sort_by(...)` in `src/host/io.rs` with `backups.sort_by_key(|a| std::cmp::Reverse((a.unix_ts, a.seq)))`, fix any additional Rust `1.100.0` Clippy warnings across all targets, and verify `cargo clippy --all-targets -- -D warnings` passes with zero warnings
- [x] 2.2 Run `cargo fmt --all -- --check` and `cargo test --all-targets` to verify formatting and host backup sorting/pruning tests pass

## 3. CI & Release Workflow Gates

- [x] 3.1 Update `.github/workflows/ci.yml` to use `dtolnay/rust-toolchain@master` (reading `rust-toolchain.toml`) instead of `@stable` across `fmt` and `check-and-test` jobs
- [x] 3.2 Update `.github/workflows/release.yml` to use `dtolnay/rust-toolchain@master` and add a `quality-gate` job (`ubuntu-latest`, `needs: validate`, running `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `./scripts/verify-packaging.sh`) with `build` depending on `[validate, quality-gate]`
- [x] 3.3 Run `./scripts/verify-packaging.sh` locally and confirm all packaging, installer, Homebrew formula, and workflow YAML checks pass
