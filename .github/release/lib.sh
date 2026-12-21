# shellcheck shell=bash
# Shared helpers for the release scripts. Sourced, never executed (Hex's and Deadbolt's).
#
# .github/release/ and .github/workflows/release.yml are the security boundary for releases
# (the release environment is only for lanti). The job that holds the key checks out only this
# directory (and the files that name the product, read as data), and runs only these scripts, on
# verified artifacts that they treat as data: it never builds or runs repository code or the
# artifacts.

set -euo pipefail

die() {
  echo "::error::$*" >&2
  exit 1
}

sha256() {
  if command -v sha256sum > /dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi
}

# Windows runners pass D:\a\_temp style paths; Git Bash tools want /d/a/_temp.
posix() {
  if command -v cygpath > /dev/null; then cygpath -u "$1"; else printf '%s' "$1"; fi
}

# The product's names, from the files that spell them (AGENTS.md, "Naming"); scripts/brand.sh
# reads the same, for the build scripts.
release_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
# shellcheck disable=SC2034 # Used by the scripts that source this.
NAME=$(sed -n 's/^pub const NAME: &str = "\(.*\)";/\1/p' "$release_root/apps/desktop/src/brand.rs")
# shellcheck disable=SC2034
ID=$(sed -n 's/^pub const BUNDLE_ID: &str = "\(.*\)";/\1/p' "$release_root/apps/desktop/src/brand.rs")
# shellcheck disable=SC2034
CLI=$(awk '/^\[\[bin\]\]/{b=1} b && /^name/{gsub(/"/,"",$3); print $3; exit}' "$release_root/apps/cli/Cargo.toml")
[ -n "$NAME" ] && [ -n "$ID" ] && [ -n "$CLI" ] || die "Could not read the product's names."
