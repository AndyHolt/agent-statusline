.DEFAULT_GOAL := help

PREK  ?= prek
CARGO ?= cargo
FIXTURE ?= fixtures/claude-statusline.json

.PHONY: help setup build release install run test fmt lint check deny bench clean
help:
	@printf '%s\n' \
		'make setup    Validate the hook config and install the Git hook' \
		'make build    Debug build' \
		'make release  Optimised build (target/release/agent-statusline)' \
		'make install  Install the release binary with cargo install (to ~/.cargo/bin)' \
		'make run      Run against $(FIXTURE) (override FIXTURE=, pass ARGS=)' \
		'make test     Run the tests' \
		'make fmt      Format Rust source' \
		'make lint     Clippy with warnings as errors' \
		'make check    Run every prek hook, incl. tests and history secret scan (as CI does)' \
		'make deny     Audit dependencies (needs cargo-deny)' \
		'make bench    Time a release run with hyperfine (needs hyperfine)' \
		'make clean    Remove build output'

setup:
	$(PREK) validate-config .pre-commit-config.yaml
	$(PREK) install

build:
	$(CARGO) build --locked

release:
	$(CARGO) build --locked --release

# --force reinstalls even when the version is unchanged, so local edits always land.
install:
	$(CARGO) install --path . --locked --force

run:
	$(CARGO) run --locked --quiet -- $(ARGS) < $(FIXTURE)

test:
	$(CARGO) test --locked --all-features

fmt:
	$(CARGO) fmt --all

lint:
	$(CARGO) clippy --locked --all-targets --all-features -- -D warnings

# Do not print autofix diffs in CI logs; they can contain secrets.
check:
	$(PREK) validate-config .pre-commit-config.yaml
	$(PREK) run --stage manual --all-files

deny:
	$(CARGO) deny check

bench: release
	hyperfine --warmup 20 --shell=none --input $(FIXTURE) 'target/release/agent-statusline $(ARGS)'

clean:
	$(CARGO) clean
