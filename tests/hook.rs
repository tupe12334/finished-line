use std::path::PathBuf;

use assert_cmd::Command;
use finished_line::Error;
use serde_json::json;
use tempfile::TempDir;

const EDIT: &str = r#"{"type":"user","turnOrigin":"human","message":{"content":"go"}}
{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Edit","input":{}}]}}
"#;
const CHAT: &str = r#"{"type":"user","message":{"content":"hi"}}
"#;

/// Runs one Stop event and returns the hook's stdout.
fn run(state: &TempDir, transcript: &str, reply: &str, env: &[(&str, &str)]) -> String {
    let path = state.path().join("transcript.jsonl");
    std::fs::write(&path, transcript).unwrap();
    let input = json!({
        "hook_event_name": "Stop",
        "session_id": "s1",
        "transcript_path": path,
        "last_assistant_message": reply,
    });
    let output = Command::cargo_bin("finished-line")
        .unwrap()
        .env_remove("FINISHED_LINE_OFF")
        .env_remove("CLAUDE_CODE_SESSION_ATTENDED")
        .env("XDG_STATE_HOME", state.path())
        .env("HOME", state.path())
        .env("POLYHOOK_CALLER", "claude-code")
        .envs(env.iter().copied())
        .write_stdin(input.to_string())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// Runs one Stop event and says whether the hook blocked it.
fn blocks(state: &TempDir, transcript: &str, reply: &str, env: &[(&str, &str)]) -> bool {
    run(state, transcript, reply, env).contains(r#""decision":"block""#)
}

#[test]
fn blocks_once() {
    let state = TempDir::new().unwrap();
    assert!(blocks(&state, EDIT, "done", &[]));
    assert!(!blocks(&state, EDIT, "done", &[]));
    assert!(blocks(&state, EDIT, "done", &[]));
}

#[test]
fn accepts_each_status_line() {
    let state = TempDir::new().unwrap();
    for emoji in ["✅", "❌", "📅", "🤖", "👀", "🔗", "🙋"] {
        let reply = format!("Text.\n- {emoji} **Finished:** x");
        assert!(!blocks(&state, EDIT, &reply, &[]), "{emoji}");
    }
}

#[test]
fn needs_the_emoji() {
    let state = TempDir::new().unwrap();
    assert!(blocks(&state, EDIT, "Finished: x", &[]));
}

#[test]
fn gives_the_session_links() {
    let state = TempDir::new().unwrap();
    let no_link =
        "the session named <name>, no link found (see your sessions at https://claude.ai/code)";
    let block = run(&state, EDIT, "done", &[]);
    assert!(
        block.contains("waiting for <link>: <what it must finish>"),
        "{block}"
    );
    assert!(!block.contains(no_link), "{block}");
    assert!(!block.contains("Links of the sessions"), "{block}");
    assert!(!run(&state, EDIT, "done", &[]).contains("block"));
    let block = run(&state, EDIT, "I wait for another Session", &[]);
    assert!(block.contains(no_link), "{block}");
    assert!(!block.contains("Links of the sessions"), "{block}");

    let sessions = state.path().join(".claude-two/sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let linked = r#"{"name":"worker","bridgeSessionId":"session_1"}"#;
    std::fs::write(sessions.join("1.json"), linked).unwrap();
    std::fs::write(sessions.join("2.json"), r#"{"name":"no-link"}"#).unwrap();
    let other = r#"{"name":"other","bridgeSessionId":"session_2"}"#;
    std::fs::write(sessions.join("3.json"), other).unwrap();
    std::fs::write(state.path().join(".claude.json"), "{}").unwrap();
    let reply = "worker and no-link still run";
    assert!(!run(&state, EDIT, reply, &[]).contains("block"));
    let block = run(&state, EDIT, reply, &[]);
    assert!(
        block.contains("\\nworker https://claude.ai/code/session_1"),
        "{block}"
    );
    assert!(block.contains("\\nno-link no link found"), "{block}");
    assert!(block.contains(no_link), "{block}");
    assert!(!block.contains("session_2"), "{block}");
    assert!(!block.contains("Some links can be missing"), "{block}");
}

#[test]
fn a_bad_session_file_keeps_the_other_links() {
    let state = TempDir::new().unwrap();
    let sessions = state.path().join(".claude/sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let linked = r#"{"name":"worker","bridgeSessionId":"session_1"}"#;
    std::fs::write(sessions.join("1.json"), linked).unwrap();
    std::fs::write(sessions.join("2.json"), "{").unwrap();
    let block = run(&state, EDIT, "worker still runs", &[]);
    for text in [
        "worker https://claude.ai/code/session_1",
        "Some links can be missing. a session file has a wrong format. To fix this, check the format of the session file.",
    ] {
        assert!(block.contains(text), "{block}");
    }
    assert!(!block.contains("<the reason"), "{block}");
    assert!(!block.contains("2.json"), "{block}");
    assert!(!block.contains(".claude/sessions"), "{block}");
}

#[test]
fn two_different_errors_give_both_reasons() {
    let state = TempDir::new().unwrap();
    let sessions = state.path().join(".claude/sessions");
    std::fs::create_dir_all(sessions.join("dir.json")).unwrap();
    std::fs::write(sessions.join("2.json"), "{").unwrap();
    let block = run(&state, EDIT, "the session still runs", &[]);
    for reason in [
        "a session folder or file could not be read",
        "a session file has a wrong format",
    ] {
        assert!(block.contains(reason), "{block}");
    }
}

#[test]
fn two_equal_errors_give_one_reason() {
    let state = TempDir::new().unwrap();
    let sessions = state.path().join(".claude/sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(sessions.join("1.json"), "{").unwrap();
    std::fs::write(sessions.join("2.json"), "{ ").unwrap();
    let block = run(&state, EDIT, "the session still runs", &[]);
    assert_eq!(
        block.matches("a session file has a wrong format").count(),
        1,
        "{block}"
    );
}

#[test]
fn a_session_name_with_a_control_character_is_shown_escaped() {
    let state = TempDir::new().unwrap();
    let sessions = state.path().join(".claude/sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let bad = r#"{"name":"bad\nname","bridgeSessionId":"session_9"}"#;
    std::fs::write(sessions.join("1.json"), bad).unwrap();
    let block = run(&state, EDIT, "the session bad\nname still runs", &[]);
    // The block JSON escapes the backslash, so the escaped name shows as two.
    assert!(
        block.contains("bad\\\\nname https://claude.ai/code/session_9"),
        "{block}"
    );
    assert!(!block.contains("Some links can be missing"), "{block}");
}

#[test]
fn a_session_id_that_cannot_form_a_link_is_an_error() {
    let state = TempDir::new().unwrap();
    let sessions = state.path().join(".claude/sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let bad = r#"{"name":"worker","bridgeSessionId":"a/b"}"#;
    std::fs::write(sessions.join("1.json"), bad).unwrap();
    let block = run(&state, EDIT, "the session worker still runs", &[]);
    assert!(block.contains(r#""decision":"block""#), "{block}");
    assert!(!block.contains("a/b"), "{block}");
    assert!(block.contains("Some links can be missing"), "{block}");
}

#[test]
fn a_session_name_must_match_as_a_whole_word() {
    let state = TempDir::new().unwrap();
    let sessions = state.path().join(".claude/sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let work = r#"{"name":"work","bridgeSessionId":"session_3"}"#;
    std::fs::write(sessions.join("1.json"), work).unwrap();
    let block = run(&state, EDIT, "workers still run", &[]);
    assert!(!block.contains("session_3"), "{block}");
}

#[test]
fn passes_turns_it_does_not_gate() {
    let state = TempDir::new().unwrap();
    assert!(!blocks(&state, CHAT, "a\nb\nc\nd", &[]));
    assert!(!blocks(&state, EDIT, "done", &[("FINISHED_LINE_OFF", "1")]));
    let unattended = [("CLAUDE_CODE_SESSION_ATTENDED", "0")];
    let routine = EDIT.replace(r#""turnOrigin":"human","#, "");
    assert!(!blocks(&state, &routine, "done", &unattended));
    assert!(blocks(&state, EDIT, "done", &unattended));
}

#[test]
fn keeps_the_turn_over_a_meta_entry() {
    let state = TempDir::new().unwrap();
    let meta = r#"{"type":"user","isMeta":true,"message":{"content":[]}}"#;
    assert!(blocks(&state, &format!("{EDIT}{meta}\n"), "done", &[]));
}

#[test]
fn every_error_has_a_code() {
    let io = || std::io::Error::other("x");
    let json = || serde_json::from_str::<u8>("x").unwrap_err();
    let path = PathBuf::from("p");
    let errors = [
        Error::Input("x".to_owned()),
        Error::Output(io()),
        Error::NoHome,
        Error::State {
            path: path.clone(),
            source: io(),
        },
        Error::Transcript {
            path: path.clone(),
            source: io(),
        },
        Error::TranscriptFormat {
            path: path.clone(),
            source: json(),
        },
        Error::Home {
            path: path.clone(),
            source: io(),
        },
        Error::Sessions {
            path: path.clone(),
            source: io(),
        },
        Error::SessionFormat {
            path: path.clone(),
            source: json(),
        },
        Error::SessionShape { path: path.clone() },
        Error::SessionValue { path },
    ];
    for error in errors {
        assert!(error.to_string().contains(". Code: "), "{error}");
    }
}

#[test]
fn says_why_the_check_did_not_run() {
    let state = TempDir::new().unwrap();
    let input = json!({
        "hook_event_name": "Stop",
        "session_id": "s1",
        "transcript_path": state.path().join("missing.jsonl"),
    });
    let output = Command::cargo_bin("finished-line")
        .unwrap()
        .env_remove("FINISHED_LINE_OFF")
        .env("XDG_STATE_HOME", state.path())
        .env("POLYHOOK_CALLER", "claude-code")
        .write_stdin(input.to_string())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("stop allowed: cannot read the transcript"),
        "{stderr}"
    );
}
