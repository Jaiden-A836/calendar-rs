use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Month,
    Week,
    Day,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calendar {
    pub id: Uuid,
    pub name: String,
    pub color: CalendarColor,
    pub source: CalendarSource,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CalendarSource {
    Local,
    Google {
        account_id: String,
        remote_id: String,
    },
    CalDav {
        account_id: String,
        href: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalendarColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl CalendarColor {
    pub fn burnt_orange() -> Self {
        Self {
            r: 0xD9,
            g: 0x78,
            b: 0x39,
        }
    }

    pub fn steel() -> Self {
        Self {
            r: 0x8F,
            g: 0x9C,
            b: 0xAC,
        }
    }

    pub fn rust_red() -> Self {
        Self {
            r: 0xA9,
            g: 0x4E,
            b: 0x3B,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reminder {
    pub minutes_before: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Recurrence {
    RRule(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: Uuid,
    pub calendar_id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub start: EventTime,
    pub end: EventTime,
    pub recurrence: Option<Recurrence>,
    pub reminders: Vec<Reminder>,
    #[serde(default)]
    pub external_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EventTime {
    AllDay {
        date: NaiveDate,
    },
    Timed {
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    },
}

impl Event {
    pub fn new_timed(
        calendar_id: Uuid,
        title: impl Into<String>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            calendar_id,
            title: title.into(),
            description: None,
            location: None,
            start: EventTime::Timed { start, end },
            end: EventTime::Timed { start, end },
            recurrence: None,
            reminders: Vec::new(),
            external_id: None,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn new_all_day(calendar_id: Uuid, title: impl Into<String>, date: NaiveDate) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            calendar_id,
            title: title.into(),
            description: None,
            location: None,
            start: EventTime::AllDay { date },
            end: EventTime::AllDay { date },
            recurrence: None,
            reminders: Vec::new(),
            external_id: None,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn touches_date(&self, day: NaiveDate) -> bool {
        match (&self.start, &self.end) {
            (EventTime::AllDay { date }, EventTime::AllDay { date: end }) => {
                day >= *date && day <= *end
            }
            (EventTime::Timed { start, .. }, EventTime::Timed { end, .. }) => {
                let start_day = start.date_naive();
                let end_day = end.date_naive();
                day >= start_day && day <= end_day
            }
            _ => false,
        }
    }

    pub fn sort_key(&self) -> (NaiveDate, NaiveTime) {
        match &self.start {
            EventTime::AllDay { date } => (*date, NaiveTime::MIN),
            EventTime::Timed { start, .. } => (start.date_naive(), start.time()),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CalendarStore {
    pub calendars: Vec<Calendar>,
    pub events: Vec<Event>,
}

impl CalendarStore {
    pub fn default_local() -> Self {
        let cal = Calendar {
            id: Uuid::new_v4(),
            name: "Personal".into(),
            color: CalendarColor::burnt_orange(),
            source: CalendarSource::Local,
            enabled: true,
        };
        Self {
            calendars: vec![cal],
            events: Vec::new(),
        }
    }

    pub fn primary_calendar_id(&self) -> Option<Uuid> {
        self.calendars.iter().find(|c| c.enabled).map(|c| c.id)
    }

    pub fn calendar(&self, id: Uuid) -> Option<&Calendar> {
        self.calendars.iter().find(|c| c.id == id)
    }

    pub fn event_color(&self, calendar_id: Uuid) -> CalendarColor {
        self.calendar(calendar_id)
            .map(|c| c.color)
            .unwrap_or_else(CalendarColor::steel)
    }

    pub fn events_on(&self, day: NaiveDate) -> Vec<&Event> {
        let mut out: Vec<&Event> = self
            .events
            .iter()
            .filter(|e| self.calendar_enabled(e.calendar_id) && event_occurs_on(e, day))
            .collect();
        out.sort_by_key(|e| e.sort_key());
        out
    }

    pub fn events_in_range(&self, start: NaiveDate, end: NaiveDate) -> Vec<&Event> {
        let mut out = Vec::new();
        let mut day = start;
        while day <= end {
            out.extend(self.events_on(day));
            day += Duration::days(1);
        }
        out.sort_by_key(|e| e.sort_key());
        out.dedup_by_key(|e| e.id);
        out
    }

    pub fn search(&self, query: &str) -> Vec<&Event> {
        let q = query.to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<&Event> = self
            .events
            .iter()
            .filter(|e| {
                self.calendar_enabled(e.calendar_id)
                    && (e.title.to_lowercase().contains(&q)
                        || e.description
                            .as_ref()
                            .is_some_and(|d| d.to_lowercase().contains(&q))
                        || e.location
                            .as_ref()
                            .is_some_and(|l| l.to_lowercase().contains(&q)))
            })
            .collect();
        out.sort_by_key(|e| e.sort_key());
        out
    }

    fn calendar_enabled(&self, id: Uuid) -> bool {
        self.calendars.iter().any(|c| c.id == id && c.enabled)
    }

    pub fn upsert_event(&mut self, event: Event) {
        let mut event = event;
        if let Some(ext) = &event.external_id {
            if let Some(existing) = self.events.iter().find(|e| {
                e.calendar_id == event.calendar_id && e.external_id.as_deref() == Some(ext.as_str())
            }) {
                event.id = existing.id;
            }
        }
        if let Some(existing) = self.events.iter_mut().find(|e| e.id == event.id) {
            *existing = event;
        } else {
            self.events.push(event);
        }
    }

    pub fn delete_event(&mut self, id: Uuid) -> bool {
        let len = self.events.len();
        self.events.retain(|e| e.id != id);
        self.events.len() != len
    }

    pub fn merge_remote(&mut self, remote: CalendarStore) {
        let mut id_map = HashMap::new();
        for cal in remote.calendars {
            if matches!(cal.source, CalendarSource::Local) {
                continue;
            }
            if let Some(existing) = self.calendars.iter_mut().find(|c| c.id == cal.id) {
                existing.name = cal.name;
                existing.color = cal.color;
                existing.enabled = cal.enabled;
                id_map.insert(cal.id, existing.id);
            } else if let Some(existing) = self.calendars.iter().find(|c| sources_match(c, &cal)) {
                id_map.insert(cal.id, existing.id);
            } else {
                id_map.insert(cal.id, cal.id);
                self.calendars.push(cal);
            }
        }
        for mut event in remote.events {
            if let Some(mapped) = id_map.get(&event.calendar_id) {
                event.calendar_id = *mapped;
            }
            if event.external_id.is_some() {
                self.upsert_event(event);
            }
        }
    }

    pub fn move_event_day(&mut self, id: Uuid, delta_days: i64) -> crate::Result<()> {
        let event = self
            .events
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or_else(|| crate::Error::Other("event not found".into()))?;
        shift_event(event, delta_days);
        event.updated_at = Utc::now();
        Ok(())
    }
}

fn sources_match(left: &Calendar, right: &Calendar) -> bool {
    match (&left.source, &right.source) {
        (
            CalendarSource::Google { remote_id: a, .. },
            CalendarSource::Google { remote_id: b, .. },
        ) => a == b,
        (CalendarSource::CalDav { href: a, .. }, CalendarSource::CalDav { href: b, .. }) => a == b,
        (CalendarSource::Local, CalendarSource::Local) => left.id == right.id,
        _ => false,
    }
}

fn shift_event(event: &mut Event, delta_days: i64) {
    match (&mut event.start, &mut event.end) {
        (EventTime::AllDay { date }, EventTime::AllDay { date: end }) => {
            *date += Duration::days(delta_days);
            *end += Duration::days(delta_days);
        }
        (EventTime::Timed { start, .. }, EventTime::Timed { end, .. }) => {
            *start += Duration::days(delta_days);
            *end += Duration::days(delta_days);
        }
        _ => {}
    }
}

pub fn month_grid_anchor(date: NaiveDate) -> NaiveDate {
    let first = NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap_or(date);
    let weekday = first.weekday().num_days_from_sunday();
    first - Duration::days(weekday as i64)
}

pub fn week_start(date: NaiveDate) -> NaiveDate {
    let weekday = date.weekday().num_days_from_sunday();
    date - Duration::days(weekday as i64)
}

pub fn event_occurs_on(event: &Event, day: NaiveDate) -> bool {
    if event.recurrence.is_some() {
        !expand_occurrences(event, day, day).is_empty()
    } else {
        event.touches_date(day)
    }
}

use std::str::FromStr;

pub fn expand_occurrences(
    event: &Event,
    range_start: NaiveDate,
    range_end: NaiveDate,
) -> Vec<NaiveDate> {
    if event.recurrence.is_none() {
        return event
            .start
            .primary_date()
            .into_iter()
            .filter(|d| *d >= range_start && *d <= range_end)
            .collect();
    }

    let Recurrence::RRule(rule) = event.recurrence.as_ref().unwrap();
    let rule_body = rule.strip_prefix("RRULE:").unwrap_or(rule.as_str());
    let Some(base) = event.start.primary_date() else {
        return Vec::new();
    };
    let Some(naive) = base.and_hms_opt(0, 0, 0) else {
        return Vec::new();
    };
    let dt_start = naive.and_utc();
    let body = format!(
        "DTSTART:{}\nRRULE:{}",
        dt_start.format("%Y%m%dT%H%M%SZ"),
        rule_body
    );
    let Ok(set) = rrule::RRuleSet::from_str(&body) else {
        return Vec::new();
    };

    (&set)
        .into_iter()
        .take(500)
        .filter_map(|dt| {
            let d = dt.date_naive();
            (d >= range_start && d <= range_end).then_some(d)
        })
        .collect()
}

impl EventTime {
    fn primary_date(&self) -> Option<NaiveDate> {
        match self {
            EventTime::AllDay { date } => Some(*date),
            EventTime::Timed { start, .. } => Some(start.date_naive()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Weekday;

    #[test]
    fn month_anchor_starts_on_sunday() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 15).unwrap();
        let anchor = month_grid_anchor(d);
        assert_eq!(anchor.weekday(), Weekday::Sun);
    }

    #[test]
    fn event_on_day() {
        let mut store = CalendarStore::default_local();
        let cal_id = store.primary_calendar_id().unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 1, 10).unwrap();
        let e = Event::new_all_day(cal_id, "Test", day);
        store.events.push(e);
        assert_eq!(store.events_on(day).len(), 1);
    }

    #[test]
    fn upsert_dedup_external_id() {
        let mut store = CalendarStore::default_local();
        let cal_id = store.primary_calendar_id().unwrap();
        let mut a = Event::new_all_day(cal_id, "A", NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        a.external_id = Some("remote-1".into());
        store.upsert_event(a);
        let mut b = Event::new_all_day(
            cal_id,
            "A updated",
            NaiveDate::from_ymd_opt(2026, 1, 2).unwrap(),
        );
        b.external_id = Some("remote-1".into());
        store.upsert_event(b);
        assert_eq!(store.events.len(), 1);
        assert_eq!(store.events[0].title, "A updated");
    }
}
