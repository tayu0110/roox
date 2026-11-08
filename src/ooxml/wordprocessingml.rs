//! WordprocessingML main document part (ECMA-376 Part 1, Clause 22).
//!
//! A minimal working model of a WordprocessingML `w:document` part:
//!
//! ```text
//! w:document            -> Document
//!   w:body              -> Body            (Vec<Block>)
//!     w:p*              -> Block::Paragraph(Paragraph)
//!        w:pPr?         -> (accepted, not modelled)
//!        w:r*           -> Vec<Run>
//!           w:rPr?      -> Option<RunProperties>   (bold / italic / strike /
//!                                                       smallCaps / color / u /
//!                                                       vertAlign)
//!           w:t/cr/br   -> RunContent (Text, Cr, Br)
//!     w:tbl*            -> Block::Table(Table)
//!        w:tblPr/w:tblGrid -> (accepted, required, not modelled)
//!        w:tr*          -> Vec<TableRow>
//!        w:tc*          -> Vec<TableCell>   (Vec<Block>, so tables nest)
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
use crate::ooxml::shared_types::{ST_HexColor, ST_OnOff, ST_Underline, ST_VerticalAlignRun};
use crate::ooxml::{W_NS, W_NS_TRANSITIONAL, validate_xml};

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
    strike: Option<ST_OnOff>,
    small_caps: Option<ST_OnOff>,
    color: Option<ST_HexColor>,
    /// Underline style. `None` means no `w:u` element (no underline).
    /// A bare `<w:u/>` (no `w:val`) is interpreted as [`ST_Underline::Single`].
    underline: Option<ST_Underline>,
    vert_align: Option<ST_VerticalAlignRun>,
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

    /// Strike-out or not.
    pub fn strike(&self) -> Option<bool> {
        self.strike.map(|v| v.as_bool())
    }

    /// Small-caps or not.
    pub fn small_caps(&self) -> Option<bool> {
        self.small_caps.map(|v| v.as_bool())
    }

    /// Font colour, if set.
    pub fn color(&self) -> Option<&ST_HexColor> {
        self.color.as_ref()
    }

    /// The underline style, if a `w:u` element is present.
    ///
    /// A bare `<w:u/>` (no `w:val`) is interpreted as
    /// [`ST_Underline::Single`].
    pub fn underline(&self) -> Option<ST_Underline> {
        self.underline
    }

    /// Vertical alignment (subscript, superscript, ...), if set.
    pub fn vert_align(&self) -> Option<&ST_VerticalAlignRun> {
        self.vert_align.as_ref()
    }

    /// Set bold.
    pub fn set_bold(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.bold = v.map(Into::into);
    }

    /// Set italic.
    pub fn set_italic(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.italic = v.map(Into::into);
    }

    /// Set strike-out.
    pub fn set_strike(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.strike = v.map(Into::into);
    }

    /// Set small-caps.
    pub fn set_small_caps(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.small_caps = v.map(Into::into);
    }

    /// Set font colour, or `None` to clear.
    pub fn set_color(&mut self, v: Option<impl Into<ST_HexColor>>) {
        self.color = v.map(Into::into);
    }

    /// Set underline style, or `None` to remove the underline element.
    pub fn set_underline(&mut self, v: Option<ST_Underline>) {
        self.underline = v;
    }

    /// Set vertical alignment, or `None` to clear.
    pub fn set_vert_align(&mut self, v: Option<ST_VerticalAlignRun>) {
        self.vert_align = v;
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

/// A cell in a table row (`w:tc` element).
///
/// A cell holds block-level content (paragraphs and nested tables). The schema
/// requires at least one such block; a cell built from a valid document always
/// has one, and [`TableCell::text`] (the common "one line of text" case)
/// produces one automatically.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableCell {
    blocks: Vec<Block>,
}

impl TableCell {
    /// Create an empty cell.
    ///
    /// Note: a cell must ultimately contain at least one block to be valid.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a cell holding a single paragraph of text.
    pub fn text(s: impl Into<String>) -> Self {
        Self {
            blocks: vec![Block::Paragraph(Paragraph::text(s))],
        }
    }

    /// The block-level content of the cell.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The block-level content, as a mutable slice.
    pub fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    /// Append a block (paragraph or table) to the cell.
    pub fn push_block(&mut self, b: Block) {
        self.blocks.push(b);
    }

