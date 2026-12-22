//! OPC Core Properties part.
//!
//! Core properties record the state of the data within the package using the
//! Dublin Core metadata standard and a few additional properties.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 6.4 (Core Properties part)
//! - ISO/IEC 29500-2:2021 Annex A (Core Properties)

use anyxml::{
    datetime::{Date, DateTime, GYear, GYearMonth},
    error::XMLError,
    tree::{Document, Element},
};

use crate::opc::{error::PackageError, schema::read_core_properties_xml};

/// Core Properties stream namespace.
///
/// # Reference
/// - ISO/IEC 29500-2:2021 Annex E
pub const CORE_PROPERTIES_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";

/// Dublin Core namespace, used by the `dc:*` Core Properties.
pub const DC_NAMESPACE: &str = "http://purl.org/dc/elements/1.1/";

/// Dublin Core Terms namespace, used by `dcterms:created` and `dcterms:modified`.
pub const DCTERMS_NAMESPACE: &str = "http://purl.org/dc/terms/";

/// XML Schema instance namespace, used for the `xsi:type` annotation.
pub const XSI_NAMESPACE: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// A W3CDTF date or time value, one of `xsd:gYear`, `xsd:gYearMonth`,
/// `xsd:date`, or `xsd:dateTime`.
///
/// Values are parsed into the corresponding [`anyxml::datetime`] type and
/// canonicalized by [`W3CDTF::format`].
///
/// # Reference
/// - ISO/IEC 29500-2:2021 6.4
#[derive(Debug, Clone)]
pub enum W3CDTF {
    GYear(GYear),
    GYearMonth(GYearMonth),
    Date(Date),
    DateTime(DateTime),
}

impl W3CDTF {
    /// Parse a W3CDTF value from a literal.
    ///
    /// The input must be one of a valid `gYear`, `gYearMonth`, `date`, or
    /// `dateTime` literal.
    ///
    /// # Errors
    /// Returns [`PackageError::W3CDTF`] if the literal is not a valid
    /// W3CDTF value.
    pub fn parse(s: &str) -> Result<Self, PackageError> {
        let s = s.trim();
        // Try the most-restrictive form first; a candidate only counts if it
        // canonicalizes back to exactly the input so that, e.g., "2024-05" is
        // not misread as a GYear with a "-05" zone.
        if let Ok(v) = s.parse::<DateTime>()
            && v.to_string() == s
        {
            return Ok(Self::DateTime(v));
        }
        if let Ok(v) = s.parse::<Date>()
            && v.to_string() == s
        {
            return Ok(Self::Date(v));
        }
        if let Ok(v) = s.parse::<GYearMonth>()
            && v.to_string() == s
        {
            return Ok(Self::GYearMonth(v));
        }
        if let Ok(v) = s.parse::<GYear>()
            && v.to_string() == s
        {
            return Ok(Self::GYear(v));
        }
        Err(PackageError::W3CDTF(s.to_string()))
    }

    /// The canonical literal form of this value.
    pub fn format(&self) -> String {
        match self {
            Self::GYear(v) => v.to_string(),
            Self::GYearMonth(v) => v.to_string(),
            Self::Date(v) => v.to_string(),
            Self::DateTime(v) => v.to_string(),
        }
    }
}

impl PartialEq for W3CDTF {
    fn eq(&self, other: &Self) -> bool {
        self.format() == other.format()
    }
}

impl Eq for W3CDTF {}

impl std::fmt::Display for W3CDTF {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.format())
    }
}

impl From<W3CDTF> for String {
    fn from(v: W3CDTF) -> Self {
        v.format()
    }
}

/// The Core Properties part.
///
/// Every property is optional; properties that are not set are omitted from
/// the serialized form.
///
/// # Reference
/// - ISO/IEC 29500-2:2021 6.4 (Core Properties part)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoreProperties {
    category: Option<Box<str>>,
    content_status: Option<Box<str>>,
    created: Option<W3CDTF>,
    creator: Option<Box<str>>,
    description: Option<Box<str>>,
    identifier: Option<Box<str>>,
    keywords: Option<Vec<Box<str>>>,
    language: Option<Box<str>>,
    last_modified_by: Option<Box<str>>,
    modified: Option<W3CDTF>,
    revision: Option<Box<str>>,
    subject: Option<Box<str>>,
    title: Option<Box<str>>,
    version: Option<Box<str>>,
}

