# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Rust crate converting Nepali text between Preeti (legacy ASCII font encoding) and Unicode Devanagari, plus a preview `.docx` converter. Python bindings (PyO3/maturin) live in `python/`.

## Commands

CI (`.github/workflows/ci.yml`) runs all of these; run the relevant ones before finishing:

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo test --locked                       # unit, integration and doc tests
cargo test --locked --no-default-features # text engine only (no docx)
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps

# Python bindings crate (separate workspace, own Cargo.lock)
cargo fmt --manifest-path python/Cargo.toml --check
cargo clippy --locked --manifest-path python/Cargo.toml -- -D warnings
maturin develop --locked --manifest-path python/Cargo.toml && python -m pytest python/tests
```

Single test: `cargo test --test golden`, `cargo test --test reviewed_map reported_cases`, `cargo test <name>`.

MSRV is `rust-version` in `Cargo.toml` (1.89, edition 2024); CI checks it with `cargo check --all-targets`.

## Architecture

- `src/lib.rs`: public API. `Direction::convert(&rules, text)` dispatches to `convert_to_unicode` / `convert_to_preeti`. `#![forbid(unsafe_code)]`.
- `src/rules.rs`: `ProcessedRules::builtin(direction)` builds an `Arc<HashMap>` char map from `src/preeti_map.rs` (two static tables). Build once, share across threads.
- `src/preeti_to_unicode.rs`: splits on whitespace, char-maps each word, then `reorder` puts glyphs in logical Unicode order: settles `m` (modifier, may change a letter several syllables back), nukta, ikar (ि typed before the letter in Preeti), ट्ट, then a single syllable scan that places reph (`{`) and vowel signs/marks. `{` and `m` are deliberately left unmapped by the char map.
- `src/unicode_to_preeti.rs`: derived from globalpolicy/UnicodeToPreeti (MIT). Keep its license header and `NOTICE` intact. Normalizes (nukta folding, half-letter placeholders in the Private Use Area) then maps.
- `src/docx.rs` (`docx` feature, default on): rewrites only `word/document.xml` body runs, resolving fonts via run → style → doc defaults in `styles.xml`; splices edits into the original XML text rather than re-serializing, copying every other zip entry unchanged. Enforces size/element/entry limits and refuses `DOCTYPE`. The scope limits in README "Document limits" are intentional (full conversion is the private Nyayapatra product); don't expand them casually.
- `python/src/lib.rs`: thin bindings (`preeti_to_unicode`, `unicode_to_preeti`, `convert_docx`) with cached static rules; type stubs in `python/nyayapatra_converter_core.pyi`.

## Tests and fixtures

- `tests/golden/*.tsv`: expected output for a fixed corpus. Regenerate with `UPDATE_GOLDEN=1 cargo test --test golden` only for a deliberate, explained behavior change; never just to make the test pass. Read `tests/golden/README.md` first.
- `tests/reviewed_map.json`: hand-checked meaning of every Preeti glyph; `tests/reviewed_map.rs` also holds `reported_cases` (regressions from user reports).
- `tests/words.rs`: (Unicode, Preeti) word pairs that must convert to each other in both directions; `tests/docx.rs`: builds `.docx` files in memory and checks `convert_docx` (needs the `docx` feature).

## Release and housekeeping

- `version` in `Cargo.toml` and `python/Cargo.toml` must match; release is triggered by pushing tag `vX.Y.Z` on a main commit whose CI and security workflows passed.
- Add a `CHANGELOG.md` entry for user-visible changes.
- `LICENSE-*` and `NOTICE` are duplicated in `python/` and must stay byte-identical (CI `cmp`s them).

## Subagents

Delegate every task to a subagent in `.claude/agents/`; don't do the work in the main session. Pick by task:

- Code change (feature, fix, refactor, bindings): `software-engineer`, then `core-reviewer` on the result.
- Wrong conversion of a specific word or text: `conversion-debugger`.
- Golden test failures or a regenerated golden diff: `golden-diff-reviewer`.
- "Does CI pass?" / before committing: `ci-checker`.
- Preparing a release or tag: `release-prepper`.
- Review of a branch, PR or diff: `core-reviewer`.
- Anything else: `software-engineer`.

Run independent agents in parallel. Every agent works in ponytail mode (full).
