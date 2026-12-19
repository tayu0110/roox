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