    /// Append a paragraph to the cell.
    pub fn push_paragraph(&mut self, p: Paragraph) {
        self.blocks.push(Block::Paragraph(p));
    }
}

/// A row in a table (`w:tr` element).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableRow {
    cells: Vec<TableCell>,
}

impl TableRow {
    /// Create an empty row.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a row from a list of cell text items.
    pub fn of_cells(cells: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            cells: cells.into_iter().map(TableCell::text).collect(),
        }
    }

    /// The cells in the row.
    pub fn cells(&self) -> &[TableCell] {
        &self.cells
    }

    /// The cells, as a mutable slice.
    pub fn cells_mut(&mut self) -> &mut Vec<TableCell> {
        &mut self.cells
    }

    /// Append a cell to the row.
    pub fn push_cell(&mut self, c: TableCell) {
        self.cells.push(c);
    }
}

/// A table (`w:tbl` element).
///
/// The schema requires `w:tblPr` and `w:tblGrid` children. Neither carries
/// content in the current minimal model, so they are always serialized as empty
/// elements.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    rows: Vec<TableRow>,
}

impl Table {
    /// Create an empty table (no rows).
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a table from a rectangular grid of cell text items
    /// (each inner vector is one row).
    pub fn grid(grid: impl IntoIterator<Item = Vec<String>>) -> Self {
        Self {
            rows: grid.into_iter().map(TableRow::of_cells).collect(),
        }
    }

    /// The rows in the table.
    pub fn rows(&self) -> &[TableRow] {
        &self.rows
    }

    /// The rows, as a mutable slice.
    pub fn rows_mut(&mut self) -> &mut Vec<TableRow> {
        &mut self.rows
    }

    /// Append a row to the table.
    pub fn push_row(&mut self, r: TableRow) {
        self.rows.push(r);
    }
}

/// Block-level content in a body or table cell: a paragraph (`w:p`) or a table
/// (`w:tbl`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A paragraph (`w:p`).
    Paragraph(Paragraph),
    /// A table (`w:tbl`).
    Table(Table),
}

impl Block {
    /// The schema local name of this block element
    /// (`p` for a paragraph, `tbl` for a table).
    pub const fn local_name(&self) -> &'static str {
        match self {
            Self::Paragraph(_) => "p",
            Self::Table(_) => "tbl",
        }
    }

    /// The paragraph, if this block is one.
    pub fn as_paragraph(&self) -> Option<&Paragraph> {
        match self {
            Self::Paragraph(p) => Some(p),
            Self::Table(_) => None,
        }
    }

    /// The table, if this block is one.
    pub fn as_table(&self) -> Option<&Table> {
        match self {
            Self::Table(t) => Some(t),
            Self::Paragraph(_) => None,
        }
    }
}

/// Build the block-level children (paragraphs and tables) of an element,
/// skipping any child whose local name is in `skip` and rejecting any other
/// unrecognized child.
fn build_blocks(
    el: &XmlElement,
    expected_ns: &str,
    skip: &[&str],
) -> Result<Vec<Block>, OOXMLPartError> {
    let mut blocks = Vec::new();
    let mut cursor = el.first_element_child();
    while let Some(child) = cursor {
        let local = child.local_name();
        if child.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "within <w:block>: <{}> is in {:?} but the document namespace is {expected_ns}",
                local.as_ref(),
                child.namespace_name().as_deref()
            )));
        }
        let name = local.as_ref();
        if skip.contains(&name) {
            cursor = child.next_element_sibling();
            continue;
        }
        match name {
            "p" => {
                let next = child.next_element_sibling();
                blocks.push(Block::Paragraph(Paragraph::build(&child, expected_ns)?));
                cursor = next;
            }
            "tbl" => {
                let next = child.next_element_sibling();
                blocks.push(Block::Table(Table::build(&child, expected_ns)?));
                cursor = next;
            }
            other => {
                return Err(unsupported(format!(
                    "block-level element <{other}> is not supported (yet)"
                )));
            }
        }
    }
    Ok(blocks)
}

/// The body of a document (`w:body` element).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Body {
    blocks: Vec<Block>,
}

impl Body {
    /// Create an empty body.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a body with a single text paragraph.
    pub fn text(s: impl Into<String>) -> Self {
        Self {
            blocks: vec![Block::Paragraph(Paragraph::text(s))],
        }
    }

