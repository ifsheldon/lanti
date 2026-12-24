//! Windows: a release's CLI must be a program for this machine, and once we have a certificate carry
//! its valid Authenticode signature, as the app's updater checks its setup
//! (`apps/desktop/src/updater/windows.rs`).

use std::path::Path;

/// The organization on the certificate our programs are signed with. There's none yet: the release
/// key (`sums.rs`) is what says a CLI is ours.
pub const SIGNER: Option<&str> = None;

/// Whether `binary` is a Windows program for this machine's architecture.
pub fn native(binary: &Path) -> Result<(), String> {
    use std::io::{Read, Seek, SeekFrom};
    let wanted: u16 = if cfg!(target_arch = "aarch64") { 0xaa64 } else { 0x8664 };
    let machine = || -> std::io::Result<Option<u16>> {
        let mut f = std::fs::File::open(binary)?;
        let mut dos = [0u8; 64];
        f.read_exact(&mut dos)?;
        // Where the PE header is, past the DOS one.
        f.seek(SeekFrom::Start(u32::from_le_bytes([dos[60], dos[61], dos[62], dos[63]]).into()))?;
        let mut pe = [0u8; 6];
        f.read_exact(&mut pe)?;
        Ok((&dos[..2] == b"MZ" && &pe[..4] == b"PE\0\0").then(|| u16::from_le_bytes([pe[4], pe[5]])))
    };
    match machine() {
        Ok(Some(m)) if m == wanted => Ok(()),
        Ok(_) => Err(format!("the CLI isn't a {} program", std::env::consts::ARCH)),
        Err(e) => Err(format!("can't read the CLI: {e}")),
    }
}

/// Whether `file` carries a valid Authenticode signature whose signer's organization is `org`: ours
/// once we have a certificate, and Microsoft's on the shader compiler the app unpacks
/// (`apps/desktop/src/portable.rs`). Offline: no revocation check, nothing fetched.
#[allow(unsafe_code)]
pub fn signed_by(file: &Path, org: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Security::Cryptography::{CERT_NAME_ATTR_TYPE, CertGetNameStringW, szOID_ORGANIZATION_NAME};
    use windows_sys::Win32::Security::WinTrust::*;
    let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: both are plain C structs, for which all zeroes is the empty value.
    let mut info: WINTRUST_FILE_INFO = unsafe { std::mem::zeroed() };
    info.cbStruct = size_of::<WINTRUST_FILE_INFO>() as u32;
    info.pcwszFilePath = path.as_ptr();
    // SAFETY: as above.
    let mut data: WINTRUST_DATA = unsafe { std::mem::zeroed() };
    data.cbStruct = size_of::<WINTRUST_DATA>() as u32;
    data.dwUIChoice = WTD_UI_NONE;
    data.fdwRevocationChecks = WTD_REVOKE_NONE;
    data.dwUnionChoice = WTD_CHOICE_FILE;
    data.Anonymous.pFile = &mut info;
    data.dwStateAction = WTD_STATEACTION_VERIFY;
    data.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL;
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let mut name = [0u16; 128];
    // SAFETY: `data`, `info` and `path` outlive both calls; the first opens the state, the second
    // closes it, and the signer's certificate is read between them, while the state holds it.
    let status = unsafe {
        let status = WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast());
        if status == 0 {
            let signer = WTHelperGetProvSignerFromChain(WTHelperProvDataFromStateData(data.hWVTStateData), 0, 0, 0);
            if let Some(cert) = signer.as_ref().and_then(|s| s.pasCertChain.as_ref()) {
                CertGetNameStringW(cert.pCert, CERT_NAME_ATTR_TYPE, 0, szOID_ORGANIZATION_NAME.cast(), name.as_mut_ptr(), name.len() as u32);
            }
        }
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast());
        status
    };
    let signer = String::from_utf16_lossy(&name[..name.iter().position(|&c| c == 0).unwrap_or(0)]);
    match status {
        0 if signer == org => Ok(()),
        0 => Err(format!("signed by {signer:?}, not {org:?}")),
        status => Err(format!("no valid signature ({:#x})", status as u32)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the signer's own valid Authenticode signature passes (a security check): an unsigned
    /// program is refused, and so is Windows' own (signed in a catalog, by another).
    #[test]
    fn only_the_signers_signature_passes() {
        const SIGNER: &str = "Someone Else, Inc";
        native(&std::env::current_exe().unwrap()).unwrap();
        assert!(signed_by(&std::env::current_exe().unwrap(), SIGNER).is_err());
        let windows = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        assert!(signed_by(&windows, SIGNER).is_err());
    }
}