#!/usr/bin/env bash
# Decides what ci.yml checks. Reads changed paths (one per line) on stdin; with `--all`, ignores them
# and selects everything. Prints GITHUB_OUTPUT lines:
#   packages  cargo flags for the affected workspace crates, e.g. "-p a -p b" (empty: none)
#   core      true if nyayapatra-converter-core is affected
#   python    true if the bindings in python/ are affected
# A changed crate also selects everything that depends on it. New crates need no edit here: the
# dependencies come from cargo. Tests: affected_test.sh.
set -euo pipefail

root="$(cargo locate-project --workspace --message-format plain)"
root="${root%/Cargo.toml}"

# One "name<TAB>dir<TAB>comma-separated path dependency dirs" line per crate.
list() {
  cargo metadata --no-deps --offline --format-version 1 "$@" | jq -r --arg root "$root/" '
    .packages[]
    | [.name, (.manifest_path | ltrimstr($root) | rtrimstr("/Cargo.toml")),
       ([.dependencies[].path // empty | ltrimstr($root)] | join(","))] | @tsv'
}
workspace="$(list)"
bindings="$(list --manifest-path python/Cargo.toml)" # its own workspace
crates="$workspace"$'\n'"$bindings"

all=false hit=" "
if [ "${1:-}" = --all ]; then
  all=true
else
  while IFS= read -r path; do
    [ -n "$path" ] || continue
    found=false
    while IFS=$'\t' read -r _ dir _; do
      if [[ "$path" == "$dir"/* ]]; then hit+="$dir "; found=true; fi
    done <<<"$crates"
    if $found; then continue; fi
    case "$path" in
      .claude/*|CLAUDE.md|README.md|.gitignore) ;;
      # Cargo.toml, Cargo.lock, workflows, deleted crates and anything unknown: check everything.
      *) all=true ;;
    esac
  done
fi

# Add dependents until nothing changes.
before=
while [ "$before" != "$hit" ]; do
  before="$hit"
  while IFS=$'\t' read -r _ dir deps; do
    if [[ "$hit" == *" $dir "* ]]; then continue; fi
    for dep in ${deps//,/ }; do
      if [[ "$hit" == *" $dep "* ]]; then hit+="$dir "; break; fi
    done
  done <<<"$crates"
done

packages='' core=false python=false
while IFS=$'\t' read -r name dir _; do
  if $all || [[ "$hit" == *" $dir "* ]]; then
    packages+="${packages:+ }-p $name"
    if [ "$name" = nyayapatra-converter-core ]; then core=true; fi
  fi
done <<<"$workspace"
if $all || [[ "$hit" == *" python "* ]]; then python=true; fi

echo "packages=$packages"
echo "core=$core"
echo "python=$python"
