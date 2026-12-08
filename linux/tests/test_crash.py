"""Crash reports: a stack trace and types, never what was typed, nothing while the setting is off."""

import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from nukta_bangla import crash  # noqa: E402

EVENT_KEYS = {"event_id", "timestamp", "platform", "level", "release", "environment", "tags", "contexts",
              "exception", "sdk"}
FRAME_KEYS = {"function", "module", "filename", "lineno", "in_app"}


def failing(letter):
    """Fails the way a keyboard might: with the typed letter in the message."""
    return {}[letter]


def caught():
    try:
        failing("ক")
    except KeyError:
        return sys.exc_info()


class Recorder:
    def __init__(self, ok=True):
        self.ok = ok
        self.sent = []

    def __call__(self, report):
        self.sent.append(report)
        return self.ok


class CrashTestCase(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.mkdtemp()
        crash._reported.clear()

    def report(self, enabled=True, ok=True):
        send = Recorder(ok)
        error_type, _, tb = caught()
        crash.report(error_type, tb, "engine", folder=self.folder, enabled=enabled, send=send, background=False)
        return send.sent


class EventTests(CrashTestCase):
    def test_only_the_type_and_the_frames(self):
        sent = self.report()
        self.assertEqual(len(sent), 1)
        report = sent[0]
        self.assertEqual(set(report), EVENT_KEYS)
        exception = report["exception"]["values"][0]
        self.assertEqual(exception["type"], "KeyError")
        self.assertNotIn("value", exception)
        frames = exception["stacktrace"]["frames"]
        self.assertTrue(all(set(f) == FRAME_KEYS for f in frames))
        self.assertEqual(frames[-1]["function"], "failing")
        self.assertEqual(report["release"], f"nukta-bangla@{crash.current()}")
        self.assertEqual(report["tags"], {"process": "engine"})

    def test_nothing_typed_and_no_home_folder_in_what_is_sent(self):
        text = crash.envelope(self.report()[0]).decode()
        self.assertNotIn("ক", text)
        self.assertNotIn(os.path.expanduser("~"), text)
        self.assertNotIn(os.path.dirname(os.path.abspath(__file__)), text)

    def test_paths_inside_the_package_keep_only_their_place_in_it(self):
        class Summary:
            name, lineno = "process", 12
            filename = "/home/harun/.local/share/ibus-nukta-bangla/nukta_bangla/engine.py"
        self.assertEqual(crash._frame(Summary), {"function": "process", "module": "nukta_bangla.engine",
                                                 "filename": "nukta_bangla/engine.py", "lineno": 12,
                                                 "in_app": True})
        Summary.filename = "/usr/lib/python3/dist-packages/gi/overrides/GLib.py"
        self.assertEqual(crash._frame(Summary)["filename"], "GLib.py")
        self.assertFalse(crash._frame(Summary)["in_app"])

    def test_the_envelope_is_three_json_lines(self):
        report = self.report()[0]
        header, item, body = crash.envelope(report).decode().split("\n")
        self.assertEqual(json.loads(header)["event_id"], report["event_id"])
        self.assertEqual(json.loads(item), {"type": "event"})
        self.assertEqual(json.loads(body), report)


class SendingTests(CrashTestCase):
    def test_nothing_while_off(self):
        self.assertEqual(self.report(enabled=False), [])
        self.assertEqual(os.listdir(self.folder), [])

    def test_once_per_failure_per_process(self):
        self.assertEqual(len(self.report()), 1)
        self.assertEqual(self.report(), [])

    def test_a_failed_send_waits_and_goes_later(self):
        self.report(ok=False)
        self.assertEqual(len(os.listdir(self.folder)), 1)
        later = Recorder()
        crash.flush(self.folder, enabled=True, send=later)
        self.assertEqual(len(later.sent), 1)
        self.assertEqual(os.listdir(self.folder), [])

    def test_waiting_reports_go_unsent_once_the_setting_is_off(self):
        self.report(ok=False)
        later = Recorder()
        crash.flush(self.folder, enabled=False, send=later)
        self.assertEqual(later.sent, [])
        self.assertEqual(os.listdir(self.folder), [])

    def test_no_more_than_max_pending_wait(self):
        for n in range(crash.MAX_PENDING + 5):
            crash.save({"event_id": f"{n:032x}"}, self.folder)
        self.assertEqual(len(os.listdir(self.folder)), crash.MAX_PENDING)


if __name__ == "__main__":
    unittest.main()
