pub mod layout;
pub mod views;

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::{App, Screen};
use crate::model::ViewMode;
use crate::theme::Palette;
use crate::ui::layout::calendar_color;

pub fn draw(frame: &mut Frame, app: &mut App, palette: &Palette) {
    let area = frame.area();
    let alert_h = if app.active_alert.is_some() { 3 } else { 0 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(alert_h),
            Constraint::Length(2),
        ])
        .split(area);

    let header = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.surface))
        .style(Style::default().bg(palette.bg));
    let inner = header.inner(chunks[0]);
    frame.render_widget(header, chunks[0]);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Min(4),
            Constraint::Length(7),
            Constraint::Length(6),
            Constraint::Length(5),
        ])
        .split(inner);
    app.toolbar_mut()
        .assign(cols[0], cols[1], cols[2], cols[4], cols[5], cols[6]);

    let buttons = [
        (cols[0], "◀", palette.muted, false),
        (cols[1], "▶", palette.muted, false),
        (cols[2], "today", palette.muted, false),
        (
            cols[4],
            "month",
            palette.accent,
            app.view == ViewMode::Month,
        ),
        (cols[5], "week", palette.accent, app.view == ViewMode::Week),
        (cols[6], "day", palette.accent, app.view == ViewMode::Day),
    ];
    for (rect, label, color, active) in buttons {
        let style = if active {
            Style::default().fg(color).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(color)
        };
        frame.render_widget(Paragraph::new(label).style(style), rect);
    }
    frame.render_widget(
        Paragraph::new(app.title()).style(
            Style::default()
                .fg(palette.text)
                .add_modifier(Modifier::BOLD),
        ),
        cols[3],
    );

    match app.screen {
        Screen::Calendar => draw_calendar(frame, app, palette, chunks[1]),
        Screen::EventEditor => draw_editor(frame, app, palette, chunks[1]),
        Screen::Search => draw_search(frame, app, palette, chunks[1]),
        Screen::Status => draw_status(frame, app, palette, chunks[1]),
    }

    if let Some(alert) = &app.active_alert {
        let block = Block::default()
            .title(" Reminder ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(palette.danger))
            .style(Style::default().bg(palette.bg));
        let text = vec![
            Line::from(Span::styled(
                &alert.title,
                Style::default()
                    .fg(palette.text)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                &alert.detail,
                Style::default().fg(palette.muted),
            )),
            Line::from(Span::styled(
                "Enter / Esc dismiss",
                Style::default().fg(palette.muted),
            )),
        ];
        frame.render_widget(Paragraph::new(text).block(block), chunks[2]);
    }

    let footer = Paragraph::new(app.status_message.clone())
        .style(Style::default().fg(palette.muted).bg(palette.bg))
        .block(
            Block::default()
                .borders(Borders::TOP)
                .border_style(Style::default().fg(palette.surface)),
        );
    frame.render_widget(footer, chunks[3]);
}

fn draw_calendar(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    match app.view {
        ViewMode::Month => views::month::draw(frame, app, palette, area),
        ViewMode::Week => views::week::draw(frame, app, palette, area),
        ViewMode::Day => views::day::draw(frame, app, palette, area),
    }
}

fn draw_editor(frame: &mut Frame, app: &App, palette: &Palette, area: Rect) {
    frame.render_widget(Clear, area);
    let block = Block::default()
        .title(" Event ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.accent))
        .style(Style::default().bg(palette.bg).fg(palette.text));

    let d = &app.draft;
    let date_label = d.date.format("%Y-%m-%d").to_string();
    let start_label = d.start_time.format("%H:%M").to_string();
    let end_label = d.end_time.format("%H:%M").to_string();
    let all_day = if d.all_day { "yes" } else { "no" };
    let reminder_label = d
        .reminder_minutes
        .map(|m| format!("{m} min"))
        .unwrap_or_else(|| "none".into());

    let text = vec![
        Line::from(field_line(
            "Title",
            &d.title,
            d.field,
            crate::app::EditorField::Title,
            palette,
        )),
        Line::from(field_line(
            "Description",
            &d.description,
            d.field,
            crate::app::EditorField::Description,
            palette,
        )),
        Line::from(field_line(
            "Location",
            &d.location,
            d.field,
            crate::app::EditorField::Location,
            palette,
        )),
        Line::from(field_line(
            "Date (YYYYMMDD)",
            &date_label,
            d.field,
            crate::app::EditorField::Date,
            palette,
        )),
        Line::from(field_line(
            "Start (HHMM)",
            &start_label,
            d.field,
            crate::app::EditorField::Start,
            palette,
        )),
        Line::from(field_line(
            "End (HHMM)",
            &end_label,
            d.field,
            crate::app::EditorField::End,
            palette,
        )),
        Line::from(field_line(
            "All-day (a)",
            all_day,
            d.field,
            crate::app::EditorField::Title,
            palette,
        )),
        Line::from(field_line(
            "Recurrence",
            &d.recurrence,
            d.field,
            crate::app::EditorField::Recurrence,
            palette,
        )),
        Line::from(field_line(
            "Reminder (min)",
            &reminder_label,
            d.field,
            crate::app::EditorField::Reminder,
            palette,
        )),
        Line::from(Span::styled(
            "Enter save · Esc cancel · Tab fields · a toggle all-day",
            Style::default().fg(palette.muted),
        )),
    ];
    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn draw_search(frame: &mut Frame, app: &App, palette: &Palette, area: Rect) {
    frame.render_widget(Clear, area);
    let cap = app.color_capability();
    let results: Vec<Line> = app
        .store
        .search(&app.search_query)
        .into_iter()
        .take(12)
        .map(|e| {
            let color = calendar_color(app.store.event_color(e.calendar_id), cap);
            Line::from(Span::styled(e.title.as_str(), Style::default().fg(color)))
        })
        .collect();
    let mut lines = vec![Line::from(vec![
        Span::styled("Search: ", Style::default().fg(palette.accent)),
        Span::raw(app.search_query.clone()),
    ])];
    lines.extend(results);
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default()
                .title(" Search ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(palette.accent)),
        ),
        area,
    );
}

fn draw_status(frame: &mut Frame, app: &App, palette: &Palette, area: Rect) {
    frame.render_widget(
        Paragraph::new(app.status_message.clone()).block(
            Block::default()
                .title(" Help ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(palette.muted)),
        ),
        area,
    );
}

fn field_line<'a>(
    label: &'a str,
    value: &'a str,
    active: crate::app::EditorField,
    field: crate::app::EditorField,
    palette: &Palette,
) -> Vec<Span<'a>> {
    let active_style = Style::default()
        .fg(palette.accent)
        .add_modifier(Modifier::BOLD);
    let style = if active == field {
        active_style
    } else {
        Style::default().fg(palette.text)
    };
    vec![
        Span::styled(format!("{label}: "), Style::default().fg(palette.muted)),
        Span::styled(value, style),
    ]
}
