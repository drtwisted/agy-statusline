# Proposal

## Why

Both macOS jobs (`aarch64-apple-darwin` and `x86_64-apple-darwin`) in `.github/workflows/release.yml` are immediately canceled with `The configuration 'macos-14-arm64-us-xl' is not supported` because GitHub Actions retired all `macos-14` runner images on November 2, 2026. Updating the release matrix to use `macos-latest` restores macOS release builds and prevents future breakage when older pinned macOS images are retired.

## What Changes

- Update the `aarch64-apple-darwin` and `x86_64-apple-darwin` entries in `.github/workflows/release.yml` from `os: macos-14` to `os: macos-latest`.
- Clarify the `release-packaging-channels` specification so the cross-platform GitHub Releases build matrix uses active rolling GitHub-hosted runner labels (`macos-latest`, `ubuntu-latest`, `windows-latest`) rather than retired pinned images.

## Capabilities

### New Capabilities
<!-- None -->

### Modified Capabilities
- `release-packaging-channels`: Require the cross-platform GitHub Releases build matrix to run on active GitHub-hosted rolling runner labels (`macos-latest` for macOS targets) so tagged releases do not fail due to retired pinned runner images.

## Impact

- `.github/workflows/release.yml`: `jobs.build.strategy.matrix.include` runner labels for `aarch64-apple-darwin` and `x86_64-apple-darwin`.
- `scripts/verify-packaging.sh`: Re-verified (no script changes required unless runner validation is added).
- No Rust source code, binary artifact naming, checksum format, or installer behavior changes.
