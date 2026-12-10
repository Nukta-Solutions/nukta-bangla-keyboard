#!/usr/bin/env bash
# Removes নুকতা বাংলা (Nukta Bangla). Use --user if it was installed with ./install.sh --user.
# Then opens the website's form asking why, in the typist's browser, as macOS and Windows do;
# NUKTA_NO_FORM=1 leaves that out (the settings window opens it itself: uninstall.py).
set -euo pipefail

MODE=system
[[ "${1:-}" == "--user" ]] && MODE=user
if [[ $MODE == user ]]; then PREFIX="${PREFIX:-$HOME/.local}"; else PREFIX="${PREFIX:-/usr}"; fi

SUDO=()
[[ -w "$PREFIX/share" ]] || { command -v sudo >/dev/null && SUDO=(sudo); }

# Out of the user's input sources first, with the installed copy, before it is deleted. As in
# install.sh, the list is the typist's: as $SUDO_USER, in their session, when run with sudo.
# nukta-bangla-phonetic is the second input source versions up to 1.0.5 added.
LIBDIR="$PREFIX/share/ibus-nukta-bangla"
SOURCES=manual
if [[ -f $LIBDIR/nukta_bangla/input_sources.py ]]; then
    run=(env PYTHONPATH="$LIBDIR" python3 -m nukta_bangla.input_sources remove nukta-bangla nukta-bangla-phonetic)
    if [[ $(id -u) -ne 0 ]]; then
        "${run[@]}" 2>/dev/null && SOURCES=removed
    elif [[ -n ${SUDO_USER:-} && $SUDO_USER != root ]]; then
        uid=$(id -u "$SUDO_USER")
        [[ -S /run/user/$uid/bus ]] && sudo -u "$SUDO_USER" env DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" \
            XDG_RUNTIME_DIR="/run/user/$uid" "${run[@]}" 2>/dev/null && SOURCES=removed
    fi
fi

# The version, for the form's link, before the files go.
VERSION=$(sed -n 's/^__version__ = "\(.*\)"$/\1/p' "$LIBDIR/nukta_bangla/__init__.py" 2>/dev/null || true)

"${SUDO[@]}" rm -rf "$PREFIX/share/ibus-nukta-bangla"
"${SUDO[@]}" rm -f "$PREFIX/share/ibus/component/nukta-bangla.xml"
"${SUDO[@]}" rm -f "$PREFIX/share/applications/nukta-bangla-settings.desktop"
"${SUDO[@]}" rm -f "$PREFIX/share/icons/hicolor/scalable/apps/nukta-bangla.svg"

if command -v ibus >/dev/null; then
    # The engine process survives `ibus restart`, and would keep running from the files just
    # deleted. Kill it before the daemon restarts, so nothing respawns it.
    pkill -f "$PREFIX/share/ibus-nukta-bangla/ibus-engine-nukta-bangla" >/dev/null 2>&1 || true
    ibus write-cache >/dev/null 2>&1 || true
    ibus restart >/dev/null 2>&1 || true
fi
if [[ $SOURCES == removed ]]; then
    echo "Removed নুকতা বাংলা from $PREFIX and from your input sources."
else
    echo "Removed নুকতা বাংলা from $PREFIX. Remove it from your input sources in the"
    echo "keyboard settings too."
fi
echo "Your settings (~/.config/nukta-bangla) and what phonetic typing learned"
echo "(~/.local/share/nukta-bangla) are left alone; delete those directories to clear them."

# --- the form asking why ---------------------------------------------------------------------
# Only the version and the system go in the link (updates.uninstall_form_url). As root it opens in
# $SUDO_USER's session, through their systemd user manager, which has the desktop's display.
if [[ -z ${NUKTA_NO_FORM:-} ]]; then
    FORM="https://www.nuktasolutions.com/nukta-bangla-keyboard/feedback?kind=uninstall&v=${VERSION:-unknown}&os=linux"
    echo
    echo "Tell us why you removed it, if you like: $FORM"
    if [[ $(id -u) -ne 0 ]]; then
        command -v xdg-open >/dev/null && { xdg-open "$FORM" >/dev/null 2>&1 & disown; } || true
    elif [[ -n ${SUDO_USER:-} && $SUDO_USER != root ]]; then
        uid=$(id -u "$SUDO_USER")
        [[ -S /run/user/$uid/bus ]] && sudo -u "$SUDO_USER" env DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" \
            XDG_RUNTIME_DIR="/run/user/$uid" systemd-run --user --quiet --collect xdg-open "$FORM" >/dev/null 2>&1 || true
    fi
fi
