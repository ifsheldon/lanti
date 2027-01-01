#!/bin/sh
# Make a macOS .app from the release build, signed ad hoc. The
# name and bundle id come from apps/desktop/src/brand.rs, the one place they are spelled.
#   scripts/bundle-macos.sh               target/<profile>/<Name>.app, for this Mac
#   scripts/bundle-macos.sh --release     target/aarch64-apple-darwin/<profile>/<Name>.app, for Apple
#                                         silicon whatever this Mac is
# BIN_DIR=<dir> bundles the <lower>-desktop and the CLI built there instead of building them, and
# puts the .app there. READER_CODESIGN_IDENTITY=none leaves the linker's ad hoc signature, for a
# build without codesign (packaging/nix).
# SAFARI_EXTENSION=<dir> puts the browser extension built there (extension/build.sh makes
# target/extension/safari) into the app, in the shell Safari takes it from (apps/safari).
# The CLI is in Contents/Helpers, where the app links ~/.local/bin to it
# (apps/desktop/src/library/settings/cli_and_skill.rs), and is updated with the app. It's also a download of its own
# (scripts/package-cli.sh). Not Contents/MacOS: its name there would differ from the app's only in
# case, which a Mac's disk usually ignores.
set -eu
cd "$(dirname "$0")/.."
ROOT=$PWD
. scripts/brand.sh
APP_BIN=$APP
# The shipping profile (fat LTO, Cargo.toml); PROFILE=release for a quicker local bundle.
PROFILE=${PROFILE:-dist}
case "${1:-}" in
  "")
    if [ -n "${BIN_DIR:-}" ]; then
      OUT=$BIN_DIR
      BIN=$BIN_DIR
    else
      # One at a time, so two fat-LTO links never peak RAM together.
      cargo build --locked --profile "$PROFILE" -p "$LOWER-desktop"
      cargo build --locked --profile "$PROFILE" -p "$LOWER-cli"
      OUT="target/$PROFILE"
      BIN="$TARGET/$PROFILE"
    fi
    NOTICES_FOR=
    ;;
  --release)
    NOTICES_FOR=aarch64-apple-darwin
    cargo build --locked --profile "$PROFILE" -p "$LOWER-desktop" --target "$NOTICES_FOR"
    cargo build --locked --profile "$PROFILE" -p "$LOWER-cli" --target "$NOTICES_FOR"
    OUT="target/$NOTICES_FOR/$PROFILE"
    BIN="$TARGET/$NOTICES_FOR/$PROFILE"
    ;;
  *)
    echo "usage: $0 [--release]" >&2
    exit 2
    ;;
esac
# CFBundleVersion must be numbers: a dev build's run number, else X.Y.Z as one number (Hex's), and
# after it what puts a version's alphas, betas and candidates in order before it (100.1.2, 100.9):
# with two copies on a Mac, the system takes the higher for the newer.
case "$VERSION" in
  0.0.0-dev-[0-9]*) BUILD=${VERSION#0.0.0-dev-} ;;
  *) BUILD=$(printf '%s\n' "$VERSION" | awk -F'[-.]' '{ n = ($1 * 10000) + ($2 * 100) + $3; print n "." (NF > 3 ? index("abr", substr($4, 1, 1)) "." ($5 + 0) : 9) }') ;;
esac
APP="$OUT/$NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Helpers" "$APP/Contents/Resources"
cp "$BIN/$APP_BIN" "$APP/Contents/MacOS/$NAME"
cp "$BIN/$CLI" "$APP/Contents/Helpers/$CLI"
# The icon (apps/desktop/assets/icon): the flat .icns stays as CFBundleIconFile for macOS 13-15,
# and Xcode's actool compiles AppIcon.icon into Assets.car (CFBundleIconName = AppIcon) so
# macOS 26+ renders automatic Light, Dark, Clear and Tinted Dock/Finder icons.
cp apps/desktop/assets/icon/icon.icns "$APP/Contents/Resources/icon.icns"
cp apps/desktop/assets/icon/pdf-doc.icns "$APP/Contents/Resources/pdf-doc.icns"
ICON_TMP=""
trap '[ -n "$ICON_TMP" ] && rm -rf "$ICON_TMP"' EXIT
ICON_NAME_PLIST=""
if xcrun --find actool >/dev/null 2>&1; then
  ICON_TMP=$(mktemp -d)
  xcrun actool "$ROOT/apps/desktop/assets/icon/AppIcon.icon" \
    --compile "$ICON_TMP" \
    --app-icon AppIcon \
    --include-all-app-icons \
    --enable-on-demand-resources NO \
    --development-region en \
    --target-device mac \
    --platform macosx \
    --minimum-deployment-target 13.0 \
    --output-format human-readable-text \
    --notices --warnings --errors \
    --output-partial-info-plist "$ICON_TMP/partial.plist" >&2
  [ -s "$ICON_TMP/Assets.car" ] || { echo "bundle-macos.sh: actool did not produce Assets.car" >&2; exit 1; }
  cp "$ICON_TMP/Assets.car" "$APP/Contents/Resources/Assets.car"
  ICON_NAME_PLIST='
  <key>CFBundleIconName</key><string>AppIcon</string>'
