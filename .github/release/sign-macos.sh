#!/usr/bin/env bash
# sign-macos.sh <build dir> <out dir>: signs the macOS release that scripts/release-macos.sh built
# (ad hoc) with our Developer ID (hardened runtime, secure timestamp), notarizes it, and writes
# into <out dir> the same files, signed (upstream's, for what ours holds):
#
#   <cli>-<version>-darwin-arm64.tar.gz    the CLI, the app's own signed copy (not stapled: a bare
#                                          Mach-O file can't hold a ticket)
#   <Name>-<version>-macos-arm64.zip       <Name>.app, notarized and stapled
#   <Name>-<version>-macos-arm64.dmg       signed, notarized, stapled
#
# Everything here is data: nothing from the build is ever run.
#
# Environment: RELEASE_VERSION, RELEASE_SIGNING_IDENTITY, and for the notary either
# RELEASE_NOTARY_KEY, RELEASE_NOTARY_KEY_ID and RELEASE_NOTARY_ISSUER (macos-credentials.sh; with
# RELEASE_KEYCHAIN) or, on the owner's Mac, RELEASE_NOTARY_PROFILE: the name of what
# `xcrun notarytool store-credentials` saved.
. "$(dirname "$0")/lib.sh"

build=$(cd "$1" && pwd)
mkdir -p "$2"
out=$(cd "$2" && pwd)
v=$RELEASE_VERSION
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

signing=(--force --timestamp --sign "$RELEASE_SIGNING_IDENTITY")
[ -z "${RELEASE_KEYCHAIN:-}" ] || signing+=(--keychain "$RELEASE_KEYCHAIN")
if [ -n "${RELEASE_NOTARY_PROFILE:-}" ]; then
  notary=(--keychain-profile "$RELEASE_NOTARY_PROFILE")
else
  notary=(--key "$RELEASE_NOTARY_KEY" --key-id "$RELEASE_NOTARY_KEY_ID" --issuer "$RELEASE_NOTARY_ISSUER")
fi

sign() { codesign "${signing[@]}" --options runtime "$@"; }

# Library validation, part of the hardened runtime, would keep out the PKCS#11 modules that a person's
# own signing token comes with. For the app and the CLI; the Safari extension has its own.
entitlements="$(cd "$(dirname "$0")" && pwd)/macos-entitlements.plist"
{ [ -f "$entitlements" ] && [ ! -L "$entitlements" ]; } || die "Missing $entitlements."
check_entitlements() {
  local target=$1
  shift
  local xml="$work/entitlements.plist"
  rm -f "$xml"
  codesign -d --entitlements - --xml "$@" "$target" 2>/dev/null > "$xml" ||
    die "Could not read entitlements from $target${*:+ ($*)}."
  [ "$(/usr/libexec/PlistBuddy -c 'Print :com.apple.security.cs.disable-library-validation' "$xml" 2>/dev/null || true)" = "true" ] ||
    die "$target${*:+ ($*)} is missing com.apple.security.cs.disable-library-validation."
}
notarize() {
  local result="$work/notary.json" id
  xcrun notarytool submit "$1" "${notary[@]}" --wait --timeout 45m --output-format json > "$result" || true
  id=$(jq -r '.id // empty' "$result" || true)
  if [ "$(jq -r '.status // empty' "$result" || true)" != Accepted ]; then
    cat "$result" >&2
    [ -z "$id" ] || xcrun notarytool log "$id" "${notary[@]}" >&2 || true
    die "Notarization of $(basename "$1") was not accepted."
  fi
  echo "Notarized $(basename "$1") ($id)."
}

zip="$NAME-$v-macos-arm64.zip"
dmg="$NAME-$v-macos-arm64.dmg"
tarball="$CLI-$v-darwin-arm64.tar.gz"
for file in "$zip" "$tarball"; do [ -f "$build/$file" ] || die "The macOS build has no $file."; done

# ---- What the build holds ---------------------------------------------------

/usr/bin/ditto -x -k "$build/$zip" "$work/unpacked"
app="$work/unpacked/$NAME.app"
if [ ! -d "$app" ] || [ "$(find "$work/unpacked" -mindepth 1 -maxdepth 1 | wc -l | tr -d ' ')" != 1 ]; then
  die "The macOS build must hold exactly $NAME.app."
fi
shell="$app/Contents/PlugIns/Safari.appex"
plist() { /usr/libexec/PlistBuddy -c "Print :$2" "$1/Contents/Info.plist"; }
[ "$(plist "$app" CFBundleIdentifier)" = "$ID" ] || die "$NAME.app has the wrong bundle identifier."
[ "$(plist "$app" CFBundleShortVersionString)" = "$v" ] || die "$NAME.app is not version $v."
[ "$(plist "$shell" CFBundleIdentifier)" = "$ID.safari" ] || die "The Safari extension has the wrong bundle identifier."
# Every Mach-O in the bundle must be one this script signs.
code=("Contents/Helpers/$CLI" "Contents/MacOS/$NAME" "Contents/PlugIns/Safari.appex/Contents/MacOS/Safari")
found=$(cd "$app" && find . -type f -exec file {} + | sed -n 's|^\./\(.*\): *Mach-O.*|\1|p' | LC_ALL=C sort)
[ "$found" = "$(printf '%s\n' "${code[@]}")" ] || die "Unexpected code in $NAME.app: $found"
for file in "${code[@]}"; do
  [ "$(lipo -archs "$app/$file")" = arm64 ] || die "$file is not for Apple silicon alone."
done
mkdir "$work/cli"
tar -xzf "$build/$tarball" -C "$work/cli"
cmp "$work/cli/$CLI" "$app/Contents/Helpers/$CLI" || die "The CLI's tarball and the app hold different ones."

# ---- The app, from the inside out -------------------------------------------

sign --entitlements "$entitlements" --identifier "$ID.cli" "$app/Contents/Helpers/$CLI"
sign --entitlements "$release_root/apps/safari/entitlements.plist" "$shell"
sign --entitlements "$entitlements" "$app"
codesign --verify --deep --strict --verbose=2 "$app"
check_entitlements "$app"
check_entitlements "$app/Contents/Helpers/$CLI"

# The notary makes a ticket for each piece of code in what it's given, so the CLI's tarball needs
# no visit of its own. The app goes first, to have its ticket inside both the zip and the DMG.
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$app" "$work/app.zip"
notarize "$work/app.zip"
xcrun stapler staple "$app"
xcrun stapler validate "$app"

/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$app" "$out/$zip"
cp "$app/Contents/Helpers/$CLI" "$work/cli/$CLI"
# Root's, by number (scripts/brand.sh's root_tar says why), with the system's own tar.
(cd "$work/cli" && COPYFILE_DISABLE=1 /usr/bin/tar --uid 0 --gid 0 --numeric-owner -czf "$out/$tarball" -- *)

bash "$(dirname "$0")/make-dmg.sh" "$app" "$out/$dmg"
codesign "${signing[@]}" "$out/$dmg"
notarize "$out/$dmg"
xcrun stapler staple "$out/$dmg"
xcrun stapler validate "$out/$dmg"
ls -l "$out"
