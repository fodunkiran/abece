//! The order of the Turkish alphabet, as a key and as a comparator. The
//! encoding is described on [`ORDER`], the order itself on [`sort_key_in`].

use crate::fold::fold_foreign_lower;
use crate::letters::turkish_lower;
use crate::nfc::{NfcChars, is_only_below_marks, split_common_prefix};
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

/// Every character that has a place in the order, in that order: the word
/// separator, the ten digits, then the Turkish alphabet with the Latin
/// letters it lacks (q, w, x) where Latin puts them. A character's rank is
/// its position here.
///
/// A [`sort_key`] stores rank `r` as the character `r` places above `/`
/// (U+002F), so the stored characters run in one contiguous ascending
/// range (`/`, `0` to `9`, then `:` to `Y`) and a byte comparison of two
/// keys is a comparison of their ranks. The digits keep their own
/// characters, which makes a stored key readable where it matters.
///
/// ```
/// use abece::{ORDER, sort_key};
///
/// assert_eq!(ORDER.chars().count(), 43);
/// // "a" has rank 11; 11 places above `/` is `:`.
/// assert_eq!(ORDER.find('a'), Some(11));
/// assert_eq!(sort_key("a"), ":");
/// ```
pub const ORDER: &str = " 0123456789abcçdefgğhıijklmnoöpqrsştuüvwxyz";

/// The code point rank 0 is stored as, `/`; rank `r` is stored `r` places
/// above it.
const FIRST_KEY_CHAR: u32 = 0x2F;

/// The languages that tell `I` from `ı`, by their primary language code:
/// Turkish and Azerbaijani, in the two-letter codes of ISO 639-1 and the
/// three-letter codes of ISO 639-2. In every other language a capital `I`
/// is the capital of `i`.
const DOTLESS_I_LANGUAGES: [&str; 4] = ["tr", "az", "tur", "aze"];

/// Which letter a capital `I` is read as.
///
/// Only one thing about the order depends on the text's language. Under the
/// Turkish rules an English "Ice" is a dotless word, sorted among the `ı`
/// words before every `i` word; a text known to be in another language is
/// read with [`CaseRule::Unicode`] instead, so that "BILL" and "Bill" have
/// one key.
///
/// More rules may come in a minor release, so a `match` on this type needs a
/// wildcard arm.
///
/// ```
/// use abece::{CaseRule, sort_key_in};
///
/// assert_ne!(sort_key_in("BILL", CaseRule::Turkish), sort_key_in("Bill", CaseRule::Turkish));
/// assert_eq!(sort_key_in("BILL", CaseRule::Unicode), sort_key_in("Bill", CaseRule::Unicode));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum CaseRule {
    /// `I` is the capital of the dotless `ı`, and `İ` of `i`. The default.
    #[default]
    Turkish,
    /// `I` is the capital of `i`, as is `İ`.
    Unicode,
}

impl CaseRule {
    /// The rule a text in `language` is read by: [`Turkish`](Self::Turkish)
    /// where the language tells `I` from `ı`, and also where no language is
    /// known, because the key is made for a mostly Turkish collection. Any
    /// other language reads `I` as the capital of `i`.
    ///
    /// The languages that tell them apart are Turkish and Azerbaijani,
    /// recognised by their primary code in a BCP 47 tag, an ISO 639 code or
    /// a POSIX locale, whatever the region, script, codeset and case: "tr",
    /// "tr-TR", "tur", "tr_TR.UTF-8", "AZ", "Az-Latn-AZ".
    ///
    /// ```
    /// use abece::CaseRule;
    ///
    /// assert_eq!(CaseRule::for_language(Some("tr-TR")), CaseRule::Turkish);
    /// assert_eq!(CaseRule::for_language(Some("Az-Latn-AZ")), CaseRule::Turkish);
    /// assert_eq!(CaseRule::for_language(Some("tur")), CaseRule::Turkish);
    /// assert_eq!(CaseRule::for_language(Some("tr_TR.UTF-8")), CaseRule::Turkish);
    /// assert_eq!(CaseRule::for_language(None), CaseRule::Turkish);
    /// assert_eq!(CaseRule::for_language(Some("en-US")), CaseRule::Unicode);
    /// ```
    #[must_use]
    pub fn for_language(language: Option<&str>) -> Self {
        let primary = language
            .and_then(|code| code.split(['-', '_', '.', '@']).next())
            .map(str::trim)
            .unwrap_or_default();
        if primary.is_empty()
            || DOTLESS_I_LANGUAGES
                .iter()
                .any(|dotless| primary.eq_ignore_ascii_case(dotless))
        {
            Self::Turkish
        } else {
            Self::Unicode
        }
    }
}

