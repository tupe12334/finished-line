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
| 🔗 | Another session blocks this one |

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

## As a library

`finished_line::check(&event)` takes a
[polyhook](https://crates.io/crates/polyhook) event and returns the block, if
any.

## License

MIT or Apache-2.0, at your option.
