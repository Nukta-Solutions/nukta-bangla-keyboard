//! What the keyboard learns as the user types (docs/smart-typing-plan.md, features 2 and 6).
//!
//! - **New words.** A word the dictionary doesn't have (a name, slang), typed as it transliterates,
//!   is counted; from the second time it is offered as a completion of what is typed (`raf` →
//!   রাফসান). Only in phonetic-first, where the plain transliteration is known.
//! - **Word pairs.** Which word follows which, counted, for ranking by the previous word and for
//!   next-word suggestions later (features 1 and 4).
//! - **Control.** How much has been learned; forgetting one word or everything; exporting it all
//!   (with the pick memory, riti's own picks and the shortcuts) to one file and importing it,
//!   merged with what is there. The file is the same on every platform, the mobile keyboard
//!   included. Nothing leaves the device unless the user moves that file.
//!
//! Stored in `learned.json` in the data directory, beside the pick memory.

use std::collections::BTreeMap;
use std::ffi::c_char;
use std::path::Path;
use std::ptr;

use serde_json::{json, Value};

use crate::ffi::{from_c, to_c};
use crate::files::{string_map, JsonFile};
use crate::picks::{self, trim};
use crate::shortcuts::{self, Shortcuts};

pub const FILE_NAME: &str = "learned.json";
/// riti's own picks (smart mode): a flat JSON object it reads at start and rewrites as it learns.
pub const RITI_PICKS: &str = "phonetic-candidate-selection.json";
/// An export file's `format`.
pub const FORMAT: &str = "nukta-bangla-learned";

/// A new word is offered once it has been typed this many times.
pub const LEARNED_AT: u32 = 2;
/// Completions offered for what is typed, at most.
const COMPLETIONS: usize = 3;
/// Limits that keep the file small: the least used go first.
const MAX_WORDS: usize = 5_000;
const MAX_PAIRS: usize = 20_000;
/// Longest word, roman spelling or pick kept, in characters.
const MAX_LENGTH: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub word: String,
    /// How it was typed.
    pub roman: String,
    pub count: u32,
}

impl Word {
    pub fn learned(&self) -> bool {
        self.count >= LEARNED_AT
    }
}

/// New words: word → (how it was typed, how many times).
type Words = BTreeMap<String, (String, u32)>;
/// Word pairs: word → the words that followed it → how many times.
type Pairs = BTreeMap<String, BTreeMap<String, u32>>;

pub struct Learning {
    file: JsonFile,
    words: Words,
    pairs: Pairs,
}

impl Learning {
    pub fn new(directory: &Path) -> Self {
        let mut learning = Learning { file: JsonFile::new(directory, FILE_NAME), words: BTreeMap::new(), pairs: BTreeMap::new() };
        learning.reload();
        learning
    }

    /// A word was committed. `typed`: the roman text; `literal`: it is the plain transliteration
    /// of it (not a dictionary word picked from the list); `previous`: the word committed just
    /// before it in the same run of text, if any.
    pub fn committed(&mut self, typed: &str, word: &str, literal: bool, previous: Option<&str>) {
        let (typed, word) = (trim(typed).to_ascii_lowercase(), trim(word));
        if !is_bangla(word) || word.chars().count() > MAX_LENGTH {
            return;
        }
        self.reload();
        let mut changed = false;
        if let Some((_, count)) = self.words.get_mut(word) {
            *count = count.saturating_add(1);
            changed = true;
        } else if literal && is_roman(&typed) && !in_dictionary(&typed, word) {
            self.words.insert(word.to_owned(), (typed, 1));
            changed = true;
        }
        if let Some(previous) = previous.map(trim).filter(|p| is_bangla(p) && p.chars().count() <= MAX_LENGTH) {
            let count = self.pairs.entry(previous.to_owned()).or_default().entry(word.to_owned()).or_insert(0);
            *count = count.saturating_add(1);
            changed = true;
        }
        if changed {
            self.prune();
            self.save();
        }
    }

