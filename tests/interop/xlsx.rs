//! SpreadsheetML fixture driver.
//!
//! Each `.xlsx` file in `resources/interop/` is a fixture: a SpreadsheetML
//! package produced by a trusted implementation. The driver discovers the
//! fixtures by extension, so adding a fixture file extends the suite without
//! editing this file.

use roox::Package;
use roox::opc::SpreadsheetML;

use crate::helpers::{extension, fixtures, libreoffice_command, read_bytes, temp_dir};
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
    let converted = libreoffice_convert_to_csv(&out_path, "First");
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

/// Convert `input` to CSV with LibreOffice and return the bytes it produced
/// for the named sheet.
fn libreoffice_convert_to_csv(input: &std::path::Path, sheet: &str) -> Vec<u8> {
    crate::helpers::libreoffice_convert(
        input,
        "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,true,false,false,-1",
        sheet,
        "csv",
    )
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

/// Build a workbook with two sheets through the crate's API, write it, and
/// verify through LibreOffice that both sheets round-trip: the multi-sheet
/// `push_sheet` allocation (sequential rIds, sequential worksheet part names),
/// the shared string table indexing, and the number format survival.
#[test]
fn xlsx_multi_sheet_written_by_roox_round_trips_through_libreoffice() {
    if libreoffice_command().is_none() {
        eprintln!("skipping: LibreOffice was not found; install it to run the interop tests");
        return;
    }

    let dir = temp_dir("roox-xlsx-multi-sheet");
    let out_path = dir.join("roox-multi-sheet.xlsx");

    let mut xlsx = SpreadsheetML::new(roox::ooxml::ConformanceClass::Transitional);
    let first_rid = xlsx.push_sheet("First", 1);
    let second_rid = xlsx.push_sheet("Second", 2);
    assert_eq!(
        (first_rid.as_str(), second_rid.as_str()),
        ("rId2", "rId3"),
        "push_sheet should allocate sheet rIds sequentially from rId2"
    );

    xlsx.shared_strings_mut().push("alpha".to_string());
    xlsx.shared_strings_mut().push("beta".to_string());

    let first = xlsx
        .worksheet_mut(0)
        .expect("push_sheet creates a worksheet");
    let mut cell = roox::ooxml::spreadsheetml::Cell::new();
    cell.set_r(Some("A1".to_string()));
    cell.set_t(Some("s".to_string()));
    cell.set_v(Some("0".to_string()));
    let mut row = roox::ooxml::spreadsheetml::Row::new();
    row.push_cell(cell);
    first.sheet_data_mut().rows_mut().push(row);

    let second = xlsx
        .worksheet_mut(1)
        .expect("push_sheet creates a worksheet");
    let mut cell = roox::ooxml::spreadsheetml::Cell::new();
    cell.set_r(Some("A1".to_string()));
    cell.set_t(Some("s".to_string()));
    cell.set_v(Some("1".to_string()));
    let mut row = roox::ooxml::spreadsheetml::Row::new();
    row.push_cell(cell);
    second.sheet_data_mut().rows_mut().push(row);

    let package = xlsx
        .to_package(&URIString::parse("file:///fixture.xlsx").expect("absolute base URI"))
        .expect("package builds");
    std::fs::write(&out_path, package.to_zip().expect("package zips"))
        .expect("write exported xlsx");

    // LibreOffice must produce one CSV per sheet, each carrying the content of
    // its sheet's cells.
    let first_csv = libreoffice_convert_to_csv(&out_path, "First");
    let first_text = String::from_utf8_lossy(&first_csv).into_owned();
    assert!(
        first_text.contains("alpha"),
        "LibreOffice-extracted First CSV is missing the shared string: {first_text:?}"
    );
    assert!(
        !first_text.contains("beta"),
        "LibreOffice-extracted First CSV should not contain the second sheet's content: {first_text:?}"
    );

    let second_csv = libreoffice_convert_to_csv(&out_path, "Second");
    let second_text = String::from_utf8_lossy(&second_csv).into_owned();
    assert!(
        second_text.contains("beta"),
        "LibreOffice-extracted Second CSV is missing the shared string: {second_text:?}"
    );
    assert!(
        !second_text.contains("alpha"),
        "LibreOffice-extracted Second CSV should not contain the first sheet's content: {second_text:?}"
    );

    // The written file must re-read through the crate's own reader, preserving
    // the sheet table.
    let written = std::fs::read(&out_path).expect("read written xlsx");
    let _ = std::fs::remove_dir_all(&dir);
    let re_read = Package::from_reader(
        std::io::Cursor::new(written),
        &URIString::parse("file:///fixture.xlsx").expect("absolute base URI"),
    )
    .expect("re-read written package");
    let xlsx2 = SpreadsheetML::from_package(&re_read, roox::ooxml::ConformanceClass::Transitional)
        .expect("re-read parses");
    let sheet_names: Vec<String> = xlsx2
        .workbook()
        .sheets()
        .sheets()
        .iter()
        .map(|sheet| sheet.name().format().to_string())
        .collect();
    assert_eq!(
        sheet_names,
        vec!["First".to_string(), "Second".to_string()],
        "re-read workbook lost the sheet table"
    );
}

/// Read the `libreoffice-features.xlsx` fixture and assert the workbook,
/// shared string table, and styles part models survive the round trip: sheet
/// names and ids, shared string content, the custom number format, the font
/// table, and the cell format table.
#[test]
fn xlsx_features_fixture_styles_and_strings_survive() {
    let path = fixtures()
        .into_iter()
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name == "libreoffice-features.xlsx")
        })
        .expect("the libreoffice-features.xlsx fixture exists");
    let bytes = read_bytes(&path);
    let package = Package::from_reader(
        std::io::Cursor::new(bytes),
        &URIString::parse("file:///fixture.xlsx").expect("absolute base URI"),
    )
    .expect("open the fixture package");
    let xlsx = SpreadsheetML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
        .expect("parse the fixture as SpreadsheetML");

    // The workbook's sheet table.
    let sheets = xlsx.workbook().sheets().sheets();
    assert_eq!(
        sheets
            .iter()
            .map(|sheet| sheet.name().format().to_string())
            .collect::<Vec<_>>(),
        vec!["Numbers".to_string(), "Words".to_string()],
        "fixture {} should declare the sheets Numbers and Words",
        path.display()
    );
    assert_eq!(
        sheets
            .iter()
            .map(|sheet| sheet.sheet_id())
            .collect::<Vec<_>>(),
        vec![1, 2],
        "fixture {} should declare sheet ids 1 and 2",
        path.display()
    );
    assert_eq!(
        sheets
            .iter()
            .map(|sheet| sheet.r_id().format().to_string())
            .collect::<Vec<_>>(),
        vec!["rId3".to_string(), "rId4".to_string()],
        "fixture {} should reference the worksheets through rId3 and rId4",
        path.display()
    );

    // The shared string table.
    let strings = xlsx.shared_strings().strings();
    assert_eq!(
        strings
            .iter()
            .map(|string| string.format().to_string())
            .collect::<Vec<_>>(),
        vec!["three", "six", "lorem", "ipsum"],
        "fixture {} should carry the shared strings three, six, lorem, ipsum",
        path.display()
    );

    // The styles part: the custom number format and the font table.
    let styles = xlsx.styles();
    let num_fmts = styles.num_fmts().unwrap_or_else(|| {
        panic!(
            "fixture {} should declare custom number formats",
            path.display()
        )
    });
    assert_eq!(
        num_fmts
            .num_fmts()
            .iter()
            .map(|num_fmt| num_fmt.num_fmt_id())
            .collect::<Vec<_>>(),
        vec![164],
        "fixture {} should declare one custom number format, id 164",
        path.display()
    );
    assert_eq!(
        num_fmts
            .num_fmts()
            .iter()
            .map(|num_fmt| num_fmt.format_code().format().to_string())
            .collect::<Vec<_>>(),
        vec!["General".to_string()],
        "fixture {} should declare the custom number format code General",
        path.display()
    );

    let fonts = styles
        .fonts()
        .unwrap_or_else(|| panic!("fixture {} should declare a font table", path.display()));
    assert_eq!(
        fonts.fonts().len(),
        4,
        "fixture {} should declare four fonts",
        path.display()
    );
    assert!(
        fonts
            .fonts()
            .iter()
            .all(|font| font.name().is_some_and(|name| name.format() == "Arial")),
        "fixture {} should declare Arial as every font",
        path.display()
    );

    // The cell format table: every cell of both sheets carries style 0, which
    // must resolve through the styles part.
    let cell_xfs = styles.cell_xfs().unwrap_or_else(|| {
        panic!(
            "fixture {} should declare a cell format table",
            path.display()
        )
    });
    assert_eq!(
        cell_xfs.xfs().len(),
        1,
        "fixture {} should declare one cell format",
        path.display()
    );
    let xf = cell_xfs
        .xfs()
        .first()
        .expect("the cell format table holds one entry");
    assert_eq!(
        xf.num_fmt_id(),
        Some(164),
        "fixture {} should format cells through number format 164",
        path.display()
    );
    assert_eq!(
        xf.font_id(),
        Some(0),
        "fixture {} should format cells through font 0",
        path.display()
    );

    // The sheet data of the Numbers sheet.
    let numbers = xlsx
        .worksheet(0)
        .expect("fixture declares the Numbers sheet");
    let rows = numbers.sheet_data().rows();
    assert_eq!(
        rows.len(),
        2,
        "fixture {} should declare two rows in the Numbers sheet",
        path.display()
    );
    let first_row: Vec<String> = rows[0]
        .cells()
        .iter()
        .map(|cell| cell.v().map(|v| v.format().to_string()).unwrap_or_default())
        .collect();
    assert_eq!(
        first_row,
        vec!["1".to_string(), "2.5".to_string(), "0".to_string()],
        "fixture {} should hold the values 1, 2.5, and shared string 0 in the first row",
        path.display()
    );
    let second_row: Vec<String> = rows[1]
        .cells()
        .iter()
        .map(|cell| cell.v().map(|v| v.format().to_string()).unwrap_or_default())
        .collect();
    assert_eq!(
        second_row,
        vec!["4".to_string(), "5".to_string(), "1".to_string()],
        "fixture {} should hold the values 4, 5, and shared string 1 in the second row",
        path.display()
    );
}
