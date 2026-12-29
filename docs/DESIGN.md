# Design

What the crate does, in what order, and why each rule is the way it is.
The rustdoc on each function states its contract; this document holds the
reasoning that would otherwise be repeated on every one of them.

## The problem the crate exists for

Turkish has four letters where English has two: `I` is the capital of the
dotless `ı`, and `İ` is the capital of `i`. Unicode's default case mapping,
which `str::to_lowercase` implements, is language-blind: it turns `I` into
`i` and `İ` into `i` + U+0307 (a combining dot above). Any program that
lowers Turkish text that way loses the difference between `ısı` (heat) and
`isi` (soot), indexes `İSTANBUL` under `i̇stanbul`, and sorts `Çalıkuşu`
after `Zeki`.

ICU4X (`icu_casemap`) and `focaccia` map and fold with the Turkic rules,
and ICU4X's `icu_collator` writes sort keys, though ones it says to
presume invalidated by any CLDR, Unicode or ICU4X update. None of them
offers what a program that stores Turkish text needs on top of that: a
search fold with a byte map back to the original spelling, a sort key that
changes only when a breaking release says so, name tokenizing with joined
initials, and the small jobs (suffixes, numbers, dates) that come with
writing Turkish. This crate does those, and keeps the two outputs that get
stored (the search fold and the sort key) as the Stability section below
describes.

## One pipeline for every fold

`lowercase`, `search_fold`, the `FoldOptions` variants and the sort key all
run the same per-character pipeline on the NFC form of the text:

1. **The dot after i.** A combining dot above (U+0307) directly after a
   plain `i` or an `İ` is dropped. It is the residue of a language-blind
   lower case (`"İ".to_lowercase()` is `i` + U+0307), not a letter; text
   that went through such a lower case before reaching the crate folds the
   same as text that did not. A dot after `ı` is kept: nothing produces it
   by accident, and dropping it would change `ı̇` into a different word.
2. **Other combining marks** are dropped when `strip_marks` is on. After
   NFC, a mark that is still separate is one that has no composed form with
   its base (`s` + U+0331), or one that another mark holds apart from it
   (`i` + U+0307 + U+0300); it is noise from a PDF or an OCR pass more often
   than a letter.
3. **The Turkish lower case.** `I` becomes `ı`, `İ` becomes `i`, and every
   other character takes the Unicode default mapping, character by
   character. The per-character mapping is deliberate: it keeps the byte
   map exact and the output of a character independent of its neighbours,
   which is what lets the comparisons skip a common prefix. The one visible
   consequence is Greek: a final sigma is lowered to `σ`, not `ς`, as
   `str::to_lowercase` would do with its context rule.
4. **The i merge.** With `merge_dotless_i`, `ı` becomes `i`.
5. **Accents.** `Accents::Keep` leaves every letter; `Accents::FoldForeign`
   folds letters that are not Turkish letters of their own (`â` to `a`, `é`
   to `e`, `ß` to `ss`, `ə` to `e`, `ﬁ` to `fi`) through a short table and
   the compatibility decomposition; `Accents::FoldAll` also folds `ç ğ ı ö
   ş ü` to `c g i o s u`. A letter with neither an accent nor an entry in
   the table stays, `ŋ` and `ħ` among them.

   Other scripts lose their accents too: `ё` folds to `е`, `ά` to `α`, `أ`
   to `ا`. The same name is written with them and without: Greek capitals
   drop the accent, Russian print leaves the dots off `ё`, and Arabic the
   hamza off `أ`. A composed letter that kept its form would also sort by
   its code point, which lies outside its alphabet: "Ёлка" after "Яблоко",
   "Άλφα" before "Αβγό". Where dropping the mark would be wrong, the
   character keeps its form:
   - Letters that a mark makes another letter: `й`, the voiced kana (`ガ`)
     and Hangul. "йод" is not "иод", and "ガス" (gas) is not "カス" (dregs).
     `й` is the only Cyrillic letter with a mark that the root order of
     CLDR gives a place of its own. The alphabets that have `ў`, `ї`, `ѓ` or
     `ќ` count them as letters as well, but those alphabets do not follow
     the code points anyway: measured against ICU, keeping the letters
     sorts Belarusian worse and helps Ukrainian and Macedonian little.
   - A spacing accent (`´ ¨ ¸ ˘`, the Greek and kana ones). It decomposes
     to a space and a mark; folded that way, "Ankara´da" would become two
     words, so it stays, punctuation as an apostrophe is. A non-whitespace
     character therefore never folds to whitespace, which the comparator's
     prefix skip relies on.
   - The halfwidth sound marks `ﾞ ﾟ`, which decompose to combining marks
     alone, so that "ﾊﾞ" is not "ﾊ".

   A compatibility character folds to the letters it stands for, and those
   follow the same rule: `µ` to `μ`, `ｶ` to `カ`, `ﻣ` to `م`, `⼤` to `大`,
   `㌀` to `アパート`, `㉮` to `가`. A symbol like `⼤` is not a letter and
   would drop out of the key and the words if it kept its form.

   Folding a character twice gives what folding it once gives; a unit test
   checks that for every character. Three kinds of letter still do not meet
   their own capitals: the Greek final `ς` (`Σ` lowers to `σ`), the Greek
   letters with an iota subscript (the capital of `ᾳ` is `ΑΙ`), and nine old
   Cyrillic letter forms (U+1C80 to U+1C88).

