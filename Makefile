# Every project command. Run `make` to list them.
SHELL := bash
.SHELLFLAGS := -euo pipefail -c
.DEFAULT_GOAL := help

LCOV ?= lcov.info
SHA ?= HEAD

# Codecov CLI (Linux x86_64), pinned and checksum-verified.
CODECOV_VERSION := v11.3.2
CODECOV_SHA256 := 8e1bfb71661378530f6ea21e82b414095899e565cbb4cf555c613064be17b973
CODECOV ?= $(HOME)/.cargo/bin/codecov

.PHONY: help setup build fmt fmt-check lint test coverage coverage-upload codecov-cli doc check version

help: ## List the commands
	@grep -hE '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F ':.*## ' '{printf "  make %-16s %s\n", $$1, $$2}'

setup: codecov-cli ## Install the coverage tools and enable the git hooks
	rustup component add rustfmt clippy llvm-tools-preview
	cargo install cargo-llvm-cov --locked
	git config core.hooksPath .githooks

build: ## Build the crate
	cargo build --all-features --locked

fmt: ## Format the code
	cargo fmt --all

fmt-check: ## Check the formatting
	cargo fmt --all -- --check

lint: ## Run clippy with and without features
	cargo clippy --all-targets --all-features --locked -- -D warnings
	cargo clippy --all-targets --no-default-features --locked -- -D warnings

test: ## Run the tests (mock servers only)
	cargo test --all-features --locked

coverage: ## Run the tests, write $(LCOV), require 85% line coverage
	cargo llvm-cov --all-features --locked --remap-path-prefix --lcov --output-path "$(LCOV)" --fail-under-lines 85

codecov-cli:
	tmp=$$(mktemp); curl -fsSL -o "$$tmp" https://cli.codecov.io/$(CODECOV_VERSION)/linux/codecov; \
	echo "$(CODECOV_SHA256)  $$tmp" | sha256sum -c --quiet; \
	install -D -m 755 "$$tmp" "$(CODECOV)"; rm "$$tmp"

coverage-upload: ## Upload coverage of $(SHA) and its base on main to Codecov
	CODECOV="$(CODECOV)" scripts/coverage-upload.sh "$(SHA)"

doc: ## Build the docs, failing on warnings
	RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features --locked

check: fmt-check lint coverage doc ## All the pre-commit checks

version: ## Print the crate version
	@cargo metadata --no-deps --format-version 1 | jq -r '.packages[].version' | sort -u
