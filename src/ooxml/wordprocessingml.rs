//! WordprocessingML main document part (ECMA-376 Part 1, Clause 22).
//!
//! A minimal working model of a WordprocessingML `w:document` part:
//!
//! ```text
//! w:document            -> Document
//!   w:body              -> Body
//!     w:p*              -> Vec<Paragraph>
//!        w:pPr?         -> (accepted, not modelled)
//!        w:r*           -> Vec<Run>
//!           w:rPr?      -> Option<RunProperties>   (bold / italic)
//!           w:t/cr/br   -> RunContent (Text, Cr, Br)
//! ```
//!
//! Both conformance classes are supported. The conformance is carried on the
//! [`Document`] and determines:
//!
//! - the default namespace used when serializing ([`W_NS`] for strict,
//!   [`W_NS_TRANSITIONAL`] for transitional), and
//! - the RELAX NG schema used when validating with [`Document::from_xml`].
//!
//! [`Document::to_xml`] emits the minimal form the schema allows, omitting
//! properties that are not set.
//!
//! # Reference
//! - ISO/IEC 29500-1:2021, Clause 22 (WordprocessingML)
//! - ISO/IEC 29500-4:2021

use anyxml::sax::XMLReader;
use anyxml::tree::{Element as XmlElement, TreeBuildHandler};

use crate::ooxml::error::OOXMLPartError;
use crate::ooxml::part_name::{ConformanceClass, PartName};
use crate::ooxml::shared_types::ST_OnOff;
use crate::ooxml::{validate_xml, W_NS, W_NS_TRANSITIONAL};

const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

fn unsupported(what: impl Into<String>) -> OOXMLPartError {
    OOXMLPartError::UnsupportedContent(what.into())
}

/// The `xml:space` attribute value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XMLSpace {
    /// `xml:space="default"` — processing whitespace may be collapsed.
    Default,
    /// `xml:space="preserve"` — all whitespace must be preserved.
    Preserve,
}

impl XMLSpace {
    /// The literal value of the `xml:space` attribute.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Preserve => "preserve",
        }
    }

    /// Parse an `xml:space` value.
    pub fn parse(v: &str) -> Self {
        match v.trim() {
            "preserve" => Self::Preserve,
            _ => Self::Default,
        }
    }
}

/// Run-level content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunContent {
    /// A text item (`w:t`).
    Text(Text),
    /// A hard control-return line break (`w:cr`).
    Cr,
    /// A soft line break (`w:br`).
    Br,
}

/// A text item (`w:t` element).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    content: String,
    xml_space: Option<XMLSpace>,
}

impl Text {
    /// Create a text item with the given content and no explicit space mode.
    pub fn new(s: impl Into<String>) -> Self {
        Self {
            content: s.into(),
            xml_space: None,
        }
    }

    /// Create a text item that explicitly preserves whitespace.
    pub fn preserve(s: impl Into<String>) -> Self {
        Self {
            content: s.into(),
            xml_space: Some(XMLSpace::Preserve),
        }
    }

    /// The text content.
    pub fn content(&self) -> &str {
        &self.content
    }

    /// The `xml:space` mode, if set.
    pub fn xml_space(&self) -> Option<XMLSpace> {
        self.xml_space
    }

    /// Set the text content.
    pub fn set_content(&mut self, v: impl Into<String>) {
        self.content = v.into();
    }

    /// Set the `xml:space` mode, or `None` to clear.
    pub fn set_xml_space(&mut self, v: Option<XMLSpace>) {
        self.xml_space = v;
    }
}

/// Run properties (a subset of `w_CT_RPr`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunProperties {
    bold: Option<ST_OnOff>,
    italic: Option<ST_OnOff>,
}

impl RunProperties {
    /// Create an empty run properties set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Bold or not.
    pub fn bold(&self) -> Option<bool> {
        self.bold.map(|v| v.as_bool())
    }

    /// Italic or not.
    pub fn italic(&self) -> Option<bool> {
        self.italic.map(|v| v.as_bool())
    }

