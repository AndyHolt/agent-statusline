# agent-statusline: Antigravity (`agy`) adapter plan

Status: proposed. Nothing in this plan is implemented until the code and tests say so.

## Goal

`agent-statusline --agent agy` reads the Antigravity CLI status line payload on stdin and prints the same line as for Claude Code minus the cache segment: model and context window usage (used / available). The same guarantees hold (never fail loudly, exit 0, low single-digit milliseconds, no I/O on the hot path beyond stdin and stdout). Background for the existing design is in `docs/design.md`; the roadmap line this delivers is "Antigravity adapter (cache source to be determined)" in `docs/roadmap.md`.

## Research findings

Sources: <https://antigravity.google/docs/cli/statusline/> (read 2026-12-23), the official example <https://github.com/google-antigravity/antigravity-cli/blob/main/examples/statusline/statusline.sh>, Gemini API caching docs <https://aistudio.google.com/docs/caching>, and the installed `agy` 1.6.1 on the maintainer's machine. Record these in `docs/design.md` in commit 1.1, replacing the current short Antigravity section.

### How the status line is configured

- User-level file only: `~/.gemini/antigravity-cli/settings.json`. The docs mention no project-level file or merge rules.
- Block shape:

  ```json
  { "statusLine": { "type": "command", "command": "agent-statusline --agent agy" } }
  ```

- Properties: `command` (string), `type` (`"command"`, the only value, optional), `padding` (integer, blank lines above), `enabled` (bool, default `true`), `stack_with_default` (bool, default `false`: show our line below the built-in one instead of replacing it).
- `statusLine` must be an object; a bare `true`/`false` is read as an object with no `command`.
- Execution: `sh -c` on Unix (`cmd /c` on Windows); a leading `~` in `command` expands to the home directory; runs when agent state changes, at most once per 300 ms; a run over 5 s is killed; after 30 consecutive failures the line is disabled for the session (`/statusline enable` retries). **There is no timer**, unlike Claude's `refreshInterval`, so a countdown only updates when state changes.
- Multi-line output and ANSI colour are supported. Our binary already prints one line and respects `NO_COLOR`.
- `/statusline enable` and `/statusline delete` exist as slash commands. Not verified whether there is a `/statusline` setup command that writes the config.
- Built-in `usageIndicators` (`context`, `quota`, `reset`) in the same file. `context` stays visible with a custom line, so users may want it off to avoid a duplicate; mention in the README only.

### What arrives on stdin

Same transport as Claude Code, but a different schema. Per the docs, "omitted" fields are absent rather than `null`.

| Field | Notes for us |
|---|---|
| `model` | Object or `null` (until a model is selected). `id`, `display_name`, optional `effort` (`low` to `max`). |
| `context_window.context_window_size` | **`0` means unknown** (the docs say "`0` if unknown"). This differs from Claude, where `0` is a value. |
| `context_window.total_input_tokens`, `total_output_tokens` | Whether `total_input_tokens` is the current context or a cumulative session total is **not stated**. See "Decisions" 1. |
| `context_window.used_percentage`, `remaining_percentage` | Provided; basis (full window or compact window) not stated. |
| `context_window.current_usage` | `null` before the first model response. Keys seen in the docs' example: `input_tokens`, `output_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`. |
| `exceeds_200k_tokens` | bool or `null`. |
| `transcript_path` | The file may not exist yet. Reported wrong in some versions (CLI 1.5.17 on macOS, 1.5.32), per community projects. Format undocumented (`transcript.jsonl`). Not used. |
| Others | `cwd`, `session_id`, `conversation_id`, `conversation_title`, `workspace`, `version`, `agent`, `product` (`antigravity`), `quota`, `agent_state`, `vcs`, `cycle_mode`, `sandbox`, `subagents`, `artifact_count`, `plan_tier`, `email`, `pending_input_count`, `tool_confirmation_pending`, `task_count`, `terminal_width`, `vim`, `cost`. Candidates for later segments; `email` is personal data and must never be rendered or logged by default. |

### Cache: there is no `prompt_cache`

- The payload has **no** `warm`, `expires_at` or `ttl`. Antigravity talks to Gemini, which uses implicit caching: the docs state it "is opportunistic and offers no guaranteed retention window", and no field reports an expiry. A hot/cold countdown therefore cannot be computed honestly. A hard-coded TTL would repeat the mistake `docs/design.md` records against the legacy shell script.
- The only cache evidence is `current_usage.cache_read_input_tokens` for the latest response. A community renderer reports that `cache_creation_input_tokens` is not populated by upstream `agy`; treat it as unreliable.
- The official example script does not use `current_usage`, `transcript_path` or cache fields, and the transcript format is undocumented, so reading it would break the "no transcript scanning" rule on a guess.
- The on-disk conversation store in `~/.gemini/antigravity-cli/conversations/` is SQLite (`*.db`), not a text transcript. Not an option.

