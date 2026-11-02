use std::io::{self, IsTerminal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorCapability {
    TrueColor,
    Ansi256,
    Basic,
}

#[derive(Clone, Copy, Debug)]
pub struct TerminalCapabilities {
    pub color: ColorCapability,
    pub mouse: bool,
}

pub fn detect() -> TerminalCapabilities {
    let color = detect_color();
    let mouse = io::stdout().is_terminal();
    TerminalCapabilities { color, mouse }
}

fn detect_color() -> ColorCapability {
    if std::env::var("COLORTERM").as_deref() == Ok("truecolor")
        || std::env::var("TERM")
            .map(|t| t.contains("truecolor"))
            .unwrap_or(false)
    {
        return ColorCapability::TrueColor;
    }
    if std::env::var("TERM")
        .map(|t| t.contains("256color"))
        .unwrap_or(false)
    {
        return ColorCapability::Ansi256;
    }
    ColorCapability::Basic
}
