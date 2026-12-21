#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

TMP_DIR="$(mktemp -d 2>/dev/null || mktemp -d -t agy-verify-packaging)"
trap 'rm -rf -- "${TMP_DIR}"' EXIT INT TERM

fail() {
  echo "FAIL: $*" >&2
  exit 1
}

step() {
  echo "==> $*"
}

step "1. Checking Cargo.toml metadata, LICENSE, and README.md"
python3 - "${REPO_ROOT}" <<'PY'
import pathlib
import sys

try:
    import tomllib
except ModuleNotFoundError:
    tomllib = None

repo = pathlib.Path(sys.argv[1])
cargo_raw = (repo / "Cargo.toml").read_text(encoding="utf-8")

if tomllib is not None:
    pkg = tomllib.loads(cargo_raw)["package"]
    required_keys = [
        "name",
        "version",
        "edition",
        "rust-version",
        "description",
        "license",
        "repository",
        "homepage",
        "readme",
        "keywords",
        "categories",
        "include",
    ]
    for k in required_keys:
        if not pkg.get(k):
            raise SystemExit(f"Cargo.toml missing [package].{k}")
    assert pkg["license"] == "MIT", f"unexpected license: {pkg['license']}"
    assert 1 <= len(pkg["keywords"]) <= 5, "keywords must have 1..5 entries"
    assert len(pkg["categories"]) >= 1, "categories must not be empty"
else:
    for field in (
        "description =",
        "license = \"MIT\"",
        "repository =",
        "homepage =",
        "readme = \"README.md\"",
        "keywords =",
        "categories =",
        "rust-version =",
        "include =",
    ):
        if field not in cargo_raw:
            raise SystemExit(f"Cargo.toml missing '{field}'")

license_text = (repo / "LICENSE").read_text(encoding="utf-8")
if "MIT License" not in license_text or "Kyrylo Omelchenko" not in license_text:
    raise SystemExit("LICENSE must be MIT with copyright holder Kyrylo Omelchenko")

readme_text = (repo / "README.md").read_text(encoding="utf-8")
for marker in ("install.sh", "install.ps1", "brew install", "cargo install"):
    if marker not in readme_text:
        raise SystemExit(f"README.md missing channel reference '{marker}'")
PY

step "2. Checking cargo package --list and dry-run package tarball"
package_list="$(cargo package --list --locked --allow-dirty)"
for required_file in "Cargo.toml" "Cargo.lock" "LICENSE" "README.md" "src/main.rs" "src/lib.rs"; do
  if ! grep -Fxq "${required_file}" <<<"${package_list}"; then
    fail "cargo package --list missing required file '${required_file}'"
  fi
done
for forbidden_prefix in "openspec/" ".github/" "scripts/" "tests/fixtures/"; do
  if grep -q "^${forbidden_prefix}" <<<"${package_list}"; then
    fail "cargo package --list unexpectedly included '${forbidden_prefix}'"
  fi
done

if ! cargo package --locked --allow-dirty --no-verify --offline >/dev/null 2>&1; then
  cargo package --locked --allow-dirty --no-verify
fi

step "3. Checking installer & script syntax"
[[ -x "${REPO_ROOT}/install.sh" ]] || fail "install.sh must be executable"
[[ -x "${REPO_ROOT}/scripts/render-homebrew-formula.sh" ]] || fail "scripts/render-homebrew-formula.sh must be executable"
[[ -x "${REPO_ROOT}/scripts/verify-packaging.sh" ]] || fail "scripts/verify-packaging.sh must be executable"

sh -n "${REPO_ROOT}/install.sh"
bash -n "${REPO_ROOT}/scripts/render-homebrew-formula.sh"
bash -n "${REPO_ROOT}/scripts/verify-packaging.sh"

python3 - "${REPO_ROOT}/install.ps1" <<'PY'
import pathlib, sys
text = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
for marker in (
    "$Version",
    "$InstallDir",
    "$BaseUrl",
    "$Repo",
    "SHA256SUMS.txt",
    "Get-FileHash",
    "Expand-Archive",
    "throw ",
):
    if marker not in text:
        raise SystemExit(f"install.ps1 missing structural marker '{marker}'")
PY

if command -v pwsh >/dev/null 2>&1; then
  pwsh -NoLogo -NoProfile -Command '
    $errors = $null
    [System.Management.Automation.Language.Parser]::ParseFile("'"${REPO_ROOT}/install.ps1"'", [ref]$null, [ref]$errors) | Out-Null
    if ($errors.Count -gt 0) {
      $errors | ForEach-Object { Write-Error $_ }
      exit 1
    }
  '
