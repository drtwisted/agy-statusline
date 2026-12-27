//! Canonical built-in `ThemeKind::Color` palettes for Linux, Neovim, and terminal themes.

use std::collections::BTreeMap;

use super::presets::{Preset, PresetSource, ThemeKind, VisualGlobals};
use super::schema::{ColorSpec, ThemePalette, widget_ids};
use crate::widgets::WidgetCategory;

const fn rgb(r: u8, g: u8, b: u8) -> ColorSpec {
    ColorSpec::Rgb { r, g, b }
}

#[derive(Clone, Copy)]
struct PaletteSpec {
    fg: ColorSpec,
    bg: ColorSpec,
    surface: ColorSpec,
    surface_alt: ColorSpec,
    muted: ColorSpec,
    separator: ColorSpec,
    info: ColorSpec,
    success: ColorSpec,
    warning: ColorSpec,
    critical: ColorSpec,
    cat_agent_runtime: ColorSpec,
    cat_modes_control: ColorSpec,
    cat_session_identity: ColorSpec,
    cat_workspace_host: ColorSpec,
    cat_model_context: ColorSpec,
    cat_usage_budget: ColorSpec,
    cat_git_vcs: ColorSpec,
    cat_layout_composition: ColorSpec,
    w_agent_state: ColorSpec,
    w_cwd: ColorSpec,
    w_memory: ColorSpec,
    w_git_status: ColorSpec,
    w_git_worktree: ColorSpec,
    w_model: ColorSpec,
    w_context_window: ColorSpec,
    w_context_bar: ColorSpec,
    w_quota: ColorSpec,
    w_cost: ColorSpec,
    w_tokens: ColorSpec,
    w_session_clock: ColorSpec,
}

struct ColorThemeEntry {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    polarity: &'static str,
    family: &'static str,
    palette: PaletteSpec,
}

const KANAGAWA_WAVE: ColorThemeEntry = ColorThemeEntry {
    id: "kanagawa-wave",
    name: "Kanagawa Wave",
    description: "Warm indigo Kanagawa Wave palette inspired by Hokusai's Great Wave.",
    polarity: "dark",
    family: "kanagawa",
    palette: PaletteSpec {
        fg: rgb(0xdc, 0xd7, 0xba),
        bg: rgb(0x1f, 0x1f, 0x28),
        surface: rgb(0x2a, 0x2a, 0x37),
        surface_alt: rgb(0x36, 0x36, 0x46),
        muted: rgb(0x72, 0x71, 0x69),
        separator: rgb(0x54, 0x54, 0x6d),
        info: rgb(0x7f, 0xb4, 0xca),
        success: rgb(0x98, 0xbb, 0x6c),
        warning: rgb(0xe6, 0xc3, 0x84),
        critical: rgb(0xff, 0x5d, 0x62),
        cat_agent_runtime: rgb(0x7f, 0xb4, 0xca),
        cat_modes_control: rgb(0x95, 0x7f, 0xb8),
        cat_session_identity: rgb(0x9c, 0xab, 0xca),
        cat_workspace_host: rgb(0x7e, 0x9c, 0xd8),
        cat_model_context: rgb(0x95, 0x7f, 0xb8),
        cat_usage_budget: rgb(0xff, 0xa0, 0x66),
        cat_git_vcs: rgb(0x98, 0xbb, 0x6c),
        cat_layout_composition: rgb(0x72, 0x71, 0x69),
        w_agent_state: rgb(0x7f, 0xb4, 0xca),
        w_cwd: rgb(0x7e, 0x9c, 0xd8),
        w_memory: rgb(0x7a, 0xa8, 0x9f),
        w_git_status: rgb(0x98, 0xbb, 0x6c),
        w_git_worktree: rgb(0x7a, 0xa8, 0x9f),
        w_model: rgb(0x95, 0x7f, 0xb8),
        w_context_window: rgb(0xa3, 0xd4, 0xd5),
        w_context_bar: rgb(0x7f, 0xb4, 0xca),
        w_quota: rgb(0xff, 0xa0, 0x66),
        w_cost: rgb(0xe6, 0xc3, 0x84),
        w_tokens: rgb(0xd2, 0x7e, 0x99),
        w_session_clock: rgb(0x9c, 0xab, 0xca),
    },
};

const KANAGAWA_DRAGON: ColorThemeEntry = ColorThemeEntry {
    id: "kanagawa-dragon",
    name: "Kanagawa Dragon",
    description: "Deep sumi-ink Kanagawa Dragon palette with muted earthy tones.",
    polarity: "dark",
    family: "kanagawa",
    palette: PaletteSpec {
        fg: rgb(0xc5, 0xc9, 0xc5),
        bg: rgb(0x18, 0x16, 0x16),
        surface: rgb(0x28, 0x27, 0x27),
        surface_alt: rgb(0x39, 0x38, 0x36),
        muted: rgb(0x73, 0x7c, 0x73),
        separator: rgb(0x62, 0x5e, 0x5a),
        info: rgb(0x8b, 0xa4, 0xb0),
        success: rgb(0x87, 0xa9, 0x87),
        warning: rgb(0xc4, 0xb2, 0x8a),
        critical: rgb(0xc4, 0x74, 0x6e),
        cat_agent_runtime: rgb(0x94, 0x9f, 0xb5),
        cat_modes_control: rgb(0x89, 0x92, 0xa7),
        cat_session_identity: rgb(0xa2, 0x92, 0xa3),
        cat_workspace_host: rgb(0x8b, 0xa4, 0xb0),
        cat_model_context: rgb(0x89, 0x92, 0xa7),
        cat_usage_budget: rgb(0xb6, 0x92, 0x7b),
        cat_git_vcs: rgb(0x87, 0xa9, 0x87),
        cat_layout_composition: rgb(0x73, 0x7c, 0x73),
        w_agent_state: rgb(0x94, 0x9f, 0xb5),
        w_cwd: rgb(0x8b, 0xa4, 0xb0),
        w_memory: rgb(0x8e, 0xa4, 0xa2),
        w_git_status: rgb(0x87, 0xa9, 0x87),
        w_git_worktree: rgb(0x8e, 0xa4, 0xa2),
        w_model: rgb(0x89, 0x92, 0xa7),
        w_context_window: rgb(0x94, 0x9f, 0xb5),
        w_context_bar: rgb(0x8b, 0xa4, 0xb0),
        w_quota: rgb(0xb6, 0x92, 0x7b),
        w_cost: rgb(0xc4, 0xb2, 0x8a),
        w_tokens: rgb(0xa2, 0x92, 0xa3),
        w_session_clock: rgb(0xc5, 0xc9, 0xc5),
    },
};

