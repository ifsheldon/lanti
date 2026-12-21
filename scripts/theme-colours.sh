#!/bin/sh
# The theme colours (THEME below) as the desktop's table, apps/desktop/src/theme_color/colors.rs.
# Run it after changing THEME. Indigo, the default, is written by hand in theme_color.rs.
#   scripts/theme-colours.sh
set -eu
cd "$(dirname "$0")/.."

# The theme colours (Settings ▸ Theme colour): the brand's Verdigris, then msg-bot's palette (its
# packages/web/src/ui/logic/theme.ts): each one's id (the setting's value), then its OKLCH hue and
# chroma, and optionally its accents in light and dark as RRGGBB in place of the lightnesses below. Its primary is that colour at
# msg-bot's --primary lightness, .55 in light and .48 in dark, with white on it (its --primary-ink):
# 4.66:1 or more in light, 6.21:1 or more in dark. Its accent, what marks meaning (the selection,
# focus, the current page, the active tool, progress), is msg-bot's --accent: lightness .50 in light
# and .80 in dark, 5.5:1 or more against the page and surfaces in both.
# Verdigris is the brand's (its palette): #3FCFA4, "accent on dark", and its light step
# #0A7659, "accent on light", are its accents as they stand (4.83:1 or more on the light surfaces,
# 5.78:1 or more on the dark). #3FCFA4 itself is too light to carry white (1.97:1), so the primaries
# are its hue and the light step's chroma at msg-bot's lightnesses: #218467 (4.60:1) and #006F53 (6.18:1).
THEME='
verdigris 168.7 .100 0A7659 3FCFA4
harbor 250 .10
lagoon 200 .085
sage 155 .075
lavender 290 .10
rose 355 .085
clay 42 .085
slate 255 .040
heather 318 .065
'
INK=FFFFFF
# Black and white's accent (no theme colour), light then dark, what marks meaning as a theme
# colour's accent does, neutral. Light's is Rune's ink, its primary there (bg-icon-button-contrast):
# 15.5:1 on white, 12:1 or more on every light surface, sepia's paper included. Dark's is a graphite:
# what's marked on the pages (the selection's handles, fields, frames) sits on white paper in dark
# too, where Rune's near-white ink would be 1.38:1; #8C8C8C is 3.36:1 there and 3.38:1 or more on
# every dark surface (5.38:1 on the page).
MONO='242424 8C8C8C'
mono_light=${MONO% *} mono_dark=${MONO#* }

# OKLCH as sRGB, RRGGBB, as CSS's oklch() and msg-bot compute it: each channel clipped, then
# rounded half up.
oklch() {
  awk -v L="$1" -v C="$2" -v h="$3" '
    function ch(x) { x = x < 0 ? 0 : x > 1 ? 1 : x; x = x <= .0031308 ? 12.92 * x : 1.055 * x ^ (1 / 2.4) - .055; return int(255 * x + .5) }
    BEGIN {
      t = h * atan2(0, -1) / 180; a = C * cos(t); b = C * sin(t)
      l = (L + .3963377774 * a + .2158037573 * b) ^ 3; m = (L - .1055613458 * a - .0638541728 * b) ^ 3; s = (L - .0894841775 * a - 1.291485548 * b) ^ 3
      printf "%02X%02X%02X\n", ch(4.0767416621 * l - 3.3077115913 * m + .2309699292 * s), ch(-1.2684380046 * l + 2.6097574011 * m - .3413193965 * s), ch(-.0041960863 * l - .7034186147 * m + 1.707614701 * s)
    }'
}
# Each theme colour as "<id> <Id> <light RRGGBB> <dark RRGGBB> <accent light> <accent dark>".
theme=$(printf '%s\n' "$THEME" | while read -r id hue chroma accent_light accent_dark; do
  [ -n "$id" ] || continue
  echo "$id $(echo "$id" | awk '{ print toupper(substr($0, 1, 1)) substr($0, 2) }') $(oklch .55 "$chroma" "$hue") $(oklch .48 "$chroma" "$hue") ${accent_light:-$(oklch .50 "$chroma" "$hue")} ${accent_dark:-$(oklch .80 "$chroma" "$hue")}"
done)
n=$(printf '%s\n' "$theme" | grep -c .)
each() { printf '%s\n' "$theme" | while read -r id Id light dark accent_light accent_dark; do eval "echo \"$1\""; done; }

rs=apps/desktop/src/theme_color/colors.rs
mkdir -p "$(dirname "$rs")"
{
  echo "// Made by scripts/theme-colours.sh from Verdigris and msg-bot's palette: edit the script, not this."
  echo
  echo "use super::ThemeColor;"
  echo "use reader_i18n::t;"
  echo
  echo "pub const ALL: [ThemeColor; $n] = ["
  each '    ThemeColor { id: \"$id\", name: t::theme_colour_$id, light: \"#$light\", dark: \"#$dark\", ink: \"#$INK\", accent_light: \"#$accent_light\", accent_dark: \"#$accent_dark\" },'
  echo "];"
  echo
  echo "/// Black and white's accent in light and dark: Rune's ink, and a graphite that holds on white paper."
  echo "pub const MONO_ACCENT_LIGHT: &str = \"#$mono_light\";"
  echo "pub const MONO_ACCENT_DARK: &str = \"#$mono_dark\";"
} > "$rs"

[ "$(grep -c '#[0-9A-F]\{6\}", dark: "#[0-9A-F]\{6\}"' "$rs")" = "$n" ] || { echo "theme-colours.sh: $rs is missing theme colours" >&2; exit 1; }
