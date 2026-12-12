# Tasks

## 1. Release Workflow Runner Update

- [x] 1.1 Update `aarch64-apple-darwin` and `x86_64-apple-darwin` in `.github/workflows/release.yml` from `os: macos-14` to `os: macos-latest`, and verify no `macos-14` references remain in `.github/workflows/`.
- [x] 1.2 Run `./scripts/verify-packaging.sh` and `openspec validate fix-macos-release-runner --strict` and confirm both exit `0` with all packaging and workflow YAML checks passing.
