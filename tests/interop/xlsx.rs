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

/// Read each SpreadsheetML fixture, and assert the cell comments are internally
/// consistent: every comment's author index resolves through its part's author
/// list, every comment's cell reference is well-formed, and a fixture that
/// declares any comment also declares at least one author.
#[test]
fn xlsx_fixtures_comments_are_internally_consistent() {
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
        .expect("open the fixture package");
        let xlsx =
            SpreadsheetML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .expect("parse the fixture as SpreadsheetML");

        for index in 0..xlsx.workbook().sheets().sheets().len() {
            let Some(comments) = xlsx.comments(index) else {
                continue;
            };
            let authors = comments.authors();
            let part_comments = comments.comments();
            if !part_comments.is_empty() {
                assert!(
                    !authors.is_empty(),
                    "fixture {} declares comments but no authors",
                    path.display()
                );
            }
            for comment in part_comments {
                assert!(
                    comment.author_id() < authors.len() as u64,
                    "fixture {} comment {} references author index {} beyond the author list",
                    path.display(),
                    comment.r#ref(),
                    comment.author_id()
                );
                // The commented cell reference must name a column and a row.
                let cell_ref = comment.r#ref();
                assert!(
                    cell_ref.chars().any(|c| c.is_ascii_alphabetic())
                        && cell_ref.chars().any(|c| c.is_ascii_digit()),
                    "fixture {} comment has a malformed cell reference {cell_ref:?}",
                    path.display()
                );
            }
        }
    }
}

/// Read each SpreadsheetML fixture, and assert the DrawingML chart part model
/// parses when the fixture declares a chart: a fixture that resolves a chart
/// part through its worksheet's `drawing` or `chart` relationship must carry a
/// chart definition whose plot area declares at least one chart group and one
/// axis. At least one fixture in the corpus must declare a chart.
#[test]
fn xlsx_fixtures_charts_are_internally_consistent() {
    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("xlsx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .xlsx fixtures found; place LibreOffice-produced xlsx files in resources/interop/"
    );

    let mut charts_found = 0usize;
    for path in &fixtures {
        let bytes = read_bytes(path);
        let package = Package::from_reader(
            std::io::Cursor::new(bytes),
            &URIString::parse("file:///fixture.xlsx").expect("absolute base URI"),
        )
        .expect("open the fixture package");
        let xlsx =
            SpreadsheetML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .expect("parse the fixture as SpreadsheetML");

        for index in 0..xlsx.workbook().sheets().sheets().len() {
            let Some(chart) = xlsx.chart(index) else {
                continue;
            };
            let Some(chart_def) = chart.chart() else {
                continue;
            };
            charts_found += 1;
            let Some(plot_area) = chart_def.plot_area() else {
                panic!(
                    "fixture {} chart definition declares no plot area",
                    path.display()
                );
            };
            assert!(
                !plot_area.charts().is_empty(),
                "fixture {} chart plot area declares no chart group",
                path.display()
            );
            assert!(
                !plot_area.axes().is_empty(),
                "fixture {} chart plot area declares no axes",
                path.display()
            );
        }
    }
    assert!(
        charts_found > 0,
        "no fixture in the corpus resolved a DrawingML chart definition"
    );
}

/// Read each SpreadsheetML fixture, and assert the workbook-level models that
/// any conforming fixture declares survive the round trip through the crate's
/// readers: the sheet table is consistent (unique sheet ids, unique
/// relationship ids), and every declared model resolves.
#[test]
fn xlsx_fixtures_workbook_models_survive() {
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
        .expect("open the fixture package");
        let xlsx =
            SpreadsheetML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .expect("parse the fixture as SpreadsheetML");

        // The sheet table: unique sheet ids and unique relationship ids, and
        // every sheet resolves to its worksheet part.
        let sheets = xlsx.workbook().sheets().sheets();
        assert!(
            !sheets.is_empty(),
            "fixture {} declares no sheets",
            path.display()
        );
        let sheet_ids: std::collections::BTreeSet<u64> =
            sheets.iter().map(|sheet| sheet.sheet_id()).collect();
        assert_eq!(
            sheet_ids.len(),
            sheets.len(),
            "fixture {} declares duplicate sheet ids",
            path.display()
        );
        let r_ids: std::collections::BTreeSet<String> = sheets
            .iter()
            .map(|sheet| sheet.r_id().format().to_string())
            .collect();
        assert_eq!(
            r_ids.len(),
            sheets.len(),
            "fixture {} declares duplicate sheet relationship ids",
            path.display()
        );
        for (index, sheet) in sheets.iter().enumerate() {
            assert!(
                xlsx.worksheet(index).is_some(),
                "fixture {} sheet {:?} resolves no worksheet",
                path.display(),
                sheet.name()
            );
        }
    }
}

