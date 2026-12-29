//! Canonical composition (NFC) with a fast path for text that is composed
//! already.

use alloc::borrow::Cow;
use core::str::Chars;
use unicode_normalization::{IsNormalized, Recompositions, UnicodeNormalization, is_nfc_quick};

/// The first byte of the UTF-8 encoding of U+0300, the first combining
/// mark. Every character below it (ASCII, Latin-1 Supplement, Latin
/// Extended-A and B, which is where every letter of Turkish and of the
/// western European languages lives) is composed and has no combining
/// class, so text whose bytes all stay below this is NFC by inspection;
/// `is_only_below_marks` tests it in one pass over the bytes.
const FIRST_MARK_LEAD_BYTE: u8 = 0xCC;

/// Whether every character of `text` is below U+0300, so that the text is
/// NFC without the quick check's table lookups.
pub(crate) fn is_only_below_marks(text: &str) -> bool {
    // The highest byte of a piece takes no branch, so that the compiler looks
    // at many bytes at once.
    let highest = |piece: &[u8]| piece.iter().fold(0, |highest, &byte| highest.max(byte));
    text.as_bytes()
        .chunks(64)
        .all(|piece| highest(piece) < FIRST_MARK_LEAD_BYTE)
}

/// The prefix `a` and `b` share, up to the end of a character, and what is
/// left of each.
pub(crate) fn split_common_prefix<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str, &'a str) {
    // Sixteen bytes at a time, which compare in one step, then one by one.
    const STEP: usize = 16;
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let equal = x
        .chunks_exact(STEP)
        .zip(y.chunks_exact(STEP))
        .take_while(|(x, y)| x == y)
        .count()
        .saturating_mul(STEP);
    let rest = |bytes: &'a [u8]| bytes.get(equal..).unwrap_or(&[]).iter();
    let more = rest(x).zip(rest(y)).take_while(|(x, y)| x == y).count();
    let mut cut = equal.saturating_add(more);
    while !a.is_char_boundary(cut) {
        cut = cut.saturating_sub(1);
    }
    let (prefix, a) = a.split_at_checked(cut).unwrap_or(("", a));
    (prefix, a, b.get(cut..).unwrap_or(""))
}

/// The characters of `text` in NFC: the text's own characters when the
/// byte scan proves it composed, the recomposing iterator otherwise.
pub(crate) enum NfcChars<'a> {
    Plain(Chars<'a>),
    Composed(Recompositions<Chars<'a>>),
}

impl<'a> NfcChars<'a> {
    pub(crate) fn of(text: &'a str) -> Self {
        if is_only_below_marks(text) {
            NfcChars::Plain(text.chars())
        } else {
            NfcChars::Composed(text.nfc())
        }
    }
}

impl Clone for NfcChars<'_> {
    fn clone(&self) -> Self {
        match self {
            NfcChars::Plain(chars) => NfcChars::Plain(chars.clone()),
            NfcChars::Composed(chars) => NfcChars::Composed(chars.clone()),
        }
    }
}

impl Iterator for NfcChars<'_> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        match self {
            NfcChars::Plain(chars) => chars.next(),
            NfcChars::Composed(chars) => chars.next(),
        }
    }
}

/// The NFC (canonically composed) form of `text`.
///
/// Every fold in this crate starts here, so that a letter typed as a base
/// letter and a combining mark (`s` + U+0327) is the same letter as its
/// composed form (`ş`), whichever way a PDF, a keyboard or another program
/// wrote it.
///
/// ASCII text is NFC by definition and is returned without being scanned.
/// Other text goes through the quick check first and is recomposed only when
/// it may not be normalized, so Turkish text, which is almost always NFC
/// already, is borrowed rather than copied.
///
/// ```
/// use std::borrow::Cow;
///
/// assert_eq!(abece::nfc("S\u{327}ahin"), "Şahin");
/// assert!(matches!(abece::nfc("Şahin"), Cow::Borrowed(_)));
/// assert!(matches!(abece::nfc("I\u{307}"), Cow::Owned(_)));
/// ```
#[must_use]
pub fn nfc(text: &str) -> Cow<'_, str> {
    if is_only_below_marks(text) {
        return Cow::Borrowed(text);
    }
    match is_nfc_quick(text.chars()) {
        IsNormalized::Yes => Cow::Borrowed(text),
        IsNormalized::No | IsNormalized::Maybe => Cow::Owned(text.nfc().collect()),
    }
}

