//! The release key's signature, which every update must carry on every platform: the manifest
//! isn't signed, and until the apps have Apple's and Microsoft's signatures this is what says a
//! file is ours. What's signed is the release's `SHA256SUMS`, by the ed25519 key `install.sh`
//! checks too (`.github/release/signing.pub`). So before an update is fetched, `SHA256SUMS` must
//! carry that signature and name the file, for this version and platform, with the manifest's
//! SHA-256.

use std::fs;

use super::{Fetch, protocol::{Manifest, Target}};

/// The release key, as `install.sh` carries it (`render-install.sh`).
const SIGNING_PEM: &str = include_str!("../../../../.github/release/signing.pub");

/// The release key's 32 bytes: the end of the PEM's DER (an Ed25519 SubjectPublicKeyInfo).
fn public_key() -> Option<[u8; 32]> {
    let body: String = SIGNING_PEM.lines().filter(|l| !l.starts_with("-----")).collect::<String>().split_whitespace().collect();
    let der = base64(&body)?;
    (der.len() == 44).then(|| der[12..].try_into().ok()).flatten()
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut bits, mut n) = (0u32, 0);
    for c in text.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(v);
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Some(out)
}

/// Whether `signature` is the release key's (`key`) over `sums`, and `sums` lists `name` with
/// `sha256`.
fn signed(key: &[u8; 32], sums: &[u8], signature: &[u8], name: &str, sha256: &str) -> Result<(), String> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let signature = Signature::from_slice(signature).map_err(|_| "the release's signature is malformed")?;
    VerifyingKey::from_bytes(key).map_err(|_| "the release key is invalid")?.verify_strict(sums, &signature).map_err(|_| "the release's SHA256SUMS isn't signed by the release key")?;
    let listed = String::from_utf8_lossy(sums).lines().any(|l| l.split_once(char::is_whitespace).is_some_and(|(hash, file)| hash == sha256 && file.trim_start().trim_start_matches('*') == name));
    if !listed {
        return Err(format!("the release's SHA256SUMS doesn't list {name} with the manifest's SHA-256"));
    }
    Ok(())
}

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
    signed(&public_key().ok_or("the release key doesn't read")?, &sums, &sig, name, &target.sha256)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An update installs only when SHA256SUMS carries the release key's signature and lists it
    /// with the manifest's SHA-256 (a security check: the manifest isn't signed).
    #[test]
    fn checksums_must_be_signed_by_the_release_key_and_name_the_file() {
        use ed25519_dalek::{Signer, SigningKey};
        assert!(public_key().is_some(), "signing.pub reads");
        let key = SigningKey::from_bytes(&[7; 32]);
        let public = key.verifying_key().to_bytes();
        let (sha, name) = ("a".repeat(64), "app-1-linux-x64.tar.gz");
        let sums = format!("{}  other.tar.gz\n{sha}  {name}\n", "b".repeat(64));
        let sig = key.sign(sums.as_bytes()).to_bytes();
        assert!(signed(&public, sums.as_bytes(), &sig, name, &sha).is_ok());
        assert!(signed(&public, sums.as_bytes(), &sig, name, &"b".repeat(64)).is_err());
        assert!(signed(&public, sums.as_bytes(), &sig, "other.tar.gz", &sha).is_err());
        assert!(signed(&public_key().unwrap(), sums.as_bytes(), &sig, name, &sha).is_err());
        assert!(signed(&public, format!("{sums} ").as_bytes(), &sig, name, &sha).is_err());
        assert!(signed(&public, sums.as_bytes(), &sig[..63], name, &sha).is_err());
    }
}