**Behaviour for v1: show no cache segment for Antigravity.** Gemini's implicit caching has no expiry to report, and a token count from the last response is not the hot/cold signal the segment exists to give. Omitting it avoids clutter without value (see Decisions 2).

## Decisions (agreed with the maintainer, recorded in `docs/design.md` in commit 1.1)

1. **Context figures.** `used` is `context_window.total_input_tokens` and `window` is `context_window_size`, both as returned. Verified on 2026-12-23 against a real agy 1.6.1 session (Gemini Carbon, three turns): `total_input_tokens` is the live context, not a cumulative total (14,736, 14,820, 14,970, 15,194; the last matches `/context` at 15.2k). `used_percentage` is **not** used: it is measured against agy's auto-compaction ceiling (512k, `15194 / 512000 = 2.9676%`), while `context_window_size` is the model maximum (1,048,576), so the two bases differ. The line therefore reads `15.2k / 1.0M (1%)` against `/context`'s `15.2k/512.0k (3.0%)`. This discrepancy is accepted deliberately: we show the payload's own figures and do not derive a window from the percentage, since the ceiling is undocumented, has changed between versions (about 256k, then 512k), can be moved with `AGY_CLI_AUTO_COMPACT_OVERRIDE` and can silently fall back to the default. Record the sources (statusline docs; agy issues #1245, #1953, #2028, #2652) and the discrepancy in `docs/design.md`, and mention in the README that the percentage is of the model window, not agy's compaction ceiling. The sanitised capture becomes a fixture in commit 1.4. Observed before the first response: `model` is `null`, `context_window_size` is `0`, token totals are `0`, `current_usage` is `null`; after it, `current_usage` is populated and the totals are non-zero.
2. **No cache segment for agy.** Add `CacheState::NotApplicable` ("the agent has no prompt cache to report"), distinct from `NotObserved` (`n/a`, "caching off or not reported"). The renderer omits the segment and its separator for it, so the line is `model | context`. `cache_read_input_tokens`, `cache_creation_input_tokens` and the rest of `current_usage` are not read. Existing states and wording do not change.
3. **`context_window_size` of `0` means unknown.** Map absent, `null` and `0` to `window: None`, which the renderer already shows as `?`, rather than rendering a literal `0`. The Claude adapter keeps `0` as a value; the difference is documented and tested.
4. **Flag value.** `--agent agy`, matching the design note (`--agent claude|agy|pi`), with `antigravity` accepted as an alias via clap's `#[value(alias = "antigravity")]`. The alias is delivered in this change with its docs and tests (commits 1.5 and 1.6). `agy` stays the canonical name in the README snippet and `--help`.

## Scope decisions

- **Same output, new adapter.** No change to segment wording or colour for existing states. The only renderer change is omitting the cache segment for `NotApplicable`.
- **No new dependencies.** `serde`, `serde_json`, `num-traits` and the existing `lenient` helpers are enough. Share the lenient deserialisers between adapters by moving them to a small private module (for example `input/lenient.rs`) rather than copying them. This is a refactor needed by the feature, not an unrelated one.
- **No config handling.** The binary does not read or write `settings.json`; the README documents the snippet. Auto-installing it would be outward-facing behaviour and belongs to a separate plan.
- **Unverified fields stay unused.** Only `model`, `context_window` and `current_usage` are read. `quota`, `cost`, `agent_state`, `email` and the rest are out of scope.

## Library and CLI changes

| Area | Change |
|---|---|
| `src/input/agy.rs` (new) | Tolerant serde structs and `parse(&str) -> Result<Session, Error>`, same signature as `claude::parse`. |
| `src/input/mod.rs` | `pub mod agy;` and the shared lenient helpers. |
| `src/session.rs` | `CacheState::NotApplicable`. Existing variants and their meanings do not change. |
| `src/render.rs` | Omit the cache segment and its separator for `NotApplicable`; covered by tests. |
| `src/lib.rs` | Replace `status_line_claude` with `status_line(kind, input, now, style)` (or add `status_line_agy`) so the degrade-on-unreadable-input logic is shared, not duplicated. Keep `DEGRADED_LINE` behaviour identical. |
| `src/main.rs` | Add `Agy` to `AgentKind` (`--agent agy`, alias `antigravity`) and dispatch. The default stays `claude`. |
| `fixtures/` | `agy-statusline.json` (sanitised real payload) plus edge cases, see below. |
| README, `docs/design.md`, `docs/roadmap.md` | Setup snippet, schema table, caveats, tick the roadmap item. |

## PR 1: Research record and Antigravity adapter

