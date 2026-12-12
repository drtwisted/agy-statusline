//! Shared `E6` numeric, currency, percentage, duration, byte, and URL formatting helpers.

use crate::config::{GlobalConfig, NumberFormatConfig, NumberFormatMode, WidgetInstance};

/// Upper bound on explicit decimal precision to keep formatted strings compact and bounded.
pub const MAX_FORMAT_DECIMALS: u8 = 6;

const SI_UNITS: &[(f64, &str)] = &[(1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "k")];
const IEC_UNITS: &[&str] = &["B", "KiB", "MiB", "GiB", "TiB"];

/// Resolves the effective [`NumberFormatConfig`] for `instance`, falling back to `globals`.
#[must_use]
pub const fn effective_number_format(
    instance: &WidgetInstance,
    globals: &GlobalConfig,
) -> NumberFormatConfig {
    match instance.number_format {
        Some(cfg) => cfg,
        None => globals.number_format,
    }
}

/// Formats an unsigned integer according to `cfg` (`precise`, `compact`, `whole`).
#[must_use]
pub fn format_u64(value: u64, cfg: NumberFormatConfig) -> String {
    match cfg.mode {
        NumberFormatMode::Precise => match cfg.decimals {
            None | Some(0) => value.to_string(),
            Some(d) => {
                let d = usize::from(d.min(MAX_FORMAT_DECIMALS));
                format!("{value}.{:0<d$}", "")
            }
        },
        NumberFormatMode::Whole => match cfg.decimals {
            None | Some(0) => value.to_string(),
            Some(d) => {
                let d = usize::from(d.min(MAX_FORMAT_DECIMALS));
                format!("{value}.{:0<d$}", "")
            }
        },
        NumberFormatMode::Compact => {
            if value < 1_000 {
                match cfg.decimals {
                    None | Some(0) => value.to_string(),
                    Some(d) => {
                        let d = usize::from(d.min(MAX_FORMAT_DECIMALS));
                        format!("{value}.{:0<d$}", "")
                    }
                }
            } else {
                format_compact_magnitude(value as f64, cfg.decimals)
            }
        }
    }
}

/// Formats a floating-point number according to `cfg`, safely handling non-finite values and `-0.0`.
#[must_use]
pub fn format_f64(value: f64, cfg: NumberFormatConfig) -> String {
    if !value.is_finite() {
        return "--".to_owned();
    }
    let clean = normalize_zero(value);

    match cfg.mode {
        NumberFormatMode::Precise => {
            let d = usize::from(cfg.decimals.unwrap_or(2).min(MAX_FORMAT_DECIMALS));
            format_fixed_signed(clean, d)
        }
        NumberFormatMode::Whole => {
            let d = usize::from(cfg.decimals.unwrap_or(0).min(MAX_FORMAT_DECIMALS));
            format_fixed_signed(clean, d)
        }
        NumberFormatMode::Compact => {
            let abs = clean.abs();
            if abs >= 1_000.0 {
                let magnitude = format_compact_magnitude(abs, cfg.decimals);
                if clean.is_sign_negative() && magnitude != "0" {
                    format!("-{magnitude}")
                } else {
                    magnitude
                }
            } else if let Some(d) = cfg.decimals {
                let d = usize::from(d.min(MAX_FORMAT_DECIMALS));
                format_fixed_signed(clean, d)
            } else {
                format_compact_small_float(clean)
            }
        }
    }
}

/// Formats a USD monetary amount according to `cfg`, safely handling non-finite values and `-0.0`.
#[must_use]
pub fn format_currency_usd(amount: f64, cfg: NumberFormatConfig) -> String {
    if !amount.is_finite() {
        return "$--".to_owned();
    }
    let clean = normalize_zero(amount);
    let abs = clean.abs();

    let (is_neg, body) = match cfg.mode {
        NumberFormatMode::Precise => {
            let d = usize::from(cfg.decimals.unwrap_or(2).min(MAX_FORMAT_DECIMALS));
            format_abs_fixed_parts(clean, d)
        }
        NumberFormatMode::Whole => {
            let d = usize::from(cfg.decimals.unwrap_or(0).min(MAX_FORMAT_DECIMALS));
            format_abs_fixed_parts(clean, d)
        }
        NumberFormatMode::Compact => {
            if abs >= 1_000.0 {
                let magnitude = format_compact_magnitude(abs, cfg.decimals);
                (clean.is_sign_negative() && magnitude != "0", magnitude)
            } else {
                let d = usize::from(cfg.decimals.unwrap_or(2).min(MAX_FORMAT_DECIMALS));
                format_abs_fixed_parts(clean, d)
            }
        }
    };

    if is_neg {
        format!("-${body}")
    } else {
        format!("${body}")
    }
}

