#!/usr/bin/env bash
# Signs Leafdict.app with the Developer ID identity, has Apple notarize it, and
# produces a stapled ZIP and DMG, each checked by Gatekeeper. Runs in CI's
# `notarize` job (the `macos-signing` environment holds the secrets).
#
# Usage: packaging/macos/notarize.sh <app-zip> <zip-out> <dmg-out> <arch>...
#   <app-zip>  the macOS ZIP from tools/package.py
#   <arch>     the architectures the binary must contain (arm64 x86_64)
# Needs MAC_CERTIFICATE_P12 (base64), MAC_CERTIFICATE_PASSWORD, MAC_TEAM_ID,
# MAC_NOTARY_APPLE_ID and MAC_NOTARY_APP_PASSWORD (an app-specific password).
set -euo pipefail
umask 077

[ "$#" -ge 4 ] || { echo "Usage: $0 <app-zip> <zip-out> <dmg-out> <arch>..." >&2; exit 2; }
INPUT="$1"
ZIP_OUT="$2"
DMG_OUT="$3"
shift 3
HERE="$(cd "$(dirname "$0")" && pwd)"
BUNDLE_ID="org.leafdict.desktop"
mkdir -p "$(dirname "$ZIP_OUT")" "$(dirname "$DMG_OUT")"

WORK="$(mktemp -d "${RUNNER_TEMP:-/tmp}/leafdict-notarize.XXXXXXXX")"
KEYCHAIN="$WORK/signing.keychain-db"
MOUNT="$WORK/mount"
cleanup() {
    if [ -d "$MOUNT" ]; then
        hdiutil detach "$MOUNT" -quiet >/dev/null 2>&1 || hdiutil detach "$MOUNT" -force -quiet >/dev/null 2>&1 || true
    fi
    security delete-keychain "$KEYCHAIN" >/dev/null 2>&1 || true
    rm -rf "$WORK"
}
trap cleanup EXIT

# The app from this run, and what it must be.
ditto -x -k "$INPUT" "$WORK/in"
APP="$WORK/in/Leafdict.app"
test "$(plutil -extract CFBundleIdentifier raw "$APP/Contents/Info.plist")" = "$BUNDLE_ID"
test -x "$APP/Contents/MacOS/leafdict" || { echo "Leafdict.app/Contents/MacOS/leafdict is not executable" >&2; exit 1; }
have="$(lipo -archs "$APP/Contents/MacOS/leafdict" | tr ' ' '\n' | LC_ALL=C sort | xargs)"
want="$(printf '%s\n' "$@" | LC_ALL=C sort | xargs)"
[ "$have" = "$want" ] || { echo "Leafdict.app has $have, expected $want" >&2; exit 1; }
xattr -cr "$APP"

# A throwaway keychain with the signing identity and Apple's intermediate.
KEYCHAIN_PASSWORD="$(openssl rand -hex 32)"
security create-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
security set-keychain-settings -lut 3600 "$KEYCHAIN"
security unlock-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
printf '%s' "${MAC_CERTIFICATE_P12:?}" | base64 -D > "$WORK/identity.p12"
security import "$WORK/identity.p12" -k "$KEYCHAIN" -P "${MAC_CERTIFICATE_PASSWORD:?}" -T /usr/bin/codesign
rm "$WORK/identity.p12"
security import "$HERE/developer-id-g2.pem" -k "$KEYCHAIN"
security set-key-partition-list -S apple-tool:,apple: -s -k "$KEYCHAIN_PASSWORD" "$KEYCHAIN" >/dev/null
security list-keychains -d user -s "$KEYCHAIN" "$HOME/Library/Keychains/login.keychain-db"
IDENTITY="$(security find-identity -v -p codesigning "$KEYCHAIN" |
    awk -v team="(${MAC_TEAM_ID:?})\"" '/"Developer ID Application: / && index($0, team) { print $2 }')"
[[ "$IDENTITY" =~ ^[0-9A-Fa-f]{40}$ ]] || { echo "expected one Developer ID Application identity for the team" >&2; exit 1; }