/// The key `text` sorts by under the Turkish case rules; [`sort_key_in`]
/// with [`CaseRule::Turkish`].
///
/// ```
/// use abece::sort_key;
///
/// let mut titles = ["Zeki", "Çalıkuşu", "Cevdet", "Şule", "Sinan", "Ömer", "Oya", "Ümit"];
/// titles.sort_by_key(|title| sort_key(title));
/// assert_eq!(titles, ["Cevdet", "Çalıkuşu", "Oya", "Ömer", "Sinan", "Şule", "Ümit", "Zeki"]);
///
/// // The key of Latin and Turkish text is ASCII, one byte per letter.
/// assert_eq!(sort_key("Çalıkuşu"), "=:HDGSQS");
/// ```
#[must_use]
pub fn sort_key(text: &str) -> String {
    sort_key_in(text, CaseRule::Turkish)
}

/// The key `text` sorts by, reading a capital `I` as `rule` says.
///
/// A database compares text by bytes, which puts "Çalıkuşu" after "Zeki"
/// and "ığdır" after "iğne". Teaching it a collation ties the database
/// file to one program: an index on a collation only that program
/// registers makes every write from another connection fail. So the order
/// is computed here, once per write, kept in a column and indexed, and the
/// database only ever compares bytes.
///
/// Keys are compared as plain strings (a database's `BINARY` collation,
/// which is also `String`'s `Ord`) and come out in this order:
///
/// - Whitespace sorts before everything else, digits before letters, and
///   the letters follow the Turkish alphabet: a b c ç d e f g ğ h ı i j k l
///   m n o ö p q r s ş t u ü v w x y z. The Latin letters Turkish lacks take
///   their Latin places.
/// - Case does not count. With [`CaseRule::Turkish`] `I` is `ı` and `İ` is
///   `i`, so "Işık" sorts among the dotless words and "İnce" among the
///   dotted ones.
/// - A letter with accents sorts as its base letter ("é" as e, "â" as a,
///   "ñ" as n, "ß" as ss, "ə" as e), and compatibility forms as what they
///   stand for ("ﬁ" as fi, "µ" as μ, "㍿" as 株式会社). Only the six letters
///   Turkish has of its own stay apart.
/// - Digits are compared one by one, as the characters they are: "10"
///   comes before "2". Reading numbers as numbers is not attempted.
/// - Any run of whitespace is one separator ("a  b" and " a b " are
///   "a b"), so "ab c" sorts before "abc". Other punctuation and every mark
///   is dropped: "St. John's" is "st johns", and a spacing accent is
///   punctuation too, so "Ankara´da" is "ankarada", like "Ankara'da".
/// - A letter or digit of any other script keeps its own code point, which
///   is above every character the rules above give, so such text sorts after
///   the Latin text, in code point order, deterministically. Accents do not
///   count there either ("ё" sorts as "е", "ά" as "α"), so that Greek and
///   Russian keep the order of their alphabets; a letter its mark makes
///   another letter ([`Accents::FoldForeign`](crate::Accents::FoldForeign)
///   names them, "й" among them) keeps its own place.
///
/// The key is meant to be stored, so it changes only in a breaking release
/// of this crate, as the crate's stability promise says.
///
/// ```
/// use abece::{CaseRule, sort_key_in};
///
/// assert_eq!(sort_key_in("Ice", CaseRule::Unicode), sort_key_in("ice", CaseRule::Unicode));
/// assert!(sort_key_in("Işık", CaseRule::Turkish) < sort_key_in("ibrik", CaseRule::Turkish));
/// assert_eq!(sort_key_in("St. John's", CaseRule::Turkish), sort_key_in("st johns", CaseRule::Turkish));
/// ```
#[must_use]
pub fn sort_key_in(text: &str, rule: CaseRule) -> String {
    if text.is_ascii() {
        return ascii_sort_key(text, rule);
    }
    let mut key = String::with_capacity(text.len());
    let mut place = Place::default();
    for ch in NfcChars::of(text) {
        folded_letters(ch, rule, &mut |letter| {
            place.stored(letter, &mut |stored| key.push(stored));
        });
    }
    key
}