fi

step "4. Running offline file:// end-to-end test of install.sh"
python3 - "${REPO_ROOT}" "${TMP_DIR}" <<'PY'
import hashlib
import os
import pathlib
import platform
import subprocess
import sys
import tarfile

repo = pathlib.Path(sys.argv[1])
tmp = pathlib.Path(sys.argv[2])

sys_name = platform.system()
mach = platform.machine().lower()
if sys_name == "Darwin":
    os_target = "apple-darwin"
elif sys_name == "Linux":
    os_target = "unknown-linux-musl"
else:
    raise SystemExit(f"unsupported OS for offline install.sh test: {sys_name}")

arch_target = "aarch64" if mach in ("arm64", "aarch64") else "x86_64"
target = f"{arch_target}-{os_target}"
tag = "v0.1.0"
archive_name = f"agy-statusline-{tag}-{target}.tar.gz"

stage = tmp / "install-stage"
dist = tmp / "install-dist"
install_dir = tmp / "install-bin"
stage.mkdir(parents=True)
dist.mkdir(parents=True)

mock_bin = stage / "agy-statusline"
mock_bin.write_text("#!/bin/sh\necho 'agy-statusline 0.1.0'\n", encoding="utf-8")
mock_bin.chmod(0o755)

archive_path = dist / archive_name
with tarfile.open(archive_path, "w:gz") as tf:
    tf.add(mock_bin, arcname="agy-statusline")

digest = hashlib.sha256(archive_path.read_bytes()).hexdigest()
(dist / "SHA256SUMS.txt").write_text(f"{digest}  {archive_name}\n", encoding="utf-8")

env = os.environ.copy()
env.update(
    {
        "AGY_STATUSLINE_VERSION": tag,
        "AGY_STATUSLINE_INSTALL_DIR": str(install_dir),
        "AGY_STATUSLINE_BASE_URL": dist.as_uri(),
    }
)

res_ok = subprocess.run(["sh", str(repo / "install.sh")], env=env, capture_output=True, text=True)
if res_ok.returncode != 0:
    raise SystemExit(f"install.sh valid checksum test failed:\n{res_ok.stderr}")

installed = install_dir / "agy-statusline"
if not installed.is_file() or not os.access(installed, os.X_OK):
    raise SystemExit("install.sh did not install executable agy-statusline")

ver_out = subprocess.check_output([str(installed), "--version"], text=True).strip()
if ver_out != "agy-statusline 0.1.0":
    raise SystemExit(f"unexpected installed binary --version output: {ver_out!r}")

installed.write_text("#!/bin/sh\necho 'sentinel'\n", encoding="utf-8")
installed.chmod(0o755)
(dist / "SHA256SUMS.txt").write_text(f"{'0' * 64}  {archive_name}\n", encoding="utf-8")

res_bad = subprocess.run(["sh", str(repo / "install.sh")], env=env, capture_output=True, text=True)
if res_bad.returncode == 0:
    raise SystemExit("install.sh unexpectedly succeeded with mismatched checksum")

if "sentinel" not in installed.read_text(encoding="utf-8"):
    raise SystemExit("install.sh overwrote destination binary after checksum mismatch")
PY

step "5. Testing Homebrew formula rendering and Ruby syntax"
SAMPLE_SUMS="${TMP_DIR}/homebrew-SHA256SUMS.txt"
SAMPLE_FORMULA="${TMP_DIR}/agy-statusline.rb"
cat > "${SAMPLE_SUMS}" <<'EOF'
1111111111111111111111111111111111111111111111111111111111111111  agy-statusline-v0.1.0-aarch64-apple-darwin.tar.gz
2222222222222222222222222222222222222222222222222222222222222222  agy-statusline-v0.1.0-x86_64-apple-darwin.tar.gz
3333333333333333333333333333333333333333333333333333333333333333  agy-statusline-v0.1.0-x86_64-unknown-linux-musl.tar.gz
4444444444444444444444444444444444444444444444444444444444444444  agy-statusline-v0.1.0-aarch64-unknown-linux-musl.tar.gz
EOF

"${REPO_ROOT}/scripts/render-homebrew-formula.sh" \
  --version "0.1.0" \
  --checksums "${SAMPLE_SUMS}" \
  --output "${SAMPLE_FORMULA}"

