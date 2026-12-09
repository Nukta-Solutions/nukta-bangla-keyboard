//! Phonetic-first's memory: for a typed word, the list entry the user picked instead of the plain
//! transliteration, so it is selected next time.
//!
//! A pick belongs to the word typed just before it (only a space between them): পড়ি picked for
//! `pori` after বই comes back after বই, and after কাপড় `pori` is left alone. With no word before
//! (the start of a line, after punctuation) it is a pick of its own, for that place only.
//!
//! It used to be written three times (Swift, Rust, Python); it lives here now, once. The file stays
//! `phonetic-first-picks.json`, a JSON object key → picked word, where the key is the typed word,
//! after the previous word and a space when there was one (`বই pori`). Older files hold typed
//! words alone: they read as picks with no word before.

use std::collections::BTreeMap;
use std::ffi::c_char;
use std::path::Path;
use std::ptr;

use serde_json::Value;

use crate::ffi::{from_c, to_c};
use crate::files::{string_map, JsonFile};

pub const FILE_NAME: &str = "phonetic-first-picks.json";

/// What riti puts around a word (`sonar,`, `(ami)`…), so `sonar` and `sonar,` share a pick:
/// riti's `META` (riti-bridge/riti/src/utility.rs), plus the quotes its smart quoting writes.
pub const PUNCTUATION: &str = "-]~!@#%&*()_=+[{}'\";<>/?|.,।“”‘’";

pub fn trim(text: &str) -> &str {
    text.trim_matches(|c| PUNCTUATION.contains(c))
}

/// The punctuation `trim` takes off the front and the back: `("(", "),")` for `(ami),`.
pub fn affixes(text: &str) -> (&str, &str) {
    let core = trim(text);
    if core.is_empty() {
        return (text, "");
    }
    let start = text.len() - text.trim_start_matches(|c| PUNCTUATION.contains(c)).len();
    (&text[..start], &text[start + core.len()..])
}

pub struct Picks {
    file: JsonFile,
    picks: BTreeMap<String, String>,
}

impl Picks {
    /// A missing or unreadable file is an empty memory.
    pub fn new(directory: &Path) -> Self {
        let mut picks = Picks { file: JsonFile::new(directory, FILE_NAME), picks: BTreeMap::new() };
        picks.reload();
        picks
    }

    /// The remembered pick for `typed` (roman, as typed) after `previous` (the word before it,
    /// None when there was none), trimmed of punctuation.
    pub fn pick(&mut self, typed: &str, previous: Option<&str>) -> Option<String> {
        let key = key(typed, previous)?;
        if self.file.changed() {
            self.reload();
        }
        self.picks.get(&key).cloned()
    }

    pub fn remember(&mut self, picked: &str, typed: &str, previous: Option<&str>) {
        let (Some(key), value) = (key(typed, previous), trim(picked)) else { return };
        if value.is_empty() {
            return;
        }
        self.reload();
        if self.picks.get(&key).map(String::as_str) != Some(value) {
            self.picks.insert(key, value.to_owned());
            self.save();
        }
    }

    pub fn forget(&mut self, typed: &str, previous: Option<&str>) {
        let Some(key) = key(typed, previous) else { return };
        self.reload();
        if self.picks.remove(&key).is_some() {
            self.save();
        }
    }

    fn reload(&mut self) {
        self.picks = string_map(self.file.read().as_ref());
    }

    fn save(&mut self) {
        let value = Value::Object(self.picks.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect());
        self.file.write(&value);
    }
}

/// The file's key for `typed` after `previous`: `বই pori`, or `pori` with no word before.
fn key(typed: &str, previous: Option<&str>) -> Option<String> {
    let typed = trim(typed);
    if typed.is_empty() {
        return None;
    }
    let previous = previous.map(trim).filter(|p| !p.is_empty() && !p.contains(char::is_whitespace));
    Some(match previous {
        Some(previous) => format!("{previous} {typed}"),
        None => typed.to_owned(),
    })
}

// MARK: C functions, for macOS and Linux

