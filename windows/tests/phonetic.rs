//! The phonetic composer against the same cases as Tests/NuktaPhoneticTests/PhoneticComposerTests.swift
//! and linux/tests/test_phonetic.py. A case added there belongs here too.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use nukta_bangla::phonetic::{contains_emoji, Key, Output, PhoneticComposer, PhoneticOptions, TypingMode};

fn fresh_directory() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("nukta-windows-tests-{}-{n}", std::process::id()))
}

/// Plays keys into a composer the way the text service does, keeping the app's text: committed
/// text, plus the composition still being typed.
struct Rig {
    composer: PhoneticComposer,
    doc: String,
    marked: String,
}

impl Rig {
    fn new() -> Self {
        Self::with(|_| {})
    }

    fn with(configure: impl FnOnce(&mut PhoneticOptions)) -> Self {
        Self::in_directory(configure, fresh_directory())
    }

    fn in_directory(configure: impl FnOnce(&mut PhoneticOptions), directory: PathBuf) -> Self {
        let mut options = PhoneticOptions::default();
        configure(&mut options);
        Rig { composer: PhoneticComposer::new(options, &directory), doc: String::new(), marked: String::new() }
    }

    fn apply(&mut self, out: Output, app_text: &str) {
        self.doc += &out.insert;
        self.marked = out.marked;
        if !out.handled {
            self.doc += app_text;
        }
    }

    /// Letters, digits and punctuation; `␣` space, `⏎` Enter, `⎋` Escape, `⌫` backspace,
    /// `↓`/`↑` move the selection, `⌦` Shift+Delete (forget a learned word).
    fn type_keys(&mut self, keys: &str) -> &mut Self {
        for ch in keys.chars() {
            match ch {
                '␣' => { let out = self.composer.handle(Key::Space); self.apply(out, " ") }
                '⏎' => { let out = self.composer.handle(Key::Enter); self.apply(out, "\n") }
                '⎋' => { let out = self.composer.handle(Key::Escape); self.apply(out, "") }
                '⌫' => {
                    let out = self.composer.handle(Key::Backspace { whole_word: false });
                    if out.handled { self.apply(out, "") } else { self.doc.pop(); }
                }
                '↓' => { let out = self.composer.handle(Key::Down); self.apply(out, "") }
                '↑' => { let out = self.composer.handle(Key::Up); self.apply(out, "") }
                '⌦' => { let out = self.composer.handle(Key::ForgetWord); self.apply(out, "") }
                _ => {
                    let out = self.composer.handle(Key::Character(ch, ch.is_uppercase()));
                    self.apply(out, &ch.to_string());
                }
            }
        }
        self
    }

    /// Everything on screen once the word in progress is committed.
    fn finished(&mut self) -> String {
        let out = self.composer.commit();
        self.apply(out, "");
        self.doc.clone()
    }

    fn candidates(&self) -> &[String] {
        self.composer.candidates()
    }

    fn index_of(&self, word: &str) -> usize {
        self.candidates().iter().position(|c| c == word).unwrap_or_else(|| panic!("{word} not in {:?}", self.candidates()))
    }
}

#[test]
fn phonetic_first_commits_the_transliteration() {
    assert_eq!(Rig::new().type_keys("ami␣banglay␣likhchi").finished(), "আমি বাংলা\u{09DF} লিখছি");
    // Without dictionary help, `sonar` is সনার, exactly as typed.
    assert_eq!(Rig::new().type_keys("sonar␣").doc, "সনার ");
}

#[test]
fn marked_text_follows_the_word() {
    let mut rig = Rig::new();
    rig.type_keys("kh");
    assert_eq!(rig.marked, "খ");
    assert_eq!(rig.doc, "");
    rig.type_keys("i");
    assert_eq!(rig.marked, "খি");
    assert_eq!(rig.candidates()[0], "খি");
    assert_eq!(rig.composer.auxiliary(), "khi");
}

#[test]
fn list_offers_dictionary_words() {
    let mut rig = Rig::new();
    rig.type_keys("sonar");
    assert_eq!(rig.candidates()[0], "সনার");
    assert!(rig.candidates().iter().any(|c| c == "সোনার"), "{:?}", rig.candidates());
    assert_eq!(rig.composer.selected_index(), 0);
}

