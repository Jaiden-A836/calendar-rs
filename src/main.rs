use std::env;
use std::path::PathBuf;

use calendar_rs::storage;
use tracing_subscriber::EnvFilter;

fn main() -> anyhow::Result<()> {
    // Resolve the palette to what this terminal can show (256 or 16 colors, or none).
    forge_ui::theme::init_default();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let args: Vec<String> = env::args().collect();
    if let Some(path) = flag_value(&args, "--import") {
        let mut store = storage::load_store()?;
        let count = storage::import_ics(&mut store, &PathBuf::from(path))?;
        storage::save_store(&store)?;
        eprintln!("Imported {count} events from {path}");
        return Ok(());
    }
    if let Some(path) = flag_value(&args, "--export") {
        let store = storage::load_store()?;
        storage::export_ics(&store, &PathBuf::from(path))?;
        eprintln!("Exported to {path}");
        return Ok(());
    }

    let mut app = calendar_rs::App::load()?;
    app.run()?;
    Ok(())
}

fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].as_str())
}
