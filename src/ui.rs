pub mod layout;
pub mod views;

use forge_ui::kit::{bar_note, tab_bar, Button};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::{App, EditorField, Hit, Screen};
use crate::model::ViewMode;
use crate::theme::Palette;
use crate::ui::layout::calendar_color;

/// The agenda beside the month grid needs this much width.
const AGENDA_MIN_AREA: u16 = 96;
const AGENDA_WIDTH: u16 = 34;

pub fn draw(frame: &mut Frame, app: &mut App, palette: &Palette) {
    app.hits.clear();
    let area = frame.area();
    frame.render_widget(
        Block::new().style(Style::default().bg(palette.bg).fg(palette.text)),
        area,
    );
    let alert_h = if app.active_alert.is_some() { 4 } else { 0 };
    let [top, tools, body, alert, status] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(alert_h),
        Constraint::Length(1),
    ])
    .areas(area);
    draw_top(frame, app, top);
    draw_toolbar(frame, app, tools);
    draw_body(frame, app, palette, body);
    if app.active_alert.is_some() {
        draw_alert(frame, app, palette, alert);
    }
    draw_status(frame, app, status);
    // A dialog takes every press, so the page underneath stops reacting.
    if app.screen != Screen::Calendar || app.confirm_delete.is_some() {
        app.hits.clear();
    }
    match app.screen {
        Screen::EventEditor => draw_editor(frame, app, palette, area),
        Screen::Search => draw_search(frame, app, palette, area),
        Screen::Status => draw_help(frame, app, palette, area),
        Screen::Calendar => {}
    }
    if app.confirm_delete.is_some() {
        draw_confirm(frame, app, palette, area);
    }
}

fn draw_top(frame: &mut Frame, app: &mut App, area: Rect) {
    let tabs: Vec<(String, bool, Hit)> = [
        ("Month", ViewMode::Month),
        ("Week", ViewMode::Week),
        ("Day", ViewMode::Day),
    ]
    .into_iter()
    .map(|(name, mode)| (name.to_string(), app.view == mode, Hit::View(mode)))
    .collect();
    let end = tab_bar(frame, &mut app.hits, area, "Calendar", &tabs);
    let title = format!("  {}", app.title());
    let title_width = title.chars().count() as u16;
    if area.right() > end + title_width {
        frame.render_widget(
            Paragraph::new(title).style(
                Style::default()
                    .fg(forge_ui::theme::text_primary())
                    .bg(forge_ui::theme::surface())
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(end, area.y, title_width, 1),
        );
    }
    let note = if app.dirty { "unsaved " } else { "" };
    bar_note(frame, area, end + title_width, note);
}

fn draw_toolbar(frame: &mut Frame, app: &mut App, area: Rect) {
    frame.render_widget(
        Block::new().style(Style::default().bg(forge_ui::theme::surface_raised())),
        area,
    );
    let has_event = app.selected_event.is_some();
    let left = [
        Button::new("\u{25c0}", Hit::Prev),
        Button::new("Today", Hit::Today),
        Button::new("\u{25b6}", Hit::Next),
        Button::new("New", Hit::New),
        Button::new("Edit", Hit::Edit).enabled(has_event),
        Button::new("Delete", Hit::Delete).enabled(has_event),
        Button::new("\u{25c0} Day", Hit::MoveEarlier).enabled(has_event),
        Button::new("Day \u{25b6}", Hit::MoveLater).enabled(has_event),
        Button::new("Search", Hit::Search),
        Button::new("Sync", Hit::Sync),
        Button::new("Save", Hit::Save).on(app.dirty),
    ];
    let right = [
        Button::new("Help", Hit::Help),
        Button::new("Quit", Hit::Quit),
    ];
    forge_ui::kit::draw_buttons(frame, &mut app.hits, area, &left, &right);
}

fn draw_body(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    if app.screen == Screen::EventEditor {
        // The editor is drawn over a quiet page.
    }
    match app.view {
        ViewMode::Month => {
            if area.width >= AGENDA_MIN_AREA {
                let [grid, agenda] =
                    Layout::horizontal([Constraint::Min(40), Constraint::Length(AGENDA_WIDTH)])
                        .areas(area);
                views::month::draw(frame, app, palette, grid);
                views::agenda::draw(frame, app, palette, agenda);
            } else {
                views::month::draw(frame, app, palette, area);
            }
        }
        ViewMode::Week => views::week::draw(frame, app, palette, area),
        ViewMode::Day => views::day::draw(frame, app, palette, area),
    }
}

fn draw_alert(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    let Some(alert) = app.active_alert.clone() else {
        return;
    };
    let block = Block::default()
        .title(" Reminder ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(palette.danger))
        .style(Style::default().bg(palette.bg));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                alert.title.clone(),
                Style::default()
                    .fg(palette.text)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                alert.detail.clone(),
                Style::default().fg(palette.muted),
            )),
        ]),
        inner,
    );
    let button = Button::new("Dismiss", Hit::DismissAlert).on(true);
    forge_ui::kit::draw_buttons(
        frame,
        &mut app.hits,
        Rect::new(inner.x, inner.bottom().saturating_sub(1), inner.width, 1),
        &[],
        &[button],
    );
    app.hits.push(area, Hit::DismissAlert);
}

