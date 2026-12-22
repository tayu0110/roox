//! DrawingML (ECMA-376 Part 1) content used inside WordprocessingML
//! (`w:drawing`).
//!
//! This module models the DrawingML picture and shape content that can appear
//! as the child of a `w:drawing`: namely the `wp:inline` and `wp:anchor`
//! elements ([`Inline`], [`Anchor`]) and, underneath them, the
//! `a:graphic`/`a:graphicData` payload ([`GraphicDataContent`]).
//!
//! The `a:graphicData` payload may be any of the DrawingML graphical objects
//! (`wp:wsp` shape, `dpct:pic` picture, `wp:wgp` group, `wp:graphicFrame`,
//! `wp:wpc` canvas, ...). This crate models the common ones as first-class
//! data types, and preserves any content it does not model (effect lists,
//! gradients, custom geometry, 3D scenes, text bodies, extension lists, ...)
//! verbatim as a lossless [`Fragment`], so a `w:drawing` always round-trips
//! with nothing lost.
//!
//! # Namespaces
//!
//! DrawingML lives in its own namespace family, independent of the
//! WordprocessingML namespaces, but locked to the package conformance class: a
//! strict document uses the `purl.oclc.org` (OCFL) namespaces, a transitional
//! document the `schemas.openxmlformats.org` 2006 namespaces. This module
//! therefore always resolves its namespaces from the same conformance class as
//! the enclosing WordprocessingML part; strict and transitional DrawingML can
//! not be mixed inside one part.
//!
//! # Lossless fragments
//!
//! A [`Fragment`] is a self-contained XML string (with every namespace it
//! references re-declared on its root). It can be re-attached to a foreign
//! document and serialized with all namespacing and attributes (including
//! relationship identifiers such as `r:embed`) fully preserved.
//!
//! # Reference
//! - ISO/IEC 29500-1:2021, Part 1, Clause 20 (DrawingML)
//! - ISO/IEC 29500-1:2021, Part 1, Clause 22 (WordprocessingML `w:drawing`)

use anyxml::sax::XMLReader;
use anyxml::tree::{Document, Element as XmlElement, TreeBuildHandler};

use crate::ooxml::error::OOXMLPartError;
use crate::ooxml::shared_types::ST_RelationshipId;
use crate::ooxml::{
    A_NS, A_NS_TRANSITIONAL, ConformanceClass, P_NS, P_NS_TRANSITIONAL, R_NS, R_NS_TRANSITIONAL,
    SML_NS, SML_NS_TRANSITIONAL, W_NS, W_NS_TRANSITIONAL,
};

/// The WordprocessingML Drawing (`wp`) namespace, strict.
const WP_NS: &str = "http://purl.oclc.org/ooxml/drawingml/wordprocessingDrawing";
/// The WordprocessingML Drawing (`wp`) namespace, transitional.
const WP_NS_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
/// The DrawingML picture (`dpct`) namespace, strict.
const DPCT_NS: &str = "http://purl.oclc.org/ooxml/drawingml/picture";
/// The DrawingML picture (`dpct`) namespace, transitional.
const DPCT_NS_TRANSITIONAL: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";
/// The `xmlns` namespace.
const XMLNS_NS: &str = "http://www.w3.org/2000/xmlns";
/// The `xml` namespace.
const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

/// The well-known namespace URIs for a given conformance class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ns {
    /// DrawingML main (`a`) namespace.
    pub a: &'static str,
    /// Wordprocessing Drawing (`wp`) namespace.
    pub wp: &'static str,
    /// DrawingML picture (`dpct`) namespace.
    pub dpct: &'static str,
    /// office-document relationships (`r`) namespace.
    pub r: &'static str,
}

impl Ns {
    /// The [`Ns`] bundle for a given conformance class.
    pub(crate) fn for_a(conformance: ConformanceClass) -> Self {
        ns_for(if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        })
    }
}

/// Build the [`Ns`] bundle from the WordprocessingML namespace of the
/// enclosing part (strict vs transitional).
pub fn ns_for(w_ns: &str) -> Ns {
    if w_ns == W_NS {
        Ns {
            a: A_NS,
            wp: WP_NS,
            dpct: DPCT_NS,
            r: R_NS,
        }
    } else {
        Ns {
            a: A_NS_TRANSITIONAL,
            wp: WP_NS_TRANSITIONAL,
            dpct: DPCT_NS_TRANSITIONAL,
            r: R_NS_TRANSITIONAL,
        }
    }
}

fn err(what: impl Into<String>) -> OOXMLPartError {
    OOXMLPartError::UnsupportedContent(what.into())
}
fn parse_err<T>(raw: &str) -> Result<T, OOXMLPartError> {
    Err(err(format!("invalid value: {raw:?}")))
}
// ---------------------------------------------------------------------------
// Element / attribute helpers
// ---------------------------------------------------------------------------

/// The DrawingML schemas name most attributes *unqualified* (`attribute cx`),
/// so they never carry a namespace in serialized output. Only the relationship
/// references (`r:id`, `r:embed`, `r:link`, ...) are namespace-qualified. The
/// `ns` argument is kept for call-site symmetry with the element helpers.
fn attr(el: &XmlElement, _ns: &str, local: &str) -> Option<String> {
    el.attributes()
        .find(|a| a.local_name().as_ref() == local && a.namespace_name().is_none())
        .map(|a| a.value().to_string())
}

fn attr_r(el: &XmlElement, ns: &str, local: &str) -> Option<String> {
    el.attributes()
        .find(|a| a.local_name().as_ref() == local && a.namespace_name().as_deref() == Some(ns))
        .map(|a| a.value().to_string())
}

fn attr_i64(el: &XmlElement, ns: &str, local: &str) -> Option<i64> {
    attr(el, ns, local).and_then(|v| v.parse().ok())
}

fn attr_bool(el: &XmlElement, ns: &str, local: &str) -> Option<bool> {
    attr(el, ns, local).map(|v| v == "true" || v == "1")
}

fn attr_req(el: &XmlElement, ns: &str, local: &str, what: &str) -> Result<String, OOXMLPartError> {
    attr(el, ns, local).ok_or_else(|| err(format!("{what}: missing attribute <{local}>")))
}

fn child(el: &XmlElement, ns: &str, local: &str) -> Option<XmlElement> {
    let mut c = el.first_element_child();
    while let Some(e) = c {
        if e.local_name().as_ref() == local && e.namespace_name().as_deref() == Some(ns) {
            return Some(e);
        }
        c = e.next_element_sibling();
    }
    None
}

fn a_el(doc: &Document, local: &str, ns: &Ns) -> XmlElement {
    doc.create_element(format!("a:{local}").as_str(), Some(ns.a.into()))
        .expect("a element")
}
fn wp_el(doc: &Document, local: &str, ns: &Ns) -> XmlElement {
    doc.create_element(format!("wp:{local}").as_str(), Some(ns.wp.into()))
        .expect("wp element")
}
#[allow(unused)]
fn dpct_el(doc: &Document, local: &str, ns: &Ns) -> XmlElement {
    doc.create_element(format!("dpct:{local}").as_str(), Some(ns.dpct.into()))
        .expect("dpct element")
}

fn set_a(e: &mut XmlElement, local: &str, _ns: &str, value: &str) {
    e.set_attribute(local, None, Some(value))
        .expect("a attribute");
}
fn set_wp(e: &mut XmlElement, local: &str, _ns: &str, value: &str) {
    e.set_attribute(local, None, Some(value))
        .expect("wp attribute");
}
#[allow(unused)]
fn set_dpct(e: &mut XmlElement, local: &str, _ns: &str, value: &str) {
    e.set_attribute(local, None, Some(value))
        .expect("dpct attr");
}
fn set_r(e: &mut XmlElement, local: &str, ns: &str, value: &str) {
    e.set_attribute(format!("r:{local}").as_str(), Some(ns), Some(value))
        .expect("r attribute");
}

/// The canonical prefix this crate uses for a well-known namespace URI.
fn canonical_prefix(uri: &str) -> Option<&'static str> {
    match uri {
        A_NS | A_NS_TRANSITIONAL => Some("a"),
        WP_NS | WP_NS_TRANSITIONAL => Some("wp"),
        DPCT_NS | DPCT_NS_TRANSITIONAL => Some("dpct"),
        R_NS | R_NS_TRANSITIONAL => Some("r"),
        W_NS | W_NS_TRANSITIONAL => Some("w"),
        P_NS | P_NS_TRANSITIONAL => Some("p"),
        SML_NS | SML_NS_TRANSITIONAL => Some("sml"),
        _ => None,
    }
}

/// Collect the namespace URIs referenced by an element, its attributes, and
/// all its descendants.
fn referenced_ns(el: &XmlElement) -> Vec<String> {
    let mut set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut stack = vec![el.clone()];
    while let Some(e) = stack.pop() {
        if let Some(uri) = e.namespace_name().as_deref() {
            set.insert(uri.to_string());
        }
        for a in e.attributes() {
            if let Some(uri) = a.namespace_name().as_deref()
                && uri != XMLNS_NS
                && uri != XML_NS
            {
                set.insert(uri.to_string());
            }
        }
        let mut c = e.first_element_child();
        while let Some(ch) = c {
            stack.push(ch.clone());
            c = ch.next_element_sibling();
        }
    }
    set.into_iter().collect()
}

/// A lossless DrawingML subtree, preserved verbatim (a self-contained XML
/// string with the namespaces it references re-declared on its root), so it
/// can be re-attached to a foreign document and serialized without losing any
/// namespacing or attributes (including relationship identifiers).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment(String);

/// Parse a single-rooted XML string and canonicalize it: re-declare the
/// canonical prefixes on the root and emit the tree through `to_string()`, so
/// the stored text matches the form produced when a fragment is read back from
/// the document (both sides of a round-trip therefore compare equal).
fn canonicalize(root: &mut XmlElement) -> String {
    for uri in referenced_ns(root) {
        if let Some(prefix) = canonical_prefix(&uri) {
            root.declare_namespace(Some(prefix), &uri)
                .expect("canonical namespace on fragment root");
        }
    }
    root.to_string()
}

impl Fragment {
    /// Build a fragment from an XML string.
    ///
    /// The string is parsed and re-serialized into canonical form (namespace
    /// declarations re-declared on the root, whitespace normalized), so a
    /// fragment built from a literal compares equal to one read back from a
    /// serialized document.
    pub fn new(xml: impl Into<String>) -> Self {
        let xml = xml.into();
        let mut reader = XMLReader::builder()
            .set_handler(TreeBuildHandler::default())
            .build();
        reader.parse_str(&xml, None).expect("well-formed fragment");
        let mut root = reader
            .handler
            .document
            .document_element()
            .expect("fragment root");
        Self(canonicalize(&mut root))
    }

