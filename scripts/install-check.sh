#!/bin/sh
# Checks the install script against releases it must and mustn't install (the security audit's
# M-1), with only the system's own tools: on a stock Mac /usr/bin/openssl is LibreSSL, which
# can't check ed25519. A throwaway key signs a fake release through the release's own scripts
# (.github/release/sign-checksums.sh, render-install.sh), which needs OpenSSL 3: OPENSSL_BIN names
# its directory, else Homebrew's openssl@3, else the openssl on PATH. Then, from file:// URLs:
#   1. the system's tools, a good signature: installs, and says it verified the signature;
#   2. the system's tools, SHA256SUMS changed after it was signed: refuses;
#   3. no openssl but ssh-keygen (as on a stock Mac): verifies with ssh-keygen, refuses a changed one;
#   4. no tool that can check a signature: refuses, unless READER_ALLOW_UNVERIFIED=1 or
#      --allow-unverified;
#   5. macOS: the command is a link into the app, a file of the person's own there is left alone,
#      and uninstalling takes away what was installed;
#   6. Linux: installing again replaces what the script installed, and a file or a link of the
#      person's own of the same name is neither replaced nor removed; a relative READER_INSTALL
#      leads to absolute paths; and as root, what's installed is root's, whoever packed the release
#      (1001 is the first account after the usual one: it could change a program root runs);
#   7. install-cli.sh, the same script for the command alone: installs that and no app, refuses what
#      6 and 2 refuse, leaves the app's own command alone, does nothing when the script itself was cut
#      short, and uninstalling takes the command away.
# Nothing outside a temporary directory is touched.
#   scripts/install-check.sh
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/brand.sh"
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
STOCK=/usr/bin:/bin:/usr/sbin:/sbin
for d in "${OPENSSL_BIN:-}" /opt/homebrew/opt/openssl@3/bin /usr/local/opt/openssl@3/bin; do
  if [ -n "$d" ] && [ -x "$d/openssl" ]; then OPENSSL_BIN=$d; break; fi
done
signing_path="${OPENSSL_BIN:+$OPENSSL_BIN:}$PATH"
PATH="$signing_path" openssl pkeyutl -help 2>&1 | grep -q -- -rawin || { echo "install-check: signing needs OpenSSL 3 (set OPENSSL_BIN)" >&2; exit 2; }

case "$(uname -s)" in Darwin) os=macos ;; *) os=linux ;; esac
case "$(uname -m)" in x86_64 | amd64) arch=x64 ;; *) arch=arm64 ;; esac

# The release: this platform's tarball or the macOS app (with a stand-in CLI), SHA256SUMS and its signature.
rel=$T/rel
mkdir -p "$rel" "$T/stage"
# stand_in <file>: on Linux a program that holds the app's id, by which the script knows its own.
stand_in() {
  if [ "$os" = linux ]; then
    { cat /usr/bin/env; printf '%s' "$ID"; } > "$1"
  else
    printf '#!/bin/sh\necho "%s 0.0.1"\n' "$CLI" > "$1"
  fi
  chmod 755 "$1"
}
stand_in "$T/stage/$CLI"
if [ "$os" = macos ]; then
  mkdir -p "$T/app/$NAME.app/Contents/Helpers"
  cp "$T/stage/$CLI" "$T/app/$NAME.app/Contents/Helpers/"
  /usr/libexec/PlistBuddy -c "Add :CFBundleIdentifier string $ID" "$T/app/$NAME.app/Contents/Info.plist" >/dev/null
  /usr/bin/ditto -c -k --keepParent "$T/app/$NAME.app" "$rel/$NAME-0.0.1-macos-arm64.zip"
else
  stand_in "$T/stage/$APP"
  printf '[Desktop Entry]\nExec=%s %%F\n' "$APP" > "$T/stage/$ID.desktop"
  mkdir "$T/stage/icons"
  # Another account's on purpose, as a release's once was: what root installs is root's all the same.
  tar --owner=1001 --group=1001 -czf "$rel/$CLI-0.0.1-$os-$arch.tar.gz" -C "$T/stage" "$CLI" "$APP" "$ID.desktop" icons
fi
# The command alone. On macOS a real program: the script knows its own by what a program holds.
mkdir "$T/alone"
if [ "$os" = macos ]; then
  printf '#include <stdio.h>\nint main(void) { puts("%s 0.0.1"); return "%s"[0] == 0; }\nconst char id[] = "%s";\n' "$CLI" "$ID" "$ID" > "$T/alone.c"
  cc -o "$T/alone/$CLI" "$T/alone.c"
  tar -czf "$rel/$CLI_FILE-0.0.1-macos-arm64.tar.gz" -C "$T/alone" "$CLI"
else
  stand_in "$T/alone/$CLI"
  tar -czf "$rel/$CLI_FILE-0.0.1-linux-$arch-musl.tar.gz" -C "$T/alone" "$CLI"