#[test]
fn number_key_picks_a_candidate() {
    let mut rig = Rig::new();
    rig.type_keys("sonar");
    let index = rig.index_of("সোনার");
    rig.type_keys(&(index + 1).to_string());
    assert_eq!(rig.doc, "সোনার");
    assert!(!rig.composer.is_composing());
}

#[test]
fn arrows_move_the_selection_and_enter_commits_without_newline() {
    let mut rig = Rig::new();
    rig.type_keys("sonar↓");
    assert_eq!(rig.composer.selected_index(), 1);
    let second = rig.candidates()[1].clone();
    assert_eq!(rig.marked, second);
    rig.type_keys("↑↓⏎");
    assert_eq!(rig.doc, second);
}

#[test]
fn phonetic_first_remembers_a_pick() {
    let directory = fresh_directory();
    let mut rig = Rig::in_directory(|_| {}, directory.clone());
    rig.type_keys("sonar");
    let index = rig.index_of("সোনার");
    rig.type_keys(&(index + 1).to_string());
    // Picked with no word before it: it comes back where there is none. (Enter commits a word
    // without a newline; with nothing being typed it types one.)
    rig.type_keys("⏎sonar⏎");
    assert_eq!(rig.doc, "সোনার\nসোনার");

    // Another app (another process, here another composer on the same directory) sees the pick.
    assert_eq!(Rig::in_directory(|_| {}, directory).type_keys("sonar␣").doc, "সোনার ");

    // After another word, it was never picked: no preference.
    rig.type_keys("⏎ami␣sonar⏎");
    assert!(rig.doc.ends_with(" সনার"), "{}", rig.doc);

    // Picking the plain transliteration again forgets it.
    rig.type_keys("⏎sonar1⏎sonar⏎");
    assert!(rig.doc.ends_with("\nসনার\nসনার"), "{}", rig.doc);
}

#[test]
fn a_pick_belongs_to_the_word_before_it() {
    let mut rig = Rig::new();
    rig.type_keys("boi␣pori");
    // ড় as riti spells it (one character, or ড and ়).
    let index = rig
        .candidates()
        .iter()
        .position(|c| c.replace('\u{09DC}', "\u{09A1}\u{09BC}") == "প\u{09A1}\u{09BC}ি")
        .unwrap_or_else(|| panic!("পড়ি not in {:?}", rig.candidates()));
    let porhi = rig.candidates()[index].clone();
    rig.type_keys(&(index + 1).to_string());
    rig.type_keys("␣boi␣pori␣");
    assert_eq!(rig.doc, format!("বই {porhi} বই {porhi} "));
    // After কাপর nothing was picked: the plain transliteration, as always.
    rig.type_keys("kapor␣pori␣");
    assert_eq!(rig.doc, format!("বই {porhi} বই {porhi} কাপর পরি "));

    // Picked with the arrows instead of a number: still after বই.
    let mut rig = Rig::new();
    rig.type_keys("boi␣pori");
    for _ in 0..index {
        rig.type_keys("↓");
    }
    assert_eq!(rig.marked, porhi);
    rig.type_keys("␣boi␣pori");
    assert_eq!(rig.marked, porhi);
}

#[test]
fn smart_mode_commits_the_dictionary_word() {
    assert_eq!(Rig::with(|o| o.mode = TypingMode::Smart).type_keys("sonar␣").doc, "সোনার ");
}

#[test]
fn autocorrect_switch() {
    // riti's autocorrect list spells `account` as `oZakaunT` (অ্যাকাউন্ট).
    let mut on = Rig::with(|o| o.mode = TypingMode::Smart);
    on.type_keys("account");
    assert_eq!(on.candidates()[0], "অ্যাকাউন্ট");
    assert_eq!(on.type_keys("␣").doc, "অ্যাকাউন্ট ");

    let mut off = Rig::with(|o| {
        o.mode = TypingMode::Smart;
        o.autocorrect = false;
    });
    off.type_keys("account");
    assert!(!off.candidates().iter().any(|c| c == "অ্যাকাউন্ট"), "{:?}", off.candidates());
    assert_eq!(off.type_keys("␣").doc, "আচ্চউন্ত ");
}

