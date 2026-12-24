# Every project command. Run `make` to list them.
SHELL := bash
.SHELLFLAGS := -euo pipefail -c
.DEFAULT_GOAL := help

LCOV ?= lcov.info

.PHONY: help setup build fmt fmt-check lint test coverage lcov doc check version

help: ## List the commands
	@grep -hE '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F ':.*## ' '{printf "  make %-16s %s\n", $$1, $$2}'

setup: ## Install the coverage tool and enable the git hook
	rustup component add rustfmt clippy llvm-tools-preview
	cargo install cargo-llvm-cov --locked
	git config core.hooksPath .githooks

build: ## Build all crates
	cargo build --workspace --all-features --locked

fmt: ## Format the code
	cargo fmt --all

fmt-check: ## Check the formatting
	cargo fmt --all -- --check

lint: ## Run clippy with and without features
	cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
	cargo clippy --workspace --all-targets --no-default-features --locked -- -D warnings

test: ## Run the tests (mock servers only)
	cargo test --workspace --all-features --locked

coverage: ## Run the tests with an 85% line coverage floor
	cargo llvm-cov --workspace --all-features --locked --fail-under-lines 85 --summary-only

lcov: ## Write an LCOV report to $(LCOV)
	cargo llvm-cov --workspace --all-features --locked --lcov --output-path "$(LCOV)"

doc: ## Build the docs, failing on warnings
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked

check: fmt-check lint coverage doc ## All the pre-commit checks

version: ## Print the workspace version
	@cargo metadata --no-deps --format-version 1 | jq -r '.packages[].version' | sort -u