    /// The canonical XML text of this fragment.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn from_element(elem: &XmlElement) -> Self {
        let mut copy = elem.deep_copy_subtree().expect("opaque subtree copy");
        Self(canonicalize(&mut copy))
    }

    pub(crate) fn append_into(&self, parent: &mut XmlElement) {
        let mut reader = XMLReader::builder()
            .set_handler(TreeBuildHandler::default())
            .build();
        reader
            .parse_str(&self.0, None)
            .expect("opaque fragment well-formed");
        let root = reader
            .handler
            .document
            .document_element()
            .expect("opaque fragment root");
        parent.append_child(root).expect("attach opaque fragment");
    }
}

impl std::fmt::Display for Fragment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

// ===========================================================================
// Value types (coordinates, sizes, transforms)
// ===========================================================================

/// A single DrawingML coordinate: an EMU integer or an open universal measure
/// (e.g. `96pt`, `1in`), preserved verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Coord {
    /// An EMU integer.
    E(i64),
    /// An open universal-measure literal.
    Measure(String),
}

impl Coord {
    fn parse(raw: &str) -> Result<Self, OOXMLPartError> {
        let t = raw.trim();
        if t.is_empty() {
            return parse_err(t);
        }
        if let Ok(v) = t.parse::<i64>() {
            return Ok(Self::E(v));
        }
        Ok(Self::Measure(t.to_string()))
    }
}

impl std::fmt::Display for Coord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::E(v) => write!(f, "{v}"),
            Self::Measure(s) => f.write_str(s),
        }
    }
}

/// A single positive coordinate: a non-negative EMU integer or an open
/// universal measure, preserved verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PosCoord {
    /// A non-negative EMU integer.
    E(u64),
    /// An open universal-measure literal.
    Measure(String),
}

impl PosCoord {
    fn parse(raw: &str) -> Result<Self, OOXMLPartError> {
        let t = raw.trim();
        if t.is_empty() {
            return parse_err(t);
        }
        if t.chars().all(|c| c.is_ascii_digit()) {
            return t
                .parse::<u64>()
                .map(Self::E)
                .map_err(|_| err(format!("invalid <posCoord>: {t:?}")));
        }
        Ok(Self::Measure(t.to_string()))
    }
}

impl std::fmt::Display for PosCoord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::E(v) => write!(f, "{v}"),
            Self::Measure(s) => f.write_str(s),
        }
    }
}

/// A 2D point (`a_CT_Point2D`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point2D {
    x: Coord,
    y: Coord,
}

impl Point2D {
    /// Construct a point from two EMU coordinates.
    pub fn new(x: i64, y: i64) -> Self {
        Self {
            x: Coord::E(x),
            y: Coord::E(y),
        }
    }
    #[allow(unused)]
    pub(crate) fn x(&self) -> &Coord {
        &self.x
    }
    #[allow(unused)]
    pub(crate) fn y(&self) -> &Coord {
        &self.y
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            x: Coord::parse(&attr_req(el, ns.a, "x", "<point>")?)?,
            y: Coord::parse(&attr_req(el, ns.a, "y", "<point>")?)?,
        })
    }

    fn append(&self, e: &mut XmlElement, ns: &Ns) {
        set_a(e, "x", ns.a, &self.x.to_string());
        set_a(e, "y", ns.a, &self.y.to_string());
    }
}

/// A positive 2D size (`a_CT_PositiveSize2D`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PosSize2D {
    cx: PosCoord,
    cy: PosCoord,
}

impl PosSize2D {
    /// Construct a size from two EMU extents.
    pub fn new(cx: u64, cy: u64) -> Self {
        Self {
            cx: PosCoord::E(cx),
            cy: PosCoord::E(cy),
        }
    }
    /// The width coordinate.
    pub fn cx(&self) -> &PosCoord {
        &self.cx
    }
    /// The height coordinate.
    pub fn cy(&self) -> &PosCoord {
        &self.cy
    }

    pub(crate) fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            cx: PosCoord::parse(&attr_req(el, ns.a, "cx", "<size>")?)?,
            cy: PosCoord::parse(&attr_req(el, ns.a, "cy", "<size>")?)?,
        })
    }

    pub(crate) fn append(&self, e: &mut XmlElement, ns: &Ns) {
        set_a(e, "cx", ns.a, &self.cx.to_string());
        set_a(e, "cy", ns.a, &self.cy.to_string());
    }
}

/// A 2D transform (`a_CT_Transform2D`): rotation, flips, and an
/// offset/extent box.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Transform2D {
    rot: Option<i64>,
    flip_h: Option<bool>,
    flip_v: Option<bool>,
    off: Option<Point2D>,
    ext: Option<PosSize2D>,
}

impl Transform2D {
    /// Create an empty transform (identity, no offset/extent).
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_x(&mut self, x: i64) {
        let off = self.off.get_or_insert(Point2D::new(0, 0));
        off.x = Coord::E(x);
    }
    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            rot: attr_i64(el, ns.a, "rot"),
            flip_h: attr_bool(el, ns.a, "flipH"),
            flip_v: attr_bool(el, ns.a, "flipV"),
            off: child(el, ns.a, "off")
                .map(|e: XmlElement| Point2D::build(&e, ns))
                .transpose()?,
            ext: child(el, ns.a, "ext")
                .map(|e: XmlElement| PosSize2D::build(&e, ns))
                .transpose()?,
        })
    }
    #[allow(unused)]
    fn append(&self, e: &mut XmlElement, doc: &Document, ns: &Ns) {
        if let Some(v) = self.rot {
            set_a(e, "rot", ns.a, &v.to_string());
        }
        if let Some(v) = self.flip_h {
            set_a(e, "flipH", ns.a, if v { "1" } else { "0" });
        }
        if let Some(v) = self.flip_v {
            set_a(e, "flipV", ns.a, if v { "1" } else { "0" });
        }
        if let Some(off) = &self.off {
            let mut off_el = a_el(doc, "off", ns);
            off.append(&mut off_el, ns);
            e.append_child(off_el).expect("a:off");
        }
        if let Some(ext) = &self.ext {
            let mut ext_el = a_el(doc, "ext", ns);
            ext.append(&mut ext_el, ns);
            e.append_child(ext_el).expect("a:ext");
        }
    }
}

/// A `n`/`d` rational (`a_CT_Ratio`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ratio {
    n: i64,
    d: i64,
}

impl Ratio {
    /// Construct a ratio `n/d`.
    pub fn new(n: i64, d: i64) -> Self {
        Self { n, d }
    }
    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            n: attr_req(el, ns.a, "n", "<ratio>")?
                .parse()
                .map_err(|_| err("<ratio> n"))?,
            d: attr_req(el, ns.a, "d", "<ratio>")?
                .parse()
                .map_err(|_| err("<ratio> d"))?,
        })
    }
    #[allow(unused)]
    fn append(&self, e: &mut XmlElement, ns: &Ns) {
        set_a(e, "n", ns.a, &self.n.to_string());
        set_a(e, "d", ns.a, &self.d.to_string());
    }
}

/// A relative rectangle (`a_CT_RelativeRect`): four optional per-mille
/// percentages, used e.g. as the source rectangle of a blip fill.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelativeRect {
    l: Option<String>,
    t: Option<String>,
    r: Option<String>,
    b: Option<String>,
}

impl RelativeRect {
    /// Construct a rectangle from four per-mille values.
    pub fn new(l: &str, t: &str, r: &str, b: &str) -> Self {
        Self {
            l: Some(l.into()),
            t: Some(t.into()),
            r: Some(r.into()),
            b: Some(b.into()),
        }
    }
    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            l: attr(el, ns.a, "l"),
            t: attr(el, ns.a, "t"),
            r: attr(el, ns.a, "r"),
            b: attr(el, ns.a, "b"),
        })
    }
    #[allow(unused)]
    fn append(&self, e: &mut XmlElement, ns: &Ns) {
        for (name, v) in [
            ("l", &self.l),
            ("t", &self.t),
            ("r", &self.r),
            ("b", &self.b),
        ] {
            if let Some(v) = v {
                set_a(e, name, ns.a, v);
            }
        }
    }
}

// ===========================================================================
// Colours and colour transforms
// ===========================================================================

/// A colour choice: one of the DrawingML primitive color element kinds
/// (`a_EG_ColorChoice`). The color is stored by element local name, its own
/// `a:` attributes, and an optional list of transform children (preserved
/// verbatim).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Color {
    /// The color element local name (`srgbClr`, `schemeClr`, `sysClr`,
    /// `prstClr`, `hslClr`, or `scrgbClr`).
    kind: String,
    /// The `a:`-namespace attributes of the color element.
    attrs: Vec<(String, String)>,
    /// The transform child elements of the color, as lossless fragments.
    transforms: Vec<Fragment>,
}

impl Color {
    /// Construct an `srgbClr` color with the given six-digit hex value and no
    /// transforms.
    pub fn srgb(value: impl Into<String>) -> Self {
        Self {
            kind: "srgbClr".into(),
            attrs: vec![("val".into(), value.into())],
            transforms: vec![],
        }
    }

    /// Construct a `schemeClr` color (e.g. `dk1`, `lt1`, `accent1`, ...).
    pub fn scheme(value: impl Into<String>) -> Self {
        Self {
            kind: "schemeClr".into(),
            attrs: vec![("val".into(), value.into())],
            transforms: vec![],
        }
    }

    /// The color element local name (e.g. `"srgbClr"`).
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// The color's attribute value for the given `a:` local name (if present).
    pub fn attribute(&self, local: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == local)
            .map(|(_, v)| v.as_str())
    }

    pub(crate) fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        match el.local_name().as_ref() {
            "srgbClr" | "schemeClr" | "sysClr" | "prstClr" | "hslClr" | "scrgbClr" => {}
            other => return Err(err(format!("unknown color element <{other}>"))),
        }
        let kind = el.local_name().to_string();
        let attrs = el
            .attributes()
            .filter(|a| a.namespace_name().as_deref().is_none_or(|n| n == ns.a))
            .map(|a| (a.local_name().to_string(), a.value().to_string()))
            .collect();
        let mut transforms = Vec::new();
        let mut c = el.first_element_child();
        while let Some(ch) = c {
            if ch.namespace_name().as_deref() == Some(ns.a) {
                transforms.push(Fragment::from_element(&ch));
            }
            c = ch.next_element_sibling();
        }
        Ok(Self {
            kind,
            attrs,
            transforms,
        })
    }

    pub(crate) fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let mut e = a_el(doc, &self.kind, ns);
        for (local, value) in &self.attrs {
            set_a(&mut e, local, ns.a, value);
        }
        for t in &self.transforms {
            t.append_into(&mut e);
        }
        parent.append_child(e).expect("color element");
    }
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.kind)
    }
}

