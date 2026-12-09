import XCTest
@testable import NuktaEngine

/// `⌫` in a key string means backspace.
private func type(_ keys: String) -> String {
    let engine = Engine()
    var doc = ""
    for ch in keys {
        if ch == "⌫" {
            if engine.backspace() == nil, !doc.unicodeScalars.isEmpty {
                doc.unicodeScalars.removeLast()
            }
            continue
        }
        if let out = engine.process(character: ch) {
            doc += out.committed
        } else {
            doc += engine.commit().committed + String(ch)
        }
    }
    return doc + engine.commit().committed
}

/// Same, but plays the edits through TextDiff the way the direct-insert writer does,
/// keeping the document exactly as an app would hold it. `rewrites` counts edits that had
/// to replace text already on screen (the ones some editors ignore).
private func typeWithEdits(_ keys: String) -> (doc: String, rewrites: Int) {
    let engine = Engine()
    var doc = ""
    var shown = ""
    var rewrites = 0
    // A ি ে ৈ waiting on its no-break space is marked text (as ClientWriter does), never in
    // the document; only what comes before the space is.
    func apply(_ out: Output) {
        let scalars = out.visible.unicodeScalars
        if out.provisional, let space = scalars.firstIndex(of: "\u{00A0}") {
            apply(Output(committed: out.committed, display: out.display, visible: String(scalars[..<space])))
            return
        }
        let edit = TextDiff.edit(from: shown, to: out.committed + out.visible)
        if !edit.deleted.isEmpty {
            rewrites += 1
            XCTAssertTrue(String(doc.unicodeScalars.suffix(edit.deleted.unicodeScalars.count)) == edit.deleted)
        }
        doc = TextDiff.dropLast(edit.deleted.unicodeScalars.count, of: doc) + edit.inserted
        let tail = TextDiff.dropLast(edit.deleted.unicodeScalars.count, of: shown) + edit.inserted
        shown = TextDiff.remainder(of: tail, after: out.committed)
    }
    for ch in keys {
        if ch == "⌫" {
            if let out = engine.backspace() { apply(out) } else if !doc.isEmpty { doc.unicodeScalars.removeLast() }
            continue
        }
        if let out = engine.process(character: ch) {
            apply(out)
        } else {
            apply(engine.commit())
            shown = ""
            doc += String(ch)
        }
    }
    apply(engine.commit())
    return (doc, rewrites)
}

/// Compared with canonical equivalence: on screen ো may be ে + া.
private func typeViaDiffs(_ keys: String) -> String {
    typeWithEdits(keys).doc
}

private func scalars(_ s: String) -> String {
    s.unicodeScalars.map { String(format: "U+%04X", $0.value) }.joined(separator: " ")
}

