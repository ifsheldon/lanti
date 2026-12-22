#!/bin/sh
# Builds the macOS release as the Release workflow's build-macos job publishes it,
# into dist/ or <out>:
#   <Name>-<v>-macos-arm64.zip       <Name>.app with the CLI in it (install.sh and the app's
#                                    updater install this one)
#   <Name>-<v>-macos-arm64.dmg       the same app beside an Applications link, in the window
#                                    apps/desktop/assets/dmg draws
#   <cli>-<v>-darwin-arm64.tar.gz    the CLI on its own, for servers and CI
#   SHA256SUMS                       their checksums
# Apple silicon only.
# The app carries the browser extension for Safari: SAFARI_EXTENSION, or what extension/build.sh made
# here. The app and CLI are signed ad hoc, or with READER_CODESIGN_IDENTITY; the Release workflow
# signs them for good afterwards (.github/release/sign-macos.sh). READER_VERSION makes it a
# release build and stamps that version first where it isn't the checkout's
# (scripts/set-crate-version.sh; CI does, and never commits it).
#
#   scripts/release-macos.sh [<out>]
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
# The toolchain: rustup's when it's there, and the target checked before anything is built or
# removed.
[ -x "$HOME/.cargo/bin/cargo" ] && PATH="$HOME/.cargo/bin:$PATH" && export PATH
target=aarch64-apple-darwin
if command -v rustup >/dev/null 2>&1; then rustup target add "$target" >&2; fi
[ -d "$(rustc --print sysroot)/lib/rustlib/$target/lib" ] ||
  { echo "release-macos.sh: $(command -v cargo) ($(rustc --version)) has no $target target: install rustup (https://rustup.rs) or run rustup target add $target" >&2; exit 1; }
[ -z "${READER_VERSION:-}" ] || scripts/set-crate-version.sh "$ROOT" "$READER_VERSION"
. scripts/brand.sh
mkdir -p "${1:-dist}"
out=$(cd "${1:-dist}" && pwd)
PROFILE=${PROFILE:-dist}
export PROFILE
v=$VERSION
zip="$out/$NAME-$v-macos-arm64.zip"
dmg="$out/$NAME-$v-macos-arm64.dmg"
rm -f "${out:?}/$NAME-$v-macos-arm64.zip" "${out:?}/$NAME-$v-macos-arm64.dmg" "${out:?}/$CLI-$v-darwin-arm64.tar.gz" "${out:?}/SHA256SUMS"

SAFARI_EXTENSION=${SAFARI_EXTENSION:-$TARGET/extension/safari}
export SAFARI_EXTENSION
app=$(scripts/bundle-macos.sh --release)

# The bundle's own copy of the CLI, already signed.
IDENTITY=${READER_CODESIGN_IDENTITY:--}
scripts/package-cli.sh "$v" darwin-arm64 "$app/Contents/Helpers" "$out" > /dev/null

/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$app" "$zip"
bash .github/release/make-dmg.sh "$app" "$dmg"
[ "$IDENTITY" = - ] || codesign --force --timestamp --sign "$IDENTITY" "$dmg"

sha256_sums "$out"
ls -l "$out" >&2
