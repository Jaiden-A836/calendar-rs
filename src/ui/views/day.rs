use chrono::Local;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use super::{time_label, truncate};
use crate::app::{App, Hit};
use crate::model::Event;
use crate::theme::Palette;
use crate::ui::layout::calendar_color;

/// The selected day as a list: time on the left, then the event with its place and notes.
pub fn draw(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    frame.render_widget(
        Block::new().style(Style::default().bg(palette.surface)),
        area,
    );
    let day = app.focus_date;
    let events: Vec<Event> = app.store.events_on(day).into_iter().cloned().collect();
    let heading = if day == Local::now().date_naive() {
        format!(" {} \u{b7} today", day.format("%A, %B %-d"))
    } else {
        format!(" {}", day.format("%A, %B %-d"))
    };
    frame.render_widget(
        Paragraph::new(heading).style(
            Style::default()
                .fg(palette.accent)
                .bg(palette.surface)
                .add_modifier(Modifier::BOLD),
        ),
        Rect { height: 1, ..area },
    );
    if events.is_empty() {
        frame.render_widget(
            Paragraph::new(" No events. Click New, or press Ctrl+N.")
                .style(Style::default().fg(palette.muted).bg(palette.surface)),
            Rect::new(area.x, area.y + 2, area.width, 1),
        );
        return;
    }
    let mut y = area.y + 2;
    for event in &events {
        if y + 2 > area.bottom() {
            break;
        }
        let color = calendar_color(
            app.store.event_color(event.calendar_id),
            app.color_capability(),
        );
        let selected = app.selected_event == Some(event.id);
        let bg = if selected {
            forge_ui::theme::surface_raised()
        } else {
            palette.surface
        };
        let rect = Rect::new(area.x, y, area.width, 2);
        frame.render_widget(Block::new().style(Style::default().bg(bg)), rect);
        app.hits.push(rect, Hit::Event(event.id, day));
        let mut details = Vec::new();
        if let Some(place) = event.location.as_deref().filter(|s| !s.is_empty()) {
            details.push(place.to_string());
        }
        if let Some(note) = event.description.as_deref().filter(|s| !s.is_empty()) {
            details.push(note.to_string());
        }
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(vec![
                    Span::styled("\u{258c} ", Style::default().fg(color).bg(bg)),
                    Span::styled(
                        format!("{:<12}", time_label(event)),
                        Style::default().fg(palette.muted).bg(bg),
                    ),
                    Span::styled(
                        truncate(&event.title, area.width.saturating_sub(16) as usize),
                        Style::default()
                            .fg(palette.text)
                            .bg(bg)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(Span::styled(
                    format!(
                        "  {}",
                        truncate(
                            &details.join(" \u{b7} "),
                            area.width.saturating_sub(16) as usize
                        )
                    ),
                    Style::default().fg(palette.muted).bg(bg),
                )),
            ]),
            rect,
        );
        y += 3;
    }
}
