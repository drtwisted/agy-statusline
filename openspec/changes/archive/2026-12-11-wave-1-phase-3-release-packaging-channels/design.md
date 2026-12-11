# Design

## Context

See `proposal.md` for motivation and parent wave context in `openspec/changes/wave-1-runtime-packaging-harness/design.md` (Decision 5).

Repository remote is `github.com/drtwisted/agy-statusline`. Phase 1 established the single-crate Rust workspace (`Cargo.toml` with `version = "0.1.0"`, `edition = "2024"`, `rust-version = "1.85.0"`, `license = "MIT"`, `[profile.release]` preserving `panic = "unwind"`). Phase 2 added the canonical fixture corpus, replay harness, and cold-start benchmark gate. Phase 3 completes Wave 1 by establishing reproducible multi-channel distribution across GitHub Releases + installers, Homebrew, and `cargo install`.

## Goals / Non-Goals

**Goals:**
- Complete crates.io metadata in `Cargo.toml`, add `LICENSE` (MIT, Kyrylo Omelchenko) and starter `README.md`, and keep published crate archives lean.
- Ship a declarative, auditable `.github/workflows/release.yml` building all 5 target archives, `SHA256SUMS.txt`, Homebrew formula asset, optional Homebrew tap push, and optional crates.io publish.
- Ship verified `install.sh` (POSIX `sh`) and `install.ps1` (PowerShell) installers supporting checksum enforcement, custom install directory, and version pinning.
- Provide an offline, token-free `scripts/verify-packaging.sh` check exercised both locally and in `.github/workflows/ci.yml`.

**Non-Goals:**
- Publishing a live release tag, pushing to crates.io, or creating an external `drtwisted/homebrew-tap` repository during Phase 3.
- Code-signing or notarizing macOS/Windows binaries in v1 (explicitly deferred per Wave 1 design risks).
- Supporting npm/bunx launcher packages (excluded from v1).

## Decisions

### Decision 1: Crate Registry Metadata, License & Lean Package Contents
- **Choice:**
  - Complete `[package]` metadata in `Cargo.toml`:
    - `repository = "https://github.com/drtwisted/agy-statusline"`
    - `homepage = "https://github.com/drtwisted/agy-statusline"`
    - `readme = "README.md"`
    - `keywords = ["cli", "statusline", "tui", "antigravity", "terminal"]` (<= 5 keywords per crates.io limit)
    - `categories = ["command-line-utilities", "development-tools"]` (valid crates.io slugs)
    - `include = ["src/**", "Cargo.toml", "Cargo.lock", "README.md", "LICENSE"]`
  - Add standard MIT `LICENSE` with copyright holder `Kyrylo Omelchenko`.
  - Add a concise starter `README.md` documenting installation across all 3 v1 channels (`install.sh` / `install.ps1`, `brew install drtwisted/tap/agy-statusline`, `cargo install agy-statusline`), basic usage, and verification commands.
- **Rationale:** Explicit `include` guarantees `openspec/`, `.github/`, `scripts/`, `tests/fixtures/`, `tests/snapshots/`, and `packaging/` never bloat crates.io tarballs while keeping `cargo install agy-statusline` self-contained and reproducible.
- **Alternative Considered:** Using `exclude` instead of `include`. Rejected because an allowlist (`include`) prevents future repo directories from accidentally leaking into published crate tarballs.

