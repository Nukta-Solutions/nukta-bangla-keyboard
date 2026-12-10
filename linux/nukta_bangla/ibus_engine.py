"""The IBus layer: turns key events into Nukta Bangla text.

This is the Linux counterpart of ``Sources/NuktaInputMethod`` on macOS. IBus gives us a real
preedit (the underlined syllable in progress), so the syllable can be reordered freely while it is
being typed and only final text ever reaches the application — none of the rewrite-the-last-few-
characters work the macOS ``ClientWriter`` has to do is needed here.

One engine, one input source, as on macOS: the layout is picked in its top-bar menu (the
counterpart of the macOS **নু.** menu: বিজয় লেআউট, ফোনেটিক, সেটিংস, নুকতা বাংলা সম্পর্কে) or in the
settings window, and kept in settings.json. Bijoy lives here; phonetic typing is
``ibus_phonetic.py``. The engine also runs the daily update check when it gets the focus
(``updates.py``), which also sends the day's ব্যবহারের ডাটা পাঠান ping (``usage.py``).
"""


import gi

gi.require_version("IBus", "1.0")
from gi.repository import GLib, IBus  # noqa: E402

from . import keymap, updates, usage  # noqa: E402
from .engine import Engine  # noqa: E402

# Physical key → character on a US layout, so Bijoy works whatever XKB layout is underneath
# (the same reason the macOS build maps key codes rather than characters). Keys are evdev
# key codes, which is what IBus passes as `keycode`.
US_LAYOUT = {
    16: ("q", "Q"), 17: ("w", "W"), 18: ("e", "E"), 19: ("r", "R"), 20: ("t", "T"),
    21: ("y", "Y"), 22: ("u", "U"), 23: ("i", "I"), 24: ("o", "O"), 25: ("p", "P"),
    30: ("a", "A"), 31: ("s", "S"), 32: ("d", "D"), 33: ("f", "F"), 34: ("g", "G"),
    35: ("h", "H"), 36: ("j", "J"), 37: ("k", "K"), 38: ("l", "L"),
    44: ("z", "Z"), 45: ("x", "X"), 46: ("c", "C"), 47: ("v", "V"), 48: ("b", "B"),
    49: ("n", "N"), 50: ("m", "M"),
    2: ("1", "!"), 3: ("2", "@"), 4: ("3", "#"), 5: ("4", "$"), 6: ("5", "%"),
    7: ("6", "^"), 8: ("7", "&"), 9: ("8", "*"), 10: ("9", "("), 11: ("0", ")"),
    43: ("\\", "|"),
}

# Numeric pad key values (KP_0…KP_9 with Num Lock on; the whole pad is KP_Space…KP_9).
KEYPAD_0, KEYPAD_9 = 0xFFB0, 0xFFB9
KEYPAD_FIRST, KEYPAD_LAST = 0xFF80, 0xFFBD


def us_character(keyval, keycode, state):
    """The character this key event stands for on a US layout, or None.

    Both layouts read keys this way. The physical key wins, so the XKB layout underneath does not
    matter; the key value is the fallback for events that carry no usable key code (virtual
    keyboards, xdotool, remote sessions). Only Shift picks the shifted key — Caps Lock is ignored,
    as on macOS.
    """
    if KEYPAD_0 <= keyval <= KEYPAD_9:
        # The numeric pad's digits type what the top row's do (Bangla digits), with or without Shift.
        return chr(ord("0") + keyval - KEYPAD_0)
    if KEYPAD_FIRST <= keyval <= KEYPAD_LAST:
        # Its other keys (. + - * / and, with Num Lock off, Home, arrows…) are the application's.
        return None
    shift = bool(state & IBus.ModifierType.SHIFT_MASK)
    pair = US_LAYOUT.get(keycode)
    if pair is not None:
        return pair[1] if shift else pair[0]
    unicode_point = IBus.keyval_to_unicode(keyval)
    return unicode_point if unicode_point and len(unicode_point) == 1 else None


