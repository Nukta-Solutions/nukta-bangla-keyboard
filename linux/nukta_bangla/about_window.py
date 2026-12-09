"""নুকতা বাংলা সম্পর্কে: the Linux counterpart of ``Sources/NuktaInputMethod/AboutWindow.swift`` and
the Windows About window, with the same parts in the same order.

    python3 -m nukta_bangla.about_window

Opened from the top-bar menu's **নুকতা বাংলা সম্পর্কে** as its own process
(``shortcuts.open_dialog("about_window")``), like the settings window. Esc closes it.

Its credits name only riti, and only when phonetic typing is installed: Linux ships no font of its
own (the desktop's Bangla font is used), so the Noto Serif Bengali line of macOS and Windows has
nothing to credit here.
"""

import sys
import threading

from . import updates
from .settings_window import (CHECKING, CSS, FAILED, FOUND, IDLE, LATEST, Gtk, _add_class, brand_application,
                              _icon_path, _label, _logo, _rule, check_text, phonetic_installed)

if Gtk is not None:
    from gi.repository import Gdk, GLib

WIDTH = 400
TAGLINE = "বিজয় লেআউট আর ফোনেটিক টাইপিং, ইউনিকোডে। সব অ্যাপে, একই নিয়মে।"
COPYRIGHT = "© ২০২৬ Nukta Solutions"
PLATFORMS = ("Windows", "macOS", "Linux")


def credits(phonetic):
    """কৃতজ্ঞতা: (what, whose, licence) for what we use from others and ship."""
    return [("ফোনেটিক ইঞ্জিন", "riti · OpenBangla", "Mozilla Public License 2.0")] if phonetic else []


class AboutWindow(Gtk.Window if Gtk else object):
    def __init__(self):
        super().__init__(title="নুকতা বাংলা সম্পর্কে")
        self.check = IDLE
        self.set_default_size(WIDTH, -1)
        self.set_resizable(False)
        self.set_position(Gtk.WindowPosition.CENTER)
        _add_class(self, "nukta")
        try:
            self.set_icon_from_file(_icon_path())
        except Exception:
            pass
        self.connect("destroy", Gtk.main_quit)
        self.connect("key-press-event", self._key)

        stack = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=0)
        # A window that can't be resized takes its content's own width, and wrapping labels ask
        # for almost none: without this it came out narrow, a word to a line.
        stack.set_size_request(WIDTH - 56, -1)
        stack.set_margin_top(20)        # 34 on macOS, less the glow's own 14
        stack.set_margin_bottom(24)
        stack.set_margin_start(28)
        stack.set_margin_end(28)
        logo = _logo(92)
        if logo is not None:
            glow = _add_class(Gtk.Box(), "glow")
            glow.set_halign(Gtk.Align.CENTER)
            glow.pack_start(logo, False, False, 0)
            stack.pack_start(glow, False, False, 0)
        title = _label("নুকতা বাংলা", "big", xalign=0.5)
        title.set_margin_top(2)         # 16 on macOS, less the glow's 14
        title.set_margin_bottom(2)
        stack.pack_start(title, False, False, 0)
        stack.pack_start(_label(f"ভার্সন {updates.bangla_digits(updates.current())}", "dim", xalign=0.5),
                         False, False, 0)
        tagline = _label(TAGLINE, wrap=True, xalign=0.5)
        tagline.set_justify(Gtk.Justification.CENTER)
        tagline.set_size_request(300, -1)       # two lines, as on macOS
        tagline.set_halign(Gtk.Align.CENTER)
        tagline.set_margin_top(14)
        stack.pack_start(tagline, False, False, 0)
        chips = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
        chips.set_halign(Gtk.Align.CENTER)
        chips.set_margin_top(12)
        chips.set_margin_bottom(22)
        for name in PLATFORMS:
            chips.pack_start(_label(name, "pill"), False, False, 0)
        stack.pack_start(chips, False, False, 0)

        self.update_card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        stack.pack_start(self.update_card, False, False, 0)
        self._fill_update_card()
        rows = credits(phonetic_installed())
        if rows:
            stack.pack_start(self._credits_card(rows), False, False, 12)
        stack.pack_start(_label(COPYRIGHT, "faint", xalign=0.5), False, False, 6)
        self.add(stack)

    def _card(self, caption, *children):
        card = _add_class(Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8), "card", "tight")
        card.pack_start(_label(caption, "caption"), False, False, 0)
        for child in children:
            card.pack_start(child, False, False, 0)
        return card

    def _fill_update_card(self):
        """আপডেট: "এখনই দেখুন" right here (the daily check's switch stays in সেটিংস)."""
        for child in self.update_card.get_children():
            self.update_card.remove(child)
            child.destroy()
        text, colour = check_text(self.check)
        status = _label(text, wrap=True)
        if colour:
            status.get_style_context().add_class("orange" if colour == "orange-text" else colour)
        button = Gtk.Button(label="এখনই দেখুন")
        button.set_sensitive(self.check != CHECKING)
        button.set_valign(Gtk.Align.CENTER)
        button.connect("clicked", self._check_now)
        row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=16)
        row.pack_start(status, True, True, 0)
        row.pack_end(button, False, False, 0)
        self.update_card.pack_start(self._card("আপডেট", row), False, False, 0)
        self.update_card.show_all()

    def _credits_card(self, rows):
        lines = []
        for index, (what, who, licence) in enumerate(rows):
            if index > 0:
                lines.append(_rule())
            line = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
            line.pack_start(_label(what, "dim"), False, False, 0)
            names = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=1)
            names.pack_start(_label(who, xalign=1.0), False, False, 0)
            names.pack_start(_label(licence, "faint", xalign=1.0), False, False, 0)
            line.pack_end(names, False, False, 0)
            lines.append(line)
        return self._card("কৃতজ্ঞতা", *lines)

    def _check_now(self, _button):
        """Asks GitHub now; a new version opens the update dialog, even one skipped before."""
        self.check = CHECKING
        self._fill_update_card()

        def work():
            release = updates.fetch_latest()
            if release is not None:
                import time
                state = updates.State()
                state.record(release, time.time())
                state.save()
            GLib.idle_add(self._checked, release)

        threading.Thread(target=work, daemon=True).start()

    def _checked(self, release):
        if release is None:
            self.check = FAILED
        elif updates.is_newer(release.version, updates.current()):
            self.check = FOUND
            updates.open_dialog("--update")
        else:
            self.check = LATEST
        self._fill_update_card()
        return False

    def _key(self, _window, event):
        if event.keyval == Gdk.KEY_Escape:
            self.destroy()
            return True
        return False


def main(argv):
    if Gtk is None or Gdk.Screen.get_default() is None:
        print("নুকতা বাংলা: this window needs GTK 3 (python3-gi).", file=sys.stderr)
        return 1
    brand_application()
    provider = Gtk.CssProvider()
    provider.load_from_data(CSS)
    Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), provider,
                                             Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
    AboutWindow().show_all()
    Gtk.main()
    return 0


if __name__ == "__main__":
    from . import crash
    crash.install("about")
    sys.exit(main(sys.argv))
