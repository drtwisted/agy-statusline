//! O(1) bounded line-1 transcript reader and pure-Rust RFC 3339 timestamp parser (`B1`).

use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind, Read};
use std::path::Path;

use serde_json::Value;

use crate::ingest::context::TranscriptStart;

/// Maximum byte budget read from line 1 of a transcript JSONL file (64 KiB).
pub const MAX_LINE1_BYTES: usize = 64 * 1024;

/// Peeks only line 1 of a JSONL transcript file to extract its `"created_at"` timestamp.
///
/// Behavior:
/// - `None`, missing files, and 0-byte empty files return [`TranscriptStart::Pending`].
/// - Lines exceeding [`MAX_LINE1_BYTES`], invalid UTF-8/JSON, or missing/invalid RFC 3339
///   `"created_at"` fields return [`TranscriptStart::Invalid`] without reading line 2 or later.
/// - Valid line-1 timestamps return [`TranscriptStart::Available`] with UTC Unix epoch
///   milliseconds and the preserved raw string.
#[must_use]
pub fn peek_transcript_start(path: Option<&Path>) -> TranscriptStart {
    let Some(path) = path else {
        return TranscriptStart::Pending;
    };

    let file = match File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == ErrorKind::NotFound => return TranscriptStart::Pending,
        Err(err) => {
            return TranscriptStart::Invalid {
                reason: format!("failed to open transcript: {err}"),
            };
        }
    };

    let mut reader = BufReader::new(file).take((MAX_LINE1_BYTES + 1) as u64);
    let mut line_bytes = Vec::new();
    if let Err(err) = reader.read_until(b'\n', &mut line_bytes) {
        return TranscriptStart::Invalid {
            reason: format!("failed to read transcript line 1: {err}"),
        };
    }

    if line_bytes.is_empty() {
        return TranscriptStart::Pending;
    }

    if line_bytes.len() > MAX_LINE1_BYTES {
        return TranscriptStart::Invalid {
            reason: format!("transcript line 1 exceeds {MAX_LINE1_BYTES} byte limit"),
        };
    }

    if line_bytes.last() == Some(&b'\n') {
        line_bytes.pop();
        if line_bytes.last() == Some(&b'\r') {
            line_bytes.pop();
        }
    }

    let Ok(line) = std::str::from_utf8(&line_bytes) else {
        return TranscriptStart::Invalid {
            reason: "transcript line 1 is not valid UTF-8".to_owned(),
        };
    };

    let value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(err) => {
            return TranscriptStart::Invalid {
                reason: format!("invalid JSON on transcript line 1: {err}"),
            };
        }
    };

    let Some(raw) = value.get("created_at").and_then(Value::as_str) else {
        return TranscriptStart::Invalid {
            reason: "transcript line 1 missing string \"created_at\" field".to_owned(),
        };
    };

    let Some(created_at_epoch_ms) = parse_rfc3339_to_epoch_ms(raw) else {
        return TranscriptStart::Invalid {
            reason: format!("invalid RFC 3339 \"created_at\" timestamp: {raw:?}"),
        };
    };

    TranscriptStart::Available {
        created_at_epoch_ms,
        raw: raw.to_owned(),
    }
}

