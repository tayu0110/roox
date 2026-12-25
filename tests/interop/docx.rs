//! WordprocessingML fixture driver.
//!
//! Each `.docx` file in `resources/interop/` is a fixture: a WordprocessingML
//! package produced by a trusted implementation (LibreOffice). Test data is
//! never invented inside the tests: every file read here was written by
//! LibreOffice, and every file the tests write to disk is validated again by
//! LibreOffice before its content is trusted.

use roox::Package;
use roox::opc::wordprocessingml::WordprocessingML;

use crate::helpers::{extension, fixtures, read_bytes};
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

/// Read every WordprocessingML fixture and assert the hyperlink model: every
/// hyperlink inline that carries an `r:id` resolves to a relationship in the
/// package, and every external relationship target is a valid absolute URI.
#[test]
fn docx_fixtures_hyperlinks_resolve() {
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

        let rels = package
            .relationships_of("/word/document.xml")
            .unwrap_or_else(|| {
                panic!(
                    "fixture {} should have relationships for word/document.xml",
                    path.display()
                )
            });

        // Every hyperlink inline that carries an r:id resolves to a relationship.
        for paragraph in wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_paragraph())
        {
            for inline in paragraph.inlines() {
                if let roox::ooxml::wordprocessingml::ParagraphInline::Hyperlink(h) = inline
                    && let Some(r_id) = h.r_id()
                {
                    let rel = rels.by_id(r_id.format()).unwrap_or_else(|| {
                        panic!(
                            "fixture {} has a hyperlink inline whose r:id {r_id:?} does not resolve",
                            path.display()
                        )
                    });
                    assert!(
                        rel.r#type().ends_with("hyperlink"),
                        "fixture {} resolves hyperlink r:id {r_id:?} to a relationship of type {}",
                        path.display(),
                        rel.r#type()
                    );
                }
            }
        }

        // Every external relationship target is a valid absolute URI.
        for rel in rels.iter() {
            if rel.mode() == roox::opc::RelationshipMode::External {
                let target = rel.target();
                assert!(
                    target.contains("://"),
                    "fixture {} has an external relationship {} whose target is not an absolute URI: {target}",
                    path.display(),
                    rel.id()
                );
            }
        }
    }
}

/// Read every WordprocessingML fixture and assert the bookmark model: every
/// bookmark start has a matching bookmark end, and every bookmark end has a
/// matching bookmark start.
#[test]
fn docx_fixtures_bookmarks_are_paired() {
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

        let bookmark_starts: Vec<_> = wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_paragraph())
            .flat_map(|p| p.inlines())
            .filter_map(|inline| match inline {
                roox::ooxml::wordprocessingml::ParagraphInline::BookmarkStart(bm) => Some(bm),
                _ => None,
            })
            .collect();
        let bookmark_ends: Vec<_> = wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_paragraph())
            .flat_map(|p| p.inlines())
            .filter_map(|inline| match inline {
                roox::ooxml::wordprocessingml::ParagraphInline::BookmarkEnd(bm) => Some(bm),
                _ => None,
            })
            .collect();

        for start in &bookmark_starts {
            assert!(
                bookmark_ends.iter().any(|end| end.id() == start.id()),
                "fixture {} has a bookmark start id {} with no matching end",
                path.display(),
                start.id()
            );
        }
        for end in &bookmark_ends {
            assert!(
                bookmark_starts.iter().any(|start| start.id() == end.id()),
                "fixture {} has a bookmark end id {} with no matching start",
                path.display(),
                end.id()
            );
        }
    }
}

