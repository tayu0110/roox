//! RELAX NG schemas for OPC package parts.
//!
//! The schemas are the compact-syntax (`.rnc`) versions of the XSD schemas in
//! `resources/xsd/opc`. They are embedded at compile time with `include_str!`
//! so that the crate can validate package parts without depending on the
//! schema files being present at run time.
//!
//! Schemas that use `include` directives (for example `xml.rnc`) are resolved
//! against the embedded resources via a custom [`SAXHandler`] that implements
//! the [`EntityResolver`] trait.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 Annex B Media Types stream
//! - ISO/IEC 29500-2:2021 Annex C Core Properties
//! - ISO/IEC 29500-2:2021 Annex F Relationship schema

use std::{
    collections::HashMap,
    io::Read,
    sync::OnceLock,
};

use anyxml::{
    error::XMLError,
    relaxng::RelaxNGSchema,
    sax::{
        DefaultSAXHandler, EntityResolver, ErrorHandler, SAXHandler, XMLReader,
    },
    tree::{Element, TreeBuildHandler},
    uri::URIString,
};

use crate::opc::error::PackageError;

/// Stable system identifier used when parsing the embedded schemas so that
/// error reports carry a recognisable origin. Nested resources are referenced
/// relative to this identifier using plain file names.
const SCHEMA_URI: &str = "roox://opc/schema";

/// Base directory (as a URI) under which the schema resources are addressed.
/// The main schemas themselves are addressed at `SCHEMA_URI`, and any resource
/// they `include`/`externalRef` is addressed as `RNC_DIR` + file name.
const RNC_DIR: &str = "roox://opc/";

/// Embedded resources keyed by the absolute system identifier they resolve to,
/// used to satisfy `include` and `externalRef` directives inside the schemas
/// without touching the file system.
fn embedded_resources() -> &'static HashMap<String, &'static str> {
    static RESOURCES: std::sync::OnceLock<HashMap<String, &'static str>> =
        std::sync::OnceLock::new();
    RESOURCES.get_or_init(|| {
        [(RNC_DIR.to_string() + "xml.rnc", XML_RNC)]
            .into_iter()
            .collect()
    })
}

static XML_RNC: &str = include_str!("../../resources/rnc/opc/xml.rnc");

static CONTENT_TYPES_RNC: &str = include_str!("../../resources/rnc/opc/opc-contentTypes.rnc");
static RELATIONSHIPS_RNC: &str = include_str!("../../resources/rnc/opc/opc-relationships.rnc");
static CORE_PROPERTIES_RNC: &str = include_str!("../../resources/rnc/opc/opc-coreProperties.rnc");

/// A SAX handler that resolves `include`/`externalRef` directives in RNC
/// schemas against the embedded resources of this crate, so the schema files
/// do not need to be readable from the file system at run time.
#[derive(Default)]
struct RncSchemaHandler {
    fatal_error: bool,
}

impl EntityResolver for RncSchemaHandler {
    fn resolve_entity(
        &mut self,
        name: &str,
        public_id: Option<&str>,
        base_uri: &anyxml::uri::URIStr,
        system_id: &anyxml::uri::URIStr,
    ) -> Result<anyxml::sax::InputSource<'static>, XMLError> {
        let uri = base_uri.resolve(system_id);
        if let Some(content) = embedded_resources().get(uri.as_escaped_str()) {
            let mut source = anyxml::sax::InputSource::from_content(content);
            source.set_system_id(uri);
            return Ok(source);
        }
        DefaultSAXHandler.resolve_entity(name, public_id, base_uri, system_id)
    }
}

impl ErrorHandler for RncSchemaHandler {
    fn error(&mut self, error: anyxml::sax::error::SAXParseError) {
        DefaultSAXHandler.error(error);
    }
    fn fatal_error(&mut self, error: anyxml::sax::error::SAXParseError) {
        self.fatal_error = true;
        DefaultSAXHandler.fatal_error(error);
    }
    fn warning(&mut self, error: anyxml::sax::error::SAXParseError) {
        DefaultSAXHandler.warning(error);
    }
}