    /// Learned words that what is typed (two letters or more) begins: the most used first.
    pub fn completions(&mut self, typed: &str) -> Vec<String> {
        let typed = trim(typed).to_ascii_lowercase();
        if typed.len() < 2 || !is_roman(&typed) {
            return Vec::new();
        }
        self.reload_if_changed();
        let mut found: Vec<_> = self
            .words
            .iter()
            .filter(|(_, (roman, count))| *count >= LEARNED_AT && roman.starts_with(&typed))
            .collect();
        found.sort_by(|a, b| b.1 .1.cmp(&a.1 .1).then(a.0.cmp(b.0)));
        found.into_iter().take(COMPLETIONS).map(|(word, _)| word.clone()).collect()
    }

    /// The word has been learned (it is offered as a completion).
    pub fn is_learned(&mut self, word: &str) -> bool {
        self.reload_if_changed();
        self.words.get(trim(word)).is_some_and(|(_, count)| *count >= LEARNED_AT)
    }

    /// Forgets a new word and the pairs it is in. True if it was there.
    pub fn forget(&mut self, word: &str) -> bool {
        let word = trim(word);
        self.reload();
        let mut found = self.words.remove(word).is_some();
        found |= self.pairs.remove(word).is_some();
        for followers in self.pairs.values_mut() {
            found |= followers.remove(word).is_some();
        }
        self.pairs.retain(|_, followers| !followers.is_empty());
        if found {
            self.save();
        }
        found
    }

    /// Every new word, learned or still being counted: the most used first.
    pub fn words(&mut self) -> Vec<Word> {
        self.reload_if_changed();
        let mut words: Vec<_> = self
            .words
            .iter()
            .map(|(word, (roman, count))| Word { word: word.clone(), roman: roman.clone(), count: *count })
            .collect();
        words.sort_by(|a, b| b.count.cmp(&a.count).then(a.word.cmp(&b.word)));
        words
    }

    pub fn pair_count(&mut self) -> usize {
        self.reload_if_changed();
        self.pairs.values().map(BTreeMap::len).sum()
    }

    fn reload_if_changed(&mut self) {
        if self.file.changed() {
            self.reload();
        }
    }

    fn reload(&mut self) {
        let value = self.file.read();
        let (words, pairs) = parse(value.as_ref());
        self.words = words;
        self.pairs = pairs;
    }

    fn save(&mut self) {
        let value = json!({"version": 1, "words": words_json(&self.words), "pairs": pairs_json(&self.pairs)});
        self.file.write(&value);
    }

    /// Over the limits, the least used words and pairs go.
    fn prune(&mut self) {
        if self.words.len() > MAX_WORDS {
            let mut counts: Vec<u32> = self.words.values().map(|(_, c)| *c).collect();
            counts.sort_unstable();
            let floor = counts[self.words.len() - MAX_WORDS];
            self.words.retain(|_, (_, count)| *count > floor);
        }
        let total: usize = self.pairs.values().map(BTreeMap::len).sum();
        if total > MAX_PAIRS {
            let mut counts: Vec<u32> = self.pairs.values().flat_map(|f| f.values().copied()).collect();
            counts.sort_unstable();
            let floor = counts[total - MAX_PAIRS];
            for followers in self.pairs.values_mut() {
                followers.retain(|_, count| *count > floor);
            }
            self.pairs.retain(|_, followers| !followers.is_empty());
        }
    }
}

fn is_bangla(text: &str) -> bool {
    !text.is_empty() && text.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c))
}

fn is_roman(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_LENGTH && text.chars().all(|c| c.is_ascii_alphabetic())
}

/// য়, ড়, ঢ় are written two ways (one character, or the letter and ়): compared as one.
fn canonical(text: &str) -> String {
    text.replace('\u{09DF}', "\u{09AF}\u{09BC}").replace('\u{09DC}', "\u{09A1}\u{09BC}").replace('\u{09DD}', "\u{09A2}\u{09BC}")
}

