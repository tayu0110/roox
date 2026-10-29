//! An opaque part of a package.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 4.2 (Part)

use crate::opc::{error::PackageError, relationships::Relationships};

/// A part of a package.
///
/// A part is a resource addressed by a package-relative part name (a path with
/// a leading slash and no `..` segment). It is either a source stream (an
/// untyped resource) or a structured (XML) resource. Its media type is
/// determined by the package's Media Types stream.
///
/// # Reference
/// - ISO/IEC 29500-2:2021 4.2
#[derive(Debug)]
pub struct Part {
    /// The part name of the part (a package-relative URI with a leading
    /// slash).
    part_name: String,
    /// The declared media type, if one was resolved.
    media_type: Option<String>,
    /// The bytes of the part source stream.
    source: Vec<u8>,
    /// The relationships part associated with this part, if any.
    relationships: Option<Relationships>,
}

impl Part {
    /// Create a new part with the given part name, optional media type and
    /// source bytes.
    pub fn new(
        part_name: impl Into<String>,
        media_type: Option<impl Into<String>>,
        source: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            part_name: part_name.into(),
            media_type: media_type.map(|m| m.into()),
            source: source.into(),
            relationships: None,
        }
    }

    /// The part name of the part.
    pub fn part_name(&self) -> &str {
        &self.part_name
    }

    /// The declared media type of the part, if any.
    pub fn media_type(&self) -> Option<&str> {
        self.media_type.as_deref()
    }

    /// The bytes of the part source stream.
    pub fn source(&self) -> &[u8] {
        &self.source
    }

    /// The bytes of the part as a valid UTF-8 string.
    ///
    /// # Errors
    /// Returns [`PackageError::Utf8`] if the part is not valid UTF-8.
    pub fn text(&self) -> Result<&str, PackageError> {
        std::str::from_utf8(&self.source).map_err(|e| PackageError::Utf8(Box::new(e)))
    }

    /// Set the bytes of the part source stream.
    pub fn set_source(&mut self, source: impl Into<Vec<u8>>) {
        self.source = source.into();
    }

    /// Set the part's relationships (replacing any existing ones).
    pub fn set_relationships(&mut self, rels: Relationships) {
        self.relationships = Some(rels);
    }

    /// The relationships part associated with this part, if any.
    pub fn relationships(&self) -> Option<&Relationships> {
        self.relationships.as_ref()
    }
}