# A modifier pressed on its own. IBus sends these as key events too, and they must change
# nothing: Shift on its way to a capital letter (V for ল, B for ণ) used to finish the syllable
# and push a pending kar out before its consonant — প্রাণে came out as প্রােণ.
MODIFIER_KEYVALS = frozenset((
    0xFFE1, 0xFFE2,          # Shift_L, Shift_R
    0xFFE3, 0xFFE4,          # Control_L, Control_R
    0xFFE5, 0xFFE6,          # Caps_Lock, Shift_Lock
    0xFFE7, 0xFFE8,          # Meta_L, Meta_R
    0xFFE9, 0xFFEA,          # Alt_L, Alt_R
    0xFFEB, 0xFFEC,          # Super_L, Super_R
    0xFFED, 0xFFEE,          # Hyper_L, Hyper_R
    0xFF7E, 0xFF7F,          # Mode_switch, Num_Lock
    0xFF14,                  # Scroll_Lock
    0xFE03,                  # ISO_Level3_Shift (AltGr)
))

# Modifiers that mean the keystroke is a shortcut (⌃C, Alt-Tab, Super…), not typing.
SHORTCUT_MASK = (IBus.ModifierType.CONTROL_MASK
                 | IBus.ModifierType.MOD1_MASK      # Alt
                 | IBus.ModifierType.MOD4_MASK      # Super
                 | IBus.ModifierType.MOD5_MASK      # AltGr
                 | IBus.ModifierType.HYPER_MASK
                 | IBus.ModifierType.META_MASK)


#: Input purposes (IBus.InputPurpose) that want English letters whatever the layout, so both layouts
#: leave their keys to the application: a password, a PIN, and the code box of the shortcuts dialog
#: (shortcuts_dialog.py, which marks it as a password box that shows its text).
LATIN_PURPOSES = (8, 9)  # PASSWORD, PIN



#: The top-bar menu, as on macOS without the dots (Asif, 2026-12-08): the two layouts, then সেটিংস
#: and নুকতা বাংলা সম্পর্কে. GNOME lists the input sources above it (নুকতা বাংলা is one of them) and
#: adds its own "Show Keyboard Layout" below.
LAYOUT_ITEMS = (
    ("layout-bijoy", "bijoy", "বিজয় লেআউট"),
    ("layout-phonetic", "phonetic", "ফোনেটিক"),
)
MENU = (
    ("settings", "সেটিংস"),
    ("about", "নুকতা বাংলা সম্পর্কে"),
)


class PickedLayout:
    """The layout picked, বিজয় or ফোনেটিক: one for the whole process, as on macOS and Windows.

    It is the ``layout`` key of settings.json, written by the top-bar menu (`pick`) and the settings
    window. Every engine object in this process sees a pick from the menu at once (another
    application's engine on its next key); one from the settings window, a process of its own, on
    the next focus change (`refresh`).
    """

    _shared = None

    @classmethod
    def shared(cls):
        if cls._shared is None:
            cls._shared = cls()
        return cls._shared

    def __init__(self):
        from .settings import Settings
        self.settings = Settings()
        if not self.settings.layout_saved():
            # Saved once, on the first start, so it never changes by itself: the layout last typed
            # in when the layouts were two input sources of their own, else phonetic, as on macOS.
            self.settings.set_layout(_last_typed_layout() or "phonetic")

    @property
    def layout(self):
        return self.settings.layout

    def pick(self, layout):
        self.settings.set_layout(layout)

    def refresh(self):
        self.settings.reload_if_changed()


def _last_typed_layout():
    try:
        return usage.State().layout
    except Exception:       # an unreadable usage file: no layout remembered
        return None


def phonetic_installed():
    """riti is there, so the menu offers ফোনেটিক. Looked for without loading it."""
    from . import riti
    return riti.installed()