// Deepens lotusGreen (#6f894e -> #5e7542) and lotusOrange (#cc6d00 -> #b05b00) so all accents
// meet >= 3.0:1 WCAG contrast on both Lotus elevated parchment surfaces (#e8e2b2, #ded7a7).
const KANAGAWA_LOTUS: ColorThemeEntry = ColorThemeEntry {
    id: "kanagawa-lotus",
    name: "Kanagawa Lotus",
    description: "Warm parchment Kanagawa Lotus light palette with crisp ink accents.",
    polarity: "light",
    family: "kanagawa",
    palette: PaletteSpec {
        fg: rgb(0x54, 0x54, 0x64),
        bg: rgb(0xf2, 0xec, 0xbc),
        surface: rgb(0xe8, 0xe2, 0xb2),
        surface_alt: rgb(0xde, 0xd7, 0xa7),
        muted: rgb(0x71, 0x6e, 0x61),
        separator: rgb(0x8a, 0x89, 0x80),
        info: rgb(0x4d, 0x69, 0x9b),
        success: rgb(0x5e, 0x75, 0x42),
        warning: rgb(0xb0, 0x5b, 0x00),
        critical: rgb(0xc8, 0x40, 0x53),
        cat_agent_runtime: rgb(0x4d, 0x69, 0x9b),
        cat_modes_control: rgb(0x62, 0x4c, 0x83),
        cat_session_identity: rgb(0x5d, 0x57, 0xa3),
        cat_workspace_host: rgb(0x4d, 0x69, 0x9b),
        cat_model_context: rgb(0x62, 0x4c, 0x83),
        cat_usage_budget: rgb(0xb0, 0x5b, 0x00),
        cat_git_vcs: rgb(0x5e, 0x75, 0x42),
        cat_layout_composition: rgb(0x71, 0x6e, 0x61),
        w_agent_state: rgb(0x4d, 0x69, 0x9b),
        w_cwd: rgb(0x4d, 0x69, 0x9b),
        w_memory: rgb(0x59, 0x7b, 0x75),
        w_git_status: rgb(0x5e, 0x75, 0x42),
        w_git_worktree: rgb(0x59, 0x7b, 0x75),
        w_model: rgb(0x62, 0x4c, 0x83),
        w_context_window: rgb(0x5d, 0x57, 0xa3),
        w_context_bar: rgb(0x4d, 0x69, 0x9b),
        w_quota: rgb(0xb0, 0x5b, 0x00),
        w_cost: rgb(0x77, 0x71, 0x3f),
        w_tokens: rgb(0xb3, 0x5b, 0x79),
        w_session_clock: rgb(0x54, 0x54, 0x64),
    },
};

const CATPPUCCIN_MOCHA: ColorThemeEntry = ColorThemeEntry {
    id: "catppuccin-mocha",
    name: "Catppuccin Mocha",
    description: "Soothing pastel Catppuccin Mocha dark palette.",
    polarity: "dark",
    family: "catppuccin",
    palette: PaletteSpec {
        fg: rgb(0xcd, 0xd6, 0xf4),
        bg: rgb(0x1e, 0x1e, 0x2e),
        surface: rgb(0x31, 0x32, 0x44),
        surface_alt: rgb(0x45, 0x47, 0x5a),
        muted: rgb(0x6c, 0x70, 0x86),
        separator: rgb(0x58, 0x5b, 0x70),
        info: rgb(0x89, 0xdc, 0xeb),
        success: rgb(0xa6, 0xe3, 0xa1),
        warning: rgb(0xf9, 0xe2, 0xaf),
        critical: rgb(0xf3, 0x8b, 0xa8),
        cat_agent_runtime: rgb(0x74, 0xc7, 0xec),
        cat_modes_control: rgb(0xcb, 0xa6, 0xf7),
        cat_session_identity: rgb(0xf2, 0xcd, 0xcd),
        cat_workspace_host: rgb(0x89, 0xb4, 0xfa),
        cat_model_context: rgb(0xcb, 0xa6, 0xf7),
        cat_usage_budget: rgb(0xfa, 0xb3, 0x87),
        cat_git_vcs: rgb(0xa6, 0xe3, 0xa1),
        cat_layout_composition: rgb(0x93, 0x99, 0xb2),
        w_agent_state: rgb(0x74, 0xc7, 0xec),
        w_cwd: rgb(0x89, 0xb4, 0xfa),
        w_memory: rgb(0x94, 0xe2, 0xd5),
        w_git_status: rgb(0xa6, 0xe3, 0xa1),
        w_git_worktree: rgb(0x74, 0xc7, 0xec),
        w_model: rgb(0xcb, 0xa6, 0xf7),
        w_context_window: rgb(0xb4, 0xbe, 0xfe),
        w_context_bar: rgb(0x89, 0xdc, 0xeb),
        w_quota: rgb(0xfa, 0xb3, 0x87),
        w_cost: rgb(0xf9, 0xe2, 0xaf),
        w_tokens: rgb(0xf5, 0xc2, 0xe7),
        w_session_clock: rgb(0xf2, 0xcd, 0xcd),
    },
};

const CATPPUCCIN_MACCHIATO: ColorThemeEntry = ColorThemeEntry {
    id: "catppuccin-macchiato",
    name: "Catppuccin Macchiato",
    description: "Medium-contrast Catppuccin Macchiato dark pastel palette.",
    polarity: "dark",
    family: "catppuccin",
    palette: PaletteSpec {
        fg: rgb(0xca, 0xd3, 0xf5),
        bg: rgb(0x24, 0x27, 0x3a),
        surface: rgb(0x36, 0x3a, 0x4f),
        surface_alt: rgb(0x49, 0x4d, 0x64),
        muted: rgb(0x6e, 0x73, 0x8d),
        separator: rgb(0x5b, 0x60, 0x78),
        info: rgb(0x91, 0xd7, 0xe3),
        success: rgb(0xa6, 0xda, 0x95),
        warning: rgb(0xee, 0xd4, 0x9f),
        critical: rgb(0xed, 0x87, 0x96),
        cat_agent_runtime: rgb(0x7d, 0xc4, 0xe4),
        cat_modes_control: rgb(0xc6, 0xa0, 0xf6),
        cat_session_identity: rgb(0xf0, 0xc6, 0xc6),
        cat_workspace_host: rgb(0x8a, 0xad, 0xf4),
        cat_model_context: rgb(0xc6, 0xa0, 0xf6),
        cat_usage_budget: rgb(0xf5, 0xa9, 0x7f),
        cat_git_vcs: rgb(0xa6, 0xda, 0x95),
        cat_layout_composition: rgb(0x93, 0x9a, 0xb7),
        w_agent_state: rgb(0x7d, 0xc4, 0xe4),
        w_cwd: rgb(0x8a, 0xad, 0xf4),
        w_memory: rgb(0x8b, 0xd5, 0xca),
        w_git_status: rgb(0xa6, 0xda, 0x95),
        w_git_worktree: rgb(0x7d, 0xc4, 0xe4),
        w_model: rgb(0xc6, 0xa0, 0xf6),
        w_context_window: rgb(0xb7, 0xbd, 0xf8),
        w_context_bar: rgb(0x91, 0xd7, 0xe3),
        w_quota: rgb(0xf5, 0xa9, 0x7f),
        w_cost: rgb(0xee, 0xd4, 0x9f),
        w_tokens: rgb(0xf5, 0xbd, 0xe6),
        w_session_clock: rgb(0xf0, 0xc6, 0xc6),
    },
};