/// Formats a percentage value (where `44.1` represents `44.1%`) according to `cfg`.
#[must_use]
pub fn format_percent(value: f64, cfg: NumberFormatConfig) -> String {
    if !value.is_finite() {
        return "--%".to_owned();
    }
    let clean = normalize_zero(value);

    let formatted = match cfg.mode {
        NumberFormatMode::Precise => {
            let d = usize::from(cfg.decimals.unwrap_or(1).min(MAX_FORMAT_DECIMALS));
            format_fixed_signed(clean, d)
        }
        NumberFormatMode::Whole => {
            let d = usize::from(cfg.decimals.unwrap_or(0).min(MAX_FORMAT_DECIMALS));
            format_fixed_signed(clean, d)
        }
        NumberFormatMode::Compact => {
            if let Some(d) = cfg.decimals {
                let d = usize::from(d.min(MAX_FORMAT_DECIMALS));
                format_fixed_signed(clean, d)
            } else {
                format_compact_small_float(clean)
            }
        }
    };

    format!("{formatted}%")
}

/// Formats a duration in seconds as a compact string such as `45s`, `3m12s`, `4h30m`, or `2d3h`.
#[must_use]
pub fn format_duration_secs(seconds: u64) -> String {
    if seconds < 60 {
        return format!("{seconds}s");
    }
    if seconds < 3_600 {
        let mins = seconds / 60;
        let secs = seconds % 60;
        return if secs == 0 {
            format!("{mins}m")
        } else {
            format!("{mins}m{secs}s")
        };
    }
    if seconds < 86_400 {
        let hours = seconds / 3_600;
        let mins = (seconds % 3_600) / 60;
        return if mins == 0 {
            format!("{hours}h")
        } else {
            format!("{hours}h{mins}m")
        };
    }

    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    if hours == 0 {
        format!("{days}d")
    } else {
        format!("{days}d{hours}h")
    }
}

/// Formats a byte count using binary IEC units (`B`, `KiB`, `MiB`, `GiB`, `TiB`).
#[must_use]
pub fn format_bytes_iec(bytes: u64, cfg: NumberFormatConfig) -> String {
    if bytes < 1_024 {
        return format!("{bytes}B");
    }

    let mut scaled = bytes as f64;
    let mut unit_idx = 0usize;
    while scaled >= 1_024.0 && unit_idx + 1 < IEC_UNITS.len() {
        scaled /= 1_024.0;
        unit_idx += 1;
    }

    let decimals = match cfg.mode {
        NumberFormatMode::Precise => {
            usize::from(cfg.decimals.unwrap_or(2).min(MAX_FORMAT_DECIMALS))
        }
        NumberFormatMode::Whole => usize::from(cfg.decimals.unwrap_or(0).min(MAX_FORMAT_DECIMALS)),
        NumberFormatMode::Compact => {
            usize::from(cfg.decimals.unwrap_or(1).min(MAX_FORMAT_DECIMALS))
        }
    };

    // Promote if rounding pushes the value to 1024 in the current unit (e.g., 1023.99 MiB -> 1 GiB).
    let factor = 10_f64.powi(i32::try_from(decimals).unwrap_or(0));
    let mut rounded = (scaled * factor).round() / factor;
    if rounded >= 1_024.0 && unit_idx + 1 < IEC_UNITS.len() {
        scaled /= 1_024.0;
        unit_idx += 1;
        rounded = (scaled * factor).round() / factor;
    }

    let num_str = if cfg.mode == NumberFormatMode::Compact && cfg.decimals.is_none() {
        trim_trailing_dot_zero(format!("{rounded:.decimals$}"))
    } else {
        format!("{rounded:.decimals$}")
    };

    format!("{num_str}{}", IEC_UNITS[unit_idx])
}

