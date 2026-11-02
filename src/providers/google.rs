use async_trait::async_trait;
use oauth2::basic::BasicClient;
use oauth2::{AuthUrl, ClientId, ClientSecret, RedirectUrl, Scope, TokenUrl};
use reqwest::Client;
use serde::Deserialize;
use url::Url;

use crate::error::{Error, Result};
use crate::model::{Calendar, CalendarColor, CalendarSource, CalendarStore, Event};
use crate::providers::{CalendarProvider, ConnectionState};

const SERVICE_NAME: &str = "calendar-rs";
const GOOGLE_ACCOUNT: &str = "google-oauth";

/// Google Calendar integration via OAuth 2.0 and Calendar API v3.
pub struct GoogleProvider {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    http: Client,
    state: ConnectionState,
    account_label: String,
}

#[derive(Debug, Deserialize)]
struct GoogleCalendarList {
    items: Option<Vec<GoogleCalendarItem>>,
}

#[derive(Debug, Deserialize)]
struct GoogleCalendarItem {
    id: String,
    summary: Option<String>,
    background_color: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoogleEventsList {
    items: Option<Vec<GoogleEventItem>>,
}

#[derive(Debug, Deserialize)]
struct GoogleEventItem {
    #[allow(dead_code)]
    id: String,
    summary: Option<String>,
    description: Option<String>,
    location: Option<String>,
    start: GoogleEventTime,
    end: GoogleEventTime,
}

#[derive(Debug, Deserialize)]
struct GoogleEventTime {
    date: Option<String>,
    date_time: Option<String>,
}

impl GoogleProvider {
    pub fn from_env() -> Result<Self> {
        let client_id = std::env::var("CALENDAR_GOOGLE_CLIENT_ID")
            .map_err(|_| Error::Auth("set CALENDAR_GOOGLE_CLIENT_ID".into()))?;
        let client_secret = std::env::var("CALENDAR_GOOGLE_CLIENT_SECRET")
            .map_err(|_| Error::Auth("set CALENDAR_GOOGLE_CLIENT_SECRET".into()))?;
        let redirect = std::env::var("CALENDAR_GOOGLE_REDIRECT_URI")
            .unwrap_or_else(|_| "http://127.0.0.1:14563/callback".into());

        Ok(Self {
            client_id,
            client_secret,
            redirect_uri: redirect,
            http: Client::new(),
            state: ConnectionState::Disconnected,
            account_label: "Google".into(),
        })
    }

    pub fn authorization_url(&self) -> Result<(Url, oauth2::CsrfToken)> {
        let auth_url = AuthUrl::new("https://accounts.google.com/o/oauth2/v2/auth".into())
            .map_err(|e| Error::Auth(e.to_string()))?;
        let token_url = TokenUrl::new("https://oauth2.googleapis.com/token".into())
            .map_err(|e| Error::Auth(e.to_string()))?;
        let client = BasicClient::new(ClientId::new(self.client_id.clone()))
            .set_client_secret(ClientSecret::new(self.client_secret.clone()))
            .set_auth_uri(auth_url)
            .set_token_uri(token_url)
            .set_redirect_uri(
                RedirectUrl::new(self.redirect_uri.clone())
                    .map_err(|e| Error::Auth(e.to_string()))?,
            );
        Ok(client
            .authorize_url(oauth2::CsrfToken::new_random)
            .add_scope(Scope::new(
                "https://www.googleapis.com/auth/calendar.readonly".into(),
            ))
            .url())
    }

    fn load_token(&self) -> Result<oauth2::AccessToken> {
        let entry = keyring::Entry::new(SERVICE_NAME, GOOGLE_ACCOUNT)
            .map_err(|e| Error::Auth(e.to_string()))?;
        let secret = entry
            .get_password()
            .map_err(|e| Error::Auth(format!("no stored token: {e}")))?;
        Ok(oauth2::AccessToken::new(secret))
    }

    #[allow(dead_code)]
    fn store_token(&self, token: &oauth2::AccessToken) -> Result<()> {
        let entry = keyring::Entry::new(SERVICE_NAME, GOOGLE_ACCOUNT)
            .map_err(|e| Error::Auth(e.to_string()))?;
        entry
            .set_password(token.secret())
            .map_err(|e| Error::Auth(e.to_string()))
    }
}

#[async_trait]
impl CalendarProvider for GoogleProvider {
    fn name(&self) -> &str {
        "Google Calendar"
    }

    fn connection_state(&self) -> ConnectionState {
        self.state.clone()
    }

    async fn connect(&mut self) -> Result<()> {
        self.state = ConnectionState::Connecting;
        match self.load_token() {
            Ok(_) => {
                self.state = ConnectionState::Connected;
                Ok(())
            }
            Err(e) => {
                self.state = ConnectionState::Error(e.to_string());
                Err(e)
            }
        }
    }

