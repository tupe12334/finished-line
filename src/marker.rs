//! Remembers that the last stop of a session was blocked.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::Error;

// shortcut: a marker left by an interrupted turn lets one later stop pass; drop
// the marker when polyhook exposes `stop_hook_active`.
pub(crate) fn path(session_id: &str) -> Result<PathBuf, Error> {
    // The XDG spec says to ignore a relative path.
    let xdg = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let state = match xdg {
        Some(path) => path,
        None => std::env::home_dir()
            .ok_or(Error::NoHome)?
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
pub(crate) fn take(marker: &Path) -> Result<bool, Error> {
    match std::fs::remove_file(marker) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(state(marker, e)),
    }
}

pub(crate) fn put(marker: &Path) -> Result<(), Error> {
    marker
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(marker, ""))
        .map_err(|e| state(marker, e))
}

fn state(marker: &Path, source: std::io::Error) -> Error {
    Error::State {
        path: marker.to_path_buf(),
        source,
    }
}
