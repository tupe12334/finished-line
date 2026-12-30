//! Every failure of the hook, and what the reader of stderr must know.

use std::path::{Path, PathBuf};

/// Writes one structured line to stderr. Every log line of the hook goes here.
pub fn log(level: &str, message: impl std::fmt::Display) {
    eprintln!(
        "hook=finished-line level={level} message={:?}",
        message.to_string()
    );
}

/// Tells the agent what to write for a session that has no link.
pub(crate) const NO_LINK: &str = "\
When that session has no link here, write this in place of <link>, with its name as <name>: \
the session named <name>, no link found (see your sessions at https://claude.ai/code)";

/// Tells the agent why links are missing, once per reason, each with its own fix. `None` with no error.
pub(crate) fn missing_links(errors: &[Error]) -> Option<String> {
    let mut causes: Vec<String> = Vec::new();
    for e in errors {
        let cause = format!("{}. To fix this, {}", e.reason(), e.fix());
        if !causes.contains(&cause) {
            causes.push(cause);
        }
    }
    (!causes.is_empty()).then(|| format!("Some links can be missing. {}", causes.join(" ")))
}

/// Why the Stop check did not run or did not reach the agent.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read the hook event on stdin. Check the hook registration. Cause: {0}. Code: input-read")]
    Input(String),
    #[error("cannot write to stdout, so the reply did not reach the agent. Check the hook runner. Cause: {0}. Code: output-write")]
    Output(#[source] std::io::Error),
    #[error("no home directory. Set HOME to an absolute, writable folder. Code: no-home")]
    NoHome,
    #[error(
        "cannot use the state file {path}. Set XDG_STATE_HOME to an absolute, writable folder. Cause: {source}. Code: state-file",
        path = .path.display()
    )]
    State {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "cannot read the transcript {path}. Check that the file exists. Cause: {source}. Code: transcript-read",
        path = .path.display()
    )]
    Transcript {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "no line of the transcript {path} is JSON. Check the transcript format. Cause: {source}. Code: transcript-format",
        path = .path.display()
    )]
    TranscriptFormat {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("skipped {bad} transcript lines that are not JSON. The other lines still count. Cause: {source}. Code: transcript-lines")]
    TranscriptLines {
        bad: usize,
        #[source]
        source: serde_json::Error,
    },
    #[error(
        "cannot read the home folder {path}. Check its permissions. Cause: {source}. Code: home-read",
        path = .path.display()
    )]
    Home {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "cannot read the sessions in {path}. Check its permissions. Cause: {source}. Code: sessions-read",
        path = .path.display()
    )]
    Sessions {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "the session file {path} is not JSON. Check the session format. Cause: {source}. Code: session-format",
        path = .path.display()
    )]
    SessionFormat {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error(
        "the session file {path} is not a JSON object. Check the session format. Cause: the file holds another JSON type. Code: session-shape",
        path = .path.display()
    )]
    SessionShape { path: PathBuf },
    #[error(
        "the session file {path} has a bridgeSessionId that cannot form a link. Cause: the bridgeSessionId holds a character other than a letter, digit, - or _. Code: session-value",
        path = .path.display()
    )]
    SessionValue { path: PathBuf },
}

impl Error {
    /// A short reason for the reader of the block: no path, no code.
    pub(crate) fn reason(&self) -> &'static str {
        match self {
            Self::NoHome => "no home folder was found",
            Self::Home { .. } => "the home folder could not be read",
            Self::Sessions { .. } => "a session folder or file could not be read",
            Self::SessionFormat { .. } | Self::SessionShape { .. } => {
                "a session file has a wrong format"
            }
            Self::SessionValue { .. } => "a session id cannot form a link",
            Self::Input(_) => "the hook event could not be read",
            Self::Output(_) => "the reply could not be written",
            Self::State { .. } => "the state file could not be used",
            Self::Transcript { .. } => "the transcript could not be read",
            Self::TranscriptFormat { .. } | Self::TranscriptLines { .. } => {
                "the transcript has a wrong format"
            }
        }
    }

    /// What the reader must do about the reason. One sentence, no path.
    pub(crate) fn fix(&self) -> &'static str {
        match self {
            Self::NoHome => "set HOME to an absolute, writable folder.",
            Self::Home { .. } => "check the permissions of the home folder.",
            Self::Sessions { .. } => {
                "make the sessions folder of each .claude folder in the home folder readable, then try again."
            }
            Self::SessionFormat { .. } | Self::SessionShape { .. } => {
                "check the format of the session file."
            }
            Self::SessionValue { .. } => {
                "the link of that session is left out. Report the session id format to the finished-line maintainers."
            }
            _ => "check the hook log for the cause.",
        }
    }

    pub(crate) fn home(path: &Path, source: std::io::Error) -> Self {
        Self::Home {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn sessions(path: &Path, source: std::io::Error) -> Self {
        Self::Sessions {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn session_format(path: &Path, source: serde_json::Error) -> Self {
        Self::SessionFormat {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn session_shape(path: &Path) -> Self {
        Self::SessionShape {
            path: path.to_path_buf(),
        }
    }

    pub(crate) fn session_value(path: &Path) -> Self {
        Self::SessionValue {
            path: path.to_path_buf(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Error;
    use std::path::PathBuf;

    #[test]
    fn each_failed_part_has_its_own_reason() {
        let io = || std::io::Error::other("x");
        let json = serde_json::from_str::<u8>("x").unwrap_err();
        let path = PathBuf::from("p");
        assert_eq!(
            Error::Input(String::new()).reason(),
            "the hook event could not be read"
        );
        assert_eq!(
            Error::Output(io()).reason(),
            "the reply could not be written"
        );
        assert_eq!(
            Error::State {
                path: path.clone(),
                source: io()
            }
            .reason(),
            "the state file could not be used"
        );
        assert_eq!(
            Error::Transcript {
                path: path.clone(),
                source: io()
            }
            .reason(),
            "the transcript could not be read"
        );
        assert_eq!(
            Error::TranscriptFormat {
                path: path.clone(),
                source: json
            }
            .reason(),
            "the transcript has a wrong format"
        );
        assert_eq!(
            Error::SessionValue { path }.reason(),
            "a session id cannot form a link"
        );
    }
}
