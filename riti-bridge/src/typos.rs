//! Typos (feature 3 in docs/smart-typing-plan.md): when what is typed spells no dictionary word,
//! the dictionary words one slip away: two letters swapped (`bnagla` → বাংলা), one left out
//! (`bangldesh` → বাংলাদেশ), one typed twice or an extra key (`kemmon` → কেমন), or a neighbouring
//! key hit instead (`vangla` → বাংলা).
//!
//! The dictionary search already accepts every reading of a roman letter (ি/ী, শ/ষ/স…), so this
//! only covers slips of the fingers. Nothing is learned and nothing is stored.

use std::collections::HashSet;
use std::ffi::c_char;

use crate::ffi::{from_c, to_c};
use crate::picks::trim;

/// Shorter words have too many neighbours that are words too.
const MIN_LENGTH: usize = 4;
const MAX_LENGTH: usize = 20;
/// At most this many corrections in the list.
pub const MAX_CORRECTIONS: usize = 2;
/// Farther than this from what the typed text transliterates to, a word is a guess, not a fix.
const MAX_DISTANCE: usize = 3;

/// Keys next to each letter on a QWERTY keyboard (the same row and the rows above and below).
fn neighbours(letter: char) -> &'static str {
    match letter.to_ascii_lowercase() {
        'q' => "wa",
        'w' => "qeas",
        'e' => "wrsd",
        'r' => "etdf",
        't' => "ryfg",
        'y' => "tugh",
        'u' => "yihj",
        'i' => "uojk",
        'o' => "ipkl",
        'p' => "ol",
        'a' => "qwsz",
        's' => "awedxz",
        'd' => "serfcx",
        'f' => "drtgvc",
        'g' => "ftyhbv",
        'h' => "gyujnb",
        'j' => "huikmn",
        'k' => "jiolm",
        'l' => "kop",
        'z' => "asx",
        'x' => "zsdc",
        'c' => "xdfv",
        'v' => "cfgb",
        'b' => "vghn",
        'n' => "bhjm",
        'm' => "njk",
        _ => "",
    }
}

/// Letters a left-out key most likely was: the vowels and `h` (kh, sh, bh…) first, then the rest.
const INSERTED: &str = "aoieuhrnmktlsdbgpjcyvwfzxq";

/// What was typed with one slip undone, the likeliest slips first.
fn variants(typed: &[char]) -> Vec<String> {
    let n = typed.len();
    let mut out = Vec::new();
    let text = |chars: &[char]| chars.iter().collect::<String>();
    // Two letters swapped.
    for i in 0..n - 1 {
        if typed[i] != typed[i + 1] {
            let mut v = typed.to_vec();
            v.swap(i, i + 1);
            out.push(text(&v));
        }
    }
    // A letter too many (typed twice, or a stray key).
    for i in 0..n {
        let mut v = typed.to_vec();
        v.remove(i);
        out.push(text(&v));
    }
    // A neighbouring key hit instead.
    for i in 0..n {
        for other in neighbours(typed[i]).chars() {
            let mut v = typed.to_vec();
            v[i] = other;
            out.push(text(&v));
        }
    }
    // A letter left out. Not before the first letter: `angla` is more likely a word of its own.
    for i in 1..=n {
        for letter in INSERTED.chars() {
            let mut v = typed.to_vec();
            v.insert(i, letter);
            out.push(text(&v));
        }
    }
    let mut seen = HashSet::new();
    out.retain(|v| seen.insert(v.clone()));
    out
}

/// The dictionary word for a roman spelling: the one spelt exactly as it transliterates, if it is
/// one, else the closest to that (the dictionary's own order changes from run to run).
fn best_word(roman: &str, words: Vec<String>) -> Option<String> {
    let literal = okkhor::parser::Parser::new_phonetic().convert(roman);
    if words.contains(&literal) {
        return Some(literal);
    }
    let literal: Vec<char> = literal.chars().collect();
    words.into_iter().min_by_key(|w| (distance(&literal, &w.chars().collect::<Vec<_>>()), w.clone()))
}

