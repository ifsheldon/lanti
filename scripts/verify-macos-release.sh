#!/usr/bin/env bash
# Checks a macOS release (scripts/release-macos.sh's output) the way a Mac would, and runs it
# briefly. The Release workflow runs it on the build.
#
#   scripts/verify-macos-release.sh <dir> <version>
#
# - The DMG opens in its styled window (background, layout, volume icon) beside an Applications
#   link.
# - DMG and zip hold the same <Name>.app: the bundle identifier and version, Apple silicon, an
#   intact signature (codesign --verify --deep --strict), and no code but the app's and the CLI's,
#   which reports the version. Signed with a Developer ID, the app and DMG must also be notarized
#   and stapled and pass Gatekeeper; ad hoc, they can't.
# - The app starts: a headless snapshot of its window (Rune's --snap).
# - The CLI's tarball holds that CLI and the licence texts.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/brand.sh"

die() {
  echo "$*" >&2
  exit 1
}
[ $# -eq 2 ] || die "Usage: $0 <dir> <version>"
dir=$1
v=$2
dmg="$dir/$NAME-$v-macos-arm64.dmg"
zip="$dir/$NAME-$v-macos-arm64.zip"
check=$(mktemp -d)
trap 'hdiutil detach -quiet "$check/dmg" 2>/dev/null || true; rm -rf "$check"' EXIT

developer_id() {
  codesign -dv --verbose=2 "$1" 2>&1 | grep -q '^Authority=Developer ID Application:'
}

check_app() {
  local app=$1 plist="$1/Contents/Info.plist"
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist")" = "$ID" ] || die "$app has the wrong identifier."
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist")" = "$v" ] || die "$app is not version $v."
  [ -s "$app/Contents/Resources/Assets.car" ] || die "$app has no Assets.car."
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconName' "$plist")" = "AppIcon" ] || die "$app has the wrong CFBundleIconName."
  local found
  found=$(cd "$app" && find . -type f -exec sh -c 'file -b "$1" | grep -q Mach-O && printf "%s\n" "${1#./}"' _ {} \; | LC_ALL=C sort | tr '\n' ' ')
  [ "$found" = "Contents/Helpers/$CLI Contents/MacOS/$NAME " ] || die "Unexpected code in $app: $found"
  for code in "Contents/MacOS/$NAME" "Contents/Helpers/$CLI"; do
    [ "$(lipo -archs "$app/$code")" = arm64 ] || die "$app/$code is not for Apple silicon alone."
  done
  "$app/Contents/Helpers/$CLI" --version | grep -qxF "$CLI $v" || die "$app's $CLI is not version $v."
  [ -s "$app/Contents/Resources/THIRD-PARTY-NOTICES.txt" ] || die "$app has no licence texts."
  codesign --verify --deep --strict --verbose=2 "$app"
  if developer_id "$app"; then
    xcrun stapler validate "$app"
    spctl --assess --type execute --verbose=2 "$app"
  else
    echo "$app is signed ad hoc: Gatekeeper asks before the first launch of a downloaded copy."
  fi
}

if developer_id "$dmg" 2> /dev/null; then
  xcrun stapler validate "$dmg"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"
fi
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$check/dmg" "$dmg"
[ -L "$check/dmg/Applications" ] || die "The DMG has no Applications link."
# The installer window (apps/desktop/assets/dmg) and the volume's icon.
for file in .background.tiff .DS_Store .VolumeIcon.icns; do
  [ -f "$check/dmg/$file" ] || die "The DMG has no $file."
done
/usr/bin/ditto -x -k "$zip" "$check/zip"
check_app "$check/dmg/$NAME.app"
check_app "$check/zip/$NAME.app"
diff -qr "$check/dmg/$NAME.app" "$check/zip/$NAME.app"

# A headless frame of the window: the app starts, lays out and draws.
"$check/zip/$NAME.app/Contents/MacOS/$NAME" --snap "$check/snap.png" --size 800x600 --scale 1 > /dev/null 2>&1 ||
  die "$NAME.app did not start (--snap)."
[ "$(head -c 8 "$check/snap.png" | xxd -p)" = 89504e470d0a1a0a ] || die "$NAME.app's snapshot is not a PNG."

mkdir "$check/cli"
tar -xzf "$dir/$CLI-$v-darwin-arm64.tar.gz" -C "$check/cli"
for file in "$CLI" LICENSE LICENSE-MIT LICENSE-APACHE NOTICE THIRD-PARTY-NOTICES.txt; do
  [ -s "$check/cli/$file" ] || die "The CLI's tarball has no $file."
done
[ "$(find "$check/cli" -type f | wc -l | tr -d ' ')" = 6 ] || die "The CLI's tarball holds more than $CLI and the licence texts."
cmp "$check/cli/$CLI" "$check/zip/$NAME.app/Contents/Helpers/$CLI" || die "The CLI's tarball and the app hold different ones."
echo "Verified $NAME $v for macOS."
