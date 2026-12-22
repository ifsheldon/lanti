//! The release key's signature, which every update must carry on every platform: the manifest
//! isn't signed, and until the apps have Apple's and Microsoft's signatures this is what says a
//! file is ours. What's signed is the release's `SHA256SUMS`, by the ed25519 key `install.sh`
//! checks too (`.github/release/signing.pub`). So before an update is fetched, `SHA256SUMS` must
//! carry that signature and name the file, for this version and platform, with the manifest's
//! SHA-256.

use std::fs;

use reader_release::{protocol::{Manifest, Target}, sums::{release_key, signed}};

use super::Fetch;

/// Whether the release `manifest` (at `manifest_url`) signs the update `target`, at `url`.
pub(super) fn check(fetch: &Fetch, manifest_url: &str, manifest: &Manifest, url: &str, target: &Target) -> Result<(), String> {
    let version = &manifest.release.version;
    let name = url.rsplit('/').next().unwrap_or_default();
    // The signature says a file is ours, its name which release and platform it's of: an older
    // release's file can't pass for this one.
    if !name.ends_with(&super::platform::file_end(version)) {
        return Err(format!("the update {name} isn't {version} for this computer"));
    }
    let sums = manifest.release.target("sha256sums").ok_or("the release has no SHA256SUMS")?;
    let sig = manifest.release.target("sha256sums-sig").filter(|t| t.size == 64).ok_or("the release's SHA256SUMS isn't signed")?;
    let sums = fs::read(fetch.file(manifest_url, sums)?).map_err(|e| e.to_string())?;
    let sig = fs::read(fetch.file(manifest_url, sig)?).map_err(|e| e.to_string())?;
    signed(&release_key().ok_or("the release key doesn't read")?, &sums, &sig, name, &target.sha256)
}
