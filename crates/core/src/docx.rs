//! Preview `.docx` conversion: body paragraphs only, one run at a time, string splicing by token
//! spans (nothing is re-serialized). Assumes the usual `w:` prefix for WordprocessingML.

use std::{
    collections::HashMap,
    io::{Cursor, Read, Write},
    ops::Range,
    sync::LazyLock,
};

use regex::Regex;
use xmlparser::{ElementEnd, Token, Tokenizer};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{Direction, ProcessedRules};

const MAX_PART: u64 = 64 << 20;
const MAX_ELEMENTS: usize = 2_000_000;
const MAX_ENTRIES: usize = 10_000;
const MAX_STYLE_HOPS: usize = 16;

/// A Devanagari segment: Devanagari (with ZWJ/ZWNJ), joined across spaces only when more follows.
// A Devanagari segment starts with a Devanagari character; ZWJ/ZWNJ only inside or at its end
// (a trailing ZWNJ keeps a half letter's halant), spaces only between Devanagari.
static DEVANAGARI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\u{0900}-\u{097F}](?:[\u{200C}\u{200D}]*[\u{0900}-\u{097F}]|[ \u{00A0}]+[\u{0900}-\u{097F}])*[\u{200C}\u{200D}]*").unwrap()
});

/// `rPr` children that come after `sz` in the schema order.
const AFTER_SZ: [&str; 16] = [
    "w:szCs",
    "w:highlight",
    "w:u",
    "w:effect",
    "w:bdr",
    "w:shd",
    "w:fitText",
    "w:vertAlign",
    "w:rtl",
    "w:cs",
    "w:em",
    "w:lang",
    "w:eastAsianLayout",
    "w:specVanish",
    "w:oMath",
    "w:rPrChange",
];

/// Why a `.docx` could not be converted.
#[derive(Debug, thiserror::Error)]
pub enum DocxError {
    /// Not a readable zip archive.
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    /// A zip without `word/document.xml`.
    #[error("not a .docx: word/document.xml is missing")]
    NotDocx,
    /// A part, the element count or the entry count is over the limit.
    #[error("too large: {0}")]
    TooLarge(String),
    /// `word/document.xml` or `word/styles.xml` is not well-formed UTF-8 XML (or has a DOCTYPE).
    #[error("invalid XML: {0}")]
    InvalidXml(String),
}

/// Converts the body paragraphs and headings of a `.docx` (preview quality).
///
/// Each run is converted on its own: its font (run, then character style, paragraph style,
/// document defaults) must be Preeti (or a Unicode Nepali font for the other direction), and
/// theme fonts are not resolved. Only `w:p` elements directly under `w:body` are touched; tables,
/// content controls, text boxes, headers, footers and footnotes are copied unchanged.
pub fn convert_docx(
    input: &[u8],
    direction: Direction,
    rules: &ProcessedRules,
) -> Result<Vec<u8>, DocxError> {
    let mut zip = ZipArchive::new(Cursor::new(input))?;
    if zip.len() > MAX_ENTRIES {
        return Err(DocxError::TooLarge(format!("{} entries", zip.len())));
    }
    let (mut doc_idx, mut styles_idx) = (None, None);
    for i in 0..zip.len() {
        // Entries that are only raw-copied are never inflated, so only the parts read are capped.
        match &*zip.by_index_raw(i)?.name()? {
            "word/document.xml" => doc_idx = Some(i),
            "word/styles.xml" => styles_idx = Some(i),
            _ => {}
        }
    }
    let doc_idx = doc_idx.ok_or(DocxError::NotDocx)?;
    let doc = read_part(&mut zip, doc_idx)?;
    let styles = match styles_idx {
        Some(i) => Styles::parse(&read_part(&mut zip, i)?)?,
        None => Styles::default(),
    };
    let new_doc = rewrite_document(&doc, direction, rules, &styles)?;

    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        if i == doc_idx {
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            out.start_file("word/document.xml", opts)?;
            out.write_all(new_doc.as_bytes())
                .map_err(zip::result::ZipError::Io)?;
        } else {
            out.raw_copy_file(zip.by_index_raw(i)?)?;
        }
    }
    Ok(out.finish()?.into_inner())
}

fn read_part(zip: &mut ZipArchive<Cursor<&[u8]>>, i: usize) -> Result<String, DocxError> {
    let mut s = String::new();
    // `take` guards against a size field that understates the real size.
    zip.by_index(i)?
        .take(MAX_PART + 1)
        .read_to_string(&mut s)
        .map_err(|e| {
            DocxError::InvalidXml(format!("part is not UTF-8 or cannot be inflated: {e}"))
        })?;
    if s.len() as u64 > MAX_PART {
        return Err(DocxError::TooLarge("part inflates past the limit".into()));
    }
    Ok(s)
}

