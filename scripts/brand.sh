# shellcheck shell=sh
# Sourced by the release scripts: the product's names, read from the places they are spelled
# (AGENTS.md, "Naming"), and the version. Set ROOT to the checkout first.
#   NAME     display name: bundle, window, Start Menu (apps/desktop/src/brand.rs)
#   NAME_HANS, NAME_HANT  the display name in Simplified and Traditional Chinese, for what the
#            system localises (the desktop entry's Name[zh_*], the bundle's InfoPlist.strings)
#   ID       BUNDLE_ID: macOS bundle identifier, Linux app id, desktop entry and icon names
#   SCHEME   the app's own links' scheme (brand.rs)
#   CLI      the CLI's [[bin]] name (apps/cli/Cargo.toml), also the release files' prefix;
#            CLI_FILE is the prefix of those that hold the CLI alone
#   LOWER    NAME in lower case; APP, the desktop app's package and binary, is
#            <lower>-desktop; the CLI's package is <lower>-cli (its command is CLI), the Windows
#            setup's <lower>-setup
#   VERSION  apps/desktop/Cargo.toml's version, which scripts/set-crate-version.sh stamps
#   TARGET   where cargo builds: cargo metadata's target_directory (CARGO_TARGET_DIR, a config's
#            build.target-dir, else target/), as a path this shell takes
BRAND=$ROOT/apps/desktop/src/brand.rs
. "$ROOT/.github/release/names.sh"
NAME_HANS=$(brand NAME_ZH_HANS)
NAME_HANT=$(brand NAME_ZH_HANT)
# shellcheck disable=SC2034 # Used by the scripts that source this.
SCHEME=$(brand SCHEME)
LOWER=$(echo "$NAME" | tr '[:upper:]' '[:lower:]')
# shellcheck disable=SC2034 # Used by the scripts that source this.
APP="$LOWER-desktop"
VERSION=$(pkg_version "$ROOT/apps/desktop/Cargo.toml")
[ -n "$NAME" ] && [ -n "$NAME_HANS" ] && [ -n "$NAME_HANT" ] && [ -n "$ID" ] && [ -n "$SCHEME" ] && [ -n "$CLI" ] && [ -n "$VERSION" ] || {
  echo "Could not read the names from $BRAND and apps/cli/Cargo.toml." >&2
  exit 1
}

# The licence texts a package carries, by name: all copied but the last, which is made. install.sh
# and the app's updater (updater/launcher.rs) have the same list.
LICENCES="LICENSE LICENSE-MIT LICENSE-APACHE NOTICE THIRD-PARTY-NOTICES.txt"

# licences <dir> [<target triple>[,<another>...] [<package>...]]: the licence texts every package
# carries, into <dir>: LICENSE (the apps' own, AGPL-3.0), upstream's LICENSE-MIT and LICENSE-APACHE,
# NOTICE, and THIRD-PARTY-NOTICES.txt (scripts/third-party-notices.py) for that target's build of those
# packages (this machine's, the desktop app and the CLI, by default). About links to the last.
licences() {
  licences_dir=$1
  shift
  mkdir -p "$licences_dir"
  for f in ${LICENCES% *}; do cp "$ROOT/$f" "$licences_dir/$f"; done
  "${PYTHON:-python3}" "$ROOT/scripts/third-party-notices.py" "$licences_dir/THIRD-PARTY-NOTICES.txt" "$@" >&2
}

# licences_file <file> <dir>: the texts `licences` put in <dir>, as one file: the release's, for its
# files that hold a program alone and can't carry them.
licences_file() {
  for f in $LICENCES; do
    printf '===== %s =====\n\n' "$f"
    cat "$2/$f"
    echo
  done > "$1"
}

# root_tar <tarball> <arguments>: packs a release's tarball. Its files belong to root, by number, not
# to whoever built it (1001 on GitHub's Linux, 501 on a Mac): unpacked by root they would go to that
# account of the machine they land on, which could then change a program root runs.
root_tar() {
  root_tar_file=$1
  shift
  case "$(tar --version 2>/dev/null)" in
    *GNU*) tar --owner=0 --group=0 --numeric-owner -czf "$root_tar_file" "$@" ;;
    *) COPYFILE_DISABLE=1 tar --uid 0 --gid 0 --numeric-owner -czf "$root_tar_file" "$@" ;;
  esac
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
