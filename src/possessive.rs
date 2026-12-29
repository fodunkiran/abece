//! Names that end in the possessive of the third person: "Asliye Hukuk
//! Mahkemesi", "Nüfus Müdürlüğü", "Türk Hava Yolları", "Kuşadası".
//!
//! A suffix after such a name takes the pronominal `n`, "Mahkemesi'ne",
//! "Kuşadası'nda", where a name that just ends in a vowel takes a buffer
//! letter or nothing, "Ali'ye", "Kayseri'de". Only what the form of a name
//! shows is read here. The possessive of other nouns that end in a consonant
//! looks like any name in a high vowel, "Merkezi" and "Kurulu" like "Remzi"
//! and "Kutlu". Telling them apart would take a list of nouns, and none is
//! ever complete; such names are left to the caller, who has
//! [`Harmony::possessive`](crate::suffix::Harmony::possessive).

use core::iter::Rev;
use core::str::Chars;

use crate::letters::{is_back_vowel, is_rounded_vowel, is_vowel, lowercase_char};

/// The words that end in "-sı" by themselves and only look like possessives.
/// A dictionary knows hardly any other, here or in [`OTHER_WORDS_IN_GI`].
const OTHER_WORDS_IN_SI: [&str; 7] = [
    "cumartesi",
    "durusu",
    "karesi",
    "kayısı",
    "pardösü",
    "pazartesi",
    "ulusu",
];

/// The words that end in "-ğı" by themselves, without "doğu" and its
/// compounds ("Ortadoğu").
const OTHER_WORDS_IN_GI: [&str; 10] = [
    "aşağı",
    "bayağı",
    "buğu",
    "bukağı",
    "buzağı",
    "divriği",
    "kaşağı",
    "kırağı",
    "kuğu",
    "yapağı",
];

/// Whether the form of `word`, in either case, shows the possessive of the
/// third person.
pub(crate) fn ends_in_possessive(word: &str) -> bool {
    let mut letters = word.chars().rev().map(lowercase_char);
    // A final "î" makes adjectives and names of nouns, not possessives.
    let Some(last @ ('ı' | 'i' | 'u' | 'ü')) = letters.next() else {
        return false;
    };
    let (Some(consonant), Some(before)) = (letters.next(), letters.next()) else {
        return false;
    };
    let follows_vowel = is_vowel(before) && last == high_vowel_after(before);
    match consonant {
        // The suffix after a vowel, "-sı", on a stem of three letters or
        // more: "Mahkemesi", "Odası" and also "Meclisi", but not "Sisi". What
        // breaks the harmony is no suffix: "Hulusi", "Karasu".
        's' => follows_vowel && letters.nth(1).is_some() && !is_one_of(word, &OTHER_WORDS_IN_SI),
        // The "k" of a noun softens before the suffix: "Müdürlüğü", "Dağı".
        'ğ' => {
            follows_vowel
                && letters.next().is_some()
                && before_ending(word, "doğu").is_none()
                && !is_one_of(word, &OTHER_WORDS_IN_GI)
        }
        'r' => ends_in_plural_possessive(word),
        // The surnames and places in "-oğlu", and the nouns in "-yon":
        // "İmamoğlu", "Komisyonu". No other name ends in either.
        'l' => before_ending(word, "oğlu").is_some(),
        'n' => before_ending(word, "yonu").is_some(),
        _ => false,
    }
}

/// What stands before `ending` in `word`, from its last letter on, or `None`
/// for a word that ends in something else. `ending` is in lower case.
fn before_ending<'a>(word: &'a str, ending: &str) -> Option<Rev<Chars<'a>>> {
    let mut letters = word.chars().rev();
    ending
        .chars()
        .rev()
        .all(|letter| letters.next().map(lowercase_char) == Some(letter))
        .then_some(letters)
}

/// The high vowel that harmony calls for after `vowel`.
const fn high_vowel_after(vowel: char) -> char {
    match (is_back_vowel(vowel), is_rounded_vowel(vowel)) {
        (true, false) => 'ı',
        (false, false) => 'i',
        (true, true) => 'u',
        (false, true) => 'ü',
    }
}

/// Whether `word`, in either case, is one of `others`.
fn is_one_of(word: &str, others: &[&str]) -> bool {
    others
        .iter()
        .any(|other| word.chars().map(lowercase_char).eq(other.chars()))
}

