//! Industrial Forge palette for Ratatui (colors from `forge-ui`).

use forge_ui::rgb;
use ratatui::style::Color;

pub const GRAPHITE: Color = Color::Rgb(rgb::GRAPHITE.0, rgb::GRAPHITE.1, rgb::GRAPHITE.2);
pub const SLATE: Color = Color::Rgb(rgb::SLATE.0, rgb::SLATE.1, rgb::SLATE.2);
pub const BURNT_ORANGE: Color = Color::Rgb(
    rgb::BURNT_ORANGE.0,
    rgb::BURNT_ORANGE.1,
    rgb::BURNT_ORANGE.2,
);
pub const RUST_RED: Color = Color::Rgb(rgb::RUST_RED.0, rgb::RUST_RED.1, rgb::RUST_RED.2);
pub const STEEL: Color = Color::Rgb(rgb::STEEL.0, rgb::STEEL.1, rgb::STEEL.2);
pub const WARM_LIGHT: Color = Color::Rgb(rgb::WARM_LIGHT.0, rgb::WARM_LIGHT.1, rgb::WARM_LIGHT.2);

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
