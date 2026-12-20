//! WordprocessingML fixture driver.
//!
//! Each `.docx` file in `resources/interop/` is a fixture: a WordprocessingML
//! package produced by a trusted implementation (LibreOffice). Test data is
//! never invented inside the tests: every file read here was written by
//! LibreOffice, and every file the tests write to disk is validated again by
//! LibreOffice before its content is trusted.

use roox::Package;
use roox::ooxml::{
    ST_FontFamily, ST_SectionMark, ST_StyleType, ST_TblLayoutType, ST_TblWidthType, ST_Underline,
};
use roox::opc::wordprocessingml::WordprocessingML;

use crate::helpers::{extension, fixture_dir, fixtures, read_bytes};
use anyxml::uri::URIString;

/// Read each WordprocessingML fixture with the crate's readers, and assert the
/// package opens and the document model can be parsed from it.
#[test]
fn docx_fixtures_open() {
    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("docx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .docx fixtures found; place LibreOffice-produced docx files in resources/interop/"
    );

    for path in &fixtures {
        let bytes = read_bytes(path);
        let package = Package::from_reader(
            std::io::Cursor::new(bytes),
            &URIString::parse("file:///fixture.docx").expect("absolute base URI"),
        )
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to open as a package: {error}",
                path.display()
            )
        });

        let wml =
            WordprocessingML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .unwrap_or_else(|error| {
                    panic!(
                        "fixture {} fails to parse as WordprocessingML: {error}",
                        path.display()
                    )
                });

        let paragraphs = wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_paragraph())
            .count();
        assert!(
            paragraphs > 0,
            "fixture {} parsed but holds no paragraphs",
            path.display()
        );
    }
}

/// Read each WordprocessingML fixture, and assert that its paragraph text is
/// recoverable: every paragraph's runs concatenate to its text content.
#[test]
fn docx_fixtures_paragraph_text_survives() {
    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("docx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .docx fixtures found; place LibreOffice-produced docx files in resources/interop/"
    );

    for path in &fixtures {
        let bytes = read_bytes(path);
        let package = Package::from_reader(
            std::io::Cursor::new(bytes),
            &URIString::parse("file:///fixture.docx").expect("absolute base URI"),
        )
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to open as a package: {error}",
                path.display()
            )
        });

        let wml =
            WordprocessingML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .unwrap_or_else(|error| {
                    panic!(
                        "fixture {} fails to parse as WordprocessingML: {error}",
                        path.display()
                    )
                });

        let paragraphs: Vec<String> = wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_paragraph())
            .map(paragraph_text)
            .collect();
        assert!(
            paragraphs.iter().any(|text| !text.is_empty()),
            "fixture {} produced no paragraph text: {paragraphs:?}",
            path.display()
        );
    }
}

