// The Unicode to Preeti conversion logic in this file is derived from UnicodeToPreeti
// (https://github.com/globalpolicy/UnicodeToPreeti), used under the MIT license:
//
// MIT License
//
// Copyright (c) 2017 Global Policy
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

use std::collections::HashMap;

use crate::rules::ProcessedRules;

/// Halves Preeti writes as the letter plus a visible halant (`ट\`), with their placeholder
/// (private use). They are written back before the composite `replacements` (ª\s is ङ्क, b\w ध्...).
const HALANT_HALVES: [(char, char); 11] = [
    ('ङ', '\u{E002}'),
    ('घ', '\u{E003}'),
    ('छ', '\u{E004}'),
    ('झ', '\u{E005}'),
    ('ञ', '\u{E006}'),
    ('ट', '\u{E007}'),
    ('ठ', '\u{E008}'),
    ('ड', '\u{E009}'),
    ('ढ', '\u{E00A}'),
    ('द', '\u{E00B}'),
    ('य', '\u{E00C}'),
];

/// Half ण and फ are one glyph each, written after the composite `replacements` (0f\ is ण्, km\ फ्).
const HALF_GLYPHS: [(char, char, &str); 2] = [('ण', '\u{E000}', "0"), ('फ', '\u{E001}', "ˆ")];

fn is_placeholder(c: char) -> bool {
    ('\u{E000}'..='\u{E00C}').contains(&c)
}

fn normalize(map: &HashMap<String, String>, input: &str, placeholders: bool) -> String {
    const VALID_ASCII_UPPERCASE_CHANGE: [&str; 17] = [
        "w", "e", "r", "t", "y", "u", "x", "a", "s", "d", "g", "h", "j", "k", "z", "v", "n",
    ];

    let ta_tha_da = ['ट', 'ठ', 'ड'];

    let mut normalized = String::new();
    let total_unicode_characters = input.chars().count();
    let mut character_index = 0;

    let characters = input.chars().collect::<Vec<char>>();

    while character_index < total_unicode_characters {
        let previous_character = if character_index > 0 {
            characters.get(character_index - 1).copied()
        } else {
            None
        };
        let current_character = characters.get(character_index).copied();
        let next_character = characters.get(character_index + 1).copied();
        let next_next_character = characters.get(character_index + 2).copied();

        if let Some(current_character) = current_character {
            if current_character == ':' {
                // handle the special case for colon
                // not to be converted to स in preeti
                // if added in json mapping then adha  स will also be converted to :
                // i guess special characters should also be handled like this instead of json mapping
                normalized.push('M');
                character_index += 1;
                continue;
            }
            if current_character != 'र'
                && let (Some('्'), Some(n2)) = (next_character, next_next_character)
                && ![' ', '।', ',', '\u{200C}'].contains(&n2)
                && n2 != 'र'
            {
                // Half ण/फ (0f\, km\) and the halant forms (ट\) are two Preeti glyphs: a placeholder
                // keeps them in the half-letter run so the ikar goes before it. Only before a letter:
                // the reph must not jump a newline, dash, digit or ZWNJ (वार्ड्\nनं).
                if placeholders
                    && (('क'..='ह').contains(&n2) || ('\u{958}'..='\u{95F}').contains(&n2))
                    && let Some(half) = HALF_GLYPHS
                        .iter()
                        .map(|h| (h.0, h.1))
                        .chain(HALANT_HALVES)
                        .find(|h| h.0 == current_character)
                {
                    normalized.push(half.1);
                    character_index += 2;
                    continue;
                }
                let map_character = map.get(&current_character.to_string());
                if let Some(map_character) = map_character
                    && VALID_ASCII_UPPERCASE_CHANGE.contains(&map_character.as_str())
                {
                    normalized.push(
                        map_character
                            .chars()
                            .next()
                            .unwrap_or(' ')
                            .to_ascii_uppercase(),
                    );
                    character_index += 2;
                    continue;
                }

                if current_character == 'स' {
                    normalized.push(':');
                    character_index += 2;
                    continue;
                }

                if current_character == 'ष' {
                    normalized.push('i');
                    character_index += 2;
                    continue;
                }
            }
        }
        if let Some(previous_character) = previous_character
            && previous_character != 'र'
            && current_character.unwrap() == '्'
            && next_character == Some('र')
        {
            if !ta_tha_da.contains(&previous_character) {
                normalized.push('|');
                character_index += 2;
                continue;
            } else {
                normalized.push('«');
                character_index += 2;
                continue;
            }
        }
        normalized.push(current_character.unwrap());
        character_index += 1;
    }
    normalized = normalized.replace("त|", "q");
    normalized
}