/// The order of `a` and `b` in the Turkish alphabet, under the Turkish case
/// rules: the order of their [`sort_key`]s, without building them.
///
/// ```
/// use abece::compare;
///
/// let mut names = ["Şule", "Sinan", "Çetin", "Cem", "ışık", "İnci", "Ömer", "Oya"];
/// names.sort_by(|a, b| compare(a, b));
/// assert_eq!(names, ["Cem", "Çetin", "ışık", "İnci", "Oya", "Ömer", "Sinan", "Şule"]);
/// ```
#[must_use]
pub fn compare(a: &str, b: &str) -> Ordering {
    compare_in(a, b, CaseRule::Turkish)
}

/// The order of `a` and `b` in the Turkish alphabet, reading a capital `I`
/// as `rule` says: the order of their [`sort_key_in`] keys, without
/// building them.
///
/// ```
/// use std::cmp::Ordering;
/// use abece::{CaseRule, compare_in};
///
/// assert_eq!(compare_in("BILL", "Bill", CaseRule::Unicode), Ordering::Equal);
/// assert_eq!(compare_in("BILL", "Bill", CaseRule::Turkish), Ordering::Less);
/// assert_eq!(compare_in("Çalıkuşu", "Dede Korkut", CaseRule::Turkish), Ordering::Less);
/// ```
#[must_use]
pub fn compare_in(a: &str, b: &str, rule: CaseRule) -> Ordering {
    if is_only_below_marks(a) && is_only_below_marks(b) {
        // Nothing composes across characters, so the two keys agree exactly
        // where the texts do, and what follows the common prefix decides:
        // two letters mostly, or else both iterators, resumed in the state
        // the prefix leaves behind.
        let (prefix, a, b) = split_common_prefix(a, b);
        if let Some(order) = order_of_letters(a, b, rule) {
            return order;
        }
        let place = Place::after(prefix, rule);
        return resume(a, rule, place).cmp(resume(b, rule, place));
    }
    sort_key_chars(a, rule).cmp(sort_key_chars(b, rule))
}

/// The order of `a` and `b` by the first letters or digits of the alphabet
/// they differ in, whatever text both of them follow: each of these is one
/// character of the key. `None` when something else comes first, or one of the
/// texts ends: a space, what the key drops, or a letter it folds.
fn order_of_letters(a: &str, b: &str, rule: CaseRule) -> Option<Ordering> {
    let (mut a, mut b) = (a.chars(), b.chars());
    loop {
        let x = letter_rank(a.next()?, rule)?;
        let y = letter_rank(b.next()?, rule)?;
        if x != y {
            return Some(x.cmp(&y));
        }
    }
}

/// The rank of a letter or digit of the alphabet, in either case; `None` for
/// any other character, a space included.
fn letter_rank(ch: char, rule: CaseRule) -> Option<u8> {
    rank(lower_letter(ch, rule)?).filter(|&rank| rank > 0)
}

/// The key characters of the rest of a text, in the state `place` that the
/// text before it leaves behind.
fn resume(rest: &str, rule: CaseRule, place: Place) -> SortKeyChars<'_> {
    let mut chars = sort_key_chars(rest, rule);
    chars.place = place;
    chars
}

/// Where the key stands between two letters of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Place {
    /// At least one character was stored, so a separator may follow it.
    started: bool,
    /// Whitespace was seen since the last stored character.
    pending_separator: bool,
}

impl Place {
    /// Hands `emit` what one folded letter contributes to the key: nothing
    /// yet for whitespace, which becomes one separator before the next stored
    /// character; nothing for what the key drops; the stored character
    /// otherwise, after a pending separator. A separator before the first
    /// character, or after the last, would only tell apart text that
    /// differs by a space.
    fn stored(&mut self, letter: char, emit: &mut impl FnMut(char)) {
        if let Some(stored) = stored_char(letter) {
            // A space has a rank of its own, the separator's.
            if stored == SEPARATOR_KEY_CHAR {
                self.pending_separator = true;
                return;
            }
            if self.pending_separator && self.started {
                emit(SEPARATOR_KEY_CHAR);
            }
            self.pending_separator = false;
            self.started = true;
            emit(stored);
        } else if letter.is_whitespace() {
            self.pending_separator = true;
        }
    }

