//! PresentationML (a PowerPoint presentation, the `.pptx` family) part support.
//!
//! This bridges the OPC [`Package`](super::Package) to the PresentationML
//! presentation model in [`crate::ooxml::presentationml`]. A PresentationML
//! presentation is stored in the package as:
//!
//! - the presentation part `ppt/presentation.xml`, whose media type is the
//!   well-known `application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml`;
//! - a relationship of type
//!   `http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument`
//!   (strict) or
//!   `http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument`
//!   (transitional) from the package to that part;
//! - one slide part per entry of the presentation's slide ID list
//!   (`p:sldIdLst`), written as `ppt/slides/slide{n}.xml`, whose media type
//!   is `application/vnd.openxmlformats-officedocument.presentationml.slide+xml`,
//!   referenced from the presentation part through the `slide` relationship
//!   type;
//! - optionally, a DrawingML theme part `ppt/theme/theme1.xml`, referenced
//!   from the presentation part through the `theme` relationship type.
//!
//! [`PresentationML::from_package`] resolves the presentation part through the
//! `officeDocument` relationship, validates it against the correct schema for
//! the conformance class, and maps it to the model. [`PresentationML::to_package`]
//! performs the inverse.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 (Open Packaging Conventions)
//! - ISO/IEC 29500-1:2021, Clause 19 (PresentationML)

use anyxml::uri::URIString;

use crate::ooxml::ConformanceClass;
use crate::ooxml::presentationml::{Presentation, Slide};
use crate::ooxml::theme::Theme;
use crate::opc::{
    content_types::ContentTypes,
    error::PackageError,
    part::Part,
    relationships::{Relationship, RelationshipMode, Relationships},
};

/// The presentation part name of a PresentationML package.
pub const PRESENTATION_PART_NAME: &str = "ppt/presentation.xml";

/// The media type of a PresentationML presentation part.
pub const PRESENTATION_MAIN_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";

/// The media type of a PresentationML slide part.
pub const SLIDE_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.slide+xml";

/// The office-document relationship type that names the presentation part
/// (strict).
pub const OFFICE_DOCUMENT_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument";

/// The office-document relationship type that names the presentation part
/// (transitional).
pub const OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

/// The slide relationship type that names a slide part (strict).
pub const SLIDE_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/slide";

/// The slide relationship type that names a slide part (transitional).
pub const SLIDE_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide";

/// The part name of the DrawingML theme of a PresentationML package.
pub const THEME_PART_NAME: &str = "ppt/theme/theme1.xml";

/// The media type of a DrawingML theme part.
pub const THEME_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.drawingml.theme+xml";

/// The theme relationship type that names the theme part (strict).
pub const THEME_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/theme";

/// The theme relationship type that names the theme part (transitional).
pub const THEME_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";

/// An Office Open XML PresentationML presentation (a PowerPoint presentation).
///
/// Hold one to build, read, and write PresentationML content from and to an
/// OPC package. The presentation part carries the slide ID list; the slide
/// parts are written alongside it and resolved back through the presentation
/// part's relationships.
#[derive(Debug)]
pub struct PresentationML {
    presentation: Presentation,
    conformance: ConformanceClass,
    slides: Vec<Slide>,
    theme: Theme,
}

