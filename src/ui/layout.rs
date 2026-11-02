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
        self.origin_x = area.x + 1;
        self.origin_y = area.y + 2;
        self.cell_w = (area.width.saturating_sub(2)) / 7;
        self.cell_h = (area.height.saturating_sub(2)) / 6;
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
    pub fn set_from_area(&mut self, area: Rect) {
        let y0 = area.y + 1;
        let h = 1;
        self.prev = Rect {
            x: area.x + 1,
            y: y0,
            width: 3,
            height: h,
        };
        self.next = Rect {
            x: area.x + 5,
            y: y0,
            width: 3,
            height: h,
        };
        self.today = Rect {
            x: area.x + 9,
            y: y0,
            width: 5,
            height: h,
        };
        let right = area.x + area.width.saturating_sub(22);
        self.month = Rect {
            x: right,
            y: y0,
            width: 6,
            height: h,
        };
        self.week = Rect {
            x: right + 7,
            y: y0,
            width: 6,
            height: h,
        };
        self.day = Rect {
            x: right + 14,
            y: y0,
            width: 5,
            height: h,
        };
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
