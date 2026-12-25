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

use std::collections::{HashMap, HashSet};

use anyxml::{
    XML_XML_NAMESPACE,
    error::XMLError,
    relaxng::RelaxNGSchema,
    sax::{DefaultSAXHandler, EntityResolver, ErrorHandler, SAXHandler, XMLReader},
    tree::{Element, TreeBuildHandler},
    uri::URIString,
};

use crate::ooxml::error::OOXMLPartError;
use crate::ooxml::part_name::{ConformanceClass, PartName};
use crate::ooxml::{A_NS, A_NS_TRANSITIONAL, SML_NS, SML_NS_TRANSITIONAL};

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
    let ignorable = ignorable_namespace_names(&root);
    strip_mce_attributes(&root);
    strip_mce_elements(&root, &ignorable);
    strip_xml_space_attributes(&root);
    unwrap_alternate_content(&root);
    normalize_bullet_size(&root);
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
const MCE_ATTRIBUTES: [&str; 4] = [
    "Ignorable",
    "mustUnderstand",
    "preserveSpace",
    "processContent",
];

/// Resolve the prefixes listed by the document root's `mc:Ignorable` attribute to
/// their namespace names.
///
/// ECMA-376 Part 3 (Markup Compatibility and Extensibility) lets a producer
/// declare, on the document root, that the namespaces named by `mc:Ignorable`
/// are understood only as extensions that a base-format consumer may ignore. The
/// crate's RELAX NG grammars describe the base document format and do not
/// accommodate the extension content those namespaces carry (for example the
/// `w14:paraId` attribute or the `xr:revisionPtr` element that producers emit),
/// so those namespaces are collected here and their content is removed before
/// validation. This lets such documents be read while keeping the crate's schemas
/// spec-conformant.
///
/// The prefixes are resolved against the namespace declarations that are in scope
/// on the root element, because an ignorable namespace is identified by its URI,
/// not by the prefix that happens to bind it.
fn ignorable_namespace_names(root: &Element) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut declarations: HashMap<String, String> = HashMap::new();
    for namespace in root.namespaces() {
        if let Some(prefix) = namespace.prefix() {
            declarations.insert(prefix.to_string(), namespace.namespace_name().to_string());
        }
    }
    if let Some(value) = root.get_attribute("Ignorable", Some(MCE_NS)) {
        for prefix in value.split_whitespace() {
            if let Some(namespace_name) = declarations.get(prefix) {
                names.insert(namespace_name.clone());
            }
        }
    }
    names
}

/// Remove every attribute and element whose name belongs to an ignorable
/// namespace, in place.
///
/// An attribute or element is ignorable when its namespace name is one of the
/// namespaces declared by the document root's `mc:Ignorable` attribute. Removing
/// them before RELAX NG validation lets documents that carry producer-specific
/// markup compatibility content be read without extending the crate's schemas.
///
/// When every element child of a base-namespace element was removed because it
/// belonged to an ignorable namespace, the now-empty container itself is also
/// removed. Producers wrap ignorable extension content in base-namespace
/// containers such as `x:extLst` / `x:ext` whose grammars require at least one
/// child, so keeping the emptied container would make the document fail
/// validation even though the content it carried is ignorable.
fn strip_mce_elements(element: &Element, ignorable: &HashSet<String>) {
    if ignorable.is_empty() {
        return;
    }
    let element = element.clone();
    let mut element = element;
    for attribute in element.attributes().collect::<Vec<_>>() {
        if let Some(namespace_name) = attribute.namespace_name()
            && ignorable.contains(&*namespace_name)
        {
            element.remove_attribute_node(attribute).ok();
        }
    }
    let had_element_children = element.first_element_child().is_some();
    let mut child = element.first_element_child();
    while let Some(mut child_element) = child {
        let next = child_element.next_element_sibling();
        let ignorable_element = child_element
            .namespace_name()
            .is_some_and(|namespace_name| ignorable.contains(&*namespace_name));
        if ignorable_element {
            child_element.detach().ok();
        } else {
            strip_mce_elements(&child_element, ignorable);
        }
        child = next;
    }
    if had_element_children && element.first_element_child().is_none() {
        element.detach().ok();
    }
}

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

