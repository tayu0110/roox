//! Shared helpers for the file-driven interop test suite.
//!
//! The test drivers in this directory discover fixture Office files in
//! `resources/interop/` by extension, so adding a fixture file extends the
//! suite without editing any driver.

use std::path::{Path, PathBuf};

/// The directory that holds the fixture Office files the drivers discover.
pub fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/interop")
}

/// The fixture Office files in `resources/interop/`, sorted by file name.
///
/// Drivers dispatch on each file's extension, so a file with an unknown
/// extension is ignored and a new file with a known extension is picked up
/// automatically.
pub fn fixtures() -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = match std::fs::read_dir(fixture_dir()) {
        Ok(read_dir) => read_dir
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .collect(),
        Err(error) => panic!(
            "the fixture directory {} cannot be read: {error}",
            fixture_dir().display()
        ),
    };
    entries.sort();
    entries
}

/// The lower-case file extension of `path`, or `None` when it has none.
pub fn extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|e| e.to_string())
}

/// Read `path` as bytes.
pub fn read_bytes(path: &Path) -> Vec<u8> {
    std::fs::read(path)
        .unwrap_or_else(|error| panic!("cannot read fixture {}: {error}", path.display()))
}