final class EngineTests: XCTestCase {
    let cases: [(keys: String, expected: String)] = [
        // basic kar + reordering of pre-base kars
        ("j", "ক"),
        ("jf", "কা"),
        ("dj", "কি"),
        ("jD", "কী"),
        ("cj", "কে"),
        ("Cj", "কৈ"),
        ("cjf", "কো"),
        ("cjX", "কৌ"),
        ("js", "কু"),
        ("jS", "কূ"),
        ("ja", "কৃ"),
        // juktakkhor
        ("djgk", "ক্তি"),
        ("jgN", "ক্ষ"),
        ("ngkz", "স্ত্র"),
        ("cjgNkz", "ক্ষেত্র"),
        ("nQngjadk", "সংস্কৃতি"),
        ("gsugughV", "উজ্জ্বল"),
        ("ug", "জ্"),
        ("jgg", "ক্\u{200C}"),
        ("uIf", "জঞা"),
        ("ugIfb", "জ্ঞান"),
        ("dhugIfb", "বিজ্ঞান"),
        ("jaNgB", "কৃষ্ণ"),
        ("nmgmfb", "সম্মান"),
        ("LbZhfl", "ধন্যবাদ"),
        ("rvDjgNf", "পরীক্ষা"),
        ("cMzdB", "শ্রেণি"),
        ("cmgr", "ম্পে"),
        // phala
        ("ozfm", "গ্রাম"),
        ("dhlZfVW", "বিদ্যাল\u{09DF}"),
        ("hZfQj", "ব্যাংক"),
        ("gCjZ", "ঐক্য"),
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
        ("mA", "র্ম"),
        ("jmA", "কর্ম"),
        ("djA", "র্কি"),
        ("FKA", "অর্থ"),
        ("jkAarjgN", "কর্তৃপক্ষ"),
        ("gSLghA", "ঊর্ধ্ব"),
        // independent vowels
        ("gf", "আ"), ("gd", "ই"), ("gD", "ঈ"), ("gs", "উ"), ("gS", "ঊ"),
        ("ga", "ঋ"), ("gc", "এ"), ("gC", "ঐ"), ("gX", "ঔ"), ("F", "অ"), ("gx", "ও"), ("x", "\u{09CB}"),
        ("jgd", "কই"),
        ("gXNL", "ঔষধ"),
        ("gaB", "ঋণ"),
        ("gDl", "ঈদ"),
        ("gxcj", "ওকে"),
        // x after a consonant → ো
        ("jx", "কো"),
        ("jxb", "কোন"),
        ("Hfvx", "ভারো"),
        ("jx&", "কোঁ"),
        ("mAx", "র্মো"),
        ("ozx", "গ্রো"),
        ("jgx", "কও"),
        ("j gx", "ক ও"),
        ("j x", "ক \u{09CB}"),
        ("cjx", "কো"),
        ("jx⌫", "ক"),
        // X after a consonant → ৌ
        ("jX", "কৌ"),
        ("cjX", "কৌ"),
        ("mXn", "মৌস"),
        ("ozX", "গ্রৌ"),
        // signs
        ("hfQVf", "বাংলা"),
        ("yf&l", "চাঁদ"),
        ("cjf&", "কোঁ"),
        ("crX&Yfcbf", "পৌঁছানো"),
        ("j|", "কঃ"),
        ("iTf\\", "হঠাৎ"),
        // words and sentences
        ("gfmfv ncfbfv hfQVf", "আমার সোনার বাংলা"),
        ("hfQVfclM", "বাংলাদেশ"),
        ("mfbsN", "মানুষ"),
        ("HfcVfhfnf", "ভালোবাসা"),
        ("gfmd hfQVf dVdJ|", "আমি বাংলা লিখিঃ"),
        ("gfmd hfQVf dVdJG", "আমি বাংলা লিখি।"),
        // digits and symbols
        ("123", "১২৩"),
        ("$100", "৳১০০"),
        ("j, K.", "ক, থ."),
        ("gfmd .", "আমি ."),
        // F f → আ
        ("Ff", "আ"),
        ("Ffm", "আম"),
        ("FfmfV", "আমাল"),
        ("Ffmfv ncfbfv", "আমার সোনার"),
        ("Fj", "অক"),
        ("FF", "অঅ"),
        ("F ", "অ "),
        // a kar with nothing to attach to is kept, not lost
        ("f", "\u{09BE}"),
        ("d", "\u{09BF}"),
        ("d ", "\u{09BF} "),
        ("A", "র্"),
        ("Aj", "র্ক"),
    ]

    func testWords() {
        do {
            for c in cases {
                let got = type(c.keys)
                XCTAssertEqual(scalars(got), scalars(c.expected), "keys: \(c.keys) → \(got), expected \(c.expected)")
            }
        }
    }

