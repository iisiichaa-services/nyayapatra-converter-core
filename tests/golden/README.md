# Golden outputs

`*.tsv` record what the converter produced for a fixed corpus: `input<TAB>output` per line, with `\t`, `\n`, `\r` and `\\` escaped.
`words.txt` (Unicode) and `preeti_words.txt` (human-typed Preeti) are word lists the corpus is built from. The inputs (every character, every pair, structured and seeded random strings) are generated in `tests/golden.rs`, but only when regenerating: the tests read the inputs from column 1 of the files, so changes to the converter or rules cannot shift them. Trailing spaces are written `\s`.
`cargo test --test golden` fails if any output differs, printing the first mismatches.
Regenerate with `UPDATE_GOLDEN=1 cargo test --test golden`: it keeps every stored input, adds newly generated ones and rewrites the outputs. Review the diff.
A regenerated diff needs a reviewed reason in the PR (a deliberate fix, listed and explained); never regenerate just to make the test pass.