fi
# The release scripts, with the throwaway key's public half in place of the real one.
tree=$T/tree
mkdir -p "$tree/apps/desktop/src" "$tree/apps/cli"
cp -R "$ROOT/.github" "$tree/"
cp "$ROOT/apps/desktop/src/brand.rs" "$tree/apps/desktop/src/"
cp "$ROOT/apps/cli/Cargo.toml" "$tree/apps/cli/"
PATH="$signing_path" openssl genpkey -algorithm ed25519 -out "$T/key.pem"
PATH="$signing_path" openssl pkey -in "$T/key.pem" -pubout -out "$tree/.github/release/signing.pub"
bash "$tree/.github/release/write-checksums.sh" "$rel" >/dev/null 2>&1
PATH="$signing_path" RELEASE_SIGNING_KEY=$(cat "$T/key.pem") bash "$tree/.github/release/sign-checksums.sh" "$rel" >/dev/null
GITHUB_REPOSITORY=example/example bash "$tree/.github/release/render-install.sh" "$T/install.sh"
GITHUB_REPOSITORY=example/example bash "$tree/.github/release/render-install.sh" "$T/install-cli.sh"

# PATHs with every system tool but the ones that check signatures, and but openssl (ssh-keygen
# then checks, as on a stock Mac).
mkdir "$T/nocheck" "$T/nossl"
for f in /usr/bin/* /bin/*; do
  b=${f##*/}
  case "$b" in openssl | ssh-keygen | minisign) ;; *) [ -e "$T/nocheck/$b" ] || ln -s "$f" "$T/nocheck/$b" ;; esac
  case "$b" in openssl) ;; *) [ -e "$T/nossl/$b" ] || ln -s "$f" "$T/nossl/$b" ;; esac
done

fails=0
n=0
# run <PATH> <release dir> [VAR=value...]: the install script into a fresh place; its output in $T/out.
run() {
  n=$((n + 1))
  p=$1 dir=$2
  shift 2
  env -i HOME="$T/home$n" PATH="$p" READER_RELEASE_URL="file://$dir" READER_INSTALL="$T/i$n/bin" READER_APPLICATIONS="$T/i$n/Applications" XDG_DATA_HOME="$T/i$n/share" "$@" sh "$T/install.sh" > "$T/out" 2>&1
}
check() { # <what> <condition>
  if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; sed 's/^/      /' "$T/out"; fails=$((fails + 1)); fi
}

run "$STOCK" "$rel" && rc=0 || rc=$?
check "the system's tools install a signed release and verify it" '[ $rc = 0 ] && grep -qi "verified the release" "$T/out" && ! grep -qi "not verified" "$T/out"'

cp -R "$rel" "$T/bad"
# What an attacker with the release files would change: SHA256SUMS, after it was signed.
echo "0000000000000000000000000000000000000000000000000000000000000000  extra" >> "$T/bad/SHA256SUMS"
run "$STOCK" "$T/bad" && rc=0 || rc=$?
check "the system's tools refuse a release whose signature doesn't verify" '[ $rc != 0 ] && [ ! -e "$T/i$n/bin/$CLI" ]'

if command -v ssh-keygen >/dev/null 2>&1; then
  run "$T/nossl" "$rel" && rc=0 || rc=$?
  check "without openssl, ssh-keygen verifies the signature" '[ $rc = 0 ] && grep -qi "verified the release.*ssh-keygen" "$T/out"'
  run "$T/nossl" "$T/bad" && rc=0 || rc=$?
  check "without openssl, ssh-keygen refuses a changed signature" '[ $rc != 0 ] && [ ! -e "$T/i$n/bin/$CLI" ]'
fi

run "$T/nocheck" "$rel" && rc=0 || rc=$?
check "without a tool that checks signatures, nothing is installed" '[ $rc != 0 ] && [ ! -e "$T/i$n/bin/$CLI" ]'

run "$T/nocheck" "$rel" READER_ALLOW_UNVERIFIED=0 && rc=0 || rc=$?
check "nor with READER_ALLOW_UNVERIFIED=0" '[ $rc != 0 ] && [ ! -e "$T/i$n/bin/$CLI" ]'

run "$T/nocheck" "$rel" READER_ALLOW_UNVERIFIED=1 && rc=0 || rc=$?
check "READER_ALLOW_UNVERIFIED=1 installs it, saying it wasn't verified" '[ $rc = 0 ] && grep -qi "not verified" "$T/out"'
n=$((n + 1))
env -i HOME="$T/home$n" PATH="$T/nocheck" READER_RELEASE_URL="file://$rel" READER_INSTALL="$T/i$n/bin" READER_APPLICATIONS="$T/i$n/Applications" XDG_DATA_HOME="$T/i$n/share" sh "$T/install.sh" --allow-unverified > "$T/out" 2>&1 && rc=0 || rc=$?
check "--allow-unverified does the same" '[ $rc = 0 ] && grep -qi "not verified" "$T/out"'

