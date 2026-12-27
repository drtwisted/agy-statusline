//! Portable `.json` and compressed `agyt1z:` theme export/import codec and atomic preset persistence.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::{TINFLStatus, decompress_to_vec_with_limit};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::presets::{Preset, PresetSource, ThemeKind, VisualGlobals, builtin_presets};
use super::schema::{Config, LineConfig, ThemePalette, TitleConfig};
use super::transfer::{ImportSafetyWarning, LOCAL_METADATA_KEY, inspect_import_safety};

/// Versioned prefix for compressed single-line `agy-statusline` theme share strings.
pub const THEME_SHARE_PREFIX: &str = "agyt1z:";

/// Maximum encoded input size accepted by [`decode_theme_share`] (64 KiB).
pub const MAX_THEME_SHARE_ENCODED_BYTES: usize = 64 * 1024;

/// Maximum decompressed payload size permitted before JSON parsing (256 KiB).
pub const MAX_THEME_SHARE_DECOMPRESSED_BYTES: usize = 256 * 1024;

/// Maximum permitted length for a theme identifier.
pub const MAX_THEME_ID_LEN: usize = 64;

/// Default theme ID used when exporting the active configuration without an explicit `--id`.
pub const DEFAULT_EXPORT_THEME_ID: &str = "custom-theme";

/// Default theme display name used when exporting the active configuration without `--name`.
pub const DEFAULT_EXPORT_THEME_NAME: &str = "Custom Theme";

/// Default theme description used when exporting without `--description`.
pub const DEFAULT_EXPORT_THEME_DESCRIPTION: &str = "Exported custom theme.";

const DEFAULT_DEFLATE_LEVEL: u8 = 6;
static THEME_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const BASE64URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Options controlling how an active [`Config`] is converted into a [`ShareableTheme`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThemeExportOptions {
    /// Optional theme ID (defaults to [`DEFAULT_EXPORT_THEME_ID`] when `None` or blank).
    pub id: Option<String>,
    /// Optional human-readable name (defaults to [`DEFAULT_EXPORT_THEME_NAME`] when `None` or blank).
    pub name: Option<String>,
    /// Optional short summary (defaults to [`DEFAULT_EXPORT_THEME_DESCRIPTION`] when `None` or blank).
    pub description: Option<String>,
    /// Optional searchable classification tags.
    pub tags: Vec<String>,
    /// Theme kind controlling which dimensions are included (`Compound` by default).
    pub kind: ThemeKind,
    /// Include the active configuration's window `title` strip (ignored for [`ThemeKind::Color`]).
    pub include_title: bool,
}

/// Standalone portable theme schema unified with `<config-dir>/presets/*.json` (`UserPresetFile`).
///
/// Deliberately omits runtime [`PresetSource`] and local-only `_local` / environment preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShareableTheme {
    /// Safe filename-stem identifier matching `^[a-zA-Z0-9][a-zA-Z0-9._-]{0,63}$` without `".."`.
    pub id: String,
    /// Human-readable display name.
    pub name: String,
    /// Short description of the theme.
    pub description: String,
    /// Searchable tags (omitted in JSON when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Classification controlling whether this theme updates layout, color, or both.
    #[serde(default)]
    pub kind: ThemeKind,
    /// Ordered status bar lines (empty for [`ThemeKind::Color`]).
    #[serde(default)]
    pub lines: Vec<LineConfig>,
    /// Optional paired `--title` strip (omitted when `None` or [`ThemeKind::Color`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<TitleConfig>,
    /// Visual global styling (caps, separators, `center_mode`, palette, colors, padding).
    #[serde(default)]
    pub visual_globals: VisualGlobals,
}

impl ShareableTheme {
    /// Constructs a [`ShareableTheme`] from an active [`Config`] and export options.
    #[must_use]
    pub fn from_config(config: &Config, options: &ThemeExportOptions) -> Self {
        let id = non_blank_or(options.id.as_deref(), DEFAULT_EXPORT_THEME_ID);
        let name = non_blank_or(options.name.as_deref(), DEFAULT_EXPORT_THEME_NAME);
        let description = non_blank_or(
            options.description.as_deref(),
            DEFAULT_EXPORT_THEME_DESCRIPTION,
        );
        let tags = clean_tags(&options.tags);

        let (lines, title) = match options.kind {
            ThemeKind::Color => (Vec::new(), None),
            ThemeKind::Layout | ThemeKind::Compound => (
                config.lines.clone(),
                options.include_title.then(|| config.title.clone()),
            ),
        };

        Self {
            id,
            name,
            description,
            tags,
            kind: options.kind,
            lines,
            title,
            visual_globals: VisualGlobals::from(&config.globals),
        }
    }

    /// Constructs a [`ShareableTheme`] from an existing [`Preset`], stripping [`PresetSource`].
    #[must_use]
    pub fn from_preset(preset: &Preset) -> Self {
        let (lines, title) = match preset.kind {
            ThemeKind::Color => (Vec::new(), None),
            ThemeKind::Layout | ThemeKind::Compound => (preset.lines.clone(), preset.title.clone()),
        };

        Self {
            id: preset.id.clone(),
            name: preset.name.clone(),
            description: preset.description.clone(),
            tags: clean_tags(&preset.tags),
            kind: preset.kind,
            lines,
            title,
            visual_globals: preset.visual_globals.clone(),
        }
    }