The order matters. The dot rule runs before lowering because it looks at
the *source* character (`i` or `İ`), and lowering before the merge so that
`I` (which lowers to `ı`) merges too. Accent folding comes last, on
lower-case characters; the case-preserving `accent_fold` and `ascii_fold`
are a pass of their own over the same rule and the same table, which holds
both cases.

The output is NFC except in one corner, kept on purpose: a combining mark
that did not compose with the letter before it may compose once the fold
has changed that letter or removed what stood between them. `İ` + U+0308
lowers to `i` + U+0308, which NFC composes into `ï`; `H` + U+0331 lowers
to `h` + U+0331, which composes into `ẖ` (there is no capital with that
mark); `ı` + U+0307 folds, with the merge, to `i` + U+0307, which the dot
rule drops; and the dot rule does the same to the mark after the dot:
`i` + U+0307 + U+0300 loses its dot and leaves `i` + U+0300, which
composes into `ì`. So folding such output again changes it. The fold's
output is stored (a full-text index is built from it, and `ı` + U+0307
folding to `i` + U+0307 is one of its fixed test vectors), so recomposing
now would change the key of such text under the stability promise. No
real text has been seen to contain it; a caller that needs NFC output
calls `nfc` on it. `uppercase` and `titlecase`, which nothing stores, do
recompose after a letter that expands (`ß` + U+0327 is `SŞ` in upper
case); the title case of a ligature followed by a mark (`ﬁ` + U+0307)
still lands on an `i` + U+0307 that the next pass drops, the same corner
from the other side.

### Why `ı` merges in search and `ş` stays

The search fold (`FoldOptions::SEARCH`) merges `ı` into `i` and keeps `ç ğ
ö ş ü`. The asymmetry is the point:

- Text capitalised under a non-Turkish locale ("ISTINAF", "IĞDIR" typed in
  caps lock on an English layout) and queries typed without a Turkish
  keyboard have already lost the difference between the two i's. There is
  no way to recover it, so the index and the query meet by merging. The
  price is that pairs like "sınır" and "sinir" fold alike; in legal and
  bibliographic text that pair is rare and the gain is large.
- `ş`, `ç`, `ğ`, `ö`, `ü` have no such ambiguity in the *index* side: a text
  written with them keeps them. Folding them would make "şahin" match
  "sahin" at the cost of making every search a little noisier. A user who
  types "sahin" without the Turkish letter gets the ASCII fold
  (`FoldOptions::ASCII`), which is what name similarity uses.

`tests/fold.rs` holds the fixed vectors of this rule and a differential
test against the plain model in `tests/model/mod.rs`.

### The byte map

