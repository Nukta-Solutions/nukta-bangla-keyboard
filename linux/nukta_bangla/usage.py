"""ব্যবহারের ডাটা পাঠান: the once-a-day usage ping (docs/usage-stats-plan.md in nukta-bangla-stats,
গ), the counterpart of the Windows and macOS code, with the same rules.

The keyboard sees everything typed, passwords included, so a ping is numbers and nothing else:
this install's random id, the platform, version, OS and processor, the layout picked now, and how
many keys each layout handled since the last ping. Never a key, a word or the order of anything,
never the application, never the IP, machine name, user name or a path. The server turns away a
ping with any other field.

- The id is a random UUID v4, made the first time it is needed and kept from then on.
- Keys are counted only as a number per layout, in memory, and added to the file now and then
  (`FLUSH_EVERY`, focus out, before a ping), not on every key.
- At most one ping a day, from the same moment the update check runs (a layout gets the focus),
  whether or not update checks are on. A 204 takes what it sent off the counters; any failure is
  dropped without a word and tried again the next day.
- While ``sendUsageStats`` is off nothing is counted or sent, and turning it off clears the counts.

    ~/.config/nukta-bangla/usage.json
"""

import json
import os
import platform
import re
import threading
import time
import urllib.request
import uuid

from .settings import Settings, config_directory

PING_URL = "https://nukta-bangla-keyboard.nukta.app/ping"
DAY = 24 * 60 * 60
STATE_FILE = "usage.json"
#: The server's ceiling for one ping's count.
MAX_KEYS = 1_000_000
#: Keys counted in memory before they are added to the file.
FLUSH_EVERY = 100
LAYOUTS = ("bijoy", "phonetic")


def current():
    from . import __version__
    return __version__


# MARK: What a ping says

def clean_os(text):
    """An OS description the server accepts: letters, digits, spaces and ._()+- , 64 at most."""
    text = re.sub(r"[^A-Za-z0-9 ._()+-]", "", text or "")
    return re.sub(r" +", " ", text).strip()[:64].strip()


def os_name(release_file="/etc/os-release"):
    """The distro's name and version (Ubuntu 24.04), or the kernel's version if it has none."""
    values = {}
    try:
        with open(release_file, encoding="utf-8", errors="replace") as handle:
            for line in handle:
                key, _, value = line.strip().partition("=")
                values[key] = value.strip().strip("\"'")
    except OSError:
        pass
    name = clean_os(" ".join(v for v in (values.get("NAME"), values.get("VERSION_ID")) if v))
    return name or clean_os(platform.release()) or "Linux"


def arch(machine=None):
    """x86_64 or arm64, the two the server knows; None for anything else (no ping)."""
    machine = (machine or platform.machine()).lower()
    if machine in ("x86_64", "amd64"):
        return "x86_64"
    if machine in ("aarch64", "arm64"):
        return "arm64"
    return None


def ping_body(install_id, layout, bijoy_keys, phonetic_keys, os_text=None, machine=None):
    """The ping: exactly the eight fields the server takes, or None on a processor it doesn't."""
    processor = arch(machine)
    if processor is None:
        return None
    return {
        "id": install_id,
        "platform": "linux",
        "version": current(),
        "os": os_text if os_text is not None else os_name(),
        "arch": processor,
        "layout": layout if layout in LAYOUTS else "bijoy",
        "bijoyKeys": min(max(int(bijoy_keys), 0), MAX_KEYS),
        "phoneticKeys": min(max(int(phonetic_keys), 0), MAX_KEYS),
    }


# MARK: The file

class State:
    """usage.json. A missing or broken file means no id yet and nothing counted."""

    def __init__(self, path=None):
        self.path = path or os.path.join(config_directory(), STATE_FILE)
        try:
            with open(self.path, "rb") as handle:
                value = json.load(handle)
        except (OSError, ValueError):
            value = {}
        if not isinstance(value, dict):
            value = {}
        install_id = value.get("id")
        self.id = install_id if isinstance(install_id, str) and _is_uuid4(install_id) else None
        self.last_ping = _number(value.get("lastPing"))
        layout = value.get("layout")
        self.layout = layout if layout in LAYOUTS else None
        self.keys = {name: _number(value.get(f"{name}Keys")) for name in LAYOUTS}

    def ensure_id(self):
        if self.id is None:
            self.id = str(uuid.uuid4())
        return self.id

    def ping_due(self, now):
        return now - self.last_ping >= DAY or self.last_ping > now

    def save(self):
        value = {"lastPing": self.last_ping}
        if self.id is not None:
            value["id"] = self.id
        if self.layout is not None:
            value["layout"] = self.layout
        for name in LAYOUTS:
            value[f"{name}Keys"] = self.keys[name]
        try:
            os.makedirs(os.path.dirname(self.path), exist_ok=True)
            temporary = f"{self.path}.{os.getpid()}.tmp"
            with open(temporary, "w", encoding="utf-8") as handle:
                json.dump(value, handle, indent=2)
            os.replace(temporary, self.path)
        except OSError:
            pass


