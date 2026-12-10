#!/usr/bin/env bash
# Builds build/nukta-bangla-<version>-linux.deb for Debian, Ubuntu and their relatives:
#
#   sudo apt install ./nukta-bangla-linux.deb
#
# It runs install.sh into a staging root (DESTDIR), so the .deb holds exactly what the self-extracting
# installer would put on disk, riti included. Run package.sh's prerequisites first (build_riti.sh),
# or the .deb carries the Bijoy layout only. Needs dpkg-deb.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

command -v dpkg-deb >/dev/null || { echo "dpkg-deb is needed (Debian or Ubuntu, or the dpkg package)." >&2; exit 1; }

VERSION=$(python3 -c 'import nukta_bangla; print(nukta_bangla.__version__)')
ARCH=$(dpkg --print-architecture)
BUILD="../build"
ROOT="$BUILD/deb-root"
DEB="$BUILD/nukta-bangla-$VERSION-linux.deb"

rm -rf "$ROOT"
mkdir -p "$ROOT/DEBIAN"

# --no-phonetic is not passed: install.sh uses riti when it is built and leaves phonetic out when not.
DESTDIR="$(readlink -f "$ROOT")" ./install.sh >/dev/null
rm -rf "$ROOT/usr/share/ibus-nukta-bangla/nukta_bangla/__pycache__" "$ROOT/usr/share/ibus-nukta-bangla/tests"

# The input source for everyone else, and for a graphical install (no SUDO_USER to reach): once
# per user, at their next login. input_sources.py's first-login leaves a marker, so it never runs
# again for that user; the check here only spares a Python start at every login after that.
LIB=/usr/share/ibus-nukta-bangla
cat > "$ROOT$LIB/nukta-bangla-first-login" <<SCRIPT
#!/bin/sh
[ -e "\${XDG_CONFIG_HOME:-\$HOME/.config}/nukta-bangla/input-source-added" ] && exit 0
PYTHONPATH=$LIB exec python3 -m nukta_bangla.input_sources first-login
SCRIPT
chmod 755 "$ROOT$LIB/nukta-bangla-first-login"
mkdir -p "$ROOT/etc/xdg/autostart"
cat > "$ROOT/etc/xdg/autostart/nukta-bangla-input-source.desktop" <<ENTRY
[Desktop Entry]
Type=Application
Name=নুকতা বাংলা
Comment=Adds নুকতা বাংলা to the input sources, once
Exec=$LIB/nukta-bangla-first-login
NoDisplay=true
ENTRY

SIZE=$(du -sk "$ROOT/usr" "$ROOT/etc" | awk '{ total += $1 } END { print total }')
cat > "$ROOT/DEBIAN/control" <<CONTROL
Package: nukta-bangla
Version: $VERSION
Architecture: $ARCH
Maintainer: Nukta Solutions
Section: utils
Priority: optional
Installed-Size: $SIZE
Depends: python3, ibus, python3-gi, gir1.2-ibus-1.0, gir1.2-gtk-3.0
Recommends: fonts-beng
Homepage: https://github.com/Nukta-Solutions/nukta-bangla-keyboard
Description: Nukta Bangla, Bijoy and phonetic Bangla keyboards for IBus
 Type Bangla in every app with the Bijoy layout or phonetic typing,
 with Unicode output. It adds "Bangla (নুকতা বাংলা)" to the input
 sources; pick the layout in its menu in the top bar.
CONTROL

# The input-source list belongs to each user, and apt runs as root: the scripts below reach the
# list of the person installing (sudo's SUDO_USER, or pkexec's PKEXEC_UID) through their systemd
# user manager, which has their session's display and desktop. Anyone else gets the autostart.
TYPIST='
typist() {
    user=${SUDO_USER:-}
    if [ -z "$user" ] && [ -n "${PKEXEC_UID:-}" ]; then user=$(id -nu "$PKEXEC_UID" 2>/dev/null || true); fi
    [ -n "$user" ] && [ "$user" != root ] && echo "$user"
}
# as_user USER COMMAND…: runs it in that user'"'"'s session and waits for it.
as_user() {
    user=$1; shift
    uid=$(id -u "$user" 2>/dev/null) || return 1
    [ -S "/run/user/$uid/bus" ] || return 1
    runuser -u "$user" -- env DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" \
        XDG_RUNTIME_DIR="/run/user/$uid" systemd-run --user --quiet --collect --wait "$@"
}'

cat > "$ROOT/DEBIAN/postinst" <<SCRIPT
#!/bin/sh
set -e
$TYPIST
gtk-update-icon-cache -q -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
# A running engine still has the old code loaded; IBus starts the new one on the next keystroke.
pkill -f $LIB/ibus-engine-nukta-bangla >/dev/null 2>&1 || true
# Ready to type for the person installing: IBus told about the engine, and নুকতা বাংলা in their
# input sources (the old phonetic source of 1.0.5 and before becomes it).
if [ "\$1" = configure ] && user=\$(typist); then
    as_user "\$user" sh -c 'ibus write-cache; ibus restart; $LIB/nukta-bangla-first-login' \
        >/dev/null 2>&1 || true
fi
exit 0
SCRIPT

cat > "$ROOT/DEBIAN/prerm" <<SCRIPT
#!/bin/sh
set -e
$TYPIST
# Out of the input sources of the person removing it, while the code to do that is still here.
# An upgrade keeps it.
if [ "\$1" = remove ] && user=\$(typist); then
    as_user "\$user" env PYTHONPATH=$LIB python3 -c 'from nukta_bangla import input_sources as s
import os
s.update("remove", ["nukta-bangla", "nukta-bangla-phonetic"], os.environ.get("XDG_CURRENT_DESKTOP", ""))
s.forget_first_login()' >/dev/null 2>&1 || true
fi
exit 0
SCRIPT

cat > "$ROOT/DEBIAN/postrm" <<SCRIPT
#!/bin/sh
set -e
$TYPIST
gtk-update-icon-cache -q -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
pkill -f $LIB/ibus-engine-nukta-bangla >/dev/null 2>&1 || true
# Removed from a terminal (sudo apt remove): the website's form asking why, in the browser, as
# macOS and Windows do. Not under pkexec: that is the settings window, which opens it itself.
if [ "\$1" = remove ] && [ -n "\${SUDO_USER:-}" ] && user=\$(typist); then
    FORM="https://www.nuktasolutions.com/nukta-bangla-keyboard/feedback?kind=uninstall&v=$VERSION&os=linux"
    echo "Tell us why you removed নুকতা বাংলা, if you like: \$FORM"
    uid=\$(id -u "\$user")
    [ -S "/run/user/\$uid/bus" ] && runuser -u "\$user" -- env DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/\$uid/bus" \
        XDG_RUNTIME_DIR="/run/user/\$uid" systemd-run --user --quiet --collect xdg-open "\$FORM" >/dev/null 2>&1 || true
    as_user "\$user" sh -c 'ibus write-cache; ibus restart' >/dev/null 2>&1 || true
fi
exit 0
SCRIPT
chmod 755 "$ROOT/DEBIAN/postinst" "$ROOT/DEBIAN/prerm" "$ROOT/DEBIAN/postrm"

dpkg-deb --root-owner-group --build "$ROOT" "$DEB" >/dev/null
echo "Built: $DEB"