    /// The place after `prefix`, which has no combining marks. Read from the
    /// end, with each character folded as the key folds it, so that it is the
    /// key's own and not a guess from the character's class: the last
    /// character that stores something decides, and whitespace after it
    /// leaves a separator pending. (A character never folds to both: one that
    /// is not whitespace never folds to a space.)
    fn after(prefix: &str, rule: CaseRule) -> Self {
        let mut pending_separator = false;
        for c in prefix.chars().rev() {
            let (mut stores, mut space) = (false, false);
            // Almost every prefix ends in one of these, and each stores itself.
            if c.is_ascii_alphanumeric() {
                stores = true;
            } else {
                folded_letters(c, rule, &mut |letter| {
                    if letter.is_whitespace() {
                        space = true;
                    } else if stored_char(letter).is_some() {
                        stores = true;
                    }
                });
            }
            if stores {
                return Self {
                    started: true,
                    pending_separator,
                };
            }
            pending_separator |= space;
        }
        Self {
            started: false,
            pending_separator,
        }
    }
}

/// Hands `emit` the folded letters one character of the text gives the
/// key, before [`Place::stored`] decides what each of them stores.
fn folded_letters(ch: char, rule: CaseRule, emit: &mut impl FnMut(char)) {
    match lower_letter(ch, rule) {
        // The letters of Turkish text have no accent to fold.
        Some(lower) => emit(lower),
        None => {
            for lower in ch.to_lowercase() {
                fold_foreign_lower(lower, emit);
            }
        }
    }
}

/// The lower case under `rule` of a character of Turkish text, and `None` for
/// any other. Rust's own lower case turns every `I` into an `i` and an `İ`
/// into an `i` with a mark, losing the difference this order is about.
fn lower_letter(ch: char, rule: CaseRule) -> Option<char> {
    if ch == 'I' && rule == CaseRule::Unicode {
        return Some('i');
    }
    turkish_lower(ch)
}

/// The characters of [`sort_key_in`]`(text, rule)`, one at a time, without
/// building the key: what [`compare_in`] walks.
pub(crate) fn sort_key_chars(text: &str, rule: CaseRule) -> SortKeyChars<'_> {
    let source = if text.is_ascii() {
        Source::Ascii(text.as_bytes().iter())
    } else {
        Source::Unicode(NfcChars::of(text))
    };
    SortKeyChars {
        source,
        rule,
        pending: Pending::default(),
        place: Place::default(),
    }
}

/// The iterator [`sort_key_chars`] returns.
#[derive(Clone)]
pub(crate) struct SortKeyChars<'a> {
    source: Source<'a>,
    rule: CaseRule,
    pending: Pending,
    place: Place,
}

/// Where the characters come from: ASCII text needs no normalization.
#[derive(Clone)]
enum Source<'a> {
    Ascii(core::slice::Iter<'a, u8>),
    Unicode(NfcChars<'a>),
}

impl Iterator for Source<'_> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        match self {
            Source::Ascii(bytes) => bytes.next().map(|&byte| char::from(byte)),
            Source::Unicode(chars) => chars.next(),
        }
    }
}

/// Key characters produced for one input character and not yet yielded: a
/// small inline queue, since a letter yields one or two, with an allocated
/// spill for the rare long decomposition.
#[derive(Debug, Clone, Default)]
struct Pending {
    inline: [char; 8],
    len: u8,
    pos: u8,
    spill: Vec<char>,
    spill_pos: usize,
}

impl Pending {
    fn push(&mut self, ch: char) {
        if self.spill_pos < self.spill.len() {
            // The spill is in use; keep the order by appending to it.
            self.spill.push(ch);
            return;
        }
        self.spill.clear();
        self.spill_pos = 0;
        match self.inline.get_mut(usize::from(self.len)) {
            Some(slot) => {
                *slot = ch;
                self.len = self.len.saturating_add(1);
            }
            None => self.spill.push(ch),
        }
    }

    fn pop(&mut self) -> Option<char> {
        if self.pos < self.len {
            let ch = self.inline.get(usize::from(self.pos)).copied();
            self.pos = self.pos.saturating_add(1);
            if self.pos == self.len {
                self.pos = 0;
                self.len = 0;
            }
            return ch;
        }
        let ch = self.spill.get(self.spill_pos).copied();
        if ch.is_some() {
            self.spill_pos = self.spill_pos.saturating_add(1);
        }
        ch
    }
}

