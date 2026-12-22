//! The interface's font families: Inter and IBM Plex Mono, and PingFang for Chinese ones on a Mac.
//!
//! Inter comes with Rune. Rune's own monospace is the system's, a different one on each platform,
//! so Plex Mono is registered here from the copy the theme has.
//!
//! Rune draws Han text in a font it falls back to, and on Apple systems it never picks PingFang:
//! the copy the system's own text uses has outlines it can't read (`hvgl`). It took Hiragino
//! Sans GB, whose only bold (W6) is much heavier than Inter's 600. macOS also has PingFang as a
//! font asset with plain CFF outlines (`pingfang`), and a Chinese interface uses that. A Mac
//! without the asset, or with one that can't be read, falls back as before.
//!
//! Only for a Chinese interface: a named family comes before the fallback for the text's own
//! language, and would draw a Japanese title in Chinese forms for everyone else.

use reader_i18n::Language;
use rune::Tx;
use std::sync::atomic::{AtomicUsize, Ordering};

const MONO: &str = "IBM Plex Mono";

/// Plex Mono at 400 and 500, 153 KB each; bolder text takes the 500. Constants, so that the
/// theme's Inter, which Rune already has, isn't built in a second time.
#[cfg(not(target_arch = "wasm32"))]
const PLEX: [&[u8]; 2] = [rune_theme_opencode::FONTS[1], rune_theme_opencode::FONTS[2]];

/// Sans and mono, as `AppSpec::families` takes them. The mono slot's Han text follows the sans
/// one's.
const FAMILIES: [(&str, &str); 4] =
    [("Inter", MONO), ("Inter, PingFang SC", MONO), ("Inter, PingFang TC", MONO), ("Inter, Hiragino Sans", MONO)];

/// The families the window last built starts with, by their place in `FAMILIES`.
static IN_USE: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// The language each window last looked at, and its families now.
    static SEEN: crate::windows::Own<Option<(usize, usize)>> = const { crate::windows::Own::new() };
}

/// The families the interface's language takes, by their place in `FAMILIES`. PingFang is named
/// only once it is registered: Rune would look an unregistered one up itself, and read the whole
/// file into memory (75 MB).
fn wanted() -> usize {
    #[cfg(target_os = "macos")]
    match Language::current().tag() {
        "zh-Hans" if pingfang::simplified() => return 1,
        "zh-Hant" if pingfang::traditional() => return 2,
        // Changed from Chinese since the app started: a font once registered stays the first
        // fallback, and would put Japanese's commas and full stops in the middle of their cells.
        "ja" if pingfang::registered() => return 3,
        _ => {}
    }
    0
}

/// The families to open the window with, registered.
pub fn families() -> (&'static str, &'static str) {
    // The browser's build has it from Rune.
    #[cfg(not(target_arch = "wasm32"))]
    for face in PLEX {
        rune::text::add_static_font(face);
    }
    let i = wanted();
    IN_USE.store(i, Ordering::Relaxed);
    FAMILIES[i]
}

/// The interface's language changed since: its families from the next frame.
pub fn follow_language(window: crate::windows::Id, tx: &mut Tx) {
    let language = Language::all().position(|l| l == Language::current()).unwrap_or(0);
    let seen = SEEN.with(|o| o.with(window, |s| *s));
    if seen.is_some_and(|(l, _)| l == language) {
        return;
    }
    let i = wanted();
    SEEN.with(|o| o.with(window, |s| *s = Some((language, i))));
    if seen.map_or_else(|| IN_USE.load(Ordering::Relaxed), |(_, f)| f) != i {
        tx.set_font_families(FAMILIES[i].0, FAMILIES[i].1);
    }
}