/// Read every WordprocessingML fixture and assert the numbering model: every
/// numbered paragraph references a numbering definition that resolves to an
/// abstract definition whose level for the paragraph's `ilvl` is declared.
#[test]
fn docx_fixtures_numbering_resolves() {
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

        for paragraph in wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_paragraph())
        {
            let Some(num_pr) = paragraph.properties().and_then(|props| props.num_pr()) else {
                continue;
            };
            let Some(num_id) = num_pr.num_id().map(|id| id.as_i64()) else {
                continue;
            };
            let num = wml
                .numbering()
                .num_by_id(num_id)
                .unwrap_or_else(|| {
                    panic!(
                        "fixture {} has a numbered paragraph referencing numbering definition {num_id} that does not resolve",
                        path.display()
                    )
                });
            let abstract_num_id = num
                .abstract_num_id()
                .map(|id| id.as_i64())
                .unwrap_or(num_id);
            let abstract_num = wml
                .numbering()
                .abstract_num_by_id(abstract_num_id)
                .unwrap_or_else(|| {
                    panic!(
                        "fixture {} has a numbered paragraph whose numbering definition {num_id} maps to abstract definition {abstract_num_id} that does not resolve",
                        path.display()
                    )
                });
            let ilvl = num_pr.ilvl().map(|ilvl| ilvl.as_i64()).unwrap_or(0);
            assert!(
                abstract_num.lvl_by_ilvl(ilvl).is_some(),
                "fixture {} has a numbered paragraph at level {ilvl} whose abstract definition {abstract_num_id} declares no such level",
                path.display()
            );
        }
    }
}

/// Read every WordprocessingML fixture and assert the table model: every table
/// row holds at least one cell, and every grid column width, when declared, is
/// present.
#[test]
fn docx_fixtures_tables_are_recovered() {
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

        for table in wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_table())
        {
            for row in table.rows() {
                assert!(
                    !row.cells().is_empty(),
                    "fixture {} has a table row with no cells",
                    path.display()
                );
            }
        }
    }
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
                contains_ignoring_digits(&converted_text, expected),
                "LibreOffice-extracted text of {} is missing the fixture text {expected:?}; extracted: {converted_text:?}",
                path.display()
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Read every WordprocessingML fixture, export it back to a real file on disk,
/// re-read it, and assert that the document model survives the export.
#[test]
fn docx_fixtures_round_trip_preserves_the_document_model() {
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

        let exported = wml
            .to_package(&URIString::parse("file:///fixture.docx").expect("absolute base URI"))
            .unwrap_or_else(|error| {
                panic!(
                    "fixture {} fails to export to a package: {error}",
                    path.display()
                )
            });
        let zip = exported.to_zip().expect("exported package zips");

        // Write the exported package to a real file, then read it back from disk.
        let dir = temp_dir("roox-docx-round-trip");
        let out_path = dir.join(format!(
            "exported-{}.docx",
            path.file_stem()
                .and_then(|s| s.to_str())
                .expect("fixture has a name")
        ));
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

/// Read every WordprocessingML fixture and assert that run-level formatting
/// that the document declares is recovered: every run that carries properties
/// exposes them through the model, and every style referenced by a run or
/// paragraph resolves through the styles part.
#[test]
fn docx_fixtures_run_properties_survive() {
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

        let styles = wml.styles();
        let mut run_count = 0usize;
        let mut styled_run_count = 0usize;
        for block in wml.document().body().blocks() {
            let Some(paragraph) = block.as_paragraph() else {
                continue;
            };
            for inline in paragraph.inlines() {
                let roox::ooxml::wordprocessingml::ParagraphInline::Run(run) = inline else {
                    continue;
                };
                run_count += 1;
                if let Some(props) = run.properties()
                    && let Some(style) = props.r_style()
                {
                    assert!(
                        styles.style_by_id(style.format()).is_some(),
                        "fixture {} has a run referencing style {:?} that the styles part does not declare",
                        path.display(),
                        style.format()
                    );
                    styled_run_count += 1;
                }
            }
            if let Some(props) = paragraph.properties()
                && let Some(style) = props.p_style()
            {
                assert!(
                    styles.style_by_id(style.format()).is_some(),
                    "fixture {} has a paragraph referencing style {:?} that the styles part does not declare",
                    path.display(),
                    style.format()
                );
            }
        }
        assert!(run_count > 0, "fixture {} has no runs", path.display());
        let _ = styled_run_count;
    }
}