else
  echo "bundle-macos.sh: xcrun actool not found; shipping icon.icns without macOS 26 Assets.car" >&2
fi
# PP-OCR models (optional on macOS, where Apple Vision is the default): BUNDLE_OCR_MODELS=1
# copies the detection and recognition models (31 MB) from crates/ocr/scripts/fetch-models.sh's
# directory into the bundle, for vertical CJK and as a fallback.
if [ "${BUNDLE_OCR_MODELS:-0}" = 1 ]; then
  M="${READER_OCR_MODELS:-$HOME/.cache/reader-ocr/models}"
  mkdir -p "$APP/Contents/Resources/ocr-models"
  for m in PP-OCRv6_small_det PP-OCRv6_small_rec; do cp -R "$M/$m" "$APP/Contents/Resources/ocr-models/"; done
fi
# The licence texts, where About finds THIRD-PARTY-NOTICES.txt; for the app and the CLI.
licences "$APP/Contents/Resources" ${NOTICES_FOR:+"$NOTICES_FOR" "$LOWER-desktop" "$LOWER-cli"}
# The name Finder, the Dock and the menu bar show in Chinese (brand.rs's NAME_ZH_*); every other
# language keeps NAME (LSHasLocalizedDisplayName below).
# Beside it, what macOS's question about the Documents folder says it is for.
for pair in "zh-Hans=$NAME_HANS" "zh-Hant=$NAME_HANT"; do
  mkdir -p "$APP/Contents/Resources/${pair%%=*}.lproj"
  case "$pair" in
    zh-Hans=*) why="文献库默认放在“文稿”文件夹里，你也可以换到别的地方。" ;;
    *) why="文獻庫預設放在「文件」資料夾裡，你也可以換到別的地方。" ;;
  esac
  printf 'CFBundleDisplayName = "%s";\nCFBundleName = "%s";\nNSDocumentsFolderUsageDescription = "%s";\n' "${pair#*=}" "${pair#*=}" "$why" > "$APP/Contents/Resources/${pair%%=*}.lproj/InfoPlist.strings"
