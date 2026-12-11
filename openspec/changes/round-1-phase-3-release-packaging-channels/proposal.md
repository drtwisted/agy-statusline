# Proposal

## Why

`agy-statusline` targets three v1 installation channels selected in Round 1: prebuilt cross-platform GitHub Releases binaries with shell/PowerShell installers, Homebrew (`brew install agy-statusline`), and `cargo install agy-statusline`. Establishing release automation, checksum generation, packaging metadata, and dry-run checks early ensures every milestone can be built and shipped reproducibly across macOS, Linux, and Windows.

## What Changes

- Complete crates.io / `cargo install` packaging metadata in `Cargo.toml` (`description`, `license`, `repository`, `homepage`, `readme`, `keywords`, `categories`, `rust-version`, `include`/`exclude`) and add a `LICENSE` file and starter `README.md`.
- Configure the tag-triggered (`v*`) cross-platform release workflow (`.github/workflows/release.yml`) building archives for:
  - `aarch64-apple-darwin` (`.tar.gz`)
  - `x86_64-apple-darwin` (`.tar.gz`)
  - `x86_64-unknown-linux-musl` (`.tar.gz`, static)
  - `aarch64-unknown-linux-musl` (`.tar.gz`, static)
  - `x86_64-pc-windows-msvc` (`.zip`)
- Generate `SHA256SUMS.txt` alongside release archives and ship verified `install.sh` (curl/sh for macOS & Linux) and `install.ps1` (PowerShell for Windows) installer scripts with checksum verification.
- Add automated Homebrew formula template/generation targeting `brew install agy-statusline` across macOS arm64/x64 and Linux x64/arm64.
- Add a local/CI dry-run verification check (`cargo package --list` / manifest & installer lint checks) that validates packaging health without requiring publish tokens.

## Capabilities

### New Capabilities
- `release-packaging-channels`: Cross-platform release archive builds, SHA256 checksums, shell and PowerShell installers, Homebrew formula generation, and `cargo install` packaging metadata with dry-run verification.

### Modified Capabilities

## Impact

- Parent round reference: `openspec/changes/round-1-runtime-packaging-harness/`.
- Depends on: `round-1-phase-1-rust-workspace-and-ci`.
- Enables one-command installation and automated multi-platform releases once feature rounds are ready to ship.
