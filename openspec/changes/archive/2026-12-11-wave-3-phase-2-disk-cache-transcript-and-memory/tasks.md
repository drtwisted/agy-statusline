# Tasks

## 1. Cross-Platform Atomic Disk TTL Cache

- [x] 1.1 Implement `src/ingest/cache.rs` with cross-platform cache directory resolution (`resolve_cache_dir`, `resolve_cache_dir_with_env`), deterministic 128-bit FNV-1a key hashing, `CachePolicy` defaults (2s `C1`, 15s `C2`/`C3`, 5s negative), `DiskCache` (`get`, `put_ok`, `put_negative`, `CacheLookup`), sibling temp-file atomic rename writes without `fsync`, clock-skew protection, and corrupt-file recovery, verified via `cargo test --lib ingest::cache`

## 2. O(1) Line-1 Transcript Peek (B1)

- [x] 2.1 Implement `src/ingest/transcript.rs` with 64 KiB bounded line-1 reading (`MAX_LINE1_BYTES`), pure-Rust RFC 3339 timestamp parser (`parse_rfc3339_to_epoch_ms`), and `peek_transcript_start` returning `TranscriptStart::{Available, Pending, Invalid}`, verified via `cargo test --lib ingest::transcript`

## 3. System Memory Collector (D5)

- [x] 3.1 Add minimal `sysinfo` (`default-features = false, features = ["system"]`) to `Cargo.toml`, implement `src/ingest/memory.rs` with `MemoryProvider`, `SysinfoMemoryProvider`, `collect_memory`, and `collect_memory_with`, and re-export all public Phase 2 APIs from `src/ingest/mod.rs`, verified via `cargo test --lib ingest::memory`

## 4. Integration Tests and Workspace Quality Gates

- [x] 4.1 Add `tests/ingest_cache_transcript_memory.rs` covering cache directory precedence, positive/negative TTL boundaries, corrupt/version-mismatch cache recovery, all 3 Wave 1 transcript fixtures (`valid_line1.jsonl`, `empty.jsonl`, `malformed_line1.jsonl`), 64 KiB oversized line-1 rejection, RFC 3339 offsets/leap years, and live + injected `MemoryProvider` tests; verify full workspace gates pass (`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, and `openspec validate wave-3-phase-2-disk-cache-transcript-and-memory --strict`)
