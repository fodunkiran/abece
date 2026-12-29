//! Case mapping with the Turkish rules for the dotted and dotless i.
//!
//! Rust's `str::to_lowercase` is language-blind: it turns `I` into `i` and
//! `İ` into two characters, `i` + U+0307. Turkish has four letters where
//! English has two: `I` is the capital of `ı`, and `İ` of `i`. Every
//! function here maps them that way and leaves the rest of Unicode to the
//! default mapping.

use alloc::borrow::Cow;
use alloc::string::String;
use core::char::ToLowercase;
use core::cmp::Ordering;

use crate::fold::{
    COMBINING_DOT_ABOVE, FoldOptions, State, fold_char, fold_cow, fold_with_map, is_unchanged,
    recomposed,
};
use crate::letters::{lowercase_char, turkish_lower, turkish_upper};
use crate::nfc::{NfcChars, is_only_below_marks, nfc, split_common_prefix};
use crate::offset_map::OffsetMap;
use crate::token::is_apostrophe;
use unicode_normalization::char::is_combining_mark;

/// The Turkish lower case: NFC, then `I` to `ı`, `İ` to `i`, every other
/// character by the Unicode default mapping, and a combining dot above
/// (U+0307) dropped after a plain `i`, where a language-blind lower case
/// leaves it.
///
/// ```
/// use abece::lowercase;
///
/// assert_eq!(lowercase("IŞIK İSTANBUL"), "ışık istanbul");
/// assert_eq!(lowercase("ASLİYE HUKUK MAHKEMESİ"), "asliye hukuk mahkemesi");
/// // Decomposed letters compose first: I + U+0307 is İ, s + U+0327 is ş.
/// assert_eq!(lowercase("I\u{307}STANBUL"), "istanbul");
/// assert_eq!(lowercase("S\u{327}IK"), "şık");
/// // The dot a language-blind lower case leaves after i goes; one after ı stays.
/// assert_eq!(lowercase("i\u{307}stinaf"), "istinaf");
/// assert_eq!(lowercase("ı\u{307}"), "ı\u{307}");
/// ```
///
/// Text that is lower case already is borrowed, not copied:
///
/// ```
/// use std::borrow::Cow;
///
/// assert!(matches!(abece::lowercase("ışık"), Cow::Borrowed(_)));
/// assert!(matches!(abece::lowercase("Işık"), Cow::Owned(_)));
/// ```
#[must_use]
pub fn lowercase(text: &str) -> Cow<'_, str> {
    fold_cow(text, &FoldOptions::LOWERCASE)
}

/// [`lowercase`] with an [`OffsetMap`] from the lowered text back to `text`.
///
/// `text` is not normalized: the map points into it as given, so a caller
/// that wants NFC matching normalizes first ([`nfc`]) and keeps the NFC text
/// as the original. For NFC text the lowered result equals [`lowercase`]'s.
///
/// ```
/// use abece::lowercase_with_map;
///
/// let original = "ESAS NO: 2026/12 İSTANBUL";
/// let (lower, map) = lowercase_with_map(original);
/// assert_eq!(lower, "esas no: 2026/12 istanbul");
/// let start = lower.find("istanbul").unwrap();
/// assert_eq!(map.original_slice(original, start, start + "istanbul".len()), "İSTANBUL");
/// ```
#[must_use]
pub fn lowercase_with_map(text: &str) -> (String, OffsetMap) {
    fold_with_map(text, &FoldOptions::LOWERCASE)
}

