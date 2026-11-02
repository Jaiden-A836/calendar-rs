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

pub fn draw(frame: &mut Frame, app: &mut App, palette: &Palette) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(area);

    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            app.title(),
            Style::default()
                .fg(palette.text)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(view_label(app.view), Style::default().fg(palette.muted)),
        Span::raw("  "),
        Span::styled(
            connection_label(&app.provider_state),
            Style::default().fg(palette.accent),
        ),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(palette.surface))
            .style(Style::default().bg(palette.bg)),
    );
    frame.render_widget(header, chunks[0]);

    match app.screen {
        Screen::Calendar => draw_calendar(frame, app, palette, chunks[1]),
        Screen::EventEditor => draw_editor(frame, app, palette, chunks[1]),
        Screen::Search => draw_search(frame, app, palette, chunks[1]),
        Screen::Status => draw_status(frame, app, palette, chunks[1]),
    }

    let footer = Paragraph::new(app.status_message.clone())
        .style(Style::default().fg(palette.muted).bg(palette.bg));
    frame.render_widget(footer, chunks[2]);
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
            "Date",
            &date_label,
            d.field,
            crate::app::EditorField::Date,
            palette,
        )),
        Line::from(field_line(
            "Recurrence",
            &d.recurrence,
            d.field,
            crate::app::EditorField::Recurrence,
            palette,
        )),
        Line::from(Span::styled(
            "Enter save · Esc cancel · Tab next field",
            Style::default().fg(palette.muted),
        )),
    ];
    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn draw_search(frame: &mut Frame, app: &App, palette: &Palette, area: Rect) {
    frame.render_widget(Clear, area);
    let results: Vec<Line> = app
        .store
        .search(&app.search_query)
        .into_iter()
        .take(12)
        .map(|e| Line::from(e.title.clone()))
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

fn view_label(view: ViewMode) -> &'static str {
    match view {
        ViewMode::Month => "[Month m]",
        ViewMode::Week => "[Week w]",
        ViewMode::Day => "[Day d]",
    }
}

fn connection_label(state: &crate::providers::ConnectionState) -> String {
    use crate::providers::ConnectionState;
    match state {
        ConnectionState::Disconnected => "Local".into(),
        ConnectionState::Connecting => "Syncing…".into(),
        ConnectionState::Connected => "Connected".into(),
        ConnectionState::Error(e) => format!("Error: {e}"),
    }
}