/// Remove `xml:space` attributes from SpreadsheetML elements, in place.
///
/// SpreadsheetML defines its shared-string text type as a plain string
/// (`s_ST_Xstring`), so the SpreadsheetML grammars do not allow the
/// `xml:space` attribute that producers such as LibreOffice place on `<si><t>`
/// elements. Removing the attribute before validation lets such documents be
/// read while keeping the crate's schemas spec-conformant.
fn strip_xml_space_attributes(element: &anyxml::tree::Element) {
    let mut element = element.clone();
    let namespace_name = element.namespace_name();
    if namespace_name.as_deref() == Some(SML_NS)
        || namespace_name.as_deref() == Some(SML_NS_TRANSITIONAL)
    {
        while element
            .remove_attribute("space", Some(XML_XML_NAMESPACE))
            .is_some()
        {}
    }
    let mut child = element.first_element_child();
    while let Some(child_element) = child {
        strip_xml_space_attributes(&child_element);
        child = child_element.next_element_sibling();
    }
}

/// Replace every `mc:AlternateContent` element with its fallback content, in
/// place.
///
/// ECMA-376 Part 3 (Markup Compatibility and Extensibility) defines
/// `mc:AlternateContent` to select the `mc:Choice` branch when the namespaces
/// named by its `Requires` attribute are supported, and the `mc:Fallback`
/// branch otherwise. The crate's RELAX NG grammars describe the base document
/// format and do not accommodate the extension content that appears in the
/// choice branch (for example a `p14`-specific attribute on a transition
/// element), so the fallback branch is used. This lets documents that use
/// markup compatibility be read while keeping the crate's schemas
/// spec-conformant.
fn unwrap_alternate_content(element: &anyxml::tree::Element) {
    let mut child = element.first_element_child();
    while let Some(mut child_element) = child {
        if child_element.namespace_name().as_deref() == Some(MCE_NS)
            && &*child_element.local_name() == "AlternateContent"
        {
            let mut fallback = child_element.first_element_child().filter(|e| {
                e.namespace_name().as_deref() == Some(MCE_NS) && &*e.local_name() == "Fallback"
            });
            while let Some(mut fallback_child) =
                fallback.as_mut().and_then(|e| e.first_element_child())
            {
                child_element
                    .insert_previous_sibling(fallback_child.clone())
                    .ok();
                fallback_child.detach().ok();
            }
            child_element.detach().ok();
        } else {
            unwrap_alternate_content(&child_element);
        }
        child = child_element.next_element_sibling();
    }
}

/// Normalize the `val` attribute of `a:buSzPct` elements, in place.
///
/// The specification defines the bullet size percent type (`a_ST_TextBulletSizePercent`) as a percentage string in the range 25% to 400% (for example `45%`). Some producers (for example LibreOffice) emit the value as an integer number of thousandths of a percent (for example `45000`) instead. When the attribute value is a plain integer without a percent sign, it is rewritten to the percentage form the schema requires.
fn normalize_bullet_size(element: &anyxml::tree::Element) {
    let element = element.clone();
    let namespace_name = element.namespace_name();
    let is_drawingml = namespace_name.as_deref() == Some(A_NS)
        || namespace_name.as_deref() == Some(A_NS_TRANSITIONAL);
    if is_drawingml
        && &*element.local_name() == "buSzPct"
        && let Some(value) = element.get_attribute("val", None)
        && !value.ends_with('%')
        && let Ok(thousandths) = value.parse::<u32>()
    {
        let percent = thousandths / 1000;
        let normalized = format!("{percent}%");
        if let Some(mut attribute) = element.get_attribute_node("val", None) {
            attribute.set_value(&normalized).ok();
        }
    }
    let mut child = element.first_element_child();
    while let Some(child_element) = child {
        normalize_bullet_size(&child_element);
        child = child_element.next_element_sibling();
    }
}
