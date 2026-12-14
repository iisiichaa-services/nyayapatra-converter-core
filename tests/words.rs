use nyayapatra_converter_core::{Direction, ProcessedRules, convert_to_preeti, convert_to_unicode};

/// (Unicode, Preeti): each converts to the other.
const WORDS: [(&str, &str); 102] = [
    ("नेपाल", "g]kfn"),
    ("विद्यालय", "ljBfno"),
    ("प्रधानमन्त्री", "k|wfgdGqL"),
    ("राष्ट्रिय", "/fli6«o"),
    ("प्रिय", "lk|o"),
    ("कार्य", "sfo{"),
    ("धर्म", "wd{"),
    ("सूर्य", ";\"o{"),
    ("क्षमा", "Ifdf"),
    ("श्री", ">L"),
    ("ऋषि", "Clif"),
    ("के हो?", "s] xf]<"),
    ("राम!", "/fdÛ"),
    ("क्रिया", "ls|of"),
    ("कृषि", "s[lif"),
    ("अर्थ", "cy{"),
    ("आर्थिक", "cfly{s"),
    ("चर्चा", "rrf{"),
    ("सर्वोच्च अदालत", ";jf]{Rr cbfnt"),
    ("पत्र ।", "kq ."),
    ("मूल्य", "d\"No"),
    ("सर्वश्रेष्ठ", ";j{>]i7"),
    ("ट्रक", "6«s"),
    ("कर्तव्य", "st{Jo"),
    ("निर्णय", "lg0f{o"),
    ("दुःख", "b'Mv"),
    // A reph over a conjunct goes after the whole cluster.
    ("दुर्व्यवहार", "b'Jo{jxf/"),
    ("कर्त्तव्य", "sQ{Jo"),
    ("पार्श्व", "kfZj{"),
    // A word-final halant keeps the reph on its own word; a reph at the very end is { too.
    ("पार्क् गर्नु", "kfs{\\ ug{'"),
    ("पार्ट्.", "kf6{\\="),
    ("अघर्य", "c3o{"),
    // Preeti's `M` is a visarga inside a word, otherwise a colon (as labels like मिति: are).
    ("निःशुल्क", "lgMz'Ns"),
    ("थप:", "ykM"),
    ("चलानी नं.:", "rnfgL g+=M"),
    ("१:", "!M"),
    // The ikar goes before the whole cluster, also with « or | after half letters (#49).
    ("शास्त्रिय", "zfl:qo"),
    ("मन्त्रि", "dlGq"),
    ("स्थिति", "l:ylt"),
    ("ष्टि", "li6"),
    ("ट्रि", "l6«"),
    ("ष्ट्रि", "li6«"),
    ("क्रि", "ls|"),
    ("प्रि", "lk|"),
    ("स्त्रि", "l:q"),
    ("न्द्रि", "lGb|"),
    ("स्प्रि", "l:k|"),
    ("अष्ट्रि", "cli6«"),
    ("काष्ट्रि", "sfli6«"),
    ("अन्तर्राष्ट्रिय", "cGt/f{li6«o"),
    ("स्न्ष्ट्रि", "l:Gi6«"),
    // reph after the whole cluster, ikar before it (#52)
    ("कार्ट्रिज", "sfl6«{h"),
    ("आर्द्रि", "cflb|{"),
    ("आर्द्र", "cfb|{"),
    ("आर्द्रा", "cfb|f{"),
    ("कार्ट्र", "sf6«{"),
    ("कर्त्तव्य", "sQ{Jo"),
    ("दुर्व्यवहार", "b'Jo{jxf/"),
    ("शर्मि", "zld{"),
    ("वर्षि", "jlif{"),
    // Half ण and half फ are one glyph each (0, ˆ): the ikar goes before them too (#56).
    ("ण्कि", "l0s"),
    ("फ्ट्रि", "lˆ6«"),
    ("गण्डि", "ul08"),
    ("सफ्कि", ";lˆs"),
    ("कार्ण्कि", "sfl0s{"),
    // Half ङ is two glyphs (ª\\) and ङ्क one (Í); two or more half letters: the ikar goes before the
    // whole run, never between them (#61).
    ("ङ्कि", "lÍ"),
    ("अङ्कित", "clÍt"),
    ("शङ्कित", "zlÍt"),
    ("कङ्कि", "slÍ"),
    ("ङ्गि", "lª\\u"),
    ("र्ङ्कि", "lÍ{"),
    ("लक्ष्मि", "nlId"),
    ("न्न्कि", "lGGs"),
    ("न्स्कि", "lG:s"),
    ("ण्ण्कि", "l00s"),
    ("फ्फ्कि", "lˆˆs"),
    ("न्ङ्कि", "lGÍ"),
    ("र्न्न्कि", "lGGs{"),
    // Halves written as a letter + visible halant (ट\, ड\, द\ ...) join the run too (#65).
    ("ट्कि", "l6\\s"),
    ("ठ्कि", "l7\\s"),
    ("ड्कि", "l8\\s"),
    ("ढ्कि", "l9\\s"),
    ("द्कि", "lb\\s"),
    ("घ्कि", "l3\\s"),
    ("छ्कि", "l5\\s"),
    ("झ्कि", "l´\\s"),
    ("य्कि", "lo\\s"),
    ("मञ्जिल", "dl~hn"),
    ("सञ्चित", ";l~rt"),
    // The composites keep working: द्य is B, द्द is 2, ङ्क is Í.
    ("न्द्यि", "lGB"),
    ("द्द्कि", "l2\\s"),
    ("बुद्धि", "a'l4"),
    ("र्ट्कि", "l6\\s{"),
    ("ट्ङ्कि", "l6\\Í"),
    ("ण्ट्कि", "l06\\s"),
    // The eyelash RA is Preeti's ¥ (¥ converts back to the ZWJ form र् + ZWJ, #75), not a reph (#73).
    ("गर्\u{200D}यो", "u¥of]"),
    ("पर्\u{200D}यो", "k¥of]"),
    ("भर्\u{200D}याङ", "e¥ofª"),
    ("गर्\u{200D}यौं", "u¥of}+"),
    ("गर्\u{200D}यि", "u¥lo"),
    ("गर्\u{200D}क", "u¥s"),
    ("गर्\u{200D}", "u¥"),
];