/// Edit distance between two strings of characters (insert, delete, replace, swap).
fn distance(a: &[char], b: &[char]) -> usize {
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

/// Dictionary words one slip away from `typed` (roman, as typed; punctuation around it is
/// ignored), the likeliest first; none when it spells a dictionary word already.
pub fn corrections(typed: &str) -> Vec<String> {
    let core = trim(typed);
    let chars: Vec<char> = core.chars().collect();
    if chars.len() < MIN_LENGTH || chars.len() > MAX_LENGTH || !chars.iter().all(char::is_ascii_alphabetic) {
        return Vec::new();
    }
    let dictionary = crate::dictionary();
    if !dictionary.suggest(core).is_empty() {
        return Vec::new();
    }
    // Still being typed: one more letter makes a word (`bangl` → bangla).
    if "aoieu".chars().any(|letter| !dictionary.suggest(&format!("{core}{letter}")).is_empty()) {
        return Vec::new();
    }
    // Ranked by how close each word is to what the typed text transliterates to, then by how
    // likely its slip is.
    let typed_bangla: Vec<char> = okkhor::parser::Parser::new_phonetic().convert(core).chars().collect();
    let mut found: Vec<(usize, usize, String)> = Vec::new();
    for (order, variant) in variants(&chars).into_iter().enumerate() {
        let Some(word) = best_word(&variant, dictionary.suggest(&variant)) else { continue };
        if found.iter().any(|(_, _, w)| *w == word) {
            continue;
        }
        let distance = distance(&typed_bangla, &word.chars().collect::<Vec<_>>());
        if distance <= MAX_DISTANCE {
            found.push((distance, order, word));
        }
    }
    found.sort();
    found.into_iter().take(MAX_CORRECTIONS).map(|(_, _, word)| word).collect()
}

/// `corrections` as a JSON array of strings, or NULL. Free it with `nukta_string_free`.
///
/// # Safety
/// `typed` must be NULL or a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_typo_corrections(typed: *const c_char) -> *mut c_char {
    let Some(typed) = from_c(typed) else { return std::ptr::null_mut() };
    to_c(serde_json::to_string(&corrections(typed)).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::{CStr, CString};

    fn first(typed: &str) -> Option<String> {
        corrections(typed).into_iter().next()
    }

    #[test]
    fn slips_of_the_fingers_are_fixed() {
        // Swapped, left out, typed twice, a neighbouring key.
        assert_eq!(first("bnagla").as_deref(), Some("বাংলা"));
        assert_eq!(first("bangldesh").as_deref(), Some("বাংলাদেশ"));
        assert_eq!(first("bhaloabsa").as_deref(), Some("ভালবাসা"));
        assert_eq!(first("vangla").as_deref(), Some("বাংলা"));
        assert_eq!(first("dhonnobd").as_deref(), Some("ধন্যবাদ"));
        assert_eq!(first("(bnagla),").as_deref(), Some("বাংলা"));
        assert!(corrections("jonmodni").contains(&"জন্মদিন".to_owned()));
        assert!(corrections("sokla").len() <= MAX_CORRECTIONS);
    }

    #[test]
    fn words_and_words_in_progress_are_left_alone() {
        for typed in ["bangla", "ami", "porikkha", "bangl", "kaj", "tomr", "", "ক্ষ", "bang1a"] {
            assert_eq!(corrections(typed), Vec::<String>::new(), "{typed}");
        }
    }

    #[test]
    fn c_function() {
        let typed = CString::new("bnagla").unwrap();
        unsafe {
            let json = nukta_typo_corrections(typed.as_ptr());
            let list: Vec<String> = serde_json::from_str(CStr::from_ptr(json).to_str().unwrap()).unwrap();
            assert_eq!(list.first().map(String::as_str), Some("বাংলা"));
            crate::shortcuts::nukta_string_free(json);
            assert!(nukta_typo_corrections(std::ptr::null()).is_null());
        }
    }
}
