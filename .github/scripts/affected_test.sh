#!/usr/bin/env bash
# Checks affected.sh against this repository. A wrong answer there would skip checks silently.
set -euo pipefail
cd "$(dirname "$0")/../.."

affected() { printf '%s\n' "$@" | .github/scripts/affected.sh; }
expect() { # what, expected, actual
  if [ "$2" != "$3" ]; then
    printf '::error::affected.sh: %s\nexpected:\n%s\nactual:\n%s\n' "$1" "$2" "$3"
    exit 1
  fi
}

everything="$(.github/scripts/affected.sh --all)"
none=$'packages=\ncore=false\npython=false'
expect "--all selects core and python" $'core=true\npython=true' "$(tail -n 2 <<<"$everything")"
expect "core also selects python" $'core=true\npython=true' "$(affected crates/core/src/lib.rs | tail -n 2)"
expect "python selects only python" $'packages=\ncore=false\npython=true' "$(affected python/src/lib.rs)"
expect "Cargo.lock selects everything" "$everything" "$(affected Cargo.lock)"
expect "a deleted crate selects everything" "$everything" "$(affected crates/deleted/src/lib.rs)"
expect "agent docs select nothing" "$none" "$(affected CLAUDE.md .claude/agents/planner.md)"
