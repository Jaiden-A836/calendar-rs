use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::theme::Palette;
use crate::ui::layout::calendar_color;

pub fn draw(frame: &mut Frame, app: &App, palette: &Palette, area: Rect) {
    let days = app.week_days();
    let cap = app.color_capability();
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Ratio(1, 7); 7])
        .split(area);

    for (i, day) in days.iter().enumerate() {
        let is_focus = *day == app.focus_date;
        let title = day.format("%a %d").to_string();
        let events: Vec<Line> = app
            .store
            .events_on(*day)
            .into_iter()
            .take(8)
            .map(|e| {
                let color = calendar_color(app.store.event_color(e.calendar_id), cap);
                Line::from(Span::styled(e.title.as_str(), Style::default().fg(color)))
            })
            .collect();
        let mut block = Block::default()
            .title(title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if is_focus {
                palette.accent
            } else {
                palette.surface
            }))
            .style(Style::default().bg(palette.bg));
        if is_focus {
            block = block.title_style(
                Style::default()
                    .fg(palette.accent)
                    .add_modifier(Modifier::BOLD),
            );
        }
        frame.render_widget(Paragraph::new(events).block(block), columns[i]);
    }
}
