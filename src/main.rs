use std::io::{IsTerminal, Write};
use std::process::ExitCode;

use finished_line::Error;
use polyhook::response::serialize_response;
use polyhook::types::HookResponse;

const USAGE: &str = "finished-line is an agent Stop hook. It reads the hook event on stdin.
Register it as the Stop command. Set FINISHED_LINE_OFF=1 to turn it off.";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        // Exit 1 is a non-blocking error: a broken hook must never lock the agent in.
        Err(e) => {
            finished_line::log("error", format!("check skipped, stop allowed: {e}"));
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), Error> {
    if std::env::args_os().len() > 1 || std::io::stdin().is_terminal() {
        return print(USAGE);
    }
    let event = polyhook::read().map_err(Error::Input)?;
    match finished_line::check(&event)? {
        // Not `polyhook::respond`: it does not flush, so it loses write errors.
        Some(block) => print(serialize_response(&block, &event.caller)),
        None => print(serialize_response(&HookResponse::approve(), &event.caller)),
    }
}

/// `println!` panics when stdout is closed or full.
fn print(text: impl std::fmt::Display) -> Result<(), Error> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{text}")
        .and_then(|()| out.flush())
        .map_err(Error::Output)
}