#[test]
fn phonetic_only_has_no_list() {
    let mut rig = Rig::with(|o| o.mode = TypingMode::PhoneticOnly);
    rig.type_keys("sonar");
    assert_eq!(rig.marked, "সনার");
    assert!(rig.candidates().is_empty());
    rig.type_keys("↓");
    assert_eq!(rig.doc, "সনার");
}

#[test]
fn escape_drops_the_word() {
    let mut rig = Rig::new();
    rig.type_keys("ami␣sonar⎋");
    assert_eq!(rig.doc, "আমি ");
    assert_eq!(rig.marked, "");
    assert!(!rig.composer.is_composing());
}

#[test]
fn backspace_edits_the_word_then_the_app() {
    assert_eq!(Rig::new().type_keys("khi⌫a").finished(), "খা");
    assert_eq!(Rig::new().type_keys("ami␣⌫").finished(), "আমি");
}

#[test]
fn digits_are_bangla_outside_a_word() {
    assert_eq!(Rig::new().type_keys("2024␣").doc, "২০২৪ ");
}

#[test]
fn punctuation_ends_a_word() {
    assert_eq!(Rig::new().type_keys("ki?").finished(), "কি?");
    assert_eq!(Rig::new().type_keys("ami.").finished(), "আমি।");
}

#[test]
fn emoji_only_by_explicit_pick_and_can_be_hidden() {
    let mut with = Rig::new();
    with.type_keys("hasi");
    assert!(!contains_emoji(&with.candidates()[with.composer.selected_index()]));
    let mut without = Rig::with(|o| o.emoji = false);
    without.type_keys("hasi");
    assert!(!without.candidates().iter().any(|c| contains_emoji(c)));
}

/// The examples in README.md.
#[test]
fn readme_examples() {
    assert_eq!(Rig::new().type_keys("kotha␣dhorrmo␣prem").finished(), "কথা ধর্ম প্রেম");
    assert!(Rig::new().type_keys("hasi").candidates().iter().any(|c| c == "😄"));
}

#[test]
fn text_symbols_shown_as_emoji_count_as_emoji() {
    assert!(contains_emoji("©️"));
    assert!(contains_emoji("😄"));
    assert!(!contains_emoji("©"));
    assert!(!contains_emoji("সোনার"));
    assert!(!contains_emoji("১২#*"));
}

#[test]
fn smart_mode_never_commits_an_emoji_by_default() {
    // riti offers ©️ for `st`.
    let doc = Rig::with(|o| o.mode = TypingMode::Smart).type_keys("st␣").doc.clone();
    assert!(!contains_emoji(&doc), "{doc}");
}

#[test]
fn colon_types_a_colon_by_default() {
    assert_eq!(Rig::new().type_keys("somoy:␣10").finished(), "সম\u{09DF}: ১০");
    assert_eq!(Rig::new().type_keys(":").finished(), ":");
    // ঃ words still come from the list.
    assert!(Rig::new().type_keys("dukho").candidates().iter().any(|c| c == "দুঃখ"));
}

#[test]
fn colon_can_type_bisarga() {
    assert_eq!(Rig::with(|o| o.colon_is_bisarga = true).type_keys("du:kho").finished(), "দুঃখ");
}

#[test]
fn display_only_options_keep_the_word() {
    let mut rig = Rig::new();
    rig.type_keys("sonar");
    let mut options = rig.composer.options().clone();
    options.colon_is_bisarga = true;
    options.emoji = false;
    rig.composer.update(options);
    assert!(rig.composer.is_composing());
}

#[test]
fn options_change_drops_the_word() {
    let mut rig = Rig::new();
    rig.type_keys("sonar");
    let mut options = rig.composer.options().clone();
    options.mode = TypingMode::Smart;
    rig.composer.update(options);
    assert!(!rig.composer.is_composing());
    assert_eq!(rig.type_keys("sonar␣").doc, "সোনার ");
}

