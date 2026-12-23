# Roadmap

Status: v0.1 feature-complete.

## v0.1: Claude Code, cache-aware

- [x] Parse the Claude Code payload into a normalised `Session` (tolerant of missing and `null` fields)
- [x] Segments: model, context (used / available), cache (hot/cold with time remaining, TTL aware)
- [x] Colour thresholds for the cache countdown; `NO_COLOR`
- [x] Degraded output on bad input; exit code 0
- [x] `clap` interface (`--agent`, `--no-color`); `--config` moves to the TOML config plan
- [x] Benchmark (`make bench`) and record the result here

### v0.1 benchmark

`make bench` (hyperfine, 20 warm-up runs, `--shell=none`, `fixtures/claude-statusline.json`, release build) on 22 December 2026, Apple M5 Pro, macOS 27.3, rustc 1.100.1. The first run recorded 3.4 ms ± 0.7 ms, but that was noisy (taken straight after the build); the figures below are from repeat runs.

| Command | Mean | σ | Memory |
| --- | --- | --- | --- |
| `/usr/bin/true` (process start-up floor) | 2.0 ms | 0.4 ms | 1.0 MiB |
| `agent-statusline` | 2.1 ms | 0.3 ms | 1.9 MiB |
| Previous shell script (`cache-statusline.sh`) | 30.2 ms | 1.4 ms | 4.8 MiB |

- **Target met:** the low single-digit millisecond target holds, so no profiling or optimisation was needed. About 95% of the time is process start-up; the binary adds roughly 0.1 to 0.2 ms over a do-nothing process. Track future regressions as overhead over the `/usr/bin/true` baseline rather than as absolute milliseconds, which vary between machines and runs.
- **Memory:** 1.0 MiB of the 1.9 MiB is the baseline for any process (dyld, libSystem, stack). The rest is the 600 KB binary, Rust's runtime and `clap`.
- **Versus the shell script:** about 14× faster and 2.5× less memory. The comparison is not like for like, and that is part of the gain. The script was a quick first version written with Claude Code. It forks `jq` two or three times, plus `tail` and `date`, and reads the last 200 lines of the transcript on every refresh. The Rust version uses the right tool for the job and a better approach: it reads `prompt_cache.expires_at` from the payload, with no subprocesses and no transcript scanning. The script was measured against a synthetic 200-line transcript so that it did its full work.

`make deny` passes with the final dependency set.

## v0.2: Antigravity

- [x] Antigravity (`agy`) adapter: model and context window, `--agent agy` (alias `antigravity`)
- [x] No cache segment for Antigravity: its payload has no cache expiry and Gemini caching is implicit, so a hot/cold state cannot be given honestly (`CacheState::NotApplicable`)
- [ ] Candidate: a `>200k` warning segment from `exceeds_200k_tokens`, once a payload with the field `true` is captured and its cost meaning is confirmed

## CI follow-ups

- [ ] Re-enable `macos-latest` in the `build-test` matrix in `.github/workflows/ci.yml`. It was dropped because GitHub-hosted macOS arm64 runners have had a capacity shortage since Nov 2026 (jobs cancelled after 15 minutes without a runner; see actions/runner-images#15291). Until then nothing builds on macOS, which matters for a local-machine tool. If capacity stays poor, run macOS on a schedule or on `main` only, not as a PR check.

## Later

- TOML config: segment order, formats, thresholds, styles
- More segments: git branch, cost, rate limits, effort, worktree
- Pi adapter (TypeScript extension shim)
- Release automation and install instructions (cargo-dist or similar)