Branch: `feat/antigravity`. No change to Claude behaviour.

**Commit 1.1: `docs: record Antigravity payload field semantics`**
- Docs only, and the gate for the rest. Replace the Antigravity section of `docs/design.md` with the findings above: configuration, execution behaviour, a per-field table in the same format as the Claude one (absent, `null`, zero or empty, meaning, source, date), the cache conclusion and the segment fallbacks.
- Record the Decisions above, including the payload capture and the window discrepancy from Decisions 1. Later commits implement what this one records and do not decide wording or semantics.
- Fix the existing line "no `prompt_cache` ... transcript format has not been verified" to say why the transcript is not used.

**Commit 1.2: `refactor: share lenient deserialisers between adapters`**
- Move `lenient` and `lenient_u64` (and any helper they depend on) from `input/claude.rs` to a shared private module. No behaviour change; existing Claude tests pass untouched.

**Commit 1.3: `feat: parse Antigravity payload into a session`**
- `input/agy.rs`, `Payload` with every field optional, `#[serde(default)]`, no `deny_unknown_fields`, `null` and wrong types become unknown, negative, fractional or non-finite numbers become unknown (never clamped).
- Mapping per commit 1.1:
  - model: `display_name` if non-empty, else `id` if non-empty, else unknown. `model: null` is unknown.
  - context: `window` is `None` for absent, `null` or `0`; `used` is `total_input_tokens` (Decisions 1).
  - cache: always `NotApplicable`.
- Table-driven tests: full fixture, `{}`, every field `null`, `model: null`, `context_window_size: 0`, `current_usage` present and `null` (no effect on output), integral floats, wrong types, unknown extra fields, malformed JSON (`Err`, no panic).

**Commit 1.4: `test: add Antigravity payload fixtures`**
- Sanitised fixtures: typical mid-session, before first response (`current_usage: null`, `model: null`), unknown window (`0`), large context (over 200k), with `current_usage` cache fields populated (confirming they are ignored). Use them from the adapter tests.

**Commit 1.5: `feat: wire --agent agy`**
- `AgentKind::Agy` with `#[value(alias = "antigravity")]`, library dispatch as in the table above. Degrade on unreadable input exactly as for Claude.
- Integration tests in `tests/` run the binary with `--agent agy` and piped fixtures (both `agy` and the `antigravity` alias, and `-a agy`) and a scrubbed environment (`env_clear`, explicit `NO_COLOR`): payload in, line out, exit 0; empty, malformed and oversize input print `DEGRADED_LINE`. No real clock: the agy path has no cache segment or countdown, so output is time-independent.
- Add an `agy` case to `make run` (or a `make run-agy` target) only if it stays consistent with the Makefile style.

**Commit 1.6: `docs: document Antigravity setup`**
- README: the `statusLine` snippet for `~/.gemini/antigravity-cli/settings.json`, the `--agent agy` flag (and its `antigravity` alias), the note that Antigravity reports no cache expiry so no cache segment is shown, that there is no refresh timer, and the `usageIndicators` overlap. Check `--help` advertises only implemented behaviour.
- Roadmap: tick the Antigravity adapter and record the no-cache-segment decision.

Checks: `make check`, `make run` with the agy fixture and with `NO_COLOR=1`, `make bench` against the agy fixture to confirm the overhead over `/usr/bin/true` is unchanged, `make deny`.

## Cross-cutting rules

- One commit-sized change at a time, left uncommitted for review (AGENTS.md); the splits above are the intended boundaries for the maintainer.
- Do not guess payload fields: every field the adapter reads must trace to the docs or a real, sanitised payload, with the source recorded in `docs/design.md`.
- Fixtures must not contain the maintainer's email, home directory, session ids or workspace paths.
- Re-check the Antigravity docs when implementing; the payload has already changed between 1.5.x and 1.6.x (the `transcript_path` bugs).
- British spelling in prose; `color` and JSON keys stay as the external API spells them.

## Risks and mitigations

- **Schema drift:** every field is optional and lenient; unknown becomes a fallback segment, not an error.
- **Misleading context figure** if `total_input_tokens` is cumulative: verified live (Decisions 1); the remaining risk is the 1M versus 512k window discrepancy with `/context`, which is documented rather than hidden.
- **No cache segment:** a known difference from Claude, documented rather than faked. Revisit if Antigravity adds an expiry field.
- **30-failure disable:** the binary always exits 0, so it cannot trip the failure counter through bad input. A missing binary on `PATH` would; the README should suggest an absolute path or `make install` location.

## Out of scope (later plans)

TOML config, extra segments from agy data (`quota`, `cost`, `agent_state`, `vcs`, `effort`), reading the transcript, an installer that edits `settings.json`, the Pi adapter.
