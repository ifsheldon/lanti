#!/bin/sh
# Installs Lanti: the desktop app and its CLI, lanti, from its GitHub releases.
#
#   curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh
#   curl -fsSL https://github.com/ifsheldon/lanti/releases/latest/download/install.sh | sh -s -- uninstall
#
# install-cli.sh, which the website serves (scripts/site-docs.py), is this script too, with cli_only
# set (render-install.sh): it installs lanti alone, without the app, in READER_INSTALL. On
# Linux that is the static build, which runs on any distribution.
#
# READER_VERSION       a version to install instead of the newest
# READER_INSTALL       directory for lanti (and on Linux the app): default ~/.local/bin
# READER_APPLICATIONS  macOS: where Lanti.app goes; default /Applications, or ~/Applications
#                      when that isn't writable
# READER_LIBC          Linux only: gnu or musl, instead of detecting it
# READER_RELEASE_URL   a URL (https://, http:// or file://) of a directory holding a release's
#                      files and SHA256SUMS, instead of GitHub: a mirror or a local build
#
# Every download must match the release's SHA256SUMS, and SHA256SUMS must carry the ed25519 signature
# of the release key this script holds, checked with OpenSSL 3 (SHA256SUMS.sig) or, where
# there's none (stock macOS has LibreSSL, RHEL 8 OpenSSL 1.1), with ssh-keygen -Y verify from
# OpenSSH 8.1 or later (SHA256SUMS.sshsig). With neither, nothing is installed unless
# READER_ALLOW_UNVERIFIED=1 or --allow-unverified (sh -s -- --allow-unverified) says to go on
# with the checksums alone.
# Linux with glibc 2.34 or newer: lanti and the app beside it, a desktop entry and icons in
# ~/.local/share, which the app's own updates renew (updater/launcher.rs); on musl (Alpine) or an
# older glibc, the static lanti without the app.
# macOS (Apple silicon): Lanti.app in Applications, and in READER_INSTALL a link to the lanti it
# carries, as the app itself makes it (apps/desktop/src/library/settings/cli_and_skill.rs).
# Windows: install.ps1, from the same place.
set -eu

# In braces, so that sh reads the whole script before it runs any of it: a download cut short does
# nothing, and curl isn't left writing to a sh that is gone ("Failed writing body") where this ends early.
{

name="Lanti"
id="reifying.lanti"
cli="lanti"
repo="ifsheldon/lanti"
signing_key="MCowBQYDK2VwAyEAhhbvjCGyEaJC/HDZ66860wz1iDO63ZzVea0msilrIlw="
ssh_key="AAAAC3NzaC1lZDI1NTE5AAAAIIYW74whshGiQvxw2euvOtMM9Ygzut2c1XmtJrIpayJc"
cli_only="1"
app="$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]')-desktop"

fail() {
  echo "$cli: $*" >&2
  exit 1
}

case "$(uname -s)" in
  Linux) os="linux" ;;
  Darwin) os="macos" ;;
  *) fail "unsupported operating system $(uname -s); on Windows, run install.ps1 from https://github.com/$repo/releases/latest" ;;
esac

case "$(uname -m)" in
  x86_64 | amd64) arch="x64" ;;
  arm64 | aarch64) arch="arm64" ;;
  *) fail "unsupported architecture $(uname -m)" ;;
esac
# A shell under Rosetta says x86_64 on Apple silicon.
if [ "$os" = macos ] && [ "$arch" = x64 ]; then
  [ "$(sysctl -n sysctl.proc_translated 2>/dev/null)" = 1 ] || fail "$name for macOS needs a Mac with Apple silicon"
  arch="arm64"
fi

# glibc_at_least_2_34: whether this system's glibc can run the build with the app
# (`ldd --version` prints "ldd (GNU libc) 2.36" or similar; musl's prints no such line). Whether musl
# is there says nothing: Debian's musl-tools puts its loader beside a glibc.
glibc_at_least_2_34() {
  version="$(ldd --version 2>/dev/null | head -n 1 | sed -n 's/.* \([0-9][0-9]*\)\.\([0-9][0-9]*\)$/\1 \2/p')"
  [ -n "$version" ] || return 1
  # shellcheck disable=SC2086 # two numbers, split on purpose
  set -- $version
  [ "$1" -gt 2 ] || { [ "$1" -eq 2 ] && [ "$2" -ge 34 ]; }
}