/// The Turkish upper case: NFC, then `i` to `İ`, `ı` to `I`, every other
/// character by the Unicode default mapping. An `i` followed by a combining
/// dot above (the language-blind lower case of `İ`) is one `İ`, and the
/// ligatures `ﬁ` and `ﬃ`, which stand for a dotted `i`, end in `İ` too.
///
/// ```
/// use abece::uppercase;
///
/// assert_eq!(uppercase("ışık istanbul"), "IŞIK İSTANBUL");
/// assert_eq!(uppercase("i\u{307}stinaf"), "İSTİNAF");
/// assert_eq!(uppercase("straße"), "STRASSE");
/// assert_eq!(uppercase("ﬁyat"), "FİYAT");
/// ```
///
/// Text that is upper case already is borrowed, not copied:
///
/// ```
/// use std::borrow::Cow;
///
/// assert!(matches!(abece::uppercase("IŞIK"), Cow::Borrowed(_)));
/// ```
#[must_use]
pub fn uppercase(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return ascii_uppercase(text);
    }
    let text = nfc(text);
    match uppercase_if_changed(&text) {
        Some(upper) => Cow::Owned(upper),
        None => text,
    }
}

/// The upper case of NFC `text`, or `None` when nothing would change.
fn uppercase_if_changed(text: &str) -> Option<String> {
    let (first, _) = text
        .char_indices()
        .find(|&(_, ch)| !is_upper_unchanged(ch))?;
    let (unchanged, rest) = text.split_at_checked(first)?;
    let mut out = String::with_capacity(text.len());
    out.push_str(unchanged);
    let mut expanded = false;
    let mut after_small_i = false;
    for (byte, ch) in rest.char_indices() {
        // `i` + U+0307 is a decomposed `İ`; one capital takes both.
        if after_small_i && ch == COMBINING_DOT_ABOVE {
            after_small_i = false;
            continue;
        }
        after_small_i = ch == 'i';
        expanded |= push_uppercase(ch, rest, byte, &mut out);
    }
    Some(recomposed(out, expanded))
}

/// Appends the upper case of `ch`, which stands at `byte` in `text`; `true`
/// when that is more than one character.
fn push_uppercase(ch: char, text: &str, byte: usize, out: &mut String) -> bool {
    match turkish_upper(ch) {
        Some(upper) => {
            out.push(upper);
            false
        }
        None => push_other_uppercase(ch, text, byte, out),
    }
}

/// [`push_uppercase`] for a character that is not of Turkish text. The
/// ligatures with an `i` keep its dot: the Unicode upper case of `ﬁ` is `FI`,
/// which Turkish reads with a dotless `I`. Before a combining mark they take
/// that plain `I` all the same, for the mark to compose with as the caller
/// recomposes: a dot above makes it `İ`, an acute `Í`.
#[inline(never)]
fn push_other_uppercase(ch: char, text: &str, byte: usize, out: &mut String) -> bool {
    let is_before_mark = || {
        let after = text.get(byte.saturating_add(ch.len_utf8())..);
        after.is_some_and(|after| after.starts_with(is_combining_mark))
    };
    match ch {
        'ﬁ' if !is_before_mark() => out.push_str("Fİ"),
        'ﬃ' if !is_before_mark() => out.push_str("FFİ"),
        _ => {
            let upper = ch.to_uppercase();
            let is_one = upper.len() == 1;
            out.extend(upper);
            return !is_one;
        }
    }
    true
}

/// Whether the Turkish upper case of `ch` is `ch`.
fn is_upper_unchanged(ch: char) -> bool {
    if ch.is_ascii() {
        return !ch.is_ascii_lowercase();
    }
    // Every character with the Uppercase property is its own upper case
    // (`nfc::tests` checks all of them).
    if ch.is_uppercase() {
        return true;
    }
    let mut upper = ch.to_uppercase();
    upper.next() == Some(ch) && upper.next().is_none()
}

/// The upper case of ASCII `text`: borrowed when it has no lower-case
/// letter, and otherwise with `i` raised to the two-byte `İ`.
fn ascii_uppercase(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    let Some(first_lower) = bytes.iter().position(u8::is_ascii_lowercase) else {
        return Cow::Borrowed(text);
    };
    let rest = bytes.get(first_lower..).unwrap_or(&[]);
    if !rest.contains(&b'i') {
        return Cow::Owned(text.to_ascii_uppercase());
    }
    // Each `i` grows by a byte. What lies between two of them is copied whole,
    // and all of it raised in one pass, which leaves an `İ` as it is.
    let small_is = rest.iter().filter(|&&b| b == b'i').count();
    let mut out = String::with_capacity(text.len().saturating_add(small_is));
    let mut parts = text.split('i');
    out.push_str(parts.next().unwrap_or(""));
    for part in parts {
        out.push('İ');
        out.push_str(part);
    }
    out.make_ascii_uppercase();
    Cow::Owned(out)
}