    /// Set bold.
    pub fn set_bold(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.bold = v.map(Into::into);
    }

    /// Set italic.
    pub fn set_italic(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.italic = v.map(Into::into);
    }
}

/// A run (`w:r` element).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Run {
    properties: Option<RunProperties>,
    content: Vec<RunContent>,
}

impl Run {
    /// Create an empty run.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a run containing a single text item.
    pub fn text(s: impl Into<String>) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::Text(Text::new(s))],
        }
    }

    /// The run properties, if any.
    pub fn properties(&self) -> Option<&RunProperties> {
        self.properties.as_ref()
    }

    /// The content of the run.
    pub fn content(&self) -> &[RunContent] {
        &self.content
    }

    /// The content, mutably.
    pub fn content_mut(&mut self) -> &mut Vec<RunContent> {
        &mut self.content
    }

    /// Set the run properties, or `None` to clear.
    pub fn set_properties(&mut self, v: Option<RunProperties>) {
        self.properties = v;
    }
}

/// A paragraph (`w:p` element).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Paragraph {
    runs: Vec<Run>,
}

impl Paragraph {
    /// Create an empty paragraph.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a paragraph with a single text run.
    pub fn text(s: impl Into<String>) -> Self {
        Self {
            runs: vec![Run::text(s)],
        }
    }

    /// The runs in the paragraph.
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// The runs, as a mutable slice.
    pub fn runs_mut(&mut self) -> &mut Vec<Run> {
        &mut self.runs
    }

    /// Append a run to the paragraph.
    pub fn push_run(&mut self, r: Run) {
        self.runs.push(r);
    }
}

/// The body of a document (`w:body` element).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Body {
    paragraphs: Vec<Paragraph>,
}

impl Body {
    /// Create an empty body.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a body with a single text paragraph.
    pub fn text(s: impl Into<String>) -> Self {
        Self {
            paragraphs: vec![Paragraph::text(s)],
        }
    }

    /// The paragraphs in the body.
    pub fn paragraphs(&self) -> &[Paragraph] {
        &self.paragraphs
    }

    /// The paragraphs, as a mutable slice.
    pub fn paragraphs_mut(&mut self) -> &mut Vec<Paragraph> {
        &mut self.paragraphs
    }

    /// Append a paragraph to the body.
    pub fn push_paragraph(&mut self, p: Paragraph) {
        self.paragraphs.push(p);
    }
}

/// A WordprocessingML main document (`w:document` element).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    conformance: ConformanceClass,
    body: Body,
}

impl Default for Document {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl Document {
    /// Create a new empty document with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            body: Body::default(),
        }
    }

    /// Create a document with a single text paragraph.
    pub fn text(conformance: ConformanceClass, s: impl Into<String>) -> Self {
        Self {
            conformance,
            body: Body::text(s),
        }
    }

    /// The conformance class this document targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The body of the document.
    pub fn body(&self) -> &Body {
        &self.body
    }

    /// The body, mutably.
    pub fn body_mut(&mut self) -> &mut Body {
        &mut self.body
    }

    /// Set the body.
    pub fn set_body(&mut self, v: Body) {
        self.body = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        }
    }

    /// Parse a WordprocessingML main document from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the current model. Unsupported
    /// content (for example a `w:tbl`) produces
    /// [`OOXMLPartError::UnsupportedContent`].
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::WordprocessingMLMainDocument, conformance, xml)?;
        Self::build(&root, conformance)
    }

    /// Parse without RELAX NG validation.
    ///
    /// Useful when a caller has already validated the XML (for example, an OPC
    /// package reader that validates while unpacking).
    pub fn from_xml_unchecked(
        xml: &str,
        conformance: ConformanceClass,
    ) -> Result<Self, OOXMLPartError> {
        let mut reader = XMLReader::builder()
            .set_handler(TreeBuildHandler::default())
            .build();
        reader
            .parse_str(xml, None)
            .map_err(OOXMLPartError::XMLError)?;
        let root = reader
            .handler
            .document
            .document_element()
            .ok_or_else(|| unsupported("no document element in source XML"))?;
        Self::build(&root, conformance)
    }

    fn build(root: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if root.local_name().as_ref() != "document" {
            return Err(unsupported(format!(
                "expected <document> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "document root namespace {:#?} does not match conformance {conformance:?} (expected {expected_ns})",
                root.namespace_name().as_deref()
            )));
        }
        let body_el = root.first_element_child().into_iter().find(|c| {
            c.local_name().as_ref() == "body" && c.namespace_name().as_deref() == Some(expected_ns)
        });
        let Some(body_el) = body_el else {
            return Err(unsupported("missing <w:body> in document"));
        };
        let body = Body::build(&body_el, expected_ns)?;
        Ok(Self { conformance, body })
    }

    /// Serialize the document to an XML string.
    ///
    /// The default namespace used is determined by the conformance class.
    /// Properties that are not set are omitted.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let prefix = "w";
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("w:document", Some(ns.into()))
            .expect("w:document");
        root.declare_namespace(Some(prefix), ns).expect("xmlns:w");
        let mut body_el = doc
            .create_element("w:body", Some(ns.into()))
            .expect("w:body");
        Body::append(&self.body, &mut body_el, &doc, ns, prefix);
        root.append_child(body_el).expect("append w:body");
        doc.append_child(root).expect("append w:document");
        doc.to_string()
    }
}