// ===========================================================================
// Office-art extensions and hyperlinks
// ===========================================================================
/// An office-art extension list (`a_CT_OfficeArtExtensionList` / `a:extLst`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtLst {
    exts: Vec<Fragment>,
}

impl ExtLst {
    /// Create an empty extension list.
    pub fn new() -> Self {
        Self { exts: vec![] }
    }
    /// Push an additional `<a:ext>` fragment.
    pub fn push(&mut self, ext: impl Into<Fragment>) {
        self.exts.push(ext.into());
    }
    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            exts: el
                .first_element_child()
                .into_iter()
                .flat_map(|first| {
                    let mut out = vec![first];
                    let mut c = out[0].next_element_sibling();
                    while let Some(e) = c {
                        out.push(e.clone());
                        c = e.next_element_sibling();
                    }
                    out
                })
                .map(|e| Fragment::from_element(&e))
                .collect::<Vec<_>>(),
        })
    }
    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let mut e = a_el(doc, "extLst", ns);
        for ext in &self.exts {
            ext.append_into(&mut e);
        }
        parent.append_child(e).expect("a:extLst");
    }
}

impl Default for ExtLst {
    fn default() -> Self {
        Self::new()
    }
}

/// A hyperlink (`a_CT_Hyperlink`): a set of attributes and an optional
/// `snd` child (an embedded WAV audio file) and extension list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hyperlink {
    r_id: Option<ST_RelationshipId>,
    invalid_url: Option<String>,
    action: Option<String>,
    tgt_frame: Option<String>,
    tooltip: Option<String>,
    history: Option<bool>,
    highlight_click: Option<bool>,
    end_snd: Option<bool>,
    snd: Option<Fragment>,
    ext_lst: Option<ExtLst>,
}

impl Hyperlink {
    /// Construct an empty hyperlink.
    pub fn new() -> Self {
        Self::default()
    }
    /// Set the `r:id` (internal relationship) or `None` to remove.
    pub fn set_r_id(&mut self, rid: Option<impl Into<ST_RelationshipId>>) {
        self.r_id = rid.map(Into::into);
    }
    /// Set the `tooltip` attribute or `None` to remove.
    pub fn set_tooltip(&mut self, t: Option<impl Into<String>>) {
        self.tooltip = t.map(Into::into);
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        let r_id = attr_r(el, ns.r, "id").and_then(|s| ST_RelationshipId::parse(&s).ok());
        Ok(Self {
            r_id,
            invalid_url: attr(el, ns.a, "invalidUrl"),
            action: attr(el, ns.a, "action"),
            tgt_frame: attr(el, ns.a, "tgtFrame"),
            tooltip: attr(el, ns.a, "tooltip"),
            history: attr_bool(el, ns.a, "history"),
            highlight_click: attr_bool(el, ns.a, "highlightClick"),
            end_snd: attr_bool(el, ns.a, "endSnd"),
            snd: child(el, ns.a, "snd").map(|e| Fragment::from_element(&e)),
            ext_lst: child(el, ns.a, "extLst")
                .map(|e| ExtLst::build(&e, ns))
                .transpose()?,
        })
    }

    #[allow(unused)]
    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        self.append_with(parent, doc, ns, "hlinkClick");
    }

    fn append_with(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns, local: &str) {
        let mut e = a_el(doc, local, ns);
        if let Some(rid) = &self.r_id {
            set_r(&mut e, "id", ns.r, rid.format());
        }
        if let Some(v) = &self.invalid_url {
            set_a(&mut e, "invalidUrl", ns.a, v);
        }
        if let Some(v) = &self.action {
            set_a(&mut e, "action", ns.a, v);
        }
        if let Some(v) = &self.tgt_frame {
            set_a(&mut e, "tgtFrame", ns.a, v);
        }
        if let Some(v) = &self.tooltip {
            set_a(&mut e, "tooltip", ns.a, v);
        }
        if let Some(v) = self.history {
            set_a(&mut e, "history", ns.a, if v { "1" } else { "0" });
        }
        if let Some(v) = self.highlight_click {
            set_a(&mut e, "highlightClick", ns.a, if v { "1" } else { "0" });
        }
        if let Some(v) = self.end_snd {
            set_a(&mut e, "endSnd", ns.a, if v { "1" } else { "0" });
        }
        if let Some(snd) = &self.snd {
            snd.append_into(&mut e);
        }
        if let Some(ext) = &self.ext_lst {
            ext.append_into(&mut e, doc, ns);
        }
        parent.append_child(e).expect(local);
    }
}

/// A `hlinkClick` hyperlink (see [`Hyperlink`]).
pub type Hlink = Hyperlink;

// ===========================================================================
// Non-visual (metadata + locking) properties
// ===========================================================================

/// Non-visual drawing properties (`a_CT_NonVisualDrawingProps`): the
/// mandatory `id`, `name`, and optional metadata (`descr`, `hidden`, `title`)
/// and the `hlinkClick`/`hlinkHover` hyperlinks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonVisualDrawingProps {
    id: u32,
    name: String,
    descr: Option<String>,
    hidden: Option<bool>,
    title: Option<String>,
    hlink_click: Option<Hyperlink>,
    hlink_hover: Option<Hyperlink>,
    ext_lst: Option<ExtLst>,
}

impl NonVisualDrawingProps {
    /// Construct with the required `id` and `name`; `hidden` and `descr` unset.
    pub fn new(id: u32, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            descr: None,
            hidden: None,
            title: None,
            hlink_click: None,
            hlink_hover: None,
            ext_lst: None,
        }
    }
    /// Set the `descr` attribute or `None` to remove.
    pub fn set_descr(&mut self, d: Option<impl Into<String>>) {
        self.descr = d.map(Into::into);
    }
    /// Set the `hidden` attribute or `None` to remove.
    pub fn set_hidden(&mut self, h: Option<bool>) {
        self.hidden = h;
    }
    /// Set the title or `None` to remove.
    pub fn set_title(&mut self, t: Option<impl Into<String>>) {
        self.title = t.map(Into::into);
    }
    /// Set the click hyperlink or `None` to remove.
    pub fn set_hlink_click(&mut self, h: Option<Hyperlink>) {
        self.hlink_click = h;
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            id: attr_req(el, ns.a, "id", "<cNvPr>")?
                .parse()
                .map_err(|_| err("<cNvPr> id"))?,
            name: attr_req(el, ns.a, "name", "<cNvPr>")?,
            descr: attr(el, ns.a, "descr"),
            hidden: attr_bool(el, ns.a, "hidden"),
            title: attr(el, ns.a, "title"),
            hlink_click: child(el, ns.a, "hlinkClick")
                .map(|e| Hyperlink::build(&e, ns))
                .transpose()?,
            hlink_hover: child(el, ns.a, "hlinkHover")
                .map(|e| Hyperlink::build(&e, ns))
                .transpose()?,
            ext_lst: child(el, ns.a, "extLst")
                .map(|e| ExtLst::build(&e, ns))
                .transpose()?,
        })
    }

    /// Write the drawing props as a child `<a:cNvPr>` of `parent`.
    /// Used inside `a:nvSpPr` (shape path).
    pub fn append_into_cnvpr(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let mut e = a_el(doc, "cNvPr", ns);
        self.write_attrs(&mut e, ns);
        self.append_children(&mut e, doc, ns);
        parent.append_child(e).expect("a:cNvPr");
    }
    /// Write the drawing props directly onto `parent`, which must be a
    /// `<wp:docPr>` element in the `wp` namespace.
    /// Used inside `wp:inline` and `wp:anchor` (picture/anchor path), where
    /// the schema `a_CT_NonVisualDrawingProps` type appears as the content
    /// of `wp:docPr` directly.
    pub fn append_into_docpr(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        self.write_attrs(parent, ns);
        self.append_children(parent, doc, ns);
    }

    fn write_attrs(&self, e: &mut XmlElement, ns: &Ns) {
        set_a(e, "id", ns.a, &self.id.to_string());
        set_a(e, "name", ns.a, &self.name);
        if let Some(v) = &self.descr {
            set_a(e, "descr", ns.a, v);
        }
        if let Some(v) = self.hidden {
            set_a(e, "hidden", ns.a, if v { "1" } else { "0" });
        }
        if let Some(v) = &self.title {
            set_a(e, "title", ns.a, v);
        }
    }
    fn append_children(&self, e: &mut XmlElement, doc: &Document, ns: &Ns) {
        if let Some(h) = &self.hlink_click {
            h.append_with(e, doc, ns, "hlinkClick");
        }
        if let Some(h) = &self.hlink_hover {
            h.append_with(e, doc, ns, "hlinkHover");
        }
        if let Some(ext) = &self.ext_lst {
            ext.append_into(e, doc, ns);
        }
    }
}

/// Non-visual shape properties (`a_CT_NonVisualDrawingShapeProps`): the
/// `txBox` flag, a shape lock (`a:spLocks`), and an extension list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NonVisualShapeProps {
    tx_box: Option<bool>,
    sp_locks: Option<NonVisualShapeLocks>,
    ext_lst: Option<ExtLst>,
}

impl NonVisualShapeProps {
    /// Create an empty shape non-visual block.
    pub fn new() -> Self {
        Self::default()
    }

    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            tx_box: attr_bool(el, ns.a, "txBox"),
            sp_locks: child(el, ns.a, "spLocks")
                .map(|e| NonVisualShapeLocks::build(&e, ns))
                .transpose()?,
            ext_lst: child(el, ns.a, "extLst")
                .map(|e| ExtLst::build(&e, ns))
                .transpose()?,
        })
    }
    #[allow(unused)]
    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let mut e = a_el(doc, "cNvSpPr", ns);
        if let Some(v) = self.tx_box {
            set_a(&mut e, "txBox", ns.a, if v { "1" } else { "0" });
        }
        if let Some(l) = &self.sp_locks {
            l.append_into(&mut e, doc, ns);
        }
        if let Some(ext) = &self.ext_lst {
            ext.append_into(&mut e, doc, ns);
        }
        parent.append_child(e).expect("a:cNvSpPr");
    }
}

/// A shape lock (`a_CT_ShapeLocking`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NonVisualShapeLocks {
    no_grp: Option<bool>,
    no_select: Option<bool>,
    no_rot: Option<bool>,
    no_change_aspect: Option<bool>,
    no_move: Option<bool>,
    no_resize: Option<bool>,
    no_edit_points: Option<bool>,
    no_adjust_handles: Option<bool>,
    no_change_arrowheads: Option<bool>,
    no_change_shape_type: Option<bool>,
    no_text_edit: Option<bool>,
}