impl SAXHandler for RncSchemaHandler {}

fn parse_rnc(source: &str) -> Result<RelaxNGSchema, PackageError> {
    let uri = URIString::parse(SCHEMA_URI).map_err(PackageError::UriParse)?;
    let mut handler = RncSchemaHandler::default();
    let schema =
        RelaxNGSchema::parse_compact_str(source, Some(&uri), Some(&mut handler))
            .map_err(PackageError::XMLError)?;
    if handler.fatal_error {
        return Err(PackageError::XMLError(XMLError::InternalError));
    }
    Ok(schema)
}

/// Schema for the Media Types stream part (`[Content_Types].xml`).
pub(crate) fn content_types_schema() -> &'static RelaxNGSchema {
    static SCHEMA: OnceLock<RelaxNGSchema> = OnceLock::new();
    SCHEMA.get_or_init(|| parse_rnc(CONTENT_TYPES_RNC).expect("content-types schema must be valid"))
}

/// Schema for relationship parts.
pub(crate) fn relationships_schema() -> &'static RelaxNGSchema {
    static SCHEMA: OnceLock<RelaxNGSchema> = OnceLock::new();
    SCHEMA.get_or_init(|| parse_rnc(RELATIONSHIPS_RNC).expect("relationships schema must be valid"))
}

/// Parse an XML part into a document tree.
fn parse_part<R: Read>(mut reader: R) -> Result<Element, PackageError> {
    let mut buf = Vec::new();
    reader.read_to_end(&mut buf).map_err(PackageError::Io)?;
    let xml = String::from_utf8(buf)?;
    let mut parser = XMLReader::builder()
        .set_handler(TreeBuildHandler::default())
        .build();
    parser
        .parse_str(&xml, None)
        .map_err(PackageError::XMLError)?;
    if parser.handler.fatal_error {
        return Err(PackageError::XMLError(XMLError::InternalError));
    }
    parser
        .handler
        .document
        .document_element()
        .ok_or_else(|| PackageError::XMLError(XMLError::InternalError))
}

/// Schema for the Core Properties part.
pub(crate) fn core_properties_schema() -> &'static RelaxNGSchema {
    static SCHEMA: OnceLock<RelaxNGSchema> = OnceLock::new();
    SCHEMA.get_or_init(|| parse_rnc(CORE_PROPERTIES_RNC).expect("core-properties schema must be valid"))
}

/// Parse a Media Types stream XML fragment and validate it against the schema.
pub(crate) fn read_content_types_xml(src: &str) -> Result<Element, PackageError> {
    let root = parse_part(std::io::Cursor::new(src.as_bytes()))?;
    let mut handler = RncSchemaHandler::default();
    let mut schema = content_types_schema().clone();
    schema
        .validate(&root, &mut handler)
        .map_err(PackageError::XMLError)?;
    if handler.fatal_error {
        return Err(PackageError::XMLError(XMLError::InternalError));
    }
    Ok(root)
}

/// Parse a relationships XML fragment and validate it against the schema.
pub(crate) fn read_relationships_xml(src: &str) -> Result<Element, PackageError> {
    let root = parse_part(std::io::Cursor::new(src.as_bytes()))?;
    let mut handler = RncSchemaHandler::default();
    let mut schema = relationships_schema().clone();
    schema
        .validate(&root, &mut handler)
        .map_err(PackageError::XMLError)?;
    if handler.fatal_error {
        return Err(PackageError::XMLError(XMLError::InternalError));
    }
    Ok(root)
}

/// Parse a Core Properties XML fragment and validate it against the schema.
pub(crate) fn read_core_properties_xml(src: &str) -> Result<Element, PackageError> {
    let root = parse_part(std::io::Cursor::new(src.as_bytes()))?;
    let mut handler = RncSchemaHandler::default();
    let mut schema = core_properties_schema().clone();
    schema
        .validate(&root, &mut handler)
        .map_err(PackageError::XMLError)?;
    if handler.fatal_error {
        return Err(PackageError::XMLError(XMLError::InternalError));
    }
    Ok(root)
}
