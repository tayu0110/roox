//! WordprocessingML (a Word document, the `.docx` family) part support.
//!
//! This bridges the OPC [`Package`](super::Package) to the WordprocessingML
//! main document model in [`crate::ooxml::wordprocessingml`]. A WordprocessingML
//! document is stored in the package as:
//!
//! - the main document part `word/document.xml`, whose media type is the
//!   well-known `application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml`;
//! - a relationship of type
//!   `application/vnd.openxmlformats-officedocument.relationships.officeDocument`
//!   from the package to that part.
//!
//! [`WordprocessingML::from_package`] resolves the main document part through
//! the `officeDocument` relationship, validates it against the correct schema
//! for the conformance class, and maps it to the model. [`WordprocessingML::to_package`]
//! performs the inverse: it writes the part's XML, records its media type, and
//! records the `officeDocument` relationship.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 (Open Packaging Conventions)
//! - ISO/IEC 29500-1:2021, Clause 22 (WordprocessingML)

use anyxml::uri::URIString;

use crate::ooxml::ConformanceClass;
use crate::ooxml::wordprocessingml::Document;
use crate::opc::{
    content_types::ContentTypes,
    error::PackageError,
    part::Part,
    relationships::{Relationship, RelationshipMode, Relationships},
};

/// The main document part name of a WordprocessingML package.
pub const WORD_DOCUMENT_PART_NAME: &str = "word/document.xml";

/// The media type of a WordprocessingML main document part.
pub const WORDPROCESSINGML_MAIN_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";

/// The office-document relationship type that names the main document part.
pub const OFFICE_DOCUMENT_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument";

/// The OfficeDocument relationships namespace (used in the `officeDocument`
/// relationship type). Transitional and strict document packages use the
/// corresponding `schemas.openxmlformats.org` URI.
pub const OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

/// An OfficeOpenXML WordprocessingML document (a Word document).
///
/// Hold one to build, read, and write WordprocessingML content from and to an
/// OPC package. The conformance class is carried from the underlying
/// [`Document`] model and selects both the media type of the main document
/// part and the RELAX NG schema used when parsing.
#[derive(Debug)]
pub struct WordprocessingML {
    /// The main document model.
    document: Document,
    /// The conformance class, mirroring `document.conformance`.
    conformance: ConformanceClass,
    /// The relationship `Id` used to reference the main document part from the
    /// package (or a specific main document part) when writing.
    main_document_rid: String,
}

impl WordprocessingML {
    /// Create a new, empty WordprocessingML document with the given
    /// conformance class.
    pub fn new(conformance: ConformanceClass) -> Self {
        Self {
            document: Document::with_conformance(conformance),
            conformance,
            main_document_rid: "rId1".into(),
        }
    }

    /// Create a WordprocessingML document with a single body paragraph
    /// containing the given text content.
    pub fn text(conformance: ConformanceClass, s: impl Into<String>) -> Self {
        let mut doc = Self::new(conformance);
        doc.push_text_paragraph(s);
        doc
    }