Folding changes byte offsets: a capital `I` is one byte and the `ı` it
becomes is two; a dropped mark is two bytes and nothing. A match found in
the folded text cannot be cut from the original with its own offsets, so
`lowercase_with_map` and `search_fold_with_map` return an `OffsetMap`: one
entry per byte of the folded text, holding the byte at which the character
that produced it starts in the original, plus a final entry equal to the
original's length. `original_slice(original, start, end)` gives every
character that produced one of the folded bytes `start..end`, whole, and
clamps, so it never panics. A character that folded to several (`ß` to
`ss`) or to a longer one (`I` to `ı`) is therefore in every range that
touches it: a search for "stras" in "Straße" marks "Straß", and one for "e"
in "œuvre" marks the "œ". The alternative, to give such a character to one
range only, makes ranges that meet in the folded text meet in the original,
but then a match can come out empty. A caller that shows a text with its
matches marked cuts the original at the ranges of the matches, not at a
second set of folded offsets.

A character that produces no output has no entry; the range of the
character before it runs over it, so a dropped mark goes with its letter.
The whole range maps back to the original less any characters dropped before
the first one that produced output. The map does not normalize: the offsets
must point into the text as the caller holds it. A caller that wants NFC
matching normalizes first and keeps the NFC text as the original.

## The sort key

A database compares text by bytes. Teaching it a collation ties the file to
one program (an index on a collation only that program registers makes
every write from another connection fail), so the order is computed in the
program and stored. `sort_key` turns text into a string whose plain byte
order is the Turkish alphabet's order:

- The characters that have a place in the order are listed in `ORDER`:
  the word separator, the ten digits, then the Turkish alphabet with `q w
  x` where Latin puts them (`" 0123456789abcçdefgğhıijklmnoöpqrsştuüvwxyz"`).
- A character's rank is its position in `ORDER`, and rank `r` is stored as
  the character `r` places above `/` (U+002F). The stored characters run in
  one contiguous ascending range, `/`, `0` to `9`, `:` to `Y`, so a byte
  comparison of two keys compares ranks. The digits store as themselves,
  which keeps a key readable in a database browser: `sort_key("Çalıkuşu")`
  is `=:HDGSQS`.
- The text is folded first with the sort key's own rule: lower case by
  `CaseRule` (Turkish: `I` is `ı`; Unicode: `I` is `i`, for a title known to
  be English), and `Accents::FoldForeign`, so that "café" sorts as "cafe"
  while `ç ğ ı ö ş ü` keep their own places.
- Any run of whitespace is one separator, which sorts before every
  character, so "Kar Tanesi" sorts before "Karakol". A separator before the
  first character or after the last would only tell apart text that differs
  by a space, so none is stored there. Other punctuation and all marks are
  dropped, the spacing accents included: "Ankara´da" sorts as "Ankara'da".
- A letter or digit of another script keeps its own code point, which is
  above every stored character, so such text sorts after the Latin text in
  code point order, deterministically. Its accents fold away first, which
  is what keeps Greek and Russian in the order of their alphabets.

`compare` walks the same key characters for two texts without building
either key (`SortKeyChars`), which is what an in-memory sort wants. ASCII
text takes a byte loop in both.

`tests/sort_key.rs` holds the fixed vectors of every rule above and a
differential test against the plain model in `tests/model/mod.rs`.

## Title case

`titlecase` raises the first letter of every word. Two things look like a
word and hold more capitals than one:

- **A dotted abbreviation**: "T.C.", "A.Ş.", "Ltd.Şti.". A full stop alone
  does not tell it. TDK writes the suffix of such an abbreviation without an
  apostrophe ("No.lu", "vb.leri"), and a web address has full stops too. So
  a part has a capital after an initial, which no suffix follows directly
  ("T.C.", "A.Yılmaz"), and otherwise only when the rest of the word is an
  abbreviation to its end, with a full stop or an initial there.
- **A Roman numeral**: "II. Dünya Savaşı", "XIX. Yüzyıl". It counts as a
  number: it starts no word, and an apostrophe after it opens a suffix. Only
  capitals `I`, `V` and `X` make one. They number centuries, rulers, volumes
  and months, and no Turkish word consists of them. With `L`, `C`, `D` and
  `M`, "MI" (the question particle in capitals) and "XL" would be numerals.