/// Smart mode: what one app's riti learns, another app's riti picks up once it has the keyboard
/// again, instead of overwriting it.
#[test]
fn learning_in_another_process_is_picked_up() {
    let directory = fresh_directory();
    let smart = |o: &mut PhoneticOptions| o.mode = TypingMode::Smart;
    let mut first = Rig::in_directory(smart, directory.clone());
    let mut second = Rig::in_directory(smart, directory);

    first.type_keys("sonar");
    let other = (0..first.candidates().len()).find(|&i| i != first.composer.selected_index()).unwrap();
    let picked = first.candidates()[other].clone();
    first.type_keys(&(other + 1).to_string());

    second.composer.reload_if_learned_elsewhere();
    second.type_keys("sonar");
    assert_eq!(second.marked, picked);
}

// MARK: The user's shortcuts (riti-bridge/src/shortcuts.rs)

/// A data directory with `asw` → আসসালামু আলাইকুম.
fn with_shortcut() -> (PathBuf, nukta_riti::shortcuts::Shortcuts) {
    let directory = fresh_directory();
    std::fs::create_dir_all(&directory).unwrap();
    let mut shortcuts = nukta_riti::shortcuts::Shortcuts::new(&directory);
    shortcuts.set("asw", "আসসালামু আলাইকুম").unwrap();
    (directory, shortcuts)
}

const SALAM: &str = "আসসালামু আলাইকুম";

#[test]
fn a_shortcut_comes_first_and_the_plain_word_second() {
    let plain = Rig::new().type_keys("asw").candidates()[0].clone();
    let (directory, _) = with_shortcut();
    let mut rig = Rig::in_directory(|_| {}, directory.clone());
    rig.type_keys("asw");
    assert_eq!(rig.candidates()[0], SALAM);
    assert_eq!(rig.candidates()[1], plain);
    assert_eq!(rig.marked, SALAM);
    assert_eq!(rig.type_keys("␣").doc, format!("{SALAM} "));
    // 2 types the plain word.
    assert_eq!(Rig::in_directory(|_| {}, directory).type_keys("asw2").doc, plain);
}

#[test]
fn only_the_whole_code_offers_a_shortcut() {
    let (directory, _) = with_shortcut();
    let mut rig = Rig::in_directory(|_| {}, directory.clone());
    rig.type_keys("as");
    assert!(!rig.candidates().iter().any(|c| c == SALAM), "{:?}", rig.candidates());
    rig.type_keys("wa");
    assert!(!rig.candidates().iter().any(|c| c == SALAM), "{:?}", rig.candidates());
    // Any case.
    assert_eq!(Rig::in_directory(|_| {}, directory).type_keys("Asw").candidates()[0], SALAM);
}

#[test]
fn a_shortcut_works_in_smart_mode_too() {
    let (directory, _) = with_shortcut();
    let mut rig = Rig::in_directory(|o| o.mode = TypingMode::Smart, directory);
    assert_eq!(rig.type_keys("asw␣").doc, format!("{SALAM} "));
}

#[test]
fn punctuation_stays_around_a_shortcut() {
    let (directory, _) = with_shortcut();
    let mut rig = Rig::in_directory(|_| {}, directory.clone());
    assert_eq!(rig.type_keys("asw,␣").doc, format!("{SALAM}, "));
    // The plain word, picked before the comma, stays picked.
    let mut rig = Rig::in_directory(|_| {}, directory);
    rig.type_keys("asw↓");
    let plain = rig.candidates()[1].clone();
    assert_eq!(rig.type_keys(",␣").doc, format!("{plain}, "));
}

#[test]
fn a_shortcut_added_meanwhile_is_offered_and_not_remembered_as_a_pick() {
    let directory = fresh_directory();
    let mut rig = Rig::in_directory(|_| {}, directory.clone());
    let plain = rig.type_keys("asw").candidates()[0].clone();
    rig.type_keys("⎋");
    // The settings (another process) add it while the app is open.
    let mut shortcuts = nukta_riti::shortcuts::Shortcuts::new(&directory);
    shortcuts.set("asw", SALAM).unwrap();
    rig.type_keys("asw␣");
    assert_eq!(rig.doc, format!("{SALAM} "));
    // Removed: the plain word again, not a remembered pick of the shortcut's text.
    shortcuts.remove("asw");
    rig.type_keys("asw␣");
    assert_eq!(rig.doc, format!("{SALAM} {plain} "));
}

// MARK: What the keyboard learns (riti-bridge/src/learning.rs)

