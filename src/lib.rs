//! A turn that did work must end with a `Finished:` line that starts with a
//! status emoji.
//!
//! Call [`check`] from your own polyhook hook. The `finished-line` binary is a
//! ready hook that does only this.

mod error;
mod marker;
mod sessions;
mod transcript;

use std::path::Path;
use std::sync::LazyLock;

use polyhook::types::{HookEvent, HookEventEvent, HookResponse};
use regex::Regex;

use transcript::Turn;

pub use error::Error;

/// A reply shorter than this, after a turn that changed nothing, is a status
/// or waiting message.
const MIN_LINES: usize = 4;

static STATUS_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)^[^\w\n]*(?:✅|❌|📅|🤖|👀|🔗|🙋)[^\w\n]*finished\b").expect("valid regex")
});

const MESSAGE: &str = "\
finished-line blocked this stop: the reply has no Finished line with a status emoji.
End the reply with a Finished line that starts with its status emoji:
'✅ Finished: <one line naming what was delivered>', or
'❌ Finished: NO, <what remains>', or
'📅 Finished: stop here, <task> scheduled for <date>' when only date-blocked work remains, or
'🤖 Finished: NO, subagent still <doing what>' while a background subagent runs, or
'👀 Finished: NO, monitoring <what> (<how often>, until <when>)' while a background watcher runs, or
'🔗 Finished: NO, waiting for <link>: <what it must finish>' when only another pull request, issue or session blocks this one, or
'🙋 Finished: NO, waiting for the owner: <the decision or action>' when only the owner can unblock the work.
When the remaining work waits only on a subagent, watcher, pull request, issue, session, date or owner, use that emoji, never ❌.
The <link> is the link of the pull request, issue or session you wait for.
For a session, use its link from the list below.
When the list does not have that session, replace <link> with: ";

const NO_LINK: &str =
    "the session named <name>, no link found (see the session list at https://claude.ai/code)";

/// Returns the block for a Stop event whose reply lacks the status line.
/// Returns `None` when this hook has nothing to say about the event.
///
/// The stop that follows a block always passes, so the hook cannot loop.
/// `FINISHED_LINE_OFF=1` turns the hook off. So does a session with
/// `CLAUDE_CODE_SESSION_ATTENDED=0` and no human prompt.
///
/// # Errors
///
/// When the state folder or the transcript cannot be used. Let the agent stop
/// then.
pub fn check(event: &HookEvent) -> Result<Option<HookResponse>, Error> {
    if event.event != HookEventEvent::TurnStop || env_is("FINISHED_LINE_OFF", "1") {
        return Ok(None);
    }
    let marker = marker::path(&event.session_id)?;
    if marker::take(&marker)? || !misses_line(event)? {
        return Ok(None);
    }
    marker::put(&marker)?;
    Ok(Some(HookResponse::block(&message(
        event.reply.as_deref().unwrap_or_default(),
    ))))
}

/// Adds the links of the sessions that the reply names, and each error that
/// made the list incomplete.
fn message(reply: &str) -> String {
    let (rows, errors) = sessions::links(reply);
    for e in &errors {
        eprintln!("finished-line: {e}");
    }
    let mut reasons: Vec<&str> = Vec::new();
    for e in &errors {
        if !reasons.contains(&e.reason()) {
            reasons.push(e.reason());
        }
    }
    let no_row = if errors.is_empty() {
        NO_LINK.to_owned()
    } else {
        format!(
            "the session named <name>, link search failed ({}, see the session list at https://claude.ai/code)",
            reasons.join("; ")
        )
    };
    let mut lines = vec![
        format!("{MESSAGE}{no_row}"),
        "Links of the sessions that your reply names:".to_owned(),
    ];
    if rows.is_empty() {
        lines.push("none".to_owned());
    }
    lines.extend(rows);
    lines.join("\n")
}

fn env_is(name: &str, value: &str) -> bool {
    std::env::var(name).is_ok_and(|v| v == value)
}

fn misses_line(event: &HookEvent) -> Result<bool, Error> {
    let Some(path) = &event.transcript_path else {
        return Ok(false);
    };
    // Read first: a missing reply must not hide an unreadable transcript.
    let turn = Turn::read(Path::new(path))?;
    let Some(reply) = &event.reply else {
        return Ok(false);
    };
    if env_is("CLAUDE_CODE_SESSION_ATTENDED", "0") && !turn.human {
        return Ok(false);
    }
    let short = reply.lines().filter(|l| !l.trim().is_empty()).count() < MIN_LINES;
    Ok(turn.did_work && (turn.changed || !short) && !STATUS_LINE.is_match(reply))
}
