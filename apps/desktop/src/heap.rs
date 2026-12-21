//! How the allocator is set up: glibc's at start, macOS's by the build. Shared with the CLI
//! (`#[path]`).

/// Keep blocks of 4 MiB and more out of glibc's arenas, before any thread starts.
///
/// glibc gives such blocks their own mapping, but each time one is freed it raises that limit to
/// the block's size, up to 32 MiB. After that, decoded images and page bitmaps come from the
/// arenas (one per render thread) and stay there once freed, scattered too thinly for
/// `malloc_trim` to give back. A fixed limit returns them when freed. 4 MiB keeps the 1 MiB tiles
/// in the arenas: a 256 KiB limit used as little memory but made tiles 28% slower to draw.
///
/// Measured on aarch64 Linux, software rendering, the 5,000-item library (medians of 9): after ten
/// papers opened and closed, resident memory 274 -> 147 MB; after one paper closed 174 -> 131 MB;
/// peak 409 -> 321 MB. Start to table, first page, tile and frame times unchanged. CLI `render`
/// at 144 dpi of a 93-page manual: peak 239 -> 211 MB; of a 30-page paper 425 -> 272 MB; time
/// unchanged or shorter.
///
/// Alternatives tried: a limit on the number of arenas returns as much but makes the library scan
/// slower (`arena_max` 2: 56 -> 343 ms; 8: 74 ms); mimalloc and snmalloc hold 1.3-4x more; jemalloc
/// with background purging holds 30% more after the ten papers, is a C build, and has no MSVC build.
pub fn tune() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: sets one of glibc's malloc parameters; takes no pointers.
    #[allow(unsafe_code)]
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 4 << 20);
    }
}

/// macOS: blocks of `LIMIT` and more get their own mapping, as `tune` has glibc do, and go back to
/// the system when freed. Its malloc keeps them, and `malloc_zone_pressure_relief`, which used to
/// make it let go (`ocr::trim_heap`), gives nothing back on macOS 27.
///
/// Measured on an M3 Max, the 5,000-item library, ten papers opened, paged through and closed:
/// the heap's dirty memory after 84 -> 67 MB, the peak 956 -> 769 MB. A limit of 32 KiB took off
/// 5 MB more, for a system call on many more blocks.
///
/// Each binary names it as its global allocator (`main.rs`).
#[cfg(target_os = "macos")]
pub mod mapped {
    use std::alloc::{GlobalAlloc, Layout, System};

    const LIMIT: usize = 256 << 10;
    /// Mappings start on a page: 4 KiB on Intel, 16 KiB on Apple silicon.
    const PAGE: usize = 4 << 10;

    pub struct Mapped;

    /// Decided from the layout alone, so a block is freed the way it was made.
    fn mapped(l: Layout) -> bool {
        l.size() >= LIMIT && l.align() <= PAGE
    }

    // SAFETY: each block comes from `System` or from a mapping of its own of `l.size()` bytes
    // (zeroed, page-aligned), and `mapped` gives the same answer when it is freed or resized.
    #[allow(unsafe_code)]
    unsafe impl GlobalAlloc for Mapped {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            if !mapped(l) {
                // SAFETY: the caller's layout, passed on.
                return unsafe { System.alloc(l) };
            }
            // SAFETY: a new anonymous mapping; nothing existing is touched.
            let p = unsafe { libc::mmap(std::ptr::null_mut(), l.size(), libc::PROT_READ | libc::PROT_WRITE, libc::MAP_ANON | libc::MAP_PRIVATE, -1, 0) };
            if p == libc::MAP_FAILED { std::ptr::null_mut() } else { p.cast() }
        }

        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            // SAFETY: the caller's layout, passed on; a new mapping is zeroed.
            unsafe { if mapped(l) { self.alloc(l) } else { System.alloc_zeroed(l) } }
        }

        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            // SAFETY: `p` was made by `alloc` with this layout, so by the same branch.
            unsafe {
                if mapped(l) {
                    libc::munmap(p.cast(), l.size());
                } else {
                    System.dealloc(p, l);
                }
            }
        }

        unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
            // SAFETY: the caller guarantees `size` is valid for this alignment.
            let to = unsafe { Layout::from_size_align_unchecked(size, l.align()) };
            if !mapped(l) && !mapped(to) {
                // SAFETY: the caller's arguments, passed on; the block is `System`'s and stays so.
                return unsafe { System.realloc(p, l, size) };
            }
            // SAFETY: a new block of `size`, the bytes both hold copied, the old one freed.
            unsafe {
                let q = self.alloc(to);
                if !q.is_null() {
                    std::ptr::copy_nonoverlapping(p, q, l.size().min(size));
                    self.dealloc(p, l);
                }
                q
            }
        }
    }
}
