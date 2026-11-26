use std::time::{Duration as StdDuration, Instant};

use chrono::{Datelike, Duration, Local, Months, NaiveDate, NaiveTime, Timelike, Utc};
use forge_ui::kit::HitMap;
use uuid::Uuid;

use crate::error::{Error, Result};
use crate::model::{
    expand_occurrences, month_grid_anchor, week_start, CalendarStore, Event, EventTime, Recurrence,
    Reminder, ViewMode,
};
use crate::providers::sync::{self, SyncHandle, SyncMessage};
use crate::providers::ConnectionState;
use crate::reminders::{DueReminder, ReminderScheduler};
use crate::storage;
use crate::terminal::capabilities::ColorCapability;
use crate::terminal::input::{InputEvent, KeyAction};
use crate::terminal::TerminalSession;
use crate::ui;

/// What a pressed region of the screen does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hit {
    Prev,
    Next,
    Today,
    View(ViewMode),
    New,
    Edit,
    Delete,
    MoveEarlier,
    MoveLater,
    Search,
    Sync,
    Save,
    Help,
    Quit,
    /// A day in the month grid, the week columns, or the agenda.
    Day(NaiveDate),
    /// An event, shown on `NaiveDate`.
    Event(Uuid, NaiveDate),
    Field(EditorField),
    ToggleAllDay,
    Commit,
    Cancel,
    SearchResult(Uuid),
    DismissAlert,
    ConfirmDelete,
    KeepEvent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Calendar,
    EventEditor,
    Search,
    Status,
}

#[derive(Clone, Debug)]
pub struct EventDraft {
    pub id: Option<Uuid>,
    pub title: String,
    pub description: String,
    pub location: String,
    pub all_day: bool,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub recurrence: String,
    pub reminder_minutes: Option<i64>,
    pub field: EditorField,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorField {
    Title,
    Description,
    Location,
    Date,
    Start,
    End,
    Recurrence,
    Reminder,
}

impl Default for EventDraft {
    fn default() -> Self {
        let date = Utc::now().date_naive();
        Self {
            id: None,
            title: String::new(),
            description: String::new(),
            location: String::new(),
            all_day: false,
            date,
            start_time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            end_time: NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
            recurrence: String::new(),
            reminder_minutes: Some(15),
            field: EditorField::Title,
        }
    }
}

pub struct App {
    pub store: CalendarStore,
    pub view: ViewMode,
    pub focus_date: NaiveDate,
    pub selected_event: Option<Uuid>,
    pub screen: Screen,
    pub draft: EventDraft,
    pub search_query: String,
    pub status_message: String,
    pub provider_state: ConnectionState,
    pub dirty: bool,
    pub hits: HitMap<Hit>,
    last_click: Option<(Instant, Hit)>,
    /// An event waiting for a yes before it is deleted.
    pub confirm_delete: Option<Uuid>,
    reminder_scheduler: ReminderScheduler,
    pub active_alert: Option<DueReminder>,
    color_cap: ColorCapability,
    sync_job: Option<SyncHandle>,
}

impl App {
    pub fn load() -> Result<Self> {
        let store = storage::load_store().unwrap_or_else(|_| CalendarStore::default_local());
        let focus_date = Utc::now().date_naive();
        Ok(Self {
            store,
            view: ViewMode::Month,
            focus_date,
            selected_event: None,
            screen: Screen::Calendar,
            draft: EventDraft::default(),
            search_query: String::new(),
            status_message: String::new(),
            provider_state: ConnectionState::Disconnected,
            dirty: false,
            hits: HitMap::default(),
            last_click: None,
            confirm_delete: None,
            reminder_scheduler: ReminderScheduler::new(),
            active_alert: None,
            color_cap: ColorCapability::Basic,
            sync_job: None,
        })
    }

    pub fn color_capability(&self) -> ColorCapability {
        self.color_cap
    }

    pub fn run(&mut self) -> Result<()> {
        let mut terminal = TerminalSession::enter()?;
        self.color_cap = terminal.caps.color;
        loop {
            self.poll_reminders();
            self.poll_sync();
            let palette = terminal.palette;
            terminal.draw(|frame| ui::draw(frame, self, &palette))?;
            if let Some(event) =
                terminal.poll_event(crate::providers::sync::default_poll_interval())?
            {
                if self.handle_input(event)? {
                    break;
                }
            }
        }
        if self.dirty {
            storage::save_store(&self.store)?;
        }
        Ok(())
    }

