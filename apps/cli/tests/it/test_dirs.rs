//! Folders of the tests' own. The app and the command keep settings, state, logs and caches in the
//! person's folders, where a test has no business: one that turns a setting on turned it on for
//! whoever ran `cargo test`. `RUNE_DIRS_ROOT` moves them all, for this program and those it starts.
//! It is set before `main`, while there is no other thread: later it can't be done safely.
//!
//! The app's tests have this file too (its `lib.rs`).
#![allow(unsafe_code)]

use std::path::PathBuf;

/// Gone when the tests have passed. The name is short because the app's socket is under it: that
/// path has room for 104 bytes on macOS, where the temporary folder alone takes 49.
fn root() -> PathBuf {
    std::env::temp_dir().join(format!("reader-{}", std::process::id()))
}

#[used]
#[cfg_attr(target_vendor = "apple", unsafe(link_section = "__DATA,__mod_init_func,mod_init_funcs"))]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
#[cfg_attr(not(any(target_vendor = "apple", windows)), unsafe(link_section = ".init_array"))]
static BEFORE_MAIN: extern "C" fn() = before_main;

extern "C" fn before_main() {
    // A process id comes back: this may be there from a run that was killed.
    let _ = std::fs::remove_dir_all(root());
    // SAFETY: no other thread runs yet to read the environment.
    unsafe { std::env::set_var("RUNE_DIRS_ROOT", root()) };
    // SAFETY: C's own, with a function of the kind it asks for.
    unsafe { atexit(at_exit) };
}

extern "C" fn at_exit() {
    let _ = std::fs::remove_dir_all(root());
}

unsafe extern "C" {
    fn atexit(f: extern "C" fn()) -> std::ffi::c_int;
}

/// A linker that drops what runs before `main` would bring the person's folders back without a word.
#[test]
fn the_tests_have_folders_of_their_own() {
    assert_eq!(std::env::var_os("RUNE_DIRS_ROOT").map(PathBuf::from), Some(root()));
}
