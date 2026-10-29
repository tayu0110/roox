//! OPC relationship parts.
//!
//! A relationships part describes the set of relationships where the source is
//! either the package (the root relationships part) or another part.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 6.2

use std::collections::BTreeMap;

use anyxml::{error::XMLError, tree::Document, uri::URIString};

use crate::opc::{error::PackageError, relationships_part_name, schema::read_relationships_xml};

/// Relationships namespace.
pub const RELATIONSHIPS_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships";

/// The target mode of a relationship.
///
/// # Reference
/// - ISO/IEC 29500-2:2021 6.2
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RelationshipMode {
    /// The target is a part (or a relationships part) within the package.
    #[default]
    Internal,
    /// The target is a resource outside the package.
    External,
}

impl RelationshipMode {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "Internal" => Some(Self::Internal),
            "External" => Some(Self::External),
            _ => None,
        }
    }
}

/// A single relationship.
///
/// # Reference
/// - ISO/IEC 29500-2:2021 6.2
#[derive(Debug, Clone)]
pub struct Relationship {
    id: Box<str>,
    r#type: Box<str>,
    target: Box<str>,
    mode: RelationshipMode,
}

impl Relationship {
    /// Create a new relationship.
    ///
    /// `target` is the target as it will be written in the part: a relative
    /// reference, a package-relative absolute path, or (for external targets)
    /// an absolute IRI.
    ///
    /// # Errors
    /// Returns [`PackageError`] if `id` is empty, if `r#type` is not a
    /// valid URI, or if the target is not a valid URI for the given mode.
    ///
    /// # Reference
    /// - ISO/IEC 29500-2:2021 6.2
    pub fn new(
        id: impl Into<String>,
        r#type: impl Into<String>,
        target: impl Into<String>,
        mode: impl Into<Option<RelationshipMode>>,
    ) -> Result<Self, PackageError> {
        let id: Box<str> = id.into().into_boxed_str();
        let r#type: Box<str> = r#type.into().into_boxed_str();
        let target: Box<str> = target.into().into_boxed_str();
        let mode = mode.into().unwrap_or_default();
        if id.is_empty() {
            return Err(PackageError::XMLError(XMLError::InternalError));
        }
        let _ = URIString::parse(&r#type)?;
        if mode == RelationshipMode::Internal {
            let _ = URIString::parse(&target)?;
        }
        Ok(Self {
            id,
            r#type,
            target,
            mode,
        })
    }

    /// The unique identifier of the relationship within its relationships part.
    pub fn id(&self) -> &str {
        &self.id
    }
    /// The relationship type.
    pub fn r#type(&self) -> &str {
        &self.r#type
    }
    /// The target as specified in the part.
    pub fn target(&self) -> &str {
        &self.target
    }
    /// Whether the target is internal or external.
    pub fn mode(&self) -> RelationshipMode {
        self.mode
    }
}

/// A relationships part.
///
/// # Reference
/// - ISO/IEC 29500-2:2021 6.2
#[derive(Debug, Clone)]
pub struct Relationships {
    /// The part name of the source part (empty string for the root
    /// relationships part).
    source: Box<str>,
    /// The absolute URI of the package (its base).
    package_base: URIString,
    map: BTreeMap<String, Relationship>,
}

impl Relationships {
    /// Create an empty relationships part for the given source (an empty
    /// string for the root relationships part).
    ///
    /// # Errors
    /// Returns [`PackageError`] if `package_base` is not a valid URI.
    pub fn new(package_base: &URIString, source: impl Into<String>) -> Result<Self, PackageError> {
        Ok(Self {
            source: source.into().into_boxed_str(),
            package_base: package_base.clone(),
            map: BTreeMap::new(),
        })
    }