// Uses official Catppuccin Latte Mantle (#e6e9ef) / Crust (#dce0e8) surfaces and deepens
// Teal (#179299 -> #15848b), Maroon (#e64553 -> #df3e4c), and Subtext0 (#6c6f85) so every accent
// meets >= 3.0:1 WCAG contrast on Base (#eff1f5), surface, and surface_alt.
const CATPPUCCIN_LATTE: ColorThemeEntry = ColorThemeEntry {
    id: "catppuccin-latte",
    name: "Catppuccin Latte",
    description: "Crisp Catppuccin Latte light palette with contrast-verified accents.",
    polarity: "light",
    family: "catppuccin",
    palette: PaletteSpec {
        fg: rgb(0x4c, 0x4f, 0x69),
        bg: rgb(0xef, 0xf1, 0xf5),
        surface: rgb(0xe6, 0xe9, 0xef),
        surface_alt: rgb(0xdc, 0xe0, 0xe8),
        muted: rgb(0x6c, 0x6f, 0x85),
        separator: rgb(0x9c, 0xa0, 0xb0),
        info: rgb(0x1e, 0x66, 0xf5),
        success: rgb(0x15, 0x84, 0x8b),
        warning: rgb(0xdf, 0x3e, 0x4c),
        critical: rgb(0xd2, 0x0f, 0x39),
        cat_agent_runtime: rgb(0x1e, 0x66, 0xf5),
        cat_modes_control: rgb(0x88, 0x39, 0xef),
        cat_session_identity: rgb(0x6c, 0x6f, 0x85),
        cat_workspace_host: rgb(0x1e, 0x66, 0xf5),
        cat_model_context: rgb(0x88, 0x39, 0xef),
        cat_usage_budget: rgb(0xdf, 0x3e, 0x4c),
        cat_git_vcs: rgb(0x15, 0x84, 0x8b),
        cat_layout_composition: rgb(0x6c, 0x6f, 0x85),
        w_agent_state: rgb(0x1e, 0x66, 0xf5),
        w_cwd: rgb(0x1e, 0x66, 0xf5),
        w_memory: rgb(0x5c, 0x5f, 0x77),
        w_git_status: rgb(0x15, 0x84, 0x8b),
        w_git_worktree: rgb(0x6c, 0x6f, 0x85),
        w_model: rgb(0x88, 0x39, 0xef),
        w_context_window: rgb(0x5c, 0x5f, 0x77),
        w_context_bar: rgb(0x1e, 0x66, 0xf5),
        w_quota: rgb(0xdf, 0x3e, 0x4c),
        w_cost: rgb(0xd2, 0x0f, 0x39),
        w_tokens: rgb(0x6c, 0x6f, 0x85),
        w_session_clock: rgb(0x4c, 0x4f, 0x69),
    },
};

const TOKYO_NIGHT: ColorThemeEntry = ColorThemeEntry {
    id: "tokyo-night",
    name: "Tokyo Night",
    description: "Deep midnight Tokyo Night palette with neon cyan, blue, and violet accents.",
    polarity: "dark",
    family: "tokyo-night",
    palette: PaletteSpec {
        fg: rgb(0xc0, 0xca, 0xf5),
        bg: rgb(0x1a, 0x1b, 0x26),
        surface: rgb(0x29, 0x2e, 0x42),
        surface_alt: rgb(0x36, 0x3c, 0x56),
        muted: rgb(0x56, 0x5f, 0x89),
        separator: rgb(0x41, 0x48, 0x68),
        info: rgb(0x0d, 0xb9, 0xd7),
        success: rgb(0x9e, 0xce, 0x6a),
        warning: rgb(0xe0, 0xaf, 0x68),
        critical: rgb(0xf7, 0x76, 0x8e),
        cat_agent_runtime: rgb(0x2a, 0xc3, 0xde),
        cat_modes_control: rgb(0x9d, 0x7c, 0xd8),
        cat_session_identity: rgb(0xa9, 0xb1, 0xd6),
        cat_workspace_host: rgb(0x7a, 0xa2, 0xf7),
        cat_model_context: rgb(0xbb, 0x9a, 0xf7),
        cat_usage_budget: rgb(0xff, 0x9e, 0x64),
        cat_git_vcs: rgb(0x9e, 0xce, 0x6a),
        cat_layout_composition: rgb(0x73, 0x7a, 0xa2),
        w_agent_state: rgb(0x2a, 0xc3, 0xde),
        w_cwd: rgb(0x7a, 0xa2, 0xf7),
        w_memory: rgb(0x73, 0xda, 0xca),
        w_git_status: rgb(0x9e, 0xce, 0x6a),
        w_git_worktree: rgb(0x1a, 0xbc, 0x9c),
        w_model: rgb(0xbb, 0x9a, 0xf7),
        w_context_window: rgb(0x7d, 0xcf, 0xff),
        w_context_bar: rgb(0x0d, 0xb9, 0xd7),
        w_quota: rgb(0xff, 0x9e, 0x64),
        w_cost: rgb(0xe0, 0xaf, 0x68),
        w_tokens: rgb(0x9d, 0x7c, 0xd8),
        w_session_clock: rgb(0xa9, 0xb1, 0xd6),
    },
};

const TOKYO_NIGHT_STORM: ColorThemeEntry = ColorThemeEntry {
    id: "tokyo-night-storm",
    name: "Tokyo Night Storm",
    description: "Softer storm-blue Tokyo Night variant with balanced night contrast.",
    polarity: "dark",
    family: "tokyo-night",
    palette: PaletteSpec {
        fg: rgb(0xc0, 0xca, 0xf5),
        bg: rgb(0x24, 0x28, 0x3b),
        surface: rgb(0x2f, 0x35, 0x4d),
        surface_alt: rgb(0x39, 0x3f, 0x5a),
        muted: rgb(0x56, 0x5f, 0x89),
        separator: rgb(0x41, 0x48, 0x68),
        info: rgb(0x0d, 0xb9, 0xd7),
        success: rgb(0x9e, 0xce, 0x6a),
        warning: rgb(0xe0, 0xaf, 0x68),
        critical: rgb(0xf7, 0x76, 0x8e),
        cat_agent_runtime: rgb(0x2a, 0xc3, 0xde),
        cat_modes_control: rgb(0xbb, 0x9a, 0xf7),
        cat_session_identity: rgb(0xa9, 0xb1, 0xd6),
        cat_workspace_host: rgb(0x7a, 0xa2, 0xf7),
        cat_model_context: rgb(0x9d, 0x7c, 0xd8),
        cat_usage_budget: rgb(0xff, 0x9e, 0x64),
        cat_git_vcs: rgb(0x9e, 0xce, 0x6a),
        cat_layout_composition: rgb(0x73, 0x7a, 0xa2),
        w_agent_state: rgb(0x2a, 0xc3, 0xde),
        w_cwd: rgb(0x7a, 0xa2, 0xf7),
        w_memory: rgb(0x73, 0xda, 0xca),
        w_git_status: rgb(0x9e, 0xce, 0x6a),
        w_git_worktree: rgb(0x1a, 0xbc, 0x9c),
        w_model: rgb(0x9d, 0x7c, 0xd8),
        w_context_window: rgb(0x7d, 0xcf, 0xff),
        w_context_bar: rgb(0x0d, 0xb9, 0xd7),
        w_quota: rgb(0xff, 0x9e, 0x64),
        w_cost: rgb(0xe0, 0xaf, 0x68),
        w_tokens: rgb(0xbb, 0x9a, 0xf7),
        w_session_clock: rgb(0xa9, 0xb1, 0xd6),
    },
};

