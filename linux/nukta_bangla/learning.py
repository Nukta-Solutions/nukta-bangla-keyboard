"""What the keyboard learns, and the pick memory, from the shared engine in riti-bridge
(``riti-bridge/src/learning.rs`` and ``picks.rs``): the same code and files as macOS and Windows.

- `Picks`: phonetic-first's memory of the list entry picked instead of the plain transliteration.
- `Learning`: new words (offered as completions once typed twice) and word pairs.
- `summary`, `clear`, `export`, `import_file`: how much has been learned, forgetting everything,
  and moving it all (with the shortcuts) to another computer as one file.
"""

import ctypes
import json

from .riti import library
from .shortcuts import _take

_DECLARED = "_nukta_learning_declared"


def _lib():
    """The library with these functions declared (once)."""
    lib = library()
    if not getattr(lib, _DECLARED, False):
        void, text = ctypes.c_void_p, ctypes.c_char_p
        signatures = {
            "nukta_picks_new": ([text], void),
            "nukta_picks_free": ([void], None),
            "nukta_picks_pick": ([void, text, text], void),
            "nukta_picks_remember": ([void, text, text, text], None),
            "nukta_picks_forget": ([void, text, text], None),
            "nukta_learning_new": ([text], void),
            "nukta_learning_free": ([void], None),
            "nukta_learning_committed": ([void, text, text, ctypes.c_bool, text], None),
            "nukta_learning_completions": ([void, text], void),
            "nukta_learning_is_learned": ([void, text], ctypes.c_bool),
            "nukta_learning_forget": ([void, text], ctypes.c_bool),
            "nukta_learning_words": ([void], void),
            "nukta_data_summary": ([text], void),
            "nukta_data_clear": ([text], ctypes.c_bool),
            "nukta_data_export": ([text], void),
            "nukta_data_import": ([text, text], void),
            "nukta_typo_corrections": ([text], void),
        }
        for name, (argtypes, restype) in signatures.items():
            function = getattr(lib, name)
            function.argtypes = argtypes
            function.restype = restype
        setattr(lib, _DECLARED, True)
    return lib


def _c(text):
    return None if text is None else text.encode("utf-8")


class _Handle:
    """An engine object behind a C pointer, freed by `close` (or when garbage-collected)."""

    _free = ""

    def __init__(self, handle):
        self._lib = _lib()
        self._handle = handle

    def close(self):
        if self._handle:
            getattr(self._lib, self._free)(self._handle)
            self._handle = None

    def __del__(self):
        try:
            self.close()
        except Exception:  # interpreter shutting down
            pass


class Picks(_Handle):
    """Phonetic-first's memory: typed word → the entry picked for it, in
    ``phonetic-first-picks.json`` (the same file as before, so what was learned carries over)."""

    _free = "nukta_picks_free"

    #: What riti puts around a word (`sonar,`, `(ami)`…), so `sonar` and `sonar,` share a pick.
    PUNCTUATION = "-]~!@#%&*()_=+[{}'\";<>/?|.,।“”‘’"

    def __init__(self, directory):
        super().__init__(_lib().nukta_picks_new(_c(directory)))

    # A pick belongs to the word typed before it (`previous`, None at the start of a line):
    # পড়ি picked for `pori` after বই comes back after বই only.

    def pick(self, typed, previous=None):
        if not self._handle:
            return None
        return _take(self._lib.nukta_picks_pick(self._handle, _c(typed), _c(previous)))

    def remember(self, picked, typed, previous=None):
        if self._handle:
            self._lib.nukta_picks_remember(self._handle, _c(picked), _c(typed), _c(previous))

    def forget(self, typed, previous=None):
        if self._handle:
            self._lib.nukta_picks_forget(self._handle, _c(typed), _c(previous))

    @classmethod
    def trim(cls, text):
        return text.strip(cls.PUNCTUATION)

    @classmethod
    def affixes(cls, text):
        """The punctuation `trim` takes off the front and the back: ``("(", "),")`` for ``(ami),``."""
        core = cls.trim(text)
        if not core:
            return text, ""
        start = len(text) - len(text.lstrip(cls.PUNCTUATION))
        return text[:start], text[start + len(core):]


class Learning(_Handle):
    """New words and word pairs, in ``learned.json``."""

    _free = "nukta_learning_free"

    def __init__(self, directory):
        super().__init__(_lib().nukta_learning_new(_c(directory)))

    def committed(self, typed, word, literal, previous=None):
        """A word was committed: `literal` if it is the plain transliteration of `typed`;
        `previous`, the word just before it in the same run of text."""
        if self._handle:
            self._lib.nukta_learning_committed(self._handle, _c(typed), _c(word), bool(literal), _c(previous))

    def completions(self, typed):
        """Learned words that what is typed begins, the most used first."""
        if not self._handle:
            return []
        return json.loads(_take(self._lib.nukta_learning_completions(self._handle, _c(typed))) or "[]")

    def is_learned(self, word):
        return bool(self._handle) and self._lib.nukta_learning_is_learned(self._handle, _c(word))

    def forget(self, word):
        """Forgets a new word and its pairs; True if it was there."""
        return bool(self._handle) and self._lib.nukta_learning_forget(self._handle, _c(word))

    def words(self):
        """Every new word: dicts with ``word``, ``roman``, ``count``, ``learned``."""
        if not self._handle:
            return []
        return json.loads(_take(self._lib.nukta_learning_words(self._handle)) or "[]")


def summary(directory):
    """How much has been learned: ``learned``, ``learning``, ``pairs``, ``picks``, ``shortcuts``."""
    return json.loads(_take(_lib().nukta_data_summary(_c(directory))) or "{}")


def clear(directory):
    """Forgets everything learned; the shortcuts stay. True if it all went."""
    return _lib().nukta_data_clear(_c(directory))


def export(directory):
    """Everything learned and the shortcuts, as the text of one file."""
    return _take(_lib().nukta_data_export(_c(directory))) or ""


def import_file(directory, text):
    """Merges an export file's text into what is here. None if it isn't one; else a dict with
    ``words``, ``pairs``, ``picks``, ``shortcuts`` and ``conflicts`` (``code``, ``here``, ``file``)."""
    report = _take(_lib().nukta_data_import(_c(directory), _c(text)))
    return None if report is None else json.loads(report)


def corrections(typed):
    """Dictionary words one slip of the fingers away from ``typed`` (``bnagla`` → বাংলা), the
    likeliest first; none when it spells a dictionary word already."""
    return json.loads(_take(_lib().nukta_typo_corrections(_c(typed))) or "[]")
