"""The usage ping: numbers only, exactly the server's eight fields, nothing while it is off."""

import json
import os
import re
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from nukta_bangla import usage  # noqa: E402
from nukta_bangla.settings import Settings  # noqa: E402
from nukta_bangla.usage import DAY, Counter, State  # noqa: E402

PING_KEYS = {"id", "platform", "version", "os", "arch", "layout", "bijoyKeys", "phoneticKeys"}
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
        self.counter = Counter(self.state_path, self.settings_path)

    def type_keys(self, layout, n):
        for _ in range(n):
            self.counter.count(layout)

    def ping(self, now, ok=True):
        send = Recorder(ok)
        self.counter.ping_if_due(now=now, send=send, background=False)
        return send.sent


class PingBodyTests(UsageTestCase):
    def test_the_ping_has_exactly_the_servers_fields_in_their_shapes(self):
        self.counter.focus_in("phonetic")
        self.type_keys("phonetic", 7)
        self.type_keys("bijoy", 3)
        sent = self.ping(1_000_000)
        self.assertEqual(len(sent), 1)
        body = sent[0]
        self.assertEqual(set(body), PING_KEYS)
        self.assertRegex(body["id"], UUID_V4)
        self.assertEqual(body["platform"], "linux")
        self.assertRegex(body["version"], VERSION)
        self.assertRegex(body["os"], OS)
        self.assertIn(body["arch"], ("x86_64", "arm64"))
        self.assertEqual(body["layout"], "bijoy")       # the last key was Bijoy's
        self.assertEqual((body["bijoyKeys"], body["phoneticKeys"]), (3, 7))

    def test_counts_are_capped_at_the_servers_ceiling(self):
        body = usage.ping_body("x", "phonetic", 5_000_000, -4, os_text="Ubuntu 24.04",
                               machine="x86_64")
        self.assertEqual((body["bijoyKeys"], body["phoneticKeys"]), (usage.MAX_KEYS, 0))

    def test_processors(self):
        self.assertEqual(usage.arch("x86_64"), "x86_64")
        self.assertEqual(usage.arch("AMD64"), "x86_64")
        self.assertEqual(usage.arch("aarch64"), "arm64")
        self.assertIsNone(usage.arch("riscv64"))
        self.assertIsNone(usage.ping_body("x", "bijoy", 0, 0, os_text="Linux", machine="i686"))

    def test_the_id_is_made_once_and_kept(self):
        self.ping(1_000_000)
        first = State(self.state_path).id
        self.assertRegex(first, UUID_V4)
        sent = self.ping(1_000_000 + DAY)
        self.assertEqual(sent[0]["id"], first)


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

    def test_counters_go_down_only_on_success(self):
        self.counter.focus_in("bijoy")
        self.type_keys("bijoy", 5)
        self.assertEqual(self.ping(1_000_000, ok=False)[0]["bijoyKeys"], 5)
        self.assertEqual(State(self.state_path).keys["bijoy"], 5)
        # A failed ping waits a day like a good one.
        self.assertEqual(self.ping(1_000_000 + 60), [])
        self.type_keys("bijoy", 2)
        self.assertEqual(self.ping(1_000_000 + DAY)[0]["bijoyKeys"], 7)
        self.assertEqual(State(self.state_path).keys["bijoy"], 0)

    def test_keys_are_written_in_batches_and_on_flush(self):
        self.type_keys("phonetic", usage.FLUSH_EVERY - 1)
        self.assertEqual(State(self.state_path).keys["phonetic"], 0)
        self.counter.count("phonetic")
        self.assertEqual(State(self.state_path).keys["phonetic"], usage.FLUSH_EVERY)
        self.type_keys("phonetic", 3)
        self.counter.flush()
        self.assertEqual(State(self.state_path).keys["phonetic"], usage.FLUSH_EVERY + 3)


class OffTests(UsageTestCase):
    def turn_off(self):
        Settings(self.settings_path).set_send_usage_stats(False)
        self.counter.set_enabled(False)

    def test_nothing_is_counted_or_sent_while_off(self):
        self.turn_off()
        self.counter.focus_in("bijoy")
        self.type_keys("bijoy", 500)
        self.counter.flush()
        self.assertEqual(State(self.state_path).keys["bijoy"], 0)
        self.assertEqual(self.ping(1_000_000), [])
        self.assertFalse(os.path.exists(self.state_path) and State(self.state_path).id)

    def test_turning_off_forgets_what_was_not_sent(self):
        self.type_keys("phonetic", usage.FLUSH_EVERY + 4)
        self.turn_off()
        self.counter.flush()
        self.assertEqual(State(self.state_path).keys["phonetic"], 0)

    def test_the_setting_is_read_again_on_focus(self):
        Settings(self.settings_path).set_send_usage_stats(False)
        self.counter.focus_in("bijoy")
        self.type_keys("bijoy", 3)
        self.assertEqual(self.ping(1_000_000), [])
        Settings(self.settings_path).set_send_usage_stats(True)
        self.counter.focus_in("bijoy")
        self.type_keys("bijoy", 3)
        self.assertEqual(self.ping(1_000_000)[0]["bijoyKeys"], 3)


if __name__ == "__main__":
    unittest.main()