const GRUVBOX_DARK: ColorThemeEntry = ColorThemeEntry {
    id: "gruvbox-dark",
    name: "Gruvbox Dark",
    description: "Retro warm Gruvbox Dark palette with earthy amber, olive, and aqua highlights.",
    polarity: "dark",
    family: "gruvbox",
    palette: PaletteSpec {
        fg: rgb(0xeb, 0xdb, 0xb2),
        bg: rgb(0x28, 0x28, 0x28),
        surface: rgb(0x32, 0x30, 0x2f),
        surface_alt: rgb(0x3c, 0x38, 0x36),
        muted: rgb(0x92, 0x83, 0x74),
        separator: rgb(0x66, 0x5c, 0x54),
        info: rgb(0x83, 0xa5, 0x98),
        success: rgb(0xb8, 0xbb, 0x26),
        warning: rgb(0xfa, 0xbd, 0x2f),
        critical: rgb(0xfb, 0x49, 0x34),
        cat_agent_runtime: rgb(0x8e, 0xc0, 0x7c),
        cat_modes_control: rgb(0xd3, 0x86, 0x9b),
        cat_session_identity: rgb(0xd5, 0xc4, 0xa1),
        cat_workspace_host: rgb(0x83, 0xa5, 0x98),
        cat_model_context: rgb(0xd3, 0x86, 0x9b),
        cat_usage_budget: rgb(0xfe, 0x80, 0x19),
        cat_git_vcs: rgb(0xb8, 0xbb, 0x26),
        cat_layout_composition: rgb(0x92, 0x83, 0x74),
        w_agent_state: rgb(0x8e, 0xc0, 0x7c),
        w_cwd: rgb(0x83, 0xa5, 0x98),
        w_memory: rgb(0x8e, 0xc0, 0x7c),
        w_git_status: rgb(0xb8, 0xbb, 0x26),
        w_git_worktree: rgb(0x8e, 0xc0, 0x7c),
        w_model: rgb(0xd3, 0x86, 0x9b),
        w_context_window: rgb(0xd5, 0xc4, 0xa1),
        w_context_bar: rgb(0x83, 0xa5, 0x98),
        w_quota: rgb(0xfe, 0x80, 0x19),
        w_cost: rgb(0xfa, 0xbd, 0x2f),
        w_tokens: rgb(0xd3, 0x86, 0x9b),
        w_session_clock: rgb(0xd5, 0xc4, 0xa1),
    },
};

// Deepens amber warning/cost (#b57614 -> #a4690e) so all accents meet >= 3.0:1 WCAG contrast
// on both Gruvbox Light elevated surfaces (bg0_s #f2e5bc and soft step #e8dbb2).
const GRUVBOX_LIGHT: ColorThemeEntry = ColorThemeEntry {
    id: "gruvbox-light",
    name: "Gruvbox Light",
    description: "Warm cream Gruvbox Light palette with deep retro ink accents.",
    polarity: "light",
    family: "gruvbox",
    palette: PaletteSpec {
        fg: rgb(0x3c, 0x38, 0x36),
        bg: rgb(0xfb, 0xf1, 0xc7),
        surface: rgb(0xf2, 0xe5, 0xbc),
        surface_alt: rgb(0xe8, 0xdb, 0xb2),
        muted: rgb(0x7c, 0x6f, 0x64),
        separator: rgb(0xa8, 0x99, 0x84),
        info: rgb(0x07, 0x66, 0x78),
        success: rgb(0x79, 0x74, 0x0e),
        warning: rgb(0xa4, 0x69, 0x0e),
        critical: rgb(0x9d, 0x00, 0x06),
        cat_agent_runtime: rgb(0x42, 0x7b, 0x58),
        cat_modes_control: rgb(0x8f, 0x3f, 0x71),
        cat_session_identity: rgb(0x50, 0x49, 0x45),
        cat_workspace_host: rgb(0x07, 0x66, 0x78),
        cat_model_context: rgb(0x8f, 0x3f, 0x71),
        cat_usage_budget: rgb(0xaf, 0x3a, 0x03),
        cat_git_vcs: rgb(0x79, 0x74, 0x0e),
        cat_layout_composition: rgb(0x7c, 0x6f, 0x64),
        w_agent_state: rgb(0x42, 0x7b, 0x58),
        w_cwd: rgb(0x07, 0x66, 0x78),
        w_memory: rgb(0x42, 0x7b, 0x58),
        w_git_status: rgb(0x79, 0x74, 0x0e),
        w_git_worktree: rgb(0x42, 0x7b, 0x58),
        w_model: rgb(0x8f, 0x3f, 0x71),
        w_context_window: rgb(0x50, 0x49, 0x45),
        w_context_bar: rgb(0x07, 0x66, 0x78),
        w_quota: rgb(0xaf, 0x3a, 0x03),
        w_cost: rgb(0xa4, 0x69, 0x0e),
        w_tokens: rgb(0x8f, 0x3f, 0x71),
        w_session_clock: rgb(0x50, 0x49, 0x45),
    },
};

// Uses official Rose Pine surface (#1f1d2e) / overlay (#26233a) and Moon Pine (#3e8fb0) for
// w_memory/w_git_worktree so every accent meets >= 3.0:1 WCAG contrast on both elevated surfaces.
const ROSE_PINE: ColorThemeEntry = ColorThemeEntry {
    id: "rose-pine",
    name: "Rose Pine",
    description: "Soho vibes dark Rose Pine palette with foam, rose, iris, and gold tones.",
    polarity: "dark",
    family: "rose-pine",
    palette: PaletteSpec {
        fg: rgb(0xe0, 0xde, 0xf4),
        bg: rgb(0x19, 0x17, 0x24),
        surface: rgb(0x1f, 0x1d, 0x2e),
        surface_alt: rgb(0x26, 0x23, 0x3a),
        muted: rgb(0x6e, 0x6a, 0x86),
        separator: rgb(0x52, 0x4f, 0x67),
        info: rgb(0x9c, 0xcf, 0xd8),
        success: rgb(0x9c, 0xcf, 0xd8),
        warning: rgb(0xf6, 0xc1, 0x77),
        critical: rgb(0xeb, 0x6f, 0x92),
        cat_agent_runtime: rgb(0x9c, 0xcf, 0xd8),
        cat_modes_control: rgb(0xc4, 0xa7, 0xe7),
        cat_session_identity: rgb(0x90, 0x8c, 0xaa),
        cat_workspace_host: rgb(0x9c, 0xcf, 0xd8),
        cat_model_context: rgb(0xc4, 0xa7, 0xe7),
        cat_usage_budget: rgb(0xf6, 0xc1, 0x77),
        cat_git_vcs: rgb(0xeb, 0xbc, 0xba),
        cat_layout_composition: rgb(0x6e, 0x6a, 0x86),
        w_agent_state: rgb(0x9c, 0xcf, 0xd8),
        w_cwd: rgb(0x9c, 0xcf, 0xd8),
        w_memory: rgb(0x3e, 0x8f, 0xb0),
        w_git_status: rgb(0xeb, 0xbc, 0xba),
        w_git_worktree: rgb(0x3e, 0x8f, 0xb0),
        w_model: rgb(0xc4, 0xa7, 0xe7),
        w_context_window: rgb(0x90, 0x8c, 0xaa),
        w_context_bar: rgb(0x9c, 0xcf, 0xd8),
        w_quota: rgb(0xf6, 0xc1, 0x77),
        w_cost: rgb(0xeb, 0xbc, 0xba),
        w_tokens: rgb(0xeb, 0x6f, 0x92),
        w_session_clock: rgb(0x90, 0x8c, 0xaa),
    },
};

