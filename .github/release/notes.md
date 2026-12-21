## Installing

@NAME@ is at an early stage: keep a copy of your library.

- **macOS**, Apple silicon only: `@NAME@-@VERSION@-macos-arm64.dmg`. It isn’t notarized by Apple yet, so macOS stops the first launch. Open it once, then choose System Settings › Privacy & Security › Open Anyway. Or install it from a terminal, which macOS doesn’t stop: `curl -fsSL https://github.com/@REPO@/releases/latest/download/install.sh | sh`
- **Linux**, x64 and arm64: the `.deb`, `.rpm` or `.AppImage`, or the same command as on macOS, which installs a version that updates itself.
- **Windows**, x64 and arm64: `@CLI@-setup-@VERSION@-windows-x64.exe` or `-arm64.exe`. Nobody has tried it on a real Windows computer yet, and it isn’t signed, so Windows shows a warning.

The app carries the `@CLI@` command. It’s also here on its own, for servers and CI; on a Mac, get it with the install command, since macOS stops one downloaded in a browser. The licence texts of the Windows files are in `@CLI@-@VERSION@-windows-licenses.txt`; every other download carries its own.

`SHA256SUMS` lists every file’s checksum and `SHA256SUMS.sig` is our signature of it. The app and the install scripts check both.