#[test]
fn a_new_word_typed_twice_is_offered_as_a_completion() {
    let directory = fresh_directory();
    let mut rig = Rig::in_directory(|_| {}, directory.clone());
    rig.type_keys("rafsan␣");
    let name = rig.doc.trim_end().to_owned();
    rig.type_keys("raf");
    assert!(!rig.candidates().contains(&name), "{:?}", rig.candidates());
    rig.type_keys("⎋rafsan␣raf");
    // Second, after the plain রাফ, which Space still commits.
    assert_eq!(rig.candidates()[1], name);
    assert_eq!(rig.composer.selected_index(), 0);
    rig.type_keys("2␣");
    assert_eq!(rig.doc, format!("{name} {name} {name} "));
    // Every app sees it.
    assert_eq!(Rig::in_directory(|_| {}, directory).type_keys("rafs").candidates()[1], name);
}

#[test]
fn shift_delete_forgets_a_learned_word() {
    let directory = fresh_directory();
    let mut rig = Rig::in_directory(|_| {}, directory.clone());
    rig.type_keys("rafsan␣rafsan␣raf↓");
    let name = rig.candidates()[1].clone();
    assert_eq!(rig.marked, name);
    rig.type_keys("⌦");
    assert!(!rig.candidates().contains(&name), "{:?}", rig.candidates());
    assert_eq!(rig.composer.selected_index(), 0);
    rig.type_keys("⎋");
    assert!(!Rig::in_directory(|_| {}, directory).type_keys("raf").candidates().contains(&name));
}

#[test]
fn dictionary_words_and_english_are_not_learned() {
    let directory = fresh_directory();
    let mut rig = Rig::in_directory(|o| o.mode = TypingMode::Smart, directory.clone());
    rig.type_keys("sonar␣sonar␣ami␣ami␣");
    let mut rig = Rig::in_directory(|_| {}, directory.clone());
    rig.type_keys("ami␣ami␣");
    assert!(nukta_riti::learning::Learning::new(&directory).words().is_empty());
}

#[test]
fn word_pairs_are_counted_across_a_space_only() {
    let directory = fresh_directory();
    let mut rig = Rig::in_directory(|o| o.word_pairs = true, directory.clone());
    rig.type_keys("ami␣bhalo␣achi⏎kemon␣");
    // আমি → ভালো, ভালো → আছি; not আছি → কেমন, across the new line.
    assert_eq!(nukta_riti::learning::Learning::new(&directory).pair_count(), 2);
}

#[test]
fn no_pair_is_counted_with_word_pairs_off() {
    let directory = fresh_directory();
    let mut rig = Rig::in_directory(|o| o.word_pairs = false, directory.clone());
    rig.type_keys("ami␣bhalo␣achi␣rafsan␣rafsan␣");
    assert_eq!(nukta_riti::learning::Learning::new(&directory).pair_count(), 0);
    // New words are still learned.
    assert_eq!(rig.type_keys("raf").candidates()[1], "রাফসান");
}

#[test]
fn a_typo_offers_the_word_it_meant_without_selecting_it() {
    let mut rig = Rig::new();
    rig.type_keys("bnagla");
    // Second, after the plain transliteration, which Space still commits.
    assert_eq!(rig.candidates()[1], "বাংলা", "{:?}", rig.candidates());
    assert_eq!(rig.composer.selected_index(), 0);
    rig.type_keys("2,");
    assert_eq!(rig.finished(), "বাংলা,");
    // A real word gets no corrections.
    let words = Rig::new().type_keys("bangla").candidates().to_vec();
    assert!(!words.is_empty() && words.iter().all(|w| !w.is_empty()));
    // Smart mode doesn't take it either: a name or a new word must stay as typed.
    assert_eq!(Rig::with(|o| o.mode = TypingMode::Smart).type_keys("bnagla␣").doc, "বনাগ্লা ");
}

#[test]
fn a_correction_picked_once_is_selected_next_time() {
    let directory = fresh_directory();
    let mut rig = Rig::in_directory(|_| {}, directory.clone());
    rig.type_keys("bnagla↓⏎⏎bnagla");
    assert_eq!(rig.marked, "বাংলা");
    assert_eq!(rig.type_keys("␣").doc, "বাংলা\nবাংলা ");
}
