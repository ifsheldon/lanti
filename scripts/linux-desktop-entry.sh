# shellcheck shell=sh
# Sourced after brand.sh by both the Linux packages and the release tarball.

# icons DIR: the app's hicolor icons (apps/desktop/assets/icon) under DIR, named BUNDLE_ID.
icons() {
  for size in 16 24 32 36 48 64 128 256 512; do
    install -Dm644 "$ROOT/apps/desktop/assets/icon/png/icon-$size.png" "$1/hicolor/${size}x${size}/apps/$ID.png"
  done
  install -Dm644 "$ROOT/apps/desktop/assets/icon/icon.svg" "$1/hicolor/scalable/apps/$ID.svg"
}

# word KEY LOCALE: a message of crates/i18n/locales/LOCALE.ftl (a one-line one).
word() {
  sed -n "s/^$1 = //p" "$ROOT/crates/i18n/locales/$2.ftl"
}

desktop_entry() { # Exec command
  sed -e "s|@NAME@|$NAME|g" -e "s|@ID@|$ID|g" -e "s|@EXEC@|$1|g" \
    -e "s|@GENERIC@|$(word desktop-generic-name en)|" -e "s|@COMMENT@|$(word setup-tagline en)|" "$ROOT/packaging/linux/app.desktop"
  # The name a person reads in Chinese (brand.rs's NAME_ZH_*); every other language keeps NAME.
  printf 'Name[zh_CN]=%s\nName[zh_TW]=%s\n' "$NAME_HANS" "$NAME_HANT"
  # What kind of app it is and its line, in every language the app speaks (launchers pick the
  # desktop's): the locale's tag as freedesktop writes it.
  for f in "$ROOT"/crates/i18n/locales/*.ftl; do
    tag=$(basename "$f" .ftl)
    case "$tag" in
      en) continue ;;
      zh-Hans) loc=zh_CN ;;
      zh-Hant) loc=zh_TW ;;
      *) loc=$(printf '%s' "$tag" | tr - _) ;;
    esac
    g=$(word desktop-generic-name "$tag")
    c=$(word setup-tagline "$tag")
    [ -z "$g" ] || printf 'GenericName[%s]=%s\n' "$loc" "$g"
    [ -z "$c" ] || printf 'Comment[%s]=%s\n' "$loc" "$c"
  done
}

# The app's own links ($SCHEME://open): an entry of its own that launchers don't show, so the app's
# keeps taking files as paths (%F). Links need %u, which would hand it files as file:// URIs.
link_entry() { # Exec command
  printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s %%u\nIcon=%s\nTerminal=false\nNoDisplay=true\nMimeType=x-scheme-handler/%s;\nStartupNotify=true\nStartupWMClass=%s\n' \
    "$NAME" "$1" "$ID" "$SCHEME" "$ID"
}
