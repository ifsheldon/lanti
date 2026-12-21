# shellcheck shell=sh
# Sourced by the release scripts: the product's names, read from the places they are spelled
# (AGENTS.md, "Naming"), and the version. Set ROOT to the checkout first.
#   NAME     display name: bundle, window, Start Menu (apps/desktop/src/brand.rs)
#   NAME_HANS, NAME_HANT  the display name in Simplified and Traditional Chinese, for what the
#            system localises (the desktop entry's Name[zh_*], the bundle's InfoPlist.strings)
#   ID       BUNDLE_ID: macOS bundle identifier, Linux app id, desktop entry and icon names
#   CLI      the CLI's [[bin]] name (apps/cli/Cargo.toml), also the release files' prefix
#   FFI, LIB the mobile C interface's package and its library (crates/ffi/Cargo.toml): lib<LIB>.a,
#            lib<LIB>.so, <LIB>.xcframework
#   LOWER    NAME in lower case; APP, the desktop app's package and binary, is
#            <lower>-desktop; the CLI's package is <lower>-cli (its command is CLI), the Windows
#            setup's <lower>-setup
#   VERSION  apps/desktop/Cargo.toml's version, which scripts/set-crate-version.sh stamps
#   TARGET   where cargo builds: cargo metadata's target_directory (CARGO_TARGET_DIR, a config's
#            build.target-dir, else target/), as a path this shell takes
BRAND=$ROOT/apps/desktop/src/brand.rs
NAME=$(sed -n 's/^pub const NAME: &str = "\(.*\)";/\1/p' "$BRAND")
NAME_HANS=$(sed -n 's/^pub const NAME_ZH_HANS: &str = "\(.*\)";/\1/p' "$BRAND")
NAME_HANT=$(sed -n 's/^pub const NAME_ZH_HANT: &str = "\(.*\)";/\1/p' "$BRAND")
ID=$(sed -n 's/^pub const BUNDLE_ID: &str = "\(.*\)";/\1/p' "$BRAND")
CLI=$(awk '/^\[\[bin\]\]/{b=1} b && /^name/{gsub(/"/,"",$3); print $3; exit}' "$ROOT/apps/cli/Cargo.toml")
FFI=$(awk '/^\[package\]/{p=1} p && /^name/{gsub(/"/,"",$3); print $3; exit}' "$ROOT/crates/ffi/Cargo.toml")
LIB=$(awk '/^\[lib\]/{l=1} l && /^name/{gsub(/"/,"",$3); print $3; exit}' "$ROOT/crates/ffi/Cargo.toml")
LOWER=$(echo "$NAME" | tr '[:upper:]' '[:lower:]')
# shellcheck disable=SC2034 # Used by the scripts that source this.
APP="$LOWER-desktop"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/apps/desktop/Cargo.toml" | head -1)
[ -n "$NAME" ] && [ -n "$NAME_HANS" ] && [ -n "$NAME_HANT" ] && [ -n "$ID" ] && [ -n "$CLI" ] && [ -n "$FFI" ] && [ -n "$LIB" ] && [ -n "$VERSION" ] || {
  echo "Could not read the names from $BRAND, apps/cli/Cargo.toml and crates/ffi/Cargo.toml." >&2
  exit 1
}

# licences <dir> [<target triple> [<package>...]]: the licence texts every package carries, into
# <dir>: LICENSE (the apps' own, AGPL-3.0), upstream's LICENSE-MIT and LICENSE-APACHE, NOTICE,
# and THIRD-PARTY-NOTICES.txt (scripts/third-party-notices.py) for that target's build of those
# packages (this machine's, the desktop app and the CLI, by default). About links to the last.
licences() {
  licences_dir=$1
  shift
  mkdir -p "$licences_dir"
  for f in LICENSE LICENSE-MIT LICENSE-APACHE NOTICE; do cp "$ROOT/$f" "$licences_dir/$f"; done
  "${PYTHON:-python3}" "$ROOT/scripts/third-party-notices.py" "$licences_dir/THIRD-PARTY-NOTICES.txt" "$@" >&2
}

# sha256_sums <dir>: writes <dir>/SHA256SUMS for the files in <dir> (not SHA256SUMS itself).
sha256_sums() {
  (
    cd "$1" || exit
    if command -v sha256sum >/dev/null 2>&1; then sum="sha256sum"; else sum="shasum -a 256"; fi
    find . -maxdepth 1 -type f ! -name SHA256SUMS | sed 's|^\./||' | LC_ALL=C sort | while IFS= read -r f; do $sum "$f"; done > SHA256SUMS
  )
}
# Where cargo puts what it builds, so a release copies what this build made, not a stale target/
# (a JSON path on Windows has its backslashes doubled; Git Bash takes C:/... as it is).
TARGET=$(cd "$ROOT" && cargo metadata --format-version 1 --no-deps 2>/dev/null | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p' | sed 's/\\\\/\//g')
[ -n "$TARGET" ] || TARGET=${CARGO_TARGET_DIR:-$ROOT/target}
