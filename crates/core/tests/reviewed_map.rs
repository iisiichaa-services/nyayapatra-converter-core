//! Every glyph meaning confirmed in reviewed_map.json (Preeti glyph -> Unicode, checked glyph by glyph) converts as reviewed.

use nyayapatra_converter_core::{Direction, ProcessedRules};

#[test]
fn every_reviewed_glyph_converts_as_reviewed() {
    let reviewed: std::collections::BTreeMap<String, String> =
        serde_json::from_str(include_str!("reviewed_map.json")).unwrap();
    let p2u = ProcessedRules::builtin(Direction::PreetiToUnicode);
    for (key, want) in reviewed {
        // reph and the m-joiner only mean something next to other glyphs
        if key == "{" || key == "m" {
            continue;
        }
        assert_eq!(
            nyayapatra_converter_core::convert_to_unicode(&p2u, &key),
            want,
            "Preeti {key:?}"
        );
    }
}

#[test]
fn reported_cases() {
    let (p2u, u2p) = (
        ProcessedRules::builtin(Direction::PreetiToUnicode),
        ProcessedRules::builtin(Direction::UnicodeToPreeti),
    );
    let convert_to_unicode = |s: &str| nyayapatra_converter_core::convert_to_unicode(&p2u, s);
    let convert_to_preeti = |s: &str| nyayapatra_converter_core::convert_to_preeti(&u2p, s);
    assert_eq!(convert_to_unicode("—"), "—");
    assert_eq!(convert_to_unicode("–"), "–");
    assert_eq!(convert_to_unicode("Ú"), "'");
    assert_eq!(convert_to_unicode("sfd—sfd"), "काम—काम");
    // the nukta goes with its letter, before the ikar and after the reph
    assert_eq!(convert_to_unicode("lsÞ"), "क\u{93C}ि");
    assert_eq!(convert_to_unicode("kmÞ{"), "र्फ\u{93C}");
    assert_eq!(convert_to_preeti("\u{95C}ि"), "l8Þ");
    for s in [
        "'",
        "ॅ",
        "ऽ",
        "“",
        "”",
        "‘",
        "¨",
        "क\u{93C}ि",
        "पढ\u{93C}ाइ",
        "काम—काम",
        "काम–काम",
    ] {
        let p = convert_to_preeti(s);
        assert_eq!(convert_to_unicode(&p), s, "{s:?} -> {p:?}");
    }
}
