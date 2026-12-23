# agent-statusline: dev-environment scaffold plan

## Context

`agent-statusline` will be a fast Rust CLI that renders status lines for coding agents (Claude Code first, then Antigravity `agy` and Pi). It replaces `~/.claude/cache-statusline.sh`, which spawns `jq`/`tail`/`date` on every refresh and parses the transcript to guess cache age. Goal: low-ms runtime so `refreshInterval` can drop from 5s to 1s; starship-style TOML config.

This plan covers **scaffolding only** (dev env + agentic env + recorded design decisions). No feature code. The repo currently holds just `cargo init` output (edition 2024, no deps, `.gitignore` = `/target`).

## Research findings (recorded in `docs/design.md` + README)

**Cache TTL: no transcript parsing needed.** Claude Code >= 2.1.251 (local: 2.1.352) sends a `prompt_cache` object on stdin: `warm`, `ttl` (`"5m"`/`"1h"`), `expires_at` (epoch s, `null` if last response had no cache tokens), `caching_observed`, `hit_ratio`, `recache_tokens_if_cold`, etc. Remaining TTL = `expires_at - now`. It is authoritative (accounts for 5m vs 1h TTL; the bash script hard-codes 300s, which is wrong on subscriptions where the main conversation gets 1h). Absent until first API response, so render "no cache yet". `caching_observed:false` => caching off/unsupported by provider. Fallback for older versions: none planned for v1.

**Other v1 fields:** `model.display_name`; `context_window.{context_window_size, total_input_tokens, used_percentage}` (note: since v2.1.336 `used_percentage` is relative to the *auto-compact window*, so for "used / available" compute from `total_input_tokens` / `context_window_size`). `used_percentage`/`current_usage` may be null early.

**Refresh:** event-driven with 300ms debounce, in-flight script cancelled on new update; `refreshInterval` (min 1s) adds a timer. Also re-runs when `expires_at` is reached.

**Antigravity (`agy`):** native command hook, same shape as Claude Code (`~/.gemini/antigravity-cli/settings.json` -> `statusLine{type:"command",command,...}`, JSON on stdin, 300ms throttle, 5s kill, no timer). Payload mirrors Claude's (`model`, `context_window`) but **has no `prompt_cache`** — cache countdown would need transcript/state; unverified. Source: antigravity.google/docs/cli/statusline.
**Pi:** no command hook; TypeScript extensions (`ctx.ui.setFooter`). Needs a thin TS shim that pipes Claude-shaped JSON to our binary (existing community shims: `pi-statusline`, `pi-cc-status`). Pi extension API details unverified — revisit when we get there.
=> Design: internal normalised `Session` struct + per-harness input adapters (`--agent claude|agy|pi`), Claude adapter first.

