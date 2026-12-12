//! Escape-free Unicode grapheme width measurement, ANSI stripping, and truncation.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Result of truncating escape-free text to a target column budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruncateResult {
    /// Truncated (or unchanged) escape-free UTF-8 string.
    pub text: String,
    /// Measured terminal display width of [`Self::text`] in cells.
    pub width: usize,
    /// `true` when [`Self::text`] was shortened to fit within `max_width`.
    pub truncated: bool,
}

/// Strips ANSI escape sequences (CSI, BEL/ST-terminated OSC, DCS/SOS/PM/APC, and ESC sequences).
#[must_use]
pub fn strip_ansi(input: &str) -> String {
    if !input.contains('\x1b') {
        return input.to_owned();
    }

    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut chunk_start = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] != 0x1b {
            i += 1;
            continue;
        }

        if chunk_start < i {
            out.push_str(&input[chunk_start..i]);
        }

        i = skip_escape_sequence(bytes, i);
        chunk_start = i;
    }

    if chunk_start < bytes.len() {
        out.push_str(&input[chunk_start..]);
    }

    out
}

fn skip_escape_sequence(bytes: &[u8], esc_idx: usize) -> usize {
    let len = bytes.len();
    let next = esc_idx + 1;
    if next >= len {
        return len;
    }

    match bytes[next] {
        // CSI: ESC [ ... (0x20..=0x3F)* (0x40..=0x7E)
        b'[' => {
            let mut j = next + 1;
            while j < len && matches!(bytes[j], 0x20..=0x3f) {
                j += 1;
            }
            if j < len && matches!(bytes[j], 0x40..=0x7e) {
                j + 1
            } else {
                j
            }
        }
        // OSC: ESC ] ... (BEL | ESC \)
        b']' => skip_until_bel_or_st(bytes, next + 1, true),
        // DCS (P), SOS (X), PM (^), APC (_): ESC <type> ... (ESC \)
        b'P' | b'X' | b'^' | b'_' => skip_until_bel_or_st(bytes, next + 1, false),
        // nF escape sequences: ESC (0x20..=0x2F)+ (0x30..=0x7E)
        0x20..=0x2f => {
            let mut j = next + 1;
            while j < len && matches!(bytes[j], 0x20..=0x2f) {
                j += 1;
            }
            if j < len && matches!(bytes[j], 0x30..=0x7e) {
                j + 1
            } else {
                j
            }
        }
        // 2-byte ESC sequence: ESC (0x30..=0x7E)
        0x30..=0x7e => next + 1,
        // Lone ESC before non-escape byte
        _ => next,
    }
}

fn skip_until_bel_or_st(bytes: &[u8], start: usize, allow_bel: bool) -> usize {
    let mut j = start;
    while j < bytes.len() {
        if allow_bel && bytes[j] == 0x07 {
            return j + 1;
        }
        if bytes[j] == 0x1b && j + 1 < bytes.len() && bytes[j + 1] == b'\\' {
            return j + 2;
        }
        j += 1;
    }
    bytes.len()
}

const fn is_pua_codepoint(ch: char) -> bool {
    matches!(
        ch,
        '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}'
    )
}

const fn is_regional_indicator(ch: char) -> bool {
    matches!(ch, '\u{1f1e6}'..='\u{1f1ff}')
}

/// Measures the terminal cell width of a single extended grapheme cluster.
///
/// - Control-only graphemes measure `0`.
/// - Private Use Area Nerd Font glyphs measure `1`.
/// - Compound emoji clusters (ZWJ, VS16, enclosing keycaps, flag pairs) measure `2`.
/// - All other graphemes fall back to `unicode-width` clamped to `0..=2`.
#[must_use]
pub fn grapheme_width(grapheme: &str) -> usize {
    if grapheme.chars().all(char::is_control) {
        return 0;
    }

    if grapheme.chars().any(is_pua_codepoint) {
        return 1;
    }

    let mut regional_count = 0usize;
    let mut is_compound_emoji = false;
    for ch in grapheme.chars() {
        if matches!(ch, '\u{200d}' | '\u{fe0f}' | '\u{20e3}') {
            is_compound_emoji = true;
            break;
        }
        if is_regional_indicator(ch) {
            regional_count += 1;
            if regional_count >= 2 {
                is_compound_emoji = true;
                break;
            }
        }
    }

    if is_compound_emoji {
        return 2;
    }

    UnicodeWidthStr::width(grapheme).min(2)
}

/// Measures the terminal cell width of escape-free `plain` text per extended grapheme cluster.
#[must_use]
pub fn display_width_plain(plain: &str) -> usize {
    if plain.is_empty() {
        return 0;
    }
    if plain.is_ascii() {
        return plain.bytes().filter(|b| !b.is_ascii_control()).count();
    }
    plain.graphemes(true).map(grapheme_width).sum()
}

/// Measures the terminal cell width of `input` after stripping ANSI and OSC 8 escape sequences.
#[must_use]
pub fn display_width(input: &str) -> usize {
    if !input.contains('\x1b') {
        return display_width_plain(input);
    }
    let plain = strip_ansi(input);
    display_width_plain(&plain)
}

