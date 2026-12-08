"""Crash reports (docs/usage-stats-plan.md in nukta-bangla-stats, ঘ): the counterpart of the macOS
and Windows code, with the same rules, sent to Sentry (nukta-bangla-linux).

A keyboard has what the person typed in its memory when it fails, so a report says which code,
never which data:

- the exception's type, and for each frame of its traceback the function, the module, the file
  name inside nukta_bangla (never a full path: a user install lives in the home folder) and the
  line number;
- never the exception's text (``KeyError('ক')`` carries the letter), no local variables, no source
  lines, no breadcrumbs, no user, no computer name and no IP (the Sentry project keeps none);
- the release, the distro's name and version, the Python version, and which window failed.

Only while ``sendUsageStats`` is on. A report is written to ``crash-reports/`` in the config
folder, then sent in the background and removed once Sentry has it; one left over (no network,
or the process ended first) goes the next time a process starts. The same failure is reported once
per process, and no more than ``MAX_PENDING`` wait at a time.

This is a small client of Sentry's own envelope format rather than the sentry-sdk package, so that
nothing is sent that this file doesn't build, and nothing needs installing with pip.
"""

import json
import os
import platform
import sys
import threading
import time
import traceback
import urllib.request
import uuid

from .settings import Settings, config_directory

DSN_KEY = "5aa7aed28f0d580ba188aeeec9198b4d"
ENVELOPE_URL = "https://o4511507127336960.ingest.us.sentry.io/api/4512566464479232/envelope/"
DIRECTORY = "crash-reports"
MAX_PENDING = 20
PACKAGE = "nukta_bangla"

_installed = None
_reported = set()
_lock = threading.Lock()


def current():
    from . import __version__
    return __version__


def directory():
    return os.path.join(config_directory(), DIRECTORY)


# MARK: What a report says

def _frame(summary):
    """One traceback frame: function, module, the file name inside nukta_bangla and the line. A
    file outside the package (Python's own, GLib's) keeps only its base name."""
    path = summary.filename.replace("\\", "/")
    parts = path.split("/")
    if PACKAGE in parts:
        inside = parts[len(parts) - 1 - parts[::-1].index(PACKAGE):]
        filename = "/".join(inside)
        module = ".".join(inside)[:-3] if filename.endswith(".py") else ".".join(inside)
        in_app = True
    else:
        filename = parts[-1]
        module = filename[:-3] if filename.endswith(".py") else filename
        in_app = False
    return {"function": summary.name, "module": module, "filename": filename,
            "lineno": summary.lineno, "in_app": in_app}


def event(error_type, tb, process, now=None, os_text=None):
    """The Sentry event for an exception: its type and frames, nothing it says."""
    from .usage import os_name
    frames = [_frame(summary) for summary in traceback.extract_tb(tb)]
    return {
        "event_id": uuid.uuid4().hex,
        "timestamp": now if now is not None else time.time(),
        "platform": "python",
        "level": "fatal",
        "release": f"nukta-bangla@{current()}",
        "environment": "production",
        "tags": {"process": process},
        "contexts": {
            "os": {"name": "Linux", "version": os_text if os_text is not None else os_name()},
            "runtime": {"name": "CPython", "version": platform.python_version()},
        },
        "exception": {"values": [{
            "type": error_type.__qualname__,
            "module": error_type.__module__,
            "mechanism": {"type": "excepthook", "handled": False},
            "stacktrace": {"frames": frames},
        }]},
        "sdk": {"name": "nukta-bangla.crash", "version": current()},
    }


def fingerprint(report):
    """The same failure: the type and where in our code it happened."""
    exception = report["exception"]["values"][0]
    ours = [f for f in exception["stacktrace"]["frames"] if f["in_app"]] or exception["stacktrace"]["frames"]
    top = ours[-1] if ours else {}
    return (exception["type"], top.get("filename"), top.get("lineno"))


def envelope(report):
    header = {"event_id": report["event_id"], "sent_at": _iso(time.time())}
    return "\n".join(json.dumps(part, ensure_ascii=False) for part in (header, {"type": "event"}, report)).encode()


def _iso(seconds):
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(seconds))


# MARK: Keeping and sending

def save(report, folder=None):
    """Writes the report to wait for sending; the oldest go beyond MAX_PENDING."""
    folder = folder or directory()
    try:
        os.makedirs(folder, exist_ok=True)
        waiting = sorted((os.path.getmtime(os.path.join(folder, name)), name)
                         for name in os.listdir(folder) if name.endswith(".json"))
        for _, name in waiting[:max(0, len(waiting) - MAX_PENDING + 1)]:
            os.remove(os.path.join(folder, name))
        path = os.path.join(folder, report["event_id"] + ".json")
        with open(path, "w", encoding="utf-8") as handle:
            json.dump(report, handle)
        return path
    except OSError:
        return None


def post(report, timeout=10):
    """Sends one report. True once Sentry has it."""
    request = urllib.request.Request(ENVELOPE_URL, data=envelope(report), method="POST", headers={
        "Content-Type": "application/x-sentry-envelope",
        "X-Sentry-Auth": f"Sentry sentry_version=7, sentry_key={DSN_KEY}, sentry_client=nukta-bangla.crash/{current()}",
        "User-Agent": f"NuktaBangla/{current()} (Linux)",
    })
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return 200 <= response.status < 300
    except (OSError, ValueError):
        return False


def flush(folder=None, enabled=None, send=None):
    """Sends every waiting report and removes it once sent; while the setting is off, removes them
    unsent. `send` (a report → True once sent) is for tests."""
    folder = folder or directory()
    if enabled is None:
        enabled = Settings().send_usage_stats
    try:
        names = [name for name in os.listdir(folder) if name.endswith(".json")]
    except OSError:
        return
    for name in names:
        path = os.path.join(folder, name)
        try:
            with open(path, encoding="utf-8") as handle:
                report = json.load(handle)
        except (OSError, ValueError):
            report = None
        if report is not None and enabled and not (send or post)(report):
            continue
        try:
            os.remove(path)
        except OSError:
            pass


def report(error_type, tb, process, folder=None, enabled=None, send=None, background=True):
    """Keeps and sends a report of this exception, once per failure per process, while the
    setting is on."""
    if enabled is None:
        try:
            enabled = Settings().send_usage_stats
        except Exception:  # noqa: BLE001 - a broken settings file must not hide the real failure
            enabled = False
    if not enabled:
        return None
    built = event(error_type, tb, process)
    with _lock:
        key = fingerprint(built)
        if key in _reported:
            return None
        _reported.add(key)
    if save(built, folder) is None:
        return None
    work = lambda: flush(folder, enabled=True, send=send)  # noqa: E731
    if background:
        threading.Thread(target=work, daemon=True).start()
    else:
        work()
    return built


# MARK: The hooks

def install(process):
    """Reports what no code caught, in this process (ours alone: the IBus engine, the settings
    window, a dialog), then lets Python print it as before. Sends reports an earlier process left."""
    global _installed
    if _installed is not None:
        return
    _installed = process
    previous = sys.excepthook

    def excepthook(error_type, error, tb):
        if not issubclass(error_type, KeyboardInterrupt):
            report(error_type, tb, process)
        previous(error_type, error, tb)

    sys.excepthook = excepthook
    previous_thread = threading.excepthook

    def thread_excepthook(args):
        if args.exc_type is not None and not issubclass(args.exc_type, SystemExit):
            report(args.exc_type, args.exc_traceback, process)
        previous_thread(args)

    threading.excepthook = thread_excepthook
    threading.Thread(target=flush, daemon=True).start()
