# nyayapatra-converter-core

> **Note:** This project started on February 25, 2025, and was recently separated from the private [Nyayapatra](https://nyayapatra.com) converter: the text engine and a simple document converter are open source here, while full-document conversion (tables, headers, footers, footnotes, text boxes, theme fonts) stays in [Nyayapatra](https://nyayapatra.com). The code has been refined and transfered using Claude Code.

Convert Nepali text between **Preeti** (the legacy ASCII-based font) and **Unicode** Devanagari, in both directions. Includes a simple converter for Word (`.docx`) files.

| | Package | Import | Links |
|---|---|---|---|
| Rust | `nyayapatra-converter-core` | `use nyayapatra_converter_core` | [crates.io](https://crates.io/crates/nyayapatra-converter-core), [docs.rs](https://docs.rs/nyayapatra-converter-core) |
| Python | `nyayapatra-converter-core` | `import nyayapatra_converter_core` | [PyPI](https://pypi.org/project/nyayapatra-converter-core/) |

## Features

- **Text, both ways.** Preeti → Unicode and Unicode → Preeti, including:
  - conjuncts and half letters;
  - reph (र्) and the short i (ि), moved to the right place for each direction;
  - nukta letters (क़, ड़, …);
  - Nepali digits, and dashes and quotes.
- **Built-in character map.** Each Preeti glyph was matched to its Unicode meaning against the font and checked by hand. Nothing to load or configure.
- **Word documents (preview).** `convert_docx` converts the paragraphs and headings of a `.docx` and swaps the font: Preeti → Kalimati, or Unicode → Preeti, adjusting the size so the text looks the same. Everything else in the file is copied unchanged. See [Document limits](#document-limits).
- **Small and safe.**
  - No `unsafe` code.
  - Limits on document size, XML element count and zip entries.
  - Files with a `DOCTYPE` are refused.
  - Fuzz-tested.

## Requirements

- **Rust:** 1.89 or newer (edition 2024).
- **Python:** 3.9 or newer. The wheel is abi3, so one wheel covers every version. Building from source needs Rust and [maturin](https://www.maturin.rs/).
- **Fonts, to view the results:**
  - **Preeti**, for text in Preeti.
  - **Kalimati**, or any Unicode Devanagari font, for Unicode text. Word falls back to another Devanagari font if Kalimati is missing.

## Installation

**Rust:**

```sh
cargo add nyayapatra-converter-core
```

**Python:** wheels for Linux (x86_64, aarch64), macOS (Apple silicon, Intel) and Windows (x86_64):

```sh
pip install nyayapatra-converter-core
```

Or build from source:

```sh
cd python && maturin develop --release
```

### Cargo features

| Feature | Default | What it adds |
|---|---|---|
| `docx` | on | `convert_docx` and `DocxError` (pulls in `zip`, `xmlparser`, `thiserror`) |

For text only, turn the feature off; the only dependency left is `regex`:

```toml
nyayapatra-converter-core = { version = "0.1", default-features = false }
```

## Usage

### Rust

```rust
use nyayapatra_converter_core::{convert_docx, Direction, ProcessedRules};

// Build the rules once and reuse them.
let p2u = ProcessedRules::builtin(Direction::PreetiToUnicode);
assert_eq!(Direction::PreetiToUnicode.convert(&p2u, "g]kfn"), "नेपाल");

let u2p = ProcessedRules::builtin(Direction::UnicodeToPreeti);
assert_eq!(Direction::UnicodeToPreeti.convert(&u2p, "नेपाल"), "g]kfn");

let docx = std::fs::read("in.docx")?;
std::fs::write("out.docx", convert_docx(&docx, Direction::PreetiToUnicode, &p2u)?)?;
```

### Python

```python
import nyayapatra_converter_core as nc

nc.preeti_to_unicode("g]kfn")  # 'नेपाल'
nc.unicode_to_preeti("नेपाल")  # 'g]kfn'

with open("in.docx", "rb") as f:
    out = nc.convert_docx(f.read(), "preeti_to_unicode")  # bytes
```

`direction` is `"preeti_to_unicode"` or `"unicode_to_preeti"`. Bad input raises `ValueError`.

### Command line

Build from source (needs Rust):

```sh
cargo install --git https://github.com/iisiichaa-services/nyayapatra-converter-core nyayapatra-cli
```

```sh
nyayapatra text --to unicode 'g]kfn'                 # नेपाल
echo 'नेपाल' | nyayapatra text --to preeti            # g]kfn
nyayapatra docx --to unicode input.docx -o output.docx
```

### MCP server

`nyayapatra mcp` lets AI tools such as Claude Code use the converter. It runs on your computer and talks over stdin/stdout.

```sh
claude mcp add nyayapatra -- nyayapatra mcp
```

| Tool | What it does |
|---|---|
| `preeti_to_unicode` | Converts Preeti text to Unicode (up to 1 MiB) |
| `unicode_to_preeti` | Converts Unicode text to Preeti (up to 1 MiB) |
| `convert_docx` | Converts a `.docx` file and saves the result as a new file |

`convert_docx` needs absolute paths and won't replace an existing file. It has the same [limits](#document-limits) as the library. The server can read and write the files your user account can.

## Document limits

`convert_docx` is a preview converter and is deliberately simple.

**What gets converted**
- Paragraphs and headings directly in the document body, including runs inside a hyperlink or tracked insertion.
- **Preeti → Unicode:** runs whose font is Preeti, from the run, its character or paragraph style, or the document defaults. They get Kalimati.
- **Unicode → Preeti:** runs containing Devanagari, whatever their font. They get Preeti.
  - A run mixing English and Nepali is split: the Nepali parts are converted, and the English keeps its formatting.
  - A mixed run that also contains a tab, break, picture or field, or a tracked formatting change, is left as it is.
- **Font size:** an explicit size moves by 4 pt (smaller for Kalimati, larger for Preeti). A run with no size gets 12 pt Kalimati or 16 pt Preeti.

**Copied unchanged**
- Tables, headers, footers, footnotes, text boxes and content controls.
- Text that gets its Preeti font only from the theme.

**How text is handled**
- Each run is converted on its own: a word split across runs may convert imperfectly.

**Size limits**
- 64 MiB each for `document.xml` and `styles.xml`.
- 2,000,000 XML elements per part.
- 10,000 zip entries.

## Development

```sh
cargo test                           # unit, golden, word-list and document tests
cargo test -p nyayapatra-converter-core --no-default-features # text only
cargo clippy --all-targets -- -D warnings
```

To run formatting and clippy on every commit that changes Rust files, and the tests on every push, turn on the Git hooks once per clone:

```sh
git config core.hooksPath .githooks
```

The hooks never change your files. Skip them once with `--no-verify`.

- **Golden files:** `crates/core/tests/golden/` holds the expected output for a fixed corpus. See its README before regenerating.
- **Character map:** `crates/core/tests/reviewed_map.json` pins every glyph of the character map.

## Credits

- **Unicode → Preeti:** derived from [UnicodeToPreeti](https://github.com/globalpolicy/UnicodeToPreeti) by Global Policy, MIT license. See [NOTICE](NOTICE).
- **Character map:** built from the Preeti font itself and checked glyph by glyph.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
