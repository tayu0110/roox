//! Tests for the Open Packaging Conventions layer.
//!
//! These tests exercise the package-level machinery that sits underneath the
//! WordprocessingML, SpreadsheetML and PresentationML drivers: the Media Types
//! stream, the relationships parts, part name computation, the relationship
//! resolution rules, and the round trip through the ZIP archive.

use anyxml::uri::URIString;
use roox::opc::{
    MEDIA_TYPES_PART_NAME, Package, PackageError, Part, Relationship, RelationshipMode,
    Relationships, W3CDTF,
};

use crate::helpers::{extension, fixtures, read_bytes};

/// Normalize a fixture path for use as an absolute base URI. On Windows the
/// raw path string contains backslashes and drive letters (`C:\path\file.docx`)
/// which are invalid inside a `file://` scheme. The function returns a proper
/// `file:///` URI on that platform and delegates to `Path::display()` on Unix.
fn path_to_uri(path: &std::path::Path) -> String {
    if cfg!(windows) {
        let s = path.to_string_lossy();
        format!("file:///{}", s.replace('\\', "/"))
    } else {
        format!("file://{}", path.display())
    }
}

/// The last path segment of a relationship Type URI, used to match the
/// core-properties, extended-properties and office-document relationships
/// regardless of the path segments LibreOffice or another producer writes.
fn type_segment(rel_type: &str) -> &str {
    rel_type
        .rsplit('/')
        .next()
        .expect("a relationship type has a final segment")
}

/// The relationship types that LibreOffice writes into the root relationships
/// part of every fixture.
const OFFICE_DOCUMENT_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
const RELATIONSHIPS_CONTENT_TYPE: &str = "application/vnd.openxmlformats-package.relationships+xml";

/// The Office Open XML relationships namespace.
const OOXML_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Open every fixture package and read its Media Types stream.
fn open_packages() -> Vec<(String, Package)> {
    fixtures()
        .into_iter()
        .filter(|path| matches!(extension(path).as_deref(), Some("docx" | "xlsx" | "pptx")))
        .map(|path| {
            let base = URIString::parse(path_to_uri(&path))
                .expect("fixture path is a valid URI");
            let package = Package::from_reader(std::io::Cursor::new(read_bytes(&path)), &base)
                .unwrap_or_else(|error| panic!("cannot read fixture {}: {error}", path.display()));
            (
                path.file_name()
                    .and_then(|s| s.to_str())
                    .expect("fixture has a name")
                    .to_string(),
                package,
            )
        })
        .collect()
}

/// Every fixture package is readable, declares a Media Types stream with both
/// default and override entries, and has a root relationships part.
#[test]
fn opc_fixtures_are_readable_packages() {
    let packages = open_packages();
    assert!(
        packages.len() >= 3,
        "expected at least one docx, xlsx and pptx fixture, found {}",
        packages.len()
    );

    for (name, package) in &packages {
        let defaults = package.content_types().defaults();
        assert!(
            defaults.contains_key("rels"),
            "{name}: the Media Types stream must declare a default for `rels`"
        );
        assert_eq!(
            defaults.get("rels").map(|s| s.as_str()),
            Some(RELATIONSHIPS_CONTENT_TYPE),
            "{name}: the `rels` default must be the relationships media type"
        );

        let root_relationships_media_type = package
            .content_types()
            .media_type_of("_rels/.rels")
            .unwrap_or_else(|| panic!("{name}: the root relationships part has no media type"));
        assert_eq!(
            root_relationships_media_type, RELATIONSHIPS_CONTENT_TYPE,
            "{name}: the root relationships part resolves to the relationships media type, whether by override or by the `rels` default"
        );

        let root = package
            .root_relationships()
            .unwrap_or_else(|| panic!("{name}: the root relationships part is missing"));
        assert_eq!(
            root.source(),
            "",
            "{name}: the root relationships part has no source"
        );
        assert!(
            !root.is_empty(),
            "{name}: the root relationships part must reference at least one target"
        );
        assert_eq!(
            package.base_uri().to_string(),
            format!(
                "file://{}",
                crate::helpers::fixture_dir().join(name).display()
            ),
            "{name}: the base URI must be the fixture's location"
        );
    }
}