struct Attr<'a> {
    name: &'a str,
    value: &'a str,
    span: Range<usize>,
}

struct El<'a> {
    name: &'a str,
    attrs: Vec<Attr<'a>>,
    kids: Vec<usize>,
    /// The start tag (the whole element when `empty`).
    open: Range<usize>,
    /// Where the end tag starts (`open.end` when `empty`).
    close_start: usize,
    end: usize,
    empty: bool,
}

impl El<'_> {
    fn attr(&self, name: &str) -> Option<&Attr<'_>> {
        self.attrs.iter().find(|a| a.name == name)
    }
}

/// Elements in document order, with child links.
struct Doc<'a> {
    src: &'a str,
    els: Vec<El<'a>>,
}

impl<'a> Doc<'a> {
    fn parse(src: &'a str) -> Result<Self, DocxError> {
        let bad = |m: &str| DocxError::InvalidXml(m.to_string());
        let mut els: Vec<El<'a>> = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        for token in Tokenizer::from(src) {
            match token.map_err(|e| DocxError::InvalidXml(e.to_string()))? {
                Token::DtdStart { .. } | Token::EmptyDtd { .. } => {
                    return Err(bad("DOCTYPE is not allowed"));
                }
                Token::ElementStart { span, .. } => {
                    let i = els.len();
                    if i >= MAX_ELEMENTS {
                        return Err(DocxError::TooLarge("too many XML elements".into()));
                    }
                    if let Some(&p) = stack.last() {
                        els[p].kids.push(i);
                    }
                    els.push(El {
                        name: &src[span.start() + 1..span.end()],
                        attrs: Vec::new(),
                        kids: Vec::new(),
                        open: span.start()..span.end(),
                        close_start: 0,
                        end: 0,
                        empty: false,
                    });
                    stack.push(i);
                }
                Token::Attribute { span, value, .. } => {
                    let a = span.as_str();
                    let name = a[..a.find('=').unwrap_or(a.len())].trim_end();
                    let i = *stack.last().ok_or_else(|| bad("stray attribute"))?;
                    els[i].attrs.push(Attr {
                        name,
                        value: value.as_str(),
                        span: span.start()..span.end(),
                    });
                }
                Token::ElementEnd { end, span } => {
                    let i = *stack.last().ok_or_else(|| bad("stray end tag"))?;
                    let el = &mut els[i];
                    match end {
                        ElementEnd::Open => el.open.end = span.end(),
                        ElementEnd::Empty => {
                            el.open.end = span.end();
                            (el.close_start, el.end, el.empty) = (span.end(), span.end(), true);
                            stack.pop();
                        }
                        ElementEnd::Close(..) => {
                            (el.close_start, el.end) = (span.start(), span.end());
                            stack.pop();
                        }
                    }
                }
                _ => {}
            }
        }
        if !stack.is_empty() || els.is_empty() {
            return Err(bad("unclosed or missing root element"));
        }
        Ok(Self { src, els })
    }

    fn child(&self, i: usize, name: &str) -> Option<usize> {
        self.els[i]
            .kids
            .iter()
            .copied()
            .find(|&k| self.els[k].name == name)
    }

    fn val(&self, i: usize) -> Option<String> {
        self.els[i].attr("w:val").map(|a| unescape(a.value))
    }

    /// The Latin font a `w:rFonts` names: `ascii`, else `hAnsi`; `""` (matches nothing) when it
    /// only names a theme font; `None` when it names no font.
    fn font(&self, rfonts: usize) -> Option<String> {
        let e = &self.els[rfonts];
        if let Some(a) = e.attr("w:ascii").or_else(|| e.attr("w:hAnsi")) {
            return Some(unescape(a.value));
        }
        (e.attr("w:asciiTheme").is_some() || e.attr("w:hAnsiTheme").is_some()).then(String::new)
    }

    fn rpr_font(&self, rpr: Option<usize>) -> Option<String> {
        self.font(self.child(rpr?, "w:rFonts")?)
    }
}

#[derive(Default)]
struct Styles {
    /// styleId -> (font, basedOn)
    map: HashMap<String, (Option<String>, Option<String>)>,
    default_paragraph: Option<String>,
    doc_default: Option<String>,
}