    fn handle_input(&mut self, event: InputEvent) -> Result<bool> {
        match event {
            InputEvent::None => Ok(false),
            InputEvent::Resize { .. } => Ok(false),
            InputEvent::Scroll { lines } => {
                if self.screen == Screen::Calendar && self.confirm_delete.is_none() {
                    let step = if self.view == ViewMode::Day { 1 } else { 7 };
                    self.navigate_days(i64::from(lines) * step);
                }
                Ok(false)
            }
            InputEvent::MouseClick { x, y } => Ok(self.handle_mouse(x, y)),
            InputEvent::Key(action) => self.handle_key(action),
        }
    }

    fn handle_key(&mut self, action: KeyAction) -> Result<bool> {
        if self.active_alert.is_some()
            && matches!(
                action,
                KeyAction::Cancel | KeyAction::Confirm | KeyAction::Dismiss | KeyAction::Char(' ')
            )
        {
            self.active_alert = None;
            return Ok(false);
        }
        if self.confirm_delete.is_some() {
            match action {
                KeyAction::Confirm | KeyAction::Char('y') => self.delete_confirmed(),
                _ => self.confirm_delete = None,
            }
            return Ok(false);
        }
        match self.screen {
            Screen::EventEditor => self.handle_editor_key(action),
            Screen::Search => self.handle_search_key(action),
            _ => self.handle_calendar_key(action),
        }
    }

    fn handle_calendar_key(&mut self, action: KeyAction) -> Result<bool> {
        match action {
            KeyAction::Quit => return Ok(true),
            KeyAction::Save => {
                storage::save_store(&self.store)?;
                self.status_message = "Saved.".into();
                self.dirty = false;
            }
            KeyAction::NewEvent => self.open_new_event(),
            KeyAction::EditEvent => self.open_edit_selected(),
            KeyAction::DeleteEvent => self.ask_delete(),
            KeyAction::Help => {
                self.run_hit(Hit::Help, false);
            }
            KeyAction::PrevPeriod => self.shift_period(-1),
            KeyAction::NextPeriod => self.shift_period(1),
            KeyAction::Search => {
                self.screen = Screen::Search;
                self.search_query.clear();
            }
            KeyAction::ViewMonth => self.view = ViewMode::Month,
            KeyAction::ViewWeek => self.view = ViewMode::Week,
            KeyAction::ViewDay => self.view = ViewMode::Day,
            KeyAction::Today => self.focus_date = Utc::now().date_naive(),
            KeyAction::Char('[') => self.shift_period(-1),
            KeyAction::Char(']') => self.shift_period(1),
            KeyAction::Sync => self.start_sync(),
            KeyAction::MoveEventLeft => self.move_selected_event(-1),
            KeyAction::MoveEventRight => self.move_selected_event(1),
            KeyAction::Prev => self.navigate_prev(),
            KeyAction::Next => self.navigate_next(),
            KeyAction::Up => self.move_selection(-7),
            KeyAction::Down => self.move_selection(7),
            KeyAction::Confirm => self.open_edit_selected(),
            KeyAction::Char('?') => {
                self.screen = Screen::Status;
                self.status_message = help_text();
            }
            KeyAction::Cancel if self.screen == Screen::Status => {
                self.screen = Screen::Calendar;
            }
            _ => {}
        }
        Ok(false)
    }

    fn handle_search_key(&mut self, action: KeyAction) -> Result<bool> {
        match text_key(action) {
            KeyAction::Cancel | KeyAction::Quit => self.screen = Screen::Calendar,
            KeyAction::Confirm => {
                if let Some(first) = self.store.search(&self.search_query).first() {
                    self.selected_event = Some(first.id);
                    self.focus_date = first.sort_key().0;
                }
                self.screen = Screen::Calendar;
            }
            KeyAction::Char(c) => self.search_query.push(c),
            KeyAction::Backspace | KeyAction::DeleteEvent => {
                self.search_query.pop();
            }
            _ => {}
        }
        Ok(false)
    }

