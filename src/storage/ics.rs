use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use icalendar::{Calendar as IcalCalendar, Component, Event as IcalEvent, EventLike};

use crate::error::{Error, Result};
use crate::model::{CalendarStore, Event, EventTime, Recurrence};

pub fn import_into_store(store: &mut CalendarStore, path: &Path) -> Result<usize> {
    let data = std::fs::read_to_string(path)?;
    let cal_id = store
        .calendars
        .iter()
        .find(|c| matches!(c.source, crate::model::CalendarSource::Local))
        .map(|c| c.id)
        .or_else(|| store.primary_calendar_id())
        .ok_or_else(|| Error::Parse("no target calendar".into()))?;
    import_ics_text(store, &data, cal_id)
}

/// Parse an iCalendar document into `calendar_id`, using each UID as `external_id`.
pub fn import_ics_text(
    store: &mut CalendarStore,
    data: &str,
    calendar_id: uuid::Uuid,
) -> Result<usize> {
    let calendar = IcalCalendar::from_str(data).map_err(|e| Error::Parse(e.to_string()))?;
    let mut count = 0usize;
    for event in calendar.events() {
        if let Some(parsed) = parse_ical_event(calendar_id, event) {
            store.upsert_event(parsed);
            count += 1;
        }
    }
    Ok(count)
}

pub fn export_store(store: &CalendarStore, path: &Path) -> Result<()> {
    let mut cal = IcalCalendar::new();
    cal.append_property(icalendar::Property::new("PRODID", "-//calendar-rs//EN"));
    for event in &store.events {
        cal.push(to_ical(event)?);
    }

    let mut file = File::create(path)?;
    write!(file, "{cal}").map_err(Error::from)
}

fn parse_ical_event(calendar_id: uuid::Uuid, raw: &IcalEvent) -> Option<Event> {
    let title = raw.get_summary()?.to_string();
    let uid_raw = raw.get_uid().unwrap_or("");
    let uid = uuid::Uuid::parse_str(uid_raw).unwrap_or_else(|_| uuid::Uuid::new_v4());
    let external_id = (!uid_raw.is_empty()).then(|| uid_raw.to_string());

    let start = raw.get_start()?;
    let end = raw.get_end().or_else(|| raw.get_start())?;

    let (start, end) = map_ical_times(start, end)?;
    let description = raw.get_description().map(str::to_string);
    let location = raw.property_value("LOCATION").map(str::to_string);
    let recurrence = raw
        .property_value("RRULE")
        .map(|r| Recurrence::RRule(format!("RRULE:{r}")));

    let now = Utc::now();
    Some(Event {
        id: uid,
        calendar_id,
        title,
        description,
        location,
        start: start.clone(),
        end,
        recurrence,
        reminders: Vec::new(),
        external_id,
        created_at: now,
        updated_at: now,
    })
}

fn map_ical_times(
    start: icalendar::DatePerhapsTime,
    end: icalendar::DatePerhapsTime,
) -> Option<(EventTime, EventTime)> {
    use icalendar::DatePerhapsTime;
    match (start, end) {
        (DatePerhapsTime::Date(s), DatePerhapsTime::Date(e)) => {
            Some((EventTime::AllDay { date: s }, EventTime::AllDay { date: e }))
        }
        (DatePerhapsTime::DateTime(s), DatePerhapsTime::DateTime(e)) => {
            let start = calendar_dt_to_utc(s)?;
            let end = calendar_dt_to_utc(e)?;
            Some((
                EventTime::Timed { start, end },
                EventTime::Timed { start, end },
            ))
        }
        _ => None,
    }
}

fn calendar_dt_to_utc(dt: icalendar::CalendarDateTime) -> Option<DateTime<Utc>> {
    use icalendar::CalendarDateTime;
    match dt {
        CalendarDateTime::Utc(dt) => Some(dt),
        CalendarDateTime::Floating(ndt) => Some(ndt.and_utc()),
        CalendarDateTime::WithTimezone { date_time, .. } => Some(date_time.and_utc()),
    }
}

fn to_ical(event: &Event) -> Result<IcalEvent> {
    let mut ev = IcalEvent::new();
    ev.uid(&event.id.to_string()).summary(&event.title);

    if let Some(desc) = &event.description {
        ev.description(desc);
    }
    if let Some(loc) = &event.location {
        ev.append_property(icalendar::Property::new("LOCATION", loc.clone()));
    }

    match (&event.start, &event.end) {
        (EventTime::AllDay { date }, EventTime::AllDay { date: end }) => {
            ev.all_day(*date);
            if end > date {
                ev.ends(icalendar::DatePerhapsTime::Date(
                    *end + chrono::Duration::days(1),
                ));
            }
        }
        (EventTime::Timed { start, .. }, EventTime::Timed { end, .. }) => {
            ev.starts(*start);
            ev.ends(*end);
        }
        _ => return Err(Error::Parse("invalid event time pairing".into())),
    }

    if let Some(Recurrence::RRule(rule)) = &event.recurrence {
        let value = rule.strip_prefix("RRULE:").unwrap_or(rule.as_str());
        ev.append_property(icalendar::Property::new("RRULE", value));
    }

    for reminder in &event.reminders {
        let trigger =
            icalendar::Trigger::before_start(chrono::Duration::minutes(reminder.minutes_before));
        let alarm = icalendar::Alarm::display(&event.title, trigger);
        ev.alarm(alarm);
    }

    Ok(ev.done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Event;
    use chrono::NaiveDate;
    use tempfile::NamedTempFile;

    #[test]
    fn export_import_roundtrip() {
        let mut store = CalendarStore::default_local();
        let cal_id = store.primary_calendar_id().unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        store
            .events
            .push(Event::new_all_day(cal_id, "Holiday", day));

        let file = NamedTempFile::new().unwrap();
        export_store(&store, file.path()).unwrap();

        let mut imported = CalendarStore::default_local();
        let n = import_into_store(&mut imported, file.path()).unwrap();
        assert_eq!(n, 1);
        assert_eq!(imported.events[0].title, "Holiday");
    }
}