### Decision 2: Declarative Cross-Platform GitHub Actions Release Workflow
- **Choice:** Author `.github/workflows/release.yml` as a declarative multi-job workflow (rather than `cargo-dist`) triggered on `push.tags: ["v*"]` and manual `workflow_dispatch`:
  1. `validate`: checks that the pushed tag (`vX.Y.Z`) matches `Cargo.toml`'s package `version` (for tag triggers).
  2. `build` matrix (5 targets):
     - `aarch64-apple-darwin` on `macos-14` (`.tar.gz`)
     - `x86_64-apple-darwin` on `macos-14` cross-compiling to `x86_64-apple-darwin` (`.tar.gz`; avoids deprecated `macos-13` Intel runners)
     - `x86_64-unknown-linux-musl` on `ubuntu-latest` via `taiki-e/setup-cross-toolchain-action@v1` (`.tar.gz`, static)
     - `aarch64-unknown-linux-musl` on `ubuntu-latest` via `taiki-e/setup-cross-toolchain-action@v1` (`.tar.gz`, static)
     - `x86_64-pc-windows-msvc` on `windows-latest` (`.zip`)
  3. Consistent archive naming: `agy-statusline-v<version>-<target>.tar.gz` (Unix) and `agy-statusline-v<version>-<target>.zip` (Windows), each containing `agy-statusline` (or `agy-statusline.exe`), `README.md`, and `LICENSE` at archive root (or single clean top-level directory `agy-statusline-v<version>-<target>/` — use flat root entries so `tar -xzf` + `install` and Homebrew `bin.install "agy-statusline"` are uniform and simple).
  4. `release` job: downloads all 5 archives, generates `SHA256SUMS.txt` (`sha256sum`), renders `agy-statusline.rb` via `scripts/render-homebrew-formula.sh`, and creates/updates the GitHub Release attaching the 5 archives, `SHA256SUMS.txt`, `agy-statusline.rb`, `install.sh`, and `install.ps1`.
  5. `publish-homebrew` job: runs only if `secrets.HOMEBREW_TAP_TOKEN` is non-empty (checked cleanly inside a step or job env guard); clones `drtwisted/homebrew-tap`, writes `Formula/agy-statusline.rb`, and pushes. Skips cleanly with exit `0` when unset.
  6. `publish-crates` job: runs only if `secrets.CARGO_REGISTRY_TOKEN` is non-empty; runs `cargo publish --locked`. Skips cleanly with exit `0` when unset.
- **Rationale:** Zero external `cargo-dist` tool coupling, full visibility into static musl and archive packaging, and every script can be tested offline locally.
- **Alternative Considered:** `cargo-dist`. Rejected after explore-mode alignment in favor of declarative workflow + repo-owned scripts.

### Decision 3: Verified `install.sh` and `install.ps1` Installers
- **Choice:**
  - `install.sh` (POSIX `sh`, `set -eu`):
    - Supports `AGY_STATUSLINE_VERSION` (default: latest GitHub Release tag via redirect/API, or explicit `vX.Y.Z`), `AGY_STATUSLINE_INSTALL_DIR` (default: `$HOME/.local/bin`), `AGY_STATUSLINE_BASE_URL` (overridable for local `file://` or custom mirror testing!), and `AGY_STATUSLINE_REPO` (default: `drtwisted/agy-statusline`).
    - Detects OS (`Darwin` -> `apple-darwin`, `Linux` -> `unknown-linux-musl`) and arch (`arm64`/`aarch64` -> `aarch64`, `x86_64`/`amd64` -> `x86_64`), failing clearly on unsupported platforms.
    - Downloads `agy-statusline-<tag>-<target>.tar.gz` and `SHA256SUMS.txt` into a `mktemp -d` staging directory (cleaned up via `trap`).
    - Verifies SHA256 via `sha256sum` or `shasum -a 256` before extracting; aborts non-zero on missing digest or mismatch without touching the destination binary.
    - Installs executable `agy-statusline` (`chmod 755`) atomically (`mv`) into the target install directory and prints PATH guidance if needed.
  - `install.ps1` (Windows PowerShell 5.1+ & PowerShell 7+):
    - Supports `-Version` (default `latest`), `-InstallDir` (default `$env:LOCALAPPDATA\agy-statusline\bin`), `-BaseUrl` (for offline/custom mirror testing), and `-Repo` (default `drtwisted/agy-statusline`).
    - Validates `x64` (`AMD64`) architecture, downloads `agy-statusline-<tag>-x86_64-pc-windows-msvc.zip` and `SHA256SUMS.txt` into a temp directory (`try`/`finally` cleanup), computes `Get-FileHash -Algorithm SHA256`, compares case-insensitively against `SHA256SUMS.txt`, aborts with non-zero exit on mismatch, extracts `agy-statusline.exe`, and installs it into `-InstallDir`.
- **Rationale:** Adding an overridable base URL (`AGY_STATUSLINE_BASE_URL` / `-BaseUrl`) allows `scripts/verify-packaging.sh` to run real end-to-end offline tests of `install.sh` (both valid-checksum install and corrupted-archive rejection) using `file://` URLs with zero network access!
- **Alternative Considered:** Hardcoding `https://github.com/...` only. Rejected because it prevents deterministic offline testing of installer checksum verification.

