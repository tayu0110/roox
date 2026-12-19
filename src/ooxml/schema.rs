//! Schema loading and validation for OOXML content parts.
//!
//! OOXML parts are validated against the RELAX NG schemas in
//! `resources/rnc/ooxml`. The schemas are the compact-syntax (`.rnc`) versions
//! of the XSD schemas in `resources/xsd/ooxml`, embedded at compile time by the
//! `super::resources` module so a part can be validated without the schema
//! files being readable on disk.
//!
//! A schema that `include`s another schema (for example
//! `WordprocessingML_Main_Document.rnc` including `wml.rnc`) is resolved against
//! those embedded resources by the `RncSchemaHandler` below, which
//! implements the anyxml [`EntityResolver`] trait. This is the same mechanism used by the OPC schemas, generalised from
//! a single conformance resource table to the strict and transitional tables.
//!
//! # Reference
//! - ISO/IEC 29500-1:2021, Part 1 (ECMA-376 Part 1)

use std::io::Read;

use anyxml::{
    error::XMLError,
    relaxng::RelaxNGSchema,
    sax::{DefaultSAXHandler, EntityResolver, ErrorHandler, SAXHandler, XMLReader},
    tree::{Element, TreeBuildHandler},
    uri::URIString,
};

use crate::ooxml::error::OOXMLPartError;
use crate::ooxml::part_name::{ConformanceClass, PartName};

/// Conformance resource base URI for the `strict` class.
const STRICT_DIR: &str = "roox://ooxml/strict/";
/// Conformance resource base URI for the `transitional` class.
const TRANSITIONAL_DIR: &str = "roox://ooxml/transitional/";

/// A SAX handler that resolves `include`/`externalRef` directives in OOXML RNC
/// schemas against the embedded resources of this crate, so the schema files do
/// not need to be readable from the file system at run time.
///
/// The conformance class of the schema being parsed selects which resource
/// table is consulted; every schema address is derived from that table's base
/// URI so that the file name in an `include` directive is enough to find the
/// corresponding embedded resource.
#[derive(Default)]
pub(crate) struct RncSchemaHandler {
    fatal_error: bool,
}

/// Resolve the embedded content that a resolved schema URI refers to, if it
/// belongs to one of the known conformance resource tables.
fn resolve_embedded(uri: &anyxml::uri::URIStr) -> Option<&'static str> {
    let path = uri.as_escaped_str();
    let (table, file_name) = if let Some(name) = path.strip_prefix(STRICT_DIR) {
        (super::resources::strict::RESOURCES, name)
    } else if let Some(name) = path.strip_prefix(TRANSITIONAL_DIR) {
        (super::resources::transitional::RESOURCES, name)
    } else {
        return None;
    };
    table
        .iter()
        .find(|(name, _)| *name == file_name)
        .map(|(_, content)| *content)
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
        if let Some(content) = resolve_embedded(&uri) {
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

/// The base URI of a part schema for a given conformance class.
fn schema_uri(name: PartName, conformance: ConformanceClass) -> String {
    let base = match conformance {
        ConformanceClass::Strict => STRICT_DIR,
        ConformanceClass::Transitional => TRANSITIONAL_DIR,
    };
    format!("{base}{}", name.file_name())
}

/// Look up the embedded content of a part schema.
fn embedded_schema(name: PartName, conformance: ConformanceClass) -> Option<&'static str> {
    let file_name = name.file_name();
    let table = match conformance {
        ConformanceClass::Strict => super::resources::strict::RESOURCES,
        ConformanceClass::Transitional => super::resources::transitional::RESOURCES,
    };
    table.iter().find(|(n, _)| *n == file_name).map(|(_, c)| *c)
}

/// Parse the embedded schema for the given part and conformance class.
pub fn parse_schema(
    name: PartName,
    conformance: ConformanceClass,
) -> Result<RelaxNGSchema, OOXMLPartError> {
    let source = embedded_schema(name, conformance).ok_or_else(|| OOXMLPartError::UnknownPart {
        name: name.file_name().to_string(),
    })?;
    let uri = URIString::parse(schema_uri(name, conformance)).map_err(OOXMLPartError::UriParse)?;
    let mut handler = RncSchemaHandler::default();
    let schema = RelaxNGSchema::parse_compact_str(source, Some(&uri), Some(&mut handler))
        .map_err(OOXMLPartError::XMLError)?;
    if handler.fatal_error {
        return Err(OOXMLPartError::XMLError(XMLError::InternalError));
    }
    Ok(schema)
}

