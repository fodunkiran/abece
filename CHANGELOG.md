# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
The output of `search_fold` (with any `FoldOptions`) and of `sort_key` is
part of the public contract: a change to either is a breaking change.

## [Unreleased]

## [0.2.0] - 2026-12-30

`search_fold` with the default options (`FoldOptions::SEARCH`) and
`lowercase` give the same output as in 0.1: a search index built with the
default fold stays valid. `sort_key`, the accent folds (`accent_fold`,
`ascii_fold`, `Accents::FoldForeign` and `FoldAll`) and `words` changed only
for text that holds one of these, and keys and indexes of such text are to
be rebuilt:

- a spacing accent (`´ ¨ ¸ ˘` and the like);
- `ə`, an `æ` or `ø` with an accent (`ǽ`, `ǿ`), a raised or lowered letter
  that stands for one of these (`ᵊ`, `ᴭ`), or the mathematical `𝚤`;
- the Cyrillic `й`, a kana with a sound mark (`ガ`), Hangul, or a
  compatibility character that stands for one of the last two (`㌀`, `㉮`);
- a halfwidth sound mark (`ﾞ ﾟ`).

`sort_key_in` with `CaseRule::for_language` also changed for the tags
listed below.

### Changed

- The `jiff` feature converts from and to jiff 1's `civil::Date` and
  `civil::Weekday` instead of jiff 0.2's. Cargo treats the two as different
  crates, so this is a breaking change; a program on jiff 0.2 stays on
  abece 0.1.
- A spacing accent (`´ ¨ ¯ ¸ ˘ ˙ ˚ ˛ ˜ ˝`, the Greek tonos and its kin, the
  kana `゛ ゜`) is punctuation in every fold: `accent_fold`, `ascii_fold`
  and `Accents::FoldForeign` and `FoldAll` leave it as it is instead of
  turning it into a space, and `sort_key` drops it like an apostrophe
  ("Ankara´da" sorts as "Ankara'da", no longer as "Ankara da"). The few
  that are letters by category, the Greek `ͺ` and the Arabic spacing
  harakat, keep their form as letters of another script. `words` with
  `drop_apostrophe_suffix` now drops the suffix after `´` as after `'`.
  Stored output.
- `ə` folds to `e` in the same folds, in `sort_key` and in `words`, as
  Turkish writes it: "Məmmədov" meets "Memmedov", and Azerbaijani names
  sort among the `e` words instead of after `z`. `ǽ` and `ǿ` fold on to
  `ae` and `o` (they stopped at `æ` and `ø`), and `𝚤` to `i` wherever `ı`
  does. Stored output.
- A letter that a mark makes another letter keeps the mark in the same
  folds, in `sort_key` and in `words`: `й` is not `и`, `ガ` is not `カ`, and
  a Hangul syllable no longer comes apart into jamo, which was not NFC. A
  compatibility character that stands for such letters folds to them
  composed: `㌀` to `アパート` (was `アハート`), `㉮` to the syllable `가`.
  Other letters of other scripts lose their accents as in 0.1 (`ё` to `е`,
  `ά` to `α`, `أ` to `ا`); the documentation said they kept them, and now
  says what they do. Stored output.
- The halfwidth sound marks `ﾞ ﾟ` keep their form instead of being
  dropped, so "ﾊﾞｽ" no longer folds and sorts as "ﾊｽ". Stored output.
- `CaseRule::for_language` recognises the ISO 639-2 codes "tur" and "aze",
  and a language code followed by a codeset or a modifier ("tr.UTF-8",
  "tr@euro"; "tr_TR.UTF-8" was recognised already). A tag whose language
  part is empty (".UTF-8", "@euro") now counts as no language, which reads
  `I` by the Turkish rule.
- `format_range` writes a range within one month with the month once:
  "19–25 Ekim 2026" instead of "19 Ekim – 25 Ekim 2026". The old form is
  `format_range_with(first, last, RangeStyle::RepeatMonth)`.
- `Accents`, `CaseRule`, `DateStyle` and `Suffix` are `#[non_exhaustive]`,
  so that each can gain a variant in a minor release.
- With the `serde` feature, `Harmony` is written with one field more,
  `possessive`. What 0.1 wrote still reads.