**Crate decisions (clear answers, no need to ask):**
| Need | Choice | Why |
|---|---|---|
| CLI | `clap` (derive) | standard |
| Input JSON | `serde` + `serde_json` | standard; all fields `Option`, `#[serde(default)]`, no `deny_unknown_fields` (schema grows) |
| Config | `toml` + `serde` | starship-style TOML |
| Errors | `anyhow` in `main`, `thiserror` in lib | convention |
| Colour | hand-rolled ANSI initially (or `owo-colors`) | zero-cost, honour `NO_COLOR` |
| Time | `std::time::SystemTime` | no `chrono` needed with epoch-second input |
Release profile: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`. Perf checked later with `hyperfine`; keep deps minimal (no regex, no async runtime).

## Scaffold deliverables

### 1. Cargo / Rust
- `Cargo.toml`: add `description`, `license = "MIT"`, `repository`, `rust-version` (pin to current stable, 1.100), `[lints.rust] unreachable_pub/unsafe_code="forbid"`, `[lints.clippy] all = warn, pedantic = warn` (selected allows), `[profile.release]` above. No runtime deps yet (added with first feature) — optionally add `clap` only to prove the wiring; **plan: leave deps empty**, keep `main.rs` as-is.
- Restructure as lib + bin: `src/lib.rs` (logic, testable) + `src/main.rs` (thin clap wrapper) — do when first feature lands; scaffold keeps a trivial `lib.rs` with one unit test so `cargo test` is meaningful in CI.
- `rustfmt.toml` (`edition = "2024"`), `rust-toolchain.toml` (`channel = "stable"`, components rustfmt+clippy).
- `deny.toml` + `cargo deny check` in CI (licences, advisories, bans) via `EmbarkStudios/cargo-deny-action`. Not run via prek (not installed locally).

### 2. Repo hygiene files
- `.gitignore` (extend: `/target`, `.DS_Store`, `*.profraw`, `.env*`), `.gitattributes` (`* text=auto eol=lf`), `.editorconfig` (copy viewmd's, tab for Makefile).
- `LICENSE` (MIT, Andy Holt, 2026), `README.md` (purpose, status, install/config snippet for Claude Code `statusLine` with `refreshInterval: 1`, design pointer), `CHANGELOG.md` skipped for now.
- `.github/dependabot.yml`: `github-actions` + `cargo`, weekly, grouped.
- `.github/pull_request_template.md` (short checklist: `make check`, tests, docs).

### 3. prek (`.pre-commit-config.yaml`, modelled on viewmd/wordsearch-generator)
- `minimum_prek_version: '0.6.0'`, `default_stages: [pre-commit, manual]`.
- builtin: `no-commit-to-branch (main)` [pre-commit only], `check-added-large-files`, `check-case-conflict`, `check-merge-conflict`, `check-toml`, `check-yaml`, `check-json`, `pretty-format-json (--indent 2 --no-sort-keys)`, `detect-private-key`, `trailing-whitespace (md linebreak ext)`, `end-of-file-fixer`.
- gitleaks (pinned SHA, staged + manual history-scan hook, as viewmd).
- local rust hooks: `cargo fmt --all --check`-style fixer (`cargo fmt --all --`), `cargo clippy --all-targets --all-features -- -D warnings` (serial, `pass_filenames: false`), plus `cargo test --locked` on `manual` stage only so commits stay fast but `prek -a`/CI runs tests (satisfies "prek -a build and tests").
- Verify with `prek validate-config` and `prek run --all-files --skip no-commit-to-branch`.

### 4. Makefile (self-documenting `help` default, like viewmd)
`setup` (validate config + `prek install`), `build`, `release`, `run` (`ARGS=`; pipes sample JSON), `test`, `fmt`, `lint` (clippy -D warnings), `check` (`prek run --stage manual --all-files`), `deny`, `bench` (hyperfine against `fixtures/claude-statusline.json`), `clean`. `PREK ?= prek`, `CARGO ?= cargo`.

### 5. GitHub Actions (SHA-pinned via `gh api repos/<o>/<r>/commits/<tag>` at write time; `permissions: contents: read`; `persist-credentials: false`; concurrency cancel-in-progress)
- `ci.yml` (push main + PR): job `prek` — checkout (fetch-depth 0 for gitleaks), install prek (`j178/prek-action`), `dtolnay/rust-toolchain@stable` + `Swatinem/rust-cache`, `prek run --all-files --skip no-commit-to-branch` (runs fmt, clippy, tests). Job `build-test` — matrix ubuntu + macos: `cargo build --locked`, `cargo test --locked` (macOS matters: this is a local-machine tool). Job `deny` — cargo-deny-action. Single required status check set for branch protection.
- Release workflow deferred (cargo-dist/release-please later, noted in README roadmap).
- After first push: suggest enabling branch protection on `main` (require CI + PR) via `gh api` — will confirm with user before touching remote settings.

### 6. Agentic dev environment (cross-harness)
- `AGENTS.md` (canonical), modelled on virga's: project overview, repo structure, make targets, **review-first workflow (one commit-sized change, never `git commit`/push unless told)**, Rust style (British spelling, clippy pedantic, no `unwrap` in non-test code, `anyhow`/`thiserror`, minimal deps with justification), testing (table-driven, fixtures in `tests/fixtures`, never depend on user `~/.claude`/real clock — inject `now`), CLI standards (stdin JSON → stdout; **must never fail loudly**: on bad input print a degraded line and exit 0; no panics; performance budget low-ms, no network/subprocess/`git` calls on hot path), security notes (stdin untrusted, no shell), definition of done.
- **No `CLAUDE.md`.** Per https://code.claude.com/docs/en/memory#agents-md, Claude Code reads `AGENTS.md` natively when no `CLAUDE.md`/`CLAUDE.local.md` exists in the working directory or above. Caveat: a personal `~/.claude/CLAUDE.md` is user-scope and unaffected, but any `CLAUDE.md` in a parent dir (e.g. `~/Code/CLAUDE.md`) would suppress `AGENTS.md` — I'll check for that during step 4 and, if one exists, add a `CLAUDE.md` -> `AGENTS.md` symlink (macOS/Linux only; Windows not a concern). agy and Pi are expected to read `AGENTS.md` natively (verify when adding those adapters).
- `.agents/plans/` for durable design/roadmap docs (viewmd convention): `.agents/plans/roadmap.md` (v1 scope: model, context, cache; later: git, cost, rate limits, agy/Pi adapters, config schema) and `docs/design.md` (research findings above, field mapping, decisions).
- `fixtures/claude-statusline.json`: sample payload copied from the official docs (used by `make run`/`bench` and later tests).
- No `.claude/` settings committed; local-only permissions stay in `settings.local.json` (gitignored).

## Order of work (each a commit-sized change, left uncommitted for review per AGENTS.md)
> **Status 2026-12-21:** steps 0–4 implemented; `make check` passes locally. CI not yet exercised (needs a pushed PR). `cargo deny` not run locally (not installed).


0. **Move this plan into the repo** as `.agents/plans/dev-environment-scaffold.md` (viewmd convention; cross-harness, version-controlled). Tick off steps there as they complete; AGENTS.md points to `.agents/plans/`. Nothing stays in `~/.claude/plans` as the source of truth.
1. Cargo/Rust config + toolchain + `lib.rs` stub test + fixtures + hygiene files + LICENSE
2. prek config + Makefile
3. GitHub workflows + dependabot + PR template
4. AGENTS.md (no CLAUDE.md) + `.agents/plans` + `docs/design.md` + README

## Verification
- `cargo build --locked && cargo test --locked && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
- `prek validate-config && prek run --all-files --skip no-commit-to-branch` (clean on second run = hooks idempotent)
- `make help`, `make check`, `make run` (works with fixture)
- Workflow YAML: `prek` `check-yaml`; `gh workflow` can't dry-run, so validate by opening a PR once pushed and confirming both CI jobs go green (needs user OK to push/create branch).
- Confirm Claude Code loads `AGENTS.md` (`/memory` in a fresh session shows it).

## Out of scope / open items
- Feature implementation (parsing, config schema, renderers) — separate plan next.
- agy cache TTL source and Pi extension API — to verify at adapter time.
- Remote settings (branch protection) — only on user approval.