if [ "$os" = macos ]; then
  run "$STOCK" "$rel" && rc=0 || rc=$?
  check "macOS: the command is a link into the app" '[ $rc = 0 ] && [ "$(readlink "$T/i$n/bin/$CLI")" = "$T/i$n/Applications/$NAME.app/Contents/Helpers/$CLI" ] && [ "$("$T/i$n/bin/$CLI")" = "$CLI 0.0.1" ]'
  env -i HOME="$T/home$n" PATH="$STOCK" READER_INSTALL="$T/i$n/bin" READER_APPLICATIONS="$T/i$n/Applications" sh "$T/install.sh" uninstall > "$T/out" 2>&1 && rc=0 || rc=$?
  check "macOS: uninstalling removes the app and the link" '[ $rc = 0 ] && [ ! -L "$T/i$n/bin/$CLI" ] && [ ! -e "$T/i$n/Applications/$NAME.app" ]'
  mkdir -p "$T/i$((n + 1))/bin"
  echo mine > "$T/i$((n + 1))/bin/$CLI"
  run "$STOCK" "$rel" && rc=0 || rc=$?
  check "macOS: a file of the person's own is left alone" '[ $rc = 0 ] && [ "$(cat "$T/i$n/bin/$CLI")" = mine ] && [ -d "$T/i$n/Applications/$NAME.app" ]'
fi