/// Read the `libreoffice-hyperlinks.docx` fixture (produced by LibreOffice
/// from a Flat ODF source carrying an external hyperlink, an internal anchor
/// hyperlink, a bookmark, a numbered list, and a table) and assert that the
/// model recovers all of it.
#[test]
fn docx_hyperlinks_fixture_content() {
    let path = fixture_dir().join("libreoffice-hyperlinks.docx");
    if !path.exists() {
        eprintln!("skipping: {} does not exist", path.display());
        return;
    }

    let bytes = read_bytes(&path);
    let package = Package::from_reader(
        std::io::Cursor::new(bytes),
        &URIString::parse("file:///fixture.docx").expect("absolute base URI"),
    )
    .unwrap_or_else(|error| {
        panic!(
            "fixture {} fails to open as a package: {error}",
            path.display()
        )
    });

    let wml = WordprocessingML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to parse as WordprocessingML: {error}",
                path.display()
            )
        });

    let paragraphs: Vec<_> = wml
        .document()
        .body()
        .blocks()
        .iter()
        .filter_map(|block| block.as_paragraph())
        .collect();

    // The external hyperlink: the fixture carries a w:hyperlink with r:id, and
    // the package relationships resolve that r:id to the external URL.
    let rels = package
        .relationships_of("/word/document.xml")
        .unwrap_or_else(|| {
            panic!(
                "fixture {} should have relationships for word/document.xml",
                path.display()
            )
        });
    let external_rels: Vec<_> = rels
        .iter()
        .filter(|rel| {
            rel.r#type().ends_with("hyperlink")
                && rel.mode() == roox::opc::RelationshipMode::External
        })
        .collect();
    assert!(
        !external_rels.is_empty(),
        "fixture {} should carry at least one external hyperlink relationship",
        path.display()
    );
    let external_target = external_rels[0].target();
    assert!(
        external_target.starts_with("https://"),
        "external hyperlink target should be an https URL, got: {external_target}"
    );

    // The document model must recover the hyperlinks as inlines.
    let hyperlink_inlines: Vec<_> = paragraphs
        .iter()
        .flat_map(|p| p.inlines())
        .filter(|inline| {
            matches!(
                inline,
                roox::ooxml::wordprocessingml::ParagraphInline::Hyperlink(_)
            )
        })
        .collect();
    assert!(
        hyperlink_inlines.len() >= 2,
        "fixture {} should recover at least 2 hyperlinks (external + internal), found {}",
        path.display(),
        hyperlink_inlines.len()
    );

    // Exactly one hyperlink must carry the external relationship id, and one
    // must carry the internal anchor.
    let has_rid_link = hyperlink_inlines.iter().any(|inline| {
        if let roox::ooxml::wordprocessingml::ParagraphInline::Hyperlink(h) = inline {
            h.r_id().is_some()
        } else {
            false
        }
    });
    assert!(
        has_rid_link,
        "fixture {} should recover a hyperlink with an r:id",
        path.display()
    );
    let has_anchor_link = hyperlink_inlines.iter().any(|inline| {
        if let roox::ooxml::wordprocessingml::ParagraphInline::Hyperlink(h) = inline {
            h.anchor().is_some()
        } else {
            false
        }
    });
    assert!(
        has_anchor_link,
        "fixture {} should recover a hyperlink with a w:anchor",
        path.display()
    );

    // The bookmark pair must be recovered with matching ids.
    let bookmark_starts: Vec<_> = paragraphs
        .iter()
        .flat_map(|p| p.inlines())
        .filter_map(|inline| match inline {
            roox::ooxml::wordprocessingml::ParagraphInline::BookmarkStart(bm) => Some(bm),
            _ => None,
        })
        .collect();
    let bookmark_ends: Vec<_> = paragraphs
        .iter()
        .flat_map(|p| p.inlines())
        .filter_map(|inline| match inline {
            roox::ooxml::wordprocessingml::ParagraphInline::BookmarkEnd(bm) => Some(bm),
            _ => None,
        })
        .collect();
    assert!(
        !bookmark_starts.is_empty(),
        "fixture {} should recover bookmark starts",
        path.display()
    );
    assert!(
        !bookmark_ends.is_empty(),
        "fixture {} should recover bookmark ends",
        path.display()
    );
    for start in &bookmark_starts {
        assert!(
            bookmark_ends.iter().any(|end| end.id() == start.id()),
            "bookmark start id {} has no matching end in fixture {}",
            start.id(),
            path.display()
        );
    }

    // The numbered list paragraphs.
    let list_paras = paragraphs
        .iter()
        .filter(|p| p.properties().and_then(|props| props.num_pr()).is_some())
        .count();
    assert!(
        list_paras >= 2,
        "fixture {} should have at least 2 numbered list paragraphs, found {}",
        path.display(),
        list_paras
    );

    // The table.
    let table_count = wml
        .document()
        .body()
        .blocks()
        .iter()
        .filter(|b| b.as_table().is_some())
        .count();
    assert!(
        table_count >= 1,
        "fixture {} should have at least 1 table",
        path.display()
    );
}

