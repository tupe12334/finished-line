//! Finds the claude.ai link of each session on this computer.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::Error;

/// Returns one `<name> <link>` row per linked session that the reply names, and
/// what could not be read.
/// One bad file must not hide the links of the other sessions.
pub(crate) fn links(reply: &str) -> (Vec<String>, Vec<Error>) {
    let mut rows = Vec::new();
    let mut errors = Vec::new();
    let Some(home) = std::env::home_dir() else {
        return (rows, vec![Error::NoSessionHome]);
    };
    for account in list(&home, &mut errors) {
        let is_account = account
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(".claude"));
        if !is_account {
            continue;
        }
        for file in list(&account.join("sessions"), &mut errors) {
            if file.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            match row(&file, reply) {
                Ok(row) => rows.extend(row),
                Err(e) => errors.push(e),
            }
        }
    }
    rows.sort();
    rows.dedup();
    (rows, errors)
}

/// Lists a folder. A missing folder is empty: not each account has sessions, and
/// `.claude.json` is a file.
fn list(folder: &Path, errors: &mut Vec<Error>) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder)
        .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect());
    match entries {
        Ok(paths) => paths,
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Vec::new(),
        Err(e) => {
            errors.push(Error::sessions(folder, e));
            Vec::new()
        }
    }
}

/// Reads one session file. A session that has no link, that the reply does not
/// name, or that ended since the listing, has no row.
fn row(file: &Path, reply: &str) -> Result<Option<String>, Error> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::sessions(file, e)),
    };
    let session: Value = serde_json::from_str(&text).map_err(|e| Error::session_format(file, e))?;
    let field = |key| session.get(key).and_then(Value::as_str);
    Ok(field("name")
        .filter(|name| !name.is_empty() && reply.contains(name))
        .zip(field("bridgeSessionId"))
        .map(|(name, id)| format!("{name} https://claude.ai/code/{id}")))
}