/// macOS's PingFang asset, only the weights the interface uses.
///
/// The file is 78 MB: 24 faces, most of them weights nothing here uses. Rune takes fonts of up to
/// 64 MiB, and reads one outside the system's font folders into memory, which cost 75 MB. So a
/// smaller collection is put together in address space alone: a header written here, then the
/// pages of the file that three faces need (37 MB), mapped and never copied.
#[cfg(target_os = "macos")]
mod pingfang {
    use std::fs::File;
    use std::ops::Range;
    use std::os::fd::AsRawFd;
    use std::path::{Path, PathBuf};
    use std::ptr;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};

    const ASSETS: &str = "/System/Library/AssetsV2";

    pub fn simplified() -> bool {
        static READY: OnceLock<bool> = OnceLock::new();
        *READY.get_or_init(|| register("PingFang SC", ["PingFangSC-Regular", "PingFangSC-Medium", "PingFangSC-Semibold"]))
    }

    pub fn traditional() -> bool {
        static READY: OnceLock<bool> = OnceLock::new();
        *READY.get_or_init(|| register("PingFang TC", ["PingFangTC-Regular", "PingFangTC-Medium", "PingFangTC-Semibold"]))
    }

    static REGISTERED: AtomicBool = AtomicBool::new(false);

    /// Whether either is in Rune's collection now.
    pub fn registered() -> bool {
        REGISTERED.load(Ordering::Relaxed)
    }

    fn register(family: &str, faces: [&str; 3]) -> bool {
        let named = file().and_then(|path| collection(&path, faces)).map(rune::text::add_static_font).unwrap_or_default();
        let ok = named.iter().any(|n| n == family);
        REGISTERED.fetch_or(ok, Ordering::Relaxed);
        tracing::info!("{family}: {}", if ok { "in use" } else { "no copy that can be drawn; Chinese text uses the fallback" });
        ok
    }

    /// The asset's folders are named by the version of macOS's font catalogue and by a hash.
    fn file() -> Option<PathBuf> {
        let catalogues = std::fs::read_dir(ASSETS).ok()?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("com_apple_MobileAsset_Font"));
        let assets = catalogues.filter_map(|c| std::fs::read_dir(c.path()).ok()).flat_map(|d| d.flatten());
        assets.map(|a| a.path().join("AssetData/PingFang.ttc")).find(|p| p.is_file())
    }

    /// `len` bytes of address space, unmapped again unless it is kept.
    struct Space {
        at: *mut u8,
        len: usize,
    }

    impl Space {
        fn new(len: usize) -> Option<Self> {
            // SAFETY: a new private mapping wherever the kernel puts it; nothing else is touched.
            let at = unsafe { libc::mmap(ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0) };
            (at != libc::MAP_FAILED).then_some(Self { at: at.cast(), len })
        }

        /// Puts `from` of `file` at `at`; both start on a page.
        fn map(&mut self, at: usize, file: &File, from: &Range<usize>) -> Option<()> {
            if at.checked_add(from.len())? > self.len {
                return None;
            }
            // SAFETY: the range lies inside this mapping (checked above), which nothing borrows
            // yet, so MAP_FIXED replaces only pages of our own.
            let got = unsafe {
                libc::mmap(self.at.add(at).cast(), from.len(), libc::PROT_READ, libc::MAP_PRIVATE | libc::MAP_FIXED, file.as_raw_fd(), libc::off_t::try_from(from.start).ok()?)
            };
            (got != libc::MAP_FAILED).then_some(())
        }

        /// The whole of it for as long as the app runs, with `header` at its start.
        fn keep(self, header: &[u8]) -> Option<&'static [u8]> {
            if header.len() > self.len {
                return None;
            }
            // SAFETY: the first pages are still the anonymous, writable ones (`map` is only given
            // places after the header). The mapping is never undone (`forget`) or written again.
            // The file behind the rest is on the sealed side of the system: macOS replaces an
            // asset by unlinking it, which leaves a mapping as it was, and never shortens one.
            let all = unsafe {
                ptr::copy_nonoverlapping(header.as_ptr(), self.at, header.len());
                std::slice::from_raw_parts(self.at, self.len)
            };
            std::mem::forget(self);
            Some(all)
        }
    }

    impl Drop for Space {
        fn drop(&mut self) {
            // SAFETY: exactly the mapping made in `new`, which `keep` didn't hand out.
            unsafe { libc::munmap(self.at.cast(), self.len) };
        }
    }

    fn u16_at(b: &[u8], at: usize) -> Option<usize> {
        Some(u16::from_be_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?).into())
    }

    fn u32_at(b: &[u8], at: usize) -> Option<usize> {
        usize::try_from(u32::from_be_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?)).ok()
    }

    fn read(file: &File, at: usize, len: usize) -> Option<Vec<u8>> {
        use std::os::unix::fs::FileExt;
        // A face's directory and its names are a few KB; a file that says otherwise is no font.
        if len > 1 << 20 {
            return None;
        }
        let mut b = vec![0; len];
        file.read_exact_at(&mut b, at as u64).ok()?;
        Some(b)
    }

    /// A face's table directory (its header and 16 bytes a table), as the file has it.
    fn directory(file: &File, at: usize) -> Option<Vec<u8>> {
        let tables = u16_at(&read(file, at, 12)?, 4)?;
        read(file, at, 12 + 16 * tables)
    }

    /// Where each table is, in the directory's order.
    fn tables(directory: &[u8]) -> Option<Vec<Range<usize>>> {
        directory[12..].as_chunks::<16>().0.iter().map(|t| Some(u32_at(t, 8)?..u32_at(t, 8)?.checked_add(u32_at(t, 12)?)?)).collect()
    }

    /// The face's PostScript name (name 6, in UTF-16).
    fn name(file: &File, directory: &[u8]) -> Option<String> {
        let i = directory[12..].as_chunks::<16>().0.iter().position(|t| t.starts_with(b"name"))?;
        let at = tables(directory)?.swap_remove(i);
        let b = read(file, at.start, at.len())?;
        let text = u16_at(&b, 4)?;
        let record = (0..u16_at(&b, 2)?).map(|i| 6 + 12 * i).find(|&r| u16_at(&b, r) == Some(3) && u16_at(&b, r + 6) == Some(6))?;
        let from = text + u16_at(&b, record + 10)?;
        let units: Vec<u16> = b.get(from..from + u16_at(&b, record + 8)?)?.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
        String::from_utf16(&units).ok()
    }

    /// A collection of the faces of `path` with these names.
    fn collection(path: &Path, faces: [&str; 3]) -> Option<&'static [u8]> {
        let file = File::open(path).ok()?;
        let size = usize::try_from(file.metadata().ok()?.len()).ok()?;
        // SAFETY: only asks for a constant.
        let page = usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).ok()?;

        let start = read(&file, 0, 12)?;
        let count = u32_at(&start, 8).filter(|_| start.starts_with(b"ttcf"))?;
        let offsets = read(&file, 12, count.checked_mul(4)?)?;
        let all: Vec<Vec<u8>> = (0..count).map(|i| directory(&file, u32_at(&offsets, 4 * i)?)).collect::<Option<_>>()?;
        let mut directories: Vec<Vec<u8>> = faces.iter().map(|f| all.iter().find(|d| name(&file, d).as_deref() == Some(*f)).cloned()).collect::<Option<_>>()?;

        // The pages those faces' tables are on, joined where they touch.
        let mut needed: Vec<Range<usize>> = directories.iter().map(|d| tables(d)).collect::<Option<Vec<_>>>()?.into_iter().flatten().filter(|t| !t.is_empty()).collect();
        if needed.iter().any(|t| t.end > size) {
            return None;
        }
        needed.sort_by_key(|t| t.start);
        let mut runs: Vec<Range<usize>> = Vec::new();
        for t in needed {
            let (from, to) = (t.start / page * page, t.end.next_multiple_of(page));
            match runs.last_mut() {
                Some(run) if from <= run.end => run.end = run.end.max(to),
                _ => runs.push(from..to),
            }
        }

        // The header: the collection's own, then each face's directory, pointing at the tables'
        // new places. Every place moves by whole pages, so the tables stay aligned.
        let head = 12 + 4 * faces.len();
        let first = (head + directories.iter().map(Vec::len).sum::<usize>()).next_multiple_of(page);
        let mut places = Vec::new();
        let mut end = first;
        for run in &runs {
            places.push(end);
            end = end.checked_add(run.len())?;
        }
        let mut header = b"ttcf\0\x01\0\0".to_vec();
        header.extend(u32::try_from(faces.len()).ok()?.to_be_bytes());
        let mut at = head;
        for d in &directories {
            header.extend(u32::try_from(at).ok()?.to_be_bytes());
            at += d.len();
        }
        for d in &mut directories {
            for (i, t) in tables(d)?.into_iter().enumerate() {
                let moved = runs.iter().zip(&places).find(|(run, _)| run.contains(&t.start)).map_or(0, |(run, place)| place + (t.start - run.start));
                d[12 + 16 * i + 8..][..4].copy_from_slice(&u32::try_from(moved).ok()?.to_be_bytes());
            }
            header.extend_from_slice(d);
        }

        let mut space = Space::new(end)?;
        for (run, place) in runs.iter().zip(places) {
            space.map(place, &file, run)?;
        }
        space.keep(&header)
    }
}
