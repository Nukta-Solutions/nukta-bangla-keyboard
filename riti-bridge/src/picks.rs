//! Phonetic-first's memory: for a typed word, the list entry the user picked instead of the plain
//! transliteration, so it is selected next time.
//!
//! It used to be written three times (Swift, Rust, Python); it lives here now, once. The file and
//! its format stay as they were (`phonetic-first-picks.json`, a JSON object typed word → picked
//! word), so what installed copies have already learned carries over.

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

    /// The remembered pick for `typed` (roman, as typed), trimmed of punctuation.
    pub fn pick(&mut self, typed: &str) -> Option<String> {
        let key = trim(typed);
        if key.is_empty() {
            return None;
        }
        if self.file.changed() {
            self.reload();
        }
        self.picks.get(key).cloned()
    }

    pub fn remember(&mut self, picked: &str, typed: &str) {
        let (key, value) = (trim(typed), trim(picked));
        if key.is_empty() || value.is_empty() {
            return;
        }
        self.reload();
        if self.picks.get(key).map(String::as_str) != Some(value) {
            self.picks.insert(key.to_owned(), value.to_owned());
            self.save();
        }
    }

    pub fn forget(&mut self, typed: &str) {
        self.reload();
        if self.picks.remove(trim(typed)).is_some() {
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

/// The remembered pick for what was typed, else NULL.
///
/// # Safety
/// `picks` from `nukta_picks_new`; `typed` a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_picks_pick(picks: *mut Picks, typed: *const c_char) -> *mut c_char {
    match (picks.as_mut(), from_c(typed)) {
        (Some(picks), Some(typed)) => picks.pick(typed).map_or(ptr::null_mut(), to_c),
        _ => ptr::null_mut(),
    }
}

/// # Safety
/// `picks` from `nukta_picks_new`; `picked` and `typed` NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn nukta_picks_remember(picks: *mut Picks, picked: *const c_char, typed: *const c_char) {
    if let (Some(picks), Some(picked), Some(typed)) = (picks.as_mut(), from_c(picked), from_c(typed)) {
        picks.remember(picked, typed);
    }
}

/// # Safety
/// `picks` from `nukta_picks_new`; `typed` a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_picks_forget(picks: *mut Picks, typed: *const c_char) {
    if let (Some(picks), Some(typed)) = (picks.as_mut(), from_c(typed)) {
        picks.forget(typed);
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
        one.remember("সোনার,", "sonar,");
        assert_eq!(other.pick("sonar").as_deref(), Some("সোনার"));
        other.forget("sonar");
        assert_eq!(one.pick("sonar"), None);
    }
}
