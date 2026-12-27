#!/usr/bin/env bash
# assemble.sh <in> <dist>: gathers the release files from the verified artifacts in <in>/<name>/
# into <dist>, refusing any file that is not a release file of RELEASE_VERSION or that two
# artifacts both hold, and requiring every one. Then it signs the .rpm files (sign-rpm.sh, with
# RPM_SIGNING_KEY) and writes install.sh and install.ps1
# (render-install.sh), <dist>/SHA256SUMS over everything, its signatures (sign-checksums.sh, with
# RELEASE_SIGNING_KEY) and the manifests the app's updater and the CLI's `update` read (release-manifest.sh, with
# RELEASE_SEQUENCE). The build artifacts' own SHA256SUMS are skipped.
. "$(dirname "$0")/lib.sh"

here=$(cd "$(dirname "$0")" && pwd)
in=$(posix "$1")
dist=$(posix "$2")
v=$RELEASE_VERSION
files=("$NAME-$v-macos-arm64.zip" "$NAME-$v-macos-arm64.dmg" "$CLI_FILE-$v-macos-arm64.tar.gz"
  "$CLI-$v-windows-licenses.txt" "$CLI_FILE-$v-licenses.txt")
for arch in x64 arm64; do
  files+=("$CLI-$v-linux-$arch.tar.gz" "$CLI_FILE-$v-linux-$arch-musl.tar.gz" "$CLI-$v-linux-$arch.deb"
    "$CLI-$v-linux-$arch.rpm" "$CLI-$v-linux-$arch.AppImage"
    "$CLI_FILE-$v-windows-$arch.exe" "$CLI-setup-$v-windows-$arch.exe" "$CLI-$v-windows-$arch-portable.exe")
done
mkdir -p "$dist"
[ -z "$(ls -A "$dist")" ] || die "$dist isn't empty."
for file in "$in"/*/*; do
  name=$(basename "$file")
  [ "$name" = SHA256SUMS ] && continue
  known=false
  for release in "${files[@]}"; do [ "$name" != "$release" ] || known=true; done
  $known || die "$name is not a release file of $NAME $v."
  [ ! -e "$dist/$name" ] || die "Two artifacts hold $name."
  cp "$file" "$dist/$name"
done
for release in "${files[@]}"; do
  [ -f "$dist/$release" ] || die "The release lacks $release."
done
# The CLI's `update` takes a tarball of the CLI alone only when it holds nothing else
# (crates/release/src/tar.rs). 0.1.0's and 0.1.1's had the licence texts in them too, and none could be
# updated to 0.1.1.
for file in "$dist/$CLI_FILE-$v"-*.tar.gz; do
  [ "$(tar -tzf "$file")" = "$CLI" ] || die "$(basename "$file") doesn't hold $CLI alone."
done
bash "$here/sign-rpm.sh" "$dist"
bash "$here/render-install.sh" "$dist/install.sh"
bash "$here/render-install.sh" "$dist/install.ps1"
bash "$here/write-checksums.sh" "$dist" > /dev/null
bash "$here/sign-checksums.sh" "$dist"
bash "$here/release-manifest.sh" "$dist"
(cd "$dist" && ls -l && cat SHA256SUMS) | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
