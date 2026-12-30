//! Finds the claude.ai link of each session on this computer.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::Error;

/// Returns one `<name> <link>` row per session that the reply names, and what
/// could not be read. A session with no link says so in its row.
/// One bad file must not hide the links of the other sessions.
pub(crate) fn links(reply: &str) -> (Vec<String>, Vec<Error>) {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut errors = Vec::new();
    let Some(home) = std::env::home_dir() else {
        return (Vec::new(), vec![Error::NoHome]);
    };
    let accounts = match read_folder(&home) {
        Ok(accounts) => accounts,
        Err(e) => return (Vec::new(), vec![Error::home(&home, e)]),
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
            match session(&file, reply) {
                Ok(Some((name, link))) => found.entry(name).or_default().extend(link),
                Ok(None) => {}
                Err(e) => errors.push(e),
            }
        }
    }
    let mut rows = Vec::new();
    for (name, mut links) in found {
        links.sort();
        links.dedup();
        if links.is_empty() {
            links.push("no link found".to_owned());
        }
        rows.extend(links.iter().map(|link| format!("{name} {link}")));
    }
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

/// Reads the name and the link of one session file, when the reply names it.
/// `bridgeSessionId` is the public id in the claude.ai link of the session.
fn session(file: &Path, reply: &str) -> Result<Option<(String, Option<String>)>, Error> {
    let text = std::fs::read_to_string(file).map_err(|e| Error::sessions(file, e))?;
    let session: Value = serde_json::from_str(&text).map_err(|e| Error::session_format(file, e))?;
    if !session.is_object() {
        return Err(Error::session_shape(file));
    }
    let field = |key| session.get(key).and_then(Value::as_str).unwrap_or_default();
    let (name, id) = (field("name"), field("bridgeSessionId"));
    if name.is_empty() || !named(reply, name) {
        return Ok(None);
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    if !id.chars().all(plain) {
        return Err(Error::session_value(file));
    }
    let link = (!id.is_empty()).then(|| format!("https://claude.ai/code/{id}"));
    Ok(Some((shown(name), link)))
}

/// The name as a reader sees it: control characters are escaped, so a row stays one line.
fn shown(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_control() {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

/// True when the reply names the session as a whole word, not inside a longer name.
fn named(reply: &str, name: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_');
    reply.match_indices(name).any(|(at, _)| {
        !word(reply[..at].chars().next_back()) && !word(reply[at + name.len()..].chars().next())
    })
}
