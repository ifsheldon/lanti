//! The main thread's run loop, which ImageCaptureCore needs.
//!
//! ICA delivers its delegate callbacks on the main thread's run loop and nowhere else. On the
//! M5 (macOS 26.7), a browser started on a thread running its own run loop heard nothing, even
//! in ICA's own `ICRunLoopMode`, and so did one with the main thread in `dispatch_main`. So
//! every ICA call is made on the main thread, through the main queue, which the main run loop
//! drains. A caller on another thread waits for the answer, and a caller on the main thread runs
//! the loop itself while it waits. The main thread must be running its run loop: the app's AppKit
//! loop does, and [`crate::main_loop`] does for the CLI.

use std::ffi::c_void;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: *const c_void;
    fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, return_after_source_handled: u8) -> i32;
}

// libdispatch, in libSystem. `dispatch_get_main_queue()` is a macro for `&_dispatch_main_q`.
unsafe extern "C" {
    static _dispatch_main_q: u8;
    fn dispatch_async_f(queue: *const c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
}

type Job = Box<dyn FnOnce() + Send>;

pub(crate) fn on_main_thread() -> bool {
    MainThreadMarker::new().is_some()
}

/// Run `f` on the main thread, later (at once is never: even from the main thread it waits
/// for the run loop, so a callback never runs inside another).
pub(crate) fn post(f: impl FnOnce() + Send + 'static) {
    extern "C" fn run(ctx: *mut c_void) {
        // SAFETY: ctx is the Box<Job> leaked below, handed over exactly once.
        let f = unsafe { Box::from_raw(ctx.cast::<Job>()) };
        // A panic must not unwind into libdispatch.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    }
    let job: Box<Job> = Box::new(Box::new(f));
    // SAFETY: the main queue lives for the process; run takes the box back.
    unsafe { dispatch_async_f((&raw const _dispatch_main_q).cast(), Box::into_raw(job).cast(), run) };
    // A main thread parked in `run` starts running its loop now.
    if let Some(r) = RUNNER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        r.0.lock().unwrap_or_else(|e| e.into_inner()).pump = true;
        r.1.notify_all();
    }
}

/// What the main thread parked in `run` waits for: work on the main queue, or the end.
#[derive(Default)]
struct Wake {
    pump: bool,
    done: bool,
}

type Runner = Arc<(Mutex<Wake>, Condvar)>;

static RUNNER: Mutex<Option<Runner>> = Mutex::new(None);

/// Run the main thread's loop for up to `d` (the caller is the main thread).
fn pump(d: Duration) {
    // SAFETY: called on the main thread; the default mode always has the main queue in it.
    unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, d.as_secs_f64(), 1) };
}

/// Wait until `ready` gives an answer from the state in `m` (re-checked whenever `cv` is
/// notified), or until `deadline`. Runs the main loop meanwhile when called on the main thread.
pub(crate) fn wait<T, R>(m: &Mutex<T>, cv: &Condvar, deadline: Instant, mut ready: impl FnMut(&mut T) -> Option<R>) -> Option<R> {
    let main = on_main_thread();
    let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(r) = ready(&mut g) {
            return Some(r);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        if main {
            drop(g);
            pump(left.min(Duration::from_millis(50)));
            g = m.lock().unwrap_or_else(|e| e.into_inner());
        } else {
            g = cv.wait_timeout(g, left.min(Duration::from_millis(250))).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

/// Run `f` on the main thread and wait for its answer: `None` when the main thread doesn't run
/// it within `timeout` (its run loop isn't running).
pub(crate) fn call<R: Send + 'static>(timeout: Duration, f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
    if on_main_thread() {
        return Some(f());
    }
    let slot = Arc::new((Mutex::new(None), Condvar::new()));
    let s = slot.clone();
    post(move || {
        let r = f();
        *s.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
        s.1.notify_all();
    });
    wait(&slot.0, &slot.1, Instant::now() + timeout, |r| r.take())
}

/// Run `f` with the main thread there to run its loop for ImageCaptureCore: called on the main
/// thread, `f` runs on a thread of its own (with the main thread's 8 MB stack) while the main
/// thread waits. The main thread starts running its run loop only when ICA work is posted to it,
/// so a run that never scans never enters the run loop: the first `CFRunLoopRunInMode` on the
/// main thread took about 400 ms whatever its timeout or a `CFRunLoopWakeUp` (M5, macOS 26.7),
/// which every `lantai mcp` and `batch` would otherwise have paid on exit. Elsewhere it just
/// calls `f`.
pub fn run<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    if !on_main_thread() {
        return f();
    }
    let runner: Runner = Arc::default();
    *RUNNER.lock().unwrap_or_else(|e| e.into_inner()) = Some(runner.clone());
    let out = std::thread::scope(|s| {
        let r = runner.clone();
        let h = std::thread::Builder::new()
            .name("main".into())
            .stack_size(8 << 20)
            .spawn_scoped(s, move || {
                // Wake the main thread whatever way `f` ends.
                struct End(Runner);
                impl Drop for End {
                    fn drop(&mut self) {
                        let pumping = {
                            let mut w = self.0.0.lock().unwrap_or_else(|e| e.into_inner());
                            w.done = true;
                            w.pump
                        };
                        self.0.1.notify_all();
                        if pumping {
                            // Work on the main queue wakes its run loop.
                            post(|| ());
                        }
                    }
                }
                let _end = End(r);
                f()
            })
            .expect("a thread for the program while the main thread runs ImageCaptureCore's loop");
        loop {
            let mut w = runner.0.lock().unwrap_or_else(|e| e.into_inner());
            while !w.done && !w.pump {
                w = runner.1.wait(w).unwrap_or_else(|e| e.into_inner());
            }
            if w.done {
                break;
            }
            drop(w);
            pump(Duration::from_millis(250));
        }
        h.join()
    });
    *RUNNER.lock().unwrap_or_else(|e| e.into_inner()) = None;
    out.unwrap_or_else(|p| std::panic::resume_unwind(p))
}
