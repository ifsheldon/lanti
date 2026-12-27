//! Launch Services. It goes by type, not by extension: the type a file gets is whichever app's
//! declaration for the extension won, so it is asked for each time.
//!
//! Setting goes through the workspace, not `LSSetDefaultRoleHandlerForContentType`: macOS asks the
//! person before it changes anything, and the old call says it is done while the question is still
//! up (seen on macOS 27).

use super::{Answer, App, Error, Kind, Status};
use block2::RcBlock;
use objc2_app_kit::NSWorkspace;
use objc2_core_foundation::{CFArray, CFBundle, CFRetained, CFString, CFURL};
use objc2_foundation::{NSError, NSString, NSURL};
use std::hash::{BuildHasher, Hasher};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::mpsc::channel;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// How long the person has to answer macOS' question.
const ANSWER: Duration = Duration::from_secs(120);

/// `kLSRolesAll`.
const ROLES_ALL: u32 = 0xFFFF_FFFF;

#[expect(unsafe_code, reason = "Launch Services has no safe binding; each call says why it is sound")]
mod ffi {
    use super::{CFArray, CFRetained, CFString, CFURL, NonNull, ROLES_ALL};
    use std::ptr::null_mut;

    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn UTTypeCreatePreferredIdentifierForTag(class: &CFString, tag: &CFString, conforming_to: Option<&CFString>) -> Option<NonNull<CFString>>;
        fn LSCopyDefaultApplicationURLForContentType(content_type: &CFString, role: u32, error: *mut *mut std::ffi::c_void) -> Option<NonNull<CFURL>>;
        fn LSCopyDefaultRoleHandlerForContentType(content_type: &CFString, role: u32) -> Option<NonNull<CFString>>;
        fn LSCopyApplicationURLsForBundleIdentifier(id: &CFString, error: *mut *mut std::ffi::c_void) -> Option<NonNull<CFArray<CFURL>>>;
    }

    /// `kUTTagClassFilenameExtension`.
    fn by_extension() -> CFRetained<CFString> {
        CFString::from_str("public.filename-extension")
    }

    pub fn preferred(ext: &str) -> Option<CFRetained<CFString>> {
        // SAFETY: strings that live through the call; the type is returned retained.
        unsafe { UTTypeCreatePreferredIdentifierForTag(&by_extension(), &CFString::from_str(ext), None).map(|p| CFRetained::from_raw(p)) }
    }

    pub fn app_of(content_type: &CFString) -> Option<CFRetained<CFURL>> {
        // SAFETY: a string that lives through the call, no error asked for; the URL is returned
        // retained.
        unsafe { LSCopyDefaultApplicationURLForContentType(content_type, ROLES_ALL, null_mut()).map(|p| CFRetained::from_raw(p)) }
    }

    pub fn handler(content_type: &CFString) -> Option<CFRetained<CFString>> {
        // SAFETY: a string that lives through the call; the handler is returned retained.
        unsafe { LSCopyDefaultRoleHandlerForContentType(content_type, ROLES_ALL).map(|p| CFRetained::from_raw(p)) }
    }

    pub fn copies(id: &str) -> Vec<CFRetained<CFURL>> {
        // SAFETY: a string that lives through the call, no error asked for; the array, of URLs, is
        // returned retained.
        let all = unsafe { LSCopyApplicationURLsForBundleIdentifier(&CFString::from_str(id), null_mut()).map(|p| CFRetained::from_raw(p)) };
        all.map(|a| a.to_vec()).unwrap_or_default()
    }
}

/// Where the app with this identifier is, the copies that stay: not in a disk image, nor where
/// macOS runs one it was just downloaded from (App Translocation).
fn places(id: &str) -> impl Iterator<Item = PathBuf> {
    ffi::copies(id).into_iter().filter_map(|u| u.to_file_path()).filter(|p| p.exists() && !p.starts_with("/Volumes") && !p.components().any(|c| c.as_os_str() == "AppTranslocation"))
}

pub fn installed(app: App) -> bool {
    exists(app.id)
}

