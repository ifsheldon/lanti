#!/usr/bin/env bash
# Builds the browser extension: Zotero's connector at the commit in zotero-pins/, with our changes
# laid over it. Needs the pins (it says how to get those that are missing), node and npm, jq, rsync
# and rsvg-convert, and zip to pack.
#
#   extension/build.sh            from the pins, into target/extension/{chrome,firefox,safari}
#   extension/build.sh again      the same from target/extension/source as it is now: to work on it
#   extension/build.sh save       write what was changed in target/extension/source back to
#                                 overlay/, patches/ and removed.txt
#   extension/build.sh pack       what the stores take, from what is built, into target/extension/stores:
#                                 a zip for Chrome and Edge, one for Firefox, and the sources that
#                                 Mozilla builds it from again (SOURCE.md)
#
# LANTI_PINS names another folder of pins.
#
# A file of ours, or one of upstream's we wrote anew, is whole in overlay/; the smaller changes are
# in patches/, and what is taken out in removed.txt. overlay/replaces.txt has the checksum of each of
# upstream's files we replaced: when a newer pin changed one, or a patch no longer fits, the build
# stops and names them all, and somebody looks at what is new.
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

[ -f "$upstream/gulpfile.js" ] || fail "No pins in $pins: git submodule update --init --checkout zotero-pins/zotero-connectors zotero-pins/zotero zotero-pins/translators"
for part in translate utilities zotero-schema; do
	[ -n "$(ls -A "$upstream/src/$part" 2>/dev/null)" ] || fail "No src/$part in $upstream: git -C zotero-pins/zotero-connectors submodule update --init src/translate src/utilities src/zotero-schema"
done

# Nothing of these is looked at when changes are saved
left_out=(--exclude=.git --exclude=/node_modules --exclude=/build --exclude=/dist --exclude=/test
	--exclude=/src/zotero --exclude=/src/zotero-google-docs-integration --exclude=.DS_Store)

# Everything of ours is laid over, whatever doesn't fit, and then what doesn't is named: `save` writes
# back all that is in $source, so a source that stopped halfway would save as our changes removed.
fresh_source() {
	local fresh="$out/source.new" hash path patch trouble=""
	rm -rf "$fresh"
	mkdir -p "$fresh"
	rsync -a "${left_out[@]}" "$upstream/" "$fresh/"
	while read -r hash path; do
		[ -f "$fresh/$path" ] && [ "$(sum "$fresh/$path")" = "$hash" ] || trouble+="  $path, which overlay/ replaces, has changed"$'\n'
	done < "$here/overlay/replaces.txt"
	rsync -a --exclude=replaces.txt "$here/overlay/" "$fresh/"
	while read -r path; do
		rm -f "$fresh/$path"
		rmdir "$fresh/$(dirname "$path")" 2>/dev/null || true
	done < "$here/removed.txt"
	while read -r patch; do
		patch -s -f -d "$fresh" -p1 --no-backup-if-mismatch < "$here/patches/$patch" && continue
		trouble+="  $patch doesn't fit any more"$'\n'
		# Nothing to fit it to: patch leaves no .rej then
		if [ ! -f "$fresh/${patch%.patch}" ]; then
			mkdir -p "$fresh/$(dirname "$patch")"
			cp "$here/patches/$patch" "$fresh/${patch%.patch}.rej"
		fi
	done < <(cd "$here/patches" && find . -name '*.patch' | sort)
	rm -rf "$source"
	mv "$fresh" "$source"
	[ -z "$trouble" ] || fail "The pin has changed under our changes:
${trouble}Look at what is new there and put it right in $source, then run save.
What of a patch doesn't fit is beside its file, as .rej: delete it when it is in."
}