impl NonVisualShapeLocks {
    /// Create an empty shape lock.
    pub fn new() -> Self {
        Self::default()
    }
    /// Set `noChangeAspect` or `None` to clear.
    pub fn set_no_change_aspect(&mut self, v: Option<bool>) {
        self.no_change_aspect = v;
    }

    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            no_grp: attr_bool(el, ns.a, "noGrp"),
            no_select: attr_bool(el, ns.a, "noSelect"),
            no_rot: attr_bool(el, ns.a, "noRot"),
            no_change_aspect: attr_bool(el, ns.a, "noChangeAspect"),
            no_move: attr_bool(el, ns.a, "noMove"),
            no_resize: attr_bool(el, ns.a, "noResize"),
            no_edit_points: attr_bool(el, ns.a, "noEditPoints"),
            no_adjust_handles: attr_bool(el, ns.a, "noAdjustHandles"),
            no_change_arrowheads: attr_bool(el, ns.a, "noChangeArrowheads"),
            no_change_shape_type: attr_bool(el, ns.a, "noChangeShapeType"),
            no_text_edit: attr_bool(el, ns.a, "noTextEdit"),
        })
    }
    #[allow(unused)]
    fn append_into(&self, parent: &mut XmlElement, _doc: &Document, ns: &Ns) {
        let mut e = a_el(_doc, "spLocks", ns);
        for (name, v) in [
            ("noGrp", self.no_grp),
            ("noSelect", self.no_select),
            ("noRot", self.no_rot),
            ("noChangeAspect", self.no_change_aspect),
            ("noMove", self.no_move),
            ("noResize", self.no_resize),
            ("noEditPoints", self.no_edit_points),
            ("noAdjustHandles", self.no_adjust_handles),
            ("noChangeArrowheads", self.no_change_arrowheads),
            ("noChangeShapeType", self.no_change_shape_type),
            ("noTextEdit", self.no_text_edit),
        ] {
            if let Some(v) = v {
                set_a(&mut e, name, ns.a, if v { "1" } else { "0" });
            }
        }
        parent.append_child(e).expect("a:spLocks");
    }
}

/// Non-visual picture properties (`a_CT_NonVisualPictureProperties`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NonVisualPictureProps {
    prefer_relative_resize: Option<bool>,
    pic_locks: Option<Fragment>,
}

impl NonVisualPictureProps {
    /// Create an empty picture non-visual block.
    pub fn new() -> Self {
        Self::default()
    }
    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            prefer_relative_resize: attr_bool(el, ns.a, "preferRelativeResize"),
            pic_locks: child(el, ns.a, "picLocks").map(|e| Fragment::from_element(&e)),
        })
    }
    #[allow(unused)]
    fn append_into(&self, parent: &mut XmlElement, _doc: &Document, ns: &Ns) {
        let mut e = a_el(_doc, "cNvPicPr", ns);
        if let Some(v) = self.prefer_relative_resize {
            set_a(
                &mut e,
                "preferRelativeResize",
                ns.a,
                if v { "1" } else { "0" },
            );
        }
        if let Some(l) = &self.pic_locks {
            l.append_into(&mut e);
        }
        parent.append_child(e).expect("a:cNvPicPr");
    }
}

/// Non-visual group shape properties (`a_CT_NonVisualGroupDrawingShapeProps`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NonVisualGroupProps {
    grp_sp_locks: Option<Fragment>,
}

impl NonVisualGroupProps {
    /// Create an empty group non-visual block.
    pub fn new() -> Self {
        Self::default()
    }
    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            grp_sp_locks: child(el, ns.a, "grpSpLocks").map(|e| Fragment::from_element(&e)),
        })
    }
    #[allow(unused)]
    fn append_into(&self, parent: &mut XmlElement, _doc: &Document, ns: &Ns) {
        let mut e = a_el(_doc, "cNvGrpSpPr", ns);
        if let Some(l) = &self.grp_sp_locks {
            l.append_into(&mut e);
        }
        parent.append_child(e).expect("a:cNvGrpSpPr");
    }
}

/// Non-visual graphic frame properties (`a_CT_NonVisualGraphicFrameProperties`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NonVisualGraphicFrameProps {
    graphic_frame_locks: Option<Fragment>,
}

impl NonVisualGraphicFrameProps {
    /// Create an empty graphic-frame non-visual block.
    pub fn new() -> Self {
        Self::default()
    }
    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            graphic_frame_locks: child(el, ns.a, "graphicFrameLocks")
                .map(|e| Fragment::from_element(&e)),
        })
    }
    #[allow(unused)]
    fn append_into(&self, parent: &mut XmlElement, _doc: &Document, ns: &Ns) {
        if let Some(l) = &self.graphic_frame_locks {
            let mut e = a_el(_doc, "cNvGraphicFramePr", ns);
            l.append_into(&mut e);
            parent.append_child(e).expect("a:cNvGraphicFramePr");
        }
    }
}

// ===========================================================================
// Geometry (preset and custom)
// ===========================================================================

/// 2D Geometry: a preset (named shape) or a custom geometry tree, plus the
/// path (as an opaque fragment since the path content is not typed here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Geometry2D {
    /// A preset geometry (`a_presetGeom`): a named preset (e.g. `rect`,
    /// `roundRect`) with an optional `avLst` (adjustment values, opaque).
    Preset {
        /// The preset name (e.g. `rect`, `roundRect`, `ellipse`).
        prst: String,
        /// Optional `avLst` fragment.
        av_lst: Option<Fragment>,
    },
    /// A custom geometry (`a_customGeom`): a lossless fragment of the
    /// `a:custGeom` subtree.
    Custom(Fragment),
}

impl Geometry2D {
    /// Construct a preset with the given name (e.g. `"rect"`).
    pub fn preset(prst: impl Into<String>) -> Self {
        Self::Preset {
            prst: prst.into(),
            av_lst: None,
        }
    }
    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() == "prstGeom" {
            let prst = attr_req(el, ns.a, "prst", "<prstGeom>")?;
            let av_lst = child(el, ns.a, "avLst").map(|e| Fragment::from_element(&e));
            Ok(Self::Preset { prst, av_lst })
        } else if el.local_name().as_ref() == "custGeom" {
            Ok(Self::Custom(Fragment::from_element(el)))
        } else {
            Err(err(format!("unknown geometry <{}>", el.local_name())))
        }
    }
    #[allow(unused)]
    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        match self {
            Self::Preset { prst, av_lst } => {
                let mut e = a_el(doc, "prstGeom", ns);
                set_a(&mut e, "prst", ns.a, prst);
                if let Some(f) = av_lst {
                    f.append_into(&mut e);
                }
                parent.append_child(e).expect("a:prstGeom");
            }
            Self::Custom(f) => f.append_into(parent),
        }
    }
}

// ===========================================================================
// Fills, blips, blip fills, src rect, pattern
// ===========================================================================

/// A fill (any of the five DrawingML fill kinds). Unknown fill kinds
/// are preserved verbatim as a [`Fragment`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fill {
    /// `a:noFill` — no fill.
    No,
    /// `a:solidFill` — a uniform colour, optionally with transforms.
    Solid(Color),
    /// `a:gradFill` — a lossless fragment of the `a:gradFill` subtree.
    Gradient(Fragment),
    /// `a:blipFill` — a lossless fragment of the `a:blipFill` subtree.
    Blip(Fragment),
    /// `a:pattFill` — a lossless fragment of the `a:pattFill` subtree.
    Pattern(Fragment),
    /// `a:grpFill` — a lossless fragment of the `a:grpFill` subtree.
    Group(Fragment),
}

impl Fill {
    /// Construct a solid fill with the given colour.
    pub fn solid(color: Color) -> Self {
        Self::Solid(color)
    }
    #[allow(unused)]
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        match el.local_name().as_ref() {
            "noFill" => Ok(Self::No),
            "solidFill" => {
                let c = child(el, ns.a, "srgbClr")
                    .or_else(|| child(el, ns.a, "schemeClr"))
                    .or_else(|| child(el, ns.a, "sysClr"))
                    .or_else(|| child(el, ns.a, "prstClr"))
                    .or_else(|| child(el, ns.a, "hslClr"))
                    .or_else(|| child(el, ns.a, "scrgbClr"));
                // If none, just return a solid with empty colour (unlikely).
                let c = c.ok_or_else(|| err("<solidFill> missing color child"))?;
                Ok(Self::Solid(Color::build(&c, ns)?))
            }
            "gradFill" => Ok(Self::Gradient(Fragment::from_element(el))),
            "blipFill" => Ok(Self::Blip(Fragment::from_element(el))),
            "pattFill" => Ok(Self::Pattern(Fragment::from_element(el))),
            "grpFill" => Ok(Self::Group(Fragment::from_element(el))),
            other => Err(err(format!("unknown fill <{other}>"))),
        }
    }
    #[allow(unused)]
    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        match self {
            Self::No => parent
                .append_child(a_el(doc, "noFill", ns))
                .expect("noFill"),
            Self::Solid(c) => {
                let mut e = a_el(doc, "solidFill", ns);
                c.append_into(&mut e, doc, ns);
                parent.append_child(e).expect("solidFill");
            }
            Self::Gradient(f) | Self::Blip(f) | Self::Pattern(f) | Self::Group(f) => {
                // Re-attach the fragment directly.
                f.append_into(parent);
            }
        }
    }
}

/// A `blip` (image) referenced by relationship (`r:embed`) or link (`r:link`),
/// with optional effects (preserved as fragments). Modelled as a fragment since
/// effects are not typed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blip {
    /// The full fragment including the relationship attribute.
    frag: Fragment,
}

impl Blip {
    /// Construct a minimal blip with the given `r:embed` relationship id.
    pub fn new(rid: impl Into<ST_RelationshipId>) -> Self {
        Self {
            frag: Blip::new_from_rid(rid.into().format()),
        }
    }
    fn new_from_rid(rid: &str) -> Fragment {
        // We don't have a doc to create the element in; represent it as a
        // synthetic XML fragment; caller re-attaches at serialization time.
        Fragment(format!(
            r#"<a:blip xmlns:a="{}" xmlns:r="{}" r:embed="{rid}"/>"#,
            A_NS, R_NS,
        ))
    }
    #[allow(unused)]
    fn build(el: &XmlElement, _ns: &Ns) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            frag: Fragment::from_element(el),
        })
    }
    #[allow(unused)]
    fn append_into(&self, parent: &mut XmlElement) {
        self.frag.append_into(parent);
    }
}

// ===========================================================================
// w_CT_Drawing
// ===========================================================================

/// A `w:drawing` element: one or more shapes (inline or anchored).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawing {
    shapes: Vec<DrawingShape>,
}