    /// Converts this portable theme into a runtime [`Preset`] with the given [`PresetSource`].
    #[must_use]
    pub fn to_preset(&self, source: PresetSource) -> Preset {
        let (lines, title) = match self.kind {
            ThemeKind::Color => (Vec::new(), None),
            ThemeKind::Layout | ThemeKind::Compound => (self.lines.clone(), self.title.clone()),
        };

        Preset {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            tags: self.tags.clone(),
            kind: self.kind,
            source,
            lines,
            title,
            visual_globals: self.visual_globals.clone(),
        }
    }

    fn to_portable_value(&self) -> Result<Value, ThemeShareError> {
        let mut normalized = self.clone();
        if normalized.kind == ThemeKind::Color {
            normalized.lines.clear();
            normalized.title = None;
        }
        let mut value = serde_json::to_value(&normalized)
            .map_err(|err| ThemeShareError::Serialize(err.to_string()))?;
        if let Some(root) = value.as_object_mut() {
            root.remove(LOCAL_METADATA_KEY);
            root.remove("source");
            if normalized.kind == ThemeKind::Color {
                root.remove("lines");
                root.remove("title");
            }
        }
        Ok(value)
    }
}

/// Detected input wire format returned by [`decode_theme`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeInputFormat {
    /// Standalone `.json` theme document.
    Json,
    /// Compressed `agyt1z:` single-line share string.
    ShareString,
}

/// Result of decoding a portable theme from `.json` or an `agyt1z:` share string.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedTheme {
    /// Validated portable theme payload.
    pub theme: ShareableTheme,
    /// Input wire format detected during decoding.
    pub format: ThemeInputFormat,
    /// Structured warnings for any v2 `custom_command` entries detected prior to persistence.
    pub safety_warnings: Vec<ImportSafetyWarning>,
}

/// Result of inspecting `<presets-dir>/<id>.json` and built-in IDs for collisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeCollision {
    /// Validated theme ID that was checked.
    pub id: String,
    /// Destination preset file path (`<presets-dir>/<id>.json`).
    pub target_path: PathBuf,
    /// `true` when `<presets-dir>/<id>.json` already exists on disk.
    pub user_file_exists: bool,
    /// `true` when `id` matches one of [`builtin_presets()`].
    pub overrides_builtin: bool,
}

/// Result of atomically persisting a [`ShareableTheme`] into `<presets-dir>/<id>.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeSaveOutcome {
    /// Destination path written atomically.
    pub path: PathBuf,
    /// `true` if an existing user preset file at `path` was overwritten.
    pub overwrote_existing: bool,
    /// `true` if the saved ID overrides a built-in preset ID in [`super::presets::list_presets`].
    pub overrides_builtin: bool,
}

/// Structured error returned by theme sharing, decoding, validation, and persistence APIs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeShareError {
    /// Input payload was empty or whitespace-only.
    EmptyInput,
    /// Encoded `agyt1z:` string exceeded [`MAX_THEME_SHARE_ENCODED_BYTES`].
    EncodedTooLarge {
        /// Actual encoded byte length.
        size: usize,
        /// Maximum permitted encoded byte length.
        max: usize,
    },
    /// Share string did not begin with [`THEME_SHARE_PREFIX`].
    InvalidPrefix,
    /// Base64url payload contained illegal bytes, padding, invalid length, or non-zero trailing bits.
    InvalidBase64Url(String),
    /// Decompressed deflate stream exceeded [`MAX_THEME_SHARE_DECOMPRESSED_BYTES`].
    DecompressedTooLarge {
        /// Maximum permitted decompressed byte length.
        max: usize,
    },
    /// Deflate stream was truncated or corrupted.
    CorruptDeflate(String),
    /// Decompressed bytes were not valid UTF-8.
    InvalidUtf8(String),
    /// JSON syntax error.
    JsonParse(String),
    /// Theme JSON failed schema or structural validation.
    Validation(String),
    /// Theme ID violated safe filename-stem rules.
    InvalidId {
        /// Rejected ID string.
        id: String,
        /// Explanation of which validation rule failed.
        reason: String,
    },
    /// Target user preset file already exists and `overwrite_existing` was `false`.
    Collision {
        /// Colliding theme ID.
        id: String,
        /// Existing destination path.
        path: PathBuf,
    },
    /// Serialization error.
    Serialize(String),
    /// Filesystem I/O failure.
    Io {
        /// Path associated with the I/O failure.
        path: PathBuf,
        /// Underlying error description.
        message: String,
    },
}

