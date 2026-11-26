use chrono::Datelike;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratatui::Frame;

use super::{event_line, time_label, truncate};
use crate::app::App;
use crate::model::Event;
use crate::theme::Palette;

/// The selected day beside the month grid: its events and the selected event's details.
pub fn draw(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    let day = app.focus_date;
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(palette.surface))
        .style(Style::default().bg(palette.bg))
        .title(Span::styled(
            format!(" {} {} ", day.format("%a"), day.format("%b %-d")),
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let events: Vec<Event> = app.store.events_on(day).into_iter().cloned().collect();
    if events.is_empty() {
        frame.render_widget(
            Paragraph::new("No events this day.").style(Style::default().fg(palette.muted)),
            inner,
        );
        return;
    }
    let mut y = inner.y;
    for event in &events {
        if y >= inner.bottom() {
            break;
        }
        let line = Rect::new(inner.x, y, inner.width, 1);
        event_line(frame, app, palette, event, day, line, true);
        y += 1;
    }
    let Some(selected) = events.iter().find(|e| app.selected_event == Some(e.id)) else {
        return;
    };
    y += 1;
    let mut lines = vec![
        Line::from(Span::styled(
            truncate(&selected.title, inner.width as usize),
            Style::default()
                .fg(palette.text)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            time_label(selected),
            Style::default().fg(palette.muted),
        )),
    ];
    if let Some(place) = selected.location.as_deref().filter(|s| !s.is_empty()) {
        lines.push(Line::from(Span::styled(
            format!("at {place}"),
            Style::default().fg(palette.text),
        )));
    }
    if let Some(note) = selected.description.as_deref().filter(|s| !s.is_empty()) {
        lines.push(Line::from(Span::styled(
            truncate(note, inner.width as usize),
            Style::default().fg(palette.muted),
        )));
    }
    if y < inner.bottom() {
        frame.render_widget(
            Paragraph::new(lines),
            Rect::new(inner.x, y, inner.width, inner.bottom() - y),
        );
    }
    let _ = day.month();
}
