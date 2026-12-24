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
files=("$NAME-$v-macos-arm64.zip" "$NAME-$v-macos-arm64.dmg" "$CLI-$v-darwin-arm64.tar.gz" "$CLI-$v-windows-licenses.txt")
for arch in x64 arm64; do
  files+=("$CLI-$v-linux-$arch.tar.gz" "$CLI-$v-linux-$arch-musl.tar.gz" "$CLI-$v-linux-$arch.deb"
    "$CLI-$v-linux-$arch.rpm" "$CLI-$v-linux-$arch.AppImage"
    "$CLI-$v-windows-$arch.exe" "$CLI-setup-$v-windows-$arch.exe" "$CLI-$v-windows-$arch-portable.exe")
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
bash "$here/sign-rpm.sh" "$dist"
bash "$here/render-install.sh" "$dist/install.sh"
bash "$here/render-install.sh" "$dist/install.ps1"
sums=$(mktemp)
(cd "$dist" && find . -type f | sed 's|^\./||' | LC_ALL=C sort | while IFS= read -r file; do sha256 "$file"; done) > "$sums"
chmod 644 "$sums"
mv "$sums" "$dist/SHA256SUMS"
bash "$here/sign-checksums.sh" "$dist"
bash "$here/release-manifest.sh" "$dist"
(cd "$dist" && ls -l && cat SHA256SUMS) | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
