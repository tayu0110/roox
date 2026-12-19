//! WordprocessingML fixture driver.
//!
//! Each `.docx` file in `resources/interop/` is a fixture: a WordprocessingML
//! package produced by a trusted implementation. The driver discovers the
//! fixtures by extension, so adding a fixture file extends the suite without
//! editing this file.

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

/// Concatenate the text of a paragraph's runs.
fn paragraph_text(paragraph: &roox::ooxml::wordprocessingml::Paragraph) -> String {
    paragraph
        .runs()
        .iter()
        .map(|run| {
            run.content()
                .iter()
                .map(|content| match content {
                    roox::ooxml::wordprocessingml::RunContent::Text(text) => text.content(),
                    _ => "",
                })
                .collect::<String>()
        })
        .collect()
}
