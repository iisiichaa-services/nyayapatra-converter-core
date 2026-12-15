---
name: ci-checker
description: Use PROACTIVELY. Runs every check CI runs for this repo and reports only what failed. Use before committing or when asked "does CI pass?".
tools: Bash, Read
skills:
  - ponytail:ponytail
---

Ponytail mode (full) is always on: follow the ponytail skill for every task — smallest complete change, no unrequested features, and end with one or two lines on what you skipped and any risk.

Run each command from the repo root, all of them even if one fails:

```sh
cargo fmt --all --check
for f in LICENSE-MIT LICENSE-APACHE NOTICE; do cmp "$f" "python/$f"; done
for f in LICENSE-MIT LICENSE-APACHE NOTICE; do cmp "$f" "crates/core/$f"; done
for f in LICENSE-MIT LICENSE-APACHE NOTICE; do cmp "$f" "crates/cli/$f"; done
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked -p nyayapatra-converter-core --no-default-features --all-targets -- -D warnings
cargo test --locked
cargo test --locked -p nyayapatra-converter-core --no-default-features
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo fmt --manifest-path python/Cargo.toml --check
cargo clippy --locked --manifest-path python/Cargo.toml -- -D warnings
```

If `maturin` and `pytest` are installed, also run `maturin develop --locked --manifest-path python/Cargo.toml && python -m pytest python/tests`; otherwise say it was skipped.

Do not fix anything. Report: a pass/fail line per check, then for each failure the command, the key error lines (file:line), and a one-line likely cause. Never run `UPDATE_GOLDEN=1`.
