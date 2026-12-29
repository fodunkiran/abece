//! Suffixes on proper nouns, numbers and abbreviations: the apostrophe,
//! vowel harmony and the buffer letters, as the spelling rules of the
//! Turkish Language Association (TDK) write them.
//!
//! "Ayşe'nin", "İstanbul'da", "Furkan'a", "2026'da", "TBMM'ye", "5 kg'a":
//! the suffix listens to how the word *sounds* at its end, its last vowel
//! (back or front, rounded or not) and its last sound (a vowel, a voiceless
//! consonant, or another consonant). [`Harmony`] is that analysis;
//! [`attach`] applies it with the apostrophe the rules put between a proper
//! noun and its inflectional suffix. A name that ends in a possessive takes
//! its suffix with an `n`: "Asliye Hukuk Mahkemesi'ne".
//!
//! What is *not* done here, because it needs a dictionary: consonant
//! softening of common nouns ("kitap" to "kitabı"), which proper nouns do
//! not show in writing anyway ("Ahmet'i", "Zonguldak'a"); the few words
//! whose harmony does not follow their spelling ("saat", "Bilal'e",
//! "Google'a"); and loanwords read differently from how they are written.
//! For those, [`attach_spoken`] takes the spoken form from the caller. Nor
//! is every possessive known by its form ("Bakanlar Kurulu"); for the others,
//! see [`SuffixOptions::possessive`].

use alloc::string::String;
use alloc::vec::Vec;
use unicode_normalization::char::is_combining_mark;

use crate::fold::{fold_foreign_lower, is_spacing_accent};
use crate::letters::{
    is_back_vowel, is_letter, is_rounded_vowel, is_voiceless_consonant, is_vowel, lowercase_char,
    turkish_lower,
};
use crate::nfc::nfc;
use crate::number::{last_word_of, last_word_of_roman};
use crate::possessive::ends_in_possessive;
use crate::token::is_apostrophe;

/// A suffix that attaches to a noun.
///
/// More suffixes may come in a minor release, so a `match` on this type
/// needs a wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum Suffix {
    /// `-lar` / `-ler`. On a proper noun, written without the apostrophe
    /// ("Ahmetler"); on a number, a unit or an abbreviation, with it
    /// ("1990'lar").
    Plural,
    /// `-(n)ın` / `-(n)in` / `-(n)un` / `-(n)ün`: "Ayşe'nin", "İstanbul'un".
    Genitive,
    /// `-(y)a` / `-(y)e`: "Ayşe'ye", "Furkan'a"; `-na` / `-ne` after a
    /// possessive: "Atatürk Caddesi'ne".
    Dative,
    /// `-da` / `-de`, `-ta` / `-te` after a voiceless consonant:
    /// "İstanbul'da", "Sinop'ta"; `-nda` / `-nde` after a possessive:
    /// "Kuşadası'nda".
    Locative,
    /// `-dan` / `-den`, `-tan` / `-ten` after a voiceless consonant:
    /// "Ankara'dan", "Zonguldak'tan"; `-ndan` / `-nden` after a possessive:
    /// "Türk Hava Yolları'ndan".
    Ablative,
    /// `-(y)ı` / `-(y)i` / `-(y)u` / `-(y)ü`: "Ayşe'yi", "İstanbul'u"; `-nı`
    /// / `-ni` / `-nu` / `-nü` after a possessive: "Avrupa Birliği'ni".
    Accusative,
    /// `-(y)la` / `-(y)le` (the clitic "ile"): "Ayşe'yle", "Furkan'la".
    Instrumental,
    /// `-daki` / `-deki`, `-taki` / `-teki`: "İstanbul'daki", "Sinop'taki";
    /// `-ndaki` / `-ndeki` after a possessive: "Kuşadası'ndaki".
    LocativeRelative,
}

/// How a word sounds at its end, and whether it ends in a possessive: what a
/// suffix listens to.
///
/// ```
/// use abece::suffix::{Harmony, Suffix};
///
/// let ayse = Harmony::of("Ayşe");
/// assert!(!ayse.is_back() && !ayse.is_rounded() && ayse.ends_with_vowel());
/// assert_eq!(ayse.suffix(Suffix::Genitive), "nin");
///
/// let sinop = Harmony::of("Sinop");
/// assert!(sinop.is_back() && sinop.is_rounded() && sinop.ends_voiceless());
/// assert_eq!(sinop.suffix(Suffix::Locative), "ta");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Harmony {
    back: bool,
    rounded: bool,
    ends_with_vowel: bool,
    ends_voiceless: bool,
    // Not there in what 0.1 stored.
    #[cfg_attr(feature = "serde", serde(default))]
    possessive: bool,
}

impl Harmony {
    /// The analysis of `spoken`, read as it is written: the last vowel sets
    /// back or front and rounded or not, the last letter sets the final
    /// sound. A word without a vowel is read as back and unrounded.
    /// Characters that are not letters at the end ("Ayşe)") are skipped.
    /// Foreign letters are read by their base letter (`é` as `e`), `w` and
    /// `q` as consonants, `x` as the voiceless `ks`. The text is read in
    /// NFC, so a decomposed letter (`o` + U+0308, as macOS file names and
    /// many PDFs give it) is the letter it stands for.
    ///
    /// Whether the word ends in a possessive is not in its sound; for that,
    /// see [`Harmony::possessive`].
    ///
    /// ```
    /// use abece::suffix::Harmony;
    ///
    /// assert!(Harmony::of("İstanbul").is_back());
    /// assert!(Harmony::of("Köln").is_rounded());
    /// assert!(Harmony::of("Ko\u{308}ln").is_rounded() && !Harmony::of("Ko\u{308}ln").is_back());
    /// assert!(Harmony::of("Ahmet").ends_voiceless());
    /// assert!(Harmony::of("Furkan,").is_back());
    /// assert!(Harmony::of("Café").ends_with_vowel() && !Harmony::of("Café").is_back());
    /// ```
    #[must_use]
    pub fn of(spoken: &str) -> Self {
        Self::read(&nfc(spoken))
    }

    /// [`Harmony::of`] for text in NFC. It reads from the end, up to the last
    /// vowel, which is a letter or two away.
    fn read(spoken: &str) -> Self {
        let mut last_letter = None;
        let mut last_vowel = None;
        for c in spoken.chars().rev() {
            // One character may fold to several ("ß", "œ"), in their order.
            let mut letter = None;
            fold_foreign_lower(lowercase_char(c), &mut |c| {
                if is_vowel(c) {
                    last_vowel = Some(c);
                }
                if c.is_alphabetic() {
                    letter = Some(c);
                }
            });
            last_letter = last_letter.or(letter);
            if last_vowel.is_some() {
                break;
            }
        }
        Self {
            back: last_vowel.is_none_or(is_back_vowel),
            rounded: last_vowel.is_some_and(is_rounded_vowel),
            ends_with_vowel: last_letter.is_some_and(is_vowel),
            ends_voiceless: last_letter.is_some_and(|c| is_voiceless_consonant(c) || c == 'x'),
            possessive: false,
        }
    }

    /// The analysis of `word` as [`attach`] reads it: by the way its end is
    /// said aloud. Of several words, the last one decides, without the
    /// quotes or parentheses around it.
    ///
    /// - A name whose form shows the possessive of the third person takes its
    ///   suffix with an `n`: "Mahkemesi'ne", "Müdürlüğü'nde", "Türk Hava
    ///   Yolları'ndan", "Komisyonu'na", "İmamoğlu'nu". The possessive of any
    ///   other noun that ends in a consonant looks like a name, "Kurulu" like
    ///   "Kutlu" and "Merkezi" like "Remzi", and is read as one. A foreign
    ///   name can look like a possessive the other way round: "Tbilisi". For
    ///   both, [`SuffixOptions::possessive`] says which it is.
    /// - A number sounds like its words: "2026" ends in "altı", "1.000" in
    ///   "bin". A full hour sounds like the hour: "13.00" and "13:00" end in
    ///   "on üç".
    /// - The symbol of a unit sounds like the unit: "5 km" ends in "metre",
    ///   "220V" in "volt", "90 km/h" in "saat". The common units of length,
    ///   area, volume, weight, time, temperature, energy, electricity,
    ///   force, pressure, frequency, sound and data are known, and `px`,
    ///   `kr` and `cc`. So is a sign after a number: "100 ₺" ends in "lira",
    ///   "30°" in "derece".
    /// - A symbol that may be something else is read as a unit only after a
    ///   number: a single letter ("5 g"), capitals alone ("16 GB"), and what
    ///   is also a word ("sa", "ha", "da"). `A J K N T` need a space as well
    ///   ("16 A"), since "16A" is a door and "4K" a picture.
    /// - An exponent sounds like its number, which ends as "kare" and "küp"
    ///   do: "m²", "cm³", "6⁴".
    /// - A Roman numeral of more than one letter, up to "XXXIX", sounds like
    ///   its number: "Cilt IV" ends in "dört".
    /// - An abbreviation in capitals that cannot be said as a word sounds
    ///   like the name of its last letter: "TBMM" ends in "me", "ABD" in
    ///   "de", "CHP-MHP" in "pe". So does a letter that stands alone, as a
    ///   word of its own or after a digit or a sign: "Plan B" and
    ///   "Ahmet K.", "A.Ş.", "5G", "4/c", "20 °C". The name of `k` is "ke",
    ///   as TDK has it; [`SuffixOptions::read_k_as_ka`] makes it "ka".
    /// - Anything else sounds as it is written, "McDonald's" like its "s".
    ///
    /// Which words in capitals are spelled out is a heuristic. It spells out
    /// what has no vowel ("TBMM"), what starts or ends in consonants that no
    /// word starts or ends in ("TMMOB", "ABD", "ÖSYM"), and two letters ("AB",
    /// "1136 sayılı AK"), unless they are one of the common words of two and
    /// go on a name ("TÜRK-İŞ", "Ahmet ÖZ"). "NATO", "YÖK", "RTÜK", "TÜBİTAK"
    /// and "TRABZON" read as words. Where it guesses wrong, give the spoken
    /// form to [`attach_spoken`]. The word is read in NFC, like
    /// [`Harmony::of`]'s.
    ///
    /// ```
    /// use abece::suffix::{Harmony, Suffix};
    ///
    /// assert_eq!(Harmony::of_word("2026").suffix(Suffix::Locative), "da");
    /// assert_eq!(Harmony::of_word("5").suffix(Suffix::Locative), "te");
    /// assert_eq!(Harmony::of_word("1.000").suffix(Suffix::Dative), "e");
    /// assert_eq!(Harmony::of_word("13.00").suffix(Suffix::Locative), "te");
    /// assert_eq!(Harmony::of_word("5 km").suffix(Suffix::Dative), "ye");
    /// assert_eq!(Harmony::of_word("220V").suffix(Suffix::Dative), "a");
    /// assert_eq!(Harmony::of_word("TBMM").suffix(Suffix::Dative), "ye");
    /// assert_eq!(Harmony::of_word("NATO").suffix(Suffix::Dative), "ya");
    /// assert_eq!(Harmony::of_word("Deniz Gıda A.Ş.").suffix(Suffix::Dative), "ye");
    /// assert_eq!(Harmony::of_word("Ahmet K.").suffix(Suffix::Genitive), "nin");
    /// assert_eq!(Harmony::of_word("4/c").suffix(Suffix::Dative), "ye");
    /// assert_eq!(Harmony::of_word("5G").suffix(Suffix::Locative), "de");
    /// assert_eq!(Harmony::of_word("Ankara Barosu").suffix(Suffix::Dative), "na");
    /// ```
    #[must_use]
    pub fn of_word(word: &str) -> Self {
        Self::of_word_with(word, &SuffixOptions::new())
    }

    /// [`Harmony::of_word`] with what `options` say of the name.
    ///
    /// ```
    /// use abece::suffix::{Harmony, Suffix, SuffixOptions};
    ///
    /// let options = SuffixOptions::new().read_k_as_ka(true);
    /// assert_eq!(Harmony::of_word_with("SGK", &options).suffix(Suffix::Dative), "ya");
    /// let options = SuffixOptions::new().possessive(true);
    /// let harmony = Harmony::of_word_with("Türk Dil Kurumu", &options);
    /// assert_eq!(harmony.suffix(Suffix::Ablative), "ndan");
    /// ```
    #[must_use]
    pub fn of_word_with(word: &str, options: &SuffixOptions) -> Self {
        Ending::of(word, options).harmony
    }

