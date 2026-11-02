use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tokio::runtime::Runtime;

use crate::error::Result;
use crate::model::CalendarStore;
use crate::providers::CalendarProvider;

pub enum SyncMessage {
    Finished(Result<()>),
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
        tx.send(SyncMessage::Finished(result)).ok();
    });
    SyncHandle { rx }
}

pub fn drain_sync(handle: &SyncHandle) -> Option<Result<()>> {
    match handle.poll()? {
        SyncMessage::Finished(r) => Some(r),
        SyncMessage::Progress(_) => None,
    }
}

pub fn default_poll_interval() -> Duration {
    Duration::from_millis(16)
}
