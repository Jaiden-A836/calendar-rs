use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::model::CalendarStore;

pub mod ics;

const STORE_FILE: &str = "store.json";

pub fn data_dir() -> Result<PathBuf> {
    dirs::data_dir()
        .map(|d| d.join("calendar-rs"))
        .ok_or_else(|| Error::Other("could not resolve data directory".into()))
}

pub fn store_path() -> Result<PathBuf> {
    Ok(data_dir()?.join(STORE_FILE))
}

pub fn load_store() -> Result<CalendarStore> {
    let path = store_path()?;
    if !path.exists() {
        return Ok(CalendarStore::default_local());
    }
    let data = std::fs::read_to_string(&path)?;
    serde_json::from_str(&data).map_err(Error::from)
}

pub fn save_store(store: &CalendarStore) -> Result<()> {
    let dir = data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(STORE_FILE);
    let data = serde_json::to_string_pretty(store)?;
    std::fs::write(path, data)?;
    Ok(())
}

pub fn import_ics(store: &mut CalendarStore, path: &Path) -> Result<usize> {
    ics::import_into_store(store, path)
}

pub fn export_ics(store: &CalendarStore, path: &Path) -> Result<()> {
    ics::export_store(store, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn roundtrip_store() {
        let dir = tempdir().unwrap();
        let path = dir.path().join(STORE_FILE);
        let store = CalendarStore::default_local();
        let data = serde_json::to_string_pretty(&store).unwrap();
        std::fs::write(&path, data).unwrap();
        let loaded: CalendarStore =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(loaded.calendars.len(), 1);
    }
}