    fn handle_editor_key(&mut self, action: KeyAction) -> Result<bool> {
        match text_key(action) {
            KeyAction::Cancel => self.screen = Screen::Calendar,
            KeyAction::Confirm => self.commit_draft()?,
            KeyAction::NextField => self.draft.field = self.draft.field.next(),
            KeyAction::PrevField => self.draft.field = self.draft.field.prev_field(),
            KeyAction::Char(c) => {
                // `a` flips all-day only on fields that take digits, so titles can contain it.
                let digits_only = matches!(
                    self.draft.field,
                    EditorField::Date | EditorField::Start | EditorField::End
                );
                if c == 'a' && digits_only {
                    self.draft.all_day = !self.draft.all_day;
                } else {
                    self.draft.push_char(c);
                }
            }
            KeyAction::Backspace | KeyAction::DeleteEvent => {
                self.draft.pop_char();
            }
            _ => {}
        }
        Ok(false)
    }

    fn handle_mouse(&mut self, x: u16, y: u16) -> bool {
        let Some(hit) = self.hits.at(x, y).cloned() else {
            return false;
        };
        let again = self
            .last_click
            .as_ref()
            .is_some_and(|(at, last)| *last == hit && at.elapsed() < StdDuration::from_millis(450));
        self.last_click = Some((Instant::now(), hit.clone()));
        if again {
            self.last_click = None;
        }
        self.run_hit(hit, again)
    }

    /// Carry out a pressed region. Returns true when the app should quit.
    fn run_hit(&mut self, hit: Hit, double: bool) -> bool {
        if self.active_alert.is_some() && hit != Hit::DismissAlert {
            return false;
        }
        match hit {
            Hit::Prev => self.shift_period(-1),
            Hit::Next => self.shift_period(1),
            Hit::Today => self.focus_date = Utc::now().date_naive(),
            Hit::View(mode) => self.view = mode,
            Hit::New => self.open_new_event(),
            Hit::Edit => self.open_edit_selected(),
            Hit::Delete => self.ask_delete(),
            Hit::MoveEarlier => self.move_selected_event(-1),
            Hit::MoveLater => self.move_selected_event(1),
            Hit::Search => {
                self.screen = Screen::Search;
                self.search_query.clear();
            }
            Hit::Sync => self.start_sync(),
            Hit::Save => {
                if storage::save_store(&self.store).is_ok() {
                    self.status_message = "Saved.".into();
                    self.dirty = false;
                } else {
                    self.status_message = "Save failed.".into();
                }
            }
            Hit::Help => {
                self.screen = Screen::Status;
                self.status_message = help_text();
            }
            Hit::Quit => return true,
            Hit::Day(day) => {
                self.focus_date = day;
                self.selected_event = self.store.events_on(day).first().map(|e| e.id);
                if double {
                    self.view = ViewMode::Day;
                }
            }
            Hit::Event(id, day) => {
                self.focus_date = day;
                self.selected_event = Some(id);
                if double {
                    self.open_edit_selected();
                }
            }
            Hit::Field(field) => self.draft.field = field,
            Hit::ToggleAllDay => self.draft.all_day = !self.draft.all_day,
            Hit::Commit => {
                let _ = self.commit_draft();
            }
            Hit::Cancel => {
                if self.screen != Screen::Calendar {
                    self.screen = Screen::Calendar;
                }
            }
            Hit::SearchResult(id) => {
                if let Some(event) = self.store.events.iter().find(|e| e.id == id) {
                    self.selected_event = Some(id);
                    self.focus_date = event.sort_key().0;
                }
                self.screen = Screen::Calendar;
            }
            Hit::DismissAlert => self.active_alert = None,
            Hit::ConfirmDelete => self.delete_confirmed(),
            Hit::KeepEvent => self.confirm_delete = None,
        }
        false
    }

    /// Move the visible period: a month in the month view, a week in the week view, a day in
    /// the day view.
    pub fn shift_period(&mut self, direction: i32) {
        self.focus_date = match self.view {
            ViewMode::Month => {
                let months = Months::new(1);
                if direction < 0 {
                    self.focus_date.checked_sub_months(months)
                } else {
                    self.focus_date.checked_add_months(months)
                }
                .unwrap_or(self.focus_date)
            }
            ViewMode::Week => self.focus_date + Duration::days(7 * i64::from(direction)),
            ViewMode::Day => self.focus_date + Duration::days(i64::from(direction)),
        };
    }

