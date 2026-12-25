//! Every failure of the hook, and what the reader of stderr must know.

use std::path::PathBuf;

/// Why the Stop check did not run or did not reach the agent.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read the hook event on stdin. Check the hook registration. Cause: {0}")]
    Input(String),
    #[error("the block did not reach the agent. Check the agent's hook log. Cause: {0}")]
    Respond(String),
    #[error("cannot write to stdout. Check the hook runner. Cause: {0}")]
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
}