/// A single shape inside `w:drawing`: an [`Inline`] or an [`Anchor`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum DrawingShape {
    /// An inline shape (`wp:inline`): flows with the text.
    Inline(Inline),
    /// An anchored (floating) shape (`wp:anchor`): positioned relative to
    /// the page, margin, column, or text.
    Anchor(Anchor),
}

impl Drawing {
    /// Create an empty drawing (no shapes).
    pub fn new() -> Self {
        Self { shapes: vec![] }
    }

    /// Create a drawing wrapping a single shape.
    pub fn with_shape(shape: DrawingShape) -> Self {
        Self {
            shapes: vec![shape],
        }
    }

    /// The shapes in this drawing (in order).
    pub fn shapes(&self) -> &[DrawingShape] {
        &self.shapes
    }

    /// Push another shape onto this drawing.
    pub fn push_shape(&mut self, s: DrawingShape) {
        self.shapes.push(s);
    }

    pub(crate) fn build(el: &XmlElement, w_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "drawing" {
            return Err(err(format!(
                "expected <w:drawing> but got <{}>",
                el.local_name()
            )));
        }
        let ns = ns_for(w_ns);
        let mut shapes = Vec::new();
        let mut c = el.first_element_child();
        while let Some(ch) = c {
            let name = ch.local_name();
            if ch.namespace_name().as_deref() != Some(ns.wp) {
                return Err(err(format!(
                    "within <w:drawing>: <{}> has unexpected namespace {:?}",
                    name.as_ref(),
                    ch.namespace_name().as_deref()
                )));
            }
            match name.as_ref() {
                "inline" => shapes.push(DrawingShape::Inline(Inline::build(&ch, &ns)?)),
                "anchor" => shapes.push(DrawingShape::Anchor(Anchor::build(&ch, &ns)?)),
                other => return Err(err(format!("unknown <w:drawing> child <{other}>"))),
            }
            c = ch.next_element_sibling();
        }
        Ok(Self { shapes })
    }

    pub(crate) fn append(&self, el: &mut XmlElement, doc: &Document, w_ns: &str) {
        let ns = ns_for(w_ns);
        // The `w:drawing` element lives in the `w` namespace (declared on the
        // part root), but its children use the `wp` and `a` namespaces. Declare
        // them here, scoped to this subtree, so the serialized output binds the
        // `wp`/`a` prefixes and RELAX NG accepts it.
        el.declare_namespace(Some("wp"), ns.wp)
            .expect("declare wp namespace");
        el.declare_namespace(Some("a"), ns.a)
            .expect("declare a namespace");
        for s in &self.shapes {
            match s {
                DrawingShape::Inline(i) => i.append_into(el, doc, &ns),
                DrawingShape::Anchor(a) => a.append_into(el, doc, &ns),
            }
        }
    }
}

impl Default for Drawing {
    fn default() -> Self {
        Self::new()
    }
}

impl From<DrawingShape> for Drawing {
    fn from(shape: DrawingShape) -> Self {
        Drawing::with_shape(shape)
    }
}

// ===========================================================================
// wp:inline
// ===========================================================================

/// An inline shape (`wp:inline`): DrawingML content that flows with the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inline {
    dist_t: Option<u64>,
    dist_b: Option<u64>,
    dist_l: Option<u64>,
    dist_r: Option<u64>,
    extent: PosSize2D,
    effect_extent: Option<Fragment>,
    doc_pr: NonVisualDrawingProps,
    cnv_grf_pr: Option<Fragment>,
    graphic: Graphic,
}

impl Inline {
    /// Construct a minimal inline shape with the given size, document
    /// properties, and graphic; no wrap distances.
    pub fn new(cx: u64, cy: u64, doc_pr: NonVisualDrawingProps, graphic: Graphic) -> Self {
        Self {
            dist_t: None,
            dist_b: None,
            dist_l: None,
            dist_r: None,
            extent: PosSize2D::new(cx, cy),
            effect_extent: None,
            doc_pr,
            cnv_grf_pr: None,
            graphic,
        }
    }

