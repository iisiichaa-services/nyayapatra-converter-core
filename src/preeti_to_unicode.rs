use std::sync::LazyLock;

use regex::Regex;

use crate::rules::ProcessedRules;

static SPLITTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\s+|\S+)").unwrap());

fn word_convert(word: &str, rule: &ProcessedRules) -> String {
    let mut converted_word = String::with_capacity(word.len() * 3);
    for c in word.chars() {
        match rule.char_map.get(c.encode_utf8(&mut [0; 4]) as &str) {
            Some(mapped) => converted_word.push_str(mapped),
            None => converted_word.push(c),
        }
    }
    reorder(&converted_word)
}

/// Converts Preeti text to Unicode with `rule`.
///
/// ```
/// use nyayapatra_converter_core::{Direction, ProcessedRules, convert_to_unicode};
///
/// let rules = ProcessedRules::builtin(Direction::PreetiToUnicode);
/// assert_eq!(convert_to_unicode(&rules, "g]kfn"), "नेपाल");
/// ```
pub fn convert_to_unicode(rule: &ProcessedRules, input_string: &str) -> String {
    SPLITTER
        .find_iter(input_string)
        .map(|word| word_convert(word.as_str(), rule))
        .collect()
}

use crate::NUKTA_LETTERS;

const HALANT: char = '्';
const ZWJ: char = '\u{200D}';
const REPH_MARK: char = '{';
const M_MARK: char = 'm';
const NUKTA: char = '\u{93C}';
const IKAR: char = 'ि';

fn is_matra(c: char) -> bool {
    matches!(c, 'ा' | 'ि' | 'ी' | 'ु' | 'ू' | 'ृ' | 'े' | 'ै' | 'ो' | 'ौ')
}

/// Anusvara, chandrabindu, visarga (and the ASCII colon Preeti uses for it).
fn is_mark(c: char) -> bool {
    matches!(c, 'ं' | 'ँ' | 'ः' | ':')
}

fn is_sign(c: char) -> bool {
    is_matra(c) || is_mark(c)
}

/// End of the cluster that starts at `start`: one base and any `halant base` pairs after it
/// (`halant ZWJ` is the eyelash `¥`: one half letter, with or without a base after it).
fn cluster_end(w: &[char], start: usize) -> usize {
    let letter = |k: usize| w.get(k).is_some_and(|&c| c != HALANT);
    let mut j = start + 1;
    while w.get(j) == Some(&HALANT) {
        let k = j + 1 + usize::from(w.get(j + 1) == Some(&ZWJ));
        if k > j + 1 {
            j = k + usize::from(letter(k));
        } else if letter(k) {
            j = k + 1;
        } else {
            break;
        }
    }
    j.min(w.len())
}

/// The output text. Vowel signs and marks are held back until the run of signs ends: within a
/// run, anusvara and chandrabindu come last (after vowel signs typed later), ा with े or ै is
/// ो or ौ, and a vowel letter takes its sign (अ + ा is आ). A colon is the visarga when it sits
/// between Devanagari letters.
struct Out {
    text: Vec<char>,
    signs: Vec<char>,
}

impl Out {
    fn push(&mut self, c: char) {
        if is_sign(c) {
            self.signs.push(c);
            return;
        }
        self.end_signs();
        let n = self.text.len();
        if n >= 2
            && self.text[n - 1] == ':'
            && ('\u{900}'..='\u{963}').contains(&self.text[n - 2])
            && ('\u{905}'..='\u{939}').contains(&c)
        {
            self.text[n - 1] = 'ः';
        }
        self.text.push(c);
    }

    fn end_signs(&mut self) {
        if self.signs.is_empty() {
            return;
        }
        let mut done: Vec<char> = Vec::with_capacity(self.signs.len());
        // The mark that is still travelling to the end of the run.
        let mut mark = None;
        for c in self.signs.drain(..) {
            let merged = match (done.last(), c) {
                // Preeti has no ो/ौ: they are typed as ा + े/ै (or the reverse).
                (Some('ा'), 'े') | (Some('े'), 'ा') => Some('ो'),
                (Some('ा'), 'ै') | (Some('ै'), 'ा') => Some('ौ'),
                _ => None,
            };
            match (c, merged) {
                (_, Some(m)) => *done.last_mut().unwrap() = m,
                ('ं' | 'ँ', _) => done.extend(mark.replace(c)),
                ('ः', _) => {
                    done.extend(mark.take());
                    done.push(c);
                }
                _ => done.push(c),
            }
        }
        done.extend(mark);
        if let (Some(&base), Some(&sign)) = (self.text.last(), done.first()) {
            let vowel = match (base, sign) {
                ('अ', 'ा') => Some('आ'),
                ('अ', 'ो') => Some('ओ'),
                ('अ', 'ौ') => Some('औ'),
                ('ए', 'े') => Some('ऐ'),
                _ => None,
            };
            if let Some(v) = vowel {
                *self.text.last_mut().unwrap() = v;
                done.remove(0);
            }
        }
        self.text.extend(done);
    }
}

