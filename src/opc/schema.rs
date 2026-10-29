//! RELAX NG schemas for OPC package parts.
//!
//! The schemas are the compact-syntax (`.rnc`) versions of the XSD schemas in
//! `resources/xsd/opc`. They are embedded at compile time with `include_str!`
//! so that the crate can validate package parts without depending on the
//! schema files being present at run time.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 Annex B Media Types stream
//! - ISO/IEC 29500-2:2021 Annex C Core Properties
//! - ISO/IEC 29500-2:2021 Annex F Relationship schema

use std::{io::Read, sync::OnceLock};

use anyxml::{
    error::XMLError,
    relaxng::RelaxNGSchema,
    sax::{DefaultSAXHandler, XMLReader},
    tree::{Element, TreeBuildHandler},
    uri::URIString,
};

use crate::opc::error::PackageError;

/// The `xsd` datatype prefix used by the RELAX NG compact-syntax schemas is
/// not bound by any XML declaration, so it must be declared explicitly in the
/// compact-syntax preamble.
const DATATYPES_PREAMBLE: &str = "datatypes xsd = \"http://www.w3.org/2001/XMLSchema-datatypes\"\n";

/// Stable system identifier used when parsing the embedded schemas so that
/// error reports carry a recognisable origin.
const SCHEMA_URI: &str = "roox://opc/schema";

static CONTENT_TYPES_RNC: &str = include_str!("../../resources/rnc/opc/opc-contentTypes.rnc");
static RELATIONSHIPS_RNC: &str = include_str!("../../resources/rnc/opc/opc-relationships.rnc");

fn parse_rnc(source: &str) -> Result<RelaxNGSchema, PackageError> {
    let rnc = format!("{DATATYPES_PREAMBLE}{source}");
    let uri = URIString::parse(SCHEMA_URI).map_err(PackageError::UriParse)?;
    RelaxNGSchema::parse_compact_str(&rnc, Some(&uri), Some(DefaultSAXHandler))
        .map_err(PackageError::XMLError)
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

/// Parse a Media Types stream XML fragment and validate it against the schema.
pub(crate) fn read_content_types_xml(src: &str) -> Result<Element, PackageError> {
    let root = parse_part(std::io::Cursor::new(src.as_bytes()))?;
    let mut schema = content_types_schema().clone();
    schema
        .validate(&root, DefaultSAXHandler)
        .map_err(PackageError::XMLError)?;
    Ok(root)
}

/// Parse a relationships XML fragment and validate it against the schema.
pub(crate) fn read_relationships_xml(src: &str) -> Result<Element, PackageError> {
    let root = parse_part(std::io::Cursor::new(src.as_bytes()))?;
    let mut schema = relationships_schema().clone();
    schema
        .validate(&root, DefaultSAXHandler)
        .map_err(PackageError::XMLError)?;
    Ok(root)
}
