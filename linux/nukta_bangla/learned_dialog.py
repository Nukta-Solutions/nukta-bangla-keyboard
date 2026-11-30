"""কিবোর্ড যা শিখেছে: what the keyboard has learned, as a small GTK 3 window. The user can forget a
word or everything, and export or import it all. The same dialog as on Windows
(``windows/src/bin/settings/learned.rs``; design: the second dialog in
``windows/design/settings-preview.html``). The layout menu's "কিবোর্ড যা শিখেছে…" runs it as a process
of its own (``shortcuts.open_dialog``), so IBus never waits on a window::

    python3 -m nukta_bangla.learned_dialog

The rules and the files live in riti-bridge (``learning.py`` wraps them); this is only the window.
Everything stays on this computer; the export file goes only where the user saves it.
"""

import sys

from . import learning
from . import shortcuts as store
from .settings import data_directory
from .shortcuts_dialog import CSS, _label

try:
    import gi

    gi.require_version("Gtk", "3.0")
    from gi.repository import Gdk, GLib, Gtk, Pango
except (ImportError, ValueError):
    Gtk = None

WIDTH = 480
#: The export file's suggested name.
FILE_NAME = "nukta-bangla-backup.json"

EXTRA_CSS = b"""
.nukta .chip { background-color: #241C1A; border: 1px solid #2D2827; border-radius: 8px; padding: 6px 12px; }
.nukta .number { font-size: 16px; font-weight: 600; }
.nukta .caption { color: #E87A1E; font-size: 12px; font-weight: 600; }
.nukta .roman { color: rgba(255, 255, 255, 0.56); font-size: 12.5px; }
.nukta .count { color: rgba(255, 255, 255, 0.56); font-size: 12px; }
.nukta .count.waiting { color: #E87A1E; }
.nukta list row { padding-top: 4px; padding-bottom: 4px; }
"""

LEAD = ("সব কিছু এই কম্পিউটারেই থাকে, বাইরে কিছু যায় না। এক্সপোর্টের ফাইল দিয়ে অন্য কম্পিউটারে বা "
        "মোবাইলে সব নিয়ে যাওয়া যায়।")
HINT = "লেখার সময় সাজেশন তালিকায় শব্দটা বাছাই করে Shift+Delete চাপলেও কিবোর্ড সেটা ভুলে যায়।"
FORGET = "সব ভুলে যাও"
CONFIRM = "নিশ্চিত? আবার চাপুন"


def bangla(n):
    return str(n).translate(str.maketrans("0123456789", "০১২৩৪৫৬৭৮৯"))


