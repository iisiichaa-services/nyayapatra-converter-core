import io
import zipfile

import pytest

import nyayapatra_converter_core as nc

W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"'


def make_docx(text, font):
    doc = (
        f'<?xml version="1.0"?><w:document {W}><w:body><w:p><w:r><w:rPr>'
        f'<w:rFonts w:ascii="{font}"/></w:rPr><w:t>{text}</w:t></w:r></w:p></w:body></w:document>'
    )
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("[Content_Types].xml", "<Types/>")
        z.writestr("word/document.xml", doc)
    return buf.getvalue()


def test_text_round_trip():
    assert nc.preeti_to_unicode("g]kfn") == "नेपाल"
    assert nc.unicode_to_preeti("नेपाल") == "g]kfn"


def test_docx_preeti_to_unicode():
    out = nc.convert_docx(make_docx("g]kfn", "Preeti"), "preeti_to_unicode")
    doc = zipfile.ZipFile(io.BytesIO(out)).read("word/document.xml").decode()
    assert "नेपाल" in doc and 'w:ascii="Kalimati"' in doc


def test_docx_unicode_to_preeti():
    out = nc.convert_docx(make_docx("नेपाल", "Mangal"), "unicode_to_preeti")
    doc = zipfile.ZipFile(io.BytesIO(out)).read("word/document.xml").decode()
    assert "g]kfn" in doc and 'w:ascii="Preeti"' in doc


def test_errors():
    with pytest.raises(ValueError):
        nc.convert_docx(b"not a zip", "preeti_to_unicode")
    with pytest.raises(ValueError):
        nc.convert_docx(make_docx("x", "Preeti"), "sideways")