/// Sanitizes a hyperlink URL for safe OSC 8 emission.
///
/// Strips ASCII control characters (`0x00..=0x1F`, `0x7F`), trims whitespace, rejects empty
/// strings, and optionally enforces an `http://` or `https://` scheme with a non-empty target.
#[must_use]
pub fn sanitize_hyperlink_url(raw: &str, require_http_scheme: bool) -> Option<String> {
    let cleaned: String = raw.chars().filter(|ch| !ch.is_ascii_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return None;
    }

    if require_http_scheme {
        let rest = strip_ascii_prefix_ignore_case(trimmed, "https://")
            .or_else(|| strip_ascii_prefix_ignore_case(trimmed, "http://"))?;
        if rest.is_empty() {
            return None;
        }
    }

    Some(trimmed.to_owned())
}

fn strip_ascii_prefix_ignore_case<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let head = input.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        Some(&input[prefix.len()..])
    } else {
        None
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn format_abs_fixed_parts(value: f64, decimals: usize) -> (bool, String) {
    let factor = 10_f64.powi(i32::try_from(decimals).unwrap_or(0));
    let rounded_abs = (value.abs() * factor).round() / factor;
    let is_neg = value.is_sign_negative() && rounded_abs > 0.0;
    (is_neg, format!("{rounded_abs:.decimals$}"))
}

fn format_fixed_signed(value: f64, decimals: usize) -> String {
    let (is_neg, body) = format_abs_fixed_parts(value, decimals);
    if is_neg { format!("-{body}") } else { body }
}

fn format_compact_small_float(value: f64) -> String {
    let (is_neg, body) = format_abs_fixed_parts(value, 1);
    let trimmed = trim_trailing_dot_zero(body);
    if is_neg && trimmed != "0" {
        format!("-{trimmed}")
    } else {
        trimmed
    }
}

fn format_compact_magnitude(abs: f64, explicit_decimals: Option<u8>) -> String {
    let decimals = usize::from(explicit_decimals.unwrap_or(1).min(MAX_FORMAT_DECIMALS));
    let factor = 10_f64.powi(i32::try_from(decimals).unwrap_or(0));

    let mut chosen_idx = SI_UNITS.len() - 1;
    for (idx, &(divisor, _)) in SI_UNITS.iter().enumerate() {
        if abs >= divisor {
            chosen_idx = idx;
            break;
        }
    }

    let mut scaled = abs / SI_UNITS[chosen_idx].0;
    let mut rounded = (scaled * factor).round() / factor;
    if rounded >= 1_000.0 && chosen_idx > 0 {
        chosen_idx -= 1;
        scaled = abs / SI_UNITS[chosen_idx].0;
        rounded = (scaled * factor).round() / factor;
    }

    let body = format!("{rounded:.decimals$}");
    let num_str = if explicit_decimals.is_none() {
        trim_trailing_dot_zero(body)
    } else {
        body
    };

    format!("{num_str}{}", SI_UNITS[chosen_idx].1)
}

fn trim_trailing_dot_zero(mut value: String) -> String {
    if let Some(stripped) = value.strip_suffix(".0") {
        value.truncate(stripped.len());
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_u64_honors_compact_precise_and_whole_modes() {
        let compact = NumberFormatConfig {
            mode: NumberFormatMode::Compact,
            decimals: None,
        };
        assert_eq!(format_u64(0, compact), "0");
        assert_eq!(format_u64(999, compact), "999");
        assert_eq!(format_u64(12_000, compact), "12k");
        assert_eq!(format_u64(12_400, compact), "12.4k");
        assert_eq!(format_u64(1_500_000, compact), "1.5M");
        assert_eq!(format_u64(999_990, compact), "1M");

        let compact_two = NumberFormatConfig {
            mode: NumberFormatMode::Compact,
            decimals: Some(2),
        };
        assert_eq!(format_u64(12_000, compact_two), "12.00k");

        let precise = NumberFormatConfig {
            mode: NumberFormatMode::Precise,
            decimals: None,
        };
        assert_eq!(format_u64(12_400, precise), "12400");

        let whole = NumberFormatConfig {
            mode: NumberFormatMode::Whole,
            decimals: None,
        };
        assert_eq!(format_u64(12_400, whole), "12400");
    }

    #[test]
    fn format_f64_currency_and_percent_handle_edge_cases_safely() {
        let compact = NumberFormatConfig::default();
        let precise = NumberFormatConfig {
            mode: NumberFormatMode::Precise,
            decimals: Some(3),
        };
        let whole = NumberFormatConfig {
            mode: NumberFormatMode::Whole,
            decimals: None,
        };

        assert_eq!(format_f64(f64::NAN, compact), "--");
        assert_eq!(format_f64(f64::INFINITY, compact), "--");
        assert_eq!(format_f64(-0.0, compact), "0");
        assert_eq!(format_f64(-0.001, whole), "0");
        assert_eq!(format_f64(12.3456, precise), "12.346");
        assert_eq!(format_f64(12_400.0, compact), "12.4k");

        assert_eq!(format_currency_usd(f64::NAN, compact), "$--");
        assert_eq!(format_currency_usd(-0.0, compact), "$0.00");
        assert_eq!(format_currency_usd(4.86, compact), "$4.86");
        assert_eq!(format_currency_usd(4.86, whole), "$5");
        assert_eq!(format_currency_usd(-1.25, compact), "-$1.25");
        assert_eq!(format_currency_usd(1_250.0, compact), "$1.3k");
        assert_eq!(format_currency_usd(4.86, precise), "$4.860");

        assert_eq!(format_percent(f64::NEG_INFINITY, compact), "--%");
        assert_eq!(format_percent(-0.0, compact), "0%");
        assert_eq!(format_percent(44.1, compact), "44.1%");
        assert_eq!(format_percent(44.0, compact), "44%");
        assert_eq!(format_percent(44.6, whole), "45%");
        assert_eq!(format_percent(44.123, precise), "44.123%");
    }

    #[test]
    fn format_duration_and_bytes_cover_all_scales() {
        assert_eq!(format_duration_secs(0), "0s");
        assert_eq!(format_duration_secs(45), "45s");
        assert_eq!(format_duration_secs(120), "2m");
        assert_eq!(format_duration_secs(95), "1m35s");
        assert_eq!(format_duration_secs(3_600), "1h");
        assert_eq!(format_duration_secs(16_200), "4h30m");
        assert_eq!(format_duration_secs(86_400), "1d");
        assert_eq!(format_duration_secs(90_000), "1d1h");

        let compact = NumberFormatConfig::default();
        let whole = NumberFormatConfig {
            mode: NumberFormatMode::Whole,
            decimals: None,
        };
        let precise = NumberFormatConfig {
            mode: NumberFormatMode::Precise,
            decimals: None,
        };

        assert_eq!(format_bytes_iec(512, compact), "512B");
        assert_eq!(format_bytes_iec(2_048, compact), "2KiB");
        assert_eq!(format_bytes_iec(8 * 1_024 * 1_024 * 1_024, compact), "8GiB");
        assert_eq!(
            format_bytes_iec(8 * 1_024 * 1_024 * 1_024, precise),
            "8.00GiB"
        );
        assert_eq!(format_bytes_iec(1_536 * 1_024 * 1_024, whole), "2GiB");
    }

    #[test]
    fn sanitize_hyperlink_url_strips_controls_and_enforces_http_when_requested() {
        assert_eq!(sanitize_hyperlink_url("   \x1b\x07\n ", false), None);
        assert_eq!(
            sanitize_hyperlink_url("  https://github.com/org/repo\x1b[0m\x07\n ", true),
            Some("https://github.com/org/repo[0m".to_owned())
        );
        assert_eq!(
            sanitize_hyperlink_url("http://localhost:8080/status", true),
            Some("http://localhost:8080/status".to_owned())
        );
        assert_eq!(sanitize_hyperlink_url("https://", true), None);
        assert_eq!(sanitize_hyperlink_url("javascript:alert(1)", true), None);
        assert_eq!(
            sanitize_hyperlink_url("file:///Users/dev/project", true),
            None
        );
        assert_eq!(
            sanitize_hyperlink_url("file:///Users/dev/project\x07", false),
            Some("file:///Users/dev/project".to_owned())
        );
    }
}