An abbreviation without full stops is lowered like a word. In a text that is
all capitals only the missing vowel would tell "TBMM" from "ANKARA", and
"DR", "LTD" and "SN" miss theirs too.

## Suffixes

`attach` needs to know how a name is said at its end. It reads the name from
there: a number, a unit after a number, a Roman numeral, an abbreviation
that is spelled out, or else the word as it is written. The rules of TDK
settle most of that. Three answers rest on rules of this crate, which can be
wrong. They were measured against the word forms of a Turkish spelling
dictionary, 1.35 million of them.

- **Possessives.** "Asliye Hukuk Mahkemesi" and "Kayseri" both end in an
  `i`, but the first is a possessive and takes its suffixes with an `n`:
  "Mahkemesi'ne", "Kayseri'ye". Most possessives show in their form: `-sı`
  after a vowel it agrees with (so not "Hulusi" or "Karasu"), a softened `k`
  ("Müdürlüğü"), `-ları`, and the endings `-oğlu` and `-yonu` ("İmamoğlu",
  "Komisyonu"). In the dictionary 75,000 forms end in one of the first three,
  and hardly twenty of them are nouns that end so by themselves ("Cumartesi",
  "Doğu"); those are exceptions in the code. The possessive of a noun that
  ends in another consonant looks like any name in a high vowel: "Kurulu" and
  "Merkezi" like "Kutlu" and "Remzi". Only a list of nouns could tell them
  apart. It would never be complete, and every program that calls `attach`
  would carry it, so there is none: such a name takes the suffix of a plain
  vowel. Nor does the form tell a foreign name apart that ends like a
  possessive: "Tbilisi" takes the `n` too, which 0.1 did not give it. For
  both, `SuffixOptions::possessive` lets the caller say which it is.
- **Capitals.** "TBMM" is spelled out, "NATO" is read. Spelled out is what
  has no vowel, what starts or ends in consonants that no word does, and two
  letters. The common words and surnames of two are read as such where they
  go on a name ("TÜRK-İŞ", "Ahmet ÖZ") and spelled out elsewhere, since an
  abbreviation may look the same: "AK" is a law in "1136 sayılı AK", as "AY"
  is the constitution in "1982 AY". Two consonants may start a word:
  loanwords do ("GRUP"), and TDK reads "RTÜK" and "CMUK" as words. Of 370,000
  words of the dictionary written in capitals, 114 take another suffix than
  they do in small letters, 26 of them the words of two; in 0.1 there were
  3,073.
- **The letter K.** Its name is "ke" for TDK, which writes "TDK'nin", and
  "ka" for most speakers and in most legal texts ("TCK'nın"). The default
  follows TDK, as the rest of the module does, and
  `SuffixOptions::read_k_as_ka` the speakers.

The apostrophe follows usage in two places where TDK writes none: after the
full stop of "A.Ş.", and after the name of an institution. TDK's own rule
sets a place or a law apart from an institution ("Çanakkale Boğazı'nın",
"Türk Dil Kurumundan"), which would take a dictionary to follow.

## Fast paths

Every public fold checks `str::is_ascii` first (one vectorised pass). ASCII
text is NFC by definition and has no marks or accents, so:

- `lowercase` of ASCII text with no capital is borrowed; with capitals but
  no `I` it is `to_ascii_lowercase`; with an `I`, what stands between two of
  them is copied whole, and all of it lowered in one pass.
- `search_fold` of ASCII text is exactly `to_ascii_lowercase`, since `I`
  merges to `i`.
- `sort_key` of ASCII text is a byte loop over a rank table.
- `eq_ignore_case` and `cmp_ignore_case` of two ASCII texts compare bytes.

Non-ASCII text goes through the NFC quick check (borrowed when already
composed, which Turkish text almost always is) and then through the
pipeline, which borrows the text when no character changes: one loop looks
for the first that does, and only then a second one allocates, copies the
prefix and maps the rest. The letters of the Turkish alphabet map by a
`match`; only the others are looked up in the case table of `core`, a search
that would double the time of a fold of Turkish text.

Two texts below U+0300 are compared by what follows their common prefix,
which is found sixteen bytes at a time. Nothing in such text composes and
each character lowers to one, so the case-insensitive comparison reads the
rest character by character.

