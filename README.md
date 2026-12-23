# agent-statusline

A fast, configurable status line generator for coding agents: Claude Code first, then Antigravity (`agy`) and Pi.

It exists to answer one question while you work: **is my prompt cache still hot?** With API-priced Claude Code and a five-minute cache, it is cheaper to `/clear` than to continue a long conversation whose cache has gone cold.

## Output

```text
Opus | 15.5k / 200k (8%) | 🔥 4:12
```

- Model in use
- Context window: used / available, with the percentage of the window
- Prompt cache: 🔥 hot with time remaining, ❄️ cold, `n/a` when caching is not observed, or `no cache yet`

Anything the payload does not report is shown as unknown rather than as zero. Claude Code reports the cache expiry time to status line commands (`prompt_cache.expires_at`), so no transcript parsing is needed. See [`docs/design.md`](docs/design.md).

If stdin is empty, not UTF-8, not a JSON object or larger than 1 MiB, the output is `statusline: [could not read data]` and the exit status is still 0. A reason is written to stderr where there is one.

## Usage

```text
agent-statusline [-a|--agent claude] [--no-color] < payload.json
```

| Option | Meaning |
|---|---|
| `-a`, `--agent <agent>` | Coding agent that produced the input. Only `claude` (the default) is supported. |
| `--no-color` | Disable ANSI colour. |

Colour is on by default and is disabled by `--no-color` or by a non-empty `NO_COLOR` environment variable. The hot and cold symbols are not colour and are always shown. There is no config file yet; segment order and thresholds are fixed.

## Performance

The status line runs on every refresh, so it has to be cheap. Measured with `make bench` (hyperfine, release build) on an Apple M5 Pro, macOS 27.3:

| Command | Mean | Memory |
|---|---|---|
| `/usr/bin/true` (process start-up floor) | 2.0 ms | 1.0 MiB |
| `agent-statusline` | 2.1 ms | 1.9 MiB |
| Shell script it replaces | 30.2 ms | 4.8 MiB |

That is about 14× faster and 2.5× less memory than the shell script, and within 0.1 to 0.2 ms of a process that does nothing. The gain comes from the approach as much as the language: the shell script forked `jq`, `tail` and `date` and scanned the end of the transcript on every refresh, whereas this reads the cache expiry Claude Code already supplies. See [`docs/roadmap.md`](docs/roadmap.md) for the method and caveats.

## Install

```bash
make install   # cargo install --path . --locked --force
```

This builds a release binary and copies it to `~/.cargo/bin/agent-statusline`, so make sure `~/.cargo/bin` is on your `PATH`. Re-run `make install` to upgrade; remove it with `cargo uninstall agent-statusline`.

## Setup (Claude Code)

Add this to `~/.claude/settings.json`:

```json
{
  "statusLine": {
    "type": "command",
    "command": "agent-statusline",
    "refreshInterval": 1
  }
}
```

Claude Code runs the command with its own environment, which may not include your shell's `PATH` (for example when launched from the desktop app). If the status line is blank, use the absolute path, such as `~/.cargo/bin/agent-statusline`.

## Development

Requires a stable Rust toolchain and [prek](https://github.com/j178/prek).

```bash
make setup   # install the Git hook
make check   # run all hooks, including fmt, clippy and tests (as CI does)
make help    # list every target
```

Contributor and agent guidance is in [`AGENTS.md`](AGENTS.md).

## Licence

MIT. See [`LICENSE`](LICENSE).