class LearnedDialog(Gtk.Window if Gtk else object):
    def __init__(self):
        super().__init__(title="নুকতা বাংলা — কিবোর্ড যা শিখেছে")
        self.directory = data_directory()
        self.words, self.summary = [], {}
        #: সব ভুলে যাও was pressed once: pressing it again forgets.
        self.confirm_forget = False
        #: After an import: shortcuts whose code is here and in the file with different texts.
        self.conflicts = []

        self.set_default_size(WIDTH, -1)
        self.set_resizable(False)
        self.set_position(Gtk.WindowPosition.CENTER)
        self.get_style_context().add_class("nukta")
        self.connect("destroy", Gtk.main_quit)
        self.connect("key-press-event", self._key)

        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        box.set_border_width(24)
        self.add(box)
        heading = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        heading.pack_start(_label("কিবোর্ড যা শিখেছে", "title"), False, False, 0)
        heading.pack_start(_label(LEAD, "dim", wrap=True), False, False, 0)
        box.pack_start(heading, False, False, 0)

        self.chips = Gtk.FlowBox(selection_mode=Gtk.SelectionMode.NONE, column_spacing=8, row_spacing=8,
                                 homogeneous=False, max_children_per_line=5)
        box.pack_start(self.chips, False, False, 0)

        box.pack_start(_label("নতুন শব্দ", "caption"), False, False, 0)
        self.list = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE)
        scroller = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        scroller.set_max_content_height(6 * 40)
        scroller.set_propagate_natural_height(True)
        scroller.get_style_context().add_class("list")
        scroller.add(self.list)
        box.pack_start(scroller, False, False, 0)
        box.pack_start(_label(HINT, "dim", wrap=True), False, False, 0)

        # What the last button did, or what it asks, and the choice an import may ask for.
        self.message = _label("", "warn", wrap=True)
        self.message.set_no_show_all(True)
        box.pack_start(self.message, False, False, 0)
        self.choice = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        for text, take_file in (("এখানেরগুলো রাখুন", False), ("ফাইলেরগুলো নিন", True)):
            button = Gtk.Button(label=text)
            button.connect("clicked", self._resolve, take_file)
            self.choice.pack_start(button, False, False, 0)
        self.choice.set_no_show_all(True)
        box.pack_start(self.choice, False, False, 0)

        actions = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        for text, handler in (("এক্সপোর্ট…", self._export), ("ইমপোর্ট…", self._import)):
            button = Gtk.Button(label=text)
            button.connect("clicked", handler)
            actions.pack_start(button, False, False, 0)
        self.forget = Gtk.Button(label=FORGET)
        self.forget.connect("clicked", self._forget_all)
        actions.pack_end(self.forget, False, False, 0)
        box.pack_start(actions, False, False, 4)

        foot = _label("শর্টকাট এখানে মোছে না, সেগুলো \"নিজের শর্টকাট\" থেকে মুছতে হয়।", "faint")
        foot.set_xalign(0.5)
        box.pack_start(foot, False, False, 0)

        self._reload()
        self._fill()
        # Typing in an app meanwhile learns more: shown as it happens.
        GLib.timeout_add_seconds(1, self._watch)

    # MARK: The state

    def _reload(self):
        self.words = learning.Learning(self.directory).words()
        self.summary = learning.summary(self.directory)

    def _watch(self):
        before = (self.words, self.summary)
        self._reload()
        if (self.words, self.summary) != before:
            self._fill()
        return True

    def _fill(self):
        for child in self.chips.get_children():
            self.chips.remove(child)
        # No word pairs: they aren't counted until features 1 and 4 (docs/smart-typing-plan.md).
        for key, text in (("learned", "নতুন শব্দ"), ("learning", "শিখছে"), ("picks", "বাছাই মনে রাখা"),
                          ("shortcuts", "শর্টকাট")):
            chip = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=5)
            chip.get_style_context().add_class("chip")
            number = _label(bangla(self.summary.get(key, 0)), "number")
            chip.pack_start(number, False, False, 0)
            chip.pack_start(_label(text, "dim"), False, False, 0)
            self.chips.add(chip)
        self.chips.show_all()

        for child in self.list.get_children():
            self.list.remove(child)
        if not self.words:
            empty = _label("এখনো কোনো নতুন শব্দ শেখেনি।\nঅভিধানে নেই এমন একটা শব্দ (যেমন একটা নাম) দুবার লিখে দেখুন।", "dim")
            empty.set_xalign(0.5)
            empty.set_justify(Gtk.Justification.CENTER)
            empty.set_margin_top(16)
            empty.set_margin_bottom(16)
            row = Gtk.ListBoxRow(activatable=False, selectable=False)
            row.add(empty)
            self.list.add(row)
        for word in self.words:
            line = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
            text = _label(word["word"])
            text.set_ellipsize(Pango.EllipsizeMode.END)
            roman = _label(word["roman"], "roman")
            roman.set_size_request(110, -1)
            roman.set_ellipsize(Pango.EllipsizeMode.END)
            learned = word.get("learned")
            count = _label(f"{bangla(word['count'])} বার" if learned else "আরও ১ বার", "count")
            if not learned:
                count.get_style_context().add_class("waiting")
            count.set_xalign(1)
            count.set_size_request(74, -1)
            remove = Gtk.Button(label="✕")
            remove.get_style_context().add_class("remove")
            remove.set_tooltip_text("ভুলে যাও")
            remove.connect("clicked", self._forget_word, word["word"])
            line.pack_start(text, True, True, 0)
            line.pack_start(roman, False, False, 0)
            line.pack_start(count, False, False, 0)
            line.pack_end(remove, False, False, 0)
            row = Gtk.ListBoxRow(activatable=False, selectable=False)
            row.add(line)
            self.list.add(row)
        self.list.show_all()
        self.forget.set_label(CONFIRM if self.confirm_forget else FORGET)

    def _say(self, text, conflicts=()):
        self.conflicts = list(conflicts)
        self.message.set_text(text)
        self.message.show()
        if self.conflicts:
            self.choice.show_all()
        else:
            self.choice.hide()

    def _changed(self):
        self._reload()
        self._fill()

    # MARK: Changes

    def _forget_word(self, _button, word):
        learning.Learning(self.directory).forget(word)
        self.confirm_forget = False
        self._say(f"«{word}» ভুলে গেছে, আর সাজেশনে আসবে না।")
        self._changed()

    def _forget_all(self, _button):
        if not self.confirm_forget:
            self.confirm_forget = True
            self._say("নতুন শব্দ আর মনে রাখা বাছাই সব মুছে যাবে। শর্টকাট থাকবে।")
            return self._fill()
        self.confirm_forget = False
        if learning.clear(self.directory):
            self._say("সব ভুলে গেছে। শর্টকাটগুলো আছে।")
        else:
            self._say("সব মোছা গেল না। আবার চেষ্টা করুন।")
        self._changed()

    def _choose(self, save):
        """The system's Save or Open dialog for a .json file; None if the user cancelled."""
        chooser = Gtk.FileChooserNative.new(
            "এক্সপোর্ট" if save else "ইমপোর্ট", self,
            Gtk.FileChooserAction.SAVE if save else Gtk.FileChooserAction.OPEN, None, None)
        json_files = Gtk.FileFilter()
        json_files.set_name("নুকতা বাংলার এক্সপোর্ট (*.json)")
        json_files.add_pattern("*.json")
        chooser.add_filter(json_files)
        if save:
            chooser.set_current_name(FILE_NAME)
            chooser.set_do_overwrite_confirmation(True)
        path = chooser.get_filename() if chooser.run() == Gtk.ResponseType.ACCEPT else None
        chooser.destroy()
        return path

    def _export(self, _button):
        path = self._choose(save=True)
        if not path:
            return
        self.confirm_forget = False
        try:
            with open(path, "w", encoding="utf-8") as file:
                file.write(learning.export(self.directory))
            name = path.rsplit("/", 1)[-1]
            self._say(f"{name} সেভ হয়েছে। এটা দিয়ে অন্য কম্পিউটারে ইমপোর্ট করা যাবে।")
        except OSError:
            self._say("ফাইলটা সেভ করা গেল না।")
        self._fill()

    def _import(self, _button):
        path = self._choose(save=False)
        if not path:
            return
        self.confirm_forget = False
        try:
            with open(path, encoding="utf-8") as file:
                text = file.read()
        except (OSError, UnicodeDecodeError):
            self._say("ফাইলটা পড়া গেল না।")
            return self._fill()
        report = learning.import_file(self.directory, text)
        if report is None:
            self._say("এটা নুকতা বাংলার এক্সপোর্ট ফাইল নয়।")
            return self._fill()
        message = (f"ইমপোর্ট হয়েছে, আগের শেখার সঙ্গে মিলে গেছে: {bangla(report.get('words', 0))}টা শব্দ, "
                   f"{bangla(report.get('picks', 0))}টা বাছাই, {bangla(report.get('shortcuts', 0))}টা নতুন শর্টকাট।")
        conflicts = [(c["code"], c["here"], c["file"]) for c in report.get("conflicts", [])]
        if conflicts:
            listed = ", ".join(f"{code} (এখানে «{here}», ফাইলে «{file}»)" for code, here, file in conflicts)
            message += (f"\n{bangla(len(conflicts))}টা শর্টকাটের কোড দুই জায়গাতেই আছে, লেখা আলাদা: {listed}। "
                        "কোনগুলো রাখবেন?")
        self._say(message, conflicts)
        self._changed()

    def _resolve(self, _button, take_file):
        if take_file:
            shortcuts = store.Shortcuts(self.directory)
            for code, _here, file in self.conflicts:
                shortcuts.set(code, file)
        self._say("ফাইলের শর্টকাটগুলো নেওয়া হয়েছে।" if take_file else "এখানের শর্টকাটগুলো রাখা হয়েছে।")
        self._changed()

    def _key(self, _window, event):
        if event.keyval == Gdk.KEY_Escape:
            self.destroy()
            return True
        return False


def main(argv):
    if Gtk is None or Gdk.Screen.get_default() is None:
        print("নুকতা বাংলা: this window needs GTK 3 (python3-gi).", file=sys.stderr)
        return 1
    provider = Gtk.CssProvider()
    provider.load_from_data(CSS + EXTRA_CSS)
    Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), provider,
                                             Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
    LearnedDialog().show_all()
    Gtk.main()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