    fn ask_delete(&mut self) {
        if self.selected_event.is_some() {
            self.confirm_delete = self.selected_event;
        } else {
            self.status_message = "Select an event first.".into();
        }
    }

    fn delete_confirmed(&mut self) {
        let Some(id) = self.confirm_delete.take() else {
            return;
        };
        if self.store.delete_event(id) {
            self.dirty = true;
            self.selected_event = None;
            self.status_message = "Event deleted.".into();
        }
    }

    fn navigate_prev(&mut self) {
        match self.view {
            ViewMode::Month => self.focus_date -= Duration::days(1),
            ViewMode::Week => self.focus_date -= Duration::days(7),
            ViewMode::Day => self.focus_date -= Duration::days(1),
        }
    }

    fn navigate_next(&mut self) {
        match self.view {
            ViewMode::Month => self.focus_date += Duration::days(1),
            ViewMode::Week => self.focus_date += Duration::days(7),
            ViewMode::Day => self.focus_date += Duration::days(1),
        }
    }

    fn navigate_days(&mut self, delta: i64) {
        self.focus_date += Duration::days(delta);
    }

    fn move_selection(&mut self, delta_days: i64) {
        self.focus_date += Duration::days(delta_days);
    }

    fn open_new_event(&mut self) {
        self.draft = EventDraft {
            date: self.focus_date,
            id: None,
            ..Default::default()
        };
        self.screen = Screen::EventEditor;
    }

    fn open_edit_selected(&mut self) {
        let Some(id) = self.selected_event else {
            self.open_new_event();
            return;
        };
        let Some(event) = self.store.events.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        self.draft = EventDraft::from_event(&event);
        self.screen = Screen::EventEditor;
    }

    fn commit_draft(&mut self) -> Result<()> {
        if self.draft.title.trim().is_empty() {
            self.status_message = "Title required.".into();
            return Ok(());
        }
        let cal_id = self
            .store
            .primary_calendar_id()
            .ok_or_else(|| Error::Other("no calendar".into()))?;

        let mut event = self.draft.to_event(cal_id)?;
        if let Some(id) = self.draft.id {
            event.id = id;
        }
        self.store.upsert_event(event);
        self.dirty = true;
        self.screen = Screen::Calendar;
        Ok(())
    }

    pub fn title(&self) -> String {
        match self.view {
            ViewMode::Month => format!(
                "{} {}",
                month_name(self.focus_date.month()),
                self.focus_date.year()
            ),
            ViewMode::Week => format!(
                "Week of {}",
                week_start(self.focus_date).format("%b %d, %Y")
            ),
            ViewMode::Day => self.focus_date.format("%A, %b %d, %Y").to_string(),
        }
    }

    pub fn month_cells(&self) -> Vec<NaiveDate> {
        let anchor = month_grid_anchor(self.focus_date);
        (0..42).map(|i| anchor + Duration::days(i)).collect()
    }

    pub fn week_days(&self) -> Vec<NaiveDate> {
        let start = week_start(self.focus_date);
        (0..7).map(|i| start + Duration::days(i)).collect()
    }

    pub fn occurrences_on(&self, day: NaiveDate) -> Vec<NaiveDate> {
        let mut days = Vec::new();
        for event in &self.store.events {
            if event.recurrence.is_some() {
                days.extend(expand_occurrences(event, day, day));
            } else if event.touches_date(day) {
                days.push(day);
            }
        }
        days.sort();
        days.dedup();
        days
    }

    fn poll_reminders(&mut self) {
        let now = Utc::now();
        for due in self.reminder_scheduler.tick(&self.store, now) {
            self.status_message = format!("Reminder: {}", due.title);
            self.active_alert = Some(due);
        }
    }

    fn move_selected_event(&mut self, delta_days: i64) {
        let Some(id) = self.selected_event else {
            return;
        };
        if self.store.move_event_day(id, delta_days).is_ok() {
            self.dirty = true;
            self.focus_date += Duration::days(delta_days);
        }
    }

    fn start_sync(&mut self) {
        if self.sync_job.is_some() {
            self.status_message = "Sync already running.".into();
            return;
        }
        self.provider_state = ConnectionState::Connecting;
        self.status_message = "Syncing…".into();
        self.sync_job = Some(sync::spawn_configured_sync(self.store.clone()));
    }

