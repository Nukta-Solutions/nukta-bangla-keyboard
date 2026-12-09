"""Keystrokes → exact Unicode, ported from Tests/NuktaEngineTests/EngineTests.swift.

The same corpus runs against the macOS engine, so a change that makes the two platforms type
differently fails here. Run with: python3 -m unittest discover -s linux/tests
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from nukta_bangla.engine import Engine  # noqa: E402


def type_keys(keys):
    """Types `keys` the way an application sees it. `⌫` means backspace."""
    engine = Engine()
    doc = ""
    for ch in keys:
        if ch == "⌫":
            if engine.backspace() is None and doc:
                doc = doc[:-1]
            continue
        out = engine.process_character(ch)
        if out is not None:
            doc += out.committed
        else:
            doc += engine.commit().committed + ch
    return doc + engine.commit().committed


def names(text):
    return " ".join("U+%04X" % ord(c) for c in text)


CASES = [
    # basic kar + reordering of pre-base kars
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
    # juktakkhor
    ("djgk", "ক্তি"),
    ("jgN", "ক্ষ"),
    ("ngkz", "স্ত্র"),
    ("cjgNkz", "ক্ষেত্র"),
    ("nQngjadk", "সংস্কৃতি"),
    ("gsugughV", "উজ্জ্বল"),
    ("ug", "জ্"),
    ("jgg", "ক্‌"),
    ("uIf", "জঞা"),
    ("ugIfb", "জ্ঞান"),
    ("dhugIfb", "বিজ্ঞান"),
    ("jaNgB", "কৃষ্ণ"),
    ("nmgmfb", "সম্মান"),
    ("LbZhfl", "ধন্যবাদ"),
    ("rvDjgNf", "পরীক্ষা"),
    ("cMzdB", "শ্রেণি"),
    ("cmgr", "ম্পে"),
    # phala
    ("ozfm", "গ্রাম"),
    ("dhlZfVW", "বিদ্যালয়"),
    ("hZfQj", "ব্যাংক"),
    ("gCjZ", "ঐক্য"),
    ("vZfh", "র‍্যাব"),
    # A phala after a kar still joins the consonant: ্য/্র then ু, or ু then ্য/্র.
    ("tZsv", "ট্যুর"),
    ("tsZv", "ট্যুর"),
    ("jsz", "ক্রু"),
    ("ozfm", "গ্রাম"),
    ("ofzm", "গ্রাম"),
    ("cjfZ", "ক্যো"),
    # After ং ঃ ঁ or a visible hasanta it doesn't: those end the syllable.
    ("jQZ", "কং্য"),
    # reph
    ("mA", "র্ম"),
    ("jmA", "কর্ম"),
    ("djA", "র্কি"),
    ("FKA", "অর্থ"),
    ("jkAarjgN", "কর্তৃপক্ষ"),
    ("gSLghA", "ঊর্ধ্ব"),
    # independent vowels
    ("gf", "আ"), ("gd", "ই"), ("gD", "ঈ"), ("gs", "উ"), ("gS", "ঊ"),
    ("ga", "ঋ"), ("gc", "এ"), ("gC", "ঐ"), ("gX", "ঔ"), ("F", "অ"), ("gx", "ও"), ("x", "ো"),
    ("jgd", "কই"),
    ("gXNL", "ঔষধ"),
    ("gaB", "ঋণ"),
    ("gDl", "ঈদ"),
    ("gxcj", "ওকে"),
    # x after a consonant → ো
    ("jx", "কো"),
    ("jxb", "কোন"),
    ("Hfvx", "ভারো"),
    ("jx&", "কোঁ"),
    ("mAx", "র্মো"),
    ("ozx", "গ্রো"),
    ("jgx", "কও"),
    ("j gx", "ক ও"),
    ("j x", "ক ো"),
    ("cjx", "কো"),
    ("jx⌫", "ক"),
    # X after a consonant → ৌ
    ("jX", "কৌ"),
    ("cjX", "কৌ"),
    ("mXn", "মৌস"),
    ("ozX", "গ্রৌ"),
    # signs
    ("hfQVf", "বাংলা"),
    ("yf&l", "চাঁদ"),
    ("cjf&", "কোঁ"),
    ("crX&Yfcbf", "পৌঁছানো"),
    ("j|", "কঃ"),
    ("iTf\\", "হঠাৎ"),
    # words and sentences
    ("gfmfv ncfbfv hfQVf", "আমার সোনার বাংলা"),
    ("hfQVfclM", "বাংলাদেশ"),
    ("mfbsN", "মানুষ"),
    ("HfcVfhfnf", "ভালোবাসা"),
    ("gfmd hfQVf dVdJ|", "আমি বাংলা লিখিঃ"),
    ("gfmd hfQVf dVdJG", "আমি বাংলা লিখি।"),
    # digits and symbols
    ("123", "১২৩"),
    ("$100", "৳১০০"),
    ("j, K.", "ক, থ."),
    ("gfmd .", "আমি ."),
    # F f → আ
    ("Ff", "আ"),
    ("Ffm", "আম"),
    ("FfmfV", "আমাল"),
    ("Ffmfv ncfbfv", "আমার সোনার"),
    ("Fj", "অক"),
    ("FF", "অঅ"),
    ("F ", "অ "),
    # a kar with nothing to attach to is kept, not lost
    ("f", "া"),
    ("d", "ি"),
    ("d ", "ি "),
    ("A", "র্"),
    ("Aj", "র্ক"),
]

# Mixed (default), as in Avro 4.5.1's Bijoy layout: a kar pressed once waits for the next
# consonant (classic); pressed twice right after a consonant, it attaches to that consonant.
MIXED_CASES = [
    # হেরেম, three ways
    ("cicvm", "হেরেম"),
    ("icccvm", "হেরেম"),
    ("iccvccm", "হেরেম"),
    # সিকিম, three ways
    ("dndjm", "সিকিম"),
    ("ndddjm", "সিকিম"),
    ("nddjddm", "সিকিম"),
    # কৈকৈ, two ways
    ("CjCj", "কৈকৈ"),
    ("jCCjCC", "কৈকৈ"),
    # বিজয়
    ("dhuW", "বিজয়"),
    ("hdduW", "বিজয়"),
    ("hduW", "বজিয়"),       # single press waits for জ
    # দেহের, typed classic or with double presses
    ("clciv", "দেহের"), ("cliccv", "দেহের"), ("lcciccv", "দেহের"),
    # ঘাসের
    ("Ofcnv", "ঘাসের"),
    ("Ofnccv", "ঘাসের"),
    # কো / কৌ / কি / কে / কৈ
    ("cjf", "কো"), ("jx", "কো"), ("jccf", "কো"), ("jcf", "কো"), ("cjx", "কো"),
    ("cjX", "কৌ"), ("jX", "কৌ"), ("jccX", "কৌ"),
    ("dj", "কি"), ("jdd", "কি"), ("jd", "কি"),
    ("cj", "কে"), ("jcc", "কে"), ("jc", "কে"),
    ("Cj", "কৈ"), ("jCC", "কৈ"),
    # single press mid-word waits for the next consonant, double press attaches
    ("jcVu", "কলেজ"), ("jVccu", "কলেজ"), ("jccVu", "কেলজ"),
    ("mcb", "মনে"), ("mbcc", "মনে"), ("mbc", "মনে"),
    ("hfQVfclM", "বাংলাদেশ"), ("hfQVflccM", "বাংলাদেশ"),
    # juktakkhor
    ("djgk", "ক্তি"), ("jgkdd", "ক্তি"), ("jgkd", "ক্তি"),
    ("cjgNkz", "ক্ষেত্র"), ("jgNcckz", "ক্ষেত্র"),
    ("cMzdB", "শ্রেণি"), ("MzccdB", "শ্রেণি"), ("MzccBdd", "শ্রেণি"),
    ("dhlZfVW", "বিদ্যালয়"), ("hddlZfVW", "বিদ্যালয়"),
    ("LbZhfl", "ধন্যবাদ"),
    # reph
    ("jAd", "র্কি"), ("jAdd", "র্কি"), ("jddA", "র্কি"), ("djA", "র্কি"), ("vgjd", "র্কি"),
    ("mAx", "র্মো"), ("mxA", "র্মো"),
    # other
    ("gfmd", "আমি"), ("gfmdd", "আমি"),
    ("jgd", "কই"),
    ("jcc&", "কেঁ"), ("jc&", "কেঁ"),
    ("d", "ি"),
    ("d ", "ি "),
    ("jcc⌫", "ক"),
    ("jc⌫", "ক"),
    ("hd⌫u", "বজ"),
    ("hdd⌫u", "বজ"),
]


class EngineTests(unittest.TestCase):
    def test_words(self):
        for keys, expected in CASES:
            got = type_keys(keys)
            self.assertEqual(names(got), names(expected), f"keys: {keys} → {got}, expected {expected}")

    def test_mixed_mode(self):
        for keys, expected in MIXED_CASES:
            got = type_keys(keys)
            self.assertEqual(names(got), names(expected), f"keys: {keys} → {got}, expected {expected}")

    def test_backspace_undoes_keystrokes(self):
        self.assertEqual(type_keys("djgk⌫⌫"), "কি")
        self.assertEqual(type_keys("djA⌫"), "কি")
        self.assertEqual(type_keys("cjf⌫"), "কে")
        self.assertEqual(type_keys("jf⌫"), "ক")
        self.assertEqual(type_keys("dj⌫j"), "কি")
        self.assertEqual(type_keys("jf ⌫"), "কা")   # committed text: app-style delete
        self.assertEqual(type_keys("gf⌫"), "")
        self.assertEqual(type_keys("F⌫"), "")       # full vowel is committed; app deletes it

    def test_display_while_composing(self):
        e = Engine()
        self.assertEqual(e.process_character("d").display, "ি")
        self.assertEqual(e.process_character("j").display, "কি")
        # The ্ waits for its consonant; ি can't follow it, so the whole syllable reads কি meanwhile.
        self.assertEqual(e.process_character("g").display, "কি")
        self.assertEqual(e.process_character("k").display, "ক্তি")
        nxt = e.process_character("h")
        self.assertEqual(nxt.committed, "ক্তি")
        self.assertEqual(nxt.display, "ব")

    def test_hasanta_shows_at_once(self):
        # The ্ after a consonant is in the preedit at once (m g → ম্), so it is clear the next
        # consonant joins it. What is typed doesn't change.
        def visible_after(keys):
            e = Engine()
            return [e.process_character(c) for c in keys][-1].visible

        self.assertEqual(visible_after("mg"), "ম্")
        self.assertEqual(visible_after("mgr"), "ম্প")
        self.assertEqual(visible_after("jAg"), "র্ক্")
        self.assertEqual(visible_after("mgZ"), "ম্য")
        # g + kar still makes a full vowel: ক্ in the preedit, then কই.
        e = Engine()
        e.process_character("j")
        self.assertEqual(e.process_character("g").visible, "ক্")
        out = e.process_character("d")
        self.assertEqual((out.committed, out.visible), ("কই", ""))
        # Backspace takes the ্ off again.
        e = Engine()
        e.process_character("m")
        e.process_character("g")
        self.assertEqual(e.backspace().visible, "ম")
        # A ি ে ৈ typed ahead stays apart, ahead of the ক্ (ক্ে would show broken), until the
        # consonant that finishes the cluster: রক্তে.
        self.assertEqual(visible_after("cjg"), "\N{NO-BREAK SPACE}েক্")
        self.assertEqual(visible_after("djg"), "\N{NO-BREAK SPACE}িক্")
        self.assertEqual(visible_after("cjgk"), "ক্তে")
        self.assertEqual(type_keys("vcjgk"), "রক্তে")
        # A lone ্ (nothing to sit on) shows on a no-break space: a key that changes nothing on
        # screen is one some applications type themselves (users got "gআমার").
        self.assertEqual(visible_after("g"), "\N{NO-BREAK SPACE}্")

    def test_backspace_after_visible_hasanta(self):
        # g pressed twice by mistake (ম্‌), then backspace: the ম comes back, and g makes ম্ again.
        e = Engine()
        for c in "mgg":
            out = e.process_character(c)
        self.assertEqual((out.committed, out.visible), ("", "ম্‌"))
        self.assertEqual(e.backspace().visible, "ম")
        self.assertEqual(e.process_character("g").visible, "ম্")
        self.assertEqual(e.process_character("r").visible, "ম্প")
        # What is typed after g g is what it always was.
        for keys, typed in (("mggr", "ম্‌প"), ("mggf", "ম্‌া"), ("mggA", "ম্‌র্"), ("mggQ", "ম্‌ং"),
                            ("mggc", "ম্‌ে"), ("mgg", "ম্‌")):
            self.assertEqual(type_keys(keys), typed, keys)

    def test_lone_hasanta_shows_after_a_finished_consonant(self):
        # ম in the application, then g: the ্ shows at once (ম্), and ম + ্ + প is typed.
        def after(before, keys):
            e = Engine()
            steps = []
            for c in keys:
                e.set_text_before(before)
                out = e.process_character(c)
                steps.append((out.committed, out.visible))
            return steps
        self.assertEqual(after("ম", "gr"), [("", "্"), ("্", "প")])
        # g + kar still makes the full vowel.
        self.assertEqual(after("ম", "gd")[1], ("ই", ""))
        self.assertEqual(after("য়", "g")[0][1], "্")
        # After a space, a kar, ্ or nothing known, it shows on its own.
        for before in (" ", "া", "্", None):
            self.assertEqual(after(before, "g")[0][1], "\N{NO-BREAK SPACE}্", before)
        # What this key itself finished counts: কা then g shows ্ on its own.
        e = Engine()
        e.process_character("j")
        e.process_character("f")
        e.set_text_before("ম")
        out = e.process_character("g")
        self.assertEqual((out.committed, out.visible), ("কা", "\N{NO-BREAK SPACE}্"))

    def test_stray_hasanta_is_left_out(self):
        # A ্ pressed by mistake before a kar or ং ঃ ঁ is left out instead of typing a broken
        # letter (ক্েং with a dotted circle). Where ্ can stand (ক্, ক্ত) nothing changes.
        for keys, text in (("cjgQ", "কেং"), ("jgAf", "র্কা"), ("jgQ", "কং"), ("jcgQ", "কেং"), ("jgAc", "র্কে"),
                           ("cjg", "কে"), ("djg", "কি"), ("jg", "ক্"), ("cjgk", "ক্তে"), ("jgAk", "র্ক্ত"),
                           ("jgd", "কই"), ("jgg", "ক্\N{ZERO WIDTH NON-JOINER}")):
            self.assertEqual(type_keys(keys), text, keys)

    def test_a_shows_at_once(self):
        # অ (Shift+F) is on screen as soon as it is typed; an f still makes it আ.
        e = Engine()
        out = e.process_character("F")
        self.assertEqual((out.committed, out.visible), ("", "অ"))
        out = e.process_character("f")
        self.assertEqual((out.committed, out.visible), ("আ", ""))
        e = Engine()
        e.process_character("F")
        out = e.process_character("j")
        self.assertEqual((out.committed, out.visible), ("অ", "ক"))

    def test_non_bijoy_keys_return_none(self):
        e = Engine()
        self.assertIsNone(e.process_character(" "))
        self.assertIsNone(e.process_character("!"))
        self.assertIsNone(e.process_character("\n"))

    def test_commit_is_idempotent(self):
        e = Engine()
        e.process_character("j")
        self.assertEqual(e.commit().committed, "ক")
        self.assertEqual(e.commit().committed, "")
        self.assertFalse(e.is_composing)


if __name__ == "__main__":
    unittest.main()
