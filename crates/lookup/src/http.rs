//! HTTPS through `ureq` with rustls, the client and TLS provider reader-ops already links for
//! form submits (one HTTP stack in the binary). No cookies, the generic User-Agent, timeouts
//! on every phase, and limits on every body read.

use super::{Address, DownloadOptions, Downloaded, NetError, NetErrorKind, Resolved};
use crate::ids::Identifier;
use std::io::{Read, Write};
use std::net::IpAddr;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;
use reader_core::url::{SubmitUrlError, check_submit_url};
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{ConnectionDetails, Connector, DefaultConnector, NextTimeout};

/// The generic User-Agent every request carries: what the client is, nothing about the person,
/// the machine or the project.
const USER_AGENT: &str = concat!("lanti-library/", env!("CARGO_PKG_VERSION"));

/// Connecting (DNS, TCP, TLS) takes at most this.
const CONNECT: Duration = Duration::from_secs(15);

/// One agent for the process, so its pool of kept-alive connections is shared: a command's or
/// the app's requests to one host (a batch of DOIs to doi.org and Crossref, arXiv's records and
/// PDFs) reuse the connection instead of a DNS lookup, TCP and TLS handshake each. An agent per
/// request had a pool of its own, thrown away with it: three downloads from one host were three
/// connections, now one. ureq keeps at most 3 idle connections a host, for 15 s.
static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| config().into());

fn config() -> ureq::config::Config {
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
}

/// The same, but nothing on this computer or its network is asked: for an address that other
/// people wrote, and for where one on the open network leads.
static OPEN: LazyLock<ureq::Agent> = LazyLock::new(|| ureq::Agent::with_parts(config(), Proxied.chain(DefaultConnector::default()), OpenResolver(DefaultResolver::default())));

/// Leaves out the addresses of this computer and its network. `ureq` connects to the very ones
/// returned, so a name that gives a public address when asked and a private one later gets
/// nowhere either. The person's own proxy is asked for here too, and is on this computer as a rule.
#[derive(Debug)]
struct OpenResolver(DefaultResolver);

/// Every address of this host is on this computer or its network.
#[derive(Debug)]
struct Private(String);

impl std::fmt::Display for Private {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} is on this computer or its network", self.0)
    }
}

impl std::error::Error for Private {}

fn private(uri: &Uri) -> ureq::Error {
    ureq::Error::Other(Box::new(Private(uri.host().unwrap_or_default().to_string())))
}

/// Behind an HTTP proxy it is the proxy that looks names up, so what an address says of itself is
/// all there is to go by: `127.0.0.1`, `localhost`, `nas.local`.
#[derive(Debug)]
struct Proxied;

impl Connector for Proxied {
    type Out = ();

    fn connect(&self, details: &ConnectionDetails, _: Option<()>) -> Result<Option<()>, ureq::Error> {
        let uri = details.uri;
        let here = || matches!(check_submit_url(&format!("https://{}/", uri.host().unwrap_or_default())), Err(SubmitUrlError::PrivateAddress { .. }));
        // Without addresses the proxy is left to find them.
        if details.addrs.is_empty() && here() { Err(private(uri)) } else { Ok(None) }
    }
}

impl Resolver for OpenResolver {
    fn resolve(&self, uri: &Uri, config: &ureq::config::Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let all = self.0.resolve(uri, config, timeout)?;
        if config.proxy().is_some_and(|p| p.uri() == uri) {
            return Ok(all);
        }
        let mut open = self.empty();
        for a in all.iter().filter(|a| !is_private(a.ip())) {
            open.push(*a);
        }
        if open.is_empty() { Err(private(uri)) } else { Ok(open) }
    }
}

/// 198.18.0.0/15, kept for measuring networks, is what a proxy such as Clash answers for every
/// name in its "fake IP" mode: it stands for the open network there.
fn is_private(ip: IpAddr) -> bool {
    let fake = matches!(ip, IpAddr::V4(v4) if v4.octets()[0] == 198 && v4.octets()[1] & 0xfe == 18);
    !fake && reader_core::url::is_blocked_ip(ip)
}

/// A request on the shared agent with what differs per call: the whole call's time limit, and
/// whether a plain `http` URL (or a redirect to one) is refused.
fn configured<B>(r: ureq::RequestBuilder<B>, global: Duration, https_only: bool) -> ureq::RequestBuilder<B> {
    r.config().https_only(https_only).timeout_global(Some(global)).build()
}

fn net_error(e: ureq::Error) -> NetError {
    let kind = match e {
        ureq::Error::BodyExceedsLimit(_) => NetErrorKind::TooLarge,
        ureq::Error::RequireHttpsOnly(_) | ureq::Error::BadUri(_) | ureq::Error::TooManyRedirects | ureq::Error::RedirectFailed => NetErrorKind::Rejected,
        ureq::Error::Other(ref why) if why.is::<Private>() => return NetError::new(NetErrorKind::Rejected, why.to_string()),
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
        let get = |agent: &ureq::Agent| configured(agent.get(url), DOWNLOAD_TIMEOUT, opts.from.https_only()).call();
        let mut r = match opts.from {
            Address::Ours => get(&AGENT),
            Address::Listed => get(&OPEN),
            // Its own host may be on the person's network, for they said so; another it leads to
            // may not.
            Address::Given => match get(&OPEN) {
                Err(ureq::Error::Other(why)) if why.downcast_ref::<Private>().is_some_and(|p| url.parse::<Uri>().is_ok_and(|u| u.host() == Some(p.0.as_str()))) => get(&AGENT),
                r => r,
            },
        }
        .map_err(net_error)?;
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
        let file_name = r.headers().get("content-disposition").and_then(|v| v.to_str().ok()).and_then(disposition_file_name);
        let mut out = std::fs::File::create(to).map_err(NetError::disk)?;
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
            out.write_all(&buf[..k]).map_err(NetError::disk)?;
            hash.update(&buf[..k]);
        }
        reader_core::private::sync_file(&out).map_err(NetError::disk)?;
        Ok(Downloaded { bytes: n, hash: hash.finalize(), file_name })
    }
}

/// `filename="…"` (or `filename=…`) in a `Content-Disposition` header, its last path part.
fn disposition_file_name(header: &str) -> Option<String> {
    let at = header.to_ascii_lowercase().find("filename=")?;
    // Lowercasing ASCII keeps every byte where it was: `at` is a place in `header` too.
    let v = header.get(at + 9..)?.trim_start();
    let name = match v.strip_prefix('"') {
        Some(q) => q.split('"').next()?,
        None => v.split(';').next()?.trim(),
    };
    let name = name.rsplit(['/', '\\']).next()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}
