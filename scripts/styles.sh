#!/usr/bin/env bash
# Makes crates/styles/styles.pack anew: every citation style, the languages they are written in and
# the short forms of journals' names, from the commits named here. Run it before a release with newer
# commits, not in between: each new pack is 2.5 MB more in the repository.
set -euo pipefail
cd "$(dirname "$0")/.."

STYLES=69726679e473aed64dc5b5849406057a80686d5a   # github.com/citation-style-language/styles
CHINESE=5296c389844ff7486c0ab7d206852333f7a04a31  # github.com/zotero-chinese/styles
LOCALES=3d449eb4123edceeb380795f1e6137e6026801da  # github.com/citation-style-language/locales

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

# fetch NAME REPOSITORY COMMIT: only that commit's files.
fetch() {
  git init -q "$work/$1"
  git -C "$work/$1" fetch -q --depth 1 "https://github.com/$2" "$3"
  git -C "$work/$1" checkout -q FETCH_HEAD
}
fetch styles citation-style-language/styles "$STYLES"
fetch chinese zotero-chinese/styles "$CHINESE"
fetch locales citation-style-language/locales "$LOCALES"
git submodule update --init --depth 1 zotero-pins/zotero

cargo run --release --manifest-path crates/styles/Cargo.toml --example pack -- \
  "$work/styles" "$work/chinese" "$work/locales" zotero-pins/zotero/resource/schema/abbreviations.json \
  crates/styles "styles ${STYLES:0:9}, zotero-chinese ${CHINESE:0:9}, locales ${LOCALES:0:9}"
