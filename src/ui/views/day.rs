use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::theme::Palette;
use crate::ui::layout::calendar_color;

pub fn draw(frame: &mut Frame, app: &App, palette: &Palette, area: Rect) {
    let cap = app.color_capability();
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(8), Constraint::Min(0)])
        .split(area);

    let hours: Vec<Line> = (0..24)
        .map(|h| Line::from(format!("{:02}:00", h)))
        .collect();
    frame.render_widget(
        Paragraph::new(hours).style(Style::default().fg(palette.muted)),
        chunks[0],
    );

    let events: Vec<Line> = app
        .store
        .events_on(app.focus_date)
        .into_iter()
        .map(|e| {
            let color = calendar_color(app.store.event_color(e.calendar_id), cap);
            Line::from(Span::styled(e.title.clone(), Style::default().fg(color)))
        })
        .collect();

    frame.render_widget(
        Paragraph::new(events).block(
            Block::default()
                .title(app.focus_date.format("%A").to_string())
                .borders(Borders::ALL)
                .border_style(Style::default().fg(palette.accent))
                .style(Style::default().bg(palette.bg)),
        ),
        chunks[1],
    );
}
