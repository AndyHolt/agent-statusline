# Roadmap

Status: v0.1 feature-complete except the benchmark record.

## v0.1: Claude Code, cache-aware

- [x] Parse the Claude Code payload into a normalised `Session` (tolerant of missing and `null` fields)
- [x] Segments: model, context (used / available), cache (hot/cold with time remaining, TTL aware)
- [x] Colour thresholds for the cache countdown; `NO_COLOR`
- [x] Degraded output on bad input; exit code 0
- [x] `clap` interface (`--input`, `--no-color`); `--config` moves to the TOML config plan
- [ ] Benchmark (`make bench`) and record the result here

## CI follow-ups

- [ ] Re-enable `macos-latest` in the `build-test` matrix in `.github/workflows/ci.yml`. It was dropped because GitHub-hosted macOS arm64 runners have had a capacity shortage since Nov 2026 (jobs cancelled after 15 minutes without a runner; see actions/runner-images#15291). Until then nothing builds on macOS, which matters for a local-machine tool. If capacity stays poor, run macOS on a schedule or on `main` only, not as a PR check.

## Later

- TOML config: segment order, formats, thresholds, styles
- More segments: git branch, cost, rate limits, effort, worktree
- Antigravity adapter (cache source to be determined)
- Pi adapter (TypeScript extension shim)
- Release automation and install instructions (cargo-dist or similar)