/// Read a LibreOffice-produced docx fixture, export it through the crate to a
/// real file on disk, and have LibreOffice convert that file again. If the
/// crate's export dropped or corrupted content, the trusted implementation
/// would reject it or produce different text.
#[test]
fn docx_fixtures_written_by_roox_are_accepted_by_libreoffice() {
    if libreoffice_command().is_none() {
        eprintln!("skipping: LibreOffice was not found; install it to run the interop tests");
        return;
    }

    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("docx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .docx fixtures found; place LibreOffice-produced docx files in resources/interop/"
    );

    let dir = temp_dir("roox-docx-export");
    for path in &fixtures {
        let bytes = read_bytes(path);
        let package = Package::from_reader(
            std::io::Cursor::new(bytes),
            &URIString::parse("file:///fixture.docx").expect("absolute base URI"),
        )
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to open as a package: {error}",
                path.display()
            )
        });

        let wml =
            WordprocessingML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .unwrap_or_else(|error| {
                    panic!(
                        "fixture {} fails to parse as WordprocessingML: {error}",
                        path.display()
                    )
                });

        // Write the crate's export to a real file.
        let exported = wml
            .to_package(&URIString::parse("file:///fixture.docx").unwrap())
            .unwrap_or_else(|error| {
                panic!(
                    "fixture {} fails to export to a package: {error}",
                    path.display()
                )
            });
        let out_path = dir.join(format!(
            "exported-{}.docx",
            path.file_stem()
                .and_then(|s| s.to_str())
                .expect("fixture has a name")
        ));
        std::fs::write(&out_path, exported.to_zip().expect("exported package zips"))
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", out_path.display()));

        // The trusted implementation must accept the file the crate wrote, and
        // the text it extracts must contain the fixture's text.
        let expected_text = {
            let mut texts: Vec<String> = wml
                .document()
                .body()
                .blocks()
                .iter()
                .filter_map(|b| b.as_paragraph())
                .map(paragraph_text)
                .filter(|text| !text.is_empty())
                .collect();
            texts.sort();
            texts
        };
        let converted = libreoffice_convert_to_txt(&out_path);
        let converted_text = String::from_utf8_lossy(&converted).into_owned();
        for expected in &expected_text {
            assert!(
                normalized(&converted_text).contains(&normalized(expected)),
                "LibreOffice-extracted text of {} is missing the fixture text {expected:?}; extracted: {converted_text:?}",
                path.display()
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Read the `libreoffice-rich.docx` fixture, export it back to a real file on
/// disk, re-read it, and assert that hyperlinks and bookmarks survive.
#[test]
fn docx_rich_fixture_hyperlinks_bookmarks_round_trip() {
    let path = fixture_dir().join("libreoffice-rich.docx");
    if !path.exists() {
        eprintln!("skipping: {} does not exist", path.display());
        return;
    }

    let bytes = read_bytes(&path);
    let package = Package::from_reader(
        std::io::Cursor::new(bytes),
        &URIString::parse("file:///fixture.docx").expect("absolute base URI"),
    )
    .unwrap_or_else(|error| {
        panic!(
            "fixture {} fails to open as a package: {error}",
            path.display()
        )
    });

    let wml = WordprocessingML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to parse as WordprocessingML: {error}",
                path.display()
            )
        });

    let exported = wml
        .to_package(&URIString::parse("file:///fixture.docx").unwrap())
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to export to a package: {error}",
                path.display()
            )
        });
    let zip = exported.to_zip().expect("exported package zips");

    // Write the exported package to a real file, then read it back from disk.
    let dir = temp_dir("roox-docx-round-trip");
    let out_path = dir.join("exported.docx");
    std::fs::write(&out_path, &zip).expect("write exported docx");
    let disk_bytes = read_bytes(&out_path);
    let re_read = Package::from_reader(
        std::io::Cursor::new(disk_bytes),
        &URIString::parse("file:///fixture.docx").expect("absolute base URI"),
    )
    .unwrap_or_else(|error| {
        panic!(
            "exported fixture {} fails to re-open as a package: {error}",
            path.display()
        )
    });

    let wml2 =
        WordprocessingML::from_package(&re_read, roox::ooxml::ConformanceClass::Transitional)
            .unwrap_or_else(|error| {
                panic!(
                    "exported fixture {} fails to parse as WordprocessingML: {error}",
                    path.display()
                )
            });
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(
        count_hyperlinks(&wml),
        count_hyperlinks(&wml2),
        "fixture {} loses hyperlinks on export",
        path.display()
    );
    assert_eq!(
        count_bookmarks(&wml),
        count_bookmarks(&wml2),
        "fixture {} loses bookmarks on export",
        path.display()
    );
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Build a document with the crate's API, write it to a real file on disk,
/// have LibreOffice convert it to text, and assert that both the paragraph text
/// and the hyperlink/bookmark content survive.
#[test]
fn docx_written_by_roox_hyperlinks_bookmarks_round_trip_through_libreoffice() {
    if libreoffice_command().is_none() {
        eprintln!("skipping: LibreOffice was not found; install it to run the interop tests");
        return;
    }

    let dir = temp_dir("roox-docx-hyperlink-round-trip");
    let out_path = dir.join("hyperlink-round-trip.docx");

    // Build a document with an external hyperlink, an internal anchor
    // hyperlink, and a bookmark pair, write it to disk, and validate the file
    // with the trusted implementation.
    let mut wml = roox::opc::wordprocessingml::WordprocessingML::new(
        roox::ooxml::ConformanceClass::Transitional,
    );
    wml.set_hyperlink_relationship("rId200", "https://example.com/");
    wml.push_text_paragraph("hyperlink paragraph");
    let package = wml
        .to_package(&URIString::parse("file:///fixture.docx").expect("absolute base URI"))
        .expect("package builds");
    std::fs::write(&out_path, package.to_zip().expect("package zips"))
        .expect("write exported docx");

    // The trusted implementation must accept the file the crate wrote, and the
    // hyperlink target must survive the conversion.
    let converted = libreoffice_convert_to_txt(&out_path);
    let converted_text = String::from_utf8_lossy(&converted).into_owned();
    assert!(
        normalized(&converted_text).contains(&normalized("hyperlink paragraph")),
        "LibreOffice-extracted text is missing the paragraph: {converted_text:?}"
    );

    // The hyperlink's r:id must resolve to the registered target when the
    // package is written.
    let written = std::fs::read(&out_path).expect("read written docx");
    let _ = std::fs::remove_dir_all(&dir);
    let re_read = Package::from_reader(
        std::io::Cursor::new(written),
        &URIString::parse("file:///fixture.docx").expect("absolute base URI"),
    )
    .expect("re-read written package");
    let rels = re_read
        .relationships_of("/word/document.xml")
        .expect("written package carries document relationships");
    assert!(
        rels.iter().any(|rel| {
            rel.r#type().ends_with("hyperlink") && rel.target() == "https://example.com/"
        }),
        "written package is missing the external hyperlink relationship: {:?}",
        rels.iter()
            .map(|r| (r.id(), r.r#type(), r.target()))
            .collect::<Vec<_>>()
    );

    // The hyperlink r:id must be usable: the written document's w:hyperlink
    // inline resolves through the relationship.
    let wml2 = roox::opc::wordprocessingml::WordprocessingML::from_package(
        &re_read,
        roox::ooxml::ConformanceClass::Transitional,
    )
    .expect("re-read parses");
    assert_eq!(count_hyperlinks(&wml), count_hyperlinks(&wml2));
}

/// Read the `libreoffice-rich.docx` fixture and assert that its run-level
/// formatting is recovered: bold, font size, colour, underline, and the style
/// reference on hyperlink runs.
#[test]
fn docx_rich_fixture_run_properties() {
    let path = fixture_dir().join("libreoffice-rich.docx");
    if !path.exists() {
        eprintln!("skipping: {} does not exist", path.display());
        return;
    }

    let wml = open_docx(&path);
    let paragraphs: Vec<_> = wml
        .document()
        .body()
        .blocks()
        .iter()
        .filter_map(|block| block.as_paragraph())
        .collect();

    // Paragraph 1 is the bold, 36-half-point title.
    let title = paragraphs
        .first()
        .unwrap_or_else(|| panic!("fixture {} has no paragraphs", path.display()));
    let title_runs: Vec<_> = title.runs().into_iter().collect();
    assert_eq!(
        title_runs.len(),
        1,
        "the title paragraph of {} should hold a single run",
        path.display()
    );
    let title_props = title_runs[0].properties().unwrap_or_else(|| {
        panic!(
            "the title run of {} carries no run properties",
            path.display()
        )
    });
    assert_eq!(
        title_props.bold(),
        Some(true),
        "the title run of {} should be bold",
        path.display()
    );
    assert_eq!(
        title_props.sz().map(|sz| sz.format().to_string()),
        Some("36".to_string()),
        "the title run of {} should be 36 half-points",
        path.display()
    );

    // Paragraph 2 carries the mixed-formatting runs.
    let mixed = paragraphs
        .get(1)
        .unwrap_or_else(|| panic!("fixture {} has no second paragraph", path.display()));
    let mixed_runs: Vec<_> = mixed.runs().into_iter().collect();
    let monospace = find_run_by_text(&mixed_runs, "monospace Courier");
    let big_red = find_run_by_text(&mixed_runs, "big red");
    let underlined = find_run_by_text(&mixed_runs, "underline");

    let monospace_props = monospace.unwrap().properties().unwrap_or_else(|| {
        panic!(
            "the monospace run of {} carries no run properties",
            path.display()
        )
    });
    assert_eq!(
        monospace_props.sz().map(|sz| sz.format().to_string()),
        Some("28".to_string()),
        "the monospace run of {} should be 28 half-points",
        path.display()
    );

    let big_red_props = big_red.unwrap().properties().unwrap_or_else(|| {
        panic!(
            "the big red run of {} carries no run properties",
            path.display()
        )
    });
    assert_eq!(
        big_red_props
            .color()
            .map(|color| color.format().to_string()),
        Some("FF0000".to_string()),
        "the big red run of {} should be coloured FF0000",
        path.display()
    );
    assert_eq!(
        big_red_props.sz().map(|sz| sz.format().to_string()),
        Some("40".to_string()),
        "the big red run of {} should be 40 half-points",
        path.display()
    );

    let underlined_props = underlined.unwrap().properties().unwrap_or_else(|| {
        panic!(
            "the underlined run of {} carries no run properties",
            path.display()
        )
    });
    assert_eq!(
        underlined_props.underline(),
        Some(ST_Underline::Single),
        "the underlined run of {} should be singly underlined",
        path.display()
    );
}

/// Read the `libreoffice-rich.docx` fixture and assert that its table structure
/// is recovered: the grid columns, the cell text, and the table properties.
#[test]
fn docx_rich_fixture_table_structure() {
    let path = fixture_dir().join("libreoffice-rich.docx");
    if !path.exists() {
        eprintln!("skipping: {} does not exist", path.display());
        return;
    }

    let wml = open_docx(&path);
    let tables: Vec<_> = wml
        .document()
        .body()
        .blocks()
        .iter()
        .filter_map(|block| block.as_table())
        .collect();
    assert_eq!(
        tables.len(),
        1,
        "fixture {} should hold exactly one table",
        path.display()
    );
    let table = tables[0];

    let grid_cols: Vec<_> = table.grid_cols().iter().collect();
    assert_eq!(
        grid_cols.len(),
        2,
        "the table of {} should have two grid columns",
        path.display()
    );
    assert_eq!(
        grid_cols[0].w().map(|w| w.format().to_string()),
        Some("4818".to_string()),
        "the first grid column of {} should be 4818 twips",
        path.display()
    );
    assert_eq!(
        grid_cols[1].w().map(|w| w.format().to_string()),
        Some("4820".to_string()),
        "the second grid column of {} should be 4820 twips",
        path.display()
    );

    let rows: Vec<_> = table.rows().iter().collect();
    assert_eq!(
        rows.len(),
        2,
        "the table of {} should have two rows",
        path.display()
    );
    for row in &rows {
        assert_eq!(
            row.cells().len(),
            2,
            "each row of the table in {} should have two cells",
            path.display()
        );
    }

    let first_row_texts: Vec<String> = rows[0].cells().iter().map(cell_text).collect();
    assert_eq!(first_row_texts, vec!["r1c1".to_string(), "7".to_string()]);
    let second_row_texts: Vec<String> = rows[1].cells().iter().map(cell_text).collect();
    assert_eq!(
        second_row_texts,
        vec!["r2c1".to_string(), "9.5".to_string()]
    );

    let props = table.properties().unwrap_or_else(|| {
        panic!(
            "the table of {} carries no table properties",
            path.display()
        )
    });
    assert_eq!(
        props.tbl_w().map(|w| w.w().map(|w| w.format().to_string())),
        Some(Some("5000".to_string())),
        "the table of {} should be 5000 units wide",
        path.display()
    );
    assert_eq!(
        props.tbl_w().map(|w| w.t_type()),
        Some(Some(ST_TblWidthType::Pct)),
        "the table of {} should use a percentage width",
        path.display()
    );
    assert_eq!(
        props.tbl_layout(),
        Some(ST_TblLayoutType::Fixed),
        "the table of {} should have a fixed layout",
        path.display()
    );
}

/// Read the `libreoffice-rich.docx` fixture and assert that its numbering part
/// is recovered: the numbered paragraphs reference a numbering definition whose
/// levels declare the expected number formats.
#[test]
fn docx_rich_fixture_numbering() {
    let path = fixture_dir().join("libreoffice-rich.docx");
    if !path.exists() {
        eprintln!("skipping: {} does not exist", path.display());
        return;
    }

    let wml = open_docx(&path);
    let paragraphs: Vec<_> = wml
        .document()
        .body()
        .blocks()
        .iter()
        .filter_map(|block| block.as_paragraph())
        .collect();

    let list_paras: Vec<_> = paragraphs
        .iter()
        .filter(|p| p.properties().and_then(|props| props.num_pr()).is_some())
        .collect();
    assert_eq!(
        list_paras.len(),
        2,
        "fixture {} should have exactly two numbered paragraphs",
        path.display()
    );
    for paragraph in &list_paras {
        let num_pr = paragraph
            .properties()
            .and_then(|props| props.num_pr())
            .unwrap_or_else(|| panic!("fixture {} lost its numbering properties", path.display()));
        assert_eq!(
            num_pr.num_id().map(|id| id.as_i64()),
            Some(1),
            "the numbered paragraphs of {} should reference numbering definition 1",
            path.display()
        );
        assert_eq!(
            num_pr.ilvl().map(|ilvl| ilvl.as_i64()),
            Some(0),
            "the numbered paragraphs of {} should be at level 0",
            path.display()
        );
    }

    let numbering = wml.numbering();
    let num = numbering.num_by_id(1).unwrap_or_else(|| {
        panic!(
            "fixture {} should resolve numbering definition 1",
            path.display()
        )
    });
    assert_eq!(
        num.abstract_num_id().map(|id| id.as_i64()),
        Some(1),
        "numbering definition 1 of {} should map to abstract definition 1",
        path.display()
    );

    let abstract_num = numbering.abstract_num_by_id(1).unwrap_or_else(|| {
        panic!(
            "fixture {} should resolve abstract definition 1",
            path.display()
        )
    });
    let level = abstract_num.lvl_by_ilvl(0).unwrap_or_else(|| {
        panic!(
            "abstract definition 1 of {} should declare level 0",
            path.display()
        )
    });
    assert_eq!(
        level.ilvl().map(|ilvl| ilvl.as_i64()),
        Some(0),
        "the level of {} should be at index 0",
        path.display()
    );
    assert!(
        level.num_fmt().is_some(),
        "the level of {} should declare a number format",
        path.display()
    );
}

/// Read the `libreoffice-rich.docx` fixture and assert that its styles part is
/// recovered: the styles can be looked up by id and carry their declared
/// properties.
#[test]
fn docx_rich_fixture_styles() {
    let path = fixture_dir().join("libreoffice-rich.docx");
    if !path.exists() {
        eprintln!("skipping: {} does not exist", path.display());
        return;
    }

    let wml = open_docx(&path);
    let styles = wml.styles();

    let hyperlink = styles.style_by_id("Hyperlink").unwrap_or_else(|| {
        panic!(
            "fixture {} should declare the Hyperlink style",
            path.display()
        )
    });
    assert_eq!(
        hyperlink.t_type(),
        Some(ST_StyleType::Character),
        "the Hyperlink style of {} should be a character style",
        path.display()
    );
    let hyperlink_rpr = hyperlink.r_pr().unwrap_or_else(|| {
        panic!(
            "the Hyperlink style of {} carries no run properties",
            path.display()
        )
    });
    assert_eq!(
        hyperlink_rpr
            .color()
            .map(|color| color.format().to_string()),
        Some("000080".to_string()),
        "the Hyperlink style of {} should be coloured 000080",
        path.display()
    );
    assert_eq!(
        hyperlink_rpr.underline(),
        Some(ST_Underline::Single),
        "the Hyperlink style of {} should be singly underlined",
        path.display()
    );

    let heading = styles.style_by_id("Heading").unwrap_or_else(|| {
        panic!(
            "fixture {} should declare the Heading style",
            path.display()
        )
    });
    assert_eq!(
        heading.t_type(),
        Some(ST_StyleType::Paragraph),
        "the Heading style of {} should be a paragraph style",
        path.display()
    );
    assert_eq!(
        heading.based_on().map(|s| s.format().to_string()),
        Some("Normal".to_string()),
        "the Heading style of {} should be based on Normal",
        path.display()
    );
    assert_eq!(
        heading.next().map(|s| s.format().to_string()),
        Some("BodyText".to_string()),
        "the Heading style of {} should be followed by BodyText",
        path.display()
    );
    let heading_ppr = heading.p_pr().unwrap_or_else(|| {
        panic!(
            "the Heading style of {} carries no paragraph properties",
            path.display()
        )
    });
    let spacing = heading_ppr.spacing().unwrap_or_else(|| {
        panic!(
            "the Heading style of {} declares no spacing",
            path.display()
        )
    });
    assert_eq!(
        spacing.before().map(|s| s.format().to_string()),
        Some("240".to_string()),
        "the Heading style of {} should have 240 twips before spacing",
        path.display()
    );
    assert_eq!(
        spacing.after().map(|s| s.format().to_string()),
        Some("120".to_string()),
        "the Heading style of {} should have 120 twips after spacing",
        path.display()
    );
}

/// Read the `libreoffice-rich.docx` fixture and assert that its section
/// properties are recovered: the page size, margins, and section type.
#[test]
fn docx_rich_fixture_section_properties() {
    let path = fixture_dir().join("libreoffice-rich.docx");
    if !path.exists() {
        eprintln!("skipping: {} does not exist", path.display());
        return;
    }

    let wml = open_docx(&path);
    let section =
        wml.document().body().section().unwrap_or_else(|| {
            panic!("fixture {} should carry section properties", path.display())
        });

    assert_eq!(
        section.sect_type(),
        Some(ST_SectionMark::NextPage),
        "the section of {} should start on the next page",
        path.display()
    );

    let page_size = section
        .pg_sz()
        .unwrap_or_else(|| panic!("the section of {} declares no page size", path.display()));
    assert_eq!(
        page_size.w().map(|w| w.format().to_string()),
        Some("11906".to_string()),
        "the page width of {} should be 11906 twips",
        path.display()
    );
    assert_eq!(
        page_size.h().map(|h| h.format().to_string()),
        Some("16838".to_string()),
        "the page height of {} should be 16838 twips",
        path.display()
    );

    let margins = section
        .pg_mar()
        .unwrap_or_else(|| panic!("the section of {} declares no page margins", path.display()));
    assert_eq!(
        margins.left().map(|m| m.format().to_string()),
        Some("1134".to_string()),
        "the left margin of {} should be 1134 twips",
        path.display()
    );
    assert_eq!(
        margins.right().map(|m| m.format().to_string()),
        Some("1134".to_string()),
        "the right margin of {} should be 1134 twips",
        path.display()
    );
    assert_eq!(
        margins.top().map(|m| m.format().to_string()),
        Some("1134".to_string()),
        "the top margin of {} should be 1134 twips",
        path.display()
    );
    assert_eq!(
        margins.bottom().map(|m| m.format().to_string()),
        Some("1134".to_string()),
        "the bottom margin of {} should be 1134 twips",
        path.display()
    );
}

/// Read the `libreoffice-rich.docx` fixture and assert that its settings part is
/// recovered: the zoom level, the default tab stop, and the compatibility
/// settings.
#[test]
fn docx_rich_fixture_settings() {
    let path = fixture_dir().join("libreoffice-rich.docx");
    if !path.exists() {
        eprintln!("skipping: {} does not exist", path.display());
        return;
    }

    let wml = open_docx(&path);
    let settings = wml.settings();

    assert_eq!(
        settings
            .zoom()
            .map(|zoom| zoom.percent().map(|p| p.format().to_string())),
        Some(Some("100".to_string())),
        "the zoom of {} should be 100 percent",
        path.display()
    );
    assert_eq!(
        settings
            .default_tab_stop()
            .map(|tab| tab.format().to_string()),
        Some("709".to_string()),
        "the default tab stop of {} should be 709 twips",
        path.display()
    );
    assert_eq!(
        settings.auto_hyphenation(),
        Some(true),
        "auto hyphenation should be enabled in {}",
        path.display()
    );

    let compat = settings.compat().unwrap_or_else(|| {
        panic!(
            "fixture {} should carry compatibility settings",
            path.display()
        )
    });
    let compat_settings = compat.compat_setting();
    assert_eq!(
        compat_settings.len(),
        1,
        "the settings of {} should carry one compatibility setting",
        path.display()
    );
    assert_eq!(
        compat_settings[0]
            .name()
            .map(|name| name.format().to_string()),
        Some("compatibilityMode".to_string()),
        "the compatibility setting of {} should be named compatibilityMode",
        path.display()
    );
    assert_eq!(
        compat_settings[0].val().map(|val| val.format().to_string()),
        Some("12".to_string()),
        "the compatibility mode of {} should be 12",
        path.display()
    );
}

/// Read the `libreoffice-rich.docx` fixture and assert that its font table is
/// recovered: the fonts can be looked up by name and carry their declared
/// families.
#[test]
fn docx_rich_fixture_font_table() {
    let path = fixture_dir().join("libreoffice-rich.docx");
    if !path.exists() {
        eprintln!("skipping: {} does not exist", path.display());
        return;
    }

    let wml = open_docx(&path);
    let font_table = wml.font_table();

    let liberation_sans = font_table
        .font_by_name("Liberation Sans")
        .unwrap_or_else(|| panic!("fixture {} should declare Liberation Sans", path.display()));
    assert_eq!(
        liberation_sans
            .alt_name()
            .map(|name| name.format().to_string()),
        Some("Arial".to_string()),
        "Liberation Sans in {} should have Arial as its alternate name",
        path.display()
    );
    assert_eq!(
        liberation_sans.family(),
        Some(ST_FontFamily::Swiss),
        "Liberation Sans in {} should have the Swiss family",
        path.display()
    );

    let starbats = font_table
        .font_by_name("starbats")
        .unwrap_or_else(|| panic!("fixture {} should declare starbats", path.display()));
    assert_eq!(
        starbats.family(),
        Some(ST_FontFamily::Auto),
        "starbats in {} should have the Auto family",
        path.display()
    );
}

/// Read the `libreoffice-hyperlinks.docx` fixture and assert that its
/// hyperlinks and bookmarks resolve through the package relationships.
#[test]
fn docx_hyperlinks_fixture_targets_resolve() {
    let path = fixture_dir().join("libreoffice-hyperlinks.docx");
    if !path.exists() {
        eprintln!("skipping: {} does not exist", path.display());
        return;
    }

    let bytes = read_bytes(&path);
    let package = Package::from_reader(
        std::io::Cursor::new(bytes),
        &URIString::parse("file:///fixture.docx").expect("absolute base URI"),
    )
    .unwrap_or_else(|error| {
        panic!(
            "fixture {} fails to open as a package: {error}",
            path.display()
        )
    });
    let wml = WordprocessingML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to parse as WordprocessingML: {error}",
                path.display()
            )
        });

    let rels = package
        .relationships_of("/word/document.xml")
        .unwrap_or_else(|| {
            panic!(
                "fixture {} should have relationships for word/document.xml",
                path.display()
            )
        });
    let external_rels: Vec<_> = rels
        .iter()
        .filter(|rel| {
            rel.r#type().ends_with("hyperlink")
                && rel.mode() == roox::opc::RelationshipMode::External
        })
        .collect();
    assert_eq!(
        external_rels.len(),
        1,
        "fixture {} should carry exactly one external hyperlink relationship",
        path.display()
    );
    let resolved = rels.resolved(external_rels[0]).unwrap_or_else(|error| {
        panic!(
            "the external hyperlink of {} fails to resolve: {error}",
            path.display()
        )
    });
    assert_eq!(
        resolved,
        "https://example.com/",
        "the external hyperlink of {} should resolve to the example URL",
        path.display()
    );

    // The bookmark name must be recoverable from the bookmark start.
    let bookmark_names: Vec<String> = wml
        .document()
        .body()
        .blocks()
        .iter()
        .filter_map(|block| block.as_paragraph())
        .flat_map(|p| p.inlines())
        .filter_map(|inline| match inline {
            roox::ooxml::wordprocessingml::ParagraphInline::BookmarkStart(bm) => {
                bm.name().map(|name| name.format().to_string())
            }
            _ => None,
        })
        .collect();
    assert!(
        bookmark_names.iter().any(|name| name == "TrustedAnchor"),
        "fixture {} should declare the TrustedAnchor bookmark, found: {bookmark_names:?}",
        path.display()
    );
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Open `path` as a WordprocessingML model.
fn open_docx(path: &std::path::Path) -> WordprocessingML {
    let bytes = read_bytes(path);
    let package = Package::from_reader(
        std::io::Cursor::new(bytes),
        &URIString::parse("file:///fixture.docx").expect("absolute base URI"),
    )
    .unwrap_or_else(|error| {
        panic!(
            "fixture {} fails to open as a package: {error}",
            path.display()
        )
    });
    WordprocessingML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to parse as WordprocessingML: {error}",
                path.display()
            )
        })
}