libc=""
if [ "$os" = linux ]; then
  case "${READER_LIBC:-}" in
    gnu) ;;
    musl) libc="-musl" ;;
    "") glibc_at_least_2_34 || libc="-musl" ;;
    *) fail "READER_LIBC must be gnu or musl, not $READER_LIBC" ;;
  esac
  [ -z "$cli_only" ] || libc="-musl"
fi

# absolute <path>: a relative one, from this folder: the launcher entry, the receipt and the link
# to the CLI are read from other folders.
absolute() {
  case "$1" in
    /*) printf '%s\n' "$1" ;;
    *) printf '%s\n' "$(pwd)/${1#./}" ;;
  esac
}

dir="$(absolute "${READER_INSTALL:-$HOME/.local/bin}")"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
desktop="$data/applications/$id.desktop"
if [ -n "${READER_APPLICATIONS:-}" ]; then
  applications="$(absolute "$READER_APPLICATIONS")"
elif [ -w /Applications ]; then
  applications="/Applications"
else
  applications="$HOME/Applications"
fi
bundle="$applications/$name.app"
# The desktop entry this script writes says so; it never removes one it didn't write, and the
# app's updater never renews one without this line (updater/launcher.rs).
marker="X-Reader-Installer=install.sh"
# Linux: the receipt the app's updater reads (updater/linux.rs): the app here came from the GitHub
# releases, so it may replace itself in this folder.
receipt="$data/$id/install.json"
# Linux: the licence texts, where the app's About finds them (scripts/brand.sh and updater/launcher.rs
# have the same list).
texts="LICENSE LICENSE-MIT LICENSE-APACHE NOTICE THIRD-PARTY-NOTICES.txt"
shared="$(dirname "$dir")/share/$id"

# bundle_id <app>: the bundle identifier of a macOS app.
bundle_id() {
  /usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$1/Contents/Info.plist" 2>/dev/null || true
}

refresh_launcher() {
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$data/applications" >/dev/null 2>&1 || true
  fi
  if command -v update-mime-database >/dev/null 2>&1 && [ -d "$data/mime/packages" ]; then
    update-mime-database "$data/mime" >/dev/null 2>&1 || true
  fi
  # Touched, not cached: a cache in the user's theme would hide icons other apps add later (Hex's).
  if [ -d "$data/icons/hicolor" ]; then
    touch "$data/icons/hicolor" 2>/dev/null || true
  fi
}

# our_link <link>: whether it is a link to the CLI in some copy of this app.
our_link() {
  case "$(readlink "$1" 2>/dev/null || true)" in
    */"$name.app/Contents/Helpers/$cli") return 0 ;;
    *) return 1 ;;
  esac
}

# ours <file>: whether it is this app's CLI or, on Linux, the app itself, as this script puts them
# there: a program, not a link to one, that holds the app's id. It isn't asked for its version: that
# would run whatever has the name. The app's updater tells the same way (updater/linux.rs, `is_ours`).
ours() {
  [ "$os" = linux ] && magic=7f454c46 || magic=cffaedfe
  [ -f "$1" ] && [ ! -L "$1" ] && [ "$(od -An -tx1 -N4 "$1" | tr -d ' \n')" = "$magic" ] &&
    LC_ALL=C tr '\0' '\n' < "$1" 2>/dev/null | LC_ALL=C grep -Fq "$id"
}

# stop_staying: Linux: the app no longer starts at login, and the process of it that stays in the
# background goes, once its mark has (apps/desktop/src/library/backend/resident.rs).
stop_staying() {
  autostart="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$id.desktop"
  if [ -f "$autostart" ] && grep '^Exec=' "$autostart" | grep -Fq -e "$dir/$app" -e "$(cd "$dir" && pwd -P)/$app"; then
    rm -f "$autostart"
    echo "Removed $autostart"
  fi
  rm -f "${XDG_STATE_HOME:-$HOME/.local/state}/$id/staying"
}