const ROSE_PINE_MOON: ColorThemeEntry = ColorThemeEntry {
    id: "rose-pine-moon",
    name: "Rose Pine Moon",
    description: "Twilight Rose Pine Moon palette with pine teal and warm rose highlights.",
    polarity: "dark",
    family: "rose-pine",
    palette: PaletteSpec {
        fg: rgb(0xe0, 0xde, 0xf4),
        bg: rgb(0x23, 0x21, 0x36),
        surface: rgb(0x2a, 0x27, 0x3f),
        surface_alt: rgb(0x39, 0x35, 0x52),
        muted: rgb(0x6e, 0x6a, 0x86),
        separator: rgb(0x56, 0x52, 0x6e),
        info: rgb(0x9c, 0xcf, 0xd8),
        success: rgb(0x3e, 0x8f, 0xb0),
        warning: rgb(0xf6, 0xc1, 0x77),
        critical: rgb(0xeb, 0x6f, 0x92),
        cat_agent_runtime: rgb(0x9c, 0xcf, 0xd8),
        cat_modes_control: rgb(0xc4, 0xa7, 0xe7),
        cat_session_identity: rgb(0x90, 0x8c, 0xaa),
        cat_workspace_host: rgb(0x9c, 0xcf, 0xd8),
        cat_model_context: rgb(0xc4, 0xa7, 0xe7),
        cat_usage_budget: rgb(0xf6, 0xc1, 0x77),
        cat_git_vcs: rgb(0xea, 0x9a, 0x97),
        cat_layout_composition: rgb(0x6e, 0x6a, 0x86),
        w_agent_state: rgb(0x9c, 0xcf, 0xd8),
        w_cwd: rgb(0x9c, 0xcf, 0xd8),
        w_memory: rgb(0x3e, 0x8f, 0xb0),
        w_git_status: rgb(0xea, 0x9a, 0x97),
        w_git_worktree: rgb(0x3e, 0x8f, 0xb0),
        w_model: rgb(0xc4, 0xa7, 0xe7),
        w_context_window: rgb(0x90, 0x8c, 0xaa),
        w_context_bar: rgb(0x9c, 0xcf, 0xd8),
        w_quota: rgb(0xf6, 0xc1, 0x77),
        w_cost: rgb(0xea, 0x9a, 0x97),
        w_tokens: rgb(0xeb, 0x6f, 0x92),
        w_session_clock: rgb(0x90, 0x8c, 0xaa),
    },
};

// Uses official Nord Polar Night nord1 (#3b4252) / nord2 (#434c5e) surfaces and lifts aurora
// critical red (#bf616a -> #db838c) to maintain >= 3.0:1 WCAG contrast on both elevated surfaces.
const NORD: ColorThemeEntry = ColorThemeEntry {
    id: "nord",
    name: "Nord",
    description: "Arctic bluish-slate Nord palette with frost and aurora accents.",
    polarity: "dark",
    family: "nord",
    palette: PaletteSpec {
        fg: rgb(0xd8, 0xde, 0xe9),
        bg: rgb(0x2e, 0x34, 0x40),
        surface: rgb(0x3b, 0x42, 0x52),
        surface_alt: rgb(0x43, 0x4c, 0x5e),
        muted: rgb(0x61, 0x6e, 0x88),
        separator: rgb(0x4c, 0x56, 0x6a),
        info: rgb(0x88, 0xc0, 0xd0),
        success: rgb(0xa3, 0xbe, 0x8c),
        warning: rgb(0xeb, 0xcb, 0x8b),
        critical: rgb(0xdb, 0x83, 0x8c),
        cat_agent_runtime: rgb(0x88, 0xc0, 0xd0),
        cat_modes_control: rgb(0xb4, 0x8e, 0xad),
        cat_session_identity: rgb(0xec, 0xef, 0xf4),
        cat_workspace_host: rgb(0x81, 0xa1, 0xc1),
        cat_model_context: rgb(0xb4, 0x8e, 0xad),
        cat_usage_budget: rgb(0xd0, 0x87, 0x70),
        cat_git_vcs: rgb(0xa3, 0xbe, 0x8c),
        cat_layout_composition: rgb(0xd8, 0xde, 0xe9),
        w_agent_state: rgb(0x88, 0xc0, 0xd0),
        w_cwd: rgb(0x81, 0xa1, 0xc1),
        w_memory: rgb(0x8f, 0xbc, 0xbb),
        w_git_status: rgb(0xa3, 0xbe, 0x8c),
        w_git_worktree: rgb(0x8f, 0xbc, 0xbb),
        w_model: rgb(0xb4, 0x8e, 0xad),
        w_context_window: rgb(0xec, 0xef, 0xf4),
        w_context_bar: rgb(0x88, 0xc0, 0xd0),
        w_quota: rgb(0xd0, 0x87, 0x70),
        w_cost: rgb(0xeb, 0xcb, 0x8b),
        w_tokens: rgb(0x81, 0xa1, 0xc1),
        w_session_clock: rgb(0xd8, 0xde, 0xe9),
    },
};

const DRACULA: ColorThemeEntry = ColorThemeEntry {
    id: "dracula",
    name: "Dracula",
    description: "Vibrant high-contrast Dracula dark palette with neon cyan, pink, and purple.",
    polarity: "dark",
    family: "dracula",
    palette: PaletteSpec {
        fg: rgb(0xf8, 0xf8, 0xf2),
        bg: rgb(0x28, 0x2a, 0x36),
        surface: rgb(0x34, 0x37, 0x46),
        surface_alt: rgb(0x3f, 0x42, 0x54),
        muted: rgb(0x62, 0x72, 0xa4),
        separator: rgb(0x44, 0x47, 0x5a),
        info: rgb(0x8b, 0xe9, 0xfd),
        success: rgb(0x50, 0xfa, 0x7b),
        warning: rgb(0xf1, 0xfa, 0x8c),
        critical: rgb(0xff, 0x55, 0x55),
        cat_agent_runtime: rgb(0x8b, 0xe9, 0xfd),
        cat_modes_control: rgb(0xff, 0x79, 0xc6),
        cat_session_identity: rgb(0xf8, 0xf8, 0xf2),
        cat_workspace_host: rgb(0x8b, 0xe9, 0xfd),
        cat_model_context: rgb(0xbd, 0x93, 0xf9),
        cat_usage_budget: rgb(0xff, 0xb8, 0x6c),
        cat_git_vcs: rgb(0x50, 0xfa, 0x7b),
        cat_layout_composition: rgb(0x62, 0x72, 0xa4),
        w_agent_state: rgb(0x8b, 0xe9, 0xfd),
        w_cwd: rgb(0x8b, 0xe9, 0xfd),
        w_memory: rgb(0xff, 0x79, 0xc6),
        w_git_status: rgb(0x50, 0xfa, 0x7b),
        w_git_worktree: rgb(0x8b, 0xe9, 0xfd),
        w_model: rgb(0xbd, 0x93, 0xf9),
        w_context_window: rgb(0xf8, 0xf8, 0xf2),
        w_context_bar: rgb(0x8b, 0xe9, 0xfd),
        w_quota: rgb(0xff, 0xb8, 0x6c),
        w_cost: rgb(0xf1, 0xfa, 0x8c),
        w_tokens: rgb(0xff, 0x79, 0xc6),
        w_session_clock: rgb(0xf8, 0xf8, 0xf2),
    },
};

