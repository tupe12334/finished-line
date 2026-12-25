//! Remembers that the last stop of a session was blocked.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

// shortcut: a marker left by an interrupted turn lets one later stop pass; drop
// the marker when polyhook exposes `stop_hook_active`.
pub(crate) fn path(session_id: &str) -> Result<PathBuf, String> {
    // The XDG spec says to ignore a relative path.
    let xdg = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let state = match xdg {
        Some(path) => path,
        None => std::env::home_dir()
            .ok_or("no home directory")?
            .join(".local/state"),
    };
    // The id comes from outside and must not leave the folder.
    let name: String = session_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    Ok(state.join("finished-line").join(format!("session-{name}")))
}

/// Removes the marker and says whether it was there.
pub(crate) fn take(marker: &Path) -> Result<bool, String> {
    match std::fs::remove_file(marker) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", marker.display())),
    }
}

pub(crate) fn put(marker: &Path) -> Result<(), String> {
    let dir = marker.parent().ok_or("marker has no folder")?;
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(marker, ""))
        .map_err(|e| format!("{}: {e}", marker.display()))
}
