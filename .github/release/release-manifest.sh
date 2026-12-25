#!/usr/bin/env bash
# release-manifest.sh <dist>: writes <dist>/desktop.json and <dist>/cli.json, the manifests the
# app's updater (apps/desktop/src/updater) and the CLI's `update` (crates/release, whose protocol.rs
# has their format) read from the newest GitHub release, for the files in <dist> and their signed
# SHA256SUMS. A platform whose files aren't there is left out: its installs are told of nothing new.
#
# The manifests aren't signed, and needn't be: a file is taken only when the signed SHA256SUMS
# lists it. The addresses are relative to the manifest's own,
# .../releases/latest/download/desktop.json, and name the version's own release, so a download
# goes on from the same files when a newer release comes out meanwhile.
#
# Environment: RELEASE_VERSION, and RELEASE_SEQUENCE, the number this release was built with as
# READER_RELEASE_SEQUENCE: higher than every earlier release's.
. "$(dirname "$0")/lib.sh"

: "${RELEASE_VERSION:?Set RELEASE_VERSION}"
[[ "${RELEASE_SEQUENCE:-}" =~ ^[1-9][0-9]{0,14}$ ]] || die "RELEASE_SEQUENCE must be a whole number from 1, not '${RELEASE_SEQUENCE:-}'."
dist=$(posix "$1")
v=$RELEASE_VERSION

# <target>=<file>, as the apps name the targets (updater/macos.rs, linux.rs, windows.rs).
desktop=(
  "macos-arm64=$NAME-$v-macos-arm64.zip"
  "macos-arm64-dmg=$NAME-$v-macos-arm64.dmg"
  "linux-x64=$CLI-$v-linux-x64.tar.gz"
  "linux-arm64=$CLI-$v-linux-arm64.tar.gz"
  "windows-x64-setup=$CLI-setup-$v-windows-x64.exe"
  "windows-arm64-setup=$CLI-setup-$v-windows-arm64.exe"
  "windows-x64-portable=$CLI-$v-windows-x64-portable.exe"
  "windows-arm64-portable=$CLI-$v-windows-arm64-portable.exe"
)
# As the CLI names them (crates/release/src/cli.rs): the CLI alone, but in glibc Linux's tarball,
# which holds the app too.
cli=(
  "macos-arm64=$CLI_FILE-$v-macos-arm64.tar.gz"
  "linux-x64=$CLI-$v-linux-x64.tar.gz"
  "linux-arm64=$CLI-$v-linux-arm64.tar.gz"
  "linux-x64-musl=$CLI_FILE-$v-linux-x64-musl.tar.gz"
  "linux-arm64-musl=$CLI_FILE-$v-linux-arm64-musl.tar.gz"
  "windows-x64=$CLI_FILE-$v-windows-x64.exe"
  "windows-arm64=$CLI_FILE-$v-windows-arm64.exe"
)
for file in SHA256SUMS SHA256SUMS.sig; do
  [ -f "$dist/$file" ] || die "$dist has no $file: run write-checksums.sh and sign-checksums.sh first."
done

add() { # <target> <file> <sha256>
  targets=$(jq --arg target "$1" --arg url "../../download/v$v/$2" --arg sha256 "$3" --argjson size "$(wc -c < "$dist/$2" | tr -d ' ')" \
    '. + {($target): {url: $url, size: $size, sha256: $sha256}}' <<< "$targets")
}
manifest() { # <artifact> <target>=<file>...
  artifact=$1
  shift
  targets='{}'
  for pair in "$@"; do
    file=${pair#*=}
    [ -f "$dist/$file" ] || { echo "No $file: $artifact's ${pair%%=*} is left out." >&2; continue; }
    # The signed hash, which the file must have.
    signed=$(awk -v f="$file" '$2 == f || $2 == "*" f { print $1 }' "$dist/SHA256SUMS")
    [ -n "$signed" ] || die "SHA256SUMS doesn't list $file."
    [ "$(sha256 "$dist/$file" | cut -c1-64)" = "$signed" ] || die "$file isn't the one SHA256SUMS lists."
    add "${pair%%=*}" "$file" "$signed"
  done
  [ "$targets" != '{}' ] || die "$dist has none of $v's files for $artifact.json."
  add sha256sums SHA256SUMS "$(sha256 "$dist/SHA256SUMS" | cut -c1-64)"
  add sha256sums-sig SHA256SUMS.sig "$(sha256 "$dist/SHA256SUMS.sig" | cut -c1-64)"

  jq -n --arg app "$(printf '%s' "$NAME" | tr '[:upper:]' '[:lower:]')" --arg artifact "$artifact" --arg version "$v" --argjson sequence "$RELEASE_SEQUENCE" \
    --arg published "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --argjson targets "$targets" \
    '{schema: 1, app: $app, artifact: $artifact, channel: "stable", sequence: $sequence, published_at: $published,
      release: {version: $version, rollout_percent: 100, distributions: [{kind: "direct"}], targets: $targets}}' > "$dist/$artifact.json"
  echo "$dist/$artifact.json: $v, sequence $RELEASE_SEQUENCE, $(jq -r '.release.targets | keys | join(", ")' "$dist/$artifact.json")"
}
manifest desktop "${desktop[@]}"
manifest cli "${cli[@]}"