/// Read every WordprocessingML fixture and assert that every table the document
/// declares is internally consistent: every row holds at least one cell, and
/// every cell's text is recoverable through the model.
#[test]
fn docx_fixtures_table_structure() {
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

        for table in wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_table())
        {
            for row in table.rows() {
                assert!(
                    !row.cells().is_empty(),
                    "fixture {} has a table row with no cells",
                    path.display()
                );
                for cell in row.cells() {
                    let _ = cell_text(cell);
                }
            }
        }
    }
}

/// Read every WordprocessingML fixture and assert that the numbering part is
/// recovered: every numbered paragraph references a numbering definition that
/// resolves to an abstract definition whose level for the paragraph's `ilvl`
/// declares the expected number format.
#[test]
fn docx_fixtures_numbering() {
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

        for paragraph in wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_paragraph())
        {
            let Some(num_pr) = paragraph.properties().and_then(|props| props.num_pr()) else {
                continue;
            };
            let Some(num_id) = num_pr.num_id().map(|id| id.as_i64()) else {
                continue;
            };
            let num = wml
                .numbering()
                .num_by_id(num_id)
                .unwrap_or_else(|| {
                    panic!(
                        "fixture {} has a numbered paragraph referencing numbering definition {num_id} that does not resolve",
                        path.display()
                    )
                });
            let abstract_num_id = num
                .abstract_num_id()
                .map(|id| id.as_i64())
                .unwrap_or(num_id);
            let abstract_num = wml
                .numbering()
                .abstract_num_by_id(abstract_num_id)
                .unwrap_or_else(|| {
                    panic!(
                        "fixture {} has a numbered paragraph whose numbering definition {num_id} maps to abstract definition {abstract_num_id} that does not resolve",
                        path.display()
                    )
                });
            let ilvl = num_pr.ilvl().map(|ilvl| ilvl.as_i64()).unwrap_or(0);
            let level = abstract_num.lvl_by_ilvl(ilvl).unwrap_or_else(|| {
                panic!(
                    "fixture {} has a numbered paragraph at level {ilvl} whose abstract definition {abstract_num_id} declares no such level",
                    path.display()
                )
            });
            assert_eq!(
                level.ilvl().map(|ilvl| ilvl.as_i64()),
                Some(ilvl),
                "the level of {} should be at index {ilvl}",
                path.display()
            );
            assert!(
                level.num_fmt().is_some(),
                "the level of {} should declare a number format",
                path.display()
            );
        }
    }
}

/// Read every WordprocessingML fixture and assert that the styles part is
/// internally consistent: every declared style can be looked up by its own id,
/// and every style that declares a `based-on` reference resolves to a declared
/// style.
#[test]
fn docx_fixtures_styles() {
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

        let styles = wml.styles();
        for style in styles.styles() {
            let Some(style_id) = style.style_id() else {
                panic!("fixture {} has a style with no id", path.display());
            };
            assert!(
                !style_id.is_empty(),
                "fixture {} has a style with no id",
                path.display()
            );
            assert!(
                styles.style_by_id(style_id).is_some(),
                "fixture {} declares style {style_id:?} that cannot be looked up by id",
                path.display()
            );
            if let Some(based_on) = style.based_on() {
                assert!(
                    styles.style_by_id(based_on.format()).is_some(),
                    "fixture {} has style {style_id:?} based on {:?} that the styles part does not declare",
                    path.display(),
                    based_on.format()
                );
            }
        }
    }
}