impl fmt::Display for ThemeShareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => f.write_str("theme input is empty"),
            Self::EncodedTooLarge { size, max } => write!(
                f,
                "theme share string is too large ({size} bytes; maximum is {max} bytes)"
            ),
            Self::InvalidPrefix => write!(
                f,
                "theme share string must start with '{THEME_SHARE_PREFIX}'"
            ),
            Self::InvalidBase64Url(detail) => {
                write!(
                    f,
                    "invalid base64url payload in theme share string: {detail}"
                )
            }
            Self::DecompressedTooLarge { max } => write!(
                f,
                "decompressed theme payload exceeds maximum size of {max} bytes"
            ),
            Self::CorruptDeflate(detail) => {
                write!(f, "corrupt compressed theme payload: {detail}")
            }
            Self::InvalidUtf8(detail) => {
                write!(f, "decompressed theme payload is not valid UTF-8: {detail}")
            }
            Self::JsonParse(detail) => write!(f, "invalid theme JSON: {detail}"),
            Self::Validation(detail) => write!(f, "theme validation failed: {detail}"),
            Self::InvalidId { id, reason } => write!(f, "invalid theme id {id:?}: {reason}"),
            Self::Collision { id, path } => {
                write!(f, "user preset '{id}' already exists at {}", path.display())
            }
            Self::Serialize(detail) => write!(f, "failed to serialize theme: {detail}"),
            Self::Io { path, message } => {
                write!(f, "I/O error for {}: {message}", path.display())
            }
        }
    }
}

impl std::error::Error for ThemeShareError {}

/// Validates a theme ID against safe single-segment filename-stem rules:
/// - Length `1..=64` ASCII bytes
/// - Starts with `[a-zA-Z0-9]`
/// - Remaining characters in `[a-zA-Z0-9._-]`
/// - Contains no `".."` sequence
///
/// # Errors
///
/// Returns [`ThemeShareError::InvalidId`] if any rule is violated.
pub fn validate_theme_id(id: &str) -> Result<(), ThemeShareError> {
    if id.is_empty() {
        return Err(ThemeShareError::InvalidId {
            id: id.to_owned(),
            reason: "theme id must not be empty".to_owned(),
        });
    }
    if id.len() > MAX_THEME_ID_LEN {
        return Err(ThemeShareError::InvalidId {
            id: id.to_owned(),
            reason: format!("theme id must be at most {MAX_THEME_ID_LEN} characters"),
        });
    }
    if !id.is_ascii() {
        return Err(ThemeShareError::InvalidId {
            id: id.to_owned(),
            reason: "theme id must contain only ASCII characters".to_owned(),
        });
    }
    let bytes = id.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() {
        return Err(ThemeShareError::InvalidId {
            id: id.to_owned(),
            reason: "theme id must start with an ASCII letter or digit".to_owned(),
        });
    }
    if !bytes[1..]
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(ThemeShareError::InvalidId {
            id: id.to_owned(),
            reason: "theme id may contain only ASCII letters, digits, '.', '_', or '-'".to_owned(),
        });
    }
    if id.contains("..") {
        return Err(ThemeShareError::InvalidId {
            id: id.to_owned(),
            reason: "theme id must not contain '..'".to_owned(),
        });
    }
    Ok(())
}

/// Serializes `theme` as clean, pretty-printed `.json` compatible with `<config-dir>/presets/*.json`.
///
/// # Errors
///
/// Returns [`ThemeShareError::InvalidId`] or [`ThemeShareError::Serialize`].
pub fn export_theme_json(theme: &ShareableTheme) -> Result<String, ThemeShareError> {
    validate_theme_id(&theme.id)?;
    let value = theme.to_portable_value()?;
    let mut formatted = serde_json::to_string_pretty(&value)
        .map_err(|err| ThemeShareError::Serialize(err.to_string()))?;
    formatted.push('\n');
    Ok(formatted)
}

/// Encodes `theme` as a compact single-line `agyt1z:<base64url(raw-deflate(minified-json))>` token.
///
/// # Errors
///
/// Returns [`ThemeShareError::InvalidId`], [`ThemeShareError::Serialize`], or
/// [`ThemeShareError::EncodedTooLarge`].
pub fn encode_theme_share(theme: &ShareableTheme) -> Result<String, ThemeShareError> {
    validate_theme_id(&theme.id)?;
    let value = theme.to_portable_value()?;
    let minified =
        serde_json::to_vec(&value).map_err(|err| ThemeShareError::Serialize(err.to_string()))?;
    let compressed = compress_to_vec(&minified, DEFAULT_DEFLATE_LEVEL);
    let encoded_payload = base64url_encode(&compressed);

    let mut token = String::with_capacity(THEME_SHARE_PREFIX.len() + encoded_payload.len());
    token.push_str(THEME_SHARE_PREFIX);
    token.push_str(&encoded_payload);

    if token.len() > MAX_THEME_SHARE_ENCODED_BYTES {
        return Err(ThemeShareError::EncodedTooLarge {
            size: token.len(),
            max: MAX_THEME_SHARE_ENCODED_BYTES,
        });
    }

    Ok(token)
}