if [ "$os" = linux ]; then
  # again [VAR=value...] [-- <argument>]: the install script once more, where `run` last put it.
  again() {
    vars=
    while [ $# -gt 0 ] && [ "$1" != -- ]; do vars="$vars $1"; shift; done
    [ $# = 0 ] || shift
    # shellcheck disable=SC2086 # plain VAR=value words
    env -i HOME="$T/home$n" PATH="$STOCK" READER_RELEASE_URL="file://$rel" READER_INSTALL="$T/i$n/bin" XDG_DATA_HOME="$T/i$n/share" $vars sh "$T/install.sh" "$@" > "$T/out" 2>&1
  }
  run "$STOCK" "$rel" && rc=0 || rc=$?
  check "Linux: what's installed is this user's, whoever packed it" '[ $rc = 0 ] && [ "$(stat -c %u "$T/i$n/bin/$CLI" "$T/i$n/bin/$APP" | sort -u)" = "$(id -u)" ]'
  echo older >> "$T/i$n/bin/$CLI"
  again && rc=0 || rc=$?
  check "Linux: installing again replaces the installed one" '[ $rc = 0 ] && cmp -s "$T/i$n/bin/$CLI" "$T/stage/$CLI"'
  mkdir -p "$T/home$n/.config/autostart" "$T/home$n/.local/state/$ID"
  echo "Exec=$T/i$n/bin/$APP --stay" > "$T/home$n/.config/autostart/$ID.desktop"
  echo 1 > "$T/home$n/.local/state/$ID/staying"
  again READER_INSTALL="$T/elsewhere" -- uninstall && rc=0 || rc=$?
  check "Linux: uninstalling from the wrong folder names the right one, and removes nothing" '[ $rc != 0 ] && grep -Fq "is in $T/i$n/bin," "$T/out" && [ -f "$T/i$n/bin/$APP" ] && [ -f "$T/i$n/share/applications/$ID.desktop" ]'
  again -- uninstall && rc=0 || rc=$?
  check "Linux: uninstalling removes the programs, the launcher entry and the start at login" '[ $rc = 0 ] && [ -z "$(find "$T/i$n" "$T/home$n" -type f ! -name mimeinfo.cache)" ]'

  for kind in file link; do
    mkdir -p "$T/i$((n + 1))/bin"
    echo "mine, not $ID's" > "$T/mine"
    if [ "$kind" = file ]; then cp "$T/mine" "$T/i$((n + 1))/bin/$CLI"; else ln -s "$T/mine" "$T/i$((n + 1))/bin/$CLI"; fi
    run "$STOCK" "$rel" && rc=0 || rc=$?
    check "Linux: a $kind of the person's own isn't replaced, and nothing is installed beside it" '[ $rc != 0 ] && cmp -s "$T/mine" "$T/i$n/bin/$CLI" && [ "$(ls -A "$T/i$n/bin")" = "$CLI" ]'
    again -- uninstall && rc=0 || rc=$?
    check "Linux: nor removed by uninstalling" '[ $rc = 0 ] && cmp -s "$T/mine" "$T/i$n/bin/$CLI"'
  done

  n=$((n + 1))
  mkdir "$T/i$n"
  (cd "$T/i$n" && again READER_INSTALL=bin) && rc=0 || rc=$?
  check "Linux: a relative folder gives the launcher an absolute path" '[ $rc = 0 ] && grep -Fxq "Exec=$T/i$n/bin/$APP %F" "$T/i$n/share/applications/$ID.desktop"'

  n=$((n + 1))
  mkdir -p "$T/i$n/a b"
  (cd "$T/i$n/a b" && again READER_INSTALL=bin) && rc=0 || rc=$?
  check "Linux: a folder with a space is quoted in the launcher" '[ $rc = 0 ] && grep -Fxq "Exec=\"$T/i$n/a b/bin/$APP\" %F" "$T/i$n/share/applications/$ID.desktop"'
  again -- uninstall && rc=0 || rc=$?
  check "Linux: which uninstalling from the wrong folder names too" '[ $rc != 0 ] && grep -Fq "is in $T/i$n/a b/bin," "$T/out" && [ -f "$T/i$n/a b/bin/$APP" ]'
fi

# alone [VAR=value...] [-- <argument>]: install-cli.sh, into the place `run` last used.
alone() {
  vars="READER_RELEASE_URL=file://$rel"
  while [ $# -gt 0 ] && [ "$1" != -- ]; do vars="$vars $1"; shift; done
  [ $# = 0 ] || shift
  # shellcheck disable=SC2086 # plain VAR=value words
  env -i HOME="$T/home$n" PATH="$STOCK" READER_INSTALL="$T/i$n/bin" XDG_DATA_HOME="$T/i$n/share" $vars sh "$T/install-cli.sh" "$@" > "$T/out" 2>&1
}
run "$STOCK" "$rel"
[ "$os" = macos ] && theirs=$(readlink "$T/i$n/bin/$CLI") || theirs=$(cksum < "$T/i$n/bin/$CLI")
alone && rc=0 || rc=$?
[ "$os" = macos ] && now=$(readlink "$T/i$n/bin/$CLI") || now=$(cksum < "$T/i$n/bin/$CLI")
check "the command alone: the app's own command is left as it is" '[ $rc = 0 ] && [ "$now" = "$theirs" ] && grep -q "brought it" "$T/out"'
n=$((n + 1))
alone READER_RELEASE_URL="file://$T/bad" && rc=0 || rc=$?
check "the command alone: refuses a release whose signature doesn't verify" '[ $rc != 0 ] && [ ! -e "$T/i$n" ]'
alone && rc=0 || rc=$?
check "the command alone: installs it and no app" '[ $rc = 0 ] && grep -qi "verified the release" "$T/out" && cmp -s "$T/alone/$CLI" "$T/i$n/bin/$CLI" && [ "$(find "$T/i$n" "$T/home$n" -type f 2>/dev/null)" = "$T/i$n/bin/$CLI" ]'
echo older >> "$T/i$n/bin/$CLI"
alone && rc=0 || rc=$?
check "the command alone: installing again replaces it" '[ $rc = 0 ] && cmp -s "$T/alone/$CLI" "$T/i$n/bin/$CLI"'
cp "$T/install-cli.sh" "$T/whole.sh"
head -c "$(($(wc -c < "$T/whole.sh") - 40))" "$T/whole.sh" > "$T/install-cli.sh"
alone -- uninstall && rc=0 || rc=$?
check "the command alone: a script cut short does nothing" '[ $rc != 0 ] && [ -e "$T/i$n/bin/$CLI" ]'
cp "$T/whole.sh" "$T/install-cli.sh"
alone -- uninstall && rc=0 || rc=$?
check "the command alone: uninstalling removes it" '[ $rc = 0 ] && [ ! -e "$T/i$n/bin/$CLI" ]'
echo mine > "$T/i$n/bin/$CLI"
alone && rc=0 || rc=$?
check "the command alone: a file of the person's own isn't replaced" '[ $rc != 0 ] && [ "$(cat "$T/i$n/bin/$CLI")" = mine ]'
alone -- uninstall && rc=0 || rc=$?
check "the command alone: nor removed by uninstalling" '[ $rc = 0 ] && [ "$(cat "$T/i$n/bin/$CLI")" = mine ]'
if [ "$os" = macos ]; then
  cp "$T/alone/$CLI" "$T/i$n/bin/$CLI"
  env -i HOME="$T/home$n" PATH="$STOCK" READER_RELEASE_URL="file://$rel" READER_INSTALL="$T/i$n/bin" READER_APPLICATIONS="$T/i$n/Applications" sh "$T/install.sh" > "$T/out" 2>&1 && rc=0 || rc=$?
  check "macOS: installing the app later turns the command alone into its link" '[ $rc = 0 ] && [ -L "$T/i$n/bin/$CLI" ]'
fi

[ "$fails" = 0 ] && echo "install-check: all passed ($os-$arch)" || { echo "install-check: $fails failed ($os-$arch)"; exit 1; }
