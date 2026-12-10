"""install.sh puts the layouts in the user's input sources: what that does to the lists.

The Gio side (reading and writing the settings) needs a desktop session; linux/README.md has the
manual check. These are the rules: keep what is there, add after it, never twice, and never
touch an empty GNOME list.
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from nukta_bangla import input_sources as s  # noqa: E402

BOTH = ["nukta-bangla", "nukta-bangla-phonetic"]


class GnomeListTests(unittest.TestCase):
    def test_layouts_go_after_what_is_there(self):
        self.assertEqual(s.gnome_added([("xkb", "us"), ("xkb", "de")], BOTH),
                         [("xkb", "us"), ("xkb", "de"),
                          ("ibus", "nukta-bangla"), ("ibus", "nukta-bangla-phonetic")])

    def test_nothing_is_added_twice(self):
        sources = [("xkb", "us"), ("ibus", "nukta-bangla")]
        self.assertEqual(s.gnome_added(sources, BOTH),
                         sources + [("ibus", "nukta-bangla-phonetic")])
        self.assertIsNone(s.gnome_added(sources, ["nukta-bangla"]))

    def test_an_empty_list_is_left_alone(self):
        # GNOME types with the system layout then; adding ours alone would take it away.
        self.assertIsNone(s.gnome_added([], BOTH))

    def test_gsettings_gives_lists_not_tuples(self):
        self.assertEqual(s.gnome_added([["xkb", "us"]], ["nukta-bangla"]),
                         [("xkb", "us"), ("ibus", "nukta-bangla")])

    def test_remove_takes_out_only_ours(self):
        sources = [("xkb", "us"), ("ibus", "nukta-bangla"), ("ibus", "m17n:bn:probhat"),
                   ("ibus", "nukta-bangla-phonetic")]
        self.assertEqual(s.gnome_removed(sources, BOTH),
                         [("xkb", "us"), ("ibus", "m17n:bn:probhat")])
        self.assertIsNone(s.gnome_removed([("xkb", "us")], BOTH))


class UpgradeTests(unittest.TestCase):
    """Up to 1.0.5 phonetic typing was an input source of its own; it is one source now."""

    OLD, NEW = "nukta-bangla-phonetic", "nukta-bangla"

    def test_the_old_source_becomes_the_new_one_where_it_stood(self):
        self.assertEqual(s.gnome_replaced([("xkb", "us"), ("ibus", self.OLD), ("xkb", "de")],
                                          self.OLD, self.NEW),
                         [("xkb", "us"), ("ibus", self.NEW), ("xkb", "de")])
        self.assertEqual(s.ibus_replaced(["xkb:us::eng", self.OLD], self.OLD, self.NEW),
                         ["xkb:us::eng", self.NEW])

    def test_it_goes_if_the_new_one_is_listed_already(self):
        self.assertEqual(s.gnome_replaced([("xkb", "us"), ("ibus", self.NEW), ("ibus", self.OLD)],
                                          self.OLD, self.NEW),
                         [("xkb", "us"), ("ibus", self.NEW)])
        self.assertEqual(s.ibus_replaced([self.OLD, "xkb:us::eng", self.NEW], self.OLD, self.NEW),
                         ["xkb:us::eng", self.NEW])

    def test_a_list_without_it_is_left_alone(self):
        self.assertIsNone(s.gnome_replaced([("xkb", "us")], self.OLD, self.NEW))
        self.assertIsNone(s.ibus_replaced(["xkb:us::eng", self.NEW], self.OLD, self.NEW))


class FirstLoginTests(unittest.TestCase):
    """The .deb's once-per-user step: the old phonetic source replaced, নুকতা বাংলা added, a marker."""

    def setUp(self):
        import tempfile
        self.directory = tempfile.TemporaryDirectory()
        self.marker = os.path.join(self.directory.name, "nukta-bangla", s.MARKER)
        self.calls = []

    def tearDown(self):
        self.directory.cleanup()

    def change(self, result):
        def change(action, engines):
            self.calls.append((action, engines))
            return result
        return change

    def test_it_replaces_then_adds_and_leaves_the_marker(self):
        self.assertTrue(s.first_login("GNOME", self.marker, self.change(True)))
        self.assertEqual(self.calls, [("replace", ["nukta-bangla-phonetic", "nukta-bangla"]),
                                      ("add", ["nukta-bangla"])])
        self.assertTrue(os.path.exists(self.marker))

    def test_never_again_once_done(self):
        # A source taken out after that stays out.
        s.first_login("GNOME", self.marker, self.change(True))
        self.calls.clear()
        self.assertTrue(s.first_login("GNOME", self.marker, self.change(True)))
        self.assertEqual(self.calls, [])

    def test_tried_again_at_the_next_login_when_it_could_not_add(self):
        self.assertFalse(s.first_login("GNOME", self.marker, self.change(False)))
        self.assertFalse(os.path.exists(self.marker))


class IBusListTests(unittest.TestCase):
    def test_an_empty_list_keeps_english(self):
        self.assertEqual(s.ibus_added([], BOTH), ["xkb:us::eng"] + BOTH)

    def test_layouts_go_after_what_is_there(self):
        self.assertEqual(s.ibus_added(["xkb:de::ger"], ["nukta-bangla"]),
                         ["xkb:de::ger", "nukta-bangla"])
        self.assertIsNone(s.ibus_added(["xkb:us::eng", "nukta-bangla"], ["nukta-bangla"]))

    def test_remove(self):
        self.assertEqual(s.ibus_removed(["xkb:us::eng"] + BOTH, BOTH), ["xkb:us::eng"])
        self.assertIsNone(s.ibus_removed(["xkb:us::eng"], BOTH))


class DesktopTests(unittest.TestCase):
    def test_gnome_and_its_relatives(self):
        self.assertTrue(s.is_gnome("ubuntu:GNOME", []))
        self.assertTrue(s.is_gnome("GNOME", []))
        self.assertFalse(s.is_gnome("KDE", [("xkb", "us")]))
        self.assertFalse(s.is_gnome("XFCE", []))

    def test_unknown_desktop_goes_by_the_gnome_list(self):
        # Run through sudo the variable is gone; a GNOME list in use is the sign.
        self.assertTrue(s.is_gnome("", [("xkb", "us")]))
        self.assertFalse(s.is_gnome("", []))


if __name__ == "__main__":
    unittest.main()