    /// Mixed (default), as in Avro 4.5.1's Bijoy layout: a kar pressed once waits for the next
    /// consonant (classic); pressed twice right after a consonant, it attaches to that consonant.
    let mixedCases: [(keys: String, expected: String)] = [
        // হেরেম, three ways
        ("cicvm", "হেরেম"),
        ("icccvm", "হেরেম"),
        ("iccvccm", "হেরেম"),
        // সিকিম, three ways
        ("dndjm", "সিকিম"),
        ("ndddjm", "সিকিম"),
        ("nddjddm", "সিকিম"),
        // কৈকৈ, two ways
        ("CjCj", "কৈকৈ"),
        ("jCCjCC", "কৈকৈ"),
        // বিজয়
        ("dhuW", "বিজ\u{09DF}"),
        ("hdduW", "বিজ\u{09DF}"),
        ("hduW", "বজি\u{09DF}"),       // single press waits for জ
        // দেহের, typed classic or with double presses
        ("clciv", "দেহের"), ("cliccv", "দেহের"), ("lcciccv", "দেহের"),
        // ঘাসের
        ("Ofcnv", "ঘাসের"),
        ("Ofnccv", "ঘাসের"),
        // কো / কৌ / কি / কে / কৈ
        ("cjf", "কো"), ("jx", "কো"), ("jccf", "কো"), ("jcf", "কো"), ("cjx", "কো"),
        ("cjX", "কৌ"), ("jX", "কৌ"), ("jccX", "কৌ"),
        ("dj", "কি"), ("jdd", "কি"), ("jd", "কি"),
        ("cj", "কে"), ("jcc", "কে"), ("jc", "কে"),
        ("Cj", "কৈ"), ("jCC", "কৈ"),
        // single press mid-word waits for the next consonant, double press attaches
        ("jcVu", "কলেজ"), ("jVccu", "কলেজ"), ("jccVu", "কেলজ"),
        ("mcb", "মনে"), ("mbcc", "মনে"), ("mbc", "মনে"),
        ("hfQVfclM", "বাংলাদেশ"), ("hfQVflccM", "বাংলাদেশ"),
        // juktakkhor
        ("djgk", "ক্তি"), ("jgkdd", "ক্তি"), ("jgkd", "ক্তি"),
        ("cjgNkz", "ক্ষেত্র"), ("jgNcckz", "ক্ষেত্র"),
        ("cMzdB", "শ্রেণি"), ("MzccdB", "শ্রেণি"), ("MzccBdd", "শ্রেণি"),
        ("dhlZfVW", "বিদ্যাল\u{09DF}"), ("hddlZfVW", "বিদ্যাল\u{09DF}"),
        ("LbZhfl", "ধন্যবাদ"),
        // reph
        ("jAd", "র্কি"), ("jAdd", "র্কি"), ("jddA", "র্কি"), ("djA", "র্কি"), ("vgjd", "র্কি"),
        ("mAx", "র্মো"), ("mxA", "র্মো"),
        // other
        ("gfmd", "আমি"), ("gfmdd", "আমি"),
        ("jgd", "কই"),
        ("jcc&", "কেঁ"), ("jc&", "কেঁ"),
        ("d", "\u{09BF}"),
        ("d ", "\u{09BF} "),
        ("jcc⌫", "ক"),
        ("jc⌫", "ক"),
        ("hd⌫u", "বজ"),
        ("hdd⌫u", "বজ"),
    ]

    func testMixedMode() {
        for c in mixedCases {
            XCTAssertEqual(scalars(type(c.keys)), scalars(c.expected), "keys: \(c.keys) → \(type(c.keys))")
            XCTAssertEqual(typeViaDiffs(c.keys), c.expected, "keys: \(c.keys) (diff path)")
        }
    }

    func testDirectInsertDiffsProduceSameText() {
        do {
            for c in cases {
                let got = typeViaDiffs(c.keys)
                XCTAssertEqual(got, c.expected, "keys: \(c.keys) (diff path)")
            }
        }
    }

