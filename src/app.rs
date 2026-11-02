use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, Timelike, Utc};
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
use crate::ui::layout::{ToolbarHit, ToolbarLayout};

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
    month_layout: ui::layout::MonthLayout,
    toolbar: ToolbarLayout,
    reminder_scheduler: ReminderScheduler,
    pub active_alert: Option<DueReminder>,
    color_cap: ColorCapability,
    sync_job: Option<SyncHandle>,
}

impl App {
    pub fn set_month_layout(&mut self, layout: ui::layout::MonthLayout) {
        self.month_layout = layout;
    }

    pub fn month_layout_mut(&mut self) -> &mut ui::layout::MonthLayout {
        &mut self.month_layout
    }

    pub fn toolbar_mut(&mut self) -> &mut ToolbarLayout {
        &mut self.toolbar
    }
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
            month_layout: ui::layout::MonthLayout::default(),
            toolbar: ToolbarLayout::default(),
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
                self.navigate_days(lines as i64);
                Ok(false)
            }
            InputEvent::MouseClick { x, y } => {
                self.handle_mouse(x, y);
                Ok(false)
            }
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
            KeyAction::DeleteEvent => self.delete_selected(),
            KeyAction::Search => {
                self.screen = Screen::Search;
                self.search_query.clear();
            }
            KeyAction::ViewMonth => self.view = ViewMode::Month,
            KeyAction::ViewWeek => self.view = ViewMode::Week,
            KeyAction::ViewDay => self.view = ViewMode::Day,
            KeyAction::Today => self.focus_date = Utc::now().date_naive(),
            KeyAction::Char('[') => self.navigate_prev(),
            KeyAction::Char(']') => self.navigate_next(),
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
        match action {
            KeyAction::Cancel | KeyAction::Quit => self.screen = Screen::Calendar,
            KeyAction::Confirm => {
                if let Some(first) = self.store.search(&self.search_query).first() {
                    self.selected_event = Some(first.id);
                    self.focus_date = first.sort_key().0;
                }
                self.screen = Screen::Calendar;
            }
            KeyAction::Char(c) => self.search_query.push(c),
            KeyAction::DeleteEvent => {
                self.search_query.pop();
            }
            _ => {}
        }
        Ok(false)
    }

    fn handle_editor_key(&mut self, action: KeyAction) -> Result<bool> {
        match action {
            KeyAction::Cancel => self.screen = Screen::Calendar,
            KeyAction::Confirm => self.commit_draft()?,
            KeyAction::NextField => self.draft.field = self.draft.field.next(),
            KeyAction::PrevField => self.draft.field = self.draft.field.prev_field(),
            KeyAction::Char(c) => {
                if c == 'a' {
                    self.draft.all_day = !self.draft.all_day;
                } else {
                    self.draft.push_char(c);
                }
            }
            KeyAction::DeleteEvent => {
                self.draft.pop_char();
            }
            _ => {}
        }
        Ok(false)
    }

    fn handle_mouse(&mut self, x: u16, y: u16) {
        if let Some(hit) = self.toolbar.hit(x, y) {
            match hit {
                ToolbarHit::Prev => self.navigate_prev(),
                ToolbarHit::Next => self.navigate_next(),
                ToolbarHit::Today => self.focus_date = Utc::now().date_naive(),
                ToolbarHit::ViewMonth => self.view = ViewMode::Month,
                ToolbarHit::ViewWeek => self.view = ViewMode::Week,
                ToolbarHit::ViewDay => self.view = ViewMode::Day,
            }
            return;
        }
        if self.view != ViewMode::Month {
            return;
        }
        if let Some(day) = self.month_layout.cell_at(x, y) {
            self.focus_date = day;
            let events = self.store.events_on(day);
            self.selected_event = events.first().map(|e| e.id);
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

    fn delete_selected(&mut self) {
        if let Some(id) = self.selected_event {
            if self.store.delete_event(id) {
                self.dirty = true;
                self.selected_event = None;
            }
        }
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
