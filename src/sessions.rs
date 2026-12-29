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
        return (rows, vec![Error::NoHome]);
    };
    let accounts = match read_folder(&home) {
        Ok(accounts) => accounts,
        Err(e) => return (rows, vec![Error::sessions(&home, e)]),
    };
    for account in accounts {
        let is_account = account.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            name == ".claude" || name.starts_with(".claude-")
        });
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
    match read_folder(folder) {
        Ok(paths) => paths,
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Vec::new(),
        Err(e) => {
            errors.push(Error::sessions(folder, e));
            Vec::new()
        }
    }
}

fn read_folder(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    std::fs::read_dir(folder)?
        .map(|entry| Ok(entry?.path()))
        .collect()
}

/// Reads one session file. A session that has no link or that the reply does not
/// name has no row.
fn row(file: &Path, reply: &str) -> Result<Option<String>, Error> {
    let text = std::fs::read_to_string(file).map_err(|e| Error::sessions(file, e))?;
    let session: Value = serde_json::from_str(&text).map_err(|e| Error::session_format(file, e))?;
    if !session.is_object() {
        return Err(Error::session_shape(file));
    }
    let field = |key| session.get(key).and_then(Value::as_str);
    let id = field("bridgeSessionId").filter(|id| {
        !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
    });
    Ok(field("name")
        .filter(|name| {
            !name.is_empty() && !name.chars().any(char::is_control) && named(reply, name)
        })
        .zip(id)
        .map(|(name, id)| format!("{name} https://claude.ai/code/{id}")))
}

/// True when the reply names the session as a whole word, not inside a longer name.
fn named(reply: &str, name: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_');
    reply.match_indices(name).any(|(at, _)| {
        !word(reply[..at].chars().next_back()) && !word(reply[at + name.len()..].chars().next())
    })
}