/// The Turkish title case: the first letter of every word in upper case,
/// the rest in lower case. A word is a run of non-whitespace; its first
/// letter is its first alphabetic character, so punctuation before it
/// ("(istanbul)") and digits ("3b") are skipped over. An apostrophe after a
/// number starts the number's suffix, which stays in lower case ("2026'da",
/// "5'inci").
///
/// ```
/// use abece::titlecase;
///
/// assert_eq!(titlecase("ışık istanbul"), "Işık İstanbul");
/// assert_eq!(titlecase("ASLİYE HUKUK MAHKEMESİ"), "Asliye Hukuk Mahkemesi");
/// assert_eq!(titlecase("istanbul'da (ılık) bir gün"), "İstanbul'da (Ilık) Bir Gün");
/// assert_eq!(titlecase("5'İNCİ MADDE 2026'DA"), "5'inci Madde 2026'da");
/// ```
///
/// Two things hold more capitals than one. The parts of a dotted
/// abbreviation have one each: a letter after a full stop is raised after an
/// initial ("T.C.", "A.Yılmaz") and where the word goes on as an
/// abbreviation to its end ("Ltd.Şti."), but not in a suffix ("No.lu") or
/// anything else ("mevzuat.gov.tr"). And two or more of the capitals `I`,
/// `V` and `X` with no other letter beside them are a Roman numeral, a
/// number like any other:
///
/// ```
/// use abece::titlecase;
///
/// assert_eq!(titlecase("T.C. ZİRAAT BANKASI A.Ş."), "T.C. Ziraat Bankası A.Ş.");
/// assert_eq!(titlecase("DENİZ GIDA LTD.ŞTİ."), "Deniz Gıda Ltd.Şti.");
/// assert_eq!(titlecase("II. DÜNYA SAVAŞI"), "II. Dünya Savaşı");
/// assert_eq!(titlecase("XX'NCİ YÜZYIL"), "XX'nci Yüzyıl");
/// ```
///
/// An abbreviation without full stops cannot be told from a word in a text
/// that is all capitals, and is lowered like one: "TBMM" to "Tbmm".
#[must_use]
pub fn titlecase(text: &str) -> Cow<'_, str> {
    let text = nfc(text);
    let options = &FoldOptions::LOWERCASE;
    let mut out: Option<String> = None;
    let mut state = State::default();
    let mut word_start = true;
    // Where the last capital that starts a word stands, and where the last
    // Roman numeral ends.
    let mut capital = 0;
    let mut numeral_end = 0;
    let mut expanded = false;
    for (byte, ch) in text.char_indices() {
        let kept = state.admit(ch, options);
        if ch.is_whitespace() {
            word_start = true;
            if let Some(out) = out.as_mut() {
                out.push(ch);
            }
            continue;
        }
        // Most of a text: a letter inside a word, with nothing to decide.
        if !word_start && ch.is_ascii_alphabetic() && !is_roman_digit(ch) {
            if let Some(out) = out.as_mut() {
                out.push(ch.to_ascii_lowercase());
                continue;
            }
            if ch.is_ascii_lowercase() {
                continue;
            }
        }
        // The same above ASCII, where neither numerals nor full stops are.
        if !word_start && !ch.is_ascii() {
            if let Some(out) = out.as_mut() {
                if kept {
                    fold_char(ch, options, &mut |lower| out.push(lower));
                }
                continue;
            }
            if kept && is_unchanged(ch, options) {
                continue;
            }
        }
        if is_roman_digit(ch) && byte >= numeral_end {
            numeral_end = end_of_numeral(&text, byte);
        }
        let in_numeral = byte < numeral_end;
        let raise = in_numeral || (kept && word_start && ch.is_alphabetic());
        if raise {
            // A number starts no word: "3b", "XIV.Louis".
            if !in_numeral {
                word_start = false;
                capital = byte;
            }
        } else if ch == '.' {
            word_start |= starts_a_part(&text, capital, byte);
        } else if is_apostrophe(ch) && text.get(..byte).is_some_and(ends_in_alphanumeric) {
            // After a letter the word has started already; after a digit
            // the apostrophe opens a suffix, not a word.
            word_start = false;
        }
        if let Some(out) = out.as_mut() {
            if raise {
                expanded |= push_upper(ch, out);
            } else if kept {
                fold_char(ch, options, &mut |lower| out.push(lower));
            }
            continue;
        }
        let unchanged = if raise {
            is_upper_unchanged(ch)
        } else {
            kept && is_unchanged(ch, options)
        };
        if unchanged {
            continue;
        }
        let mut started = String::with_capacity(text.len());
        started.push_str(text.get(..byte).unwrap_or(""));
        if raise {
            expanded |= push_upper(ch, &mut started);
        } else if kept {
            fold_char(ch, options, &mut |lower| started.push(lower));
        }
        out = Some(started);
    }
    match out {
        Some(title) => Cow::Owned(recomposed(title, expanded)),
        None => text,
    }
}

