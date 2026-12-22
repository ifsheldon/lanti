#!/usr/bin/env bash
# Builds the browser extension: Zotero's connector at the commit in zotero-pins/, with our changes
# laid over it. Needs the pins (git submodule update --init zotero-pins/zotero-connectors
# zotero-pins/zotero zotero-pins/translators), node and npm, jq, rsync and rsvg-convert.
#
#   extension/build.sh            from the pins, into target/extension/{chrome,firefox,safari}
#   extension/build.sh again      the same from target/extension/source as it is now: to work on it
#   extension/build.sh save       write what was changed in target/extension/source back to
#                                 overlay/, patches/ and removed.txt
#
# LANTI_PINS names another folder of pins.
#
# A file of ours, or one of upstream's we wrote anew, is whole in overlay/; the smaller changes are
# in patches/, and what is taken out in removed.txt. overlay/replaces.txt has the checksum of each of
# upstream's files we replaced: when a newer pin changed one, the build stops and names it, and
# somebody looks at what is new in it. A patch that no longer fits stops it too.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"
pins="${LANTI_PINS:-$root/zotero-pins}"
upstream="$pins/zotero-connectors"
out="${CARGO_TARGET_DIR:-$root/target}/extension"
source="$out/source"
work="$out/work"

fail() { echo "$1" >&2; exit 1; }
sum() { shasum -a 256 "$1" | cut -d' ' -f1; }

[ -f "$upstream/gulpfile.js" ] || fail "No pins in $pins: git submodule update --init zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators"

# Nothing of these is looked at when changes are saved
left_out=(--exclude=.git --exclude=/node_modules --exclude=/build --exclude=/dist --exclude=/test
	--exclude=/src/zotero --exclude=/src/zotero-google-docs-integration --exclude=.DS_Store)

fresh_source() {
	rm -rf "$source"
	mkdir -p "$source"
	rsync -a "${left_out[@]}" "$upstream/" "$source/"
	while read -r hash path; do
		[ "$(sum "$source/$path")" = "$hash" ] || fail "Upstream changed $path, which overlay/ replaces: look at the change, then run save"
	done < "$here/overlay/replaces.txt"
	rsync -a --exclude=replaces.txt "$here/overlay/" "$source/"
	while read -r path; do
		rm "$source/$path"
		rmdir "$source/$(dirname "$path")" 2>/dev/null || true
	done < "$here/removed.txt"
	(cd "$here/patches" && find . -name '*.patch' | sort) | while read -r patch; do
		patch -s -d "$source" -p1 --no-backup-if-mismatch < "$here/patches/$patch" || fail "$patch doesn't fit any more"
	done
}

save() {
	[ -d "$source" ] || fail "Nothing to save: build first"
	rm -rf "$here/overlay" "$here/patches"
	mkdir -p "$here/overlay" "$here/patches"
	: > "$here/removed.txt"
	: > "$here/overlay/replaces.txt"
	local list="$out/list"
	rsync -rcni --delete "${left_out[@]}" "$source/" "$upstream/" > "$list"
	while read -r what path; do
		case "$what" in
			\*deleting) [ "${path%/}" != "$path" ] || echo "$path" >> "$here/removed.txt" ;;
			\>f*)
				if [ -f "$upstream/$path" ]; then
					local kept
					kept=$(diff "$upstream/$path" "$source/$path" | grep -c '^<' || true)
					if [ $((kept * 2)) -lt "$(wc -l < "$upstream/$path")" ]; then
						mkdir -p "$here/patches/$(dirname "$path")"
						diff -u --label "a/$path" --label "b/$path" "$upstream/$path" "$source/$path" > "$here/patches/$path.patch" || true
						continue
					fi
					echo "$(sum "$upstream/$path") $path" >> "$here/overlay/replaces.txt"
				fi
				mkdir -p "$here/overlay/$(dirname "$path")"
				cp "$source/$path" "$here/overlay/$path" ;;
		esac
	done < "$list"
	sort -o "$here/removed.txt" "$here/removed.txt"
	sort -k2 -o "$here/overlay/replaces.txt" "$here/overlay/replaces.txt"
}

build() {
	rm -rf "$work" "$out/chrome" "$out/firefox" "$out/safari"
	mkdir -p "$work/src/zotero-google-docs-integration/src/connector"
	rsync -a "$source/" "$work/"
	# Upstream's build copies these; they are its own submodules
	echo '{}' > "$work/src/zotero-google-docs-integration/package.json"
	ln -s "$(cd "$pins/zotero" && pwd)" "$work/src/zotero"

	local modules="$out/node_modules" lock
	lock="$(sum "$work/package-lock.json")"
	if [ "$(cat "$out/node_modules.lock" 2>/dev/null)" != "$lock" ]; then
		rm -rf "$modules"
		# None of its packages' own scripts are needed, so none is run
		(cd "$work" && npm ci --ignore-scripts --no-audit --no-fund)
		mv "$work/node_modules" "$modules"
		echo "$lock" > "$out/node_modules.lock"
	fi
	ln -s "$modules" "$work/node_modules"

	node "$here/prepare.mjs" "$work" "$pins/translators" "$root/apps/desktop/assets/icon/png"
	local version
	version="$(sed -n 's/^version = "\([0-9.]*\).*/\1/p' "$root/apps/desktop/Cargo.toml" | head -1)"
	(cd "$work" && ./build.sh -v "$version") || { tail -20 "$work/build.log" >&2 || true; exit 1; }
	node "$here/finish.mjs" "$work" "$here/strings" "$work/build/manifestv3" "$work/build/firefox" "$work/build/safari"
	mv "$work/build/manifestv3" "$out/chrome"
	mv "$work/build/firefox" "$out/firefox"
	mv "$work/build/safari" "$out/safari"
	rm -rf "$work"
	echo "$out/chrome"
	echo "$out/firefox"
	echo "$out/safari"
}

case "${1:-}" in
	"") fresh_source; build ;;
	again) [ -d "$source" ] || fresh_source; build ;;
	save) save ;;
	*) fail "build.sh [again|save]" ;;
esac