/// A letter + nukta is folded into its precomposed letter (`क़`), which the rules write as the
/// letter + `Þ` and the cluster scans treat as one consonant (`क़ि` is `lsÞ`).
/// shortcut: a nukta on a letter with no precomposed form is dropped; fold those too if needed.
/// The eyelash RA has its own glyph, `¥`, whether written र + ् + ZWJ (`गर्‍यो`), र + ़ + ् or the
/// precomposed ऱ + ्: folded to `¥` here, so it is neither a reph nor a nukta.
fn fold_nukta(input: &str) -> std::borrow::Cow<'_, str> {
    if !input.contains(|c| {
        matches!(
            c,
            '\u{93C}' | '\u{931}' | '\u{200D}' | '\u{958}'..='\u{95F}'
        )
    }) {
        return input.into();
    }
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        match &chars[i..] {
            ['र', '्', '\u{200D}', ..] | ['र', '\u{93C}', '्', ..] => {
                out.push('¥');
                i += 3;
            }
            ['ऱ', '्', ..] => {
                out.push('¥');
                i += 2;
            }
            [c, '\u{93C}', ..] if crate::NUKTA_LETTERS.iter().any(|n| n.0 == *c) => {
                out.extend(crate::NUKTA_LETTERS.iter().find(|n| n.0 == *c).map(|n| n.1));
                i += 2;
            }
            ['\u{93C}', ..] => i += 1,
            [c, ..] => {
                out.push(*c);
                i += 1;
            }
            [] => break,
        }
    }
    out.into()
}

/// `s.replace(from, to)` except before a ZWNJ: the half letter then keeps its visible halant.
fn replace_unless_zwnj(s: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last = 0;
    for (i, _) in s.match_indices(from) {
        if i >= last && !s[i + from.len()..].starts_with('\u{200C}') {
            out.push_str(&s[last..i]);
            out.push_str(to);
            last = i + from.len();
        }
    }
    out.push_str(&s[last..]);
    out
}

/// The Preeti for one Unicode character, or the character itself when the map has none.
fn mapped(map: &HashMap<String, String>, c: char) -> String {
    map.get(c.encode_utf8(&mut [0; 4]) as &str)
        .cloned()
        .unwrap_or_else(|| c.to_string())
}

