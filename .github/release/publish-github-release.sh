#!/usr/bin/env bash
# publish-github-release.sh <dist>: puts the release files in <dist> on GitHub as the draft release
# v<RELEASE_VERSION> at RELEASE_COMMIT: every file uploaded, and downloaded again to compare. The
# owner looks at it and publishes it, as the latest release and never as a pre-release: the apps
# read only the one marked Latest. GitHub makes the tag then. A rerun starts the draft again.
#
# Environment: RELEASE_VERSION, RELEASE_COMMIT, GITHUB_REPOSITORY, GH_TOKEN.
. "$(dirname "$0")/lib.sh"

here=$(cd "$(dirname "$0")" && pwd)
dist=$(posix "$1")
repo=$GITHUB_REPOSITORY
v=$RELEASE_VERSION
tag="v$v"
temporary=$(mktemp -d)
trap 'rm -rf "${temporary:?}"' EXIT

# The version's announcement when it has one, whose "# " title is the release's; else its notes (the
# app's own, under "What's new"), whose title only the app shows. Then how to install.
text="$release_root/docs/releases/announcements/${v%%-*}.md"
title="$NAME $v"
if [ -f "$text" ]; then
  title=$(sed -n '1s/^# //p' "$text")
  [ -n "$title" ] || die "$text must start with a # title."
else
  text="$release_root/docs/releases/${v%%-*}.md"
fi
{
  sed 1d "$text"
  echo
  cat "$here/notes.md"
} | sed -e "s|@NAME@|$NAME|g" -e "s|@CLI@|$CLI|g" -e "s|@REPO@|$repo|g" -e "s|@VERSION@|$v|g" -e "s|@COMMIT@|$RELEASE_COMMIT|g" > "$temporary/notes.md"

if gh release view "$tag" -R "$repo" --json isDraft > "$temporary/release.json" 2> "$temporary/error"; then
  [ "$(jq -r .isDraft "$temporary/release.json")" = true ] || die "$tag is published already."
  gh release delete "$tag" -R "$repo" --yes
elif ! grep -qi 'release not found' "$temporary/error"; then
  # GitHub couldn't be asked: going on could leave a second draft of the same tag.
  cat "$temporary/error" >&2
  die "Can't tell whether $tag has a draft already."
fi
gh release create "$tag" -R "$repo" --draft --target "$RELEASE_COMMIT" --title "$title" --notes-file "$temporary/notes.md" "$dist"/*
mkdir "$temporary/mirror"
gh release download "$tag" -R "$repo" --dir "$temporary/mirror"
diff -r "$dist" "$temporary/mirror" || die "GitHub's files differ from the release's."
url=$(gh release view "$tag" -R "$repo" --json url --jq .url)
{
  echo "The draft is ready: $url"
  echo "Look at it, then publish it with “Set as the latest release” on and “Set as a pre-release” off."
} | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
