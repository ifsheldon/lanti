//! How the C allocator is set up at start: glibc's only. Shared with the CLI (`#[path]`).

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
