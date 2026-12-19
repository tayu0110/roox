//! An OPC package.
//!
//! A package is a set of parts, the Media Types stream part, and one or more
//! relationships parts. It is stored as a ZIP archive; reading a package
//! validates its Media Types stream and relationships parts against the
//! RELAX NG schemas in `resources/rnc/opc`.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021

use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
};

use anyxml::uri::URIString;

use crate::opc::{
    MEDIA_TYPES_PART_NAME, ROOT_RELATIONSHIPS_PART_NAME, content_types::ContentTypes,
    error::PackageError, part::Part, relationships::Relationships,
};

/// An OPC package.
///
/// # Reference
/// - ISO/IEC 29500-2:2021
#[derive(Debug)]
pub struct Package {
    /// The absolute URI that serves as the base for resolving relationship
    /// targets and package references.
    base_uri: URIString,
    /// The Media Types stream part.
    content_types: ContentTypes,
    /// The root relationships part.
    root_relationships: Option<Relationships>,
    /// All non-relationships parts, keyed by part name (no leading slash).
    parts: BTreeMap<String, Part>,
    /// All relationships parts other than the root, keyed by the part name of
    /// their source.
    part_relationships: BTreeMap<String, Relationships>,
}

impl Package {
    /// Create an empty package with the given absolute base URI.
    ///
    /// # Errors
    /// Returns [`PackageError`] if `base_uri` is not absolute (i.e. has no
    /// scheme).
    ///
    /// # Reference
    /// - ISO/IEC 29500-2:2021 6.3
    pub fn new(base_uri: &URIString) -> Result<Self, PackageError> {
        if !base_uri.is_absolute() {
            return Err(PackageError::BaseURINotAbsolute);
        }
        Ok(Self {
            base_uri: base_uri.clone(),
            content_types: ContentTypes::default(),
            root_relationships: None,
            parts: BTreeMap::new(),
            part_relationships: BTreeMap::new(),
        })
    }

    /// Read a package from a reader that provides bytes of the ZIP archive.
    ///
    /// The Media Types stream part and the root relationships part are
    /// required and validated. Additional source parts and part-relationships
    /// parts are read into memory.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the archive is malformed, a required part
    /// is missing or invalid, or a part's media type cannot be determined.
    ///
    /// # Reference
    /// - ISO/IEC 29500-2:2021 9.4 (Reading a package)
    pub fn from_reader<R: Read>(mut reader: R, base_uri: &URIString) -> Result<Self, PackageError> {
        if !base_uri.is_absolute() {
            return Err(PackageError::BaseURINotAbsolute);
        }
        let mut buf = Vec::new();
        reader.read_to_end(&mut buf).map_err(PackageError::Io)?;

        let mut archive = zip::ZipArchive::new(Cursor::new(buf))?;
        let mut names: Vec<String> = archive
            .file_names()
            .map(|s| s.map(|s| s.into_owned()))
            .collect::<Result<_, _>>()
            .map_err(PackageError::ZipError)?;

        // Required parts.
        if !names.iter().any(|n| n == MEDIA_TYPES_PART_NAME) {
            return Err(PackageError::MissingRequiredPart(
                MEDIA_TYPES_PART_NAME.to_string(),
            ));
        }
        if !names.iter().any(|n| n == ROOT_RELATIONSHIPS_PART_NAME) {
            return Err(PackageError::MissingRequiredPart(
                ROOT_RELATIONSHIPS_PART_NAME.to_string(),
            ));
        }

        let read_part = |archive: &mut zip::ZipArchive<Cursor<Vec<u8>>>, name: &str| -> String {
            let mut f = archive.by_name(name).unwrap();
            let mut buf = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut buf).unwrap();
            drop(f);
            String::from_utf8(buf).expect("part is XML, hence UTF-8")
        };

        let ct_xml = read_part(&mut archive, MEDIA_TYPES_PART_NAME);
        let content_types = ContentTypes::from_reader(&ct_xml)?;
        let rel_xml = read_part(&mut archive, ROOT_RELATIONSHIPS_PART_NAME);
        let root_relationships = Relationships::from_reader("", base_uri, &rel_xml)?;

        // Drop the required parts from the list of source parts to read.
        names.retain(|n| n != MEDIA_TYPES_PART_NAME && n != ROOT_RELATIONSHIPS_PART_NAME);

        // Read the remaining parts (source parts + part relationships parts).
        let mut parts: BTreeMap<String, Part> = BTreeMap::new();
        let mut part_relationships: BTreeMap<String, Relationships> = BTreeMap::new();

        for name in &names {
            let normalized = name.trim_start_matches('/').to_string();
            let is_rels = normalized
                .rsplit('/')
                .nth(1)
                .map(|p| p == "_rels")
                .unwrap_or(false)
                && normalized.ends_with(".rels");

            let part_name_no_slash = &normalized;
            let mut f = archive.by_name(name)?;
            let mut bytes: Vec<u8> = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut bytes).map_err(PackageError::Io)?;
            drop(f);