xcrun notarytool store-credentials leafdict --keychain "$KEYCHAIN" \
    --apple-id "${MAC_NOTARY_APPLE_ID:?}" --team-id "$MAC_TEAM_ID" --password "${MAC_NOTARY_APP_PASSWORD:?}"
AUTH=(--keychain-profile leafdict --keychain "$KEYCHAIN")

notarize() { # <file> <label>
    local result="$WORK/$2.json" status id
    xcrun notarytool submit "$1" "${AUTH[@]}" --wait --timeout 30m --output-format json > "$result"
    status="$(plutil -extract status raw "$result")"
    id="$(plutil -extract id raw "$result")"
    echo "Apple notarization of the $2: $status ($id)"
    if [ "$status" != Accepted ]; then
        xcrun notarytool log "$id" "${AUTH[@]}"
        exit 1
    fi
}

check_app() { # <app>
    codesign --verify --deep --strict "$1"
    xcrun stapler validate "$1"
    spctl --assess --type execute --verbose=2 "$1"
}

# 1. The app: hardened runtime, no entitlements (Leafdict needs no camera,
#    microphone, JIT or unsigned libraries).
codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP"
codesign --verify --deep --strict "$APP"
ditto -c -k --keepParent "$APP" "$WORK/submit.zip"
notarize "$WORK/submit.zip" app
xcrun stapler staple "$APP"
ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP_OUT"
chmod 644 "$ZIP_OUT"
ditto -x -k "$ZIP_OUT" "$WORK/check"
check_app "$WORK/check/Leafdict.app"

# 2. A DMG with the stapled app and an Applications link, itself signed,
#    notarized and stapled. Build a generously sized writable image first and
#    convert it to UDZO so hdiutil's -srcfolder auto-sizer cannot run out of
#    space on larger universal binaries.
rm -rf "$WORK/submit.zip" "$WORK/check"
APP_MB="$(du -sm "$APP" | awk '{print $1}')"
DMG_MB="$((APP_MB + 80))"
RW_DMG="$WORK/Leafdict-rw.dmg"
DMG="$WORK/Leafdict.dmg"
mkdir -p "$MOUNT"
for attempt in 1 2 3; do
    hdiutil detach "$MOUNT" -force -quiet >/dev/null 2>&1 || true
    rm -f "$RW_DMG" "$DMG"
    if hdiutil create -volname Leafdict -size "${DMG_MB}m" -fs HFS+ -ov -format UDRW "$RW_DMG" \
        && hdiutil attach "$RW_DMG" -nobrowse -readwrite -mountpoint "$MOUNT" >/dev/null \
        && ditto "$APP" "$MOUNT/Leafdict.app" \
        && ln -s /Applications "$MOUNT/Applications" \
        && (hdiutil detach "$MOUNT" -quiet || { sleep 3; hdiutil detach "$MOUNT" -force -quiet; }) \
        && hdiutil convert "$RW_DMG" -format UDZO -imagekey zlib-level=9 -ov -o "$DMG"
    then
        rm -f "$RW_DMG"
        break
    fi
    [ "$attempt" -lt 3 ] || { echo "hdiutil DMG creation failed 3 times" >&2; exit 1; }
    sleep 5
done
codesign --force --timestamp --sign "$IDENTITY" "$DMG"
notarize "$DMG" dmg
xcrun stapler staple "$DMG"
cp "$DMG" "$DMG_OUT"
chmod 644 "$DMG_OUT"
codesign --verify --verbose=2 "$DMG_OUT"
xcrun stapler validate "$DMG_OUT"
spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG_OUT"

# The app inside the finished DMG passes Gatekeeper too.
mkdir -p "$MOUNT"
hdiutil attach "$DMG_OUT" -nobrowse -readonly -mountpoint "$MOUNT"
check_app "$MOUNT/Leafdict.app"
hdiutil detach "$MOUNT" -quiet
echo "Notarized $ZIP_OUT and $DMG_OUT"
