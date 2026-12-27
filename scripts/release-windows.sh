#!/bin/sh
# Builds the Windows release for READER_WINDOWS_ARCH (x86_64, the default, or aarch64) from Git
# Bash on Windows, as the Release workflow's build-windows jobs publish it,
# into dist/ or <out>:
#   <cli>-setup-<v>-windows-<x64|arm64>.exe    the per-user setup (apps/setup), the app and CLI inside it
#   <cli>-<v>-windows-<x64|arm64>-portable.exe the same app alone, to run anywhere (src/portable.rs)
#   <cli>-cli-<v>-windows-<x64|arm64>.exe      the CLI alone, for scripts and agents
#   <cli>-<v>-windows-licenses.txt             (x64) the licence texts, which the two single files can't carry
#   SHA256SUMS                                their checksums
# Unsigned: there is no certificate for Windows yet. READER_VERSION stamps
# a release version first (scripts/set-crate-version.sh; CI does, and never commits it).
#
# Requires Python 3.9+ and the zstd CLI on PATH (for .github/release/setup-payload.py).
#
#   scripts/release-windows.sh [<out>]
#   scripts/release-windows.sh --compile <out>       only what cargo builds, into <out>: the app, the
#                                                    CLI, the shell DLL and the setup's stub
#   scripts/release-windows.sh --package <in> <out>  the files above from those
#
# The workflow does it in these two steps. Compiling needs neither Python nor zstd, nor a processor of
# that architecture, so any Windows can do it; what is packed is then run and installed on one it is for.
set -eu
compile=1 package=1 in=
case "${1:-}" in
  --compile) package= && shift && [ $# -eq 1 ] || { echo "Usage: $0 --compile <out>" >&2; exit 2; } ;;
  --package) compile= && shift && [ $# -eq 2 ] || { echo "Usage: $0 --package <in> <out>" >&2; exit 2; }
    in=$(cd "$1" && pwd) && shift ;;
esac
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
case "$(uname -s)" in
  MINGW* | MSYS*) ;;
  *) echo "Windows releases are built from Git Bash on Windows." >&2; exit 1 ;;
esac
[ -z "${READER_VERSION:-}" ] || scripts/set-crate-version.sh "$ROOT" "$READER_VERSION"
. scripts/brand.sh
mkdir -p "${1:-dist}"
out=$(cd "${1:-dist}" && pwd)
PROFILE=${PROFILE:-dist}
v=$VERSION
arch=${READER_WINDOWS_ARCH:-x86_64}
case "$arch" in
  x86_64) label=x64 ;;
  aarch64) label=arm64 ;;
  *) echo "READER_WINDOWS_ARCH must be x86_64 or aarch64." >&2; exit 1 ;;
esac
triple="$arch-pc-windows-msvc"
cli="$out/$CLI_FILE-$v-windows-$label.exe"
setup="$out/$CLI-setup-$v-windows-$label.exe"
portable="$out/$CLI-$v-windows-$label-portable.exe"
rm -f "$cli" "$setup" "$portable" "$out/SHA256SUMS"
SHELL_DLL="$LOWER-shell.dll"
# Whether this Windows is of that architecture. Git's bash is an x64 program on ARM64 too, where `uname -m`
# says x86_64.
host=$(uname -m)
case "$(uname -s)" in *-ARM64) host=aarch64 ;; esac
native=
if [ "$host" = "$arch" ]; then
  native=1
elif [ -n "$package" ] && [ "${CI:-}" = true ]; then
  echo "What is packed is run and installed here, and this is $(uname -a), not $arch." >&2
  exit 1
fi

stage=$(mktemp -d)
payload=$(mktemp -d)
trap 'rm -rf "$stage" "$payload"' EXIT
if [ -n "$compile" ]; then
rustup target add "$triple" >&2
# The app carries DXC (src/portable.rs), which DX12 compiles its shaders with (FXC otherwise,
# slower and wrong on some GPUs): the one fetch-dxc.sh gets, or READER_DXC's, signed by Microsoft.
# The CLI draws nothing on the GPU.
dxc=${READER_DXC:-$(scripts/fetch-dxc.sh "$label")}
[ -f "$dxc" ] || { echo "No dxcompiler.dll at $dxc." >&2; exit 1; }
signer=$(powershell.exe -NoProfile -Command "\$s = Get-AuthenticodeSignature '$(cygpath -w "$dxc")'; if (\$s.Status -eq 'Valid') { \$s.SignerCertificate.Subject }" | tr -d '\r')
case "$signer" in
  *"O=Microsoft Corporation"*) ;;
  *) echo "$dxc isn't validly signed by Microsoft." >&2; exit 1 ;;
