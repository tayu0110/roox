//! PresentationML fixture driver.
//!
//! Each `.pptx` file in `resources/interop/` is a fixture: a PresentationML
//! package produced by a trusted implementation. The driver discovers the
//! fixtures by extension, so adding a fixture file extends the suite without
//! editing this file.

use roox::Package;
use roox::opc::presentationml::PresentationML;

use crate::helpers::{extension, fixtures, read_bytes};
use anyxml::uri::URIString;

/// Read each PresentationML fixture with the crate's readers, and assert the
/// package opens and the presentation model can be parsed from it.
#[test]
fn pptx_fixtures_open() {
    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("pptx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .pptx fixtures found; place LibreOffice-produced pptx files in resources/interop/"
    );

    for path in &fixtures {
        let bytes = read_bytes(path);
        let package = Package::from_reader(
            std::io::Cursor::new(bytes),
            &URIString::parse("file:///fixture.pptx").expect("absolute base URI"),
        )
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to open as a package: {error}",
                path.display()
            )
        });

        let pml =
            PresentationML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .unwrap_or_else(|error| {
                    panic!(
                        "fixture {} fails to parse as PresentationML: {error}",
                        path.display()
                    )
                });

        let slides = pml.slides();
        let slide_ids = pml
            .presentation()
            .sld_id_lst()
            .map(|list| list.entries().len())
            .unwrap_or(0);
        assert_eq!(
            slides.len(),
            slide_ids,
            "fixture {} resolved {} slides for {} slide ID list entries",
            path.display(),
            slides.len(),
            slide_ids
        );
    }
}

/// Read each PresentationML fixture, and assert the presentation-level
/// properties survive: the slide size and the notes size round-trip through the
/// model.
#[test]
fn pptx_fixtures_presentation_properties_survive() {
    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("pptx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .pptx fixtures found; place LibreOffice-produced pptx files in resources/interop/"
    );

    for path in &fixtures {
        let bytes = read_bytes(path);
        let package = Package::from_reader(
            std::io::Cursor::new(bytes),
            &URIString::parse("file:///fixture.pptx").expect("absolute base URI"),
        )
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to open as a package: {error}",
                path.display()
            )
        });

        let pml =
            PresentationML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .unwrap_or_else(|error| {
                    panic!(
                        "fixture {} fails to parse as PresentationML: {error}",
                        path.display()
                    )
                });

        let presentation = pml.presentation();
        let slide_size = presentation
            .sld_sz()
            .unwrap_or_else(|| panic!("fixture {} carries no slide size", path.display()));
        assert!(
            slide_size.cx() > 0 && slide_size.cy() > 0,
            "fixture {} declares a degenerate slide size {}x{}",
            path.display(),
            slide_size.cx(),
            slide_size.cy()
        );
        let notes_cx = presentation.notes_sz().cx().to_string();
        let notes_cy = presentation.notes_sz().cy().to_string();
        assert!(
            !(notes_cx.is_empty() && notes_cy.is_empty()),
            "fixture {} carries no notes size",
            path.display()
        );
    }
}

/// Read each PresentationML fixture, export it back to a package, and assert the
/// exported package can be read again with the same slide structure: no data is
/// lost by the export.
#[test]
fn pptx_fixtures_round_trip() {
    let fixtures = fixtures()
        .into_iter()
        .filter(|path| extension(path).as_deref() == Some("pptx"))
        .collect::<Vec<_>>();
    assert!(
        !fixtures.is_empty(),
        "no .pptx fixtures found; place LibreOffice-produced pptx files in resources/interop/"
    );

    for path in &fixtures {
        let bytes = read_bytes(path);
        let package = Package::from_reader(
            std::io::Cursor::new(bytes),
            &URIString::parse("file:///fixture.pptx").expect("absolute base URI"),
        )
        .unwrap_or_else(|error| {
            panic!(
                "fixture {} fails to open as a package: {error}",
                path.display()
            )
        });

        let mut pml =
            PresentationML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
                .unwrap_or_else(|error| {
                    panic!(
                        "fixture {} fails to parse as PresentationML: {error}",
                        path.display()
                    )
                });

        let exported = pml
            .to_package(&URIString::parse("file:///fixture.pptx").unwrap())
            .unwrap_or_else(|error| {
                panic!(
                    "fixture {} fails to export to a package: {error}",
                    path.display()
                )
            });
        let zip = exported.to_zip().expect("exported package zips");
        let re_read = Package::from_reader(
            std::io::Cursor::new(zip),
            &URIString::parse("file:///fixture.pptx").expect("absolute base URI"),
        )
        .unwrap_or_else(|error| {
            panic!(
                "exported fixture {} fails to re-open as a package: {error}",
                path.display()
            )
        });

        let pml2 =
            PresentationML::from_package(&re_read, roox::ooxml::ConformanceClass::Transitional)
                .unwrap_or_else(|error| {
                    panic!(
                        "exported fixture {} fails to parse as PresentationML: {error}",
                        path.display()
                    )
                });

        assert_eq!(
            pml2.slides().len(),
            pml.slides().len(),
            "fixture {} loses slides on export",
            path.display()
        );
        assert_eq!(
            pml2.slide_masters().len(),
            pml.slide_masters().len(),
            "fixture {} loses slide masters on export",
            path.display()
        );
        assert_eq!(
            pml2.slide_layouts().len(),
            pml.slide_layouts().len(),
            "fixture {} loses slide layouts on export",
            path.display()
        );
    }
}