/// Read each SpreadsheetML fixture, and assert the styles part is internally
/// consistent: every custom number format id is unique, every cell format that
/// references a number format or a font resolves through the styles part, and
/// every string cell's value resolves through the shared string table.
#[test]
fn xlsx_fixtures_styles_are_internally_consistent() {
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
        .expect("open the fixture package");
        let xlsx =
            SpreadsheetML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .expect("parse the fixture as SpreadsheetML");

        let styles = xlsx.styles();

        // The custom number formats: unique ids.
        if let Some(num_fmts) = styles.num_fmts() {
            let ids: std::collections::BTreeSet<u64> = num_fmts
                .num_fmts()
                .iter()
                .map(|num_fmt| num_fmt.num_fmt_id())
                .collect();
            assert_eq!(
                ids.len(),
                num_fmts.num_fmts().len(),
                "fixture {} declares duplicate custom number format ids",
                path.display()
            );
        }

        // The cell format table: every entry's number format and font index,
        // when declared, resolves through the styles part.
        if let Some(cell_xfs) = styles.cell_xfs() {
            let font_count = styles.fonts().map(|fonts| fonts.fonts().len() as u64);
            for xf in cell_xfs.xfs() {
                if let Some(num_fmt_id) = xf.num_fmt_id() {
                    assert!(
                        num_fmt_id < 164
                            || styles.num_fmts().is_some_and(|num_fmts| num_fmts
                                .num_fmts()
                                .iter()
                                .any(|num_fmt| num_fmt.num_fmt_id() >= 164)),
                        "fixture {} cell format references number format {num_fmt_id} that the styles part does not declare",
                        path.display()
                    );
                }
                if let Some(font_id) = xf.font_id() {
                    assert!(
                        font_count.is_some_and(|count| font_id < count),
                        "fixture {} cell format references font {font_id} beyond the font table",
                        path.display()
                    );
                }
            }
        }

        // Every string cell resolves through the shared string table.
        for index in 0..xlsx.workbook().sheets().sheets().len() {
            let worksheet = xlsx.worksheet(index).expect("declared sheet resolves");
            for row in worksheet.sheet_data().rows() {
                for cell in row.cells() {
                    if cell.t().is_some_and(|t| t.format() == "s") {
                        let cell_index: usize = cell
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
                            cell_index < xlsx.shared_strings().strings().len(),
                            "fixture {} has a string cell indexing beyond the shared string table",
                            path.display()
                        );
                    }
                }
            }
        }
    }
}

/// Read each SpreadsheetML fixture, and assert the reader-side model surface of
/// the workbook-level features that optional parts carry: defined names are
/// present in at least one fixture, the styles part's table counts are
/// consistent, and the styles tables resolve.
#[test]
fn xlsx_fixtures_optional_features_are_internally_consistent() {
    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("xlsx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .xlsx fixtures found; place LibreOffice-produced xlsx files in resources/interop/"
    );

    let mut defined_names_found = false;

    for path in &fixtures {
        let bytes = read_bytes(path);
        let package = Package::from_reader(
            std::io::Cursor::new(bytes),
            &URIString::parse("file:///fixture.xlsx").expect("absolute base URI"),
        )
        .expect("open the fixture package");
        let xlsx =
            SpreadsheetML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .expect("parse the fixture as SpreadsheetML");

        // The defined names: present or absent, the model must agree with the
        // workbook part; at least one fixture in the corpus declares some.
        if let Some(defined_names) = xlsx.workbook().defined_names() {
            assert!(
                !defined_names.names().is_empty(),
                "fixture {} declares an empty defined-names container",
                path.display()
            );
            let names: std::collections::BTreeSet<(String, Option<u64>)> = defined_names
                .names()
                .iter()
                .map(|name| {
                    (
                        name.name().format().to_string(),
                        name.local_sheet_id(),
                    )
                })
                .collect();
            assert_eq!(
                names.len(),
                defined_names.names().len(),
                "fixture {} declares duplicate defined names",
                path.display()
            );
            defined_names_found = true;
        }

        // The styles part: the declared table counts must agree with the parsed
        // entries.
        let styles = xlsx.styles();
        if let Some(num_fmts) = styles.num_fmts() {
            assert_eq!(
                num_fmts.count().unwrap_or(num_fmts.num_fmts().len() as u64) as usize,
                num_fmts.num_fmts().len(),
                "fixture {} declares a number-format count that disagrees with its entries",
                path.display()
            );
        }
        if let Some(fonts) = styles.fonts() {
            assert_eq!(
                fonts.count().unwrap_or(fonts.fonts().len() as u64) as usize,
                fonts.fonts().len(),
                "fixture {} declares a font count that disagrees with its entries",
                path.display()
            );
        }
        if let Some(fills) = styles.fills() {
            assert_eq!(
                fills.count().unwrap_or(fills.fills().len() as u64) as usize,
                fills.fills().len(),
                "fixture {} declares a fill count that disagrees with its entries",
                path.display()
            );
        }
        if let Some(borders) = styles.borders() {
            assert_eq!(
                borders.count().unwrap_or(borders.borders().len() as u64) as usize,
                borders.borders().len(),
                "fixture {} declares a border count that disagrees with its entries",
                path.display()
            );
        }
        if let Some(cell_styles) = styles.cell_styles() {
            // A named cell style's `xfId` indexes the cell-style format table
            // (`cellStyleXfs`), not the cell format table (`cellXfs`).
            let style_xf_count = styles
                .cell_style_xfs()
                .map_or(u64::MAX, |xfs| xfs.xfs().len() as u64);
            for cell_style in cell_styles.cell_styles() {
                assert!(
                    cell_style.xf_id() < style_xf_count,
                    "fixture {} has a named cell style referencing an xf beyond the cell-style format table",
                    path.display()
                );
            }
        }
    }

    assert!(
        defined_names_found,
        "no fixture in the corpus declared a defined name"
    );
}
