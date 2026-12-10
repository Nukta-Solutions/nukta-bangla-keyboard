"""আনইন্সটল, from the settings window's link at the very bottom: the Linux counterpart of
``Sources/NuktaInputMethod/Uninstall.swift`` and the Windows settings program's ``--uninstall``.

The settings window asks first (with a tick that also removes the settings and what the keyboard
learned), then:

1. runs this copy's ``uninstall.sh`` (install.sh puts it beside the engine; a copy installed from the
   .deb is removed with ``apt-get remove`` instead): through ``pkexec``,
   which asks for the password, for a system install; directly for one made with ``--user``.
   Cancelled at the password, nothing has changed;
2. as the user, not root: takes নুকতা বাংলা out of the input sources, sends the uninstall signal
   (only while ব্যবহারের ডাটা is on, 8 seconds at most), removes the settings and what was learned
   if the tick asked for it, and restarts IBus;
3. the window opens the website's form asking why, and closes.

No GTK here: tested in tests/test_uninstall.py.
"""

import os
import shutil
import subprocess

from . import input_sources, usage
from .settings import config_directory, data_directory

#: The input source, and the phonetic one of its own that versions up to 1.0.5 added.
ENGINES = ("nukta-bangla", "nukta-bangla-phonetic")
#: pkexec's answers when the password dialog was dismissed (126) or the password refused (127).
CANCELLED = (126, 127)


def install_directory():
    """Where this copy runs from: ``<prefix>/share/ibus-nukta-bangla``."""
    return os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def owned_by_dpkg(path):
    """True if the .deb package owns ``path``: that copy must leave through apt, or dpkg keeps
    listing files that are gone."""
    try:
        return subprocess.run(["dpkg", "-S", path], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL).returncode == 0
    except OSError:
        return False


def command(libdir=None, home=None, owned=owned_by_dpkg):
    """How to run the uninstaller for this copy, or None if there is none beside it (a copy
    installed before install.sh put it there, or one run from the source tree).

    ``NUKTA_NO_FORM`` tells uninstall.sh not to open the form asking why: the window opens it
    itself, once the files are gone. The .deb's postrm opens it only under ``sudo``, never pkexec."""
    libdir = libdir or install_directory()
    script = os.path.join(libdir, "uninstall.sh")
    if not os.path.isfile(script):
        return None
    if owned(script):
        return ["pkexec", "apt-get", "remove", "-y", "nukta-bangla"]
    prefix = os.path.dirname(os.path.dirname(libdir))
    home = os.path.join(home or os.path.expanduser("~"), "")
    if libdir.startswith(home):
        return ["env", f"PREFIX={prefix}", "NUKTA_NO_FORM=1", "bash", script, "--user"]
    return ["pkexec", "env", f"PREFIX={prefix}", "NUKTA_NO_FORM=1", "bash", script]


def run(argv):
    """Runs the uninstaller and returns its exit code (127 if it couldn't be started)."""
    try:
        return subprocess.run(argv, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL).returncode
    except OSError:
        return 127


def finish(wipe, send=None):
    """After the files are gone, as the user: the input sources, the signal, the tick's removal,
    and IBus. Each step on its own: one failing doesn't stop the rest."""
    try:
        input_sources.update("remove", list(ENGINES), os.environ.get("XDG_CURRENT_DESKTOP", ""))
        input_sources.forget_first_login()
    except Exception:
        pass
    try:
        # Before the tick's removal: the signal needs the install id in usage.json.
        usage.send_uninstall(send=send)
    except Exception:
        pass
    if wipe:
        remove_data()
    for args in (["ibus", "write-cache"], ["ibus", "restart"]):
        try:
            subprocess.run(args, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, timeout=15)
        except (OSError, subprocess.SubprocessError):
            pass


def remove_data(config=None, data=None):
    """The tick: settings.json and usage.json (~/.config/nukta-bangla), and what phonetic typing
    learned (~/.local/share/nukta-bangla)."""
    for directory in (config or config_directory(), data or data_directory()):
        shutil.rmtree(directory, ignore_errors=True)