    /// This analysis, for a name that ends in the possessive of the third
    /// person or for one that does not. After a possessive the case suffixes
    /// start with an `n`: "Kuşadası'na", "Kuşadası'nda", "Kuşadası'ndan",
    /// "Kuşadası'nı". One ends in a vowel; a word that ends in a consonant
    /// keeps its suffixes.
    ///
    /// [`Harmony::of_word`] finds the possessive itself where the form of the
    /// name shows it. This is for the others, and [`SuffixOptions::possessive`]
    /// says the same to [`attach_with`].
    ///
    /// ```
    /// use abece::suffix::{Harmony, Suffix};
    ///
    /// // "Kurulu" could be a name like "Kutlu".
    /// let name = Harmony::of("Kurulu");
    /// assert_eq!(name.suffix(Suffix::Dative), "ya");
    /// assert_eq!(name.possessive(true).suffix(Suffix::Dative), "na");
    /// ```
    #[must_use]
    pub const fn possessive(mut self, possessive: bool) -> Self {
        self.possessive = possessive;
        self
    }

    /// Whether the name ends in the possessive of the third person.
    ///
    /// ```
    /// use abece::suffix::Harmony;
    ///
    /// assert!(Harmony::of_word("Ankara Barosu").is_possessive());
    /// assert!(!Harmony::of_word("Bolu").is_possessive());
    /// ```
    #[must_use]
    pub const fn is_possessive(&self) -> bool {
        self.possessive
    }

    /// Whether the last vowel is a back vowel (`a ı o u`), so the suffix
    /// takes its back form.
    ///
    /// ```
    /// assert!(abece::suffix::Harmony::of("Ankara").is_back());
    /// assert!(!abece::suffix::Harmony::of("İzmir").is_back());
    /// ```
    #[must_use]
    pub const fn is_back(&self) -> bool {
        self.back
    }

    /// Whether the last vowel is rounded (`o u ö ü`), so a high suffix
    /// vowel is `u` or `ü`.
    ///
    /// ```
    /// assert!(abece::suffix::Harmony::of("Bursa").is_rounded() == false);
    /// assert!(abece::suffix::Harmony::of("Muğla").is_rounded() == false);
    /// assert!(abece::suffix::Harmony::of("Bolu").is_rounded());
    /// ```
    #[must_use]
    pub const fn is_rounded(&self) -> bool {
        self.rounded
    }

    /// Whether the word ends in a vowel, so a suffix that starts with a
    /// vowel takes its buffer letter (`-y-`, `-n-`).
    ///
    /// ```
    /// assert!(abece::suffix::Harmony::of("Ayşe").ends_with_vowel());
    /// assert!(!abece::suffix::Harmony::of("Furkan").ends_with_vowel());
    /// ```
    #[must_use]
    pub const fn ends_with_vowel(&self) -> bool {
        self.ends_with_vowel
    }

    /// Whether the word ends in a voiceless consonant (`f s t k ç ş h p`),
    /// so `-da` is `-ta`.
    ///
    /// ```
    /// assert!(abece::suffix::Harmony::of("Sinop").ends_voiceless());
    /// assert!(!abece::suffix::Harmony::of("İstanbul").ends_voiceless());
    /// ```
    #[must_use]
    pub const fn ends_voiceless(&self) -> bool {
        self.ends_voiceless
    }

    /// The high vowel the harmony calls for: `ı`, `i`, `u` or `ü`.
    ///
    /// ```
    /// use abece::suffix::Harmony;
    ///
    /// assert_eq!(Harmony::of("Ankara").high_vowel(), 'ı');
    /// assert_eq!(Harmony::of("İzmir").high_vowel(), 'i');
    /// assert_eq!(Harmony::of("Bolu").high_vowel(), 'u');
    /// assert_eq!(Harmony::of("Köln").high_vowel(), 'ü');
    /// ```
    #[must_use]
    pub const fn high_vowel(&self) -> char {
        match (self.back, self.rounded) {
            (true, false) => 'ı',
            (false, false) => 'i',
            (true, true) => 'u',
            (false, true) => 'ü',
        }
    }

    /// The low vowel the harmony calls for: `a` or `e`.
    ///
    /// ```
    /// use abece::suffix::Harmony;
    ///
    /// assert_eq!(Harmony::of("Bolu").low_vowel(), 'a');
    /// assert_eq!(Harmony::of("Köln").low_vowel(), 'e');
    /// ```
    #[must_use]
    pub const fn low_vowel(&self) -> char {
        if self.back { 'a' } else { 'e' }
    }

    /// The form `suffix` takes after a word with this harmony, without the
    /// apostrophe.
    ///
    /// ```
    /// use abece::suffix::{Harmony, Suffix};
    ///
    /// let h = Harmony::of("İstanbul");
    /// assert_eq!(h.suffix(Suffix::Genitive), "un");
    /// assert_eq!(h.suffix(Suffix::Dative), "a");
    /// assert_eq!(h.suffix(Suffix::Locative), "da");
    /// assert_eq!(h.suffix(Suffix::Ablative), "dan");
    /// assert_eq!(h.suffix(Suffix::Accusative), "u");
    /// assert_eq!(h.suffix(Suffix::Instrumental), "la");
    /// assert_eq!(h.suffix(Suffix::Plural), "lar");
    /// assert_eq!(h.suffix(Suffix::LocativeRelative), "daki");
    /// ```
    #[must_use]
    pub const fn suffix(&self, suffix: Suffix) -> &'static str {
        let (back, rounded, vowel, voiceless) = (
            self.back,
            self.rounded,
            self.ends_with_vowel,
            self.ends_voiceless,
        );
        // After a possessive, which ends in its vowel, these start with an `n`.
        if self.possessive && vowel {
            match (suffix, back, rounded) {
                (Suffix::Dative, true, _) => return "na",
                (Suffix::Dative, false, _) => return "ne",
                (Suffix::Locative, true, _) => return "nda",
                (Suffix::Locative, false, _) => return "nde",
                (Suffix::Ablative, true, _) => return "ndan",
                (Suffix::Ablative, false, _) => return "nden",
                (Suffix::Accusative, true, false) => return "nı",
                (Suffix::Accusative, false, false) => return "ni",
                (Suffix::Accusative, true, true) => return "nu",
                (Suffix::Accusative, false, true) => return "nü",
                (Suffix::LocativeRelative, true, _) => return "ndaki",
                (Suffix::LocativeRelative, false, _) => return "ndeki",
                (Suffix::Plural | Suffix::Genitive | Suffix::Instrumental, _, _) => {}
            }
        }
        match suffix {
            Suffix::Plural => {
                if back {
                    "lar"
                } else {
                    "ler"
                }
            }
            Suffix::Genitive => match (back, rounded, vowel) {
                (true, false, true) => "nın",
                (true, false, false) => "ın",
                (false, false, true) => "nin",
                (false, false, false) => "in",
                (true, true, true) => "nun",
                (true, true, false) => "un",
                (false, true, true) => "nün",
                (false, true, false) => "ün",
            },
            Suffix::Dative => match (back, vowel) {
                (true, true) => "ya",
                (true, false) => "a",
                (false, true) => "ye",
                (false, false) => "e",
            },
            Suffix::Locative => match (back, voiceless) {
                (true, true) => "ta",
                (true, false) => "da",
                (false, true) => "te",
                (false, false) => "de",
            },
            Suffix::Ablative => match (back, voiceless) {
                (true, true) => "tan",
                (true, false) => "dan",
                (false, true) => "ten",
                (false, false) => "den",
            },
            Suffix::Accusative => match (back, rounded, vowel) {
                (true, false, true) => "yı",
                (true, false, false) => "ı",
                (false, false, true) => "yi",
                (false, false, false) => "i",
                (true, true, true) => "yu",
                (true, true, false) => "u",
                (false, true, true) => "yü",
                (false, true, false) => "ü",
            },
            Suffix::Instrumental => match (back, vowel) {
                (true, true) => "yla",
                (true, false) => "la",
                (false, true) => "yle",
                (false, false) => "le",
            },
            Suffix::LocativeRelative => match (back, voiceless) {
                (true, true) => "taki",
                (true, false) => "daki",
                (false, true) => "teki",
                (false, false) => "deki",
            },
        }
    }
}

/// What [`attach_with`] and [`Harmony::of_word_with`] are told about a name
/// that its letters leave open: how the letter `k` is read, where speakers
/// differ from TDK, and whether the name ends in a possessive.
///
/// ```
/// use abece::suffix::{Suffix, SuffixOptions, attach, attach_with};
///
/// let options = SuffixOptions::new().read_k_as_ka(true);
/// assert_eq!(attach_with("KVKK", Suffix::Genitive, &options), "KVKK'nın");
/// assert_eq!(attach("KVKK", Suffix::Genitive), "KVKK'nin");
/// ```
///
/// With the `serde` feature, a field missing from what is read takes its
/// value from [`SuffixOptions::new`], the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct SuffixOptions {
    read_k_as_ka: bool,
    /// `None` leaves it to the form of the name.
    possessive: Option<bool>,
}

impl SuffixOptions {
    /// What [`attach`] goes by: the readings of TDK, and the possessives that
    /// show in the form of a name.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            read_k_as_ka: false,
            possessive: None,
        }
    }

    /// Whether the letter `k` is read "ka" where it is read by its name. TDK
    /// calls it "ke" and writes "TDK'nin", "TDK'den"; most speakers call it
    /// "ka", and legal texts write "TCK'nın", "SGK'ya". An abbreviation read
    /// as a word is not affected.
    ///
    /// ```
    /// use abece::suffix::{Suffix, SuffixOptions, attach_with};
    ///
    /// let options = SuffixOptions::new().read_k_as_ka(true);
    /// assert_eq!(attach_with("TCK", Suffix::Genitive, &options), "TCK'nın");
    /// assert_eq!(attach_with("SGK", Suffix::Dative, &options), "SGK'ya");
    /// assert_eq!(attach_with("Ahmet K.", Suffix::Locative, &options), "Ahmet K.'da");
    /// assert_eq!(attach_with("TÜBİTAK", Suffix::Dative, &options), "TÜBİTAK'a");
    /// ```
    #[must_use]
    pub const fn read_k_as_ka(mut self, ka: bool) -> Self {
        self.read_k_as_ka = ka;
        self
    }

    /// Whether the letter `k` is read "ka".
    ///
    /// ```
    /// assert!(!abece::suffix::SuffixOptions::new().reads_k_as_ka());
    /// ```
    #[must_use]
    pub const fn reads_k_as_ka(&self) -> bool {
        self.read_k_as_ka
    }

    /// Whether the name ends in the possessive of the third person, after
    /// which its suffix takes an `n`. Unless this says so, the form of the
    /// name decides. It does not show every possessive ("Bakanlar Kurulu"),
    /// and a foreign name can look like one ("Tbilisi").
    ///
    /// A number, a unit and an abbreviation that is spelled out are read by
    /// their names, which are no possessives, whatever this says.
    ///
    /// ```
    /// use abece::suffix::{Suffix, SuffixOptions, attach_with};
    ///
    /// let possessive = SuffixOptions::new().possessive(true);
    /// assert_eq!(attach_with("Bakanlar Kurulu", Suffix::Dative, &possessive), "Bakanlar Kurulu'na");
    /// assert_eq!(attach_with("TBMM", Suffix::Dative, &possessive), "TBMM'ye");
    ///
    /// let plain = SuffixOptions::new().possessive(false);
    /// assert_eq!(attach_with("Tbilisi", Suffix::Dative, &plain), "Tbilisi'ye");
    /// ```
    #[must_use]
    pub const fn possessive(mut self, possessive: bool) -> Self {
        self.possessive = Some(possessive);
        self
    }

    /// What [`SuffixOptions::possessive`] was told, or `None` when the form
    /// of the name decides.
    ///
    /// ```
    /// assert_eq!(abece::suffix::SuffixOptions::new().is_possessive(), None);
    /// ```
    #[must_use]
    pub const fn is_possessive(&self) -> Option<bool> {
        self.possessive
    }
}

impl Default for SuffixOptions {
    fn default() -> Self {
        Self::new()
    }
}