impl Styles {
    fn parse(xml: &str) -> Result<Self, DocxError> {
        let d = Doc::parse(xml)?;
        let mut s = Styles::default();
        if let Some(dd) = d.child(0, "w:docDefaults") {
            let rpr = d
                .child(dd, "w:rPrDefault")
                .and_then(|r| d.child(r, "w:rPr"));
            s.doc_default = d.rpr_font(rpr);
        }
        for &i in &d.els[0].kids {
            let e = &d.els[i];
            let kind = e.attr("w:type").map(|a| a.value);
            if e.name != "w:style" || !matches!(kind, Some("paragraph" | "character")) {
                continue;
            }
            let Some(id) = e.attr("w:styleId").map(|a| unescape(a.value)) else {
                continue;
            };
            if kind == Some("paragraph")
                && matches!(e.attr("w:default").map(|a| a.value), Some("1" | "true"))
            {
                s.default_paragraph = Some(id.clone());
            }
            let based_on = d.child(i, "w:basedOn").and_then(|b| d.val(b));
            let font = d.rpr_font(d.child(i, "w:rPr"));
            s.map.insert(id, (font, based_on));
        }
        Ok(s)
    }

    fn resolve(&self, id: &str) -> Option<String> {
        let mut id = id;
        for _ in 0..MAX_STYLE_HOPS {
            let (font, based_on) = self.map.get(id)?;
            if font.is_some() {
                return font.clone();
            }
            id = based_on.as_deref()?;
        }
        None
    }

    fn effective(
        &self,
        run: Option<String>,
        rstyle: Option<&str>,
        pstyle: Option<&str>,
    ) -> Option<String> {
        run.or_else(|| self.resolve(rstyle?))
            .or_else(|| {
                // An unknown pStyle falls back to the default paragraph style, as in Word.
                let known = pstyle.filter(|s| self.map.contains_key(*s));
                self.resolve(known.or(self.default_paragraph.as_deref())?)
            })
            .or_else(|| self.doc_default.clone())
    }
}

/// Half-points.
fn new_size(direction: Direction, size: Option<i64>) -> i64 {
    match (direction, size) {
        (Direction::PreetiToUnicode, Some(s)) => s.saturating_sub(8).max(2),
        (Direction::PreetiToUnicode, None) => 24,
        (Direction::UnicodeToPreeti, Some(s)) => s.saturating_add(8),
        (Direction::UnicodeToPreeti, None) => 32,
    }
}

fn rewrite_document(
    xml: &str,
    direction: Direction,
    rules: &ProcessedRules,
    styles: &Styles,
) -> Result<String, DocxError> {
    let d = Doc::parse(xml)?;
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    let body = d.child(0, "w:body");
    for &p in body.iter().flat_map(|&b| &d.els[b].kids) {
        if d.els[p].name != "w:p" {
            continue;
        }
        let pstyle = d
            .child(p, "w:pPr")
            .and_then(|x| d.child(x, "w:pStyle"))
            .and_then(|x| d.val(x));
        // Runs directly in the paragraph, or in a direct w:hyperlink or w:ins.
        let runs = d.els[p].kids.iter().flat_map(|&k| match d.els[k].name {
            "w:r" => vec![k],
            "w:hyperlink" | "w:ins" => d.els[k].kids.clone(),
            _ => vec![],
        });
        for r in runs.filter(|&r| d.els[r].name == "w:r") {
            convert_run(
                &d,
                r,
                pstyle.as_deref(),
                direction,
                rules,
                styles,
                &mut edits,
            );
        }
    }
    Ok(splice(xml, 0..xml.len(), edits))
}

/// `src[range]` with the edits (absolute positions inside `range`) applied.
fn splice(src: &str, range: Range<usize>, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(r, _)| r.start); // stable: inserts at one spot keep their order
    let mut out = String::with_capacity(range.len() + range.len() / 8);
    let mut pos = range.start;
    for (r, text) in edits {
        out.push_str(&src[pos..r.start]);
        out.push_str(&text);
        pos = r.end;
    }
    out.push_str(&src[pos..range.end]);
    out
}