pub fn exists(id: &str) -> bool {
    places(id).next().is_some()
}

/// It goes by one type for each extension.
pub fn types(kind: &Kind) -> &[&'static str] {
    std::slice::from_ref(&kind.ext)
}

pub fn handler(kind: &Kind, _: &str) -> Option<String> {
    let kind_of = ffi::preferred(kind.ext)?;
    let chosen = ffi::handler(&kind_of).map(|h| h.to_string());
    // None was chosen, and macOS picked one: it goes back to that one all the same.
    chosen.or_else(|| CFBundle::new(None, Some(&*ffi::app_of(&kind_of)?))?.identifier().map(|id| id.to_string()))
}

pub fn status(app: App, kind: &Kind) -> Status {
    let Some(kind_of) = ffi::preferred(kind.ext) else { return Status::Nothing };
    if ffi::handler(&kind_of).is_some_and(|h| h.to_string().eq_ignore_ascii_case(app.id)) {
        return Status::Ours;
    }
    let path = ffi::app_of(&kind_of).and_then(|u| u.to_file_path());
    path.as_deref().and_then(std::path::Path::file_stem).map_or(Status::Nothing, |n| Status::Other(n.to_string_lossy().into_owned()))
}

/// Asks macOS, which asks the person; waits for the answer ([`ANSWER`]). One question at a time: the
/// welcome can ask for PDF and for reference files at once.
pub fn set(kind: &Kind, _: &str, id: &str) -> Result<Answer, Error> {
    static ASKING: Mutex<()> = Mutex::new(());
    let app = places(id).next().ok_or_else(|| Error::System("that app isn't installed".into()))?;
    let _turn = ASKING.lock().unwrap_or_else(PoisonError::into_inner);
    // An empty file of the kind, for macOS to take the type from, in a new folder only this person
    // can write, under a name no one can guess.
    let n = std::hash::RandomState::new().build_hasher().finish();
    let folder = std::env::temp_dir().join(format!("default-app-{n:016x}"));
    std::fs::DirBuilder::new().mode(0o700).create(&folder).map_err(|e| Error::File { path: folder.clone(), why: e.to_string() })?;
    let file = folder.join(format!("a.{}", kind.ext));
    let result = std::fs::write(&file, "").map_err(|e| Error::File { path: file.clone(), why: e.to_string() }).and_then(|()| ask(&app, &file));
    drop(std::fs::remove_dir_all(&folder));
    result
}

/// Whether the person said no: `userCanceledErr`, inside the "couldn't be opened" that macOS answers
/// with whatever went wrong.
fn declined(e: &NSError) -> bool {
    e.domain().to_string() == "NSOSStatusErrorDomain" && e.code() == -128 || e.underlyingErrors().iter().any(|e| declined(&e))
}

fn ask(app: &Path, file: &Path) -> Result<Answer, Error> {
    let url = |p: &Path| NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy()));
    let (tx, rx) = channel();
    let answered = RcBlock::new(move |e: *mut NSError| {
        // SAFETY: the error of the answer, alive through the call, or null when there is none.
        #[expect(unsafe_code, reason = "a block's argument is a bare pointer")]
        let e = unsafe { e.as_ref() };
        let answer = match e {
            None => Ok(Answer::Done),
            Some(e) if declined(e) => Ok(Answer::Declined),
            Some(e) => Err(Error::System(e.localizedDescription().to_string())),
        };
        // Nobody waits any more after `ANSWER`.
        drop(tx.send(answer));
    });
    NSWorkspace::sharedWorkspace().setDefaultApplicationAtURL_toOpenContentTypeOfFileAtURL_completionHandler(&url(app), &url(file), Some(&answered));
    rx.recv_timeout(ANSWER).unwrap_or_else(|_| Err(Error::System("macOS asks before it changes this, and got no answer".into())))
}

pub fn choose(_app: App) -> Result<(), Error> {
    Err(Error::System("macOS has no page for it: Get Info on such a file, then Open with".into()))
}
