use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::model::CalendarColor;
use crate::terminal::capabilities::ColorCapability;
use crate::theme::Palette;

#[derive(Clone, Copy, Debug, Default)]
pub struct MonthLayout {
    origin_x: u16,
    origin_y: u16,
    cell_w: u16,
    cell_h: u16,
    anchor: Option<chrono::NaiveDate>,
}

impl MonthLayout {
    pub fn set_grid(&mut self, area: Rect, anchor: chrono::NaiveDate) {
        if area.width < 7 || area.height == 0 {
            self.anchor = None;
            return;
        }
        self.origin_x = area.x;
        self.origin_y = area.y;
        self.cell_w = area.width / 7;
        self.cell_h = (area.height / 6).max(1);
        self.anchor = Some(anchor);
    }

    pub fn cell_at(&self, x: u16, y: u16) -> Option<chrono::NaiveDate> {
        let anchor = self.anchor?;
        if x < self.origin_x || y < self.origin_y {
            return None;
        }
        let col = (x - self.origin_x) / self.cell_w.max(1);
        let row = (y - self.origin_y) / self.cell_h.max(1);
        if col >= 7 || row >= 6 {
            return None;
        }
        let index = row * 7 + col;
        Some(anchor + chrono::Duration::days(index as i64))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ToolbarLayout {
    pub month: Rect,
    pub week: Rect,
    pub day: Rect,
    pub prev: Rect,
    pub next: Rect,
    pub today: Rect,
}

impl ToolbarLayout {
    /// Hit targets are the same rectangles used to draw each control.
    pub fn assign(
        &mut self,
        prev: Rect,
        next: Rect,
        today: Rect,
        month: Rect,
        week: Rect,
        day: Rect,
    ) {
        self.prev = prev;
        self.next = next;
        self.today = today;
        self.month = month;
        self.week = week;
        self.day = day;
    }

    pub fn hit(&self, x: u16, y: u16) -> Option<ToolbarHit> {
        let inside =
            |r: Rect| -> bool { x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height };
        if inside(self.prev) {
            return Some(ToolbarHit::Prev);
        }
        if inside(self.next) {
            return Some(ToolbarHit::Next);
        }
        if inside(self.today) {
            return Some(ToolbarHit::Today);
        }
        if inside(self.month) {
            return Some(ToolbarHit::ViewMonth);
        }
        if inside(self.week) {
            return Some(ToolbarHit::ViewWeek);
        }
        if inside(self.day) {
            return Some(ToolbarHit::ViewDay);
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarHit {
    Prev,
    Next,
    Today,
    ViewMonth,
    ViewWeek,
    ViewDay,
}

pub fn calendar_color(color: CalendarColor, cap: ColorCapability) -> Color {
    if cap == ColorCapability::TrueColor {
        Color::Rgb(color.r, color.g, color.b)
    } else {
        Palette::for_capability(cap).accent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_hits_follow_assigned_rects() {
        let mut bar = ToolbarLayout::default();
        bar.assign(
            Rect::new(1, 1, 3, 1),
            Rect::new(4, 1, 3, 1),
            Rect::new(8, 1, 7, 1),
            Rect::new(40, 1, 7, 1),
            Rect::new(48, 1, 6, 1),
            Rect::new(55, 1, 5, 1),
        );
        assert_eq!(bar.hit(1, 1), Some(ToolbarHit::Prev));
        assert_eq!(bar.hit(41, 1), Some(ToolbarHit::ViewMonth));
        assert_eq!(bar.hit(20, 1), None);
    }

    #[test]
    fn narrow_month_grid_ignores_clicks() {
        let mut grid = MonthLayout::default();
        grid.set_grid(
            Rect::new(0, 0, 4, 2),
            chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
        );
        assert!(grid.cell_at(1, 1).is_none());
    }
}