    /// Set the top wrap distance (`distT`, EMU) or `None` to remove.
    pub fn set_dist_t(&mut self, v: Option<u64>) {
        self.dist_t = v;
    }
    /// Set the bottom wrap distance (`distB`, EMU) or `None` to remove.
    pub fn set_dist_b(&mut self, v: Option<u64>) {
        self.dist_b = v;
    }
    /// The shape extent (`wp:extent`).
    pub fn extent(&self) -> &PosSize2D {
        &self.extent
    }
    /// The non-visual drawing properties (`wp:docPr`).
    pub fn doc_pr(&self) -> &NonVisualDrawingProps {
        &self.doc_pr
    }
    /// The `a:graphic` element.
    pub fn graphic(&self) -> &Graphic {
        &self.graphic
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "inline" {
            return Err(err(format!(
                "expected <inline> but got <{}>",
                el.local_name()
            )));
        }
        let dist_t = attr_i64(el, ns.wp, "distT").and_then(|v| u64::try_from(v).ok());
        let dist_b = attr_i64(el, ns.wp, "distB").and_then(|v| u64::try_from(v).ok());
        let dist_l = attr_i64(el, ns.wp, "distL").and_then(|v| u64::try_from(v).ok());
        let dist_r = attr_i64(el, ns.wp, "distR").and_then(|v| u64::try_from(v).ok());

        let mut extent_el = None;
        let mut effect_extent_el = None;
        let mut doc_pr_el = None;
        let mut cnv_grf_pr_el = None;
        let mut graphic_el = None;
        let mut c = el.first_element_child();
        while let Some(ch) = c {
            match ch.local_name().as_ref() {
                "extent" => extent_el = Some(ch.clone()),
                "effectExtent" => effect_extent_el = Some(ch.clone()),
                "docPr" => doc_pr_el = Some(ch.clone()),
                "cNvGraphicFramePr" => cnv_grf_pr_el = Some(ch.clone()),
                "graphic" => graphic_el = Some(ch.clone()),
                other => return Err(err(format!("unknown <inline> child <{other}>"))),
            }
            c = ch.next_element_sibling();
        }
        let Some(ext_el) = extent_el else {
            return Err(err("Missing required <wp:extent> in <wp:inline>"));
        };
        let Some(dp_el) = doc_pr_el else {
            return Err(err("Missing required <wp:docPr> in <wp:inline>"));
        };
        let Some(g_el) = graphic_el else {
            return Err(err("Missing required <a:graphic> in <wp:inline>"));
        };
        Ok(Self {
            dist_t,
            dist_b,
            dist_l,
            dist_r,
            extent: PosSize2D::build(&ext_el, ns)?,
            effect_extent: effect_extent_el.as_ref().map(Fragment::from_element),
            doc_pr: NonVisualDrawingProps::build(&dp_el, ns)?,
            cnv_grf_pr: cnv_grf_pr_el.as_ref().map(Fragment::from_element),
            graphic: Graphic::build(&g_el, ns)?,
        })
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let mut e = wp_el(doc, "inline", ns);
        if let Some(v) = self.dist_t {
            set_wp(&mut e, "distT", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_b {
            set_wp(&mut e, "distB", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_l {
            set_wp(&mut e, "distL", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_r {
            set_wp(&mut e, "distR", ns.wp, &v.to_string());
        }
        let mut ext_el = wp_el(doc, "extent", ns);
        self.extent.append(&mut ext_el, ns);
        e.append_child(ext_el).expect("wp:extent");
        if let Some(f) = &self.effect_extent {
            f.append_into(&mut e);
        }
        let mut dp_el = wp_el(doc, "docPr", ns);
        self.doc_pr.append_into_docpr(&mut dp_el, doc, ns);
        e.append_child(dp_el).expect("wp:docPr");
        if let Some(f) = &self.cnv_grf_pr {
            f.append_into(&mut e);
        }
        self.graphic.append_into(&mut e, doc, ns);
        parent.append_child(e).expect("wp:inline");
    }
}

// ===========================================================================
// wp:anchor
// ===========================================================================

/// An anchored (floating) shape (`wp:anchor`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    dist_t: Option<u64>,
    dist_b: Option<u64>,
    dist_l: Option<u64>,
    dist_r: Option<u64>,
    simple_pos_attr: Option<bool>,
    relative_height: u64,
    behind_doc: bool,
    locked: bool,
    layout_in_cell: bool,
    hidden: Option<bool>,
    allow_overlap: bool,
    simple_pos: Point2D,
    pos_h: PositionH,
    pos_v: PositionV,
    extent: PosSize2D,
    effect_extent: Option<Fragment>,
    wrap: Wrap,
    doc_pr: NonVisualDrawingProps,
    cnv_grf_pr: Option<Fragment>,
    graphic: Graphic,
}
impl Anchor {
    /// Construct a minimal anchored shape.
    pub fn new(cx: u64, cy: u64, doc_pr: NonVisualDrawingProps, graphic: Graphic) -> Self {
        Self {
            dist_t: None,
            dist_b: None,
            dist_l: None,
            dist_r: None,
            simple_pos_attr: None,
            relative_height: 0,
            behind_doc: false,
            locked: false,
            layout_in_cell: false,
            hidden: None,
            allow_overlap: false,
            simple_pos: Point2D::new(0, 0),
            pos_h: PositionH::new_offset(0),
            pos_v: PositionV::new_offset(0),
            extent: PosSize2D::new(cx, cy),
            effect_extent: None,
            wrap: Wrap::new_square(),
            doc_pr,
            cnv_grf_pr: None,
            graphic,
        }
    }

    /// Set `behindDoc`.
    pub fn set_behind_doc(&mut self, v: bool) {
        self.behind_doc = v;
    }
    /// Set `locked`.
    pub fn set_locked(&mut self, v: bool) {
        self.locked = v;
    }
    /// Set `allowOverlap`.
    pub fn set_allow_overlap(&mut self, v: bool) {
        self.allow_overlap = v;
    }
    /// The wrap mode.
    pub fn wrap(&self) -> &Wrap {
        &self.wrap
    }
    /// Set the wrap mode.
    pub fn set_wrap(&mut self, w: Wrap) {
        self.wrap = w;
    }
    /// The shape extent.
    pub fn extent(&self) -> &PosSize2D {
        &self.extent
    }
    /// The non-visual drawing properties.
    pub fn doc_pr(&self) -> &NonVisualDrawingProps {
        &self.doc_pr
    }
    /// The `a:graphic` element.
    pub fn graphic(&self) -> &Graphic {
        &self.graphic
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "anchor" {
            return Err(err(format!(
                "expected <anchor> but got <{}>",
                el.local_name()
            )));
        }
        let dist_t = attr_i64(el, ns.wp, "distT").and_then(|v| u64::try_from(v).ok());
        let dist_b = attr_i64(el, ns.wp, "distB").and_then(|v| u64::try_from(v).ok());
        let dist_l = attr_i64(el, ns.wp, "distL").and_then(|v| u64::try_from(v).ok());
        let dist_r = attr_i64(el, ns.wp, "distR").and_then(|v| u64::try_from(v).ok());
        let simple_pos_attr = attr_bool(el, ns.wp, "simplePos");
        let relative_height = attr_i64(el, ns.wp, "relativeHeight")
            .and_then(|v| u64::try_from(v).ok())
            .unwrap_or(0);
        let behind_doc = attr_bool(el, ns.wp, "behindDoc").unwrap_or(false);
        let locked = attr_bool(el, ns.wp, "locked").unwrap_or(false);
        let layout_in_cell = attr_bool(el, ns.wp, "layoutInCell").unwrap_or(false);
        let hidden = attr_bool(el, ns.wp, "hidden");
        let allow_overlap = attr_bool(el, ns.wp, "allowOverlap").unwrap_or(false);

        let mut simple_pos_el = None;
        let mut pos_h_el = None;
        let mut pos_v_el = None;
        let mut ext_el = None;
        let mut effect_extent_el = None;
        let mut wrap_el = None;
        let mut doc_pr_el = None;
        let mut cnv_grf_pr_el = None;
        let mut g_el = None;
        let mut c = el.first_element_child();
        while let Some(ch) = c {
            match ch.local_name().as_ref() {
                "simplePos" => simple_pos_el = Some(ch.clone()),
                "positionH" => pos_h_el = Some(ch.clone()),
                "positionV" => pos_v_el = Some(ch.clone()),
                "extent" => ext_el = Some(ch.clone()),
                "effectExtent" => effect_extent_el = Some(ch.clone()),
                "wrapNone" | "wrapSquare" | "wrapTight" | "wrapThrough" | "wrapTopAndBottom" => {
                    wrap_el = Some(ch.clone());
                }
                "docPr" => doc_pr_el = Some(ch.clone()),
                "cNvGraphicFramePr" => cnv_grf_pr_el = Some(ch.clone()),
                "graphic" => g_el = Some(ch.clone()),
                other => return Err(err(format!("unknown <anchor> child <{other}>"))),
            }
            c = ch.next_element_sibling();
        }
        for (name, found) in [
            ("positionH", pos_h_el.is_some()),
            ("positionV", pos_v_el.is_some()),
            ("extent", ext_el.is_some()),
            ("wrap", wrap_el.is_some()),
            ("docPr", doc_pr_el.is_some()),
            ("graphic", g_el.is_some()),
        ] {
            if !found {
                return Err(err(format!("Missing required <{name}> in <wp:anchor>")));
            }
        }
        Ok(Self {
            dist_t,
            dist_b,
            dist_l,
            dist_r,
            simple_pos_attr,
            relative_height,
            behind_doc,
            locked,
            layout_in_cell,
            hidden,
            allow_overlap,
            simple_pos: simple_pos_el
                .as_ref()
                .map(|e| Point2D::build(e, ns))
                .transpose()?
                .unwrap_or_else(|| Point2D::new(0, 0)),
            pos_h: PositionH::build(pos_h_el.as_ref().unwrap(), ns)?,
            pos_v: PositionV::build(pos_v_el.as_ref().unwrap(), ns)?,
            extent: PosSize2D::build(ext_el.as_ref().unwrap(), ns)?,
            effect_extent: effect_extent_el.as_ref().map(Fragment::from_element),
            wrap: Wrap::build(wrap_el.as_ref().unwrap(), ns)?,
            doc_pr: NonVisualDrawingProps::build(doc_pr_el.as_ref().unwrap(), ns)?,
            cnv_grf_pr: cnv_grf_pr_el.as_ref().map(Fragment::from_element),
            graphic: Graphic::build(g_el.as_ref().unwrap(), ns)?,
        })
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let mut e = wp_el(doc, "anchor", ns);
        if let Some(v) = self.dist_t {
            set_wp(&mut e, "distT", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_b {
            set_wp(&mut e, "distB", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_l {
            set_wp(&mut e, "distL", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_r {
            set_wp(&mut e, "distR", ns.wp, &v.to_string());
        }
        if let Some(v) = self.simple_pos_attr {
            set_wp(&mut e, "simplePos", ns.wp, if v { "1" } else { "0" });
        }
        // `relativeHeight`, `behindDoc`, `locked`, `layoutInCell` and
        // `allowOverlap` are mandatory on `wp:anchor` (per the strict schema),
        // as is the `simplePos` element — always serialize them.
        set_wp(
            &mut e,
            "relativeHeight",
            ns.wp,
            &self.relative_height.to_string(),
        );
        set_wp(
            &mut e,
            "behindDoc",
            ns.wp,
            if self.behind_doc { "1" } else { "0" },
        );
        set_wp(&mut e, "locked", ns.wp, if self.locked { "1" } else { "0" });
        set_wp(
            &mut e,
            "layoutInCell",
            ns.wp,
            if self.layout_in_cell { "1" } else { "0" },
        );
        if let Some(v) = self.hidden {
            set_wp(&mut e, "hidden", ns.wp, if v { "1" } else { "0" });
        }
        set_wp(
            &mut e,
            "allowOverlap",
            ns.wp,
            if self.allow_overlap { "1" } else { "0" },
        );
        {
            let mut sp_el = wp_el(doc, "simplePos", ns);
            self.simple_pos.append(&mut sp_el, ns);
            e.append_child(sp_el).expect("simplePos");
        }
        self.pos_h.append_into(&mut e, doc, ns);
        self.pos_v.append_into(&mut e, doc, ns);
        let mut ext_el = wp_el(doc, "extent", ns);
        self.extent.append(&mut ext_el, ns);
        e.append_child(ext_el).expect("extent");
        if let Some(f) = &self.effect_extent {
            f.append_into(&mut e);
        }
        self.wrap.append_into(&mut e, doc, ns);
        let mut dp_el = wp_el(doc, "docPr", ns);
        self.doc_pr.append_into_docpr(&mut dp_el, doc, ns);
        e.append_child(dp_el).expect("docPr");
        if let Some(f) = &self.cnv_grf_pr {
            f.append_into(&mut e);
        }
        self.graphic.append_into(&mut e, doc, ns);
        parent.append_child(e).expect("anchor");
    }
}

// ===========================================================================
// Position, Wrap, Graphic helpers
// ===========================================================================

/// How `wp:posH.posOffset` reads the value: a single integer (per-mille).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionHValue(i64);

impl PositionHValue {
    /// Construct from a per-mille integer.
    pub fn new(v: i64) -> Self {
        Self(v)
    }
    /// The integer value.
    pub fn get(&self) -> i64 {
        self.0
    }
}

/// How `wp:posH` positions the shape: either `align` relative to the page or
/// a `posOffset` integer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PositionHValue2 {
    /// An aligned position ("left" | "right" | "center" | "inside" | "outside").
    Align(PositionHAlign),
    /// A per-mille offset value.
    Pos(PositionHValue),
}

/// `wp_ST_AlignH`: horizontal alignment keywords.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PositionHAlign {
    /// `left`
    Left,
    /// `right`
    Right,
    /// `center`
    Center,
    /// `inside`
    Inside,
    /// `outside`
    Outside,
}

impl PositionHAlign {
    /// Parse an `wp_ST_AlignH` literal.
    pub fn parse(raw: &str) -> Result<Self, OOXMLPartError> {
        match raw {
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            "center" => Ok(Self::Center),
            "inside" => Ok(Self::Inside),
            "outside" => Ok(Self::Outside),
            other => Err(err(format!("invalid <wp_ST_AlignH>: {other}"))),
        }
    }
    /// The canonical XML literal.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Center => "center",
            Self::Inside => "inside",
            Self::Outside => "outside",
        }
    }
}

/// `wp_CT_PosH`: either `align` or `posOffset` relative to a `relativeFrom`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionH {
    relative_from: PositionHReference,
    align_or_offset: PositionHValue2,
}

/// `wp_ST_RelFromH`: the relative-from reference for a horizontal position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PositionHReference {
    /// `margin`
    Margin,
    /// `page`
    Page,
    /// `column`
    Column,
    /// `character`
    Character,
    /// `leftMargin`
    LeftMargin,
    /// `rightMargin`
    RightMargin,
    /// `insideMargin`
    InsideMargin,
    /// `outsideMargin`
    OutsideMargin,
}

impl PositionHReference {
    /// Parse an `wp_ST_RelFromH` literal.
    pub fn parse(raw: &str) -> Result<Self, OOXMLPartError> {
        match raw {
            "margin" => Ok(Self::Margin),
            "page" => Ok(Self::Page),
            "column" => Ok(Self::Column),
            "character" => Ok(Self::Character),
            "leftMargin" => Ok(Self::LeftMargin),
            "rightMargin" => Ok(Self::RightMargin),
            "insideMargin" => Ok(Self::InsideMargin),
            "outsideMargin" => Ok(Self::OutsideMargin),
            other => Err(err(format!("invalid <wp_ST_RelFromH>: {other}"))),
        }
    }
    /// The canonical XML literal.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Margin => "margin",
            Self::Page => "page",
            Self::Column => "column",
            Self::Character => "character",
            Self::LeftMargin => "leftMargin",
            Self::RightMargin => "rightMargin",
            Self::InsideMargin => "insideMargin",
            Self::OutsideMargin => "outsideMargin",
        }
    }
}

impl PositionH {
    /// An offset-only position relative to the default origin (`margin`).
    pub fn new_offset(v: i64) -> Self {
        Self {
            relative_from: PositionHReference::Margin,
            align_or_offset: PositionHValue2::Pos(PositionHValue::new(v)),
        }
    }
    /// An aligned position relative to a page (the common case).
    pub fn new_align(align: PositionHAlign) -> Self {
        Self {
            relative_from: PositionHReference::Page,
            align_or_offset: PositionHValue2::Align(align),
        }
    }
    /// The reference (mandatory on `wp:positionH`).
    pub fn relative_from(&self) -> &PositionHReference {
        &self.relative_from
    }
    /// Overwrite the reference.
    pub fn set_relative_from(&mut self, r: PositionHReference) {
        self.relative_from = r;
    }
    /// The position value (align or offset).
    pub fn value(&self) -> &PositionHValue2 {
        &self.align_or_offset
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "positionH" {
            return Err(err(format!(
                "expected <positionH> but got <{}>",
                el.local_name()
            )));
        }
        let relative_from = match attr(el, ns.wp, "relativeFrom") {
            Some(v) => PositionHReference::parse(&v)?,
            None => PositionHReference::Margin,
        };
        let align_el = child(el, ns.wp, "align");
        let offset_el = child(el, ns.wp, "posOffset");
        if align_el.is_some() && offset_el.is_some() {
            return Err(err("<positionH>: cannot have both align and posOffset"));
        }
        let align_or_offset = if let Some(align_el) = align_el {
            PositionHValue2::Align(PositionHAlign::parse(align_el.text_content().as_str())?)
        } else if let Some(offset_el) = offset_el {
            PositionHValue2::Pos(PositionHValue::new(
                offset_el
                    .text_content()
                    .parse()
                    .map_err(|_| err("<posH posOffset>"))?,
            ))
        } else {
            return Err(err("<positionH>: must have either align or posOffset"));
        };
        Ok(Self {
            relative_from,
            align_or_offset,
        })
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let mut e = wp_el(doc, "positionH", ns);
        set_wp(&mut e, "relativeFrom", ns.wp, self.relative_from.as_str());
        match &self.align_or_offset {
            PositionHValue2::Align(a) => {
                let mut al = wp_el(doc, "align", ns);
                al.append_child(doc.create_text(a.as_str()).expect("text"))
                    .expect("align");
                e.append_child(al).expect("align");
            }
            PositionHValue2::Pos(p) => {
                let mut off = wp_el(doc, "posOffset", ns);
                off.append_child(doc.create_text(p.get().to_string()).expect("text"))
                    .expect("posOffset");
                e.append_child(off).expect("posOffset");
            }
        }
        parent.append_child(e).expect("wp:positionH");
    }
}

/// How `wp:posV.posOffset` reads the value: a single integer (per-mille).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionVValue(i64);

impl PositionVValue {
    /// Construct from a per-mille integer.
    pub fn new(v: i64) -> Self {
        Self(v)
    }
    /// The integer value.
    pub fn get(&self) -> i64 {
        self.0
    }
}

/// How `wp:posV` positions the shape: either `align` relative to the page or
/// a `posOffset` integer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PositionVValue2 {
    /// An aligned position ("top" | "bottom" | "center" | "inside" | "outside").
    Align(PositionVAlign),
    /// A per-mille offset value.
    Pos(PositionVValue),
}

/// `wp_ST_AlignV`: vertical alignment keywords.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PositionVAlign {
    /// `top`
    Top,
    /// `bottom`
    Bottom,
    /// `center`
    Center,
    /// `inside`
    Inside,
    /// `outside`
    Outside,
}

impl PositionVAlign {
    /// Parse an `wp_ST_AlignV` literal.
    pub fn parse(raw: &str) -> Result<Self, OOXMLPartError> {
        match raw {
            "top" => Ok(Self::Top),
            "bottom" => Ok(Self::Bottom),
            "center" => Ok(Self::Center),
            "inside" => Ok(Self::Inside),
            "outside" => Ok(Self::Outside),
            other => Err(err(format!("invalid <wp_ST_AlignV>: {other}"))),
        }
    }
    /// The canonical XML literal.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Center => "center",
            Self::Inside => "inside",
            Self::Outside => "outside",
        }
    }
}

