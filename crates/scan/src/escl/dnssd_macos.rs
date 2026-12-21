//! eSCL announcements through Bonjour (dns_sd in libSystem: `DNSServiceBrowse`,
//! `DNSServiceResolve`, `DNSServiceGetAddrInfo`), which asks mDNSResponder over its socket:
//! mDNSResponder sends and hears the multicast, so this process binds no socket and the firewall
//! asks nothing. Every reply comes on this thread, in `DNSServiceProcessResult`.

use super::mdns::Found;
use crate::{Cancel, Error, ErrorKind, Result};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// macOS keeps this program off the local network (the person said no when it asked): what the
/// last browse heard, for a list that stays empty to say why (`crate::network_refused`).
static REFUSED: AtomicBool = AtomicBool::new(false);
/// `kDNSServiceErr_PolicyDenied`.
const POLICY_DENIED: i32 = -65570;

pub(super) fn refused() -> bool {
    REFUSED.load(Ordering::Relaxed)
}

type ServiceRef = *mut c_void;
type BrowseReply = unsafe extern "C" fn(ServiceRef, u32, u32, i32, *const c_char, *const c_char, *const c_char, *mut c_void);
type ResolveReply = unsafe extern "C" fn(ServiceRef, u32, u32, i32, *const c_char, *const c_char, u16, u16, *const u8, *mut c_void);
type AddrReply = unsafe extern "C" fn(ServiceRef, u32, u32, i32, *const c_char, *const libc::sockaddr, u32, *mut c_void);

unsafe extern "C" {
    fn DNSServiceBrowse(sd: *mut ServiceRef, flags: u32, interface: u32, regtype: *const c_char, domain: *const c_char, reply: BrowseReply, context: *mut c_void) -> i32;
    fn DNSServiceResolve(sd: *mut ServiceRef, flags: u32, interface: u32, name: *const c_char, regtype: *const c_char, domain: *const c_char, reply: ResolveReply, context: *mut c_void) -> i32;
    fn DNSServiceGetAddrInfo(sd: *mut ServiceRef, flags: u32, interface: u32, protocol: u32, hostname: *const c_char, reply: AddrReply, context: *mut c_void) -> i32;
    fn DNSServiceRefSockFD(sd: ServiceRef) -> c_int;
    fn DNSServiceProcessResult(sd: ServiceRef) -> i32;
    fn DNSServiceRefDeallocate(sd: ServiceRef);
}

/// `kDNSServiceFlagsMoreComing`: more replies follow at once (a host's other addresses).
const MORE: u32 = 0x1;
/// `kDNSServiceFlagsAdd`: a service or an address came (not went).
const ADD: u32 = 0x2;
/// `kDNSServiceProtocol_IPv4`.
const IPV4: u32 = 0x1;

enum Event {
    Added { name: CString, regtype: CString, domain: CString, interface: u32 },
    Resolved { sd: ServiceRef, host: CString, port: u16, txt: HashMap<String, String> },
    /// One of the host's addresses (none when the lookup answered without one); `last` when no
    /// more follow at once.
    Address { sd: ServiceRef, ip: Option<Ipv4Addr>, last: bool },
}

enum Asking {
    Browse,
    Resolve(String),
    Address(Found),
}

