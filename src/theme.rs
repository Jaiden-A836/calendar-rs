//! Industrial Forge palette for Ratatui.

use ratatui::style::Color;

pub const GRAPHITE: Color = Color::Rgb(0x17, 0x1B, 0x21);
pub const SLATE: Color = Color::Rgb(0x34, 0x3B, 0x46);
pub const BURNT_ORANGE: Color = Color::Rgb(0xD9, 0x78, 0x39);
pub const RUST_RED: Color = Color::Rgb(0xA9, 0x4E, 0x3B);
pub const STEEL: Color = Color::Rgb(0x8F, 0x9C, 0xAC);
pub const WARM_LIGHT: Color = Color::Rgb(0xE5, 0xE8, 0xEE);

/// Fallback ANSI colors when truecolor is unavailable.
pub mod ansi {
    use ratatui::style::Color;

    pub const GRAPHITE: Color = Color::Black;
    pub const SLATE: Color = Color::DarkGray;
    pub const BURNT_ORANGE: Color = Color::Indexed(208);
    pub const RUST_RED: Color = Color::Indexed(167);
    pub const STEEL: Color = Color::Gray;
    pub const WARM_LIGHT: Color = Color::White;
}

use crate::terminal::capabilities::ColorCapability;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color,
    pub surface: Color,
    pub accent: Color,
    pub danger: Color,
    pub muted: Color,
    pub text: Color,
}

impl Palette {
    pub fn for_capability(cap: ColorCapability) -> Self {
        match cap {
            ColorCapability::TrueColor => Self {
                bg: GRAPHITE,
                surface: SLATE,
                accent: BURNT_ORANGE,
                danger: RUST_RED,
                muted: STEEL,
                text: WARM_LIGHT,
            },
            ColorCapability::Ansi256 | ColorCapability::Basic => Self {
                bg: ansi::GRAPHITE,
                surface: ansi::SLATE,
                accent: ansi::BURNT_ORANGE,
                danger: ansi::RUST_RED,
                muted: ansi::STEEL,
                text: ansi::WARM_LIGHT,
            },
        }
    }
}
