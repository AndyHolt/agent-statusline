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

Sources, read 2026-12-23: <https://antigravity.google/docs/cli/statusline/>, the official example <https://github.com/google-antigravity/antigravity-cli/blob/main/examples/statusline/statusline.sh>, the Gemini API caching docs <https://aistudio.google.com/docs/caching>, and real payloads captured from `agy` 1.6.1 (three turns, Gemini Carbon). Re-check when implementing changes; the payload has already changed between 1.5.x and 1.6.x.

### Configuration and execution

- User-level file only: `~/.gemini/antigravity-cli/settings.json`. The docs mention no project-level file or merge rules.
- Block: `{ "statusLine": { "type": "command", "command": "agent-statusline --agent agy" } }`. Properties: `command`, `type` (`"command"` only, optional), `padding` (integer, blank lines above), `enabled` (default `true`), `stack_with_default` (default `false`: show our line below the built-in one instead of replacing it). `statusLine` must be an object.
- `sh -c` on Unix; a leading `~` in `command` expands to the home directory. It runs when agent state changes, at most once per 300 ms; a run over 5 s is killed; after 30 consecutive failures the line is disabled for the session (`/statusline enable` retries). **There is no timer**, unlike Claude's `refreshInterval`.
- Multi-line output and ANSI colour are supported.
- The built-in `usageIndicators` (`context`, `quota`, `reset`) live in the same file. `context` stays visible with a custom line, so users may want it off to avoid a duplicate.

### Field semantics and segment fallbacks

"Observed" means seen in the captured 1.6.1 payloads. Rows marked *unspecified* are not covered by the docs.

| Field | Absent / `null` | Zero / empty | Notes |
|---|---|---|---|
| `model` | `null` until a model is selected (observed) | n/a | Object with `id`, `display_name` and optional `effort`. |
| `model.display_name`, `model.id` | *unspecified* => unknown | empty string => unknown | Same preference as Claude: `display_name`, then `id`. Observed: both equal `Gemini Carbon (Medium)`. |
| `context_window.context_window_size` | *unspecified* => window unknown | **`0` means unknown** (docs: "`0` if unknown"; observed `0` before a model is selected) | The model's maximum (observed 1,048,576). Differs from Claude, where `0` is a value. |
| `context_window.total_input_tokens` | *unspecified* => used unknown | `0` before the first response (observed) | The **live context**, not a cumulative total: it grew 14,736, 14,820, 14,970, 15,194 over three turns and matched `/context` (15.2k). Used for "used". |
| `context_window.used_percentage` | *unspecified* | `0` before the first response | **Not used.** Measured against agy's auto-compaction ceiling, not `context_window_size` (see below). |
| `context_window.current_usage` | `null` before the first response (docs, observed) | n/a | Per-response token counts; includes cache fields. **Not used.** |
| `exceeds_200k_tokens` | `null` before the first response (observed) | `false` observed | Bool. Meaning for cost is unverified. **Not used.** |
| `transcript_path` | *unspecified* | n/a | The file may not exist yet and was reported wrong in some versions. Format undocumented. **Not used.** |
| `email` | absent early (observed) | n/a | Personal data. Never rendered, logged or stored in fixtures. |

Other fields seen but not read: `cwd`, `session_id`, `conversation_id`, `conversation_title`, `workspace`, `version`, `product`, `agent_state`, `sandbox`, `plan_tier`, `terminal_width`; documented: `agent`, `quota`, `vcs`, `cycle_mode`, `subagents`, `artifact_count`, `pending_input_count`, `tool_confirmation_pending`, `task_count`, `vim`, `cost`. Candidates for later segments.

Derived rules for the Antigravity adapter:

- **Model:** as for Claude.
- **Context:** `used` is `total_input_tokens`; `window` is `context_window_size`, with absent, `null` and `0` all unknown. Both are shown as returned.
- **Cache:** always `NotApplicable`; no cache segment is rendered.
- Numeric fields are read as for Claude (see "Parse, don't validate"): non-negative whole numbers, otherwise unknown.

### Context window: 1M window, 512k compaction ceiling