fn convert_run(
    d: &Doc,
    r: usize,
    pstyle: Option<&str>,
    direction: Direction,
    rules: &ProcessedRules,
    styles: &Styles,
    edits: &mut Vec<(Range<usize>, String)>,
) {
    let rpr = d.child(r, "w:rPr");
    let rfonts = rpr.and_then(|x| d.child(x, "w:rFonts"));
    let rstyle = rpr
        .and_then(|x| d.child(x, "w:rStyle"))
        .and_then(|x| d.val(x));
    // Preeti to Unicode: the effective font is Preeti. Unicode to Preeti: any run with Devanagari
    // text (checked below), whatever its font, since Word draws Devanagari with a fallback font.
    if direction == Direction::PreetiToUnicode {
        let font = styles.effective(rfonts.and_then(|f| d.font(f)), rstyle.as_deref(), pstyle);
        if !font.is_some_and(|f| f.eq_ignore_ascii_case("preeti")) {
            return;
        }
    }

    // CDATA or comments inside w:t: leave it alone.
    let texts: Vec<(usize, String)> = d.els[r]
        .kids
        .iter()
        .map(|&t| (t, &d.els[t]))
        .filter(|(_, e)| e.name == "w:t" && !e.empty)
        .map(|(t, e)| (t, &d.src[e.open.end..e.close_start]))
        .filter(|(_, text)| !text.contains('<'))
        .map(|(t, text)| (t, unescape(text)))
        .collect();
    // Unicode to Preeti: only runs with Devanagari. English in the run would be garbled by Preeti.
    let devanagari = texts
        .iter()
        .any(|(_, s)| s.chars().any(|c| ('\u{900}'..='\u{97F}').contains(&c)));
    let latin = texts
        .iter()
        .any(|(_, s)| s.chars().any(|c| c.is_ascii_alphabetic()));
    if texts.is_empty() || (direction == Direction::UnicodeToPreeti && !devanagari) {
        return;
    }
    if direction == Direction::UnicodeToPreeti && latin {
        // shortcut: only runs whose children are all w:t (besides rPr) are split; a mixed run with
        // a tab, break, drawing or field stays as it is. Split around those if users need it.
        // A tracked formatting change is not split either: its revision id must stay unique.
        let tracked = rpr.is_some_and(|x| d.child(x, "w:rPrChange").is_some());
        if !tracked && texts.len() + usize::from(rpr.is_some()) == d.els[r].kids.len() {
            split_run(d, r, rpr, rfonts, &texts, direction, rules, edits);
        }
        return;
    }
    for (t, text) in &texts {
        let e = &d.els[*t];
        let new = escape(&direction.convert(rules, text));
        if new.starts_with(char::is_whitespace) || new.ends_with(char::is_whitespace) {
            match e.attr("xml:space") {
                Some(a) if a.value != "preserve" => {
                    edits.push((a.span.clone(), "xml:space=\"preserve\"".into()))
                }
                Some(_) => {}
                None => {
                    let at = e.open.start + 1 + e.name.len();
                    edits.push((at..at, " xml:space=\"preserve\"".into()));
                }
            }
        }
        edits.push((e.open.end..e.close_start, new));
    }

    restyle(d, r, rpr, rfonts, direction, edits);
}