/// `word` is one of the dictionary's words for what was typed.
fn in_dictionary(typed: &str, word: &str) -> bool {
    let word = canonical(word);
    crate::dictionary().suggest(typed).iter().any(|w| canonical(w) == word)
}

fn count(value: &Value) -> Option<u32> {
    value.as_u64().filter(|&c| c > 0 && c < 1_000_000_000).map(|c| c as u32)
}

/// Words and pairs from the file or an export; anything malformed is left out.
fn parse(value: Option<&Value>) -> (Words, Pairs) {
    let mut words = BTreeMap::new();
    if let Some(Value::Object(map)) = value.and_then(|v| v.get("words")) {
        for (word, entry) in map {
            let roman = entry.get("roman").and_then(Value::as_str).map(str::to_ascii_lowercase);
            if let (Some(roman), Some(count)) = (roman, entry.get("count").and_then(count)) {
                if is_bangla(word) && word.chars().count() <= MAX_LENGTH && is_roman(&roman) {
                    words.insert(word.clone(), (roman, count));
                }
            }
        }
    }
    let mut pairs = Pairs::new();
    if let Some(Value::Object(map)) = value.and_then(|v| v.get("pairs")) {
        for (first, followers) in map {
            let Value::Object(followers) = followers else { continue };
            for (second, n) in followers {
                if let Some(n) = count(n) {
                    if is_bangla(first) && is_bangla(second) && first.chars().count() <= MAX_LENGTH && second.chars().count() <= MAX_LENGTH {
                        pairs.entry(first.clone()).or_default().insert(second.clone(), n);
                    }
                }
            }
        }
    }
    (words, pairs)
}

fn words_json(words: &Words) -> Value {
    Value::Object(words.iter().map(|(w, (roman, count))| (w.clone(), json!({"roman": roman, "count": count}))).collect())
}

fn pairs_json(pairs: &Pairs) -> Value {
    Value::Object(
        pairs
            .iter()
            .map(|(first, followers)| {
                (first.clone(), Value::Object(followers.iter().map(|(s, n)| (s.clone(), json!(n))).collect()))
            })
            .collect(),
    )
}

fn strings_json(map: &BTreeMap<String, String>) -> Value {
    Value::Object(map.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect())
}

/// A flat string file (the pick memory, riti's picks) as a map.
fn read_strings(directory: &Path, name: &str) -> BTreeMap<String, String> {
    string_map(JsonFile::new(directory, name).read().as_ref())
}

// MARK: Control: how much, forget everything, export, import

/// How much has been learned, for the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// New words offered as suggestions.
    pub learned: usize,
    /// New words seen once, not offered yet.
    pub learning: usize,
    pub pairs: usize,
    /// Picks remembered: phonetic-first's and riti's own.
    pub picks: usize,
    pub shortcuts: usize,
}

pub fn summary(directory: &Path) -> Summary {
    let mut learning = Learning::new(directory);
    let words = learning.words();
    let learned = words.iter().filter(|w| w.learned()).count();
    Summary {
        learned,
        learning: words.len() - learned,
        pairs: learning.pair_count(),
        picks: read_strings(directory, picks::FILE_NAME).len() + read_strings(directory, RITI_PICKS).len(),
        shortcuts: Shortcuts::new(directory).all().len(),
    }
}

/// Forgets everything learned: new words, pairs, and both kinds of picks. The shortcuts stay: the
/// user made them, and they are removed one by one. The files are emptied rather than deleted, so
/// every process sees the change and drops what it holds (Windows rebuilds riti when its file of
/// picks changes).
pub fn clear(directory: &Path) -> bool {
    let empty = json!({});
    JsonFile::new(directory, FILE_NAME).write(&json!({"version": 1, "words": {}, "pairs": {}}))
        & JsonFile::new(directory, picks::FILE_NAME).write(&empty)
        & JsonFile::new(directory, RITI_PICKS).write(&empty)
}