### Decision 4: Homebrew Formula Template & Renderer
- **Choice:**
  - Store template at `packaging/homebrew/agy-statusline.rb.tmpl` and executable renderer at `scripts/render-homebrew-formula.sh`.
  - `scripts/render-homebrew-formula.sh --version <X.Y.Z> --checksums <path/to/SHA256SUMS.txt> --output <path/to/agy-statusline.rb> [--repo drtwisted/agy-statusline]`:
    - Reads exact SHA256 digests from `SHA256SUMS.txt` for all 4 Unix archives (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`), failing non-zero if any digest is missing or malformed (must be 64 hex chars).
    - Substitutes version, repository, and all 4 SHA256 values into `class AgyStatusline < Formula` with `on_macos { on_arm ... on_intel ... }`, `on_linux { on_arm ... on_intel ... }`, `def install; bin.install "agy-statusline"; end`, and `test do; assert_match version.to_s, shell_output("#{bin}/agy-statusline --version"); end`.
- **Rationale:** Deterministic, pure-shell/POSIX-compatible rendering with strict validation guarantees generated Homebrew formulas are always valid Ruby and match exact release checksums.
- **Alternative Considered:** Inline heredoc inside `.github/workflows/release.yml`. Rejected because a standalone template + script can be validated locally and in CI on every commit.

### Decision 5: Token-Free Dry-Run Packaging Verification Script & CI Gate
- **Choice:** Create executable `scripts/verify-packaging.sh` that runs completely offline without any publish tokens and checks:
  1. `Cargo.toml` required metadata presence (`description`, `license`, `repository`, `homepage`, `readme`, `keywords`, `categories`, `rust-version`) and presence of `LICENSE` (containing `MIT` and `Kyrylo Omelchenko`) and `README.md`.
  2. `cargo package --list --locked --allow-dirty` succeeds, includes `src/main.rs`, `src/lib.rs`, `Cargo.toml`, `LICENSE`, `README.md`, and excludes `openspec/`, `.github/`, `scripts/`, `tests/fixtures/`.
  3. `cargo package --locked --allow-dirty --no-verify` (dry-run crate tarball build into `target/package/`) succeeds cleanly.
  4. Shell syntax validation (`sh -n install.sh`, `bash -n scripts/render-homebrew-formula.sh`, `bash -n scripts/verify-packaging.sh`), plus PowerShell static structural validation (checking required `Get-FileHash`, `SHA256SUMS.txt`, `-InstallDir`, and error-exit handling; runs `pwsh` syntax check if `pwsh` is installed).
  5. Offline end-to-end `install.sh` dry-run test using a temporary `file://` staging directory with a mock archive + `SHA256SUMS.txt`: verifies both successful installation (checksum match -> executable installed) and non-zero failure on checksum mismatch (destination untouched).
  6. Homebrew formula dry-run rendering with synthetic `SHA256SUMS.txt` -> checks no unreplaced placeholders remain and validates Ruby syntax via `ruby -c` (when `ruby` is available).
  7. Validates `.github/workflows/release.yml` YAML syntax and checks all 5 target triples + `SHA256SUMS.txt` appear in the workflow.
  - Wire `./scripts/verify-packaging.sh` into `.github/workflows/ci.yml` on Unix runners so packaging regressions are caught on every PR.
- **Rationale:** Exercises every single packaging artifact end-to-end without waiting for a tagged release or requiring secrets.

## Risks / Trade-offs

- **GitHub Actions `secrets.*` cannot be referenced directly in job-level `if:` expressions** → Mitigated by checking secrets inside step-level `env:` (`TOKEN: ${{ secrets.HOMEBREW_TAP_TOKEN }}` / `CARGO_REGISTRY_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN }}`) and exiting `0` cleanly with an informative notice when empty, guaranteeing valid GitHub Actions syntax and non-failing releases before credentials exist.
- **macOS `file://` URL support in `curl`** → Supported natively by `curl` on macOS and Linux; `install.sh` falls back cleanly to `curl -fsSL` (and supports `wget` for HTTP/HTTPS), enabling reliable offline `file://` dry-run testing in `scripts/verify-packaging.sh`.
- **PowerShell parser unavailable on macOS/Linux CI runners** → Mitigated by validating `install.ps1` with `pwsh` automatically on Windows/installed environments (including CI's `windows-latest` matrix runner!) while still running structural checks on Unix.
