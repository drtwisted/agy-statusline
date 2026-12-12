## ADDED Requirements

### Requirement: Pre-build release quality gate
The release workflow SHALL execute a quality gate using the repository's pinned Rust toolchain before building release archives, blocking release builds if formatting, strict Clippy lints, tests, or packaging verification fail.

#### Scenario: Blocking a tagged release when quality checks fail
- **WHEN** a version tag triggers the release workflow on a commit with formatting, Clippy (`-D warnings`), test, or packaging verification errors
- **THEN** the pre-build quality gate job fails and the cross-platform release build matrix does not execute

#### Scenario: Allowing release builds after quality checks pass
- **WHEN** the release workflow's version validation and pre-build quality gate both succeed
- **THEN** the cross-platform release build matrix proceeds to compile and package all five target archives
