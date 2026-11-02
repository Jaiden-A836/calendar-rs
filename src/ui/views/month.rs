use chrono::Datelike;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Row, Table};
use ratatui::Frame;

use crate::app::App;
use crate::model::month_grid_anchor;
use crate::theme::Palette;

pub fn draw(frame: &mut Frame, app: &mut App, palette: &Palette, area: Rect) {
    let anchor = month_grid_anchor(app.focus_date);
    app.month_layout_mut().set_grid(area, anchor);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.surface))
        .style(Style::default().bg(palette.bg));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(inner);

    let weekdays = Row::new(vec!["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"])
        .style(Style::default().fg(palette.muted));
    let header = Table::new(
        vec![weekdays],
        std::iter::repeat_n(Constraint::Percentage(100 / 7), 7),
    );
    frame.render_widget(header, rows[0]);

    let cells = app.month_cells();
    let mut table_rows = Vec::new();
    for week in cells.chunks(7) {
        let mut row_cells = Vec::new();
        for day in week {
            let in_month = day.month() == app.focus_date.month();
            let is_focus = *day == app.focus_date;
            let count = app.store.events_on(*day).len();
            let label = if count > 0 {
                format!("{} ·{}", day.day(), count)
            } else {
                format!("{}", day.day())
            };
            let mut style = Style::default().fg(if in_month {
                palette.text
            } else {
                palette.muted
            });
            if is_focus {
                style = style.fg(palette.accent).add_modifier(Modifier::BOLD);
            }
            row_cells.push(Cell::from(Line::from(Span::styled(label, style))));
        }
        table_rows.push(Row::new(row_cells));
    }

    let table = Table::new(
        table_rows,
        std::iter::repeat_n(Constraint::Percentage(100 / 7), 7),
    )
    .column_spacing(0);
    frame.render_widget(table, rows[1]);
}
