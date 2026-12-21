#!/bin/sh
# Real-window captures of the interface in other languages:
# the main window with its toolbar's ⋯ menu, Settings, the Stamp dialog and the page's context menu.
#   scripts/i18n-shots-macos.sh OUT_DIR [LANG...]      (default: de ja ar hi)
# Each scene is its own launch of APP (default target/release/<lower>-desktop) in the language
# (READER_LANGUAGE), driven by a window script; it captures only that process's windows
# (screencapture -l, menus included), keeps state in a throwaway RUNE_DIRS_ROOT and quits it.
set -eu
cd "$(dirname "$0")/.."
OUT=$1
shift
LANGS=${*:-de ja ar hi}
bin=${APP:-}
ROOT=$PWD
. scripts/brand.sh
APP=${bin:-target/release/$APP}
DOC=${DOC:-corpus/attention.pdf}
P=READER  # brand::ENV_PREFIX
HELPER=target/mac-winid
if [ ! -x "$HELPER" ] || [ scripts/mac-winid.swift -nt "$HELPER" ]; then
  mkdir -p target
  swiftc -O scripts/mac-winid.swift -o "$HELPER"
fi
mkdir -p "$OUT"
W=$(mktemp -d)
# Scenes: name, then the window script's events (seconds from the first frame).
cat > "$W/main.json" <<'EOF'
[{"t": 1.0, "type": "click", "key": "more"}]
EOF
cat > "$W/settings.json" <<'EOF'
[{"t": 1.0, "type": "key", "name": ",", "cmd": true}]
EOF
cat > "$W/dialog.json" <<'EOF'
[{"t": 1.0, "type": "click", "key": "more"},
 {"t": 2.0, "type": "click", "key": "more-stamp"}]
EOF
cat > "$W/menu.json" <<'EOF'
[{"t": 1.0, "type": "click", "button": "secondary", "x": 600, "y": 400}]
EOF
for lang in $LANGS; do
  for scene in main settings dialog menu; do
    env RUNE_DIRS_ROOT="$W/dirs-$lang-$scene" ${P}_LANGUAGE="$lang" "$APP" --window-script "$W/$scene.json" "$DOC" >"$W/$lang-$scene.log" 2>&1 &
    pid=$!
    sleep ${WAIT:-6}
    i=0
    for id in $("$HELPER" "$pid" | awk '{ print $1 }'); do
      f="$OUT/$lang-$scene.png"
      [ $i -gt 0 ] && f="$OUT/$lang-$scene-$i.png"
      screencapture -x -o -l"$id" "$f" && echo "$f"
      i=$((i + 1))
    done
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  done
done
rm -rf "$W"
