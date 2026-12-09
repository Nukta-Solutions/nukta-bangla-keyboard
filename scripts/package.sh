#!/bin/bash
# Builds build/NuktaBangla-<version>.pkg to share: installs into /Library/Input Methods for
# Apple Silicon and Intel Macs. Signed with Developer ID, notarized and stapled, so it opens
# without a Gatekeeper warning.
#
# Notarization uses the keychain profile in $NOTARY_PROFILE (default "nukta"). Create it once with
#   xcrun notarytool store-credentials nukta --apple-id <Apple ID> --team-id <Team ID>
# and an app-specific password from account.apple.com. --no-notarize skips it for a quick test build.
set -euo pipefail
cd "$(dirname "$0")/.."

NOTARIZE=1
for arg in "$@"; do
    case "$arg" in
        --no-notarize) NOTARIZE= ;;
        *) echo "Unknown option: $arg" >&2; exit 1 ;;
    esac
done
NOTARY_PROFILE="${NOTARY_PROFILE:-nukta}"

INSTALLER_ID="${INSTALLER_ID:-$(security find-identity -v 2>/dev/null | awk -F'"' '/Developer ID Installer/ {print $2; exit}')}"
[ -n "$INSTALLER_ID" ] || { echo "No Developer ID Installer certificate in the keychain" >&2; exit 1; }

scripts/build.sh --universal --release

VERSION="$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' Resources/Info.plist)"
PKG="build/NuktaBangla-$VERSION.pkg"
WORK=build/pkg
rm -rf "$WORK" "$PKG"
mkdir -p "$WORK/root" "$WORK/scripts"
cp -R build/NuktaBangla.app "$WORK/root/"

# Without this, the installer "upgrades" any other copy of the app it finds (e.g. build/) instead.
pkgbuild --analyze --root "$WORK/root" "$WORK/components.plist"
# Newer pkgbuild leaves the key out (it was there up to macOS 15): add it then.
/usr/libexec/PlistBuddy -c 'Set :0:BundleIsRelocatable false' "$WORK/components.plist" 2>/dev/null \
    || /usr/libexec/PlistBuddy -c 'Add :0:BundleIsRelocatable bool false' "$WORK/components.plist"

# The installer won't replace a bundle with a different identifier (the old com.asifmahmud build):
# it decides, before preinstall runs, to put the new app in NuktaBangla.localized/ (or
# NuktaBangla-1.localized/ …) instead. preinstall removes the old build; postinstall moves the new
# app back to NuktaBangla.app and removes every side-by-side copy.
cat > "$WORK/scripts/preinstall" <<'SH'
#!/bin/bash
DIR="/Library/Input Methods"
ID="$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$DIR/NuktaBangla.app/Contents/Info.plist" 2>/dev/null)"
if [ -n "$ID" ] && [ "$ID" != "com.nuktasolutions.inputmethod.NuktaBangla" ]; then
    killall NuktaBangla 2>/dev/null || true
    rm -rf "$DIR/NuktaBangla.app"
fi
# A new user starts in ফোনেটিক (saved by the app on its first start). Someone already typing with
# an older version that never saved a layout was in বিজয়, and stays there: saved here, for every
# user whose keyboard settings name নুকতা বাংলা (enabled, selected or used lately).
if [ "$ID" = "com.nuktasolutions.inputmethod.NuktaBangla" ]; then
    for HOME_DIR in /Users/*; do
        U="$(basename "$HOME_DIR")"
        UID_="$(id -u "$U" 2>/dev/null)" || continue
        [ "$UID_" -ge 501 ] || continue
        AS=(launchctl asuser "$UID_" sudo -u "$U" defaults)
        "${AS[@]}" read com.apple.HIToolbox 2>/dev/null \
            | grep -q 'com.nuktasolutions.inputmethod.NuktaBangla' || continue
        "${AS[@]}" read com.nuktasolutions.inputmethod.NuktaBangla layout >/dev/null 2>&1 && continue
        "${AS[@]}" write com.nuktasolutions.inputmethod.NuktaBangla layout -string bijoy
    done
fi
exit 0
SH
chmod +x "$WORK/scripts/preinstall"

# Then stop the running old version so the new one loads.
cat > "$WORK/scripts/postinstall" <<'SH'
#!/bin/bash
DIR="/Library/Input Methods"
# The newest side-by-side copy is the one just installed; older ones are left from past installs.
NEW="$(ls -td "$DIR"/NuktaBangla*.localized/NuktaBangla.app 2>/dev/null | head -1)"
[ -d "$DIR/NuktaBangla.app" ] || [ -z "$NEW" ] || mv "$NEW" "$DIR/NuktaBangla.app"
rm -rf "$DIR"/NuktaBangla*.localized
killall NuktaBangla 2>/dev/null || true
# The install signal (UsageStats, plan ছ), once, as the person at the screen: in the background, so
# the installer never waits on the network (the app gives up after 12 seconds). Nothing while
# ব্যবহারের ডাটা পাঠান is off; a failure is tried again on the next switch to the keyboard.
U="$(stat -f %Su /dev/console)"
UID_="$(id -u "$U" 2>/dev/null)"
if [ -n "$UID_" ] && [ "$UID_" -ge 501 ]; then
    launchctl asuser "$UID_" sudo -u "$U" "$DIR/NuktaBangla.app/Contents/MacOS/NuktaBangla" --install-ping \
        </dev/null >/dev/null 2>&1 &
fi
exit 0
SH
chmod +x "$WORK/scripts/postinstall"

pkgbuild --root "$WORK/root" --component-plist "$WORK/components.plist" \
    --scripts "$WORK/scripts" --install-location "/Library/Input Methods" \
    --identifier com.nuktasolutions.inputmethod.NuktaBangla.pkg --version "$VERSION" \
    --sign "$INSTALLER_ID" --timestamp "$PKG"
rm -rf "$WORK"

if [ -n "$NOTARIZE" ]; then
    xcrun notarytool submit "$PKG" --keychain-profile "$NOTARY_PROFILE" --wait
    xcrun stapler staple "$PKG"
    spctl --assess --type install --verbose=2 "$PKG"
else
    echo "Not notarized (--no-notarize): Gatekeeper will warn on other Macs."
fi
cp INSTALL.txt build/

# The .dmg to share: the pkg and INSTALL.txt in one download. An input method can't be
# drag-installed like an app, so the pkg stays the installer.
DMG="build/NuktaBangla-$VERSION.dmg"
APP_ID="$(security find-identity -v -p codesigning 2>/dev/null | awk -F'"' '/Developer ID Application/ {print $2; exit}')"
mkdir -p "$WORK/dmg"
cp "$PKG" "$WORK/dmg/Install Nukta Bangla.pkg"
cp INSTALL.txt "$WORK/dmg/"
rm -f "$DMG"
hdiutil create -volname "Nukta Bangla $VERSION" -srcfolder "$WORK/dmg" -fs HFS+ -format UDZO -ov "$DMG" >/dev/null
rm -rf "$WORK"
codesign --force --timestamp --sign "$APP_ID" "$DMG"
if [ -n "$NOTARIZE" ]; then
    xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
    xcrun stapler staple "$DMG"
    spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"
fi
echo "Built $DMG (share this) and $PKG"
