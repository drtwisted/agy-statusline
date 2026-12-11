#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
TEMPLATE_PATH="${REPO_ROOT}/packaging/homebrew/agy-statusline.rb.tmpl"

VERSION=""
CHECKSUMS_PATH=""
OUTPUT_PATH=""
REPO="drtwisted/agy-statusline"

usage() {
  cat <<'EOF'
Usage: render-homebrew-formula.sh --version <X.Y.Z> --checksums <path> --output <path> [--repo <owner/name>]
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --version)
      VERSION="${2:-}"
      shift 2
      ;;
    --checksums)
      CHECKSUMS_PATH="${2:-}"
      shift 2
      ;;
    --output)
      OUTPUT_PATH="${2:-}"
      shift 2
      ;;
    --repo)
      REPO="${2:-}"
      shift 2
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

VERSION="${VERSION#v}"

if [[ -z "${VERSION}" || -z "${CHECKSUMS_PATH}" || -z "${OUTPUT_PATH}" || -z "${REPO}" ]]; then
  echo "error: --version, --checksums, and --output are required" >&2
  usage >&2
  exit 2
fi

if [[ ! "${VERSION}" =~ ^[0-9]+\.[0-9]+\.[0-9]+([+-][0-9A-Za-z.-]+)?$ ]]; then
  echo "error: invalid semantic version '${VERSION}'" >&2
  exit 1
fi

if [[ ! "${REPO}" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]]; then
  echo "error: invalid repository slug '${REPO}'" >&2
  exit 1
fi

if [[ ! -f "${TEMPLATE_PATH}" ]]; then
  echo "error: template not found at ${TEMPLATE_PATH}" >&2
  exit 1
fi

if [[ ! -f "${CHECKSUMS_PATH}" ]]; then
  echo "error: checksums file not found at ${CHECKSUMS_PATH}" >&2
  exit 1
fi

lookup_sha256() {
  local archive_name="$1"
  local digest

  digest="$(
    awk -v target="${archive_name}" '
      NF >= 2 {
        d = tolower($1)
        f = $2
        sub(/^\*/, "", f)
        sub(/^\.\//, "", f)
        if (f == target) {
          print d
          found = 1
          exit 0
        }
      }
      END {
        if (!found) {
          exit 1
        }
      }
    ' "${CHECKSUMS_PATH}" || true
  )"

  if [[ -z "${digest}" ]]; then
    echo "error: missing checksum entry for ${archive_name} in ${CHECKSUMS_PATH}" >&2
    exit 1
  fi

  if [[ ! "${digest}" =~ ^[0-9a-f]{64}$ ]]; then
    echo "error: malformed SHA256 digest for ${archive_name}: '${digest}'" >&2
    exit 1
  fi

  printf '%s\n' "${digest}"
}

SHA_DARWIN_ARM64="$(lookup_sha256 "agy-statusline-v${VERSION}-aarch64-apple-darwin.tar.gz")"
SHA_DARWIN_X64="$(lookup_sha256 "agy-statusline-v${VERSION}-x86_64-apple-darwin.tar.gz")"
SHA_LINUX_X64="$(lookup_sha256 "agy-statusline-v${VERSION}-x86_64-unknown-linux-musl.tar.gz")"
SHA_LINUX_ARM64="$(lookup_sha256 "agy-statusline-v${VERSION}-aarch64-unknown-linux-musl.tar.gz")"

mkdir -p "$(dirname "${OUTPUT_PATH}")"

rendered="$(cat "${TEMPLATE_PATH}")"
rendered="${rendered//__REPO__/${REPO}}"
rendered="${rendered//__VERSION__/${VERSION}}"
rendered="${rendered//__SHA256_DARWIN_ARM64__/${SHA_DARWIN_ARM64}}"
rendered="${rendered//__SHA256_DARWIN_X64__/${SHA_DARWIN_X64}}"
rendered="${rendered//__SHA256_LINUX_ARM64__/${SHA_LINUX_ARM64}}"
rendered="${rendered//__SHA256_LINUX_X64__/${SHA_LINUX_X64}}"

if grep -qE '__[A-Z0-9_]+__' <<<"${rendered}"; then
  echo "error: unreplaced template placeholder remained in rendered formula" >&2
  exit 1
fi

printf '%s\n' "${rendered}" > "${OUTPUT_PATH}"
echo "Rendered Homebrew formula to ${OUTPUT_PATH}"