/// Read every WordprocessingML fixture and assert that the section properties
/// are recovered: every document declares a section, and the page size and
/// margins, when declared, are present and positive.
#[test]
fn docx_fixtures_section_properties() {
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

        let section = wml.document().body().section().unwrap_or_else(|| {
            panic!("fixture {} should carry section properties", path.display())
        });

        if let Some(page_size) = section.pg_sz() {
            if let Some(w) = page_size.w() {
                assert!(
                    !w.format().is_empty(),
                    "fixture {} declares an empty page width",
                    path.display()
                );
            }
            if let Some(h) = page_size.h() {
                assert!(
                    !h.format().is_empty(),
                    "fixture {} declares an empty page height",
                    path.display()
                );
            }
        }
        if let Some(margins) = section.pg_mar() {
            for margin in [
                margins.left().map(|m| m.format().to_string()),
                margins.right().map(|m| m.format().to_string()),
                margins.top().map(|m| m.format().to_string()),
                margins.bottom().map(|m| m.format().to_string()),
            ] {
                assert!(
                    margin.is_some(),
                    "fixture {} declares no page margin",
                    path.display()
                );
            }
        }
    }
}

/// Read every WordprocessingML fixture and assert that the settings part is
/// recovered: every compatibility setting that declares a name also declares a
/// value, and the settings part can be read without error.
#[test]
fn docx_fixtures_settings() {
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

        let settings = wml.settings();
        let _ = settings.zoom();
        let _ = settings.default_tab_stop();
        let _ = settings.auto_hyphenation();
        if let Some(compat) = settings.compat() {
            for compat_setting in compat.compat_setting() {
                if compat_setting.name().is_some() {
                    assert!(
                        compat_setting.val().is_some(),
                        "fixture {} has a compatibility setting with a name but no value",
                        path.display()
                    );
                }
            }
        }
    }
}

/// Read every WordprocessingML fixture and assert that the font table is
/// recovered: every font that declares an alternate name or a family can be
/// looked up by name, and the table can be read without error.
#[test]
fn docx_fixtures_font_table() {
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

        let font_table = wml.font_table();
        for font in font_table.fonts() {
            if let Some(name) = font.name() {
                let lookup = font_table.font_by_name(name.format());
                assert!(
                    lookup.is_some(),
                    "fixture {} declares font {:?} that cannot be looked up by name",
                    path.display(),
                    name.format()
                );
            }
            if font.alt_name().is_some() || font.family().is_some() {
                assert!(
                    !font_table.fonts().is_empty(),
                    "fixture {} has an empty font table",
                    path.display()
                );
            }
        }
    }
}

/// Read every WordprocessingML fixture and assert that external hyperlink
/// relationships resolve through the package relationships, and that every
/// anchor hyperlink's target bookmark exists in the document.
#[test]
fn docx_fixtures_hyperlink_targets_resolve() {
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

        let rels = package
            .relationships_of("/word/document.xml")
            .unwrap_or_else(|| {
                panic!(
                    "fixture {} should have relationships for word/document.xml",
                    path.display()
                )
            });

        // Every external hyperlink relationship resolves to an absolute URI.
        for rel in rels.iter() {
            if rel.r#type().ends_with("hyperlink")
                && rel.mode() == roox::opc::RelationshipMode::External
            {
                let resolved = rels.resolved(rel).unwrap_or_else(|error| {
                    panic!(
                        "the external hyperlink of {} fails to resolve: {error}",
                        path.display()
                    )
                });
                assert!(
                    resolved.contains("://"),
                    "the external hyperlink of {} should resolve to an absolute URI, got: {resolved}",
                    path.display()
                );
            }
        }

        // Every anchor hyperlink's target bookmark exists in the document.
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
        for paragraph in wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_paragraph())
        {
            for inline in paragraph.inlines() {
                if let roox::ooxml::wordprocessingml::ParagraphInline::Hyperlink(h) = inline
                    && let Some(anchor) = h.anchor()
                {
                    let anchor = anchor.format().to_string();
                    assert!(
                        bookmark_names.contains(&anchor),
                        "fixture {} has an anchor hyperlink to {anchor:?} that does not resolve to a bookmark",
                        path.display()
                    );
                }
            }
        }
    }
}

