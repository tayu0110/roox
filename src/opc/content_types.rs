//! The OPC Media Types stream part.
//!
//! The Media Types stream part declares the media type of every part in the
//! package, either by file name extension (default) or by part name (override).
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 6.2 (Media Types stream)
//! - ISO/IEC 29500-2:2021 9.5 (schema)

use std::collections::BTreeMap;

use anyxml::{error::XMLError, tree::Document};

use crate::opc::{error::PackageError, schema::read_content_types_xml};

/// A Media Types stream part.
///
/// # Reference
/// - ISO/IEC 29500-2:2021 6.2
#[derive(Debug, Clone, Default)]
pub struct ContentTypes {
    /// Default media types keyed by file name extension (without dot).
    defaults: BTreeMap<String, String>,
    /// Override media types keyed by part name (with a leading slash).
    overrides: BTreeMap<String, String>,
}

impl ContentTypes {
    /// Parse a Media Types stream part from an XML source string.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the part is not well-formed, does not
    /// validate against the Media Types stream schema, or contains an invalid
    /// media type.
    ///
    /// # Reference
    /// - ISO/IEC 29500-2:2021 6.2
    pub fn from_reader(xml: &str) -> Result<Self, PackageError> {
        let root = read_content_types_xml(xml)?;

        let mut ct = ContentTypes::default();
        let ns = "http://schemas.openxmlformats.org/package/2006/content-types";
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            // The RELAX NG schema guarantees `child` belongs to the Media
            // Types namespace and is either `Default` or `Override`, but we
            // re-check the namespace defensively so that invalid input is
            // rejected here (rather than only at validation time).
            if child.namespace_name().as_deref().unwrap_or(ns) != ns {
                return Err(PackageError::XMLError(XMLError::InternalError));
            }
            match child.local_name().as_ref() {
                "Default" => {
                    let Some(ext) = child.get_attribute("Extension", None) else {
                        return Err(PackageError::XMLError(XMLError::InternalError));
                    };
                    let Some(mt) = child.get_attribute("ContentType", None) else {
                        return Err(PackageError::XMLError(XMLError::InternalError));
                    };
                    ct.defaults.insert(ext, mt);
                }
                "Override" => {
                    let Some(part_name) = child.get_attribute("PartName", None) else {
                        return Err(PackageError::XMLError(XMLError::InternalError));
                    };
                    let Some(mt) = child.get_attribute("ContentType", None) else {
                        return Err(PackageError::XMLError(XMLError::InternalError));
                    };
                    if !part_name.starts_with('/') {
                        return Err(PackageError::XMLError(XMLError::InternalError));
                    }
                    ct.overrides.insert(part_name, mt);
                }
                _ => return Err(PackageError::XMLError(XMLError::InternalError)),
            }
            cursor = child.next_element_sibling();
        }
        Ok(ct)
    }

    /// Returns the media type of `part_name` according to the resolution rules
    /// in ISO/IEC 29500-2:2021, §6.2.
    ///
    /// 1. If there is an override entry for the part name, return it.
    /// 2. Otherwise, use the last extension (after the final `.` in the last
    ///    path segment) to look up a default entry.
    ///
    /// Returns `None` if neither is found.
    ///
    /// # Reference
    /// - ISO/IEC 29500-2:2021 6.2
    pub fn media_type_of(&self, part_name: &str) -> Option<&str> {
        let key = Self::normalize_part_name(part_name);
        if let Some(mt) = self.overrides.get(key.as_str()) {
            return Some(mt);
        }
        // Compute the extension: last dot-separated segment of the last path
        // segment.
        let last_segment = part_name.rsplit('/').next()?;
        let ext = last_segment.rsplit_once('.')?.1;
        self.defaults.get(ext).map(|s| s.as_str())
    }

    fn normalize_part_name(part_name: &str) -> String {
        if part_name.starts_with('/') {
            part_name.to_string()
        } else {
            format!("/{part_name}")
        }
    }

    /// Add or replace a default media type for the given file name extension.
    pub fn set_default(&mut self, extension: impl Into<String>, media_type: impl Into<String>) {
        let ext = extension.into();
        let mt = media_type.into();
        self.defaults.insert(ext, mt);
    }

    /// Add or replace an override media type for the given part name.
    ///
    /// The part name is stored in its canonical form (with a leading slash),
    /// matching the `PartName` attribute serialized in `to_xml`.
    pub fn set_override(&mut self, part_name: impl Into<String>, media_type: impl Into<String>) {
        let key = Self::normalize_part_name(&part_name.into());
        let mt = media_type.into();
        self.overrides.insert(key, mt);
    }

    /// Remove a default media type entry.
    pub fn remove_default(&mut self, extension: &str) -> Option<String> {
        self.defaults.remove(extension)
    }

    /// Remove an override media type entry.
    pub fn remove_override(&mut self, part_name: &str) -> Option<String> {
        let key = Self::normalize_part_name(part_name);
        self.overrides.remove(&key)
    }

    /// The default media types.
    pub fn defaults(&self) -> &BTreeMap<String, String> {
        &self.defaults
    }
    /// The override media types.
    pub fn overrides(&self) -> &BTreeMap<String, String> {
        &self.overrides
    }

    /// Serialize the part into an XML string.
    ///
    /// # Panics
    /// Only if the tree API fails unexpectedly, which should not happen.
    pub fn to_xml(&self) -> String {
        let ns = "http://schemas.openxmlformats.org/package/2006/content-types";
        let mut document = Document::new();
        document.set_version(Some("1.0"));
        document.set_encoding(Some("UTF-8"));
        document.set_standalone(Some(true));

        let mut root = document.create_element("Types", Some(ns.into())).unwrap();
        root.declare_namespace(None, ns).unwrap();

        for (ext, mt) in self.defaults.iter() {
            let mut el = document.create_element("Default", Some(ns.into())).unwrap();
            el.set_attribute("Extension", None, Some(ext)).unwrap();
            el.set_attribute("ContentType", None, Some(mt)).unwrap();
            root.append_child(el).unwrap();
        }
        for (part_name, mt) in self.overrides.iter() {
            let mut el = document
                .create_element("Override", Some(ns.into()))
                .unwrap();
            el.set_attribute("PartName", None, Some(part_name)).unwrap();
            el.set_attribute("ContentType", None, Some(mt)).unwrap();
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
    fn content_types_round_trip() {
        let xml = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-wordprocessing.document.main+xml"/></Types>"#;
        let ct = ContentTypes::from_reader(xml).unwrap();
        assert_eq!(
            ct.media_type_of("word/document.xml"),
            Some("application/vnd.openxmlformats-wordprocessing.document.main+xml")
        );
        assert_eq!(
            ct.media_type_of("_rels/.rels"),
            Some("application/vnd.openxmlformats-package.relationships+xml")
        );
        assert_eq!(ct.media_type_of("word/foo.xml"), Some("application/xml"));
        assert_eq!(ct.media_type_of("foo.bin"), None);

        let out = ct.to_xml();
        let ct2 = ContentTypes::from_reader(&out).unwrap();
        assert_eq!(ct2.media_type_of("word/foo.xml"), Some("application/xml"));
    }

    #[test]
    fn build_then_round_trip() {
        let mut ct = ContentTypes::default();
        ct.set_default(
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        );
        ct.set_override(
            "/word/document.xml",
            "application/vnd.openxmlformats-wordprocessing.document.main+xml",
        );
        let xml = ct.to_xml();
        let ct2 = ContentTypes::from_reader(&xml).unwrap();
        assert_eq!(
            ct2.media_type_of("_rels/.rels"),
            Some("application/vnd.openxmlformats-package.relationships+xml")
        );
        assert_eq!(
            ct2.media_type_of("word/document.xml"),
            Some("application/vnd.openxmlformats-wordprocessing.document.main+xml")
        );
    }

    #[test]
    fn invalid_rejected() {
        let bad1 = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Bogus/></Types>"#;
        assert!(ContentTypes::from_reader(bad1).is_err());
        let bad2 = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="no-slash" ContentType="x/y"/></Types>"#;
        assert!(ContentTypes::from_reader(bad2).is_err());
    }
}
