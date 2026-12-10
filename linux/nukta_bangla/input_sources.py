"""Puts the layouts in the user's input sources, so the keyboard is ready as soon as it is installed.

install.sh runs this as the person who will type (never as root: the lists are theirs):

    python3 -m nukta_bangla.input_sources add nukta-bangla
    python3 -m nukta_bangla.input_sources remove nukta-bangla nukta-bangla-phonetic
    python3 -m nukta_bangla.input_sources replace nukta-bangla-phonetic nukta-bangla

Exit status 0 means the list this desktop uses now is as asked; 1 means it could not be changed
(no desktop session, no GNOME list to add to), and install.sh then prints the manual step.

``first-login`` is the .deb's: apt runs as root and cannot reach anyone's list, so the package runs
it as the user who installed (postinst) and, for everyone else, once at their next login
(/etc/xdg/autostart). It does `replace` and then `add` for nukta-bangla, and leaves a marker in
~/.config/nukta-bangla, so it never runs again for that user: a source taken out stays out.

``replace`` is for an upgrade: versions up to 1.0.5 had a second input source for phonetic typing,
``nukta-bangla-phonetic``, and the layouts are one input source now, picked in its menu. The old
entry becomes নুকতা বাংলা where it stood, or goes if নুকতা বাংলা is in the list already.

Desktops keep the list in one of two places:
- GNOME: org.gnome.desktop.input-sources `sources`, what Settings → Keyboard shows. GNOME writes
  IBus's own list from it.
- Everything else that runs IBus (KDE, Xfce, …): org.freedesktop.ibus.general `preload-engines`,
  what ibus-setup shows.
Each list that exists is updated; what is already there stays, in its order, and nothing is added
twice. An empty GNOME list is left alone: GNOME then uses the system layout, and guessing that
layout to keep it in the list could take someone's own keyboard away.
"""

import os
import sys

GNOME_SCHEMA = "org.gnome.desktop.input-sources"
IBUS_SCHEMA = "org.freedesktop.ibus.general"
#: The engine, and the phonetic one of its own that versions up to 1.0.5 had.
ENGINE = "nukta-bangla"
OLD_PHONETIC = "nukta-bangla-phonetic"
#: Left in the config directory once `first_login` has put the keyboard in the list.
MARKER = "input-source-added"
# What IBus types with while its list is empty; it has to stay once the list is no longer empty,
# or English would be gone.
IBUS_DEFAULT = "xkb:us::eng"


def gnome_added(sources, engines):
    """GNOME's (type, id) list with `engines` added at the end, or None to leave it as it is."""
    sources = [tuple(source) for source in sources]
    missing = [("ibus", e) for e in engines if ("ibus", e) not in sources]
    return sources + missing if sources and missing else None


def gnome_removed(sources, engines):
    sources = [tuple(source) for source in sources]
    kept = [s for s in sources if not (s[0] == "ibus" and s[1] in engines)]
    return kept if kept != sources else None


def gnome_replaced(sources, old, new):
    sources = [tuple(source) for source in sources]
    if ("ibus", old) not in sources:
        return None
    if ("ibus", new) in sources:
        return [s for s in sources if s != ("ibus", old)]
    return [("ibus", new) if s == ("ibus", old) else s for s in sources]


def ibus_added(preload, engines):
    base = list(preload) or [IBUS_DEFAULT]
    missing = [e for e in engines if e not in base]
    return base + missing if missing else None


def ibus_removed(preload, engines):
    preload = list(preload)
    kept = [e for e in preload if e not in engines]
    return kept if kept != preload else None


def ibus_replaced(preload, old, new):
    preload = list(preload)
    if old not in preload:
        return None
    if new in preload:
        return [e for e in preload if e != old]
    return [new if e == old else e for e in preload]


#: Each action's change to the GNOME list and to IBus's.
CHANGES = {
    "add": (gnome_added, ibus_added),
    "remove": (gnome_removed, ibus_removed),
    "replace": (lambda sources, engines: gnome_replaced(sources, *engines),
                lambda preload, engines: ibus_replaced(preload, *engines)),
}