#[test]
fn words_convert_both_ways() {
    let (to_preeti, to_unicode) = (
        ProcessedRules::builtin(Direction::UnicodeToPreeti),
        ProcessedRules::builtin(Direction::PreetiToUnicode),
    );
    for (unicode, preeti) in WORDS {
        assert_eq!(convert_to_preeti(&to_preeti, unicode), preeti, "{unicode}");
        assert_eq!(convert_to_unicode(&to_unicode, preeti), unicode, "{preeti}");
    }
}

#[test]
fn characters_without_a_mapping_survive() {
    let to_preeti = ProcessedRules::builtin(Direction::UnicodeToPreeti);
    // A character the map lacks must not vanish.
    assert_eq!(convert_to_preeti(&to_preeti, "क्र😀"), "s|😀");
}

#[test]
fn double_danda_om_and_nukta() {
    let to_preeti = ProcessedRules::builtin(Direction::UnicodeToPreeti);
    assert_eq!(convert_to_preeti(&to_preeti, "॥"), "..");
    assert_eq!(convert_to_preeti(&to_preeti, "ॐ"), "ç");
    // The nukta is written with its letter as `Þ`; on letters with no nukta form it is dropped.
    assert_eq!(convert_to_preeti(&to_preeti, "क\u{93C}"), "sÞ");
    assert_eq!(convert_to_preeti(&to_preeti, "ट\u{93C}"), "6");
    assert_eq!(convert_to_preeti(&to_preeti, "\u{93C}क"), "s");
}

/// A nukta stays with its letter (`Þ` after it), and the ikar goes before the letter (#66).
#[test]
fn decomposed_nukta_does_not_break_the_ikar() {
    let to_preeti = ProcessedRules::builtin(Direction::UnicodeToPreeti);
    for (unicode, preeti) in [
        ("क\u{93C}ि", "lsÞ"),
        ("न्क\u{93C}ि", "lGsÞ"),
        ("र्ङ्ज\u{93C}ि", "lª\\hÞ{"),
        ("ज\u{93C}िल्ला", "lhÞNnf"),
        ("फ\u{93C}िल्म", "lkmÞNd"),
        ("क\u{93C}िला", "lsÞnf"),
        ("ज\u{93C}रूरी", "hÞ¿/L"),
        ("द्य\u{93C}ि", "lBÞ"),
        ("न\u{93C}ि", "lg"),
        ("र\u{93C}ि", "l/"),
        ("ट\u{93C}ि", "l6"),
        ("ट्क\u{93C}ि", "l6\\sÞ"),
        // The eyelash RA (र + ़ + ्) is not a reph.
        ("गर\u{93C}्यो", "u¥of]"),
        ("र\u{93C}्र", "¥/"),
        // Precomposed letters are the same letter + nukta.
        ("\u{958}ि", "lsÞ"),
    ] {
        assert_eq!(convert_to_preeti(&to_preeti, unicode), preeti, "{unicode}");
    }
}

/// The ZWJ, decomposed and precomposed eyelash RA are all ¥, never a reph (#73).
#[test]
fn eyelash_ra_is_one_glyph() {
    let to_preeti = ProcessedRules::builtin(Direction::UnicodeToPreeti);
    for unicode in ["गर्\u{200D}यो", "गर\u{93C}्यो", "गऱ्यो"] {
        assert_eq!(
            convert_to_preeti(&to_preeti, unicode),
            "u¥of]",
            "{unicode:?}"
        );
    }
    for (unicode, preeti) in [
        ("पर्\u{200D}यो", "k¥of]"),
        ("गर्\u{200D}", "u¥"),
        ("गर्\u{200D}क", "u¥s"),
    ] {
        assert_eq!(
            convert_to_preeti(&to_preeti, unicode),
            preeti,
            "{unicode:?}"
        );
    }
    // ¥ comes back as the ZWJ form, whatever spelling it came from.
    let to_unicode = ProcessedRules::builtin(Direction::PreetiToUnicode);
    assert_eq!(convert_to_unicode(&to_unicode, "u¥of]"), "गर्\u{200D}यो");
    // A plain reph is untouched.
    assert_eq!(convert_to_preeti(&to_preeti, "गर्यो"), "uof]{");
}

