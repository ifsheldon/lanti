//! The client side of our GitHub releases, in the format of Anomaly's release service, whose client
//! this is: a release carries a manifest for the app and one for the CLI
//! (`.github/release/release-manifest.sh`). Nothing here reaches that service. Shared by the desktop
//! app's updater (`apps/desktop/src/updater`) and the CLI's `update`: the protocol's client rules
//! (`protocol`), HTTPS through the system's curl (`transport`), the release key's signature over a
//! release's SHA256SUMS (`sums`), and replacing an installed CLI with a verified release (`cli`).
//! No UI and no HTTP or TLS stack of its own.

pub mod cli;
pub mod protocol;
pub mod sums;
pub mod tar;
pub mod transport;

/// The newest release's manifest of `artifact` in the GitHub repository at `repository`. GitHub
/// answers `releases/latest/download/<file>` with that file of the release marked Latest, never a
/// prerelease's, and without the API's limit on requests. `base` (HTTPS only, else ignored) stands
/// in for the repository's page, to rehearse an update against a server of one's own.
pub fn manifest_url(base: Option<&str>, repository: &str, artifact: &str) -> String {
    let base = base.filter(|o| o.starts_with("https://")).unwrap_or(repository);
    format!("{}/releases/latest/download/{artifact}.json", base.trim_end_matches('/'))
}

/// Flush `file` to durable storage: `F_FULLFSYNC` on Apple systems, falling back to `fsync` when
/// a filesystem (such as SMB/NFS) does not support `F_FULLFSYNC`.
pub(crate) fn sync_file(file: &std::fs::File) -> std::io::Result<()> {
    #[cfg(target_vendor = "apple")]
    {
        match file.sync_all() {
            Ok(()) => Ok(()),
            Err(err)
                if err.kind() == std::io::ErrorKind::Unsupported
                    || err.raw_os_error().is_some_and(|code| {
                        code == libc::ENOTSUP
                            || code == libc::EOPNOTSUPP
                            || matches!(code, libc::ENOTTY | libc::EINVAL | libc::ENODEV)
                    }) =>
            {
                use std::os::fd::AsRawFd;
                let fd = file.as_raw_fd();
                loop {
                    // SAFETY: `fd` is borrowed from `file`, which stays open during the call.
                    #[allow(unsafe_code)]
                    let r = unsafe { libc::fsync(fd) };
                    if r == 0 {
                        return Ok(());
                    }
                    let fsync_err = std::io::Error::last_os_error();
                    if fsync_err.kind() != std::io::ErrorKind::Interrupted {
                        return Err(fsync_err);
                    }
                }
            }
            Err(err) => Err(err),
        }
    }
    #[cfg(not(target_vendor = "apple"))]
    {
        file.sync_all()
    }
}