fn draw_status(frame: &mut Frame, app: &App, area: Rect) {
    let hint = "click a day or event \u{b7} double-click to open or edit \u{b7} wheel changes week \u{b7} ? help";
    let text = if app.status_message.is_empty() {
        format!(" {hint}")
    } else {
        format!(" {}  \u{b7}  {hint}", app.status_message)
    };
    forge_ui::kit::status_bar(frame, area, &text);
}

fn modal(
    frame: &mut Frame,
    area: Rect,
    width: u16,
    height: u16,
    title: &str,
    bottom: &str,
) -> Rect {
    forge_ui::dim_backdrop(frame, area);
    let rect = forge_ui::centered(area, width.min(area.width), height.min(area.height));
    frame.render_widget(Clear, rect);
    let block = forge_ui::overlay_block(format!(" {title} "), format!(" {bottom} "));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    inner
}

fn draw_editor(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    let inner = modal(
        frame,
        area,
        64,
        16,
        if app.draft.id.is_some() {
            "Edit event"
        } else {
            "New event"
        },
        "Tab next field \u{b7} Enter save \u{b7} Esc cancel",
    );
    let d = app.draft.clone();
    let reminder = d
        .reminder_minutes
        .map_or_else(|| "none".to_string(), |m| format!("{m} min before"));
    let fields: [(&str, String, EditorField); 8] = [
        ("Title", d.title.clone(), EditorField::Title),
        ("Notes", d.description.clone(), EditorField::Description),
        ("Place", d.location.clone(), EditorField::Location),
        (
            "Date",
            d.date.format("%Y-%m-%d").to_string(),
            EditorField::Date,
        ),
        (
            "Starts",
            d.start_time.format("%H:%M").to_string(),
            EditorField::Start,
        ),
        (
            "Ends",
            d.end_time.format("%H:%M").to_string(),
            EditorField::End,
        ),
        ("Repeats", d.recurrence.clone(), EditorField::Recurrence),
        ("Reminder", reminder, EditorField::Reminder),
    ];
    for (i, (label, value, field)) in fields.iter().enumerate() {
        let row = Rect::new(
            inner.x + 1,
            inner.y + 1 + i as u16,
            inner.width.saturating_sub(2),
            1,
        );
        if row.bottom() > inner.bottom() {
            break;
        }
        let active = d.field == *field;
        let shown = if active {
            format!("{value}\u{2588}")
        } else {
            value.clone()
        };
        let value_style = if active {
            Style::default()
                .fg(palette.bg)
                .bg(palette.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(palette.text)
                .bg(forge_ui::theme::surface_raised())
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{label:<9}"), Style::default().fg(palette.muted)),
                Span::styled(
                    format!(
                        " {:<w$}",
                        forge_ui::text::truncate(&shown, row.width.saturating_sub(12) as usize),
                        w = row.width.saturating_sub(12) as usize
                    ),
                    value_style,
                ),
            ])),
            row,
        );
        app.hits.push(row, Hit::Field(*field));
    }
    let check_row = Rect::new(inner.x + 1, inner.y + 10, inner.width.saturating_sub(2), 1);
    let mark = if d.all_day { "[x]" } else { "[ ]" };
    frame.render_widget(
        Paragraph::new(format!("{mark} All day (press a on a date or time field)"))
            .style(Style::default().fg(palette.text)),
        check_row,
    );
    app.hits.push(check_row, Hit::ToggleAllDay);
    let row = Rect::new(
        inner.x + 1,
        inner.bottom().saturating_sub(1),
        inner.width.saturating_sub(2),
        1,
    );
    forge_ui::kit::draw_buttons(
        frame,
        &mut app.hits,
        row,
        &[
            Button::new("Save", Hit::Commit).on(true),
            Button::new("Cancel", Hit::Cancel),
        ],
        &[],
    );
    let _ = Wrap { trim: true };
}