class NuktaBanglaEngine(IBus.Engine):
    """নুকতা বাংলা: one input source that types with the layout picked in its menu.

    Each application gets an engine object of its own. It hands every key to the layout's own
    layer, `BijoyTyping` below or ``ibus_phonetic.PhoneticTyping``, made the first time it is
    needed so the Bijoy layout never loads riti. A layout that changed since the last key (picked
    in another application, or the settings window) first finishes what the old one was typing.

    PyGObject hooks up a ``do_*`` method only where it is written in the class's own body, so every
    vfunc is here and passes the call on.
    """

    __gtype_name__ = "NuktaBanglaEngine"

    def __init__(self):
        super().__init__()
        self._bijoy = BijoyTyping(self)
        self._phonetic = None
        #: The layout this context types with, and its layer.
        self._layout = None
        self._layer = None
        #: A box that asks for English letters (a password, the shortcut code): set by IBus.
        self.latin_only = False
        #: The application can tell us the text around the cursor (IBus surrounding text).
        self.surrounding = False

    # MARK: which layout

    def _wanted_layout(self):
        """The layout picked, or Bijoy while phonetic typing can't run (no riti)."""
        layout = PickedLayout.shared().layout
        if layout == "phonetic":
            from .ibus_phonetic import PhoneticSession
            if PhoneticSession.shared() is None:
                return "bijoy"
        return layout

    def _typing(self):
        """The layer for the layout picked now; a word left in the previous one is finished."""
        layout = self._wanted_layout()
        if layout != self._layout:
            if self._layer is not None:
                self._layer.finish()
            if layout == "phonetic" and self._phonetic is None:
                from .ibus_phonetic import PhoneticTyping
                self._phonetic = PhoneticTyping(self)
            self._layout = layout
            self._layer = self._phonetic if layout == "phonetic" else self._bijoy
        return self._layer

    def _pick(self, layout):
        """A layout was picked in the menu: finish the word in progress with the layout it was typed
        in, save the pick, and type with it from the next key."""
        if layout == "phonetic":
            from .ibus_phonetic import PhoneticSession
            if PhoneticSession.shared() is None:
                self._show_menu()        # it cannot type: the tick stays where it was
                return
        PickedLayout.shared().pick(layout)
        self._typing()
        self._show_menu()
        usage.pinger.focus_in(self._layout)

    # MARK: the top-bar menu

    def layout_properties(self):
        """The top-bar menu: বিজয় লেআউট and ফোনেটিক (ticked: the one typing), then সেটিংস and
        নুকতা বাংলা সম্পর্কে.

        IBus calls it a property list. Desktops differ in how much of one they display — GNOME shows
        it in the top bar, some desktops not at all — so the settings window has the layout switch
        too. ফোনেটিক is greyed out where riti is not installed.
        """
        # The icon and tooltip are empty: the bindings take no None, and GNOME shows no tooltip.
        blank = IBus.Text.new_from_string("")
        phonetic_ok = phonetic_installed()
        properties = IBus.PropList()
        for key, layout, label in LAYOUT_ITEMS:
            state = IBus.PropState.CHECKED if layout == self._layout else IBus.PropState.UNCHECKED
            properties.append(IBus.Property.new(
                key, IBus.PropType.RADIO, IBus.Text.new_from_string(label), "", blank,
                layout != "phonetic" or phonetic_ok, True, state, None))
        properties.append(IBus.Property.new(
            "separator", IBus.PropType.SEPARATOR, blank, "", blank, True, True,
            IBus.PropState.UNCHECKED, None))
        for key, label in MENU:
            properties.append(IBus.Property.new(
                key, IBus.PropType.NORMAL, IBus.Text.new_from_string(label), "", blank,
                True, True, IBus.PropState.UNCHECKED, None))
        return properties

    def _show_menu(self):
        self.register_properties(self.layout_properties())

    def do_property_activate(self, name, state):
        """A menu item was chosen. A layout: GNOME sends the item clicked as CHECKED and the rest of
        its group as UNCHECKED, so only CHECKED is a pick. The others each open a window of their
        own, in a process of their own."""
        layouts = {key: layout for key, layout, _ in LAYOUT_ITEMS}
        if name in layouts:
            if state == IBus.PropState.CHECKED:
                self._pick(layouts[name])
            return
        windows = {"settings": "settings_window", "about": "about_window"}
        if name in windows:
            from .shortcuts import open_dialog     # here: it loads riti, which Bijoy doesn't need
            open_dialog(windows[name])

    # MARK: keys

    def do_process_key_event(self, keyval, keycode, state):
        if state & IBus.ModifierType.RELEASE_MASK:
            return False
        return self._typing().process_key_event(keyval, keycode, state)

    # The phonetic suggestion list's clicks and page buttons. Bijoy shows no list.

    def do_candidate_clicked(self, index, button, state):
        if self._layer is self._phonetic and self._phonetic is not None:
            self._phonetic.candidate_clicked(index)

    def do_cursor_up(self):
        if self._layer is self._phonetic and self._phonetic is not None:
            self._phonetic.move(-1)

    def do_cursor_down(self):
        if self._layer is self._phonetic and self._phonetic is not None:
            self._phonetic.move(1)

    def do_page_up(self):
        if self._layer is self._phonetic and self._phonetic is not None:
            self._phonetic.move_page(-1)

    def do_page_down(self):
        if self._layer is self._phonetic and self._phonetic is not None:
            self._phonetic.move_page(1)

    # MARK: focus and state

    def do_focus_in(self):
        """Also re-reads the layout (the settings window may have picked one) and runs the daily
        update check (``updates.py``), which also sends the day's ব্যবহারের ডাটা পাঠান ping."""
        PickedLayout.shared().refresh()
        layer = self._typing()
        layer.focus_in()
        self._show_menu()
        usage.pinger.focus_in(self._layout)
        updates.check_if_due()

    def do_focus_in_id(self, object_path, client):  # ibus 1.5.27+
        self.do_focus_in()

    def do_focus_out(self):
        if self._layer is not None:
            self._layer.finish()

    def do_focus_out_id(self, object_path):  # ibus 1.5.27+
        self.do_focus_out()

    def do_reset(self):
        if self._layer is not None:
            self._layer.reset()

    def do_enable(self):
        self.do_focus_in()

    def do_disable(self):
        if self._layer is not None:
            self._layer.disable()

    def do_set_content_type(self, purpose, hints):
        self.latin_only = int(purpose) in LATIN_PURPOSES

    def do_set_capabilities(self, caps):
        self.surrounding = bool(int(caps) & int(IBus.Capabilite.SURROUNDING_TEXT))

    # MARK: output, for both layers

    def set_preedit(self, text):
        ibus_text = IBus.Text.new_from_string(text)
        if text:
            ibus_text.append_attribute(IBus.AttrType.UNDERLINE, IBus.AttrUnderline.SINGLE,
                                       0, len(text))
        self.update_preedit_text(ibus_text, len(text), bool(text))


