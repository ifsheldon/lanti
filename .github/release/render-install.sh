#!/usr/bin/env bash
# render-install.sh <out>: writes the install script named like <out> (install.sh or install.ps1,
# beside this; install-cli.sh and install-cli.ps1 are the same two, set to install the CLI alone)
# with the product's names, its GitHub repository (GITHUB_REPOSITORY, else the origin remote) and the release key
# (signing.pub) it checks SHA256SUMS.sig (OpenSSL) and SHA256SUMS.sshsig (ssh-keygen) with.
. "$(dirname "$0")/lib.sh"

release=$(cd "$(dirname "$0")" && pwd)
repo=${GITHUB_REPOSITORY:-$(git -C "$release_root" remote get-url origin 2> /dev/null | sed -E 's#^(git@|https://)github\.com[:/]##; s#\.git$##')}
[[ "$repo" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || die "Set GITHUB_REPOSITORY to owner/name, not '$repo'."
[ -f "$release/signing.pub" ] || die "There is no .github/release/signing.pub for the install script to check releases with."
key=$(grep -v -- '-----' "$release/signing.pub" | tr -d '\r\n ')
[[ "$key" =~ ^[A-Za-z0-9+/=]+$ ]] || die "signing.pub is not a PEM public key."
# The same key as ssh-keygen writes it (for its allowed signers): the last 32 bytes of the PEM's
# DER are the ed25519 key. openssl base64 works with LibreSSL too.
ssh=$({ printf '\0\0\0\x0bssh-ed25519\0\0\0\x20'; printf '%s' "$key" | openssl base64 -d -A | tail -c 32; } | openssl base64 -A)
[ "${#ssh}" = 68 ] || die "signing.pub is not an ed25519 key."
name=$(basename "$1")
cli_only=
case "$name" in install-cli.*) cli_only=1 name=install.${name##*.} ;; esac
sed -e "s|@NAME@|$NAME|g" -e "s|@ID@|$ID|g" -e "s|@CLI@|$CLI|g" -e "s|@REPO@|$repo|g" \
  -e "s|@SIGNING_KEY@|$key|g" -e "s|@SSH_KEY@|$ssh|g" -e "s|@CLI_ONLY@|$cli_only|g" \
  "$release/$name" > "$1.next"
chmod 755 "$1.next"
mv "$1.next" "$1"