/// Forgets the word pairs only, the new words stay: for turning pair counting off.
pub fn clear_pairs(directory: &Path) -> bool {
    let mut learning = Learning::new(directory);
    learning.reload();
    if learning.pairs.is_empty() {
        return true;
    }
    learning.pairs.clear();
    learning.save();
    learning.pairs.is_empty()
}

/// Everything learned and the shortcuts, as one file for the user to keep or move.
pub fn export(directory: &Path) -> String {
    let mut learning = Learning::new(directory);
    learning.reload();
    let value = json!({
        "format": FORMAT,
        "version": 1,
        "words": words_json(&learning.words),
        "pairs": pairs_json(&learning.pairs),
        "picks": strings_json(&read_strings(directory, picks::FILE_NAME)),
        "selections": strings_json(&read_strings(directory, RITI_PICKS)),
        "shortcuts": strings_json(&Shortcuts::new(directory).all()),
    });
    serde_json::to_string_pretty(&value).unwrap_or_default()
}

/// What an import brought in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub words: usize,
    pub pairs: usize,
    pub picks: usize,
    pub shortcuts: usize,
    /// Shortcuts whose code is here already with another text: (code, here, in the file). The
    /// user picks which to keep; the one here stays until then.
    pub conflicts: Vec<(String, String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// Not JSON, or not an export of this keyboard.
    NotOurs,
}

/// Merges an export into what is here: counts add up, picks and shortcuts already here stay.
pub fn import(directory: &Path, text: &str) -> Result<ImportReport, ImportError> {
    let value: Value = serde_json::from_str(text).map_err(|_| ImportError::NotOurs)?;
    if value.get("format").and_then(Value::as_str) != Some(FORMAT) || value.get("version").and_then(Value::as_u64) != Some(1) {
        return Err(ImportError::NotOurs);
    }
    let mut report = ImportReport::default();

    let (words, pairs) = parse(Some(&value));
    let mut learning = Learning::new(directory);
    learning.reload();
    for (word, (roman, count)) in words {
        let entry = learning.words.entry(word).or_insert((roman, 0));
        entry.1 = entry.1.saturating_add(count);
        report.words += 1;
    }
    for (first, followers) in pairs {
        for (second, count) in followers {
            let entry = learning.pairs.entry(first.clone()).or_default().entry(second).or_insert(0);
            *entry = entry.saturating_add(count);
            report.pairs += 1;
        }
    }
    learning.prune();
    learning.save();

    for (key, name) in [("picks", picks::FILE_NAME), ("selections", RITI_PICKS)] {
        let incoming = string_map(value.get(key));
        let mut file = JsonFile::new(directory, name);
        let mut here = string_map(file.read().as_ref());
        let before = here.len();
        for (typed, word) in incoming {
            if typed.chars().count() <= MAX_LENGTH && word.chars().count() <= MAX_LENGTH * 2 {
                here.entry(typed).or_insert(word);
            }
        }
        report.picks += here.len() - before;
        if here.len() != before {
            file.write(&strings_json(&here));
        }
    }

    let mut store = Shortcuts::new(directory);
    let existing = store.all();
    for (code, text) in string_map(value.get("shortcuts")) {
        let (Some(code), Ok(text)) = (shortcuts::normalize_code(&code), shortcuts::normalize_text(&text)) else { continue };
        match existing.get(&code) {
            None => {
                if store.set(&code, &text).is_ok() {
                    report.shortcuts += 1;
                }
            }
            Some(here) if *here != text => report.conflicts.push((code, here.clone(), text)),
            Some(_) => {}
        }
    }
    Ok(report)
}

// MARK: C functions, for macOS and Linux

/// # Safety
/// `directory` must be a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_learning_new(directory: *const c_char) -> *mut Learning {
    match from_c(directory) {
        Some(directory) => Box::into_raw(Box::new(Learning::new(Path::new(directory)))),
        None => ptr::null_mut(),
    }
}