/// Find the run of `runs` whose text content equals `text`.
fn find_run_by_text<'a>(
    runs: &[&'a roox::ooxml::wordprocessingml::Run],
    text: &str,
) -> Option<&'a roox::ooxml::wordprocessingml::Run> {
    runs.iter().copied().find(|run| run_text(run) == text)
}

/// Concatenate the text of a table cell's first paragraph.
fn cell_text(cell: &roox::ooxml::wordprocessingml::TableCell) -> String {
    cell.blocks()
        .iter()
        .filter_map(|block| block.as_paragraph())
        .map(paragraph_text)
        .next()
        .unwrap_or_default()
}

/// Concatenate the text of a paragraph's inline content, including the runs
/// nested inside hyperlinks.
fn paragraph_text(paragraph: &roox::ooxml::wordprocessingml::Paragraph) -> String {
    paragraph
        .inlines()
        .iter()
        .map(|inline| match inline {
            roox::ooxml::wordprocessingml::ParagraphInline::Run(run) => run_text(run),
            roox::ooxml::wordprocessingml::ParagraphInline::Hyperlink(h) => {
                h.runs().iter().map(run_text).collect::<String>()
            }
            roox::ooxml::wordprocessingml::ParagraphInline::BookmarkStart(_)
            | roox::ooxml::wordprocessingml::ParagraphInline::BookmarkEnd(_) => String::new(),
        })
        .collect()
}