def is_gnome(desktop, gnome_sources):
    """GNOME and its relatives (Ubuntu, Pop) name it in XDG_CURRENT_DESKTOP. Without that variable
    (a session that does not set it), a non-empty GNOME list is the best sign."""
    if desktop:
        return "GNOME" in desktop.upper().split(":")
    return bool(gnome_sources)


def _settings(schema_id):
    from gi.repository import Gio
    source = Gio.SettingsSchemaSource.get_default()
    if source is None or source.lookup(schema_id, True) is None:
        return None
    return Gio.Settings.new(schema_id)


def _has_session():
    """Settings written with no session bus go to a throw-away memory store and are lost."""
    from gi.repository import Gio
    try:
        Gio.bus_get_sync(Gio.BusType.SESSION, None)
    except Exception:       # GLib.Error: no session (ssh, a bare root shell)
        return False
    return True


def update(action, engines, desktop):
    """Applies `action` ("add", "remove", or "replace" with `engines` the old and the new one) to
    both lists; True if this desktop's list now has every one of `engines` (for "add"), none of
    them (for "remove"), or not the old one (for "replace")."""
    from gi.repository import Gio, GLib
    gnome_sources = []
    gnome = _settings(GNOME_SCHEMA)
    if gnome is not None:
        gnome_sources = [tuple(s) for s in gnome.get_value("sources").unpack()]
        new = CHANGES[action][0](gnome_sources, engines)
        if new is not None:
            gnome.set_value("sources", GLib.Variant("a(ss)", new))
            gnome_sources = new
    preload = []
    ibus = _settings(IBUS_SCHEMA)
    if ibus is not None:
        preload = ibus.get_strv("preload-engines")
        new = CHANGES[action][1](preload, engines)
        if new is not None:
            ibus.set_strv("preload-engines", new)
            preload = new
    Gio.Settings.sync()     # written before this process ends, not left in a queue

    if gnome is not None and is_gnome(desktop, gnome_sources):
        listed = [s[1] for s in gnome_sources if s[0] == "ibus"]
    elif ibus is not None:
        listed = preload
    else:
        return False
    if action == "add":
        return all(e in listed for e in engines)
    if action == "replace":
        return engines[0] not in listed
    return not any(e in listed for e in engines)


def marker_path():
    from .settings import config_directory
    return os.path.join(config_directory(), MARKER)


def first_login(desktop, marker=None, change=None):
    """Puts নুকতা বাংলা in this user's list once (see the top). True once it is there.
    `change` (action, engines → True) is `update` with the desktop; tests pass their own."""
    marker = marker or marker_path()
    if os.path.exists(marker):
        return True
    change = change or (lambda action, engines: update(action, engines, desktop))
    change("replace", [OLD_PHONETIC, ENGINE])
    if not change("add", [ENGINE]):
        return False            # tried again at the next login (an empty GNOME list, …)
    try:
        os.makedirs(os.path.dirname(marker), exist_ok=True)
        open(marker, "w").close()
    except OSError:
        pass
    return True


def forget_first_login():
    """The keyboard was uninstalled: a later install may add it again."""
    try:
        os.remove(marker_path())
    except OSError:
        pass


def main(argv):
    if argv == ["first-login"]:
        if not _has_session():
            return 1
        return 0 if first_login(os.environ.get("XDG_CURRENT_DESKTOP", "")) else 1
    if len(argv) < 2 or argv[0] not in CHANGES or (argv[0] == "replace" and len(argv) != 3):
        print("usage: python3 -m nukta_bangla.input_sources add|remove ENGINE…\n"
              "       python3 -m nukta_bangla.input_sources replace OLD NEW\n"
              "       python3 -m nukta_bangla.input_sources first-login", file=sys.stderr)
        return 2
    try:
        import gi
        gi.require_version("Gio", "2.0")
    except (ImportError, ValueError):
        return 1
    if not _has_session():
        return 1
    return 0 if update(argv[0], argv[1:], os.environ.get("XDG_CURRENT_DESKTOP", "")) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