/// One orthographic syllable as typed: a letter with its half letters before it, then vowel
/// signs, and any reph written in front. `from` is where the part not yet claimed by a reph key
/// starts.
#[derive(Default)]
struct Syllable {
    text: Vec<char>,
    from: usize,
    /// Where a second reph key stacks when the first one sat on a bare halant.
    stack_at: Option<usize>,
    /// Vowel signs held back: they are written after the letters and the subjoined ra or ya
    /// typed behind them.
    signs: Vec<char>,
    /// A halant waiting to see whether ra or ya follows it.
    halant: bool,
}

impl Syllable {
    /// Whether a letter typed now still belongs to this syllable: it follows a halant, or a
    /// sign right after a halant (which jumps past the letter).
    fn takes_letter(&self) -> bool {
        match self.text[..] {
            [] | [.., HALANT] | [.., HALANT, ZWJ] => true,
            [.., HALANT, sign] => is_sign(sign) && sign != IKAR,
            _ => false,
        }
    }

    /// The reph key `{` at `w[p]`, typed after the cluster and its vowel signs: `र्` goes before
    /// the cluster. `failed` remembers starts that did not work out: the letters after a halant
    /// in the same run are not tried either. With nothing to attach to, the reph stays where it
    /// was typed.
    fn reph(&mut self, w: &[char], p: usize, failed: &mut [(usize, usize); 2]) {
        let t = &self.text[self.from..];
        let last_letter = t.iter().rposition(|&c| !is_sign(c));
        let run = |at: usize| {
            (0..)
                .take_while(|k| w.get(at + 2 * k + 1) == Some(&HALANT))
                .count()
        };
        let first = p - t.len();
        let mut found = None;
        for s in 0..t.len() {
            let at = first + s;
            if at > failed[at % 2].0 && at <= failed[at % 2].1 {
                continue;
            }
            // The base follows the half letters; the rest up to the reph key is signs.
            let mut base = s;
            while t.get(base + 1) == Some(&HALANT) {
                base += 2;
            }
            if base < t.len()
                && (base == s || !is_sign(t[base]))
                && last_letter.is_none_or(|l| l <= base)
            {
                found = Some(s);
                break;
            }
            failed[at % 2] = (at, at + 2 * run(at));
        }
        let at = match found {
            Some(s) => {
                let at = self.from + s;
                self.stack_at = (t[s..] == [HALANT]).then_some(at + 2);
                at
            }
            None => {
                if !(p > failed[p % 2].0 && p <= failed[p % 2].1) {
                    failed[p % 2] = (p, p + 2 * run(p));
                }
                self.stack_at.take().unwrap_or(self.text.len())
            }
        };
        self.text.splice(at..at, ['र', HALANT]);
        self.from = self.text.len();
    }

    /// Writes the syllable in Unicode order: letters as typed, each run of vowel signs after the
    /// subjoined ra or ya behind it, and a sign typed next to a halant after the cluster that
    /// follows.
    fn emit(&mut self, out: &mut Out) {
        let t = std::mem::take(&mut self.text);
        let mut i = 0;
        let mut last = None;
        while i < t.len() {
            let next = i + 1 + usize::from(t.get(i + 1) == Some(&HALANT));
            let moves = is_sign(t[i])
                && t[i] != IKAR
                && t.get(next).is_some_and(|&c| c != HALANT)
                && (next > i + 1 || last == Some(HALANT));
            let end = if moves { cluster_end(&t, next) } else { i + 1 };
            for &c in t[i + 1..end].iter().chain([&t[i]]) {
                self.feed(Some(c), out);
            }
            last = Some(t[i]);
            i = end;
        }
        self.feed(None, out);
        (self.from, self.stack_at) = (0, None);
    }

