#!/usr/bin/env bash
# Removes নুকতা বাংলা (Nukta Bangla). Use --user if it was installed with ./install.sh --user.
set -euo pipefail

MODE=system
[[ "${1:-}" == "--user" ]] && MODE=user
if [[ $MODE == user ]]; then PREFIX="${PREFIX:-$HOME/.local}"; else PREFIX="${PREFIX:-/usr}"; fi

SUDO=()
[[ -w "$PREFIX/share" ]] || { command -v sudo >/dev/null && SUDO=(sudo); }

# Out of the user's input sources first, with the installed copy, before it is deleted. As in
# install.sh, the list is the typist's: as $SUDO_USER, in their session, when run with sudo.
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
    echo "Removed নুকতা বাংলা from $PREFIX and from your input sources (both layouts)."
else
    echo "Removed নুকতা বাংলা from $PREFIX (both layouts). Remove it from your input sources in the"
    echo "keyboard settings too."
fi
echo "Your settings (~/.config/nukta-bangla) and what phonetic typing learned"
echo "(~/.local/share/nukta-bangla) are left alone; delete those directories to clear them."