/// Whether `word` ends in the possessive of a plural: "Yolları", "İşleri",
/// and not "ileri" or "Galeri", which hold no plural.
fn ends_in_plural_possessive(word: &str) -> bool {
    let (mut stem, back) = if let Some(stem) = before_ending(word, "ları") {
        (stem, true)
    } else if let Some(stem) = before_ending(word, "leri") {
        (stem, false)
    } else {
        return false;
    };
    // After a consonant either may come: "Yolları", "Festivalleri".
    let agrees = stem
        .next()
        .is_some_and(|c| !is_vowel(c) || is_back_vowel(c) == back);
    agrees && stem.next().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uppercase;

    fn assert_possessive(word: &str) {
        assert!(ends_in_possessive(word), "{word}");
        assert!(ends_in_possessive(&uppercase(word)), "{word}");
    }

    #[test]
    fn a_possessive_is_known_by_its_form() {
        for word in [
            // After a vowel, or a stem that ends in "s".
            "Mahkemesi",
            "Bankası",
            "Barosu",
            "Enstitüsü",
            "Meclisi",
            "Kuşadası",
            "Odası",
            "Ordusu",
            "Köprüsü",
            // After a "k" that softened, and a "ğ".
            "Müdürlüğü",
            "Bakanlığı",
            "Derneği",
            "Sokağı",
            "Tebliği",
            "Hâkimliği",
            "Dağı",
            "Nurdağı",
            // Though "buğu" is none.
            "Kabuğu",
            // After a plural.
            "Yolları",
            "İşleri",
            "Yayınları",
            "Festivalleri",
            "Saatleri",
            "Elleri",
            "Osmanoğulları",
            // The surnames and places in "-oğlu".
            "İmamoğlu",
            "Beyoğlu",
            "Oğlu",
            // The nouns in "-yon".
            "Komisyonu",
            "Federasyonu",
        ] {
            assert_possessive(word);
        }
    }

    #[test]
    fn a_possessive_that_its_form_does_not_show_is_not_guessed() {
        // "Kurulu" is one in "Bakanlar Kurulu", and no word before it is
        // asked: it could be a name like "Kutlu".
        for word in [
            "Kurulu",
            "Merkezi",
            "Kanunu",
            "Kurumu",
            "Boğazı",
            "Savaşı",
            "Cumhuriyeti",
            "Cumhurbaşkanı",
            "Cezaevi",
            "Boğaziçi",
            "Zeytinburnu",
            "Teşkilâtı",
            "Evi",
            "Ağı",
        ] {
            assert!(!ends_in_possessive(word), "{word}");
            assert!(!ends_in_possessive(&uppercase(word)), "{word}");
        }
    }

    #[test]
    fn other_words_in_a_high_vowel_are_no_possessives() {
        for word in [
            "Ali",
            "Hakkı",
            "Şükrü",
            "Nuri",
            "Remzi",
            "Kutlu",
            "Demirci",
            "Avcı",
            "Kayseri",
            "Ağrı",
            "Bolu",
            "Muğla",
            "Ahmet",
            "Ayşe",
            "Su",
            "ı",
            "",
            // Provinces and districts that a possessive looks like.
            "Kocaeli",
            "Kırklareli",
            "Tunceli",
            "Yıldızeli",
            "Dikili",
            "Karakeçili",
            "Ereğli",
            "Topkapı",
            "Taşköprü",
            "Derinkuyu",
            "İnönü",
            "Çelebi",
            "Kiğı",
            "Akyazı",
            "Dazkırı",
            // "-sı" that breaks the harmony, or on a stem too short for it.
            "Hulusi",
            "Şinasi",
            "Karasu",
            "Tatlısu",
            "İncesu",
            "Aksu",
            "Isı",
            "Sisi",
            "Asi",
            "Messi",
            "Pepsi",
            // "-sı" and "-ğı" by themselves.
            "Cumartesi",
            "Durusu",
            "Karesi",
            "Kayısı",
            "Pardösü",
            "Pazartesi",
            "Ulusu",
            "Aşağı",
            "Bayağı",
            "Buğu",
            "Bukağı",
            "Buzağı",
            "Divriği",
            "Kaşağı",
            "Kırağı",
            "Kuğu",
            "Yapağı",
            "Doğu",
            "Ortadoğu",
            "Güneydoğu",
            // "-ları" and "-leri" with no plural in them.
            "İleri",
            "Galeri",
            "Valeri",
            // "î" makes adjectives and names.
            "İdrisî",
            "Farisî",
            "Mevlevî",
        ] {
            assert!(!ends_in_possessive(word), "{word}");
            assert!(!ends_in_possessive(&uppercase(word)), "{word}");
        }
    }

    #[test]
    fn the_high_vowel_follows_the_vowel_before_it() {
        for (vowels, high) in [("aıâ", 'ı'), ("eiî", 'i'), ("ouû", 'u'), ("öü", 'ü')] {
            for vowel in vowels.chars() {
                assert_eq!(high_vowel_after(vowel), high, "{vowel}");
            }
        }
    }
}
