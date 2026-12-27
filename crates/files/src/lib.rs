//! What the library's crates and the apps need of files and folders, and that knows nothing of
//! references. Its errors are the system's own (`std::io::Error`).

pub mod clone;
pub mod dirs;
pub mod parallel;
pub mod private_dir;
pub mod temp;
