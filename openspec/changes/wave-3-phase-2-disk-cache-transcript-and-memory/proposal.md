# Proposal

## Why

Keeping piped renders under the 20ms cold-start target across 300ms Antigravity repaints requires an atomic disk TTL cache with negative caching, an O(1) line-1 transcript reader for Session Clock (`B1`), and a fast, safe cross-platform system memory collector (`D5`) compatible with `unsafe_code = "deny"`.

## What Changes

- Implement `src/ingest/cache.rs`:
  - Cross-platform cache directory resolver (`AGY_STATUSLINE_CACHE_DIR` -> `$XDG_CACHE_HOME/agy-statusline` -> `~/.cache/agy-statusline` on Unix/macOS or `%LOCALAPPDATA%\agy-statusline\cache` with temp fallback on Windows) with injectable env lookup for deterministic tests.
  - Deterministic hex-hashed cache keys per `(collector_id, scope_key)` and `CachePolicy` defaults (Git `C1` = 2s, Git `C2`/`C3` = 15s, negative cache = 5s).
  - Atomic sibling temp-file + `fs::rename` writes (skipping `fsync` for fast ephemeral cache performance), positive and negative cache lookup with TTL expiry, and transparent recovery from corrupt/truncated cache files.
- Implement `src/ingest/transcript.rs`:
  - O(1) line-1 `BufReader` peek bounded to 64 KiB, pure-Rust RFC 3339 timestamp parser (UTC and numeric offsets, fractional seconds), returning `TranscriptStart::Available`, `TranscriptStart::Pending` (missing/empty — never negatively cached), or `TranscriptStart::Invalid` (malformed line 1 — never scans line 2+).
- Implement `src/ingest/memory.rs`:
  - Add `sysinfo = { version = "0.33", default-features = false, features = ["system"] }` (or latest MSRV-1.85-compatible `sysinfo`) to `Cargo.toml`, refreshing RAM only (`MemoryRefreshKind::nothing().with_ram()`) behind an injectable provider trait returning `Option<MemoryInfo>`.
- Re-export cache, transcript, and memory APIs from `src/ingest/mod.rs`.
- Add offline unit and integration tests (`tests/ingest_cache_transcript_memory.rs`) covering path precedence, TTL expiry, negative caching, corrupt cache recovery, Wave 1 transcript fixtures (`valid_line1.jsonl`, `empty.jsonl`, `malformed_line1.jsonl`), 64 KiB line cap, RFC 3339 edge cases, and memory collection.

## Capabilities

### New Capabilities
- `ingest-cache-transcript-and-memory`: Cross-platform atomic disk TTL cache with negative caching, O(1) line-1 transcript peek (`B1`), and cross-platform system memory collection (`D5`).

### Modified Capabilities

## Impact

- Parent wave reference: `openspec/changes/wave-3-data-ingestion-and-cache/`.
- Depends on: `wave-3-phase-1-stdin-adapter-and-demand-model`.
- Consumed by: `wave-3-phase-3-git-collectors-and-pipeline`, Wave 5 (`session_clock` and `memory` widgets), and Wave 7 (`doctor`).