/// Truncates escape-free `plain` text to fit within `max_width` terminal columns.
///
/// Never splits UTF-8 codepoints or extended grapheme clusters. Appends ASCII `...` when
/// truncating into a budget of `>= 4` cells, hard-clips without `...` for budgets `1..=3`,
/// and returns empty text for budget `0`.
#[must_use]
pub fn truncate_to_width(plain: &str, max_width: usize) -> TruncateResult {
    let total_width = display_width_plain(plain);
    if total_width <= max_width {
        return TruncateResult {
            text: plain.to_owned(),
            width: total_width,
            truncated: false,
        };
    }

    if max_width == 0 {
        return TruncateResult {
            text: String::new(),
            width: 0,
            truncated: true,
        };
    }

    let use_ellipsis = max_width >= 4;
    let prefix_budget = if use_ellipsis {
        max_width - 3
    } else {
        max_width
    };

    let mut out = String::with_capacity(plain.len().min(max_width * 4));
    let mut used = 0usize;

    for g in plain.graphemes(true) {
        let gw = grapheme_width(g);
        if used + gw > prefix_budget {
            break;
        }
        out.push_str(g);
        used += gw;
    }

    if use_ellipsis {
        out.push_str("...");
        used += 3;
    }

    TruncateResult {
        text: out,
        width: used,
        truncated: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_ansi_removes_csi_osc_dcs_nf_and_esc_sequences() {
        let sgr = "\x1b[1;38;2;255;85;0mhello\x1b[0m";
        assert_eq!(strip_ansi(sgr), "hello");

        let osc8_st = "\x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\";
        assert_eq!(strip_ansi(osc8_st), "link");

        let osc_bel = "\x1b]0;window title\x07ok";
        assert_eq!(strip_ansi(osc_bel), "ok");

        let dcs_apc = "\x1bP1$q\x1b\\mid\x1b_apc\x1b\\end";
        assert_eq!(strip_ansi(dcs_apc), "midend");

        let nf_and_2byte = "\x1b(B\x1b7plain\x1b8";
        assert_eq!(strip_ansi(nf_and_2byte), "plain");
    }

    #[test]
    fn grapheme_width_handles_ascii_cjk_emoji_pua_combining_and_controls() {
        assert_eq!(grapheme_width("a"), 1);
        assert_eq!(grapheme_width("你"), 2);
        assert_eq!(grapheme_width("e\u{0301}"), 1);
        assert_eq!(grapheme_width("\u{0301}"), 0);
        assert_eq!(grapheme_width("\x07"), 0);
        assert_eq!(grapheme_width("\n"), 0);
        assert_eq!(grapheme_width("\u{e0a0}"), 1);
        assert_eq!(grapheme_width("\u{e0b1}"), 1);
        assert_eq!(grapheme_width("\u{f0001}"), 1);
        assert_eq!(grapheme_width("👨‍👩‍👧‍👦"), 2);
        assert_eq!(grapheme_width("⚙️"), 2);
        assert_eq!(grapheme_width("1️⃣"), 2);
        assert_eq!(grapheme_width("🇺🇸"), 2);
        assert_eq!(grapheme_width("🌿"), 2);
    }

    #[test]
    fn display_width_ignores_ansi_and_osc8_escapes() {
        let wrapped =
            "\x1b]8;;https://github.com/org/repo\x1b\\\x1b[32m\u{e0a0} main\x1b[0m\x1b]8;;\x1b\\";
        assert_eq!(display_width(wrapped), 6);
        assert_eq!(display_width_plain("\u{e0a0} main"), 6);

        let emoji_line = "\x1b[1m👨‍👩‍👧‍👦 你好\x1b[0m";
        assert_eq!(display_width(emoji_line), 7);
    }

    #[test]
    fn truncate_to_width_covers_within_budget_ellipsis_hard_clip_and_zero() {
        let exact = truncate_to_width("hello", 5);
        assert_eq!(
            exact,
            TruncateResult {
                text: "hello".to_owned(),
                width: 5,
                truncated: false,
            }
        );

        let wider = truncate_to_width("hello", 10);
        assert!(!wider.truncated);
        assert_eq!(wider.width, 5);

        let ascii_clip = truncate_to_width("abcdefgh", 6);
        assert_eq!(
            ascii_clip,
            TruncateResult {
                text: "abc...".to_owned(),
                width: 6,
                truncated: true,
            }
        );

        // Wide CJK boundary: "你好世界" (width 8) into budget 6 -> prefix budget 3 -> only "你" (width 2) + "..." = 5
        let cjk_clip = truncate_to_width("你好世界", 6);
        assert_eq!(
            cjk_clip,
            TruncateResult {
                text: "你...".to_owned(),
                width: 5,
                truncated: true,
            }
        );

        // Compound ZWJ emoji cluster must never be split
        let zwj_clip = truncate_to_width("👨‍👩‍👧‍👦abcdef", 5);
        assert_eq!(
            zwj_clip,
            TruncateResult {
                text: "👨‍👩‍👧‍👦...".to_owned(),
                width: 5,
                truncated: true,
            }
        );

        // Budget 4 where first grapheme is 2 cells -> prefix budget 1 cannot fit wide char -> "..."
        let tight_wide = truncate_to_width("你好", 4);
        assert_eq!(
            tight_wide,
            TruncateResult {
                text: "你好".to_owned(),
                width: 4,
                truncated: false,
            }
        );
        let tight_wide_overflow = truncate_to_width("你好!", 4);
        assert_eq!(
            tight_wide_overflow,
            TruncateResult {
                text: "...".to_owned(),
                width: 3,
                truncated: true,
            }
        );

        // Budgets 1..=3 hard-clip without "..."
        let narrow_3 = truncate_to_width("abcdef", 3);
        assert_eq!(
            narrow_3,
            TruncateResult {
                text: "abc".to_owned(),
                width: 3,
                truncated: true,
            }
        );

        let narrow_1_wide = truncate_to_width("你好", 1);
        assert_eq!(
            narrow_1_wide,
            TruncateResult {
                text: String::new(),
                width: 0,
                truncated: true,
            }
        );

        // Budget 0 returns empty
        let zero = truncate_to_width("abc", 0);
        assert_eq!(
            zero,
            TruncateResult {
                text: String::new(),
                width: 0,
                truncated: true,
            }
        );
    }
}