    /// Takes the next character of the syllable in typed order, or `None` at its end.
    fn feed(&mut self, c: Option<char>, out: &mut Out) {
        let subjoined = self.halant && matches!(c, Some('र' | 'य')) && !self.signs.is_empty();
        if std::mem::take(&mut self.halant) {
            if !subjoined {
                self.flush(out);
            }
            out.push(HALANT);
        }
        match c {
            Some(c) if is_sign(c) && c != IKAR => self.signs.push(c),
            Some(HALANT) => self.halant = true,
            Some(c) => {
                if !subjoined {
                    self.flush(out);
                }
                out.push(c);
            }
            None => self.flush(out),
        }
    }

    fn flush(&mut self, out: &mut Out) {
        self.signs.drain(..).for_each(|s| out.push(s));
    }
}

/// Puts the characters of a char-mapped Preeti word into logical Unicode order. The char map
/// leaves the reph key `{` and the modifier `m` unmapped. Typing slips, `m`, the nukta, the ikar
/// and the ट्ट key are settled first (`m` may change a letter typed several syllables back); then
/// one scan collects a syllable at a time and writes it out when the next one starts.
fn reorder(word: &str) -> String {
    let mut w: Vec<char> = word.chars().collect();
    compose(&mut w);
    apply_m(&mut w);
    fold_letters(&mut w);
    move_ikar(&mut w);
    tta(&mut w);
    let mut out = Out {
        text: Vec::with_capacity(w.len() + 4),
        signs: Vec::new(),
    };
    let mut syl = Syllable::default();
    let mut failed = [(0, 0); 2];
    let mut i = 0;
    while i < w.len() {
        let c = w[i];
        i += 1;
        if c == REPH_MARK {
            syl.reph(&w, i - 1, &mut failed);
            // Nobody types a reph, a subjoined ra or ya and another reph; this keeps the
            // previous output for it (the second reph before the last letter, the subjoined
            // one after everything).
            while let [HALANT, sub @ ('र' | 'य'), REPH_MARK, ..] = w[i..] {
                let at = syl.text.len().saturating_sub(1);
                syl.text.splice(at..at, ['र', HALANT]);
                syl.text.extend([HALANT, sub]);
                syl.from = syl.text.len();
                i += 3;
            }
            continue;
        }
        if !is_sign(c) && c != HALANT && !syl.takes_letter() {
            syl.emit(&mut out);
        }
        syl.text.push(c);
    }
    syl.emit(&mut out);
    out.end_signs();
    // Split क़ back into क + nukta: U+0958..U+095F are not used in normalized text.
    let mut s = String::with_capacity(out.text.len() * 3);
    for c in out.text {
        match NUKTA_LETTERS.iter().find(|n| n.1 == c) {
            Some(&(base, _)) => s.extend([base, NUKTA]),
            None => s.push(c),
        }
    }
    s
}

/// The nukta key `Þ` is typed after its letter (and after a half letter's halant). Folding the
/// pair into the precomposed letter lets the rules below treat it as one base, so the ikar and
/// reph go around it (`lsÞ` is `क़ि`). Preeti has no ई key either: ई is typed as इ followed by the
/// reph key, whose hook completes the letter.
/// shortcut: letters with no precomposed form keep a loose nukta; fold them too if they show up.
fn fold_letters(w: &mut Vec<char>) {
    if !w.contains(&NUKTA) && !w.contains(&REPH_MARK) {
        return;
    }
    let mut out: Vec<char> = Vec::with_capacity(w.len());
    for &c in w.iter() {
        let n = out.len();
        let at = if n >= 2 && out[n - 1] == HALANT {
            n - 2
        } else {
            n.wrapping_sub(1)
        };
        match (
            c,
            out.get(at)
                .and_then(|&b| NUKTA_LETTERS.iter().find(|l| l.0 == b)),
        ) {
            (NUKTA, Some(&(_, composed))) => out[at] = composed,
            (REPH_MARK, _) if out.last() == Some(&'इ') => out[n - 1] = 'ई',
            _ => out.push(c),
        }
    }
    *w = out;
}

/// Preeti types some letters in pieces and slips are common: a half letter followed by ा is
/// the full letter, and repeated ं ँ ु ू े ै collapse.
fn compose(w: &mut Vec<char>) {
    let mut out: Vec<char> = Vec::with_capacity(w.len());
    for &c in w.iter() {
        match (out.last().copied(), c) {
            // A half letter followed by ा is the full letter (Preeti types e.g. ण as `0f`).
            (Some(HALANT), 'ा') => {
                out.pop();
            }
            (Some(ZWJ), 'ा') if out.len() >= 2 && out[out.len() - 2] == HALANT => {
                out.truncate(out.len() - 2);
            }
            // Repeated ं ँ ु ू े ै are typing slips.
            (Some(p), c) if p == c && matches!(c, 'ं' | 'ँ' | 'ु' | 'ू' | 'े' | 'ै') => {
            }
            _ => out.push(c),
        }
    }
    *w = out;
}