/// Decodes an `agyt1z:` share string with strict encoded (`64 KiB`) and decompressed (`256 KiB`)
/// size guards enforced prior to JSON parsing.
///
/// # Errors
///
/// Returns [`ThemeShareError`] on size overflow, bad prefix/base64url/deflate/UTF-8, invalid JSON,
/// missing required fields, or invalid theme ID.
pub fn decode_theme_share(raw: &str) -> Result<DecodedTheme, ThemeShareError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ThemeShareError::EmptyInput);
    }
    if trimmed.len() > MAX_THEME_SHARE_ENCODED_BYTES {
        return Err(ThemeShareError::EncodedTooLarge {
            size: trimmed.len(),
            max: MAX_THEME_SHARE_ENCODED_BYTES,
        });
    }

    let Some(payload) = trimmed.strip_prefix(THEME_SHARE_PREFIX) else {
        return Err(ThemeShareError::InvalidPrefix);
    };
    if payload.is_empty() {
        return Err(ThemeShareError::InvalidBase64Url(
            "empty compressed payload".to_owned(),
        ));
    }

    let compressed = base64url_decode(payload)?;
    let decompressed =
        decompress_to_vec_with_limit(&compressed, MAX_THEME_SHARE_DECOMPRESSED_BYTES).map_err(
            |err| match err.status {
                TINFLStatus::HasMoreOutput => ThemeShareError::DecompressedTooLarge {
                    max: MAX_THEME_SHARE_DECOMPRESSED_BYTES,
                },
                _ => ThemeShareError::CorruptDeflate(err.to_string()),
            },
        )?;

    let json_text = String::from_utf8(decompressed)
        .map_err(|err| ThemeShareError::InvalidUtf8(err.to_string()))?;

    decode_theme_json_inner(&json_text, ThemeInputFormat::ShareString)
}

/// Decodes a standalone `.json` theme document, stripping `_local` and running
/// [`inspect_import_safety`].
///
/// # Errors
///
/// Returns [`ThemeShareError`] if JSON parsing, schema validation, or ID validation fails.
pub fn decode_theme_json(raw: &str) -> Result<DecodedTheme, ThemeShareError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ThemeShareError::EmptyInput);
    }
    decode_theme_json_inner(trimmed, ThemeInputFormat::Json)
}

/// Auto-detects whether `raw` is an `agyt1z:` share string or a `.json` theme document and decodes
/// it with full safety and ID validation.
///
/// # Errors
///
/// Returns [`ThemeShareError`] if decoding, schema validation, or ID validation fails.
pub fn decode_theme(raw: &str) -> Result<DecodedTheme, ThemeShareError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ThemeShareError::EmptyInput);
    }
    if trimmed.starts_with(THEME_SHARE_PREFIX) {
        decode_theme_share(trimmed)
    } else {
        decode_theme_json(trimmed)
    }
}

/// Inspects `<presets_dir>/<id>.json` and [`builtin_presets()`] for ID collisions.
///
/// # Errors
///
/// Returns [`ThemeShareError::InvalidId`] if `id` fails [`validate_theme_id`].
pub fn inspect_theme_collision(
    presets_dir: &Path,
    id: &str,
) -> Result<ThemeCollision, ThemeShareError> {
    validate_theme_id(id)?;
    let target_path = presets_dir.join(format!("{id}.json"));
    let user_file_exists = fs::symlink_metadata(&target_path).is_ok();
    let overrides_builtin = builtin_presets().iter().any(|preset| preset.id == id);

    Ok(ThemeCollision {
        id: id.to_owned(),
        target_path,
        user_file_exists,
        overrides_builtin,
    })
}

/// Atomically writes `theme` to `<presets_dir>/<theme.id>.json` using a unique sibling temp file
/// and rename.
///
/// Refuses to overwrite an existing user preset file when `overwrite_existing` is `false`.
///
/// # Errors
///
/// Returns [`ThemeShareError::InvalidId`], [`ThemeShareError::Collision`],
/// [`ThemeShareError::Serialize`], or [`ThemeShareError::Io`].
pub fn save_theme_preset(
    presets_dir: &Path,
    theme: &ShareableTheme,
    overwrite_existing: bool,
) -> Result<ThemeSaveOutcome, ThemeShareError> {
    let collision = inspect_theme_collision(presets_dir, &theme.id)?;
    if collision.user_file_exists && !overwrite_existing {
        return Err(ThemeShareError::Collision {
            id: theme.id.clone(),
            path: collision.target_path,
        });
    }

    let formatted = export_theme_json(theme)?;
    atomic_write_theme_file(presets_dir, &collision.target_path, formatted.as_bytes()).map_err(
        |err| ThemeShareError::Io {
            path: collision.target_path.clone(),
            message: err.to_string(),
        },
    )?;

    Ok(ThemeSaveOutcome {
        path: collision.target_path,
        overwrote_existing: collision.user_file_exists,
        overrides_builtin: collision.overrides_builtin,
    })
}

