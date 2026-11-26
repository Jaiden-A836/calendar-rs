use std::io::{self, stdout, Stdout};
use std::time::Duration;

use crossterm::cursor::{Hide, Show};
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event as CrosstermEvent, KeyEventKind,
    MouseEventKind,
};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::ExecutableCommand;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::error::{Error, Result};
use crate::theme::Palette;

pub mod capabilities;
pub mod input;

pub struct TerminalSession {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    pub caps: capabilities::TerminalCapabilities,
    pub palette: Palette,
}

impl TerminalSession {
    pub fn enter() -> Result<Self> {
        enable_raw_mode().map_err(|e| Error::Terminal(e.to_string()))?;
        stdout()
            .execute(EnterAlternateScreen)
            .and_then(|o| o.execute(Hide))
            .map_err(|e| Error::Terminal(e.to_string()))?;
        let mouse = stdout().execute(EnableMouseCapture).is_ok();

        let mut caps = capabilities::detect();
        caps.mouse = mouse && caps.mouse;
        let palette = Palette::for_capability(caps.color);
        let backend = CrosstermBackend::new(stdout());
        let terminal = Terminal::new(backend).map_err(|e| Error::Terminal(e.to_string()))?;

        Ok(Self {
            terminal,
            caps,
            palette,
        })
    }

    pub fn draw<F>(&mut self, f: F) -> Result<()>
    where
        F: FnOnce(&mut ratatui::Frame),
    {
        self.terminal
            .draw(f)
            .map(|_| ())
            .map_err(|e| Error::Terminal(e.to_string()))
    }

    pub fn poll_event(&self, timeout: Duration) -> Result<Option<input::InputEvent>> {
        if !event::poll(timeout).map_err(|e| Error::Terminal(e.to_string()))? {
            return Ok(None);
        }
        let ev = event::read().map_err(|e| Error::Terminal(e.to_string()))?;
        Ok(Some(normalize_event(ev)))
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = stdout()
            .execute(DisableMouseCapture)
            .and_then(|o| o.execute(Show))
            .and_then(|o| o.execute(LeaveAlternateScreen));
    }
}

fn normalize_event(ev: CrosstermEvent) -> input::InputEvent {
    use crossterm::event::{MouseButton, MouseEvent};

    match ev {
        CrosstermEvent::Key(key) => {
            if key.kind != KeyEventKind::Press {
                return input::InputEvent::None;
            }
            input::InputEvent::Key(input::KeyAction::from_crossterm(key))
        }
        CrosstermEvent::Mouse(MouseEvent {
            kind, column, row, ..
        }) => match kind {
            MouseEventKind::Down(MouseButton::Left) => {
                input::InputEvent::MouseClick { x: column, y: row }
            }
            MouseEventKind::ScrollUp => input::InputEvent::Scroll { lines: -1 },
            MouseEventKind::ScrollDown => input::InputEvent::Scroll { lines: 1 },
            _ => input::InputEvent::None,
        },
        CrosstermEvent::Resize(w, h) => input::InputEvent::Resize {
            width: w,
            height: h,
        },
        _ => input::InputEvent::None,
    }
}

impl input::KeyAction {
    pub fn from_crossterm(key: crossterm::event::KeyEvent) -> Self {
        use crossterm::event::{KeyCode, KeyModifiers};
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);

        match key.code {
            KeyCode::Char('q') if ctrl => Self::Quit,
            KeyCode::Esc => Self::Cancel,
            KeyCode::Char('n') if ctrl => Self::NewEvent,
            KeyCode::Char('f') if ctrl => Self::Search,
            KeyCode::Char('s') if ctrl => Self::Save,
            KeyCode::Char('e') if ctrl => Self::EditEvent,
            KeyCode::Delete | KeyCode::Backspace if shift => Self::DeleteEvent,
            KeyCode::F(1) => Self::Help,
            KeyCode::Char('y') if ctrl => Self::Sync,
            KeyCode::Char('t') => Self::Today,
            KeyCode::Left if ctrl => Self::MoveEventLeft,
            KeyCode::Right if ctrl => Self::MoveEventRight,
            KeyCode::Char('m') => Self::ViewMonth,
            KeyCode::Char('w') => Self::ViewWeek,
            KeyCode::Char('d') => Self::ViewDay,
            KeyCode::Left => Self::Prev,
            KeyCode::Right => Self::Next,
            KeyCode::PageUp => Self::PrevPeriod,
            KeyCode::PageDown => Self::NextPeriod,
            KeyCode::Backspace | KeyCode::Delete => Self::Backspace,
            KeyCode::Up => Self::Up,
            KeyCode::Down => Self::Down,
            KeyCode::Enter => Self::Confirm,
            KeyCode::Tab => Self::NextField,
            KeyCode::BackTab => Self::PrevField,
            KeyCode::Char(c) => Self::Char(c),
            _ => Self::None,
        }
    }
}

pub fn restore_tty() -> io::Result<()> {
    disable_raw_mode()?;
    stdout()
        .execute(DisableMouseCapture)?
        .execute(Show)?
        .execute(LeaveAlternateScreen)?;
    Ok(())
}
