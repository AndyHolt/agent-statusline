# Design notes

Sources were read on 2026-12-21. Re-check them when implementing each adapter; agent payloads change between versions.

## Claude Code

Docs: <https://code.claude.com/docs/en/statusline>, <https://code.claude.com/docs/en/prompt-caching>

- Configured by `statusLine` in `settings.json`: `{ "type": "command", "command": "...", "refreshInterval": N }`. `refreshInterval` is in seconds, minimum 1.
- The command receives JSON on stdin. Output may be multi-line and use ANSI colour.
- Runs on events (new message, model change, vim mode, ...) debounced at 300 ms, plus the optional timer, plus when a warm cache reaches `expires_at`. A running script is cancelled if a new update starts.

### Cache state: use `prompt_cache`, not the transcript

Claude Code 2.1.251+ supplies `prompt_cache` (main conversation only, absent until the first API response):

| Field | Use |
|---|---|
| `warm` | hot/cold |
| `expires_at` | epoch seconds; remaining = `expires_at - now`; `null` when the last response reported no cache tokens |
| `ttl` | `"5m"` or `"1h"` |
| `caching_observed` | `false` means caching is off or the provider does not report it: show "n/a", not "cold" |
| `hit_ratio`, `misses`, `recache_tokens_if_cold` | candidates for later segments |

The legacy bash script hard-coded a 300 s TTL and parsed the transcript's last assistant timestamp. That is wrong for subscription sessions, where the main conversation uses a one-hour TTL, and it costs several process spawns per refresh. `expires_at` accounts for both.

### Context window

- `context_window.context_window_size`: model window size.
- `context_window.total_input_tokens`: tokens currently in context (input + cache reads + cache writes).
- `context_window.used_percentage`: since Claude Code 2.1.336 this is relative to the **auto-compact window**, not the full window. For "used / available" compute from `total_input_tokens` and `context_window_size`. May be `null` early in a session; `current_usage` is `null` or zero after `/compact`.

### Other

`model.display_name`. Later candidates: `cost`, `rate_limits`, `workspace.repo`, `effort.level`, `agent.name`, `worktree`.

## Antigravity CLI (`agy`)

Docs: <https://antigravity.google/docs/cli/statusline/>

Command hook with the same shape as Claude Code: `statusLine` in `~/.gemini/antigravity-cli/settings.json`, JSON on stdin, `sh -c`, 300 ms throttle, killed after 5 s, no timer. The payload mirrors Claude's `model` and `context_window`. It has **no `prompt_cache`**, so a cache countdown needs another source (transcript at `transcript_path`, or state kept between runs). The transcript format has not been verified.

## Pi

Pi has no command-based status line as far as we could verify. It uses TypeScript extensions (`ctx.ui.setFooter`). A thin extension would build a Claude-shaped payload, run this binary and render stdout. Community shims exist (`pi-statusline`, `pi-cc-status`). Extension API details and cache-token availability are unverified.

## Decisions

- **Internal model:** a normalised `Session` struct, populated by one input adapter per agent (`--input claude|agy|pi`). Claude first.
- **Crates:** `clap` (derive), `serde` + `serde_json`, `toml`, `thiserror`/`anyhow`. Hand-rolled ANSI, honouring `NO_COLOR`. `std::time::SystemTime`, no `chrono`.
- **Release profile:** fat LTO, one codegen unit, `panic = "abort"`, stripped.
- **Config:** starship-style TOML, schema to be designed in its own plan.
