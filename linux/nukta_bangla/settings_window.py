"""The settings window: the Linux counterpart of ``Sources/NuktaInputMethod/SettingsWindow.swift``
and the Windows settings program (``windows/src/bin/settings.rs``), with the same cards, words and
order.

    python3 -m nukta_bangla.settings_window

It runs as its own process (``shortcuts.open_dialog("settings_window")``, from the top-bar menu's
**সেটিংস**, or the app launcher ``nukta-bangla-settings``), so IBus never waits for a window and the
engines never load GTK. Everything it changes goes to ``settings.json`` (settings.py), which the
engines re-read on the next focus change.

The head has the layout switch: ফোনেটিক or বিজয়. On Linux the layout is the IBus engine, so the switch
asks IBus to change the global engine. With Bijoy only the cards for both
layouts show (আপডেট, সমস্যা বা মতামত), across the whole width; with phonetic the phonetic cards
fill a second column.

At the very bottom, a small link: নুকতা বাংলা আনইন্সটল করুন (uninstall.py) asks first, then
removes the keyboard and opens the website's form asking why.

What Windows has and Linux leaves out: the on/off sound (the desktop switches input sources, and
plays no sound of ours) and where the word list opens (IBus places it).
"""

import os
import sys
import threading

try:
    import gi
    gi.require_version("Gtk", "3.0")
    gi.require_version("Gdk", "3.0")
    from gi.repository import Gdk, GdkPixbuf, GLib, Gtk
except (ImportError, ValueError):
    Gtk = None

from . import uninstall, updates
from .settings import Settings, data_directory

WIDTH = 860
PAD = 24
GAP = 16
#: At most this tall (less on a short screen), as on Windows and macOS; the rest scrolls.
MAX_HEIGHT = 640

#: The two engines (nukta-bangla.xml) and the layout each is.
ENGINES = {"bijoy": "nukta-bangla", "phonetic": "nukta-bangla-phonetic"}

#: লেখার ধরন: the three modes, as macOS and Windows word them.
MODES = (
    ("phoneticFirst", "ফোনেটিক আগে", "যেমন লিখবেন, তেমন বসবে। যে শব্দ বাছবেন, পরের বার সেটা আগে আসবে।"),
    ("smart", "স্মার্ট", "ঠিক বানানের শব্দ নিজেই বসে: sonar → সোনার"),
    ("phoneticOnly", "শুধু ফোনেটিক", "শব্দের লিস্ট আসে না।"),
)

#: দরকারি শর্টকাট: the keys while a word is being typed. GNOME switches input sources with
#: Super+Space; the whole word goes with Ctrl+⌫ (or Alt+⌫, linux/README.md).
KEYS = (
    (("Super", "+", "Space"), "বাংলা চালু বা বন্ধ"),
    (("Space",), "শব্দ বসে, সাথে স্পেস"),
    (("Enter",), "শব্দ বসে, লাইন বদলায় না"),
    (("↑", "↓", "বা", "Tab"), "অন্য শব্দে যায়"),
    (("1", "থেকে", "9"), "ওই নম্বরের শব্দ বসে"),
    (("Esc",), "লেখাটা বাতিল"),
    (("Ctrl", "+", "Backspace"), "পুরো শব্দ মোছে"),
)
JOINERS = ("+", "বা", "থেকে")

USAGE_DETAIL = "ক্র্যাশ রিপোর্ট, ব্যবহারের পরিসংখ্যান চালু থাকলে কিবোর্ডটিকে আরও উন্নত করা যায়।"
FOOT = "বদলালে সাথে সাথে সব অ্যাপে কাজ করে"
UNINSTALL_LINK = "নুকতা বাংলা আনইন্সটল করুন"
UNINSTALL_QUESTION = "নুকতা বাংলা আনইন্সটল করবেন?"
UNINSTALL_LEAD = ("কিবোর্ডটা এই কম্পিউটার থেকে সরে যাবে। এর জন্য আপনার পাসওয়ার্ড লাগতে পারে। "
                  "পরে আবার চাইলে ওয়েবসাইট থেকে নামাতে পারবেন।")
