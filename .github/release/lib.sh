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

release_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
ROOT=$release_root
. "$release_root/.github/release/names.sh"
[ -n "$NAME" ] && [ -n "$ID" ] && [ -n "$CLI" ] || die "Could not read the product's names."
