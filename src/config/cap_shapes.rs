//! Curated Cap Shape recipe catalog, orthogonal application, and active-shape detection.

use serde::Serialize;

use super::schema::{CapJoinMode, CapsuleFillMode, GlobalConfig, PaddingSpec};

/// Visual category grouping curated Cap Shape recipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CapShapeCategory {
    /// Outward-facing solid end-caps rendered as standalone capsules.
    StandaloneSolid,
    /// Single directional solid glyph repeated on both sides for cutout/ribbon silhouettes.
    SingleCutout,
    /// Contiguous alternating-surface segments joined by bg-to-bg Powerline transitions.
    ChainedPowerline,
    /// Non-solid punctuation wraps (parentheses, brackets, chevrons) without pill fills.
    Outline,
    /// Plain separator layout with no leading or trailing cap glyphs.
    None,
}

impl CapShapeCategory {
    /// Returns the canonical lowercase `snake_case` category identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StandaloneSolid => "standalone_solid",
            Self::SingleCutout => "single_cutout",
            Self::ChainedPowerline => "chained_powerline",
            Self::Outline => "outline",
            Self::None => "none",
        }
    }

    /// Returns the human-readable heading label for this category.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StandaloneSolid => "Standalone Solids",
            Self::SingleCutout => "Single-Symbol Cutouts",
            Self::ChainedPowerline => "Chained Powerline",
            Self::Outline => "Outline Wraps",
            Self::None => "Reset",
        }
    }
}

/// Static curated recipe defining a reusable element cap shape and its spacing defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CapShapeRecipe {
    /// Unique lowercase kebab-case recipe identifier.
    pub id: &'static str,
    /// Human-readable display name.
    pub name: &'static str,
    /// Concise description of the rendered silhouette.
    pub description: &'static str,
    /// Grouping category for CLI tables and TUI selectors.
    pub category: CapShapeCategory,
    /// Leading global cap glyph (`None` clears `start_cap`).
    pub start_cap: Option<&'static str>,
    /// Trailing global cap glyph (`None` clears `end_cap`).
    pub end_cap: Option<&'static str>,
    /// Default capsule surface fill mode applied with this shape.
    pub capsule_fill: CapsuleFillMode,
    /// Default join mode between adjacent capped elements.
    pub cap_join: CapJoinMode,
    /// Shape-appropriate horizontal padding applied when `keep_spacing` is `false`.
    pub default_padding: PaddingSpec,
    /// Shape-appropriate inter-widget separator applied when `keep_spacing` is `false`.
    pub default_separator: Option<&'static str>,
    /// PUA-free preview snippet illustrating how the recipe appears with Nerd Font Off.
    pub nf_off_preview: &'static str,
}

