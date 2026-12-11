# Design

## Context

See `proposal.md` and parent design `openspec/changes/wave-3-data-ingestion-and-cache/design.md`.

Phase 1 delivered `StdinPayload`, `RenderContext`, `TranscriptStart`, `MemoryInfo`, `DataDemand`, and `GitEligibility` in `src/ingest/`. Phase 2 implements the disk TTL cache, `B1` line-1 transcript peek, and `D5` memory collector that Phase 3's Git collectors and top-level ingestion pipeline will consume.

## Goals / Non-Goals

**Goals:**
- Implement `src/ingest/cache.rs`: deterministic cross-platform cache dir resolution, collision-resistant filename hashing, atomic sibling temp-file + rename persistence (without `fsync`), positive + negative TTL caching, and corruption tolerance.
- Implement `src/ingest/transcript.rs`: O(1) bounded line-1 reader (64 KiB cap) + pure-Rust RFC 3339 parser converting to UTC epoch milliseconds.
- Implement `src/ingest/memory.rs`: RAM-only `sysinfo` (`default-features = false, features = ["system"]`) behind a clean `MemoryProvider` trait for deterministic testing while respecting `unsafe_code = "deny"`.

**Non-Goals:**
- Git subprocess execution (`C1`–`C3`) or the top-level `ingest_from_bytes` orchestrator (Phase 3).

## Decisions

### Decision 1: Atomic Disk TTL Cache & Key Hashing (`src/ingest/cache.rs`)
- **Choice:**
  - Cache dir precedence via injectable env lookup (`resolve_cache_dir_with_env` + `resolve_cache_dir`):
    1. `AGY_STATUSLINE_CACHE_DIR`
    2. `$XDG_CACHE_HOME/agy-statusline`
    3. Unix/macOS: `$HOME/.cache/agy-statusline` (falling back to `std::env::temp_dir().join("agy-statusline-cache")` if `HOME` unset so cache never fails render!)
       Windows: `%LOCALAPPDATA%\agy-statusline\cache` (falling back to `std::env::temp_dir().join("agy-statusline-cache")`)
  - Key derivation: sanitize `collector_id` (alphanumeric + `-`/`_`), hash `"{collector_id}\0{scope_key}"` with 128-bit FNV-1a (`u128` -> 32 lowercase hex chars), filename `<collector_id>-<hex>.json`. Pure Rust, zero extra hash crates, collision-resistant and path-length-safe on Windows.
  - `CachePolicy` struct with defaults:
    - `git_core_ttl_ms: 2_000`
    - `git_worktree_ttl_ms: 15_000`
    - `git_remote_ttl_ms: 15_000`
    - `negative_ttl_ms: 5_000`
  - `CacheLookup<T>`: `Hit(T)` | `NegativeHit` | `Miss`.
  - Envelope: `{ schema_version: 1, written_at_ms: u64, ttl_ms: u64, kind: EntryKind (Ok | Negative), value: Option<T> }`. Entry is fresh iff `now_epoch_ms >= written_at_ms && now_epoch_ms - written_at_ms < ttl_ms` (also handle clock skew cleanly: if `now_epoch_ms < written_at_ms`, treat as `Miss` so a backward clock jump never pins stale entries forever!).
  - Atomic write: ensure cache dir exists (`create_dir_all`), create sibling temp file `.<filename>.<pid>.<counter>.tmp` using `create_new(true)`, write JSON, drop handle, `fs::rename` over target (cleaning up temp file on error). Deliberately omit `sync_all()` to avoid macOS `F_FULLFSYNC` 5–15ms stalls.
- **Rationale:** Zero extra dependencies, sub-millisecond reads/writes, resilient against concurrent 300ms invocations and clock jumps.

### Decision 2: O(1) Line-1 Transcript Peek & Pure-Rust RFC 3339 Parser (`src/ingest/transcript.rs`)
- **Choice:**
  - `pub const MAX_LINE1_BYTES: usize = 64 * 1024;`
  - Open file with `File::open` (missing -> `TranscriptStart::Pending`), wrap in `BufReader`, read up to `MAX_LINE1_BYTES + 1` bytes using `.take((MAX_LINE1_BYTES + 1) as u64)` and `read_until(b'\n', &mut buf)`.
  - If `buf.is_empty()` -> `TranscriptStart::Pending`.
  - If `buf.len() > MAX_LINE1_BYTES` -> `TranscriptStart::Invalid { reason: ... }` (even if no newline was seen yet, preventing unbounded reads on giant single-line files).
  - Strip trailing `\r\n` / `\n`; parse JSON object for string field `"created_at"`.
  - Parse RFC 3339 timestamp with `parse_rfc3339_to_epoch_ms(&str) -> Option<u64>`: supports `YYYY-MM-DD[T|t| ]HH:MM:SS[.frac](Z|z|+HH:MM|-HH:MM)`, validates month/day (including Gregorian leap years), hour/minute/second (`0..=59`, plus `60` leap second clamped safely), offset bounds (`<= 23:59`), converts civil date to Unix days via Howard Hinnant's branchless `days_from_civil` formula, applies offset, returns UTC epoch ms (`u64`, rejecting pre-1970 timestamps cleanly).
- **Rationale:** Strictly O(1) I/O bounded at 64 KiB, zero external datetime crates, exact UTC conversion.

### Decision 3: RAM-Only Host Memory Collector (`src/ingest/memory.rs`)
- **Choice:**
  - Add `sysinfo = { version = "0.33", default-features = false, features = ["system"] }` to `Cargo.toml`.
  - Define `pub trait MemoryProvider { fn read_memory(&self) -> Option<(u64, u64, u64)>; }` (returning `(total_bytes, used_bytes, available_bytes)`) with `SysinfoMemoryProvider` implementing it via `System::new_with_specifics(RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()))`.
  - Provide `collect_memory() -> Option<MemoryInfo>` and `collect_memory_with(&dyn MemoryProvider) -> Option<MemoryInfo>`: reject `total_bytes == 0`, clamp `used_bytes = used_bytes.min(total_bytes)`, compute `used_percentage = ((used_bytes as f64 / total_bytes as f64) * 100.0).clamp(0.0, 100.0)`.
- **Rationale:** `<1ms` native OS query on macOS/Linux musl/Windows, zero `unsafe` in our crate, and 100% deterministic unit tests via `MemoryProvider`.

## Risks / Trade-offs

- **Windows `fs::rename` over an existing cache file**: Rust's `std::fs::rename` uses `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` on Windows, which atomically replaces existing targets unless transiently locked; any transient cache write error is non-fatal and cleans up the `.tmp` file.
- **System clock skew backward between cache write and read**: Treating `now_epoch_ms < written_at_ms` as `Miss` prevents permanently pinned stale cache entries if NTP steps the clock backward.