impl Iterator for SortKeyChars<'_> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        loop {
            if let Some(ch) = self.pending.pop() {
                return Some(ch);
            }
            let ch = self.source.next()?;
            // Almost every character gives one, which need not wait in line.
            let mut first = None;
            folded_letters(ch, self.rule, &mut |letter| {
                self.place.stored(letter, &mut |stored| {
                    if first.is_none() {
                        first = Some(stored);
                    } else {
                        self.pending.push(stored);
                    }
                });
            });
            if first.is_some() {
                return first;
            }
        }
    }
}

/// The stored character of the word separator, rank 0.
const SEPARATOR_KEY_CHAR: char = '/';

/// The character `letter` is stored as: its rank in [`ORDER`] placed in the
/// key range, or the letter itself when it belongs to another script.
/// `None` for what the key drops (punctuation, symbols, marks).
fn stored_char(letter: char) -> Option<char> {
    if let Some(rank) = rank(letter) {
        return char::from_u32(FIRST_KEY_CHAR.saturating_add(u32::from(rank)));
    }
    letter.is_alphanumeric().then_some(letter)
}

/// The position of a lower-case letter, digit or space in [`ORDER`].
const fn rank(letter: char) -> Option<u8> {
    Some(match letter {
        ' ' => 0,
        '0'..='9' => (letter as u8).wrapping_sub(b'0').wrapping_add(1),
        'a' => 11,
        'b' => 12,
        'c' => 13,
        'ç' => 14,
        'd' => 15,
        'e' => 16,
        'f' => 17,
        'g' => 18,
        'ğ' => 19,
        'h' => 20,
        'ı' => 21,
        'i' => 22,
        'j' => 23,
        'k' => 24,
        'l' => 25,
        'm' => 26,
        'n' => 27,
        'o' => 28,
        'ö' => 29,
        'p' => 30,
        'q' => 31,
        'r' => 32,
        's' => 33,
        'ş' => 34,
        't' => 35,
        'u' => 36,
        'ü' => 37,
        'v' => 38,
        'w' => 39,
        'x' => 40,
        'y' => 41,
        'z' => 42,
        _ => return None,
    })
}

/// The key of ASCII `text`, which is ASCII too: a byte loop over
/// [`ASCII_KEY_BYTES`], since only `I` depends on the rule.
fn ascii_sort_key(text: &str, rule: CaseRule) -> String {
    let mut key = Vec::with_capacity(text.len());
    let mut pending_separator = false;
    for &byte in text.as_bytes() {
        let stored = match byte {
            b'I' if rule == CaseRule::Turkish => DOTLESS_I_KEY_BYTE,
            _ => ASCII_KEY_BYTES
                .get(usize::from(byte))
                .copied()
                .unwrap_or(DROPPED),
        };
        if stored == DROPPED {
            continue;
        }
        if stored == SEPARATOR_KEY_BYTE {
            pending_separator = true;
            continue;
        }
        if pending_separator && !key.is_empty() {
            key.push(SEPARATOR_KEY_BYTE);
        }
        pending_separator = false;
        key.push(stored);
    }
    // Every byte is ASCII; the fallback is unreachable.
    String::from_utf8(key).unwrap_or_default()
}

/// [`SEPARATOR_KEY_CHAR`] as a byte.
const SEPARATOR_KEY_BYTE: u8 = b'/';

/// What `ı` is stored as.
const DOTLESS_I_KEY_BYTE: u8 = b'D';

/// In [`ASCII_KEY_BYTES`], a character the key drops.
const DROPPED: u8 = 0;

/// What each ASCII character is stored as, a capital as its small letter
/// (`I` as `i`), and whitespace as the separator.
const ASCII_KEY_BYTES: [u8; 128] = ascii_key_bytes();