    func testBackspaceUndoesKeystrokes() {
        XCTAssertEqual(type("djgk⌫⌫"), "কি")
        XCTAssertEqual(type("djA⌫"), "কি")
        XCTAssertEqual(type("cjf⌫"), "কে")
        XCTAssertEqual(type("jf⌫"), "ক")
        XCTAssertEqual(type("dj⌫j"), "কি")
        XCTAssertEqual(type("jf ⌫"), "কা")        // committed text: app-style delete
        XCTAssertEqual(type("gf⌫"), "")
        XCTAssertEqual(type("F⌫"), "")            // full vowel is committed; app deletes it
        XCTAssertEqual(typeViaDiffs("djgk⌫⌫"), "কি")
        XCTAssertEqual(typeViaDiffs("cjfX⌫"), "কো")
    }

    func testDisplayWhileComposing() {
        let e = Engine()
        XCTAssertEqual(e.process(character: "d")?.display, "\u{09BF}")
        XCTAssertEqual(e.process(character: "j")?.display, "কি")
        // The ্ waits for its consonant; ি can't follow it, so the syllable reads কি meanwhile.
        XCTAssertEqual(e.process(character: "g")?.display, "কি")
        XCTAssertEqual(e.process(character: "k")?.display, "ক্তি")
        let next = e.process(character: "h")!
        XCTAssertEqual(next.committed, "ক্তি")
        XCTAssertEqual(next.display, "ব")
    }

    /// A ি ে ৈ typed before its consonant shows at once, on a no-break space that is never typed.
    func testKarAheadShowsAtOnce() {
        var e = Engine()
        var out = e.process(character: "d")!
        XCTAssertEqual(out.visible, "\u{00A0}\u{09BF}")
        XCTAssertTrue(out.provisional)
        out = e.process(character: "j")!
        XCTAssertEqual(out.visible, "কি")
        XCTAssertFalse(out.provisional)
        e = Engine()
        XCTAssertEqual(e.process(character: "c")?.visible, "\u{00A0}\u{09C7}")
        XCTAssertEqual(e.process(character: "j")?.visible, "কে")
        e = Engine()
        XCTAssertEqual(e.process(character: "C")?.visible, "\u{00A0}\u{09C8}")
        // Finished there, only the kar is typed, not the space.
        e = Engine()
        _ = e.process(character: "c")
        XCTAssertEqual(e.commit().committed, "\u{09C7}")
        // ে ে: the first is finished, the second waits on its own space.
        e = Engine()
        _ = e.process(character: "c")
        out = e.process(character: "c")!
        XCTAssertEqual(out.committed, "\u{09C7}")
        XCTAssertEqual(out.visible, "\u{00A0}\u{09C7}")
        XCTAssertTrue(out.provisional)
        // After a finished syllable (কা + ে), it shows apart from কা.
        e = Engine()
        _ = e.process(character: "j")
        _ = e.process(character: "f")
        out = e.process(character: "c")!
        XCTAssertEqual(out.committed, "কা")
        XCTAssertEqual(out.visible, "\u{00A0}\u{09C7}")
        // Backspace takes it off the screen again.
        e = Engine()
        _ = e.process(character: "c")
        out = e.backspace()!
        XCTAssertEqual(out.visible, "")
        XCTAssertFalse(out.provisional)
        // A ্ with nothing to sit on shows on a no-break space, like a ি ে ৈ typed first (it used to
        // wait, until users got "gআমার": testLoneHasantaShowsAfterAFinishedConsonant).
        e = Engine()
        XCTAssertEqual(e.process(character: "g")?.visible, "\u{00A0}\u{09CD}")
    }

