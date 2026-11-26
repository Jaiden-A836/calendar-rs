pub mod agenda;
pub mod day;
pub mod month;
pub mod week;

use chrono::{Local, NaiveDate};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::{App, Hit};
use crate::model::{Event, EventTime};
use crate::theme::Palette;
use crate::ui::layout::calendar_color;

/// Start and end of an event as text: `09:00-10:00` or `all day`.
pub fn time_label(event: &Event) -> String {
    match (&event.start, &event.end) {
        (EventTime::Timed { start, end }, _) => format!(
            "{}-{}",
            start.with_timezone(&Local).format("%H:%M"),
            end.with_timezone(&Local).format("%H:%M")
        ),
        _ => "all day".to_string(),
    }
}

pub fn start_label(event: &Event) -> String {
    match &event.start {
        EventTime::Timed { start, .. } => start.with_timezone(&Local).format("%H:%M").to_string(),
        EventTime::AllDay { .. } => "all day".to_string(),
    }
}

pub fn truncate(text: &str, width: usize) -> String {
    forge_ui::text::truncate(text, width)
}

/// One event as a clickable line: a colored bar, then `time title`. Registers its hit.
pub fn event_line(
    frame: &mut Frame,
    app: &mut App,
    palette: &Palette,
    event: &Event,
    day: NaiveDate,
    rect: Rect,
    with_time: bool,
) {
    if rect.width < 3 || rect.height == 0 {
        return;
    }
    let color = calendar_color(
        app.store.event_color(event.calendar_id),
        app.color_capability(),
    );
    let selected = app.selected_event == Some(event.id);
    let text = if with_time {
        format!("{} {}", start_label(event), event.title)
    } else {
        event.title.clone()
    };
    let style = if selected {
        Style::default()
            .fg(palette.bg)
            .bg(color)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(palette.text)
    };
    let bar = if selected { " " } else { "\u{258c}" };
    let line = Line::from(vec![
        Span::styled(
            bar,
            Style::default()
                .fg(color)
                .bg(if selected { color } else { palette.bg }),
        ),
        Span::styled(truncate(&text, rect.width as usize - 1), style),
    ]);
    frame.render_widget(Paragraph::new(line), Rect { height: 1, ..rect });
    app.hits
        .push(Rect { height: 1, ..rect }, Hit::Event(event.id, day));
}