const BUILTIN_CAP_SHAPES: &[CapShapeRecipe] = &[
    // Standalone Solids
    CapShapeRecipe {
        id: "pill",
        name: "Pill",
        description: "Rounded semicircular Powerline capsule ends.",
        category: CapShapeCategory::StandaloneSolid,
        start_cap: Some("\u{e0b6}"),
        end_cap: Some("\u{e0b4}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: " a  b ",
    },
    CapShapeRecipe {
        id: "arrow",
        name: "Arrow",
        description: "Outward-pointing triangular Powerline arrows on both ends.",
        category: CapShapeCategory::StandaloneSolid,
        start_cap: Some("\u{e0b2}"),
        end_cap: Some("\u{e0b0}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: " a  b ",
    },
    CapShapeRecipe {
        id: "slant-lower",
        name: "Slant Lower",
        description: "Lower-diagonal angled Powerline capsule ends.",
        category: CapShapeCategory::StandaloneSolid,
        start_cap: Some("\u{e0ba}"),
        end_cap: Some("\u{e0b8}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: " a  b ",
    },
    CapShapeRecipe {
        id: "slant-upper",
        name: "Slant Upper",
        description: "Upper-diagonal angled Powerline capsule ends.",
        category: CapShapeCategory::StandaloneSolid,
        start_cap: Some("\u{e0be}"),
        end_cap: Some("\u{e0bc}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: " a  b ",
    },
    CapShapeRecipe {
        id: "trapezoid",
        name: "Trapezoid",
        description: "Opposing lower-left and upper-right slanted trapezoid ends.",
        category: CapShapeCategory::StandaloneSolid,
        start_cap: Some("\u{e0ba}"),
        end_cap: Some("\u{e0bc}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: " a  b ",
    },
    CapShapeRecipe {
        id: "flame",
        name: "Flame",
        description: "Stylized Powerline flame silhouettes on both ends.",
        category: CapShapeCategory::StandaloneSolid,
        start_cap: Some("\u{e0c2}"),
        end_cap: Some("\u{e0c0}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: " a  b ",
    },
    CapShapeRecipe {
        id: "half-block",
        name: "Half Block",
        description: "Crisp Unicode half-block edges requiring no Nerd Font.",
        category: CapShapeCategory::StandaloneSolid,
        start_cap: Some("▐"),
        end_cap: Some("▌"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: "▐a▌ ▐b▌",
    },
    // Single-Symbol Cutouts
    CapShapeRecipe {
        id: "ribbon",
        name: "Ribbon",
        description: "Forward arrow cutout ribbon using the same glyph on both ends.",
        category: CapShapeCategory::SingleCutout,
        start_cap: Some("\u{e0b0}"),
        end_cap: Some("\u{e0b0}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: " a  b ",
    },
    CapShapeRecipe {
        id: "parallelogram-right",
        name: "Parallelogram Right",
        description: "Right-leaning parallelogram cutout tiles using lower slants.",
        category: CapShapeCategory::SingleCutout,
        start_cap: Some("\u{e0b8}"),
        end_cap: Some("\u{e0b8}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: " a  b ",
    },
    CapShapeRecipe {
        id: "parallelogram-left",
        name: "Parallelogram Left",
        description: "Left-leaning parallelogram cutout tiles using upper slants.",
        category: CapShapeCategory::SingleCutout,
        start_cap: Some("\u{e0bc}"),
        end_cap: Some("\u{e0bc}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: " a  b ",
    },
    // Chained Powerline
    CapShapeRecipe {
        id: "powerline",
        name: "Powerline",
        description: "Seamless chained strip with classic triangular transitions.",
        category: CapShapeCategory::ChainedPowerline,
        start_cap: None,
        end_cap: Some("\u{e0b0}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Chained,
        default_padding: PaddingSpec::uniform(1),
        default_separator: None,
        nf_off_preview: " a │ b ",
    },
    CapShapeRecipe {
        id: "powerline-round",
        name: "Powerline Round",
        description: "Seamless chained strip with rounded semicircular transitions.",
        category: CapShapeCategory::ChainedPowerline,
        start_cap: None,
        end_cap: Some("\u{e0b4}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Chained,
        default_padding: PaddingSpec::uniform(1),
        default_separator: None,
        nf_off_preview: " a │ b ",
    },
    CapShapeRecipe {
        id: "powerline-slant",
        name: "Powerline Slant",
        description: "Seamless chained strip with diagonal lower-slant transitions.",
        category: CapShapeCategory::ChainedPowerline,
        start_cap: None,
        end_cap: Some("\u{e0b8}"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Chained,
        default_padding: PaddingSpec::uniform(1),
        default_separator: None,
        nf_off_preview: " a │ b ",
    },
    // Outline Wraps
    CapShapeRecipe {
        id: "parens",
        name: "Parens",
        description: "Plain ASCII parentheses wrap with no capsule fill.",
        category: CapShapeCategory::Outline,
        start_cap: Some("("),
        end_cap: Some(")"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: "(a) (b)",
    },
    CapShapeRecipe {
        id: "brackets",
        name: "Brackets",
        description: "Plain ASCII square bracket wrap with no capsule fill.",
        category: CapShapeCategory::Outline,
        start_cap: Some("["),
        end_cap: Some("]"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: "[a] [b]",
    },
    CapShapeRecipe {
        id: "chevrons",
        name: "Chevrons",
        description: "Single-angle quotation chevron wrap with no capsule fill.",
        category: CapShapeCategory::Outline,
        start_cap: Some("‹"),
        end_cap: Some("›"),
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(0),
        default_separator: Some(" "),
        nf_off_preview: "‹a› ‹b›",
    },
    // Reset
    CapShapeRecipe {
        id: "none",
        name: "None",
        description: "Plain separator layout with no leading or trailing caps.",
        category: CapShapeCategory::None,
        start_cap: None,
        end_cap: None,
        capsule_fill: CapsuleFillMode::Auto,
        cap_join: CapJoinMode::Standalone,
        default_padding: PaddingSpec::uniform(1),
        default_separator: Some(" | "),
        nf_off_preview: " a | b ",
    },
];

/// Returns all 17 built-in Cap Shape recipes in deterministic catalog order.
#[must_use]
pub const fn builtin_cap_shapes() -> &'static [CapShapeRecipe] {
    BUILTIN_CAP_SHAPES
}

/// Looks up a built-in Cap Shape recipe by case-insensitive ASCII `id`.
#[must_use]
pub fn find_cap_shape(id: &str) -> Option<&'static CapShapeRecipe> {
    BUILTIN_CAP_SHAPES
        .iter()
        .find(|recipe| recipe.id.eq_ignore_ascii_case(id))
}

/// Applies `recipe` orthogonally onto `globals` without altering palette, colors, or terminal
/// preferences.
///
/// Always updates `start_cap`, `end_cap`, `capsule_fill`, and `cap_join`. Updates
/// `default_padding` and `default_separator` unless `keep_spacing` is `true`. Clears
/// `start_cap_fg` and `end_cap_fg` only when applying [`CapShapeCategory::None`].
pub fn apply_cap_shape(globals: &mut GlobalConfig, recipe: &CapShapeRecipe, keep_spacing: bool) {
    globals.start_cap = recipe.start_cap.map(str::to_owned);
    globals.end_cap = recipe.end_cap.map(str::to_owned);
    globals.capsule_fill = recipe.capsule_fill;
    globals.cap_join = recipe.cap_join;
    if !keep_spacing {
        globals.default_padding = recipe.default_padding;
        globals.default_separator = recipe.default_separator.map(str::to_owned);
    }
    if recipe.category == CapShapeCategory::None {
        globals.start_cap_fg = None;
        globals.end_cap_fg = None;
    }
}

fn normalize_cap(cap: Option<&str>) -> Option<&str> {
    cap.filter(|value| !value.is_empty())
}

/// Detects the built-in Cap Shape recipe matching `globals`'s normalized `(start_cap, end_cap,
/// cap_join)` tuple, treating `Some("")` as `None`.
///
/// Returns `Some(none)` when both caps are empty/`None` and `cap_join` is
/// [`CapJoinMode::Standalone`], or `None` for any custom cap combination outside the catalog.
#[must_use]
pub fn detect_cap_shape(globals: &GlobalConfig) -> Option<&'static CapShapeRecipe> {
    let start = normalize_cap(globals.start_cap.as_deref());
    let end = normalize_cap(globals.end_cap.as_deref());
    let join = globals.cap_join;

    BUILTIN_CAP_SHAPES
        .iter()
        .find(|recipe| recipe.start_cap == start && recipe.end_cap == end && recipe.cap_join == join)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::config::{
        BasicColor, CenterMode, ColorLevel, ColorSpec, NerdFontMode, NumberFormatConfig,
        NumberFormatMode, ThemePalette,
    };
    use crate::render::caps::{CapSide, contains_solid_cap_glyph, is_inward_cutout_cap};

    const EXPECTED_IDS: &[&str] = &[
        "pill",
        "arrow",
        "slant-lower",
        "slant-upper",
        "trapezoid",
        "flame",
        "half-block",
        "ribbon",
        "parallelogram-right",
        "parallelogram-left",
        "powerline",
        "powerline-round",
        "powerline-slant",
        "parens",
        "brackets",
        "chevrons",
        "none",
    ];

    fn is_bmp_pua(ch: char) -> bool {
        matches!(ch, '\u{e000}'..='\u{f8ff}')
    }

    #[test]
    fn catalog_contains_all_17_unique_recipes_in_deterministic_order() {
        let recipes = builtin_cap_shapes();
        assert_eq!(recipes.len(), 17);

        let actual_ids: Vec<&str> = recipes.iter().map(|r| r.id).collect();
        assert_eq!(actual_ids, EXPECTED_IDS);

        let mut unique_ids = HashSet::new();
        let mut unique_tuples = HashSet::new();
        for recipe in recipes {
            assert!(unique_ids.insert(recipe.id), "duplicate id: {}", recipe.id);
            assert!(
                recipe
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b == b'-'),
                "id must be lowercase kebab-case: {}",
                recipe.id
            );
            assert!(!recipe.name.is_empty(), "empty name for {}", recipe.id);
            assert!(
                !recipe.description.is_empty(),
                "empty description for {}",
                recipe.id
            );
            assert!(
                unique_tuples.insert((recipe.start_cap, recipe.end_cap, recipe.cap_join)),
                "duplicate (start, end, join) tuple for {}",
                recipe.id
            );
        }

        let count_cat = |cat| recipes.iter().filter(|r| r.category == cat).count();
        assert_eq!(count_cat(CapShapeCategory::StandaloneSolid), 7);
        assert_eq!(count_cat(CapShapeCategory::SingleCutout), 3);
        assert_eq!(count_cat(CapShapeCategory::ChainedPowerline), 3);
        assert_eq!(count_cat(CapShapeCategory::Outline), 3);
        assert_eq!(count_cat(CapShapeCategory::None), 1);

        assert_eq!(
            CapShapeCategory::StandaloneSolid.as_str(),
            "standalone_solid"
        );
        assert_eq!(CapShapeCategory::SingleCutout.as_str(), "single_cutout");
        assert_eq!(
            CapShapeCategory::ChainedPowerline.as_str(),
            "chained_powerline"
        );
        assert_eq!(CapShapeCategory::Outline.as_str(), "outline");
        assert_eq!(CapShapeCategory::None.as_str(), "none");
        assert!(!CapShapeCategory::StandaloneSolid.label().is_empty());
        assert!(!CapShapeCategory::SingleCutout.label().is_empty());
        assert!(!CapShapeCategory::ChainedPowerline.label().is_empty());
        assert!(!CapShapeCategory::Outline.label().is_empty());
        assert!(!CapShapeCategory::None.label().is_empty());

        let json = serde_json::to_value(recipes).expect("recipes should serialize");
        let array = json.as_array().expect("serialized catalog must be array");
        assert_eq!(array.len(), 17);
        assert_eq!(array[0]["id"], "pill");
        assert_eq!(array[0]["category"], "standalone_solid");
        assert_eq!(array[0]["default_padding"], 0);
        assert_eq!(array[10]["category"], "chained_powerline");
        assert_eq!(array[16]["category"], "none");
    }

    #[test]
    fn find_cap_shape_is_case_insensitive_and_rejects_unknown_ids() {
        assert_eq!(find_cap_shape("pill").map(|r| r.id), Some("pill"));
        assert_eq!(find_cap_shape("PILL").map(|r| r.id), Some("pill"));
        assert_eq!(
            find_cap_shape("Slant-Lower").map(|r| r.id),
            Some("slant-lower")
        );
        assert_eq!(
            find_cap_shape("POWERLINE-ROUND").map(|r| r.id),
            Some("powerline-round")
        );
        assert_eq!(find_cap_shape("NONE").map(|r| r.id), Some("none"));

        assert_eq!(find_cap_shape(""), None);
        assert_eq!(find_cap_shape("does-not-exist"), None);
        assert_eq!(find_cap_shape(" pill "), None);
    }

    #[test]
    fn nf_off_previews_are_non_empty_and_pua_free() {
        for recipe in builtin_cap_shapes() {
            assert!(
                !recipe.nf_off_preview.is_empty(),
                "empty nf_off_preview for {}",
                recipe.id
            );
            assert!(
                !recipe.nf_off_preview.chars().any(is_bmp_pua),
                "nf_off_preview for {} contains BMP PUA: {:?}",
                recipe.id,
                recipe.nf_off_preview
            );
        }
    }

    #[test]
    fn recipe_glyphs_match_render_caps_classification() {
        for recipe in builtin_cap_shapes() {
            match recipe.category {
                CapShapeCategory::StandaloneSolid => {
                    let start = recipe.start_cap.expect("solid start_cap");
                    let end = recipe.end_cap.expect("solid end_cap");
                    assert!(
                        contains_solid_cap_glyph(start),
                        "{} start_cap should be solid",
                        recipe.id
                    );
                    assert!(
                        contains_solid_cap_glyph(end),
                        "{} end_cap should be solid",
                        recipe.id
                    );
                    assert!(
                        !is_inward_cutout_cap(start, CapSide::Start),
                        "{} start_cap should face outward",
                        recipe.id
                    );
                    assert!(
                        !is_inward_cutout_cap(end, CapSide::End),
                        "{} end_cap should face outward",
                        recipe.id
                    );
                    assert_eq!(recipe.cap_join, CapJoinMode::Standalone);
                    assert_eq!(recipe.default_padding, PaddingSpec::uniform(0));
                    assert_eq!(recipe.default_separator, Some(" "));
                }
                CapShapeCategory::SingleCutout => {
                    let start = recipe.start_cap.expect("cutout start_cap");
                    let end = recipe.end_cap.expect("cutout end_cap");
                    assert_eq!(start, end, "{} should reuse single glyph", recipe.id);
                    assert!(
                        contains_solid_cap_glyph(start),
                        "{} glyph should be solid",
                        recipe.id
                    );
                    assert!(
                        is_inward_cutout_cap(start, CapSide::Start),
                        "{} start_cap should be inward cutout",
                        recipe.id
                    );
                    assert_eq!(recipe.cap_join, CapJoinMode::Standalone);
                    assert_eq!(recipe.default_padding, PaddingSpec::uniform(0));
                    assert_eq!(recipe.default_separator, Some(" "));
                }
                CapShapeCategory::ChainedPowerline => {
                    assert_eq!(recipe.start_cap, None);
                    let end = recipe.end_cap.expect("chained end_cap");
                    assert!(
                        contains_solid_cap_glyph(end),
                        "{} end_cap should be solid",
                        recipe.id
                    );
                    assert_eq!(recipe.cap_join, CapJoinMode::Chained);
                    assert_eq!(recipe.default_padding, PaddingSpec::uniform(1));
                    assert_eq!(recipe.default_separator, None);
                }
                CapShapeCategory::Outline => {
                    let start = recipe.start_cap.expect("outline start_cap");
                    let end = recipe.end_cap.expect("outline end_cap");
                    assert!(
                        !contains_solid_cap_glyph(start),
                        "{} start_cap should not be solid",
                        recipe.id
                    );
                    assert!(
                        !contains_solid_cap_glyph(end),
                        "{} end_cap should not be solid",
                        recipe.id
                    );
                    assert_eq!(recipe.cap_join, CapJoinMode::Standalone);
                    assert_eq!(recipe.default_padding, PaddingSpec::uniform(0));
                    assert_eq!(recipe.default_separator, Some(" "));
                }
                CapShapeCategory::None => {
                    assert_eq!(recipe.start_cap, None);
                    assert_eq!(recipe.end_cap, None);
                    assert_eq!(recipe.cap_join, CapJoinMode::Standalone);
                    assert_eq!(recipe.default_padding, PaddingSpec::uniform(1));
                    assert_eq!(recipe.default_separator, Some(" | "));
                }
            }
        }
    }

    #[test]
    fn apply_and_detect_round_trip_preserves_colors_and_terminal_prefs() {
        let palette = ThemePalette {
            fg: Some(ColorSpec::Basic(BasicColor::White)),
            bg: Some(ColorSpec::Rgb {
                r: 0x1e,
                g: 0x1e,
                b: 0x2e,
            }),
            surface: Some(ColorSpec::Rgb {
                r: 0x31,
                g: 0x32,
                b: 0x44,
            }),
            surface_alt: Some(ColorSpec::Rgb {
                r: 0x45,
                g: 0x47,
                b: 0x5a,
            }),
            ..ThemePalette::default()
        };
        let initial_fg = Some(ColorSpec::Basic(BasicColor::Cyan));
        let initial_bg = Some(ColorSpec::Basic(BasicColor::Black));
        let cap_fg_start = Some(ColorSpec::Basic(BasicColor::Magenta));
        let cap_fg_end = Some(ColorSpec::Basic(BasicColor::Yellow));
        let custom_number_format = NumberFormatConfig {
            mode: NumberFormatMode::Precise,
            decimals: Some(2),
        };

        for &keep_spacing in &[false, true] {
            let mut globals = GlobalConfig {
                default_padding: PaddingSpec::new(2, 3),
                default_separator: Some(" :: ".to_owned()),
                inherit_colors: true,
                global_bold: true,
                minimalist: true,
                fg: initial_fg,
                bg: initial_bg,
                color_level: ColorLevel::Truecolor,
                number_format: custom_number_format,
                nerd_font: NerdFontMode::On,
                use_theme_bg: true,
                palette: Some(palette.clone()),
                start_cap: Some("(".to_owned()),
                end_cap: Some(")".to_owned()),
                start_cap_fg: cap_fg_start,
                end_cap_fg: cap_fg_end,
                center_mode: CenterMode::Mirror,
                capsule_fill: CapsuleFillMode::On,
                cap_join: CapJoinMode::Standalone,
                extra: Default::default(),
            };

            for recipe in builtin_cap_shapes() {
                apply_cap_shape(&mut globals, recipe, keep_spacing);

                assert_eq!(globals.start_cap.as_deref(), recipe.start_cap);
                assert_eq!(globals.end_cap.as_deref(), recipe.end_cap);
                assert_eq!(globals.capsule_fill, recipe.capsule_fill);
                assert_eq!(globals.cap_join, recipe.cap_join);

                if keep_spacing {
                    assert_eq!(globals.default_padding, PaddingSpec::new(2, 3));
                    assert_eq!(globals.default_separator.as_deref(), Some(" :: "));
                } else {
                    assert_eq!(globals.default_padding, recipe.default_padding);
                    assert_eq!(
                        globals.default_separator.as_deref(),
                        recipe.default_separator
                    );
                }

                // Orthogonal fields must stay untouched.
                assert_eq!(globals.palette.as_ref(), Some(&palette));
                assert_eq!(globals.fg, initial_fg);
                assert_eq!(globals.bg, initial_bg);
                assert!(globals.use_theme_bg);
                assert_eq!(globals.nerd_font, NerdFontMode::On);
                assert_eq!(globals.color_level, ColorLevel::Truecolor);
                assert_eq!(globals.number_format, custom_number_format);
                assert!(globals.inherit_colors);
                assert!(globals.global_bold);
                assert!(globals.minimalist);
                assert_eq!(globals.center_mode, CenterMode::Mirror);

                if recipe.category == CapShapeCategory::None {
                    assert_eq!(globals.start_cap_fg, None);
                    assert_eq!(globals.end_cap_fg, None);
                } else {
                    assert_eq!(globals.start_cap_fg, cap_fg_start);
                    assert_eq!(globals.end_cap_fg, cap_fg_end);
                }

                assert_eq!(detect_cap_shape(&globals).map(|r| r.id), Some(recipe.id));
            }
        }
    }

    #[test]
    fn detect_cap_shape_normalizes_empty_caps_and_returns_none_for_custom() {
        let mut globals = GlobalConfig::default();
        assert_eq!(detect_cap_shape(&globals).map(|r| r.id), Some("none"));

        globals.start_cap = Some(String::new());
        globals.end_cap = Some(String::new());
        globals.default_padding = PaddingSpec::uniform(4);
        globals.default_separator = Some(" • ".to_owned());
        globals.center_mode = CenterMode::Mirror;
        assert_eq!(detect_cap_shape(&globals).map(|r| r.id), Some("none"));

        // Empty start cap normalized for chained Powerline.
        globals.start_cap = Some(String::new());
        globals.end_cap = Some("\u{e0b0}".to_owned());
        globals.cap_join = CapJoinMode::Chained;
        assert_eq!(detect_cap_shape(&globals).map(|r| r.id), Some("powerline"));

        // Custom cap combination returns None.
        globals.start_cap = Some("{".to_owned());
        globals.end_cap = Some("}".to_owned());
        globals.cap_join = CapJoinMode::Standalone;
        assert_eq!(detect_cap_shape(&globals), None);

        // Empty caps with Chained join do not match `none`.
        globals.start_cap = None;
        globals.end_cap = None;
        globals.cap_join = CapJoinMode::Chained;
        assert_eq!(detect_cap_shape(&globals), None);
    }
}
