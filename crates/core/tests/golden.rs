//! Golden outputs: what the converter produced when these files were generated.
//! `UPDATE_GOLDEN=1 cargo test --test golden` rewrites them; see tests/golden/README.md.

use std::{collections::BTreeSet, env, fs, path::PathBuf};

use nyayapatra_converter_core::{Direction, ProcessedRules, convert_to_preeti, convert_to_unicode};

// The generated map itself, so the alphabet follows it.
#[allow(dead_code)]
mod preeti_map {
    include!("../src/preeti_map.rs");
}

fn path(name: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "tests", "golden", name]
        .iter()
        .collect()
}

fn esc(s: &str) -> String {
    let body = s.trim_end_matches(' ');
    let escaped = body
        .replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r");
    // Trailing spaces are written `\s` so an editor cannot strip them.
    escaped + &"\\s".repeat(s.len() - body.len())
}

fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        out.push(match (c, if c == '\\' { chars.next() } else { None }) {
            ('\\', Some('t')) => '\t',
            ('\\', Some('n')) => '\n',
            ('\\', Some('r')) => '\r',
            ('\\', Some('s')) => ' ',
            ('\\', Some(other)) => other,
            (c, _) => c,
        });
    }
    out
}

fn update() -> bool {
    env::var("UPDATE_GOLDEN").is_ok_and(|v| v == "1")
}

fn assert_no_mismatch(name: &str, total: usize, bad: Vec<String>) {
    assert!(
        bad.is_empty(),
        "{name}: {} of {total} lines differ; first {} as `line: input | expected | got`:\n{}",
        bad.len(),
        bad.len().min(50),
        bad[..bad.len().min(50)].join("\n")
    );
}

/// The golden pairs `(input, expected)` stored in a file.
fn read_pairs(name: &str) -> Vec<(String, String)> {
    let text = fs::read_to_string(path(name)).unwrap_or_default();
    text.lines()
        .map(|l| {
            let (i, o) = l.split_once('\t').unwrap_or((l, ""));
            (unesc(i), unesc(o))
        })
        .collect()
}

/// Compare mode reads the frozen inputs from the file, so changes to the converters or rules cannot
/// shift them. With UPDATE_GOLDEN=1, `generate` adds new inputs to the stored ones and the file is rewritten.
fn check_frozen(
    name: &str,
    generate: impl FnOnce() -> BTreeSet<String>,
    convert: impl Fn(&str) -> String,
) {
    let stored = read_pairs(name);
    if update() {
        let inputs: BTreeSet<String> = stored
            .into_iter()
            .map(|(i, _)| i)
            .chain(generate())
            .collect();
        let lines: Vec<String> = inputs
            .iter()
            .map(|i| format!("{}\t{}", esc(i), esc(&convert(i))))
            .collect();
        fs::write(path(name), lines.join("\n") + "\n").unwrap();
        return;
    }
    let bad: Vec<String> = stored
        .iter()
        .enumerate()
        .filter_map(|(n, (input, want))| {
            let got = convert(input);
            (&got != want).then(|| {
                format!(
                    "line {}: {} | {} | {}",
                    n + 1,
                    esc(input),
                    esc(want),
                    esc(&got)
                )
            })
        })
        .collect();
    assert!(
        !stored.is_empty(),
        "{name} is empty: run with UPDATE_GOLDEN=1"
    );
    assert_no_mismatch(name, stored.len(), bad);
}

/// Seeded xorshift64: the same corpus on every run.
struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn random_strings(seed: u64, count: usize, alphabet: &[char]) -> Vec<String> {
    let mut rng = Rng(seed);
    (0..count)
        .map(|_| {
            (0..=rng.below(12))
                .map(|_| alphabet[rng.below(alphabet.len())])
                .collect()
        })
        .collect()
}

fn word_list(name: &str) -> Vec<String> {
    fs::read_to_string(path(name))
        .unwrap()
        .lines()
        .map(String::from)
        .collect()
}

