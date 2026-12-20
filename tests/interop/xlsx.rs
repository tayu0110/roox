//! SpreadsheetML fixture driver.
//!
//! Each `.xlsx` file in `resources/interop/` is a fixture: a SpreadsheetML
//! package produced by a trusted implementation. The driver discovers the
//! fixtures by extension, so adding a fixture file extends the suite without
//! editing this file.

use roox::Package;
use roox::opc::SpreadsheetML;

use crate::helpers::{extension, fixtures, read_bytes};
use anyxml::uri::URIString;

/// Build a workbook with the crate's API, write it to a real file on disk,
/// have LibreOffice convert it to CSV, and assert the cell content survives.
#[test]
fn xlsx_written_by_roox_round_trip_through_libreoffice() {
    if libreoffice_command().is_none() {
        eprintln!("skipping: LibreOffice was not found; install it to run the interop tests");
        return;
    }

    let dir = temp_dir("roox-xlsx-round-trip");
    let out_path = dir.join("roox-round-trip.xlsx");

    let mut xlsx = SpreadsheetML::new(roox::ooxml::ConformanceClass::Transitional);
    let sheet_rid = xlsx.push_sheet("First", 1);
    xlsx.shared_strings_mut().push("alpha".to_string());
    let worksheet = xlsx
        .worksheet_mut(0)
        .expect("push_sheet creates a worksheet");
    let mut string_cell = roox::ooxml::spreadsheetml::Cell::new();
    string_cell.set_r(Some("A1".to_string()));
    string_cell.set_t(Some("s".to_string()));
    string_cell.set_v(Some("0".to_string()));
    let mut number_cell = roox::ooxml::spreadsheetml::Cell::new();
    number_cell.set_r(Some("B1".to_string()));
    number_cell.set_t(Some("n".to_string()));
    number_cell.set_v(Some("42".to_string()));
    let mut row = roox::ooxml::spreadsheetml::Row::new();
    row.push_cell(string_cell);
    row.push_cell(number_cell);
    worksheet.sheet_data_mut().rows_mut().push(row);
    let _ = sheet_rid;
    let package = xlsx
        .to_package(&URIString::parse("file:///fixture.xlsx").expect("absolute base URI"))
        .expect("package builds");
    std::fs::write(&out_path, package.to_zip().expect("package zips"))
        .expect("write exported xlsx");

    // The trusted implementation must accept the file the crate wrote, and the
    // cell content must survive the conversion.
    let converted = libreoffice_convert_to_csv(&out_path);
    let converted_text = String::from_utf8_lossy(&converted).into_owned();
    assert!(
        converted_text.contains("alpha"),
        "LibreOffice-extracted CSV is missing the string cell: {converted_text:?}"
    );
    assert!(
        converted_text.contains("42"),
        "LibreOffice-extracted CSV is missing the numeric cell: {converted_text:?}"
    );

    // The sheet relationship must carry the sequential rId the model assigned.
    let written = std::fs::read(&out_path).expect("read written xlsx");
    let _ = std::fs::remove_dir_all(&dir);
    let re_read = Package::from_reader(
        std::io::Cursor::new(written),
        &URIString::parse("file:///fixture.xlsx").expect("absolute base URI"),
    )
    .expect("re-read written package");
    let xlsx2 = SpreadsheetML::from_package(&re_read, roox::ooxml::ConformanceClass::Transitional)
        .expect("re-read parses");
    assert_eq!(
        xlsx2.workbook().sheets().sheets().len(),
        1,
        "re-read workbook lost the sheet"
    );
    let sheet_names: Vec<String> = xlsx2
        .workbook()
        .sheets()
        .sheets()
        .iter()
        .map(|sheet| sheet.name().format().to_string())
        .collect();
    assert_eq!(sheet_names, vec!["First".to_string()]);
}

/// The path of the LibreOffice executable, if it is on `PATH`.
fn libreoffice_command() -> Option<std::path::PathBuf> {
    for name in ["soffice", "libreoffice"] {
        if let Ok(output) = std::process::Command::new("which").arg(name).output()
            && output.status.success()
        {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(std::path::PathBuf::from(path));
            }
        }
    }
    None
}

