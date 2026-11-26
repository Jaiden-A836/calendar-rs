use chrono::{Datelike, Local};
use forge_ui::theme::surface_raised;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use super::event_line;
use crate::app::{App, Hit};
use crate::model::Event;
use crate::theme::Palette;

pub fn draw(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    let days = app.week_days();
    let today = Local::now().date_naive();
    let columns = Layout::horizontal([Constraint::Ratio(1, 7); 7]).split(area);
    for (index, day) in days.iter().enumerate() {
        let rect = Rect {
            width: columns[index].width.saturating_sub(1).max(1),
            ..columns[index]
        };
        let selected = *day == app.focus_date;
        let bg = if selected {
            surface_raised()
        } else {
            palette.surface
        };
        frame.render_widget(Block::new().style(Style::default().bg(bg)), rect);
        app.hits.push(rect, Hit::Day(*day));
        let head_style = if *day == today {
            Style::default()
                .fg(palette.bg)
                .bg(palette.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(if selected {
                    palette.accent
                } else {
                    palette.text
                })
                .bg(bg)
                .add_modifier(Modifier::BOLD)
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![Span::styled(
                format!(" {} {} ", day.format("%a"), day.day()),
                head_style,
            )])),
            Rect { height: 1, ..rect },
        );
        let events: Vec<Event> = app.store.events_on(*day).into_iter().cloned().collect();
        if events.is_empty() {
            frame.render_widget(
                Paragraph::new(" nothing").style(Style::default().fg(palette.muted).bg(bg)),
                Rect::new(rect.x, rect.y + 2, rect.width, 1),
            );
        }
        let room = rect.height.saturating_sub(2) as usize;
        for (i, event) in events.iter().take(room).enumerate() {
            let line = Rect::new(rect.x, rect.y + 2 + i as u16, rect.width, 1);
            event_line(frame, app, palette, event, *day, line, true);
        }
    }
}