class BijoyTyping:
    """The Bijoy layout's keys, for one engine object (one application)."""

    def __init__(self, engine):
        self._ibus = engine
        self._engine = Engine()

    def process_key_event(self, keyval, keycode, state):
        if keyval in MODIFIER_KEYVALS:
            return False       # a modifier alone: leave the syllable exactly as it is

        if state & SHORTCUT_MASK or self._ibus.latin_only:
            self.finish()
            return False

        if keyval == IBus.KEY_BackSpace:
            out = self._engine.backspace()
            if out is None:
                return False  # nothing of ours under the cursor: let the application delete
            self._show(out)
            return True

        character = us_character(keyval, keycode, state)
        if keyval in (IBus.KEY_space, IBus.KEY_KP_Space) and self._engine.is_composing:
            # The space goes in with the syllable, not to the application as a key: one that
            # takes the commit late (LibreOffice) would otherwise put the space inside the
            # preedit, where the syllable then replaces it.
            self.finish(" ")
            return True

        if character is None or keymap.key(character) is None:
            # Enter, Tab, arrows, punctuation…: finish the syllable, let the app have the key.
            self.finish()
            return False

        # g after a finished letter (ম typed earlier, or the cursor moved there): the ্ shows on
        # it at once (ম্) if the application tells us the letter. Read only for g, and only when
        # nothing is being composed (the engine knows what it typed itself).
        before = None
        if character == "g" and not self._engine.is_composing:
            before = self._char_before()
        self._engine.set_text_before(before)
        self._show(self._engine.process_character(character))
        return True

    def _char_before(self):
        """The character just before the cursor, or None: the application doesn't give its text
        (many don't), or hasn't sent it yet (IBus asks for it the first time, so the first g in a
        field may not get it)."""
        if not self._ibus.surrounding:
            return None
        try:
            text, cursor, anchor = self._ibus.get_surrounding_text()
            content = text.get_text()
        except (AttributeError, TypeError, ValueError):
            return None
        if cursor != anchor or not 0 < cursor <= len(content):
            return None
        return content[cursor - 1]

    # MARK: focus and state

    def focus_in(self):
        self.reset()

    def reset(self):
        self._engine.reset()
        self._ibus.set_preedit("")

    def disable(self):
        self.finish()

    # MARK: output

    def _show(self, out):
        """Puts finished text into the application and the syllable in progress in the preedit.

        The preedit shows `visible`, not `display`: a kar or ্ with no consonant to sit on yet
        (``প্রা`` then ে, waiting to see which letter it belongs to) is held back, exactly as the
        macOS build holds it back, instead of showing an orphan ``ে`` beside the last word. The key
        is not lost — it reappears as soon as the next letter decides where it goes.
        """
        if out.committed:
            self._ibus.commit_text(IBus.Text.new_from_string(out.committed))
        self._ibus.set_preedit(out.visible)

    def finish(self, extra=""):
        """Finishes the syllable in progress, as a click, a non-Bijoy key or a layout switch does,
        with `extra` (a space) committed after it."""
        text = self._engine.commit().committed + extra
        if text:
            self._ibus.commit_text(IBus.Text.new_from_string(text))
        self._ibus.set_preedit("")


