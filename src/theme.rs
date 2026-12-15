//! Colours for the toolbar, pop-ups and windows, in a dark and a light flavour.

use crate::gfx::{hex, Rgb};

#[derive(Clone, Copy)]
pub struct Theme {
    /// Floating panels (toolbar, picker, toast).
    pub panel: Rgb,
    pub panel_alpha: f32,
    pub border: Rgb,
    pub border_alpha: f32,
    pub text: Rgb,
    pub mute: Rgb,
    pub hover: Rgb,
    pub hover_alpha: f32,
    pub sep: Rgb,
    pub sep_alpha: f32,
    pub accent: Rgb,
    pub danger: Rgb,
    /// Window background (settings) and its sidebar.
    pub window: Rgb,
    pub sidebar: Rgb,
    pub field: Rgb,
    pub field_border: Rgb,
    pub toggle_off: Rgb,
}

pub const DARK: Theme = Theme {
    panel: hex_c(0x181B24),
    panel_alpha: 0.97,
    border: hex_c(0xFFFFFF),
    border_alpha: 0.12,
    text: hex_c(0xE7EBF3),
    mute: hex_c(0x8B95A8),
    hover: hex_c(0xFFFFFF),
    hover_alpha: 0.10,
    sep: hex_c(0xFFFFFF),
    sep_alpha: 0.14,
    accent: hex_c(0x4F7CFF),
    danger: hex_c(0xEF5350),
    window: hex_c(0x1B1F29),
    sidebar: hex_c(0x161A23),
    field: hex_c(0x0F1218),
    field_border: hex_c(0x333B4D),
    toggle_off: hex_c(0x3A4152),
};

pub const LIGHT: Theme = Theme {
    panel: hex_c(0xFBFBFD),
    panel_alpha: 0.98,
    border: hex_c(0x000000),
    border_alpha: 0.12,
    text: hex_c(0x1C1F26),
    mute: hex_c(0x6B7385),
    hover: hex_c(0x000000),
    hover_alpha: 0.07,
    sep: hex_c(0x000000),
    sep_alpha: 0.12,
    accent: hex_c(0x3D6BFF),
    danger: hex_c(0xD93A37),
    window: hex_c(0xF4F5F8),
    sidebar: hex_c(0xE9EBF0),
    field: hex_c(0xFFFFFF),
    field_border: hex_c(0xC9CEDA),
    toggle_off: hex_c(0xC3C8D3),
};

const fn hex_c(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// The six fixed annotation colours, in toolbar order (keys 1 to 6).
pub const PRESETS: [(Rgb, &str); 6] = [
    ([0xFF, 0x3B, 0x47], "Red"),
    ([0xFF, 0x9F, 0x1A], "Orange"),
    ([0x2F, 0xBF, 0x71], "Green"),
    ([0x4F, 0x7C, 0xFF], "Blue"),
    ([0xFF, 0xFF, 0xFF], "White"),
    ([0x11, 0x11, 0x11], "Black"),
];

pub fn default_custom() -> Rgb {
    hex(0xA855F7)
}