/// `wp_CT_PosV`: either `align` or `posOffset` relative to a `relativeFrom`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionV {
    relative_from: PositionVReference,
    align_or_offset: PositionVValue2,
}

/// `wp_ST_RelFromV`: the relative-from reference for a vertical position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PositionVReference {
    /// `margin`
    Margin,
    /// `page`
    Page,
    /// `paragraph`
    Paragraph,
    /// `line`
    Line,
    /// `topMargin`
    TopMargin,
    /// `bottomMargin`
    BottomMargin,
    /// `insideMargin`
    InsideMargin,
    /// `outsideMargin`
    OutsideMargin,
}

impl PositionVReference {
    /// Parse an `wp_ST_RelFromV` literal.
    pub fn parse(raw: &str) -> Result<Self, OOXMLPartError> {
        match raw {
            "margin" => Ok(Self::Margin),
            "page" => Ok(Self::Page),
            "paragraph" => Ok(Self::Paragraph),
            "line" => Ok(Self::Line),
            "topMargin" => Ok(Self::TopMargin),
            "bottomMargin" => Ok(Self::BottomMargin),
            "insideMargin" => Ok(Self::InsideMargin),
            "outsideMargin" => Ok(Self::OutsideMargin),
            other => Err(err(format!("invalid <wp_ST_RelFromV>: {other}"))),
        }
    }
    /// The canonical XML literal.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Margin => "margin",
            Self::Page => "page",
            Self::Paragraph => "paragraph",
            Self::Line => "line",
            Self::TopMargin => "topMargin",
            Self::BottomMargin => "bottomMargin",
            Self::InsideMargin => "insideMargin",
            Self::OutsideMargin => "outsideMargin",
        }
    }
}

impl PositionV {
    /// An offset-only position relative to the default origin (`margin`).
    pub fn new_offset(v: i64) -> Self {
        Self {
            relative_from: PositionVReference::Margin,
            align_or_offset: PositionVValue2::Pos(PositionVValue::new(v)),
        }
    }
    /// An aligned position relative to a page (the common case).
    pub fn new_align(align: PositionVAlign) -> Self {
        Self {
            relative_from: PositionVReference::Page,
            align_or_offset: PositionVValue2::Align(align),
        }
    }
    /// The reference (mandatory on `wp:positionV`).
    pub fn relative_from(&self) -> &PositionVReference {
        &self.relative_from
    }
    /// Overwrite the reference.
    pub fn set_relative_from(&mut self, r: PositionVReference) {
        self.relative_from = r;
    }
    /// The position value (align or offset).
    pub fn value(&self) -> &PositionVValue2 {
        &self.align_or_offset
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "positionV" {
            return Err(err(format!(
                "expected <positionV> but got <{}>",
                el.local_name()
            )));
        }
        let relative_from = match attr(el, ns.wp, "relativeFrom") {
            Some(v) => PositionVReference::parse(&v)?,
            None => PositionVReference::Margin,
        };
        let align_el = child(el, ns.wp, "align");
        let offset_el = child(el, ns.wp, "posOffset");
        if align_el.is_some() && offset_el.is_some() {
            return Err(err("<positionV>: cannot have both align and posOffset"));
        }
        let align_or_offset = if let Some(align_el) = align_el {
            PositionVValue2::Align(PositionVAlign::parse(align_el.text_content().as_str())?)
        } else if let Some(offset_el) = offset_el {
            PositionVValue2::Pos(PositionVValue::new(
                offset_el
                    .text_content()
                    .parse()
                    .map_err(|_| err("<posV posOffset>"))?,
            ))
        } else {
            return Err(err("<positionV>: must have either align or posOffset"));
        };
        Ok(Self {
            relative_from,
            align_or_offset,
        })
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let mut e = wp_el(doc, "positionV", ns);
        set_wp(&mut e, "relativeFrom", ns.wp, self.relative_from.as_str());
        match &self.align_or_offset {
            PositionVValue2::Align(a) => {
                let mut al = wp_el(doc, "align", ns);
                al.append_child(doc.create_text(a.as_str()).expect("text"))
                    .expect("align");
                e.append_child(al).expect("align");
            }
            PositionVValue2::Pos(p) => {
                let mut off = wp_el(doc, "posOffset", ns);
                off.append_child(doc.create_text(p.get().to_string()).expect("text"))
                    .expect("posOffset");
                e.append_child(off).expect("posOffset");
            }
        }
        parent.append_child(e).expect("wp:positionV");
    }
}

// ===========================================================================
// Wrapping
// ===========================================================================

/// How text wraps around the shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wrap {
    /// `wrapNone`: text does not wrap around the shape at all.
    None(WrapNone),
    /// `wrapSquare`: text wraps around the four sides.
    Square(WrapSquare),
    /// `wrapTight`: text wraps around a custom polygon (tight fit).
    Tight(WrapTight),
    /// `wrapThrough`: text wraps through the shape with a custom polygon.
    Through(WrapThrough),
    /// `wrapTopAndBottom`: text wraps only above and below the shape.
    TopAndBottom(WrapTopAndBottom),
}

/// `wp_CT_WrapNone`: text does not wrap around the shape.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WrapNone {}

impl WrapNone {
    /// Create an empty none-wrap.
    pub fn new() -> Self {
        Self {}
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let e = wp_el(doc, "wrapNone", ns);
        parent.append_child(e).expect("wp:wrapNone");
    }
}

/// `wp_ST_WrapText`: how text flows around the shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WrapText {
    /// `bothSides`
    BothSides,
    /// `left`
    Left,
    /// `right`
    Right,
    /// `largest`
    Largest,
}

impl WrapText {
    /// Parse a `wp_ST_WrapText` literal.
    pub fn parse(raw: &str) -> Result<Self, OOXMLPartError> {
        match raw {
            "bothSides" => Ok(Self::BothSides),
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            "largest" => Ok(Self::Largest),
            other => Err(err(format!("invalid <wp_ST_WrapText>: {other}"))),
        }
    }
    /// The canonical XML literal.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::BothSides => "bothSides",
            Self::Left => "left",
            Self::Right => "right",
            Self::Largest => "largest",
        }
    }
}

/// `wp_CT_WrapSquare`: text wraps around the four sides of the shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrapSquare {
    wrap_text: WrapText,
    dist_t: Option<i64>,
    dist_b: Option<i64>,
    dist_l: Option<i64>,
    dist_r: Option<i64>,
    effect_extent: Option<Fragment>,
}

