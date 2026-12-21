#!/usr/bin/env bash
# The app's sounds, made by scripts/sounds.py from the felt-marimba take in
# apps/desktop/assets/sounds/source (README.md there says where it came from), 16-bit
# mono at 24 kHz (include_bytes!):
#   apps/desktop/assets/sounds/agent-take.wav, agent-release.wav
# Needs ffmpeg and uv (for the script's numpy, scipy and pyloudnorm). Writes the files in place.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
desk=$root/apps/desktop/assets/sounds
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
uv run -q --no-project --with numpy --with scipy --with pyloudnorm python -I "$root/scripts/sounds.py" "$desk/source/felt-marimba.mp3" "$tmp"
ff() { ffmpeg -nostdin -v error -y "$@"; }
for name in agent-take agent-release; do
  ff -i "$tmp/$name.wav" -ar 24000 -c:a pcm_s16le -map_metadata -1 -fflags +bitexact -flags:a +bitexact "$desk/$name.wav"
done
ls -l "$desk"/*.wav