The comparator and the case-insensitive comparison never allocate for
ordinary text; the sort key's streaming iterator keeps an inline queue of
eight characters, more than any character gives the key (six at most, the
"キロメートル" of "㌖", which a unit test checks over every character), with
a spill to a `Vec` should a later Unicode version give more.

Two titles in a list mostly part with two different letters, and then the
letters decide: each is one character of the key, whatever stands before
them. Where something else comes first, a space, punctuation, an accented
letter or the end of a text, `compare` resumes both key iterators in the
state the common prefix leaves. That state is read off the prefix's last
characters with the key's own fold, not guessed from their character class,
so the skip cannot disagree with the keys.

`attach` reads a name from its end and stops at the last vowel, so a long
name takes hardly longer than its last word. The last word of a number is
read off its lowest digit that is not zero, without writing the number out.

## What is deliberately not here

- **Consonant softening of common nouns** ("kitap" to "kitabı") and the
  words whose harmony does not follow their spelling ("saat", "Bilal'e"):
  these need a dictionary. `attach` handles proper nouns, numbers and
  abbreviations, where the spelling rules are regular, and `attach_spoken`
  takes the spoken form from the caller for everything else. What `attach`
  knows by heart is closed: the names of the letters, the numbers, the
  common units and the common words of two letters.
- **The possessives that do not show in their form** ("Bakanlar Kurulu"):
  they need a list of nouns (see Suffixes above).
- **Stemming, spelling correction, deasciification** ("sahin" to "şahin"):
  all need a lexicon or a model.
- **Collation beyond the alphabet** (numeric ordering of "10" and "2",
  ignoring a leading "The"): a caller's policy, and a change to the stored
  key.
- **Time zones and date arithmetic**: `Date` is a plain year, month and
  day that knows its weekday and its spellings; `jiff` (behind a feature)
  or any other date crate does the rest.
- **Stop words** ("A.Ş.", "Ltd. Şti.") in name matching: a domain list,
  kept by the caller and applied to the crate's words.

## Dependencies

- `unicode-normalization` is the only required dependency: NFC
  composition is the first step of every fold, and the compatibility
  decomposition is what accent folding is built on. `core` has the case
  tables but not the normalization tables. The crate is `no_std` with
  `alloc`, which keeps this crate `no_std` too.
- `serde` (optional) derives `Serialize` and `Deserialize` for the option
  and date types, for programs that keep fold settings or dates in
  configuration. `Date` alone reads its fields by hand, through the same
  check as `Date::from_parts`, so that no deserialized date is invalid.
- `jiff` (optional) converts between this crate's `Date` and `Weekday` and
  jiff 1's, for programs that keep their dates in jiff. Cargo treats jiff
  0.2 and jiff 1 as two crates whose types do not mix. A feature for each
  would carry every conversion twice, so the crate follows one jiff and
  moves to the next with a breaking release: abece 0.1 is for jiff 0.2,
  0.2 for jiff 1.
- `criterion`, `icu_casemap`, `icu_collator`, `icu_locale_core`,
  `focaccia`, `proptest` and `serde_json` are development dependencies:
  the benchmark competitors, the property tests and the serde format
  tests. None reaches a user of the crate.

## Stability

The output of `search_fold` with any `FoldOptions`, and of `sort_key`, is
made to be stored (a full-text index, an indexed column), so it changes
only in a breaking release (0.1 to 0.2; after 1.0, 1 to 2), with the change
log naming what moved and what did not. An index or a key built with one
release reads correctly with every later one until a change log says
otherwise; a breaking release that leaves both outputs alone says that too,
so that a program can upgrade without rebuilding. The other functions may
gain cases and fix mistakes in minor releases.

Both outputs also rest on Unicode's data, the case mappings in `core` and
the decompositions in `unicode-normalization`, which move with the compiler
and with `cargo update`. A character that a later Unicode version adds, or
gives a new case partner, can fold or sort differently after such an
upgrade. Unicode never changes the decomposition of a character it already
has, and the letters of Turkish do not move, so what a Turkish index holds
stays put. ICU's keys can move with a Unicode version too, and with any
CLDR or ICU4X release besides.
