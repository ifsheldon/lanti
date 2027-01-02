//! What comes with a request: the PDF or the book, into a file of ours, and what the headers say about it.

use crate::http::{Body, Head, Reply};
use crate::session::{Held, lock};
use lanti_library::FileKind;
use lanti_library::ingest::web;
use lanti_library::lock::HASH_PREFIX;
use lanti_files::private_dir::PrivateDir;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Write};
use std::mem::DropGuard;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// What the person chose in the popup before saving. The official extension asks nothing first, and
/// sends neither.
pub(super) struct Chosen {
    pub(super) to: Option<String>,
    pub(super) tags: Vec<String>,
}

pub(super) fn chosen(v: &Value) -> Chosen {
    Chosen { to: v.get("target").and_then(Value::as_str).map(str::to_string), tags: tags(v) }
}

pub(super) fn tags(v: &Value) -> Vec<String> {
    let all: Vec<&str> = match v.get("tags") {
        // Older extensions send one string.
        Some(Value::String(s)) => s.split(',').collect(),
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    all.into_iter().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect::<BTreeSet<_>>().into_iter().collect()
}

/// `=?UTF-8?Q?…?=`, as the extension writes a title that isn't ASCII; anything else as it is.
fn rfc2047(s: &str) -> String {
    let Some(q) = s.strip_circumfix("=?UTF-8?Q?", "?=") else { return s.to_string() };
    let mut out = Vec::with_capacity(q.len());
    let mut b = q.bytes();
    while let Some(c) = b.next() {
        match c {
            b'_' => out.push(b' '),
            b'=' => {
                let hex = |c: Option<u8>| c.and_then(|c| char::from(c).to_digit(16)).and_then(|d| u8::try_from(d).ok());
                if let (Some(h), Some(l)) = (hex(b.next()), hex(b.next())) {
                    out.push(h << 4 | l);
                }
            }
            c => out.push(c),
        }
    }
    String::from_utf8_lossy_owned(out)
}

/// What the folders of [`Inbox`] are called.
const INBOX: &str = "lanti-connector-";

/// What the browser sends, in a folder of this process's own: whole and looked at before anything is
/// written into a project. A PDF the project has already waits here for an answer.
#[derive(Default)]
pub(super) struct Inbox {
    dir: Mutex<Option<PrivateDir>>,
    count: AtomicU64,
}

impl Inbox {
    pub(super) fn new() -> Self {
        PrivateDir::sweep(INBOX);
        Inbox::default()
    }

    /// A new file in it.
    fn file(&self) -> std::io::Result<(File, PathBuf)> {
        let nth = self.count.fetch_add(1, Ordering::Relaxed);
        let mut at = lock(&self.dir);
        // Made anew when the system has cleared its temporary folder.
        let dir = match at.take().filter(|d| d.path().is_dir()) {
            Some(d) => d,
            None => PrivateDir::new(INBOX)?,
        };
        let path = at.insert(dir).path().join(nth.to_string());
        drop(at);
        Ok((File::create_new(&path)?, path))
    }
}

fn remove(p: PathBuf) {
    // A copy of ours that nothing needs; the folder goes with the process.
    std::fs::remove_file(p).unwrap_or_default();
}

/// What the headers say about the file in the body.
pub(super) struct Meta {
    pub(super) id: String,
    pub(super) parent: String,
    pub(super) title: String,
    pub(super) url: String,
    pub(super) chosen: Chosen,
}

pub(super) fn meta(h: &Head) -> Result<Meta, Reply> {
    let v: Value = h.header("x-metadata").and_then(|m| serde_json::from_str(m).ok()).ok_or_else(|| Reply::error(400, "METADATA_NOT_PROVIDED", "X-Metadata is missing or doesn't read"))?;
    let get = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    Ok(Meta { id: get("id"), parent: get("parentItemID"), title: rfc2047(&get("title")), url: get("url"), chosen: chosen(&v) })
}

/// What a file sent under this address is called: the address's last part when it names a PDF
/// or a book, else the title.
pub(super) fn file_name(m: &Meta) -> String {
    let last = web::file_name(&m.url);
    if FileKind::of_name(&last).is_some() { last } else { m.title.clone() }
}

/// The body into a file of ours: a whole one, or an error and no file.
pub(super) fn receive(inbox: &Inbox, h: &Head, body: &mut Body) -> Result<(Held, String), Reply> {
    if h.length > lanti_library::ingest::MAX_PAPER_BYTES {
        return Err(Reply::error(413, "too_large", "the file is larger than 512 MiB"));
    }
    let io = |e: std::io::Error| Reply::error(500, "io", &format!("the file couldn't be received: {e}"));
    let (mut f, path) = inbox.file().map_err(io)?;
    let held: Held = DropGuard::new(path, remove);
    let (mut hash, mut got, mut buf) = (blake3::Hasher::new(), 0u64, vec![0u8; 256 << 10]);
    loop {
        let n = body.read(&mut buf).map_err(io)?;
        let Some(b) = buf.get(..n).filter(|b| !b.is_empty()) else { break };
        hash.update(b);
        f.write_all(b).map_err(io)?;
        got += b.len() as u64;
    }
    if got != h.length || got == 0 {
        return Err(Reply::error(400, "truncated", "the file didn't arrive whole"));
    }
    Ok((held, format!("{HASH_PREFIX}{}", hash.finalize().to_hex())))
}