    /// The ্ after a consonant is on screen at once (m g → ম্), so it is clear the next consonant
    /// joins it. What is typed doesn't change.
    func testHasantaShowsAtOnce() {
        func visibleAfter(_ keys: String) -> Output? {
            let e = Engine()
            var last: Output?
            for ch in keys { last = e.process(character: ch) }
            return last
        }
        for (keys, shown) in [("mg", "ম্"), ("mgr", "ম্প"), ("jAg", "র্ক্"), ("mgZ", "ম্য")] {
            XCTAssertEqual(visibleAfter(keys)?.visible, shown, keys)
            XCTAssertEqual(visibleAfter(keys)?.provisional, false, keys)
        }
        // g g: the visible hasanta, finished by the next key.
        var e = Engine()
        _ = e.process(character: "m")
        _ = e.process(character: "g")
        var out = e.process(character: "g")!
        XCTAssertEqual(out.committed, "")
        XCTAssertEqual(out.visible, "ম্\u{200C}")
        out = e.process(character: "r")!
        XCTAssertEqual(out.committed, "ম্\u{200C}")
        XCTAssertEqual(out.visible, "প")
        // g pressed twice by mistake, then backspace: the ম comes back, and g makes ম্ again (ম্প).
        e = Engine()
        for ch in "mgg" { _ = e.process(character: ch) }
        XCTAssertEqual(e.backspace()?.visible, "ম")
        XCTAssertEqual(e.process(character: "g")?.visible, "ম্")
        XCTAssertEqual(e.process(character: "r")?.visible, "ম্প")
        // What is typed after g g is what it always was.
        for (keys, typed) in [("mggr", "ম্\u{200C}প"), ("mggf", "ম্\u{200C}া"), ("mggA", "ম্\u{200C}র্"),
                              ("mggQ", "ম্\u{200C}ং"), ("mggc", "ম্\u{200C}ে"), ("mgg", "ম্\u{200C}")] {
            XCTAssertEqual(type(keys), typed, keys)
            XCTAssertEqual(typeWithEdits(keys).doc, typed, keys)
        }
        // g + kar still makes a full vowel: ক্ on screen, then কই.
        e = Engine()
        _ = e.process(character: "j")
        XCTAssertEqual(e.process(character: "g")?.visible, "ক্")
        out = e.process(character: "d")!
        XCTAssertEqual(out.committed, "কই")
        XCTAssertEqual(out.visible, "")
        // Backspace takes the ্ off again.
        e = Engine()
        _ = e.process(character: "m")
        _ = e.process(character: "g")
        XCTAssertEqual(e.backspace()?.visible, "ম")
        // A ি ে ৈ typed ahead stays apart, ahead of the ক্ (ক্ে would show broken), as marked
        // text, until the consonant that finishes the cluster: রক্তে.
        for (keys, shown) in [("cjg", "\u{00A0}\u{09C7}ক্"), ("djg", "\u{00A0}\u{09BF}ক্")] {
            XCTAssertEqual(visibleAfter(keys)?.visible, shown, keys)
            XCTAssertEqual(visibleAfter(keys)?.provisional, true, keys)
        }
        XCTAssertEqual(visibleAfter("cjgk")?.visible, "ক্তে")
        XCTAssertEqual(visibleAfter("cjgk")?.provisional, false)
        for keys in ["vcjgk", "mgr", "jgd", "mgZ"] {
            XCTAssertEqual(typeWithEdits(keys).doc, type(keys), keys)
            XCTAssertFalse(typeWithEdits(keys).doc.contains("\u{00A0}"), keys)
        }
        XCTAssertEqual(type("vcjgk"), "রক্তে")
        // A lone ্ (nothing to sit on) shows on a no-break space: a key that changes nothing on
        // screen is one some apps type themselves (users got "gআমার").
        XCTAssertEqual(visibleAfter("g")?.visible, "\u{00A0}\u{09CD}")
    }

