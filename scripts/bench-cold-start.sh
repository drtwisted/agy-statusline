#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

SKIP_BUILD="${SKIP_BUILD:-0}"
WARMUP_RUNS="${WARMUP_RUNS:-5}"
MEASURE_RUNS="${MEASURE_RUNS:-50}"
MAX_P95_MS="${MAX_P95_MS:-20}"
BIN_PATH="${BIN_PATH:-${REPO_ROOT}/target/release/agy-statusline}"

cd "${REPO_ROOT}"

if [[ "${SKIP_BUILD}" != "1" ]]; then
  cargo build --release --locked
fi

if [[ ! -x "${BIN_PATH}" ]]; then
  echo "error: release binary not found or not executable at ${BIN_PATH}" >&2
  exit 1
fi

python3 - "${BIN_PATH}" "${REPO_ROOT}" "${WARMUP_RUNS}" "${MEASURE_RUNS}" "${MAX_P95_MS}" <<'PY'
import math
import pathlib
import subprocess
import sys
import time

bin_path = sys.argv[1]
repo_root = pathlib.Path(sys.argv[2])
warmup_runs = int(sys.argv[3])
measure_runs = int(sys.argv[4])
max_p95_ms = float(sys.argv[5])

if warmup_runs < 0 or measure_runs <= 0:
    print(
        f"error: invalid run counts (WARMUP_RUNS={warmup_runs}, MEASURE_RUNS={measure_runs})",
        file=sys.stderr,
    )
    sys.exit(2)

scenarios = [
    ("statusLine/idle", [], repo_root / "tests/fixtures/payloads/idle.json"),
    ("statusLine/working", [], repo_root / "tests/fixtures/payloads/working.json"),
    ("title/idle", ["--title"], repo_root / "tests/fixtures/payloads/idle.json"),
    ("title/working", ["--title"], repo_root / "tests/fixtures/payloads/working.json"),
]


def percentile_nearest_rank(sorted_values: list[float], pct: float) -> float:
    n = len(sorted_values)
    idx = max(0, min(n - 1, math.ceil((pct / 100.0) * n) - 1))
    return sorted_values[idx]


all_samples_ms: list[float] = []
failed = False

print(
    f"Cold-start benchmark: bin={bin_path} warmup={warmup_runs} runs={measure_runs} max_p95_ms={max_p95_ms:.2f}"
)

for name, args, fixture_path in scenarios:
    payload = fixture_path.read_bytes()
    cmd = [bin_path, *args]

    for i in range(warmup_runs):
        proc = subprocess.run(cmd, input=payload, capture_output=True, check=False)
        if proc.returncode != 0:
            print(
                f"error: warmup invocation {i + 1} for {name} exited with {proc.returncode}: "
                f"{proc.stderr.decode('utf-8', errors='replace')}",
                file=sys.stderr,
            )
            sys.exit(1)

    samples_ms: list[float] = []
    for i in range(measure_runs):
        start_ns = time.perf_counter_ns()
        proc = subprocess.run(cmd, input=payload, capture_output=True, check=False)
        elapsed_ns = time.perf_counter_ns() - start_ns
        if proc.returncode != 0:
            print(
                f"error: measured invocation {i + 1} for {name} exited with {proc.returncode}: "
                f"{proc.stderr.decode('utf-8', errors='replace')}",
                file=sys.stderr,
            )
            sys.exit(1)
        samples_ms.append(elapsed_ns / 1_000_000.0)

    samples_ms.sort()
    p50 = percentile_nearest_rank(samples_ms, 50.0)
    p95 = percentile_nearest_rank(samples_ms, 95.0)
    peak = samples_ms[-1]
    all_samples_ms.extend(samples_ms)

    status = "PASS"
    if p95 >= max_p95_ms:
        status = "FAIL"
        failed = True

    print(
        f"  {name:<20} p50={p50:6.2f}ms  p95={p95:6.2f}ms  max={peak:6.2f}ms  [{status}]"
    )

all_samples_ms.sort()
overall_p50 = percentile_nearest_rank(all_samples_ms, 50.0)
overall_p95 = percentile_nearest_rank(all_samples_ms, 95.0)
overall_max = all_samples_ms[-1]
print(
    f"  {'overall':<20} p50={overall_p50:6.2f}ms  p95={overall_p95:6.2f}ms  max={overall_max:6.2f}ms"
)

if failed:
    print(
        f"error: one or more scenarios exceeded cold-start threshold (p95 >= {max_p95_ms:.2f}ms)",
        file=sys.stderr,
    )
    sys.exit(1)
PY