const EVERFOREST_DARK: ColorThemeEntry = ColorThemeEntry {
    id: "everforest-dark",
    name: "Everforest Dark",
    description: "Gentle forest-green Everforest Dark palette designed for low eye strain.",
    polarity: "dark",
    family: "everforest",
    palette: PaletteSpec {
        fg: rgb(0xd3, 0xc6, 0xaa),
        bg: rgb(0x2d, 0x35, 0x3b),
        surface: rgb(0x34, 0x3f, 0x44),
        surface_alt: rgb(0x3d, 0x48, 0x4d),
        muted: rgb(0x85, 0x92, 0x89),
        separator: rgb(0x56, 0x63, 0x5f),
        info: rgb(0x7f, 0xbb, 0xb3),
        success: rgb(0xa7, 0xc0, 0x80),
        warning: rgb(0xdb, 0xbc, 0x7f),
        critical: rgb(0xe6, 0x7e, 0x80),
        cat_agent_runtime: rgb(0x83, 0xc0, 0x92),
        cat_modes_control: rgb(0xd6, 0x99, 0xb6),
        cat_session_identity: rgb(0xd3, 0xc6, 0xaa),
        cat_workspace_host: rgb(0x7f, 0xbb, 0xb3),
        cat_model_context: rgb(0xd6, 0x99, 0xb6),
        cat_usage_budget: rgb(0xe6, 0x98, 0x75),
        cat_git_vcs: rgb(0xa7, 0xc0, 0x80),
        cat_layout_composition: rgb(0x85, 0x92, 0x89),
        w_agent_state: rgb(0x83, 0xc0, 0x92),
        w_cwd: rgb(0x7f, 0xbb, 0xb3),
        w_memory: rgb(0x83, 0xc0, 0x92),
        w_git_status: rgb(0xa7, 0xc0, 0x80),
        w_git_worktree: rgb(0x83, 0xc0, 0x92),
        w_model: rgb(0xd6, 0x99, 0xb6),
        w_context_window: rgb(0xd3, 0xc6, 0xaa),
        w_context_bar: rgb(0x7f, 0xbb, 0xb3),
        w_quota: rgb(0xe6, 0x98, 0x75),
        w_cost: rgb(0xdb, 0xbc, 0x7f),
        w_tokens: rgb(0xd6, 0x99, 0xb6),
        w_session_clock: rgb(0xd3, 0xc6, 0xaa),
    },
};

const ONE_DARK: ColorThemeEntry = ColorThemeEntry {
    id: "one-dark",
    name: "One Dark",
    description: "Classic Atom/Neovim One Dark palette with crisp cool-slate contrast.",
    polarity: "dark",
    family: "one-dark",
    palette: PaletteSpec {
        fg: rgb(0xab, 0xb2, 0xbf),
        bg: rgb(0x28, 0x2c, 0x34),
        surface: rgb(0x31, 0x35, 0x3f),
        surface_alt: rgb(0x3e, 0x44, 0x51),
        muted: rgb(0x5c, 0x63, 0x70),
        separator: rgb(0x4b, 0x52, 0x63),
        info: rgb(0x56, 0xb6, 0xc2),
        success: rgb(0x98, 0xc3, 0x79),
        warning: rgb(0xe5, 0xc0, 0x7b),
        critical: rgb(0xe0, 0x6c, 0x75),
        cat_agent_runtime: rgb(0x56, 0xb6, 0xc2),
        cat_modes_control: rgb(0xc6, 0x78, 0xdd),
        cat_session_identity: rgb(0xab, 0xb2, 0xbf),
        cat_workspace_host: rgb(0x61, 0xaf, 0xef),
        cat_model_context: rgb(0xc6, 0x78, 0xdd),
        cat_usage_budget: rgb(0xd1, 0x9a, 0x66),
        cat_git_vcs: rgb(0x98, 0xc3, 0x79),
        cat_layout_composition: rgb(0xab, 0xb2, 0xbf),
        w_agent_state: rgb(0x56, 0xb6, 0xc2),
        w_cwd: rgb(0x61, 0xaf, 0xef),
        w_memory: rgb(0x56, 0xb6, 0xc2),
        w_git_status: rgb(0x98, 0xc3, 0x79),
        w_git_worktree: rgb(0x56, 0xb6, 0xc2),
        w_model: rgb(0xc6, 0x78, 0xdd),
        w_context_window: rgb(0xab, 0xb2, 0xbf),
        w_context_bar: rgb(0x61, 0xaf, 0xef),
        w_quota: rgb(0xd1, 0x9a, 0x66),
        w_cost: rgb(0xe5, 0xc0, 0x7b),
        w_tokens: rgb(0xe0, 0x6c, 0x75),
        w_session_clock: rgb(0xab, 0xb2, 0xbf),
    },
};

const COLOR_THEMES: &[&ColorThemeEntry] = &[
    &KANAGAWA_WAVE,
    &KANAGAWA_DRAGON,
    &KANAGAWA_LOTUS,
    &CATPPUCCIN_MOCHA,
    &CATPPUCCIN_MACCHIATO,
    &CATPPUCCIN_LATTE,
    &TOKYO_NIGHT,
    &TOKYO_NIGHT_STORM,
    &GRUVBOX_DARK,
    &GRUVBOX_LIGHT,
    &ROSE_PINE,
    &ROSE_PINE_MOON,
    &NORD,
    &DRACULA,
    &EVERFOREST_DARK,
    &ONE_DARK,
];

fn build_palette(spec: &PaletteSpec) -> ThemePalette {
    let mut categories = BTreeMap::new();
    categories.insert(
        WidgetCategory::AgentRuntime.id().to_owned(),
        spec.cat_agent_runtime,
    );
    categories.insert(
        WidgetCategory::ModesControl.id().to_owned(),
        spec.cat_modes_control,
    );
    categories.insert(
        WidgetCategory::SessionIdentity.id().to_owned(),
        spec.cat_session_identity,
    );
    categories.insert(
        WidgetCategory::WorkspaceHost.id().to_owned(),
        spec.cat_workspace_host,
    );
    categories.insert(
        WidgetCategory::ModelContext.id().to_owned(),
        spec.cat_model_context,
    );
    categories.insert(
        WidgetCategory::UsageBudget.id().to_owned(),
        spec.cat_usage_budget,
    );
    categories.insert(WidgetCategory::GitVcs.id().to_owned(), spec.cat_git_vcs);
    categories.insert(
        WidgetCategory::LayoutComposition.id().to_owned(),
        spec.cat_layout_composition,
    );

    let mut widgets = BTreeMap::new();
    widgets.insert(widget_ids::AGENT_STATE.to_owned(), spec.w_agent_state);
    widgets.insert(widget_ids::CWD.to_owned(), spec.w_cwd);
    widgets.insert(widget_ids::MEMORY.to_owned(), spec.w_memory);
    widgets.insert(widget_ids::GIT_STATUS.to_owned(), spec.w_git_status);
    widgets.insert(widget_ids::GIT_WORKTREE.to_owned(), spec.w_git_worktree);
    widgets.insert(widget_ids::MODEL.to_owned(), spec.w_model);
    widgets.insert(widget_ids::CONTEXT_WINDOW.to_owned(), spec.w_context_window);
    widgets.insert(widget_ids::CONTEXT_BAR.to_owned(), spec.w_context_bar);
    widgets.insert(widget_ids::QUOTA.to_owned(), spec.w_quota);
    widgets.insert(widget_ids::COST.to_owned(), spec.w_cost);
    widgets.insert(widget_ids::TOKENS.to_owned(), spec.w_tokens);
    widgets.insert(widget_ids::SESSION_CLOCK.to_owned(), spec.w_session_clock);

    ThemePalette {
        fg: Some(spec.fg),
        bg: Some(spec.bg),
        surface: Some(spec.surface),
        surface_alt: Some(spec.surface_alt),
        muted: Some(spec.muted),
        separator: Some(spec.separator),
        info: Some(spec.info),
        success: Some(spec.success),
        warning: Some(spec.warning),
        critical: Some(spec.critical),
        categories,
        widgets,
    }
}

