//! Every failure of the hook, and what the reader of stderr must know.

use std::path::{Path, PathBuf};

/// Why the Stop check did not run or did not reach the agent.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read the hook event on stdin. Check the hook registration. Cause: {0}")]
    Input(String),
    #[error("cannot write to stdout, so the reply did not reach the agent. Check the hook runner. Cause: {0}")]
    Output(#[source] std::io::Error),
    #[error("no home directory. Set XDG_STATE_HOME to an absolute, writable folder")]
    NoHome,
    #[error(
        "cannot use the state file {path}. Set XDG_STATE_HOME to a writable folder. Cause: {source}",
        path = .path.display()
    )]
    State {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "cannot read the transcript {path}. Check that the file exists. Cause: {source}",
        path = .path.display()
    )]
    Transcript {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "no line of the transcript {path} is JSON. Check the transcript format. Cause: {source}",
        path = .path.display()
    )]
    TranscriptFormat {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("no home directory, so no session link was found. Set HOME")]
    NoSessionHome,
    #[error(
        "cannot read the sessions in {path}. Check its permissions. Cause: {source}",
        path = .path.display()
    )]
    Sessions {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "the session file {path} is not JSON. Check the session format. Cause: {source}",
        path = .path.display()
    )]
    SessionFormat {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}

impl Error {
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
}
