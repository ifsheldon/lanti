//! eSCL scanners found over DNS-SD (`_uscan._tcp`), and on Linux the USB ones ipp-usb exposes
//! at `localhost:60000`. On Windows and macOS the system browses (`dnssd_windows`,
//! `dnssd_macos`): its DNS Client service or mDNSResponder sends and hears the multicast for
//! every app, so this process listens on nothing and no firewall asks. Our own responder, bound
//! to UDP 5353 on every interface, made Windows Firewall ask whether Lantai may accept
//! connections. Elsewhere that responder still runs, only while `discover` does.

use super::http::Url;
use crate::{Cancel, Connection, DeviceId, DeviceInfo, Result};
use std::collections::{HashMap, HashSet};
use std::net::Ipv4Addr;
use std::time::Duration;
#[cfg(not(any(windows, target_os = "macos")))]
use crate::{Error, ErrorKind};
#[cfg(not(any(windows, target_os = "macos")))]
use std::time::Instant;

/// A scanner's announcement, resolved: its instance name as people read it (without the service
/// type), its host's name, its IPv4 addresses, port and TXT (keys in lower case).
pub(super) struct Found {
    pub instance: String,
    pub host: String,
    pub v4: Vec<Ipv4Addr>,
    pub port: u16,
    pub txt: HashMap<String, String>,
}

pub(crate) fn discover(timeout: Duration, cancel: &Cancel, found: &mut dyn FnMut(DeviceInfo)) -> Result<()> {
    #[cfg(target_os = "linux")]
    if let Some(d) = ipp_usb() {
        found(d);
    }
    let mut seen = HashSet::new();
    let mut add = |f: Found| {
        if let Some(d) = info(&f)
            && seen.insert(d.id.clone())
        {
            found(d);
        }
    };
    #[cfg(windows)]
    let r = super::dnssd_windows::browse(timeout, cancel, &mut add);
    #[cfg(target_os = "macos")]
    let r = super::dnssd_macos::browse(timeout, cancel, &mut add);
    #[cfg(not(any(windows, target_os = "macos")))]
    let r = responder(timeout, cancel, &mut add);
    r
}

/// Our own mDNS responder (`mdns-sd`), browsing while discovery runs.
#[cfg(not(any(windows, target_os = "macos")))]
fn responder(timeout: Duration, cancel: &Cancel, found: &mut dyn FnMut(Found)) -> Result<()> {
    let end = Instant::now() + timeout;
    let daemon = mdns_sd::ServiceDaemon::new().map_err(|e| Error::new(ErrorKind::Io, format!("DNS-SD: {e}")))?;
    let rx = daemon.browse("_uscan._tcp.local.").map_err(|e| Error::new(ErrorKind::Io, format!("DNS-SD: {e}")))?;
    while !cancel.is_cancelled() {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        match rx.recv_timeout(left.min(Duration::from_millis(100))) {
            Ok(mdns_sd::ServiceEvent::ServiceResolved(s)) => {
                let instance = mdns_sd::instance_name_unescaped(&s.fullname);
                let instance = instance.strip_suffix("._uscan._tcp.local.").unwrap_or(&instance).to_string();
                let txt = ["rs", "ty", "uuid"].into_iter().filter_map(|k| s.get_property_val_str(k).map(|v| (k.to_string(), v.to_string()))).collect();
                found(Found { instance, host: s.host.clone(), v4: s.get_addresses_v4().into_iter().collect(), port: s.port, txt });
            }
            Ok(_) | Err(mdns_sd::RecvTimeoutError::Timeout) => {}
            Err(mdns_sd::RecvTimeoutError::Disconnected) => break,
        }
    }
    let _ = daemon.shutdown();
    Ok(())
}

/// An address a scanner on the network may announce: not this machine's own (loopback: a
/// network announcement naming it would make a call to a local service look like a scanner),
/// nor link-local (`169.254.169.254`, a cloud's metadata service), unspecified or multicast.
/// ipp-usb's USB scanners at `localhost` are found by asking it directly (`ipp_usb`).
fn announceable(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(a) => !(a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_multicast() || a.is_broadcast()),
        std::net::IpAddr::V6(a) => !(a.is_loopback() || a.is_unspecified() || a.is_multicast() || (a.segments()[0] & 0xffc0) == 0xfe80),
    }
}

fn info(f: &Found) -> Option<DeviceInfo> {
    let mut v4: Vec<_> = f.v4.iter().copied().filter(|a| announceable(std::net::IpAddr::V4(*a))).collect();
    v4.sort();
    let host = match v4.first() {
        Some(a) => a.to_string(),
        // No address of its own: only a name that isn't this machine.
        None if f.v4.is_empty() => f.host.trim_end_matches('.').to_string(),
        None => return None,
    };
    if host.is_empty() || host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| !announceable(ip)) {
        return None;
    }
    let txt = |k: &str| f.txt.get(k).map(String::as_str);
    let rs = txt("rs").unwrap_or("eSCL").trim_matches('/');
    let url = Url { host: host.clone(), port: f.port, path: if rs.is_empty() { String::new() } else { format!("/{rs}") } };
    // Its path (TXT `rs`) goes into every request: only a path, nothing that breaks one apart.
    if !super::http::path_ok(&url.path) {
        return None;
    }
    let name = txt("ty").filter(|t| !t.is_empty()).unwrap_or(&f.instance).to_string();
    let uuid = txt("uuid").filter(|u| !u.is_empty()).map(str::to_string);
    Some(DeviceInfo { id: DeviceId::new("escl", &url.to_url()), name, connection: Connection::Network, uuid, address: Some(host) })
}

/// ipp-usb's first device, when it runs (a refused connection says no at once).
#[cfg(target_os = "linux")]
fn ipp_usb() -> Option<DeviceInfo> {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 60000));
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(100)).ok()?;
    let mut d = super::probe("http://127.0.0.1:60000/eSCL").ok()?;
    d.connection = Connection::Usb;
    Some(d)
}
