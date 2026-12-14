//! Python bindings for nyayapatra-converter-core (built-in rules only).

use std::sync::LazyLock;

use nyayapatra_converter_core::{Direction, ProcessedRules, convert_docx as convert};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

// Built once on first use, shared by every call (ProcessedRules is Send + Sync).
static TO_UNICODE: LazyLock<ProcessedRules> =
    LazyLock::new(|| ProcessedRules::builtin(Direction::PreetiToUnicode));
static TO_PREETI: LazyLock<ProcessedRules> =
    LazyLock::new(|| ProcessedRules::builtin(Direction::UnicodeToPreeti));

fn rules(direction: Direction) -> &'static ProcessedRules {
    match direction {
        Direction::PreetiToUnicode => &TO_UNICODE,
        Direction::UnicodeToPreeti => &TO_PREETI,
    }
}

fn parse_direction(direction: &str) -> PyResult<Direction> {
    match direction {
        "preeti_to_unicode" => Ok(Direction::PreetiToUnicode),
        "unicode_to_preeti" => Ok(Direction::UnicodeToPreeti),
        other => Err(PyValueError::new_err(format!(
            "direction must be 'preeti_to_unicode' or 'unicode_to_preeti', got {other:?}"
        ))),
    }
}

/// Convert Nepali text between Preeti and Unicode Devanagari, plus a simple .docx converter.
///
/// Full-document conversion is available at https://nyayapatra.com.
#[pymodule(name = "nyayapatra_converter_core")]
mod module {
    use super::*;

    /// Convert Preeti text to Unicode Devanagari.
    ///
    /// Args:
    ///     text: Text typed in the Preeti font (ASCII, as stored in the file).
    ///
    /// Returns:
    ///     The same text in Unicode Devanagari. Characters with no Preeti meaning pass through.
    ///
    /// Example:
    ///     >>> preeti_to_unicode("g]kfn")
    ///     'नेपाल'
    #[pyfunction]
    fn preeti_to_unicode(py: Python<'_>, text: &str) -> String {
        py.detach(|| Direction::PreetiToUnicode.convert(rules(Direction::PreetiToUnicode), text))
    }

    /// Convert Unicode Devanagari text to Preeti.
    ///
    /// Args:
    ///     text: Unicode Devanagari text.
    ///
    /// Returns:
    ///     The text as Preeti keystrokes; it displays as Nepali only in the Preeti font.
    ///     Characters with no Preeti equivalent pass through.
    ///
    /// Example:
    ///     >>> unicode_to_preeti("नेपाल")
    ///     'g]kfn'
    #[pyfunction]
    fn unicode_to_preeti(py: Python<'_>, text: &str) -> String {
        py.detach(|| Direction::UnicodeToPreeti.convert(rules(Direction::UnicodeToPreeti), text))
    }

    /// Convert a Word (.docx) document between Preeti and Unicode (preview quality).
    ///
    /// Converts paragraphs and headings directly in the document body and swaps the font
    /// (Preeti to Kalimati, or Unicode to Preeti), adjusting the size. Tables, headers,
    /// footers, footnotes and text boxes are copied unchanged, as is every other part of
    /// the file.
    ///
    /// Args:
    ///     data: The .docx file's bytes.
    ///     direction: "preeti_to_unicode" or "unicode_to_preeti".
    ///
    /// Returns:
    ///     The converted .docx file's bytes.
    ///
    /// Raises:
    ///     ValueError: Unknown direction, or input that is not a usable .docx (not a zip,
    ///         no word/document.xml, malformed XML, a DOCTYPE, or over the size limits).
    ///
    /// Example:
    ///     >>> with open("in.docx", "rb") as f:
    ///     ...     out = convert_docx(f.read(), "preeti_to_unicode")
    ///     >>> with open("out.docx", "wb") as f:
    ///     ...     f.write(out)
    #[pyfunction]
    fn convert_docx(py: Python<'_>, data: &[u8], direction: &str) -> PyResult<Vec<u8>> {
        let direction = parse_direction(direction)?;
        py.detach(|| convert(data, direction, rules(direction)))
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }
}