uninstall_cli() {
  if [ ! -e "$dir/$cli" ] && [ ! -L "$dir/$cli" ]; then
    echo "$dir/$cli isn't there."
  elif ours "$dir/$app" || our_link "$dir/$cli"; then
    echo "Left $dir/$cli alone: it belongs to the app." >&2
  elif ours "$dir/$cli"; then
    rm -f "${dir:?}/${cli:?}"
    for text in $texts; do rm -f "${shared:?}/${text:?}"; done
    rmdir "$shared" 2>/dev/null || true
    echo "Removed $dir/$cli"
  else
    echo "Left $dir/$cli alone: it isn't $name's." >&2
  fi
}

uninstall() {
  # Linux: installed in another folder, by what the launcher entry opens. Without the entry and the
  # receipt the programs there would stay, and never be updated again.
  if [ "$os" = linux ] && [ ! -e "$dir/$app" ] && [ -f "$desktop" ] && grep -Fxq "$marker" "$desktop"; then
    there="$(sed -n -e 's/^Exec="\([^"]*\)".*/\1/p' -e 's/^Exec=\([^" ]*\).*/\1/p' "$desktop" | head -n 1)"
    ! ours "$there" || fail "$name is in $(dirname "$there"), not in $dir, and nothing is removed. Run this again with READER_INSTALL set to that folder"
  fi
  if [ ! -e "$dir/$cli" ] && [ ! -L "$dir/$cli" ] && [ ! -e "$dir/$app" ] && [ ! -e "$bundle" ] && [ ! -e "$desktop" ]; then
    echo "$name isn't in $dir. If it was installed in another folder, name that in READER_INSTALL (on macOS, READER_APPLICATIONS)."
  fi
  if [ "$os" = macos ] && our_link "$dir/$cli"; then
    rm -f "${dir:?}/${cli:?}"
    echo "Removed $dir/$cli"
  fi
  if [ "$os" = linux ] && ours "$dir/$app"; then
    stop_staying
  fi
  for file in "$dir/$cli" "$dir/$app"; do
    if [ "$os" != linux ] || { [ ! -e "$file" ] && [ ! -L "$file" ]; }; then
      continue
    elif ours "$file"; then
      rm -f "$file"
      echo "Removed $file"
    else
      echo "Left $file alone: it isn't $name's." >&2
    fi
  done
  if [ "$os" = linux ] && [ -f "$desktop" ] && grep -Fxq "$marker" "$desktop"; then
    rm -f "$desktop" "${desktop%.desktop}.link.desktop" "$data/mime/packages/$id.xml" "$data"/icons/hicolor/*/apps/"$id".png "$data/icons/hicolor/scalable/apps/$id.svg"
    refresh_launcher
    echo "Removed $desktop"
  fi
  if [ "$os" = linux ]; then
    rm -f "${receipt:?}"
    for text in $texts; do rm -f "${shared:?}/${text:?}"; done
    rmdir "$shared" 2>/dev/null || true
  fi
  if [ "$os" = macos ] && [ -d "$bundle" ] && [ "$(bundle_id "$bundle")" = "$id" ]; then
    rm -rf "$bundle"
    echo "Removed $bundle"
  fi
  echo "Settings and the saved session stay where $name keeps them."
}

action=install
# The same words as install.ps1: READER_ALLOW_UNVERIFIED=0 is a no.
case "${READER_ALLOW_UNVERIFIED:-}" in
  1 | true | yes) allow_unverified=1 ;;
  *) allow_unverified="" ;;
esac
for arg in "$@"; do
  case "$arg" in
    install | uninstall) action="$arg" ;;
    --allow-unverified) allow_unverified=1 ;;
    *) fail "usage: install.sh [install|uninstall] [--allow-unverified]" ;;
  esac
done
if [ "$action" = uninstall ]; then
  if [ -n "$cli_only" ]; then uninstall_cli; else uninstall; fi
  exit 0
fi

command -v curl >/dev/null 2>&1 || fail "curl is required to download the release"
if command -v sha256sum >/dev/null 2>&1; then
  sha256() { sha256sum "$1" | cut -d ' ' -f 1; }
elif command -v shasum >/dev/null 2>&1; then
  sha256() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
else
  fail "sha256sum or shasum is required to verify the download"
fi

# The command the app brought is the app's to update.
if [ -n "$cli_only" ] && { ours "$dir/$app" || { our_link "$dir/$cli" && [ -e "$dir/$cli" ]; }; }; then
  echo "$dir/$cli is there already: $name, the app, brought it and updates it."
  exit 0
fi

# Someone else's program of the same name is never replaced, and the app's updater would replace a
# CLI beside it: so nothing is installed there.
if [ "$os" = linux ] || [ -n "$cli_only" ]; then
  for file in "$dir/$cli" "$dir/$app"; do
    if { [ -e "$file" ] || [ -L "$file" ]; } && ! ours "$file" && ! our_link "$file"; then
      fail "$file isn't $name's, so it is left alone and nothing is installed. Move it away, or set READER_INSTALL to another folder"
    fi
  done
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# Every file comes from $base/<name>. "direct" is an install the app's updater may replace later:
# from the GitHub releases, not from a mirror or a local build.
releases="https://github.com/$repo/releases"
direct=1
if [ -n "${READER_RELEASE_URL:-}" ]; then
  base="${READER_RELEASE_URL%/}"
  direct=""
elif [ -n "${READER_VERSION:-}" ]; then
  base="$releases/download/v${READER_VERSION#v}"
else
  base="$releases/latest/download"
fi

fetch() {
  curl -fsSL -o "$tmp/$1" "$base/$1"
}

fetch SHA256SUMS || fail "no SHA256SUMS at $base"
# Stock macOS has LibreSSL, which has no ed25519, and older distributions OpenSSL 1.1.
# The signature: OpenSSL 3, else ssh-keygen; a check that runs and fails always stops the install.
verified=""
unverified=""
if command -v openssl >/dev/null 2>&1 && openssl pkeyutl -help 2>&1 | grep -q -- '-rawin'; then
  fetch SHA256SUMS.sig || fail "the release at $base is not signed (no SHA256SUMS.sig)"
  printf -- '-----BEGIN PUBLIC KEY-----\n%s\n-----END PUBLIC KEY-----\n' "$signing_key" > "$tmp/release.pub"
  openssl pkeyutl -verify -pubin -inkey "$tmp/release.pub" -rawin -in "$tmp/SHA256SUMS" -sigfile "$tmp/SHA256SUMS.sig" >/dev/null 2>&1 ||
    fail "SHA256SUMS does not carry the release key's signature; refusing to install"
  verified="OpenSSL"
# OpenSSH before 8.1 has no -Y, and says so; any other failure is the signature's.
elif command -v ssh-keygen >/dev/null 2>&1 && ! ssh-keygen -Y verify </dev/null 2>&1 | grep -qi -e 'illegal option' -e 'unknown option' -e 'unsupported operation'; then
  fetch SHA256SUMS.sshsig || fail "the release at $base has no signature ssh-keygen reads (no SHA256SUMS.sshsig)"
  printf 'release namespaces="%s" ssh-ed25519 %s\n' "$id" "$ssh_key" > "$tmp/signers"
  ssh-keygen -Y verify -f "$tmp/signers" -I release -n "$id" -s "$tmp/SHA256SUMS.sshsig" < "$tmp/SHA256SUMS" >/dev/null 2>&1 ||
    fail "SHA256SUMS does not carry the release key's signature; refusing to install"
  verified="ssh-keygen"
else
  unverified="$( (openssl version || echo "no openssl") 2>/dev/null | head -n 1), and no ssh-keygen with -Y verify"
  [ -n "$allow_unverified" ] ||
    fail "can't check the release's signature: that needs OpenSSL 3 or ssh-keygen from OpenSSH 8.1 or later, and this system has $unverified. Install one, or run again with READER_ALLOW_UNVERIFIED=1 (or sh -s -- --allow-unverified) to install on the checksums alone"
  echo "$cli: warning: the release's signature was NOT verified ($unverified); the downloads are checked against SHA256SUMS only, as you asked." >&2
fi
[ -z "$verified" ] || echo "Verified the release's signature ($verified)."

# release_file <pattern>: the release file named like <pattern> (an awk regex), from SHA256SUMS.
release_file() {
  awk -v re="$1" '$2 ~ re { print $2; exit }' "$tmp/SHA256SUMS"
}

# get <file>: downloads one release file into $tmp and checks it against SHA256SUMS.
get() {
  expected="$(awk -v f="$1" '$2 == f { print $1 }' "$tmp/SHA256SUMS")"
  [ -n "$expected" ] || fail "SHA256SUMS lists no $1"
  fetch "$1" || fail "could not download $base/$1"
  actual="$(sha256 "$tmp/$1")"
  [ "$expected" = "$actual" ] || fail "checksum mismatch for $1 (expected $expected, got $actual)"
}

platform="$os-$arch$libc"
if [ "$os" = macos ] && [ -z "$cli_only" ]; then
  file="$(release_file "^$name-.+-macos-$arch[.]zip\$")"
  version="${file#"$name-"}"
  version="${version%"-macos-$arch.zip"}"
else
  # glibc Linux's holds the app too; the others hold the command alone, and are named for it.
  [ "$platform" = "linux-$arch" ] && package="$cli" || package="$cli-cli"
  file="$(release_file "^$package-.+-$platform[.]tar[.]gz\$")"
  version="${file#"$package-"}"
  version="${version%"-$platform.tar.gz"}"
fi
[ -n "$file" ] || fail "the release at $base has no $platform build"
# This release's own address from here on: a newer one may come out meanwhile.
[ "$base" != "$releases/latest/download" ] || base="$releases/download/v$version"
[ -n "$cli_only" ] && what="$cli" || what="$name"
echo "Downloading $what $version for $platform..."
get "$file"

if [ "$os" = macos ] && [ -z "$cli_only" ]; then
  /usr/bin/ditto -x -k "$tmp/$file" "$tmp/app"
  [ "$(bundle_id "$tmp/app/$name.app")" = "$id" ] || fail "$file does not hold $name.app ($id)"
  if [ -e "$bundle" ] && [ "$(bundle_id "$bundle")" != "$id" ]; then
    fail "refusing to replace $bundle: it is another app"
  fi
  mkdir -p "$applications"
  new="$applications/.$name.app.installing"
  old="$applications/.$name.app.old"
  rm -rf "${new:?}"
  /usr/bin/ditto "$tmp/app/$name.app" "$new"
  # The app there is moved aside, and deleted once the new one is in its place.
  if [ -e "$bundle" ]; then
    rm -rf "${old:?}"
    mv "$bundle" "$old"
  fi
  mv "$new" "$bundle" || {
    [ ! -e "$old" ] || mv "$old" "$bundle"
    fail "could not put $name.app in $applications"
  }
  rm -rf "${old:?}"
  echo "Installed $name $version in $applications: open it from there, or with 'open -a $name file.pdf'"
  if { [ -e "$dir/$cli" ] || [ -L "$dir/$cli" ]; } && ! our_link "$dir/$cli" && ! ours "$dir/$cli"; then
    echo "Left $dir/$cli alone: it isn't $name's. The command is $bundle/Contents/Helpers/$cli" >&2
  else
    mkdir -p "$dir"
    ln -sfn "$bundle/Contents/Helpers/$cli" "$dir/$cli"
    echo "Linked $dir/$cli, which is updated with the app"
  fi
else
  mkdir "$tmp/unpacked"
  # As root, tar would give the files the owner the archive names: another account here, who
  # could then change a program root runs. -o keeps them this user's, and so does the copy.
  tar -xzof "$tmp/$file" -C "$tmp/unpacked"
  mkdir -p "$dir"
  for file in "$cli" "$app"; do
    if [ -f "$tmp/unpacked/$file" ]; then
      # Renamed into place whole: a copy cut short is never what's installed.
      rm -f "$dir/.$file.partial"
      cp "$tmp/unpacked/$file" "$dir/.$file.partial"
      chmod 755 "$dir/.$file.partial"
      mv -f "$dir/.$file.partial" "$dir/$file"
    fi
  done
  # The app's; the command alone comes without them.
  for text in $texts; do
    [ -f "$tmp/unpacked/$text" ] || continue
    mkdir -p "$shared"
    cp "$tmp/unpacked/$text" "$shared/$text"
  done
  installed="$("$dir/$cli" --version)" || fail "$dir/$cli is there now, but doesn't run on this system"
  echo "Installed $installed to $dir/$cli"
fi

# The app's launcher entry and icons, pointing at the app just installed.
if [ -f "$dir/$app" ] && [ -f "$tmp/unpacked/$id.desktop" ]; then
  if [ -f "$desktop" ] && ! grep -Fxq "$marker" "$desktop"; then
    echo "Left $desktop alone: this script didn't write it." >&2
  else
    mkdir -p "$(dirname "$desktop")" "$data/icons"
    (cd "$tmp/unpacked" && find icons -type f) | while IFS= read -r file; do
      mkdir -p "$data/$(dirname "$file")"
      cp "$tmp/unpacked/$file" "$data/$file"
      chmod 644 "$data/$file"
    done
    exec_path="$(printf '%s' "$dir/$app" | sed 's/[\\&|]/\\&/g')"
    # Quoted only where the entry's format asks for it: with no desktop environment it knows,
    # xdg-open takes the quotes for part of the program's name, and opens nothing.
    # The app's updater reads the path back, in both forms (updater/launcher.rs, `program`).
    case "$dir/$app" in
      *[[:space:]\"\'\\\<\>~\|\&\;\$\*\?\#\(\)\`]*) exec_path="\"$exec_path\"" ;;
    esac
    { sed "s|^Exec=[^ ]*|Exec=$exec_path|" "$tmp/unpacked/$id.desktop"; echo "$marker"; } > "$tmp/$id.desktop"
    chmod 644 "$tmp/$id.desktop"
    mv -f "$tmp/$id.desktop" "$desktop"
    # The entry for the app's own links, which its browser extension opens it with.
    if [ -f "$tmp/unpacked/$id.link.desktop" ]; then
      sed "s|^Exec=[^ ]*|Exec=$exec_path|" "$tmp/unpacked/$id.link.desktop" > "$tmp/$id.link.desktop"
      chmod 644 "$tmp/$id.link.desktop"
      mv -f "$tmp/$id.link.desktop" "${desktop%.desktop}.link.desktop"
    fi
    # The reference files' types, where the system's own list lacks them.
    if [ -f "$tmp/unpacked/$id.mime.xml" ]; then
      mkdir -p "$data/mime/packages"
      cp "$tmp/unpacked/$id.mime.xml" "$data/mime/packages/$id.xml"
      chmod 644 "$data/mime/packages/$id.xml"
    fi
    refresh_launcher
  fi
fi

# Only an install from GitHub updates itself; one from elsewhere (READER_RELEASE_URL) drops an
# earlier receipt.
if [ "$os" = linux ] && [ -z "$libc" ] && [ -f "$dir/$app" ]; then
  if [ -n "$direct" ]; then
    mkdir -p "$(dirname "$receipt")"
    root="$(cd "$dir" && pwd -P | sed 's/[\\"]/\\&/g')"
    printf '{"app":"%s","artifact":"desktop","channel":"stable","method":"direct","root":"%s"}\n' "$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]')" "$root" > "$receipt.next"
    mv -f "$receipt.next" "$receipt"
  else
    rm -f "${receipt:?}"
  fi
fi

if [ -n "$unverified" ]; then
  echo "Signature NOT verified ($unverified)."
fi
if [ -n "$cli_only" ]; then
  echo "To update it later, run $cli update"
elif [ "$os" = linux ]; then
  if [ -f "$tmp/unpacked/$app" ]; then
    echo "Installed the app to $dir/$app: open $name from your launcher, or run $app file.pdf"
  else
    echo "This is the static build for servers and containers, without the desktop app."
  fi
fi
case ":$PATH:" in
  *":$dir:"*) ;;
  *) echo "Add $dir to your PATH to run $cli, for example:"
     echo "  export PATH=\"$dir:\$PATH\"" ;;
esac

}