/// Whether `text` ends in a letter or a digit.
fn ends_in_alphanumeric(text: &str) -> bool {
    text.ends_with(char::is_alphanumeric)
}

/// Whether `ch` is one of the capitals that Roman numerals up to "XXXIX" are
/// written in, of which no Turkish word consists.
const fn is_roman_digit(ch: char) -> bool {
    matches!(ch, 'I' | 'V' | 'X')
}

/// The end of the Roman numeral that starts at `start`: two or more of
/// [`is_roman_digit`]'s letters, with no other letter before or after them.
/// `start` itself when none does.
fn end_of_numeral(text: &str, start: usize) -> usize {
    let (Some(before), Some(from_here)) = (text.get(..start), text.get(start..)) else {
        return start;
    };
    let after = from_here.trim_start_matches(is_roman_digit);
    let len = from_here.len().saturating_sub(after.len());
    if len < 2 || after.starts_with(is_letter_or_mark) || before.ends_with(is_letter_or_mark) {
        return start;
    }
    start.saturating_add(len)
}

/// Whether what follows the full stop at `stop` is the next part of a dotted
/// abbreviation, with a capital of its own. The letters from `capital`, where
/// the last one started, are the part before it. After an initial any letter
/// starts one ("T.C.", "A.Yılmaz"); after a longer part, only where the rest
/// of the word goes on as an abbreviation, to a full stop or an initial at
/// its end ("Ltd.Şti.", "Tic.A.Ş"). Anything else is a suffix, or no
/// abbreviation: "No.lu", "mevzuat.gov.tr".
fn starts_a_part(text: &str, capital: usize, stop: usize) -> bool {
    let part = text.get(capital..stop).unwrap_or("");
    let start = stop.saturating_add(1);
    let after = text.get(start..).unwrap_or("");
    // What follows is asked first: after most full stops it is a space.
    let is_a_part = after.starts_with(char::is_alphabetic)
        && !part.is_empty()
        && part.chars().all(is_letter_or_mark);
    if !is_a_part || end_of_numeral(text, start) > start {
        return false;
    }
    let end = after
        .find(|c: char| c != '.' && !is_letter_or_mark(c))
        .unwrap_or(after.len());
    let rest = after.get(..end).unwrap_or("");
    let last = rest.rsplit('.').next().unwrap_or("");
    let ends_in_a_stop = last.is_empty() || rest.contains("..");
    is_initial(part) || ends_in_a_stop || is_initial(last)
}

/// Whether `part` is one letter, with any marks on it, and stays one when it
/// is raised: `ß` is two then, "Ss".
fn is_initial(part: &str) -> bool {
    let mut letters = part.chars();
    letters
        .next()
        .is_some_and(|c| c.to_uppercase().skip(1).all(is_combining_mark))
        && letters.all(is_combining_mark)
}