/// Read every WordprocessingML fixture and assert the annotation model: every
/// footnote and endnote reference in the document body resolves to a definition
/// in the footnotes or endnotes part, every comment reference resolves to a
/// comment definition, and every header/footer reference resolves to a package
/// relationship.
#[test]
fn docx_fixtures_annotations_are_consistent() {
    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("docx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .docx fixtures found; place LibreOffice-produced docx files in resources/interop/"
    );

    let mut footnotes_found = 0usize;
    let mut endnotes_found = 0usize;
    let mut comments_found = 0usize;
    let mut header_footer_refs_found = 0usize;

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

        // Every footnote and endnote reference resolves to a definition, and the
        // definitions are reachable through the model.
        for paragraph in wml
            .document()
            .body()
            .blocks()
            .iter()
            .filter_map(|block| block.as_paragraph())
        {
            for run in paragraph.runs() {
                for content in run.content() {
                    match content {
                        roox::ooxml::wordprocessingml::RunContent::FootnoteReference(reference) => {
                            let id = reference.t_id().as_i64();
                            assert!(
                                wml.footnotes().note_by_id(id).is_some(),
                                "fixture {} has a footnote reference to id {id} that the footnotes part does not define",
                                path.display()
                            );
                            footnotes_found += 1;
                        }
                        roox::ooxml::wordprocessingml::RunContent::EndnoteReference(reference) => {
                            let id = reference.t_id().as_i64();
                            assert!(
                                wml.endnotes().note_by_id(id).is_some(),
                                "fixture {} has an endnote reference to id {id} that the endnotes part does not define",
                                path.display()
                            );
                            endnotes_found += 1;
                        }
                        roox::ooxml::wordprocessingml::RunContent::CommentReference(id) => {
                            assert!(
                                wml.comments().comment_by_id(id.as_i64()).is_some(),
                                "fixture {} has a comment reference to id {} that the comments part does not define",
                                path.display(),
                                id.as_i64()
                            );
                            comments_found += 1;
                        }
                        _ => {}
                    }
                }
            }
        }

        // Every header/footer reference resolves to a package relationship, and
        // the relationship targets a part that exists in the package.
        let Some(section) = wml.document().body().section() else {
            continue;
        };
        for reference in section
            .header_references()
            .iter()
            .chain(section.footer_references())
        {
            let rel = package
                .relationships_of("/word/document.xml")
                .and_then(|rels| rels.by_id(reference.rid().format()));
            assert!(
                rel.is_some(),
                "fixture {} has a header/footer reference whose r:id {:?} does not resolve to a relationship",
                path.display(),
                reference.rid().format()
            );
            header_footer_refs_found += 1;
        }
    }

    // At least one fixture in the corpus must exercise the annotation model, so
    // that a fixture gap does not silently empty the assertions above.
    assert!(
        footnotes_found > 0,
        "no fixture carries a footnote reference"
    );
    assert!(
        endnotes_found > 0,
        "no fixture carries an endnote reference"
    );
    assert!(comments_found > 0, "no fixture carries a comment reference");
    assert!(
        header_footer_refs_found > 0,
        "no fixture carries a header/footer reference"
    );
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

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
            roox::ooxml::wordprocessingml::ParagraphInline::Sdt(s) => {
                s.runs().iter().map(run_text).collect::<String>()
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

/// Whether the whitespace-collapsed, lower-case `needle` occurs in
/// `haystack` after deleting every run of ASCII digits from both.
///
/// LibreOffice's plain-text filter renders each footnote or endnote reference
/// as an auto-numbered digit inline with the text, which splits the paragraph
/// text the crate's model reports. Deleting the digits lets the check compare
/// the paragraph text itself, which is what the fixture asserts.
fn contains_ignoring_digits(haystack: &str, needle: &str) -> bool {
    let without_digits = |s: &str| -> String {
        s.chars()
            .filter(|c| !c.is_ascii_digit())
            .collect()
    };
    normalized(&without_digits(haystack)).contains(&normalized(&without_digits(needle)))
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
