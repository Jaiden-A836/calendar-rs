use async_trait::async_trait;
use reqwest::Client;

use crate::error::{Error, Result};
use crate::model::{Calendar, CalendarColor, CalendarSource, CalendarStore};
use crate::providers::{CalendarProvider, ConnectionState};
use crate::storage::ics::import_ics_text;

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

    async fn propfind(&self, url: &str, depth: &str, body: &str) -> Result<String> {
        let response = self
            .http
            .request(reqwest::Method::from_bytes(b"PROPFIND").unwrap(), url)
            .basic_auth(&self.username, Some(&self.password))
            .header("Depth", depth)
            .header("Content-Type", "application/xml; charset=utf-8")
            .body(body.to_string())
            .send()
            .await
            .map_err(|e| Error::Provider(e.to_string()))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|e| Error::Provider(e.to_string()))?;
        if !status.is_success() && status.as_u16() != 207 {
            return Err(Error::Provider(format!("CalDAV PROPFIND {status}: {text}")));
        }
        Ok(text)
    }

    async fn report(&self, url: &str, body: &str) -> Result<String> {
        let response = self
            .http
            .request(reqwest::Method::from_bytes(b"REPORT").unwrap(), url)
            .basic_auth(&self.username, Some(&self.password))
            .header("Depth", "1")
            .header("Content-Type", "application/xml; charset=utf-8")
            .body(body.to_string())
            .send()
            .await
            .map_err(|e| Error::Provider(e.to_string()))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|e| Error::Provider(e.to_string()))?;
        if !status.is_success() && status.as_u16() != 207 {
            return Err(Error::Provider(format!("CalDAV REPORT {status}")));
        }
        Ok(text)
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
        match self.propfind(&self.server, "0", propfind_principal()).await {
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
        self.connect().await?;
        let principal_xml = self
            .propfind(&self.server, "0", propfind_principal())
            .await?;
        let principal = first_href_for(&principal_xml, "current-user-principal")
            .map(|href| resolve_url(&self.server, &href))
            .unwrap_or_else(|| self.server.clone());

        let home_xml = self.propfind(&principal, "0", propfind_home()).await?;
        let home = first_href_for(&home_xml, "calendar-home-set")
            .map(|href| resolve_url(&principal, &href))
            .unwrap_or(principal);

        let list_xml = self.propfind(&home, "1", propfind_calendars()).await?;
        let mut hrefs = hrefs_in(&list_xml);
        if hrefs.is_empty() {
            hrefs.push(home.clone());
        }

        for href in hrefs {
            let url = resolve_url(&home, &href);
            if url.trim_end_matches('/') == home.trim_end_matches('/')
                && hrefs_in(&list_xml).len() > 1
            {
                continue;
            }
            let name = display_name_near(&list_xml, &href).unwrap_or_else(|| "CalDAV".into());
            let cal_id = upsert_caldav_calendar(store, &self.label, &url, &name);
            let report = self.report(&url, calendar_query()).await?;
            for blob in calendar_data_blobs(&report) {
                import_ics_text(store, &blob, cal_id)?;
            }
        }
        Ok(())
    }
}

fn upsert_caldav_calendar(
    store: &mut CalendarStore,
    account_id: &str,
    href: &str,
    name: &str,
) -> uuid::Uuid {
    if let Some(existing) = store
        .calendars
        .iter()
        .find(|c| matches!(&c.source, CalendarSource::CalDav { href: h, .. } if h == href))
    {
        return existing.id;
    }
    let cal = Calendar {
        id: uuid::Uuid::new_v4(),
        name: name.to_string(),
        color: CalendarColor::steel(),
        source: CalendarSource::CalDav {
            account_id: account_id.to_string(),
            href: href.to_string(),
        },
        enabled: true,
    };
    let id = cal.id;
    store.calendars.push(cal);
    id
}

fn propfind_principal() -> &'static str {
    r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:"><D:prop><D:current-user-principal/></D:prop></D:propfind>"#
}

