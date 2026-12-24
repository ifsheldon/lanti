//! The registry says what is chosen; only the person changes it, in Settings' Default apps. The
//! setup registers this app as one that can be chosen (`apps/setup/src/register.rs`).

use super::{App, Kind, Status};
use windows_registry::CURRENT_USER;

pub fn installed(app: App) -> bool {
    CURRENT_USER.open(r"Software\RegisteredApplications").and_then(|k| k.get_string(app.name)).is_ok()
}

pub fn exists(_id: &str) -> bool {
    false
}

/// It goes by the extension.
pub fn types(kind: &Kind) -> &[&'static str] {
    std::slice::from_ref(&kind.ext)
}

pub fn handler(kind: &Kind, _: &str) -> Option<String> {
    // Windows 11 24H2 keeps the choice in UserChoiceLatest, earlier ones in UserChoice.
    let exts = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{}", kind.ext);
    [format!(r"{exts}\UserChoiceLatest\ProgId"), format!(r"{exts}\UserChoice")].iter().find_map(|key| CURRENT_USER.open(key).and_then(|k| k.get_string("ProgId")).ok())
}

pub fn status(app: App, kind: &Kind) -> Status {
    if handler(kind, kind.ext).is_some_and(|p| p == super::class(app.id, kind)) {
        return Status::Ours;
    }
    name(kind).map_or(Status::Nothing, |n| if n == app.name { Status::Ours } else { Status::Other(n) })
}

/// The app Explorer would open it with, by its own name for it.
#[expect(unsafe_code, reason = "the shell has no safe binding for it")]
fn name(kind: &Kind) -> Option<String> {
    use windows::Win32::UI::Shell::{ASSOCF_NOTRUNCATE, ASSOCF_VERIFY, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW};
    use windows::core::{HSTRING, PCWSTR, PWSTR};
    let ext = HSTRING::from(format!(".{}", kind.ext));
    let mut said = [0u16; 260];
    let mut len = 260u32;
    // SAFETY: the extension outlives the call, and the length is the buffer's.
    let found = unsafe { AssocQueryStringW(ASSOCF_NOTRUNCATE | ASSOCF_VERIFY, ASSOCSTR_FRIENDLYAPPNAME, &ext, PCWSTR::null(), Some(PWSTR(said.as_mut_ptr())), &raw mut len) };
    found.ok().ok()?;
    let end = said.iter().position(|c| *c == 0)?;
    said.get(..end).map(String::from_utf16_lossy).filter(|n| !n.is_empty())
}

pub fn set(_: &Kind, _: &str, _: &str) -> Result<(), String> {
    Err("Windows lets only the person choose".into())
}

/// Default apps, on this app.
#[expect(unsafe_code, reason = "the shell has no safe binding for it")]
pub fn choose(app: App) -> Result<(), String> {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, w};
    let page = HSTRING::from(format!("ms-settings:defaultapps?registeredAppUser={}", app.name));
    // SAFETY: COM for this thread, as ShellExecute asks, let go of when it was got; then a settings
    // address opened with the shell, the strings outliving the call.
    let opened = unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let opened = ShellExecuteW(None, w!("open"), &page, None, None, SW_SHOWNORMAL).0 as isize;
        if com.is_ok() {
            CoUninitialize();
        }
        opened
    };
    // ShellExecute's success is a value over 32.
    if opened > 32 { Ok(()) } else { Err(format!("Default apps didn't open ({opened})")) }
}
