use chrono::{Datelike, Local, NaiveDate};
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

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

pub fn draw(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    if area.width < 21 || area.height < 8 {
        return;
    }
    let [header, grid] = Layout::vertical([Constraint::Length(1), Constraint::Min(6)]).areas(area);
    let cell_w = grid.width / 7;
    let extra = grid.width - cell_w * 7;
    let rows = 6u16;
    let cell_h = (grid.height / rows).max(2);
    let x_of = |col: u16| grid.x + col * cell_w + col.min(extra);
    let width_of = |col: u16| cell_w + u16::from(col < extra);
    for (col, name) in WEEKDAYS.iter().enumerate() {
        let col = col as u16;
        frame.render_widget(
            Paragraph::new(format!(" {name}")).style(
                Style::default()
                    .fg(palette.muted)
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(x_of(col), header.y, width_of(col), 1),
        );
    }
    let today = Local::now().date_naive();
    let focus = app.focus_date;
    let cells = app.month_cells();
    for (index, day) in cells.iter().enumerate() {
        let col = (index % 7) as u16;
        let row = (index / 7) as u16;
        let y = grid.y + row * cell_h;
        if y + cell_h > grid.bottom() + 1 {
            break;
        }
        // A one-cell gap on the right and bottom shows the page between cells.
        let rect = Rect::new(
            x_of(col),
            y,
            width_of(col).saturating_sub(1),
            cell_h
                .saturating_sub(1)
                .max(1)
                .min(grid.bottom().saturating_sub(y)),
        );
        draw_day(frame, app, palette, *day, rect, today, focus);
    }
}

fn draw_day(
    frame: &mut Frame,
    app: &mut App,
    palette: &Palette,
    day: NaiveDate,
    rect: Rect,
    today: NaiveDate,
    focus: NaiveDate,
) {
    let in_month = day.month() == focus.month();
    let selected = day == focus;
    let bg = if selected {
        surface_raised()
    } else if in_month {
        palette.surface
    } else {
        palette.bg
    };
    frame.render_widget(Block::new().style(Style::default().bg(bg)), rect);
    app.hits.push(rect, Hit::Day(day));
    let number_style = if day == today {
        Style::default()
            .fg(palette.bg)
            .bg(palette.accent)
            .add_modifier(Modifier::BOLD)
    } else if selected {
        Style::default()
            .fg(palette.accent)
            .bg(bg)
            .add_modifier(Modifier::BOLD)
    } else if in_month {
        Style::default().fg(palette.text).bg(bg)
    } else {
        Style::default().fg(palette.muted).bg(bg)
    };
    let events: Vec<Event> = app.store.events_on(day).into_iter().cloned().collect();
    let count = if events.is_empty() {
        String::new()
    } else {
        format!(" {}", events.len())
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!(" {} ", day.day()), number_style),
            Span::styled(count, Style::default().fg(palette.muted).bg(bg)),
        ])),
        Rect { height: 1, ..rect },
    );
    let room = rect.height.saturating_sub(1) as usize;
    let shown = if events.len() > room && room > 0 {
        room - 1
    } else {
        events.len().min(room)
    };
    for (i, event) in events.iter().take(shown).enumerate() {
        let line = Rect::new(rect.x, rect.y + 1 + i as u16, rect.width, 1);
        event_line(frame, app, palette, event, day, line, false);
    }
    if events.len() > shown && room > 0 {
        let more = Rect::new(rect.x, rect.y + 1 + shown as u16, rect.width, 1);
        frame.render_widget(
            Paragraph::new(format!(" +{} more", events.len() - shown))
                .style(Style::default().fg(palette.muted).bg(bg)),
            more,
        );
    }
}
