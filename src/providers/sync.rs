use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tokio::runtime::Runtime;

use crate::error::{Error, Result};
use crate::model::CalendarStore;
use crate::providers::caldav::CalDavProvider;
use crate::providers::google::GoogleProvider;
use crate::providers::CalendarProvider;

pub enum SyncMessage {
    Finished {
        result: Result<()>,
        store: CalendarStore,
    },
    Progress(String),
}

pub struct SyncHandle {
    rx: mpsc::Receiver<SyncMessage>,
}

impl SyncHandle {
    pub fn poll(&self) -> Option<SyncMessage> {
        self.rx.try_recv().ok()
    }
}

pub fn spawn_sync<P>(mut provider: P, mut store: CalendarStore) -> SyncHandle
where
    P: CalendarProvider + 'static,
{
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let rt = Runtime::new().expect("tokio runtime");
        let result = rt.block_on(async {
            tx.send(SyncMessage::Progress(format!(
                "Syncing {}…",
                provider.name()
            )))
            .ok();
            provider.sync(&mut store).await
        });
        let _ = tx.send(SyncMessage::Finished { result, store });
    });
    SyncHandle { rx }
}

pub fn drain_sync(handle: &SyncHandle) -> Option<Result<()>> {
    match handle.poll()? {
        SyncMessage::Finished { result, .. } => Some(result),
        SyncMessage::Progress(_) => None,
    }
}

pub fn spawn_configured_sync(store: CalendarStore) -> SyncHandle {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let rt = match Runtime::new() {
            Ok(rt) => rt,
            Err(e) => {
                let _ = tx.send(SyncMessage::Finished {
                    result: Err(Error::Other(e.to_string())),
                    store,
                });
                return;
            }
        };
        let mut store = store;
        let result = rt.block_on(async {
            let mut synced = Vec::new();
            let mut errors = Vec::new();
            if let Ok(mut google) = GoogleProvider::from_env() {
                let _ = tx.send(SyncMessage::Progress("Syncing Google…".into()));
                match google.sync(&mut store).await {
                    Ok(()) => synced.push("Google"),
                    Err(e) => errors.push(format!("Google: {e}")),
                }
            }
            if let Ok(mut caldav) = CalDavProvider::from_env("CalDAV") {
                let _ = tx.send(SyncMessage::Progress("Syncing CalDAV…".into()));
                match caldav.sync(&mut store).await {
                    Ok(()) => synced.push("CalDAV"),
                    Err(e) => errors.push(format!("CalDAV: {e}")),
                }
            }
            if synced.is_empty() {
                let detail = if errors.is_empty() {
                    "set CALENDAR_GOOGLE_* or CALENDAR_CALDAV_*".to_string()
                } else {
                    errors.join("; ")
                };
                return Err(Error::Provider(detail));
            }
            if !errors.is_empty() {
                let _ = tx.send(SyncMessage::Progress(errors.join("; ")));
            }
            Ok(())
        });
        let _ = tx.send(SyncMessage::Finished { result, store });
    });
    SyncHandle { rx }
}

pub fn default_poll_interval() -> Duration {
    Duration::from_millis(16)
}
