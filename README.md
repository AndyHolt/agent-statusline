# agent-statusline

A fast, configurable status line generator for coding agents: Claude Code first, then Antigravity (`agy`) and Pi.

It exists to answer one question while you work: **is my prompt cache still hot?** With API-priced Claude Code and a five-minute cache, it is cheaper to `/clear` than to continue a long conversation whose cache has gone cold.

> **Status:** scaffolding only. The development environment is in place; the status line itself is not implemented yet. See [`.agents/plans/roadmap.md`](.agents/plans/roadmap.md).

## Planned v0.1 output

- Model in use
- Context window: used / available
- Prompt cache: hot or cold, and time remaining

Claude Code already reports the cache expiry time to status line commands (`prompt_cache.expires_at`), so no transcript parsing is needed. See [`docs/design.md`](docs/design.md).

## Intended setup (Claude Code)

```json
{
  "statusLine": {
    "type": "command",
    "command": "agent-statusline",
    "refreshInterval": 1
  }
}
```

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
