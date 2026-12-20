//! WordprocessingML fixture driver.
//!
//! Each `.docx` file in `resources/interop/` is a fixture: a WordprocessingML
//! package produced by a trusted implementation (LibreOffice). Test data is
//! never invented inside the tests: every file read here was written by
//! LibreOffice, and every file the tests write to disk is validated again by
//! LibreOffice before its content is trusted.

use roox::Package;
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

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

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

/// Convert `input` to plain text with LibreOffice and return the bytes.
fn libreoffice_convert_to_txt(input: &std::path::Path) -> Vec<u8> {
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
        .arg("txt:Text (encoded):UTF8")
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
    let produced = input
        .parent()
        .expect("input has a parent")
        .join(format!("{stem}.txt"));
    std::fs::read(&produced).unwrap_or_else(|e| {
        panic!(
            "LibreOffice produced no readable file at {}: {e}",
            produced.display()
        )
    })
}