UNINSTALL_WIPE = "আমার সেটিংস আর কিবোর্ড যা শিখেছে, সেগুলোও মুছে দিন"

CSS = b"""
.nukta { background-color: #0D0807; color: rgba(255, 255, 255, 0.92); }
.nukta label { color: rgba(255, 255, 255, 0.92); font-size: 14px; }
.nukta .name { font-size: 21px; font-weight: 700; }
.nukta .dim { color: rgba(255, 255, 255, 0.56); font-size: 12.5px; }
.nukta .faint { color: rgba(255, 255, 255, 0.32); font-size: 12px; }
.nukta .orange { color: #E87A1E; font-size: 12px; }
.nukta .heading { font-size: 15px; font-weight: 600; }
.nukta .big { font-size: 24px; font-weight: 700; }
.nukta .caption { color: #E87A1E; font-size: 12px; font-weight: 600; }
/* The About window's glow behind the logo (Mac: Glow, 80 by 52 wider than the logo). */
.nukta .glow { background-image: radial-gradient(ellipse closest-side, rgba(232, 122, 30, 0.28),
                                                 rgba(232, 122, 30, 0)); padding: 14px 40px; }
.nukta .pill { background-color: #241C1A; border: 1px solid #2D2827; border-radius: 99px;
               padding: 2px 10px; font-size: 12px; }
/* The space inside a card is CSS padding: a styled GtkBox ignores set_border_width, and the rows
   then ran up to the border and past it. */
.nukta .card { background-color: #161110; border: 1px solid #2D2827; border-radius: 10px;
               padding: 14px 16px; }
.nukta .card.tight { padding: 12px 14px; }
.nukta .rule { background-color: #2D2827; min-height: 1px; }
.nukta button { background-image: none; background-color: #241C1A; border: 1px solid #2D2827;
                box-shadow: none; text-shadow: none; border-radius: 6px; padding: 6px 14px; }
.nukta button:hover { background-color: #2B2220; }
.nukta button:disabled { opacity: 0.5; }
.nukta button.small { padding: 3px 10px; }
.nukta button.small label { font-size: 12px; }
.nukta .seg { background-color: #241C1A; border: 1px solid #2D2827; border-radius: 8px; padding: 3px; }
.nukta .seg button { border: none; background-color: transparent; border-radius: 6px; padding: 6px 10px; }
.nukta .seg button:hover { background-color: #2B2220; }
.nukta .seg button.on, .nukta .mode.on, .nukta switch:checked {
    background-image: linear-gradient(63deg, #D13A0E, #E87A1E); }
.nukta .seg button.on label { color: #FFFFFF; font-weight: 600; }
.nukta .seg .tile { background-color: rgba(255, 255, 255, 0.06); border: 1px solid #2D2827;
                    border-radius: 8px; min-width: 34px; min-height: 34px; }
.nukta .seg button.on .tile { background-color: rgba(255, 255, 255, 0.18); border-color: rgba(255, 255, 255, 0.22); }
.nukta .seg .sub { font-size: 11.5px; color: rgba(255, 255, 255, 0.45); }
.nukta .seg button.on .sub { color: rgba(255, 255, 255, 0.75); }
.nukta .mode { border-radius: 8px; padding: 10px 12px; }
.nukta .mode.on label { color: #FFFFFF; }
.nukta .mode.on .dim { color: rgba(255, 255, 255, 0.8); }
.nukta .tag { color: #E87A1E; font-size: 12px; }
.nukta .mode.on .tag { color: #FFFFFF; }
.nukta .keycap { background-color: #241C1A; border: 1px solid #2D2827; border-radius: 5px;
                 padding: 1px 7px; font-size: 12px; }
.nukta switch { background-color: #241C1A; border: 1px solid #2D2827; border-radius: 99px; }
.nukta switch slider { background-image: none; background-color: #FFFFFF; border: none;
                       border-radius: 99px; min-width: 18px; min-height: 18px; box-shadow: none; }
.nukta label link:link, .nukta label link:visited { color: rgba(255, 255, 255, 0.92); }
/* Uninstall: the small link under everything, and the question's one red button. */
.nukta button.link { background-color: transparent; border: none; padding: 0 4px; }
.nukta button.link label { color: rgba(255, 255, 255, 0.56); font-size: 12px; }
.nukta button.link:hover label { color: rgba(255, 255, 255, 0.92); }
.nukta button.red { background-color: #C42B1C; border-color: transparent; }
.nukta button.red:hover { background-color: #D4392A; }
.nukta button.red label { color: #FFFFFF; font-weight: 600; }
"""


