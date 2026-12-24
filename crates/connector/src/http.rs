//! The little of HTTP/1.1 the service needs: one request a connection, read from a socket on
//! 127.0.0.1, and one reply. A socket and a parser rather than a server crate, as `reader-mcp`'s
//! client side is: nothing here is reachable from outside the machine.
//!
//! What it lets in is decided in [`refused`], before a byte of the body is looked at.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// A head's most bytes. `X-Metadata` carries a title and an address; nothing else is long.
const MAX_HEAD: u64 = 64 << 10;
/// The most read of a body nobody wants, only to throw it away.
const MAX_DRAINED: u64 = 1 << 30;
/// How long a request's head may take, all of it: the extension sends it at once. Were it only
/// that no read may be silent for long, a few connections that say a byte now and then would keep
/// the extension out for good.
const HEAD: Duration = Duration::from_secs(5);
/// How long a body may take beside a second for each MiB: a PDF comes from the browser's memory.
const BODY: Duration = Duration::from_secs(30);
/// How long the peer may leave an answer unread.
const SILENCE: Duration = Duration::from_secs(30);

/// A connection read from until a moment, however the bytes come.
pub struct Timed {
    s: TcpStream,
    until: Instant,
}

impl Read for Timed {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.s.set_read_timeout(Some(left))?;
        self.s.read(buf)
    }
}

/// A request's line and headers.
pub struct Head {
    pub method: String,
    /// The path without its query.
    pub path: String,
    query: String,
    /// Names lower-case.
    headers: Vec<(String, String)>,
    pub length: u64,
}

impl Head {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// A query parameter as sent. Session ids are letters and digits: nothing to decode.
    pub fn query(&self, name: &str) -> Option<&str> {
        self.query.split('&').filter_map(|p| p.split_once('=')).find(|(n, _)| *n == name).map(|(_, v)| v)
    }

    /// The media type, without its parameters.
    pub fn content_type(&self) -> &str {
        self.header("content-type").and_then(|t| t.split(';').next()).unwrap_or_default().trim()
    }
}

/// What a request is answered with.
pub struct Reply {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(status: u16, v: &serde_json::Value) -> Reply {
        Reply { status, kind: "application/json", body: v.to_string().into_bytes() }
    }

    pub fn error(status: u16, code: &str, message: &str) -> Reply {
        Reply::json(status, &serde_json::json!({ "error": code, "message": message }))
    }

    pub fn empty(status: u16) -> Reply {
        Reply { status, kind: "text/plain", body: Vec::new() }
    }
}

fn invalid(m: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, m)
}

/// The body, never read past its length.
pub type Body = std::io::Take<BufReader<Timed>>;

/// A request's head read from `s`, and the body still to be read.
pub fn read(s: TcpStream) -> std::io::Result<(Head, Body)> {
    s.set_write_timeout(Some(SILENCE))?;
    let mut r = BufReader::new(Timed { s, until: Instant::now() + HEAD }).take(MAX_HEAD);
    let mut line = || {
        let mut l = Vec::new();
        r.read_until(b'\n', &mut l)?;
        if l.pop() != Some(b'\n') {
            return Err(invalid("the head ends early or is too long"));
        }
        l.pop_if(|b| *b == b'\r');
        String::from_utf8(l).map_err(|e| invalid(&e.to_string()))
    };
    let first = line()?;
    let mut parts = first.split(' ');
    let (Some(method), Some(target), Some("HTTP/1.1" | "HTTP/1.0")) = (parts.next(), parts.next(), parts.next()) else {
        return Err(invalid("not an HTTP/1.1 request"));
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut headers = Vec::new();
    loop {
        let l = line()?;
        if l.is_empty() {
            break;
        }
        let (n, v) = l.split_once(':').ok_or_else(|| invalid("a header without a colon"))?;
        headers.push((n.trim().to_ascii_lowercase(), v.trim().to_string()));
    }
    let mut head = Head { method: method.to_string(), path: path.to_string(), query: query.to_string(), headers, length: 0 };
    if let Some(n) = head.header("content-length") {
        head.length = n.parse().map_err(|_ignored: std::num::ParseIntError| invalid("a length that isn't a number"))?;
    } else if head.header("transfer-encoding").is_some() {
        return Err(invalid("a body of unknown length"));
    }
    let length = head.length;
    let mut r = r.into_inner();
    r.get_mut().until = Instant::now() + BODY + Duration::from_secs(length.min(MAX_DRAINED) >> 20);
    Ok((head, r.take(length)))
}

/// Why a request isn't let in, if it isn't (spec 7.5). Any web page
/// can make the browser send this address a request; none may do anything here:
///
/// - `Host` must be this machine's own name for itself, so a name that was made to point at
///   127.0.0.1 (DNS rebinding) is refused.
/// - A page's `Origin` is http(s): refused. An extension's isn't.
/// - The version header can't be sent from a page without the browser asking first (a CORS
///   preflight), and that is refused: no reply here ever carries an `Access-Control-Allow-*`.
///
/// Another extension that may reach this machine, and any program on it, can still send one:
/// they could write the project's files themselves.
pub fn refused(h: &Head, port: u16) -> Option<Reply> {
    let host = h.header("host").unwrap_or_default();
    let name = host.strip_suffix(&format!(":{port}")).unwrap_or_default();
    if !matches!(name, "127.0.0.1" | "localhost") {
        return Some(Reply::error(403, "forbidden", "not this service's address"));
    }
    let origin = h.header("origin").unwrap_or_default().to_ascii_lowercase();
    if origin.starts_with("http:") || origin.starts_with("https:") {
        return Some(Reply::error(403, "forbidden", "a web page can't use this service"));
    }
    if h.method == "OPTIONS" {
        return Some(Reply::error(403, "forbidden", "a web page can't use this service"));
    }
    match h.header("x-zotero-connector-api-version").map(str::parse::<u32>) {
        Some(Ok(crate::API_VERSION..)) => None,
        Some(_) => Some(Reply::error(412, "CONNECTOR_VERSION_OUTDATED", "the browser extension is too old")),
        None => Some(Reply::error(403, "forbidden", "not a request from the browser extension")),
    }
}

/// Send `r`. What is left of the body is read first: closing a socket with bytes unread resets
/// it, and the extension would see "nothing answers here" instead of the reply.
pub fn answer(mut body: Body, r: &Reply) -> std::io::Result<()> {
    std::io::copy(&mut (&mut body).take(MAX_DRAINED), &mut std::io::sink())?;
    let mut s = body.into_inner().into_inner().s;
    let reason = match r.status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400..500 => "Refused",
        _ => "Error",
    };
    // `X-Zotero-Version` is how the extension tells an answer from another program's on this
    // port; the number is the desktop's whose answers these follow.
    let head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Zotero-Version: {}\r\nX-Zotero-Connector-API-Version: {}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        r.status,
        r.kind,
        r.body.len(),
        crate::ZOTERO_VERSION,
        crate::API_VERSION
    );
    s.write_all(head.as_bytes())?;
    s.write_all(&r.body)?;
    s.flush()
}
