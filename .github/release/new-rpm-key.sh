#!/usr/bin/env bash
# new-rpm-key.sh <file>: makes the OpenPGP key the release's .rpm files are signed with
# (sign-rpm.sh): the public half into .github/release/rpm-signing.asc, to be committed, and the
# private half, with no password, into the new file <file>, for the release environment's secret
# RPM_SIGNING_KEY and a safe place. Run by the owner, once: people who imported the old key have to
# import a new one by hand.
#
# RSA 4096, which every rpm in use reads. It doesn't run out: a key that did would make rpm refuse
# packages that were fine the day before.
. "$(dirname "$0")/lib.sh"

private=$1
public="$(cd "$(dirname "$0")" && pwd)/rpm-signing.asc"
[ ! -e "$public" ] || die "$public is there already."
[ ! -e "$private" ] || die "$private is there already."
temporary=$(mktemp -d)
export GNUPGHOME="$temporary/gnupg"
trap 'gpgconf --kill gpg-agent 2> /dev/null || true; rm -rf "$temporary"' EXIT
mkdir -m 700 "$GNUPGHOME"
lower=$(printf '%s' "$NAME" | tr '[:upper:]' '[:lower:]')
gpg --batch --quiet --passphrase '' --quick-generate-key "$NAME release packages <$lower@reify.ing>" rsa4096 sign never
(umask 077 && gpg --batch --armor --export-secret-keys > "$private")
gpg --batch --armor --export > "$public"
echo "Made $(gpg --batch --quiet --no-auto-check-trustdb --with-colons --list-keys | awk -F: '$1 == "fpr" { print $10; exit }')."
echo "Public, to commit: $public"
echo "Private, to put away: $private"