/// `word` with `suffix` attached, the apostrophe between them where the
/// rules put one: before every inflectional suffix on a proper noun, a
/// number, a unit or an abbreviation, and before the plural suffix on all of
/// them but the proper noun. A suffix after an exponent takes none ("m²ye").
/// The word is read by [`Harmony::of_word`].
///
/// A name that ends in a possessive takes its suffix with an `n`, but only its
/// form tells. "Mahkemesi" shows its possessive and "Kurulu" does not, so
/// "Bakanlar Kurulu" comes out as "Bakanlar Kurulu'ya", like "Kutlu'ya". A
/// foreign name that looks like a possessive takes the `n` as well:
/// "Tbilisi'ne". Where the caller knows better, [`attach_with`] takes it from
/// [`SuffixOptions::possessive`].
///
/// In two places this follows usage rather than TDK. TDK writes no
/// apostrophe after an abbreviation that ends in a full stop; legal and
/// commercial texts put one after a company's "A.Ş.", and so does this. Nor
/// does TDK write one after the name of an institution ("Mahkemesine",
/// "Büyük Millet Meclisine"), while it does after that of a place or a law
/// ("Sait Halim Paşa Yalısı'ndan", "Yönetmeliği'ni"); this puts one after all
/// of them, as such texts mostly do. For TDK's spelling, write
/// [`suffix_for`]'s form after the name.
///
/// ```
/// use abece::suffix::{Suffix, attach};
///
/// assert_eq!(attach("Ayşe", Suffix::Genitive), "Ayşe'nin");
/// assert_eq!(attach("İstanbul", Suffix::Locative), "İstanbul'da");
/// assert_eq!(attach("Furkan", Suffix::Dative), "Furkan'a");
/// assert_eq!(attach("Sinop", Suffix::Ablative), "Sinop'tan");
/// assert_eq!(attach("Ahmet", Suffix::Accusative), "Ahmet'i");
/// assert_eq!(attach("Ayşe", Suffix::Instrumental), "Ayşe'yle");
/// assert_eq!(attach("Ahmet", Suffix::Plural), "Ahmetler");
/// assert_eq!(attach("2026", Suffix::Locative), "2026'da");
/// assert_eq!(attach("1990", Suffix::Plural), "1990'lar");
/// assert_eq!(attach("1.000", Suffix::Dative), "1.000'e");
/// assert_eq!(attach("13.00", Suffix::Locative), "13.00'te");
/// assert_eq!(attach("5 kg", Suffix::Dative), "5 kg'a");
/// assert_eq!(attach("120 m²", Suffix::Dative), "120 m²ye");
/// assert_eq!(attach("TBMM", Suffix::Dative), "TBMM'ye");
/// assert_eq!(attach("Deniz Gıda A.Ş.", Suffix::Dative), "Deniz Gıda A.Ş.'ye");
/// assert_eq!(attach("Ankara 3. Asliye Hukuk Mahkemesi", Suffix::Dative), "Ankara 3. Asliye Hukuk Mahkemesi'ne");
/// assert_eq!(attach("İstanbul", Suffix::LocativeRelative), "İstanbul'daki");
/// ```
#[must_use]
pub fn attach(word: &str, suffix: Suffix) -> String {
    attach_with(word, suffix, &SuffixOptions::new())
}

/// [`attach`] with what `options` say of the name.
///
/// ```
/// use abece::suffix::{Suffix, SuffixOptions, attach_with};
///
/// let options = SuffixOptions::new().read_k_as_ka(true);
/// assert_eq!(attach_with("HMK", Suffix::Locative, &options), "HMK'da");
/// assert_eq!(attach_with("HMK", Suffix::Locative, &SuffixOptions::new()), "HMK'de");
/// ```
#[must_use]
pub fn attach_with(word: &str, suffix: Suffix, options: &SuffixOptions) -> String {
    let ending = Ending::of(word, options);
    join(
        word,
        ending.harmony.suffix(suffix),
        ending.apostrophe.is_before(suffix),
    )
}

/// `word` with `suffix` attached as [`attach`] does, but read by `spoken`,
/// the way the word sounds, for the words whose spelling misleads: a
/// foreign name, a thin `l`, an abbreviation the heuristic gets wrong.
///
/// ```
/// use abece::suffix::{Suffix, attach_spoken};
///
/// assert_eq!(attach_spoken("Bilal", "bilel", Suffix::Dative), "Bilal'e");
/// assert_eq!(attach_spoken("Google", "gugıl", Suffix::Dative), "Google'a");
/// assert_eq!(attach_spoken("AIDS", "eyds", Suffix::Dative), "AIDS'e");
/// ```
#[must_use]
pub fn attach_spoken(word: &str, spoken: &str, suffix: Suffix) -> String {
    join(
        word,
        Harmony::of(spoken).suffix(suffix),
        Ending::of(word, &SuffixOptions::new())
            .apostrophe
            .is_before(suffix),
    )
}

/// The form `suffix` takes after `word`, without the apostrophe:
/// [`Harmony::of_word`] followed by [`Harmony::suffix`].
///
/// ```
/// use abece::suffix::{Suffix, suffix_for};
///
/// assert_eq!(suffix_for("Ayşe", Suffix::Dative), "ye");
/// assert_eq!(suffix_for("Zonguldak", Suffix::Locative), "ta");
/// assert_eq!(suffix_for("kitap", Suffix::Plural), "lar");
/// assert_eq!(suffix_for("gül", Suffix::Plural), "ler");
/// // TDK writes no apostrophe after the name of an institution.
/// let name = "Türkiye Büyük Millet Meclisi";
/// assert_eq!(format!("{name}{}", suffix_for(name, Suffix::Dative)), "Türkiye Büyük Millet Meclisine");
/// ```
#[must_use]
pub fn suffix_for(word: &str, suffix: Suffix) -> &'static str {
    Harmony::of_word(word).suffix(suffix)
}

/// `word`, the apostrophe if wanted, `suffix`.
fn join(word: &str, suffix: &str, apostrophe: bool) -> String {
    let mut out = String::with_capacity(word.len().saturating_add(suffix.len()).saturating_add(1));
    out.push_str(word);
    if apostrophe {
        out.push('\'');
    }
    out.push_str(suffix);
    out
}

/// How the end of a word is read, and which suffixes take an apostrophe
/// after it.
struct Ending {
    harmony: Harmony,
    apostrophe: Apostrophe,
}

/// The suffixes an apostrophe sets off from a word.
enum Apostrophe {
    /// All but the plural, on a proper noun: "Ahmet'in", "Ahmetler".
    NotBeforePlural,
    /// All of them, on a number, a unit or an abbreviation: "1990'lar".
    Always,
    /// None of them, on an exponent: "m²ye".
    Never,
}

impl Apostrophe {
    const fn is_before(&self, suffix: Suffix) -> bool {
        match self {
            Self::NotBeforePlural => !matches!(suffix, Suffix::Plural),
            Self::Always => true,
            Self::Never => false,
        }
    }
}

impl Ending {
    /// The analysis [`Harmony::of_word_with`] describes. It reads from the
    /// end and stops as soon as it knows, so that a long name costs no more
    /// than a short one.
    fn of(word: &str, options: &SuffixOptions) -> Self {
        let word = nfc(word);
        let text = word.trim_end_matches(|c: char| !c.is_alphanumeric());
        let (before, letters) = letters_at_end(text);
        if letters.is_empty() {
            return Self::of_number(text, word.get(text.len()..).unwrap_or(""));
        }
        // What the letters are written together with: "5–" before "b",
        // "90km/" before "h". Nothing, for the last word of most names.
        let joined = if before.ends_with(|c: char| !c.is_whitespace()) {
            letters_at_end(last_word(text)).0
        } else {
            ""
        };
        if !stands_alone(joined) {
            return Self {
                harmony: Harmony::read(text).possessive(options.possessive == Some(true)),
                apostrophe: Apostrophe::NotBeforePlural,
            };
        }
        if let Some(name) = unit_at_end(before, joined, letters)
            .or_else(|| last_word_of_roman(letters))
            .or_else(|| spelled_out(before, letters, options))
        {
            return Self {
                harmony: Harmony::read(name),
                apostrophe: Apostrophe::Always,
            };
        }
        // Read as written, which an abbreviation can be too ("NATO").
        let is_abbreviation = single_letter(letters).is_some() || is_in_capitals(letters);
        let possessive = options
            .possessive
            .unwrap_or_else(|| ends_in_possessive(letters));
        Self {
            harmony: Harmony::read(text).possessive(possessive),
            apostrophe: if is_abbreviation {
                Apostrophe::Always
            } else {
                Apostrophe::NotBeforePlural
            },
        }
    }

    /// The analysis of a `text` that ends in no letter: a number, with the
    /// sign that may come `after` it, or nothing that is read.
    fn of_number(text: &str, after: &str) -> Self {
        let exponent = text.chars().rev().map_while(superscript_digit);
        if exponent.clone().next().is_some() {
            // The names of the two common powers take the suffixes that
            // their numbers do: "kare" those of "iki", "küp" those of "üç".
            return Self {
                harmony: Harmony::read(last_word_of(exponent)),
                apostrophe: Apostrophe::Never,
            };
        }
        if !ends_in_digit(text) {
            return Self {
                harmony: Harmony::read(text),
                apostrophe: Apostrophe::NotBeforePlural,
            };
        }
        let digits = number_at_end(text).chars().rev();
        let name = sign_name(after)
            .unwrap_or_else(|| last_word_of(digits.filter_map(|digit| digit.to_digit(10))));
        Self {
            harmony: Harmony::read(name),
            apostrophe: Apostrophe::Always,
        }
    }
}

/// The last word of `text`, without the quotes, parentheses and signs that
/// open it: "SGK" of "Kurumu (SGK", "B" of "“B", "C" of "20 °C" (the caller
/// has trimmed what closes them).
fn last_word(text: &str) -> &str {
    text.rsplit(char::is_whitespace)
        .next()
        .unwrap_or(text)
        .trim_start_matches(|c: char| !c.is_alphanumeric())
}

/// `text` cut before the letters it ends in: "90km/" and "h" of "90km/h".
fn letters_at_end(text: &str) -> (&str, &str) {
    // Asked first, the Turkish letters need no search in `core`'s table.
    let is_letter = |c: char| is_letter(c) || c.is_alphabetic();
    let cut = text.trim_end_matches(is_letter).len();
    text.split_at_checked(cut).unwrap_or((text, ""))
}

/// Whether every letter of `letters` is a capital, or of a script that has
/// none.
fn is_in_capitals(letters: &str) -> bool {
    !letters.contains(|c| match turkish_lower(c) {
        Some(lower) => lower == c,
        None => c.is_lowercase(),
    })
}

/// Whether the letters after `before` stand alone, as a word of their own or
/// after a digit or a sign ("5G", "4/c", "5–b", "CHP-MHP"), rather than carry
/// on what is in it. An apostrophe joins them to it ("McDonald's", "13'ü"),
/// and what may stand inside a word does not set them apart from the letter
/// before it: a combining mark ("Deni\u{307}z"), a spacing accent ("Kös¸k")
/// or an invisible character.
fn stands_alone(before: &str) -> bool {
    before
        .chars()
        .rev()
        .find(|&c| is_apostrophe(c) || !stands_in_a_word(c))
        .is_none_or(|c| !c.is_alphabetic() && !is_apostrophe(c))
}

/// The one letter of `letters`; `None` when there are more, or none.
fn single_letter(letters: &str) -> Option<char> {
    let mut letters = letters.chars();
    letters.next().filter(|_| letters.next().is_none())
}

/// Whether `text` ends in an ASCII digit.
fn ends_in_digit(text: &str) -> bool {
    text.ends_with(|c: char| c.is_ascii_digit())
}

/// Whether `c` between two letters leaves them in one word: a mark, an
/// accent or an invisible character.
fn stands_in_a_word(c: char) -> bool {
    // The soft hyphen, and the zero-width, direction and joining controls.
    let invisible = matches!(
        c,
        '\u{AD}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
    );
    invisible || !c.is_ascii() && (is_combining_mark(c) || is_spacing_accent(c))
}

