# release-packaging-channels Specification

## Purpose

Defines the crates.io package metadata and repository documentation, the tag-triggered cross-platform GitHub Releases build matrix, SHA256 checksum manifests, verified shell and PowerShell installers, Homebrew formula generation, optional crates.io publishing, and token-free packaging dry-run verification.

## Requirements

### Requirement: Crate registry metadata and package hygiene
The repository SHALL define complete crates.io metadata in `Cargo.toml` (`description`, `license`, `repository`, `homepage`, `readme`, `keywords`, `categories`, `rust-version`, and explicit package file selection), include an MIT `LICENSE` file and starter `README.md`, and keep packaged crate contents free of non-essential planning or CI artifacts.

#### Scenario: Inspecting packaged crate manifest and file list
- **WHEN** a maintainer runs `cargo package --list` against the repository
- **THEN** required registry metadata fields are valid, `LICENSE` and `README.md` are included, and planning or CI directories such as `openspec/` and `.github/` are excluded from the published crate archive

### Requirement: Cross-platform GitHub Releases build matrix
The release workflow SHALL trigger on semantic version tags (`v*`), verify the tag version matches `Cargo.toml`, run on active rolling GitHub-hosted runner labels (`macos-latest`, `ubuntu-latest`, `windows-latest`), and build self-contained release archives for all five supported targets: `aarch64-apple-darwin` (`.tar.gz`), `x86_64-apple-darwin` (`.tar.gz`), `x86_64-unknown-linux-musl` (`.tar.gz`, static), `aarch64-unknown-linux-musl` (`.tar.gz`, static), and `x86_64-pc-windows-msvc` (`.zip`).

#### Scenario: Tag-triggered multi-platform release build
- **WHEN** a version tag matching `v*` is pushed to the repository
- **THEN** the release workflow validates tag-to-manifest version parity, compiles stripped release binaries for all five targets on supported GitHub-hosted runners (`macos-latest` for both macOS targets), and packages each binary with `LICENSE` and `README.md` into consistently named `.tar.gz` or `.zip` archives

### Requirement: Release archive checksum manifest
The release workflow SHALL compute SHA256 digests for all published release archives and upload a `SHA256SUMS.txt` manifest alongside the archives on GitHub Releases.

#### Scenario: Generating and publishing SHA256SUMS.txt
- **WHEN** all target release archives finish building
- **THEN** a `SHA256SUMS.txt` file containing lowercase hex SHA256 digests and archive filenames in standard `sha256sum` format is generated and attached to the GitHub Release

### Requirement: Verified shell and PowerShell installers
The repository SHALL provide `install.sh` (POSIX shell for macOS and Linux) and `install.ps1` (PowerShell for Windows) installer scripts that resolve the matching platform archive, download `SHA256SUMS.txt`, verify the archive's SHA256 checksum before installing, and abort with a non-zero exit code on checksum mismatch or unsupported platforms.

#### Scenario: Installing with valid checksum verification
- **WHEN** a user runs `install.sh` on a supported macOS or Linux architecture (or `install.ps1` on Windows x64) with a valid release archive and matching `SHA256SUMS.txt`
- **THEN** the installer verifies the SHA256 digest, extracts `agy-statusline` into the target install directory, and reports the installed path

#### Scenario: Aborting installation on checksum mismatch
- **WHEN** a downloaded archive does not match the digest recorded in `SHA256SUMS.txt`
- **THEN** the installer refuses to extract or overwrite the destination binary and exits with a non-zero status code

### Requirement: Automated Homebrew formula generation and optional tap publishing
The repository SHALL include a Homebrew formula template and deterministic rendering script that generates a valid Ruby formula (`agy-statusline.rb`) covering macOS (`arm64`, `x64`) and Linux (`x64`, `arm64`) release archives with their SHA256 checksums, attaching the formula to GitHub Releases and optionally updating the Homebrew tap repository when a tap token is configured.

#### Scenario: Rendering a valid Homebrew formula from SHA256SUMS.txt
- **WHEN** the formula generator runs with a release version and a `SHA256SUMS.txt` manifest containing the four Unix release archives
- **THEN** it outputs a syntactically valid Homebrew Ruby formula referencing the exact release URLs, SHA256 digests, and a `test` block invoking `agy-statusline --version`

#### Scenario: Publishing to the Homebrew tap without failing unconfigured releases
- **WHEN** the release workflow reaches Homebrew publication
- **THEN** it pushes the updated formula to the configured Homebrew tap repository if `HOMEBREW_TAP_TOKEN` is set, and otherwise skips the tap push cleanly while still attaching `agy-statusline.rb` to the GitHub Release

### Requirement: Optional crates.io publication guard
The release workflow SHALL support publishing the crate to crates.io when `CARGO_REGISTRY_TOKEN` is configured while skipping publication cleanly when the token is absent so tagged releases succeed before registry credentials are provisioned.

#### Scenario: Release workflow with and without CARGO_REGISTRY_TOKEN
- **WHEN** a tagged release executes the crates.io publication step
- **THEN** it runs `cargo publish --locked` if `CARGO_REGISTRY_TOKEN` is configured, and skips publishing with exit code `0` if the secret is unset

### Requirement: Reproducible token-free packaging dry-run verification
The repository SHALL provide an automated dry-run verification script executed locally and in CI that validates crate packaging metadata and contents, installer syntax and checksum-verification behavior, Homebrew formula rendering and Ruby syntax, and workflow YAML validity without requiring publication credentials.

#### Scenario: Running dry-run packaging verification locally and in CI
- **WHEN** a developer or CI runner executes the packaging verification script
- **THEN** `cargo package --list`, installer syntax and offline checksum-verification tests, sample Homebrew formula generation and Ruby syntax validation, and release workflow YAML validation all pass without network publication or secret tokens

### Requirement: Pre-build release quality gate
The release workflow SHALL execute a quality gate using the repository's pinned Rust toolchain before building release archives, blocking release builds if formatting, strict Clippy lints, tests, or packaging verification fail.

#### Scenario: Blocking a tagged release when quality checks fail
- **WHEN** a version tag triggers the release workflow on a commit with formatting, Clippy (`-D warnings`), test, or packaging verification errors
- **THEN** the pre-build quality gate job fails and the cross-platform release build matrix does not execute

#### Scenario: Allowing release builds after quality checks pass
- **WHEN** the release workflow's version validation and pre-build quality gate both succeed
- **THEN** the cross-platform release build matrix proceeds to compile and package all five target archives
