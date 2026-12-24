#!/usr/bin/env bash
# Upload to Codecov the coverage of a commit, and of the main commit it started
# from (the baseline). Reports are saved by the pre-commit hook; a commit without
# one is skipped. Runs no tests. Needs CODECOV_TOKEN, from the environment or .env.
set -euo pipefail

# Git exports these to hooks; they would point the worktree commands elsewhere.
unset $(git rev-parse --local-env-vars)

root=$(git rev-parse --show-toplevel)
cd "$root"
head=$(git rev-parse --verify "${1:-HEAD}^{commit}")
branch=${2:-$(git rev-parse --abbrev-ref HEAD)}
base=$(git merge-base origin/main "$head")
codecov=${CODECOV:-$HOME/.cargo/bin/codecov}

# Only this one value is read from .env.
token=${CODECOV_TOKEN:-}
if [ -z "$token" ] && [ -f .env ]; then
    token=$(sed -nE "s/^(export )?CODECOV_TOKEN=[\"']?([^\"' ]*).*/\2/p" .env | tail -n 1)
fi
[ -n "$token" ] || { echo "coverage-upload: set CODECOV_TOKEN in .env" >&2; exit 1; }
command -v "$codecov" >/dev/null || { echo "coverage-upload: run: make setup" >&2; exit 1; }

src=$root/target/coverage-upload/src
cleanup() { git -C "$root" worktree remove --force "$src" 2>/dev/null || true; }
trap cleanup EXIT
cleanup

upload() { # commit, branch
    # Keyed by tree, so a merge commit reuses the report of an identical tree.
    report=$root/target/coverage/$(git rev-parse "$1^{tree}").info
    if [ ! -f "$report" ]; then
        echo "coverage-upload: no saved report for ${1:0:7}, skipped" >&2
        return
    fi
    git -C "$root" worktree add --quiet --detach "$src" "$1"
    (
        cd "$src"
        CODECOV_TOKEN="$token" "$codecov" upload-process --fail-on-error \
            --git-service github --slug Aisuko/practical \
            --commit-sha "$1" --branch "$2" --disable-search --file "$report"
    )
    cleanup
}

upload "$base" main
if [ "$head" != "$base" ]; then
    upload "$head" "$branch"
fi