/// The end of the name of the unit `symbol` stands for. `µ` is there both as
/// the micro sign and as the Greek letter.
fn unit_name(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "m" | "km" | "dm" | "cm" | "mm" | "µm" | "μm" | "nm" | "mt" | "Nm" | "kNm" => "metre",
        "ha" => "hektar",
        "da" => "dekar",
        "l" | "L" | "lt" | "dl" | "dL" | "cl" | "cL" | "ml" | "mL" => "litre",
        // Read by its letters: "bin altı yüz ce ce".
        "cc" => "ce",
        "g" | "gr" | "kg" | "mg" | "µg" | "μg" => "gram",
        "t" => "ton",
        "s" | "sn" | "ms" | "µs" | "μs" | "ns" => "saniye",
        "dk" => "dakika",
        // "saat" takes front suffixes: "saate".
        "h" | "sa" | "Wh" | "kWh" | "MWh" | "GWh" | "TWh" | "Ah" | "mAh" => "saet",
        "V" | "kV" | "mV" => "volt",
        "W" | "kW" | "MW" | "GW" | "mW" => "vat",
        "A" | "kA" | "mA" | "µA" | "μA" | "VA" | "kVA" | "MVA" => "amper",
        "Ω" | "kΩ" | "MΩ" => "om",
        "Hz" | "kHz" | "MHz" | "GHz" => "hertz",
        "N" | "kN" => "nevton",
        "Pa" | "hPa" | "kPa" | "MPa" => "paskal",
        // "jul" takes front suffixes: "jule".
        "J" | "kJ" | "MJ" | "GJ" => "jül",
        "cal" | "kcal" => "kalori",
        "K" => "kelvin",
        "T" => "tesla",
        "dB" => "desibel",
        "kB" | "KB" | "MB" | "GB" | "TB" | "PB" | "KiB" | "MiB" | "GiB" | "TiB" => "bayt",
        "px" => "piksel",
        "kr" => "kuruş",
        _ => return None,
    })
}

/// [`unit_name`] for a symbol of several letters typed in another case, as in
/// "50 KG", "10 Km" and "16 gb".
fn unit_name_in_any_case(symbol: &str) -> Option<&'static str> {
    let lower = symbol.to_ascii_lowercase();
    // The symbols that hold a capital, in small letters.
    Some(match lower.as_str() {
        "kwh" | "mwh" | "gwh" | "mah" => "saet",
        "kv" => "volt",
        "kw" | "mw" | "gw" => "vat",
        "kva" => "amper",
        "hz" | "khz" | "mhz" | "ghz" => "hertz",
        "kn" => "nevton",
        "kpa" | "mpa" => "paskal",
        "kj" => "jül",
        "db" => "desibel",
        "kb" | "mb" | "gb" | "tb" => "bayt",
        lower => return unit_name(lower),
    })
}

/// The name of the unit `symbol` stands for at the end of a text, after
/// `before`, of which `joined` is written together with it: "gram" for
/// "5 kg" and "5kg", "saat" for "90 km/h". `None` when it is no unit, or when
/// it may be something else and has no number before it.
fn unit_at_end(before: &str, joined: &str, symbol: &str) -> Option<&'static str> {
    // No symbol takes more bytes than "kcal".
    if symbol.len() > 4 {
        return None;
    }
    let several_letters = single_letter(symbol).is_none();
    let unmistakable = several_letters
        && symbol.contains(char::is_lowercase)
        && !matches!(symbol, "sa" | "ha" | "da" | "Ah" | "Pa");
    // A quotient is read by what it divides by: "km/h", "m/s".
    let divides = joined.strip_suffix('/').is_some_and(|over| {
        let (_, over) = letters_at_end(over);
        unit_name(over).is_some()
    });
    if unmistakable || divides {
        if let Some(name) = unit_name(symbol) {
            return Some(name);
        }
    }
    // The number is glued to the symbol, or it is the word before it.
    let glued = !joined.is_empty();
    let number = if glued {
        joined
    } else {
        last_word(before.trim_end())
    };
    if !ends_in_digit(number) {
        return None;
    }
    if several_letters {
        return unit_name(symbol).or_else(|| unit_name_in_any_case(symbol));
    }
    // A letter after "142/2" cites a clause, and one glued to a number is
    // seldom an ampere or a kelvin: "16A" is a door, "4K" a picture.
    if number.contains('/') || (glued && matches!(symbol, "A" | "J" | "K" | "N" | "T")) {
        return None;
    }
    unit_name(symbol)
}

/// The name of the sign `after` a number starts with: "30°" is "otuz
/// derece", "100 ₺" is "yüz lira".
fn sign_name(after: &str) -> Option<&'static str> {
    Some(match after.trim_start().chars().next()? {
        '°' => "derece",
        '₺' => "lira",
        '$' => "dolar",
        '€' => "avro",
        '£' => "sterlin",
        _ => return None,
    })
}

/// The value of the superscript digit `c`.
const fn superscript_digit(c: char) -> Option<u32> {
    Some(match c {
        '⁰' => 0,
        '¹' => 1,
        '²' => 2,
        '³' => 3,
        '⁴' => 4,
        '⁵' => 5,
        '⁶' => 6,
        '⁷' => 7,
        '⁸' => 8,
        '⁹' => 9,
        _ => return None,
    })
}

/// The number `text` ends in as it is read, with the dots of a thousands
/// grouping but without the zeros of a full hour: "1.000", "13" of "13.00",
/// "2026" of "E.2026". Dots that do not group thousands end the number
/// ("2026" of "25.07.2026").
fn number_at_end(text: &str) -> &str {
    let before = text.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = text.get(before.len()..).unwrap_or("");
    if !before.ends_with(['.', ':']) {
        return digits;
    }
    if let Some(hour) = full_hour(text) {
        return hour;
    }
    let before = text.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    text.get(before.len()..)
        .map(|number| number.trim_start_matches('.'))
        .filter(|number| is_grouped_in_thousands(number))
        .unwrap_or(digits)
}

/// The hour of the full hour `text` ends in, "13" of "13.00" and "13:00",
/// which is read "on üç". Turkish writes decimals with a comma, so a number
/// with a dot and two zeros is a time, unless it is part of something
/// longer ("25.10.00", "1:13:00", "v2.00").
fn full_hour(text: &str) -> Option<&str> {
    let hour_at_end = text.strip_suffix("00")?.strip_suffix(['.', ':'])?;
    let before = hour_at_end.trim_end_matches(|c: char| c.is_ascii_digit());
    let hour = hour_at_end.get(before.len()..)?;
    let is_hour = hour.len() <= 2 && hour.parse::<u8>().is_ok_and(|hour| hour <= 24);
    let is_whole =
        !before.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '.' | ':' | ',' | '/'));
    (is_hour && is_whole).then_some(hour)
}

/// Whether the dots in `number`, which holds only them and ASCII digits, group
/// it in thousands: one to three digits and then groups of three ("1.000",
/// "250.000").
fn is_grouped_in_thousands(number: &str) -> bool {
    let mut groups = number.split('.');
    let first = groups.next().unwrap_or("");
    (1..=3).contains(&first.len()) && groups.all(|group| group.len() == 3)
}

/// The name of the last letter of `letters`, which stand after `before`, when
/// they are read letter by letter: one letter in either case, or the capitals
/// of an abbreviation. `None` when they are read as they are written: in small
/// letters, as a word ("NATO"), or because the last has no name (`É`). An
/// abbreviation that ends in a vowel reads the same either way.
fn spelled_out(before: &str, letters: &str, options: &SuffixOptions) -> Option<&'static str> {
    let last = letters.chars().next_back()?;
    let is_read_as_written = single_letter(letters).is_none()
        && (is_vowel(last) || !is_in_capitals(letters) || is_read_as_word(before, letters));
    if is_read_as_written {
        None
    } else {
        letter_name(lowercase_char(last), options)
    }
}

/// The name a letter is read by when spelled out, as TDK gives it but for
/// the `k` of `options`; `None` for a letter that has none (`é`, `ñ`).
const fn letter_name(lower: char, options: &SuffixOptions) -> Option<&'static str> {
    Some(match lower {
        'a' | 'â' => "a",
        'b' => "be",
        'c' => "ce",
        'ç' => "çe",
        'd' => "de",
        'e' => "e",
        'f' => "fe",
        'g' => "ge",
        'ğ' => "yumuşak ge",
        'h' => "he",
        'ı' => "ı",
        'i' | 'î' => "i",
        'j' => "je",
        'k' if options.read_k_as_ka => "ka",
        'k' => "ke",
        'l' => "le",
        'm' => "me",
        'n' => "ne",
        'o' => "o",
        'ö' => "ö",
        'p' => "pe",
        'q' => "kü",
        'r' => "re",
        's' => "se",
        'ş' => "şe",
        't' => "te",
        'u' | 'û' => "u",
        'ü' => "ü",
        'v' => "ve",
        'w' => "çift ve",
        'x' => "iks",
        'y' => "ye",
        'z' => "ze",
        _ => return None,
    })
}

/// Whether two or more capitals after `before`, the last of them a consonant,
/// are said as a word ("YÖK", "RTÜK", "TRABZON") and not letter by letter
/// ("TBMM", "ABD"): they hold a vowel, and start and end in consonants that a
/// word may start and end in.
fn is_read_as_word(before: &str, letters: &str) -> bool {
    if !letters.contains(is_vowel) {
        return false;
    }
    let letters: Vec<char> = letters.chars().map(lowercase_char).collect();
    match *letters.as_slice() {
        [first, second] => {
            return is_word_of_two_letters(first, second) && goes_on_a_name(before);
        }
        // No word of three letters starts with two vowels ("AOÇ", "ÖİB"), and
        // none at all with one twice ("İİK", "İİBF"). The next three could be
        // words, but are always spelled out.
        [first, second, _] if is_vowel(first) && is_vowel(second) => return false,
        [first, second, ..] if is_vowel(first) && first == second => return false,
        ['a', 'l', 's'] | ['e', 'f', 't'] | ['e', 'r', 'p'] => return false,
        _ => {}
    }
    let onset = letters.iter().take_while(|&&c| !is_vowel(c)).count();
    let coda = letters.iter().rev().take_while(|&&c| !is_vowel(c)).count();
    // One or two consonants ("TRABZON", "RTÜK"), and more only as loanwords
    // have them: "STRASBURG", not "TMMOB".
    let starts_as_a_word = onset <= 2
        || matches!(
            *letters.as_slice(),
            ['s' | 'ş', 'c' | 'k' | 'p' | 't', 'h' | 'l' | 'r', ..]
        );
    let ends_as_a_word = match *letters.as_slice() {
        _ if coda <= 1 => true,
        // Six letters and more are hardly ever spelled out: "HOLDİNG".
        [_, _, _, _, _, _, ..] => coda <= 3,
        [.., first, second] if coda == 2 && is_final_cluster(first, second) => true,
        // After a consonant and the vowel, what loanwords and names end in
        // as well, "FORD", "SLAYT", or one consonant twice, "TOBB", "MESS".
        [.., before, _, first, second] if coda == 2 && !is_vowel(before) => {
            first == second
                || matches!(first, 'l' | 'm' | 'n' | 'r' | 'y')
                || matches!(
                    (first, second),
                    ('k' | 'p' | 'x', 't') | ('p', 's') | ('s', 'p') | ('z', 'm')
                )
        }
        _ => false,
    };
    starts_as_a_word && ends_as_a_word
}

/// Whether two capitals after `before` go on a name, and so may be a word of
/// it: after a hyphen or an underscore ("TÜRK-İŞ", "LOG_ON") or a word with a
/// capital, a name or a title ("Ahmet ÖZ", "Av. ÖZ"). On their own, and after
/// a number, a word in small letters or a dotted abbreviation, they are an
/// abbreviation themselves: "AK", "1982 AY", "1136 sayılı AK", "T.C. AY".
fn goes_on_a_name(before: &str) -> bool {
    let joins = |c| matches!(c, '-' | '_' | '\u{2010}'..='\u{2013}');
    if let Some(name) = before.strip_suffix(joins) {
        return name.ends_with(char::is_alphabetic);
    }
    let word = last_word(before.trim_end()).trim_end_matches('.');
    // Initials alone are an abbreviation, "T.C.", but "A." is a name and
    // "Prof.Dr." a title.
    let is_initials =
        word.contains('.') && word.split('.').all(|part| single_letter(part).is_some());
    before.ends_with(|c: char| c.is_whitespace() || c == '.')
        && word.starts_with(char::is_uppercase)
        && !is_initials
}

/// Whether the two letters are one of the common words and surnames of a
/// vowel and a consonant: "TÜRK-İŞ", "Ahmet ÖZ". The others are read as
/// abbreviations wherever they stand ("AB", "AŞ").
const fn is_word_of_two_letters(first: char, second: char) -> bool {
    matches!(
        (first, second),
        ('a', 'ğ' | 'k' | 'r' | 'y' | 'z')
            | ('e', 'k' | 'l' | 'r' | 'ş' | 't' | 'v')
            | ('i', 'ç' | 'l' | 'ş' | 'z')
            | ('o', 'k' | 'n' | 't' | 'y')
            | ('ö', 'n' | 'z')
            | ('u', 'ç' | 'z')
            | ('ü', 'ç' | 'n' | 's')
    )
}

