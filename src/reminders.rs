//! In-app reminder notifications while the TUI is running (no OS notification API).

use std::collections::HashSet;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use uuid::Uuid;

use crate::model::{expand_occurrences, CalendarStore, Event, EventTime};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DueReminder {
    pub event_id: Uuid,
    pub title: String,
    pub detail: String,
}

pub struct ReminderScheduler {
    fired: HashSet<String>,
}

impl ReminderScheduler {
    pub fn new() -> Self {
        Self {
            fired: HashSet::new(),
        }
    }

    /// Returns newly due reminders since the last tick.
    pub fn tick(&mut self, store: &CalendarStore, now: DateTime<Utc>) -> Vec<DueReminder> {
        let mut out = Vec::new();
        let today = now.date_naive();
        let lookback = now - Duration::seconds(90);

        for event in &store.events {
            if event.reminders.is_empty() {
                continue;
            }
            if !store
                .calendars
                .iter()
                .any(|c| c.id == event.calendar_id && c.enabled)
            {
                continue;
            }

            let starts = occurrence_starts(event, today);
            for start in starts {
                for reminder in &event.reminders {
                    let fire_at = start - Duration::minutes(reminder.minutes_before);
                    if fire_at > now || fire_at < lookback {
                        continue;
                    }
                    let key = format!(
                        "{}:{}:{}",
                        event.id,
                        start.timestamp(),
                        reminder.minutes_before
                    );
                    if self.fired.insert(key) {
                        out.push(DueReminder {
                            event_id: event.id,
                            title: event.title.clone(),
                            detail: format!(
                                "Starts {} (reminder {} min before)",
                                start.format("%H:%M UTC"),
                                reminder.minutes_before
                            ),
                        });
                    }
                }
            }
        }
        out
    }
}

impl Default for ReminderScheduler {
    fn default() -> Self {
        Self::new()
    }
}

fn occurrence_starts(event: &Event, day: NaiveDate) -> Vec<DateTime<Utc>> {
    let days: Vec<NaiveDate> = if event.recurrence.is_some() {
        expand_occurrences(event, day, day)
    } else if event.touches_date(day) {
        vec![day]
    } else {
        return Vec::new();
    };

    days.into_iter()
        .filter_map(|d| event_start_at(event, d))
        .collect()
}

fn event_start_at(event: &Event, day: NaiveDate) -> Option<DateTime<Utc>> {
    match &event.start {
        EventTime::AllDay { .. } => {
            // Standard all-day alert anchor: 09:00 UTC on that day.
            day.and_hms_opt(9, 0, 0).map(|t| t.and_utc())
        }
        EventTime::Timed { start, .. } => {
            if event.recurrence.is_some() {
                let time = start.time();
                day.and_time(time).and_utc().into()
            } else if start.date_naive() == day {
                Some(*start)
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Event, Reminder};

    #[test]
    fn fires_timed_reminder_in_window() {
        let mut store = CalendarStore::default_local();
        let cal_id = store.primary_calendar_id().unwrap();
        let day = Utc::now().date_naive();
        let start = day.and_hms_opt(10, 0, 0).unwrap().and_utc();
        let end = start + Duration::hours(1);
        let mut event = Event::new_timed(cal_id, "Standup", start, end);
        event.reminders.push(Reminder { minutes_before: 15 });
        store.events.push(event);

        let fire_time = start - Duration::minutes(15);
        let mut sched = ReminderScheduler::new();
        let due = sched.tick(&store, fire_time + Duration::seconds(30));
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].title, "Standup");
        assert!(sched
            .tick(&store, fire_time + Duration::seconds(45))
            .is_empty());
    }
}
