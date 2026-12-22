# AGENTS.md

## Project overview

`agent-statusline` is a Rust command-line tool that renders status lines for coding agents. Claude Code is the first target; Antigravity (`agy`) and Pi follow. The agent runs the binary on every refresh, passes a JSON session object on stdin, and displays what the binary prints on stdout.

The first version shows the model, context window usage (used / available) and prompt-cache state (hot or cold, with time remaining). Layout will be configurable through a starship-style TOML file.

The repository is at the scaffolding stage: tooling and documentation exist, feature code does not. Prefer small, complete vertical slices over speculative frameworks.

Read before changing behaviour:

- `docs/design.md`: research findings, input schemas and design decisions
- `docs/roadmap.md`: roadmap. `.agents/plans/`: durable plans. A plan is intent, not evidence that a feature exists; check the code and tests.

## Repository structure

- `src/lib.rs`: logic (parsing, normalisation, rendering); keep it testable and free of I/O
- `src/main.rs`: thin binary wrapper (arguments, stdin/stdout, exit codes)
- `fixtures/`: sample agent payloads used by tests, `make run` and `make bench`
- `docs/`: design notes and roadmap; `.agents/plans/`: plans
- `.github/workflows/ci.yml`: CI; `.pre-commit-config.yaml`: repository checks (run with `prek`)

## Development commands

Use the Make targets so local development matches CI:

```bash
make build    # debug build
make run      # run against fixtures/claude-statusline.json
make test     # tests
make fmt      # cargo fmt
make lint     # clippy, warnings are errors
make check    # every prek hook including tests (what CI runs)
make deny     # dependency audit (needs cargo-deny)
make bench    # hyperfine timing (needs hyperfine)
```

Before presenting work for review, run `make check`. Hooks can rewrite files (JSON, whitespace); review the resulting diff. For new untracked files, `git add -N <paths>` first so prek sees them. Do not hide, disable or weaken checks to make CI pass.

## Preferred working process

Work **one commit-sized change at a time, but do not create the commit**.

A commit-sized change is a small, coherent unit that can be reviewed independently. Once it is implemented and validated:

1. Stop and summarise what changed.
2. List the checks that were run and their results.
3. Call out assumptions, trade-offs and anything not tested.
4. Leave all changes uncommitted for review.
5. Wait for feedback or explicit approval before starting another commit-sized change.

Never run `git commit`, amend, tag, push or rewrite history unless explicitly instructed. Check `git status --short` before editing and preserve changes you did not make.

## Engineering standards

### Behaviour that must hold

- **Never fail loudly.** The output is shown in a live UI. On malformed or missing input, print a short degraded line and exit 0. No panics in non-test code (`unwrap`/`expect` are for tests only); the release profile aborts on panic.
- **Fast.** The target is low single-digit milliseconds per run. No network, no subprocesses (including `git`) and no transcript scanning on the hot path. Avoid heavyweight dependencies (async runtimes, regex) without a measured reason.
- **Input is untrusted and evolving.** Treat every field as optional, ignore unknown fields (never `deny_unknown_fields`) and handle `null`. Do not trust paths or strings from the payload; never invoke a shell. Accept the widest plausible forms of each field at the input boundary and convert them once into narrow types; code beyond the adapter never handles raw input (see "Parse, don't validate" in `docs/design.md`).
- **Deterministic.** Inject the current time into logic rather than calling `SystemTime::now()` deep inside it.
- Use the agent-provided data (for Claude Code, `prompt_cache.expires_at`) rather than re-deriving it from transcripts or hard-coded TTLs.

### Style

- Rust 2024; `cargo fmt`; clippy pedantic is enabled, so fix warnings or add a narrow, justified `#[allow]`.
- Errors: `thiserror` in the library, `anyhow` only in `main`.
- Use British spelling in prose, comments and messages. Keep American spelling for external APIs and field names (`color`, JSON keys).
- Comments explain intent and non-obvious constraints, not what the code does. Remove dead code.
- Write idiomatic Rust: cut with the grain of the language and its ecosystem. When code starts to accumulate workarounds and exceptions (lint suppressions, fighting the type system or borrow checker, hand-rolled handling of edge cases), stop and ask whether there is a more idiomatic, well-trodden path before pressing on.
- Prefer small, well-established, well-maintained crates over hand-rolling fiddly logic. Be cautious about heavy dependencies, especially any with a runtime or start-up cost (see "Fast"). Justify each new dependency in the change summary and make sure `make deny` passes. Keep `Cargo.lock` committed and up to date.
- Keep `#[allow]` rare, scoped as narrowly as possible (a statement, not a function or module) and accompanied by the reason it is sound.

### Testing

- Add or update tests for every behaviour change and bug fix; prefer table-driven tests.
- Test observable behaviour: payload in, rendered line out.
- Tests must not depend on the developer's `~/.claude`, home directory, environment or real clock. Use `fixtures/` and temporary directories.
- Cover missing fields, `null`s, malformed JSON, and boundaries (cache expiring exactly now, empty context window).

### CLI standards

- stdin JSON in, stdout out; diagnostics go to stderr and never alter stdout in the normal path.
- Respect `NO_COLOR`. Precedence: flags, environment variables, config file, defaults. Document deviations.
- Do not advertise unimplemented behaviour in help text or the README.

## Agent coding standards

- Read relevant code, tests and docs before proposing changes; confirm scope and avoid unrelated refactors.
- Prefer the smallest change that completely solves the problem.
- If this file, `docs/`, a plan or existing code seems to contradict the idiomatic-Rust and dependency guidance above (for example "no dependency" or "hand-rolled" decisions, or blanket lint suppressions), do not silently follow or override it. Flag the conflict in the change summary and ask which should win.
- Do not fabricate APIs, agent payload fields or test results. Verify against the agent's documentation or a real payload, and record sources in `docs/design.md`.
- Keep README, CLI help, `docs/` and this file consistent with behaviour.
- If a requirement is ambiguous and the choice affects behaviour or architecture, ask first; record minor assumptions.
- Do not add generated files, binaries or editor/local configuration.
- Review the final diff and `git status` before handing back, and state which checks ran and which did not.

## Definition of done

- The requested behaviour is implemented without unrelated changes.
- Tests cover it and `make check` passes.
- Documentation agrees with behaviour.
- The diff has been reviewed for correctness, security and accidental files.
- Changes remain uncommitted and are summarised for the maintainer.