save() {
	[ -d "$source" ] || fail "Nothing to save: build first"
	local rejects list="$out/list" new="$out/saved" what path kept
	rejects="$(find "$source" -name '*.rej')"
	[ -z "$rejects" ] || fail "Not in the source yet; delete each when it is:
$rejects"
	rsync -rcni --delete "${left_out[@]}" "$source/" "$upstream/" > "$list"
	rm -rf "$new"
	mkdir -p "$new/overlay" "$new/patches"
	: > "$new/removed.txt"
	: > "$new/overlay/replaces.txt"
	while read -r what path; do
		case "$what" in
			\*deleting) [ "${path%/}" != "$path" ] || echo "$path" >> "$new/removed.txt" ;;
			\>f*)
				if [ -f "$upstream/$path" ]; then
					kept=$(diff "$upstream/$path" "$source/$path" | grep -c '^<' || true)
					if [ $((kept * 2)) -lt "$(wc -l < "$upstream/$path")" ]; then
						mkdir -p "$new/patches/$(dirname "$path")"
						diff -u --label "a/$path" --label "b/$path" "$upstream/$path" "$source/$path" > "$new/patches/$path.patch" || true
						continue
					fi
					echo "$(sum "$upstream/$path") $path" >> "$new/overlay/replaces.txt"
				fi
				mkdir -p "$new/overlay/$(dirname "$path")"
				cp "$source/$path" "$new/overlay/$path" ;;
		esac
	done < "$list"
	sort -o "$new/removed.txt" "$new/removed.txt"
	sort -k2 -o "$new/overlay/replaces.txt" "$new/overlay/replaces.txt"
	rm -rf "$here/overlay" "$here/patches"
	mv "$new/overlay" "$new/patches" "$new/removed.txt" "$here/"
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
	# Its own, not the app's: a store takes a package only with a new version, and a change to the
	# extension alone has none from the app
	local version
	version="$(cat "$here/version.txt")"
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

# zipped <zip> <folder>: the folder's files, in one order and with one date, so that the same files
# make the same zip. Empty folders too: upstream's build stops without the ones it means to delete.
zipped() {
	find "$2" -exec touch -h -t 202601010000 {} +
	rm -f "$1"
	(cd "$2" && find . -type f -o -type d -empty | sed 's|^\./||' | LC_ALL=C sort | TZ=UTC zip -q -X "$1" -@)
	echo "$1"
}

pack() {
	local stores="$out/stores" version name stage
	[ -f "$out/chrome/manifest.json" ] && [ -f "$out/firefox/manifest.json" ] || fail "Nothing to pack: build first"
	version="$(jq -r .version "$out/firefox/manifest.json")"
	[ "$version" = "$(jq -r .version "$out/chrome/manifest.json")" ] || fail "Chrome's and Firefox's differ in version: build again"
	name="lanti-connector-$version"
	rm -rf "$stores"
	mkdir -p "$stores"
	stage="$(mktemp -d)"
	trap 'rm -rf "${stage:?}"' RETURN
	export TZ=UTC
	cp -R "$out/chrome" "$out/firefox" "$stage/"
	find "$stage" -name .DS_Store -delete
	zipped "$stores/$name-chrome.zip" "$stage/chrome"
	zipped "$stores/$name-firefox.zip" "$stage/firefox"

	# Of Zotero itself the build takes only the interface: words and icons
	local source="$stage/source" pin
	mkdir -p "$source/apps/desktop/assets/icon/png" "$source/zotero-pins/zotero"
	cp "$here/SOURCE.md" "$source/README.md"
	cp "$root/LICENSE" "$source/"
	rsync -a --exclude=.DS_Store "$here" "$source/"
	cp "$root"/apps/desktop/assets/icon/png/icon-{16,32,64,128}.png "$source/apps/desktop/assets/icon/png/"
	for pin in zotero-connectors translators; do
		rsync -a --no-links -q --exclude=.git --exclude=.DS_Store --exclude=node_modules "$pins/$pin" "$source/zotero-pins/"
	done
	rsync -a --no-links --exclude=.DS_Store "$pins/zotero/chrome" "$pins/zotero/COPYING" "$source/zotero-pins/zotero/"
	zipped "$stores/$name-source.zip" "$source"
}

case "${1:-}" in
	"") fresh_source; build ;;
	again) [ -d "$source" ] || fresh_source; build ;;
	save) save ;;
	pack) pack ;;
	*) fail "build.sh [again|save|pack]" ;;
esac
