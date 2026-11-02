use chrono::NaiveDate;

#[derive(Clone, Copy, Debug, Default)]
pub struct MonthLayout {
    origin_x: u16,
    origin_y: u16,
    cell_w: u16,
    cell_h: u16,
    anchor: Option<NaiveDate>,
}

impl MonthLayout {
    pub fn set_grid(&mut self, area: ratatui::layout::Rect, anchor: NaiveDate) {
        self.origin_x = area.x + 1;
        self.origin_y = area.y + 2;
        self.cell_w = (area.width.saturating_sub(2)) / 7;
        self.cell_h = (area.height.saturating_sub(2)) / 6;
        self.anchor = Some(anchor);
    }

    pub fn cell_at(&self, x: u16, y: u16) -> Option<NaiveDate> {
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