/// # Safety
/// `learning` must be NULL or from `nukta_learning_new`, and not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn nukta_learning_free(learning: *mut Learning) {
    if !learning.is_null() {
        drop(Box::from_raw(learning));
    }
}

/// A word was committed; `previous` may be NULL.
///
/// # Safety
/// `learning` from `nukta_learning_new`; the strings NUL-terminated (`previous` may be NULL).
#[no_mangle]
pub unsafe extern "C" fn nukta_learning_committed(
    learning: *mut Learning, typed: *const c_char, word: *const c_char, literal: bool, previous: *const c_char,
) {
    if let (Some(learning), Some(typed), Some(word)) = (learning.as_mut(), from_c(typed), from_c(word)) {
        learning.committed(typed, word, literal, from_c(previous));
    }
}

/// Learned words that what is typed begins, as a JSON array of strings.
///
/// # Safety
/// `learning` from `nukta_learning_new`; `typed` a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_learning_completions(learning: *mut Learning, typed: *const c_char) -> *mut c_char {
    match (learning.as_mut(), from_c(typed)) {
        (Some(learning), Some(typed)) => to_c(json!(learning.completions(typed)).to_string()),
        _ => ptr::null_mut(),
    }
}

/// # Safety
/// `learning` from `nukta_learning_new`; `word` a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_learning_is_learned(learning: *mut Learning, word: *const c_char) -> bool {
    match (learning.as_mut(), from_c(word)) {
        (Some(learning), Some(word)) => learning.is_learned(word),
        _ => false,
    }
}

/// True if the word was there.
///
/// # Safety
/// `learning` from `nukta_learning_new`; `word` a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_learning_forget(learning: *mut Learning, word: *const c_char) -> bool {
    match (learning.as_mut(), from_c(word)) {
        (Some(learning), Some(word)) => learning.forget(word),
        _ => false,
    }
}

/// Every new word as a JSON array of `{"word", "roman", "count", "learned"}`, the most used first.
///
/// # Safety
/// `learning` from `nukta_learning_new`.
#[no_mangle]
pub unsafe extern "C" fn nukta_learning_words(learning: *mut Learning) -> *mut c_char {
    match learning.as_mut() {
        Some(learning) => {
            let words: Vec<Value> = learning
                .words()
                .into_iter()
                .map(|w| json!({"word": w.word, "roman": w.roman, "count": w.count, "learned": w.count >= LEARNED_AT}))
                .collect();
            to_c(Value::Array(words).to_string())
        }
        None => ptr::null_mut(),
    }
}

/// How much has been learned, as JSON: `{"learned", "learning", "pairs", "picks", "shortcuts"}`.
///
/// # Safety
/// `directory` must be a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_data_summary(directory: *const c_char) -> *mut c_char {
    let Some(directory) = from_c(directory) else { return ptr::null_mut() };
    let s = summary(Path::new(directory));
    to_c(json!({"learned": s.learned, "learning": s.learning, "pairs": s.pairs, "picks": s.picks, "shortcuts": s.shortcuts}).to_string())
}

/// Forgets everything learned (not the shortcuts). True if every file was written.
///
/// # Safety
/// `directory` must be a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_data_clear(directory: *const c_char) -> bool {
    from_c(directory).is_some_and(|d| clear(Path::new(d)))
}

/// Forgets the word pairs only (pair counting turned off). True if they went.
///
/// # Safety
/// `directory` must be a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_data_clear_pairs(directory: *const c_char) -> bool {
    from_c(directory).is_some_and(|d| clear_pairs(Path::new(d)))
}

/// Everything learned and the shortcuts, as the text of one export file.
///
/// # Safety
/// `directory` must be a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn nukta_data_export(directory: *const c_char) -> *mut c_char {
    from_c(directory).map_or(ptr::null_mut(), |d| to_c(export(Path::new(d))))
}

