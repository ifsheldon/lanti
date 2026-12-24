#!/usr/bin/env bash
# Checks a macOS release (scripts/release-macos.sh's output) the way a Mac would, and runs it
# briefly. The Release workflow runs it on the build.
#
#   scripts/verify-macos-release.sh [--signed] <dir> <version>
#
# - The DMG opens in its styled window (background, layout, volume icon) beside an Applications
#   link.
# - DMG and zip hold the same <Name>.app: the bundle identifier and version, Apple silicon, an
#   intact signature (codesign --verify --deep --strict), and no code but the app's, the Safari
#   extension's and the CLI's, which reports the version. Signed with a Developer ID, the app and
#   DMG must also be notarized and stapled and pass Gatekeeper, and be what the updaters of the
#   installed versions take; ad hoc, they can't. --signed insists on a Developer ID.
# - The app starts: a headless snapshot of its window (Rune's --snap).
# - The CLI's tarball holds that CLI and the licence texts.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/brand.sh"

die() {
  echo "$*" >&2
  exit 1
}
signed=false
[ "${1:-}" != --signed ] || { signed=true; shift; }
[ $# -eq 2 ] || die "Usage: $0 [--signed] <dir> <version>"
dir=$1
v=$2
dmg="$dir/$NAME-$v-macos-arm64.dmg"
zip="$dir/$NAME-$v-macos-arm64.zip"
check=$(mktemp -d)
trap 'hdiutil detach -quiet "$check/dmg" 2>/dev/null || true; rm -rf "$check"' EXIT

# grep reads to the end, here and below: with -q it leaves at the first match, and pipefail takes
# codesign's broken pipe for a no.
developer_id() {
  codesign -dv --verbose=2 "$1" 2>&1 | grep '^Authority=Developer ID Application:' > /dev/null
}

check_entitlements() {
  local target=$1
  shift
  local xml="$check/entitlements.plist"
  rm -f "$xml"
  codesign -d --entitlements - --xml "$@" "$target" 2>/dev/null > "$xml" ||
    die "Could not read entitlements from $target${*:+ ($*)}."
  [ "$(/usr/libexec/PlistBuddy -c 'Print :com.apple.security.cs.disable-library-validation' "$xml" 2>/dev/null || true)" = "true" ] ||
    die "$target${*:+ ($*)} is missing com.apple.security.cs.disable-library-validation."
}

check_app() {
  local app=$1 plist="$1/Contents/Info.plist"
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist")" = "$ID" ] || die "$app has the wrong identifier."
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist")" = "$v" ] || die "$app is not version $v."
  [ -s "$app/Contents/Resources/Assets.car" ] || die "$app has no Assets.car."
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconName' "$plist")" = "AppIcon" ] || die "$app has the wrong CFBundleIconName."
  local found shell="Contents/PlugIns/Safari.appex"
  found=$(cd "$app" && find . -type f -exec file {} + | sed -n 's|^\./\(.*\): *Mach-O.*|\1|p' | LC_ALL=C sort | tr '\n' ' ')
  [ "$found" = "Contents/Helpers/$CLI Contents/MacOS/$NAME $shell/Contents/MacOS/Safari " ] || die "Unexpected code in $app: $found"
  for code in "Contents/MacOS/$NAME" "Contents/Helpers/$CLI" "$shell/Contents/MacOS/Safari"; do
    [ "$(lipo -archs "$app/$code")" = arm64 ] || die "$app/$code is not for Apple silicon alone."
  done
  "$app/Contents/Helpers/$CLI" --version | grep -xF "$CLI $v" > /dev/null || die "$app's $CLI is not version $v."
  [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/$shell/Contents/Info.plist")" = "$ID.safari" ] || die "$app's Safari extension has the wrong identifier."
  [ "$(plutil -extract version raw "$app/$shell/Contents/Resources/manifest.json")" = "${v%%-*}" ] || die "$app's Safari extension is not version ${v%%-*}."
  codesign -d --entitlements - "$app/$shell" 2> /dev/null | grep com.apple.security.app-sandbox > /dev/null || die "$app's Safari extension has no sandbox: the system won't start it."
  [ -s "$app/Contents/Resources/THIRD-PARTY-NOTICES.txt" ] || die "$app has no licence texts."
  codesign --verify --deep --strict --verbose=2 "$app"
  if developer_id "$app"; then
    codesign -dv --verbose=2 "$app" 2>&1 | grep -xF "TeamIdentifier=$team" > /dev/null || die "$app isn't signed by the team the updaters take updates from (TEAM, crates/release/src/cli/macos.rs)."
    check_entitlements "$app"
    check_entitlements "$app/Contents/Helpers/$CLI"
    xcrun stapler validate "$app"
    spctl --assess --type execute --verbose=2 "$app"
  elif $signed; then
    die "$app isn't signed with a Developer ID."
  else
    echo "$app is signed ad hoc: Gatekeeper asks before the first launch of a downloaded copy."
  fi
}

team=$(sed -n 's/^pub const TEAM: Option<&str> = Some("\(.*\)");/\1/p' "$ROOT/crates/release/src/cli/macos.rs")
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
