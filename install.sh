#!/bin/sh
set -eu

REPO="${AGY_STATUSLINE_REPO:-drtwisted/agy-statusline}"
VERSION="${AGY_STATUSLINE_VERSION:-latest}"
INSTALL_DIR="${AGY_STATUSLINE_INSTALL_DIR:-${HOME:-}/.local/bin}"
BASE_URL="${AGY_STATUSLINE_BASE_URL:-}"
BIN_NAME="agy-statusline"

say() {
  printf '%s\n' "$*"
}

err() {
  printf 'error: %s\n' "$*" >&2
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1
}

detect_target() {
  os_name="$(uname -s)"
  arch_name="$(uname -m)"

  case "${os_name}" in
    Darwin)
      os_target="apple-darwin"
      ;;
    Linux)
      os_target="unknown-linux-musl"
      ;;
    *)
      err "unsupported operating system: ${os_name} (supported: Darwin, Linux)"
      return 1
      ;;
  esac

  case "${arch_name}" in
    arm64 | aarch64)
      arch_target="aarch64"
      ;;
    x86_64 | amd64)
      arch_target="x86_64"
      ;;
    *)
      err "unsupported architecture: ${arch_name} (supported: arm64/aarch64, x86_64/amd64)"
      return 1
      ;;
  esac

  printf '%s-%s\n' "${arch_target}" "${os_target}"
}

download_file() {
  url="$1"
  dest="$2"

  if need_cmd curl; then
    curl -fsSL -o "${dest}" "${url}"
  elif need_cmd wget; then
    wget -qO "${dest}" "${url}"
  else
    err "neither curl nor wget is installed"
    return 1
  fi
}

resolve_latest_tag() {
  if need_cmd curl; then
    effective_url="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest" 2>/dev/null || true)"
    tag="${effective_url##*/}"
    if [ -n "${tag}" ] && [ "${tag}" != "latest" ]; then
      printf '%s\n' "${tag}"
      return 0
    fi

    api_json="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" 2>/dev/null || true)"
    tag="$(printf '%s' "${api_json}" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
    if [ -n "${tag}" ]; then
      printf '%s\n' "${tag}"
      return 0
    fi
  elif need_cmd wget; then
    api_json="$(wget -qO- "https://api.github.com/repos/${REPO}/releases/latest" 2>/dev/null || true)"
    tag="$(printf '%s' "${api_json}" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
    if [ -n "${tag}" ]; then
      printf '%s\n' "${tag}"
      return 0
    fi
  else
    err "neither curl nor wget is installed"
    return 1
  fi

  err "failed to resolve latest release tag for ${REPO}; set AGY_STATUSLINE_VERSION explicitly"
  return 1
}

normalize_tag() {
  raw="$1"
  case "${raw}" in
    v*)
      printf '%s\n' "${raw}"
      ;;
    *)
      printf 'v%s\n' "${raw}"
      ;;
  esac
}

compute_sha256() {
  file_path="$1"
  if need_cmd sha256sum; then
    sha256sum "${file_path}" | awk '{print tolower($1)}'
  elif need_cmd shasum; then
    shasum -a 256 "${file_path}" | awk '{print tolower($1)}'
  else
    err "neither sha256sum nor shasum is installed"
    return 1
  fi
}

lookup_expected_sha256() {
  sums_file="$1"
  target_filename="$2"

  awk -v target="${target_filename}" '
    NF >= 2 {
      digest = tolower($1)
      name = $2
      sub(/^\*/, "", name)
      sub(/^\.\//, "", name)
      if (name == target) {
        print digest
        found = 1
        exit 0
      }
    }
    END {
      if (!found) {
        exit 1
      }
    }
  ' "${sums_file}"
}

main() {
  if [ -z "${INSTALL_DIR}" ]; then
    err "AGY_STATUSLINE_INSTALL_DIR is empty and HOME is unset"
    exit 1
  fi

  target="$(detect_target)"

  if [ "${VERSION}" = "latest" ]; then
    if [ -n "${BASE_URL}" ]; then
      err "AGY_STATUSLINE_VERSION must be set explicitly when AGY_STATUSLINE_BASE_URL is overridden and version is 'latest'"
      exit 1
    fi
    tag="$(resolve_latest_tag)"
  else
    tag="$(normalize_tag "${VERSION}")"
  fi

  if [ -n "${BASE_URL}" ]; then
    download_base="${BASE_URL%/}"
  else
    download_base="https://github.com/${REPO}/releases/download/${tag}"
  fi

  archive_name="${BIN_NAME}-${tag}-${target}.tar.gz"

  tmpdir="$(mktemp -d 2>/dev/null || mktemp -d -t agy-statusline-install)"
  trap 'rm -rf -- "${tmpdir}"' EXIT INT TERM

  archive_path="${tmpdir}/${archive_name}"
  sums_path="${tmpdir}/SHA256SUMS.txt"

  say "Downloading ${archive_name} (${tag})..."
  download_file "${download_base}/${archive_name}" "${archive_path}"
  download_file "${download_base}/SHA256SUMS.txt" "${sums_path}"

  if ! expected_sha="$(lookup_expected_sha256 "${sums_path}" "${archive_name}")"; then
    err "checksum entry for ${archive_name} not found in SHA256SUMS.txt"
    exit 1
  fi

  case "${expected_sha}" in
    *[!0-9a-f]* | "")
      err "malformed SHA256 digest in SHA256SUMS.txt for ${archive_name}: ${expected_sha}"
      exit 1
      ;;
  esac
  if [ "${#expected_sha}" -ne 64 ]; then
    err "invalid SHA256 digest length in SHA256SUMS.txt for ${archive_name}"
    exit 1
  fi

  actual_sha="$(compute_sha256 "${archive_path}")"
  if [ "${actual_sha}" != "${expected_sha}" ]; then
    err "SHA256 checksum mismatch for ${archive_name} (expected ${expected_sha}, got ${actual_sha})"
    exit 1
  fi

  extract_dir="${tmpdir}/extract"
  mkdir -p "${extract_dir}"
  tar -xzf "${archive_path}" -C "${extract_dir}"

  if [ ! -f "${extract_dir}/${BIN_NAME}" ]; then
    err "archive ${archive_name} did not contain ${BIN_NAME}"
    exit 1
  fi

  mkdir -p "${INSTALL_DIR}"
  staged_bin="${INSTALL_DIR}/.${BIN_NAME}.tmp.$$"
  cp "${extract_dir}/${BIN_NAME}" "${staged_bin}"
  chmod 755 "${staged_bin}"
  mv -f "${staged_bin}" "${INSTALL_DIR}/${BIN_NAME}"

  say "Installed ${BIN_NAME} to ${INSTALL_DIR}/${BIN_NAME}"
  case ":${PATH:-}:" in
    *":${INSTALL_DIR}:"*)
      ;;
    *)
      say "Note: ${INSTALL_DIR} is not in your PATH. Add it with:"
      say "  export PATH=\"${INSTALL_DIR}:\$PATH\""
      ;;
  esac
}

main "$@"