/// Whether `text` is in NFC.
///
/// The quick check answers for most text; where it cannot (a "maybe"), the
/// text is recomposed and compared.
///
/// ```
/// assert!(abece::is_nfc("Çağrı"));
/// assert!(!abece::is_nfc("C\u{327}ağrı"));
/// ```
#[must_use]
pub fn is_nfc(text: &str) -> bool {
    if is_only_below_marks(text) {
        return true;
    }
    match is_nfc_quick(text.chars()) {
        IsNormalized::Yes => true,
        IsNormalized::No => false,
        IsNormalized::Maybe => text.nfc().eq(text.chars()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::string::{String, ToString};

    #[test]
    fn composed_text_is_borrowed_and_decomposed_text_is_composed() {
        assert!(matches!(nfc("Iğdır"), Cow::Borrowed(_)));
        assert!(matches!(nfc("plain ascii"), Cow::Borrowed(_)));
        assert_eq!(nfc("I\u{307}STANBUL"), "İSTANBUL");
        assert_eq!(nfc("S\u{327}IK"), "ŞIK");
        // A mark that composes with nothing stays as it is.
        assert_eq!(nfc("i\u{307}"), "i\u{307}");
        assert!(is_nfc("i\u{307}"));
        assert!(!is_nfc("o\u{308}"));
    }

    #[test]
    fn a_cased_character_is_its_own_case() {
        // What `is_unchanged` and `is_upper_unchanged` rely on.
        for c in char::MIN..=char::MAX {
            if c.is_lowercase() {
                let mut lower = c.to_lowercase();
                assert!(lower.next() == Some(c) && lower.next().is_none(), "{c:?}");
            }
            if c.is_uppercase() {
                let mut upper = c.to_uppercase();
                assert!(upper.next() == Some(c) && upper.next().is_none(), "{c:?}");
            }
        }
    }

    #[test]
    fn a_common_prefix_ends_between_two_characters() {
        for (a, b, prefix) in [
            ("", "", ""),
            ("a", "", ""),
            ("abc", "abd", "ab"),
            ("ab", "abc", "ab"),
            // `ç` and `ğ` share no byte, `ş` and `ı` their first alone.
            ("aç", "ağ", "a"),
            ("şş", "şı", "ş"),
            // Around the sixteen bytes that are compared in one step.
            ("0123456789abcdef", "0123456789abcdef", "0123456789abcdef"),
            ("0123456789abcdefg", "0123456789abcdefh", "0123456789abcdef"),
            ("0123456789abcdeş", "0123456789abcdeı", "0123456789abcde"),
            ("0123456789abcdxf", "0123456789abcdef", "0123456789abcd"),
        ] {
            let expected = (
                prefix,
                a.split_at(prefix.len()).1,
                b.split_at(prefix.len()).1,
            );
            assert_eq!(split_common_prefix(a, b), expected, "{a:?} {b:?}");
        }
        let long = "Çalıkuşu ".repeat(40);
        for (cut, _) in long.char_indices() {
            let (start, end) = long.split_at(cut);
            let other = format!("{start}¿{end}");
            assert_eq!(split_common_prefix(&long, &other).0, start);
        }
    }

    #[test]
    fn a_mark_is_found_wherever_it_stands() {
        for at in 0..200 {
            let mut text = "ş".repeat(at);
            text.push('\u{300}');
            assert!(!is_only_below_marks(&text), "{at}");
            text.pop();
            assert!(is_only_below_marks(&text), "{at}");
        }
    }

    #[test]
    fn every_character_below_the_first_mark_is_composed() {
        // What the byte scan relies on: the quick check says yes and the
        // combining class is zero for every character below U+0300.
        for code in 0..0x300_u32 {
            let c = char::from_u32(code).unwrap();
            assert!(
                matches!(is_nfc_quick(core::iter::once(c)), IsNormalized::Yes),
                "{code:#x}"
            );
            assert_eq!(
                unicode_normalization::char::canonical_combining_class(c),
                0,
                "{code:#x}"
            );
            assert!(is_only_below_marks(&c.to_string()), "{code:#x}");
        }
        assert!(!is_only_below_marks("\u{300}"));
        assert!(!is_only_below_marks("ȧ日"));
        assert!(is_only_below_marks("Çalıkuşu IŞIK İSTANBUL ß æ"));
        assert!(matches!(NfcChars::of("ışık"), NfcChars::Plain(_)));
        assert!(matches!(NfcChars::of("i\u{307}"), NfcChars::Composed(_)));
        assert_eq!(NfcChars::of("S\u{327}IK").collect::<String>(), "ŞIK");
    }
}
