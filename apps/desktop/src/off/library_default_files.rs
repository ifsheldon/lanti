//! Reference files' default app, without the `fs` feature (the browser build: the system's file
//! associations aren't the page's to change): never offered. The real module is
//! src/library/settings/default_files.rs.

pub fn news() -> bool {
    false
}

pub fn refresh() {}

pub fn focused(_settings_open: bool) {}

pub fn can_ask() -> bool {
    false
}

pub fn asked(_pdf: bool) {}