pub(super) fn browse(timeout: Duration, cancel: &Cancel, found: &mut dyn FnMut(Found)) -> Result<()> {
    REFUSED.store(false, Ordering::Relaxed);
    let end = Instant::now() + timeout;
    // The replies' queue: they come only inside DNSServiceProcessResult, on this thread.
    let events = RefCell::new(Vec::new());
    let ctx = (&events as *const RefCell<Vec<Event>>).cast_mut().cast::<c_void>();
    let mut sd: ServiceRef = std::ptr::null_mut();
    // SAFETY: `events` outlives every ref, all deallocated before it goes.
    let err = unsafe { DNSServiceBrowse(&mut sd, 0, 0, c"_uscan._tcp".as_ptr(), c"local.".as_ptr(), browsed, ctx) };
    if err != 0 {
        REFUSED.store(err == POLICY_DENIED, Ordering::Relaxed);
        return Err(Error::new(ErrorKind::Io, format!("DNS-SD: DNSServiceBrowse failed ({err})")));
    }
    let mut asking: Vec<(ServiceRef, Asking)> = vec![(sd, Asking::Browse)];
    let mut named = HashSet::new();
    while !cancel.is_cancelled() {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let mut fds: Vec<libc::pollfd> = asking.iter().map(|(sd, _)| libc::pollfd { fd: unsafe { DNSServiceRefSockFD(*sd) }, events: libc::POLLIN, revents: 0 }).collect();
        let ms = left.min(Duration::from_millis(100)).as_millis() as c_int;
        // SAFETY: `fds` is as long as it says.
        if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, ms) } <= 0 {
            continue;
        }
        for (i, fd) in fds.iter().enumerate() {
            if fd.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
                // SAFETY: a live ref; its replies go to `events`.
                unsafe { DNSServiceProcessResult(asking[i].0) };
            }
        }
        for e in events.borrow_mut().drain(..).collect::<Vec<_>>() {
            match e {
                Event::Added { name, regtype, domain, interface } => {
                    let instance = name.to_string_lossy().into_owned();
                    if !named.insert(instance.clone()) {
                        continue;
                    }
                    let mut r: ServiceRef = std::ptr::null_mut();
                    // SAFETY: as for the browse.
                    if unsafe { DNSServiceResolve(&mut r, 0, interface, name.as_ptr(), regtype.as_ptr(), domain.as_ptr(), resolved, ctx) } == 0 {
                        asking.push((r, Asking::Resolve(instance)));
                    }
                }
                Event::Resolved { sd, host, port, txt } => {
                    let Some(i) = asking.iter().position(|(s, _)| *s == sd) else { continue };
                    let (_, Asking::Resolve(instance)) = asking.swap_remove(i) else { continue };
                    // SAFETY: the resolve's ref, answered and not used again.
                    unsafe { DNSServiceRefDeallocate(sd) };
                    let f = Found { instance, host: host.to_string_lossy().into_owned(), v4: Vec::new(), port, txt };
                    let mut a: ServiceRef = std::ptr::null_mut();
                    // SAFETY: as for the browse.
                    if unsafe { DNSServiceGetAddrInfo(&mut a, 0, 0, IPV4, host.as_ptr(), addressed, ctx) } == 0 {
                        asking.push((a, Asking::Address(f)));
                    } else {
                        found(f);
                    }
                }
                Event::Address { sd, ip, last } => {
                    let Some(i) = asking.iter().position(|(s, _)| *s == sd) else { continue };
                    if let (_, Asking::Address(f)) = &mut asking[i] {
                        f.v4.extend(ip);
                    }
                    // Every address the host has (a scanner on this Mac: loopback first), then
                    // the lookup's done.
                    if !last {
                        continue;
                    }
                    let (_, Asking::Address(f)) = asking.swap_remove(i) else { continue };
                    // SAFETY: the address lookup's ref, answered and not used again.
                    unsafe { DNSServiceRefDeallocate(sd) };
                    found(f);
                }
            }
        }
    }
    for (sd, _) in asking {
        // SAFETY: every ref still open, none used after.
        unsafe { DNSServiceRefDeallocate(sd) };
    }
    Ok(())
}

/// SAFETY (the replies): `context` is `browse`'s queue, alive while its refs are.
unsafe fn queue<'a>(context: *mut c_void) -> &'a RefCell<Vec<Event>> {
    unsafe { &*context.cast::<RefCell<Vec<Event>>>() }
}

unsafe extern "C" fn browsed(_: ServiceRef, flags: u32, interface: u32, err: i32, name: *const c_char, regtype: *const c_char, domain: *const c_char, context: *mut c_void) {
    // Also taken back: allowed meanwhile, the browse goes on and answers.
    REFUSED.store(err == POLICY_DENIED, Ordering::Relaxed);
    if err != 0 || flags & ADD == 0 || name.is_null() || regtype.is_null() || domain.is_null() {
        return;
    }
    let (name, regtype, domain) = unsafe { (CStr::from_ptr(name).to_owned(), CStr::from_ptr(regtype).to_owned(), CStr::from_ptr(domain).to_owned()) };
    unsafe { queue(context) }.borrow_mut().push(Event::Added { name, regtype, domain, interface });
}

unsafe extern "C" fn resolved(sd: ServiceRef, _: u32, _: u32, err: i32, _: *const c_char, host: *const c_char, port: u16, txt_len: u16, txt: *const u8, context: *mut c_void) {
    if err != 0 || host.is_null() {
        return;
    }
    let host = unsafe { CStr::from_ptr(host) }.to_owned();
    let record = if txt.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(txt, txt_len as usize) } };
    unsafe { queue(context) }.borrow_mut().push(Event::Resolved { sd, host, port: u16::from_be(port), txt: parse_txt(record) });
}

unsafe extern "C" fn addressed(sd: ServiceRef, flags: u32, _: u32, err: i32, _: *const c_char, address: *const libc::sockaddr, _: u32, context: *mut c_void) {
    let v4 = err == 0 && flags & ADD != 0 && !address.is_null() && c_int::from(unsafe { (*address).sa_family }) == libc::AF_INET;
    let ip = v4.then(|| Ipv4Addr::from(u32::from_be(unsafe { &*address.cast::<libc::sockaddr_in>() }.sin_addr.s_addr)));
    unsafe { queue(context) }.borrow_mut().push(Event::Address { sd, ip, last: flags & MORE == 0 });
}

/// A TXT record's `key=value` strings, each after its length byte (keys in lower case).
fn parse_txt(mut b: &[u8]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    while let Some((&n, rest)) = b.split_first() {
        let (entry, next) = rest.split_at((n as usize).min(rest.len()));
        let (k, v) = match entry.iter().position(|c| *c == b'=') {
            Some(i) => (&entry[..i], &entry[i + 1..]),
            None => (entry, &[][..]),
        };
        if !k.is_empty() {
            out.insert(String::from_utf8_lossy(k).to_ascii_lowercase(), String::from_utf8_lossy(v).into_owned());
        }
        b = next;
    }
    out
}