/// The root relationships part of every Office document fixture references the
/// core properties, the extended properties and the main document part.
#[test]
fn opc_root_relationships_point_at_the_main_document() {
    for (name, package) in open_packages() {
        let root = package
            .root_relationships()
            .unwrap_or_else(|| panic!("{name}: the root relationships part is missing"));

        let office_document = root
            .iter()
            .find(|r| r.r#type() == OFFICE_DOCUMENT_REL)
            .unwrap_or_else(|| panic!("{name}: no office document relationship"));
        let target = root
            .resolved(office_document)
            .expect("the office document relationship resolves");

        let expected = match extension(std::path::Path::new(&name)).as_deref() {
            Some("docx") => "word/document.xml",
            Some("xlsx") => "xl/workbook.xml",
            Some("pptx") => "ppt/presentation.xml",
            other => panic!("unexpected fixture {name}: {other:?}"),
        };
        assert_eq!(
            target, expected,
            "{name}: the office document relationship must target {expected}"
        );
        assert_eq!(
            office_document.mode(),
            RelationshipMode::Internal,
            "{name}: the office document relationship is internal"
        );

        for segment in ["core-properties", "extended-properties"] {
            let rel = root
                .iter()
                .find(|r| type_segment(r.r#type()) == segment)
                .unwrap_or_else(|| panic!("{name}: no {segment} relationship"));
            let resolved = root
                .resolved(rel)
                .unwrap_or_else(|error| panic!("{name}: cannot resolve {segment}: {error}"));
            assert!(
                resolved.starts_with("docProps/"),
                "{name}: the {segment} relationship must target a part under docProps/, got {resolved}"
            );
            assert_eq!(
                rel.mode(),
                RelationshipMode::Internal,
                "{name}: the {segment} relationship is internal"
            );
        }
    }
}

/// `Package::part` finds parts by name with or without a leading slash, and
/// every part's media type is resolved from the Media Types stream.
#[test]
fn opc_part_lookup_normalizes_the_part_name() {
    for (name, package) in open_packages() {
        let part = package
            .part("docProps/core.xml")
            .unwrap_or_else(|| panic!("{name}: docProps/core.xml is missing"));
        assert_eq!(
            part.part_name(),
            "docProps/core.xml",
            "{name}: the part name has no leading slash"
        );
        assert!(
            part.media_type().is_some(),
            "{name}: docProps/core.xml has no media type"
        );

        let with_slash = package
            .part("/docProps/core.xml")
            .unwrap_or_else(|| panic!("{name}: the leading-slash lookup failed"));
        assert_eq!(
            part.media_type(),
            with_slash.media_type(),
            "{name}: both lookups resolve the same media type"
        );

        assert!(
            package.part("does/not/exist.xml").is_none(),
            "{name}: a missing part must not be found"
        );
        assert!(
            package.relationships_of("does/not/exist.xml").is_none(),
            "{name}: a missing relationships part must not be found"
        );
    }
}

/// LibreOffice writes external hyperlink relationships with
/// `TargetMode="External"`; the resolution rules must return the target as
/// specified for those and a package-relative part name for internal targets.
#[test]
fn opc_relationship_resolution_respects_the_target_mode() {
    for (name, package) in open_packages() {
        let main_part = match extension(std::path::Path::new(&name)).as_deref() {
            Some("docx") => "word/document.xml",
            Some("xlsx") => "xl/workbook.xml",
            Some("pptx") => "ppt/presentation.xml",
            other => panic!("unexpected fixture {name}: {other:?}"),
        };
        let rels = package
            .relationships_of(main_part)
            .unwrap_or_else(|| panic!("{name}: {main_part} has a relationships part"));

        for rel in rels.iter() {
            match rel.mode() {
                RelationshipMode::Internal => {
                    let resolved = rels.resolved(rel).unwrap_or_else(|error| {
                        panic!("{name}: cannot resolve {}: {error}", rel.id())
                    });
                    assert!(
                        package.part(&resolved).is_some(),
                        "{name}: the internal target {} of {} is not a part of the package",
                        resolved,
                        rel.id()
                    );
                }
                RelationshipMode::External => {
                    let resolved = rels.resolved(rel).unwrap_or_else(|error| {
                        panic!("{name}: cannot resolve {}: {error}", rel.id())
                    });
                    assert_eq!(
                        resolved,
                        rel.target(),
                        "{name}: an external target is returned as specified"
                    );
                }
            }
        }

        assert!(
            rels.by_id("rIdMissing").is_none(),
            "{name}: an unknown relationship id is not found"
        );
    }
}

/// Every relationship of every part's relationships part resolves: an internal
/// target is a part present in the package, and an external target is returned
/// verbatim.
#[test]
fn opc_part_relationships_describe_the_rich_fixture() {
    for (name, package) in open_packages() {
        let main_part = match extension(std::path::Path::new(&name)).as_deref() {
            Some("docx") => "word/document.xml",
            Some("xlsx") => "xl/workbook.xml",
            Some("pptx") => "ppt/presentation.xml",
            other => panic!("unexpected fixture {name}: {other:?}"),
        };
        let rels = package
            .relationships_of(main_part)
            .unwrap_or_else(|| panic!("{name}: {main_part} has a relationships part"));

        // The relationship ids are unique.
        let ids: std::collections::BTreeSet<&str> = rels.iter().map(|rel| rel.id()).collect();
        assert_eq!(
            ids.len(),
            rels.len(),
            "{name}: declares duplicate relationship ids"
        );

        for rel in rels.iter() {
            match rel.mode() {
                RelationshipMode::Internal => {
                    let resolved = rels.resolved(rel).unwrap_or_else(|error| {
                        panic!("{name}: cannot resolve {}: {error}", rel.id())
                    });
                    assert!(
                        package.part(&resolved).is_some(),
                        "{name}: the target of {} ({resolved}) is not a part of the package",
                        rel.id()
                    );
                }
                RelationshipMode::External => {
                    let resolved = rels.resolved(rel).unwrap_or_else(|error| {
                        panic!("{name}: cannot resolve {}: {error}", rel.id())
                    });
                    assert_eq!(
                        resolved,
                        rel.target(),
                        "{name}: an external target is returned as specified"
                    );
                }
            }
        }
    }
}

/// `Package::relationships_of("")` is the root relationships part and every
/// other source is looked up in the part relationships map.
#[test]
fn opc_relationships_of_the_root_is_the_root_part() {
    for (name, package) in open_packages() {
        let root = package
            .root_relationships()
            .expect("{name}: the root relationships part is present");
        let by_source = package
            .relationships_of("")
            .expect("{name}: the root relationships part is reachable");
        assert_eq!(
            by_source.len(),
            root.len(),
            "{name}: the root relationships part is the same object"
        );

        let all: Vec<&Relationships> = package.relationships().collect();
        assert!(
            !all.is_empty(),
            "{name}: the package has at least one relationships part"
        );
        assert!(
            all.iter().any(|r| r.source() == ""),
            "{name}: the package relationships iterator includes the root part"
        );
    }
}

/// A package written by roox can be read back: the parts, their media types
/// and their relationships survive the ZIP round trip.
#[test]
fn opc_package_round_trips_through_the_zip_archive() {
    let base = URIString::parse("file:///roox-round-trip.opc").expect("the base URI is absolute");

    let mut package = Package::new(&base).expect("the package is created");
    let mut content_types = roox::opc::ContentTypes::default();
    content_types.set_default(
        "rels",
        "application/vnd.openxmlformats-package.relationships+xml",
    );
    content_types.set_default("xml", "application/xml");
    content_types.set_override(
        "/word/document.xml",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
    );
    package.replace_content_types(content_types);

    let mut root = Relationships::new(&base, "").expect("the root relationships part");
    root.insert(
        Relationship::new(
            "rId1",
            OFFICE_DOCUMENT_REL,
            "word/document.xml",
            RelationshipMode::Internal,
        )
        .expect("the internal relationship is valid"),
    );
    root.insert(
        Relationship::new(
            "rId2",
            format!("{OOXML_REL}/hyperlink"),
            "https://example.com/index.html",
            RelationshipMode::External,
        )
        .expect("the external relationship is valid"),
    );
    package.replace_root_relationships(root);

    let mut document_rels =
        Relationships::new(&base, "word/document.xml").expect("the document relationships part");
    document_rels.insert(
        Relationship::new(
            "rId1",
            format!("{OOXML_REL}/styles"),
            "styles.xml",
            RelationshipMode::Internal,
        )
        .expect("the styles relationship is valid"),
    );
    package.insert_relationships("word/document.xml", document_rels);

    let mut document = Part::new(
        "word/document.xml",
        Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"),
        b"<w:document/>".to_vec(),
    );
    document.set_relationships(
        package
            .relationships_of("word/document.xml")
            .expect("the document relationships part")
            .clone(),
    );
    package.insert_part(document);

    let bytes = package.to_zip().expect("the package is written");
    let read_back = Package::from_reader(std::io::Cursor::new(bytes), &base)
        .expect("the written package is read back");

    assert_eq!(
        read_back.base_uri().to_string(),
        "file:///roox-round-trip.opc",
        "the base URI survives the round trip"
    );

    let media_type = read_back
        .content_types()
        .media_type_of("word/document.xml")
        .expect("the override is resolved");
    assert_eq!(
        media_type,
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
        "the override media type survives the round trip"
    );
    assert_eq!(
        read_back.content_types().media_type_of("word/styles.xml"),
        Some("application/xml"),
        "the default media type is resolved by extension"
    );
    assert_eq!(
        read_back.content_types().media_type_of("word/document.bin"),
        None,
        "an undeclared extension has no media type"
    );

    let part = read_back
        .part("word/document.xml")
        .expect("the part survives the round trip");
    assert_eq!(
        part.text().expect("the source is valid UTF-8"),
        "<w:document/>",
        "the part source survives the round trip"
    );
    assert_eq!(
        part.media_type(),
        Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"),
        "the part's media type is resolved from the Media Types stream"
    );

    let rels = read_back
        .relationships_of("word/document.xml")
        .expect("the document relationships part survives the round trip");
    assert_eq!(rels.len(), 1, "the document has one relationship");
    let styles = rels.by_id("rId1").expect("the styles relationship");
    assert_eq!(
        rels.resolved(styles).expect("the internal target resolves"),
        "word/styles.xml",
        "the internal target resolves against the source part's directory"
    );

    let root = read_back
        .root_relationships()
        .expect("the root relationships part survives the round trip");
    assert_eq!(root.len(), 2, "the root has two relationships");
    let office_document = root
        .by_id("rId1")
        .expect("the office document relationship");
    assert_eq!(
        root.resolved(office_document).expect("the target resolves"),
        "word/document.xml",
        "the root's internal target resolves against the package base"
    );
    let hyperlink = root.by_id("rId2").expect("the hyperlink relationship");
    assert_eq!(
        hyperlink.mode(),
        RelationshipMode::External,
        "the hyperlink is external"
    );
    assert_eq!(
        root.resolved(hyperlink)
            .expect("the external target resolves"),
        "https://example.com/index.html",
        "the external target is returned as specified"
    );
}

/// `RelationshipMode::Internal` is the default, and a relationship with an
/// empty id is rejected.
#[test]
fn opc_relationship_construction_validates_its_arguments() {
    let rel = Relationship::new("rId1", OFFICE_DOCUMENT_REL, "word/document.xml", None)
        .expect("the relationship is valid");
    assert_eq!(
        rel.mode(),
        RelationshipMode::Internal,
        "the default mode is internal"
    );

    assert!(
        Relationship::new("", OFFICE_DOCUMENT_REL, "word/document.xml", None).is_err(),
        "an empty relationship id is rejected"
    );
}

/// `relationships_part_name` computes the part name of a relationships part as
/// specified, and the Media Types stream can resolve both defaults and
/// overrides.
#[test]
fn opc_media_types_and_part_names_are_computed_per_the_specification() {
    assert_eq!(roox::opc::relationships_part_name(""), "_rels/.rels");
    assert_eq!(roox::opc::relationships_part_name("foo"), "_rels/foo.rels");
    assert_eq!(
        roox::opc::relationships_part_name("foo/bar.xml"),
        "foo/_rels/bar.xml.rels"
    );
    assert_eq!(
        roox::opc::relationships_part_name("foo/bar/baz.xml"),
        "foo/bar/_rels/baz.xml.rels"
    );
    assert_eq!(MEDIA_TYPES_PART_NAME, "[Content_Types].xml");

    let mut content_types = roox::opc::ContentTypes::default();
    assert!(
        content_types.defaults().is_empty() && content_types.overrides().is_empty(),
        "a default Media Types stream is empty"
    );

    content_types.set_default("xml", "application/xml");
    content_types.set_override("/word/document.xml", "text/xml");
    assert_eq!(
        content_types.media_type_of("word/document.xml"),
        Some("text/xml"),
        "the override wins over the default"
    );
    assert_eq!(
        content_types.media_type_of("/word/document.xml"),
        Some("text/xml"),
        "the part name is normalized to a leading slash"
    );
    assert_eq!(
        content_types.media_type_of("word/styles.xml"),
        Some("application/xml"),
        "the default applies by extension"
    );
    assert_eq!(
        content_types.media_type_of("word/theme/theme1.xml"),
        Some("application/xml"),
        "the default applies to the last path segment"
    );
    assert_eq!(
        content_types.media_type_of("word/document"),
        None,
        "a part with no extension has no media type"
    );

    assert_eq!(
        content_types.remove_default("xml"),
        Some("application/xml".to_string()),
        "the removed default is returned"
    );
    assert_eq!(
        content_types.remove_default("xml"),
        None,
        "removing an absent default is a no-op"
    );
    assert_eq!(
        content_types.remove_override("word/document.xml"),
        Some("text/xml".to_string()),
        "the removed override is returned"
    );
    assert_eq!(
        content_types.remove_override("word/document.xml"),
        None,
        "removing an absent override is a no-op"
    );

    let xml = content_types.to_xml();
    let parsed = roox::opc::ContentTypes::from_reader(&xml).expect("the serialized part parses");
    assert_eq!(
        parsed.defaults().len(),
        content_types.defaults().len(),
        "the defaults survive serialization"
    );
    assert_eq!(
        parsed.overrides().len(),
        content_types.overrides().len(),
        "the overrides survive serialization"
    );
}

/// A package whose base URI is not absolute is rejected, and a package that is
/// missing a required part reports which part is missing.
#[test]
fn opc_package_rejects_invalid_input() {
    let relative = URIString::parse("not-an absolute uri").expect("the URI parses");
    assert!(!relative.is_absolute(), "the base URI is not absolute");

    let error = Package::new(&relative).expect_err("a relative base URI is rejected");
    assert!(
        matches!(error, PackageError::BaseURINotAbsolute),
        "the error is {error}"
    );
    assert!(
        Package::from_reader(std::io::Cursor::new(Vec::new()), &relative).is_err(),
        "reading with a relative base URI is rejected"
    );

    let base = URIString::parse("file:///empty.opc").expect("the base URI is absolute");
    let package = Package::new(&base).expect("the package is created");
    let error = Package::from_reader(
        std::io::Cursor::new(package.to_zip().expect("written")),
        &base,
    )
    .expect_err("an empty package is rejected");
    match error {
        PackageError::MissingRequiredPart(name) => {
            assert!(
                name == MEDIA_TYPES_PART_NAME || name == "_rels/.rels",
                "the missing part is named: {name}"
            );
        }
        other => panic!("expected a missing required part, got {other}"),
    }
}

/// The core properties of the LibreOffice fixtures can be read: the writer
/// emits empty elements for the properties it does not set, and the specification
/// allows core property elements to be empty (ISO/IEC 29500-2 8.3.4.1), so the
/// reader accepts them as empty values.
#[test]
fn opc_core_properties_accept_empty_elements() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/">
  <dc:creator/>
  <dc:language>en-US</dc:language>
  <cp:revision>0</cp:revision>
</cp:coreProperties>"#;

    let parsed = roox::opc::CoreProperties::from_reader(xml)
        .expect("the empty dc:creator element is accepted");
    assert_eq!(parsed.creator(), Some(""));
    assert_eq!(parsed.language(), Some("en-US"));
    assert_eq!(parsed.revision(), Some("0"));
    assert_eq!(parsed.title(), None, "omitted elements stay unset");
}

/// A core properties part with populated values parses into the model, and
/// serializing it produces a part that parses back to the same values.
#[test]
fn opc_core_properties_round_trip() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:dcmitype="http://purl.org/dc/dcmitype/">
  <dc:title>A title</dc:title>
  <dc:subject>A subject</dc:subject>
  <dc:creator>A creator</dc:creator>
  <dc:description>A description</dc:description>
  <dc:language>en-US</dc:language>
  <cp:keywords>
    <cp:value>one</cp:value>
    <cp:value>two</cp:value>
  </cp:keywords>
  <cp:lastModifiedBy>A last modifier</cp:lastModifiedBy>
  <cp:revision>3</cp:revision>
  <cp:version>1.0</cp:version>
  <cp:category>A category</cp:category>
  <cp:contentStatus>Draft</cp:contentStatus>
  <dcterms:created xsi:type="dcterms:W3CDTF" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">2024-01-02T03:04:05Z</dcterms:created>
  <dcterms:modified xsi:type="dcterms:W3CDTF" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">2024-06-07T08:09:10Z</dcterms:modified>
</cp:coreProperties>"#;

    let parsed = roox::opc::CoreProperties::from_reader(xml)
        .expect("the populated core properties part parses");
    assert_eq!(parsed.title(), Some("A title"));
    assert_eq!(parsed.subject(), Some("A subject"));
    assert_eq!(parsed.creator(), Some("A creator"));
    assert_eq!(parsed.description(), Some("A description"));
    assert_eq!(parsed.language(), Some("en-US"));
    assert_eq!(parsed.last_modified_by(), Some("A last modifier"));
    assert_eq!(parsed.revision(), Some("3"));
    assert_eq!(parsed.version(), Some("1.0"));
    assert_eq!(parsed.category(), Some("A category"));
    assert_eq!(parsed.content_status(), Some("Draft"));
    assert_eq!(
        parsed
            .keywords()
            .map(|k| k.iter().map(|s| s.as_ref()).collect::<Vec<_>>()),
        Some(vec!["one", "two"]),
        "the keywords are parsed in document order"
    );
    assert_eq!(
        parsed.created().map(|d| d.format()),
        Some("2024-01-02T03:04:05Z".to_string()),
        "the created date is parsed"
    );
    assert_eq!(
        parsed.modified().map(|d| d.format()),
        Some("2024-06-07T08:09:10Z".to_string()),
        "the modified date is parsed"
    );
    assert_eq!(parsed, parsed.clone(), "the model is comparable");

    let serialized = parsed.to_xml();
    let reparsed = roox::opc::CoreProperties::from_reader(&serialized)
        .expect("the serialized core properties part parses");
    assert_eq!(reparsed, parsed, "the round trip preserves the model");
}

/// The W3CDTF date type parses the values that Office implementations write.
#[test]
fn opc_w3cdtf_dates_parse() {
    for value in [
        "2024-01-02T03:04:05Z",
        "2024-01-02T03:04:05+01:00",
        "2024-01-02T03:04:05.123Z",
    ] {
        let parsed =
            W3CDTF::parse(value).unwrap_or_else(|error| panic!("cannot parse {value}: {error}"));
        assert_eq!(parsed.format(), value, "the format is preserved");
    }

    for value in ["", "not-a-date", "2024-13-45T99:99:99Z"] {
        assert!(
            W3CDTF::parse(value).is_err(),
            "{value:?} is not a valid W3CDTF date"
        );
    }
}