def _is_uuid4(text):
    try:
        return uuid.UUID(text).version == 4
    except ValueError:
        return False


def _number(value):
    return int(value) if isinstance(value, (int, float)) and not isinstance(value, bool) else 0


# MARK: Counting

class Counter:
    """Keys handled per layout, held in memory and added to the file in batches. One serves the
    whole process (both engines run in it); the ping thread shares it, hence the lock."""

    def __init__(self, path=None, settings_path=None):
        self._path = path
        self._settings_path = settings_path
        self._lock = threading.Lock()
        #: Held while the file is read and written back, so a flush and the ping thread never
        #: lose each other's change.
        self._file = threading.Lock()
        self._pending = dict.fromkeys(LAYOUTS, 0)
        self._layout = None
        self._enabled = None
        self._sending = False

    def _settings(self):
        return Settings(self._settings_path)

    def _state(self):
        return State(self._path)

    @property
    def enabled(self):
        if self._enabled is None:
            self._enabled = self._settings().send_usage_stats
        return self._enabled

    def focus_in(self, layout):
        """A layout got the focus: it is the one picked now, and the setting may have changed."""
        self._enabled = self._settings().send_usage_stats
        with self._lock:
            self._layout = layout
            if not self._enabled:
                self._pending = dict.fromkeys(LAYOUTS, 0)

    def count(self, layout):
        """One key handled in `layout`. Only the number goes up; the key itself is never seen here."""
        if layout not in LAYOUTS or not self.enabled:
            return
        with self._lock:
            self._layout = layout
            self._pending[layout] += 1
            full = sum(self._pending.values()) >= FLUSH_EVERY
        if full:
            self.flush()

    def flush(self):
        """Adds the keys counted in memory to the file."""
        with self._lock:
            pending, self._pending = self._pending, dict.fromkeys(LAYOUTS, 0)
            layout = self._layout
        if not any(pending.values()):
            return
        with self._file:
            state = self._state()
            for name in LAYOUTS:
                state.keys[name] += pending[name]
            if layout is not None:
                state.layout = layout
            state.save()

    def set_enabled(self, on):
        """ব্যবহারের ডাটা পাঠান was switched. Off forgets what was counted and not yet sent."""
        self._enabled = bool(on)
        if on:
            return
        with self._lock:
            self._pending = dict.fromkeys(LAYOUTS, 0)
        with self._file:
            state = self._state()
            state.keys = dict.fromkeys(LAYOUTS, 0)
            state.save()

    # MARK: Sending

    def ping_if_due(self, now=None, send=None, background=True):
        """Sends the day's ping if a day has passed since the last one. `send` (the body → True on
        a 204) is for tests; normally it is `post`, run off the IBus thread."""
        if not self.enabled:
            return
        now = time.time() if now is None else now
        if not self._state().ping_due(now):
            return
        with self._lock:
            if self._sending:
                return
            self._sending = True

        def work():
            try:
                self._ping(now, send or post)
            finally:
                with self._lock:
                    self._sending = False

        if background:
            threading.Thread(target=work, daemon=True).start()
        else:
            work()

    def _ping(self, now, send):
        self.flush()
        with self._file:
            state = self._state()
            if not state.ping_due(now):
                return
            install_id = state.ensure_id()
            with self._lock:
                layout = self._layout or state.layout
            body = ping_body(install_id, layout, state.keys["bijoy"], state.keys["phonetic"])
            # Sent or not, the next try is a day from now; the id is kept either way.
            state.last_ping = now
            state.save()
        if body is None or not send(body):
            return
        # Only what was sent comes off: keys counted while the ping was on its way go next time.
        with self._file:
            state = self._state()
            state.keys["bijoy"] = max(state.keys["bijoy"] - body["bijoyKeys"], 0)
            state.keys["phonetic"] = max(state.keys["phonetic"] - body["phoneticKeys"], 0)
            state.save()


def post(body, timeout=15):
    """Sends a ping. True only for the server's 204. Blocks: call it off the IBus thread."""
    request = urllib.request.Request(PING_URL, data=json.dumps(body).encode(), method="POST",
                                     headers={"Content-Type": "application/json",
                                              "User-Agent": f"NuktaBangla/{current()} (Linux)"})
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status == 204
    except (OSError, ValueError):
        return False


#: The one counter the engines share.
counter = Counter()
