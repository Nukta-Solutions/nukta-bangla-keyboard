"""User settings, kept in a JSON file — the Linux counterpart of
``Sources/NuktaInputMethod/Settings.swift``, which uses UserDefaults.

    ~/.config/nukta-bangla/settings.json

The keys are the ones the macOS build stores, with the same names and values, so one description of
the settings covers both platforms (linux/README.md lists them). The file is read when the engine
starts and re-read whenever it changes, so a change takes effect on the next focus change. The
settings window (settings_window.py) writes it; it can still be edited by hand.

What riti and the pick memory learn lives in ``~/.local/share/nukta-bangla``.
"""

import json
import os

#: Settings file keys → their defaults. A key that is missing, or holds a value of the wrong type
#: or an unknown mode, falls back to its default; the rest of the file still applies.
DEFAULTS = {
    "layout": "phonetic",               # phonetic | bijoy: picked in the top-bar menu (ibus_engine.py)
    "typingMode": "phoneticFirst",      # phoneticFirst | smart | phoneticOnly
    "autocorrect": True,
    "emoji": True,
    "englishWord": True,
    "colonIsBisarga": False,
    "popupDirection": "horizontal",     # horizontal | vertical (the suggestion list)
    "autoUpdateCheck": True,            # look for a new version once a day (updates.py)
    "sendUsageStats": True,             # ব্যবহারের ডাটা পাঠান: the daily usage ping (usage.py)
}

LAYOUTS = ("bijoy", "phonetic")
_MODES = ("phoneticFirst", "smart", "phoneticOnly")
_DIRECTIONS = ("vertical", "horizontal")


def config_directory():
    base = os.environ.get("XDG_CONFIG_HOME") or os.path.join(os.path.expanduser("~"), ".config")
    return os.path.join(base, "nukta-bangla")


def config_file():
    return os.path.join(config_directory(), "settings.json")


def data_directory():
    """Where riti and the pick memory keep what they learn; created by the composer."""
    base = os.environ.get("XDG_DATA_HOME") or os.path.join(os.path.expanduser("~"),
                                                           ".local", "share")
    return os.path.join(base, "nukta-bangla")


class Settings:
    """The settings file, re-read when it changes on disk."""

    def __init__(self, path=None):
        self._path = path or config_file()
        self._values = dict(DEFAULTS)
        self._stamp = None
        self.reload()

    @property
    def path(self):
        return self._path

    def reload(self):
        """Reads the file. A missing or unreadable file means the defaults."""
        self._stamp = self._mtime()
        values = dict(DEFAULTS)
        values.update(self._read())
        self._values = values

    def reload_if_changed(self):
        """Re-reads the file if it has been written since the last read. True if anything changed."""
        if self._mtime() == self._stamp:
            return False
        before = dict(self._values)
        self.reload()
        return self._values != before

    # MARK: The settings themselves

    @property
    def layout(self):
        """The keyboard layout, shared by every app and kept across restarts, as on macOS and
        Windows: phonetic until another is picked."""
        return self._choice("layout", LAYOUTS)

    def layout_saved(self):
        """True once a layout is in the file (it is saved on the first start: ibus_engine.py)."""
        return self._read().get("layout") in LAYOUTS

    def set_layout(self, layout):
        if layout in LAYOUTS:
            self._write("layout", layout)

    @property
    def typing_mode(self):
        return self._choice("typingMode", _MODES)

    @property
    def autocorrect(self):
        return self._flag("autocorrect")

    @property
    def emoji(self):
        return self._flag("emoji")

    @property
    def english_word(self):
        return self._flag("englishWord")

    @property
    def colon_is_bisarga(self):
        return self._flag("colonIsBisarga")

    @property
    def popup_direction(self):
        return self._choice("popupDirection", _DIRECTIONS)

    @property
    def horizontal_popup(self):
        return self.popup_direction == "horizontal"

    @property
    def auto_update_check(self):
        return self._flag("autoUpdateCheck")

    def set_auto_update_check(self, on):
        """Writes a key the engine changes itself. The rest of the file, keys this version
        doesn't know included, is kept as it is."""
        self._write("autoUpdateCheck", bool(on))

    @property
    def send_usage_stats(self):
        """ব্যবহারের ডাটা পাঠান (usage.py). On unless turned off; while off, no ping is sent."""
        return self._flag("sendUsageStats")

    def set_send_usage_stats(self, on):
        """Written from the settings window, keeping the rest of the file."""
        self._write("sendUsageStats", bool(on))

    # MARK: Changing them (the settings window)

    def set_typing_mode(self, mode):
        if mode in _MODES:
            self._write("typingMode", mode)

    def set_autocorrect(self, on):
        self._write("autocorrect", bool(on))

    def set_emoji(self, on):
        self._write("emoji", bool(on))

    def set_english_word(self, on):
        self._write("englishWord", bool(on))

    def set_colon_is_bisarga(self, on):
        self._write("colonIsBisarga", bool(on))

    def set_popup_direction(self, direction):
        if direction in _DIRECTIONS:
            self._write("popupDirection", direction)

    def phonetic_options(self):
        """These settings as the composer's options."""
        from .phonetic import PhoneticOptions
        return PhoneticOptions(mode=self.typing_mode, autocorrect=self.autocorrect,
                               emoji=self.emoji, english_word=self.english_word,
                               colon_is_bisarga=self.colon_is_bisarga)

    # MARK: Helpers

    def _read(self):
        try:
            with open(self._path, "rb") as handle:
                loaded = json.load(handle)
        except (OSError, ValueError):
            return {}
        return loaded if isinstance(loaded, dict) else {}

    def _write(self, key, value):
        values = self._read()
        values[key] = value
        try:
            os.makedirs(os.path.dirname(self._path), exist_ok=True)
            temporary = f"{self._path}.{os.getpid()}.tmp"
            with open(temporary, "w", encoding="utf-8") as handle:
                json.dump(values, handle, ensure_ascii=False, indent=2)
            os.replace(temporary, self._path)
        except OSError:
            return
        self.reload()

    def _mtime(self):
        try:
            return os.stat(self._path).st_mtime_ns
        except OSError:
            return None

    def _flag(self, key):
        value = self._values.get(key)
        return value if isinstance(value, bool) else DEFAULTS[key]

    def _choice(self, key, allowed):
        value = self._values.get(key)
        return value if value in allowed else DEFAULTS[key]
