# For sign-macos.sh, and scripts/verify-macos-release.sh after it; both have `die`.

# check_entitlements <code> [codesign's options]: it may load a signing token's PKCS#11 module, which
# library validation, part of the hardened runtime, would keep out.
check_entitlements() {
  local target=$1 xml allowed
  shift
  xml=$(mktemp)
  codesign -d --entitlements - --xml "$@" "$target" 2>/dev/null > "$xml" || {
    rm -f "$xml"
    die "Could not read entitlements from $target${*:+ ($*)}."
  }
  allowed=$(/usr/libexec/PlistBuddy -c 'Print :com.apple.security.cs.disable-library-validation' "$xml" 2>/dev/null || true)
  rm -f "$xml"
  [ "$allowed" = true ] || die "$target${*:+ ($*)} is missing com.apple.security.cs.disable-library-validation."
}
