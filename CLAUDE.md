# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Rust crate converting Nepali text between Preeti (legacy ASCII font encoding) and Unicode Devanagari, plus a preview `.docx` converter. Python bindings (PyO3/maturin) live in `python/`.

## Commands

Besides the commands below, CI `cmp`s `LICENSE-MIT`, `LICENSE-APACHE` and `NOTICE` at the root against their copies in `python/` and `crates/core/`.

CI (`.github/workflows/ci.yml`) runs all of these; run the relevant ones before finishing:

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked -p nyayapatra-converter-core --no-default-features --all-targets -- -D warnings
cargo test --locked                       # unit, integration and doc tests
cargo test --locked -p nyayapatra-converter-core --no-default-features # text engine only (no docx); -p is needed because the CLI enables docx through feature unification
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps

# Python bindings crate (separate workspace, own Cargo.lock)
cargo fmt --manifest-path python/Cargo.toml --check
cargo clippy --locked --manifest-path python/Cargo.toml -- -D warnings
maturin develop --locked --manifest-path python/Cargo.toml && python -m pytest python/tests
```

Single test: `cargo test --test golden`, `cargo test --test reviewed_map reported_cases`, `cargo test <name>`.

MSRV is `rust-version` in `crates/core/Cargo.toml` (1.89, edition 2024); CI checks it with `cargo check --all-targets`.

## Architecture

Cargo workspace: `crates/core` is the published crate `nyayapatra-converter-core`; `python/` is a separate workspace.

- `crates/core/src/lib.rs`: public API. `Direction::convert(&rules, text)` dispatches to `convert_to_unicode` / `convert_to_preeti`. `#![forbid(unsafe_code)]`.
- `crates/core/src/rules.rs`: `ProcessedRules::builtin(direction)` builds an `Arc<HashMap>` char map from `crates/core/src/preeti_map.rs` (two static tables). Build once, share across threads.
- `crates/core/src/preeti_to_unicode.rs`: splits on whitespace, char-maps each word, then `reorder` puts glyphs in logical Unicode order: settles `m` (modifier, may change a letter several syllables back), nukta, ikar (ि typed before the letter in Preeti), ट्ट, then a single syllable scan that places reph (`{`) and vowel signs/marks. `{` and `m` are deliberately left unmapped by the char map.
- `crates/core/src/unicode_to_preeti.rs`: derived from globalpolicy/UnicodeToPreeti (MIT). Keep its license header and `NOTICE` intact. Normalizes (nukta folding, half-letter placeholders in the Private Use Area) then maps.
- `crates/core/src/docx.rs` (`docx` feature, default on): rewrites only `word/document.xml` body runs, resolving fonts via run → style → doc defaults in `styles.xml`; splices edits into the original XML text rather than re-serializing, copying every other zip entry unchanged. Enforces size/element/entry limits and refuses `DOCTYPE`. The scope limits in README "Document limits" are intentional (full conversion is the private Nyayapatra product); don't expand them casually.
- `crates/cli`: package `nyayapatra-cli`, binary `nyayapatra` (clap): `to-unicode`, `to-preeti`, `docx`; thin wrapper over the core API, `publish = false` (will ship as GitHub release binaries only, see #6). Keep `main.rs` a plain subcommand enum so more (e.g. `mcp`) can be added.
- `python/src/lib.rs`: thin bindings (`preeti_to_unicode`, `unicode_to_preeti`, `convert_docx`) with cached static rules; type stubs in `python/nyayapatra_converter_core.pyi`.

## Tests and fixtures

- `crates/core/tests/golden/*.tsv`: expected output for a fixed corpus. Regenerate with `UPDATE_GOLDEN=1 cargo test --test golden` only for a deliberate, explained behavior change; never just to make the test pass. Read `crates/core/tests/golden/README.md` first.
- `crates/core/tests/reviewed_map.json`: hand-checked meaning of every Preeti glyph; `crates/core/tests/reviewed_map.rs` also holds `reported_cases` (regressions from user reports).
- `crates/core/tests/words.rs`: (Unicode, Preeti) word pairs that must convert to each other in both directions; `crates/core/tests/docx.rs`: builds `.docx` files in memory and checks `convert_docx` (needs the `docx` feature).

## Release and housekeeping

- `version` in `crates/core/Cargo.toml` and `python/Cargo.toml` must match; release is triggered by pushing tag `vX.Y.Z` on a main commit whose CI and security workflows passed.
- Add a `crates/core/CHANGELOG.md` entry for user-visible changes.
- `LICENSE-*` and `NOTICE` are duplicated in `python/` and `crates/core/` (the published crate ships them); edit the root file, then copy it. All must stay byte-identical (CI `cmp`s them). The README is shared via `readme = "../../README.md"`; the changelog lives in `crates/core/`.

## Subagents and workflow

Delegate every task to a subagent in `.claude/agents/`; don't do the work in the main session. Every agent works in ponytail mode (full).

Any change to the repo follows this loop:

1. Create a branch off `main`. Never commit to or push `main`.
2. **Code (Sonnet):** `software-engineer` makes the change (`conversion-debugger` for a wrongly converted word).
3. **CI:** `ci-checker` runs the CI checks locally. On failure, send the report back to the coding agent and repeat.
4. **Review (Opus):** `core-reviewer` reviews the branch diff (`git diff main...HEAD`). Add `golden-diff-reviewer` if golden outputs changed.
5. **Address:** send every finding back to `software-engineer`. Each finding is fixed or answered with a reason. Then repeat steps 3–4 until the reviewer reports nothing left and CI passes.
6. Push the branch and open a PR (`gh pr create`). Put the review findings and how each was addressed in the PR body. Wait for the GitHub CI and security workflows to pass; if they fail, go back to step 2.
7. Stop. Report the PR link. **The user merges; never merge a PR yourself.**

Other tasks: "does CI pass?" → `ci-checker`; release or tag prep → `release-prepper`; review of an existing branch or PR → `core-reviewer`; anything else → `software-engineer`. Run independent agents in parallel.
