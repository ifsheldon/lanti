#!/usr/bin/env bash
# plan.sh: checks that this run can release the checked-out commit of `lanti`, and writes the
# version and sequence to $GITHUB_OUTPUT. The version is the apps' own (Cargo.toml): raising it is
# a commit, so what is built is what is in the repository.
#
# The sequence is this workflow's run number, which only grows. The updater never goes to a
# release whose sequence is lower, so a workflow file under another name, which counts from 1
# again, needs an offset here.
#
# Environment: DRAFT (true to end in a draft release), REF, GITHUB_RUN_NUMBER, GITHUB_REPOSITORY,
# GH_TOKEN.
. "$(dirname "$0")/lib.sh"

cd "$release_root"
pkg_version() {
  awk '/^\[package\]/ { p = 1; next } /^\[/ { p = 0 } p && /^version = "/ { gsub(/^version = "|"$/, ""); print; exit }' "$1"
}
version=$(pkg_version apps/desktop/Cargo.toml)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-(alpha|beta)\.[1-9][0-9]*)?$ ]] || die "apps/desktop's version must be X.Y.Z or X.Y.Z-alpha.N, not '$version'."
[ "$(pkg_version apps/cli/Cargo.toml)" = "$version" ] || die "apps/desktop and apps/cli must have the same version."
sequence=$GITHUB_RUN_NUMBER
if [ "$DRAFT" = true ]; then
  [ "$REF" = refs/heads/lanti ] || die "Releases are made from lanti, not $REF."
  [ -s "docs/releases/${version%%-*}.md" ] || die "$version has no release notes: docs/releases/${version%%-*}.md."
  # 200 with [] when there is none, so a failed lookup stops here instead of reading as "none".
  tags=$(gh api "repos/$GITHUB_REPOSITORY/git/matching-refs/tags/v$version" --jq "[.[] | select(.ref == \"refs/tags/v$version\")] | length") || die "Couldn't look up the tag v$version."
  [ "$tags" = 0 ] || die "v$version is released already: raise the version in both apps' Cargo.toml."
  latest=$(gh api "repos/$GITHUB_REPOSITORY/releases" --jq '[.[] | select(.draft | not)] | length') || die "Couldn't list the releases."
  if [ "$latest" != 0 ]; then
    before=$(curl -fsSL "https://github.com/$GITHUB_REPOSITORY/releases/latest/download/desktop.json" | jq -er .sequence) || die "Couldn't read the latest release's sequence."
    [ "$sequence" -gt "$before" ] || die "This run's sequence is $sequence, and the latest release's is $before: the apps wouldn't update to it."
  fi
fi
{
  echo "version=$version"
  echo "sequence=$sequence"
} >> "$GITHUB_OUTPUT"
echo "Building $version (sequence $sequence) from $(git rev-parse HEAD 2> /dev/null || echo "${GITHUB_SHA:-?}")." | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