    /// A ্ typed after a finished letter shows on it at once when the letter is a consonant (ম, then
    /// g → ম্); after anything else (a space, a kar) it waits, so g f → আ shows no ্ first.
    func testLoneHasantaShowsAfterAFinishedConsonant() {
        func after(_ before: Unicode.Scalar?, _ keys: String) -> [(String, String)] {
            let e = Engine()
            return keys.map { c in
                e.textBefore = before
                let out = e.process(character: c)!
                return (out.committed, out.visible)
            }
        }
        var steps = after("ম", "gr")
        XCTAssertEqual(steps[0].1, "্")
        XCTAssertEqual(steps[1].0, "্")
        XCTAssertEqual(steps[1].1, "প")
        steps = after("ম", "gd")
        XCTAssertEqual(steps[1].0, "ই")
        XCTAssertEqual(after("\u{09DF}", "g")[0].1, "্")
        for before: Unicode.Scalar? in [" ", "া", "্", nil] {
            XCTAssertEqual(after(before, "g")[0].1, "\u{00A0}\u{09CD}", "\(String(describing: before))")
        }
        // What this key itself finished counts: কা then g shows ্ on its own.
        let e = Engine()
        _ = e.process(character: "j")
        _ = e.process(character: "f")
        e.textBefore = "ম"
        let out = e.process(character: "g")!
        XCTAssertEqual(out.committed, "কা")
        XCTAssertEqual(out.visible, "\u{00A0}\u{09CD}")
    }

    /// A ্ pressed by mistake before a kar or ং ঃ ঁ is left out instead of typing a broken letter
    /// (ক্েং with a dotted circle). Where ্ can stand (ক্, ক্ত) nothing changes.
    func testStrayHasantaIsLeftOut() {
        for (keys, text) in [("cjgQ", "কেং"), ("jgAf", "র্কা"), ("jgQ", "কং"), ("jcgQ", "কেং"), ("jgAc", "র্কে"),
                             ("cjg", "কে"), ("djg", "কি"), ("jg", "ক্"), ("cjgk", "ক্তে"), ("jgAk", "র্ক্ত"),
                             ("jgd", "কই"), ("jgg", "ক্\u{200C}")] {
            XCTAssertEqual(type(keys), text, keys)
        }
    }

    /// What follows a ি ে ৈ typed ahead, before its consonant, shows too: c f → ো, c Q → েং.
    func testWhatFollowsKarAheadShows() {
        for (keys, shown) in [("cf", "\u{00A0}\u{09CB}"), ("cX", "\u{00A0}\u{09CC}"), ("cQ", "\u{00A0}\u{09C7}\u{0982}"),
                              ("ds", "\u{00A0}\u{09BF}\u{09C1}"), ("c&", "\u{00A0}\u{09C7}\u{0981}")] {
            let e = Engine()
            var last: Output?
            for ch in keys { last = e.process(character: ch) }
            XCTAssertEqual(last?.visible, shown, keys)
            XCTAssertEqual(last?.provisional, true, keys)
        }
        // The consonant still takes the kar when it comes straight after it.
        let e = Engine()
        _ = e.process(character: "c")
        XCTAssertEqual(e.process(character: "j")?.visible, "কে")
        XCTAssertEqual(e.process(character: "f")?.visible, "কো")
        // And what is typed is what it always was, with no rewrite and no space left behind.
        for keys in ["cf", "cfj", "cQ", "cQj", "cfcj", "cjf"] {
            let typed = typeWithEdits(keys)
            XCTAssertEqual(typed.doc, type(keys), keys)
            XCTAssertEqual(typed.rewrites, 0, keys)
            XCTAssertFalse(typed.doc.contains("\u{00A0}"), keys)
        }
    }

    /// Every mix of up to five keys: whatever has been typed is on screen, never hidden. Only a
    /// lone ্ (g, which may still become a full vowel) waits for the next key.
    func testNothingTypedStaysHidden() {
        // Consonants, kars before and after, ্, ফলা, রেফ, signs, অ and a literal.
        let keys: [Character] = ["j", "i", "v", "c", "d", "C", "f", "s", "x", "X", "g", "z", "Z", "A", "Q", "&", "F", "G"]
        var typed = ""
        func walk(_ engine: Engine, depth: Int) {
            guard depth > 0 else { return }
            for key in keys {
                let e = engine.copy()
                typed.append(key)
                let out = e.process(character: key)!
                let loneHasanta = out.display == "\u{09CD}"
                XCTAssertTrue(!out.visible.isEmpty || out.display.isEmpty || loneHasanta,
                              "\(typed): \(out.display) is being typed but nothing shows")
                walk(e, depth: depth - 1)
                typed.removeLast()
            }
        }
        walk(Engine(), depth: 5)
    }

