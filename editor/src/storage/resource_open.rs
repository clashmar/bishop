use std::path::Path;
use std::process::Command;

/// Opens a file with the operating system's default application.
pub fn open_file_with_default(path: &Path) -> Result<(), String> {
    let status = if cfg!(target_os = "macos") {
        Command::new("open").arg(path).status()
    } else if cfg!(target_os = "windows") {
        Command::new("explorer").arg(path).status()
    } else {
        Command::new("xdg-open").arg(path).status()
    }
    .map_err(|error| format!("Could not open resource: {error}"))?;

    if status.success() {
        Ok(())
    } else {
        Err("Could not open resource.".to_string())
    }
}