    async fn sync(&mut self, store: &mut CalendarStore) -> Result<()> {
        let token = self.load_token()?;
        self.state = ConnectionState::Connected;

        let list: GoogleCalendarList = self
            .http
            .get("https://www.googleapis.com/calendar/v3/users/me/calendarList")
            .bearer_auth(token.secret())
            .send()
            .await
            .map_err(|e| Error::Provider(e.to_string()))?
            .error_for_status()
            .map_err(|e| Error::Provider(e.to_string()))?
            .json()
            .await
            .map_err(|e| Error::Provider(e.to_string()))?;

        for item in list.items.unwrap_or_default() {
            let cal_id = upsert_google_calendar(store, &self.account_label, &item);
            sync_calendar_events(self, store, &token, cal_id, &item.id).await?;
        }

        Ok(())
    }
}

async fn sync_calendar_events(
    provider: &GoogleProvider,
    store: &mut CalendarStore,
    token: &oauth2::AccessToken,
    calendar_id: uuid::Uuid,
    remote_id: &str,
) -> Result<()> {
    let url = format!(
        "https://www.googleapis.com/calendar/v3/calendars/{}/events",
        urlencoding_path(remote_id)
    );
    let events: GoogleEventsList = provider
        .http
        .get(url)
        .bearer_auth(token.secret())
        .send()
        .await
        .map_err(|e| Error::Provider(e.to_string()))?
        .error_for_status()
        .map_err(|e| Error::Provider(e.to_string()))?
        .json()
        .await
        .map_err(|e| Error::Provider(e.to_string()))?;

    for item in events.items.unwrap_or_default() {
        if let Some(event) = map_google_event(calendar_id, item) {
            store.upsert_event(event);
        }
    }
    Ok(())
}

fn upsert_google_calendar(
    store: &mut CalendarStore,
    account_id: &str,
    item: &GoogleCalendarItem,
) -> uuid::Uuid {
    if let Some(existing) = store.calendars.iter().find(|c| {
        matches!(
            &c.source,
            CalendarSource::Google { remote_id, .. } if remote_id == &item.id
        )
    }) {
        return existing.id;
    }
    let color =
        parse_hex_color(item.background_color.as_deref()).unwrap_or_else(CalendarColor::steel);
    let cal = Calendar {
        id: uuid::Uuid::new_v4(),
        name: item.summary.clone().unwrap_or_else(|| item.id.clone()),
        color,
        source: CalendarSource::Google {
            account_id: account_id.to_string(),
            remote_id: item.id.clone(),
        },
        enabled: true,
    };
    let id = cal.id;
    store.calendars.push(cal);
    id
}

fn map_google_event(calendar_id: uuid::Uuid, item: GoogleEventItem) -> Option<Event> {
    use crate::model::EventTime;
    use chrono::Utc;

    let title = item.summary.unwrap_or_else(|| "(no title)".into());
    let start = parse_google_time(&item.start)?;
    let end = parse_google_time(&item.end).unwrap_or_else(|| start.clone());

    let (start, end) = match (start, end) {
        (GoogleParsedTime::AllDay(s), GoogleParsedTime::AllDay(e)) => {
            (EventTime::AllDay { date: s }, EventTime::AllDay { date: e })
        }
        (GoogleParsedTime::Timed(s), GoogleParsedTime::Timed(e)) => (
            EventTime::Timed { start: s, end: e },
            EventTime::Timed { start: s, end: e },
        ),
        _ => return None,
    };

    let now = Utc::now();
    Some(Event {
        id: uuid::Uuid::new_v4(),
        calendar_id,
        title,
        description: item.description,
        location: item.location,
        start,
        end,
        recurrence: None,
        reminders: Vec::new(),
        external_id: Some(item.id),
        created_at: now,
        updated_at: now,
    })
}

#[derive(Clone)]
enum GoogleParsedTime {
    AllDay(chrono::NaiveDate),
    Timed(chrono::DateTime<chrono::Utc>),
}

fn parse_google_time(t: &GoogleEventTime) -> Option<GoogleParsedTime> {
    use chrono::{DateTime, NaiveDate, Utc};
    if let Some(d) = &t.date {
        let date = NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()?;
        return Some(GoogleParsedTime::AllDay(date));
    }
    let dt = t.date_time.as_ref()?;
    let parsed = DateTime::parse_from_rfc3339(dt).ok()?.with_timezone(&Utc);
    Some(GoogleParsedTime::Timed(parsed))
}

fn parse_hex_color(raw: Option<&str>) -> Option<CalendarColor> {
    let s = raw?;
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(CalendarColor { r, g, b })
}

fn urlencoding_path(id: &str) -> String {
    url::form_urlencoded::byte_serialize(id.as_bytes()).collect()
}
