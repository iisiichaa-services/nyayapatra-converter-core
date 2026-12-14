"""Convert Nepali text between Preeti and Unicode Devanagari, plus a simple .docx converter.

Full-document conversion is available at https://nyayapatra.com.
"""

from typing import Literal

def preeti_to_unicode(text: str) -> str:
    """Convert Preeti text to Unicode Devanagari.

    Args:
        text: Text typed in the Preeti font (ASCII, as stored in the file).

    Returns:
        The same text in Unicode Devanagari. Characters with no Preeti meaning pass through.

    Example:
        >>> preeti_to_unicode("g]kfn")
        'नेपाल'
    """

def unicode_to_preeti(text: str) -> str:
    """Convert Unicode Devanagari text to Preeti.

    Args:
        text: Unicode Devanagari text.

    Returns:
        The text as Preeti keystrokes; it displays as Nepali only in the Preeti font.
        Characters with no Preeti equivalent pass through.

    Example:
        >>> unicode_to_preeti("नेपाल")
        'g]kfn'
    """

def convert_docx(
    data: bytes,
    direction: Literal["preeti_to_unicode", "unicode_to_preeti"],
) -> bytes:
    """Convert a Word (.docx) document between Preeti and Unicode (preview quality).

    Converts paragraphs and headings directly in the document body and swaps the font
    (Preeti to Kalimati, or Unicode to Preeti), adjusting the size. Tables, headers,
    footers, footnotes and text boxes are copied unchanged, as is every other part of
    the file.

    Args:
        data: The .docx file's bytes.
        direction: "preeti_to_unicode" or "unicode_to_preeti".

    Returns:
        The converted .docx file's bytes.

    Raises:
        ValueError: Unknown direction, or input that is not a usable .docx (not a zip,
            no word/document.xml, malformed XML, a DOCTYPE, or over the size limits).

    Example:
        >>> with open("in.docx", "rb") as f:
        ...     out = convert_docx(f.read(), "preeti_to_unicode")
        >>> with open("out.docx", "wb") as f:
        ...     f.write(out)
    """