    fn poll_sync(&mut self) {
        let msg = {
            let Some(job) = self.sync_job.as_ref() else {
                return;
            };
            let Some(msg) = job.poll() else {
                return;
            };
            msg
        };
        match msg {
            SyncMessage::Progress(text) => self.status_message = text,
            SyncMessage::Finished { result, store } => {
                self.sync_job = None;
                match result {
                    Ok(()) => {
                        self.store.merge_remote(store);
                        self.dirty = true;
                        self.provider_state = ConnectionState::Connected;
                        self.status_message = "Sync applied to local calendar.".into();
                    }
                    Err(e) => {
                        self.provider_state = ConnectionState::Error(e.to_string());
                        self.status_message = format!("Sync failed: {e}");
                    }
                }
            }
        }
    }
}

/// Letters that are also shortcuts on the calendar arrive as actions; in a text field they are
/// just letters.
fn text_key(action: KeyAction) -> KeyAction {
    match action {
        KeyAction::Today => KeyAction::Char('t'),
        KeyAction::ViewMonth => KeyAction::Char('m'),
        KeyAction::ViewWeek => KeyAction::Char('w'),
        KeyAction::ViewDay => KeyAction::Char('d'),
        other => other,
    }
}

impl EditorField {
    fn next(self) -> Self {
        use EditorField::*;
        match self {
            Title => Description,
            Description => Location,
            Location => Date,
            Date => Start,
            Start => End,
            End => Recurrence,
            Recurrence => Reminder,
            Reminder => Title,
        }
    }
}

impl EventDraft {
    fn from_event(event: &Event) -> Self {
        let (date, start_time, end_time, all_day) = match (&event.start, &event.end) {
            (EventTime::AllDay { date }, _) => (*date, NaiveTime::MIN, NaiveTime::MIN, true),
            (EventTime::Timed { start, .. }, EventTime::Timed { end, .. }) => {
                let start = start.with_timezone(&Local);
                let end = end.with_timezone(&Local);
                (start.date_naive(), start.time(), end.time(), false)
            }
            _ => (
                Utc::now().date_naive(),
                NaiveTime::MIN,
                NaiveTime::MIN,
                false,
            ),
        };
        Self {
            id: Some(event.id),
            title: event.title.clone(),
            description: event.description.clone().unwrap_or_default(),
            location: event.location.clone().unwrap_or_default(),
            all_day,
            date,
            start_time,
            end_time,
            recurrence: event
                .recurrence
                .as_ref()
                .map(|r| match r {
                    Recurrence::RRule(s) => s.clone(),
                })
                .unwrap_or_default(),
            reminder_minutes: event.reminders.first().map(|r| r.minutes_before),
            field: EditorField::Title,
        }
    }

    fn push_char(&mut self, c: char) {
        match self.field {
            EditorField::Title => self.title.push(c),
            EditorField::Description => self.description.push(c),
            EditorField::Location => self.location.push(c),
            EditorField::Date => self.edit_date(c),
            EditorField::Start => Self::edit_time_field(&mut self.start_time, c),
            EditorField::End => Self::edit_time_field(&mut self.end_time, c),
            EditorField::Recurrence => self.recurrence.push(c),
            EditorField::Reminder => self.edit_reminder(c),
        }
    }

    fn edit_reminder(&mut self, c: char) {
        if c.is_ascii_digit() {
            let digit = c.to_digit(10).unwrap_or(0) as i64;
            let base = self.reminder_minutes.unwrap_or(0);
            self.reminder_minutes = Some(base.saturating_mul(10).saturating_add(digit));
        }
    }

    fn edit_date(&mut self, c: char) {
        if !c.is_ascii_digit() {
            return;
        }
        let s = format!("{}{}", self.date.format("%Y%m%d"), c);
        if s.len() > 8 {
            return;
        }
        if let Ok(d) = NaiveDate::parse_from_str(&s, "%Y%m%d") {
            self.date = d;
        }
    }

    fn pop_char(&mut self) {
        match self.field {
            EditorField::Title => {
                self.title.pop();
            }
            EditorField::Description => {
                self.description.pop();
            }
            EditorField::Location => {
                self.location.pop();
            }
            EditorField::Recurrence => {
                self.recurrence.pop();
            }
            EditorField::Reminder => {
                self.reminder_minutes = None;
            }
            _ => {}
        }
    }