/// Merges an export file's text. NULL if it isn't one; else JSON:
/// `{"words", "pairs", "picks", "shortcuts", "conflicts": [{"code", "here", "file"}]}`.
///
/// # Safety
/// `directory` and `text` must be NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn nukta_data_import(directory: *const c_char, text: *const c_char) -> *mut c_char {
    let (Some(directory), Some(text)) = (from_c(directory), from_c(text)) else { return ptr::null_mut() };
    match import(Path::new(directory), text) {
        Ok(r) => {
            let conflicts: Vec<Value> =
                r.conflicts.iter().map(|(code, here, file)| json!({"code": code, "here": here, "file": file})).collect();
            to_c(json!({"words": r.words, "pairs": r.pairs, "picks": r.picks, "shortcuts": r.shortcuts, "conflicts": conflicts}).to_string())
        }
        Err(_) => ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::fresh_directory;

    #[test]
    fn a_new_word_is_learned_the_second_time() {
        let directory = fresh_directory();
        let mut learning = Learning::new(&directory);
        learning.committed("rafsan", "রাফসান", true, None);
        assert!(learning.completions("raf").is_empty());
        assert!(!learning.is_learned("রাফসান"));
        learning.committed("rafsan,", "রাফসান,", true, None);
        assert_eq!(learning.completions("raf"), ["রাফসান"]);
        assert_eq!(learning.completions("RAF"), ["রাফসান"]);
        assert!(learning.completions("r").is_empty());
        assert!(learning.completions("rafi").is_empty());
        assert!(learning.is_learned("রাফসান"));
        // Another process sees it.
        assert_eq!(Learning::new(&directory).completions("rafs"), ["রাফসান"]);
    }

    #[test]
    fn dictionary_words_and_picks_from_the_list_are_not_new_words() {
        let directory = fresh_directory();
        let mut learning = Learning::new(&directory);
        for _ in 0..3 {
            learning.committed("ami", "আমি", true, None);
            learning.committed("sonar", "সোনার", false, None);
            learning.committed("hello", "hello", true, None);
        }
        assert!(learning.words().is_empty());
    }

    #[test]
    fn pairs_are_counted_and_forgetting_a_word_takes_its_pairs() {
        let directory = fresh_directory();
        let mut learning = Learning::new(&directory);
        learning.committed("rafsan", "রাফসান", true, Some("আমি"));
        learning.committed("rafsan", "রাফসান", true, Some("আমি"));
        learning.committed("bhai", "ভাই", true, Some("রাফসান"));
        assert_eq!(learning.pair_count(), 2);
        assert!(learning.forget("রাফসান"));
        assert_eq!(learning.pair_count(), 0);
        assert!(learning.completions("raf").is_empty());
        assert!(!learning.forget("রাফসান"));
    }

    #[test]
    fn turning_pair_counting_off_forgets_the_pairs_only() {
        let directory = fresh_directory();
        let mut learning = Learning::new(&directory);
        learning.committed("rafsan", "রাফসান", true, Some("আমি"));
        learning.committed("rafsan", "রাফসান", true, Some("আমি"));
        assert_eq!(learning.pair_count(), 1);
        assert!(clear_pairs(&directory));
        assert_eq!(learning.pair_count(), 0, "a process holding the old pairs sees them go");
        assert!(learning.is_learned("রাফসান"));
        assert!(clear_pairs(&directory));
    }

    #[test]
    fn summary_clear_export_and_import() {
        let directory = fresh_directory();
        let mut learning = Learning::new(&directory);
        learning.committed("rafsan", "রাফসান", true, Some("আমি"));
        learning.committed("rafsan", "রাফসান", true, None);
        learning.committed("tumpa", "টুম্পা", true, None);
        crate::picks::Picks::new(&directory).remember("সোনার", "sonar");
        let mut store = Shortcuts::new(&directory);
        store.set("asw", "আসসালামু আলাইকুম").unwrap();
        assert_eq!(summary(&directory), Summary { learned: 1, learning: 1, pairs: 1, picks: 1, shortcuts: 1 });

        let exported = export(&directory);
        assert!(clear(&directory));
        // The shortcuts stay.
        assert_eq!(summary(&directory), Summary { shortcuts: 1, ..Summary::default() });
        assert!(learning.completions("raf").is_empty(), "a process holding the old words sees them go");

        // Imported twice on another machine with its own `asw`: counts add up, the shortcut asks.
        let other = fresh_directory();
        Shortcuts::new(&other).set("asw", "সালাম").unwrap();
        let report = import(&other, &exported).unwrap();
        assert_eq!((report.words, report.pairs, report.picks, report.shortcuts), (2, 1, 1, 0));
        assert_eq!(report.conflicts, [("asw".to_owned(), "সালাম".to_owned(), "আসসালামু আলাইকুম".to_owned())]);
        import(&other, &exported).unwrap();
        let words = Learning::new(&other).words();
        assert_eq!(words[0], Word { word: "রাফসান".into(), roman: "rafsan".into(), count: 4 });
        assert_eq!(crate::picks::Picks::new(&other).pick("sonar").as_deref(), Some("সোনার"));

        assert_eq!(import(&other, "{}"), Err(ImportError::NotOurs));
        assert_eq!(import(&other, "not json"), Err(ImportError::NotOurs));
    }

    #[test]
    fn a_hand_edited_file_is_read_as_far_as_it_makes_sense() {
        let directory = fresh_directory();
        std::fs::write(
            directory.join(FILE_NAME),
            r#"{"words": {"রাফসান": {"roman": "rafsan", "count": 3}, "x": {"roman": "x", "count": 9},
                          "টুম্পা": {"roman": "tu mpa", "count": 2}, "রিমি": {"count": 2}}, "pairs": 5}"#,
        )
        .unwrap();
        let mut learning = Learning::new(&directory);
        assert_eq!(learning.words().len(), 1);
        assert_eq!(learning.pair_count(), 0);
    }

    #[test]
    fn c_functions() {
        use std::ffi::{CStr, CString};
        let directory = fresh_directory();
        let dir = CString::new(directory.to_string_lossy().into_owned()).unwrap();
        let (typed, word, previous) = (CString::new("rafsan").unwrap(), CString::new("রাফসান").unwrap(), CString::new("আমি").unwrap());
        unsafe {
            let learning = nukta_learning_new(dir.as_ptr());
            nukta_learning_committed(learning, typed.as_ptr(), word.as_ptr(), true, previous.as_ptr());
            nukta_learning_committed(learning, typed.as_ptr(), word.as_ptr(), true, ptr::null());
            let found = nukta_learning_completions(learning, typed.as_ptr());
            assert_eq!(CStr::from_ptr(found).to_str().unwrap(), r#"["রাফসান"]"#);
            crate::shortcuts::nukta_string_free(found);
            assert!(nukta_learning_is_learned(learning, word.as_ptr()));
            let summary = nukta_data_summary(dir.as_ptr());
            assert_eq!(CStr::from_ptr(summary).to_str().unwrap(), r#"{"learned":1,"learning":0,"pairs":1,"picks":0,"shortcuts":0}"#);
            crate::shortcuts::nukta_string_free(summary);
            let exported = nukta_data_export(dir.as_ptr());
            let report = nukta_data_import(dir.as_ptr(), exported);
            assert!(CStr::from_ptr(report).to_str().unwrap().starts_with(r#"{"conflicts":[]"#));
            crate::shortcuts::nukta_string_free(report);
            crate::shortcuts::nukta_string_free(exported);
            assert!(nukta_learning_forget(learning, word.as_ptr()));
            assert!(nukta_data_clear(dir.as_ptr()));
            nukta_learning_free(learning);
        }
    }
}