impl PresentationML {
    /// Create a new, empty presentation with the given conformance class.
    pub fn new(conformance: ConformanceClass) -> Self {
        Self {
            presentation: Presentation::with_conformance(conformance),
            conformance,
            slides: Vec::new(),
            theme: Theme::with_conformance(conformance),
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// The underlying PresentationML presentation model.
    pub fn presentation(&self) -> &Presentation {
        &self.presentation
    }

    /// The underlying PresentationML presentation model, mutably.
    pub fn presentation_mut(&mut self) -> &mut Presentation {
        &mut self.presentation
    }

    /// The slide models, one per entry of the presentation's slide ID list.
    pub fn slides(&self) -> &[Slide] {
        &self.slides
    }

    /// The slide at `index`, if present.
    pub fn slide(&self, index: usize) -> Option<&Slide> {
        self.slides.get(index)
    }

    /// The slide at `index`, mutably.
    pub fn slide_mut(&mut self, index: usize) -> Option<&mut Slide> {
        self.slides.get_mut(index)
    }

    /// Append a slide to the presentation and record its `p:sldIdLst` entry.
    /// Returns the index of the new slide.
    pub fn push_slide(&mut self, slide: Slide) -> usize {
        use crate::ooxml::presentationml::PresentationIdEntry;
        use crate::ooxml::shared_types::ST_RelationshipId;

        let index = self.slides.len();
        let sld_id: u64 = 256 + index as u64;
        let r_id = format!("rId{}", index + 2);
        let entry = PresentationIdEntry::new(
            Some(sld_id),
            ST_RelationshipId::new(r_id),
        );
        if self.presentation.sld_id_lst().is_none() {
            self.presentation.set_sld_id_lst(Some(crate::ooxml::presentationml::PresentationIdList::new()));
        }
        self.presentation
            .sld_id_lst_mut()
            .push(entry);
        self.slides.push(slide);
        index
    }

    /// The DrawingML theme part.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// The DrawingML theme part, mutably.
    pub fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }

    /// Write this presentation to an OPC package.
    ///
    /// The returned package's `base_uri` is `base_uri`, its Media Types stream
    /// declares the presentation part's media type, and its root relationships
    /// name the presentation part with the `officeDocument` relationship type.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the package base URI is not absolute, if an
    /// XML or ZIP operation fails, or if any underlying OOXML operation fails.
    pub fn to_package(&self, base_uri: &URIString) -> Result<crate::opc::Package, PackageError> {
        use crate::opc::Package;

        if !base_uri.is_absolute() {
            return Err(PackageError::BaseURINotAbsolute);
        }

        let presentation_xml = self.presentation.to_xml();

        let mut package = Package::new(base_uri)?;

        let mut content_types = ContentTypes::default();
        content_types.set_default(
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        );
        content_types.set_override(
            PRESENTATION_PART_NAME,
            PRESENTATION_MAIN_MEDIA_TYPE,
        );
        if !self.slides.is_empty() {
            for i in 0..self.slides.len() {
                let part_name = format!("ppt/slides/slide{}.xml", i + 1);
                content_types.set_override(&part_name, SLIDE_MEDIA_TYPE);
            }
        }
        if !self.theme.is_empty() {
            content_types.set_override(THEME_PART_NAME, THEME_MEDIA_TYPE);
        }
        package.replace_content_types(content_types);

        let office_document_type = match self.conformance {
            ConformanceClass::Strict => OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let slide_relationship_type = match self.conformance {
            ConformanceClass::Strict => SLIDE_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => SLIDE_RELATIONSHIP_TYPE_TRANSITIONAL,
        };

        let mut root = Relationships::new(base_uri, "")?;
        root.insert(Relationship::new(
            "rId1",
            office_document_type,
            PRESENTATION_PART_NAME,
            RelationshipMode::Internal,
        )?);
        package.replace_root_relationships(root);

        let mut presentation_rels = Relationships::new(base_uri, PRESENTATION_PART_NAME)?;
        for (index, _slide) in self.slides.iter().enumerate() {
            let r_id = format!("rId{}", index + 2);
            let part_name = format!("slides/slide{}.xml", index + 1);
            presentation_rels.insert(Relationship::new(
                r_id,
                slide_relationship_type,
                &part_name,
                RelationshipMode::Internal,
            )?);
        }
        let theme_relationship_type = match self.conformance {
            ConformanceClass::Strict => THEME_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => THEME_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        if !self.theme.is_empty() {
            let theme_rid = format!("rId{}", self.slides.len() + 2);
            presentation_rels.insert(Relationship::new(
                theme_rid,
                theme_relationship_type,
                "theme/theme1.xml",
                RelationshipMode::Internal,
            )?);
        }
        package.insert_relationships(PRESENTATION_PART_NAME, presentation_rels);

        let presentation_part = Part::new(
            PRESENTATION_PART_NAME,
            Some(PRESENTATION_MAIN_MEDIA_TYPE),
            presentation_xml,
        );
        package.insert_part(presentation_part);

        for (index, slide) in self.slides.iter().enumerate() {
            let part_name = format!("ppt/slides/slide{}.xml", index + 1);
            let slide_part = Part::new(
                &part_name,
                Some(SLIDE_MEDIA_TYPE),
                slide.to_xml(),
            );
            package.insert_part(slide_part);
        }

        if !self.theme.is_empty() {
            let theme_part = Part::new(
                THEME_PART_NAME,
                Some(THEME_MEDIA_TYPE),
                self.theme.to_xml(),
            );
            package.insert_part(theme_part);
        }

        Ok(package)
    }

    /// Read a PresentationML presentation from an OPC package.
    ///
    /// The presentation part is resolved via the package's `officeDocument`
    /// relationship, validated against the schema for the specified conformance
    /// class, and mapped to the model. Slide parts are resolved through the
    /// presentation part's `slide` relationships.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the package is malformed, the presentation
    /// part is not present or cannot be resolved, or a part's XML does not
    /// validate.
    pub fn from_package(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Self, PackageError> {
        let part = Self::resolve_presentation_part(package).ok_or_else(|| {
            PackageError::MissingRequiredPart(
                "officeDocument relationship to the presentation part".to_string(),
            )
        })?;
        let xml = part.text()?;
        let presentation = Presentation::from_xml(xml, conformance)?;
        let slides = Self::resolve_slides(package, &presentation, conformance)?;
        let theme = Self::resolve_theme(package, conformance)?;
        Ok(Self {
            presentation,
            conformance,
            slides,
            theme,
        })
    }

    /// Resolve the presentation part of a PresentationML package, using the
    /// package's `officeDocument` relationship to find its part name.
    fn resolve_presentation_part(package: &crate::opc::Package) -> Option<&Part> {
        let part_name = Self::presentation_part_name(package)?;
        package.part(&part_name)
    }

    /// Resolve slide models for each entry of the presentation's slide ID list,
    /// through the presentation part's `slide` relationships (matched by each
    /// entry's `r:id`).
    fn resolve_slides(
        package: &crate::opc::Package,
        presentation: &Presentation,
        conformance: ConformanceClass,
    ) -> Result<Vec<Slide>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(Vec::new());
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(Vec::new());
        };
        let is_slide = |r: &&Relationship| {
            r.r#type() == SLIDE_RELATIONSHIP_TYPE
                || r.r#type() == SLIDE_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let mut slides = Vec::new();
        if let Some(sld_id_lst) = presentation.sld_id_lst() {
            for entry in sld_id_lst.entries() {
                let r_id: &str = entry.r_id().format();
                let Some(rel) = rels.iter().find(|r| r.id() == r_id && is_slide(r)) else {
                    return Err(PackageError::MissingRequiredPart(format!(
                        "slide relationship {r_id}"
                    )));
                };
                let part_name = rels.resolved(rel)?;
                let Some(part) = package.part(&part_name) else {
                    return Err(PackageError::MissingRequiredPart(part_name));
                };
                let xml = part.text()?;
                slides.push(Slide::from_xml(xml, conformance)?);
            }
        }
        Ok(slides)
    }

    /// Resolve the DrawingML theme part of a PresentationML package, using the
    /// presentation part's `theme` relationship to find its part name. Returns
    /// an empty theme when the relationship is absent.
    fn resolve_theme(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Theme, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(Theme::with_conformance(conformance));
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(Theme::with_conformance(conformance));
        };
        let is_theme = |r: &&Relationship| {
            r.r#type() == THEME_RELATIONSHIP_TYPE
                || r.r#type() == THEME_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(is_theme) else {
            return Ok(Theme::with_conformance(conformance));
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Err(PackageError::MissingRequiredPart(part_name));
        };
        let xml = part.text()?;
        Ok(Theme::from_xml(xml, conformance)?)
    }

    /// The resolved part name of the presentation part, if the package's root
    /// relationships name one through an `officeDocument` relationship.
    fn presentation_part_name(package: &crate::opc::Package) -> Option<String> {
        let root = package.root_relationships()?;
        let is_office = |r: &Relationship| {
            r.r#type() == OFFICE_DOCUMENT_RELATIONSHIP_TYPE
                || r.r#type() == OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let rel = root.iter().find(|r| is_office(r))?;
        root.resolved(rel).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opc::Package;

    #[test]
    fn relationship_types_are_distinct() {
        assert_ne!(
            OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL
        );
        assert_ne!(
            SLIDE_RELATIONSHIP_TYPE,
            SLIDE_RELATIONSHIP_TYPE_TRANSITIONAL
        );
        assert!(OFFICE_DOCUMENT_RELATIONSHIP_TYPE.starts_with("http://"));
        assert!(SLIDE_RELATIONSHIP_TYPE.starts_with("http://"));
    }

    #[test]
    fn presentation_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        doc.push_slide(Slide::with_conformance(ConformanceClass::Strict));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(PRESENTATION_PART_NAME).is_some());
        assert!(
            package.content_types().media_type_of(PRESENTATION_PART_NAME)
                == Some(PRESENTATION_MAIN_MEDIA_TYPE)
        );
        assert!(package.part("ppt/slides/slide1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.conformance(), ConformanceClass::Strict);
        assert_eq!(doc2.slides().len(), 1);
    }

    #[test]
    fn presentation_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        doc.push_slide(Slide::with_conformance(ConformanceClass::Transitional));
        doc.push_slide(Slide::with_conformance(ConformanceClass::Transitional));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(PRESENTATION_PART_NAME).is_some());
        assert!(package.part("ppt/slides/slide1.xml").is_some());
        assert!(package.part("ppt/slides/slide2.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert_eq!(doc2.conformance(), ConformanceClass::Transitional);
        assert_eq!(doc2.slides().len(), 2);
    }

    #[test]
    fn missing_office_document_relationship_rejected() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let package = Package::new(&base).unwrap();
        let result = PresentationML::from_package(&package, ConformanceClass::Strict);
        assert!(result.is_err());
    }

    #[test]
    fn non_absolute_base_uri_rejected() {
        let base = URIString::parse("p.pptx").unwrap();
        let doc = PresentationML::new(ConformanceClass::Strict);
        let result = doc.to_package(&base);
        assert!(matches!(result, Err(PackageError::BaseURINotAbsolute)));
    }
}