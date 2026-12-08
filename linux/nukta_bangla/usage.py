"""ব্যবহারের ডাটা পাঠান: the once-a-day usage ping (docs/usage-stats-plan.md in nukta-bangla-stats,
গ), the counterpart of the Windows and macOS code, with the same rules.

The keyboard sees everything typed, passwords included, so a ping says almost nothing: this
install's random id, the platform, version, OS and processor, and the layout picked now. No key,
no count of keys, no word, never the application, never the IP, machine name, user name or a
path. The server turns away a ping with any other field.

- The id is a random UUID v4, made the first time it is needed and kept from then on.
- At most one ping a day, from the same moment the update check runs (a layout gets the focus),
  whether or not update checks are on. Any failure is dropped without a word and tried again the
  next day.
- While ``sendUsageStats`` is off nothing is sent.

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
#: The uninstall signal: one, as the keyboard is removed (send_uninstall).
UNINSTALL_URL = "https://nukta-bangla-keyboard.nukta.app/uninstall"
DAY = 24 * 60 * 60
STATE_FILE = "usage.json"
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


def ping_body(install_id, layout, os_text=None, machine=None):
    """The ping: exactly the six fields the server takes, or None on a processor it doesn't."""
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
    }


def uninstall_body(install_id):
    """The uninstall signal: the install id, the platform and this version, nothing more."""
    return {"id": install_id, "platform": "linux", "version": current()}


# MARK: The file

class State:
    """usage.json. A missing or broken file means no id yet. Key counts an older build kept there
    are not read, and are gone the next time the file is written."""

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


# MARK: Sending

class Pinger:
    """Sends the day's ping. One serves the whole process (both engines run in it); the ping
    thread shares it, hence the locks."""

    def __init__(self, path=None, settings_path=None):
        self._path = path
        self._settings_path = settings_path
        self._lock = threading.Lock()
        #: Held while the file is read and written back, so two pings never race.
        self._file = threading.Lock()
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
            if layout in LAYOUTS:
                self._layout = layout

    def set_enabled(self, on):
        """ব্যবহারের ডাটা পাঠান was switched from the menu."""
        self._enabled = bool(on)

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
        with self._file:
            state = self._state()
            if not state.ping_due(now):
                return
            install_id = state.ensure_id()
            with self._lock:
                layout = self._layout or state.layout
            state.layout = layout if layout in LAYOUTS else state.layout
            body = ping_body(install_id, layout)
            # Sent or not, the next try is a day from now; the id is kept either way.
            state.last_ping = now
            state.save()
        if body is not None:
            send(body)


def post(body, timeout=15, url=PING_URL):
    """Sends a ping (or, with ``url``, the uninstall signal). True only for the server's 204.
    Blocks: call it off the IBus thread."""
    request = urllib.request.Request(url, data=json.dumps(body).encode(), method="POST",
                                     headers={"Content-Type": "application/json",
                                              "User-Agent": f"NuktaBangla/{current()} (Linux)"})
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status == 204
    except (OSError, ValueError):
        return False


#: The one pinger the engines share.
pinger = Pinger()


def send_uninstall(path=None, settings_path=None, send=None):
    """The uninstall signal, once, as the keyboard is removed (the settings window's আনইন্সটল).
    Nothing while ``sendUsageStats`` is off, and nothing for an install that never sent a ping: no
    id is made for it. ``send`` (the body → True on a 204) is for tests. Blocks for 8 seconds at
    most."""
    if not Settings(settings_path).send_usage_stats:
        return False
    install_id = State(path).id
    if install_id is None:
        return False
    return (send or (lambda body: post(body, timeout=8, url=UNINSTALL_URL)))(uninstall_body(install_id))
