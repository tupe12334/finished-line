use std::process::ExitCode;

use polyhook::response::serialize_response;
use polyhook::types::HookResponse;

fn main() -> ExitCode {
    let event = match polyhook::read() {
        Ok(event) => event,
        Err(e) => return fail(&e.to_string()),
    };
    match finished_line::check(&event) {
        Ok(Some(block)) => match polyhook::respond(&block) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => fail(&e.to_string()),
        },
        Ok(None) => {
            println!(
                "{}",
                serialize_response(&HookResponse::approve(), &event.caller)
            );
            ExitCode::SUCCESS
        }
        Err(e) => fail(&e),
    }
}

/// Exit 1 is a non-blocking error: a broken hook must never lock the agent in.
fn fail(message: &str) -> ExitCode {
    eprintln!("finished-line: {message}");
    ExitCode::from(1)
}
