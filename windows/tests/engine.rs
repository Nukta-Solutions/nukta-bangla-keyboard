//! The Bijoy engine against the same cases as Tests/NuktaEngineTests/EngineTests.swift and
//! linux/tests/test_engine.py. A case added there belongs here too.

use nukta_bangla::bijoy::Engine;

/// Plays keys the way the text service does: committed text goes into the document, a key that
/// isn't a Bijoy key finishes the syllable and is typed as itself. `⌫` means backspace.
fn type_keys(keys: &str) -> String {
    let mut engine = Engine::new();
    let mut doc = String::new();
    for ch in keys.chars() {
        if ch == '⌫' {
            if engine.backspace().is_none() {
                doc.pop();
            }
            continue;
        }
        match engine.process_character(ch) {
            Some(out) => doc += &out.committed,
            None => {
                doc += &engine.commit().committed;
                doc.push(ch);
            }
        }
    }
    doc + &engine.commit().committed
}

fn scalars(s: &str) -> String {
    s.chars().map(|c| format!("U+{:04X}", c as u32)).collect::<Vec<_>>().join(" ")
}

fn check(cases: &[(&str, &str)]) {
    let mut failures = Vec::new();
    for (keys, expected) in cases {
        let got = type_keys(keys);
        if got != *expected {
            failures.push(format!("{keys} → {got} ({}), expected {expected} ({})", scalars(&got), scalars(expected)));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn words() {
    check(&[
        // basic kar + reordering of pre-base kars
        ("j", "ক"), ("jf", "কা"), ("dj", "কি"), ("jD", "কী"), ("cj", "কে"), ("Cj", "কৈ"),
        ("cjf", "কো"), ("cjX", "কৌ"), ("js", "কু"), ("jS", "কূ"), ("ja", "কৃ"),
        // juktakkhor
        ("djgk", "ক্তি"), ("jgN", "ক্ষ"), ("ngkz", "স্ত্র"), ("cjgNkz", "ক্ষেত্র"),
        ("nQngjadk", "সংস্কৃতি"), ("gsugughV", "উজ্জ্বল"), ("ug", "জ্"), ("jgg", "ক্\u{200C}"),
        ("uIf", "জঞা"), ("ugIfb", "জ্ঞান"), ("dhugIfb", "বিজ্ঞান"), ("jaNgB", "কৃষ্ণ"),
        ("nmgmfb", "সম্মান"), ("LbZhfl", "ধন্যবাদ"), ("rvDjgNf", "পরীক্ষা"), ("cMzdB", "শ্রেণি"),
        ("cmgr", "ম্পে"),
        // phala
        ("ozfm", "গ্রাম"), ("dhlZfVW", "বিদ্যাল\u{09DF}"), ("hZfQj", "ব্যাংক"), ("gCjZ", "ঐক্য"),
        ("vZfh", "র\u{200D}\u{09CD}যাব"),
        // A phala after a kar still joins the consonant: ্য/্র then ু, or ু then ্য/্র.
        ("tZsv", "ট্যুর"),
        ("tsZv", "ট্যুর"),
        ("jsz", "ক্রু"),
        ("ozfm", "গ্রাম"),
        ("ofzm", "গ্রাম"),
        ("cjfZ", "ক্যো"),
        // After ং ঃ ঁ or a visible hasanta it doesn't: those end the syllable.
        ("jQZ", "কং্য"),
        // reph
        ("mA", "র্ম"), ("jmA", "কর্ম"), ("djA", "র্কি"), ("FKA", "অর্থ"), ("jkAarjgN", "কর্তৃপক্ষ"),
        ("gSLghA", "ঊর্ধ্ব"),
        // independent vowels
        ("gf", "আ"), ("gd", "ই"), ("gD", "ঈ"), ("gs", "উ"), ("gS", "ঊ"),
        ("ga", "ঋ"), ("gc", "এ"), ("gC", "ঐ"), ("gX", "ঔ"), ("F", "অ"), ("gx", "ও"), ("x", "\u{09CB}"),
        ("jgd", "কই"), ("gXNL", "ঔষধ"), ("gaB", "ঋণ"), ("gDl", "ঈদ"), ("gxcj", "ওকে"),
        // x after a consonant → ো
        ("jx", "কো"), ("jxb", "কোন"), ("Hfvx", "ভারো"), ("jx&", "কোঁ"), ("mAx", "র্মো"), ("ozx", "গ্রো"),
        ("jgx", "কও"), ("j gx", "ক ও"), ("j x", "ক \u{09CB}"), ("cjx", "কো"), ("jx⌫", "ক"),
        // X after a consonant → ৌ
        ("jX", "কৌ"), ("cjX", "কৌ"), ("mXn", "মৌস"), ("ozX", "গ্রৌ"),
        // signs
        ("hfQVf", "বাংলা"), ("yf&l", "চাঁদ"), ("cjf&", "কোঁ"), ("crX&Yfcbf", "পৌঁছানো"), ("j|", "কঃ"),
        ("iTf\\", "হঠাৎ"),
        // words and sentences
        ("gfmfv ncfbfv hfQVf", "আমার সোনার বাংলা"), ("hfQVfclM", "বাংলাদেশ"), ("mfbsN", "মানুষ"),
        ("HfcVfhfnf", "ভালোবাসা"), ("gfmd hfQVf dVdJ|", "আমি বাংলা লিখিঃ"),
        ("gfmd hfQVf dVdJG", "আমি বাংলা লিখি।"),
        // digits and symbols
        ("123", "১২৩"), ("$100", "৳১০০"), ("j, K.", "ক, থ."), ("gfmd .", "আমি ."),
        // F f → আ
        ("Ff", "আ"), ("Ffm", "আম"), ("FfmfV", "আমাল"), ("Ffmfv ncfbfv", "আমার সোনার"), ("Fj", "অক"),
        ("FF", "অঅ"), ("F ", "অ "),
        // a kar with nothing to attach to is kept, not lost
        ("f", "\u{09BE}"), ("d", "\u{09BF}"), ("d ", "\u{09BF} "), ("A", "র্"), ("Aj", "র্ক"),
    ]);
}

/// As in Avro 4.5.1's Bijoy layout: a kar pressed once waits for the next consonant (classic);
/// pressed twice right after a consonant, it attaches to that consonant.
#[test]
fn mixed_mode() {
    check(&[
        ("cicvm", "হেরেম"), ("icccvm", "হেরেম"), ("iccvccm", "হেরেম"),
        ("dndjm", "সিকিম"), ("ndddjm", "সিকিম"), ("nddjddm", "সিকিম"),
        ("CjCj", "কৈকৈ"), ("jCCjCC", "কৈকৈ"),
        ("dhuW", "বিজ\u{09DF}"), ("hdduW", "বিজ\u{09DF}"), ("hduW", "বজি\u{09DF}"),
        ("clciv", "দেহের"), ("cliccv", "দেহের"), ("lcciccv", "দেহের"),
        ("Ofcnv", "ঘাসের"), ("Ofnccv", "ঘাসের"),
        ("cjf", "কো"), ("jx", "কো"), ("jccf", "কো"), ("jcf", "কো"), ("cjx", "কো"),
        ("cjX", "কৌ"), ("jX", "কৌ"), ("jccX", "কৌ"),
        ("dj", "কি"), ("jdd", "কি"), ("jd", "কি"),
        ("cj", "কে"), ("jcc", "কে"), ("jc", "কে"),
        ("Cj", "কৈ"), ("jCC", "কৈ"),
        ("jcVu", "কলেজ"), ("jVccu", "কলেজ"), ("jccVu", "কেলজ"),
        ("mcb", "মনে"), ("mbcc", "মনে"), ("mbc", "মনে"),
        ("hfQVfclM", "বাংলাদেশ"), ("hfQVflccM", "বাংলাদেশ"),
        ("djgk", "ক্তি"), ("jgkdd", "ক্তি"), ("jgkd", "ক্তি"),
        ("cjgNkz", "ক্ষেত্র"), ("jgNcckz", "ক্ষেত্র"),
        ("cMzdB", "শ্রেণি"), ("MzccdB", "শ্রেণি"), ("MzccBdd", "শ্রেণি"),
        ("dhlZfVW", "বিদ্যাল\u{09DF}"), ("hddlZfVW", "বিদ্যাল\u{09DF}"),
        ("LbZhfl", "ধন্যবাদ"),
        ("jAd", "র্কি"), ("jAdd", "র্কি"), ("jddA", "র্কি"), ("djA", "র্কি"), ("vgjd", "র্কি"),
        ("mAx", "র্মো"), ("mxA", "র্মো"),
        ("gfmd", "আমি"), ("gfmdd", "আমি"),
        ("jgd", "কই"),
        ("jcc&", "কেঁ"), ("jc&", "কেঁ"),
        ("d", "\u{09BF}"), ("d ", "\u{09BF} "),
        ("jcc⌫", "ক"), ("jc⌫", "ক"), ("hd⌫u", "বজ"), ("hdd⌫u", "বজ"),
    ]);
}

#[test]
fn backspace_undoes_keystrokes() {
    check(&[
        ("djgk⌫⌫", "কি"),
        ("djA⌫", "কি"),
        ("cjf⌫", "কে"),
        ("jf⌫", "ক"),
        ("dj⌫j", "কি"),
        ("jf ⌫", "কা"), // committed text: app-style delete
        ("gf⌫", ""),
        ("F⌫", ""), // full vowel is committed; app deletes it
    ]);
}

#[test]
fn display_while_composing() {
    let mut e = Engine::new();
    assert_eq!(e.process_character('d').unwrap().display, "\u{09BF}");
    assert_eq!(e.process_character('j').unwrap().display, "কি");
    // The ্ waits for its consonant; ি can't follow it, so the whole syllable reads কি meanwhile.
    assert_eq!(e.process_character('g').unwrap().display, "কি");
    assert_eq!(e.process_character('k').unwrap().display, "ক্তি");
    let next = e.process_character('h').unwrap();
    assert_eq!(next.committed, "ক্তি");
    assert_eq!(next.display, "ব");
}

/// What goes on screen: a ি ে ৈ typed before its consonant shows at once; a ্ with nothing to sit
/// on stays off it until the next key.
#[test]
fn visible_holds_back_what_has_no_consonant_yet() {
    let mut e = Engine::new();
    // On a no-break space: no dotted circle, and not stuck to the letter before.
    assert_eq!(e.process_character('d').unwrap().visible, "\u{00A0}\u{09BF}");
    assert_eq!(e.process_character('j').unwrap().visible, "কি");
    let mut e = Engine::new();
    assert_eq!(e.process_character('c').unwrap().visible, "\u{00A0}\u{09C7}");
    assert_eq!(e.process_character('j').unwrap().visible, "কে");
    assert_eq!(e.process_character('f').unwrap().visible, "কো");
    // হেরেম: the second ে waits apart from হে, and only the kar is ever typed, not the space.
    let mut e = Engine::new();
    e.process_character('c');
    e.process_character('i');
    let out = e.process_character('c').unwrap();
    assert_eq!((out.committed.as_str(), out.visible.as_str()), ("হে", "\u{00A0}\u{09C7}"));
    assert_eq!(e.process_character('v').unwrap().visible, "রে");
    let mut e = Engine::new();
    e.process_character('c');
    assert_eq!(e.commit().committed, "\u{09C7}");
    // Backspace takes it off the screen again.
    let mut e = Engine::new();
    e.process_character('c');
    assert_eq!(e.backspace().unwrap().visible, "");
    let mut e = Engine::new();
    e.process_character('g');
    assert_eq!(e.process_character('g').map(|o| o.visible), Some(String::new()));
    let mut e = Engine::new();
    e.process_character('j');
    let waiting = e.process_character('c').unwrap();
    assert_eq!((waiting.display.as_str(), waiting.visible.as_str()), ("ক", "ক\u{00A0}\u{09C7}"));
    assert_eq!(e.process_character('c').unwrap().visible, "কে");
    // হরেক: the ে after র shows at once, apart, and goes to ক.
    let mut e = Engine::new();
    e.process_character('i');
    assert_eq!(e.process_character('v').unwrap().committed, "হ");
    let out = e.process_character('c').unwrap();
    assert_eq!((out.committed.as_str(), out.visible.as_str()), ("", "র\u{00A0}\u{09C7}"));
    let out = e.process_character('j').unwrap();
    assert_eq!((out.committed.as_str(), out.visible.as_str()), ("র", "কে"));
    // Finished there, it is র + ে as before (no space typed).
    let mut e = Engine::new();
    e.process_character('v');
    e.process_character('c');
    assert_eq!(e.commit().committed, "রে");
}

/// The ্ after a consonant is on screen at once (m g → ম্), so it is clear the next consonant
/// joins it. What is typed doesn't change.
#[test]
fn hasanta_shows_at_once() {
    fn visible_after(keys: &str) -> String {
        let mut e = Engine::new();
        keys.chars().map(|c| e.process_character(c).unwrap().visible).last().unwrap()
    }
    assert_eq!(visible_after("mg"), "ম্");
    assert_eq!(visible_after("mgr"), "ম্প");
    // রেফ and a phala after it: র্ক্, ম্য.
    assert_eq!(visible_after("jAg"), "র্ক্");
    assert_eq!(visible_after("mgZ"), "ম্য");
    // g g: the visible hasanta, finished by the next key.
    let mut e = Engine::new();
    e.process_character('m');
    e.process_character('g');
    let out = e.process_character('g').unwrap();
    assert_eq!((out.committed.as_str(), out.visible.as_str()), ("", "ম্\u{200C}"));
    let out = e.process_character('r').unwrap();
    assert_eq!((out.committed.as_str(), out.visible.as_str()), ("ম্\u{200C}", "প"));
    // g pressed twice by mistake, then backspace: the ম comes back, and g makes ম্ again (ম্প).
    let mut e = Engine::new();
    e.process_character('m');
    e.process_character('g');
    e.process_character('g');
    assert_eq!(e.backspace().unwrap().visible, "ম");
    assert_eq!(e.process_character('g').unwrap().visible, "ম্");
    assert_eq!(e.process_character('r').unwrap().visible, "ম্প");
    // What is typed after g g is what it always was.
    for (keys, typed) in [("mggr", "ম্\u{200C}প"), ("mggf", "ম্\u{200C}া"), ("mggX", "ম্\u{200C}ৗ"), ("mggA", "ম্\u{200C}র্"),
                          ("mggQ", "ম্\u{200C}ং"), ("mggc", "ম্\u{200C}ে"), ("mggg", "ম্\u{200C}্"), ("mgg", "ম্\u{200C}")] {
        let mut e = Engine::new();
        let mut doc: String = keys.chars().map(|c| e.process_character(c).unwrap().committed).collect();
        doc.push_str(&e.commit().committed);
        assert_eq!(doc, typed, "{keys}");
    }
    // g + kar still makes a full vowel: ক্ on screen, then কই.
    let mut e = Engine::new();
    e.process_character('j');
    assert_eq!(e.process_character('g').unwrap().visible, "ক্");
    let out = e.process_character('d').unwrap();
    assert_eq!((out.committed.as_str(), out.visible.as_str()), ("কই", ""));
    // Backspace takes the ্ off again.
    let mut e = Engine::new();
    e.process_character('m');
    e.process_character('g');
    assert_eq!(e.backspace().unwrap().visible, "ম");
    // A ি ে ৈ typed ahead stays apart, ahead of the ক্ (ক্ে would show broken), until the
    // consonant that finishes the cluster: রক্তে.
    assert_eq!(visible_after("cjg"), "\u{00A0}\u{09C7}ক্");
    assert_eq!(visible_after("djg"), "\u{00A0}\u{09BF}ক্");
    assert_eq!(visible_after("cjgk"), "ক্তে");
    let mut e = Engine::new();
    let typed: String = "vcjgk ".chars().map(|c| match e.process_character(c) {
        Some(out) => out.committed,
        None => e.commit().committed,
    }).collect();
    assert_eq!(typed, "রক্তে");
    // A lone ্ (nothing to sit on) shows on a no-break space, like a kar typed first: a key that
    // changes nothing on screen is one some apps type themselves (users got "gআমার").
    assert_eq!(visible_after("g"), "\u{00A0}\u{09CD}");
}

/// A ্ typed after a finished letter shows on it at once when the letter is a consonant (ম, then
/// g → ম্); after anything else (a space, a kar) it shows on its own, on a no-break space, until
/// g f → আ or g d → ই.
#[test]
fn lone_hasanta_shows_after_a_finished_consonant() {
    fn after(before: Option<char>, keys: &str) -> Vec<(String, String)> {
        let mut e = Engine::new();
        keys.chars()
            .map(|c| {
                e.set_text_before(before);
                let out = e.process_character(c).unwrap();
                (out.committed, out.visible)
            })
            .collect()
    }
    // ম in the app, then g r: ্ at once, and ম + ্ + প is typed (ম্প).
    let steps = after(Some('ম'), "gr");
    assert_eq!(steps[0], (String::new(), "\u{09CD}".into()));
    assert_eq!(steps[1], ("\u{09CD}".into(), "প".into()));
    // g + kar still makes the full vowel: ম্ for a moment, then মই.
    assert_eq!(after(Some('ম'), "gd")[1], ("ই".into(), String::new()));
    // য় and ড় take it too.
    assert_eq!(after(Some('\u{09DF}'), "g")[0].1, "\u{09CD}");
    // After a space, a kar, or nothing known, it shows on its own.
    for before in [Some(' '), Some('া'), Some('্'), None] {
        assert_eq!(after(before, "g")[0].1, "\u{00A0}\u{09CD}", "{before:?}");
    }
    // What this key itself finished counts, not what was in the app: কা then g shows ্ on its own.
    let mut e = Engine::new();
    e.process_character('j');
    e.process_character('f');
    e.set_text_before(Some('ম'));
    let out = e.process_character('g').unwrap();
    assert_eq!((out.committed.as_str(), out.visible.as_str()), ("কা", "\u{00A0}\u{09CD}"));
    // Backspace takes the ্ off again.
    let mut e = Engine::new();
    e.set_text_before(Some('ম'));
    e.process_character('g');
    assert_eq!(e.backspace().unwrap().visible, "");
}

/// A ্ pressed by mistake before a kar or ং ঃ ঁ is left out instead of typing a broken letter
/// (ক্েং with a dotted circle). Where ্ can stand (ক্, ক্ত) nothing changes.
#[test]
fn stray_hasanta_is_left_out() {
    fn typed(keys: &str) -> String {
        let mut e = Engine::new();
        let mut doc: String = keys.chars().map(|c| e.process_character(c).unwrap().committed).collect();
        doc.push_str(&e.commit().committed);
        doc
    }
    for (keys, text) in [("cjgQ", "কেং"), ("jgAf", "র্কা"), ("jgQ", "কং"), ("jcgQ", "কেং"), ("jgAc", "র্কে"),
                         ("cjg", "কে"), ("djg", "কি")] {
        assert_eq!(typed(keys), text, "{keys}");
    }
    // Where ্ belongs, as before.
    for (keys, text) in [("jg", "ক্"), ("cjgk", "ক্তে"), ("jgAk", "র্ক্ত"), ("jgd", "কই"), ("jgg", "ক্\u{200C}")] {
        assert_eq!(typed(keys), text, "{keys}");
    }
}

/// অ (Shift+F) is on screen as soon as it is typed, not only after the next key; an f still
/// makes it আ.
#[test]
fn a_shows_at_once() {
    let mut e = Engine::new();
    let out = e.process_character('F').unwrap();
    assert_eq!((out.committed.as_str(), out.visible.as_str()), ("", "অ"));
    let out = e.process_character('f').unwrap();
    assert_eq!((out.committed.as_str(), out.visible.as_str()), ("আ", ""));
    let mut e = Engine::new();
    e.process_character('F');
    let out = e.process_character('j').unwrap();
    assert_eq!((out.committed.as_str(), out.visible.as_str()), ("অ", "ক"));
}

/// Every mix of up to five keys: whatever has been typed is on screen, never hidden. Only a lone ্
/// (g, which may still become a full vowel) waits for the next key.
#[test]
fn nothing_typed_stays_hidden() {
    // Consonants, kars before and after, ্, ফলা, রেফ, signs, অ and a literal.
    const KEYS: &[char] = &['j', 'i', 'v', 'c', 'd', 'C', 'f', 's', 'x', 'X', 'g', 'z', 'Z', 'A', 'Q', '&', 'F', 'G'];
    fn walk(engine: &Engine, typed: &mut String, depth: usize) {
        if depth == 0 {
            return;
        }
        for &key in KEYS {
            let mut e = engine.clone();
            typed.push(key);
            let out = e.process_character(key).unwrap();
            let lone_hasanta = out.display == "\u{09CD}";
            assert!(
                !out.visible.is_empty() || out.display.is_empty() || lone_hasanta,
                "{typed:?}: {:?} is being typed but nothing shows",
                out.display
            );
            walk(&e, typed, depth - 1);
            typed.pop();
        }
    }
    walk(&Engine::new(), &mut String::new(), 5);
}

#[test]
fn non_bijoy_keys_return_none() {
    let mut e = Engine::new();
    assert!(e.process_character(' ').is_none());
    assert!(e.process_character('!').is_none());
    assert!(e.process_character('\n').is_none());
}
