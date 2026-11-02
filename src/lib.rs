//! Calendar domain, terminal UI, storage, and provider integrations.

pub mod app;
pub mod error;
pub mod model;
pub mod providers;
pub mod reminders;
pub mod storage;
pub mod terminal;
pub mod theme;
pub mod ui;

pub use app::App;
pub use error::{Error, Result};
