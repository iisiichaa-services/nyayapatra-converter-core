#![cfg(feature = "docx")]

use std::io::{Cursor, Read, Write};

use nyayapatra_converter_core::{Direction, DocxError, ProcessedRules, convert_docx};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
const HEADER: &str = "<w:hdr><w:p><w:r><w:rPr><w:rFonts w:ascii=\"Preeti\"/></w:rPr><w:t>g]kfn</w:t></w:r></w:p></w:hdr>";
const TABLE: &str = "<w:tbl><w:tr><w:tc><w:p><w:r><w:rPr><w:rFonts w:ascii=\"Preeti\" w:hAnsi=\"Preeti\"/></w:rPr><w:t>g]kfn</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
const OTHER: &str =
    "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Arial\"/></w:rPr><w:t>g]kfn</w:t></w:r></w:p>";
const STYLES: &str = "<w:styles xmlns:w=\"x\"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Arial\"/></w:rPr></w:rPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"/>\
<w:style w:type=\"paragraph\" w:styleId=\"PreetiBase\"><w:rPr><w:rFonts w:ascii=\"preeti\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:basedOn w:val=\"PreetiBase\"/></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Loop\"><w:basedOn w:val=\"Loop\"/></w:style></w:styles>";

fn docx(body: &str) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let o = SimpleFileOptions::default();
    let doc =
        format!("<?xml version=\"1.0\"?><w:document {W}><w:body>{body}</w:body></w:document>");
    for (name, data) in [
        ("[Content_Types].xml", "<Types/>"),
        ("word/document.xml", doc.as_str()),
        ("word/styles.xml", STYLES),
        ("word/header1.xml", HEADER),
    ] {
        z.start_file(name, o).unwrap();
        z.write_all(data.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn part(zip: &[u8], name: &str) -> String {
    let mut s = String::new();
    ZipArchive::new(Cursor::new(zip))
        .unwrap()
        .by_name(name)
        .unwrap()
        .read_to_string(&mut s)
        .unwrap();
    s
}

fn run(d: Direction, body: &str) -> Vec<u8> {
    convert_docx(&docx(body), d, &ProcessedRules::builtin(d)).unwrap()
}

#[test]
fn body_paragraph_converts_and_gets_kalimati() {
    let out = run(
        Direction::PreetiToUnicode,
        "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Preeti\" w:hAnsi=\"Preeti\" w:hAnsiTheme=\"minorHAnsi\" w:cs=\"Arial\" w:cstheme=\"x\" w:hint=\"cs\" w:eastAsia=\"Mincho\"/><w:b/><w:sz w:val=\"30\"/><w:szCs w:val=\"30\"/></w:rPr><w:t>g]kfn </w:t></w:r></w:p>",
    );
    let doc = part(&out, "word/document.xml");
    assert!(
        doc.contains("<w:t xml:space=\"preserve\">नेपाल </w:t>"),
        "{doc}"
    );
    assert!(
        doc.contains("w:ascii=\"Kalimati\" w:hAnsi=\"Kalimati\" w:cs=\"Kalimati\"/>"),
        "{doc}"
    );
    assert!(
        !doc.contains("Theme") && !doc.contains("hint") && !doc.contains("Arial"),
        "{doc}"
    );
    assert!(doc.contains("w:eastAsia=\"Mincho\""), "{doc}");
    assert!(
        doc.contains("<w:b/><w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/>"),
        "{doc}"
    );
}

#[test]
fn heading_font_from_style_chain_converts_without_rpr() {
    let out = run(
        Direction::PreetiToUnicode,
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>g]kfn</w:t></w:r></w:p>",
    );
    let doc = part(&out, "word/document.xml");
    assert!(
        doc.contains("<w:r><w:rPr><w:rFonts w:ascii=\"Kalimati\" w:hAnsi=\"Kalimati\" w:cs=\"Kalimati\"/><w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/></w:rPr><w:t>नेपाल</w:t></w:r>"),
        "{doc}"
    );
}

#[test]
fn tables_headers_and_other_fonts_are_untouched() {
    let body = format!(
        "{TABLE}{OTHER}<w:p><w:pPr><w:pStyle w:val=\"Loop\"/></w:pPr><w:r><w:t>g]kfn</w:t></w:r></w:p>"
    );
    let input = docx(&body);
    let out = convert_docx(
        &input,
        Direction::PreetiToUnicode,
        &ProcessedRules::builtin(Direction::PreetiToUnicode),
    )
    .unwrap();
    // The style loop and the Arial default end the search: nothing changes in the whole document.
    assert_eq!(
        part(&out, "word/document.xml"),
        part(&input, "word/document.xml")
    );
    assert_eq!(part(&out, "word/header1.xml"), HEADER);
}

#[test]
fn table_and_header_stay_while_body_converts() {
    let body = format!(
        "{TABLE}<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Preeti\"/></w:rPr><w:t>g]kfn</w:t></w:r></w:p>"
    );
    let out = run(Direction::PreetiToUnicode, &body);
    let doc = part(&out, "word/document.xml");
    assert!(doc.contains(TABLE) && doc.contains("नेपाल"), "{doc}");
    assert_eq!(part(&out, "word/header1.xml"), HEADER);
}

#[test]
fn unicode_to_preeti() {
    let out = run(
        Direction::UnicodeToPreeti,
        "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Mangal\"/></w:rPr><w:t>नेपाल</w:t></w:r></w:p>",
    );
    let doc = part(&out, "word/document.xml");
    assert!(
        doc.contains("<w:t>g]kfn</w:t>")
            && doc.contains("w:ascii=\"Preeti\"")
            && doc.contains("<w:sz w:val=\"32\"/>"),
        "{doc}"
    );
}

#[test]
fn output_is_a_zip_with_clean_xml() {
    let out = run(
        Direction::PreetiToUnicode,
        "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Preeti\"/></w:rPr><w:t>a&amp;b</w:t></w:r></w:p>",
    );
    let mut z = ZipArchive::new(Cursor::new(out.as_slice())).unwrap();
    assert_eq!(z.len(), 4);
    assert_eq!(
        z.by_index(0).unwrap().name().unwrap(),
        "[Content_Types].xml"
    );
    for t in xmlparser::Tokenizer::from(part(&out, "word/document.xml").as_str()) {
        t.unwrap();
    }
}

#[test]
fn bad_input_errors() {
    let rules = ProcessedRules::builtin(Direction::PreetiToUnicode);
    assert!(matches!(
        convert_docx(b"not a zip", Direction::PreetiToUnicode, &rules),
        Err(DocxError::Zip(_))
    ));
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("other.xml", SimpleFileOptions::default())
        .unwrap();
    let no_doc = z.finish().unwrap().into_inner();
    assert!(matches!(
        convert_docx(&no_doc, Direction::PreetiToUnicode, &rules),
        Err(DocxError::NotDocx)
    ));
}

const PREETI_RUN: &str = "<w:r><w:rPr><w:rFonts w:ascii=\"Preeti\"/></w:rPr><w:t>g]kfn</w:t></w:r>";

#[test]
fn hyperlink_and_ins_runs_convert_and_unknown_pstyle_uses_default() {
    let out = run(
        Direction::PreetiToUnicode,
        &format!("<w:p><w:hyperlink>{PREETI_RUN}</w:hyperlink><w:ins>{PREETI_RUN}</w:ins></w:p>"),
    );
    assert_eq!(part(&out, "word/document.xml").matches("नेपाल").count(), 2);
    // No pStyle match: the default paragraph style (Normal) has no font, the Arial default wins.
    let out = run(
        Direction::PreetiToUnicode,
        "<w:p><w:pPr><w:pStyle w:val=\"Nope\"/></w:pPr><w:r><w:t>g]kfn</w:t></w:r></w:p>",
    );
    assert!(!part(&out, "word/document.xml").contains("नेपाल"));
}

#[test]
fn english_in_a_unicode_font_is_not_switched_to_preeti() {
    let body =
        "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Kalimati\"/></w:rPr><w:t>Hello</w:t></w:r></w:p>";
    let out = run(Direction::UnicodeToPreeti, body);
    assert!(part(&out, "word/document.xml").contains(body));
}

#[test]
fn devanagari_converts_in_any_font_and_mixed_runs_split() {
    // Word draws Devanagari in a fallback font, so Calibri or no font at all is still Nepali.
    let out = run(
        Direction::UnicodeToPreeti,
        "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Calibri\"/></w:rPr><w:t>नेपाल</w:t></w:r>\
<w:r><w:t>नेपाल</w:t></w:r></w:p>",
    );
    assert_eq!(
        part(&out, "word/document.xml")
            .matches("<w:t>g]kfn</w:t>")
            .count(),
        2
    );
    let ppr = "<w:rPr><w:rFonts w:ascii=\"Calibri\"/><w:sz w:val=\"22\"/></w:rPr>";
    let pre = "<w:rPr><w:rFonts w:ascii=\"Preeti\" w:hAnsi=\"Preeti\" w:cs=\"Preeti\"/><w:sz w:val=\"30\"/><w:szCs w:val=\"30\"/></w:rPr>";
    let split = |body: &str| part(&run(Direction::UnicodeToPreeti, body), "word/document.xml");

    let doc = split(&format!(
        "<w:p><w:r w:rsidR=\"1\">{ppr}<w:t>Company Act को दफा 5(1) बमोजिम</w:t></w:r></w:p>"
    ));
    let r = |rpr: &str, t: &str| format!("<w:r w:rsidR=\"1\">{rpr}<w:t{t}</w:t></w:r>");
    assert!(
        doc.contains(&r(ppr, " xml:space=\"preserve\">Company Act ")),
        "{doc}"
    );
    assert!(doc.contains(&r(pre, ">sf] bkmf")), "{doc}");
    assert!(
        doc.contains(&r(ppr, " xml:space=\"preserve\"> 5(1) ")),
        "{doc}"
    );
    assert_eq!(doc.matches("<w:r ").count(), 4, "{doc}");
    assert!(
        doc.contains(&format!("{}</w:p>", r(pre, ">adf]lhd"))),
        "{doc}"
    );
    for t in xmlparser::Tokenizer::from(doc.as_str()) {
        t.unwrap();
    }

    // No rPr: the original segments stay without one; two w:t are segmented in order.
    let doc = split("<w:p><w:r><w:t>नेपाल Nepal</w:t><w:t>x को</w:t></w:r></w:p>");
    assert!(doc.contains(&format!(
        "<w:r>{0}<w:t>g]kfn</w:t></w:r><w:r><w:t xml:space=\"preserve\"> Nepal</w:t></w:r>\
<w:r><w:t xml:space=\"preserve\">x </w:t></w:r><w:r>{0}<w:t>sf]</w:t></w:r>",
        "<w:rPr><w:rFonts w:ascii=\"Preeti\" w:hAnsi=\"Preeti\" w:cs=\"Preeti\"/><w:sz w:val=\"32\"/><w:szCs w:val=\"32\"/></w:rPr>"
    )), "{doc}");

    // shortcut: a mixed run with other children stays unconverted.
    let mixed = "<w:p><w:r><w:t>Company Act को दफा</w:t><w:br/></w:r></w:p>";
    assert!(split(mixed).contains(mixed));

    // Inside a hyperlink, English keeps its escaping; a lone ZWJ between Latin letters stays Latin.
    let doc =
        split("<w:p><w:hyperlink><w:r><w:t>A &amp; B\u{200D}C को</w:t></w:r></w:hyperlink></w:p>");
    assert!(
        doc.contains("<w:hyperlink><w:r><w:t xml:space=\"preserve\">A &amp; B\u{200D}C </w:t></w:r><w:r><w:rPr>"),
        "{doc}"
    );

    // A tracked formatting change is not split (its revision id must stay unique).
    let tracked = "<w:p><w:r><w:rPr><w:rPrChange w:id=\"5\"><w:rPr/></w:rPrChange></w:rPr><w:t>A को</w:t></w:r></w:p>";
    assert!(split(tracked).contains(tracked));
}

#[test]
fn sz_is_inserted_before_non_w_children_and_szcs_follows_sz() {
    let out = run(
        Direction::PreetiToUnicode,
        "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Preeti\"/><w:sz w:val=\"28\"/><w14:ligatures w14:val=\"x\"/></w:rPr><w:t>g]kfn</w:t></w:r>\
<w:r><w:rPr><w:rFonts w:ascii=\"Preeti\"/><w14:ligatures w14:val=\"x\"/></w:rPr><w:t>g]kfn</w:t></w:r></w:p>",
    );
    let doc = part(&out, "word/document.xml");
    assert!(
        doc.contains("<w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/><w14:ligatures"),
        "{doc}"
    );
    assert!(
        doc.contains("<w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/><w14:ligatures"),
        "{doc}"
    );
}

#[test]
fn too_many_elements_and_doctype_are_rejected() {
    let rules = ProcessedRules::builtin(Direction::PreetiToUnicode);
    let many = docx(&"<a/>".repeat(2_000_001));
    assert!(matches!(
        convert_docx(&many, Direction::PreetiToUnicode, &rules),
        Err(DocxError::TooLarge(_))
    ));
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("word/document.xml", SimpleFileOptions::default())
        .unwrap();
    z.write_all(b"<!DOCTYPE d [<!ENTITY e \"x\">]><w:document/>")
        .unwrap();
    let dt = z.finish().unwrap().into_inner();
    assert!(matches!(
        convert_docx(&dt, Direction::PreetiToUnicode, &rules),
        Err(DocxError::InvalidXml(_))
    ));
}
