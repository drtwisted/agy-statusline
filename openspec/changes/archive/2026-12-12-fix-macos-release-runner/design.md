# Design

## Context

See `proposal.md` for motivation. `.github/workflows/release.yml` currently pins both macOS targets (`aarch64-apple-darwin` and `x86_64-apple-darwin`) to `os: macos-14`, whereas `.github/workflows/ci.yml` already uses `macos-latest` alongside `ubuntu-latest` and `windows-latest`.

The crate is pure Rust (`rust-workspace-and-ci` enforces pure-Rust dependencies with no C-linked system libraries), so cross-compiling `x86_64-apple-darwin` from an Apple Silicon macOS runner requires only the `x86_64-apple-darwin` Rust target standard library.

## Goals / Non-Goals

**Goals:**
- Restore both macOS release matrix builds (`aarch64-apple-darwin` and `x86_64-apple-darwin`) on GitHub Actions.
- Align macOS runner selection in `.github/workflows/release.yml` with the rolling `-latest` convention already used for Linux, Windows, and `.github/workflows/ci.yml`.

**Non-Goals:**
- Changing target triples, archive naming, checksum generation, Homebrew formula rendering, or installer scripts.
- Adding a separate Intel macOS runner (`macos-*-intel`) when pure-Rust cross-compilation from Apple Silicon already works.

## Decisions

1. **Use `macos-latest` instead of pinning `macos-15` or `macos-26`**
   - *Rationale*: `macos-latest` automatically tracks GitHub's active default Apple Silicon runner image (matching `ubuntu-latest`, `windows-latest`, and `ci.yml`), preventing release failures when GitHub retires older macOS images.
   - *Alternatives considered*:
     - `macos-15`: Predictable pinned environment, but introduces recurring retirement maintenance (same failure mode as `macos-14`).
     - `macos-26`: Pinned to the current newest image, with the same future retirement burden.
     - `macos-26-intel` for `x86_64-apple-darwin`: Unnecessary because pure-Rust cross-compilation on Apple Silicon works without native Intel hardware and avoids higher runner wait/cost.

## Risks / Trade-offs

- **Future Xcode / macOS SDK changes on `macos-latest`** -> Mitigation: `ci.yml` already runs `cargo clippy` and `cargo test` on `macos-latest` on every push and PR, catching toolchain regressions before a release tag is cut. If a future rolling image ever breaks cross-linking for `x86_64-apple-darwin`, the workflow can temporarily pin to the prior supported version.
