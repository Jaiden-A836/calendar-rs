use ratatui::style::Color;

use crate::model::CalendarColor;
use crate::terminal::capabilities::ColorCapability;
use crate::theme::Palette;

pub fn calendar_color(color: CalendarColor, cap: ColorCapability) -> Color {
    if cap == ColorCapability::TrueColor {
        Color::Rgb(color.r, color.g, color.b)
    } else {
        Palette::for_capability(cap).accent
    }
}