/// Rewrites a run's `rPr` for the converted text: target font, sizes, no theme attributes.
fn restyle(
    d: &Doc,
    r: usize,
    rpr: Option<usize>,
    rfonts: Option<usize>,
    direction: Direction,
    edits: &mut Vec<(Range<usize>, String)>,
) {
    let target = if direction == Direction::PreetiToUnicode {
        "Kalimati"
    } else {
        "Preeti"
    };
    let fonts_attrs = format!("w:ascii=\"{target}\" w:hAnsi=\"{target}\" w:cs=\"{target}\"");
    let fonts_xml = format!("<w:rFonts {fonts_attrs}/>");
    let explicit = rpr
        .and_then(|x| d.child(x, "w:sz"))
        .and_then(|s| d.val(s))
        .and_then(|v| v.trim().parse::<i64>().ok());
    let size = new_size(direction, explicit);
    let sz_attr = format!("w:val=\"{size}\"");
    let sz_xml = format!("<w:sz w:val=\"{size}\"/>");
    let szcs_xml = format!("<w:szCs w:val=\"{size}\"/>");

    let Some(rpr) = rpr else {
        let at = d.els[r].open.end;
        edits.push((
            at..at,
            format!("<w:rPr>{fonts_xml}{sz_xml}{szcs_xml}</w:rPr>"),
        ));
        return;
    };
    let rp = &d.els[rpr];
    if rp.empty {
        edits.push((
            rp.open.clone(),
            format!("<{0}>{fonts_xml}{sz_xml}{szcs_xml}</{0}>", rp.name),
        ));
        return;
    }

    match rfonts {
        Some(f) => {
            let e = &d.els[f];
            let mut tag = format!("<{}", e.name);
            // Drops every Latin/complex-script slot and theme/hint attribute; eastAsia stays.
            let dropped = [
                "w:ascii",
                "w:hAnsi",
                "w:cs",
                "w:hint",
                "w:asciiTheme",
                "w:hAnsiTheme",
                "w:cstheme",
            ];
            for a in e.attrs.iter().filter(|a| !dropped.contains(&a.name)) {
                tag.push(' ');
                tag.push_str(&d.src[a.span.clone()]);
            }
            tag.push_str(&format!(" {fonts_attrs}"));
            tag.push_str(if e.empty { "/>" } else { ">" });
            edits.push((e.open.clone(), tag));
        }
        None => {
            let at = d
                .child(rpr, "w:rStyle")
                .map_or(rp.open.end, |s| d.els[s].end);
            edits.push((at..at, fonts_xml));
        }
    }

    // shortcut: a w:sz or w:szCs without a w:val attribute is left as is.
    let szcs = d.child(rpr, "w:szCs");
    let set_szcs = |edits: &mut Vec<_>| {
        if let Some(a) = szcs.and_then(|s| d.els[s].attr("w:val")) {
            edits.push((a.span.clone(), sz_attr.clone()));
        }
    };
    match d.child(rpr, "w:sz") {
        Some(s) => {
            if let Some(a) = d.els[s].attr("w:val") {
                edits.push((a.span.clone(), sz_attr.clone()));
            }
            if szcs.is_none() {
                let at = d.els[s].end;
                edits.push((at..at, szcs_xml));
            }
        }
        None => {
            // Children outside the w: namespace (w14:*) come after sz, like the listed w: ones.
            let at = rp
                .kids
                .iter()
                .find(|&&k| {
                    let n = d.els[k].name;
                    AFTER_SZ.contains(&n) || !n.starts_with("w:")
                })
                .map_or(rp.close_start, |&k| d.els[k].open.start);
            edits.push((
                at..at,
                if szcs.is_some() {
                    sz_xml
                } else {
                    sz_xml + &szcs_xml
                },
            ));
        }
    }
    set_szcs(edits);
}

/// Replaces a mixed run by one run per segment: Devanagari converted and restyled, the rest as is.
#[allow(clippy::too_many_arguments)]
fn split_run(
    d: &Doc,
    r: usize,
    rpr: Option<usize>,
    rfonts: Option<usize>,
    texts: &[(usize, String)],
    direction: Direction,
    rules: &ProcessedRules,
    edits: &mut Vec<(Range<usize>, String)>,
) {
    let run = &d.els[r];
    let at = run.open.end;
    let orig = rpr.map_or(String::new(), |x| {
        d.src[d.els[x].open.start..d.els[x].end].into()
    });
    let mut style = Vec::new();
    restyle(d, r, rpr, rfonts, direction, &mut style);
    let range = rpr.map_or(at..at, |x| d.els[x].open.start..d.els[x].end);
    let converted = splice(d.src, range, style);
    let open = &d.src[run.open.clone()];
    let mut out = String::new();
    let mut piece = |text: &str, nepali: bool| {
        if text.is_empty() {
            return;
        }
        let (rpr, text) = match nepali {
            true => (&converted, escape(&direction.convert(rules, text))),
            false => (&orig, escape(text)),
        };
        let sp = if text.starts_with(char::is_whitespace) || text.ends_with(char::is_whitespace) {
            " xml:space=\"preserve\""
        } else {
            ""
        };
        out.push_str(&format!("{open}{rpr}<w:t{sp}>{text}</w:t></w:r>"));
    };
    for (_, text) in texts {
        let mut pos = 0;
        for m in DEVANAGARI.find_iter(text) {
            piece(&text[pos..m.start()], false);
            piece(m.as_str(), true);
            pos = m.end();
        }
        piece(&text[pos..], false);
    }
    edits.push((run.open.start..run.end, out));
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let decoded = rest.find(';').and_then(|j| {
            let ch = match &rest[1..j] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                n => {
                    let n = n.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((ch, j + 1))
        });
        match decoded {
            Some((ch, len)) => (out.push(ch), rest = &rest[len..]),
            None => (out.push('&'), rest = &rest[1..]),
        };
    }
    out + rest
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_round_trip() {
        assert_eq!(
            unescape("a &amp; b &lt;&#2344;&#x928;&bogus; &"),
            "a & b <नन&bogus; &"
        );
        assert_eq!(escape("a<b&c>"), "a&lt;b&amp;c&gt;");
    }
}
