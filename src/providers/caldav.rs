use async_trait::async_trait;
use reqwest::Client;

use crate::error::{Error, Result};
use crate::model::CalendarStore;
use crate::providers::{CalendarProvider, ConnectionState};

/// Generic CalDAV provider (Google Calendar CalDAV, iCloud, Apple, etc.).
pub struct CalDavProvider {
    http: Client,
    server: String,
    username: String,
    password: String,
    state: ConnectionState,
    label: String,
}

impl CalDavProvider {
    pub fn from_env(label: impl Into<String>) -> Result<Self> {
        let server = std::env::var("CALENDAR_CALDAV_URL")
            .map_err(|_| Error::Auth("set CALENDAR_CALDAV_URL".into()))?;
        let username = std::env::var("CALENDAR_CALDAV_USERNAME")
            .map_err(|_| Error::Auth("set CALENDAR_CALDAV_USERNAME".into()))?;
        let password = std::env::var("CALENDAR_CALDAV_PASSWORD")
            .map_err(|_| Error::Auth("set CALENDAR_CALDAV_PASSWORD".into()))?;
        Ok(Self {
            http: Client::new(),
            server,
            username,
            password,
            state: ConnectionState::Disconnected,
            label: label.into(),
        })
    }

    /// Google Calendar CalDAV endpoint helper.
    pub fn google_caldav(username: impl Into<String>, app_password: impl Into<String>) -> Self {
        Self {
            http: Client::new(),
            server: "https://apidata.googleusercontent.com/caldav/v2/".into(),
            username: username.into(),
            password: app_password.into(),
            state: ConnectionState::Disconnected,
            label: "Google CalDAV".into(),
        }
    }
}

#[async_trait]
impl CalendarProvider for CalDavProvider {
    fn name(&self) -> &str {
        &self.label
    }

    fn connection_state(&self) -> ConnectionState {
        self.state.clone()
    }

    async fn connect(&mut self) -> Result<()> {
        self.state = ConnectionState::Connecting;
        let response = self
            .http
            .request(
                reqwest::Method::from_bytes(b"PROPFIND").unwrap(),
                &self.server,
            )
            .basic_auth(&self.username, Some(&self.password))
            .header("Depth", "0")
            .body(propfind_body())
            .send()
            .await
            .map_err(|e| Error::Provider(e.to_string()))?;

        if response.status().is_success() {
            self.state = ConnectionState::Connected;
            Ok(())
        } else {
            let msg = format!("CalDAV PROPFIND failed: {}", response.status());
            self.state = ConnectionState::Error(msg.clone());
            Err(Error::Provider(msg))
        }
    }

    async fn sync(&mut self, _store: &mut CalendarStore) -> Result<()> {
        // Full CalDAV sync (calendar-home-set, calendar-query) is provider-specific;
        // connection verification is implemented; extend with REPORT parsing as needed.
        self.connect().await?;
        Ok(())
    }
}

fn propfind_body() -> &'static str {
    r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:">
  <D:prop>
    <D:current-user-principal />
  </D:prop>
</D:propfind>"#
}