- Case mapping, folds, keys and comparisons are faster, with the same output
  but for the changes listed here. On lines of real Turkish text `lowercase`,
  `uppercase`, `search_fold`, `eq_ignore_case` and `compare` take about half
  the time they took in 0.1, and `sort_key` and `words` about three quarters;
  `titlecase` gains up to a quarter, by the build's settings. The denser a
  text is in Turkish letters and capitals, the more it gains. `attach` takes
  a fifth of the time for a number and about as long as before for a name.
  Text in other alphabets is cased as fast as before and sorted faster.

### Added

- `Month::from_name`: a month from its name or short name, in any case and
  with or without the Turkish letters ("AĞUSTOS", "agustos", "Ağu").
- `RangeStyle` and `format_range_with`, for the two ways of writing a range
  within one month.
- `attach_with`, `Harmony::of_word_with` and `SuffixOptions`, to say of a
  name what its letters leave open. `read_k_as_ka` reads the letter `k` as
  "ka" instead of TDK's "ke": "KVKK'nın", "SGK'ya". `possessive` says whether
  the name ends in a possessive, which its form does not always show:
  "Bakanlar Kurulu'na".
- `Harmony::possessive` and `Harmony::is_possessive`, the same for a
  `Harmony`.
- With the `serde` feature, a field missing from a stored `FoldOptions` or
  `WordOptions` reads as the default's, so that settings stored before a
  switch existed still read. A `fold` inside `WordOptions` that lacks a
  switch takes it from `FoldOptions::SEARCH`.

### Fixed

- `attach`, `attach_spoken`, `suffix_for` and `Harmony` read decomposed
  (NFD) text as composed: "Köln" written `o` + U+0308 takes "'e", not "'a",
  and "TÜBİTAK" decomposed takes the apostrophe before "-lar".
- A name whose form shows the possessive of the third person (`-sı`, `-ğı`,
  `-ları`, `-oğlu`, `-yonu`) takes its suffix with an `n`: "Asliye Hukuk
  Mahkemesi'ne", "Nüfus Müdürlüğü'nde", "Türk Hava Yolları'ndan", "Ekrem
  İmamoğlu'nu" (were "'ye", "'de", "'dan", "'yu"). A foreign name that ends
  the same way takes it as well: "Tbilisi'ne", which was "'ye" and is again
  with `SuffixOptions::possessive(false)`.
- A word in capitals that starts or ends as a loanword does is read as a
  word: "TRABZON'a", "ELEKTRİK'e", "HOLDİNG'e", "GRUP'a" (were spelled out,
  "'ye"), and so are "RTÜK'e" and "CMUK'un", as TDK writes them, and the
  common words and surnames of two letters after a name ("Ahmet ÖZ'e").
- "İİK", "AOÇ", "ÖİB", "EFT", "ERP" and "ALS" are spelled out: "İİK'ye",
  "AOÇ'ye" (were read as words, "'e" and "'a").
- An abbreviation after a hyphen or another sign is read as one: "CHP-MHP'ye",
  "TBMM/SGK'ye" (were "'a"). "TÜRK-İŞ'e" stays.
- A Roman numeral from "II" to "XXXIX" is read as its number: "Cilt IV'e",
  "Ek II'de" (were "'ye", "'da").
