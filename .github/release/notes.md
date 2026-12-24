## Installing

@NAME@ is at an early stage: keep a copy of your library.

- **macOS**, Apple silicon only: `@NAME@-@VERSION@-macos-arm64.dmg`. It carries the browser extension for Safari: turn it on in Safari’s settings. Or install the app from a terminal: `curl -fsSL https://github.com/@REPO@/releases/latest/download/install.sh | sh`
- **Linux**, x64 and arm64: the `.deb`, `.rpm` or `.AppImage`, or the same command as on macOS, which installs a version that updates itself.
  On Fedora: `sudo dnf install ./@CLI@-@VERSION@-linux-x64.rpm` (or `-arm64.rpm`). The `.rpm` files are signed: `sudo rpm --import https://github.com/@REPO@/releases/latest/download/@CLI@-rpm-signing.asc` lets your system check that, and `rpm -i` needs it.
- **Windows**, x64 and arm64: `@CLI@-setup-@VERSION@-windows-x64.exe` or `-arm64.exe`. Nobody has tried it on a real Windows computer yet, and it isn’t signed, so Windows shows a warning.

The app carries the `@CLI@` command. It’s also here on its own, for servers and CI. The licence texts of the Windows files are in `@CLI@-@VERSION@-windows-licenses.txt`; every other download carries its own.

`SHA256SUMS` lists every file’s checksum and `SHA256SUMS.sig` is our signature of it. The app and the install scripts check both.