fn entry_to_preset(entry: &ColorThemeEntry) -> Preset {
    Preset {
        id: entry.id.to_owned(),
        name: entry.name.to_owned(),
        description: entry.description.to_owned(),
        tags: vec![
            "color".to_owned(),
            entry.polarity.to_owned(),
            entry.family.to_owned(),
        ],
        kind: ThemeKind::Color,
        source: PresetSource::BuiltIn,
        lines: Vec::new(),
        title: None,
        visual_globals: VisualGlobals {
            palette: Some(build_palette(&entry.palette)),
            ..VisualGlobals::default()
        },
    }
}

/// Returns the canonical Kanagawa Wave [`ThemePalette`].
#[must_use]
pub fn palette_kanagawa_wave() -> ThemePalette {
    build_palette(&KANAGAWA_WAVE.palette)
}

/// Returns the canonical Kanagawa Dragon [`ThemePalette`].
#[must_use]
pub fn palette_kanagawa_dragon() -> ThemePalette {
    build_palette(&KANAGAWA_DRAGON.palette)
}

/// Returns the canonical Kanagawa Lotus [`ThemePalette`].
#[must_use]
pub fn palette_kanagawa_lotus() -> ThemePalette {
    build_palette(&KANAGAWA_LOTUS.palette)
}

/// Returns the canonical Catppuccin Mocha [`ThemePalette`].
#[must_use]
pub fn palette_catppuccin_mocha() -> ThemePalette {
    build_palette(&CATPPUCCIN_MOCHA.palette)
}

/// Returns the canonical Catppuccin Macchiato [`ThemePalette`].
#[must_use]
pub fn palette_catppuccin_macchiato() -> ThemePalette {
    build_palette(&CATPPUCCIN_MACCHIATO.palette)
}

/// Returns the canonical Catppuccin Latte [`ThemePalette`].
#[must_use]
pub fn palette_catppuccin_latte() -> ThemePalette {
    build_palette(&CATPPUCCIN_LATTE.palette)
}

/// Returns the canonical Tokyo Night [`ThemePalette`].
#[must_use]
pub fn palette_tokyo_night() -> ThemePalette {
    build_palette(&TOKYO_NIGHT.palette)
}

/// Returns the canonical Tokyo Night Storm [`ThemePalette`].
#[must_use]
pub fn palette_tokyo_night_storm() -> ThemePalette {
    build_palette(&TOKYO_NIGHT_STORM.palette)
}

/// Returns the canonical Gruvbox Dark [`ThemePalette`].
#[must_use]
pub fn palette_gruvbox_dark() -> ThemePalette {
    build_palette(&GRUVBOX_DARK.palette)
}

/// Returns the canonical Gruvbox Light [`ThemePalette`].
#[must_use]
pub fn palette_gruvbox_light() -> ThemePalette {
    build_palette(&GRUVBOX_LIGHT.palette)
}

/// Returns the canonical Rose Pine [`ThemePalette`].
#[must_use]
pub fn palette_rose_pine() -> ThemePalette {
    build_palette(&ROSE_PINE.palette)
}

/// Returns the canonical Rose Pine Moon [`ThemePalette`].
#[must_use]
pub fn palette_rose_pine_moon() -> ThemePalette {
    build_palette(&ROSE_PINE_MOON.palette)
}

/// Returns the canonical Nord [`ThemePalette`].
#[must_use]
pub fn palette_nord() -> ThemePalette {
    build_palette(&NORD.palette)
}

/// Returns the canonical Dracula [`ThemePalette`].
#[must_use]
pub fn palette_dracula() -> ThemePalette {
    build_palette(&DRACULA.palette)
}

/// Returns the canonical Everforest Dark [`ThemePalette`].
#[must_use]
pub fn palette_everforest_dark() -> ThemePalette {
    build_palette(&EVERFOREST_DARK.palette)
}

/// Returns the canonical One Dark [`ThemePalette`].
#[must_use]
pub fn palette_one_dark() -> ThemePalette {
    build_palette(&ONE_DARK.palette)
}