/// # Safety
/// `directory` must be a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_picks_new(directory: *const c_char) -> *mut Picks {
    match from_c(directory) {
        Some(directory) => Box::into_raw(Box::new(Picks::new(Path::new(directory)))),
        None => ptr::null_mut(),
    }
}

/// # Safety
/// `picks` must be NULL or from `nukta_picks_new`, and not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn nukta_picks_free(picks: *mut Picks) {
    if !picks.is_null() {
        drop(Box::from_raw(picks));
    }
}

/// The remembered pick for what was typed after `previous` (NULL: no word before), else NULL.
///
/// # Safety
/// `picks` from `nukta_picks_new`; `typed` a NUL-terminated string; `previous` one or NULL.
#[no_mangle]
pub unsafe extern "C" fn nukta_picks_pick(picks: *mut Picks, typed: *const c_char, previous: *const c_char) -> *mut c_char {
    match (picks.as_mut(), from_c(typed)) {
        (Some(picks), Some(typed)) => picks.pick(typed, from_c(previous)).map_or(ptr::null_mut(), to_c),
        _ => ptr::null_mut(),
    }
}

/// # Safety
/// `picks` from `nukta_picks_new`; `picked` and `typed` NUL-terminated strings; `previous` one or
/// NULL.
#[no_mangle]
pub unsafe extern "C" fn nukta_picks_remember(
    picks: *mut Picks, picked: *const c_char, typed: *const c_char, previous: *const c_char,
) {
    if let (Some(picks), Some(picked), Some(typed)) = (picks.as_mut(), from_c(picked), from_c(typed)) {
        picks.remember(picked, typed, from_c(previous));
    }
}

/// # Safety
/// `picks` from `nukta_picks_new`; `typed` a NUL-terminated string; `previous` one or NULL.
#[no_mangle]
pub unsafe extern "C" fn nukta_picks_forget(picks: *mut Picks, typed: *const c_char, previous: *const c_char) {
    if let (Some(picks), Some(typed)) = (picks.as_mut(), from_c(typed)) {
        picks.forget(typed, from_c(previous));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_affixes() {
        assert_eq!(trim("(ami),"), "ami");
        assert_eq!(affixes("(আমি),"), ("(", "),"));
        assert_eq!(affixes("আমি"), ("", ""));
        assert_eq!(affixes(",,"), (",,", ""));
    }

    #[test]
    fn remembered_for_other_processes_and_forgotten() {
        let directory = crate::tests::fresh_directory();
        let mut one = Picks::new(&directory);
        let mut other = Picks::new(&directory);
        one.remember("সোনার,", "sonar,", None);
        assert_eq!(other.pick("sonar", None).as_deref(), Some("সোনার"));
        other.forget("sonar", None);
        assert_eq!(one.pick("sonar", None), None);
    }

    #[test]
    fn a_pick_belongs_to_the_word_before_it() {
        let directory = crate::tests::fresh_directory();
        let mut picks = Picks::new(&directory);
        picks.remember("পড়ি", "pori", Some("বই"));
        assert_eq!(picks.pick("pori", Some("বই")).as_deref(), Some("পড়ি"));
        assert_eq!(picks.pick("pori", Some("কাপড়")), None);
        assert_eq!(picks.pick("pori", None), None);
        picks.remember("পড়ি", "pori", None);
        assert_eq!(picks.pick("pori", None).as_deref(), Some("পড়ি"));
        picks.forget("pori", Some("বই"));
        assert_eq!(picks.pick("pori", Some("বই")), None);
        assert_eq!(picks.pick("pori", None).as_deref(), Some("পড়ি"));
    }

    #[test]
    fn picks_from_an_older_file_have_no_word_before() {
        let directory = crate::tests::fresh_directory();
        JsonFile::new(&directory, FILE_NAME).write(&serde_json::json!({"sonar": "সোনার"}));
        let mut picks = Picks::new(&directory);
        assert_eq!(picks.pick("sonar", None).as_deref(), Some("সোনার"));
        assert_eq!(picks.pick("sonar", Some("আমার")), None);
    }
}
