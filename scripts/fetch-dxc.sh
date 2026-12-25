#!/bin/sh
# DXC (dxcompiler.dll) for the Windows app to carry, from Microsoft's release of it on GitHub:
# prints where it is, under target/dxc.
#   scripts/fetch-dxc.sh <x64|arm64>
# Not the Windows SDK's copy, whose terms forbid shipping it under a licence like the app's. The
# release notes of this one (docs/ReleaseNotes.md there, "Licenses") put every file but
# d3d12shader.h under LLVM's licence; its texts are apps/desktop/assets/dxcompiler-LICENSE.txt.
set -eu
arch=${1:?usage: scripts/fetch-dxc.sh <x64|arm64>}
version=v1.10.2611
zip=dxc_2026_11_26.zip
sha256=c3a3a2ae487b80907671eb2b141749a875fe316f50de228d1bf20eb96374f113

dir=$(cd "$(dirname "$0")/.." && pwd)/target/dxc/$version
dll=$dir/$arch/dxcompiler.dll
mkdir -p "$dir/$arch"
if ! echo "$sha256  $dir/$zip" | sha256sum -c - >/dev/null 2>&1; then
  curl --fail --silent --show-error --location --retry 3 -o "$dir/$zip" \
    "https://github.com/microsoft/DirectXShaderCompiler/releases/download/$version/$zip"
  echo "$sha256  $dir/$zip" | sha256sum -c - >&2
fi
# The names in it are written with backslashes, which unzip complains of. Python is often "python"
# in Git Bash, and PowerShell is always there.
powershell.exe -NoProfile -Command "
  \$ErrorActionPreference = 'Stop'
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  \$zip = [IO.Compression.ZipFile]::OpenRead('$(cygpath -w "$dir/$zip")')
  \$dll = \$zip.Entries | Where-Object { \$_.FullName.Replace('\\', '/') -eq 'bin/$arch/dxcompiler.dll' }
  [IO.Compression.ZipFileExtensions]::ExtractToFile(\$dll, '$(cygpath -w "$dll")', \$true)
  \$zip.Dispose()" >&2
echo "$dll"