impl Body {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut paragraphs = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:body>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "p" => {
                    let next = child.next_element_sibling();
                    paragraphs.push(Paragraph::build(&child, expected_ns)?);
                    cursor = next;
                }
                "tbl" => return Err(unsupported("w:tbl is not supported (yet)")),
                other => {
                    return Err(unsupported(format!(
                        "block-level element <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self { paragraphs })
    }

    fn append(body: &Body, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str, prefix: &str) {
        for p in &body.paragraphs {
            let mut p_el = doc.create_element("w:p", Some(ns.into())).expect("w:p");
            Paragraph::append(p, &mut p_el, doc, ns, prefix);
            el.append_child(p_el).expect("append w:p");
        }
    }
}

impl Paragraph {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut runs = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:p>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                // `w:pPr` is accepted (and intentionally not modelled): it is a
                // valid child of `w:p`, so a document that carries paragraph
                // properties still parses.
                "pPr" => {
                    cursor = child.next_element_sibling();
                }
                "r" => {
                    let next = child.next_element_sibling();
                    runs.push(Run::build(&child, expected_ns)?);
                    cursor = next;
                }
                other => {
                    return Err(unsupported(format!(
                        "run-level content <{other}> inside w:p is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self { runs })
    }

    fn append(p: &Paragraph, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str, _prefix: &str) {
        for r in &p.runs {
            let mut r_el = doc.create_element("w:r", Some(ns.into())).expect("w:r");
            Run::append(r, &mut r_el, doc, ns);
            el.append_child(r_el).expect("append w:r");
        }
    }
}

impl Run {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut properties = None;
        let mut content = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:r>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "rPr" => {
                    let next = child.next_element_sibling();
                    properties = Some(RunProperties::build(&child, expected_ns)?);
                    cursor = next;
                }
                "t" => {
                    let next = child.next_element_sibling();
                    content.push(RunContent::Text(Text::build(&child, expected_ns)?));
                    cursor = next;
                }
                "cr" => {
                    content.push(RunContent::Cr);
                    cursor = child.next_element_sibling();
                }
                "br" => {
                    content.push(RunContent::Br);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!("run content <{other}> is not supported (yet)")));
                }
            }
        }
        Ok(Self {
            properties,
            content,
        })
    }

    fn append(r: &Run, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(props) = &r.properties {
            let mut rpr = doc.create_element("w:rPr", Some(ns.into())).expect("w:rPr");
            RunProperties::append(props, &mut rpr, doc, ns);
            el.append_child(rpr).expect("append w:rPr");
        }
        for item in &r.content {
            match item {
                RunContent::Text(t) => {
                    let mut t_el = doc.create_element("w:t", Some(ns.into())).expect("w:t");
                    if let Some(space) = t.xml_space() {
                        t_el
                            .set_attribute("xml:space", Some(XML_NS), Some(space.as_str()))
                            .expect("xml:space");
                    }
                    t_el
                        .append_child(doc.create_text(t.content()).expect("text"))
                        .expect("w:t text");
                    el.append_child(t_el).expect("append w:t");
                }
                RunContent::Cr => {
                    let cr = doc.create_element("w:cr", Some(ns.into())).expect("w:cr");
                    el.append_child(cr).expect("append w:cr");
                }
                RunContent::Br => {
                    let br = doc.create_element("w:br", Some(ns.into())).expect("w:br");
                    el.append_child(br).expect("append w:br");
                }
            }
        }
    }
}

impl RunProperties {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut bold = None;
        let mut italic = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:rPr>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "b" => {
                    bold = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "i" => {
                    italic = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "run property <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self { bold, italic })
    }

    fn append(p: &RunProperties, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(b) = &p.bold {
            let mut b_el = doc.create_element("w:b", Some(ns.into())).expect("w:b");
            let val = b.format().to_string();
            b_el.set_attribute("w:val", Some(ns), Some(&val)).expect("w:b val");
            el.append_child(b_el).expect("append w:b");
        }
        if let Some(i) = &p.italic {
            let mut i_el = doc.create_element("w:i", Some(ns.into())).expect("w:i");
            let val = i.format().to_string();
            i_el.set_attribute("w:val", Some(ns), Some(&val)).expect("w:i val");
            el.append_child(i_el).expect("append w:i");
        }
    }
}

fn w_val_onoff(el: &XmlElement, expected_ns: &str) -> Result<ST_OnOff, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_OnOff::parse(&attr.value());
        }
    }
    // `w_CT_OnOff = attribute w:val { s_ST_OnOff }?` — the default is on.
    Ok(ST_OnOff::from(true))
}