/// Whether `c` is a letter or a combining mark on one.
fn is_letter_or_mark(c: char) -> bool {
    c.is_alphabetic() || is_combining_mark(c)
}

/// Appends the Turkish title case of one character: its upper case, and
/// where that is more than one character (`ß` to `SS`), only the first
/// in upper case (`Ss`). `true` when more than one character was appended.
fn push_upper(ch: char, out: &mut String) -> bool {
    if let Some(upper) = turkish_upper(ch) {
        out.push(upper);
        return false;
    }
    let mut upper = ch.to_uppercase();
    out.extend(upper.next());
    let mut expanded = false;
    for rest in upper {
        out.extend(rest.to_lowercase());
        expanded = true;
    }
    expanded
}

/// Whether `a` and `b` are the same text under the Turkish lower case
/// ([`lowercase`]), without building either. `I` equals `ı` and `İ` equals
/// `i`; `I` and `i` differ.
///
/// ```
/// use abece::eq_ignore_case;
///
/// assert!(eq_ignore_case("İSTANBUL", "istanbul"));
/// assert!(eq_ignore_case("IŞIK", "ışık"));
/// assert!(!eq_ignore_case("ISIK", "isik"));
/// assert!(eq_ignore_case("S\u{327}ahin", "ŞAHİN"));
/// ```
#[must_use]
pub fn eq_ignore_case(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() {
        return a.len() == b.len()
            && a.bytes()
                .zip(b.bytes())
                .all(|(x, y)| ascii_lower_turkish(x) == ascii_lower_turkish(y));
    }
    match after_common_prefix(a, b) {
        Some((a, b)) => a
            .chars()
            .map(lowercase_char)
            .eq(b.chars().map(lowercase_char)),
        None => lowercase_chars(a).eq(lowercase_chars(b)),
    }
}

/// `a` and `b` without the prefix they share, when both lie below the first
/// combining mark; `None` otherwise. Such text has nothing to compose and no
/// dot to drop, and each of its characters lowers to one: the lower cases of
/// the two agree exactly where the texts do, and are read off character by
/// character.
fn after_common_prefix<'a>(a: &'a str, b: &'a str) -> Option<(&'a str, &'a str)> {
    if !is_only_below_marks(a) || !is_only_below_marks(b) {
        return None;
    }
    let (_, a, b) = split_common_prefix(a, b);
    Some((a, b))
}

/// The order of `a` and `b` under the Turkish lower case ([`lowercase`]),
/// by code point, without building either. For the order of the Turkish
/// alphabet see [`compare`](crate::compare).
///
/// ```
/// use std::cmp::Ordering;
/// use abece::cmp_ignore_case;
///
/// assert_eq!(cmp_ignore_case("İSTANBUL", "istanbul"), Ordering::Equal);
/// assert_eq!(cmp_ignore_case("ankara", "BURSA"), Ordering::Less);
/// // By code point, as `str`'s own order: `ı` (U+0131) comes after `z`.
/// assert_eq!(cmp_ignore_case("Işık", "zeki"), Ordering::Greater);
/// ```
#[must_use]
pub fn cmp_ignore_case(a: &str, b: &str) -> Ordering {
    if a.is_ascii() && b.is_ascii() {
        return a
            .bytes()
            .map(ascii_lower_turkish_point)
            .cmp(b.bytes().map(ascii_lower_turkish_point));
    }
    match after_common_prefix(a, b) {
        Some((a, b)) => a
            .chars()
            .map(lowercase_char)
            .cmp(b.chars().map(lowercase_char)),
        None => lowercase_chars(a).cmp(lowercase_chars(b)),
    }
}

/// The Turkish lower case of an ASCII byte for equality: `I` stays apart
/// from `i`, as `ı` is.
const fn ascii_lower_turkish(byte: u8) -> u8 {
    if byte == b'I' {
        b'I'
    } else {
        byte.to_ascii_lowercase()
    }
}

