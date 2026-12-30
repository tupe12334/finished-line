//! Tells whether a shell command changes something that lasts.

use std::sync::LazyLock;

use regex::Regex;
use tree_sitter::{Node, Parser};

// Devices, temp folders and $VARIABLE targets are scratch, not changes.
static SCRATCH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:/dev/|\$|/tmp|/private/tmp|/var/folders)").expect("valid regex")
});

/// True for a file write, an in-place edit, or a git or gh call that changes something.
pub(crate) fn changes(command: &str) -> bool {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("the grammar fits the parser version");
    let tree = parser.parse(command, None).expect("a language is set");
    // Not recursive, so deep nesting cannot overflow the stack. A syntax error
    // spoils only its own node, the rest of the command still counts.
    let mut nodes = vec![tree.root_node()];
    while let Some(node) = nodes.pop() {
        let found = match node.kind() {
            "command" => runs_change(&words(node, command)),
            "file_redirect" => writes_file(node, command),
            "heredoc_body" => feeds_shell(node, command) && changes(&command[node.byte_range()]),
            _ => false,
        };
        if found {
            return true;
        }
        nodes.extend(node.children(&mut node.walk()));
    }
    false
}

/// The command name and its arguments, without the outer quotes.
fn words<'a>(node: Node, source: &'a str) -> Vec<&'a str> {
    node.named_children(&mut node.walk())
        .filter(|n| !matches!(n.kind(), "variable_assignment" | "file_redirect"))
        .map(|n| unquote(&source[n.byte_range()]))
        .collect()
}

fn unquote(word: &str) -> &str {
    word.trim_matches(['"', '\''])
}

fn writes_file(redirect: Node, source: &str) -> bool {
    let mut operator = "";
    for child in redirect.children(&mut redirect.walk()) {
        if !child.is_named() {
            operator = child.kind();
        }
    }
    let Some(target) = redirect.child_by_field_name("destination") else {
        return false;
    };
    let target = unquote(&source[target.byte_range()]);
    // `>&1` copies a descriptor.
    let descriptor = operator == ">&" && target.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    operator.contains('>') && !descriptor && !SCRATCH.is_match(target)
}

fn is_shell(word: &str) -> bool {
    matches!(program(word), "bash" | "sh" | "zsh" | "eval" | "ssh")
}

/// `bash <<E` runs the heredoc body.
fn feeds_shell(body: Node, source: &str) -> bool {
    body.parent()
        .and_then(|heredoc| heredoc.parent())
        .and_then(|statement| statement.child_by_field_name("body"))
        .is_some_and(|command| words(command, source).iter().any(|w| is_shell(w)))
}

fn program(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

fn runs_change(words: &[&str]) -> bool {
    // Any position, because `sudo`, `xargs`, `find -exec` and others run a command.
    words.iter().enumerate().any(|(i, word)| {
        let args = &words[i + 1..];
        match program(word) {
            "git" => git(args),
            "gh" => gh(args),
            "tee" => args
                .iter()
                .any(|a| !a.starts_with('-') && !SCRATCH.is_match(a)),
            "sed" | "perl" => args.iter().any(|a| in_place(a)),
            _ => false,
        }
    }) || words
        .iter()
        .position(|w| is_shell(w))
        .is_some_and(|i| words[i + 1..].iter().any(|script| changes(script)))
}

/// Drops flags, and the value of each flag in `with_value`.
fn operands<'a>(args: &'a [&'a str], with_value: &'a [&str]) -> impl Iterator<Item = &'a str> {
    let mut args = args.iter().copied();
    std::iter::from_fn(move || loop {
        let arg = args.next()?;
        if with_value.contains(&arg) {
            args.next();
        } else if !arg.starts_with('-') {
            return Some(arg);
        }
    })
}

fn git(args: &[&str]) -> bool {
    matches!(
        operands(args, &["-C", "-c", "--git-dir", "--work-tree"]).next(),
        Some("commit" | "push" | "merge" | "rebase" | "reset")
    )
}

fn gh(args: &[&str]) -> bool {
    let mut operands = operands(args, &["-R", "--repo"]);
    match operands.next() {
        Some("pr" | "issue" | "release") => matches!(
            operands.next(),
            Some("create" | "merge" | "review" | "edit" | "close" | "comment")
        ),
        Some("api") => api_writes(args),
        _ => false,
    }
}

fn api_writes(args: &[&str]) -> bool {
    let method = args.iter().enumerate().find_map(|(i, arg)| match *arg {
        "-X" | "--method" => args.get(i + 1).copied(),
        _ => arg
            .strip_prefix("--method=")
            .or_else(|| arg.strip_prefix("-X")),
    });
    match method {
        Some(method) => !method.eq_ignore_ascii_case("GET"),
        // Without a method, gh sends POST when the call has a field or a body.
        None => args.iter().any(|a| {
            a.starts_with("-f")
                || a.starts_with("-F")
                || ["--field", "--raw-field", "--input"]
                    .iter()
                    .any(|flag| a.starts_with(flag))
        }),
    }
}

/// `-i`, `-Ei`, `-pi` or `--in-place`. After `e`, `M` or `I` comes a value, not flags.
fn in_place(arg: &str) -> bool {
    arg.starts_with("--in-place")
        || arg
            .strip_prefix('-')
            .and_then(|flags| flags.split(['-', 'e', 'M', 'I']).next())
            .is_some_and(|flags| flags.contains('i'))
}

#[cfg(test)]
mod tests {
    use super::changes;

    #[test]
    fn finds_changes() {
        for command in [
            "git commit -qm x",
            "git -C repo commit -m x",
            "git -c user.name=x push",
            "cd a && FOO=1 git push",
            "if true; then git commit -m x; fi",
            "echo $(git push)",
            "sudo git push",
            "bash -c 'cd a && git push'",
            "bash <<'E'\ngit push\nE",
            "gh pr merge 8 --squash",
            "gh -R o/r pr merge 8",
            "gh api x -X POST",
            "gh api x --method=PATCH",
            "gh api x -f a=b",
            "cat >> memory/x.md <<'E'\nhi\nE",
            "cat <<'E' > f\nhi\nE",
            "echo x > 2026.txt",
            "echo x >| f",
            "echo x &> f",
            "ls | tee -a f",
            "tee /tmp/a real.txt",
            "sed -i '' s/a/b/ f.py",
            "sed -n -i s/a/b/ f",
            "sed -Ei s/a/b/ f",
            "perl -pi -e s/a/b/ f",
            "find . -name x -exec sed -i s/a/b/ {} +",
        ] {
            assert!(changes(command), "{command}");
        }
    }

    #[test]
    fn passes_reads() {
        for command in [
            "",
            "git log --grep commit",
            "gh pr view 8 --json state",
            "gh api x -X GET -f a=b",
            "curl -s x -o $S/k.json 2>/dev/null > $S/out.json",
            "ls 2>&1 | grep x > /tmp/a",
            r#"ls > "$S/out.json""#,
            r#"grep -n "=> x" src/lib.rs"#,
            r#"echo "a -> b""#,
            "rg 'git commit' docs",
            "cat <<'E'\na > b\ngit push\nE",
            "(( a > b ))",
            "[[ a > b ]]",
            "perl -MList::Util -e 'print 1'",
            "sed -n 1,5p f",
            "eval",
        ] {
            assert!(!changes(command), "{command}");
        }
    }
}