#[test]
fn preeti_to_unicode() {
    let (to_preeti, to_unicode) = (
        ProcessedRules::builtin(Direction::UnicodeToPreeti),
        ProcessedRules::builtin(Direction::PreetiToUnicode),
    );
    let generate = || {
        let alphabet: Vec<char> = preeti_map::PREETI_TO_UNICODE
            .iter()
            .flat_map(|(k, _)| k.chars())
            .chain(' '..='~')
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut inputs = BTreeSet::new();

        // 1. singles, 2. pairs
        for &a in &alphabet {
            inputs.insert(a.to_string());
            for &b in &alphabet {
                inputs.insert(format!("{a}{b}"));
            }
        }

        // 3. structures. Consonants and half forms come from our own Unicode to Preeti.
        let p = |u: &str| convert_to_preeti(&to_preeti, u);
        let uni: Vec<String> = ('क'..='ह')
            .map(String::from)
            .chain(["क्ष".into(), "त्र".into(), "ज्ञ".into()])
            .collect();
        let cons: Vec<String> = uni.iter().map(|c| p(c)).collect();
        let halves: Vec<String> = uni.iter().map(|c| p(&format!("{c}्"))).collect();
        // ikar, reph, halant, vowel signs, chandrabindu, anusvara, visarga and other marks, as typed in Preeti.
        let marks = [
            "l", "{", "\\", "f", "]", "}", "L", "O", "'", "\"", "[", "M", "+", "F", "m", "|", "Û",
            "=", ".",
        ];
        let few: Vec<&String> = cons.iter().step_by(6).collect();
        for (n, c) in cons.iter().enumerate() {
            for s in marks {
                inputs.insert(format!("l{c}{s}"));
                inputs.insert(format!("{c}{s}{{"));
                for c2 in &few {
                    inputs.insert(format!("{c}{s}{c2}"));
                    inputs.insert(format!("l{c}{s}{c2}"));
                }
            }
            for s in marks.iter().filter(|_| n % 3 == 0) {
                for s2 in marks {
                    inputs.insert(format!("{c}{s}{s2}{{"));
                    inputs.insert(format!("{c}{s}{s2}"));
                }
            }
            for h in halves.iter().step_by(3) {
                inputs.insert(format!("l{h}{c}"));
                inputs.insert(format!("l{h}{c}{{"));
                inputs.insert(format!("{h}{c}{{"));
                inputs.insert(format!("{h}{c}f{{"));
                inputs.insert(format!("{h}{c}]{{"));
                inputs.insert(format!("l{h}{h}{c}"));
            }
        }
        for w in [
            "a 1",
            " a",
            "a ",
            "  a  ",
            "a  b",
            "a\tb",
            "a\nb",
            "a\r\nb",
            "\tg]kfn\t",
            "\n",
            " ",
            "a ,b",
            "a1b",
            "g]kfn.",
            "(g]kfn)",
            "g]kfn, /fd; xf]<",
            "!@#$%^&*()",
            "l ",
            " l",
            "{ s",
            "s {",
            "s\\ ",
            "s\\\ts",
            "s\\\ns",
        ] {
            inputs.insert(w.into());
        }

        // 4. round trips from the Unicode word list
        inputs.extend(word_list("words.txt").iter().map(|w| p(w)));

        // 5. random
        let mut chars = alphabet.clone();
        chars.push(' ');
        inputs.extend(word_list("preeti_words.txt"));
        inputs.insert(String::new());
        inputs.extend(random_strings(0x9E37_79B9_7F4A_7C15, 2000, &chars));

        inputs
    };
    check_frozen("preeti_to_unicode.tsv", generate, |i| {
        convert_to_unicode(&to_unicode, i)
    });
}

#[test]
fn unicode_to_preeti() {
    let to_preeti = ProcessedRules::builtin(Direction::UnicodeToPreeti);
    let generate = || {
        let mut inputs: BTreeSet<String> = word_list("words.txt").into_iter().collect();
        let all: Vec<char> = ('\u{900}'..='\u{97F}').collect();
        let consonants: Vec<char> = ('\u{915}'..='\u{939}')
            .chain('\u{958}'..='\u{95F}')
            .collect();
        inputs.extend(all.iter().map(char::to_string));
        for &c in &consonants {
            for &s in &all {
                if !consonants.contains(&s) {
                    inputs.insert(format!("{c}{s}"));
                }
            }
            for &d in &consonants {
                inputs.insert(format!("{c}\u{94D}{d}"));
            }
        }
        let mut chars = all.clone();
        chars.push(' ');
        // Reph, subscript and sign orders the pair product does not reach.
        let signs = ['ा', 'ि', 'ी', 'ु', 'ू', 'ृ', 'े', 'ै', 'ो', 'ौ', 'ं', 'ँ', 'ः'];
        for &c in consonants
            .iter()
            .filter(|c| ('\u{915}'..='\u{939}').contains(c))
        {
            for s in signs {
                inputs.insert(format!("र्{c}{s}"));
                inputs.insert(format!("र्{c}{s}ं"));
                for d in consonants.iter().step_by(5) {
                    inputs.insert(format!("{c}्{d}{s}"));
                }
            }
            for d in consonants.iter().step_by(5) {
                inputs.insert(format!("र्{c}्{d}ि"));
            }
        }
        // Joiners: ZWJ and ZWNJ around halant.
        for w in [
            "र्\u{200D}य",
            "क्\u{200D}ष",
            "क्\u{200C}ष",
            "र्\u{200C}क",
            "क्\u{200D}",
            "क्\u{200C}",
            "श्\u{200D}र",
            "\u{200D}",
            "\u{200C}",
        ] {
            inputs.insert(w.into());
        }
        inputs.insert(String::new());
        inputs.extend(random_strings(0xD1B5_4A32_D192_ED03, 1000, &chars));
        inputs
    };
    check_frozen("unicode_to_preeti.tsv", generate, |i| {
        convert_to_preeti(&to_preeti, i)
    });
}
