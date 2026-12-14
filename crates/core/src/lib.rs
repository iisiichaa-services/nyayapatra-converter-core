//! Preeti <-> Unicode Nepali text converter, plus a simple preview `.docx` converter.
//!
//! Build [`ProcessedRules`] once ([`ProcessedRules::builtin`] for the shipped Preeti rules), then
//! convert text with [`Direction::convert`] or a `.docx` with `convert_docx`. The `.docx`
//! converter is deliberately simple: it converts body paragraphs and headings one run at a time
//! (see `convert_docx` for its limits). Full-document conversion is available at
//! <https://nyayapatra.com>. `convert_docx` needs the `docx` feature (on by default).
//!
//! ```
//! use nyayapatra_converter_core::{Direction, ProcessedRules};
//!
//! let rules = ProcessedRules::builtin(Direction::PreetiToUnicode);
//! assert_eq!(Direction::PreetiToUnicode.convert(&rules, "g]kfn"), "नेपाल");
//! ```

#![forbid(unsafe_code)]

#[cfg(feature = "docx")]
mod docx;
mod preeti_map;
mod preeti_to_unicode;
mod rules;
mod unicode_to_preeti;

/// Letters with a precomposed nukta form (U+0958..U+095F): (base, precomposed).
const NUKTA_LETTERS: [(char, char); 8] = [
    ('क', '\u{958}'),
    ('ख', '\u{959}'),
    ('ग', '\u{95A}'),
    ('ज', '\u{95B}'),
    ('ड', '\u{95C}'),
    ('ढ', '\u{95D}'),
    ('फ', '\u{95E}'),
    ('य', '\u{95F}'),
];

#[cfg(feature = "docx")]
pub use docx::{DocxError, convert_docx};
pub use preeti_to_unicode::convert_to_unicode;
pub use rules::ProcessedRules;
pub use unicode_to_preeti::convert_to_preeti;

/// Which way to convert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Preeti (legacy font encoding) to Unicode.
    PreetiToUnicode,
    /// Unicode to Preeti.
    UnicodeToPreeti,
}

impl Direction {
    /// Converts `text` in this direction with `rules`, which should be the rules for this
    /// direction (see [`ProcessedRules::builtin`]).
    ///
    /// ```
    /// use nyayapatra_converter_core::{Direction, ProcessedRules};
    ///
    /// let rules = ProcessedRules::builtin(Direction::UnicodeToPreeti);
    /// assert_eq!(Direction::UnicodeToPreeti.convert(&rules, "नेपाल"), "g]kfn");
    /// ```
    pub fn convert(self, rules: &ProcessedRules, text: &str) -> String {
        match self {
            Self::PreetiToUnicode => convert_to_unicode(rules, text),
            Self::UnicodeToPreeti => convert_to_preeti(rules, text),
        }
    }
}
