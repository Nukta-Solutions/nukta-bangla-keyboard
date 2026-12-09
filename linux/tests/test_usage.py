"""The usage ping: exactly the server's six fields, no key counts, nothing while it is off."""

import json
import os
import re
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from nukta_bangla import usage  # noqa: E402
from nukta_bangla.settings import Settings  # noqa: E402
from nukta_bangla.usage import DAY, Pinger, State  # noqa: E402

PING_KEYS = {"id", "platform", "version", "os", "arch", "layout"}
INSTALL_KEYS = {"id", "platform", "version", "os", "arch", "upgrade"}
# The server's checks (nukta-bangla-stats, src/validate.ts).
UUID_V4 = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$", re.I)
VERSION = re.compile(r"^\d{1,4}\.\d{1,4}\.\d{1,4}$")
OS = re.compile(r"^[A-Za-z0-9 ._()+-]{1,64}$")


class Recorder:
    """Stands in for the network: keeps what would be sent, answers as told."""

    def __init__(self, ok=True):
        self.ok = ok
        self.sent = []

    def __call__(self, body):
        self.sent.append(json.loads(json.dumps(body)))
        return self.ok


class UsageTestCase(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.mkdtemp()
        self.state_path = os.path.join(self.directory, "usage.json")
        self.settings_path = os.path.join(self.directory, "settings.json")
        self.pinger = Pinger(self.state_path, self.settings_path)

    def ping(self, now, ok=True):
        send = Recorder(ok)
        self.pinger.ping_if_due(now=now, send=send, background=False)
        return send.sent


class PingBodyTests(UsageTestCase):
    def test_the_ping_has_exactly_the_servers_six_fields_in_their_shapes(self):
        self.pinger.focus_in("phonetic")
        sent = self.ping(1_000_000)
        self.assertEqual(len(sent), 1)
        body = sent[0]
        self.assertEqual(set(body), PING_KEYS)       # no key counts, nor anything else
        self.assertRegex(body["id"], UUID_V4)
        self.assertEqual(body["platform"], "linux")
        self.assertRegex(body["version"], VERSION)
        self.assertRegex(body["os"], OS)
        self.assertIn(body["arch"], ("x86_64", "arm64"))
        self.assertEqual(body["layout"], "phonetic")    # the layout that last had the focus

    def test_processors(self):
        self.assertEqual(usage.arch("x86_64"), "x86_64")
        self.assertEqual(usage.arch("AMD64"), "x86_64")
        self.assertEqual(usage.arch("aarch64"), "arm64")
        self.assertIsNone(usage.arch("riscv64"))
        self.assertIsNone(usage.ping_body("x", "bijoy", os_text="Linux", machine="i686"))
        self.assertEqual(set(usage.ping_body("x", "bijoy", os_text="Linux", machine="x86_64")), PING_KEYS)

    def test_the_id_is_made_once_and_kept(self):
        self.ping(1_000_000)
        first = State(self.state_path).id
        self.assertRegex(first, UUID_V4)
        sent = self.ping(1_000_000 + DAY)
        self.assertEqual(sent[0]["id"], first)

    def test_counts_an_older_build_kept_are_dropped(self):
        with open(self.state_path, "w") as handle:
            json.dump({"lastPing": 0, "layout": "bijoy", "bijoyKeys": 1520, "phoneticKeys": 30}, handle)
        sent = self.ping(1_000_000)
        self.assertEqual(set(sent[0]), PING_KEYS)
        with open(self.state_path) as handle:
            self.assertEqual(set(json.load(handle)), {"id", "lastPing", "layout"})


class OsTests(unittest.TestCase):
    def test_keeps_only_what_the_server_accepts(self):
        self.assertEqual(usage.clean_os('Debian GNU/Linux "12" (bookworm)'),
                         "Debian GNULinux 12 (bookworm)")
        self.assertEqual(usage.clean_os("ঠিক না 1.0"), "1.0")
        self.assertEqual(len(usage.clean_os("a" * 100)), 64)
        self.assertEqual(usage.clean_os("  Fedora   Linux  "), "Fedora Linux")

    def test_reads_the_distro_name_and_version(self):
        path = os.path.join(tempfile.mkdtemp(), "os-release")
        with open(path, "w") as handle:
            handle.write('NAME="Ubuntu"\nVERSION="24.04.1 LTS (Noble Numbat)"\nVERSION_ID="24.04"\n'
                         "PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\n")
        self.assertEqual(usage.os_name(path), "Ubuntu 24.04")

    def test_without_os_release_the_kernel_is_sent(self):
        name = usage.os_name("/nonexistent/os-release")
        self.assertRegex(name, OS)


class ScheduleTests(UsageTestCase):
    def test_at_most_one_ping_a_day(self):
        self.assertEqual(len(self.ping(1_000_000)), 1)
        self.assertEqual(self.ping(1_000_000 + DAY - 1), [])
        self.assertEqual(len(self.ping(1_000_000 + DAY)), 1)

    def test_a_failed_ping_waits_a_day(self):
        self.assertEqual(len(self.ping(1_000_000, ok=False)), 1)
        self.assertEqual(self.ping(1_000_000 + 60), [])
        self.assertEqual(len(self.ping(1_000_000 + DAY)), 1)


class OffTests(UsageTestCase):
    def test_nothing_is_sent_while_off(self):
        Settings(self.settings_path).set_send_usage_stats(False)
        self.pinger.set_enabled(False)
        self.pinger.focus_in("bijoy")
        self.assertEqual(self.ping(1_000_000), [])
        self.assertFalse(os.path.exists(self.state_path))

    def test_the_setting_is_read_again_on_focus(self):
        Settings(self.settings_path).set_send_usage_stats(False)
        self.pinger.focus_in("bijoy")
        self.assertEqual(self.ping(1_000_000), [])
        Settings(self.settings_path).set_send_usage_stats(True)
        self.pinger.focus_in("bijoy")
        self.assertEqual(len(self.ping(1_000_000)), 1)



class InstallTests(UsageTestCase):
    def install(self, ok=True, earlier=False):
        send = Recorder(ok)
        self.pinger.install_if_due(send=send, background=False, earlier=earlier)
        return send.sent

    def test_the_signal_has_exactly_the_servers_six_fields_in_their_shapes(self):
        sent = self.install()
        self.assertEqual(len(sent), 1)
        body = sent[0]
        self.assertEqual(set(body), INSTALL_KEYS)
        self.assertRegex(body["id"], UUID_V4)
        self.assertEqual(body["platform"], "linux")
        self.assertRegex(body["version"], VERSION)
        self.assertRegex(body["os"], OS)
        self.assertIn(body["arch"], ("x86_64", "arm64"))
        self.assertIs(body["upgrade"], False)
        self.assertIsNone(usage.install_body("x", False, os_text="Linux", machine="i686"))

    def test_it_goes_once(self):
        self.assertEqual(len(self.install()), 1)
        self.assertEqual(self.install(), [])
        later = Recorder()    # a new process: read from usage.json
        Pinger(self.state_path, self.settings_path).install_if_due(send=later, background=False)
        self.assertEqual(later.sent, [])
        self.assertTrue(State(self.state_path).install_sent)

    def test_a_failure_is_tried_again_saying_the_same(self):
        first = self.install(ok=False, earlier=True)
        again = self.install(earlier=False)    # by now this version's own files are there
        self.assertEqual(again, first)          # same id, still an update
        self.assertIs(again[0]["upgrade"], True)
        self.assertEqual(self.install(), [])

    def test_the_ping_shares_its_id_and_keeps_the_install_state(self):
        sent = self.install()
        ping = self.ping(1_000_000)
        self.assertEqual(ping[0]["id"], sent[0]["id"])
        self.assertTrue(State(self.state_path).install_sent)

    def test_nothing_is_sent_while_off(self):
        Settings(self.settings_path).set_send_usage_stats(False)
        self.pinger.focus_in("bijoy")
        self.assertEqual(self.install(), [])
        self.assertFalse(os.path.exists(self.state_path))

    def test_an_older_versions_files_make_it_an_update(self):
        config = os.path.join(self.directory, "config")
        os.makedirs(config)
        self.assertFalse(usage.earlier_install([config, os.path.join(self.directory, "none")]))
        with open(os.path.join(config, "usage.json"), "w") as handle:
            handle.write("{}")
        self.assertFalse(usage.earlier_install([config]))     # only ours: not an older version's
        with open(os.path.join(config, "settings.json"), "w") as handle:
            handle.write("{}")
        self.assertTrue(usage.earlier_install([config]))


if __name__ == "__main__":
    unittest.main()
