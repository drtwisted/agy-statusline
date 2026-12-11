# agy-statusline

Customizable status line and interactive workbench TUI for Antigravity CLI (`agy`).

## Installation

### Shell / PowerShell Installers (GitHub Releases with SHA256 verification)

**macOS & Linux:**

```sh
curl -fsSL https://github.com/drtwisted/agy-statusline/releases/latest/download/install.sh | sh
```

Optional environment variables for `install.sh`:
- `AGY_STATUSLINE_VERSION`: pin a specific tag (for example `v0.1.0` or `0.1.0`; defaults to `latest`).
- `AGY_STATUSLINE_INSTALL_DIR`: target directory (defaults to `$HOME/.local/bin`).
- `AGY_STATUSLINE_BASE_URL`: override download base URL (useful for mirrors or offline `file://` verification).
- `AGY_STATUSLINE_REPO`: override GitHub repository slug (defaults to `drtwisted/agy-statusline`).

**Windows (PowerShell):**

```powershell
irm https://github.com/drtwisted/agy-statusline/releases/latest/download/install.ps1 | iex
```

Or download and invoke with explicit parameters (`-Version`, `-InstallDir`, `-BaseUrl`, `-Repo`). By default `install.ps1` installs into `$env:LOCALAPPDATA\agy-statusline\bin` after verifying `SHA256SUMS.txt`.

### Homebrew (macOS & Linux)

```sh
brew install drtwisted/tap/agy-statusline
```

### Cargo (crates.io)

```sh
cargo install agy-statusline
```

## Usage

Check the installed version:

```sh
agy-statusline --version
```

Render a `statusLine` from piped Antigravity CLI JSON:

```sh
cat tests/fixtures/payloads/idle.json | agy-statusline
```

Render a single-line window title (`--title`) from piped JSON:

```sh
cat tests/fixtures/payloads/idle.json | agy-statusline --title
```

Run `agy-statusline` directly in an interactive terminal to launch the workbench TUI.

## Local Verification

Run formatting, lint, test, benchmark, and packaging checks:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
./scripts/bench-cold-start.sh
./scripts/verify-packaging.sh
```

## License

MIT — see [LICENSE](LICENSE).
