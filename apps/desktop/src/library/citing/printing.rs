//! A page for the browser to print, at an address of this computer's own for a short while. Not a
//! file: a browser in a sandbox (Ubuntu's own, as a snap) can't read the app's hidden folders, nor
//! the temporary one, and a file would stay behind with what somebody cites in it.

use reader_core::private::token;
use std::io::{ErrorKind, Read as _, Result, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::Duration;
use rune::time::Instant;

/// How long the browser has to come for it, starting up included.
const OPEN: Duration = Duration::from_secs(120);
/// After it was given: a browser may ask twice, once ahead.
const AFTER: Duration = Duration::from_secs(10);
/// How often it is looked whether the browser came.
const LOOK: Duration = Duration::from_millis(30);
/// How long a connection has to say what it wants: browsers open some that say nothing.
const HEAD: Duration = Duration::from_millis(500);
const MAX_HEAD: usize = 16 << 10;

/// Gives `page` to whoever knows the address, which is the answer: nobody can guess it.
pub fn serve(page: String) -> Result<String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    // Looked at rather than waited for: it ends by itself.
    listener.set_nonblocking(true)?;
    let host = listener.local_addr()?.to_string();
    let path = format!("/{}{}", token()?, token()?);
    let url = format!("http://{host}{path}");
    crate::background::spawn("library-print", move || {
        let mut until = Instant::now() + OPEN;
        while Instant::now() < until {
            match listener.accept() {
                Ok((s, _)) => match answer(s, &host, &path, &page) {
                    Ok(true) => until = until.min(Instant::now() + AFTER),
                    Ok(false) => {}
                    Err(e) => tracing::debug!("a connection for the page to print broke off: {e}"),
                },
                Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(LOOK),
                Err(e) => {
                    tracing::warn!("the page to print can't be given: {e}");
                    std::thread::sleep(LOOK);
                }
            }
        }
    })?;
    Ok(url)
}

/// Whether the page was asked for and given. Another web page that has the browser ask here gets
/// nothing: it doesn't know the path, nor can it come by another name for this computer.
fn answer(mut s: TcpStream, host: &str, path: &str, page: &str) -> Result<bool> {
    // On some systems it takes after the listener.
    s.set_nonblocking(false)?;
    s.set_write_timeout(Some(HEAD * 4))?;
    let until = Instant::now() + HEAD;
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || head.len() >= MAX_HEAD {
            return Ok(false);
        }
        s.set_read_timeout(Some(left))?;
        let mut some = [0; 2048];
        let n = s.read(&mut some)?;
        if n == 0 {
            return Ok(false);
        }
        head.extend_from_slice(some.get(..n).unwrap_or_default());
    }
    let head = String::from_utf8_lossy(&head);
    let mut lines = head.split("\r\n");
    let asked = lines.next().is_some_and(|l| l.split(' ').take(2).eq(["GET", path]));
    let here = lines.filter_map(|l| l.split_once(':')).any(|(name, v)| name.eq_ignore_ascii_case("host") && v.trim() == host);
    let (status, body) = if asked && here { ("200 OK", page) } else { ("404 Not Found", "") };
    write!(s, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", body.len())?;
    s.write_all(body.as_bytes())?;
    s.flush()?;
    Ok(asked && here)
}
