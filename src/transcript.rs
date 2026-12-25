//! Reads what the turn after the last user prompt did.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::Error;

static MUTATING_BASH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\bgit\s+(commit|push|merge|rebase|reset)\b",
        r"|\bgh\s+(pr|issue|release)\s+(create|merge|review|edit|close|comment)\b",
        r"|\bgh\s+api\b.*(-X\s*(POST|PATCH|PUT|DELETE)|--input|\s-[fF]\s)",
    ))
    .expect("valid regex")
});
// File writes from Bash: redirects, tee, in-place edits.
static BASH_WRITE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:>>?|\btee\s+(?:-a\s+)?)\s*([^\s&|;<>()]+)|\b(?:sed|perl)\s+-\w*i")
        .expect("valid regex")
});
// Devices, temp folders and $VARIABLE targets are scratch, not changes.
static SCRATCH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:/dev/|\$|&|\d|/tmp|/private/tmp|/var/folders)").expect("valid regex")
});
static MUTATING_MCP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)send|create|update|delete|merge|transition|add_|edit|write|post")
        .expect("valid regex")
});

#[derive(Default)]
pub(crate) struct Turn {
    /// The assistant called a tool.
    pub did_work: bool,
    /// A call edited files, committed, acted on a PR or sent a message.
    pub changed: bool,
    /// The session holds a prompt that a person typed.
    pub human: bool,
}

impl Turn {
    pub(crate) fn read(path: &Path) -> Result<Self, Error> {
        let io = |source| Error::Transcript {
            path: path.to_path_buf(),
            source,
        };
        let mut turn = Self::default();
        let (mut good, mut bad, mut cause) = (0, 0, None);
        for line in BufReader::new(std::fs::File::open(path).map_err(io)?).split(b'\n') {
            let line = line.map_err(io)?;
            if line.trim_ascii().is_empty() {
                continue;
            }
            match serde_json::from_slice(&line) {
                Ok(entry) => {
                    good += 1;
                    turn.add(&entry);
                }
                Err(e) => {
                    bad += 1;
                    cause = Some(e);
                }
            }
        }
        match cause {
            Some(source) if good == 0 => Err(Error::TranscriptFormat {
                path: path.to_path_buf(),
                source,
            }),
            Some(source) => {
                // The last line can be half written, so the rest still counts.
                eprintln!("finished-line: skipped {bad} transcript lines that are not JSON. Cause: {source}");
                Ok(turn)
            }
            None => Ok(turn),
        }
    }

    fn add(&mut self, entry: &Value) {
        let content = entry["message"]["content"].as_array();
        let mut blocks = content.into_iter().flatten();
        match entry["type"].as_str() {
            Some("user") => {
                // The desktop app marks typed prompts with `turnOrigin` only.
                self.human |= entry["origin"]["kind"] == "human" || entry["turnOrigin"] == "human";
                // `isMeta` marks text the agent app adds in the middle of a turn.
                if entry["isMeta"] != true && !blocks.any(|b| b["type"] == "tool_result") {
                    self.did_work = false;
                    self.changed = false;
                }
            }
            Some("assistant") => {
                for block in blocks.filter(|b| b["type"] == "tool_use") {
                    self.did_work = true;
                    self.changed |= mutates(block);
                }
            }
            _ => {}
        }
    }
}

fn mutates(block: &Value) -> bool {
    match block["name"].as_str().unwrap_or("") {
        "Edit" | "Write" | "NotebookEdit" => true,
        "Bash" => {
            let command = block["input"]["command"].as_str().unwrap_or("");
            MUTATING_BASH.is_match(command)
                || BASH_WRITE.captures_iter(command).any(|c| {
                    c.get(1).is_none_or(|target| {
                        !SCRATCH.is_match(target.as_str().trim_start_matches(['"', '\'']))
                    })
                })
        }
        name => {
            name.starts_with("mcp__")
                && MUTATING_MCP.is_match(name.rsplit("__").next().unwrap_or(name))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn bash(command: &str) -> bool {
        mutates(&json!({"name": "Bash", "input": {"command": command}}))
    }

    #[test]
    fn tells_changes_from_reads() {
        assert!(bash("git commit -qm x"));
        assert!(bash("gh pr merge 8 --squash"));
        assert!(bash("cat >> memory/x.md <<'E'\nhi\nE"));
        assert!(bash("sed -i '' s/a/b/ f.py"));
        assert!(!bash("gh pr view 8 --json state"));
        assert!(!bash("curl -s x -o $S/k.json 2>/dev/null > $S/out.json"));
        assert!(!bash("ls 2>&1 | grep x > /tmp/a"));
        assert!(!bash(r#"ls > "$S/out.json""#));
        assert!(mutates(
            &json!({"name": "mcp__claude_ai_Slack__slack_send_message"})
        ));
        assert!(!mutates(
            &json!({"name": "mcp__claude_ai_Slack__slack_read_thread"})
        ));
    }
}
