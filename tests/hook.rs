use assert_cmd::Command;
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
fn asks_for_a_link_in_the_waiting_line() {
    let state = TempDir::new().unwrap();
    let stdout = run(&state, EDIT, "done", &[]);
    for text in [
        "waiting for <link>: <what it must finish>",
        "each session in ~/.claude*/sessions that has a link",
        "the session named <name>, no link found",
        "link search failed (<the reason in plain words>), find it in the list at https://claude.ai/code.",
        "Put the error text of the command in the reply, above the Finished line.",
        "select(.bridgeSessionId) | ",
        "https://claude.ai/code/\\\\(.bridgeSessionId)",
    ] {
        assert!(stdout.contains(text), "{stdout}");
    }
    assert!(!stdout.contains("session <name>"), "{stdout}");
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
