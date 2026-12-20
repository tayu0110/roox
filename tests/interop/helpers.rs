//! Shared helpers for the file-driven interop test suite.
//!
//! The test drivers in this directory discover fixture Office files in
//! `resources/interop/` by extension, so adding a fixture file extends the
//! suite without editing any driver.

use std::path::{Path, PathBuf};

/// Locate the LibreOffice command, or `None` when it is not installed.
pub fn libreoffice_command() -> Option<std::process::Command> {
    for name in ["soffice", "libreoffice"] {
        if std::process::Command::new(name)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok()
        {
            return Some(std::process::Command::new(name));
        }
    }
    None
}

/// Convert `input` with LibreOffice using the given conversion filter, and
/// return the bytes of the file the conversion produced for the named sheet
/// (the `{stem}-{sheet}.{ext}` file for multi-sheet conversions, or the
/// `{stem}.{ext}` file otherwise).
pub fn libreoffice_convert(input: &Path, filter: &str, sheet: &str, extension: &str) -> Vec<u8> {
    let mut command = libreoffice_command().expect("LibreOffice must be installed");
    command.env_remove("LD_LIBRARY_PATH");
    let profile = std::env::temp_dir().join(format!(
        "roox-lo-profile-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&profile);
    command
        .arg(format!(
            "-env:UserInstallation=file://{}",
            profile.display()
        ))
        .arg("--headless")
        .arg("--norestore")
        .arg("--convert-to")
        .arg(filter)
        .arg("--outdir")
        .arg(input.parent().expect("input has a parent"))
        .arg(input);
    let output = command
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .output()
        .expect("run LibreOffice");
    assert!(
        output.status.success(),
        "LibreOffice conversion of {} failed: {}",
        input.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = std::fs::remove_dir_all(&profile);
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .expect("input has a name");
    let produced = if sheet.is_empty() {
        input
            .parent()
            .expect("input has a parent")
            .join(format!("{stem}.{extension}"))
    } else {
        input
            .parent()
            .expect("input has a parent")
            .join(format!("{stem}-{sheet}.{extension}"))
    };
    std::fs::read(&produced).unwrap_or_else(|e| {
        panic!(
            "LibreOffice produced no readable file at {}: {e}",
            produced.display()
        )
    })
}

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

/// A directory that survives the test (the caller removes it).
pub fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "roox-interop-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("create temp dir");
    path
}