/// Converts Unicode text to Preeti with `rules`.
///
/// ```
/// use nyayapatra_converter_core::{Direction, ProcessedRules, convert_to_preeti};
///
/// let rules = ProcessedRules::builtin(Direction::UnicodeToPreeti);
/// assert_eq!(convert_to_preeti(&rules, "नेपाल"), "g]kfn");
/// ```
pub fn convert_to_preeti(rules: &ProcessedRules, input: &str) -> String {
    let map = &*rules.char_map;
    // The placeholders are only safe when the input has none of its own (it is passed through).
    let placeholders = !input.contains(is_placeholder);
    let normalized_input = normalize(map, &fold_nukta(input), placeholders);
    let characters = normalized_input.chars().collect::<Vec<char>>();
    let mut converted = String::new();
    let mut index = 0;
    let total_characters = characters.len();
    let mut character_list = vec![
        'W', 'E', 'R', 'T', 'Y', 'U', 'X', 'A', 'S', 'D', 'G', 'H', 'J', 'K', ':', 'Z', 'V', 'N',
    ];
    if placeholders {
        character_list.extend(HALF_GLYPHS.map(|h| h.1));
        character_list.extend(HALANT_HALVES.map(|h| h.1));
    }
    let special_characters = ['ा', 'ो', 'ौ', 'े', 'ै', 'ी'];

    let replacements = [
        ("Si", "I"),     // Si in preeti is aadha ka aadha ष, so replace with I which is aadha क्ष
        ("H`", "1"),     //H` is the product of composite nature of unicode ज्ञ
        (r"b\w", "4"),   // b\w means in preeti द halanta ध, so replace the composite
        ("z|", ">"),     //composite for श्र
        ("/'", "?"),     // composite for रु
        ("/\"", "¿"),    //composite for रू
        ("Tt", "Q"),     //  composite for त्त
        (r"b\lj", "lå"), // composite for द्वि
        (r"b\lw", "l4"), // composite for द्धि
        (r"b\o", "B"),   // composite for द्य
        (r"b\j", "å"),   // composite for द्व
        (r"0f\", "0"),   // composite for ण् to get the aadha ण in say गण्डक (not before ZWNJ)
        (r"`\", "~"),    // composite for aadha ञ्
        (r"b\d", "ß"),   // composite for द्म
        (r"8\9", "°"),   // composite for ङ्ढ
        (r"ª\s", "Í"),
        (r";\", ":"),     // not before ZWNJ
        (r"/\0f", "0f{"), // composite for र्ण
        (r"b\b", "2"),
        (r"km\", "ˆ"), // aadha fa (not before ZWNJ)
    ];

    let mut half_run_end = 0;
    while index < total_characters {
        let current_character = characters[index];
        let next_character = characters.get(index + 1).copied();
        let next_next_character = characters.get(index + 2).copied();

        // ikar (ि) is typed before its consonant in Preeti
        if next_character == Some('ि') {
            converted.push('l');
            converted.push_str(&mapped(map, current_character));
            index += 2;
            continue;
        }
        // half letters + consonant (+ pa/ta-style mark | or «) + ikar: ikar before the whole cluster
        // The run end is kept while index is inside it, so a long run is scanned once.
        if index >= half_run_end {
            half_run_end = index
                + characters[index..]
                    .iter()
                    .take_while(|c| character_list.contains(c) || **c == 'i')
                    .count();
        }
        let halves = half_run_end - index;
        let at = index + halves;
        let mark = usize::from(matches!(characters.get(at + 1), Some('|' | '«')));
        if characters.get(at + 1 + mark) == Some(&'ि') {
            converted.push('l');
            for c in &characters[index..at + 1 + mark] {
                converted.push_str(&mapped(map, *c));
            }
            index = at + 2 + mark;
            continue;
        }
        if next_next_character == Some('ि') {
            if character_list.contains(&current_character)
                && let Some(next_character) = next_character
            {
                converted.push('l');
                converted.push(current_character);
                converted.push_str(&mapped(map, next_character));
                index += 3;
                continue;
            }
            if current_character == 'i'
                && let Some(next_character) = next_character
            {
                converted.push('l');
                converted.push(current_character);
                converted.push_str(&mapped(map, next_character));
                index += 3;
                continue;
            }
        }

        // reph: र् goes after its whole cluster (half letters, consonant, matra) as {
        if next_character == Some('्')
            && current_character == 'र'
            && let Some(next_next_character) = next_next_character
            && ![' ', '।', ',', '\u{200C}'].contains(&next_next_character)
        {
            // Half letters before the consonant: a Preeti half form, or a consonant + halant.
            let mut cluster = String::new();
            let mut at = index + 2;
            while let Some(&c) = characters.get(at) {
                if character_list.contains(&c) || c == 'i' {
                    cluster.push(c);
                    at += 1;
                } else if characters.get(at + 1) == Some(&'्')
                    // Only a half letter joined to a following letter: a word-final halant
                    // (पार्क् गर्नु) must not pull the reph past the space after it.
                    && characters.get(at + 2).is_some_and(|n| {
                        ('क'..='ह').contains(n) || character_list.contains(n) || *n == 'i'
                    })
                {
                    cluster.push_str(&mapped(map, c));
                    cluster.push_str(&mapped(map, '्'));
                    at += 2;
                } else {
                    break;
                }
            }
            let Some(&consonant) = characters.get(at) else {
                // Nothing full after the half letters: keep them, reph last.
                converted.push_str(&cluster);
                converted.push('{');
                index = at;
                continue;
            };
            // The rakar mark belongs to the consonant: reph and ikar go around both.
            let mut consonant = mapped(map, consonant);
            if let Some(&mark @ ('|' | '«')) = characters.get(at + 1) {
                consonant.push(mark);
                at += 1;
            }
            match characters.get(at + 1).copied() {
                Some(matra) if special_characters.contains(&matra) => {
                    converted.push_str(&cluster);
                    converted.push_str(&consonant);
                    converted.push_str(&mapped(map, matra));
                    converted.push('{');
                    index = at + 2;
                }
                Some('ि') => {
                    converted.push_str(&mapped(map, 'ि'));
                    converted.push_str(&cluster);
                    converted.push_str(&consonant);
                    converted.push('{');
                    index = at + 2;
                }
                _ => {
                    converted.push_str(&cluster);
                    converted.push_str(&consonant);
                    converted.push('{');
                    index = at + 1;
                }
            }
            continue;
        }

        converted.push_str(&mapped(map, current_character));
        index += 1;
    }

    if placeholders {
        let halant = mapped(map, '्');
        for (half, placeholder) in HALANT_HALVES {
            converted = converted.replace(placeholder, &(mapped(map, half) + &halant));
        }
    }
    for (from, to) in replacements {
        converted = if [r"0f\", r";\", r"km\"].contains(&from) {
            replace_unless_zwnj(&converted, from, to)
        } else {
            converted.replace(from, to)
        };
    }
    if placeholders {
        for (_, placeholder, glyph) in HALF_GLYPHS {
            converted = converted.replace(placeholder, glyph);
        }
    }

    converted
}