    fn edit_time_field(time: &mut NaiveTime, c: char) {
        if !c.is_ascii_digit() {
            return;
        }
        let digit = c.to_digit(10).unwrap_or(0);
        let h = time.hour();
        let m = time.minute();
        let combined = (h * 100 + m) * 10 + digit;
        let nh = (combined / 100) % 100;
        let nm = combined % 100;
        if let Some(t) = NaiveTime::from_hms_opt(nh.min(23), nm.min(59), 0) {
            *time = t;
        }
    }

    fn to_event(&self, calendar_id: Uuid) -> Result<Event> {
        let mut event = if self.all_day {
            Event::new_all_day(calendar_id, self.title.trim(), self.date)
        } else {
            let start = self
                .date
                .and_time(self.start_time)
                .and_local_timezone(Local)
                .single()
                .ok_or_else(|| Error::Other("invalid start time".into()))?
                .with_timezone(&Utc);
            let end = self
                .date
                .and_time(self.end_time)
                .and_local_timezone(Local)
                .single()
                .ok_or_else(|| Error::Other("invalid end time".into()))?
                .with_timezone(&Utc);
            Event::new_timed(calendar_id, self.title.trim(), start, end)
        };
        event.title = self.title.trim().into();
        event.description = (!self.description.is_empty()).then(|| self.description.clone());
        event.location = (!self.location.is_empty()).then(|| self.location.clone());
        event.recurrence = if self.recurrence.trim().is_empty() {
            None
        } else {
            Some(Recurrence::RRule(self.recurrence.trim().into()))
        };
        event.reminders = self
            .reminder_minutes
            .map(|m| vec![Reminder { minutes_before: m }])
            .unwrap_or_default();
        Ok(event)
    }
}

impl EditorField {
    pub fn prev_field(self) -> Self {
        use EditorField::*;
        match self {
            Title => Reminder,
            Description => Title,
            Location => Description,
            Date => Location,
            Start => Date,
            End => Start,
            Recurrence => End,
            Reminder => Recurrence,
        }
    }
}

fn month_name(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

fn help_text() -> String {
    "Ctrl+Q quit · t today · ◀▶/arrows navigate · Ctrl+←/→ move event · m/w/d views · Ctrl+N/E · Shift+Del delete · Ctrl+F search · Ctrl+S save · Ctrl+Y Google check · reminders in-app".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::load().expect("app");
        app.store = CalendarStore::default_local();
        app.focus_date = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        app
    }

    #[test]
    fn period_buttons_move_a_month_a_week_or_a_day() {
        let mut a = app();
        a.shift_period(1);
        assert_eq!(a.focus_date, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
        a.view = ViewMode::Week;
        a.shift_period(-1);
        assert_eq!(a.focus_date, NaiveDate::from_ymd_opt(2026, 2, 21).unwrap());
        a.view = ViewMode::Day;
        a.shift_period(1);
        assert_eq!(a.focus_date, NaiveDate::from_ymd_opt(2026, 2, 22).unwrap());
    }

    #[test]
    fn shortcut_letters_type_into_a_title() {
        let mut a = app();
        a.open_new_event();
        for c in "Meet wed at 3".chars() {
            let action = match c {
                't' => KeyAction::Today,
                'm' => KeyAction::ViewMonth,
                'w' => KeyAction::ViewWeek,
                'd' => KeyAction::ViewDay,
                other => KeyAction::Char(other),
            };
            a.handle_key(action).unwrap();
        }
        assert_eq!(a.draft.title, "Meet wed at 3");
        a.handle_key(KeyAction::Backspace).unwrap();
        assert_eq!(a.draft.title, "Meet wed at ");
    }

    #[test]
    fn deleting_asks_first() {
        let mut a = app();
        let id = a.store.primary_calendar_id().unwrap();
        let event = crate::model::Event::new_all_day(id, "Trip", a.focus_date);
        let event_id = event.id;
        a.store.upsert_event(event);
        a.selected_event = Some(event_id);
        a.run_hit(Hit::Delete, false);
        assert_eq!(a.confirm_delete, Some(event_id));
        assert_eq!(a.store.events.len(), 1);
        a.run_hit(Hit::ConfirmDelete, false);
        assert!(a.store.events.is_empty());
    }
}