fn draw_search(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    let inner = modal(
        frame,
        area,
        64,
        18,
        "Search",
        "Enter jump to first \u{b7} Esc close",
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" Find ", Style::default().fg(palette.bg).bg(palette.accent)),
            Span::styled(
                format!(" {}\u{2588}", app.search_query),
                Style::default().fg(palette.text),
            ),
        ])),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let events: Vec<crate::model::Event> = app
        .store
        .search(&app.search_query)
        .into_iter()
        .take(inner.height.saturating_sub(2) as usize)
        .cloned()
        .collect();
    let cap = app.color_capability();
    for (i, event) in events.iter().enumerate() {
        let row = Rect::new(inner.x, inner.y + 2 + i as u16, inner.width, 1);
        let color = calendar_color(app.store.event_color(event.calendar_id), cap);
        let (date, _) = event.sort_key();
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("\u{258c} ", Style::default().fg(color)),
                Span::styled(
                    format!("{} ", date.format("%Y-%m-%d")),
                    Style::default().fg(palette.muted),
                ),
                Span::styled(
                    forge_ui::text::truncate(&event.title, inner.width.saturating_sub(14) as usize),
                    Style::default().fg(palette.text),
                ),
            ])),
            row,
        );
        app.hits.push(row, Hit::SearchResult(event.id));
    }
    if events.is_empty() {
        frame.render_widget(
            Paragraph::new("No matching events.").style(Style::default().fg(palette.muted)),
            Rect::new(inner.x, inner.y + 2, inner.width, 1),
        );
    }
}

fn draw_help(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    let inner = modal(frame, area, 70, 22, "Help", "Esc or click Close");
    frame.render_widget(
        Paragraph::new(app.status_message.clone())
            .style(Style::default().fg(palette.text))
            .wrap(Wrap { trim: false }),
        Rect::new(
            inner.x + 1,
            inner.y,
            inner.width.saturating_sub(2),
            inner.height.saturating_sub(2),
        ),
    );
    forge_ui::kit::draw_buttons(
        frame,
        &mut app.hits,
        Rect::new(
            inner.x + 1,
            inner.bottom().saturating_sub(1),
            inner.width.saturating_sub(2),
            1,
        ),
        &[Button::new("Close", Hit::Cancel).on(true)],
        &[],
    );
}

fn draw_confirm(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    let title = app
        .confirm_delete
        .and_then(|id| app.store.events.iter().find(|e| e.id == id))
        .map_or_else(String::new, |e| e.title.clone());
    let inner = modal(
        frame,
        area,
        52,
        6,
        "Delete event",
        "y / Enter delete \u{b7} n / Esc keep",
    );
    frame.render_widget(
        Paragraph::new(format!("Delete \"{title}\"? This cannot be undone."))
            .style(Style::default().fg(palette.text))
            .wrap(Wrap { trim: true }),
        Rect::new(inner.x + 1, inner.y, inner.width.saturating_sub(2), 2),
    );
    forge_ui::kit::draw_buttons(
        frame,
        &mut app.hits,
        Rect::new(
            inner.x + 1,
            inner.bottom().saturating_sub(1),
            inner.width.saturating_sub(2),
            1,
        ),
        &[
            Button::new("Delete", Hit::ConfirmDelete).on(true),
            Button::new("Keep", Hit::KeepEvent),
        ],
        &[],
    );
}
