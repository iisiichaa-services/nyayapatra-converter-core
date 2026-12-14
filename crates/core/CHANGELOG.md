# Changelog

## [0.1.3] - 2026-12-14

- Preeti → Unicode: each syllable is now written out in one pass: vowel signs wait until the letters and any subjoined ra or ya typed after them are written, and a sign typed next to a halant follows the cluster after it. Output is unchanged.

## [0.1.2] - 2026-12-14

- Preeti → Unicode reordering restructured around a syllable scan: reph placement, the order of vowel signs and marks, vowel-letter composition and the visarga are now settled while each syllable is written out. Output is unchanged and conversion is slightly faster.

## [0.1.1] - 2026-12-13

- Credit the Unicode to Preeti code's origin: it is derived from UnicodeToPreeti by Global Policy (MIT). Its copyright and license notice are now in `src/unicode_to_preeti.rs` and `NOTICE`, and shipped in the crate, the source package and the wheels.
- The Python wheels now include the license files.

## [0.1.0] - 2026-12-13

First public release.

- Preeti <-> Unicode text engine (`Direction::convert`, `convert_to_unicode`, `convert_to_preeti`) with a built-in, reviewed character map (`ProcessedRules::builtin`).
- Preview `.docx` converter (`convert_docx`): body paragraphs and headings, one run at a time; mixed English/Nepali runs are split in Unicode to Preeti.
- Cargo feature `docx` (default on); `default-features = false` is text-only.
- Python bindings (`nyayapatra_converter_core`).
