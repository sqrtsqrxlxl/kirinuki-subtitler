//! One plain log file, for working out what went wrong on someone else's PC.

use std::{fs::OpenOptions, io::Write, path::{Path, PathBuf}, sync::OnceLock, time::SystemTime};

static FILE: OnceLock<PathBuf> = OnceLock::new();
const MAX_BYTES: u64 = 5_000_000;

pub fn init(path: PathBuf) {
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = std::fs::rename(&path, path.with_extension("old.txt"));
    }
    let _ = FILE.set(path);
}

pub fn path() -> Option<&'static Path> {
    FILE.get().map(|p| p.as_path())
}

pub fn write(message: impl AsRef<str>) {
    let Some(path) = FILE.get() else { return };
    let secs = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (h, m, s) = (secs / 3600 % 24, secs / 60 % 60, secs % 60);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{h:02}:{m:02}:{s:02} UTC  {}", message.as_ref());
    }
}
