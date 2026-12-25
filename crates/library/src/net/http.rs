//! HTTPS through `ureq` with rustls, the client and TLS provider reader-ops already links for
//! form submits (one HTTP stack in the binary). No cookies, the generic User-Agent, timeouts
//! on every phase, and limits on every body read.

use super::{DownloadOptions, Downloaded, NetError, NetErrorKind, Resolved, USER_AGENT};
use crate::ids::Identifier;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

/// Connecting (DNS, TCP, TLS) takes at most this.
const CONNECT: Duration = Duration::from_secs(15);

/// One agent for the process, so its pool of kept-alive connections is shared: a command's or
/// the app's requests to one host (a batch of DOIs to doi.org and Crossref, arXiv's records and
/// PDFs) reuse the connection instead of a DNS lookup, TCP and TLS handshake each. An agent per
/// request had a pool of its own, thrown away with it: three downloads from one host were three
/// connections, now one. ureq keeps at most 3 idle connections a host, for 15 s.
static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .http_status_as_error(false)
        .max_redirects(5)
        .timeout_resolve(Some(CONNECT))
        .timeout_connect(Some(CONNECT))
        .timeout_recv_response(Some(Duration::from_secs(45)))
        // A stall mid-body ends the download rather than hanging it.
        .timeout_per_read(Some(Duration::from_secs(30)))
        .build()
        .into()
});

/// A request on the shared agent with what differs per call: the whole call's time limit, and
/// whether a plain `http` URL (or a redirect to one) is refused.
fn configured<B>(r: ureq::RequestBuilder<B>, global: Duration, https_only: bool) -> ureq::RequestBuilder<B> {
    r.config().https_only(https_only).timeout_global(Some(global)).build()
}

fn net_error(e: ureq::Error) -> NetError {
    let kind = match e {
        ureq::Error::BodyExceedsLimit(_) => NetErrorKind::TooLarge,
        ureq::Error::RequireHttpsOnly(_) | ureq::Error::BadUri(_) | ureq::Error::TooManyRedirects | ureq::Error::RedirectFailed => NetErrorKind::Rejected,
        _ => NetErrorKind::Network,
    };
    NetError::new(kind, e.to_string())
}

/// POST a JSON body; the status and the reply's text (at most `max_reply` bytes). The recogniser
/// takes a few seconds for a long paper, so the whole call may take a minute.
pub fn post_json(url: &str, body: &[u8], max_reply: u64) -> Result<(u16, String), NetError> {
    let mut r = configured(AGENT.post(url), Duration::from_secs(60), true).header("Content-Type", "application/json").header("Accept", "application/json").send(body).map_err(net_error)?;
    let status = r.status().as_u16();
    let text = r.body_mut().with_config().limit(max_reply).lossy_utf8(true).read_to_string().map_err(net_error)?;
    Ok((status, text))
}

/// The real resolver, and its requests: GET with an `Accept` header, redirects followed (doi.org
/// sends each DOI on to its agency), `https` only, the reply's text up to 5 MiB (a record is a
/// few kilobytes; Crossref's with a long reference list some tens).
pub struct HttpFetch;

const MAX_RECORD: u64 = 5 << 20;

impl super::lookup::Fetch for HttpFetch {
    fn get(&self, url: &str, accept: &str, timeout: Duration) -> Result<super::lookup::Reply, NetError> {
        let mut r = configured(AGENT.get(url), timeout, true).header("Accept", accept).call().map_err(net_error)?;
        let status = r.status().as_u16();
        let body = r.body_mut().with_config().limit(MAX_RECORD).lossy_utf8(true).read_to_string().map_err(net_error)?;
        Ok(super::lookup::Reply { status, body })
    }
}

impl super::Resolver for HttpFetch {
    fn resolve(&self, id: &Identifier) -> Result<Resolved, NetError> {
        super::lookup::resolve(self, id)
    }
}

/// The real downloader.
pub struct HttpDownloader;

/// A whole download takes at most this: 300 MiB at 1 MB/s with room to spare.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

impl super::Downloader for HttpDownloader {
    fn download(&self, url: &str, opts: &DownloadOptions, to: &Path) -> Result<Downloaded, NetError> {
        let mut r = configured(AGENT.get(url), DOWNLOAD_TIMEOUT, opts.https_only).call().map_err(net_error)?;
        let status = r.status().as_u16();
        match status {
            200..=299 => {}
            404 | 410 => return Err(NetError::new(NetErrorKind::NotFound, format!("HTTP {status}: nothing at {url}"))),
            500.. => return Err(NetError::new(NetErrorKind::Network, format!("HTTP {status} from {url}"))),
            _ => return Err(NetError::new(NetErrorKind::Rejected, format!("HTTP {status} from {url}"))),
        }
        let too_large = || NetError::new(NetErrorKind::TooLarge, format!("{url} is over {} MiB", opts.max_bytes >> 20));
        if r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok()).is_some_and(|n| n > opts.max_bytes) {
            return Err(too_large());
        }
        let file_name = r.headers().get("content-disposition").and_then(|v| v.to_str().ok()).and_then(super::disposition_file_name);
        let io = |e: std::io::Error| NetError::new(NetErrorKind::Network, format!("{}: {e}", to.display()));
        let mut out = std::fs::File::create(to).map_err(io)?;
        // One byte past the limit tells "exactly the limit" from "over it".
        let mut reader = r.body_mut().with_config().limit(opts.max_bytes + 1).reader();
        let mut buf = vec![0u8; 1 << 16];
        let mut n = 0u64;
        let mut hash = blake3::Hasher::new();
        loop {
            let k = match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(k) => k,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(NetError::new(NetErrorKind::Network, format!("{url}: {e}"))),
            };
            n += k as u64;
            if n > opts.max_bytes {
                return Err(too_large());
            }
            out.write_all(&buf[..k]).map_err(io)?;
            hash.update(&buf[..k]);
        }
        crate::fsio::sync_file(&out).map_err(io)?;
        Ok(Downloaded { bytes: n, hash: format!("{}{}", crate::lock::HASH_PREFIX, hash.finalize().to_hex()), file_name })
    }
}