esac
# The setup builds as a payload-less stub: it serves as uninstall.exe and as the setup stub.
READER_DXC=$(cygpath -w "$dxc") cargo build --locked --profile "$PROFILE" -p "$APP" -p "$LOWER-cli" -p "$LOWER-setup" --target "$triple"
# Built separately so reader-win-shell's default engine feature does not unify into reader-setup's
# registry-only dependency (keeps uninstall.exe small and free of COM DLL exports).
cargo build --locked --profile "$PROFILE" -p reader-win-shell --target "$triple"
bin="$TARGET/$triple/$PROFILE"
cp "$bin/$LOWER-setup.exe" "$bin/$APP.exe" "$bin/$CLI.exe" "$stage/"
cp "$bin/reader_win_shell.dll" "$stage/$SHELL_DLL"
else
cp "$in/$LOWER-setup.exe" "$in/$APP.exe" "$in/$CLI.exe" "$in/$SHELL_DLL" "$stage/"
fi
for exe in "$stage/$LOWER-setup.exe" "$stage/$APP.exe" "$stage/$CLI.exe" "$stage/$SHELL_DLL"; do
  [ "$(head -c 2 "$exe")" = MZ ] || { echo "$exe is not a Windows executable." >&2; exit 1; }
done
# An executable for the other architecture cannot run here.
if [ -n "$native" ]; then
  "$stage/$CLI.exe" --version | tr -d '\r' | grep -qxF "$CLI $v" || { echo "$CLI.exe is not version $v." >&2; exit 1; }
fi

if [ -z "$package" ]; then
  cp "$stage"/* "$out/"
  sha256_sums "$out"
  ls -l "$out" >&2
  exit
fi

cp "$stage/$CLI.exe" "$cli"
# The portable app is the app itself: a portable marker beside it makes it one.
cp "$stage/$APP.exe" "$portable"
# The setup: the install folder (the app, the shell DLL, the CLI in bin, the uninstaller),
# compressed and appended to it (apps/setup/src/archive.rs).
mkdir -p "$payload/bin"
cp "$stage/$LOWER-setup.exe" "$payload/uninstall.exe"
cp "$stage/$APP.exe" "$payload/"
cp "$stage/$SHELL_DLL" "$payload/"
cp "$stage/$CLI.exe" "$payload/bin/"
if command -v python >/dev/null 2>&1 && python -I -c 'import sys; raise SystemExit(0 if sys.version_info >= (3, 9) else 1)' 2>/dev/null; then
  PYTHON=python
else
  PYTHON=python3
fi
# The notices read the crates' sources, which are here only where they were compiled.
[ -n "$compile" ] || cargo fetch --locked --target "$triple" >&2
# The licence texts in the install folder, beside the app, where About finds
# THIRD-PARTY-NOTICES.txt (the setup's own crates included).
licences "$payload" "$triple" "$APP" "$LOWER-cli" "$LOWER-setup"
# The portable app and the CLI are single files: their texts are beside them in the release. Both
# architectures link the same crates.
if [ "$label" = x64 ]; then
  for f in $LICENCES; do
    printf '===== %s =====\n\n' "$f"
    cat "$payload/$f"
    echo
  done > "$out/$CLI-$v-windows-licenses.txt"
fi
"$PYTHON" -I "$(cygpath -w "$ROOT/.github/release/setup-payload.py")" pack \
  "$(cygpath -w "$stage/$LOWER-setup.exe")" "$(cygpath -w "$payload")" "$(cygpath -w "$setup")"
# Installed and uninstalled as a user would, where it can run: a runner's profile, or when asked.
if { [ "${CI:-}" = true ] || [ "${READER_VERIFY_INSTALL:-}" = 1 ]; } && [ -n "$native" ]; then
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$ROOT/scripts/verify-windows-release.ps1")" \
    -Setup "$(cygpath -w "$setup")" -Version "$v" -Name "$NAME" -Id "$ID" -CliName "$CLI" >&2
fi

sha256_sums "$out"
ls -l "$out" >&2