impl WrapSquare {
    /// Create a square wrap with `bothSides` and no distances.
    pub fn new() -> Self {
        Self {
            wrap_text: WrapText::BothSides,
            dist_t: None,
            dist_b: None,
            dist_l: None,
            dist_r: None,
            effect_extent: None,
        }
    }
    /// Set the `wrapText` flow direction.
    pub fn set_wrap_text(&mut self, t: WrapText) {
        self.wrap_text = t;
    }
    /// Set the top distance or `None` to remove.
    pub fn set_dist_t(&mut self, v: Option<i64>) {
        self.dist_t = v;
    }
    /// Set the bottom distance or `None` to remove.
    pub fn set_dist_b(&mut self, v: Option<i64>) {
        self.dist_b = v;
    }
    /// Set the left distance or `None` to remove.
    pub fn set_dist_l(&mut self, v: Option<i64>) {
        self.dist_l = v;
    }
    /// Set the right distance or `None` to remove.
    pub fn set_dist_r(&mut self, v: Option<i64>) {
        self.dist_r = v;
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "wrapSquare" {
            return Err(err(format!(
                "expected <wrapSquare> but got <{}>",
                el.local_name()
            )));
        }
        Ok(Self {
            wrap_text: WrapText::parse(&attr_req(el, ns.wp, "wrapText", "<wrapSquare>")?)?,
            dist_t: attr_i64(el, ns.wp, "distT"),
            dist_b: attr_i64(el, ns.wp, "distB"),
            dist_l: attr_i64(el, ns.wp, "distL"),
            dist_r: attr_i64(el, ns.wp, "distR"),
            effect_extent: child(el, ns.wp, "effectExtent").map(|e| Fragment::from_element(&e)),
        })
    }
    fn append_into(&self, parent: &mut XmlElement, _doc: &Document, ns: &Ns) {
        let mut e = wp_el(_doc, "wrapSquare", ns);
        set_wp(&mut e, "wrapText", ns.wp, self.wrap_text.as_str());
        if let Some(v) = self.dist_t {
            set_wp(&mut e, "distT", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_b {
            set_wp(&mut e, "distB", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_l {
            set_wp(&mut e, "distL", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_r {
            set_wp(&mut e, "distR", ns.wp, &v.to_string());
        }
        if let Some(f) = &self.effect_extent {
            f.append_into(&mut e);
        }
        parent.append_child(e).expect("wp:wrapSquare");
    }
}

impl Default for WrapSquare {
    fn default() -> Self {
        Self::new()
    }
}

/// `wp_CT_WrapTight`: text wraps around a tight polygon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrapTight {
    wrap_text: WrapText,
    dist_l: Option<i64>,
    dist_r: Option<i64>,
    wrap_polygon: Fragment,
}

impl WrapTight {
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "wrapTight" {
            return Err(err(format!(
                "expected <wrapTight> but got <{}>",
                el.local_name()
            )));
        }
        let polygon = child(el, ns.wp, "wrapPolygon")
            .ok_or_else(|| err("<wrapTight>: missing <wrapPolygon>"))?;
        Ok(Self {
            wrap_text: WrapText::parse(&attr_req(el, ns.wp, "wrapText", "<wrapTight>")?)?,
            dist_l: attr_i64(el, ns.wp, "distL"),
            dist_r: attr_i64(el, ns.wp, "distR"),
            wrap_polygon: Fragment::from_element(&polygon),
        })
    }
    fn append_into(&self, parent: &mut XmlElement, _doc: &Document, ns: &Ns) {
        let mut e = wp_el(_doc, "wrapTight", ns);
        set_wp(&mut e, "wrapText", ns.wp, self.wrap_text.as_str());
        if let Some(v) = self.dist_l {
            set_wp(&mut e, "distL", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_r {
            set_wp(&mut e, "distR", ns.wp, &v.to_string());
        }
        self.wrap_polygon.append_into(&mut e);
        parent.append_child(e).expect("wp:wrapTight");
    }
}

/// `wp_CT_WrapThrough`: text wraps through the shape with a custom polygon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrapThrough {
    wrap_text: WrapText,
    dist_l: Option<i64>,
    dist_r: Option<i64>,
    wrap_polygon: Fragment,
}

impl WrapThrough {
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "wrapThrough" {
            return Err(err(format!(
                "expected <wrapThrough> but got <{}>",
                el.local_name()
            )));
        }
        let polygon = child(el, ns.wp, "wrapPolygon")
            .ok_or_else(|| err("<wrapThrough>: missing <wrapPolygon>"))?;
        Ok(Self {
            wrap_text: WrapText::parse(&attr_req(el, ns.wp, "wrapText", "<wrapThrough>")?)?,
            dist_l: attr_i64(el, ns.wp, "distL"),
            dist_r: attr_i64(el, ns.wp, "distR"),
            wrap_polygon: Fragment::from_element(&polygon),
        })
    }
    fn append_into(&self, parent: &mut XmlElement, _doc: &Document, ns: &Ns) {
        let mut e = wp_el(_doc, "wrapThrough", ns);
        set_wp(&mut e, "wrapText", ns.wp, self.wrap_text.as_str());
        if let Some(v) = self.dist_l {
            set_wp(&mut e, "distL", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_r {
            set_wp(&mut e, "distR", ns.wp, &v.to_string());
        }
        self.wrap_polygon.append_into(&mut e);
        parent.append_child(e).expect("wp:wrapThrough");
    }
}

/// `wp_CT_WrapTopBottom`: text only wraps above and below the shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrapTopAndBottom {
    dist_t: Option<i64>,
    dist_b: Option<i64>,
    effect_extent: Option<Fragment>,
}

impl WrapTopAndBottom {
    /// Create an empty top/bottom wrap.
    pub fn new() -> Self {
        Self {
            dist_t: None,
            dist_b: None,
            effect_extent: None,
        }
    }
    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "wrapTopAndBottom" {
            return Err(err(format!(
                "expected <wrapTopAndBottom> but got <{}>",
                el.local_name()
            )));
        }
        Ok(Self {
            dist_t: attr_i64(el, ns.wp, "distT"),
            dist_b: attr_i64(el, ns.wp, "distB"),
            effect_extent: child(el, ns.wp, "effectExtent").map(|e| Fragment::from_element(&e)),
        })
    }
    fn append_into(&self, parent: &mut XmlElement, _doc: &Document, ns: &Ns) {
        let mut e = wp_el(_doc, "wrapTopAndBottom", ns);
        if let Some(v) = self.dist_t {
            set_wp(&mut e, "distT", ns.wp, &v.to_string());
        }
        if let Some(v) = self.dist_b {
            set_wp(&mut e, "distB", ns.wp, &v.to_string());
        }
        if let Some(f) = &self.effect_extent {
            f.append_into(&mut e);
        }
        parent.append_child(e).expect("wp:wrapTopAndBottom");
    }
}

impl Default for WrapTopAndBottom {
    fn default() -> Self {
        Self::new()
    }
}

impl Wrap {
    /// A `square` wrap (the common case for anchored shapes).
    pub fn new_square() -> Self {
        Self::Square(WrapSquare::new())
    }
    /// A `none` wrap.
    pub fn new_none() -> Self {
        Self::None(WrapNone::new())
    }
    pub(crate) fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        match self {
            Self::None(n) => n.append_into(parent, doc, ns),
            Self::Square(s) => s.append_into(parent, doc, ns),
            Self::Tight(t) => t.append_into(parent, doc, ns),
            Self::Through(t) => t.append_into(parent, doc, ns),
            Self::TopAndBottom(t) => t.append_into(parent, doc, ns),
        }
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        match el.local_name().as_ref() {
            "wrapNone" => Ok(Self::None(WrapNone::new())),
            "wrapSquare" => Ok(Self::Square(WrapSquare::build(el, ns)?)),
            "wrapTight" => Ok(Self::Tight(WrapTight::build(el, ns)?)),
            "wrapThrough" => Ok(Self::Through(WrapThrough::build(el, ns)?)),
            "wrapTopAndBottom" => Ok(Self::TopAndBottom(WrapTopAndBottom::build(el, ns)?)),
            other => Err(err(format!("expected a wrap element but got <{other}>"))),
        }
    }
}

/// A `wp:`-namespace element in a `WP`-namespace document, with no content
/// (empty element).
pub fn empty_wp_el(doc: &Document, local: &str, ns: &Ns) -> XmlElement {
    wp_el(doc, local, ns)
}

// ===========================================================================
// Graphic helper
// ===========================================================================

/// The graphic content of a shape: an `a:graphic` element wrapping an
/// `a:graphicData` payload.
///
/// The `a:graphicData` payload is preserved verbatim as a [`Fragment`],
/// so this type can represent any DrawingML graphical object (picture,
/// shape, group, graphic frame, content part, canvas, ...) losslessly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graphic {
    data: GraphicDataContent,
}

impl Graphic {
    /// Construct a graphic around a verbatim `a:graphicData` XML payload.
    ///
    /// The `uri` must be the canonical namespace URI for the payload type
    /// (e.g. the `dpct` namespace for a picture, or the `wp` namespace for a
    /// shape / group / graphic frame).
    pub fn new(uri: &str, payload: impl Into<Fragment>) -> Self {
        Self {
            data: GraphicDataContent::new(uri, payload),
        }
    }
    /// The `uri` attribute of `a:graphicData`.
    pub fn uri(&self) -> &str {
        self.data.uri()
    }
    /// The verbatim `a:graphicData` payload.
    pub fn payload(&self) -> &Fragment {
        self.data.inner()
    }
    /// The verbatim `a:graphicData` inner element (single child, e.g.
    /// `<dpct:pic>`).
    pub fn inner(&self) -> &Fragment {
        self.data.inner()
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "graphic" {
            return Err(err(format!(
                "expected <graphic> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(ns.a) {
            return Err(err("<a:graphic> has unexpected namespace".to_string()));
        }
        let data = child(el, ns.a, "graphicData")
            .ok_or_else(|| err("<a:graphic>: missing <a:graphicData>"))?;
        Ok(Self {
            data: GraphicDataContent::build(&data, ns)?,
        })
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let mut e = a_el(doc, "graphic", ns);
        self.data.append_into(&mut e, doc, ns);
        parent.append_child(e).expect("a:graphic");
    }
}

/// The `a:graphicData` payload of an `a:graphic` element.
///
/// The `uri` attribute of `a:graphicData` and its entire inner XML (a single
/// child element: a `dpct:pic`, `wp:wsp`, `wp:wgp`,
/// `wp:graphicFrame`, `wp:wpc`, `wp:wpc`, or any other DrawingML graphical
/// object) are preserved verbatim as a [`Fragment`].
///
/// Any `a:graphicData` payload is supported — this crate is lossless here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicDataContent {
    uri: String,
    inner: Fragment,
}

impl GraphicDataContent {
    /// Construct a graphical object data from a `uri` and a verbatim
    /// inner `a:graphicData` payload (a single self-closing or single-child
    /// element, e.g. `<dpct:pic .../>` preserved as a fragment).
    pub fn new(uri: &str, inner: impl Into<Fragment>) -> Self {
        Self {
            uri: uri.to_string(),
            inner: inner.into(),
        }
    }
    /// The `uri` attribute.
    pub fn uri(&self) -> &str {
        &self.uri
    }
    /// The verbatim inner payload (a single root element, e.g. `<dpct:pic>`).
    pub fn inner(&self) -> &Fragment {
        &self.inner
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "graphicData" {
            return Err(err(format!(
                "expected <graphicData> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(ns.a) {
            return Err(err("<a:graphicData> has unexpected namespace".to_string()));
        }
        let uri = attr_req(el, ns.a, "uri", "<a:graphicData>")?;
        // The payload is exactly one child element (per the schema).
        // Preserve it verbatim as a fragment.
        let inner = el
            .first_element_child()
            .map(|e| Fragment::from_element(&e))
            .ok_or_else(|| err("<a:graphicData>: missing graphical object child"))?;
        Ok(Self { uri, inner })
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        let mut e = a_el(doc, "graphicData", ns);
        set_a(&mut e, "uri", ns.a, &self.uri);
        self.inner.append_into(&mut e);
        parent.append_child(e).expect("a:graphicData");
    }
}
