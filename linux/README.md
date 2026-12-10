# নুকতা বাংলা (Nukta Bangla) for Linux

The same two layouts as the macOS input method, in one [IBus](https://github.com/ibus/ibus) engine —
so one keyboard works at the office (macOS) and at home (Linux):

- **বিজয় লেআউট** — the Bijoy layout. Typing rules, including the Avro 4.5.1 double-press kars, are
  identical to the macOS build; the table in the
  [top-level README](../README.md#typing-avro-451-style-the-default) applies here unchanged.
- **ফোনেটিক** — Avro-style phonetic typing with dictionary suggestions: `ami bangla
  likhchi` → আমি বাংলা লিখছি. Same engine (riti), same rules, same settings as the macOS
  [phonetic typing](../README.md#phonetic-typing).

As on macOS, নুকতা বাংলা is one input source, and the layout is picked in its menu: it shows **নু.**
in the top bar, and the menu there (where the desktop shows IBus menus; GNOME does) has **বিজয়
লেআউট** and **ফোনেটিক** (the one typing is ticked), then **সেটিংস** and **নুকতা বাংলা সম্পর্কে**.
GNOME lists the input sources above them and adds its own "Show Keyboard Layout" below.
Super+Space switches between নুকতা বাংলা and the other input sources, English among them. The
layout picked is the `layout` setting, the same for every app and kept across restarts; a new
install starts with phonetic, as on macOS and Windows.

## Settings

A settings window like the macOS and Windows ones: the layout switch (ফোনেটিক / বিজয়, the same
choice as the menu's) in its head,
then আপডেট and সমস্যা বা মতামত, and with phonetic the phonetic cards (লেখার ধরন, শব্দের লিস্ট,
লিস্ট দেখানো, শর্টকাট ও ডাটা). Open it from the top-bar menu's **সেটিংস** or from the app list
(**নুকতা বাংলা সেটিংস**), or run `nukta-bangla-settings` from the install directory. It needs GTK 3's
Python bindings, as the other windows do. Two Windows settings have no Linux counterpart: the on/off
sound, and where the word list opens (IBus places it).

**নুকতা বাংলা সম্পর্কে** in the same menu opens the About window (`about_window.py`): the version, an
**এখনই দেখুন** update check, and the credits. Linux ships no font of its own, so it credits riti
alone, and only when phonetic typing is installed.

## Requirements

IBus and its Python bindings — present on GNOME and most desktops already:

| Distro | Install |
|---|---|
| Ubuntu / Debian / Mint | `sudo apt install ibus python3-gi` |
| Fedora | `sudo dnf install ibus python3-gobject` |
| Arch / Manjaro | `sudo pacman -S ibus python-gobject` |
| openSUSE | `sudo zypper install ibus python3-gobject` |

A Bangla font too, if the system has none: `fonts-beng` (Debian/Ubuntu), `google-noto-sans-bengali-fonts`
(Fedora), `noto-fonts` (Arch).

Phonetic typing also needs riti, OpenBangla's engine, as a compiled library (`libnukta_riti.so`). A
self-extracting installer built by `package.sh` carries it ready-built, so there is nothing to
install; from a clone, `install.sh` offers to build it when [Rust](https://rustup.rs) is there. The
Bijoy layout is pure Python and never needs it — without the library only Bijoy types, and the
menu's **ফোনেটিক** is greyed out rather than offered and unable to type.

On KDE, Xfce and other non-GNOME desktops also make IBus the input method — `im-config -n ibus`
(Debian/Ubuntu) or `export GTK_IM_MODULE=ibus QT_IM_MODULE=ibus XMODIFIERS=@im=ibus` in your session
— and start `ibus-daemon -drx` if nothing starts it. GNOME runs IBus by itself.

## Install
```
linux/install.sh
```
It offers to build riti for phonetic typing (`--with-phonetic` to build without asking,
`--no-phonetic` to skip it), runs the engine tests, installs into `/usr/share` (asking for sudo once)
and restarts IBus. It then adds নুকতা বাংলা to your input sources (GNOME's list in Settings →
Keyboard, or IBus's own on other desktops), after what is already there, so the keyboard is ready
at once: **Super+Space** switches to it. Only a first install adds it, so running it again, or an
update, never brings it back after you took it out; `uninstall.sh` takes it out again. If it
cannot reach your list (a bare root shell, an empty GNOME list, no desktop session), it says so,
and you add the keyboard once yourself:

- **GNOME**: Settings → Keyboard → Input Sources → **+** → Bangla → **নুকতা বাংলা**
- **KDE**: System Settings → Keyboard → Input Method → IBus → Add Input Method → Bangla → **নুকতা বাংলা**
- **Any desktop**: `ibus-setup` → Input Method → Add → Bangla → **নুকতা বাংলা**

Desktops write the language in front of the name themselves (GNOME shows "Bangla (নুকতা বাংলা)"),
which is why the engine's name carries no romanisation of its own — searching the list for "nukta"
will not find it, but "বাংলা" or "bangla" will.

Up to 1.0.5 each layout was an input source of its own. An update through `install.sh` turns the
old **নুকতা বাংলা - ফোনেটিক** entry into **নুকতা বাংলা** where it stood (or drops it, if নুকতা বাংলা
is there already), and the first start keeps the layout last typed in; the .deb does the same (see
below). If an engine is not listed, `ibus restart`,
or log out and back in. Run `linux/install.sh` again after any code change, and `linux/uninstall.sh`
to remove it (what phonetic typing learned stays in `~/.local/share/nukta-bangla`). Run from a
terminal, `uninstall.sh` then opens the website's form asking why in your browser, as the settings
window's আনইন্সটল and macOS and Windows do.

Without root, `linux/install.sh --user` installs into `~/.local`. IBus only scans `/usr/share/ibus/component`,
so that mode also needs `IBUS_COMPONENT_PATH=$HOME/.local/share/ibus/component` in
`~/.config/environment.d/nukta-bangla.conf` and a fresh login; the script prints the line.

## One-line install, and sharing it

```
linux/package.sh
```
builds two files in `build/`, neither of which needs git, this repository or a network:

| File | For |
|---|---|
| `nukta-bangla-<version>-linux.sh` | hand to someone — a single self-extracting installer |
| `nukta-bangla-<version>-linux.tar.gz` | the same tree, if they prefer a tarball |

Send the `.sh`. On the other machine the whole install is one line:

```
bash nukta-bangla-1.0.1-linux.sh
```

It unpacks itself to a temporary directory, offers to install IBus, the Python bindings and a Bangla
font with that distro's package manager (apt, dnf, pacman or zypper — it only names what is actually
missing), runs the engine tests, installs, and restarts IBus. riti travels inside it, so phonetic
typing works on a machine with no Rust. `--with-deps` installs those packages without asking, for a
scripted setup; `--user` installs into `~/.local` without root. It adds the layouts to the input
sources too, as `install.sh` does, so there is nothing to set up afterwards.

`package.sh --no-phonetic` leaves riti out, for a package of the Bijoy layout alone.

To see what a machine is missing without installing anything: `linux/install.sh --print-deps`.

From a clone, one line installs or updates in place:

```
git clone --depth 1 https://github.com/Nukta-Solutions/nukta-bangla-keyboard.git ~/nukta-bangla-keyboard && ~/nukta-bangla-keyboard/linux/install.sh
git -C ~/nukta-bangla-keyboard pull && ~/nukta-bangla-keyboard/linux/install.sh
```

### curl one-liner

`bootstrap.sh` is the whole install:

```
curl -fsSL https://raw.githubusercontent.com/Nukta-Solutions/nukta-bangla-keyboard/main/linux/bootstrap.sh | bash
```

It downloads the current source, checks the archive really is this project, hands the terminal back
to `install.sh` so it can still ask about missing packages (a piped script has no stdin of its own),
and installs. Every GitHub tarball URL redirects to `codeload.github.com`, which some networks block
or stall on, so each attempt is time-limited (`NUKTA_CONNECT_TIMEOUT`, 15s by default) and it falls
back to IPv4, then to `git clone` from github.com, and finally tells you to use the self-extracting
installer from Releases. Arguments pass through — `| bash -s -- --user` or `| bash -s -- --with-deps` — and
`NUKTA_REPO`, `NUKTA_REF` and `NUKTA_URL` point it at a fork, a tag or any other tarball.

On Debian and Ubuntu, Releases also has `nukta-bangla-linux.deb`: `sudo apt install ./nukta-bangla-linux.deb`
installs it with IBus and the Python bindings, and the settings window's আনইন্সটল removes it with
`apt-get remove`. `linux/package-deb.sh` builds it (amd64, from the same files `install.sh` installs).

apt runs as root, and the input-source list is each user's own, so the package reaches it two ways:
- **The person installing** (`sudo apt install`, or pkexec): postinst restarts IBus and adds নুকতা
  বাংলা to their list in their session (through their systemd user manager), so it is ready at once.
- **Everyone else**, and a graphical install (App Center, no user to reach): `/etc/xdg/autostart`
  runs `nukta-bangla-first-login` at their next login.

Either way it happens once per user (`input_sources.py first-login` leaves `input-source-added` in
`~/.config/nukta-bangla`), so a source taken out stays out; it also turns the old phonetic source of
1.0.5 and before into নুকতা বাংলা. `sudo apt remove nukta-bangla` takes it out of the remover's list
(prerm) and opens the form asking why in their browser (postrm); under pkexec, the settings window's
আনইন্সটল, the window opens the form itself.

It needs no git and no clone. For a machine with no network, or to install from a fork that is not
public, use the self-extracting installer above instead.

## Phonetic typing, and its settings

What the keys do while a word is being typed — Space and Enter commit the selected word, 1–9 pick
one, ↑ ↓ and Tab move the selection, Esc drops the word — is the
[macOS table](../README.md#phonetic-typing), with one Linux spelling: the whole word is deleted with
**Ctrl+⌫** or **Alt+⌫** (macOS uses ⌥⌫). IBus draws the suggestion list itself, so the desktop
places it and a click on a candidate commits it.

The settings window writes them to a small JSON file, read again whenever it changes, so a change
takes effect on the next focus change (click into another window and back). The file can also be
edited by hand:

    ~/.config/nukta-bangla/settings.json

```json
{
  "typingMode": "phoneticFirst",
  "autocorrect": true,
  "emoji": true,
  "englishWord": true,
  "colonIsBisarga": false,
  "popupDirection": "horizontal"
}
```

| Key | Values | What it does |
|---|---|---|
| `typingMode` | `phoneticFirst` (default), `smart`, `phoneticOnly` | What Space commits: what you typed (`sonar` → সনার, a word you pick instead is selected next time), the dictionary's choice (সোনার), or transliteration with no list at all |
| `autocorrect` | `true` (default), `false` | Known misspellings and English words in Bangla (`account` → অ্যাকাউন্ট) |
| `emoji` | `true` (default), `false` | Emoji among the suggestions (`hasi` → 😄). Space never commits one unless you select it |
| `englishWord` | `true` (default), `false` | The typed roman word itself as a candidate |
| `colonIsBisarga` | `false` (default), `true` | `:` types a colon, or ঃ as in Avro. With a colon, ঃ words still come from the list (`dukho` → দুঃখ) |
| `popupDirection` | `horizontal` (default), `vertical` | The suggestion list as a column or a row; a row also lets ← → move the selection |
| `autoUpdateCheck` | `true` (default), `false` | Look for a new version once a day (below) |
| `sendUsageStats` | `true` (default), `false` | কিবোর্ড উন্নত করতে সাহায্য করুন: once a day a random install id, version, distro, processor and layout, and crash reports; never what was typed |

The settings window keeps any key it doesn't change, unknown ones included. A missing file, a missing key or an
unrecognised value means that setting's default, and the rest of the file still applies; a file that
is not valid JSON means all the defaults. The names and values are the ones macOS stores in
UserDefaults, so one description covers both platforms.

What phonetic typing learns — your picks and riti's own selections — is kept in
`~/.local/share/nukta-bangla` (`~/Library/Application Support/Nukta Bangla` on macOS), in files of
the same names and formats: `phonetic-first-picks.json` and `phonetic-candidate-selection.json`.
Your own autocorrect entries go in `autocorrect.json` there, a flat JSON object of
`"typed": "replacement"`.

### Updates

Once a day, when a নুকতা বাংলা layout gets the focus, the engine asks GitHub for the latest release.
If it is newer than the installed version, a small window says so, with the release's bullet points
under "নতুন যা আছে": **ডাউনলোড** downloads the release's `nukta-bangla-linux.sh` through the browser
(run it with `bash` to update), **পরে** asks again the next day, and
**এই সংস্করণ বাদ দিন** stays quiet until the next release. The window never takes the keyboard
focus, and its buttons only answer clicks. Without GTK 3's Python bindings (`gir1.2-gtk-3.0`) it is
a desktop notification instead.

The settings window's আপডেট card turns the daily check off and on, and **এখনই দেখুন** (there and
in the About window) checks straight away. What the last check found is kept in `~/.config/nukta-bangla/update.json`. To update,
run the install command again.

## How it works

`nukta_bangla/` is a port of the macOS sources, file for file.

Bijoy — a port of `Sources/NuktaEngine`: `keymap.py` (which key means what), `syllable.py` (one
syllable in Bijoy order, rendered into Unicode order) and `engine.py` (the state machine).
`ibus_engine.py` is the IBus front end, the counterpart of `Sources/NuktaInputMethod`, and carries
the top-bar menu both engines show.

Phonetic — a port of `Sources/NuktaPhonetic`: `riti.py` (riti's C API through `ctypes`, the
counterpart of `Riti.swift`) and `phonetic.py` (`PhoneticComposer` and the pick memory). Both
implement [docs/phonetic-spec.md](../docs/phonetic-spec.md), which is what keeps the two platforms
in step. `ibus_phonetic.py` is the IBus front end, `settings.py` reads and writes the settings file,
`settings_window.py` is the settings window and `about_window.py` the About window (GTK processes
of their own, like the other windows), and `input_sources.py` adds the layouts to the user's input
sources when `install.sh` runs.

Two things macOS needs and Linux does not: riti is linked into the macOS binary, while here the same
Rust crate is built as a shared library (`crate-type = ["staticlib", "cdylib"]`) and loaded at run
time, so the Python engine needs no compiler of its own; and IBus draws the suggestion list, so
`CandidatePanel.swift` and `CursorRect.swift` — a window placed at the text cursor, with all the
guessing that takes in Chrome and Electron — have no counterpart here at all.

Two differences from macOS, both because IBus gives us a real preedit:

- The syllable in progress sits in the **preedit** (underlined) until it is finished, so nothing
  already in the document is ever rewritten. The macOS `ClientWriter` dance — inserting text
  directly and rewriting the last few characters, with a marked-text fallback for apps that ignore
  rewrites — has no equivalent here, and neither do its per-application quirks.
- A kar or ্ that has no consonant to sit on yet is held back from the preedit, the same way the
  macOS build keeps it off screen (`Output.visible`, not `Output.display`): typing প্রা and then ে
  shows nothing extra until the next letter says where the ে belongs, rather than parking an orphan
  ে beside the finished word.
- Physical key codes are read from the event (`US_LAYOUT` in `ibus_engine.py`), so Bijoy works
  whatever XKB layout is underneath, exactly as the macOS build does with its key-code map.

The engine logic therefore exists twice, in Swift and in Python. What keeps the two honest is the
test corpus: `tests/test_engine.py` holds the same ~190 keystroke → Unicode cases as
`Tests/NuktaEngineTests/EngineTests.swift`. **Add a rule on one platform and add its case to both
test files.**

## Development
```
linux/build_riti.sh                              # libnukta_riti.so, for the phonetic tests (needs Rust)
python3 -m unittest discover -s linux/tests      # engine + key-event tests, no IBus needed
```
- `tests/test_engine.py` — the Bijoy corpus, shared with `Tests/NuktaEngineTests/EngineTests.swift`.
- `tests/test_phonetic.py` — the phonetic corpus, shared with
  `Tests/NuktaPhoneticTests/PhoneticComposerTests.swift`, against real riti. **A case added on one
  platform belongs in both files.**
- `tests/test_ibus_layer.py` and `tests/test_ibus_phonetic.py` — the IBus front ends against the
  stubs in `tests/fake_ibus.py`: preedit, commits, backspace, shortcut pass-through, the suggestion
  list, the settings file and the top-bar menu.
- `tests/test_input_sources.py` — what installing does to the input-source lists: keeps what is
  there, adds after it, never twice, and leaves an empty GNOME list alone.

The two phonetic test files need `libnukta_riti.so` and are skipped without it, so the Bijoy tests
still run on a machine with no Rust. Swift compares strings as canonical equivalents and Python does
not, which is why `test_phonetic.py` compares text normalised — য় is one scalar in the Swift file and
two from riti.

After editing the engine's Python, reinstall with `./install.sh` rather than copying files over
`/usr/share/ibus-nukta-bangla`: the running process already has the old module in memory, and
`ibus restart` leaves that process alone. `install.sh` kills it so IBus respawns it; by hand it is
`pkill -f ibus-engine-nukta-bangla`.

To try a change without installing, run the engine against the live bus:
```
linux/ibus-engine-nukta-bangla --standalone
```
It registers itself, switches IBus to it, and types in any application until you stop it with
Ctrl+C. Logs from an installed engine: `journalctl --user -f` (IBus starts the process, so stderr
goes to the journal).

## Known limits

- IBus only. Wayland and X11 both work through it, but a desktop using Fcitx5 needs a separate
  front end; the engine code would be reusable as-is.
- The settings window's layout switch is read when an app gets the focus back, so it takes effect
  in the app clicked into next, not in one that kept the focus all along.
- The top-bar menu depends on the desktop showing IBus property menus, which GNOME does and some
  desktops do not. There the layout is picked in the settings window, which is in the app list too.
- The top bar shows **নু.** for either layout, as macOS does; the menu (click **নু.**) ticks the one
  typing.
- Adding the keyboard at install needs the desktop session of the person installing. Installed from
  a bare root shell or over ssh, or onto a GNOME whose input-source list is empty, the installer says
  so and the keyboard is added once by hand.
- Phonetic typing needs the compiled riti library, so a machine without it (and without Rust) gets
  the Bijoy layout only.

## Licence
[MIT](../LICENSE), the same as the rest of the project — © 2026 Nukta Solutions. `nukta-bangla.xml`
and the engines' own metadata report `MIT` to IBus, which is what distro packagers read.

riti, which phonetic typing uses, is MPL-2.0 and stays MPL file by file. Wherever
`libnukta_riti.so` is installed its licence notices and source sit beside it, in
`$PREFIX/share/ibus-nukta-bangla/licenses/` (`MPL-2.0.txt`, `THIRD-PARTY-NOTICES.txt` and
`riti-source.tar.gz`) — the same files the macOS app carries. See
[the top-level README](../README.md#where-it-comes-from-and-the-licence).
