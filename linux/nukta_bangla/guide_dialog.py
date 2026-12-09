"""বিজয় লেআউট and ফোনেটিক গাইড: two read-only GTK 3 windows that show how to type. The settings window's
"কোন বোতামে কী" (Bijoy) or "কীভাবে লিখবেন" (phonetic) button runs one as a process of its own
(``open_guide``), so IBus never waits on a window::

    python3 -m nukta_bangla.guide_dialog bijoy
    python3 -m nukta_bangla.guide_dialog phonetic

The design is the two modals in ``windows/design/settings-preview.html``. The same content as
``windows/src/bin/settings/guide.rs`` and ``Sources/NuktaInputMethod/GuideWindow.swift``: keep the
three in step. The keyboard is ``keymap.py`` drawn out; the phonetic examples were checked against
riti's own parser (okkhor): korrm → কর্ম, .` → a full stop, k,, → ক্‌.

GTK is loaded only in that process, never in the engine.
"""

import os
import subprocess
import sys

NB = " "

#: A key: the letter on it, what it types alone, and with Shift. A kar or sign sits on a no-break
#: space, so it isn't drawn on a dotted circle. A width over 0 is a wide key (Tab, Shift…).
ROWS = (
    (("`", "", "", 0), ("1", "১", "", 0), ("2", "২", "", 0), ("3", "৩", "", 0), ("4", "৪", "৳", 0),
     ("5", "৫", "", 0), ("6", "৬", "", 0), ("7", "৭", NB + "ঁ", 0), ("8", "৮", "", 0), ("9", "৯", "", 0),
     ("0", "০", "", 0), ("-", "", "", 0), ("=", "", "", 0), ("Backspace", "", "", 1)),
    (("Tab", "", "", 1), ("Q", "ঙ", NB + "ং", 0), ("W", "য", "য়", 0), ("E", "ড", "ঢ", 0), ("R", "প", "ফ", 0),
     ("T", "ট", "ঠ", 0), ("Y", "চ", "ছ", 0), ("U", "জ", "ঝ", 0), ("I", "হ", "ঞ", 0), ("O", "গ", "ঘ", 0),
     ("P", "ড়", "ঢ়", 0), ("[", "", "", 0), ("]", "", "", 0), ("\\", "ৎ", NB + "ঃ", 0)),
    (("Caps", "", "", 1), ("A", NB + "ৃ", "র্", 0), ("S", NB + "ু", NB + "ূ", 0), ("D", NB + "ি", NB + "ী", 0),
     ("F", NB + "া", "অ", 0), ("G", NB + "্", "।", 0), ("H", "ব", "ভ", 0), ("J", "ক", "খ", 0), ("K", "ত", "থ", 0),
     ("L", "দ", "ধ", 0), (";", "", "", 0), ("'", "", "", 0), ("Enter", "", "", 1)),
    (("Shift", "", "", 1), ("Z", NB + "্র", NB + "্য", 0), ("X", NB + "ো", NB + "ৌ", 0), ("C", NB + "ে", NB + "ৈ", 0),
     ("V", "র", "ল", 0), ("B", "ন", "ণ", 0), ("N", "স", "ষ", 0), ("M", "ম", "শ", 0), (",", "", "", 0),
     (".", "", "", 0), ("/", "", "", 0), ("Shift", "", "", 1)),
)

BIJOY_RULES = (
    ("কার আগে:", "c j → কে,  d j → কি"),
    ("যুক্তাক্ষর:", "মাঝে g দিন, j g k → ক্ত"),
    ("স্বরবর্ণ:", "g তারপর কার, g f → আ, g d → ই"),
    ("রেফ:", "অক্ষরের পরে A, j A → র্ক"),
    ("য-ফলা, র-ফলা:", "j Z → ক্য, j z → ক্র"),
    ("হসন্ত দেখাতে:", "g দুবার, j g g → ক্‌"),
)

VOWELS = (
    ("o", "অ"), ("a", "আ" + NB + "া"), ("i", "ই" + NB + "ি"), ("I", "ঈ" + NB + "ী"), ("u", "উ" + NB + "ু"),
    ("U", "ঊ" + NB + "ূ"), ("rri", "ঋ" + NB + "ৃ"), ("e", "এ" + NB + "ে"), ("OI", "ঐ" + NB + "ৈ"),
    ("O", "ও" + NB + "ো"), ("OU", "ঔ" + NB + "ৌ"),
)