/// ZWNJ after र् keeps the halant visible and blocks the reph (#76); the ZWNJ stays in place.
#[test]
fn zwnj_after_ra_halant_blocks_the_reph() {
    let (to_preeti, to_unicode) = (
        ProcessedRules::builtin(Direction::UnicodeToPreeti),
        ProcessedRules::builtin(Direction::PreetiToUnicode),
    );
    for (unicode, preeti) in [
        ("गर्\u{200C}यो", "u/\\\u{200C}of]"),
        ("गर्\u{200C}", "u/\\\u{200C}"),
        ("गक्\u{200C}यो", "us\\\u{200C}of]"),
        // ण्, फ् and स् keep their visible halant too; the half-letter composites skip a ZWNJ.
        ("गस्\u{200C}यो", "u;\\\u{200C}of]"),
        ("गण्\u{200C}यो", "u0f\\\u{200C}of]"),
        ("गफ्\u{200C}यो", "ukm\\\u{200C}of]"),
    ] {
        assert_eq!(
            convert_to_preeti(&to_preeti, unicode),
            preeti,
            "{unicode:?}"
        );
        assert_eq!(
            convert_to_unicode(&to_unicode, preeti),
            unicode,
            "{preeti:?}"
        );
    }
}

/// ¥ is one half letter for the ikar and the ा slip, as the half letter it replaced (#75).
#[test]
fn eyelash_glyph_in_preeti_to_unicode() {
    let to_unicode = ProcessedRules::builtin(Direction::PreetiToUnicode);
    for (preeti, unicode) in [
        ("u¥lo", "गर्\u{200D}यि"),
        ("ul¥o", "गर्\u{200D}यि"),
        ("¥f", "र"),
    ] {
        assert_eq!(convert_to_unicode(&to_unicode, preeti), unicode, "{preeti}");
    }
}

#[test]
fn eyelash_ra_after_tra_keeps_the_cluster() {
    // `m` binds to the cluster: `$1m` once read as a group named "1m" and dropped the text.
    let to_unicode = ProcessedRules::builtin(Direction::PreetiToUnicode);
    assert_eq!(convert_to_unicode(&to_unicode, "q]m"), "क्रे");
    assert_eq!(convert_to_unicode(&to_unicode, "qfm"), "क्रा");
}

/// The `m` modifier binds to the cluster typed right before it, even after त्र/त्त.
#[test]
fn m_binds_to_the_cluster_typed_right_before_it() {
    let rules = ProcessedRules::builtin(Direction::PreetiToUnicode);
    assert_eq!(convert_to_unicode(&rules, "pTqmfGlt"), "उत्क्रान्ति");
    assert_eq!(convert_to_unicode(&rules, "pTqmd0f"), "उत्क्रमण");
}

/// A long run of half letters converts in linear time (a rescan at every letter took minutes).
#[test]
fn long_half_letter_run_is_linear() {
    let to_preeti = ProcessedRules::builtin(Direction::UnicodeToPreeti);
    let input = format!("{}क", "क्".repeat(200_000));
    let start = std::time::Instant::now();
    let out = convert_to_preeti(&to_preeti, &input);
    assert!(out.ends_with('s'));
    assert!(start.elapsed().as_secs() < 3, "took {:?}", start.elapsed());

    // Mixed half letters (ङ् and ण् included) before an ikar are one run too.
    let input = format!("{}कि", "ङ्ण्न्ट्द्".repeat(60_000));
    let start = std::time::Instant::now();
    assert!(convert_to_preeti(&to_preeti, &input).starts_with('l'));
    assert!(start.elapsed().as_secs() < 3, "took {:?}", start.elapsed());
}

#[test]
fn private_use_input_passes_through() {
    let to_preeti = ProcessedRules::builtin(Direction::UnicodeToPreeti);
    for s in [
        "\u{E000}",
        "\u{E001}",
        "\u{E000}ण्कि",
        "x\u{E001}कि",
        "ण्कि\u{E000}",
        "\u{E002}ङ्कि",
        "\u{E00C}ट्कि",
    ] {
        let out = convert_to_preeti(&to_preeti, s);
        assert!(
            s.chars()
                .filter(|c| *c >= '\u{E000}')
                .all(|c| out.contains(c)),
            "{s:?} {out:?}"
        );
    }
    assert_eq!(convert_to_preeti(&to_preeti, "x\u{E000}कि"), "x\u{E000}ls");
    // With a private-use char in the input the ङ placeholder is off too: the old, unfixed order.
    assert_eq!(
        convert_to_preeti(&to_preeti, "\u{E002}ङ्कि"),
        "\u{E002}ª\\ls"
    );
    assert_eq!(
        convert_to_preeti(&to_preeti, "\u{E00C}ट्कि"),
        "\u{E00C}6\\ls"
    );
}