/// Encodes `input` using RFC 4648 URL-safe base64 without `=` padding.
#[must_use]
pub fn base64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    let (chunks, rem) = input.as_chunks::<3>();

    for chunk in chunks {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2]);
        out.push(BASE64URL_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
        out.push(BASE64URL_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        out.push(BASE64URL_ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        out.push(BASE64URL_ALPHABET[(n & 0x3f) as usize] as char);
    }

    match rem.len() {
        1 => {
            let n = u32::from(rem[0]) << 16;
            out.push(BASE64URL_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(BASE64URL_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        }
        2 => {
            let n = (u32::from(rem[0]) << 16) | (u32::from(rem[1]) << 8);
            out.push(BASE64URL_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(BASE64URL_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
            out.push(BASE64URL_ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        }
        _ => {}
    }

    out
}

/// Decodes RFC 4648 URL-safe base64 without `=` padding, rejecting invalid alphabet characters,
/// padding, invalid lengths (`len % 4 == 1`), and non-zero trailing bits.
///
/// # Errors
///
/// Returns [`ThemeShareError::InvalidBase64Url`] on any malformed input.
pub fn base64url_decode(input: &str) -> Result<Vec<u8>, ThemeShareError> {
    let bytes = input.as_bytes();
    if bytes.len() % 4 == 1 {
        return Err(ThemeShareError::InvalidBase64Url(
            "invalid base64url length".to_owned(),
        ));
    }

    let mut out = Vec::with_capacity((bytes.len() / 4) * 3 + 2);
    let (chunks, rem) = bytes.as_chunks::<4>();

    for chunk in chunks {
        let a = decode_base64url_byte(chunk[0])?;
        let b = decode_base64url_byte(chunk[1])?;
        let c = decode_base64url_byte(chunk[2])?;
        let d = decode_base64url_byte(chunk[3])?;
        let n = (u32::from(a) << 18) | (u32::from(b) << 12) | (u32::from(c) << 6) | u32::from(d);
        out.push(((n >> 16) & 0xff) as u8);
        out.push(((n >> 8) & 0xff) as u8);
        out.push((n & 0xff) as u8);
    }

    match rem.len() {
        0 => {}
        2 => {
            let a = decode_base64url_byte(rem[0])?;
            let b = decode_base64url_byte(rem[1])?;
            if (b & 0x0f) != 0 {
                return Err(ThemeShareError::InvalidBase64Url(
                    "non-zero trailing bits".to_owned(),
                ));
            }
            let n = (u32::from(a) << 18) | (u32::from(b) << 12);
            out.push(((n >> 16) & 0xff) as u8);
        }
        3 => {
            let a = decode_base64url_byte(rem[0])?;
            let b = decode_base64url_byte(rem[1])?;
            let c = decode_base64url_byte(rem[2])?;
            if (c & 0x03) != 0 {
                return Err(ThemeShareError::InvalidBase64Url(
                    "non-zero trailing bits".to_owned(),
                ));
            }
            let n = (u32::from(a) << 18) | (u32::from(b) << 12) | (u32::from(c) << 6);
            out.push(((n >> 16) & 0xff) as u8);
            out.push(((n >> 8) & 0xff) as u8);
        }
        _ => unreachable!("remainder length 1 rejected above"),
    }

    Ok(out)
}

fn decode_base64url_byte(byte: u8) -> Result<u8, ThemeShareError> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'-' => Ok(62),
        b'_' => Ok(63),
        b'=' => Err(ThemeShareError::InvalidBase64Url(
            "unexpected '=' padding".to_owned(),
        )),
        other => Err(ThemeShareError::InvalidBase64Url(format!(
            "illegal byte 0x{other:02x}"
        ))),
    }
}

#[derive(Debug, Deserialize)]
struct RawThemeDocument {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    kind: ThemeKind,
    #[serde(default)]
    lines: Option<Vec<LineConfig>>,
    #[serde(default)]
    title: Option<TitleConfig>,
    #[serde(default)]
    visual_globals: Option<VisualGlobals>,
    #[serde(default)]
    globals: Option<VisualGlobals>,
    #[serde(default)]
    palette: Option<ThemePalette>,
}

fn decode_theme_json_inner(
    json_text: &str,
    format: ThemeInputFormat,
) -> Result<DecodedTheme, ThemeShareError> {
    let mut raw: Value = serde_json::from_str(json_text)
        .map_err(|err| ThemeShareError::JsonParse(err.to_string()))?;

    let Some(root) = raw.as_object_mut() else {
        return Err(ThemeShareError::Validation(
            "theme root must be a JSON object".to_owned(),
        ));
    };

    root.remove(LOCAL_METADATA_KEY);
    root.remove("source");

    let safety_warnings = inspect_import_safety(&raw);

    let parsed: RawThemeDocument =
        serde_json::from_value(raw).map_err(|err| ThemeShareError::Validation(err.to_string()))?;

    let id = parsed
        .id
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ThemeShareError::InvalidId {
            id: String::new(),
            reason: "theme JSON is missing required \"id\" field".to_owned(),
        })?;
    validate_theme_id(&id)?;

    let lines = match parsed.kind {
        ThemeKind::Color => Vec::new(),
        ThemeKind::Layout | ThemeKind::Compound => parsed.lines.ok_or_else(|| {
            ThemeShareError::Validation(
                "non-color theme is missing required \"lines\" field".to_owned(),
            )
        })?,
    };

    let title = match parsed.kind {
        ThemeKind::Color => None,
        ThemeKind::Layout | ThemeKind::Compound => parsed.title,
    };

    let name = parsed
        .name
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| id.clone());

    let description = parsed
        .description
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_EXPORT_THEME_DESCRIPTION.to_owned());

    let mut visual_globals = parsed.visual_globals.or(parsed.globals).unwrap_or_default();
    if let Some(palette) = parsed.palette {
        visual_globals.palette = Some(palette);
    }

    Ok(DecodedTheme {
        theme: ShareableTheme {
            id,
            name,
            description,
            tags: clean_tags(&parsed.tags),
            kind: parsed.kind,
            lines,
            title,
            visual_globals,
        },
        format,
        safety_warnings,
    })
}

fn atomic_write_theme_file(
    presets_dir: &Path,
    target_path: &Path,
    contents: &[u8],
) -> io::Result<()> {
    fs::create_dir_all(presets_dir)?;
    let base_name = target_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("theme.json");
    let (temp_path, mut temp_file) = create_unique_temp_file(presets_dir, base_name)?;

    let write_res = (|| -> io::Result<()> {
        temp_file.write_all(contents)?;
        temp_file.sync_all()?;
        Ok(())
    })();
    drop(temp_file);

    if let Err(err) = write_res {
        let _ = fs::remove_file(&temp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&temp_path, target_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(err);
    }

    Ok(())
}

fn create_unique_temp_file(parent: &Path, base_name: &str) -> io::Result<(PathBuf, File)> {
    let pid = std::process::id();
    for _ in 0..10_000 {
        let seq = THEME_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!("{base_name}.tmp.{pid}.{seq}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "unable to allocate unique temporary theme file",
    ))
}

fn non_blank_or(value: Option<&str>, fallback: &str) -> String {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

fn clean_tags(tags: &[String]) -> Vec<String> {
    let mut cleaned = Vec::new();
    for tag in tags {
        let trimmed = tag.trim();
        if !trimmed.is_empty() && !cleaned.iter().any(|existing| existing == trimmed) {
            cleaned.push(trimmed.to_owned());
        }
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::config::{
        BasicColor, CapJoinMode, CapsuleFillMode, CenterMode, ColorSpec, PaddingSpec,
        WidgetInstance, list_presets, palette_catppuccin_mocha, widget_ids,
    };

    fn unique_temp_dir(label: &str) -> PathBuf {
        let seq = THEME_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "agy_statusline_theme_share_test_{label}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    fn sample_rich_config() -> Config {
        let mut cfg = Config::default();
        cfg.extra
            .insert(LOCAL_METADATA_KEY.to_owned(), json!({ "host": "devbox" }));
        cfg.globals.default_padding = PaddingSpec::uniform(0);
        cfg.globals.default_separator = Some(" ".to_owned());
        cfg.globals.start_cap = Some("\u{e0b6}".to_owned());
        cfg.globals.end_cap = Some("\u{e0b4}".to_owned());
        cfg.globals.start_cap_fg = Some(ColorSpec::Basic(BasicColor::BrightCyan));
        cfg.globals.end_cap_fg = Some(ColorSpec::Rgb {
            r: 0x31,
            g: 0x32,
            b: 0x44,
        });
        cfg.globals.center_mode = CenterMode::Mirror;
        cfg.globals.capsule_fill = CapsuleFillMode::On;
        cfg.globals.cap_join = CapJoinMode::Chained;
        cfg.globals.palette = Some(palette_catppuccin_mocha());
        cfg.lines = vec![LineConfig {
            widgets: vec![
                WidgetInstance::new(widget_ids::AGENT_STATE)
                    .with_start_cap("")
                    .with_separator(""),
                WidgetInstance::new(widget_ids::CWD)
                    .with_end_cap("\u{e0b0}")
                    .with_start_cap_fg(ColorSpec::Ansi256(75))
                    .with_end_cap_fg(ColorSpec::Basic(BasicColor::Yellow)),
                WidgetInstance::new(widget_ids::FLEX_SPACER),
                WidgetInstance::new(widget_ids::MODEL).with_separator(" · "),
            ],
            ..Default::default()
        }];
        cfg
    }

    #[test]
    fn json_and_share_round_trip_preserve_caps_center_mode_overrides_and_load_in_list_presets() {
        let cfg = sample_rich_config();
        let theme = ShareableTheme::from_config(
            &cfg,
            &ThemeExportOptions {
                id: Some("my-pilled".to_owned()),
                name: Some("My Pilled".to_owned()),
                description: Some("Caps and center mode test.".to_owned()),
                tags: vec!["pilled".to_owned(), "mirror".to_owned()],
                kind: ThemeKind::Compound,
                include_title: true,
            },
        );

        let json_str = export_theme_json(&theme).expect("export json");
        assert!(json_str.ends_with('\n'));
        let raw_val: Value = serde_json::from_str(&json_str).expect("valid json");
        assert!(raw_val.get(LOCAL_METADATA_KEY).is_none());
        assert!(raw_val.get("source").is_none());
        assert_eq!(raw_val["visual_globals"]["center_mode"], json!("mirror"));
        assert_eq!(raw_val["visual_globals"]["capsule_fill"], json!("on"));
        assert_eq!(raw_val["visual_globals"]["cap_join"], json!("chained"));
        assert_eq!(raw_val["visual_globals"]["start_cap"], json!("\u{e0b6}"));
        assert_eq!(raw_val["visual_globals"]["end_cap"], json!("\u{e0b4}"));
        assert_eq!(
            raw_val["visual_globals"]["palette"]["surface"],
            json!("#313244")
        );
        assert_eq!(
            raw_val["visual_globals"]["palette"]["surface_alt"],
            json!("#45475a")
        );

        let decoded_json = decode_theme(&json_str).expect("decode json");
        assert_eq!(decoded_json.format, ThemeInputFormat::Json);
        assert!(decoded_json.safety_warnings.is_empty());
        assert_eq!(decoded_json.theme, theme);

        let share = encode_theme_share(&theme).expect("encode share");
        assert!(share.starts_with(THEME_SHARE_PREFIX));
        assert!(!share.contains('\n'));
        assert!(!share.contains(' '));
        assert!(!share.contains('='));
        assert!(share.len() < json_str.len());
        assert!(
            share
                .strip_prefix(THEME_SHARE_PREFIX)
                .unwrap()
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        );

        let decoded_share = decode_theme(&share).expect("decode share");
        assert_eq!(decoded_share.format, ThemeInputFormat::ShareString);
        assert!(decoded_share.safety_warnings.is_empty());
        assert_eq!(decoded_share.theme, theme);

        // Saving into a presets dir must load cleanly via list_presets with zero diagnostics.
        let dir = unique_temp_dir("list_presets_loadable");
        let saved = save_theme_preset(&dir, &theme, false).expect("save preset");
        assert_eq!(saved.path, dir.join("my-pilled.json"));
        assert!(!saved.overwrote_existing);
        assert!(!saved.overrides_builtin);

        let catalog = list_presets(Some(&dir));
        assert!(catalog.diagnostics.is_empty());
        let loaded = catalog.get("my-pilled").expect("preset in catalog");
        assert_eq!(loaded.name, "My Pilled");
        assert_eq!(loaded.visual_globals, theme.visual_globals);
        assert_eq!(loaded.lines, theme.lines);
        assert_eq!(loaded.title, theme.title);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_export_metadata_and_color_kind_omits_lines_and_title() {
        let cfg = sample_rich_config();
        let default_theme = ShareableTheme::from_config(&cfg, &ThemeExportOptions::default());
        assert_eq!(default_theme.id, DEFAULT_EXPORT_THEME_ID);
        assert_eq!(default_theme.name, DEFAULT_EXPORT_THEME_NAME);
        assert_eq!(default_theme.description, DEFAULT_EXPORT_THEME_DESCRIPTION);
        assert_eq!(default_theme.kind, ThemeKind::Compound);
        assert_eq!(default_theme.title, None);

        let color_theme = ShareableTheme::from_config(
            &cfg,
            &ThemeExportOptions {
                id: Some("my-colors".to_owned()),
                name: Some("My Colors".to_owned()),
                kind: ThemeKind::Color,
                include_title: true,
                ..Default::default()
            },
        );
        assert!(color_theme.lines.is_empty());
        assert_eq!(color_theme.title, None);

        let json_str = export_theme_json(&color_theme).expect("export color json");
        let parsed: Value = serde_json::from_str(&json_str).expect("valid json");
        assert!(parsed.get("lines").is_none());
        assert!(parsed.get("title").is_none());
        assert!(parsed["visual_globals"]["palette"].is_object());
        assert_eq!(
            parsed["visual_globals"]["palette"]["surface"],
            json!("#313244")
        );
        assert_eq!(
            parsed["visual_globals"]["palette"]["surface_alt"],
            json!("#45475a")
        );

        let round_trip = decode_theme(&json_str).expect("decode color json");
        assert_eq!(round_trip.theme, color_theme);

        // Built-in color preset round-trip via from_preset.
        let builtin_color = builtin_presets()
            .into_iter()
            .find(|p| p.kind == ThemeKind::Color)
            .expect("built-in color preset");
        let from_builtin = ShareableTheme::from_preset(&builtin_color);
        assert!(from_builtin.lines.is_empty());
        assert_eq!(from_builtin.title, None);
        let share = encode_theme_share(&from_builtin).expect("encode color share");
        let decoded = decode_theme_share(&share).expect("decode color share");
        assert_eq!(decoded.theme, from_builtin);
    }

    #[test]
    fn base64url_and_share_decoder_reject_oversized_zip_bomb_and_corrupt_payloads() {
        // RFC 4648 base64url vectors.
        for sample in [
            b"".as_slice(),
            b"f",
            b"fo",
            b"foo",
            b"foob",
            b"fooba",
            b"foobar",
            &[0xfb, 0xff, 0xfe, 0x00, 0x01],
        ] {
            let enc = base64url_encode(sample);
            assert!(!enc.contains('='));
            assert_eq!(base64url_decode(&enc).expect("decode"), sample);
        }

        // Oversized encoded input (> 64 KiB) rejected before base64url/deflate/JSON.
        let oversized = format!(
            "{THEME_SHARE_PREFIX}{}",
            "A".repeat(MAX_THEME_SHARE_ENCODED_BYTES + 1)
        );
        assert!(matches!(
            decode_theme_share(&oversized),
            Err(ThemeShareError::EncodedTooLarge { .. })
        ));

        // Zip bomb: highly compressible 512 KiB buffer compresses tiny (< 1 KiB) but expands > 256 KiB.
        let bomb_raw = vec![b' '; MAX_THEME_SHARE_DECOMPRESSED_BYTES + 1024];
        let bomb_compressed = compress_to_vec(&bomb_raw, 9);
        assert!(bomb_compressed.len() < 2048);
        let bomb_token = format!("{THEME_SHARE_PREFIX}{}", base64url_encode(&bomb_compressed));
        assert!(matches!(
            decode_theme_share(&bomb_token),
            Err(ThemeShareError::DecompressedTooLarge {
                max: MAX_THEME_SHARE_DECOMPRESSED_BYTES
            })
        ));

        // Invalid prefix, padding, illegal chars, bad length, non-zero trailing bits.
        assert!(matches!(
            decode_theme_share("agyt2z:AAAA"),
            Err(ThemeShareError::InvalidPrefix)
        ));
        assert!(matches!(
            decode_theme_share("agyt1z:AA=="),
            Err(ThemeShareError::InvalidBase64Url(_))
        ));
        assert!(matches!(
            decode_theme_share("agyt1z:A+B/"),
            Err(ThemeShareError::InvalidBase64Url(_))
        ));
        assert!(matches!(
            decode_theme_share("agyt1z:AAAAA"),
            Err(ThemeShareError::InvalidBase64Url(_))
        ));
        assert!(matches!(
            base64url_decode("AB"), // b = 1, lower 4 bits non-zero
            Err(ThemeShareError::InvalidBase64Url(_))
        ));

        // Corrupt deflate bytes.
        let bad_deflate = format!(
            "{THEME_SHARE_PREFIX}{}",
            base64url_encode(&[0xff, 0x00, 0xfe, 0x12, 0x34])
        );
        assert!(matches!(
            decode_theme_share(&bad_deflate),
            Err(ThemeShareError::CorruptDeflate(_))
        ));
    }

    #[test]
    fn validate_theme_id_rejects_traversal_hidden_unicode_and_oversized_ids() {
        for valid in [
            "a",
            "custom-theme",
            "my_theme.v2",
            "A9-z.0",
            &"a".repeat(64),
        ] {
            assert!(validate_theme_id(valid).is_ok(), "expected valid: {valid}");
        }

        for invalid in [
            "",
            "../escape",
            "a/b",
            "a\\b",
            ".hidden",
            "-leading-dash",
            "_leading_under",
            "a..b",
            "has space",
            "café",
            &"a".repeat(65),
        ] {
            assert!(
                matches!(
                    validate_theme_id(invalid),
                    Err(ThemeShareError::InvalidId { .. })
                ),
                "expected invalid: {invalid}"
            );
        }

        // JSON payload with traversal ID is rejected during decode.
        let bad_json = r#"{"id":"../escape","name":"Bad","lines":[]}"#;
        assert!(matches!(
            decode_theme(bad_json),
            Err(ThemeShareError::InvalidId { .. })
        ));
    }

    #[test]
    fn decode_theme_surfaces_custom_command_safety_warnings() {
        let payload = json!({
            "id": "risky-theme",
            "name": "Risky",
            "description": "Contains custom commands",
            "kind": "compound",
            "lines": [
                {
                    "widgets": [
                        { "type": "cwd" },
                        { "type": "custom_command", "options": { "command": "whoami" } }
                    ]
                }
            ],
            "title": {
                "widgets": [
                    { "type": "custom_command", "options": { "command": "hostname" } }
                ]
            },
            "custom_commands": {
                "whoami": { "cmd": "whoami" }
            }
        });

        let json_decoded = decode_theme(&payload.to_string()).expect("decode risky json");
        assert_eq!(json_decoded.safety_warnings.len(), 3);
        assert_eq!(
            json_decoded.safety_warnings[0].location,
            "lines[0].widgets[1]"
        );
        assert_eq!(json_decoded.safety_warnings[1].location, "title.widgets[0]");
        assert_eq!(json_decoded.safety_warnings[2].location, "custom_commands");

        // Share string carrying custom_command widget also triggers safety warning.
        let share = encode_theme_share(&json_decoded.theme).expect("encode risky share");
        let share_decoded = decode_theme(&share).expect("decode risky share");
        assert_eq!(share_decoded.safety_warnings.len(), 2);
    }

    #[test]
    fn collision_inspection_and_atomic_save_enforce_overwrite_guard() {
        let dir = unique_temp_dir("collision_save");
        let mut theme = ShareableTheme::from_config(
            &Config::default(),
            &ThemeExportOptions {
                id: Some("kanagawa-powerline".to_owned()),
                name: Some("My Kanagawa Override".to_owned()),
                ..Default::default()
            },
        );

        let before = inspect_theme_collision(&dir, &theme.id).expect("inspect before");
        assert!(!before.user_file_exists);
        assert!(before.overrides_builtin);

        let first = save_theme_preset(&dir, &theme, false).expect("first save succeeds");
        assert!(!first.overwrote_existing);
        assert!(first.overrides_builtin);
        assert!(first.path.exists());

        // Second save without overwrite_existing must fail and leave existing file untouched.
        let original_bytes = fs::read(&first.path).expect("read original");
        theme.name = "Updated Override".to_owned();
        let err = save_theme_preset(&dir, &theme, false).expect_err("collision must block");
        assert!(matches!(err, ThemeShareError::Collision { .. }));
        assert_eq!(fs::read(&first.path).expect("unchanged"), original_bytes);

        // Overwrite with overwrite_existing = true succeeds atomically.
        let second = save_theme_preset(&dir, &theme, true).expect("forced overwrite succeeds");
        assert!(second.overwrote_existing);
        assert!(second.overrides_builtin);
        let reloaded = decode_theme(&fs::read_to_string(&second.path).unwrap()).unwrap();
        assert_eq!(reloaded.theme.name, "Updated Override");

        let _ = fs::remove_dir_all(&dir);
    }
}
