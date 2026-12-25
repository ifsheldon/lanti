# shellcheck shell=sh disable=SC2034
# Sourced with ROOT set to the checkout, by lib.sh here and scripts/brand.sh: the product's names, from
# the files that spell them (AGENTS.md, "Naming"). It lives here because the jobs that hold the keys
# check out this directory alone of the scripts.

# brand <constant>: a string of brand.rs.
brand() { sed -n "s/^pub const $1: &str = \"\(.*\)\";/\1/p" "$ROOT/apps/desktop/src/brand.rs"; }
# pkg_version <Cargo.toml>: the package's own version.
pkg_version() {
  awk '/^\[package\]/ { p = 1; next } /^\[/ { p = 0 } p && /^version = "/ { gsub(/^version = "|"$/, ""); print; exit }' "$1"
}

NAME=$(brand NAME)
ID=$(brand BUNDLE_ID)
CLI=$(awk '/^\[\[bin\]\]/{b=1} b && /^name/{gsub(/"/,"",$3); print $3; exit}' "$ROOT/apps/cli/Cargo.toml")
# What a release file that holds the CLI alone starts with (crates/release/src/cli.rs has the same).
CLI_FILE=$CLI-cli