CONSONANTS = (
    ("kh", "খ"), ("gh", "ঘ"), ("Ng", "ঙ"), ("c", "চ"), ("ch", "ছ"), ("jh", "ঝ"),
    ("NG", "ঞ"), ("T", "ট"), ("Th", "ঠ"), ("D", "ড"), ("Dh", "ঢ"), ("N", "ণ"),
    ("th", "থ"), ("dh", "ধ"), ("f", "ফ"), ("v", "ভ"), ("z", "য"), ("sh", "শ"),
    ("Sh", "ষ"), ("R", "ড়"), ("y", "য়"), ("t``", "ৎ"), ("ng", NB + "ং"), ("^", NB + "ঁ"),
)

PHONETIC_RULES = (
    ("যুক্তাক্ষর নিজেই হয়:", "kt → ক্ত, shikkha → শিক্ষা"),
    ("রেফ:", "rr, korrm → কর্ম"),
    ("য-ফলা, ব-ফলা:", "kya → ক্যা, sw → স্ব"),
    ("র-ফলা, ঋ-কার:", "kr → ক্র, krri → কৃ"),
    ("দাঁড়ি:", ". → ।, ইংরেজি ডট .`"),
    ("হসন্ত দেখাতে:", ",, দিন, k,, → ক্‌"),
)

CSS = b"""
.nukta { background-color: #0D0807; color: rgba(255, 255, 255, 0.92); }
.nukta label { color: rgba(255, 255, 255, 0.92); }
.nukta .title { font-size: 18px; font-weight: 700; }
.nukta .dim { color: rgba(255, 255, 255, 0.56); font-size: 12.5px; }
.nukta .faint { color: rgba(255, 255, 255, 0.32); font-size: 10.5px; }
.nukta .orange { color: #E87A1E; }
.nukta .section { color: #E87A1E; font-size: 12px; font-weight: 600; }
.nukta .board { background-color: #161110; border: 1px solid #2D2827; border-radius: 10px; padding: 10px; }
.nukta .key, .nukta .chip { background-color: #241C1A; border: 1px solid #2D2827; border-radius: 6px; }
.nukta .key.off { background-color: rgba(36, 28, 26, 0.45); }
.nukta .key .big { font-size: 19px; }
.nukta .key .shift { color: #E87A1E; font-size: 13px; }
.nukta .chip { padding: 4px 8px; }
.nukta .chip .roman { font-family: monospace; font-size: 12px; color: rgba(255, 255, 255, 0.56); }
.nukta .chip .bangla { font-size: 15px; }
.nukta .rule-name { font-weight: 600; font-size: 13px; }
.nukta .rule { color: rgba(255, 255, 255, 0.56); font-size: 13px; }
"""

KEY_WIDTH = 46
KEY_HEIGHT = 50