def run(standalone=False):
    """Registers the engine with IBus and runs until the bus goes away.

    `standalone` (``--standalone``) registers the component at run time, for testing the engine
    without installing its XML; IBus itself starts us with ``--ibus``.
    """
    from . import crash
    crash.install("engine")
    IBus.init()
    bus = IBus.Bus()
    loop = GLib.MainLoop()
    bus.connect("disconnected", lambda *_: loop.quit())

    factory = IBus.Factory.new(bus.get_connection())
    factory.add_engine("nukta-bangla", NuktaBanglaEngine.__gtype__)

    if standalone:
        component = IBus.Component.new(
            "org.freedesktop.IBus.NuktaBangla", "নুকতা বাংলা (Nukta Bangla)", _version(),
            "MIT", "Nukta Solutions",
            "https://github.com/Nukta-Solutions/nukta-bangla-keyboard", "", "nukta-bangla")
        # The longname is what desktops show; keep it the same as nukta-bangla.xml.in.
        component.add_engine(IBus.EngineDesc.new(
            "nukta-bangla", "নুকতা বাংলা",
            "Bijoy and phonetic Bangla keyboard layouts, Unicode output", "bn", "MIT", "Nukta Solutions", "", "us"))
        bus.register_component(component)
        bus.set_global_engine_async("nukta-bangla", -1, None, None, None)
    else:
        bus.request_name("org.freedesktop.IBus.NuktaBangla", 0)

    loop.run()


def _version():
    from . import __version__
    return __version__
