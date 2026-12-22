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
