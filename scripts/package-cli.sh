#!/bin/sh
# Packs one platform's release tarball, <cli>-<version>-<platform>.tar.gz, from a Cargo output
# directory, as Deadbolt's scripts/package-cli.sh: the CLI at the root; on glibc Linux the desktop
# app (<lower>-desktop), its desktop entry (<BUNDLE_ID>.desktop), file types (<BUNDLE_ID>.mime.xml) and hicolor icons (icons/) beside
# it, which install.sh installs; and on every platform the licence texts (scripts/brand.sh's
# licences). On macOS the app ships as <Name>.app (the DMG and zip), on Windows in the
# setup and as the portable app, beside the CLI alone (scripts/release-windows.sh).
#
#   scripts/package-cli.sh <version> <platform> <cargo output dir> <out>
#
# <platform> is linux-x64, linux-arm64 (glibc, with the app), linux-x64-musl, linux-arm64-musl
# (static, the CLI alone), darwin-x64 or darwin-arm64.
set -eu

[ $# -eq 4 ] || { echo "Usage: $0 <version> <platform> <cargo output dir> <out>" >&2; exit 1; }
version=$1 platform=$2 bin=$3 out=$4
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/brand.sh"

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
[ -f "$bin/$CLI" ] || { echo "$bin/$CLI is missing." >&2; exit 1; }
install -m755 "$bin/$CLI" "$stage/$CLI"
files=$CLI
case "$platform" in
  linux-x64 | linux-arm64)
    [ -f "$bin/$APP" ] || { echo "$bin/$APP is missing." >&2; exit 1; }
    install -m755 "$bin/$APP" "$stage/$APP"
    for size in 16 32 64 128 256 512; do
      install -Dm644 "$ROOT/apps/desktop/assets/icon/png/icon-$size.png" "$stage/icons/hicolor/${size}x${size}/apps/$ID.png"
    done
    install -Dm644 "$ROOT/apps/desktop/assets/icon/icon.svg" "$stage/icons/hicolor/scalable/apps/$ID.svg"
    . "$ROOT/scripts/linux-desktop-entry.sh"
    desktop_entry "$APP" > "$stage/$ID.desktop"
    link_entry "$APP" > "$stage/$ID.link.desktop"
    install -m644 "$ROOT/packaging/linux/mime.xml" "$stage/$ID.mime.xml"
    files="$files $APP $ID.desktop $ID.link.desktop $ID.mime.xml icons"
    ;;
  linux-x64-musl | linux-arm64-musl | darwin-x64 | darwin-arm64) ;;
  *) echo "Unknown platform $platform." >&2; exit 1 ;;
esac
# The licence texts beside the binaries, the notices for what this tarball holds.
case "$platform" in
  linux-x64*) triple=x86_64-unknown-linux ;;
  linux-arm64*) triple=aarch64-unknown-linux ;;
  darwin-x64) triple=x86_64-apple-darwin ;;
  darwin-arm64) triple=aarch64-apple-darwin ;;
esac
case "$platform" in
  linux-x64 | linux-arm64) licences "$stage" "$triple-gnu" "$APP" "$LOWER-cli" ;;
  linux-*-musl) licences "$stage" "$triple-musl" "$LOWER-cli" ;;
  darwin-*) licences "$stage" "$triple" "$LOWER-cli" ;;
esac
files="$files LICENSE LICENSE-MIT LICENSE-APACHE NOTICE THIRD-PARTY-NOTICES.txt"

mkdir -p "$out"
tarball="$out/$CLI-$version-$platform.tar.gz"
# shellcheck disable=SC2086 # $files is a list of plain names.
COPYFILE_DISABLE=1 tar -czf "$tarball" -C "$stage" $files
echo "$tarball"