- A letter that stands alone at the end, after a digit or a sign or as a
  word of its own, is read by its name: "4/c'ye", "5–b'ye", "5G'ye",
  "20 °C'ye", "Madde 5/b'ye", "Plan b'ye" (were "'a", and "'e" for "Madde
  5/b"), with the apostrophe before the plural. A letter after an
  apostrophe, a combining mark or a spacing accent belongs to its word
  ("McDonald's'a", "Deni̇z'e").
- Quotes and parentheses no longer hide a letter or an abbreviation:
  "“B”'ye", "(SGK)'ye", "“TBMM”'ye" (were "'a").
- The symbol of a unit is read as the unit: "10 km'ye", "30 sn'ye",
  "5 dk'ya", "50 Hz'e" (were "'a"), "220 V'a", "16 A'e", "16 GB'a" (were
  read by the letter's name), and so are the signs `° ₺ $ € £` after a
  number: "100 €'ya", "30°'ye". A symbol that may be something else, such as
  a single letter or capitals alone, needs a number before it. The plural
  takes the apostrophe: "5 kg'lar".
- A suffix after an exponent takes no apostrophe and is read by the
  exponent, as TDK writes it: "120 m²ye", "5 m³e", "6⁴ten" (were
  "120 m²'a", "5 m³'a", "6⁴'dan").
- An abbreviation glued to a number is read as one: "100TL'ye", was "'a".
- A full hour is read by its hour: "13.00'te" and "08:00'de" (were "'da",
  read as "sıfır"). Any number with a dot and two zeros up to "24.00" is
  read the same way, since Turkish writes decimals with a comma.
- A single capital that has no name in the Turkish alphabet (`É`, `Ñ`) is
  read as written: "Plan É'ye", was "'a".
- A number of nineteen or twenty digits that fits in `u64` is read whole:
  "1000000000000000000'un" (bir kentilyon) was "'ın", read as "sıfır".
- `titlecase` keeps the suffix after a number's apostrophe in lower case:
  "2026'da", "5'inci" (were "2026'Da", "5'İnci").
- `titlecase` keeps the capitals of a dotted abbreviation ("T.C.", "A.Ş.",
  "Ltd.Şti.", were "T.c.", "A.ş.", "Ltd.şti.") and of a Roman numeral ("II.
  Dünya Savaşı", "XX'nci", were "Iı.", "Xx'nci"), and raises a name written
  together with its initial ("A.Yılmaz", was "A.yılmaz").
- `uppercase` keeps the dot of the `i` in the ligatures `ﬁ` and `ﬃ`:
  "FİYAT", not "FIYAT", which Turkish reads with a dotless `I`.
- `OffsetMap::original_slice` and `original_range` give every character
  that the folded range touches, whole. A match that ends inside what one
  character folded to takes that character: "stras" in the ASCII fold of
  "Straße" is "Straß", was "Stra".
- `compare` agreed with `sort_key` only up to the spacing accents, and was
  then no total order (`sort_by` may panic on one). Its common-prefix skip
  now reads its state with the key's own fold.
- `tokenize` no longer makes a token of a combining mark with no letter
  before it, such as the variation selector of an emoji or a stray Arabic
  haraka.

## [0.1.0] - 2026-10-27

### Added

- `nfc` and `is_nfc`: canonical composition with a fast path for ASCII and
  for text that is composed already.
- `lowercase`, `uppercase`, `titlecase`: case mapping where `I` is the
  capital of `ı` and `İ` of `i`, borrowing the text when nothing changes.
- `eq_ignore_case` and `cmp_ignore_case`: comparison under the Turkish
  lower case without allocating.
- `search_fold`, `search_fold_with`, `FoldOptions`, `Accents`: the search
  fold (`ı` merged into `i`, `ç ğ ö ş ü` kept) and its switches.
- `accent_fold` and `ascii_fold`: case-preserving accent folds.
- `lowercase_with_map`, `search_fold_with_map`, `fold_with_map`,
  `OffsetMap`: the folds with a byte map back to the original spelling.
- `sort_key`, `sort_key_in`, `compare`, `compare_in`, `CaseRule`, `ORDER`:
  the Turkish alphabet's order as a storable key and as an allocation-free
  comparator.
- `tokenize`, `tokenize_stems`, `join_initials`, `words`, `words_with`,
  `Token`, `WordOptions`: words for matching, with dotted initials joined.
- `letters`: the alphabet, its vowel classes and consonants.
- `suffix`: `attach`, `attach_spoken`, `suffix_for`, `Harmony`, `Suffix`:
  suffixes on proper nouns, numbers (thousands grouped with dots read as
  one number) and abbreviations (dotted initials and single capital
  letters spelled out, the last word of a name deciding) with the
  apostrophe and vowel harmony.
- `number`: `to_words`, `to_words_signed`, `ordinal`: numbers in words.
- `date`: `Date`, `Month`, `Weekday`, `DateStyle`, `format_range`: month and
  weekday names and dates written out.
- Features: `std` (default), `serde`, `jiff`.

[Unreleased]: https://github.com/fodunkiran/abece/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/fodunkiran/abece/releases/tag/v0.2.0
[0.1.0]: https://github.com/fodunkiran/abece/releases/tag/v0.1.0