/// Whether a Turkish syllable may end in the two consonants.
const fn is_final_cluster(first: char, second: char) -> bool {
    matches!(
        (first, second),
        ('l' | 'n' | 'r', 'ç')
            | ('l' | 'r', 'f' | 'm' | 'p')
            | ('l' | 'n' | 'r' | 's' | 'ş' | 'v', 'k')
            | ('m', 'p')
            | ('k' | 'l' | 'n' | 'r', 's')
            | ('r', 'ş')
            | ('f' | 'h' | 'l' | 'n' | 'r' | 's' | 'ş', 't')
            | ('n' | 'r', 'z')
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::number::to_words;
    use alloc::format;

    /// The harmony of `word` is that of `spoken`.
    fn assert_read_as(word: &str, spoken: &str) {
        assert_eq!(Harmony::of_word(word), Harmony::of(spoken), "{word}");
    }

    #[test]
    fn proper_nouns_take_every_suffix() {
        let expected = [
            (
                "Ayşe",
                [
                    "Ayşeler",
                    "Ayşe'nin",
                    "Ayşe'ye",
                    "Ayşe'de",
                    "Ayşe'den",
                    "Ayşe'yi",
                    "Ayşe'yle",
                    "Ayşe'deki",
                ],
            ),
            (
                "Furkan",
                [
                    "Furkanlar",
                    "Furkan'ın",
                    "Furkan'a",
                    "Furkan'da",
                    "Furkan'dan",
                    "Furkan'ı",
                    "Furkan'la",
                    "Furkan'daki",
                ],
            ),
            (
                "İstanbul",
                [
                    "İstanbullar",
                    "İstanbul'un",
                    "İstanbul'a",
                    "İstanbul'da",
                    "İstanbul'dan",
                    "İstanbul'u",
                    "İstanbul'la",
                    "İstanbul'daki",
                ],
            ),
            (
                "Köln",
                [
                    "Kölnler",
                    "Köln'ün",
                    "Köln'e",
                    "Köln'de",
                    "Köln'den",
                    "Köln'ü",
                    "Köln'le",
                    "Köln'deki",
                ],
            ),
            (
                "Sinop",
                [
                    "Sinoplar",
                    "Sinop'un",
                    "Sinop'a",
                    "Sinop'ta",
                    "Sinop'tan",
                    "Sinop'u",
                    "Sinop'la",
                    "Sinop'taki",
                ],
            ),
            (
                "Zonguldak",
                [
                    "Zonguldaklar",
                    "Zonguldak'ın",
                    "Zonguldak'a",
                    "Zonguldak'ta",
                    "Zonguldak'tan",
                    "Zonguldak'ı",
                    "Zonguldak'la",
                    "Zonguldak'taki",
                ],
            ),
            (
                "Ülkü",
                [
                    "Ülküler",
                    "Ülkü'nün",
                    "Ülkü'ye",
                    "Ülkü'de",
                    "Ülkü'den",
                    "Ülkü'yü",
                    "Ülkü'yle",
                    "Ülkü'deki",
                ],
            ),
            (
                "Bolu",
                [
                    "Bolular",
                    "Bolu'nun",
                    "Bolu'ya",
                    "Bolu'da",
                    "Bolu'dan",
                    "Bolu'yu",
                    "Bolu'yla",
                    "Bolu'daki",
                ],
            ),
        ];
        let suffixes = [
            Suffix::Plural,
            Suffix::Genitive,
            Suffix::Dative,
            Suffix::Locative,
            Suffix::Ablative,
            Suffix::Accusative,
            Suffix::Instrumental,
            Suffix::LocativeRelative,
        ];
        for (word, forms) in expected {
            for (suffix, form) in suffixes.iter().zip(forms) {
                assert_eq!(attach(word, *suffix), form, "{word} {suffix:?}");
            }
        }
    }

    #[test]
    fn numbers_sound_like_their_words() {
        let expected = [
            ("1", "1'e", "1'de"),
            ("2", "2'ye", "2'de"),
            ("3", "3'e", "3'te"),
            ("4", "4'e", "4'te"),
            ("5", "5'e", "5'te"),
            ("6", "6'ya", "6'da"),
            ("7", "7'ye", "7'de"),
            ("8", "8'e", "8'de"),
            ("9", "9'a", "9'da"),
            ("10", "10'a", "10'da"),
            ("20", "20'ye", "20'de"),
            ("40", "40'a", "40'ta"),
            ("60", "60'a", "60'ta"),
            ("100", "100'e", "100'de"),
            ("1000", "1000'e", "1000'de"),
            ("2026", "2026'ya", "2026'da"),
            ("1000000", "1000000'a", "1000000'da"),
            ("%50", "%50'ye", "%50'de"),
            ("2026/101", "2026/101'e", "2026/101'de"),
            ("0", "0'a", "0'da"),
        ];
        for (word, dative, locative) in expected {
            assert_eq!(attach(word, Suffix::Dative), dative, "{word}");
            assert_eq!(attach(word, Suffix::Locative), locative, "{word}");
        }
        assert_eq!(attach("2000", Suffix::Plural), "2000'ler");
        // Beyond u64, the last eighteen digits carry the last word.
        assert_eq!(
            attach("100000000000000000000005", Suffix::Dative),
            "100000000000000000000005'e"
        );
    }

    #[test]
    fn a_number_grouped_in_thousands_is_read_as_one_number() {
        let expected = [
            ("1.000", "1.000'e", "1.000'de"),
            ("10.000", "10.000'e", "10.000'de"),
            ("250.000", "250.000'e", "250.000'de"),
            ("1.500", "1.500'e", "1.500'de"),
            ("1.000.000", "1.000.000'a", "1.000.000'da"),
            ("3.000.000.000", "3.000.000.000'a", "3.000.000.000'da"),
            // A decimal comma ends the number: "bin virgül beş".
            ("1.000,5", "1.000,5'e", "1.000,5'te"),
            ("2,50", "2,50'ye", "2,50'de"),
            // Dots that do not group thousands are not a grouping.
            ("25.07.2026", "25.07.2026'ya", "25.07.2026'da"),
            ("E.2026", "E.2026'ya", "E.2026'da"),
            ("1234.000", "1234.000'a", "1234.000'da"),
            ("Kat 1.000", "Kat 1.000'e", "Kat 1.000'de"),
        ];
        for (word, dative, locative) in expected {
            assert_eq!(attach(word, Suffix::Dative), dative, "{word}");
            assert_eq!(attach(word, Suffix::Locative), locative, "{word}");
        }
        assert_eq!(attach("1.000", Suffix::Plural), "1.000'ler");
        assert_eq!(number_at_end("1.000"), "1.000");
        assert_eq!(number_at_end("x.1.000"), "1.000");
        assert_eq!(number_at_end("25.07.2026"), "2026");
        assert_eq!(number_at_end(""), "");
        assert!(is_grouped_in_thousands("250.000") && is_grouped_in_thousands("1.000.000"));
        for number in ["1000", "1.0000", "1234.000", "1.", ".000", ""] {
            assert!(!is_grouped_in_thousands(number), "{number}");
        }
    }

    #[test]
    fn a_full_hour_is_read_by_its_hour() {
        // The example of TDK's spelling rules, and what the hour sounds like.
        assert_eq!(attach("13.00", Suffix::Locative), "13.00'te");
        for hour in 0..=24_u8 {
            let sound = Harmony::of(&to_words(u64::from(hour)));
            for time in [
                format!("{hour}.00"),
                format!("{hour:02}.00"),
                format!("{hour:02}:00"),
                format!("Saat {hour:02}.00"),
                format!("({hour:02}:00)"),
                format!("09.00-{hour:02}.00"),
                format!("09.00–{hour:02}.00"),
            ] {
                assert_eq!(Harmony::of_word(&time), sound, "{time}");
            }
        }
        // Any other minute is read last, as before.
        for (time, locative) in [("09.15", "09.15'te"), ("17.30", "17.30'da")] {
            assert_eq!(attach(time, Suffix::Locative), locative);
        }
        // No hour, or a part of something longer: read by the two zeros.
        for text in [
            "25.00", "100.00", "13,00", "25.10.00", "1:13:00", "7/13.00", "v13.00", ".00", "00",
        ] {
            assert_eq!(Harmony::of_word(text), Harmony::of("sıfır"), "{text}");
        }
    }

    #[test]
    fn a_number_after_a_character_of_several_bytes_is_read_whole() {
        let expected = [
            ("2026–2027", "2026–2027'ye", "2026–2027'de"),
            ("1990–2000", "1990–2000'e", "1990–2000'de"),
            ("№5", "№5'e", "№5'te"),
            ("Kat\u{2011}3", "Kat\u{2011}3'e", "Kat\u{2011}3'te"),
            ("Çağrı 6", "Çağrı 6'ya", "Çağrı 6'da"),
        ];
        for (word, dative, locative) in expected {
            assert_eq!(attach(word, Suffix::Dative), dative, "{word}");
            assert_eq!(attach(word, Suffix::Locative), locative, "{word}");
        }
    }

    #[test]
    fn abbreviations_are_spelled_out_or_read_as_words() {
        let spelled = [
            ("TBMM", "TBMM'ye", "TBMM'nin"),
            ("ABD", "ABD'ye", "ABD'nin"),
            ("AB", "AB'ye", "AB'nin"),
            ("CHP", "CHP'ye", "CHP'nin"),
            ("TDK", "TDK'ye", "TDK'nin"),
            ("KDV", "KDV'ye", "KDV'nin"),
            ("TL", "TL'ye", "TL'nin"),
            ("PTT", "PTT'ye", "PTT'nin"),
            ("SGK", "SGK'ye", "SGK'nin"),
            ("AKP", "AKP'ye", "AKP'nin"),
            ("ÖSYM", "ÖSYM'ye", "ÖSYM'nin"),
            ("AYM", "AYM'ye", "AYM'nin"),
            ("AVM", "AVM'ye", "AVM'nin"),
            ("USB", "USB'ye", "USB'nin"),
            ("TC", "TC'ye", "TC'nin"),
            ("AŞ", "AŞ'ye", "AŞ'nin"),
            ("ÖTV", "ÖTV'ye", "ÖTV'nin"),
        ];
        for (word, dative, genitive) in spelled {
            assert_eq!(attach(word, Suffix::Dative), dative, "{word}");
            assert_eq!(attach(word, Suffix::Genitive), genitive, "{word}");
        }
        let read_as_words = [
            ("NATO", "NATO'ya", "NATO'nun"),
            ("YÖK", "YÖK'e", "YÖK'ün"),
            ("MEB", "MEB'e", "MEB'in"),
            ("ODTÜ", "ODTÜ'ye", "ODTÜ'nün"),
            ("TÜBİTAK", "TÜBİTAK'a", "TÜBİTAK'ın"),
            ("ASELSAN", "ASELSAN'a", "ASELSAN'ın"),
            ("TOKİ", "TOKİ'ye", "TOKİ'nin"),
            ("KARS", "KARS'a", "KARS'ın"),
            ("VAN", "VAN'a", "VAN'ın"),
            ("TÜİK", "TÜİK'e", "TÜİK'in"),
            ("ANKARA", "ANKARA'ya", "ANKARA'nın"),
            ("KEP", "KEP'e", "KEP'in"),
        ];
        for (word, dative, genitive) in read_as_words {
            assert_eq!(attach(word, Suffix::Dative), dative, "{word}");
            assert_eq!(attach(word, Suffix::Genitive), genitive, "{word}");
        }
        assert_eq!(attach("TBMM", Suffix::Plural), "TBMM'ler");
        assert_eq!(attach("TBMM", Suffix::Locative), "TBMM'de");
        assert_eq!(attach("YÖK", Suffix::Locative), "YÖK'te");
    }

    #[test]
    fn dotted_initials_are_spelled_out() {
        let expected = [
            ("A.Ş.", "A.Ş.'ye", "A.Ş.'nin", "A.Ş.'de"),
            ("A.Ş", "A.Ş'ye", "A.Ş'nin", "A.Ş'de"),
            ("T.C.", "T.C.'ye", "T.C.'nin", "T.C.'de"),
            ("A.B.D.", "A.B.D.'ye", "A.B.D.'nin", "A.B.D.'de"),
            ("K.K.T.C.", "K.K.T.C.'ye", "K.K.T.C.'nin", "K.K.T.C.'de"),
            ("T.İ.", "T.İ.'ye", "T.İ.'nin", "T.İ.'de"),
            ("H.D.", "H.D.'ye", "H.D.'nin", "H.D.'de"),
        ];
        for (word, dative, genitive, locative) in expected {
            assert_eq!(attach(word, Suffix::Dative), dative, "{word}");
            assert_eq!(attach(word, Suffix::Genitive), genitive, "{word}");
            assert_eq!(attach(word, Suffix::Locative), locative, "{word}");
        }
        assert_eq!(attach("A.Ş.", Suffix::Plural), "A.Ş.'ler");
        // By their last letter, whatever stands before the last stop.
        for word in ["a.ş.", "A..Ş", "AB.Ş", "Tic.A.Ş."] {
            assert_read_as(word, "şe");
        }
        // Of an abbreviation of longer parts, the last is read as a word.
        assert_eq!(attach("Ltd.Şti.", Suffix::Dative), "Ltd.Şti.'ye");
        assert_eq!(attach("Dr", Suffix::Dative), "Dr'a");
    }

    #[test]
    fn a_single_capital_letter_is_read_by_its_name() {
        let expected = [
            ("A. Ş.", "A. Ş.'ye", "A. Ş.'nin", "A. Ş.'de"),
            (
                "Deniz Gıda A. Ş.",
                "Deniz Gıda A. Ş.'ye",
                "Deniz Gıda A. Ş.'nin",
                "Deniz Gıda A. Ş.'de",
            ),
            ("T. C.", "T. C.'ye", "T. C.'nin", "T. C.'de"),
            ("Ahmet K.", "Ahmet K.'ye", "Ahmet K.'nin", "Ahmet K.'de"),
            ("Plan B", "Plan B'ye", "Plan B'nin", "Plan B'de"),
            ("B", "B'ye", "B'nin", "B'de"),
            // A vowel's name is the vowel: the same as reading it.
            ("Ayşe A.", "Ayşe A.'ya", "Ayşe A.'nın", "Ayşe A.'da"),
            ("Ali I.", "Ali I.'ya", "Ali I.'nın", "Ali I.'da"),
            ("Ali İ.", "Ali İ.'ye", "Ali İ.'nin", "Ali İ.'de"),
        ];
        for (word, dative, genitive, locative) in expected {
            assert_eq!(attach(word, Suffix::Dative), dative, "{word}");
            assert_eq!(attach(word, Suffix::Genitive), genitive, "{word}");
            assert_eq!(attach(word, Suffix::Locative), locative, "{word}");
        }
        assert_eq!(attach("A. Ş.", Suffix::Plural), "A. Ş.'ler");
        assert_eq!(attach("Plan B", Suffix::Plural), "Plan B'ler");
    }

    #[test]
    fn the_last_word_of_a_name_decides() {
        let expected = [
            (
                "Deniz Gıda A.Ş.",
                "Deniz Gıda A.Ş.'ye",
                "Deniz Gıda A.Ş.'nin",
            ),
            ("Deniz Gıda AŞ", "Deniz Gıda AŞ'ye", "Deniz Gıda AŞ'nin"),
            ("Ali Rıza", "Ali Rıza'ya", "Ali Rıza'nın"),
            ("Ankara Batı", "Ankara Batı'ya", "Ankara Batı'nın"),
        ];
        for (word, dative, genitive) in expected {
            assert_eq!(attach(word, Suffix::Dative), dative, "{word}");
            assert_eq!(attach(word, Suffix::Genitive), genitive, "{word}");
        }
        assert_eq!(
            attach("Deniz Gıda A.Ş.", Suffix::Plural),
            "Deniz Gıda A.Ş.'ler"
        );
        assert_eq!(attach("Ali Rıza", Suffix::Plural), "Ali Rızalar");
        assert_eq!(last_word("Deniz Gıda A.Ş"), "A.Ş");
        assert_eq!(last_word("TBMM"), "TBMM");
        assert_eq!(last_word(""), "");
    }

    #[test]
    fn decomposed_letters_are_read_as_composed() {
        let expected = [
            ("Ko\u{308}ln", Suffix::Dative, "Ko\u{308}ln'e"),
            ("Ko\u{308}ln", Suffix::Locative, "Ko\u{308}ln'de"),
            (
                "U\u{308}lku\u{308}",
                Suffix::Genitive,
                "U\u{308}lku\u{308}'nün",
            ),
            ("Koc\u{327}", Suffix::Locative, "Koc\u{327}'ta"),
            ("TOKI\u{307}", Suffix::Dative, "TOKI\u{307}'ye"),
            (
                "TU\u{308}BI\u{307}TAK",
                Suffix::Plural,
                "TU\u{308}BI\u{307}TAK'lar",
            ),
        ];
        for (word, suffix, form) in expected {
            assert_eq!(attach(word, suffix), form, "{word:?} {suffix:?}");
        }
        assert_eq!(suffix_for("Ko\u{308}ln", Suffix::Genitive), "ün");
        assert_eq!(attach_spoken("X", "Ko\u{308}ln", Suffix::Dative), "X'e");
    }

    #[test]
    fn a_letter_standing_alone_at_the_end_is_read_by_its_name() {
        let expected = [
            ("4/c", "4/c'ye", "4/c'de"),
            ("5/b", "5/b'ye", "5/b'de"),
            ("Madde 5/b", "Madde 5/b'ye", "Madde 5/b'de"),
            ("5G", "5G'ye", "5G'de"),
            ("3D", "3D'ye", "3D'de"),
            ("B2B", "B2B'ye", "B2B'de"),
            ("Plan b", "Plan b'ye", "Plan b'de"),
            // A vowel's name is the vowel: the same as reading it.
            ("5A", "5A'ya", "5A'da"),
        ];
        for (word, dative, locative) in expected {
            assert_eq!(attach(word, Suffix::Dative), dative, "{word}");
            assert_eq!(attach(word, Suffix::Locative), locative, "{word}");
        }
        assert_eq!(attach("4/c", Suffix::Plural), "4/c'ler");
        assert_eq!(attach("5G", Suffix::Plural), "5G'ler");
        assert_eq!(attach("B&B", Suffix::Dative), "B&B'ye");
        // A word without a vowel that is more than a lone letter is read
        // as written.
        assert_eq!(attach("Brr", Suffix::Dative), "Brr'a");
        assert_eq!(letters_at_end("90km/h"), ("90km/", "h"));
        assert_eq!(letters_at_end("Brr"), ("", "Brr"));
        assert_eq!(letters_at_end("5"), ("5", ""));
        assert_eq!(single_letter("ş"), Some('ş'));
        assert_eq!(single_letter("km"), None);
        assert_eq!(single_letter(""), None);
    }

    #[test]
    fn any_sign_sets_a_letter_apart_and_quotes_do_not_count() {
        for word in [
            "“B”",
            "‘B’",
            "«B»",
            "„B“",
            "\"B\"",
            "'B'",
            "(B)",
            "[b]",
            "“b”",
            "5–b",
            "5—b",
            "5∕b",
            "5·b",
            "§b",
            "№B",
            "5\u{a0}b",
            "5\u{200b}b",
            "\u{200e}B",
            "20 °C",
            "20°C",
            "20˚C",
            "5/1-(b)",
            "C++",
            "C#",
        ] {
            assert_eq!(Harmony::of_word(word), Harmony::of("be"), "{word}");
            assert_eq!(attach(word, Suffix::Plural), format!("{word}'ler"));
        }
        // So with an abbreviation, whose reading they used to hide.
        for (word, dative) in [
            ("(SGK)", "(SGK)'ye"),
            (
                "Sosyal Güvenlik Kurumu (SGK)",
                "Sosyal Güvenlik Kurumu (SGK)'ye",
            ),
            ("“TBMM”", "“TBMM”'ye"),
            ("“A.Ş.”", "“A.Ş.”'ye"),
            ("(NATO)", "(NATO)'ya"),
        ] {
            assert_eq!(attach(word, Suffix::Dative), dative);
        }
        // Between two letters a hyphen does not start an abbreviation.
        assert_eq!(attach("TÜRK-İŞ", Suffix::Dative), "TÜRK-İŞ'e");
    }

    #[test]
    fn a_letter_after_an_apostrophe_a_mark_or_an_accent_belongs_to_its_word() {
        let expected = [
            ("McDonald's", Suffix::Dative, "McDonald's'a"),
            ("McDonald’s", Suffix::Locative, "McDonald’s'ta"),
            ("Sa'd", Suffix::Dative, "Sa'd'a"),
            // i + U+0307 is what a language-blind lower case makes of İ.
            ("Deni\u{307}z", Suffix::Dative, "Deni\u{307}z'e"),
            ("Emi\u{307}n", Suffix::Genitive, "Emi\u{307}n'in"),
            ("Yiği\u{307}t", Suffix::Locative, "Yiği\u{307}t'te"),
            ("Kös\u{b8}k", Suffix::Locative, "Kös\u{b8}k'te"),
            // Invisible characters: a soft hyphen, a joiner, a direction mark.
            ("Kita\u{ad}p", Suffix::Locative, "Kita\u{ad}p'ta"),
            ("Ayş\u{200d}e", Suffix::Dative, "Ayş\u{200d}e'ye"),
            ("Zey\u{200e}p", Suffix::Locative, "Zey\u{200e}p'te"),
            // A number's own suffix is no letter that stands alone.
            ("13'ü", Suffix::Dative, "13'ü'ye"),
            ("F-16's", Suffix::Dative, "F-16's'a"),
            // Nor is what an apostrophe or a mark joins a unit.
            ("Ali'm", Suffix::Dative, "Ali'm'e"),
            ("Di\u{307}kg", Suffix::Dative, "Di\u{307}kg'e"),
        ];
        for (word, suffix, form) in expected {
            assert_eq!(attach(word, suffix), form, "{word:?} {suffix:?}");
        }
        // Nor do they take the apostrophe before the plural.
        assert_eq!(attach("Emi\u{307}n", Suffix::Plural), "Emi\u{307}nler");
        assert_eq!(attach("Ays\u{331}e", Suffix::Plural), "Ays\u{331}eler");
        assert!(stands_alone("") && stands_alone("5") && stands_alone("5\u{307}"));
        assert!(!stands_alone("McDonald'") && !stands_alone("Deni\u{307}"));
        assert!(!stands_alone("13'") && !stands_alone("5’"));
        // Nor does the plural of one take an apostrophe of its own.
        assert_eq!(attach("13'ü", Suffix::Plural), "13'üler");
    }

    #[test]
    fn a_schwa_is_read_as_the_e_turkish_writes_for_it() {
        assert_eq!(attach("Ülviyyə", Suffix::Dative), "Ülviyyə'ye");
        assert_eq!(attach("Məmməd", Suffix::Genitive), "Məmməd'in");
    }

    #[test]
    fn a_unit_is_read_as_the_unit() {
        // The examples of TDK's spelling rules.
        assert_eq!(attach("cm", Suffix::Accusative), "cm'yi");
        assert_eq!(attach("kg", Suffix::Ablative), "kg'dan");
        assert_eq!(attach("mm", Suffix::Ablative), "mm'den");
        assert_eq!(suffix_for("kr.", Suffix::Genitive), "un");
        // Every symbol, after a number, with the suffixes its name takes.
        let expected = [
            (
                "m km dm cm mm µm μm nm mt Nm kNm l L lt dl dL cl cL ml mL cc \
                 s sn ms µs μs ns cal kcal",
                "ye",
                "de",
                "nin",
            ),
            ("dk", "ya", "da", "nın"),
            ("T", "ya", "da", "nın"),
            ("g gr kg mg µg μg", "a", "da", "ın"),
            ("ha da Pa hPa kPa MPa", "a", "da", "ın"),
            ("t N kN Ω kΩ MΩ", "a", "da", "un"),
            ("V kV mV", "a", "ta", "un"),
            ("W kW MW GW mW", "a", "ta", "ın"),
            ("kB KB MB GB TB PB KiB MiB GiB TiB", "a", "ta", "ın"),
            ("kr", "a", "ta", "un"),
            ("h sa Wh kWh MWh GWh TWh Ah mAh", "e", "te", "in"),
            ("A kA mA µA μA VA kVA MVA", "e", "de", "in"),
            ("Hz kHz MHz GHz K dB px", "e", "de", "in"),
            ("J kJ MJ GJ", "e", "de", "ün"),
        ];
        for (symbols, dative, locative, genitive) in expected {
            for symbol in symbols.split_whitespace() {
                for number in ["5 ", "1.000 ", "2,5 ", "10-15 ", "±5 ", "(5 ", "5\u{a0}"] {
                    let word = format!("{number}{symbol}");
                    assert_eq!(suffix_for(&word, Suffix::Dative), dative, "{word}");
                    assert_eq!(suffix_for(&word, Suffix::Locative), locative, "{word}");
                    assert_eq!(suffix_for(&word, Suffix::Genitive), genitive, "{word}");
                    let plural = Harmony::of_word(&word).suffix(Suffix::Plural);
                    assert_eq!(attach(&word, Suffix::Plural), format!("{word}'{plural}"));
                }
            }
        }
        // The ohm sign and the kelvin sign are the letters, in NFC.
        assert_eq!(suffix_for("5 \u{2126}", Suffix::Genitive), "un");
        assert_eq!(suffix_for("5 \u{212a}", Suffix::Dative), "e");
    }

    #[test]
    fn a_symbol_that_may_be_something_else_needs_a_number() {
        // Several letters with a small one among them can only be a unit.
        for (word, spoken) in [
            ("km", "metre"),
            ("beş km", "metre"),
            ("5km", "metre"),
            ("kWh", "saet"),
            ("MiB", "bayt"),
            ("TL/kg", "gram"),
        ] {
            assert_read_as(word, spoken);
        }
        // One letter, capitals alone and what is also a word: by a number.
        for (word, with_number, without) in [
            ("V", "volt", "ve"),
            ("W", "vat", "çift ve"),
            ("g", "gram", "ge"),
            ("t", "ton", "te"),
            ("h", "saet", "he"),
            ("MB", "bayt", "be"),
            ("GB", "bayt", "be"),
            ("ha", "hektar", "ha"),
            ("da", "dekar", "da"),
            ("sa", "saet", "sa"),
        ] {
            assert_read_as(&format!("5 {word}"), with_number);
            assert_read_as(&format!("5{word}"), with_number);
            assert_read_as(word, without);
            assert_read_as(&format!("Plan {word}"), without);
        }
        // Glued to a number, these are doors, classes and names of things.
        for (letter, spaced, glued) in [
            ("A", "amper", "a"),
            ("J", "jül", "je"),
            ("K", "kelvin", "ke"),
            ("N", "nevton", "ne"),
            ("T", "tesla", "te"),
        ] {
            assert_read_as(&format!("16 {letter}"), spaced);
            assert_read_as(&format!("16{letter}"), glued);
        }
        // A letter after a citation is its clause.
        for (word, spoken) in [
            ("142/2g", "ge"),
            ("142/2 g", "ge"),
            ("m.17/1-g", "ge"),
            ("17/1h", "he"),
            ("5/t", "te"),
        ] {
            assert_read_as(word, spoken);
        }
        // A quotient is read by what it divides by.
        for (word, spoken) in [
            ("90 km/h", "saet"),
            ("90km/h", "saet"),
            ("km/sa", "saet"),
            ("5 m/s", "saniye"),
            ("mg/kg", "gram"),
        ] {
            assert_read_as(word, spoken);
        }
        // Other spellings of the symbols count after a number only: "db" is
        // a database as well.
        for (word, spoken) in [
            ("50 KG", "gram"),
            ("10 Km", "metre"),
            ("5 KW", "vat"),
            ("5 kwh", "saet"),
            ("35 kv", "volt"),
            ("5 KVA", "amper"),
            ("5 KN", "nevton"),
            ("5 KPA", "paskal"),
            ("5 KJ", "jül"),
            ("5 DK", "dakika"),
            ("16 gb", "bayt"),
            ("50 HZ", "hertz"),
            ("60 db", "desibel"),
            ("db", "db"),
            ("gb", "gb"),
            ("Km", "Km"),
            // A single letter means something else in the other case.
            ("5 G", "ge"),
        ] {
            assert_read_as(word, spoken);
        }
        // An abbreviation reads the same glued to its number.
        assert_read_as("100 TL", "le");
        assert_read_as("100TL", "le");
        assert_eq!(attach("100TL", Suffix::Plural), "100TL'ler");
        // Words that only look like a symbol.
        for word in ["hmm", "Ali", "kgm", "gün/ay", "Dam"] {
            assert_read_as(word, word);
        }
    }

    #[test]
    fn a_sign_after_a_number_is_read_aloud() {
        for (word, dative) in [
            ("100 ₺", "100 ₺'ya"),
            ("100₺", "100₺'ya"),
            ("100 $", "100 $'a"),
            ("100 €", "100 €'ya"),
            ("(100 €)", "(100 €)'ya"),
            ("100 £", "100 £'e"),
            ("30°", "30°'ye"),
            // The percent sign is read before its number, wherever it stands.
            ("%10", "%10'a"),
            ("10%", "10%'a"),
            // Other signs are not read.
            ("10!", "10!'a"),
            ("(10)", "(10)'a"),
        ] {
            assert_eq!(attach(word, Suffix::Dative), dative);
        }
    }

    #[test]
    fn an_exponent_takes_its_suffix_without_an_apostrophe() {
        // The examples of TDK's spelling rules.
        assert_eq!(attach("cm³", Suffix::Dative), "cm³e");
        assert_eq!(attach("m²", Suffix::Dative), "m²ye");
        assert_eq!(attach("6⁴", Suffix::Ablative), "6⁴ten");
        // "iki" and "üç" take the suffixes of "kare" and "küp".
        assert_eq!(Harmony::of_word("120 m²"), Harmony::of("metrekare"));
        assert_eq!(Harmony::of_word("5 m³"), Harmony::of("metreküp"));
        assert_eq!(attach("120 m²", Suffix::Plural), "120 m²ler");
        assert_eq!(attach("kg/m³", Suffix::Locative), "kg/m³te");
        assert_eq!(attach("10¹²", Suffix::Dative), "10¹²ye");
        assert_eq!(attach("10⁻⁶", Suffix::Dative), "10⁻⁶ya");
        assert_eq!(attach_spoken("m²", "metrekare", Suffix::Genitive), "m²nin");
        // The plain digits people type instead read the same.
        assert_eq!(attach("120 m2", Suffix::Dative), "120 m2'ye");
        assert_eq!(attach("5 m3", Suffix::Dative), "5 m3'e");
        for (digit, superscript) in (0..).zip("⁰¹²³⁴⁵⁶⁷⁸⁹".chars()) {
            assert_eq!(superscript_digit(superscript), Some(digit));
        }
        assert_eq!(superscript_digit('2'), None);
    }

    #[test]
    fn a_capital_without_a_name_is_read_as_written() {
        assert_eq!(attach("É", Suffix::Dative), "É'ye");
        assert_eq!(attach("Plan É", Suffix::Dative), "Plan É'ye");
        assert_eq!(attach("Plan é", Suffix::Dative), "Plan é'ye");
        assert_eq!(letter_name('é', &SuffixOptions::new()), None);
        assert_eq!(letter_name('ş', &SuffixOptions::new()), Some("şe"));
    }

    #[test]
    fn numbers_past_eighteen_digits_are_read_by_their_last_word() {
        // 10^18, "bir kentilyon", fits in u64 and is read whole.
        assert_eq!(
            attach("1000000000000000000", Suffix::Genitive),
            "1000000000000000000'un"
        );
        assert_eq!(
            attach("1.000.000.000.000.000.000", Suffix::Accusative),
            "1.000.000.000.000.000.000'u"
        );
        // u64::MAX ends in "beş".
        assert_eq!(
            attach("18446744073709551615", Suffix::Dative),
            "18446744073709551615'e"
        );
        // Past u64, the last eighteen digits carry the last word ("altı"),
        // or, when they are all zero, a scale word in "-lyon" does.
        assert_eq!(
            attach("18446744073709551616", Suffix::Dative),
            "18446744073709551616'ya"
        );
        assert_eq!(
            attach("100000000000000000000000", Suffix::Genitive),
            "100000000000000000000000'un"
        );
    }

    #[test]
    fn a_name_that_ends_in_a_possessive_takes_its_suffix_with_an_n() {
        // The examples of TDK's spelling rules.
        for (name, suffix, form) in [
            (
                "Sait Halim Paşa Yalısı",
                Suffix::Ablative,
                "Sait Halim Paşa Yalısı'ndan",
            ),
            (
                "Telif Hakkı Yayın ve Satış Yönetmeliği",
                Suffix::Accusative,
                "Telif Hakkı Yayın ve Satış Yönetmeliği'ni",
            ),
            ("Avrupa Birliği", Suffix::Dative, "Avrupa Birliği'ne"),
        ] {
            assert_eq!(attach(name, suffix), form);
        }
        // Those of its rule for institutions, which it writes without the
        // apostrophe.
        for (name, suffix, form) in [
            ("Büyük Millet Meclisi", Suffix::Dative, "ne"),
            ("Anonim Ortaklığı", Suffix::Dative, "na"),
            ("Edebiyatı Bölümü Başkanlığı", Suffix::Genitive, "nın"),
            ("Mavi Köşe Bakkaliyesi", Suffix::Ablative, "nden"),
        ] {
            assert_eq!(suffix_for(name, suffix), form, "{name}");
        }
        // What the texts of an office are full of.
        for (name, dative) in [
            ("Ankara Batı Adliyesi", "ne"),
            ("Yargıtay 12. Hukuk Dairesi", "ne"),
            ("Ankara Vergi Dairesi Müdürlüğü", "ne"),
            ("Sigorta Tahkim Komisyonu", "na"),
            ("İstanbul Anadolu Başsavcılığı", "na"),
            ("Türkiye İş Bankası", "na"),
            ("Türk Kızılay Derneği", "ne"),
            ("Koç Holding", "e"),
            ("Haşim İşcan Mahallesi", "ne"),
            ("Çankaya İlçesi", "ne"),
            ("İletişim Yayınları", "na"),
        ] {
            assert_eq!(suffix_for(name, Suffix::Dative), dative, "{name}");
        }
        // Every suffix, after each of the four vowels.
        let expected = [
            (
                "Üsküdar Caddesi",
                ["ler", "nin", "ne", "nde", "nden", "ni", "yle", "ndeki"],
            ),
            (
                "Türk Hava Yolları",
                ["lar", "nın", "na", "nda", "ndan", "nı", "yla", "ndaki"],
            ),
            (
                "Ekrem İmamoğlu",
                ["lar", "nun", "na", "nda", "ndan", "nu", "yla", "ndaki"],
            ),
            (
                "Nüfus Müdürlüğü",
                ["ler", "nün", "ne", "nde", "nden", "nü", "yle", "ndeki"],
            ),
        ];
        let suffixes = [
            Suffix::Plural,
            Suffix::Genitive,
            Suffix::Dative,
            Suffix::Locative,
            Suffix::Ablative,
            Suffix::Accusative,
            Suffix::Instrumental,
            Suffix::LocativeRelative,
        ];
        for (name, forms) in expected {
            for (suffix, form) in suffixes.into_iter().zip(forms) {
                assert_eq!(suffix_for(name, suffix), form, "{name} {suffix:?}");
            }
        }
        // In capitals, in quotes, decomposed, and after another word's suffix.
        for (name, dative) in [
            ("ANKARA 3. ASLİYE HUKUK MAHKEMESİ", "MAHKEMESİ'ne"),
            ("“Kuşadası”", "“Kuşadası”'na"),
            ("Kus\u{327}adası", "Kus\u{327}adası'na"),
            ("Atatürk'ün Odası", "Atatürk'ün Odası'na"),
        ] {
            assert!(attach(name, Suffix::Dative).ends_with(dative), "{name}");
        }
    }

    #[test]
    fn a_possessive_that_shows_in_nothing_is_left_to_the_caller() {
        for (name, suffix, read, given) in [
            ("Bakanlar Kurulu", Suffix::Dative, "ya", "na"),
            ("Türk Dil Kurumu", Suffix::Ablative, "dan", "ndan"),
            ("Çanakkale Boğazı", Suffix::Locative, "da", "nda"),
            ("Millî Eğitim Temel Kanunu", Suffix::Dative, "ya", "na"),
            ("Osmanlı Devleti", Suffix::LocativeRelative, "deki", "ndeki"),
            ("Kurtuluş Savaşı", Suffix::Accusative, "yı", "nı"),
            ("Silivri Cezaevi", Suffix::Dative, "ye", "ne"),
        ] {
            let harmony = Harmony::of_word(name);
            assert_eq!(harmony.suffix(suffix), read, "{name}");
            assert_eq!(harmony.possessive(true).suffix(suffix), given, "{name}");
        }
    }

    #[test]
    fn the_caller_says_what_the_form_of_a_name_does_not() {
        let told = |possessive| SuffixOptions::new().possessive(possessive);
        for (name, suffix, read, form) in [
            ("Bakanlar Kurulu", Suffix::Dative, "'ya", "'na"),
            ("BAKANLAR KURULU", Suffix::Locative, "'da", "'nda"),
            ("Türk Borçlar Kanunu", Suffix::Accusative, "'yu", "'nu"),
            (
                "Silivri Cezaevi",
                Suffix::LocativeRelative,
                "'deki",
                "'ndeki",
            ),
        ] {
            assert_eq!(attach(name, suffix), format!("{name}{read}"));
            assert_eq!(
                attach_with(name, suffix, &told(true)),
                format!("{name}{form}")
            );
            assert_eq!(
                attach_with(name, suffix, &told(false)),
                format!("{name}{read}")
            );
        }
        // Foreign names that end like a possessive, which 0.1 did not take
        // for one.
        for name in ["Tbilisi", "Kutaisi", "Sulawesi", "Assisi", "Piranesi"] {
            assert_eq!(attach(name, Suffix::Dative), format!("{name}'ne"));
            let plain = attach_with(name, Suffix::Dative, &told(false));
            assert_eq!(plain, format!("{name}'ye"));
        }
        // After a sign that joins the letters to their word, too.
        assert_eq!(
            attach("L'Aquila Kos¸ku", Suffix::Dative),
            "L'Aquila Kos¸ku'ya"
        );
        assert_eq!(
            attach_with("L'Aquila Kos¸ku", Suffix::Dative, &told(true)),
            "L'Aquila Kos¸ku'na"
        );
        // What is read by its name ends in none, nor does a consonant.
        for name in [
            "TBMM",
            "KVKK",
            "Deniz Gıda A.Ş.",
            "Plan B",
            "2026",
            "1.000",
            "5 kg",
            "120 m²",
            "100 ₺",
            "Cilt IV",
            "Ahmet",
            "",
        ] {
            for suffix in [
                Suffix::Genitive,
                Suffix::Dative,
                Suffix::Locative,
                Suffix::Accusative,
            ] {
                let read = attach(name, suffix);
                assert_eq!(attach_with(name, suffix, &told(true)), read);
                assert_eq!(attach_with(name, suffix, &told(false)), read);
            }
        }
        assert_eq!(told(true).is_possessive(), Some(true));
        assert_eq!(told(true).read_k_as_ka(true).is_possessive(), Some(true));
    }

    #[test]
    fn a_possessive_can_be_given_or_taken_back() {
        let name = Harmony::of("Yaprak Dökümü");
        assert!(!name.is_possessive() && name.possessive(true).is_possessive());
        assert_eq!(name.suffix(Suffix::Locative), "de");
        assert_eq!(name.possessive(true).suffix(Suffix::Locative), "nde");
        let found = Harmony::of_word("Ankara Barosu");
        assert!(found.is_possessive());
        assert_eq!(found.possessive(false).suffix(Suffix::Dative), "ya");
        // A possessive ends in its vowel; there is none after a consonant.
        let ahmet = Harmony::of("Ahmet");
        for suffix in [Suffix::Dative, Suffix::Ablative, Suffix::Accusative] {
            assert_eq!(ahmet.possessive(true).suffix(suffix), ahmet.suffix(suffix));
        }
        // The sound alone does not tell, so a spoken form has none.
        assert!(!Harmony::of("Mahkemesi").is_possessive());
        assert_eq!(
            attach_spoken("Ankara Barosu", "barosu", Suffix::Dative),
            "Ankara Barosu'ya"
        );
    }

    #[test]
    fn k_is_read_as_the_options_say() {
        let ka = SuffixOptions::new().read_k_as_ka(true);
        assert!(ka.reads_k_as_ka() && !SuffixOptions::default().reads_k_as_ka());
        for (word, ke, ka_form) in [
            ("KVKK", "KVKK'nin", "KVKK'nın"),
            ("TDK", "TDK'nin", "TDK'nın"),
            ("İİK", "İİK'nin", "İİK'nın"),
            ("(SGK)", "(SGK)'nin", "(SGK)'nın"),
            ("Ahmet K.", "Ahmet K.'nin", "Ahmet K.'nın"),
            ("5/k", "5/k'nin", "5/k'nın"),
            // A word, a unit, another letter and a number stay as they are.
            ("TÜBİTAK", "TÜBİTAK'ın", "TÜBİTAK'ın"),
            ("RTÜK", "RTÜK'ün", "RTÜK'ün"),
            ("300 K", "300 K'in", "300 K'in"),
            ("TBMM", "TBMM'nin", "TBMM'nin"),
            ("Tarık", "Tarık'ın", "Tarık'ın"),
        ] {
            assert_eq!(attach(word, Suffix::Genitive), ke);
            assert_eq!(attach_with(word, Suffix::Genitive, &ka), ka_form);
            assert_eq!(
                Harmony::of_word(word),
                Harmony::of_word_with(word, &SuffixOptions::new())
            );
        }
    }

    #[test]
    fn a_sign_starts_an_abbreviation_as_a_space_does() {
        for (word, dative) in [
            ("CHP-MHP", "CHP-MHP'ye"),
            ("CHP–MHP", "CHP–MHP'ye"),
            ("TÜRKİYE-AB", "TÜRKİYE-AB'ye"),
            ("Türkiye-ABD", "Türkiye-ABD'ye"),
            ("TBMM/SGK", "TBMM/SGK'ye"),
            ("TBMM/KİT", "TBMM/KİT'e"),
            ("KVKK.GOV.TR", "KVKK.GOV.TR'ye"),
            // The part after the sign may be a word.
            ("TÜRK-İŞ", "TÜRK-İŞ'e"),
            ("HAK-İŞ", "HAK-İŞ'e"),
            ("KAMU-SEN", "KAMU-SEN'e"),
            ("DİSK-AR", "DİSK-AR'a"),
            ("YILMAZ-ÖZ", "YILMAZ-ÖZ'e"),
            ("İSTANBUL-KARS", "İSTANBUL-KARS'a"),
            ("Türk-İş", "Türk-İş'e"),
        ] {
            assert_eq!(attach(word, Suffix::Dative), dative);
            assert!(attach(word, Suffix::Plural).ends_with("ler") == dative.ends_with('e'));
        }
        // The plural tells an abbreviation from a name.
        assert_eq!(attach("CHP-MHP", Suffix::Plural), "CHP-MHP'ler");
        assert_eq!(attach("Türk-İş", Suffix::Plural), "Türk-İşler");
    }

    #[test]
    fn a_word_in_capitals_takes_the_suffix_it_takes_in_small_letters() {
        // Loanwords start and end in consonants that Turkish words do not;
        // TDK reads "RTÜK" and "CMUK" as words too.
        for (word, dative) in [
            ("TRABZON", "'a"),
            ("ELEKTRİK", "'e"),
            ("HOLDİNG", "'e"),
            ("PROTOKOL", "'a"),
            ("RTÜK", "'e"),
            ("CMUK", "'a"),
            ("KYOK", "'a"),
            ("GRUP", "'a"),
            ("SPOR", "'a"),
            ("TREN", "'e"),
            ("STRES", "'e"),
            ("SLAYT", "'a"),
            ("FORD", "'a"),
            ("ŞERH", "'e"),
            ("EFEKT", "'e"),
            ("TOBB", "'a"),
            ("MESS", "'e"),
            ("CERN", "'e"),
            ("WEB", "'e"),
            ("LEXUS", "'a"),
            ("KONTEKST", "'e"),
            ("SCHMİDT", "'e"),
        ] {
            assert_eq!(attach(word, Suffix::Dative), format!("{word}{dative}"));
            assert_read_as(word, &crate::lowercase(word));
        }
        // Spelled out: no vowel, or no word starts or ends so.
        for word in [
            "TBMM", "PTT", "ABD", "EGM", "İHD", "ÖSYM", "AİHM", "İETT", "UETS", "EYT", "TMMOB",
            "GSYİH", "CGTİHK", "YİBBGK", "HAGB", "DEHB", "İİK", "İİBF", "AOÇ", "ÖİB", "EFT", "ERP",
            "ALS", "UUID",
        ] {
            let last = word.chars().next_back().map(lowercase_char).unwrap();
            let name = letter_name(last, &SuffixOptions::new()).unwrap();
            assert_read_as(word, name);
        }
    }

    #[test]
    fn two_letters_are_a_word_only_where_they_go_on_a_name() {
        for word in [
            "AĞ", "AK", "AR", "AY", "AZ", "EK", "EL", "ER", "EŞ", "ET", "EV", "İÇ", "İL", "İŞ",
            "İZ", "OK", "ON", "OT", "OY", "ÖN", "ÖZ", "UÇ", "UZ", "ÜÇ", "ÜN", "ÜS",
        ] {
            // The surname in capitals of official papers, and the unions.
            for before in [
                "Ahmet ",
                "AHMET ",
                "Av. ",
                "Av.",
                "Prof. Dr. ",
                "Prof.Dr. ",
                "A. ",
                "A.",
                "TÜRK-",
                "TEZ-KOOP-",
                "TÜRK\u{2011}",
                "TÜRK–",
                "LOG_",
            ] {
                assert_read_as(&format!("{before}{word}"), &crate::lowercase(word));
            }
            // Anywhere else they are spelled out, as in "TBK": "AK" is a law
            // (Avukatlık Kanunu), and so is "AY" (Anayasa).
            let last = word.chars().next_back().unwrap_or_default();
            let spelled = Harmony::of_word(&format!("TB{last}"));
            for before in [
                "",
                "1982 ",
                "1136 sayılı ",
                "T.C. ",
                "T.C.",
                "Avukatlık Kanunu (",
                "Avukatlık Kanunu(",
                "“",
                "5-",
                "-",
            ] {
                let name = format!("{before}{word}");
                assert_eq!(Harmony::of_word(&name), spelled, "{name}");
            }
        }
        for (name, suffix, form) in [
            ("AK", Suffix::Genitive, "AK'nin"),
            ("1136 sayılı AK", Suffix::Genitive, "1136 sayılı AK'nin"),
            ("1982 AY", Suffix::Locative, "1982 AY'de"),
            ("T.C. AY", Suffix::Genitive, "T.C. AY'nin"),
            ("Ahmet ÖZ", Suffix::Genitive, "Ahmet ÖZ'ün"),
            ("TÜRK-İŞ", Suffix::Dative, "TÜRK-İŞ'e"),
        ] {
            assert_eq!(attach(name, suffix), form);
        }
        for (word, spoken) in [
            ("AB", "be"),
            ("AŞ", "şe"),
            ("AP", "pe"),
            ("İK", "ke"),
            ("IP", "pe"),
            ("TV", "ve"),
            ("TL", "le"),
            ("BM", "me"),
        ] {
            assert_read_as(word, spoken);
        }
    }

    #[test]
    fn a_roman_numeral_is_read_as_its_number() {
        let numerals = [
            "II", "III", "IV", "VI", "VII", "VIII", "IX", "XI", "XII", "XIII", "XIV", "XV", "XVI",
            "XVII", "XVIII", "XIX", "XX", "XXI", "XXX", "XXXIX",
        ];
        let numbers = [
            2, 3, 4, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 30, 39,
        ];
        for (numeral, number) in numerals.into_iter().zip(numbers) {
            assert_read_as(&format!("Cilt {numeral}"), &to_words(number));
            assert_read_as(&format!("Ek-{numeral}"), &to_words(number));
        }
        assert_eq!(attach("Ek II", Suffix::Locative), "Ek II'de");
        assert_eq!(attach("Bölüm IV", Suffix::Plural), "Bölüm IV'ler");
        // One letter may be just that, and these are no numerals.
        for (word, spoken) in [
            ("Plan V", "ve"),
            ("Bölüm X", "iks"),
            ("VV", "ve"),
            ("XL", "le"),
        ] {
            assert_read_as(word, spoken);
        }
    }

    #[test]
    fn edge_cases_do_not_panic() {
        assert_eq!(attach("", Suffix::Dative), "'a");
        assert_eq!(attach("...", Suffix::Dative), "...'a");
        assert_eq!(attach("Brr", Suffix::Dative), "Brr'a");
        assert_eq!(attach("Show", Suffix::Dative), "Show'a");
        assert_eq!(attach("Max", Suffix::Locative), "Max'ta");
        assert_eq!(attach("Café", Suffix::Dative), "Café'ye");
        assert_eq!(Harmony::of("").suffix(Suffix::Plural), "lar");
        assert_eq!(suffix_for("TBMM", Suffix::Plural), "ler");
        assert_eq!(attach("İ", Suffix::Dative), "İ'ye");
        assert_eq!(attach("ı", Suffix::Dative), "ı'ya");
        assert_eq!(attach("-", Suffix::Dative), "-'a");
        assert_eq!(attach("½", Suffix::Dative), "½'a");
    }
}