            if is_rels {
                // `dir/_rels/file.rels` names the source part `dir/file`; at
                // the package root, `_rels/file.rels` names `file`.
                let base = normalized.strip_suffix(".rels").ok_or_else(|| {
                    PackageError::XMLError(anyxml::error::XMLError::InternalError)
                })?;
                let source = match base.strip_prefix("_rels/") {
                    Some(rest) => rest.to_string(),
                    None => {
                        let (dir, file) = base.rsplit_once("/_rels/").ok_or_else(|| {
                            PackageError::XMLError(anyxml::error::XMLError::InternalError)
                        })?;
                        format!("{dir}/{file}")
                    }
                };
                let xml = String::from_utf8(bytes).map_err(|e| PackageError::Utf8(Box::new(e)))?;
                let target = Relationships::from_reader(&source, base_uri, &xml)?;
                if part_relationships.insert(source.clone(), target).is_some() {
                    return Err(PackageError::XMLError(
                        anyxml::error::XMLError::InternalError,
                    ));
                }
                // Attach the relationships to the source part when it was
                // already read; when it is read later, it looks the
                // relationships up here.
                if let Some(part) = parts.get_mut(&source) {
                    part.set_relationships(
                        part_relationships
                            .get(&source)
                            .expect("relationships was just inserted")
                            .clone(),
                    );
                }
            } else {
                let media_type = content_types.media_type_of(part_name_no_slash);
                let mut part = Part::new(part_name_no_slash.to_string(), media_type, bytes);
                // If there is a relationships part for this source, attach it.
                if let Some(rels) = part_relationships.get(part_name_no_slash) {
                    part.set_relationships(rels.clone());
                }
                if parts.insert(part_name_no_slash.to_string(), part).is_some() {
                    return Err(PackageError::XMLError(
                        anyxml::error::XMLError::InternalError,
                    ));
                }
            }
        }

        let base_uri = base_uri.clone();
        Ok(Self {
            base_uri,
            content_types,
            root_relationships: Some(root_relationships),
            parts,
            part_relationships,
        })
    }

    /// The absolute base URI of this package.
    pub fn base_uri(&self) -> &URIString {
        &self.base_uri
    }

    /// The Media Types stream of this package.
    pub fn content_types(&self) -> &ContentTypes {
        &self.content_types
    }

    /// The root relationships part, if present.
    pub fn root_relationships(&self) -> Option<&Relationships> {
        self.root_relationships.as_ref()
    }

    /// A source part by name (with or without a leading slash), or `None`.
    /// The Media Types stream and relationships parts are not returned here;
    /// use [`ContentTypes`] and [`Relationships`] for those.
    pub fn part(&self, part_name: &str) -> Option<&Part> {
        self.parts.get(part_name.trim_start_matches('/'))
    }

    /// The relationships part for the given source part, if any.
    pub fn relationships_of(&self, source: &str) -> Option<&Relationships> {
        let source = source.trim_start_matches('/');
        if source.is_empty() {
            self.root_relationships.as_ref()
        } else {
            self.part_relationships.get(source)
        }
    }

    /// All parts of the package, excluding the Media Types stream and the
    /// relationships parts.
    pub fn parts(&self) -> impl Iterator<Item = &Part> {
        self.parts.values()
    }

    /// All relationships parts of the package (root + part relationships).
    pub fn relationships(&self) -> impl Iterator<Item = &Relationships> {
        self.root_relationships
            .iter()
            .chain(self.part_relationships.values())
    }

    /// Add or replace a source part.
    pub fn insert_part(&mut self, part: Part) {
        let name = part.part_name().trim_start_matches('/').to_string();
        self.parts.insert(name, part);
    }

    /// Replace the Media Types stream.
    pub fn replace_content_types(&mut self, ct: ContentTypes) {
        self.content_types = ct;
    }

    /// Replace the package's (root) relationships part.
    pub fn replace_root_relationships(&mut self, rels: Relationships) {
        self.root_relationships = Some(rels);
    }

    /// Add or replace a relationships part. `source` is the source part name
    /// (empty for root).
    pub fn insert_relationships(&mut self, source: impl Into<String>, rels: Relationships) {
        let source = source.into().trim_start_matches('/').to_string();
        if source.is_empty() {
            self.root_relationships = Some(rels);
        } else {
            self.part_relationships.insert(source, rels);
        }
    }

    /// Remove a source part by name, returning it if present.
    pub fn remove_part(&mut self, part_name: &str) -> Option<Part> {
        let name = part_name.trim_start_matches('/').to_string();
        self.part_relationships.remove(&name);
        self.parts.remove(&name)
    }

    /// Serialize the package to ZIP archive bytes.
    ///
    /// All source parts, relationships parts, and the Media Types stream are
    /// written. Any source part without a media type in the Media Types
    /// stream is still written, but reading it back later may fail.
    ///
    /// # Errors
    /// Returns [`PackageError`] if serialization of a part fails.
    ///
    /// # Reference
    /// - ISO/IEC 29500-2:2021 9.5 (Writing a package)
    pub fn to_zip(&self) -> Result<Vec<u8>, PackageError> {
        let cursor = Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(cursor);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);

        // First write the Media Types stream and the root relationships
        // (required parts).
        let ct_xml = self.content_types().to_xml();
        writer
            .start_file(MEDIA_TYPES_PART_NAME, opts)
            .map_err(PackageError::ZipError)?;
        writer
            .write_all(ct_xml.as_bytes())
            .map_err(PackageError::Io)?;

        if let Some(rels) = self.root_relationships.as_ref() {
            let xml = rels.to_xml();
            writer
                .start_file(ROOT_RELATIONSHIPS_PART_NAME, opts)
                .map_err(PackageError::ZipError)?;
            writer.write_all(xml.as_bytes()).map_err(PackageError::Io)?;
        }

        // Then write all the source parts and part relationships parts.
        for part in self.parts.values() {
            writer
                .start_file(part.part_name(), opts)
                .map_err(PackageError::ZipError)?;
            writer.write_all(part.source()).map_err(PackageError::Io)?;
        }
        for (source, rels) in self.part_relationships.iter() {
            let rels_name = crate::opc::relationships_part_name(source);
            let xml = rels.to_xml();
            writer
                .start_file(&rels_name, opts)
                .map_err(PackageError::ZipError)?;
            writer.write_all(xml.as_bytes()).map_err(PackageError::Io)?;
        }

        let cursor = writer.finish().map_err(PackageError::ZipError)?;
        Ok(cursor.into_inner())
    }
}