def open_guide(kind):
    """Runs the window for ``kind`` ("bijoy" or "phonetic") on its own, so IBus never waits for it."""
    package_parent = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    environment = dict(os.environ)
    environment["PYTHONPATH"] = os.pathsep.join(p for p in (package_parent, environment.get("PYTHONPATH")) if p)
    try:
        subprocess.Popen([sys.executable, "-m", "nukta_bangla.guide_dialog", kind],
                         env=environment, cwd=package_parent, start_new_session=True,
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    except OSError as error:
        print(f"নুকতা বাংলা: cannot open the guide — {error}", file=sys.stderr)


def _window(kind, Gtk, Gdk):
    def label(text, *classes, xalign=0.0):
        widget = Gtk.Label(label=text, xalign=xalign)
        for name in classes:
            widget.get_style_context().add_class(name)
        return widget

    def styled(widget, *classes):
        for name in classes:
            widget.get_style_context().add_class(name)
        return widget

    bijoy = kind == "bijoy"
    window = Gtk.Window(title="নুকতা বাংলা — বিজয় লেআউট" if bijoy else "নুকতা বাংলা — ফোনেটিক গাইড")
    window.get_style_context().add_class("nukta")
    window.set_resizable(False)
    window.connect("destroy", Gtk.main_quit)
    window.connect("key-press-event",
                   lambda w, e: (w.destroy(), True)[1] if e.keyval == Gdk.KEY_Escape else False)

    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
    box.set_border_width(24)
    window.add(box)
    head = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
    if bijoy:
        head.pack_start(label("বিজয় লেআউট", "title"), False, False, 0)
        lead = label("Shift চেপে ধরে বোতাম চাপলে কোণের কমলা অক্ষরটা আসে।", "dim")
    else:
        head.pack_start(label("ফোনেটিক গাইড", "title"), False, False, 0)
        lead = label("যেমন বলেন, ইংরেজি অক্ষরে তেমন লিখুন: ami → আমি। "
                     "ঠিক শব্দটা লিস্ট থেকে বাছুন।", "dim")
        lead.set_line_wrap(True)
        lead.set_max_width_chars(70)
    head.pack_start(lead, False, False, 0)
    box.pack_start(head, False, False, 0)

    if bijoy:
        board = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=5), "board")
        for row in ROWS:
            line = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=5)
            for name, alone, shifted, wide in row:
                key = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=0), "key")
                if wide:
                    # Tab, Shift…: they share what the ordinary keys leave.
                    name_label = label(name, "faint")
                    name_label.set_margin_start(10)
                    key.pack_start(name_label, True, True, 0)
                    key.set_size_request(-1, KEY_HEIGHT)
                    line.pack_start(key, True, True, 0)
                else:
                    if not alone:
                        styled(key, "off")
                    top = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL)
                    corner = label(name, "faint")
                    corner.set_margin_start(5)
                    top.pack_start(corner, False, False, 0)
                    if shifted:
                        mark = label(shifted, "shift", xalign=1.0)
                        mark.set_margin_end(5)
                        top.pack_end(mark, False, False, 0)
                    key.pack_start(top, False, False, 2)
                    key.pack_start(label(alone, "big", xalign=0.5), True, True, 0)
                    key.set_size_request(KEY_WIDTH, KEY_HEIGHT)
                    line.pack_start(key, False, False, 0)
            board.pack_start(line, False, False, 0)
        box.pack_start(board, False, False, 0)
        legend = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=18)
        legend.pack_start(label("বড় অক্ষর: শুধু বোতাম", "dim"), False, False, 0)
        legend.pack_start(label("কমলা: Shift + বোতাম", "orange"), False, False, 0)
        box.pack_start(legend, False, False, 0)
        rules = BIJOY_RULES
    else:
        for heading, items in (("স্বরবর্ণ আর কার", VOWELS),
                               ("যেগুলো একটু আলাদা (বড় হাতের অক্ষরে অন্য বর্ণ: t → ত, T → ট)", CONSONANTS)):
            box.pack_start(label(heading, "section"), False, False, 0)
            grid = Gtk.Grid(row_spacing=5, column_spacing=5, column_homogeneous=True)
            for index, (roman, bangla) in enumerate(items):
                chip = styled(Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6), "chip")
                chip.pack_start(label(roman, "roman"), True, True, 0)
                chip.pack_end(label(bangla, "bangla", xalign=1.0), False, False, 0)
                chip.set_size_request(90, 30)
                grid.attach(chip, index % 6, index // 6, 1, 1)
            box.pack_start(grid, False, False, 0)
        rules = PHONETIC_RULES

    grid = Gtk.Grid(row_spacing=6, column_spacing=22, column_homogeneous=True)
    for index, (name, example) in enumerate(rules):
        line = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
        line.pack_start(label(name, "rule-name"), False, False, 0)
        line.pack_start(label(example, "rule"), False, False, 0)
        grid.attach(line, index % 2, index // 2, 1, 1)
    box.pack_start(grid, False, False, 4)
    return window


def main(argv):
    kind = argv[1] if len(argv) > 1 else "bijoy"
    try:
        import gi

        gi.require_version("Gtk", "3.0")
        gi.require_version("Gdk", "3.0")
        from gi.repository import Gdk, Gtk
    except (ImportError, ValueError):
        Gtk = None
    if Gtk is None or Gdk.Screen.get_default() is None:
        print("নুকতা বাংলা: the guide needs GTK 3 (python3-gi).", file=sys.stderr)
        return 1
    from .settings_window import brand_application
    brand_application()
    provider = Gtk.CssProvider()
    provider.load_from_data(CSS)
    Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), provider,
                                             Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
    window = _window("phonetic" if kind == "phonetic" else "bijoy", Gtk, Gdk)
    window.show_all()
    window.set_position(Gtk.WindowPosition.CENTER)
    Gtk.main()
    return 0


if __name__ == "__main__":
    from . import crash
    crash.install("guide")
    sys.exit(main(sys.argv))
