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

### Field semantics and segment fallbacks (v0.1)

Source: <https://code.claude.com/docs/en/statusline> ("Available data", "Fields that may be absent/null", "Context window fields", "Prompt cache fields") and <https://code.claude.com/docs/en/prompt-caching>, read 2026-12-22. Rows marked *unspecified* are not covered by the docs; the behaviour shown is a maintainer decision (2026-12-22), and the adapter treats them defensively.

Principle: absent or `null` means **unknown**; a present `0` or empty value is a **value**. They must render differently.

| Field | Absent / `null` | Zero / empty | Notes |
|---|---|---|---|
| `model.display_name` | *unspecified* (never listed as optional) => unknown | empty string *unspecified* => treated as unknown | Preferred model label. |
| `model.id` | *unspecified* => unknown | empty string => unknown | Fallback label when `display_name` is unknown. |
| `context_window.context_window_size` | *unspecified* => window unknown | `0` is a value (explicit zero window) | Maximum window in tokens. |
| `context_window.total_input_tokens` | *unspecified* => used unknown | `0` is documented: "`0` before the first API response" => used is zero | Input + cache reads + cache writes, from the latest response. Used for "used". |
| `context_window.used_percentage` | `null` early in the session | n/a | **Not used.** Relative to the auto-compact window since 2.1.336. |
| `context_window.current_usage` | `null` until first response; `null` or all zero after `/compact` | n/a | Not used in v0.1. |
| `prompt_cache` | Absent until the main conversation's first API response (2.1.251+) | n/a | Absent => no cache yet. |
| `prompt_cache.caching_observed` | *unspecified* inside the object | `false` => prompt caching off or not reported by provider | `false` => not observed (shown as `n/a`, not cold). |
| `prompt_cache.warm` | *unspecified* inside the object | `false` => cold; also `false` when the last response reported no cache tokens, even if `caching_observed` is `true` | `true` => within TTL. |
| `prompt_cache.expires_at` | `null` when the last response reported no cache tokens | epoch seconds; `0` is not special | Remaining = `expires_at - now`. |
| `prompt_cache.ttl` | *unspecified* | n/a | `"5m"` or `"1h"`. Not needed: `expires_at` already accounts for it. |

Derived rules for the Claude adapter:

- **Model:** `display_name` if non-empty, else `model.id` if non-empty, else unknown.
- **Context:** `used` and `window` are mapped independently, so partial knowledge is preserved.
- **Cache state**, in order: `prompt_cache` absent or `null` => `Unknown`; `caching_observed == false` => `NotObserved`; `warm == false` => `Cold`; `warm == true` => `Warm { expires_at }` (`None` when `expires_at` is `null`/absent, which the docs do not describe for a warm cache; shown as hot with unknown time). A missing `warm` is *unspecified* and is treated as `Cold` (not known to be warm). A missing `caching_observed` is not `false`, so it does not mean `NotObserved`.
- Numeric fields are read permissively, per "Parse, don't validate" under Decisions: integral floats such as `15500.0` are accepted as whole numbers (whether or not Claude Code currently sends them). Numbers outside the unsigned range (negative, fractional, non-finite) are treated as unknown rather than clamped.

Segment fallback wording (constants in the renderer, covered by tests):

| Segment | Case | Text |
|---|---|---|
| Model | known | the label |
| Model | unknown | `Model not known` |
| Context | used and window known | `15.5k / 200k (8%)` |
| Context | window known, used unknown | `? / 200k` |
| Context | used known, window unknown | `15.5k / ?` |
| Context | both unknown | `Context not known` |
| Cache | `Unknown` | `no cache yet` |
| Cache | `NotObserved` | `n/a` |
| Cache | `Cold` (including expiry now or in the past) | `❄️ cold` |
| Cache | `Warm`, expiry known | `🔥 4:12` |
| Cache | `Warm`, expiry unknown | `🔥 ?` |

## Antigravity CLI (`agy`)

Docs: <https://antigravity.google/docs/cli/statusline/>

Command hook with the same shape as Claude Code: `statusLine` in `~/.gemini/antigravity-cli/settings.json`, JSON on stdin, `sh -c`, 300 ms throttle, killed after 5 s, no timer. The payload mirrors Claude's `model` and `context_window`. It has **no `prompt_cache`**, so a cache countdown needs another source (transcript at `transcript_path`, or state kept between runs). The transcript format has not been verified.

## Pi

Pi has no command-based status line as far as we could verify. It uses TypeScript extensions (`ctx.ui.setFooter`). A thin extension would build a Claude-shaped payload, run this binary and render stdout. Community shims exist (`pi-statusline`, `pi-cc-status`). Extension API details and cache-token availability are unverified.

## Decisions

- **Parse, don't validate:** the payloads agents pass in are not stable, so adapters make no assumptions about the type or shape of any field and accept the widest, most general forms (for example integral floats where an integer is expected, `null`, or a value of the wrong type). All of that tolerance lives at the input boundary: each adapter turns the payload into narrowly typed, well-defined values (`Option<u64>`, enums, non-empty labels) once, during deserialisation. Code beyond the adapter, including the `Session` model and the renderer, receives only those types and never re-checks raw input. Anything that cannot be read as the expected type becomes unknown (`None`), never a clamped or guessed value.
- **Internal model:** a normalised `Session` struct, populated by one input adapter per agent (`--agent claude|agy|pi`). Claude first.
- **Crates:** `clap` (derive), `serde` + `serde_json`, `toml`, `thiserror`/`anyhow`. Hand-rolled ANSI, honouring `NO_COLOR`. `std::time::SystemTime`, no `chrono`.
- **Release profile:** fat LTO, one codegen unit, `panic = "abort"`, stripped.
- **Config:** starship-style TOML, schema to be designed in its own plan.