    /// A ি ে ৈ pressed once after a consonant shows at once, apart, on a no-break space: the next
    /// key decides whether it joins that consonant (j c c → কে) or the next one (হরেক).
    func testWaitingKarShowsApart() {
        let e = Engine()
        _ = e.process(character: "i")
        XCTAssertEqual(e.process(character: "v")?.committed, "হ")
        var out = e.process(character: "c")!
        XCTAssertEqual(out.committed, "")
        XCTAssertEqual(out.visible, "র\u{00A0}\u{09C7}")
        XCTAssertTrue(out.provisional)
        out = e.process(character: "j")!
        XCTAssertEqual(out.committed, "র")
        XCTAssertEqual(out.visible, "কে")
        XCTAssertFalse(out.provisional)
        for (keys, shown) in [("jd", "ক\u{00A0}\u{09BF}"), ("jC", "ক\u{00A0}\u{09C8}"), ("jgkc", "ক্ত\u{00A0}\u{09C7}")] {
            let e = Engine()
            var last: Output?
            for ch in keys { last = e.process(character: ch) }
            XCTAssertEqual(last?.visible, shown, keys)
            XCTAssertEqual(last?.provisional, true, keys)
        }
        // Pressed again, it joins the consonant; finished there, it is র + ে (no space typed).
        let again = Engine()
        _ = again.process(character: "j")
        _ = again.process(character: "c")
        out = again.process(character: "c")!
        XCTAssertEqual(out.visible, "কে")
        XCTAssertFalse(out.provisional)
        let done = Engine()
        _ = done.process(character: "v")
        _ = done.process(character: "c")
        XCTAssertEqual(done.commit().committed, "রে")
        // Backspace takes it off again.
        let back = Engine()
        _ = back.process(character: "j")
        _ = back.process(character: "c")
        out = back.backspace()!
        XCTAssertEqual(out.visible, "ক")
        XCTAssertFalse(out.provisional)
    }

    /// The early kar is marked text, never typed into the document: the words still need no
    /// rewrite, and nothing of the space is left behind.
    func testKarAheadNeverRewrites() {
        for (keys, expected) in [("cj", "কে"), ("dj", "কি"), ("Cj", "কৈ"), ("jfcV", "কালে"), ("c", "\u{09C7}"),
                                 ("cc", "\u{09C7}\u{09C7}"), ("c⌫", ""), ("c⌫j", "ক"), ("hfQVfclM", "বাংলাদেশ"),
                                 // pressed once after a consonant
                                 ("ivcj", "হরকে"), ("icvj", "হরেক"), ("iWc", "হয়ে"), ("vc", "রে"), ("jcc", "কে"), ("jcV", "কলে"),
                                 ("jdh", "কবি"), ("jCh", "কবৈ"), ("jc⌫", "ক"), ("icccvm", "হেরেম")] {
            let typed = typeWithEdits(keys)
            XCTAssertEqual(typed.doc, expected, keys)
            XCTAssertEqual(typed.rewrites, 0, keys)
            XCTAssertFalse(typed.doc.contains("\u{00A0}"), keys)
        }
    }

    /// অ (Shift+F) is on screen as soon as it is typed, not only after the next key; an f still
    /// makes it আ.
    func testAShowsAtOnce() {
        var e = Engine()
        var out = e.process(character: "F")!
        XCTAssertEqual(out.committed, "")
        XCTAssertEqual(out.visible, "অ")
        out = e.process(character: "f")!
        XCTAssertEqual(out.committed, "আ")
        XCTAssertEqual(out.visible, "")
        e = Engine()
        _ = e.process(character: "F")
        out = e.process(character: "j")!
        XCTAssertEqual(out.committed, "অ")
        XCTAssertEqual(out.visible, "ক")
    }