    /// Push a new single-run paragraph containing only the given text item.
    /// This is the common "add a line of text" operation.
    pub fn push_text_paragraph(&mut self, s: impl Into<String>) {
        self.document
            .body_mut()
            .push_paragraph(crate::ooxml::wordprocessingml::Paragraph::text(s));
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// The underlying WordprocessingML document model.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The underlying WordprocessingML document model, mutably.
    pub fn document_mut(&mut self) -> &mut Document {
        &mut self.document
    }

    /// Write this document to an OPC package, producing a fully-populated
    /// package (Media Types, root relationships, and the main document part).
    ///
    /// The returned package's `base_uri` is `base_uri`, its Media Types stream
    /// declares the main document part's media type, and its root relationships
    /// name the main document part with
    /// [`OfficeDocumentRelationship`].
    ///
    /// # Errors
    /// Returns [`PackageError`] if the package base URI is not absolute, if an
    /// XML or ZIP operation fails, or if any underlying OOXML operation fails.
    pub fn to_package(
        &self,
        base_uri: &URIString,
    ) -> Result<crate::opc::Package, PackageError> {
        use crate::opc::Package;

        if !base_uri.is_absolute() {
            return Err(PackageError::BaseURINotAbsolute);
        }

        let xml = self.document.to_xml();

        let mut package = Package::new(base_uri)?;

        let mut content_types = ContentTypes::default();
        content_types.set_default(
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        );
        content_types.set_override(WORD_DOCUMENT_PART_NAME, WORDPROCESSINGML_MAIN_MEDIA_TYPE);
        package.replace_content_types(content_types);

        let relationship_type = match self.conformance {
            ConformanceClass::Strict => OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL,
        };

        let mut root = Relationships::new(base_uri, "")?;
        root.insert(Relationship::new(
            self.main_document_rid.clone(),
            relationship_type,
            WORD_DOCUMENT_PART_NAME,
            RelationshipMode::Internal,
        )?);
        package.replace_root_relationships(root);

        let part = Part::new(
            WORD_DOCUMENT_PART_NAME,
            Some(WORDPROCESSINGML_MAIN_MEDIA_TYPE),
            xml,
        );
        package.insert_part(part);

        Ok(package)
    }

    /// Read a WordprocessingML document from an OPC package.
    ///
    /// The main document part is resolved via the package's `officeDocument`
    /// relationship, validated against the schema for the specified
    /// conformance class, and mapped to the model.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the package is malformed, the main
    /// document part is not present or cannot be resolved, or the part's XML
    /// does not validate.
    pub fn from_package(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Self, PackageError> {
        let part = Self::resolve_main_part(package)?;
        let xml = part.text()?;
        let document = Document::from_xml(xml, conformance)?;
        Ok(Self {
            document,
            conformance,
            main_document_rid: "rId1".into(),
        })
    }

    /// Resolve the main document part of a WordprocessingML package, using the
    /// package's `officeDocument` relationship to find its part name.
    fn resolve_main_part(package: &crate::opc::Package) -> Result<&Part, PackageError> {
        let root = package
            .root_relationships()
            .ok_or_else(|| PackageError::MissingRequiredPart("_rels/.rels".to_string()))?;
        let is_office =
            |r: &Relationship| {
                r.r#type() == OFFICE_DOCUMENT_RELATIONSHIP_TYPE
                    || r.r#type() == OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL
            };
        let part_name = root
            .iter()
            .find(|r| is_office(r))
            .and_then(|r| root.resolved(r).ok());
        let Some(part_name) = part_name else {
            return Err(PackageError::MissingRequiredPart(
                "officeDocument relationship to the main document part".to_string(),
            ));
        };
        package.part(&part_name).ok_or_else(|| {
            PackageError::MissingRequiredPart(format!("main document part: {part_name}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The strict office-document relationship type is the canonical one.
    #[test]
    fn relationship_types_are_distinct() {
        assert_ne!(
            OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL
        );
        assert!(OFFICE_DOCUMENT_RELATIONSHIP_TYPE.starts_with("http://"));
    }

    #[test]
    fn text_document_round_trip_strict() {
        let base = URIString::parse("file:///w.docx").unwrap();
        let doc = WordprocessingML::text(ConformanceClass::Strict, "Hello, World.");
        let package = doc.to_package(&base).unwrap();

        // The main document part must be present through the officeDocument link.
        assert!(package.part(WORD_DOCUMENT_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_DOCUMENT_PART_NAME)
                == Some(WORDPROCESSINGML_MAIN_MEDIA_TYPE)
        );

        // Read it back via from_package.
        let doc2 = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.conformance(), ConformanceClass::Strict);
        let p = &doc2.document().body().paragraphs()[0];
        let r = &p.runs()[0];
        match &r.content()[0] {
            crate::ooxml::wordprocessingml::RunContent::Text(t) => {
                assert_eq!(t.content(), "Hello, World.")
            }
            other => panic!("expected Text, got {other:?}"),
        }
    }

    #[test]
    fn text_document_round_trip_transitional() {
        let base = URIString::parse("file:///w.docx").unwrap();
        let doc = WordprocessingML::text(ConformanceClass::Transitional, "Transitional");
        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_DOCUMENT_PART_NAME).is_some());

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        let p = &doc2.document().body().paragraphs()[0];
        let r = &p.runs()[0];
        match &r.content()[0] {
            crate::ooxml::wordprocessingml::RunContent::Text(t) => {
                assert_eq!(t.content(), "Transitional")
            }
            other => panic!("expected Text, got {other:?}"),
        }
    }

    #[test]
    fn missing_office_document_relationship_rejected() {
        use crate::opc::{Package, ContentTypes, Relationships};
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut package = Package::new(&base).unwrap();
        package.replace_content_types(ContentTypes::default());
        let mut root = Relationships::new(&base, "").unwrap();
        root.insert(
            Relationship::new(
                "rId1",
                "http://example.com/other",
                "word/document.xml",
                RelationshipMode::Internal,
            )
            .unwrap(),
        );
        package.replace_root_relationships(root);
        package.insert_part(Part::new(
            WORD_DOCUMENT_PART_NAME,
            Some(WORDPROCESSINGML_MAIN_MEDIA_TYPE),
            "<w:document/>",
        ));
        // The main document part exists, but is not named by an officeDocument
        // relationship, so it must not be found.
        assert!(WordprocessingML::from_package(&package, ConformanceClass::Strict).is_err());
    }
}