if grep -qE '__[A-Z0-9_]+__' "${SAMPLE_FORMULA}"; then
  fail "rendered Homebrew formula contains unreplaced placeholders"
fi

for expected_target in \
  "agy-statusline-v0.1.0-aarch64-apple-darwin.tar.gz" \
  "agy-statusline-v0.1.0-x86_64-apple-darwin.tar.gz" \
  "agy-statusline-v0.1.0-x86_64-unknown-linux-musl.tar.gz" \
  "agy-statusline-v0.1.0-aarch64-unknown-linux-musl.tar.gz" \
  "1111111111111111111111111111111111111111111111111111111111111111" \
  "2222222222222222222222222222222222222222222222222222222222222222" \
  "3333333333333333333333333333333333333333333333333333333333333333" \
  "4444444444444444444444444444444444444444444444444444444444444444"; do
  grep -Fq "${expected_target}" "${SAMPLE_FORMULA}" || fail "rendered formula missing '${expected_target}'"
done

if command -v ruby >/dev/null 2>&1; then
  ruby -c "${SAMPLE_FORMULA}" >/dev/null
fi

MISSING_SUMS="${TMP_DIR}/missing-SHA256SUMS.txt"
printf '%s\n' "1111111111111111111111111111111111111111111111111111111111111111  agy-statusline-v0.1.0-aarch64-apple-darwin.tar.gz" > "${MISSING_SUMS}"
if "${REPO_ROOT}/scripts/render-homebrew-formula.sh" \
  --version "0.1.0" \
  --checksums "${MISSING_SUMS}" \
  --output "${TMP_DIR}/should-not-succeed.rb" >/dev/null 2>&1; then
  fail "render-homebrew-formula.sh succeeded despite missing target checksums"
fi

step "6. Validating .github/workflows/release.yml and .github/workflows/ci.yml"
if command -v ruby >/dev/null 2>&1; then
  ruby -ryaml -e '
    release = YAML.safe_load(File.read(".github/workflows/release.yml"))
    ci = YAML.safe_load(File.read(".github/workflows/ci.yml"))

    targets = release.dig("jobs", "build", "strategy", "matrix", "include").map { |m| m["target"] }
    expected = %w[
      aarch64-apple-darwin
      x86_64-apple-darwin
      x86_64-unknown-linux-musl
      aarch64-unknown-linux-musl
      x86_64-pc-windows-msvc
    ]
    missing = expected - targets
    raise "release.yml missing targets: #{missing.join(", ")}" unless missing.empty?

    release["jobs"].each do |job_name, job_def|
      job_if = job_def["if"].to_s
      raise "job #{job_name} references secrets in job-level if" if job_if.include?("secrets.")
    end

    raise "ci.yml missing jobs" unless ci.is_a?(Hash) && ci["jobs"].is_a?(Hash)

    toolchain_toml = File.read("rust-toolchain.toml")
    channel = toolchain_toml[/^\s*channel\s*=\s*"([^"]+)"/, 1]
    raise "rust-toolchain.toml missing channel" if channel.nil? || channel.empty?

    { "ci.yml" => ci, "release.yml" => release }.each do |wf_name, wf|
      found_toolchain_step = false
      wf["jobs"].each do |job_name, job_def|
        (job_def["steps"] || []).each do |step_def|
          uses = step_def["uses"].to_s
          next unless uses.start_with?("dtolnay/rust-toolchain@")

          found_toolchain_step = true
          ref = uses.split("@", 2)[1]
          explicit = step_def.dig("with", "toolchain").to_s.strip
          if ref == "master"
            if explicit.empty?
              raise "#{wf_name} job #{job_name} uses dtolnay/rust-toolchain@master without required with.toolchain"
            elsif explicit != channel
              raise "#{wf_name} job #{job_name} pins toolchain #{explicit} != rust-toolchain.toml #{channel}"
            end
          elsif ref != channel
            raise "#{wf_name} job #{job_name} uses dtolnay/rust-toolchain@#{ref} != rust-toolchain.toml #{channel}"
          end
        end
      end
      raise "#{wf_name} missing dtolnay/rust-toolchain step" unless found_toolchain_step
    end
  '
fi

grep -Fq "SHA256SUMS.txt" "${REPO_ROOT}/.github/workflows/release.yml" || fail "release.yml missing SHA256SUMS.txt"

echo "PASS: all token-free packaging checks succeeded"
