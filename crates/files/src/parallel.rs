//! The same thing done for each of a list, on several threads.

use std::sync::atomic::{AtomicUsize, Ordering};

/// `f` over `items` on as many threads as there are cores (16 at most; one for a few items),
/// results in order: for work that computes. For work that waits for the disk, [`at_once`].
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get).min(16).min(items.len().div_ceil(32));
    // Small batches: cheap to hand out, and the last thread isn't left with a long tail.
    spread(items, threads, 16, f)
}

/// How many files are written at once. A write is a wait for the disk to say it has it, not work
/// for a core, so more of them than there are cores: 3,000 small files took 10 s one after
/// another and 1.2 s sixteen at a time (NVMe).
const AT_ONCE: usize = 16;

/// `f` over `items`, up to [`AT_ONCE`] at a time, results in order: for work that waits for the
/// disk (each writes and syncs files of its own). For work that computes, [`par_map`].
pub fn at_once<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    spread(items, AT_ONCE.min(items.len()), 1, f)
}

/// `f` over `items` on `threads` threads, each taking `batch` of them at a time; results in order.
fn spread<T: Sync, R: Send>(items: &[T], threads: usize, batch: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if threads <= 1 {
        return items.iter().map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let mut out: Vec<Option<R>> = Vec::from_fn(items.len(), |_| None);
    let chunks: Vec<Vec<(usize, R)>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut got = Vec::new();
                    loop {
                        let start = next.fetch_add(batch, Ordering::Relaxed);
                        if start >= items.len() {
                            break;
                        }
                        for (i, it) in items.iter().enumerate().skip(start).take(batch) {
                            got.push((i, f(it)));
                        }
                    }
                    got
                })
            })
            .collect();
        // A worker's panic goes on here: its results missing, the list would be out of step.
        handles.into_iter().map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p))).collect()
    });
    for (i, r) in chunks.into_iter().flatten() {
        out[i] = Some(r);
    }
    // Every index was handed to a worker, and every worker finished: none is left `None`.
    out.into_iter().flatten().collect()
}