# MARK: What the window shows (no GTK: tested in tests/test_settings_window.py)

def layout_of(engine_name, remembered=None):
    """The layout to show: the IBus engine in use if it is one of ours, else the one the usage
    file remembers (the last one typed in), else phonetic, as on the other platforms."""
    for layout, engine in ENGINES.items():
        if engine_name == engine:
            return layout
    return remembered if remembered in ENGINES else "phonetic"


def count_text(number, none, some):
    """"এখনো একটাও নেই।" or "৩টা আছে।"; nothing when it couldn't be counted."""
    if number is None:
        return ""
    return none if number == 0 else f"{updates.bangla_digits(str(number))}{some}"


#: What "এখনই দেখুন" last found: its words and their colour class.
IDLE, CHECKING, LATEST, FOUND, FAILED = range(5)


def check_text(check):
    return {
        IDLE: (f"এখন ভার্সন {updates.bangla_digits(updates.current())}", "dim"),
        CHECKING: ("দেখা হচ্ছে…", "dim"),
        LATEST: ("এটাই নতুন ভার্সন।", None),
        FOUND: ("নতুন ভার্সন এসেছে।", "orange-text"),
        FAILED: ("দেখা গেল না। ইন্টারনেট চালু করে আবার চেষ্টা করুন।", "dim"),
    }[check]


def counts(directory=None):
    """How many shortcuts and learned words there are, or None each when riti isn't here (a
    Bijoy-only install)."""
    try:
        from . import learning
        summary = learning.summary(directory or data_directory())
        return summary.get("shortcuts", 0), summary.get("learned", 0)
    except Exception:       # no riti library, or an unreadable store: shown without counts
        return None, None


def phonetic_installed():
    try:
        from . import riti
        return riti.available()
    except Exception:
        return False


# MARK: IBus: which layout, and switching it

def _bus():
    try:
        gi.require_version("IBus", "1.0")
        from gi.repository import IBus
        bus = IBus.Bus()
        return bus if bus.is_connected() else None
    except Exception:
        return None


def current_engine():
    bus = _bus()
    if bus is None:
        return None
    try:
        engine = bus.get_global_engine()
        return engine.get_name() if engine is not None else None
    except Exception:
        return None


def switch_engine(layout):
    """Asks IBus to type in `layout` from now on. False if it couldn't."""
    bus = _bus()
    if bus is None:
        return False
    try:
        return bool(bus.set_global_engine(ENGINES[layout]))
    except Exception:
        return False


def remembered_layout():
    try:
        from . import usage
        return usage.State().layout
    except Exception:
        return None


# MARK: The window

def _label(text, *classes, wrap=False, xalign=0.0):
    label = Gtk.Label(label=text, xalign=xalign)
    if wrap:
        label.set_line_wrap(True)
        label.set_max_width_chars(1)        # wrap to the width it is given, not its text's
    for name in classes:
        label.get_style_context().add_class(name)
    return label


def _add_class(widget, *names):
    for name in names:
        widget.get_style_context().add_class(name)
    return widget


def _icon(name, size=16):
    image = Gtk.Image.new_from_icon_name(name, Gtk.IconSize.MENU)
    image.set_pixel_size(size)
    return image


def _rule():
    rule = Gtk.Box()
    return _add_class(rule, "rule")


def _icon_path(name="nukta-bangla.svg"):
    """The square নু. icon (the window's own icon), or "nu-logo.svg": the 37 × 28 logo the windows
    draw, the same as Resources/nu-icon.svg on macOS and Windows."""
    return os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "icons", name)


