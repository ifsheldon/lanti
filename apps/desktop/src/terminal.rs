//! What the person has in a terminal, which an app started from the Dock doesn't: their shell's
//! PATH. macOS, for the command line's install (`library/settings/cli_and_skill.rs`, which forbids unsafe code).

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long the shell has to answer.
const PATIENCE: Duration = Duration::from_secs(5);

/// The PATH `shell` has in a terminal. It reads its settings as there (login and interactive: many
/// PATHs are set in `.zshrc`), and may print of its own, so the answer comes after a mark.
pub fn path(shell: &Path) -> Option<String> {
    const MARK: &str = "--path--";
    let out = output(Command::new(shell).args(["-l", "-i", "-c", &format!("echo {MARK}; /usr/bin/printenv PATH")]))?;
    out.lines().skip_while(|l| !l.ends_with(MARK)).nth(1).map(str::to_string)
}

/// What the program printed, unless it failed or took longer than [`PATIENCE`]: it is ended then,
/// with what it started.
#[allow(unsafe_code)]
pub fn output(c: &mut Command) -> Option<String> {
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // SAFETY: setsid is async-signal-safe and touches no memory. A session of its own: an
    // interactive shell would otherwise take the terminal the app was started from.
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = c.spawn().ok()?;
    let until = Instant::now() + PATIENCE;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                if let Ok(pid) = libc::pid_t::try_from(child.id()) {
                    // SAFETY: a signal to the group this child leads, not yet waited for.
                    unsafe { libc::killpg(pid, libc::SIGKILL) };
                }
                let _ = child.wait();
                return None;
            }
        }
    };
    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    status.success().then_some(text)
}