    /// The block-level content of the body (paragraphs and tables).
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The block-level content, as a mutable slice.
    pub fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    /// Append a block (paragraph or table) to the body.
    pub fn push_block(&mut self, b: Block) {
        self.blocks.push(b);
    }

    /// Append a paragraph to the body.
    pub fn push_paragraph(&mut self, p: Paragraph) {
        self.blocks.push(Block::Paragraph(p));
    }

    /// Append a table to the body.
    pub fn push_table(&mut self, t: Table) {
        self.blocks.push(Block::Table(t));
    }

    /// The paragraphs in the body, in order (tables are skipped).
    pub fn paragraphs(&self) -> Vec<&Paragraph> {
        self.blocks
            .iter()
            .filter_map(|b| b.as_paragraph())
            .collect()
    }

    /// The tables in the body, in order (paragraphs are skipped).
    pub fn tables(&self) -> Vec<&Table> {
        self.blocks.iter().filter_map(|b| b.as_table()).collect()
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
        // `sectPr` is a valid (and common) child of `w:body`; it is not
        // modelled, so it is accepted and skipped.
        let blocks = build_blocks(el, expected_ns, &["sectPr"])?;
        Ok(Self { blocks })
    }

    fn append(
        body: &Body,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
        prefix: &str,
    ) {
        for b in &body.blocks {
            let mut child = create_block_element(b, doc, ns);
            append_block(b, &mut child, doc, ns, prefix);
            el.append_child(child).expect("append block");
        }
    }
}

/// Create the empty element (in the document namespace) for a block.
fn create_block_element(b: &Block, doc: &anyxml::tree::Document, ns: &str) -> XmlElement {
    let qname = match b {
        Block::Paragraph(_) => "w:p",
        Block::Table(_) => "w:tbl",
    };
    doc.create_element(qname, Some(ns.into()))
        .expect("create block element")
}

/// Serialize the children of a block into its (already created) element.
fn append_block(
    b: &Block,
    el: &mut XmlElement,
    doc: &anyxml::tree::Document,
    ns: &str,
    prefix: &str,
) {
    match b {
        Block::Paragraph(p) => Paragraph::append(p, el, doc, ns, prefix),
        Block::Table(t) => Table::append_rows(t, el, doc, ns, prefix),
    }
}