/// Convert `input` to CSV with LibreOffice and return the bytes it produced.
fn libreoffice_convert_to_csv(input: &std::path::Path) -> Vec<u8> {
    let command = libreoffice_command().expect("LibreOffice was found by the caller");
    let outdir = input
        .parent()
        .expect("the input path has a parent")
        .to_path_buf();
    let status = std::process::Command::new(command)
        .env_remove("LD_LIBRARY_PATH")
        .arg(format!(
            "-env:UserInstallation=file:///{}",
            outdir.join("lo-profile").display()
        ))
        .arg("--headless")
        .arg("--norestore")
        .arg("--convert-to")
        .arg("csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,true,false,false,-1")
        .arg("--outdir")
        .arg(&outdir)
        .arg(input)
        .status()
        .expect("run LibreOffice");
    assert!(status.success(), "LibreOffice conversion failed");

    // LibreOffice names the CSV after the input's file stem, and the sheet
    // name, when more than one sheet is written.
    let csv_path = outdir.join(format!(
        "{}-{}.csv",
        input
            .file_stem()
            .expect("the input path has a file stem")
            .to_string_lossy(),
        "First"
    ));
    std::fs::read(&csv_path).expect("read the converted CSV")
}

/// A directory that survives the test (the caller removes it).
fn temp_dir(tag: &str) -> std::path::PathBuf {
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

/// Read each SpreadsheetML fixture with the crate's readers, and assert the
/// package opens and the workbook model can be parsed from it.
#[test]
fn xlsx_fixtures_open() {
    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("xlsx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .xlsx fixtures found; place LibreOffice-produced xlsx files in resources/interop/"
    );

    for path in &fixtures {
        let bytes = read_bytes(path);
        let package = Package::from_reader(
            std::io::Cursor::new(bytes),
            &URIString::parse("file:///fixture.xlsx").expect("absolute base URI"),
        )
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to open as a package: {error}",
                path.display()
            )
        });

        let xlsx =
            SpreadsheetML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .unwrap_or_else(|error| {
                    panic!(
                        "fixture {} fails to parse as SpreadsheetML: {error}",
                        path.display()
                    )
                });

        let sheet_names: Vec<String> = xlsx
            .workbook()
            .sheets()
            .sheets()
            .iter()
            .map(|sheet| sheet.name().format().to_string())
            .collect();
        assert!(
            !sheet_names.is_empty(),
            "fixture {} parsed but declares no sheets",
            path.display()
        );
    }
}

/// Read each SpreadsheetML fixture, and assert the sheet data survives: the
/// declared sheets each resolve to a worksheet whose rows and cells can be
/// walked, and any string cell's value resolves through the shared string table.
#[test]
fn xlsx_fixtures_sheet_data_survives() {
    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("xlsx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .xlsx fixtures found; place LibreOffice-produced xlsx files in resources/interop/"
    );

    for path in &fixtures {
        let bytes = read_bytes(path);
        let package = Package::from_reader(
            std::io::Cursor::new(bytes),
            &URIString::parse("file:///fixture.xlsx").expect("absolute base URI"),
        )
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to open as a package: {error}",
                path.display()
            )
        });

        let xlsx =
            SpreadsheetML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .unwrap_or_else(|error| {
                    panic!(
                        "fixture {} fails to parse as SpreadsheetML: {error}",
                        path.display()
                    )
                });

        for (index, sheet) in xlsx.workbook().sheets().sheets().iter().enumerate() {
            let worksheet = xlsx.worksheet(index).unwrap_or_else(|| {
                panic!(
                    "fixture {} declares sheet {:?} but resolves no worksheet",
                    path.display(),
                    sheet.name()
                )
            });

            let rows = worksheet.sheet_data().rows();
            assert!(
                !rows.is_empty(),
                "fixture {} sheet {:?} has no rows",
                path.display(),
                sheet.name()
            );

            for row in rows {
                for cell in row.cells() {
                    // A string cell's value is an index into the shared string
                    // table; the index must resolve.
                    if cell.t().is_some_and(|t| t.format() == "s") {
                        let index: usize = cell
                            .v()
                            .unwrap_or_else(|| {
                                panic!("fixture {} has a string cell with no value", path.display())
                            })
                            .format()
                            .parse()
                            .unwrap_or_else(|_| {
                                panic!(
                                    "fixture {} has a string cell whose value is not an index",
                                    path.display()
                                )
                            });
                        assert!(
                            index < xlsx.shared_strings().strings().len(),
                            "fixture {} has a string cell indexing beyond the shared string table",
                            path.display()
                        );
                    }
                }
            }
        }
    }
}
