//! DiskClean core: read-only scan, guard rules, safe delete and the space map.
//! Nothing in this crate talks to the network, and nothing is deleted unless a caller explicitly
//! runs [`cleaner::Cleaner::run`] with jobs the guard accepts.

pub mod catalog;
pub mod cleaner;
pub mod crash;
pub mod demo;
pub mod format;
pub mod guard;
pub mod localtime;
pub mod locations;
pub mod model;
pub mod native;
pub mod paths;
pub mod prefs;
pub mod report;
pub mod safe_fs;
pub mod scanner;
pub mod space;
pub mod steam;
pub mod system_paths;

/// Version shown by --version and in the window title.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
