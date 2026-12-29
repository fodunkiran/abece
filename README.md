# abece

Turkish text handling for Rust: case mapping with the dotted and dotless i,
folding for search, the order of the Turkish alphabet as a key a database
can index, and the small jobs around them (suffixes, numbers and dates in
words). `no_std` with `alloc`, one required dependency, no `unsafe`.

```rust
use abece::prelude::*;
use abece::suffix::{Suffix, attach};

// Rust's own lower case is language-blind: "I" becomes "i", "İ" becomes "i̇".
assert_eq!(lowercase("IŞIK İSTANBUL"), "ışık istanbul");
assert_eq!(uppercase("ışık istanbul"), "IŞIK İSTANBUL");
assert_eq!(titlecase("ışık istanbul"), "Işık İstanbul");

// The search fold: every spelling of a word meets the same key.
assert_eq!(search_fold("ISTANBUL"), search_fold("İstanbul"));
assert_eq!(search_fold("ŞAHİN Çağrı"), "şahin çağri");

// The Turkish alphabet's order, as a key a plain byte comparison sorts correctly.
let mut names = ["Şule", "Sinan", "Çetin", "Cem", "Işık", "İnci"];
names.sort_by_cached_key(|n| sort_key(n));
assert_eq!(names, ["Cem", "Çetin", "Işık", "İnci", "Sinan", "Şule"]);

// Suffixes with the apostrophe, vowel harmony and the buffer letters.
assert_eq!(attach("Ayşe", Suffix::Genitive), "Ayşe'nin");
assert_eq!(attach("İstanbul", Suffix::Locative), "İstanbul'da");
assert_eq!(attach("2026", Suffix::Dative), "2026'ya");
assert_eq!(attach("Adalet Bakanlığı", Suffix::Dative), "Adalet Bakanlığı'na");
```

## What is here

| Area | Functions | Notes |
|---|---|---|
| Normalization | `nfc`, `is_nfc` | The first step of every fold; borrowed when already composed, ASCII never scanned |
| Case | `lowercase`, `uppercase`, `titlecase`, `eq_ignore_case`, `cmp_ignore_case` | `I` is the capital of `ı`, `İ` of `i`; `Cow` return, borrowed when nothing changes; title case keeps "T.C.", "A.Ş." and "XIV." |
| Search fold | `search_fold`, `search_fold_with`, `FoldOptions`, `Accents` | `ı` merged into `i`, `ç ğ ö ş ü` kept; switches for the merge, accents and marks |
| Accent fold | `accent_fold`, `ascii_fold` | Case-preserving: `Kâğıt` to `Kağıt`; `Çağrı` to `Cagri` |
| Byte map | `lowercase_with_map`, `search_fold_with_map`, `fold_with_map`, `OffsetMap` | A match in the folded text, cut from the original in its own spelling |
| Order | `sort_key`, `sort_key_in`, `compare`, `compare_in`, `CaseRule` | A storable key whose byte order is the alphabet's; a comparator that builds no key |
| Words | `words`, `tokenize`, `tokenize_stems`, `join_initials`, `WordOptions` | Name matching: "DENİZ GIDA LTD.ŞTİ." is `deniz gida ltd sti`, "A.Ş." is `as` |
| Letters | `letters::is_vowel`, `is_back_vowel`, `is_voiceless_consonant`, `ALPHABET`, … | The 29 letters and their classes |
| Suffixes | `suffix::attach`, `attach_with`, `attach_spoken`, `Harmony`, `Suffix` | Proper nouns, numbers, units and abbreviations: "Asliye Hukuk Mahkemesi'ne", "TBMM'ye", "TRABZON'a", "1.000'e", "13.00'te", "5 kg'a", "m²ye", "4/c'ye", "Ahmetler" |
| Numbers | `number::to_words`, `to_words_signed`, `ordinal` | "iki bin yirmi altı", "dördüncü" |
| Dates | `date::Date`, `Month`, `Weekday`, `DateStyle`, `format_range`, `RangeStyle` | "25 Temmuz 2026 Cumartesi", "19–25 Ekim 2026", "20 Temmuz – 31 Ağustos 2026"; `Month::from_name` reads "AĞUSTOS" or "agu" |

