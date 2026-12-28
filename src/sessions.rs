//! Finds the claude.ai link of each session on this computer.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::Error;

/// Returns one `<name> <link>` row per linked session, and what could not be read.
/// One bad file must not hide the links of the other sessions.
pub(crate) fn links() -> (Vec<String>, Vec<Error>) {
    let mut rows = Vec::new();
    let mut errors = Vec::new();
    let Some(home) = std::env::home_dir() else {
        return (rows, vec![Error::NoSessionHome]);
    };
    for account in list(&home, &mut errors) {
        let is_account = account
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(".claude"));
        if !is_account || !account.is_dir() {
            continue;
        }
        for file in list(&account.join("sessions"), &mut errors) {
            if file.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            match row(&file) {
                Ok(row) => rows.extend(row),
                Err(e) => errors.push(e),
            }
        }
    }
    rows.sort();
    rows.dedup();
    (rows, errors)
}

/// Lists a folder. A missing folder is empty: not each account has sessions.
fn list(folder: &Path, errors: &mut Vec<Error>) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder)
        .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect());
    match entries {
        Ok(paths) => paths,
        Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
        Err(e) => {
            errors.push(Error::sessions(folder, e));
            Vec::new()
        }
    }
}

/// Reads one session file. A session that has no link, or that ended since the
/// listing, has no row.
fn row(file: &Path) -> Result<Option<String>, Error> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::sessions(file, e)),
    };
    let session: Value = serde_json::from_str(&text).map_err(|e| Error::session_format(file, e))?;
    let field = |key| session.get(key).and_then(Value::as_str);
    Ok(field("name")
        .zip(field("bridgeSessionId"))
        .map(|(name, id)| format!("{name} https://claude.ai/code/{id}")))
}