fn propfind_home() -> &'static str {
    r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop><C:calendar-home-set/></D:prop>
</D:propfind>"#
}

fn propfind_calendars() -> &'static str {
    r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop><D:displayname/><D:resourcetype/><C:supported-calendar-component-set/></D:prop>
</D:propfind>"#
}

fn calendar_query() -> &'static str {
    r#"<?xml version="1.0" encoding="utf-8" ?>
<C:calendar-query xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop><C:calendar-data/></D:prop>
  <C:filter>
    <C:comp-filter name="VCALENDAR">
      <C:comp-filter name="VEVENT"/>
    </C:comp-filter>
  </C:filter>
</C:calendar-query>"#
}

fn first_href_for(xml: &str, parent_tag: &str) -> Option<String> {
    let lower = xml.to_ascii_lowercase();
    let tag = parent_tag.to_ascii_lowercase();
    let start = lower.find(&tag)?;
    let slice = &xml[start..];
    let end = slice
        .to_ascii_lowercase()
        .find(&format!("/{tag}"))
        .unwrap_or(slice.len());
    hrefs_in(&slice[..end]).into_iter().next()
}

fn hrefs_in(xml: &str) -> Vec<String> {
    let lower = xml.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut search = 0;
    while let Some(rel) = lower[search..].find("href>") {
        let abs = search + rel;
        if abs > 0 && xml.as_bytes().get(abs - 1) == Some(&b'/') {
            search = abs + 5;
            continue;
        }
        let content_start = abs + 5;
        let Some(close) = lower[content_start..].find("</") else {
            break;
        };
        let value = xml[content_start..content_start + close].trim();
        if !value.is_empty() {
            out.push(unescape_xml(value));
        }
        search = content_start + close;
    }
    out
}

fn display_name_near(xml: &str, href: &str) -> Option<String> {
    let idx = xml.find(href)?;
    let window = &xml[idx..xml.len().min(idx + 800)];
    let lower = window.to_ascii_lowercase();
    let start = lower.find("<displayname")?;
    let gt = window[start..].find('>')? + start + 1;
    let end = lower[gt..].find("</displayname>")? + gt;
    let name = unescape_xml(window[gt..end].trim());
    (!name.is_empty()).then_some(name)
}

pub fn calendar_data_blobs(xml: &str) -> Vec<String> {
    let lower = xml.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut search = 0;
    while let Some(rel) = lower[search..].find("calendar-data") {
        let abs = search + rel;
        let Some(gt) = xml[abs..].find('>') else {
            break;
        };
        let content_start = abs + gt + 1;
        let rest_lower = lower[content_start..].to_string();
        let Some(close) = rest_lower.find("</") else {
            break;
        };
        let raw = xml[content_start..content_start + close].trim();
        let text = unescape_xml(raw);
        if text.contains("BEGIN:VCALENDAR") {
            out.push(text);
        }
        search = content_start + close;
    }
    out
}

fn unescape_xml(value: &str) -> String {
    value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#13;", "\r")
        .replace("&#10;", "\n")
}

fn resolve_url(base: &str, href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") {
        return href.to_string();
    }
    if href.starts_with('/') {
        if let Ok(url) = reqwest::Url::parse(base) {
            if let Some(origin) = url.host_str() {
                let scheme = url.scheme();
                return format!("{scheme}://{origin}{href}");
            }
        }
    }
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        href.trim_start_matches('/')
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_calendar_data() {
        let xml = r#"<cal:calendar-data>BEGIN:VCALENDAR&#13;END:VCALENDAR</cal:calendar-data>"#;
        let blobs = calendar_data_blobs(xml);
        assert_eq!(blobs.len(), 1);
        assert!(blobs[0].contains("BEGIN:VCALENDAR"));
    }

    #[test]
    fn finds_principal_href() {
        let xml = r#"<D:current-user-principal><D:href>/principals/user/</D:href></D:current-user-principal>"#;
        assert_eq!(
            first_href_for(xml, "current-user-principal").as_deref(),
            Some("/principals/user/")
        );
    }
}