Features: `std` (default; the crate itself needs only `alloc`), `serde`
(derives on the option and date types), `jiff` (conversions from and to
jiff 1's `civil::Date` and `Weekday`; for jiff 0.2, use abece 0.1).

## Why not ICU4X or focaccia

Both do Turkic case mapping well, and the benchmarks below compare against
them. What they do not offer is the rest of the job:

- **A search fold with a byte map.** A full-text index stores folded text
  and a result page shows the original; `search_fold_with_map` returns the
  offsets that connect the two. ICU4X's `fold_turkic_string` folds; it
  cannot say where a match came from.
- **A sort key that stays put.** `icu_collator` writes sort keys too, but
  as bytes that ICU4X says to presume invalidated by any CLDR, Unicode or
  ICU4X update, with no promise to keep the old algorithm. `sort_key` is a
  string (ASCII for Latin and Turkish text) whose plain byte order is the
  Turkish alphabet's, stored once in an ordinary text column and indexed,
  and its output is covered by the stability promise below.
- **The search fold's rule.** Merging `ı` into `i` while keeping `ş` apart
  from `s` is not a Unicode operation; it is a choice about how people type
  Turkish on the wrong keyboard (see [docs/DESIGN.md](docs/DESIGN.md)).
- **Words, suffixes, numbers, dates**, which no Unicode library covers.
- **Size.** ICU4X carries its own data tables for every locale; this crate
  carries `unicode-normalization` and a few match statements.

For plain language-aware case mapping across many languages, ICU4X is the
right tool; for a Turkic-aware `casecmp`, focaccia. This crate is for
programs whose text is Turkish.

## Stability promise

The output of `search_fold` (with any `FoldOptions`) and of `sort_key` is
made to be stored, so it changes only in a breaking release (0.1 to 0.2;
after 1.0, 1 to 2), whose change log says what moved and what did not. An
index or a key column built with one release reads correctly with every
later release until a change log says otherwise.

Both outputs also rest on Unicode's data, the case mappings in `core` and
the decompositions in `unicode-normalization`: a character that a later
Unicode version adds, or gives a new case partner, can fold or sort
differently once the compiler or `unicode-normalization` moves to that
version. Unicode never changes the decomposition of a character it already
has, and the letters of Turkish do not move.

The promise is tested, not just stated: `tests/model/` holds a plain,
character-at-a-time model of each stored output, and `tests/fold.rs`,
`tests/words.rs` and `tests/sort_key.rs` run the crate against the models
on thousands of generated strings, so an optimisation that moves a byte
fails the build.

## Performance

Every fold checks for ASCII first and takes a byte loop; non-ASCII text
goes through the NFC quick check and a pipeline that borrows the text
until the first character that changes. Turkish letters map by a `match`,
without a search in the Unicode tables. The comparator and the
case-insensitive comparison allocate nothing for ordinary text.

Measured with `cargo bench` (criterion) on the author's machine, an
x86-64 desktop, Rust 1.99; lower is better. Inputs: a short ASCII title
(49 B), a Turkish one (52 B), and four kilobytes each of everyday English
and Turkish prose that repeats nothing. `compare` gets two texts that differ
in their last character and, in the last column, neighbours in a sorted list
of titles.

| `lowercase` | ASCII title (49 B) | Turkish title (52 B) | English 4 KiB | Turkish 4 KiB |
|---|---|---|---|---|
| abece | 38.9 ns | 145 ns | 1.58 µs | 7.21 µs |
| std | 34.1 ns | 129 ns | 172 ns | 14.3 µs |
| icu_casemap | 614 ns | 677 ns | 47.6 µs | 43.9 µs |

| `uppercase` | ASCII title (49 B) | Turkish title (52 B) | English 4 KiB | Turkish 4 KiB |
|---|---|---|---|---|
| abece | 69 ns | 158 ns | 5.81 µs | 5.57 µs |
| std | 33.9 ns | 143 ns | 10.5 µs | 14.8 µs |
| icu_casemap | 654 ns | 660 ns | 47.8 µs | 44.2 µs |

| `titlecase` | ASCII title (49 B) | Turkish title (52 B) | English 4 KiB | Turkish 4 KiB |
|---|---|---|---|---|
| abece | 183 ns | 193 ns | 11.8 µs | 13.1 µs |

| `eq_ignore_case` | ASCII title (49 B) | Turkish title (52 B) | English 4 KiB | Turkish 4 KiB |
|---|---|---|---|---|
| abece | 122 ns | 174 ns | 11.7 µs | 13 µs |
| focaccia | 616 ns | 818 ns | 76 µs | 68.4 µs |
| std-lowercase-eq | 221 ns | 364 ns | 12.6 µs | 28 µs |

| `search_fold` | ASCII title (49 B) | Turkish title (52 B) | English 4 KiB | Turkish 4 KiB |
|---|---|---|---|---|
| abece | 35.5 ns | 132 ns | 170 ns | 6.73 µs |
| icu_casemap-fold_turkic | 549 ns | 582 ns | 42.7 µs | 41.1 µs |

| `folds` | ASCII title (49 B) | Turkish title (52 B) | English 4 KiB | Turkish 4 KiB |
|---|---|---|---|---|
| ascii-options | 36.1 ns | 181 ns | 171 ns | 11.8 µs |
| search_fold_with_map | 66 ns | 182 ns | 739 ns | 10.7 µs |
| accent_fold | 9.04 ns | 32.9 ns | 43.3 ns | 4.19 µs |
| words | 513 ns | 489 ns | 35.8 µs | 35.3 µs |

| `sort_key` | ASCII title (49 B) | Turkish title (52 B) | English 4 KiB | Turkish 4 KiB |
|---|---|---|---|---|
| abece | 83.1 ns | 408 ns | 5 µs | 39.6 µs |

| `compare` | ASCII title (49 B) | Turkish title (52 B) | English 4 KiB | Turkish 4 KiB | sorted titles |
|---|---|---|---|---|---|
| abece | 15.8 ns | 17.6 ns | 336 ns | 330 ns | 54.3 ns |
| icu_collator | 67.5 ns | 64.9 ns | 995 ns | 967 ns | 104 ns |
| str-cmp | 2.95 ns | 4.27 ns | 50.2 ns | 48.7 ns | 4.39 ns |

| `sort-1000-titles` | time |
|---|---|
| abece-compare | 588 µs |
| abece-sort_key-cached | 553 µs |
| icu_collator | 848 µs |

| `attach` | "Ayşe" | "Mustafa Kemal Atatürk" | "Ankara 3. Asliye Hukuk Mahkemesi" | "TBMM" | "2026" | "5 kg" |
|---|---|---|---|---|---|---|
| abece | 60 ns | 89.3 ns | 90 ns | 73.1 ns | 71.4 ns | 61.6 ns |

Run `cargo bench` for the numbers on your machine; `benches/` compares
against `str::to_lowercase`, `icu_casemap` (locale `tr`), `focaccia`'s
Turkic fold and `icu_collator` (locale `tr`).

## Design and limits

[docs/DESIGN.md](docs/DESIGN.md) describes the folding pipeline and its
order, why `ı` merges in search while `ş` stays, the sort key's encoding,
and what is deliberately left out: anything that needs a dictionary
(consonant softening of common nouns, stemming, deasciification) and
anything that is a caller's policy (numeric collation, stop words).

## Minimum supported Rust version

1.85 (edition 2024). The development dependencies need 1.88.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this crate by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