impl Table {
    /// Serialize the rows of a table.
    ///
    /// `w:tblPr` and `w:tblGrid` are always present; in the current minimal
    /// model they carry no content and are emitted as empty elements.
    fn append_rows(
        t: &Table,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
        prefix: &str,
    ) {
        let tbl_pr = doc
            .create_element("w:tblPr", Some(ns.into()))
            .expect("w:tblPr");
        el.append_child(tbl_pr).expect("append w:tblPr");
        let tbl_grid = doc
            .create_element("w:tblGrid", Some(ns.into()))
            .expect("w:tblGrid");
        el.append_child(tbl_grid).expect("append w:tblGrid");
        for row in &t.rows {
            let mut row_el = doc.create_element("w:tr", Some(ns.into())).expect("w:tr");
            TableRow::append_cells(row, &mut row_el, doc, ns, prefix);
            el.append_child(row_el).expect("append w:tr");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "tbl" {
            return Err(unsupported(format!(
                "expected w:tbl but got <{}>",
                el.local_name()
            )));
        }
        let mut rows = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:tbl>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                // Required by the schema but not modelled: skip.
                "tblPr" | "tblGrid" => {
                    cursor = child.next_element_sibling();
                }
                "tr" => {
                    let next = child.next_element_sibling();
                    rows.push(TableRow::build(&child, expected_ns)?);
                    cursor = next;
                }
                other => {
                    return Err(unsupported(format!(
                        "table child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self { rows })
    }
}

impl TableRow {
    fn append_cells(
        r: &TableRow,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
        prefix: &str,
    ) {
        for cell in &r.cells {
            let mut cell_el = doc.create_element("w:tc", Some(ns.into())).expect("w:tc");
            TableCell::append_blocks(cell, &mut cell_el, doc, ns, prefix);
            el.append_child(cell_el).expect("append w:tc");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "tr" {
            return Err(unsupported(format!(
                "expected w:tr but got <{}>",
                el.local_name()
            )));
        }
        let mut cells = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:tr>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                // Not modelled: skip.
                "trPr" | "tblPrEx" => {
                    cursor = child.next_element_sibling();
                }
                "tc" => {
                    let next = child.next_element_sibling();
                    cells.push(TableCell::build(&child, expected_ns)?);
                    cursor = next;
                }
                other => {
                    return Err(unsupported(format!(
                        "row child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self { cells })
    }
}

impl TableCell {
    fn append_blocks(
        c: &TableCell,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
        prefix: &str,
    ) {
        for b in &c.blocks {
            let mut child = create_block_element(b, doc, ns);
            append_block(b, &mut child, doc, ns, prefix);
            el.append_child(child).expect("append cell block");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "tc" {
            return Err(unsupported(format!(
                "expected w:tc but got <{}>",
                el.local_name()
            )));
        }
        // `w_CT_Tc` requires at least one block-level element; a valid cell
        // always has at least one, so an empty result is only produced for a
        // `tcPr`-only cell, which the schema forbids and we therefore reject.
        let blocks = build_blocks(el, expected_ns, &["tcPr"])?;
        if blocks.is_empty() {
            return Err(unsupported(
                "w:tc must contain at least one paragraph or table",
            ));
        }
        Ok(Self { blocks })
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

    fn append(
        p: &Paragraph,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
        _prefix: &str,
    ) {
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
                    return Err(unsupported(format!(
                        "run content <{other}> is not supported (yet)"
                    )));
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
                        t_el.set_attribute("xml:space", Some(XML_NS), Some(space.as_str()))
                            .expect("xml:space");
                    }
                    t_el.append_child(doc.create_text(t.content()).expect("text"))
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
        let mut strike = None;
        let mut small_caps = None;
        let mut color = None;
        let mut underline = None;
        let mut vert_align = None;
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
                "strike" => {
                    strike = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "smallCaps" => {
                    small_caps = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "color" => {
                    color = Some(w_val_hexcolor(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "u" => {
                    // `w_CT_Underline = attribute w:val { w_ST_Underline } ?...`
                    // A bare <w:u/> renders as a single underline.
                    underline = Some(w_val_underline(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "vertAlign" => {
                    vert_align = Some(w_val_vert_align(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "run property <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            bold,
            italic,
            strike,
            small_caps,
            color,
            underline,
            vert_align,
        })
    }

    /// Elements in `w_CT_RPr` are defined as `&`-separated (set) members, but
    /// WordprocessingML files commonly carry them in source-declaration
    /// order. Emitting in a fixed canonical order keeps output deterministic.
    fn append(p: &RunProperties, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(b) = &p.bold {
            append_onoff_el(doc, "w:b", b, el, ns);
        }
        if let Some(i) = &p.italic {
            append_onoff_el(doc, "w:i", i, el, ns);
        }
        if let Some(s) = &p.strike {
            append_onoff_el(doc, "w:strike", s, el, ns);
        }
        if let Some(sc) = &p.small_caps {
            append_onoff_el(doc, "w:smallCaps", sc, el, ns);
        }
        if let Some(c) = &p.color {
            let mut c_el = doc
                .create_element("w:color", Some(ns.into()))
                .expect("w:color");
            c_el.set_attribute("w:val", Some(ns), Some(c.format()))
                .expect("w:color val");
            el.append_child(c_el).expect("append w:color");
        }
        if let Some(u) = &p.underline {
            let mut u_el = doc.create_element("w:u", Some(ns.into())).expect("w:u");
            u_el.set_attribute("w:val", Some(ns), Some(u.format()))
                .expect("w:u val");
            el.append_child(u_el).expect("append w:u");
        }
        if let Some(va) = &p.vert_align {
            let mut va_el = doc
                .create_element("w:vertAlign", Some(ns.into()))
                .expect("w:vertAlign");
            va_el
                .set_attribute("w:val", Some(ns), Some(va.format()))
                .expect("w:vertAlign val");
            el.append_child(va_el).expect("append w:vertAlign");
        }
    }
}

fn append_onoff_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: &ST_OnOff,
    el: &mut XmlElement,
    ns: &str,
) {
    let mut c_el = doc
        .create_element(qname, Some(ns.into()))
        .expect("onoff element");
    c_el.set_attribute("w:val", Some(ns), Some(v.format()))
        .expect("w:val");
    el.append_child(c_el).expect("append onoff element");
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

/// Read the required `w:val` of a `w_CT_Color` (an `ST_HexColor`).
fn w_val_hexcolor(el: &XmlElement, expected_ns: &str) -> Result<ST_HexColor, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_HexColor::parse(&attr.value());
        }
    }
    Err(unsupported(
        "w:color requires a w:val of type w_ST_HexColor",
    ))
}

/// Read the optional `w:val` of a `w_CT_Underline`; a missing `w:val`
/// defaults to `single`.
fn w_val_underline(el: &XmlElement, expected_ns: &str) -> Result<ST_Underline, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_Underline::parse(&attr.value());
        }
    }
    Ok(ST_Underline::Single)
}

/// Read the required `w:val` of a `w_CT_VerticalAlignRun` (an
/// `ST_VerticalAlignRun`).
fn w_val_vert_align(
    el: &XmlElement,
    expected_ns: &str,
) -> Result<ST_VerticalAlignRun, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_VerticalAlignRun::parse(&attr.value());
        }
    }
    Err(unsupported(
        "w:vertAlign requires a w:val of w_ST_VerticalAlignRun",
    ))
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
        r.content_mut()
            .push(RunContent::Text(Text::preserve("  spaced")));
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
        assert!(
            trans_xml.contains("schemas.openxmlformats.org"),
            "{trans_xml}"
        );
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
        assert!(
            t.xml_space().is_none(),
            "no xml:space should round-trip to None"
        );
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
        assert!(doc2.body().blocks().is_empty());
    }

    #[test]
    fn table_round_trip_strict() {
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(Paragraph::text("Intro."));
        let table = Table::grid(vec![
            vec!["h1".to_string(), "h2".to_string()],
            vec!["a".to_string(), "b".to_string()],
            vec!["c".to_string(), "d".to_string()],
        ]);
        doc.body_mut().push_table(table);
        let xml = doc.to_xml();
        assert!(xml.contains("<w:tbl>"), "table element missing: {xml}");
        assert!(xml.contains("<w:tblPr "), "tblPr missing: {xml}");
        assert!(xml.contains("<w:tblGrid"), "tblGrid missing: {xml}");
        assert!(xml.contains("<w:tr"), "table rows missing: {xml}");
        assert!(xml.contains("<w:tc"), "table cells missing: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("table round-trip")
        });
        let body = doc2.body();
        // Intro paragraph + one table.
        assert_eq!(body.blocks().len(), 2, "{:?}", body.blocks());
        assert!(body.blocks()[0].as_paragraph().is_some());
        let tbl = body.blocks()[1]
            .as_table()
            .expect("second block is a table");
        assert_eq!(tbl.rows().len(), 3);
        let row0 = &tbl.rows()[0];
        assert_eq!(row0.cells().len(), 2);
        let cell00 = &row0.cells()[0];
        // Each cell is a single paragraph of one run of text.
        let p = cell00.blocks()[0]
            .as_paragraph()
            .expect("cell block is a paragraph");
        assert_eq!(p.runs().len(), 1);
        match &p.runs()[0].content()[0] {
            RunContent::Text(t) => assert_eq!(t.content(), "h1"),
            other => panic!("expected Text in cell, got {other:?}"),
        }
    }

    #[test]
    fn table_round_trip_transitional() {
        let table = Table::grid(vec![
            vec!["x".to_string(), "y".to_string()],
            vec!["1".to_string(), "2".to_string()],
        ]);
        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "transitional xml should use 2006 URIs, got: {xml}"
        );
        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("transitional table round-trip")
        });
        let tbls = doc2.body().tables();
        assert_eq!(tbls.len(), 1, "{:?}", doc2.body().blocks());
        assert_eq!(tbls[0].rows().len(), 2);
    }

    #[test]
    fn extended_run_properties_round_trip_strict() {
        let mut props = RunProperties::new();
        props.set_bold(Some(true));
        props.set_italic(Some(false));
        props.set_strike(Some(true));
        props.set_small_caps(Some(true));
        props.set_color(Some(crate::ooxml::ST_HexColor::parse("FF0000").unwrap()));
        props.set_underline(Some(crate::ooxml::ST_Underline::Double));
        props.set_vert_align(Some(
            crate::ooxml::ST_VerticalAlignRun::parse("superscript").unwrap(),
        ));

        let mut p = Paragraph::new();
        let mut r = Run::new();
        r.set_properties(Some(props));
        r.content_mut().push(RunContent::Text(Text::new("styled")));
        p.push_run(r);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        // Sanity-check the XML actually carries the new elements.
        assert!(xml.contains("<w:strike "), "{xml}");
        assert!(xml.contains("w:val=\"1\""), "strike val=1: {xml}");
        assert!(xml.contains("<w:i "), "{xml}");
        assert!(xml.contains("w:val=\"0\""), "italic val=0: {xml}");
        assert!(xml.contains("<w:smallCaps "), "{xml}");
        assert!(xml.contains("<w:color "), "{xml}");
        assert!(xml.contains("FF0000"), "color value: {xml}");
        assert!(xml.contains("<w:u "), "{xml}");
        assert!(xml.contains("w:val=\"double\""), "underline: {xml}");
        assert!(xml.contains("<w:vertAlign "), "{xml}");
        assert!(xml.contains("w:val=\"superscript\""), "vertAlign: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("extended run properties round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0].runs()[0]
            .properties()
            .expect("props");
        assert_eq!(parsed.bold(), Some(true));
        assert_eq!(parsed.italic(), Some(false));
        assert_eq!(parsed.strike(), Some(true));
        assert_eq!(parsed.small_caps(), Some(true));
        assert_eq!(
            parsed.color().map(|c| c.format().to_string()),
            Some("FF0000".to_string())
        );
        assert_eq!(parsed.underline(), Some(crate::ooxml::ST_Underline::Double));
        assert_eq!(
            parsed.vert_align().map(|v| v.format().to_string()),
            Some("superscript".to_string())
        );
    }

    #[test]
    fn extended_run_properties_round_trip_transitional() {
        let mut props = RunProperties::new();
        props.set_color(Some(crate::ooxml::ST_HexColor::Auto));
        props.set_underline(Some(crate::ooxml::ST_Underline::WavyHeavy));
        props.set_vert_align(Some(
            crate::ooxml::ST_VerticalAlignRun::parse("subscript").expect("subscript"),
        ));

        let mut p = Paragraph::new();
        let mut r = Run::new();
        r.set_properties(Some(props));
        r.content_mut().push(RunContent::Text(Text::new("x")));
        p.push_run(r);

        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();
        assert!(xml.contains("w:val=\"auto\""), "auto colour: {xml}");
        assert!(xml.contains("w:val=\"wavyHeavy\""), "wavyHeavy: {xml}");
        assert!(xml.contains("w:val=\"subscript\""), "subscript: {xml}");
        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("transitional run props round-trip")
        });
        let parsed = doc2.body().paragraphs()[0].runs()[0]
            .properties()
            .expect("props");
        assert!(matches!(
            parsed.color(),
            Some(crate::ooxml::ST_HexColor::Auto)
        ));
        assert_eq!(
            parsed.underline(),
            Some(crate::ooxml::ST_Underline::WavyHeavy)
        );
        assert_eq!(
            parsed.vert_align().map(|v| v.format().to_string()),
            Some("subscript".to_string())
        );
    }

    #[test]
    fn table_nested_in_cell_round_trip_strict() {
        // A table nested inside a table cell (w:tc may contain a w:tbl).
        let mut outer = Table::new();
        let mut row = TableRow::new();
        let mut cell = TableCell::new();
        cell.push_paragraph(Paragraph::text("outer"));
        let inner = Table::grid(vec![vec!["i1".to_string()]]);
        cell.push_block(Block::Table(inner));
        row.push_cell(cell);
        outer.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(outer));
        let xml = doc.to_xml();

        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml, ConformanceClass::Strict).expect("nested table round-trip")
        });
        let outer_tbl = doc2.body().blocks()[0]
            .as_table()
            .expect("outer block is a table");
        let cell = &outer_tbl.rows()[0].cells()[0];
        assert_eq!(cell.blocks().len(), 2);
        assert!(cell.blocks()[1].as_table().is_some());
        let inner_tbl = cell.blocks()[1].as_table().expect("nested table");
        assert_eq!(inner_tbl.rows().len(), 1);
        let inner_cell = &inner_tbl.rows()[0].cells()[0];
        match &inner_cell.blocks()[0]
            .as_paragraph()
            .expect("inner cell paragraph")
            .runs()[0]
            .content()[0]
        {
            RunContent::Text(t) => assert_eq!(t.content(), "i1"),
            other => panic!("expected Text, got {other:?}"),
        }
    }
}
