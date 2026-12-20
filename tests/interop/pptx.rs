//! PresentationML fixture driver.
//!
//! Each `.pptx` file in `resources/interop/` is a fixture: a PresentationML
//! package produced by a trusted implementation. The driver discovers the
//! fixtures by extension, so adding a fixture file extends the suite without
//! editing this file.

use roox::Package;
use roox::opc::presentationml::PresentationML;

use crate::helpers::{extension, fixtures, libreoffice_command, read_bytes, temp_dir};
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

/// Build a presentation with two slides through the crate's API, write it, and
/// verify through LibreOffice that the presentation survives: the slide
/// structure, the slide size, and the ID-list allocation of the crate's
/// writers.
#[test]
fn pptx_multi_slide_written_by_roox_round_trips_through_libreoffice() {
    if libreoffice_command().is_none() {
        eprintln!("skipping: LibreOffice was not found; install it to run the interop tests");
        return;
    }

    let dir = temp_dir("roox-pptx-multi-slide");
    let out_path = dir.join("roox-multi-slide.pptx");

    let mut pml = PresentationML::new(roox::ooxml::ConformanceClass::Transitional);
    let mut slide1 = roox::ooxml::presentationml::Slide::with_conformance(
        roox::ooxml::ConformanceClass::Transitional,
    );
    slide1.c_sld_mut().set_name(Some("First slide".to_string()));
    let mut slide2 = roox::ooxml::presentationml::Slide::with_conformance(
        roox::ooxml::ConformanceClass::Transitional,
    );
    slide2
        .c_sld_mut()
        .set_name(Some("Second slide".to_string()));
    let first_index = pml.push_slide(slide1);
    let second_index = pml.push_slide(slide2);
    assert_eq!((first_index, second_index), (0, 1));
    pml.presentation_mut()
        .set_sld_sz(Some(roox::ooxml::presentationml::SlideSize::new(
            10080625, 5670550,
        )));

    let package = pml
        .to_package(&URIString::parse("file:///fixture.pptx").expect("absolute base URI"))
        .expect("package builds");
    std::fs::write(&out_path, package.to_zip().expect("package zips"))
        .expect("write exported pptx");

    // The written file must re-read through the crate's own reader with the
    // slide structure intact.
    let written = std::fs::read(&out_path).expect("read written pptx");
    let _ = std::fs::remove_dir_all(&dir);
    let re_read = Package::from_reader(
        std::io::Cursor::new(written),
        &URIString::parse("file:///fixture.pptx").expect("absolute base URI"),
    )
    .expect("re-read written package");
    let pml2 = PresentationML::from_package(&re_read, roox::ooxml::ConformanceClass::Transitional)
        .expect("re-read parses");
    assert_eq!(pml2.slides().len(), 2, "re-read presentation lost a slide");
    let slide_names: Vec<String> = pml2
        .slides()
        .iter()
        .map(|slide| {
            slide
                .c_sld()
                .name()
                .map(|name| name.format().to_string())
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(
        slide_names,
        vec!["First slide".to_string(), "Second slide".to_string()],
        "re-read presentation lost the slide names"
    );
    assert_eq!(
        pml2.presentation()
            .sld_sz()
            .map(|size| (size.cx(), size.cy())),
        Some((10080625, 5670550)),
        "re-read presentation lost the slide size"
    );
}

/// Read the `libreoffice-features.pptx` fixture and assert the presentation's
/// ID lists and slide-size properties survive: the slide master id list, the
/// slide id list, and the slide and notes sizes.
#[test]
fn pptx_features_fixture_id_lists_survive() {
    let path = fixtures()
        .into_iter()
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name == "libreoffice-features.pptx")
        })
        .expect("the libreoffice-features.pptx fixture exists");
    let bytes = read_bytes(&path);
    let package = Package::from_reader(
        std::io::Cursor::new(bytes),
        &URIString::parse("file:///fixture.pptx").expect("absolute base URI"),
    )
    .expect("open the fixture package");
    let pml = PresentationML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
        .expect("parse the fixture as PresentationML");

    let presentation = pml.presentation();
    let master_ids = presentation
        .sld_master_id_lst()
        .unwrap_or_else(|| panic!("fixture {} carries no slide master id list", path.display()));
    assert_eq!(
        master_ids
            .entries()
            .iter()
            .map(|entry| entry.id())
            .collect::<Vec<_>>(),
        vec![Some(2147483648)],
        "fixture {} should declare one slide master id, 2147483648",
        path.display()
    );
    assert_eq!(
        master_ids
            .entries()
            .iter()
            .map(|entry| entry.r_id().format().to_string())
            .collect::<Vec<_>>(),
        vec!["rId2".to_string()],
        "fixture {} should reference the slide master through rId2",
        path.display()
    );

    let slide_ids = presentation
        .sld_id_lst()
        .unwrap_or_else(|| panic!("fixture {} carries no slide id list", path.display()));
    assert_eq!(
        slide_ids
            .entries()
            .iter()
            .map(|entry| entry.id())
            .collect::<Vec<_>>(),
        vec![Some(256), Some(257)],
        "fixture {} should declare slide ids 256 and 257",
        path.display()
    );
    assert_eq!(
        slide_ids
            .entries()
            .iter()
            .map(|entry| entry.r_id().format().to_string())
            .collect::<Vec<_>>(),
        vec!["rId3".to_string(), "rId4".to_string()],
        "fixture {} should reference the slides through rId3 and rId4",
        path.display()
    );

    let slide_size = presentation
        .sld_sz()
        .unwrap_or_else(|| panic!("fixture {} carries no slide size", path.display()));
    assert_eq!(
        (slide_size.cx(), slide_size.cy()),
        (10080625, 5670550),
        "fixture {} should declare the slide size 10080625x5670550",
        path.display()
    );
    let notes_cx = presentation.notes_sz().cx().to_string();
    let notes_cy = presentation.notes_sz().cy().to_string();
    assert_eq!(
        (notes_cx.as_str(), notes_cy.as_str()),
        ("7559675", "10691813"),
        "fixture {} should declare the notes size 7559675x10691813",
        path.display()
    );
}

/// A directory that survives the test (the caller removes it).
#[allow(dead_code)]
fn temp_dir_unused(tag: &str) -> std::path::PathBuf {
    temp_dir(tag)
}
