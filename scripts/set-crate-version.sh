#!/bin/sh
# Stamps a release version into the two app crates, apps/desktop and apps/cli (their version is
# the product's), and their Cargo.lock entries, so the binaries and bundles report it: a dev
# build's 0.0.0-dev-<run number>[.<attempt>] or a prerelease X.Y.Z-beta.N of the checked-out
# version. Release builds only; the change is never committed. Deadbolt's and Hex's script.
#
#   scripts/set-crate-version.sh <source root> <version>
set -eu

[ $# -eq 2 ] || { echo "Usage: $0 <source root> <version>" >&2; exit 1; }
root=$1
version=$2
pkg_version() {
  awk '/^\[package\]/ { p = 1; next } /^\[/ { p = 0 } p && /^version = "/ { gsub(/^version = "|"$/, ""); print; exit }' "$1"
}
pkg_name() {
  awk '/^\[package\]/ { p = 1; next } /^\[/ { p = 0 } p && /^name = "/ { gsub(/^name = "|"$/, ""); print; exit }' "$1"
}
current=$(pkg_version "$root/apps/desktop/Cargo.toml")
[ "$(pkg_version "$root/apps/cli/Cargo.toml")" = "$current" ] || {
  echo "apps/desktop and apps/cli must have the same version." >&2
  exit 1
}
[ "$version" = "$current" ] && exit 0
printf '%s\n' "$version" | grep -Eq "^(0\.0\.0-dev-[1-9][0-9]*(\.[1-9][0-9]*)?|$(printf '%s' "$current" | sed 's/\./\\./g')-beta\.[0-9]+)\$" || {
  echo "Can only stamp 0.0.0-dev-<run> or a $current-beta.N prerelease, not $version." >&2
  exit 1
}

for manifest in "$root/apps/desktop/Cargo.toml" "$root/apps/cli/Cargo.toml"; do
  awk -v current="$current" -v version="$version" '
    /^\[/ { section = $0 }
    section == "[package]" && $0 == "version = \"" current "\"" { $0 = "version = \"" version "\"" }
    { print }
  ' "$manifest" > "$manifest.next"
  mv "$manifest.next" "$manifest"
done
awk -v current="$current" -v version="$version" \
  -v desktop="$(pkg_name "$root/apps/desktop/Cargo.toml")" -v cli="$(pkg_name "$root/apps/cli/Cargo.toml")" '
  /^\[\[package\]\]/ { package = 0 }
  $0 == "name = \"" desktop "\"" || $0 == "name = \"" cli "\"" { package = 1 }
  package && $0 == "version = \"" current "\"" { $0 = "version = \"" version "\""; package = 0 }
  { print }
' "$root/Cargo.lock" > "$root/Cargo.lock.next"
mv "$root/Cargo.lock.next" "$root/Cargo.lock"

[ "$(pkg_version "$root/apps/desktop/Cargo.toml")" = "$version" ] && [ "$(pkg_version "$root/apps/cli/Cargo.toml")" = "$version" ] ||
  { echo "Stamping the app manifests failed." >&2; exit 1; }
[ "$(grep -c "^version = \"$version\"" "$root/Cargo.lock")" = 2 ] || { echo "Stamping $root/Cargo.lock failed." >&2; exit 1; }
echo "Building as $version." >&2
