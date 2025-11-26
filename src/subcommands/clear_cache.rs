use anyhow::{Context, Result};
use std::fs::{self, OpenOptions};

fn get_imported_file_path() -> Result<std::path::PathBuf> {
    let home = dirs::home_dir().context("Could not find home directory")?;
    Ok(home.join(".desqueeze").join("imported.txt"))
}

pub fn run() -> Result<()> {
    let path = get_imported_file_path()?;

    // Create parent directory if it doesn't exist
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory: {:?}", parent))?;
    }

    // Truncate the file (create empty if doesn't exist)
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .with_context(|| format!("Failed to clear cache file: {:?}", path))?;

    println!("Import cache cleared successfully.");
    println!("  Cleared: {:?}", path);

    Ok(())
}