/// The ikar (ि) is typed before the letter or conjunct it belongs to and written after it.
fn move_ikar(w: &mut Vec<char>) {
    let mut out = Vec::with_capacity(w.len());
    let mut i = 0;
    while i < w.len() {
        if w[i] == IKAR && w.get(i + 1).is_some_and(|&c| c != HALANT) {
            let end = cluster_end(w, i + 1);
            out.extend_from_slice(&w[i + 1..end]);
            out.push(IKAR);
            i = end;
        } else {
            out.push(w[i]);
            i += 1;
        }
    }
    *w = out;
}

/// Preeti types ट्ट as ट followed by ृ (its own key for it is a different glyph).
fn tta(w: &mut Vec<char>) {
    let mut out: Vec<char> = Vec::with_capacity(w.len());
    for &c in w.iter() {
        if c == 'ृ' && out.last() == Some(&'ट') {
            out.extend(['्', 'ट']);
        } else {
            out.push(c);
        }
    }
    *w = out;
}

/// Index of the letter the modifier `m` changes, looking only at `seg`: the letter right before
/// it if there is one, else the nearest प, भ, उ or त्र, else the nearest त्त.
/// (त्र and त्त are found by their first त.)
fn m_target(seg: &[char]) -> Option<usize> {
    let triple = |k: usize, last: char| {
        k >= 2 && seg[k] == last && seg[k - 1] == HALANT && seg[k - 2] == 'त'
    };
    let single = |k: usize| matches!(seg[k], 'प' | 'भ' | 'उ');
    let n = seg.len();
    if n >= 1 && single(n - 1) {
        return Some(n - 1);
    }
    if n >= 3 && (triple(n - 1, 'र') || triple(n - 1, 'त')) {
        return Some(n - 3);
    }
    (0..n)
        .rev()
        .find_map(|k| (single(k) || triple(k, 'र')).then(|| if single(k) { k } else { k - 2 }))
        .or_else(|| (0..n).rev().find(|&k| triple(k, 'त')).map(|k| k - 2))
}

