//! The app's log: started first thing in `main`, with the debug switch
//! and the days lines are kept, which Settings shows (`[logs]` in the settings file), and the file
//! Settings reveals.

use crate::brand;

/// The debug switch in the settings file; on until the owner says otherwise.
const DEBUG: &str = "logs.debug";
/// How many days the log keeps a line, there.
const KEEP: &str = "logs.keep-days";
/// The most days that can be set.
const MOST: u32 = 3650;

/// The log file's name in the app's log folder (Rune's `AppDirs::logs`).
pub const FILE: &str = "app.log";

pub fn init() {
    let pages = if crate::gpu::enabled() { "GPU" } else { "CPU" };
    reader_log::init(reader_log::Config {
        dir: crate::app::app_dirs().map(|d| d.logs().to_path_buf()),
        file: FILE,
        header: format!(
            "{} {} ({}), pages drawn on the {pages}{}",
            brand::NAME,
            env!("CARGO_PKG_VERSION"),
            reader_log::COMMIT,
            if rune::is_headless() { ", headless" } else { "" }
        ),
        targets: vec!["reader", env!("CARGO_CRATE_NAME")],
        env: brand::env_var("LOG"),
        // The browser has no stderr (what's written there is dropped), and a line written there
        // reads the system clock, which panics there: its lines go to its console (`sink`).
        stderr: (!cfg!(target_arch = "wasm32")).then_some("warn"),
        eager: true,
        debug: true,
        saved: Some(|| crate::config::switch(DEBUG)),
        keep_days: Some(kept_days),
        sink: console::SINK,
    });
}

/// The browser's console, the page's log (it has no folder for a file): DevTools shows its
/// errors and warnings, and debug lines under Verbose.
#[cfg(target_arch = "wasm32")]
mod console {
    use reader_log::Level;
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = console)]
        fn error(line: &str);
        #[wasm_bindgen(js_namespace = console)]
        fn warn(line: &str);
        #[wasm_bindgen(js_namespace = console)]
        fn info(line: &str);
        #[wasm_bindgen(js_namespace = console)]
        fn debug(line: &str);
    }

    pub const SINK: Option<reader_log::Sink> = Some(|level, target, line| {
        let line = format!("{target}: {line}");
        match level {
            Level::ERROR => error(&line),
            Level::WARN => warn(&line),
            Level::INFO => info(&line),
            _ => debug(&line),
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
mod console {
    pub const SINK: Option<reader_log::Sink> = None;
}

/// Settings' switch: on or off at once, and saved for the next launch.
pub fn set_debug(on: bool) {
    reader_log::set_debug(on);
    crate::config::set(DEBUG, Some(on));
}

/// The days the settings file says; a number that makes no sense is the nearest that does. From a
/// file that doesn't read, the most: lines taken out by mistake don't come back.
fn kept_days() -> Option<u32> {
    if crate::config::broken() {
        return Some(MOST);
    }
    crate::config::integer(KEEP).map(|n| n.clamp(1, MOST.into()) as u32)
}

/// Settings' choice: older lines go at once.
pub fn set_keep_days(n: u32) {
    crate::config::set(KEEP, Some(i64::from(n)));
    reader_log::set_keep_days(n);
}

/// The settings file changed: what it says of the log, in use.
pub fn reread() {
    reader_log::set_debug(crate::config::switch(DEBUG).unwrap_or(true));
    reader_log::set_keep_days(kept_days().unwrap_or(reader_log::KEEP_DAYS));
}
