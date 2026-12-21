# Roadmap

Status: scaffolding complete; no feature code yet.

## v0.1: Claude Code, cache-aware

- [ ] Parse the Claude Code payload into a normalised `Session` (tolerant of missing and `null` fields)
- [ ] Segments: model, context (used / available), cache (hot/cold with time remaining, TTL aware)
- [ ] Colour thresholds for the cache countdown; `NO_COLOR`
- [ ] Degraded output on bad input; exit code 0
- [ ] `clap` interface (`--input`, `--config`)
- [ ] Benchmark (`make bench`) and record the result here

## Later

- TOML config: segment order, formats, thresholds, styles
- More segments: git branch, cost, rate limits, effort, worktree
- Antigravity adapter (cache source to be determined)
- Pi adapter (TypeScript extension shim)
- Release automation and install instructions (cargo-dist or similar)
