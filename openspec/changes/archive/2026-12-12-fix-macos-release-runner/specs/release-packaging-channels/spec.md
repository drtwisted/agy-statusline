# Spec Delta

## MODIFIED Requirements

### Requirement: Cross-platform GitHub Releases build matrix
The release workflow SHALL trigger on semantic version tags (`v*`), verify the tag version matches `Cargo.toml`, run on active rolling GitHub-hosted runner labels (`macos-latest`, `ubuntu-latest`, `windows-latest`), and build self-contained release archives for all five supported targets: `aarch64-apple-darwin` (`.tar.gz`), `x86_64-apple-darwin` (`.tar.gz`), `x86_64-unknown-linux-musl` (`.tar.gz`, static), `aarch64-unknown-linux-musl` (`.tar.gz`, static), and `x86_64-pc-windows-msvc` (`.zip`).

#### Scenario: Tag-triggered multi-platform release build
- **WHEN** a version tag matching `v*` is pushed to the repository
- **THEN** the release workflow validates tag-to-manifest version parity, compiles stripped release binaries for all five targets on supported GitHub-hosted runners (`macos-latest` for both macOS targets), and packages each binary with `LICENSE` and `README.md` into consistently named `.tar.gz` or `.zip` archives