`context_window_size` is the model maximum (1,048,576), but `used_percentage` is measured against agy's auto-compaction ceiling: `15194 / 512000 = 2.9676%`, which is what the payload reported, and `/context` showed `15.2k/512.0k tokens (3.0%)`. The ceiling is undocumented in the status line docs. User reports on the agy issue tracker say it was about 256k in early versions, is 512k by default now, can be moved with `AGY_CLI_AUTO_COMPACT_OVERRIDE` and can silently fall back to the default after a resume or tier refresh, and that `used_percentage` is uncapped (over 100% when compaction fails to fire). References: [#1245](https://github.com/google-antigravity/antigravity-cli/issues/1245), [#1953](https://github.com/google-antigravity/antigravity-cli/issues/1953), [#2028](https://github.com/google-antigravity/antigravity-cli/issues/2028), [#2652](https://github.com/google-antigravity/antigravity-cli/issues/2652).

Decision (2026-12-23): show the payload's own figures and compute our percentage from them, so the line reads `15.2k / 1M (1%)` where `/context` reads 3%. We do not derive a window from `used_percentage`: the ceiling is a moving, undocumented value. The README says the percentage is of the model window, not of agy's compaction threshold.

### Cache: there is no `prompt_cache`

- The payload has no `warm`, `expires_at` or `ttl`. Antigravity talks to Gemini, which uses implicit caching: the docs state it "is opportunistic and offers no guaranteed retention window". A hot/cold countdown cannot be computed honestly, and a hard-coded TTL would repeat the mistake recorded against the legacy shell script above.
- `current_usage.cache_read_input_tokens` is the only cache evidence (non-zero from the second response in the capture). `cache_creation_input_tokens` was `0` throughout, and a community renderer reports upstream `agy` does not populate it. A token count from the last response is not the hot/cold signal this segment exists to give.
- The transcript is not used. Its format is undocumented, `transcript_path` has been wrong in some versions, and reading it would break the "no transcript scanning" rule on a guess. The on-disk conversation store in `~/.gemini/antigravity-cli/conversations/` is SQLite, not a text transcript.

Decision (2026-12-23): show no cache segment for Antigravity. The renderer omits the segment and its separator for `CacheState::NotApplicable`, distinct from `NotObserved` (`n/a`, "caching off or not reported"), so the line is `model | context`.

### Fixtures

`fixtures/agy-*.json` are sanitised from the captured payloads: only the fields the adapter reads, plus a few harmless ones (`version`, `product`, `agent_state`, `terminal_width`). `email`, paths, ids and workspace details are removed. `agy-statusline`, `agy-before-first-response` and `agy-first-response` are real captures; `agy-unknown-window` (window set to `0` with a model present) and `agy-large-context` (over 200k tokens, `exceeds_200k_tokens: true`) are constructed from a capture, because those states were not reached.

### Segment fallbacks (Antigravity)

| Segment | Case | Text |
|---|---|---|
| Model | known / unknown | the label / `Model not known` |
| Context | as for Claude | `15.2k / 1M (1%)`, `15.2k / ?`, `Context not known` |
| Cache | always | omitted |

### `exceeds_200k_tokens`

Not used. Some Gemini Pro models charge more for prompts over 200k tokens ([pricing](https://ai.google.dev/gemini-api/docs/pricing)), but nothing links that to agy quota, the model in the capture is unidentified, and the field has only been seen as `null` and `false`. A `>200k` warning segment is a candidate for later, once a payload with the field set to `true` has been captured.

### Flag value

`--agent agy`, matching the decision below, with `antigravity` accepted as an alias.

## Pi

Pi has no command-based status line as far as we could verify. It uses TypeScript extensions (`ctx.ui.setFooter`). A thin extension would build a Claude-shaped payload, run this binary and render stdout. Community shims exist (`pi-statusline`, `pi-cc-status`). Extension API details and cache-token availability are unverified.

## Decisions

- **Parse, don't validate:** the payloads agents pass in are not stable, so adapters make no assumptions about the type or shape of any field and accept the widest, most general forms (for example integral floats where an integer is expected, `null`, or a value of the wrong type). All of that tolerance lives at the input boundary: each adapter turns the payload into narrowly typed, well-defined values (`Option<u64>`, enums, non-empty labels) once, during deserialisation. Code beyond the adapter, including the `Session` model and the renderer, receives only those types and never re-checks raw input. Anything that cannot be read as the expected type becomes unknown (`None`), never a clamped or guessed value.
- **Internal model:** a normalised `Session` struct, populated by one input adapter per agent (`--agent claude|agy|pi`). Claude first.
- **Crates:** `clap` (derive), `serde` + `serde_json`, `toml`, `thiserror`/`anyhow`. Hand-rolled ANSI, honouring `NO_COLOR`. `std::time::SystemTime`, no `chrono`.
- **Release profile:** fat LTO, one codegen unit, `panic = "abort"`, stripped.
- **Config:** starship-style TOML, schema to be designed in its own plan.
