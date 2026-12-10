"""আনইন্সটল from the settings window: which uninstaller runs, the uninstall signal, and the tick."""

import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from nukta_bangla import uninstall, usage  # noqa: E402
from nukta_bangla.settings import Settings  # noqa: E402

ID = "6f1c2b9e-0a4d-4c3b-9e8f-1a2b3c4d5e6f"


class CommandTest(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp()

    def copy(self, *parts, script=True):
        libdir = os.path.join(self.root, *parts, "share", "ibus-nukta-bangla")
        os.makedirs(libdir)
        if script:
            open(os.path.join(libdir, "uninstall.sh"), "w").close()
        return libdir

    def test_a_system_copy_asks_for_the_password(self):
        libdir = self.copy("usr")
        self.assertEqual(uninstall.command(libdir, home=os.path.join(self.root, "home"), owned=lambda path: False),
                         ["pkexec", "env", f"PREFIX={os.path.join(self.root, 'usr')}", "NUKTA_NO_FORM=1", "bash",
                          os.path.join(libdir, "uninstall.sh")])

    def test_a_user_copy_runs_without_root(self):
        home = os.path.join(self.root, "home")
        libdir = self.copy("home", ".local")
        self.assertEqual(uninstall.command(libdir, home=home, owned=lambda path: False),
                         ["env", f"PREFIX={os.path.join(home, '.local')}", "NUKTA_NO_FORM=1", "bash",
                          os.path.join(libdir, "uninstall.sh"), "--user"])

    def test_a_deb_copy_leaves_through_apt(self):
        libdir = self.copy("usr")
        self.assertEqual(uninstall.command(libdir, home=self.root, owned=lambda path: True),
                         ["pkexec", "apt-get", "remove", "-y", "nukta-bangla"])

    def test_no_uninstaller_beside_it_means_none(self):
        self.assertIsNone(uninstall.command(self.copy("usr", script=False), home=self.root))


class SignalTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.mkdtemp()
        self.state = os.path.join(self.directory, "usage.json")
        self.settings = os.path.join(self.directory, "settings.json")
        self.sent = []

    def send(self, body):
        self.sent.append(body)
        return True

    def test_the_signal_has_only_the_id_platform_and_version(self):
        with open(self.state, "w") as handle:
            json.dump({"id": ID, "lastPing": 5}, handle)
        self.assertTrue(usage.send_uninstall(self.state, self.settings, send=self.send))
        self.assertEqual(self.sent, [{"id": ID, "platform": "linux", "version": usage.current()}])

    def test_nothing_while_off(self):
        with open(self.state, "w") as handle:
            json.dump({"id": ID, "lastPing": 5}, handle)
        Settings(self.settings).set_send_usage_stats(False)
        self.assertFalse(usage.send_uninstall(self.state, self.settings, send=self.send))
        self.assertEqual(self.sent, [])

    def test_no_id_is_made_for_it(self):
        self.assertFalse(usage.send_uninstall(self.state, self.settings, send=self.send))
        self.assertEqual(self.sent, [])
        self.assertFalse(os.path.exists(self.state))


class WipeTest(unittest.TestCase):
    def test_the_tick_removes_the_settings_and_what_was_learned(self):
        root = tempfile.mkdtemp()
        config, data = os.path.join(root, "config"), os.path.join(root, "data")
        for directory in (config, data):
            os.makedirs(directory)
            open(os.path.join(directory, "x.json"), "w").close()
        uninstall.remove_data(config, data)
        self.assertFalse(os.path.exists(config))
        self.assertFalse(os.path.exists(data))


if __name__ == "__main__":
    unittest.main()
