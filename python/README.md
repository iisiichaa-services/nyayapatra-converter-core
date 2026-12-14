# nyayapatra-converter-core

> **Note:** This project started on February 25, 2025, and was recently separated from the private [Nyayapatra](https://nyayapatra.com) converter: the text engine and a simple document converter are open source here, while full-document conversion stays in [Nyayapatra](https://nyayapatra.com).

Convert Nepali text between Preeti and Unicode Devanagari, in both directions, plus a simple
converter for Word (`.docx`) files. Python bindings of the Rust crate
[`nyayapatra-converter-core`](https://github.com/iisiichaa-services/nyayapatra-converter-core).

Installed as `nyayapatra-converter-core`, imported as `nyayapatra_converter_core`:

```sh
pip install nyayapatra-converter-core
```

```python
import nyayapatra_converter_core as nc

nc.preeti_to_unicode("g]kfn")  # 'नेपाल'
nc.unicode_to_preeti("नेपाल")  # 'g]kfn'

with open("in.docx", "rb") as f:
    out = nc.convert_docx(f.read(), "preeti_to_unicode")  # bytes
```

`direction` is `"preeti_to_unicode"` or `"unicode_to_preeti"`. Bad input raises `ValueError`.
The `.docx` converter converts body paragraphs and headings only; see the
[repository README](https://github.com/iisiichaa-services/nyayapatra-converter-core#document-limits)
for its limits. Python 3.9+; wheels for Linux, macOS and Windows.

License: MIT OR Apache-2.0.
