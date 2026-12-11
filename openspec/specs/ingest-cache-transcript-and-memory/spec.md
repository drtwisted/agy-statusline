# ingest-cache-transcript-and-memory Specification

## Purpose

Defines the cross-platform atomic disk TTL cache (with negative caching and corruption recovery), the O(1) line-1 transcript peek collector (`B1`), and the demand-driven cross-platform host memory collector (`D5`) in `src/ingest/`.

## Requirements

### Requirement: Cross-platform cache directory resolution
The cache subsystem SHALL resolve the cache root directory using deterministic precedence: `AGY_STATUSLINE_CACHE_DIR` first, then `$XDG_CACHE_HOME/agy-statusline`, falling back to `$HOME/.cache/agy-statusline` on Unix/macOS and `%LOCALAPPDATA%\agy-statusline\cache` (or OS temp fallback) on Windows, ignoring empty or whitespace-only values.

#### Scenario: Environment override beats XDG and platform defaults
- **WHEN** `AGY_STATUSLINE_CACHE_DIR` and `XDG_CACHE_HOME` are both set to non-blank paths
- **THEN** the resolver selects `AGY_STATUSLINE_CACHE_DIR`

#### Scenario: Platform defaults when no overrides are set
- **WHEN** neither `AGY_STATUSLINE_CACHE_DIR` nor `XDG_CACHE_HOME` is set
- **THEN** the resolver selects `$HOME/.cache/agy-statusline` on Unix/macOS and `%LOCALAPPDATA%\agy-statusline\cache` on Windows (falling back to the temp directory if `%LOCALAPPDATA%` is absent)

### Requirement: Atomic disk TTL cache with positive, negative, and corrupt-entry handling
The disk cache SHALL derive short deterministic filesystem-safe keys from `(collector_id, scope_key)`, return fresh positive or negative entries strictly within their configured TTL, expire stale entries deterministically against an injectable clock, write updates via sibling temp-file atomic renames without `fsync`, and treat missing or corrupted cache files as transparent misses without panicking.

#### Scenario: Fresh positive cache hit and deterministic TTL expiration
- **WHEN** a serializable value is stored with a 2,000 ms TTL at timestamp `T`
- **THEN** reading at `T + 1_999` returns a positive `Hit(value)` and reading at `T + 2_000` returns `Miss`

#### Scenario: Negative cache hit suppresses repeated failed refreshes
- **WHEN** a negative entry is stored with a 5,000 ms TTL at timestamp `T`
- **THEN** reading at `T + 4_999` returns `NegativeHit` and reading at `T + 5_000` returns `Miss`

#### Scenario: Truncated or malformed cache file recovers transparently
- **WHEN** a cache file on disk contains invalid JSON or an incompatible cache envelope version
- **THEN** reading returns `Miss` without panicking and a subsequent write atomically replaces the file cleanly

### Requirement: O(1) line-1 transcript peek and RFC 3339 timestamp parsing (B1)
The transcript collector SHALL read only the first line of `transcript_path` capped at 64 KiB, parse its `"created_at"` field as an RFC 3339 timestamp (UTC `Z` or numeric `±HH:MM` offset with optional fractional seconds), return `TranscriptStart::Pending` for omitted, missing, or 0-byte files, and return `TranscriptStart::Invalid` for malformed line-1 content or over-cap lines without scanning line 2 or panicking.

#### Scenario: Valid line-1 transcript extracts UTC epoch milliseconds
- **WHEN** `peek_transcript_start` reads `tests/fixtures/transcripts/valid_line1.jsonl`
- **THEN** it returns `TranscriptStart::Available` with exact UTC epoch milliseconds for `2026-12-11T19:00:00Z` and preserves the raw timestamp string

#### Scenario: Missing or empty transcript returns Pending
- **WHEN** `peek_transcript_start` receives `None`, a nonexistent file path, or `tests/fixtures/transcripts/empty.jsonl`
- **THEN** it returns `TranscriptStart::Pending`

#### Scenario: Malformed line 1 or oversized line 1 returns Invalid without reading line 2
- **WHEN** `peek_transcript_start` reads `tests/fixtures/transcripts/malformed_line1.jsonl` (whose line 2 contains a valid timestamp) or a file whose first line exceeds 64 KiB
- **THEN** it returns `TranscriptStart::Invalid` without scanning subsequent lines

#### Scenario: Parsing RFC 3339 offsets and fractional seconds
- **WHEN** line 1 contains timestamps with positive/negative UTC offsets (e.g., `2026-12-11T21:00:00.250+02:00` or `2026-12-11T14:00:00-05:00`) and leap-year dates
- **THEN** the parser converts each to exact UTC epoch milliseconds and rejects invalid calendar dates or offsets

### Requirement: Cross-platform host memory collector (D5)
The memory collector SHALL query host physical RAM metrics using minimal RAM-only OS queries behind an injectable provider interface, computing `total_bytes`, `used_bytes`, `available_bytes`, and bounded `used_percentage` (`0.0..=100.0`), and returning `None` gracefully if total RAM is zero or unavailable.

#### Scenario: Live host memory collection returns valid RAM snapshot
- **WHEN** the default host memory collector runs on a supported platform
- **THEN** it returns `Some(MemoryInfo)` with `total_bytes > 0`, `used_bytes <= total_bytes`, and `used_percentage` in `0.0..=100.0`

#### Scenario: Zero-total memory reading degrades cleanly to None
- **WHEN** an injected test memory provider reports `total_bytes == 0`
- **THEN** the collector returns `None` without dividing by zero or panicking
