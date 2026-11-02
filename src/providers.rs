use async_trait::async_trait;

use crate::error::Result;
use crate::model::CalendarStore;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Error(String),
}

#[async_trait]
pub trait CalendarProvider: Send + Sync {
    fn name(&self) -> &str;
    fn connection_state(&self) -> ConnectionState;
    async fn connect(&mut self) -> Result<()>;
    async fn sync(&mut self, store: &mut CalendarStore) -> Result<()>;
}

pub mod caldav;
pub mod google;
pub mod sync;