/// The modifier `m` is typed after the letter it changes: प+m is फ, भ+m is झ, उ+m is ऊ, त्र+m
/// is क्र and त्त+m is क्त. An `m` with nothing to change goes to the start of its segment, the
/// text since the previous `m` (or the word start).
fn apply_m(word: &mut Vec<char>) {
    if !word.contains(&M_MARK) {
        return;
    }
    let mut processed: Vec<char> = Vec::with_capacity(word.len());
    let mut seg_start = 0;
    for &character in word.iter() {
        if character != M_MARK {
            processed.push(character);
        } else if let Some(absolute_index) =
            m_target(&processed[seg_start..]).map(|relative_index| relative_index + seg_start)
        {
            processed[absolute_index] = match processed[absolute_index] {
                'प' => 'फ',
                'भ' => 'झ',
                'उ' => 'ऊ',
                _ => 'क',
            };
            seg_start = processed.len();
        } else {
            processed.insert(seg_start, M_MARK);
            seg_start = processed.len();
        }
    }
    *word = processed;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction;

    fn convert(preeti: &str) -> String {
        convert_to_unicode(&ProcessedRules::builtin(Direction::PreetiToUnicode), preeti)
    }

    #[test]
    fn ikar_moves_after_consonant_or_conjunct() {
        assert_eq!(convert("lk"), "पि");
        assert_eq!(convert("ls\\t"), "क्ति");
        assert_eq!(convert("ljwfg"), "विधान");
    }

    #[test]
    fn garbage_in_matches_previous_output_for_ikar_before_halant() {
        assert_eq!(convert("/l\\"), "रि्");
    }

    #[test]
    fn reph_moves_before_cluster_and_its_signs() {
        assert_eq!(convert("s{"), "र्क");
        assert_eq!(convert("sf{"), "र्का");
        assert_eq!(convert("s\\t{"), "र्क्त");
        assert_eq!(convert("lkm{"), "र्फि");
        assert_eq!(convert("ub{5'"), "गर्दछु");
    }

    #[test]
    fn garbage_in_matches_previous_output_for_repeated_reph() {
        assert_eq!(convert("{"), "र्");
        assert_eq!(convert("s{{"), "र्कर्");
        assert_eq!(convert("k{|{"), "र्र्प्र");
    }

    #[test]
    fn m_modifier_combines_into_one_letter() {
        assert_eq!(convert("km"), "फ");
        assert_eq!(convert("Km"), "फ्");
        assert_eq!(convert("em"), "झ");
        assert_eq!(convert("pm"), "ऊ");
        assert_eq!(convert("qm"), "क्र");
        assert_eq!(convert("Qm"), "क्त");
        assert_eq!(convert("k@}çm"), "फ२ैॐ");
    }

    #[test]
    fn garbage_in_matches_previous_output_for_m_with_nothing_to_change() {
        assert_eq!(convert("sm"), "mक");
        assert_eq!(convert("smm"), "mकm");
    }

    #[test]
    fn half_letter_followed_by_aa_is_the_full_letter() {
        assert_eq!(convert("0f"), "ण");
        assert_eq!(convert("Tf"), "त");
    }

    #[test]
    fn aa_with_e_or_ai_makes_o_or_au() {
        assert_eq!(convert("sf]"), "को");
        assert_eq!(convert("s}f"), "कौ");
    }

    #[test]
    fn vowel_letters_are_composed_from_parts() {
        assert_eq!(convert("cf"), "आ");
        assert_eq!(convert("cf]"), "ओ");
        assert_eq!(convert("cf}"), "औ");
        assert_eq!(convert("P]"), "ऐ");
    }

    #[test]
    fn repeated_signs_collapse_garbage_in_matches_previous_output() {
        assert_eq!(convert("s''"), "कु");
        assert_eq!(convert("s]]"), "के");
        assert_eq!(convert("s++"), "कं");
        assert_eq!(convert("sLL"), "कीी");
    }

    #[test]
    fn anusvara_and_chandrabindu_come_after_vowel_signs() {
        assert_eq!(convert("s+]"), "कें");
        assert_eq!(convert("sf+]"), "कों");
        assert_eq!(convert("sF'"), "कुँ");
        assert_eq!(convert(";+ljwfg"), "संविधान");
    }

    #[test]
    fn subjoined_ra_and_ya_come_before_vowel_signs() {
        assert_eq!(convert("kf|"), "प्रा");
        assert_eq!(convert("k]Ø"), "प्ये");
    }

    #[test]
    fn vowel_sign_next_to_a_halant_moves_past_the_following_letter() {
        assert_eq!(convert("s\\]t"), "क्ते");
        assert_eq!(convert("s]\\t"), "क्ते");
    }

    #[test]
    fn colon_is_a_visarga_between_devanagari_letters() {
        assert_eq!(convert("sMs"), "कःक");
        assert_eq!(convert("sM"), "क:");
        assert_eq!(convert("!M!"), "१:१");
    }

    #[test]
    fn ta_with_ri_is_double_ta() {
        assert_eq!(convert("6["), "ट्ट");
    }

    #[test]
    fn words_and_whitespace_are_kept() {
        assert_eq!(convert(" g]kfn  s\t;\n"), " नेपाल  क\tस\n");
    }

    #[test]
    fn reph_key_never_leaks_into_the_output() {
        for input in ["{|{", "{Ø{", "{\\{", "S{|{"] {
            assert!(!convert(input).contains('{'), "{input}");
        }
        // Seeded xorshift64 over keys that matter to the reorderings.
        let alphabet: Vec<char> = "{|Ø\\Sksl]f+M\"'m/".chars().collect();
        let mut x = 0x9E37_79B9_7F4A_7C15_u64;
        for _ in 0..5000 {
            let input: String = (0..1 + x % 12)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    alphabet[(x % alphabet.len() as u64) as usize]
                })
                .collect();
            assert!(!convert(&input).contains('{'), "{input}");
        }
    }

    #[test]
    fn long_inputs_convert_in_linear_time() {
        let rules = ProcessedRules::builtin(Direction::PreetiToUnicode);
        let start = std::time::Instant::now();
        for unit in ["lk", "\\]s", "S", "sm", "s{", "f|", "Sxy{"] {
            convert_to_unicode(&rules, &unit.repeat(200_000));
        }
        assert!(start.elapsed().as_secs_f32() < 5.0, "{:?}", start.elapsed());
    }
}