impl CoreProperties {
    /// Parse a Core Properties part from an XML source string.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the part is not well-formed, does not
    /// validate against the Core Properties schema, or contains invalid values
    /// (for example, an unrecognized `dcterms:created` date).
    ///
    /// # Reference
    /// - ISO/IEC 29500-2:2021 6.4 (Core Properties part)
    pub fn from_reader(xml: &str) -> Result<Self, PackageError> {
        let root = read_core_properties_xml(xml)?;
        let mut cp = Self::default();

        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            cp.assign(&child)?;
            cursor = child.next_element_sibling();
        }
        Ok(cp)
    }

    fn assign(&mut self, el: &Element) -> Result<(), PackageError> {
        let ns_opt = el.namespace_name();
        let Some(ns) = ns_opt.as_deref() else {
            return Err(PackageError::XMLError(XMLError::InternalError));
        };
        let name = el.local_name();
        match (ns, name.as_ref()) {
            (CORE_PROPERTIES_NAMESPACE, "category") => {
                self.category = Some(self.simple_text(el)?);
            }
            (CORE_PROPERTIES_NAMESPACE, "contentStatus") => {
                self.content_status = Some(self.simple_text(el)?);
            }
            (CORE_PROPERTIES_NAMESPACE, "keywords") => {
                self.keywords = Some(self.parse_keywords(el)?);
            }
            (CORE_PROPERTIES_NAMESPACE, "lastModifiedBy") => {
                self.last_modified_by = Some(self.simple_text(el)?);
            }
            (CORE_PROPERTIES_NAMESPACE, "revision") => {
                self.revision = Some(self.simple_text(el)?);
            }
            (CORE_PROPERTIES_NAMESPACE, "version") => {
                self.version = Some(self.simple_text(el)?);
            }
            (DC_NAMESPACE, "creator") => self.creator = Some(self.simple_text(el)?),
            (DC_NAMESPACE, "description") => self.description = Some(self.simple_text(el)?),
            (DC_NAMESPACE, "identifier") => self.identifier = Some(self.simple_text(el)?),
            (DC_NAMESPACE, "language") => self.language = Some(self.simple_text(el)?),
            (DC_NAMESPACE, "subject") => self.subject = Some(self.simple_text(el)?),
            (DC_NAMESPACE, "title") => self.title = Some(self.simple_text(el)?),
            (DCTERMS_NAMESPACE, "created") => {
                self.created = Some(W3CDTF::parse(&el.text_content())?);
            }
            (DCTERMS_NAMESPACE, "modified") => {
                self.modified = Some(W3CDTF::parse(&el.text_content())?);
            }
            _ => {
                return Err(PackageError::XMLError(XMLError::InternalError));
            }
        }
        Ok(())
    }

    fn simple_text(&self, el: &Element) -> Result<Box<str>, PackageError> {
        // Core property elements may be empty (ISO/IEC 29500-2 8.3.4.1:
        // "Core property elements are non-repeatable. They can be empty or
        // omitted."), so an empty element yields an empty value rather than an
        // error.
        Ok(el.text_content().into_boxed_str())
    }

    fn parse_keywords(&self, el: &Element) -> Result<Vec<Box<str>>, PackageError> {
        let mut out = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let child_ns_opt = child.namespace_name();
            let Some(child_ns) = child_ns_opt.as_deref() else {
                return Err(PackageError::XMLError(XMLError::InternalError));
            };
            let local = child.local_name();
            if local.as_ref() != "value" || child_ns != CORE_PROPERTIES_NAMESPACE {
                return Err(PackageError::XMLError(XMLError::InternalError));
            }
            let text = child.text_content();
            out.push(text.into_boxed_str());
            cursor = child.next_element_sibling();
        }
        Ok(out)
    }

    // Getters.

    /// The `category` property.
    pub fn category(&self) -> Option<&str> {
        self.category.as_deref()
    }
    /// The `contentStatus` property.
    pub fn content_status(&self) -> Option<&str> {
        self.content_status.as_deref()
    }
    /// The `dcterms:created` property.
    pub fn created(&self) -> Option<&W3CDTF> {
        self.created.as_ref()
    }
    /// The `dc:creator` property.
    pub fn creator(&self) -> Option<&str> {
        self.creator.as_deref()
    }
    /// The `dc:description` property.
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    /// The `dc:identifier` property.
    pub fn identifier(&self) -> Option<&str> {
        self.identifier.as_deref()
    }
    /// The `keywords` property.
    pub fn keywords(&self) -> Option<&[Box<str>]> {
        self.keywords.as_deref()
    }
    /// The `dc:language` property.
    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }
    /// The `lastModifiedBy` property.
    pub fn last_modified_by(&self) -> Option<&str> {
        self.last_modified_by.as_deref()
    }
    /// The `dcterms:modified` property.
    pub fn modified(&self) -> Option<&W3CDTF> {
        self.modified.as_ref()
    }
    /// The `revision` property.
    pub fn revision(&self) -> Option<&str> {
        self.revision.as_deref()
    }
    /// The `dc:subject` property.
    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }
    /// The `dc:title` property.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }
    /// The `version` property.
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    // Setters.

    /// Set the `category` property, or `None` to clear it.
    pub fn set_category(&mut self, v: Option<impl Into<Box<str>>>) {
        self.category = v.map(Into::into);
    }
    /// Set the `contentStatus` property, or `None` to clear it.
    pub fn set_content_status(&mut self, v: Option<impl Into<Box<str>>>) {
        self.content_status = v.map(Into::into);
    }
    /// Set the `dcterms:created` property, or `None` to clear it.
    pub fn set_created(&mut self, v: Option<W3CDTF>) {
        self.created = v;
    }
    /// Set the `dc:creator` property, or `None` to clear it.
    pub fn set_creator(&mut self, v: Option<impl Into<Box<str>>>) {
        self.creator = v.map(Into::into);
    }
    /// Set the `dc:description` property, or `None` to clear it.
    pub fn set_description(&mut self, v: Option<impl Into<Box<str>>>) {
        self.description = v.map(Into::into);
    }
    /// Set the `dc:identifier` property, or `None` to clear it.
    pub fn set_identifier(&mut self, v: Option<impl Into<Box<str>>>) {
        self.identifier = v.map(Into::into);
    }
    /// Set the `keywords` property, or `None` to clear it.
    pub fn set_keywords(&mut self, v: Option<Vec<impl Into<Box<str>>>>) {
        self.keywords = v.map(|v| v.into_iter().map(Into::into).collect());
    }
    /// Set the `dc:language` property, or `None` to clear it.
    pub fn set_language(&mut self, v: Option<impl Into<Box<str>>>) {
        self.language = v.map(Into::into);
    }
    /// Set the `lastModifiedBy` property, or `None` to clear it.
    pub fn set_last_modified_by(&mut self, v: Option<impl Into<Box<str>>>) {
        self.last_modified_by = v.map(Into::into);
    }
    /// Set the `dcterms:modified` property, or `None` to clear it.
    pub fn set_modified(&mut self, v: Option<W3CDTF>) {
        self.modified = v;
    }
    /// Set the `revision` property, or `None` to clear it.
    pub fn set_revision(&mut self, v: Option<impl Into<Box<str>>>) {
        self.revision = v.map(Into::into);
    }
    /// Set the `dc:subject` property, or `None` to clear it.
    pub fn set_subject(&mut self, v: Option<impl Into<Box<str>>>) {
        self.subject = v.map(Into::into);
    }
    /// Set the `dc:title` property, or `None` to clear it.
    pub fn set_title(&mut self, v: Option<impl Into<Box<str>>>) {
        self.title = v.map(Into::into);
    }
    /// Set the `version` property, or `None` to clear it.
    pub fn set_version(&mut self, v: Option<impl Into<Box<str>>>) {
        self.version = v.map(Into::into);
    }

    /// Serialize the part into an XML string.
    ///
    /// Properties that are not set are omitted. The result is valid against
    /// the Core Properties schema.
    ///
    /// # Panics
    /// Only if a tree operation fails unexpectedly, which should not happen
    /// for the well-formed elements constructed here.
    ///
    /// # Reference
    /// - ISO/IEC 29500-2:2021 6.4 (Core Properties part)
    pub fn to_xml(&self) -> String {
        let mut document = Document::new();
        document.set_version(Some("1.0"));
        document.set_encoding(Some("UTF-8"));
        document.set_standalone(Some(true));

        let mut root = document
            .create_element("coreProperties", Some(CORE_PROPERTIES_NAMESPACE.into()))
            .unwrap();
        // Default (no prefix) namespace.
        root.declare_namespace(None, CORE_PROPERTIES_NAMESPACE)
            .unwrap();
        if self.creator.is_some()
            || self.description.is_some()
            || self.identifier.is_some()
            || self.language.is_some()
            || self.subject.is_some()
            || self.title.is_some()
        {
            root.declare_namespace(Some("dc"), DC_NAMESPACE).unwrap();
        }
        if self.created.is_some() || self.modified.is_some() {
            root.declare_namespace(Some("dcterms"), DCTERMS_NAMESPACE)
                .unwrap();
            root.declare_namespace(Some("xsi"), XSI_NAMESPACE).unwrap();
        }

        /// Helper: create a prefixed element, add a text child, append to `parent`.
        fn add_prefixed(
            parent: &mut Element,
            document: &Document,
            qname: &str,
            namespace: &str,
            value: &str,
        ) {
            let mut el = document
                .create_element(qname, Some(namespace.into()))
                .unwrap();
            el.append_child(document.create_text(value).unwrap())
                .unwrap();
            parent.append_child(el).unwrap();
        }

        if let Some(v) = &self.category {
            add_prefixed(
                &mut root,
                &document,
                "category",
                CORE_PROPERTIES_NAMESPACE,
                v,
            );
        }
        if let Some(v) = &self.content_status {
            add_prefixed(
                &mut root,
                &document,
                "contentStatus",
                CORE_PROPERTIES_NAMESPACE,
                v,
            );
        }
        if let Some(v) = self.created.as_ref() {
            let mut el = document
                .create_element("dcterms:created", Some(DCTERMS_NAMESPACE.into()))
                .unwrap();
            el.set_attribute("xsi:type", Some(XSI_NAMESPACE), Some("dcterms:W3CDTF"))
                .unwrap();
            el.append_child(document.create_text(v.format()).unwrap())
                .unwrap();
            root.append_child(el).unwrap();
        }
        if let Some(v) = &self.creator {
            add_prefixed(&mut root, &document, "dc:creator", DC_NAMESPACE, v);
        }
        if let Some(v) = &self.description {
            add_prefixed(&mut root, &document, "dc:description", DC_NAMESPACE, v);
        }
        if let Some(v) = &self.identifier {
            add_prefixed(&mut root, &document, "dc:identifier", DC_NAMESPACE, v);
        }
        if let Some(values) = &self.keywords {
            let mut el = document
                .create_element("keywords", Some(CORE_PROPERTIES_NAMESPACE.into()))
                .unwrap();
            for kw in values {
                let mut v = document
                    .create_element("value", Some(CORE_PROPERTIES_NAMESPACE.into()))
                    .unwrap();
                v.append_child(document.create_text(kw.as_ref()).unwrap())
                    .unwrap();
                el.append_child(v).unwrap();
            }
            root.append_child(el).unwrap();
        }
        if let Some(v) = &self.language {
            add_prefixed(&mut root, &document, "dc:language", DC_NAMESPACE, v);
        }
        if let Some(v) = &self.last_modified_by {
            add_prefixed(
                &mut root,
                &document,
                "lastModifiedBy",
                CORE_PROPERTIES_NAMESPACE,
                v,
            );
        }
        if let Some(v) = self.modified.as_ref() {
            let mut el = document
                .create_element("dcterms:modified", Some(DCTERMS_NAMESPACE.into()))
                .unwrap();
            el.set_attribute("xsi:type", Some(XSI_NAMESPACE), Some("dcterms:W3CDTF"))
                .unwrap();
            el.append_child(document.create_text(v.format()).unwrap())
                .unwrap();
            root.append_child(el).unwrap();
        }
        if let Some(v) = &self.revision {
            add_prefixed(
                &mut root,
                &document,
                "revision",
                CORE_PROPERTIES_NAMESPACE,
                v,
            );
        }
        if let Some(v) = &self.subject {
            add_prefixed(&mut root, &document, "dc:subject", DC_NAMESPACE, v);
        }
        if let Some(v) = &self.title {
            add_prefixed(&mut root, &document, "dc:title", DC_NAMESPACE, v);
        }
        if let Some(v) = &self.version {
            add_prefixed(
                &mut root,
                &document,
                "version",
                CORE_PROPERTIES_NAMESPACE,
                v,
            );
        }

        document.append_child(root).unwrap();
        document.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn w3cdtf_parse() {
        // Valid values of each form parse and round-trip to the same literal.
        for literal in [
            "2024",
            "2024-05",
            "2024-05-01",
            "2024-05-01T00:00:00Z",
            "2024-05-02T08:00:00-04:00",
        ] {
            assert_eq!(W3CDTF::parse(literal).unwrap().format(), literal);
        }
        // Invalid values are rejected.
        assert!(W3CDTF::parse("not-a-date").is_err());
        assert!(W3CDTF::parse("").is_err());
        assert!(W3CDTF::parse("2024-13").is_err());
        assert!(W3CDTF::parse("2024-05-32").is_err());
        assert!(W3CDTF::parse("2024-05-01T00:00:00+25:00").is_err());
    }

    #[test]
    fn full_round_trip() {
        let mut cp = CoreProperties::default();
        cp.set_category(Some("Reports"));
        cp.set_content_status(Some("Final"));
        cp.set_creator(Some("Jane Doe"));
        cp.set_description(Some("Quarterly report"));
        cp.set_identifier(Some("urn:docid:2024-05"));
        cp.set_keywords(Some(vec!["report", "q2"]));
        cp.set_language(Some("en-US"));
        cp.set_last_modified_by(Some("Jane Doe"));
        cp.set_revision(Some("1.2"));
        cp.set_subject(Some("Finance"));
        cp.set_title(Some("2024 Q2 Report"));
        cp.set_version(Some("A"));
        let created = W3CDTF::parse("2024-05-01T12:30:45Z").unwrap();
        let modified = W3CDTF::parse("2024-05-02T08:00:00-04:00").unwrap();
        cp.set_created(Some(created));
        cp.set_modified(Some(modified));

        let xml = cp.to_xml();
        let cp2 = CoreProperties::from_reader(&xml).unwrap();
        assert_eq!(cp2, cp);

        // Make sure the document actually carries the expected elements.
        assert!(xml.contains("<dcterms:created"));
        assert!(xml.contains("xsi:type"));
        assert!(xml.contains("<dc:title>2024 Q2 Report</dc:title>"));
    }

    #[test]
    fn empty_round_trip() {
        let cp = CoreProperties::default();
        let xml = cp.to_xml();
        let cp2 = CoreProperties::from_reader(&xml).unwrap();
        assert_eq!(cp2, cp);
        assert!(cp2.title().is_none());
        assert!(cp2.category().is_none());
    }

    #[test]
    fn invalid_rejected() {
        let bad = "<coreProperties xmlns=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\"><Bogus/></coreProperties>";
        assert!(CoreProperties::from_reader(bad).is_err());

        // Core property elements may be empty (ISO/IEC 29500-2 8.3.4.1), so an
        // empty element is accepted as an empty value, not rejected.
        let empty = "<coreProperties xmlns=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\"><category/></coreProperties>";
        let parsed = CoreProperties::from_reader(empty).expect("the empty element is accepted");
        assert_eq!(parsed.category(), Some(""));
    }
}
