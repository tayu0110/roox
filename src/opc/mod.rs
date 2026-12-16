//! OPC (Open Packaging Conventions).
//!
//! This module implements the Open Packaging Conventions portion of
//! ISO/IEC 29500 (ECMA-376, Part 2). It models a package as a set of parts, a
//! Media Types stream, and relationships. Packages are read from and written
//! to the ZIP-based archive format defined by the standard.
//!
//! XML parts are validated against the RELAX NG schemas in
//! `resources/rnc/opc` on both read and write. Once `anyxml` supports XSD
//! validation this crate will switch to validating against the XSD schemas in
//! `resources/xsd/opc`.
//!
//! # Example
//! ```
//! # use roox::opc::{Package, ContentTypes, Relationships, Relationship, RelationshipMode};
//! # use anyxml::uri::URIString;
//! # fn main() -> Result<(), roox::opc::PackageError> {
//! let base = URIString::parse("file:///example.opc")?;
//!
//! // Build a minimal package in memory.
//! let mut package = Package::new(&base)?;
//!
//! let mut content_types = ContentTypes::default();
//! content_types.set_default(
//!     "rels",
//!     "application/vnd.openxmlformats-package.relationships+xml",
//! );
//! package.replace_content_types(content_types);
//!
//! let mut root = Relationships::new(&base, "")?;
//! root.insert(Relationship::new(
//!     "rId1",
//!     "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument",
//!     "word/document.xml",
//!     RelationshipMode::Internal,
//! )?);
//! package.replace_root_relationships(root);
//!
//! let bytes = package.to_zip()?;
//!
//! // Read it back from the produced archive.
//! let package2 = Package::from_reader(std::io::Cursor::new(bytes), &base)?;
//! assert!(package2.part("word/document.xml").is_none());
//! # Ok(())
//! # }
//! ```
//!
//! # Reference
//! - ISO/IEC 29500-2:2021

pub mod content_types;
pub mod core_properties;
pub mod error;
pub mod package;
pub mod part;
pub mod presentationml;
pub mod relationships;
pub mod spreadsheetml;
pub mod wordprocessingml;

mod schema;

pub use content_types::ContentTypes;
pub use core_properties::{CoreProperties, W3CDTF};
pub use error::PackageError;
pub use package::Package;
pub use part::Part;
pub use presentationml::PresentationML;
pub use relationships::{Relationship, RelationshipMode, Relationships};
pub use spreadsheetml::SpreadsheetML;
pub use wordprocessingml::WordprocessingML;

/// Media Types stream namespace.
///
/// # Reference
/// - ISO/IEC 29500-2:2021 Annex E
pub const MEDIA_TYPES_STREAM_NAMESPACE: &str =
    "http://schemas.openxmlformats.org/package/2006/content-types";

/// Part name of the Media Types stream.
pub const MEDIA_TYPES_PART_NAME: &str = "[Content_Types].xml";

/// Part name of the package (root) relationships part.
pub const ROOT_RELATIONSHIPS_PART_NAME: &str = "_rels/.rels";

/// Compute the part name of the relationships part for the given
/// `source` part name, per ISO/IEC 29500-2:2021 6.5.2.
///
/// - If `source` is empty (the package), returns `_rels/.rels`.
/// - Otherwise, inserts the `_rels` I18N segment and appends `.rels` to the
///   final I18N segment of `source`.
///
/// # Examples
/// ```
/// # use roox::opc::relationships_part_name;
/// assert_eq!(relationships_part_name(""), "_rels/.rels");
/// assert_eq!(relationships_part_name("foo"), "_rels/foo.rels");
/// assert_eq!(relationships_part_name("foo/bar.xml"), "foo/_rels/bar.xml.rels");
/// ```
pub fn relationships_part_name(source: &str) -> String {
    if source.is_empty() {
        return "_rels/.rels".to_string();
    }
    match source.rsplit_once('/') {
        Some((parent, file_name)) if !parent.is_empty() => {
            format!("{parent}/_rels/{file_name}.rels")
        }
        _ => format!("_rels/{source}.rels"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_name_computation() {
        assert_eq!(relationships_part_name(""), "_rels/.rels");
        assert_eq!(relationships_part_name("foo"), "_rels/foo.rels");
        assert_eq!(
            relationships_part_name("foo/bar.xml"),
            "foo/_rels/bar.xml.rels"
        );
        assert_eq!(
            relationships_part_name("foo/bar/baz.xml"),
            "foo/bar/_rels/baz.xml.rels"
        );
    }
}