done
# The languages the app speaks (crates/i18n/locales), so macOS treats it as localised: the
# per-app language in System Settings lists them, and NSLocale.preferredLanguages follows it.
# Scanner discovery browses eSCL's services through Bonjour (crates/scan/src/escl/dnssd_macos.rs):
# macOS asks once whether the app may find devices on the local network, saying why.
LOCALIZATIONS=$(for f in "$ROOT"/crates/i18n/locales/*.ftl; do printf '<string>%s</string>' "$(basename "$f" .ftl)"; done)
# What the system starts at login once the person switches it on in Settings
# (apps/desktop/src/library/backend/resident.rs, `ARG`): the app's program without a window. A launch agent, since
# a login item gets no arguments.
mkdir -p "$APP/Contents/Library/LaunchAgents"
cat > "$APP/Contents/Library/LaunchAgents/$ID.stay.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$ID.stay</string>
  <key>BundleProgram</key><string>Contents/MacOS/$NAME</string>
  <key>ProgramArguments</key><array><string>$NAME</string><string>--stay</string></array>
  <key>AssociatedBundleIdentifiers</key><string>$ID</string>
  <key>LimitLoadToSessionType</key><string>Aqua</string>
  <key>ProcessType</key><string>Interactive</string>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
EOF
# The files that are references and nothing else (`REFERENCES` in crates/default-app): this app can open
# them, and takes none from the app that does. They are claimed by extension, as Zotero does: a file
# gets whichever type the apps installed declared for it, so a claim on one type would miss it. The
# types are for a Mac where no app has declared any, by the names others use where there is one:
# imported, so another app's own declaration goes first.
# A viewer of them, though it edits .bib: as an editor it had .ris and .ciw from Zotero after its first
# run, for all that the rank says (macOS 27.3). .nbib and .enw, which no other app there claimed, come
# to it either way; only a claim that also leaves it out of Open With stops that.
REFERENCE_CLAIMS=""
REFERENCE_TYPES=""
while IFS='|' read -r ext uti mime what; do
  REFERENCE_CLAIMS="$REFERENCE_CLAIMS
    <dict>
      <key>CFBundleTypeName</key><string>$what</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>CFBundleTypeExtensions</key><array><string>$ext</string></array>
    </dict>"
  REFERENCE_TYPES="$REFERENCE_TYPES
    <dict>
      <key>UTTypeIdentifier</key><string>$uti</string>
      <key>UTTypeDescription</key><string>$what</string>
      <key>UTTypeConformsTo</key><array><string>public.plain-text</string></array>
      <key>UTTypeTagSpecification</key>
      <dict>
        <key>public.filename-extension</key><array><string>$ext</string></array>
        <key>public.mime-type</key><array><string>$mime</string></array>
      </dict>
    </dict>"
done <<EOF
bib|org.tug.tex.bibtex|text/x-bibtex|BibTeX bibliography
ris|net.sourceforge.bibdesk.ris|application/x-research-info-systems|RIS references
nbib|$ID.nbib|application/nbib|PubMed references
enw|$ID.enw|application/x-endnote-refer|EndNote references
ciw|$ID.ciw|application/x-inst-for-scientific-info|Web of Science references
EOF
cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$NAME</string>
  <key>CFBundleDisplayName</key><string>$NAME</string>
  <key>LSHasLocalizedDisplayName</key><true/>
  <key>CFBundleIdentifier</key><string>$ID</string>
  <key>CFBundleExecutable</key><string>$NAME</string>
  <key>CFBundleIconFile</key><string>icon</string>${ICON_NAME_PLIST}
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleLocalizations</key><array>$LOCALIZATIONS</array>
  <key>NSLocalNetworkUsageDescription</key><string>$NAME looks for scanners on your network, to scan pages into a PDF.</string>
  <key>NSDocumentsFolderUsageDescription</key><string>$NAME keeps your library in Documents, unless you choose another place.</string>
  <key>NSBonjourServices</key><array><string>_uscan._tcp</string><string>_uscans._tcp</string></array>
  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key><string>$ID</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>CFBundleURLSchemes</key><array><string>$SCHEME</string></array>
    </dict>
  </array>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>PDF document</string>
      <key>CFBundleTypeIconFile</key><string>pdf-doc.icns</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key><array><string>com.adobe.pdf</string></array>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>EPUB publication</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key><array><string>org.idpf.epub-container</string></array>
    </dict>$REFERENCE_CLAIMS
  </array>
  <key>UTImportedTypeDeclarations</key><array>$REFERENCE_TYPES
  </array>
</dict>
</plist>
EOF
# The browser extension for Safari: its files as they are, the program that stands for them, and
# what Safari reads about them. Safari lists it once the app has been opened. It runs in Safari's
# own sandbox; the program has to be in one too, or the system won't start it.
APPEX=""
if [ -n "${SAFARI_EXTENSION:-}" ]; then
  [ -f "$SAFARI_EXTENSION/manifest.json" ] || { echo "bundle-macos.sh: no extension in $SAFARI_EXTENSION: run extension/build.sh" >&2; exit 1; }
  if [ -z "${BIN_DIR:-}" ]; then
    # shellcheck disable=SC2086 # A target, or nothing.
    cargo build --locked --profile "$PROFILE" -p "$LOWER-safari" ${NOTICES_FOR:+--target "$NOTICES_FOR"}
  fi
  APPEX="$APP/Contents/PlugIns/Safari.appex"
  mkdir -p "$APPEX/Contents/MacOS"
  cp "$BIN/$LOWER-safari" "$APPEX/Contents/MacOS/Safari"
  cp -R "$SAFARI_EXTENSION" "$APPEX/Contents/Resources"
  cat > "$APPEX/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$NAME</string>
  <key>CFBundleDisplayName</key><string>$NAME</string>
  <key>CFBundleIdentifier</key><string>$ID.safari</string>
  <key>CFBundleExecutable</key><string>Safari</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundlePackageType</key><string>XPC!</string>
  <key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSExtension</key>
  <dict>
    <key>NSExtensionPointIdentifier</key><string>com.apple.Safari.web-extension</string>
    <key>NSExtensionPrincipalClass</key><string>ExtensionHandler</string>
  </dict>
</dict>
</plist>
EOF
fi
# Ad hoc, as Deadbolt's and Hex's build jobs sign: the Release workflow's sign-macos job signs
# with the Developer ID (.github/release/sign-macos.sh).
if [ "${READER_CODESIGN_IDENTITY:-}" != none ]; then
  codesign --force --sign - --identifier "$ID.cli" "$APP/Contents/Helpers/$CLI" >&2
  [ -z "$APPEX" ] || codesign --force --sign - --entitlements apps/safari/entitlements.plist "$APPEX" >&2
  codesign --force --sign - "$APP" >&2
  codesign --verify --deep --strict "$APP" >&2
fi
echo "$APP"
