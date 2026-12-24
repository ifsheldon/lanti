#!/usr/bin/env bash
# sign-rpm.sh <dist>: signs every .rpm in <dist> with the release's OpenPGP key, RPM_SIGNING_KEY
# (armoured, no password; made by new-rpm-key.sh), before their checksums are taken: rpm looks at a
# signature inside the package, not at SHA256SUMS, and `rpm -i` refuses a package without one. Each
# is then checked as rpm checks it, against rpm-signing.asc alone, the public key people import, so
# a key that isn't its pair fails the run before anything publishes. That key goes into <dist> too.
# Without either the packages stay unsigned; with only one of them it fails.
#
# Needs rpmsign and rpmkeys (Debian's and Ubuntu's package rpm) and gpg.
. "$(dirname "$0")/lib.sh"

dist=$(posix "$1")
public="$(cd "$(dirname "$0")" && pwd)/rpm-signing.asc"
if [ -z "${RPM_SIGNING_KEY:-}" ] && [ ! -f "$public" ]; then
  echo "The .rpm files are not signed: there is no RPM_SIGNING_KEY and no .github/release/rpm-signing.asc." | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
  exit 0
fi
[ -n "${RPM_SIGNING_KEY:-}" ] || die "rpm-signing.asc is committed, so the .rpm files must be signed; add RPM_SIGNING_KEY to the release environment."
[ -f "$public" ] || die "RPM_SIGNING_KEY is set but .github/release/rpm-signing.asc is missing; commit its public key."

temporary=$(mktemp -d)
export GNUPGHOME="$temporary/gnupg"
trap 'gpgconf --kill gpg-agent 2> /dev/null || true; rm -rf "$temporary"' EXIT
mkdir -m 700 "$GNUPGHOME" "$temporary/db"
printf '%s\n' "$RPM_SIGNING_KEY" | gpg --batch --quiet --import || die "RPM_SIGNING_KEY is not an OpenPGP key."
fingerprint=$(gpg --batch --with-colons --list-secret-keys | awk -F: '$1 == "fpr" { print $10; exit }')
[ -n "$fingerprint" ] || die "RPM_SIGNING_KEY holds no private key."

rpmkeys --dbpath "$temporary/db" --import "$public" || die "rpm doesn't take rpm-signing.asc."
for package in "$dist"/*.rpm; do
  [ -f "$package" ] || die "$dist has no .rpm to sign."
  # Ubuntu's rpm names gpg without its path, and then doesn't find it.
  rpmsign --define "__gpg $(command -v gpg)" --define "_gpg_name $fingerprint" --define "_gpg_path $GNUPGHOME" --define "_gpg_digest_algo sha256" --addsign "$package" > /dev/null ||
    die "Could not sign $(basename "$package")."
  # Level `all`: a package without a signature is an error, not only one with a wrong one.
  rpmkeys --dbpath "$temporary/db" --define "_pkgverify_level all" --checksig "$package" > /dev/null ||
    die "$(basename "$package") doesn't verify with rpm-signing.asc: RPM_SIGNING_KEY isn't its pair."
  echo "Signed $(basename "$package") with $fingerprint."
done
cp "$public" "$dist/$CLI-rpm-signing.asc"
