#!/usr/bin/env bash
# Installs one pinned release binary from a tarball, verified by its sha256, into a directory under
# the runner's tool cache. Used by .github/actions/rust-toolchain (cargo-audit).
#
#   install-binary.sh DEST_DIR NAME URL SHA256 MEMBER
#
# MEMBER is the binary's path inside the tarball. Never a script piped into a shell, never
# `cargo install`, and nothing outside DEST_DIR and $RUNNER_TEMP is written. The sha256 of the
# installed archive and of the binary itself are kept next to the binary (.NAME.sha256); a later run
# is a no-op only if the pin matches and the binary still hashes to what was installed, so a changed
# pin or a tampered or truncated binary is replaced.
set -euo pipefail

if [ "$#" -ne 5 ]; then
  echo "usage: $0 DEST_DIR NAME URL SHA256 MEMBER" >&2
  exit 2
fi
dest=$1 name=$2 url=$3 sha256=$4 member=$5
bin="$dest/$name"
stamp="$dest/.$name.sha256"

if [ -x "$bin" ] && [ "$(cat "$stamp" 2>/dev/null)" = "$sha256  $(sha256sum "$bin" | cut -d' ' -f1)" ]; then
  echo "$name: already installed ($sha256)"
  exit 0
fi

work="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/install-$name.XXXXXX")"
trap 'rm -rf "$work"' EXIT
curl --proto '=https' --tlsv1.2 -sSfL --retry 3 -o "$work/archive" "$url"
echo "$sha256  $work/archive" | sha256sum -c -
mkdir -p "$work/x" "$dest"
tar -xf "$work/archive" -C "$work/x" "$member"
install -m 0755 "$work/x/$member" "$bin"
echo "$sha256  $(sha256sum "$bin" | cut -d' ' -f1)" > "$stamp"
echo "$name: installed from $url"
