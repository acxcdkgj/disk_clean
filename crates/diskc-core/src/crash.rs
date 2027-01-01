//! If DiskClean ever crashes or panics, the error is written to %LOCALAPPDATA%\\DiskClean\\crash.log
//! on this PC. It is never sent anywhere.

use std::path::{Path, PathBuf};

use crate::format;
use crate::localtime::LocalTime;

pub fn default_path() -> PathBuf {
    let local = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    local.join("DiskClean").join("crash.log")
}

/// Appends one entry to the crash log. Never panics: logging must not crash the app either.
pub fn write(message: &str, path: Option<&Path>) {
    let file = path.map(Path::to_path_buf).unwrap_or_else(default_path);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let entry = format!("---- {} ----\r\n{message}\r\n", format::datetime(LocalTime::now()));
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(entry.as_bytes());
    }
}

/// Installs a panic hook that records panics in the crash log, then keeps the default behaviour.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed").to_string();
        write(&format!("thread '{name}' panicked: {info}"), None);
        previous(info);
    }));
}