thread_local! {
    static SCHEMA_CACHE: std::cell::RefCell<std::collections::HashMap<(PartName, ConformanceClass), RelaxNGSchema>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn cached_schema(
    name: PartName,
    conformance: ConformanceClass,
) -> Result<RelaxNGSchema, OOXMLPartError> {
    SCHEMA_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(schema) = cache.get(&(name, conformance)) {
            return Ok(schema.clone());
        }
        let schema = super::with_large_stack(|| parse_schema(name, conformance))?;
        cache.insert((name, conformance), schema.clone());
        Ok(schema)
    })
}

/// Parse an XML part into a document tree.
fn parse_part<R: Read>(mut reader: R) -> Result<Element, OOXMLPartError> {
    let mut buf = Vec::new();
    reader.read_to_end(&mut buf).map_err(OOXMLPartError::Io)?;
    let xml = String::from_utf8(buf)?;
    let mut parser = XMLReader::builder()
        .set_handler(TreeBuildHandler::default())
        .build();
    parser
        .parse_str(&xml, None)
        .map_err(OOXMLPartError::XMLError)?;
    if parser.handler.fatal_error {
        return Err(OOXMLPartError::XMLError(XMLError::InternalError));
    }
    parser
        .handler
        .document
        .document_element()
        .ok_or_else(|| OOXMLPartError::XMLError(XMLError::InternalError))
}

/// Validate an XML string against the part schema. Returns the parsed document.
///
/// The RELAX NG validator recurses deeply when building and validating the
/// transitional WordprocessingML grammars, so validation runs on a dedicated
/// thread with an enlarged stack. The
/// compiled schema is cached so the deep grammar build happens at most once
/// per part and conformance class.
pub fn validate_xml(
    name: PartName,
    conformance: ConformanceClass,
    src: &str,
) -> Result<Element, OOXMLPartError> {
    let root = parse_part(std::io::Cursor::new(src.as_bytes()))?;
    strip_mce_attributes(&root);
    let mut handler = RncSchemaHandler::default();
    let mut schema = cached_schema(name, conformance)?;
    schema
        .validate(&root, &mut handler)
        .map_err(OOXMLPartError::XMLError)?;
    if handler.fatal_error {
        return Err(OOXMLPartError::XMLError(XMLError::InternalError));
    }
    Ok(root)
}

/// The Markup Compatibility namespace used by Office Open XML producers
/// (ECMA-376 Part 3, Markup Compatibility and Extensibility).
const MCE_NS: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// The Markup Compatibility attributes that the MCE processing model permits
/// on any element, removed before RELAX NG validation so that producers which
/// use markup compatibility (for example LibreOffice, which emits
/// `mc:Ignorable` on the document root) can be read.
const MCE_ATTRIBUTES: [&str; 4] = ["Ignorable", "mustUnderstand", "preserveSpace", "processContent"];

/// Remove the Markup Compatibility attributes (`mc:Ignorable`,
/// `mc:mustUnderstand`, `mc:preserveSpace`, and `mc:processContent`) from
/// `element` and all of its descendants, in place.
///
/// The MCE processing model treats these attributes as annotations that do not
/// carry information for the consumer of the document, so removing them before
/// validation keeps the crate's schemas spec-conformant while allowing documents
/// that use markup compatibility to be read.
fn strip_mce_attributes(element: &anyxml::tree::Element) {
    let mut element = element.clone();
    for name in MCE_ATTRIBUTES {
        while element.remove_attribute(name, Some(MCE_NS)).is_some() {}
    }
    let mut child = element.first_element_child();
    while let Some(child_element) = child {
        strip_mce_attributes(&child_element);
        child = child_element.next_element_sibling();
    }
}