    /// Parse a relationships part from an XML source string.
    ///
    /// `source` is the part name of this part's source (empty for root), and
    /// `package_base` is the absolute package base URI.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the part is not well-formed, does not
    /// validate against the relationships schema, or contains inconsistent
    /// data (e.g. duplicate `Id`s, invalid target mode).
    ///
    /// # Reference
    /// - ISO/IEC 29500-2:2021 6.2
    pub fn from_reader(
        source: impl Into<String>,
        package_base: &URIString,
        xml: &str,
    ) -> Result<Self, PackageError> {
        let source: Box<str> = source.into().into_boxed_str();
        let root = read_relationships_xml(xml)?;

        let mut rels = Self {
            source,
            package_base: package_base.clone(),
            map: BTreeMap::new(),
        };

        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            if child.local_name().as_ref() != "Relationship" {
                return Err(PackageError::XMLError(XMLError::InternalError));
            }
            let rel = Self::relationship_from(&child)?;
            let id = rel.id.to_string();
            if rels.map.insert(id, rel).is_some() {
                return Err(PackageError::XMLError(XMLError::InternalError));
            }
            cursor = child.next_element_sibling();
        }
        Ok(rels)
    }

    fn relationship_from(child: &anyxml::tree::Element) -> Result<Relationship, PackageError> {
        let Some(id) = child.get_attribute("Id", None) else {
            return Err(PackageError::XMLError(XMLError::InternalError));
        };
        let Some(r#type) = child.get_attribute("Type", None) else {
            return Err(PackageError::XMLError(XMLError::InternalError));
        };
        let Some(target) = child.get_attribute("Target", None) else {
            return Err(PackageError::XMLError(XMLError::InternalError));
        };
        let mode = match child.get_attribute("TargetMode", None) {
            Some(m) => RelationshipMode::parse(&m)
                .ok_or_else(|| PackageError::XMLError(XMLError::InternalError))?,
            None => RelationshipMode::Internal,
        };
        Ok(Relationship {
            id: id.into_boxed_str(),
            r#type: r#type.into_boxed_str(),
            target: target.into_boxed_str(),
            mode,
        })
    }

    /// The part name of this relationships part (e.g. `_rels/.rels`).
    pub fn name(&self) -> String {
        relationships_part_name(self.source.as_ref())
    }

    /// The part name of the source part (empty for the root relationships
    /// part).
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The absolute package base URI.
    pub fn package_base(&self) -> &URIString {
        &self.package_base
    }

    /// Resolve the target of relationship `r` against this part.
    ///
    /// For an internal target, returns the package-relative part name of the
    /// target (no leading slash, e.g. `word/media/inline1.png`). For an
    /// external target, returns the target exactly as specified.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the target is not a valid URI, or if an
    /// internal target does not resolve within the package base.
    ///
    /// # Reference
    /// - ISO/IEC 29500-2:2021 6.3.1
    pub fn resolved(&self, r: &Relationship) -> Result<String, PackageError> {
        match r.mode {
            RelationshipMode::Internal => {
                let t = URIString::parse(r.target.as_ref()).map_err(PackageError::UriParse)?;
                let dir = self.base_dir();
                let abs = dir.resolve(&t);
                let p = abs.path();
                let base_path = self.package_base.path();
                let rel_path = p
                    .strip_prefix(base_path)
                    .ok_or_else(|| PackageError::XMLError(XMLError::InternalError))?;
                Ok(rel_path.trim_start_matches('/').to_string())
            }
            RelationshipMode::External => {
                let t = URIString::parse(r.target.as_ref()).map_err(PackageError::UriParse)?;
                Ok(t.to_string())
            }
        }
    }

    /// The directory URI that serves as the base for resolving internal
    /// targets, i.e. the package base directory joined with the directory
    /// containing the source part.
    fn base_dir(&self) -> URIString {
        let source_dir = match self.source.rsplit_once('/') {
            Some((dir, _)) if !dir.is_empty() => format!("{dir}/"),
            _ => String::new(),
        };
        let url = format!("{}/{}", self.package_base, source_dir);
        URIString::parse(url).unwrap_or_else(|_| URIString::parse("").unwrap())
    }

    /// Look up a relationship by `Id`.
    pub fn by_id(&self, id: &str) -> Option<&Relationship> {
        self.map.get(id)
    }
    /// The number of relationships in this part.
    pub fn len(&self) -> usize {
        self.map.len()
    }
    /// Whether this part has no relationships.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
    /// Iterate the relationships in order of `Id`.
    pub fn iter(&self) -> impl Iterator<Item = &Relationship> + '_ {
        self.map.values()
    }
    /// Insert a relationship, replacing any existing one with the same `Id`.
    pub fn insert(&mut self, rel: Relationship) {
        let key = rel.id.to_string();
        self.map.insert(key, rel);
    }
    /// Remove a relationship by `Id`, returning it if present.
    pub fn remove(&mut self, id: &str) -> Option<Relationship> {
        self.map.remove(id)
    }

    /// Serialize the part into an XML string.
    ///
    /// # Panics
    /// Only if the tree API fails unexpectedly, which should not happen for the
    /// elements and attributes created here.
    pub fn to_xml(&self) -> String {
        let mut document = Document::new();
        document.set_version(Some("1.0"));
        document.set_encoding(Some("UTF-8"));
        document.set_standalone(Some(true));

        let mut root = document
            .create_element("Relationships", Some(RELATIONSHIPS_NAMESPACE.into()))
            .unwrap();
        root.declare_namespace(None, RELATIONSHIPS_NAMESPACE)
            .unwrap();

        for (_id, r) in self.map.iter() {
            let mut el = document
                .create_element("Relationship", Some(RELATIONSHIPS_NAMESPACE.into()))
                .unwrap();
            el.set_attribute("Id", None, Some(r.id.as_ref())).unwrap();
            el.set_attribute("Type", None, Some(r.r#type.as_ref()))
                .unwrap();
            el.set_attribute("Target", None, Some(r.target.as_ref()))
                .unwrap();
            if r.mode == RelationshipMode::External {
                el.set_attribute("TargetMode", None, Some("External"))
                    .unwrap();
            }
            root.append_child(el).unwrap();
        }

        document.append_child(root).unwrap();
        document.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_empty() {
        let p = URIString::parse("file:///p.opc").unwrap();
        let r = Relationships::new(&p, "").unwrap();
        let xml = r.to_xml();
        assert!(xml.contains("Relationships"));
        let r2 = Relationships::from_reader("", &p, &xml).unwrap();
        assert!(r2.is_empty());
        assert_eq!(r2.name(), "_rels/.rels");
    }

    #[test]
    fn root_round_trip() {
        let p = URIString::parse("file:///p.opc").unwrap();
        let mut r = Relationships::new(&p, "").unwrap();
        r.insert(
            Relationship::new(
                "rId1",
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument",
                "word/document.xml",
                RelationshipMode::Internal,
            )
            .unwrap(),
        );
        let xml = r.to_xml();
        assert!(xml.contains("Relationships"));
        let r2 = Relationships::from_reader("", &p, &xml).unwrap();
        let t = r2.resolved(r2.by_id("rId1").unwrap()).unwrap();
        assert_eq!(t, "word/document.xml");
    }

    #[test]
    fn part_round_trip() {
        let p = URIString::parse("file:///p.opc").unwrap();
        let mut r = Relationships::new(&p, "word/document.xml").unwrap();
        r.insert(
            Relationship::new(
                "rId1",
                "http://purl.org/dc/elements/1.1/",
                "media/inline1.png",
                RelationshipMode::Internal,
            )
            .unwrap(),
        );
        let xml = r.to_xml();
        assert_eq!(r.name(), "word/_rels/document.xml.rels");
        let r2 = Relationships::from_reader("word/document.xml", &p, &xml).unwrap();
        let t = r2.resolved(r2.by_id("rId1").unwrap()).unwrap();
        assert_eq!(t, "word/media/inline1.png");
    }

    #[test]
    fn external_round_trip() {
        let p = URIString::parse("file:///p.opc").unwrap();
        let mut r = Relationships::new(&p, "").unwrap();
        r.insert(
            Relationship::new(
                "rId1",
                "http://x",
                "http://example.com/doc",
                RelationshipMode::External,
            )
            .unwrap(),
        );
        let xml = r.to_xml();
        assert!(xml.contains("External"));
        let r2 = Relationships::from_reader("", &p, &xml).unwrap();
        let t = r2.resolved(r2.by_id("rId1").unwrap()).unwrap();
        assert_eq!(t, "http://example.com/doc");
    }

    #[test]
    fn invalid_rejected() {
        let p = URIString::parse("file:///p.opc").unwrap();
        let bad = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="x"/></Relationships>"#;
        assert!(Relationships::from_reader("", &p, bad).is_err());
        let bad2 = r#"<Relationships xmlns="x"><Relationship Id="a" Type="t" Target="u"/></Relationships>"#;
        assert!(Relationships::from_reader("", &p, bad2).is_err());
    }
}