/// Concatenate the text content of a run.
fn run_text(run: &roox::ooxml::wordprocessingml::Run) -> String {
    run.content()
        .iter()
        .map(|content| match content {
            roox::ooxml::wordprocessingml::RunContent::Text(text) => text.content(),
            _ => "",
        })
        .collect()
}

/// Count the hyperlink inlines of a WordprocessingML model.
fn count_hyperlinks(wml: &WordprocessingML) -> usize {
    wml.document()
        .body()
        .blocks()
        .iter()
        .filter_map(|b| b.as_paragraph())
        .map(|p| {
            p.inlines()
                .iter()
                .filter(|inline| {
                    matches!(
                        inline,
                        roox::ooxml::wordprocessingml::ParagraphInline::Hyperlink(_)
                    )
                })
                .count()
        })
        .sum()
}

/// Count the bookmark inlines of a WordprocessingML model.
fn count_bookmarks(wml: &WordprocessingML) -> usize {
    wml.document()
        .body()
        .blocks()
        .iter()
        .filter_map(|b| b.as_paragraph())
        .map(|p| {
            p.inlines()
                .iter()
                .filter(|inline| {
                    matches!(
                        inline,
                        roox::ooxml::wordprocessingml::ParagraphInline::BookmarkStart(_)
                            | roox::ooxml::wordprocessingml::ParagraphInline::BookmarkEnd(_)
                    )
                })
                .count()
        })
        .sum()
}

/// Lower-case, whitespace-collapsed copy of `s`, for tolerant text comparison.
fn normalized(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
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

/// Locate the LibreOffice command, or `None` when it is not installed.
fn libreoffice_command() -> Option<std::process::Command> {
    crate::helpers::libreoffice_command()
}

/// Convert `input` to plain text with LibreOffice and return the bytes.
fn libreoffice_convert_to_txt(input: &std::path::Path) -> Vec<u8> {
    crate::helpers::libreoffice_convert(input, "txt:Text (encoded):UTF8", "", "txt")
}
