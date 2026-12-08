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

SIZE=$(du -sk "$ROOT/usr" | cut -f1)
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
 with Unicode output. Add "Bangla (Nukta Bangla)" under Settings,
 Keyboard, Input Sources after installing.
CONTROL

cat > "$ROOT/DEBIAN/postinst" <<'SCRIPT'
#!/bin/sh
set -e
gtk-update-icon-cache -q -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
# A running engine still has the old code loaded; IBus starts the new one on the next keystroke.
pkill -f /usr/share/ibus-nukta-bangla/ibus-engine-nukta-bangla >/dev/null 2>&1 || true
exit 0
SCRIPT
cat > "$ROOT/DEBIAN/postrm" <<'SCRIPT'
#!/bin/sh
set -e
gtk-update-icon-cache -q -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
pkill -f /usr/share/ibus-nukta-bangla/ibus-engine-nukta-bangla >/dev/null 2>&1 || true
exit 0
SCRIPT
chmod 755 "$ROOT/DEBIAN/postinst" "$ROOT/DEBIAN/postrm"

dpkg-deb --root-owner-group --build "$ROOT" "$DEB" >/dev/null
echo "Built: $DEB"
