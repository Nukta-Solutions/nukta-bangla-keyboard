"""The settings window (nukta_bangla/settings_window.py) without GTK: what it writes, which layout it
shows, its words. The window itself needs a desktop; its widgets are not tested here."""

import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from nukta_bangla import settings_window as window  # noqa: E402
from nukta_bangla.settings import Settings  # noqa: E402


class SettersTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.path = os.path.join(self.directory.name, "settings.json")

    def tearDown(self):
        self.directory.cleanup()

    def test_each_setting_is_written_and_the_rest_of_the_file_kept(self):
        with open(self.path, "w", encoding="utf-8") as handle:
            json.dump({"futureKey": 7, "emoji": True}, handle)
        s = Settings(self.path)
        s.set_typing_mode("smart")
        s.set_autocorrect(False)
        s.set_emoji(False)
        s.set_english_word(False)
        s.set_colon_is_bisarga(True)
        s.set_popup_direction("vertical")
        again = Settings(self.path)
        self.assertEqual(again.typing_mode, "smart")
        self.assertFalse(again.autocorrect)
        self.assertFalse(again.emoji)
        self.assertFalse(again.english_word)
        self.assertTrue(again.colon_is_bisarga)
        self.assertEqual(again.popup_direction, "vertical")
        with open(self.path, encoding="utf-8") as handle:
            self.assertEqual(json.load(handle)["futureKey"], 7)

    def test_unknown_choices_are_not_written(self):
        s = Settings(self.path)
        s.set_typing_mode("fast")
        s.set_popup_direction("diagonal")
        self.assertFalse(os.path.exists(self.path))
        self.assertEqual(s.typing_mode, "phoneticFirst")


class WhatItShowsTest(unittest.TestCase):
    def test_the_layout_is_a_setting_phonetic_until_another_is_picked(self):
        with tempfile.TemporaryDirectory() as directory:
            s = Settings(os.path.join(directory, "settings.json"))
            self.assertEqual(s.layout, "phonetic")
            self.assertFalse(s.layout_saved())
            s.set_layout("bijoy")
            s.set_layout("probhat")                  # not one of ours: not written
            self.assertEqual(Settings(s.path).layout, "bijoy")
            self.assertTrue(s.layout_saved())

    def test_counts_in_bangla_or_nothing(self):
        self.assertEqual(window.count_text(0, "এখনো একটাও নেই।", "টা আছে।"), "এখনো একটাও নেই।")
        self.assertEqual(window.count_text(12, "এখনো একটাও নেই।", "টা আছে।"), "১২টা আছে।")
        self.assertEqual(window.count_text(None, "এখনো একটাও নেই।", "টা আছে।"), "")

    def test_the_check_says_what_it_found(self):
        self.assertTrue(window.check_text(window.IDLE)[0].startswith("এখন ভার্সন "))
        self.assertEqual(window.check_text(window.LATEST)[0], "এটাই নতুন ভার্সন।")
        self.assertEqual(window.check_text(window.FOUND)[0], "নতুন ভার্সন এসেছে।")

    def test_the_usage_switch_says_what_it_is_for(self):
        self.assertEqual(window.USAGE_DETAIL,
                         "ক্র্যাশ রিপোর্ট, ব্যবহারের পরিসংখ্যান চালু থাকলে কিবোর্ডটিকে আরও উন্নত করা যায়।")

    def test_about_credits_riti_only_with_phonetic(self):
        from nukta_bangla import about_window
        self.assertEqual(about_window.credits(False), [])     # Linux ships no font of its own
        self.assertEqual([c[1] for c in about_window.credits(True)], ["riti · OpenBangla"])

    def test_the_same_modes_as_macos_and_windows(self):
        self.assertEqual([m[0] for m in window.MODES], ["phoneticFirst", "smart", "phoneticOnly"])

    def test_no_avro_in_what_it_shows(self):
        from nukta_bangla import about_window
        texts = [t for mode in window.MODES for t in mode[1:]] + [k[1] for k in window.KEYS]
        texts += [window.USAGE_DETAIL, window.FOOT, about_window.TAGLINE]
        texts += [t for row in about_window.credits(True) for t in row]
        for text in texts:
            self.assertNotIn("অভ্র", text)
            self.assertNotIn("Avro", text)


if __name__ == "__main__":
    unittest.main()