const fn ascii_key_bytes() -> [u8; 128] {
    let mut bytes = [DROPPED; 128];
    let mut left: &mut [u8] = &mut bytes;
    let mut byte = 0_u8;
    while let Some((slot, rest)) = left.split_first_mut() {
        let letter = byte.to_ascii_lowercase() as char;
        *slot = match (byte, rank(letter)) {
            (b'\t'..=b'\r', _) => SEPARATOR_KEY_BYTE,
            // The ranks are fewer than fifty, and the first is stored as `/`.
            (_, Some(rank)) => SEPARATOR_KEY_BYTE.saturating_add(rank),
            (_, None) => DROPPED,
        };
        left = rest;
        byte = byte.saturating_add(1);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    fn sorted<'a>(titles: &[&'a str]) -> Vec<&'a str> {
        let mut titles = titles.to_vec();
        titles.sort_by_key(|title| sort_key(title));
        titles
    }

    #[test]
    fn the_stored_characters_are_one_ascending_run_of_one_byte_each() {
        assert_eq!(ORDER.chars().count(), 1 + 10 + 32);
        let mut previous = None;
        for (position, ranked) in ORDER.chars().enumerate() {
            assert_eq!(rank(ranked), u8::try_from(position).ok(), "{ranked}");
            let stored = stored_char(ranked).unwrap();
            assert!(stored.is_ascii(), "{ranked}");
            assert!(previous < Some(stored), "{ranked}");
            previous = Some(stored);
        }
        for (byte, stored) in (0_u8..).zip(ASCII_KEY_BYTES) {
            let letter = char::from(byte);
            let expected = match stored_char(letter.to_ascii_lowercase()) {
                Some(stored) => stored,
                None if letter.is_whitespace() => SEPARATOR_KEY_CHAR,
                None => char::from(DROPPED),
            };
            assert_eq!(char::from(stored), expected, "{letter:?}");
        }
        assert_eq!(stored_char('ı'), Some(char::from(DOTLESS_I_KEY_BYTE)));
        assert_eq!(stored_char(' '), Some('/'));
        assert_eq!(stored_char('0'), Some('0'));
        assert_eq!(stored_char('9'), Some('9'));
        assert_eq!(stored_char('a'), Some(':'));
        assert_eq!(stored_char('z'), Some('Y'));
        assert_eq!(stored_char('.'), None);
        assert_eq!(stored_char('Ж'), Some('Ж'));
    }

    #[test]
    fn ascii_fast_path_agrees_with_the_general_path() {
        for text in [
            "Dede Korkut",
            "  a  b ",
            "St. John's",
            "10 2",
            "BILL Bill ISIK isik",
            "",
            "???",
            "\t\n a\u{b}b\u{c}c\r",
        ] {
            for rule in [CaseRule::Turkish, CaseRule::Unicode] {
                let general: String = {
                    let mut it = sort_key_chars(text, rule);
                    it.source = Source::Unicode(NfcChars::of(text));
                    it.collect()
                };
                assert_eq!(sort_key_in(text, rule), general, "{text:?} {rule:?}");
            }
        }
    }

    #[test]
    fn compare_agrees_with_the_keys() {
        let texts = [
            "Çalıkuşu Reşat Nuri",
            "Çalıkuşu Reşat Nurı",
            "Çalıkuşu Reşat Nur",
            "Çalıkuşu Reşat  Nuri",
            "Çalıkuşu Reşat - Nuri",
            "Çalıkuşu Reşat -",
            "Çalıkuşu Reşat ",
            "ÇALIKUŞU REŞAT NURİ",
            "  - ",
            "  -  a",
            "  -  b",
            "ab",
            "a b",
            "a  b",
            "a-b",
            "Çalıkuşu",
            "Cevdet",
            "a b",
            "ab",
            "a  b",
            "",
            "Işık",
            "İnce",
            "Кар",
            "雪",
            "ﬁnal",
            "Straße",
            "1984",
            "10",
            "2",
            // A spacing accent is punctuation: dropped, never a separator.
            "a´b",
            "a´ b",
            "a b’",
            "Ankara´da",
            "Ankara'da",
            "Ankara da",
            "a¨",
            "¨ a",
            " ¸",
            // Letters of other scripts, and symbols that stand for letters.
            "ёлка",
            "елка",
            "µ",
            "™b",
            "a ™b",
            "a ™ b",
            "\u{a0}a",
            "a\u{a0}",
        ];
        for a in texts {
            for b in texts {
                for rule in [CaseRule::Turkish, CaseRule::Unicode] {
                    assert_eq!(
                        compare_in(a, b, rule),
                        sort_key_in(a, rule).cmp(&sort_key_in(b, rule)),
                        "{a:?} {b:?} {rule:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn two_letters_decide_only_where_nothing_else_comes_before() {
        use Ordering::{Greater, Less};
        for (a, b, rule, order) in [
            ("kuşu", "nan", CaseRule::Turkish, Some(Less)),
            ("ç", "C", CaseRule::Turkish, Some(Greater)),
            ("9", "a", CaseRule::Turkish, Some(Less)),
            ("ŞULE", "şükrü", CaseRule::Turkish, Some(Less)),
            ("Ib", "ia", CaseRule::Turkish, Some(Less)),
            ("Ib", "ia", CaseRule::Unicode, Some(Greater)),
            // The end of a text, a space, what the key drops or folds.
            ("", "a", CaseRule::Turkish, None),
            ("ab", "AB", CaseRule::Turkish, None),
            (" b", "a", CaseRule::Turkish, None),
            ("a b", "ab", CaseRule::Turkish, None),
            ("-b", "a", CaseRule::Turkish, None),
            ("éa", "f", CaseRule::Turkish, None),
            ("я", "a", CaseRule::Turkish, None),
        ] {
            assert_eq!(order_of_letters(a, b, rule), order, "{a:?} {b:?}");
        }
        // Every pair of short texts orders as its keys do.
        let characters = [
            'a', 'B', 'c', 'ı', 'I', 'i', 'İ', 'Ş', '1', ' ', '-', 'é', 'я',
        ];
        let mut texts = Vec::from([String::new()]);
        for first in characters {
            texts.push(String::from(first));
            texts.extend(characters.map(|second| String::from_iter([first, second])));
        }
        for rule in [CaseRule::Turkish, CaseRule::Unicode] {
            let keys: Vec<String> = texts.iter().map(|text| sort_key_in(text, rule)).collect();
            for (a, key_a) in texts.iter().zip(&keys) {
                for (b, key_b) in texts.iter().zip(&keys) {
                    assert_eq!(compare_in(a, b, rule), key_a.cmp(key_b), "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn the_letters_follow_the_turkish_alphabet() {
        assert_eq!(
            sorted(&["gül", "ğ", "gün", "ha"]),
            ["gül", "gün", "ğ", "ha"]
        );
        assert_eq!(
            sorted(&[
                "Xavier", "Wilde", "Quixote", "Yaşar", "Vedat", "Pamuk", "Rıfat"
            ]),
            [
                "Pamuk", "Quixote", "Rıfat", "Vedat", "Wilde", "Xavier", "Yaşar"
            ]
        );
        assert!(sort_key("ık") < sort_key("ik"));
        assert_eq!(sort_key("Isı"), sort_key("ısı"));
        assert_ne!(sort_key("Isı"), sort_key("İsi"));
    }

    #[test]
    fn the_queue_keeps_its_order_past_its_inline_slots() {
        // The inline slots hold what one character gives the key, a
        // separator and the characters it stores, and no character stores
        // more than seven (the longest, "㌖", stores the six of "キロメートル").
        // So the spill is tried directly.
        let longest = (char::MIN..=char::MAX)
            .map(|c| sort_key_chars(c.encode_utf8(&mut [0; 4]), CaseRule::Turkish).count())
            .max();
        assert_eq!(longest, Some(6));
        assert_eq!(sort_key("㌖"), "キロメートル");
        let mut pending = Pending::default();
        let letters: Vec<char> = ('a'..='l').collect();
        for &letter in &letters {
            pending.push(letter);
        }
        let popped: Vec<char> = core::iter::from_fn(|| pending.pop()).collect();
        assert_eq!(popped, letters);
        pending.push('x');
        assert_eq!(pending.pop(), Some('x'));
        assert_eq!(pending.pop(), None);
    }

    #[test]
    fn a_ligature_of_another_script_is_one_character_of_the_key() {
        // U+FDFA decomposes to eighteen Arabic characters and spaces; as a
        // letter of another script it keeps its own code point.
        assert_eq!(sort_key("a\u{FDFA}b"), ":\u{FDFA};");
        assert_eq!(compare("a\u{FDFA}b", "a\u{FDFA}c"), Ordering::Less);
        assert_eq!(sort_key("㎯"), "O:>P2");
    }

    #[test]
    fn the_place_after_a_prefix_is_the_iterators_own() {
        for prefix in [
            "", "a", "a ", "a  ", "a b", "a ´", "a´", " ", "´", "a\u{a0}", "a -", "- a", "ª ",
        ] {
            for rule in [CaseRule::Turkish, CaseRule::Unicode] {
                let mut chars = sort_key_chars(prefix, rule);
                chars.by_ref().for_each(drop);
                assert_eq!(
                    Place::after(prefix, rule),
                    chars.place,
                    "{prefix:?} {rule:?}"
                );
            }
        }
    }
}
