# Tasks

## 1. Crate Registry Metadata, License & Starter README

- [x] 1.1 Complete `[package]` metadata in `Cargo.toml` (`description`, `license`, `repository`, `homepage`, `readme`, `keywords`, `categories`, `rust-version`, and explicit `include` excluding planning/CI/fixture clutter), add MIT `LICENSE` (copyright holder `Kyrylo Omelchenko`), and add starter `README.md` covering all three v1 install channels; verify with `cargo package --list --locked --allow-dirty` and `cargo package --locked --allow-dirty --no-verify`.

## 2. Installers, Homebrew Formula & Release Workflow

- [x] 2.1 Create verified `install.sh` (executable POSIX `sh` for macOS arm64/x64 and Linux x64/arm64 musl) and `install.ps1` (PowerShell for Windows x64) supporting version pinning, custom install directory, overridable base URL (`AGY_STATUSLINE_BASE_URL` / `-BaseUrl`), and mandatory `SHA256SUMS.txt` verification before extraction; verify with `sh -n install.sh` and an offline `file://` dry-run testing both valid-checksum install and checksum-mismatch abort.
- [x] 2.2 Create `packaging/homebrew/agy-statusline.rb.tmpl` and executable `scripts/render-homebrew-formula.sh` generating `agy-statusline.rb` for macOS (`arm64`, `x64`) and Linux (`x64`, `arm64`) from `SHA256SUMS.txt` (failing on missing/malformed digests); verify by rendering a sample formula and checking syntax with `ruby -c`.
- [x] 2.3 Create `.github/workflows/release.yml` triggered on `v*` tags (and `workflow_dispatch`) with tag-to-`Cargo.toml` version validation, 5-target build matrix (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, `x86_64-pc-windows-msvc`), `SHA256SUMS.txt` generation, GitHub Release upload (archives, checksums, rendered Homebrew formula, installers), optional `drtwisted/homebrew-tap` push guarded by `HOMEBREW_TAP_TOKEN`, and optional `cargo publish --locked` guarded by `CARGO_REGISTRY_TOKEN`; verify valid YAML and all 5 targets + release artifacts are present.

## 3. Token-Free Packaging Dry-Run Verification & CI Gate

- [x] 3.1 Create executable `scripts/verify-packaging.sh` automating all token-free packaging checks (`Cargo.toml`/`LICENSE`/`README.md` metadata, `cargo package --list --locked --allow-dirty`, `cargo package --locked --allow-dirty --no-verify`, installer syntax + offline `file://` `install.sh` valid/corrupt checksum tests, Homebrew formula render + `ruby -c`, and `release.yml` YAML/matrix validation) and wire it into `.github/workflows/ci.yml` (plus PowerShell syntax check of `install.ps1` on `windows-latest`); verify with `./scripts/verify-packaging.sh`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-1-phase-3-release-packaging-channels --strict`.

## Workflow follow-up

- Run independent Step 2 verification (`VERDICT: PASS`) on the final workspace state.
- Sync `release-packaging-channels` to `openspec/specs/`, archive `wave-1-phase-3-release-packaging-channels`, mark Task `2.3` done in `openspec/changes/wave-1-runtime-packaging-harness/tasks.md`, and then validate, sync `runtime-packaging-harness`, and archive parent wave `wave-1-runtime-packaging-harness`.
- Present the Step 4 Commit Plan and wait for user approval before committing.
