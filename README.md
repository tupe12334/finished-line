# finished-line

An agent Stop hook. A turn that did work must end with a `Finished:` line that
starts with a status emoji.

| Emoji | Meaning |
| --- | --- |
| ✅ | Delivered |
| ❌ | Not done |
| 📅 | Only date-blocked work remains |
| 🤖 | A background subagent still runs |
| 👀 | A background watcher still runs |
| 🔗 | Another pull request, issue or session blocks this work |
| 🙋 | Waits for the owner |

The 🔗 line holds the link of what it waits for; a session link has the form `https://claude.ai/code/session_<id>`. When a session has no such link, give its name and say that it has no link.

A turn with no tool call passes. A reply under four lines also passes when the
turn changed nothing. The stop after a block always passes.

## Install

```sh
cargo install --git https://github.com/tupe12334/finished-line
```

Add it to `~/.claude/settings.json`:

```json
{
  "hooks": {
    "Stop": [{ "hooks": [{ "type": "command", "command": "finished-line" }] }]
  }
}
```

Set `FINISHED_LINE_OFF=1` to turn it off.

It is also off when `CLAUDE_CODE_SESSION_ATTENDED=0` and no human sent a prompt.

## As a library

`finished_line::check(&event)` takes a
[polyhook](https://crates.io/crates/polyhook) event and returns the block, if
any.

This repository is also a GitHub Pages blog. A merge to `main` publishes it.

## Add a post

Add one file by pull request to `main`:

```
_posts/YYYY-MM-DD-short-title.md
```

The file name holds the date and a short title, in lowercase with dashes. The
file starts with this header, then the text in markdown:

```
---
layout: post
title: "The title of the post"
date: YYYY-MM-DD
---

The first paragraph.
```

- Use the same date in the file name and in the header.
- A post dated after today (UTC) does not show.
- The home page lists the posts, newest first. Do not edit it for a new post.

## Check and publish

The `build` check builds the site on each pull request. It must pass before
the merge. After the merge, GitHub Pages builds and publishes `main`.

This repository is public. Put nothing private in a file, a commit message or
a pull request.

## See also

- [moadim](https://moadim.io/) — loop engineering: build, schedule & run agent loops.

## License

MIT or Apache-2.0, at your option.