impl Text {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "t" {
            return Err(unsupported(format!(
                "expected w:t but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "w:t is in {:?} but the document namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let content = el.text_content();
        let xml_space = el
            .attributes()
            .find(|a| {
                a.local_name().as_ref() == "space" && a.namespace_name().as_deref() == Some(XML_NS)
            })
            .map(|a| XMLSpace::parse(&a.value()));
        Ok(Self { content, xml_space })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strict_doc() -> Document {
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(Paragraph::text("Hello."));

        let mut p = Paragraph::new();
        let mut r = Run::new();
        let mut props = RunProperties::new();
        props.set_bold(Some(true));
        r.set_properties(Some(props));
        r.content_mut().push(RunContent::Text(Text::new("bold")));
        r.content_mut().push(RunContent::Cr);
        r.content_mut().push(RunContent::Text(Text::preserve("  spaced")));
        p.push_run(r);
        doc.body_mut().push_paragraph(p);
        doc
    }

    #[test]
    fn strict_round_trip() {
        let doc = strict_doc();
        let xml = doc.to_xml();
        assert!(
            xml.contains("xmlns:w=\"http://purl.oclc.org/ooxml/wordprocessingml/main\""),
            "{xml}"
        );
        assert!(xml.contains("Hello."), "{xml}");
        assert!(xml.contains("<w:b "), "bold element missing: {xml}");
        assert!(xml.contains("xml:space"), "xml:space missing: {xml}");

        let doc2 = Document::from_xml(&xml, ConformanceClass::Strict).expect("strict round-trip");
        assert_eq!(doc2.conformance(), ConformanceClass::Strict);
        let body = doc2.body();
        assert_eq!(body.paragraphs().len(), 2);
        let p2 = &body.paragraphs()[1];
        assert_eq!(p2.runs().len(), 1);
        let r = &p2.runs()[0];
        let props = r.properties().expect("run properties");
        assert_eq!(props.bold(), Some(true));
        assert_eq!(props.italic(), None);
        let content = r.content();
        assert_eq!(content.len(), 3, "{r:?}");
        assert!(matches!(&content[0], RunContent::Text(_)));
        assert!(matches!(&content[1], RunContent::Cr));
        let third = match &content[2] {
            RunContent::Text(t) => t,
            other => panic!("expected Text in run content slot 2, got {other:?}"),
        };
        assert!(matches!(third.xml_space(), Some(XMLSpace::Preserve)));
    }

    #[test]
    fn transitional_round_trip() {
        let doc = Document::text(ConformanceClass::Transitional, "Transitional");
        let xml = doc.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "transitional xml should use 2006 URIs, got: {xml}"
        );
        super::super::with_large_stack(move || {
            let doc2 = Document::from_xml(&xml, ConformanceClass::Transitional)
                .expect("transitional round-trip");
            assert_eq!(doc2.conformance(), ConformanceClass::Transitional);
            let p = &doc2.body().paragraphs()[0];
            let r = &p.runs()[0];
            assert_eq!(r.content().len(), 1);
            match &r.content()[0] {
                RunContent::Text(t) => assert_eq!(t.content(), "Transitional"),
                other => panic!("expected Text, got {other:?}"),
            }
        });
    }

    #[test]
    fn strict_and_transitional_do_not_cross_validate() {
        let strict_xml = Document::text(ConformanceClass::Strict, "strict").to_xml();
        assert!(strict_xml.contains("purl.oclc.org"), "{strict_xml}");
        let strict_xml2 = strict_xml.clone();
        let strict_err = super::super::with_large_stack(move || {
            Document::from_xml(&strict_xml2, ConformanceClass::Transitional).is_err()
        });
        assert!(strict_err, "strict xml must not validate as transitional");

        let trans_xml = Document::text(ConformanceClass::Transitional, "trans").to_xml();
        assert!(trans_xml.contains("schemas.openxmlformats.org"), "{trans_xml}");
        let trans_xml2 = trans_xml.clone();
        let trans_err = super::super::with_large_stack(move || {
            Document::from_xml(&trans_xml2, ConformanceClass::Strict).is_err()
        });
        assert!(trans_err, "transitional xml must not validate as strict");
    }

    #[test]
    fn no_explicit_xmlspace_round_trips_to_none() {
        let xml = concat!(
            "<document xmlns=\"http://purl.oclc.org/ooxml/wordprocessingml/main\">",
            "<body><p><r><t>hi</t></r></p></body>",
            "</document>",
        );
        let doc = super::super::with_large_stack(move || {
            Document::from_xml(xml, ConformanceClass::Strict).unwrap()
        });
        let t = match &doc.body().paragraphs()[0].runs()[0].content()[0] {
            RunContent::Text(t) => t,
            other => panic!("expected Text, got {other:?}"),
        };
        assert_eq!(t.content(), "hi");
        assert!(t.xml_space().is_none(), "no xml:space should round-trip to None");
    }

    #[test]
    fn explicit_default_xmlspace_round_trips_to_default() {
        let xml = concat!(
            "<document xmlns=\"http://purl.oclc.org/ooxml/wordprocessingml/main\">",
            "<body><p><r><t xml:space=",
            "\"default\">hi</t></r></p></body>",
            "</document>",
        );
        let doc = super::super::with_large_stack(move || {
            Document::from_xml(xml, ConformanceClass::Strict).unwrap()
        });
        let t = match &doc.body().paragraphs()[0].runs()[0].content()[0] {
            RunContent::Text(t) => t,
            other => panic!("expected Text, got {other:?}"),
        };
        assert!(matches!(t.xml_space(), Some(XMLSpace::Default)));
    }

    #[test]
    fn empty_document_round_trip() {
        let doc = Document::with_conformance(ConformanceClass::Strict);
        let xml = doc.to_xml();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml, ConformanceClass::Strict).expect("empty doc round-trip")
        });
        assert!(doc2.body().paragraphs().is_empty());
    }
}