def _logo(width):
    """The brand logo `width` pixels wide, at its own 37 × 28 shape; None if it can't be read."""
    try:
        pixbuf = GdkPixbuf.Pixbuf.new_from_file_at_scale(_icon_path("nu-logo.svg"), width, -1, True)
        return Gtk.Image.new_from_pixbuf(pixbuf)
    except Exception:
        return None


#: The settings launcher's file name without ".desktop": a window whose program name is this is
#: grouped under that launcher, with its icon, in the dock.
APPLICATION_ID = "nukta-bangla-settings"


def brand_application():
    """Every window runs as a process of its own (``python3 -m nukta_bangla.…``), and the desktop
    would otherwise show each as a second, icon-less "python3" entry next to the launcher."""
    GLib.set_prgname(APPLICATION_ID)
    Gdk.set_program_class(APPLICATION_ID)
    Gtk.Window.set_default_icon_name("nukta-bangla")


class SettingsWindow(Gtk.Window if Gtk else object):
    def __init__(self):
        super().__init__(title="নুকতা বাংলা — সেটিংস")
        self.settings = Settings()
        self.phonetic_ok = phonetic_installed()
        layout = layout_of(current_engine(), remembered_layout())
        self.layout = layout if self.phonetic_ok else "bijoy"
        self.check = IDLE
        self.counts = counts() if self.phonetic_ok else (None, None)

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
        # Back from a dialog (shortcuts, what it learned) or a hand edit of the file: show it.
        self.connect("focus-in-event", self._focused)

        self.scroller = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        screen = Gdk.Screen.get_default()
        available = screen.get_height() - 60 if screen is not None else MAX_HEIGHT
        self.scroller.set_max_content_height(max(240, min(MAX_HEIGHT, available)))
        self.scroller.set_propagate_natural_height(True)
        self.add(self.scroller)
        self._render()

    # MARK: Building

    def _render(self):
        """Builds the content from the settings; the place it was scrolled to is kept."""
        adjustment = self.scroller.get_vadjustment()
        previous = adjustment.get_value()
        for child in self.scroller.get_children():
            self.scroller.remove(child)
            child.destroy()

        phonetic = self.layout == "phonetic"
        full = WIDTH - 2 * PAD
        column = (full - GAP) // 2
        left_width = column if phonetic else full

        stack = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14)
        stack.set_margin_top(16)
        stack.set_margin_bottom(18)
        stack.set_margin_start(PAD)
        stack.set_margin_end(PAD)
        stack.pack_start(self._head(), False, False, 6)

        left = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=GAP)
        for card in (self._update_card(), self._feedback_card()):
            left.pack_start(card, False, False, 0)
        if phonetic:
            left.pack_start(self._keys_card(), False, False, 0)
        left.set_size_request(left_width, -1)
        columns = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=GAP)
        columns.pack_start(left, False, False, 0)
        left.set_valign(Gtk.Align.START)
        if phonetic:
            right = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=GAP)
            for card in (self._typing_card(), self._list_card(), self._look_card(), self._data_card()):
                right.pack_start(card, False, False, 0)
            right.set_size_request(column, -1)
            right.set_valign(Gtk.Align.START)
            columns.pack_start(right, False, False, 0)
        stack.pack_start(columns, False, False, 0)
        stack.pack_start(_label(FOOT, "faint", xalign=0.5), False, False, 0)
        # Not a button: a small underlined link, so it isn't clicked by mistake.
        link = _add_class(Gtk.Button(), "link")
        link.set_relief(Gtk.ReliefStyle.NONE)
        text = Gtk.Label()
        text.set_markup(f"<u>{GLib.markup_escape_text(UNINSTALL_LINK)}</u>")
        link.add(text)
        link.set_halign(Gtk.Align.CENTER)
        link.connect("clicked", self._uninstall)
        stack.pack_start(link, False, False, 0)

        self.scroller.add(stack)
        self.scroller.show_all()
        GLib.idle_add(lambda: adjustment.set_value(min(previous, adjustment.get_upper())) and False)

    def _head(self):
        """Logo, name and version on the left; the layout switch on the right."""
        head = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=14)
        logo = _logo(49)
        if logo is not None:
            head.pack_start(logo, False, False, 0)
        brand = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
        brand.set_valign(Gtk.Align.CENTER)
        brand.pack_start(_label("নুকতা বাংলা", "name"), False, False, 0)
        brand.pack_start(_label(f"সেটিংস · ভার্সন {updates.bangla_digits(updates.current())}", "dim"),
                         False, False, 0)
        head.pack_start(brand, True, True, 0)

        switch = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        switch.set_size_request(360, -1)
        segments = _add_class(Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=3), "seg")
        segments.set_homogeneous(True)
        # Phonetic first, Bijoy second.
        for layout, title, sub, icon in (("phonetic", "ফোনেটিক", "ami → আমি", "accessories-character-map-symbolic"),
                                         ("bijoy", "বিজয়", "চেনা বিজয়", "input-keyboard-symbolic")):
            button = Gtk.Button()
            inside = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
            tile = _add_class(Gtk.Box(), "tile")
            image = _icon(icon, 18)
            image.set_hexpand(True)
            image.set_valign(Gtk.Align.CENTER)
            tile.pack_start(image, True, True, 0)
            inside.pack_start(tile, False, False, 0)
            words = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            words.set_valign(Gtk.Align.CENTER)
            words.pack_start(_label(title), False, False, 0)
            words.pack_start(_label(sub, "sub"), False, False, 0)
            inside.pack_start(words, True, True, 0)
            button.add(inside)
            if layout == self.layout:
                _add_class(button, "on")
            if layout == "phonetic" and not self.phonetic_ok:
                button.set_sensitive(False)
                button.set_tooltip_text("ফোনেটিক ইন্সটল করা নেই")
            button.connect("clicked", self._pick_layout, layout)
            segments.pack_start(button, True, True, 0)
        switch.pack_start(segments, False, False, 0)

        under = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
        under.pack_start(_icon("system-shutdown-symbolic", 12), False, False, 2)
        under.pack_start(_label("বাংলা চালু/বন্ধ:", "dim"), False, False, 0)
        under.pack_start(_add_class(Gtk.Label(label="Super + Space"), "keycap"), False, False, 0)
        bijoy = self.layout == "bijoy"
        guide = _add_class(Gtk.Button(), "small")
        inside = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
        inside.pack_start(_icon("dialog-information-symbolic", 13), False, False, 0)
        inside.pack_start(Gtk.Label(label="কোন বোতামে কী" if bijoy else "কীভাবে লিখবেন"), False, False, 0)
        guide.add(inside)
        guide.connect("clicked", self._open_guide)
        under.pack_end(guide, False, False, 0)
        switch.pack_start(under, False, False, 0)
        head.pack_end(switch, False, False, 0)
        return head

    def _card(self, icon, title, rows, enabled=True):
        card = _add_class(Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10), "card")
        heading = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        heading.pack_start(_icon(icon, 15), False, False, 0)
        heading.pack_start(_label(title, "heading"), False, False, 0)
        card.pack_start(heading, False, False, 2)
        for index, row in enumerate(rows):
            if index > 0 and row is not None:
                card.pack_start(_rule(), False, False, 0)
            if row is not None:
                card.pack_start(row, False, False, 0)
        if not enabled:
            # Shown, but not for changing (the list's cards, with phonetic-only).
            card.set_sensitive(False)
            card.set_opacity(0.4)
        return card

    def _toggle_row(self, title, on, changed, detail=None, extra=None):
        row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=16)
        words = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
        words.pack_start(_label(title), False, False, 0)
        if detail:
            words.pack_start(_label(detail, "dim", wrap=True), False, False, 0)
        if extra is not None:
            words.pack_start(extra, False, False, 0)
        row.pack_start(words, True, True, 0)
        switch = Gtk.Switch(active=on)
        switch.set_valign(Gtk.Align.CENTER)
        switch.connect("notify::active", lambda s, _p: changed(s.get_active()))
        row.pack_end(switch, False, False, 0)
        return row

    def _button_row(self, text, label, clicked, icon=None, title=None):
        row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=16)
        words = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        if title:
            line = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
            if icon:
                line.pack_start(_icon(icon, 14), False, False, 0)
            line.pack_start(_label(title), False, False, 0)
            words.pack_start(line, False, False, 0)
        words.pack_start(_label(text, "dim", wrap=True), False, False, 0)
        row.pack_start(words, True, True, 0)
        button = Gtk.Button(label=label)
        button.set_valign(Gtk.Align.END if title else Gtk.Align.CENTER)
        button.connect("clicked", lambda _b: clicked())
        row.pack_end(button, False, False, 0)
        return row

    def _choice_row(self, title, choices, picked, changed, detail=None):
        """A title on the left and a two-way switch on the right (কোলন / বিসর্গ, উপর-নিচে / পাশাপাশি)."""
        row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=16)
        words = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
        words.pack_start(_label(title), False, False, 0)
        if detail:
            words.pack_start(_label(detail, "dim", wrap=True), False, False, 0)
        row.pack_start(words, True, True, 0)
        segments = _add_class(Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=3), "seg")
        segments.set_homogeneous(True)
        segments.set_size_request(190, -1)
        segments.set_valign(Gtk.Align.CENTER)
        for value, text in choices:
            button = Gtk.Button(label=text)
            if value == picked:
                _add_class(button, "on")
            button.connect("clicked", lambda _b, v=value: changed(v))
            segments.pack_start(button, True, True, 0)
        row.pack_end(segments, False, False, 0)
        return row

    # MARK: The cards

    def _update_card(self):
        s = self.settings
        status_text, status_class = check_text(self.check)
        status = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=16)
        label = _label(status_text, wrap=True)
        if status_class == "orange-text":
            label.get_style_context().add_class("orange")
        elif status_class:
            label.get_style_context().add_class(status_class)
        status.pack_start(label, True, True, 0)
        button = Gtk.Button(label="এখনই দেখুন")
        button.set_sensitive(self.check != CHECKING)
        button.set_valign(Gtk.Align.CENTER)
        button.connect("clicked", self._check_now)
        status.pack_end(button, False, False, 0)
        return self._card("view-refresh-symbolic", "আপডেট", [
            self._toggle_row("অটোমেটিক আপডেট", s.auto_update_check, self._change(s.set_auto_update_check)),
            status,
        ])

    def _feedback_card(self):
        s = self.settings
        feedback = self._button_row("সমস্যা বা পরামর্শ থাকলে আমাদের জানান।", "মতামত দিন",
                                    lambda: self._open_uri(updates.feedback_url()))
        # The usage switch (usage.py), and the privacy policy underlined for what it sends.
        link = Gtk.Label(xalign=0)
        link.set_markup(f'<a href="{GLib.markup_escape_text(updates.privacy_url())}">প্রাইভেসি পলিসি</a>')
        link.get_style_context().add_class("dim")
        link.connect("activate-link", lambda _l, uri: self._open_uri(uri) or True)
        stats = self._toggle_row("কিবোর্ড উন্নত করতে সাহায্য করুন", s.send_usage_stats,
                                 self._change(s.set_send_usage_stats), detail=USAGE_DETAIL, extra=link)
        return self._card("mail-send-symbolic", "সমস্যা বা মতামত", [feedback, stats])

    def _keys_card(self):
        grid = Gtk.Grid(column_spacing=14, row_spacing=9)
        for row, (keys, meaning) in enumerate(KEYS):
            line = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=5)
            line.set_halign(Gtk.Align.END)
            for key in keys:
                if key in JOINERS:
                    line.pack_start(_label(key, "dim"), False, False, 0)
                else:
                    line.pack_start(_add_class(Gtk.Label(label=key), "keycap"), False, False, 0)
            grid.attach(line, 0, row, 1, 1)
            grid.attach(_label(meaning), 1, row, 1, 1)
        return self._card("input-keyboard-symbolic", "দরকারি শর্টকাট", [grid])

    def _typing_card(self):
        s = self.settings
        modes = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        for index, (mode, title, detail) in enumerate(MODES):
            button = _add_class(Gtk.Button(), "mode")
            inside = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
            line = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
            line.pack_start(_label(title), False, False, 0)
            if index == 0:
                line.pack_start(_label("পরামর্শ", "tag"), False, False, 0)
            inside.pack_start(line, False, False, 0)
            inside.pack_start(_label(detail, "dim", wrap=True), False, False, 0)
            button.add(inside)
            if mode == s.typing_mode:
                _add_class(button, "on")
            button.connect("clicked", lambda _b, m=mode: self._change(s.set_typing_mode)(m))
            modes.pack_start(button, False, False, 0)
        colon = self._choice_row(": চাপলে কী বসবে", ((False, "কোলন  :"), (True, "বিসর্গ  দুঃ")),
                                 s.colon_is_bisarga, self._change(s.set_colon_is_bisarga),
                                 detail="দুঃখ-র মতো শব্দ লিস্টে সবসময় পাবেন।")
        return self._card("insert-text-symbolic", "লেখার ধরন", [modes, colon])

    def _list_card(self):
        s = self.settings
        rows = [self._toggle_row(title, on, self._change(setter), detail=detail) for title, detail, on, setter in (
            ("অটোকারেক্ট", "ভুল বানান ঠিক করে দেখায়", s.autocorrect, s.set_autocorrect),
            ("ইমোজি", "হাসি → 😄", s.emoji, s.set_emoji),
            ("ইংরেজি শব্দ", "ইংরেজিটাও লিস্টে থাকে: ami", s.english_word, s.set_english_word),
        )]
        return self._card("view-list-symbolic", "শব্দের লিস্ট", rows, enabled=s.typing_mode != "phoneticOnly")

    def _look_card(self):
        s = self.settings
        # Where the list opens is IBus's to decide on Linux: only how it is laid out.
        direction = self._choice_row("লিস্ট সাজানো", (("vertical", "উপর-নিচে"), ("horizontal", "পাশাপাশি")),
                                     s.popup_direction, self._change(s.set_popup_direction))
        return self._card("view-grid-symbolic", "লিস্ট দেখানো", [direction],
                          enabled=s.typing_mode != "phoneticOnly")

    def _data_card(self):
        shortcuts, learned = self.counts
        from .shortcuts import open_dialog
        rows = [
            self._button_row(
                "ছোট করে লিখলে পুরোটা আসে: asw → আসসালামু আলাইকুম। "
                + count_text(shortcuts, "এখনো একটাও নেই।", "টা আছে।"),
                "যোগ করুন…", lambda: open_dialog("shortcuts_dialog"),
                icon="starred-symbolic", title="আপনার শর্টকাট করা শব্দ"),
            self._button_row(
                "নতুন শব্দ দুবার লিখলে মনে রাখে: raf → রাফসান। "
                + count_text(learned, "এখনো কিছু শেখেনি।", "টা শিখেছে।"),
                "দেখুন…", lambda: open_dialog("learned_dialog"),
                icon="emblem-favorite-symbolic", title="কিবোর্ড যা শিখেছে"),
        ]
        return self._card("folder-documents-symbolic", "শর্টকাট ও ডাটা", rows,
                          enabled=self.settings.typing_mode != "phoneticOnly")

    # MARK: Doing

    def _change(self, setter):
        """A setter that saves, then redraws the window (a mode can grey cards out)."""
        def changed(value):
            setter(value)
            GLib.idle_add(lambda: self._render() and False)
        return changed

    def _pick_layout(self, _button, layout):
        if layout == self.layout:
            return
        switch_engine(layout)
        self.layout = layout
        # After the click is handled: the window's widgets, this button too, are rebuilt.
        GLib.idle_add(lambda: self._render() and False)

    def _open_guide(self, _button):
        from .guide_dialog import open_guide
        open_guide(self.layout)

    def _open_uri(self, uri):
        try:
            Gtk.show_uri_on_window(self, uri, Gdk.CURRENT_TIME)
        except Exception as error:
            print(f"নুকতা বাংলা: cannot open {uri} — {error}", file=sys.stderr)

    def _check_now(self, _button):
        """"এখনই দেখুন": asks GitHub now. A new version opens the update dialog, even one skipped
        before (the user asked)."""
        self.check = CHECKING
        GLib.idle_add(lambda: self._render() and False)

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
        self._render()
        return False

    # MARK: আনইন্সটল

    def _uninstall(self, _button):
        """Asks first (বাতিল is the default), then runs the uninstaller off the window's thread."""
        dialog = Gtk.Dialog(title="নুকতা বাংলা আনইন্সটল", transient_for=self, modal=True)
        _add_class(dialog, "nukta")
        dialog.set_resizable(False)
        box = dialog.get_content_area()
        box.set_spacing(12)
        for side in ("top", "bottom", "start", "end"):
            getattr(box, f"set_margin_{side}")(20)
        box.pack_start(_label(UNINSTALL_QUESTION, "heading"), False, False, 0)
        lead = _label(UNINSTALL_LEAD, "dim", wrap=True)
        lead.set_max_width_chars(52)
        box.pack_start(lead, False, False, 0)
        tick = Gtk.CheckButton(label=UNINSTALL_WIPE)
        box.pack_start(tick, False, False, 0)
        dialog.add_button("বাতিল", Gtk.ResponseType.CANCEL)
        _add_class(dialog.add_button("আনইন্সটল করুন", Gtk.ResponseType.OK), "red")
        dialog.set_default_response(Gtk.ResponseType.CANCEL)
        dialog.show_all()
        dialog.get_widget_for_response(Gtk.ResponseType.CANCEL).grab_focus()
        answer = dialog.run()
        wipe = tick.get_active()
        dialog.destroy()
        if answer != Gtk.ResponseType.OK:
            return
        argv = uninstall.command()
        if argv is None:
            self._tell("আনইন্সটল হলো না",
                       "এখান থেকে সরানো যাচ্ছে না। টার্মিনালে নুকতা বাংলার uninstall.sh চালিয়ে সরান।")
            return
        self.set_sensitive(False)

        def work():
            code = uninstall.run(argv)
            if code == 0:
                uninstall.finish(wipe)
            GLib.idle_add(self._uninstalled, code)

        threading.Thread(target=work, daemon=True).start()

    def _uninstalled(self, code):
        self.set_sensitive(True)
        if code in uninstall.CANCELLED:
            return False
        if code != 0:
            self._tell("আনইন্সটল হলো না", "কিবোর্ডটা সরানো গেল না। আবার চেষ্টা করুন।")
            return False
        self._open_uri(updates.uninstall_form_url())
        self._tell("নুকতা বাংলা সরানো হয়েছে",
                   "কিবোর্ডের তালিকা থেকেও সরানো হয়েছে। ব্রাউজারে একটা ছোট ফর্ম খুলছে। "
                   "কেন সরালেন জানালে আমাদের উপকার হবে, না চাইলে বন্ধ করে দিন।")
        self.destroy()
        return False

    def _tell(self, title, text):
        dialog = Gtk.Dialog(title="নুকতা বাংলা", transient_for=self, modal=True)
        _add_class(dialog, "nukta")
        dialog.set_resizable(False)
        box = dialog.get_content_area()
        box.set_spacing(10)
        for side in ("top", "bottom", "start", "end"):
            getattr(box, f"set_margin_{side}")(20)
        box.pack_start(_label(title, "heading"), False, False, 0)
        body = _label(text, "dim", wrap=True)
        body.set_max_width_chars(52)
        box.pack_start(body, False, False, 0)
        dialog.add_button("ঠিক আছে", Gtk.ResponseType.OK)
        dialog.show_all()
        dialog.run()
        dialog.destroy()

    def _focused(self, *_):
        changed = self.settings.reload_if_changed()
        now = counts() if self.phonetic_ok else (None, None)
        if changed or now != self.counts:
            self.counts = now
            self._render()
        return False

    def _key(self, _window, event):
        if event.keyval == Gdk.KEY_Escape:
            self.destroy()
            return True
        return False


def main(argv):
    from . import crash
    crash.install("settings")
    if Gtk is None or Gdk.Screen.get_default() is None:
        print("নুকতা বাংলা: the settings window needs GTK 3 (python3-gi).", file=sys.stderr)
        return 1
    brand_application()
    provider = Gtk.CssProvider()
    provider.load_from_data(CSS)
    Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), provider,
                                             Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
    SettingsWindow().show_all()
    Gtk.main()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