    func testNonBijoyKeysReturnNil() {
        let e = Engine()
        XCTAssertNil(e.process(character: " "))
        XCTAssertNil(e.process(character: "!"))
        XCTAssertNil(e.process(character: "\n"))
    }

    /// These must never rewrite text already on screen, so they work in editors that ignore
    /// rewrites (Facebook, Messenger…).
    func testCommonSpellingsNeedNoRewrite() {
        let words = [
            "Ofcnv",        // ঘাসের
            "cjf", "jcf", "jx", "cjX", "jcX", "jX",  // কো কৌ
            "dj", "jd", "cj", "jc", "Cj",
            "dhuW", "hduW",  // বিজয়
            "hfQVfclM", "hfQVflcM",  // বাংলাদেশ
            "gd", "gx",
            "cnf&", "jVcu", "mbc",
            "crX&Yfcbf",  // পৌঁছানো
            "gfmfv ncfbfv hfQVf",
            "vgm", "jgkd", "ugug", "ugughV",  // র্ম ক্তি, juktakkhor in Unicode order
        ]
        do {
            for w in words {
                XCTAssertEqual(typeWithEdits(w).rewrites, 0, "\(w) → \(typeWithEdits(w).doc)")
            }
        }
        for w in ["jgNcckz", "jgkdd", "LbZhfl", "icccvm", "iccvccm", "nddjddm", "jCCjCC", "hdduW", "Ofnccv"] {  // double press
            XCTAssertEqual(typeWithEdits(w).rewrites, 0, "\(w) → \(typeWithEdits(w).doc)")
        }
    }

    func testRephAndLateJuktakkharStillRewrite() {
        XCTAssertEqual(typeWithEdits("mA").rewrites, 1)
        XCTAssertEqual(typeWithEdits("mA").doc, "র্ম")
        XCTAssertEqual(typeWithEdits("djgk").doc, "ক্তি")
    }

    /// The ্ after a consonant is on screen at once (j g → ক্), so a d that makes it ই takes the ্
    /// back with one rewrite: j g d → কই, h g d → বই. By design since 2026-11-25 (m g → ম্); the
    /// final text is the same, and an editor that ignores rewrites is detected and switched to
    /// marked text.
    func testConsonantThenIRewritesOnce() {
        for (keys, word) in [("jgd", "কই"), ("hgd", "বই"), ("mgd", "মই")] {
            XCTAssertEqual(typeWithEdits(keys).rewrites, 1, keys)
            XCTAssertEqual(typeWithEdits(keys).doc, word, keys)
        }
    }

    /// অ is on screen as soon as Shift+F is typed, so f turns it into আ with one rewrite
    /// (checked by hand in Facebook and Messenger).
    func testAToAaRewritesOnce() {
        XCTAssertEqual(typeWithEdits("Ff").rewrites, 1)
        XCTAssertEqual(typeWithEdits("Ff").doc, "আ")
        XCTAssertEqual(typeWithEdits("Ffmd").rewrites, 1)
        XCTAssertEqual(typeWithEdits("Ffmd").doc, "আমি")
    }

    func testTextDiff() {
        XCTAssertEqual(TextDiff.edit(from: "কে", to: "কো"), .init(deleted: "", inserted: "\u{09BE}"))
        XCTAssertEqual(TextDiff.edit(from: "কে", to: "কৌ"), .init(deleted: "", inserted: "\u{09D7}"))
        XCTAssertEqual(TextDiff.edit(from: "কে", to: "কো\u{09DF}").inserted.unicodeScalars.last, "\u{09DF}")
        XCTAssertEqual(TextDiff.edit(from: "\u{09BF}", to: "কি"), .init(deleted: "\u{09BF}", inserted: "কি"))
        XCTAssertEqual(TextDiff.edit(from: "ক", to: "কা"), .init(deleted: "", inserted: "\u{09BE}"))
        XCTAssertEqual(TextDiff.edit(from: "ম", to: "র্ম"), .init(deleted: "ম", inserted: "র্ম"))
    }
}
