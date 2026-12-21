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
#      and uninstalling takes away what was installed.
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

case "$(uname -s)" in Darwin) os=darwin ;; *) os=linux ;; esac
case "$(uname -m)" in x86_64 | amd64) arch=x64 ;; *) arch=arm64 ;; esac

# The release: this platform's tarball or the macOS app (with a stand-in CLI), SHA256SUMS and its signature.
rel=$T/rel
mkdir -p "$rel" "$T/stage"
printf '#!/bin/sh\necho "%s 0.0.1"\n' "$CLI" > "$T/stage/$CLI"
chmod 755 "$T/stage/$CLI"
if [ "$os" = darwin ]; then
  mkdir -p "$T/app/$NAME.app/Contents/Helpers"
  cp "$T/stage/$CLI" "$T/app/$NAME.app/Contents/Helpers/"
  /usr/libexec/PlistBuddy -c "Add :CFBundleIdentifier string $ID" "$T/app/$NAME.app/Contents/Info.plist" >/dev/null
  /usr/bin/ditto -c -k --keepParent "$T/app/$NAME.app" "$rel/$NAME-0.0.1-macos-arm64.zip"
else
  tar -czf "$rel/$CLI-0.0.1-$os-$arch.tar.gz" -C "$T/stage" "$CLI"
fi
# The release scripts, with the throwaway key's public half in place of the real one.
tree=$T/tree
mkdir -p "$tree/apps/desktop/src" "$tree/apps/cli"
cp -R "$ROOT/.github" "$tree/"
cp "$ROOT/apps/desktop/src/brand.rs" "$tree/apps/desktop/src/"
cp "$ROOT/apps/cli/Cargo.toml" "$tree/apps/cli/"
PATH="$signing_path" openssl genpkey -algorithm ed25519 -out "$T/key.pem"
PATH="$signing_path" openssl pkey -in "$T/key.pem" -pubout -out "$tree/.github/release/signing.pub"
(cd "$rel" && if command -v sha256sum >/dev/null 2>&1; then sha256sum -- *; else shasum -a 256 -- *; fi) > "$T/sums"
mv "$T/sums" "$rel/SHA256SUMS"
PATH="$signing_path" RELEASE_SIGNING_KEY=$(cat "$T/key.pem") bash "$tree/.github/release/sign-checksums.sh" "$rel" >/dev/null
GITHUB_REPOSITORY=example/example bash "$tree/.github/release/render-install.sh" "$T/install.sh"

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

run "$T/nocheck" "$rel" READER_ALLOW_UNVERIFIED=1 && rc=0 || rc=$?
check "READER_ALLOW_UNVERIFIED=1 installs it, saying it wasn't verified" '[ $rc = 0 ] && grep -qi "not verified" "$T/out"'
n=$((n + 1))
env -i HOME="$T/home$n" PATH="$T/nocheck" READER_RELEASE_URL="file://$rel" READER_INSTALL="$T/i$n/bin" READER_APPLICATIONS="$T/i$n/Applications" XDG_DATA_HOME="$T/i$n/share" sh "$T/install.sh" --allow-unverified > "$T/out" 2>&1 && rc=0 || rc=$?
check "--allow-unverified does the same" '[ $rc = 0 ] && grep -qi "not verified" "$T/out"'

if [ "$os" = darwin ]; then
  run "$STOCK" "$rel" && rc=0 || rc=$?
  check "macOS: the command is a link into the app" '[ $rc = 0 ] && [ "$(readlink "$T/i$n/bin/$CLI")" = "$T/i$n/Applications/$NAME.app/Contents/Helpers/$CLI" ] && [ "$("$T/i$n/bin/$CLI")" = "$CLI 0.0.1" ]'
  env -i HOME="$T/home$n" PATH="$STOCK" READER_INSTALL="$T/i$n/bin" READER_APPLICATIONS="$T/i$n/Applications" sh "$T/install.sh" uninstall > "$T/out" 2>&1 && rc=0 || rc=$?
  check "macOS: uninstalling removes the app and the link" '[ $rc = 0 ] && [ ! -L "$T/i$n/bin/$CLI" ] && [ ! -e "$T/i$n/Applications/$NAME.app" ]'
  mkdir -p "$T/i$((n + 1))/bin"
  echo mine > "$T/i$((n + 1))/bin/$CLI"
  run "$STOCK" "$rel" && rc=0 || rc=$?
  check "macOS: a file of the person's own is left alone" '[ $rc = 0 ] && [ "$(cat "$T/i$n/bin/$CLI")" = mine ] && [ -d "$T/i$n/Applications/$NAME.app" ]'
fi

[ "$fails" = 0 ] && echo "install-check: all passed ($os-$arch)" || { echo "install-check: $fails failed ($os-$arch)"; exit 1; }