/// The code point of the Turkish lower case of an ASCII byte, for ordering:
/// `I` is `ı`, U+0131, which sorts after every ASCII character.
const fn ascii_lower_turkish_point(byte: u8) -> u32 {
    if byte == b'I' {
        'ı' as u32
    } else {
        byte.to_ascii_lowercase() as u32
    }
}

/// The characters of [`lowercase`]`(text)`, without building it.
fn lowercase_chars(text: &str) -> LowercaseChars<NfcChars<'_>> {
    LowercaseChars {
        inner: NfcChars::of(text),
        pending: None,
        after_plain_i: false,
    }
}

/// The Turkish lower case of a character stream, with the combining dot
/// above dropped after a plain `i`.
struct LowercaseChars<I: Iterator<Item = char>> {
    inner: I,
    pending: Option<ToLowercase>,
    after_plain_i: bool,
}

impl<I: Iterator<Item = char>> Iterator for LowercaseChars<I> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        loop {
            if let Some(pending) = self.pending.as_mut() {
                if let Some(lower) = pending.next() {
                    return Some(lower);
                }
                self.pending = None;
            }
            let ch = self.inner.next()?;
            if ch == COMBINING_DOT_ABOVE && self.after_plain_i {
                self.after_plain_i = false;
                continue;
            }
            self.after_plain_i = matches!(ch, 'i' | 'İ');
            match turkish_lower(ch) {
                Some(lower) => return Some(lower),
                None => {
                    let mut lower = ch.to_lowercase();
                    let first = lower.next();
                    // Hardly any character lowers to more than one.
                    self.pending = (lower.len() > 0).then_some(lower);
                    if first.is_some() {
                        return first;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    #[test]
    fn the_four_is() {
        assert_eq!(lowercase("I İ ı i"), "ı i ı i");
        assert_eq!(uppercase("I İ ı i"), "I İ I İ");
        // The language-blind mapping gets both wrong.
        assert_ne!("İ".to_lowercase(), "i");
        assert_eq!("I".to_lowercase(), "i");
    }

    #[test]
    fn uppercase_fast_path_agrees_with_the_general_path() {
        for text in ["isparta ılık", "NO SMALL", "iii", "i", "", "aibic"] {
            let general: String = text
                .chars()
                .map(|c| match c {
                    'i' => "İ".to_string(),
                    'ı' => "I".to_string(),
                    _ => c.to_uppercase().collect(),
                })
                .collect();
            assert_eq!(uppercase(text), general, "{text}");
        }
        assert!(matches!(uppercase("ISPARTA 2026"), Cow::Borrowed(_)));
        assert!(matches!(uppercase("IŞIK"), Cow::Borrowed(_)));
        assert!(matches!(uppercase("Işık"), Cow::Owned(_)));
        assert_eq!(uppercase("i\u{307}"), "İ");
        // A title-case letter is no small one, and is raised all the same.
        assert_eq!(uppercase("ǅ"), "Ǆ");
        // One capital takes one dot: the second is a mark of its own.
        assert_eq!(uppercase("i\u{307}\u{307}"), "İ\u{307}");
        assert_eq!(uppercase("ı\u{307}"), "I\u{307}");
        // An expansion before a mark composes: SS + U+0327 is SŞ.
        assert_eq!(uppercase("ß\u{327}"), "SŞ");
        assert_eq!(uppercase("SŞ"), "SŞ");
        assert_eq!(titlecase("ß\u{327}"), "Sş");
    }

    #[test]
    fn titlecase_raises_the_first_letter_of_each_word() {
        assert_eq!(titlecase("ılık"), "Ilık");
        assert_eq!(titlecase("  iki  üç "), "  İki  Üç ");
        assert_eq!(titlecase("3b 'ali' kara-kuş"), "3B 'Ali' Kara-kuş");
        assert_eq!(titlecase("ßen ǆem"), "Ssen Ǆem");
        assert_eq!(titlecase("Ssen"), "Ssen");
        // The dot that goes is the first change.
        assert_eq!(titlecase("Ali\u{307} Veli"), "Ali Veli");
        assert_eq!(titlecase(""), "");
        assert!(matches!(titlecase("Ali Veli"), Cow::Borrowed(_)));
        assert!(matches!(titlecase("ali"), Cow::Owned(_)));
    }

    #[test]
    fn titlecase_keeps_the_suffix_of_a_number_in_lower_case() {
        assert_eq!(titlecase("2026'da toplantı"), "2026'da Toplantı");
        assert_eq!(titlecase("12'nci daire"), "12'nci Daire");
        assert_eq!(titlecase("%50'si"), "%50'si");
        assert_eq!(titlecase("1990’LI YILLAR"), "1990’lı Yıllar");
        assert_eq!(titlecase("5'İNCİ MADDE"), "5'inci Madde");
        // After a space the apostrophe is a quotation mark, and opens a word.
        assert_eq!(titlecase("5 'istanbul'"), "5 'İstanbul'");
        // Words are unchanged: the apostrophe after a letter was already inside one.
        assert_eq!(
            titlecase("istanbul'da d'artagnan"),
            "İstanbul'da D'artagnan"
        );
        assert!(matches!(titlecase("2026'da Toplantı"), Cow::Borrowed(_)));
    }

    #[test]
    fn titlecase_gives_each_part_of_a_dotted_abbreviation_its_capital() {
        for (text, title) in [
            ("T.C. ANKARA VALİLİĞİ", "T.C. Ankara Valiliği"),
            ("deniz gıda a.ş.", "Deniz Gıda A.Ş."),
            ("K.K.T.C.", "K.K.T.C."),
            ("t.c", "T.C"),
            ("(A.Ş.)", "(A.Ş.)"),
            ("DENİZ GIDA LTD.ŞTİ.", "Deniz Gıda Ltd.Şti."),
            ("SAN.VE TİC.LTD.ŞTİ.", "San.ve Tic.Ltd.Şti."),
            ("SAN.TİC.A.Ş", "San.Tic.A.Ş"),
            ("PROF.DR. AYŞE", "Prof.Dr. Ayşe"),
            // An initial starts a part by itself.
            ("A.YILMAZ", "A.Yılmaz"),
            ("Ş.URFA", "Ş.Urfa"),
            ("2026/12 D.İŞ", "2026/12 D.İş"),
            // A suffix does not, with its apostrophe or as TDK writes it.
            ("A.Ş.'NİN T.C.’NİN", "A.Ş.'nin T.C.’nin"),
            ("5 NO.LU", "5 No.lu"),
            ("VB.LERİ", "Vb.leri"),
            // Nor what is no abbreviation, or not at the start of its word.
            ("MEVZUAT.GOV.TR", "Mevzuat.gov.tr"),
            ("veli@x.com", "Veli@x.com"),
            ("geldi.Sonra", "Geldi.sonra"),
            ("4.CEZA", "4.Ceza"),
            ("E.2026/12A", "E.2026/12a"),
            ("E.XIV/A", "E.XIV/a"),
            ("a..b", "A..b"),
            // `ﬁ` and `ß` are raised to two letters, so they are no initials;
            // one letter and its marks are.
            ("öâ.ﬁ¨", "Öâ.ﬁ¨"),
            ("a¸ẞ.i日", "A¸ß.i日"),
            ("i\u{307}.ĞA", "İ.Ğa"),
            ("ẗ.éə", "T\u{308}.Éə"),
            ("aÖ.ö..ẞ", "Aö.Ö..ß"),
        ] {
            assert_eq!(titlecase(text), title, "{text}");
            assert_eq!(titlecase(title), title, "{text}");
        }
        assert!(matches!(titlecase("Deniz A.Ş."), Cow::Borrowed(_)));
    }

    #[test]
    fn titlecase_keeps_the_capitals_of_a_roman_numeral() {
        for (text, title) in [
            // The examples of TDK's spelling rules.
            ("II. DÜNYA SAVAŞI", "II. Dünya Savaşı"),
            ("XX. YÜZYIL", "XX. Yüzyıl"),
            ("III. SELİM", "III. Selim"),
            ("XIV. LOUİS", "XIV. Louis"),
            ("VIII. EDWARD", "VIII. Edward"),
            ("1.XI.1928", "1.XI.1928"),
            ("XX’NCİ", "XX’nci"),
            // One letter is a capital in any case.
            ("I. CİLT", "I. Cilt"),
            ("V. KARL", "V. Karl"),
            // A number starts no word, and may stand after a sign.
            ("XXI.YÜZYIL", "XXI.Yüzyıl"),
            ("III/B", "III/B"),
            ("XIX-XX. YÜZYIL", "XIX-XX. Yüzyıl"),
            ("EK-II'DE", "Ek-II'de"),
            ("(IV)", "(IV)"),
            // Letters beside them make a word, and so do small letters.
            ("GELDİ MI", "Geldi Mı"),
            ("VIZILTI", "Vızıltı"),
            ("ÇIVI", "Çıvı"),
            ("IXA", "Ixa"),
            ("ii. dünya", "İi. Dünya"),
            // Other letters would make numerals of words: "XL", "MI".
            ("XL", "Xl"),
        ] {
            assert_eq!(titlecase(text), title, "{text}");
            assert_eq!(titlecase(title), title, "{text}");
        }
        assert!(matches!(titlecase("II. Dünya"), Cow::Borrowed(_)));
    }

    #[test]
    fn uppercase_keeps_the_dot_of_the_i_in_a_ligature() {
        assert_eq!(uppercase("ﬁyat ﬃ ﬂ"), "FİYAT FFİ FL");
        assert_eq!(lowercase(&uppercase("ﬁyat")), "fiyat");
        assert_eq!(titlecase("ﬁyat"), "Fiyat");
        // A mark after the ligature composes with a plain I, and a dot above
        // makes one İ rather than a second dot.
        assert_eq!(uppercase("ﬁ\u{307}"), "Fİ");
        assert_eq!(uppercase("ﬁ\u{308}"), "FÏ");
        assert_eq!(uppercase("ﬁ\u{301}"), "FÍ");
        assert_eq!(uppercase("ﬃ\u{307}x"), "FFİX");
    }

    #[test]
    fn a_character_below_the_first_mark_lowers_to_one() {
        // What the comparisons read off character by character.
        for c in (0..0x300).filter_map(char::from_u32) {
            assert_eq!(lowercase(&c.to_string()), lowercase_char(c).to_string());
        }
    }

    #[test]
    fn comparison_agrees_with_lowercase() {
        let pairs = [
            ("Çalıkuşu Reşat", "ÇALIKUŞU REŞAT"),
            ("Çalıkuşu Reşat", "Çalıkuşu Reşa"),
            ("Çalıkuşu Reşat", "Çalıkuşu Reşaz"),
            ("Çalıkuşu I", "Çalıkuşu ı"),
            ("Çalıkuşu I", "Çalıkuşu i"),
            ("Çalıkuşu İ", "Çalıkuşu i"),
            ("Çalıkuşu ab", "Çalıkuşu aB"),
            ("ÇÇ", "Çç"),
            ("Çi\u{307}", "Çi"),
            ("İSTANBUL", "istanbul"),
            ("ISIK", "isik"),
            ("IŞIK", "ışık"),
            ("abc", "ABD"),
            ("Iz", "ız"),
            ("I", "i"),
            ("i\u{307}", "i"),
            ("ı\u{307}", "ı"),
            ("S\u{327}", "ş"),
            ("", "a"),
            ("a", ""),
            ("Ij", "ij"),
            ("Ij", "ıj"),
        ];
        for (a, b) in pairs {
            let (la, lb) = (lowercase(a), lowercase(b));
            assert_eq!(eq_ignore_case(a, b), la == lb, "{a:?} {b:?}");
            assert_eq!(cmp_ignore_case(a, b), la.cmp(&lb), "{a:?} {b:?}");
            assert_eq!(cmp_ignore_case(b, a), lb.cmp(&la), "{b:?} {a:?}");
        }
    }
}