/// Returns all 16 built-in `ThemeKind::Color` presets in deterministic catalog order.
#[must_use]
pub fn builtin_color_presets() -> Vec<Preset> {
    COLOR_THEMES
        .iter()
        .map(|entry| entry_to_preset(entry))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb_components(color: ColorSpec) -> (u8, u8, u8) {
        match color {
            ColorSpec::Rgb { r, g, b } => (r, g, b),
            other => panic!("expected ColorSpec::Rgb, got {other:?}"),
        }
    }

    fn linearize_srgb(channel: u8) -> f64 {
        let s = f64::from(channel) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }

    fn relative_luminance(color: ColorSpec) -> f64 {
        let (r, g, b) = rgb_components(color);
        0.2126 * linearize_srgb(r) + 0.7152 * linearize_srgb(g) + 0.0722 * linearize_srgb(b)
    }

    fn contrast_ratio(a: ColorSpec, b: ColorSpec) -> f64 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
        (lighter + 0.05) / (darker + 0.05)
    }

    #[test]
    fn builtin_color_presets_have_exact_16_ids_in_deterministic_order() {
        let presets = builtin_color_presets();
        let ids: Vec<&str> = presets.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "kanagawa-wave",
                "kanagawa-dragon",
                "kanagawa-lotus",
                "catppuccin-mocha",
                "catppuccin-macchiato",
                "catppuccin-latte",
                "tokyo-night",
                "tokyo-night-storm",
                "gruvbox-dark",
                "gruvbox-light",
                "rose-pine",
                "rose-pine-moon",
                "nord",
                "dracula",
                "everforest-dark",
                "one-dark",
            ]
        );
    }

    #[test]
    fn builtin_color_presets_have_expected_metadata_and_empty_layouts() {
        let light_ids = ["kanagawa-lotus", "catppuccin-latte", "gruvbox-light"];

        for preset in builtin_color_presets() {
            assert_eq!(preset.kind, ThemeKind::Color);
            assert_eq!(preset.source, PresetSource::BuiltIn);
            assert!(
                preset.lines.is_empty(),
                "color preset '{}' must have empty lines",
                preset.id
            );
            assert!(
                preset.title.is_none(),
                "color preset '{}' must have title: None",
                preset.id
            );
            assert!(
                preset.tags.iter().any(|t| t == "color"),
                "color preset '{}' missing 'color' tag",
                preset.id
            );

            let is_light = light_ids.contains(&preset.id.as_str());
            let expected_polarity = if is_light { "light" } else { "dark" };
            let unexpected_polarity = if is_light { "dark" } else { "light" };
            assert!(
                preset.tags.iter().any(|t| t == expected_polarity),
                "color preset '{}' missing '{expected_polarity}' polarity tag",
                preset.id
            );
            assert!(
                !preset.tags.iter().any(|t| t == unexpected_polarity),
                "color preset '{}' should not have '{unexpected_polarity}' tag",
                preset.id
            );
            assert!(preset.visual_globals.fg.is_none());
            assert!(preset.visual_globals.bg.is_none());
            assert!(preset.visual_globals.palette.is_some());
        }
    }

    #[test]
    fn builtin_color_palettes_populate_all_required_tokens_categories_and_widgets() {
        let expected_widgets = [
            widget_ids::AGENT_STATE,
            widget_ids::CWD,
            widget_ids::MEMORY,
            widget_ids::GIT_STATUS,
            widget_ids::GIT_WORKTREE,
            widget_ids::MODEL,
            widget_ids::CONTEXT_WINDOW,
            widget_ids::CONTEXT_BAR,
            widget_ids::QUOTA,
            widget_ids::COST,
            widget_ids::TOKENS,
            widget_ids::SESSION_CLOCK,
        ];

        for preset in builtin_color_presets() {
            let palette = preset
                .visual_globals
                .palette
                .as_ref()
                .expect("color preset must define a palette");

            for (name, token) in [
                ("fg", palette.fg),
                ("bg", palette.bg),
                ("surface", palette.surface),
                ("surface_alt", palette.surface_alt),
                ("muted", palette.muted),
                ("separator", palette.separator),
                ("info", palette.info),
                ("success", palette.success),
                ("warning", palette.warning),
                ("critical", palette.critical),
            ] {
                assert!(
                    matches!(token, Some(ColorSpec::Rgb { .. })),
                    "preset '{}' missing Rgb base/severity token '{name}'",
                    preset.id
                );
            }

            assert_eq!(
                palette.categories.len(),
                WidgetCategory::ALL.len(),
                "preset '{}' should define all {} category accents",
                preset.id,
                WidgetCategory::ALL.len()
            );
            for category in WidgetCategory::ALL {
                assert!(
                    matches!(
                        palette.categories.get(category.id()),
                        Some(ColorSpec::Rgb { .. })
                    ),
                    "preset '{}' missing category '{}'",
                    preset.id,
                    category.id()
                );
            }

            assert_eq!(
                palette.widgets.len(),
                expected_widgets.len(),
                "preset '{}' should define all {} widget overrides",
                preset.id,
                expected_widgets.len()
            );
            for widget_id in expected_widgets {
                assert!(widget_ids::is_canonical(widget_id));
                assert!(
                    matches!(palette.widgets.get(widget_id), Some(ColorSpec::Rgb { .. })),
                    "preset '{}' missing widget override '{widget_id}'",
                    preset.id
                );
            }
        }
    }

    #[test]
    fn named_palette_helpers_match_builtin_color_presets() {
        let presets = builtin_color_presets();
        let helpers: [(&str, ThemePalette); 16] = [
            ("kanagawa-wave", palette_kanagawa_wave()),
            ("kanagawa-dragon", palette_kanagawa_dragon()),
            ("kanagawa-lotus", palette_kanagawa_lotus()),
            ("catppuccin-mocha", palette_catppuccin_mocha()),
            ("catppuccin-macchiato", palette_catppuccin_macchiato()),
            ("catppuccin-latte", palette_catppuccin_latte()),
            ("tokyo-night", palette_tokyo_night()),
            ("tokyo-night-storm", palette_tokyo_night_storm()),
            ("gruvbox-dark", palette_gruvbox_dark()),
            ("gruvbox-light", palette_gruvbox_light()),
            ("rose-pine", palette_rose_pine()),
            ("rose-pine-moon", palette_rose_pine_moon()),
            ("nord", palette_nord()),
            ("dracula", palette_dracula()),
            ("everforest-dark", palette_everforest_dark()),
            ("one-dark", palette_one_dark()),
        ];

        assert_eq!(presets.len(), helpers.len());
        for (preset, (expected_id, helper_palette)) in presets.iter().zip(helpers.iter()) {
            assert_eq!(preset.id, *expected_id);
            assert_eq!(
                preset.visual_globals.palette.as_ref(),
                Some(helper_palette),
                "helper palette mismatch for '{}'",
                preset.id
            );
        }
    }

    #[test]
    fn builtin_color_palettes_meet_polarity_wcag_contrast_and_distinctness() {
        let adjacent_pairs = [
            (widget_ids::CWD, widget_ids::MEMORY),
            (widget_ids::GIT_STATUS, widget_ids::GIT_WORKTREE),
            (widget_ids::MODEL, widget_ids::CONTEXT_WINDOW),
            (widget_ids::QUOTA, widget_ids::COST),
        ];

        for preset in builtin_color_presets() {
            let palette = preset
                .visual_globals
                .palette
                .as_ref()
                .expect("palette present");
            let fg = palette.fg.expect("fg present");
            let bg = palette.bg.expect("bg present");
            let surface = palette.surface.expect("surface present");
            let surface_alt = palette.surface_alt.expect("surface_alt present");
            let bg_lum = relative_luminance(bg);
            let surface_lum = relative_luminance(surface);
            let surface_alt_lum = relative_luminance(surface_alt);
            let fg_lum = relative_luminance(fg);

            assert_ne!(
                bg, surface,
                "preset '{}' bg and surface must be distinct",
                preset.id
            );
            assert_ne!(
                bg, surface_alt,
                "preset '{}' bg and surface_alt must be distinct",
                preset.id
            );
            assert_ne!(
                surface, surface_alt,
                "preset '{}' surface and surface_alt must be distinct",
                preset.id
            );

            if preset.tags.iter().any(|t| t == "light") {
                assert!(
                    bg_lum > 0.65,
                    "light preset '{}' bg luminance {bg_lum:.4} must be > 0.65",
                    preset.id
                );
                assert!(
                    bg_lum > surface_lum && surface_lum > surface_alt_lum,
                    "light preset '{}' must satisfy lum(bg) > lum(surface) > lum(surface_alt) ({bg_lum:.4}, {surface_lum:.4}, {surface_alt_lum:.4})",
                    preset.id
                );
                assert!(
                    fg_lum < surface_alt_lum,
                    "light preset '{}' fg must be darker than surface_alt",
                    preset.id
                );
            } else {
                assert!(
                    bg_lum < 0.15,
                    "dark preset '{}' bg luminance {bg_lum:.4} must be < 0.15",
                    preset.id
                );
                assert!(
                    bg_lum < surface_lum && surface_lum < surface_alt_lum,
                    "dark preset '{}' must satisfy lum(bg) < lum(surface) < lum(surface_alt) ({bg_lum:.4}, {surface_lum:.4}, {surface_alt_lum:.4})",
                    preset.id
                );
                assert!(
                    fg_lum > surface_alt_lum,
                    "dark preset '{}' fg must be lighter than surface_alt",
                    preset.id
                );
            }

            for (bg_name, bg_color) in [
                ("bg", bg),
                ("surface", surface),
                ("surface_alt", surface_alt),
            ] {
                let fg_contrast = contrast_ratio(fg, bg_color);
                assert!(
                    fg_contrast >= 4.5,
                    "preset '{}' fg/{bg_name} contrast {fg_contrast:.2} must be >= 4.5",
                    preset.id
                );

                for (name, token) in [
                    ("info", palette.info.expect("info")),
                    ("success", palette.success.expect("success")),
                    ("warning", palette.warning.expect("warning")),
                    ("critical", palette.critical.expect("critical")),
                ] {
                    let ratio = contrast_ratio(token, bg_color);
                    assert!(
                        ratio >= 3.0,
                        "preset '{}' severity '{name}'/{bg_name} contrast {ratio:.2} must be >= 3.0",
                        preset.id
                    );
                }

                for (widget_id, color) in &palette.widgets {
                    let ratio = contrast_ratio(*color, bg_color);
                    assert!(
                        ratio >= 3.0,
                        "preset '{}' widget '{widget_id}'/{bg_name} contrast {ratio:.2} must be >= 3.0",
                        preset.id
                    );
                }
            }

            for (left, right) in adjacent_pairs {
                assert_ne!(
                    palette.widgets.get(left),
                    palette.widgets.get(right),
                    "preset '{}' adjacent widgets '{left}' and '{right}' must have distinct colors",
                    preset.id
                );
            }
        }
    }
}