/// Parses an RFC 3339 timestamp (`YYYY-MM-DD[T|t| ]HH:MM:SS[.frac](Z|z|±HH:MM)`) into UTC Unix
/// epoch milliseconds.
///
/// Rejects invalid calendar dates (including non-leap-year Feb 29), out-of-range time fields
/// or timezone offsets, trailing garbage, and pre-1970 timestamps. Leap second `60` is clamped
/// safely to `59`.
#[must_use]
pub fn parse_rfc3339_to_epoch_ms(input: &str) -> Option<u64> {
    if !input.is_ascii() {
        return None;
    }

    let bytes = input.as_bytes();
    // Minimum valid form: `YYYY-MM-DDTHH:MM:SSZ` (20 bytes).
    if bytes.len() < 20 {
        return None;
    }

    let year = parse_digits_i64(&bytes[0..4])?;
    if bytes[4] != b'-' {
        return None;
    }
    let month = parse_digits_u32(&bytes[5..7])?;
    if !(1..=12).contains(&month) || bytes[7] != b'-' {
        return None;
    }
    let day = parse_digits_u32(&bytes[8..10])?;
    if day < 1 || day > days_in_month(year, month) {
        return None;
    }

    if !matches!(bytes[10], b'T' | b't' | b' ') {
        return None;
    }

    let hour = parse_digits_u32(&bytes[11..13])?;
    if hour > 23 || bytes[13] != b':' {
        return None;
    }
    let minute = parse_digits_u32(&bytes[14..16])?;
    if minute > 59 || bytes[16] != b':' {
        return None;
    }
    let second = parse_digits_u32(&bytes[17..19])?;
    if second > 60 {
        return None;
    }
    let clamped_second = second.min(59);

    let mut pos = 19;
    let mut millis = 0_u32;
    if bytes.get(pos) == Some(&b'.') {
        pos += 1;
        if pos >= bytes.len() || !bytes[pos].is_ascii_digit() {
            return None;
        }
        let mut frac_digits = 0_usize;
        let mut scale = 100_u32;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            if frac_digits < 3 {
                millis += u32::from(bytes[pos] - b'0') * scale;
                scale /= 10;
            }
            frac_digits += 1;
            pos += 1;
        }
    }

    let tz_byte = *bytes.get(pos)?;
    let offset_seconds = match tz_byte {
        b'Z' | b'z' => {
            if pos + 1 != bytes.len() {
                return None;
            }
            0_i64
        }
        b'+' | b'-' => {
            if pos + 6 != bytes.len() || bytes[pos + 3] != b':' {
                return None;
            }
            let off_hour = parse_digits_u32(&bytes[pos + 1..pos + 3])?;
            let off_min = parse_digits_u32(&bytes[pos + 4..pos + 6])?;
            if off_hour > 23 || off_min > 59 {
                return None;
            }
            let total = i64::from(off_hour) * 3_600 + i64::from(off_min) * 60;
            if tz_byte == b'+' { total } else { -total }
        }
        _ => return None,
    };

    let days = days_from_civil(year, month, day);
    let local_seconds = days
        .checked_mul(86_400)?
        .checked_add(i64::from(hour) * 3_600)?
        .checked_add(i64::from(minute) * 60)?
        .checked_add(i64::from(clamped_second))?;
    let utc_seconds = local_seconds.checked_sub(offset_seconds)?;
    if utc_seconds < 0 {
        return None;
    }

    u64::try_from(utc_seconds)
        .ok()?
        .checked_mul(1_000)?
        .checked_add(u64::from(millis))
}

fn parse_digits_u32(bytes: &[u8]) -> Option<u32> {
    let mut acc = 0_u32;
    for &byte in bytes {
        if !byte.is_ascii_digit() {
            return None;
        }
        acc = acc * 10 + u32::from(byte - b'0');
    }
    Some(acc)
}

fn parse_digits_i64(bytes: &[u8]) -> Option<i64> {
    parse_digits_u32(bytes).map(i64::from)
}

const fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

const fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Howard Hinnant's branchless `days_from_civil` algorithm relative to `1970-01-01`.
const fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + (day as i64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_file_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock must be after UNIX_EPOCH")
            .as_nanos();
        let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "agy-statusline-transcript-{name}-{}-{nanos}-{seq}.jsonl",
            std::process::id()
        ))
    }

    #[test]
    fn parses_rfc3339_utc_offsets_fractional_and_leap_years() {
        assert_eq!(parse_rfc3339_to_epoch_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_rfc3339_to_epoch_ms("2026-12-11T19:00:00Z"),
            Some(1_797_015_600_000)
        );
        // Same instant with +02:00 offset and .250 fractional seconds
        assert_eq!(
            parse_rfc3339_to_epoch_ms("2026-12-11T21:00:00.250+02:00"),
            Some(1_797_015_600_250)
        );
        // Same instant with -05:00 offset
        assert_eq!(
            parse_rfc3339_to_epoch_ms("2026-12-11T14:00:00-05:00"),
            Some(1_797_015_600_000)
        );
        // Leap year 2024-02-29 valid; non-leap 2025-02-29 invalid; 2000-02-29 valid; 1900-02-29 invalid
        assert!(parse_rfc3339_to_epoch_ms("2024-02-29T00:00:00Z").is_some());
        assert_eq!(parse_rfc3339_to_epoch_ms("2025-02-29T00:00:00Z"), None);
        assert!(parse_rfc3339_to_epoch_ms("2000-02-29T00:00:00Z").is_some());
        // Leap second clamped cleanly
        assert_eq!(
            parse_rfc3339_to_epoch_ms("1970-01-01T00:00:60Z"),
            Some(59_000)
        );
        // Pre-1970 and invalid dates/offsets rejected
        assert_eq!(parse_rfc3339_to_epoch_ms("1969-12-31T23:59:59Z"), None);
        assert_eq!(parse_rfc3339_to_epoch_ms("1970-01-01T00:00:00+01:00"), None);
        assert_eq!(parse_rfc3339_to_epoch_ms("2026-13-01T00:00:00Z"), None);
        assert_eq!(parse_rfc3339_to_epoch_ms("2026-12-11T24:00:00Z"), None);
        assert_eq!(parse_rfc3339_to_epoch_ms("2026-12-11T19:00:00+24:00"), None);
        assert_eq!(parse_rfc3339_to_epoch_ms("2026-12-11T19:00:00.Z"), None);
    }

    #[test]
    fn peek_handles_pending_valid_and_oversized_or_malformed_line1() {
        assert_eq!(peek_transcript_start(None), TranscriptStart::Pending);

        let missing = temp_file_path("missing");
        assert_eq!(
            peek_transcript_start(Some(&missing)),
            TranscriptStart::Pending
        );

        let empty = temp_file_path("empty");
        fs::write(&empty, b"").expect("write empty file");
        assert_eq!(
            peek_transcript_start(Some(&empty)),
            TranscriptStart::Pending
        );
        let _ = fs::remove_file(&empty);

        let valid = temp_file_path("valid");
        fs::write(
            &valid,
            b"{\"created_at\":\"2026-12-11T19:00:00Z\"}\n{broken line 2\n",
        )
        .expect("write valid line 1");
        assert_eq!(
            peek_transcript_start(Some(&valid)),
            TranscriptStart::Available {
                created_at_epoch_ms: 1_797_015_600_000,
                raw: "2026-12-11T19:00:00Z".to_owned(),
            }
        );
        let _ = fs::remove_file(&valid);

        let malformed = temp_file_path("malformed");
        fs::write(
            &malformed,
            b"{not json\n{\"created_at\":\"2026-12-11T19:00:00Z\"}\n",
        )
        .expect("write malformed line 1");
        assert!(matches!(
            peek_transcript_start(Some(&malformed)),
            TranscriptStart::Invalid { .. }
        ));
        let _ = fs::remove_file(&malformed);

        let oversized = temp_file_path("oversized");
        let mut big = vec![b' '; MAX_LINE1_BYTES + 8];
        big.extend_from_slice(b"\n{\"created_at\":\"2026-12-11T19:00:00Z\"}\n");
        fs::write(&oversized, &big).expect("write oversized line 1");
        assert!(matches!(
            peek_transcript_start(Some(&oversized)),
            TranscriptStart::Invalid { .. }
        ));
        let _ = fs::remove_file(&oversized);
    }
}
