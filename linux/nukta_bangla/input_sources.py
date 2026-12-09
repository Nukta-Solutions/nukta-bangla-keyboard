"""Puts the layouts in the user's input sources, so the keyboard is ready as soon as it is installed.

install.sh runs this as the person who will type (never as root: the lists are theirs):

    python3 -m nukta_bangla.input_sources add nukta-bangla nukta-bangla-phonetic
    python3 -m nukta_bangla.input_sources remove nukta-bangla nukta-bangla-phonetic

Exit status 0 means the layouts are now in the list this desktop uses; 1 means they could not be
put there (no desktop session, no GNOME list to add to), and install.sh then prints the manual step.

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


def ibus_added(preload, engines):
    base = list(preload) or [IBUS_DEFAULT]
    missing = [e for e in engines if e not in base]
    return base + missing if missing else None


def ibus_removed(preload, engines):
    preload = list(preload)
    kept = [e for e in preload if e not in engines]
    return kept if kept != preload else None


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
    """Applies `action` ("add" or "remove") to both lists; True if this desktop's list now has
    every one of `engines` (for "add") or none of them (for "remove")."""
    from gi.repository import Gio, GLib
    gnome_sources = []
    gnome = _settings(GNOME_SCHEMA)
    if gnome is not None:
        gnome_sources = [tuple(s) for s in gnome.get_value("sources").unpack()]
        new = (gnome_added if action == "add" else gnome_removed)(gnome_sources, engines)
        if new is not None:
            gnome.set_value("sources", GLib.Variant("a(ss)", new))
            gnome_sources = new
    preload = []
    ibus = _settings(IBUS_SCHEMA)
    if ibus is not None:
        preload = ibus.get_strv("preload-engines")
        new = (ibus_added if action == "add" else ibus_removed)(preload, engines)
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
    return not any(e in listed for e in engines)


def main(argv):
    if len(argv) < 2 or argv[0] not in ("add", "remove"):
        print("usage: python3 -m nukta_bangla.input_sources add|remove ENGINE…", file=sys.stderr)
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
