//! Every failure of the hook, and what the reader of stderr must know.

use std::path::{Path, PathBuf};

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
        "cannot use the state file {path}. Set XDG_STATE_HOME to a writable folder. Cause: {source}. Code: state-file",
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
        "the session file {path} is not a JSON object. Check the session format. Code: session-shape",
        path = .path.display()
    )]
    SessionShape { path: PathBuf },
}

impl Error {
    /// A short reason for the reader of the block: no path, no code.
    pub(crate) fn reason(&self) -> &'static str {
        match self {
            Self::NoHome => "no home folder was found",
            Self::Sessions { .. } => "a session folder or file could not be read",
            Self::SessionFormat { .. } | Self::SessionShape { .. } => {
                "a session file has a wrong format"
            }
            Self::Input(_)
            | Self::Output(_)
            | Self::State { .. }
            | Self::Transcript { .. }
            | Self::TranscriptFormat { .. } => "an internal error",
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
}
