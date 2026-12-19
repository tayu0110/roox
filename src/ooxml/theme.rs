//! The DrawingML theme part (`a:theme`), stored as `xl/theme/theme1.xml` in
//! a SpreadsheetML package.
//!
//! A theme carries the colour scheme ([`ColorScheme`]), the font scheme
//! ([`FontScheme`]), and the format scheme ([`StyleMatrix`]) that the rest of
//! the package refers to by name — for example through a style's `theme`
//! attribute or a run's `w:asciiTheme`. The root element is `a:theme`, whose
//! content type is `a_CT_OfficeStyleSheet`:
//!
//! ```text
//! a:theme
//!   @name
//!   a:themeElements      a:CT_BaseStyles  (required)
//!   a:objectDefaults      (optional)
//!   a:extraClrSchemeLst   (optional)
//!   a:custClrLst          (optional)
//!   a:extLst              (optional)
//! ```
//!
//! A theme override (`a:themeOverride`) carries the same three schemes —
//! a colour scheme, a font scheme, and a format scheme — as overrides for
//! a single object. It is modelled by [`ThemeOverride`].
//!
//! # Namespaces
//!
//! DrawingML lives in its own namespace family, locked to the package
//! conformance class: a strict part uses the `purl.oclc.org` (OCFL)
//! namespaces, a transitional part the `schemas.openxmlformats.org` 2006
//! namespaces. [`Theme::with_conformance`] selects between them.
//!
//! # Reference
//! - ISO/IEC 29500-1:2021, Part 1, Clause 20 (DrawingML)

use anyxml::sax::XMLReader;
use anyxml::tree::{Document, Element as XmlElement, TreeBuildHandler};

use crate::ooxml::A_NS;
use crate::ooxml::A_NS_TRANSITIONAL;
use crate::ooxml::drawingml::{Color, Fragment, Ns};
use crate::ooxml::part_name::PartName;
use crate::ooxml::schema::validate_xml;
use crate::ooxml::{ConformanceClass, error::OOXMLPartError};

fn unsupported(what: impl Into<String>) -> OOXMLPartError {
    OOXMLPartError::UnsupportedContent(what.into())
}

/// The DrawingML namespace prefix used by the theme part.
const NS_PREFIX: &str = "a";

/// Read an optional attribute of the given local name, whatever its namespace.
///
/// The DrawingML schemas name attributes unqualified, so they normally carry no
/// namespace; the lookup is namespace-agnostic so that a foreign namespace can
/// not defeat it.
fn attr(el: &XmlElement, local: &str) -> Option<String> {
    el.attributes()
        .find(|a| a.local_name().as_ref() == local)
        .map(|a| a.value().to_string())
}

/// Read a required attribute of the given local name.
fn attr_required(el: &XmlElement, local: &str) -> Result<String, OOXMLPartError> {
    attr(el, local)
        .ok_or_else(|| unsupported(format!("missing {local} attribute on {}", el.local_name())))
}

/// Create a child element in the DrawingML namespace.
fn a_el(doc: &Document, local: &str, ns: &str) -> XmlElement {
    doc.create_element(format!("{NS_PREFIX}:{local}").as_str(), Some(ns.into()))
        .expect("DrawingML element")
}

/// Set an unqualified attribute on an element.
fn set_attr(el: &mut XmlElement, local: &str, value: &str) {
    el.set_attribute(local, None, Some(value))
        .expect("attribute");
}

/// Set an unqualified attribute from an optional value.
fn set_opt_attr(el: &mut XmlElement, local: &str, value: Option<&str>) {
    if let Some(v) = value {
        set_attr(el, local, v);
    }
}

/// The first child element with the given local name in the DrawingML
/// namespace, if any.
fn child(el: &XmlElement, ns: &str, local: &str) -> Option<XmlElement> {
    let mut cursor = el.first_element_child();
    while let Some(c) = cursor {
        if c.local_name().as_ref() == local && c.namespace_name().as_deref() == Some(ns) {
            return Some(c);
        }
        cursor = c.next_element_sibling();
    }
    None
}

/// Every child element with the given local name in the DrawingML namespace.
fn children(el: &XmlElement, ns: &str, local: &str) -> Vec<XmlElement> {
    let mut out = Vec::new();
    let mut cursor = el.first_element_child();
    while let Some(c) = cursor {
        cursor = c.next_element_sibling();
        if c.local_name().as_ref() == local && c.namespace_name().as_deref() == Some(ns) {
            out.push(c);
        }
    }
    out
}

/// Every element child of an element, in declaration order.
fn element_children(el: &XmlElement) -> Vec<XmlElement> {
    let mut out = Vec::new();
    let mut cursor = el.first_element_child();
    while let Some(c) = cursor {
        cursor = c.next_element_sibling();
        out.push(c);
    }
    out
}

/// Reject an element that is not in the expected DrawingML namespace.
fn check_ns(el: &XmlElement, expected_ns: &str) -> Result<(), OOXMLPartError> {
    if el.namespace_name().as_deref() != Some(expected_ns) {
        return Err(unsupported(format!(
            "<{}> is in {:?} but the DrawingML namespace is {expected_ns}",
            el.local_name(),
            el.namespace_name().as_deref()
        )));
    }
    Ok(())
}

/// A DrawingML theme (`a:theme`), stored as `xl/theme/theme1.xml`.
///
/// The schema places an `a:extLst` child at three different levels (the theme
/// itself, the colour scheme, the font scheme, and the base styles). All are
/// preserved as opaque [`String`] values so that nothing is lost; see
/// [`Theme::ext_lst`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    conformance: ConformanceClass,
    name: Option<String>,
    theme_elements: Option<ThemeElements>,
    object_defaults: Option<ObjectStyleDefaults>,
    extra_clr_scheme_lst: Vec<ExtraClrScheme>,
    cust_clr_lst: Vec<CustomColor>,
    ext_lst: Option<String>,
}

impl Theme {
    /// Create an empty theme with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            name: None,
            theme_elements: None,
            object_defaults: None,
            extra_clr_scheme_lst: Vec::new(),
            cust_clr_lst: Vec::new(),
            ext_lst: None,
        }
    }

    /// The conformance class this theme targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, conformance: ConformanceClass) {
        self.conformance = conformance;
    }

    /// The theme's `name` attribute.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Set the theme's `name` attribute, or `None` to clear.
    pub fn set_name(&mut self, v: Option<impl Into<String>>) {
        self.name = v.map(Into::into);
    }

    /// The `a:themeElements` child, which carries the colour, font, and format
    /// schemes. The schema requires it, so it is only absent on a theme that
    /// has not been built yet.
    pub fn theme_elements(&self) -> Option<&ThemeElements> {
        self.theme_elements.as_ref()
    }

    /// The `a:themeElements` child, mutably.
    pub fn theme_elements_mut(&mut self) -> &mut ThemeElements {
        self.theme_elements.get_or_insert_with(ThemeElements::new)
    }

    /// The `a:objectDefaults` child of the theme root, if present.
    pub fn object_defaults(&self) -> Option<&ObjectStyleDefaults> {
        self.object_defaults.as_ref()
    }

    /// Set the `a:objectDefaults` child of the theme root, or `None` to clear.
    pub fn set_object_defaults(&mut self, v: Option<ObjectStyleDefaults>) {
        self.object_defaults = v;
    }

    /// The `a:objectDefaults` child of the theme root, mutably.
    pub fn object_defaults_mut(&mut self) -> &mut ObjectStyleDefaults {
        self.object_defaults
            .get_or_insert_with(ObjectStyleDefaults::new)
    }

    /// The `a:extraClrSchemeLst` child of the theme root, in declaration
    /// order.
    pub fn extra_clr_scheme_lst(&self) -> &[ExtraClrScheme] {
        &self.extra_clr_scheme_lst
    }

    /// The `a:extraClrSchemeLst` child of the theme root, mutably.
    pub fn extra_clr_scheme_lst_mut(&mut self) -> &mut Vec<ExtraClrScheme> {
        &mut self.extra_clr_scheme_lst
    }

    /// Append an extra colour scheme.
    pub fn push_extra_clr_scheme(&mut self, v: ExtraClrScheme) {
        self.extra_clr_scheme_lst.push(v);
    }

    /// The `a:custClrLst` child of the theme root, in declaration order.
    pub fn cust_clr_lst(&self) -> &[CustomColor] {
        &self.cust_clr_lst
    }

    /// The `a:custClrLst` child of the theme root, mutably.
    pub fn cust_clr_lst_mut(&mut self) -> &mut Vec<CustomColor> {
        &mut self.cust_clr_lst
    }

    /// Append a custom colour.
    pub fn push_cust_clr(&mut self, v: CustomColor) {
        self.cust_clr_lst.push(v);
    }

    /// The `a:extLst` child of the theme root, as an opaque XML string.
    pub fn ext_lst(&self) -> Option<&str> {
        self.ext_lst.as_deref()
    }

    /// Set the `a:extLst` child of the theme root, or `None` to clear.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<String>>) {
        self.ext_lst = v.map(Into::into);
    }

    /// Whether this theme carries any content at all.
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.theme_elements.is_none()
            && self.object_defaults.is_none()
            && self.extra_clr_scheme_lst.is_empty()
            && self.cust_clr_lst.is_empty()
            && self.ext_lst.is_none()
    }

    /// The DrawingML namespace URI this theme writes.
    fn ns(&self) -> &'static str {
        match self.conformance {
            ConformanceClass::Strict => A_NS,
            ConformanceClass::Transitional => A_NS_TRANSITIONAL,
        }
    }

    /// Read a theme from an XML string, validating it against the schema for
    /// the given conformance class.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML does not validate.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        crate::ooxml::with_large_stack(move || {
            let root = validate_xml(PartName::DrawingMLTheme, conformance, xml)?;
            Self::build(&root, conformance)
        })
    }

    /// Read a theme from an XML string without validating it.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML is not well-formed or has no
    /// document element.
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
        let ns = Self::ns_of(conformance);
        check_ns(root, ns)?;
        let name = attr(root, "name");
        let theme_elements = child(root, ns, "themeElements")
            .map(|el| ThemeElements::build(&el, conformance))
            .transpose()?;
        let object_defaults = child(root, ns, "objectDefaults")
            .map(|el| ObjectStyleDefaults::build(&el, conformance))
            .transpose()?;
        let extra_clr_scheme_lst = if let Some(list) = child(root, ns, "extraClrSchemeLst") {
            children(&list, ns, "extraClrScheme")
                .into_iter()
                .map(|el| ExtraClrScheme::build(&el, conformance))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            Vec::new()
        };
        let cust_clr_lst = if let Some(list) = child(root, ns, "custClrLst") {
            children(&list, ns, "custClr")
                .into_iter()
                .map(|el| CustomColor::build(&el, conformance))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            Vec::new()
        };
        let ext_lst = child(root, ns, "extLst").map(|el| capture_fragment(el, ns));
        Ok(Self {
            conformance,
            name,
            theme_elements,
            object_defaults,
            extra_clr_scheme_lst,
            cust_clr_lst,
            ext_lst,
        })
    }

    /// The DrawingML namespace URI for a conformance class.
    fn ns_of(conformance: ConformanceClass) -> &'static str {
        match conformance {
            ConformanceClass::Strict => A_NS,
            ConformanceClass::Transitional => A_NS_TRANSITIONAL,
        }
    }

    /// Serialize the theme to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = Document::new();
        let ns = self.ns();
        let mut root = a_el(&doc, "theme", ns);
        root.declare_namespace(Some(NS_PREFIX), ns)
            .expect("xmlns:a");
        set_opt_attr(&mut root, "name", self.name.as_deref());
        if let Some(v) = &self.theme_elements {
            let mut el = a_el(&doc, "themeElements", ns);
            v.append_into(&mut el, &doc, ns);
            root.append_child(el).expect("append a:themeElements");
        }
        if let Some(v) = &self.object_defaults {
            let mut el = a_el(&doc, "objectDefaults", ns);
            v.append_into(&mut el, &doc, ns);
            root.append_child(el).expect("append a:objectDefaults");
        }
        if !self.extra_clr_scheme_lst.is_empty() {
            let mut el = a_el(&doc, "extraClrSchemeLst", ns);
            for scheme in &self.extra_clr_scheme_lst {
                scheme.append_into(&mut el, &doc, ns);
            }
            root.append_child(el).expect("append a:extraClrSchemeLst");
        }
        if !self.cust_clr_lst.is_empty() {
            let mut el = a_el(&doc, "custClrLst", ns);
            for color in &self.cust_clr_lst {
                color.append_into(&mut el, &doc, ns);
            }
            root.append_child(el).expect("append a:custClrLst");
        }
        if let Some(raw) = &self.ext_lst {
            root.append_child(parse_fragment(raw))
                .expect("append a:extLst");
        }
        doc.append_child(root).expect("append a:theme");
        doc.to_string()
    }
}

/// Serialize an element as a self-contained XML fragment.
///
/// The prefix binding on a freshly parsed element is implicit, so
/// `to_string` would omit the `xmlns:a` declaration and the fragment could
/// not be parsed back on its own. Declaring the prefix explicitly makes the
/// binding explicit and the fragment self-contained.
fn capture_fragment(mut el: XmlElement, ns: &str) -> String {
    el.declare_namespace(Some(NS_PREFIX), ns)
        .expect("explicit a: namespace");
    el.to_string()
}

/// Parse an opaque XML fragment into an element that can be appended to a
/// document.
fn parse_fragment(raw: &str) -> XmlElement {
    let mut reader = XMLReader::builder()
        .set_handler(TreeBuildHandler::default())
        .build();
    reader
        .parse_str(raw, None)
        .expect("extension list must be well-formed");
    reader
        .handler
        .document
        .document_element()
        .expect("extension list must have a document element")
}

/// The `a:themeElements` child of a theme (`a_CT_BaseStyles`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThemeElements {
    clr_scheme: Option<ColorScheme>,
    font_scheme: Option<FontScheme>,
    fmt_scheme: Option<StyleMatrix>,
    ext_lst: Option<String>,
}

impl ThemeElements {
    /// Create an empty theme elements container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The colour scheme (`a:clrScheme`). The schema requires it.
    pub fn clr_scheme(&self) -> Option<&ColorScheme> {
        self.clr_scheme.as_ref()
    }

    /// Set the colour scheme, or `None` to clear.
    pub fn set_clr_scheme(&mut self, v: Option<ColorScheme>) {
        self.clr_scheme = v;
    }

    /// The colour scheme, mutably.
    pub fn clr_scheme_mut(&mut self) -> &mut ColorScheme {
        self.clr_scheme
            .get_or_insert_with(|| ColorScheme::new(String::new()))
    }

    /// The font scheme (`a:fontScheme`). The schema requires it.
    pub fn font_scheme(&self) -> Option<&FontScheme> {
        self.font_scheme.as_ref()
    }

    /// Set the font scheme, or `None` to clear.
    pub fn set_font_scheme(&mut self, v: Option<FontScheme>) {
        self.font_scheme = v;
    }

    /// The font scheme, mutably.
    pub fn font_scheme_mut(&mut self) -> &mut FontScheme {
        self.font_scheme
            .get_or_insert_with(|| FontScheme::new(String::new()))
    }

    /// The format scheme (`a:fmtScheme`). The schema requires it.
    pub fn fmt_scheme(&self) -> Option<&StyleMatrix> {
        self.fmt_scheme.as_ref()
    }

    /// Set the format scheme, or `None` to clear.
    pub fn set_fmt_scheme(&mut self, v: Option<StyleMatrix>) {
        self.fmt_scheme = v;
    }

    /// The format scheme, mutably.
    pub fn fmt_scheme_mut(&mut self) -> &mut StyleMatrix {
        self.fmt_scheme
            .get_or_insert_with(|| StyleMatrix::new(String::new()))
    }

    /// The `a:extLst` child, as an opaque XML string.
    pub fn ext_lst(&self) -> Option<&str> {
        self.ext_lst.as_deref()
    }

    /// Set the `a:extLst` child, or `None` to clear.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<String>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let ns = a_ns_for(conformance);
        check_ns(el, ns)?;
        let clr_scheme = child(el, ns, "clrScheme")
            .map(|c| ColorScheme::build(&c, conformance))
            .transpose()?;
        let font_scheme = child(el, ns, "fontScheme")
            .map(|c| FontScheme::build(&c, conformance))
            .transpose()?;
        let fmt_scheme = child(el, ns, "fmtScheme")
            .map(|c| StyleMatrix::build(&c, conformance))
            .transpose()?;
        let ext_lst = child(el, ns, "extLst").map(|e| capture_fragment(e, ns));
        Ok(Self {
            clr_scheme,
            font_scheme,
            fmt_scheme,
            ext_lst,
        })
    }

    fn append_into(&self, el: &mut XmlElement, doc: &Document, ns: &str) {
        if let Some(v) = &self.clr_scheme {
            let mut child_el = a_el(doc, "clrScheme", ns);
            v.append_into(&mut child_el, doc, ns);
            el.append_child(child_el).expect("append a:clrScheme");
        }
        if let Some(v) = &self.font_scheme {
            let mut child_el = a_el(doc, "fontScheme", ns);
            v.append_into(&mut child_el, doc, ns);
            el.append_child(child_el).expect("append a:fontScheme");
        }
        if let Some(v) = &self.fmt_scheme {
            let mut child_el = a_el(doc, "fmtScheme", ns);
            v.append_into(&mut child_el, doc, ns);
            el.append_child(child_el).expect("append a:fmtScheme");
        }
        if let Some(raw) = &self.ext_lst {
            el.append_child(parse_fragment(raw))
                .expect("append a:extLst");
        }
    }
}

/// The colour scheme of a theme (`a:clrScheme`).
///
/// Every one of the twelve slots is required by the schema. Each slot holds a
/// [`Color`], so the scheme is modelled as a fixed set of named accessors
/// rather than a sequence.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ColorScheme {
    name: String,
    dk1: Option<crate::ooxml::drawingml::Color>,
    lt1: Option<crate::ooxml::drawingml::Color>,
    dk2: Option<crate::ooxml::drawingml::Color>,
    lt2: Option<crate::ooxml::drawingml::Color>,
    accent1: Option<crate::ooxml::drawingml::Color>,
    accent2: Option<crate::ooxml::drawingml::Color>,
    accent3: Option<crate::ooxml::drawingml::Color>,
    accent4: Option<crate::ooxml::drawingml::Color>,
    accent5: Option<crate::ooxml::drawingml::Color>,
    accent6: Option<crate::ooxml::drawingml::Color>,
    hlink: Option<crate::ooxml::drawingml::Color>,
    fol_hlink: Option<crate::ooxml::drawingml::Color>,
    ext_lst: Option<String>,
}

/// The twelve colour slots of an [`ColorScheme`], in schema order.
pub const COLOR_SLOTS: [&str; 12] = [
    "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
    "hlink", "folHlink",
];

impl ColorScheme {
    /// Create an empty colour scheme with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// The scheme's `name` attribute.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Set the scheme's `name` attribute.
    pub fn set_name(&mut self, v: impl Into<String>) {
        self.name = v.into();
    }

    /// The colour stored in the named slot, if any.
    ///
    /// `slot` is one of [`COLOR_SLOTS`].
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if `slot` is not a known slot name.
    pub fn slot(
        &self,
        slot: &str,
    ) -> Result<Option<&crate::ooxml::drawingml::Color>, OOXMLPartError> {
        match slot {
            "dk1" => Ok(self.dk1.as_ref()),
            "lt1" => Ok(self.lt1.as_ref()),
            "dk2" => Ok(self.dk2.as_ref()),
            "lt2" => Ok(self.lt2.as_ref()),
            "accent1" => Ok(self.accent1.as_ref()),
            "accent2" => Ok(self.accent2.as_ref()),
            "accent3" => Ok(self.accent3.as_ref()),
            "accent4" => Ok(self.accent4.as_ref()),
            "accent5" => Ok(self.accent5.as_ref()),
            "accent6" => Ok(self.accent6.as_ref()),
            "hlink" => Ok(self.hlink.as_ref()),
            "folHlink" => Ok(self.fol_hlink.as_ref()),
            other => Err(unsupported(format!("unknown colour slot <{other}>"))),
        }
    }

    /// Set the colour stored in the named slot.
    ///
    /// `slot` is one of [`COLOR_SLOTS`].
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if `slot` is not a known slot name.
    pub fn set_slot(
        &mut self,
        slot: &str,
        v: Option<crate::ooxml::drawingml::Color>,
    ) -> Result<(), OOXMLPartError> {
        match slot {
            "dk1" => self.dk1 = v,
            "lt1" => self.lt1 = v,
            "dk2" => self.dk2 = v,
            "lt2" => self.lt2 = v,
            "accent1" => self.accent1 = v,
            "accent2" => self.accent2 = v,
            "accent3" => self.accent3 = v,
            "accent4" => self.accent4 = v,
            "accent5" => self.accent5 = v,
            "accent6" => self.accent6 = v,
            "hlink" => self.hlink = v,
            "folHlink" => self.fol_hlink = v,
            other => return Err(unsupported(format!("unknown colour slot <{other}>"))),
        }
        Ok(())
    }

    /// The `a:extLst` child, as an opaque XML string.
    pub fn ext_lst(&self) -> Option<&str> {
        self.ext_lst.as_deref()
    }

    /// Set the `a:extLst` child, or `None` to clear.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<String>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        check_ns(el, a_ns_for(conformance))?;
        let name = attr_required(el, "name")?;
        let ns = a_ns_for(conformance);
        let mut scheme = Self::new(name);
        for slot in COLOR_SLOTS {
            if let Some(slot_el) = child(el, ns, slot)
                && let Some(color_el) = slot_el.first_element_child()
            {
                scheme.set_slot(
                    slot,
                    Some(Color::build(&color_el, &Ns::for_a(conformance))?),
                )?;
            }
        }
        if let Some(e) = child(el, ns, "extLst") {
            scheme.ext_lst = Some(capture_fragment(e, ns));
        }
        Ok(scheme)
    }

    fn append_into(&self, el: &mut XmlElement, doc: &Document, ns: &str) {
        set_attr(el, "name", &self.name);
        let n = Ns::for_a(if ns == A_NS {
            ConformanceClass::Strict
        } else {
            ConformanceClass::Transitional
        });
        for slot in COLOR_SLOTS {
            if let Some(c) = self.slot(slot).expect("known slot") {
                let mut child_el = a_el(doc, slot, ns);
                c.append_into(&mut child_el, doc, &n);
                el.append_child(child_el).expect("append colour slot");
            }
        }
        if let Some(raw) = &self.ext_lst {
            el.append_child(parse_fragment(raw))
                .expect("append a:extLst");
        }
    }
}

/// The `a:` namespace URI for a conformance class.
fn a_ns_for(conformance: ConformanceClass) -> &'static str {
    match conformance {
        ConformanceClass::Strict => A_NS,
        ConformanceClass::Transitional => A_NS_TRANSITIONAL,
    }
}

/// The font scheme of a theme (`a:fontScheme`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontScheme {
    name: String,
    major_font: Option<FontCollection>,
    minor_font: Option<FontCollection>,
    ext_lst: Option<String>,
}

impl FontScheme {
    /// Create an empty font scheme with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// The scheme's `name` attribute.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Set the scheme's `name` attribute.
    pub fn set_name(&mut self, v: impl Into<String>) {
        self.name = v.into();
    }

    /// The major (heading) font collection. The schema requires it.
    pub fn major_font(&self) -> Option<&FontCollection> {
        self.major_font.as_ref()
    }

    /// Set the major font collection, or `None` to clear.
    pub fn set_major_font(&mut self, v: Option<FontCollection>) {
        self.major_font = v;
    }

    /// The major font collection, mutably.
    pub fn major_font_mut(&mut self) -> &mut FontCollection {
        self.major_font.get_or_insert_with(FontCollection::new)
    }

    /// The minor (body) font collection. The schema requires it.
    pub fn minor_font(&self) -> Option<&FontCollection> {
        self.minor_font.as_ref()
    }

    /// Set the minor font collection, or `None` to clear.
    pub fn set_minor_font(&mut self, v: Option<FontCollection>) {
        self.minor_font = v;
    }

    /// The minor font collection, mutably.
    pub fn minor_font_mut(&mut self) -> &mut FontCollection {
        self.minor_font.get_or_insert_with(FontCollection::new)
    }

    /// The `a:extLst` child, as an opaque XML string.
    pub fn ext_lst(&self) -> Option<&str> {
        self.ext_lst.as_deref()
    }

    /// Set the `a:extLst` child, or `None` to clear.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<String>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let ns = a_ns_for(conformance);
        check_ns(el, ns)?;
        let name = attr_required(el, "name")?;
        let mut scheme = Self::new(name);
        if let Some(c) = child(el, ns, "majorFont") {
            scheme.major_font = Some(FontCollection::build(&c, conformance)?);
        }
        if let Some(c) = child(el, ns, "minorFont") {
            scheme.minor_font = Some(FontCollection::build(&c, conformance)?);
        }
        if let Some(e) = child(el, ns, "extLst") {
            scheme.ext_lst = Some(capture_fragment(e, ns));
        }
        Ok(scheme)
    }

    fn append_into(&self, el: &mut XmlElement, doc: &Document, ns: &str) {
        set_attr(el, "name", &self.name);
        if let Some(v) = &self.major_font {
            let mut child_el = a_el(doc, "majorFont", ns);
            v.append_into(&mut child_el, doc, ns);
            el.append_child(child_el).expect("append a:majorFont");
        }
        if let Some(v) = &self.minor_font {
            let mut child_el = a_el(doc, "minorFont", ns);
            v.append_into(&mut child_el, doc, ns);
            el.append_child(child_el).expect("append a:minorFont");
        }
        if let Some(raw) = &self.ext_lst {
            el.append_child(parse_fragment(raw))
                .expect("append a:extLst");
        }
    }
}

/// One font collection of a font scheme (`a:fontCollection`): the Latin,
/// East-Asian, and complex-script fonts, plus any supplemental fonts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontCollection {
    latin: Option<TextFont>,
    ea: Option<TextFont>,
    cs: Option<TextFont>,
    supplemental_fonts: Vec<SupplementalFont>,
    ext_lst: Option<String>,
}

impl FontCollection {
    /// Create an empty font collection.
    pub fn new() -> Self {
        Self::default()
    }

    /// The Latin font (`a:latin`). The schema requires it.
    pub fn latin(&self) -> Option<&TextFont> {
        self.latin.as_ref()
    }

    /// Set the Latin font, or `None` to clear.
    pub fn set_latin(&mut self, v: Option<TextFont>) {
        self.latin = v;
    }

    /// The Latin font, mutably.
    pub fn latin_mut(&mut self) -> &mut TextFont {
        self.latin
            .get_or_insert_with(|| TextFont::new(String::new()))
    }

    /// The East-Asian font (`a:ea`). The schema requires it.
    pub fn ea(&self) -> Option<&TextFont> {
        self.ea.as_ref()
    }

    /// Set the East-Asian font, or `None` to clear.
    pub fn set_ea(&mut self, v: Option<TextFont>) {
        self.ea = v;
    }

    /// The East-Asian font, mutably.
    pub fn ea_mut(&mut self) -> &mut TextFont {
        self.ea.get_or_insert_with(|| TextFont::new(String::new()))
    }

    /// The complex-script font (`a:cs`). The schema requires it.
    pub fn cs(&self) -> Option<&TextFont> {
        self.cs.as_ref()
    }

    /// Set the complex-script font, or `None` to clear.
    pub fn set_cs(&mut self, v: Option<TextFont>) {
        self.cs = v;
    }

    /// The complex-script font, mutably.
    pub fn cs_mut(&mut self) -> &mut TextFont {
        self.cs.get_or_insert_with(|| TextFont::new(String::new()))
    }

    /// The supplemental fonts, in declaration order.
    pub fn supplemental_fonts(&self) -> &[SupplementalFont] {
        &self.supplemental_fonts
    }

    /// The supplemental fonts, mutably.
    pub fn supplemental_fonts_mut(&mut self) -> &mut Vec<SupplementalFont> {
        &mut self.supplemental_fonts
    }

    /// Append a supplemental font.
    pub fn push_supplemental_font(&mut self, v: SupplementalFont) {
        self.supplemental_fonts.push(v);
    }

    /// The `a:extLst` child, as an opaque XML string.
    pub fn ext_lst(&self) -> Option<&str> {
        self.ext_lst.as_deref()
    }

    /// Set the `a:extLst` child, or `None` to clear.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<String>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let ns = a_ns_for(conformance);
        check_ns(el, ns)?;
        let mut collection = Self::new();
        if let Some(c) = child(el, ns, "latin") {
            collection.latin = Some(TextFont::build(&c, conformance)?);
        }
        if let Some(c) = child(el, ns, "ea") {
            collection.ea = Some(TextFont::build(&c, conformance)?);
        }
        if let Some(c) = child(el, ns, "cs") {
            collection.cs = Some(TextFont::build(&c, conformance)?);
        }
        collection.supplemental_fonts = children(el, ns, "font")
            .into_iter()
            .map(|e| SupplementalFont::build(&e, conformance))
            .collect::<Result<_, _>>()?;
        if let Some(e) = child(el, ns, "extLst") {
            collection.ext_lst = Some(capture_fragment(e, ns));
        }
        Ok(collection)
    }

    fn append_into(&self, el: &mut XmlElement, doc: &Document, ns: &str) {
        if let Some(v) = &self.latin {
            let mut child_el = a_el(doc, "latin", ns);
            v.append_into(&mut child_el, doc, ns);
            el.append_child(child_el).expect("append a:latin");
        }
        if let Some(v) = &self.ea {
            let mut child_el = a_el(doc, "ea", ns);
            v.append_into(&mut child_el, doc, ns);
            el.append_child(child_el).expect("append a:ea");
        }
        if let Some(v) = &self.cs {
            let mut child_el = a_el(doc, "cs", ns);
            v.append_into(&mut child_el, doc, ns);
            el.append_child(child_el).expect("append a:cs");
        }
        for v in &self.supplemental_fonts {
            let mut child_el = a_el(doc, "font", ns);
            v.append_into(&mut child_el);
            el.append_child(child_el).expect("append a:font");
        }
        if let Some(raw) = &self.ext_lst {
            el.append_child(parse_fragment(raw))
                .expect("append a:extLst");
        }
    }
}

/// One text font of a font collection (`a:fontCollection`'s children).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextFont {
    typeface: String,
    panose: Option<String>,
    pitch_family: Option<String>,
    charset: Option<String>,
}

impl TextFont {
    /// Create an empty text font with the given typeface.
    pub fn new(typeface: impl Into<String>) -> Self {
        Self {
            typeface: typeface.into(),
            ..Self::default()
        }
    }

    /// The font's `typeface` attribute.
    pub fn typeface(&self) -> &str {
        &self.typeface
    }

    /// Set the font's `typeface` attribute.
    pub fn set_typeface(&mut self, v: impl Into<String>) {
        self.typeface = v.into();
    }

    /// The font's `panose` attribute.
    pub fn panose(&self) -> Option<&str> {
        self.panose.as_deref()
    }

    /// Set the font's `panose` attribute, or `None` to clear.
    pub fn set_panose(&mut self, v: Option<impl Into<String>>) {
        self.panose = v.map(Into::into);
    }

    /// The font's `pitchFamily` attribute.
    pub fn pitch_family(&self) -> Option<&str> {
        self.pitch_family.as_deref()
    }

    /// Set the font's `pitchFamily` attribute, or `None` to clear.
    pub fn set_pitch_family(&mut self, v: Option<impl Into<String>>) {
        self.pitch_family = v.map(Into::into);
    }

    /// The font's `charset` attribute.
    pub fn charset(&self) -> Option<&str> {
        self.charset.as_deref()
    }

    /// Set the font's `charset` attribute, or `None` to clear.
    pub fn set_charset(&mut self, v: Option<impl Into<String>>) {
        self.charset = v.map(Into::into);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        check_ns(el, a_ns_for(conformance))?;
        Ok(Self {
            typeface: attr_required(el, "typeface")?,
            panose: attr(el, "panose"),
            pitch_family: attr(el, "pitchFamily"),
            charset: attr(el, "charset"),
        })
    }

    fn append_into(&self, el: &mut XmlElement, _doc: &Document, _ns: &str) {
        set_attr(el, "typeface", &self.typeface);
        set_opt_attr(el, "panose", self.panose.as_deref());
        set_opt_attr(el, "pitchFamily", self.pitch_family.as_deref());
        set_opt_attr(el, "charset", self.charset.as_deref());
    }
}

/// A supplemental font of a font collection (`a:font`), mapping a script to a
/// typeface.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SupplementalFont {
    script: String,
    typeface: String,
}

impl SupplementalFont {
    /// Create an empty supplemental font.
    pub fn new(script: impl Into<String>, typeface: impl Into<String>) -> Self {
        Self {
            script: script.into(),
            typeface: typeface.into(),
        }
    }

    /// The `script` attribute.
    pub fn script(&self) -> &str {
        &self.script
    }

    /// Set the `script` attribute.
    pub fn set_script(&mut self, v: impl Into<String>) {
        self.script = v.into();
    }

    /// The `typeface` attribute.
    pub fn typeface(&self) -> &str {
        &self.typeface
    }

    /// Set the `typeface` attribute.
    pub fn set_typeface(&mut self, v: impl Into<String>) {
        self.typeface = v.into();
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        check_ns(el, a_ns_for(conformance))?;
        Ok(Self {
            script: attr_required(el, "script")?,
            typeface: attr_required(el, "typeface")?,
        })
    }

    fn append_into(&self, el: &mut XmlElement) {
        set_attr(el, "script", &self.script);
        set_attr(el, "typeface", &self.typeface);
    }
}

/// One entry of a fill style list (`a_EG_FillProperties`).
///
/// The fill styles of a format scheme are typed: a solid fill is modelled as a
/// [`Color`], and the remaining fill kinds (gradient, blip, pattern, group) are
/// preserved verbatim as lossless [`Fragment`]s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FillStyle {
    /// `a:noFill` — no fill.
    No,
    /// `a:solidFill` — a uniform colour.
    Solid(Color),
    /// Any other fill kind, preserved verbatim.
    Other(Fragment),
}

impl FillStyle {
    /// Construct a no-fill style (`a:noFill`).
    pub fn no() -> Self {
        Self::No
    }

    /// Construct a solid fill (`a:solidFill`) with the given colour.
    pub fn solid(color: Color) -> Self {
        Self::Solid(color)
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        check_ns(el, ns.a)?;
        match el.local_name().as_ref() {
            "noFill" => Ok(Self::No),
            "solidFill" => match el.first_element_child() {
                Some(c) => Ok(Self::Solid(Color::build(&c, ns)?)),
                None => Ok(Self::Other(Fragment::from_element(el))),
            },
            _ => Ok(Self::Other(Fragment::from_element(el))),
        }
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &Ns) {
        match self {
            Self::No => parent
                .append_child(a_el(doc, "noFill", ns.a))
                .expect("a:noFill"),
            Self::Solid(color) => {
                let mut e = a_el(doc, "solidFill", ns.a);
                color.append_into(&mut e, doc, ns);
                parent.append_child(e).expect("a:solidFill");
            }
            Self::Other(fragment) => fragment.append_into(parent),
        }
    }
}

/// One entry of a line style list (`a:ln`), modelled as
/// [`a_CT_LineProperties`](dml-main.rnc:1748).
///
/// The line width, cap, compound, and alignment attributes are typed; the fill,
/// dash, join, end-cap, and extension children are preserved as opaque
/// fragments, because the theme style lists carry arbitrary line definitions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LineStyle {
    width: Option<String>,
    cap: Option<String>,
    cmpd: Option<String>,
    algn: Option<String>,
    fill: Option<String>,
    dash: Option<String>,
    join: Option<String>,
    head_end: Option<String>,
    tail_end: Option<String>,
    ext_lst: Option<String>,
}

impl LineStyle {
    /// Construct an empty line style (`a:ln`).
    pub fn new() -> Self {
        Self::default()
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        check_ns(el, ns.a)?;
        if el.local_name().as_ref() != "ln" {
            return Err(unsupported(format!(
                "expected <a:ln> but found <a:{}>",
                el.local_name()
            )));
        }
        Ok(Self {
            width: attr(el, "w"),
            cap: attr(el, "cap"),
            cmpd: attr(el, "cmpd"),
            algn: attr(el, "algn"),
            fill: child(el, ns.a, "solidFill")
                .or_else(|| child(el, ns.a, "noFill"))
                .or_else(|| child(el, ns.a, "gradFill"))
                .or_else(|| child(el, ns.a, "pattFill"))
                .map(|e| capture_fragment(e, ns.a)),
            dash: child(el, ns.a, "prstDash")
                .or_else(|| child(el, ns.a, "custDash"))
                .map(|e| capture_fragment(e, ns.a)),
            join: child(el, ns.a, "round")
                .or_else(|| child(el, ns.a, "bevel"))
                .or_else(|| child(el, ns.a, "miter"))
                .map(|e| capture_fragment(e, ns.a)),
            head_end: child(el, ns.a, "headEnd").map(|e| capture_fragment(e, ns.a)),
            tail_end: child(el, ns.a, "tailEnd").map(|e| capture_fragment(e, ns.a)),
            ext_lst: child(el, ns.a, "extLst").map(|e| capture_fragment(e, ns.a)),
        })
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &str) {
        let mut ln = a_el(doc, "ln", ns);
        set_opt_attr(&mut ln, "w", self.width.as_deref());
        set_opt_attr(&mut ln, "cap", self.cap.as_deref());
        set_opt_attr(&mut ln, "cmpd", self.cmpd.as_deref());
        set_opt_attr(&mut ln, "algn", self.algn.as_deref());
        for raw in [
            &self.fill,
            &self.dash,
            &self.join,
            &self.head_end,
            &self.tail_end,
        ]
        .into_iter()
        .flatten()
        {
            ln.append_child(parse_fragment(raw))
                .expect("append line child");
        }
        if let Some(raw) = &self.ext_lst {
            ln.append_child(parse_fragment(raw))
                .expect("append a:extLst");
        }
        parent.append_child(ln).expect("append a:ln");
    }
}

/// One entry of an effect style list (`a_CT_EffectStyleItem`).
///
/// The schema requires a non-empty effect-properties child
/// (`a:effectLst` or `a:effectDag`); the effect subtree is preserved verbatim
/// as a lossless [`Fragment`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EffectStyle {
    effects: Option<String>,
    scene3d: Option<String>,
    sp3d: Option<String>,
}

impl EffectStyle {
    /// Construct an empty effect style (`a:effectStyle`).
    pub fn new() -> Self {
        Self::default()
    }

    fn build(el: &XmlElement, ns: &Ns) -> Result<Self, OOXMLPartError> {
        check_ns(el, ns.a)?;
        if el.local_name().as_ref() != "effectStyle" {
            return Err(unsupported(format!(
                "expected <a:effectStyle> but found <a:{}>",
                el.local_name()
            )));
        }
        Ok(Self {
            effects: child(el, ns.a, "effectLst")
                .or_else(|| child(el, ns.a, "effectDag"))
                .map(|e| capture_fragment(e, ns.a)),
            scene3d: child(el, ns.a, "scene3d").map(|e| capture_fragment(e, ns.a)),
            sp3d: child(el, ns.a, "sp3d").map(|e| capture_fragment(e, ns.a)),
        })
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &str) {
        let mut style = a_el(doc, "effectStyle", ns);
        match &self.effects {
            Some(raw) => style
                .append_child(parse_fragment(raw))
                .expect("append effects"),
            None => style
                .append_child(a_el(doc, "effectLst", ns))
                .expect("append a:effectLst"),
        }
        if let Some(raw) = &self.scene3d {
            style
                .append_child(parse_fragment(raw))
                .expect("append a:scene3d");
        }
        if let Some(raw) = &self.sp3d {
            style
                .append_child(parse_fragment(raw))
                .expect("append a:sp3d");
        }
        parent.append_child(style).expect("append a:effectStyle");
    }
}

/// The format scheme of a theme (`a:fmtScheme`), modelled as a
/// [`StyleMatrix`](dml-main.rnc:93): three parallel lists of style
/// definitions.
///
/// The fill and background-fill lists are typed as sequences of [`FillStyle`],
/// the line list as a sequence of [`LineStyle`], and the effect list as a
/// sequence of [`EffectStyle`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StyleMatrix {
    name: Option<String>,
    fill_styles: Vec<FillStyle>,
    line_styles: Vec<LineStyle>,
    effect_styles: Vec<EffectStyle>,
    bg_fill_styles: Vec<FillStyle>,
    ext_lst: Option<String>,
}

impl StyleMatrix {
    /// Create an empty format scheme with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: Some(name.into()),
            ..Self::default()
        }
    }

    /// The scheme's `name` attribute, if set.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Set the scheme's `name` attribute, or `None` to clear.
    pub fn set_name(&mut self, v: Option<impl Into<String>>) {
        self.name = v.map(Into::into);
    }

    /// The fill style list (`a:fillStyleLst`), in declaration order.
    pub fn fill_styles(&self) -> &[FillStyle] {
        &self.fill_styles
    }

    /// The fill style list, mutably.
    pub fn fill_styles_mut(&mut self) -> &mut Vec<FillStyle> {
        &mut self.fill_styles
    }

    /// Append a fill style.
    pub fn push_fill_style(&mut self, v: FillStyle) {
        self.fill_styles.push(v);
    }

    /// The line style list (`a:lnStyleLst`), in declaration order.
    pub fn line_styles(&self) -> &[LineStyle] {
        &self.line_styles
    }

    /// The line style list, mutably.
    pub fn line_styles_mut(&mut self) -> &mut Vec<LineStyle> {
        &mut self.line_styles
    }

    /// Append a line style (`a:ln`).
    pub fn push_line_style(&mut self, v: LineStyle) {
        self.line_styles.push(v);
    }

    /// The effect style list (`a:effectStyleLst`), in declaration order.
    pub fn effect_styles(&self) -> &[EffectStyle] {
        &self.effect_styles
    }

    /// The effect style list, mutably.
    pub fn effect_styles_mut(&mut self) -> &mut Vec<EffectStyle> {
        &mut self.effect_styles
    }

    /// Append an effect style (`a:effectStyle`).
    pub fn push_effect_style(&mut self, v: EffectStyle) {
        self.effect_styles.push(v);
    }

    /// The background fill style list (`a:bgFillStyleLst`), in declaration
    /// order.
    pub fn bg_fill_styles(&self) -> &[FillStyle] {
        &self.bg_fill_styles
    }

    /// The background fill style list, mutably.
    pub fn bg_fill_styles_mut(&mut self) -> &mut Vec<FillStyle> {
        &mut self.bg_fill_styles
    }

    /// Append a background fill style.
    pub fn push_bg_fill_style(&mut self, v: FillStyle) {
        self.bg_fill_styles.push(v);
    }

    /// The `a:extLst` child, as an opaque XML string.
    pub fn ext_lst(&self) -> Option<&str> {
        self.ext_lst.as_deref()
    }

    /// Set the `a:extLst` child, or `None` to clear.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<String>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let ns_str = a_ns_for(conformance);
        let ns = Ns {
            a: ns_str,
            ..Ns::for_a(conformance)
        };
        check_ns(el, ns_str)?;
        let name = attr(el, "name");
        let mut matrix = Self {
            name,
            ..Self::default()
        };
        if let Some(list) = child(el, ns_str, "fillStyleLst") {
            matrix.fill_styles = element_children(&list)
                .into_iter()
                .map(|e| FillStyle::build(&e, &ns))
                .collect::<Result<Vec<_>, _>>()?;
        }
        if let Some(list) = child(el, ns_str, "lnStyleLst") {
            matrix.line_styles = element_children(&list)
                .into_iter()
                .map(|e| LineStyle::build(&e, &ns))
                .collect::<Result<Vec<_>, _>>()?;
        }
        if let Some(list) = child(el, ns_str, "effectStyleLst") {
            matrix.effect_styles = element_children(&list)
                .into_iter()
                .map(|e| EffectStyle::build(&e, &ns))
                .collect::<Result<Vec<_>, _>>()?;
        }
        if let Some(list) = child(el, ns_str, "bgFillStyleLst") {
            matrix.bg_fill_styles = element_children(&list)
                .into_iter()
                .map(|e| FillStyle::build(&e, &ns))
                .collect::<Result<Vec<_>, _>>()?;
        }
        if let Some(e) = child(el, ns_str, "extLst") {
            matrix.ext_lst = Some(capture_fragment(e, ns_str));
        }
        Ok(matrix)
    }

    fn append_into(&self, el: &mut XmlElement, doc: &Document, ns: &str) {
        set_opt_attr(el, "name", self.name.as_deref());
        let n = Ns::for_a(if ns == A_NS {
            ConformanceClass::Strict
        } else {
            ConformanceClass::Transitional
        });
        {
            let mut list = a_el(doc, "fillStyleLst", ns);
            for style in &self.fill_styles {
                style.append_into(&mut list, doc, &n);
            }
            el.append_child(list).expect("append fill style list");
        }
        {
            let mut list = a_el(doc, "lnStyleLst", ns);
            for style in &self.line_styles {
                style.append_into(&mut list, doc, ns);
            }
            el.append_child(list).expect("append line style list");
        }
        {
            let mut list = a_el(doc, "effectStyleLst", ns);
            for style in &self.effect_styles {
                style.append_into(&mut list, doc, ns);
            }
            el.append_child(list).expect("append effect style list");
        }
        {
            let mut list = a_el(doc, "bgFillStyleLst", ns);
            for style in &self.bg_fill_styles {
                style.append_into(&mut list, doc, &n);
            }
            el.append_child(list)
                .expect("append background fill style list");
        }
        if let Some(raw) = &self.ext_lst {
            el.append_child(parse_fragment(raw))
                .expect("append a:extLst");
        }
    }
}

/// A custom colour (`a_CT_CustomColor`) of the theme root's `a:custClrLst`.
///
/// Each entry carries an optional `name` attribute and a [`Color`] choice.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CustomColor {
    name: Option<String>,
    color: Option<Color>,
}

impl CustomColor {
    /// Create an empty custom colour.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a custom colour with the given name and colour.
    pub fn with(name: impl Into<String>, color: Color) -> Self {
        Self {
            name: Some(name.into()),
            color: Some(color),
        }
    }

    /// The colour's `name` attribute, if set.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Set the colour's `name` attribute, or `None` to clear.
    pub fn set_name(&mut self, v: Option<impl Into<String>>) {
        self.name = v.map(Into::into);
    }

    /// The colour choice, if set.
    pub fn color(&self) -> Option<&Color> {
        self.color.as_ref()
    }

    /// Set the colour choice, or `None` to clear.
    pub fn set_color(&mut self, v: Option<Color>) {
        self.color = v;
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let ns = a_ns_for(conformance);
        check_ns(el, ns)?;
        if el.local_name().as_ref() != "custClr" {
            return Err(unsupported(format!(
                "expected <a:custClr> but found <a:{}>",
                el.local_name()
            )));
        }
        let name = attr(el, "name");
        let color = el
            .first_element_child()
            .filter(|c| c.namespace_name().as_deref() == Some(ns))
            .map(|c| Color::build(&c, &Ns::for_a(conformance)))
            .transpose()?;
        Ok(Self { name, color })
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &str) {
        let mut el = a_el(doc, "custClr", ns);
        set_opt_attr(&mut el, "name", self.name.as_deref());
        if let Some(c) = &self.color {
            let n = Ns::for_a(if ns == A_NS {
                ConformanceClass::Strict
            } else {
                ConformanceClass::Transitional
            });
            c.append_into(&mut el, doc, &n);
        }
        parent.append_child(el).expect("append a:custClr");
    }
}

/// An extra colour scheme (`a_CT_ColorSchemeAndMapping`) of the theme root's
/// `a:extraClrSchemeLst`.
///
/// Each entry carries a [`ColorScheme`] and an optional colour mapping.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExtraClrScheme {
    clr_scheme: Option<ColorScheme>,
    clr_map: Option<String>,
}

impl ExtraClrScheme {
    /// Create an empty extra colour scheme.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an extra colour scheme with the given colour scheme.
    pub fn with(clr_scheme: ColorScheme) -> Self {
        Self {
            clr_scheme: Some(clr_scheme),
            clr_map: None,
        }
    }

    /// The colour scheme, if set.
    pub fn clr_scheme(&self) -> Option<&ColorScheme> {
        self.clr_scheme.as_ref()
    }

    /// Set the colour scheme, or `None` to clear.
    pub fn set_clr_scheme(&mut self, v: Option<ColorScheme>) {
        self.clr_scheme = v;
    }

    /// The colour mapping (`a:clrMap`), as an opaque XML string, if set.
    pub fn clr_map(&self) -> Option<&str> {
        self.clr_map.as_deref()
    }

    /// Set the colour mapping, or `None` to clear.
    pub fn set_clr_map(&mut self, v: Option<impl Into<String>>) {
        self.clr_map = v.map(Into::into);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let ns = a_ns_for(conformance);
        check_ns(el, ns)?;
        if el.local_name().as_ref() != "extraClrScheme" {
            return Err(unsupported(format!(
                "expected <a:extraClrScheme> but found <a:{}>",
                el.local_name()
            )));
        }
        let clr_scheme = child(el, ns, "clrScheme")
            .map(|c| ColorScheme::build(&c, conformance))
            .transpose()?;
        let clr_map = child(el, ns, "clrMap").map(|e| capture_fragment(e, ns));
        Ok(Self {
            clr_scheme,
            clr_map,
        })
    }

    fn append_into(&self, parent: &mut XmlElement, doc: &Document, ns: &str) {
        let mut el = a_el(doc, "extraClrScheme", ns);
        if let Some(scheme) = &self.clr_scheme {
            let mut scheme_el = a_el(doc, "clrScheme", ns);
            scheme.append_into(&mut scheme_el, doc, ns);
            el.append_child(scheme_el).expect("append a:clrScheme");
        }
        if let Some(raw) = &self.clr_map {
            el.append_child(parse_fragment(raw))
                .expect("append a:clrMap");
        }
        parent.append_child(el).expect("append a:extraClrScheme");
    }
}

/// The `a:objectDefaults` child of the theme root (`a_CT_ObjectStyleDefaults`).
///
/// The three default shape definitions (`a:spDef`, `a:lnDef`, `a:txDef`) are
/// preserved verbatim as lossless [`Fragment`]s, because they carry arbitrary
/// shape, text-body, and list-style definitions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ObjectStyleDefaults {
    sp_def: Option<String>,
    ln_def: Option<String>,
    tx_def: Option<String>,
    ext_lst: Option<String>,
}

impl ObjectStyleDefaults {
    /// Create an empty object style defaults container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `a:spDef` child, as an opaque XML string, if set.
    pub fn sp_def(&self) -> Option<&str> {
        self.sp_def.as_deref()
    }

    /// Set the `a:spDef` child, or `None` to clear.
    pub fn set_sp_def(&mut self, v: Option<impl Into<String>>) {
        self.sp_def = v.map(Into::into);
    }

    /// The `a:lnDef` child, as an opaque XML string, if set.
    pub fn ln_def(&self) -> Option<&str> {
        self.ln_def.as_deref()
    }

    /// Set the `a:lnDef` child, or `None` to clear.
    pub fn set_ln_def(&mut self, v: Option<impl Into<String>>) {
        self.ln_def = v.map(Into::into);
    }

    /// The `a:txDef` child, as an opaque XML string, if set.
    pub fn tx_def(&self) -> Option<&str> {
        self.tx_def.as_deref()
    }

    /// Set the `a:txDef` child, or `None` to clear.
    pub fn set_tx_def(&mut self, v: Option<impl Into<String>>) {
        self.tx_def = v.map(Into::into);
    }

    /// The `a:extLst` child, as an opaque XML string, if set.
    pub fn ext_lst(&self) -> Option<&str> {
        self.ext_lst.as_deref()
    }

    /// Set the `a:extLst` child, or `None` to clear.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<String>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let ns = a_ns_for(conformance);
        check_ns(el, ns)?;
        if el.local_name().as_ref() != "objectDefaults" {
            return Err(unsupported(format!(
                "expected <a:objectDefaults> but found <a:{}>",
                el.local_name()
            )));
        }
        let sp_def = child(el, ns, "spDef").map(|e| capture_fragment(e, ns));
        let ln_def = child(el, ns, "lnDef").map(|e| capture_fragment(e, ns));
        let tx_def = child(el, ns, "txDef").map(|e| capture_fragment(e, ns));
        let ext_lst = child(el, ns, "extLst").map(|e| capture_fragment(e, ns));
        Ok(Self {
            sp_def,
            ln_def,
            tx_def,
            ext_lst,
        })
    }

    fn append_into(&self, parent: &mut XmlElement, _doc: &Document, _ns: &str) {
        for raw in [&self.sp_def, &self.ln_def, &self.tx_def]
            .into_iter()
            .flatten()
        {
            parent
                .append_child(parse_fragment(raw))
                .expect("append object default");
        }
        if let Some(raw) = &self.ext_lst {
            parent
                .append_child(parse_fragment(raw))
                .expect("append a:extLst");
        }
    }
}

/// A DrawingML theme override (`a:themeOverride`).
///
/// An override carries the colour scheme, the font scheme, and the format
/// scheme (`a:CT_BaseStylesOverride`) that replace the corresponding schemes
/// of the package's theme for a single object, such as a table. The content
/// model is `DrawingML_Theme_Override.rnc`:
///
/// ```text
/// a:themeOverride
///   a:clrScheme     (optional)
///   a:fontScheme    (optional)
///   a:fmtScheme     (optional)
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeOverride {
    conformance: ConformanceClass,
    clr_scheme: Option<ColorScheme>,
    font_scheme: Option<FontScheme>,
    fmt_scheme: Option<StyleMatrix>,
}

impl Default for ThemeOverride {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl ThemeOverride {
    /// Create an empty theme override with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            clr_scheme: None,
            font_scheme: None,
            fmt_scheme: None,
        }
    }

    /// The conformance class this override targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, conformance: ConformanceClass) {
        self.conformance = conformance;
    }

    /// Whether this override carries any scheme at all.
    pub fn is_empty(&self) -> bool {
        self.clr_scheme.is_none() && self.font_scheme.is_none() && self.fmt_scheme.is_none()
    }

    /// The colour scheme override (`a:clrScheme`).
    pub fn clr_scheme(&self) -> Option<&ColorScheme> {
        self.clr_scheme.as_ref()
    }

    /// Set the colour scheme override, or `None` to clear.
    pub fn set_clr_scheme(&mut self, v: Option<ColorScheme>) {
        self.clr_scheme = v;
    }

    /// The colour scheme override, mutably.
    pub fn clr_scheme_mut(&mut self) -> &mut ColorScheme {
        self.clr_scheme
            .get_or_insert_with(|| ColorScheme::new(String::new()))
    }

    /// The font scheme override (`a:fontScheme`).
    pub fn font_scheme(&self) -> Option<&FontScheme> {
        self.font_scheme.as_ref()
    }

    /// Set the font scheme override, or `None` to clear.
    pub fn set_font_scheme(&mut self, v: Option<FontScheme>) {
        self.font_scheme = v;
    }

    /// The font scheme override, mutably.
    pub fn font_scheme_mut(&mut self) -> &mut FontScheme {
        self.font_scheme
            .get_or_insert_with(|| FontScheme::new(String::new()))
    }

    /// The format scheme override (`a:fmtScheme`).
    pub fn fmt_scheme(&self) -> Option<&StyleMatrix> {
        self.fmt_scheme.as_ref()
    }

    /// Set the format scheme override, or `None` to clear.
    pub fn set_fmt_scheme(&mut self, v: Option<StyleMatrix>) {
        self.fmt_scheme = v;
    }

    /// The format scheme override, mutably.
    pub fn fmt_scheme_mut(&mut self) -> &mut StyleMatrix {
        self.fmt_scheme
            .get_or_insert_with(|| StyleMatrix::new(String::new()))
    }

    /// The DrawingML namespace URI this override writes.
    fn ns(&self) -> &'static str {
        a_ns_for(self.conformance)
    }

    /// Read a theme override from an XML string, validating it against the
    /// schema for the given conformance class.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML does not validate.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        crate::ooxml::with_large_stack(move || {
            let root = validate_xml(PartName::DrawingMLThemeOverride, conformance, xml)?;
            Self::build(&root, conformance)
        })
    }

    fn build(root: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let ns = a_ns_for(conformance);
        check_ns(root, ns)?;
        if root.local_name().as_ref() != "themeOverride" {
            return Err(unsupported(format!(
                "expected <a:themeOverride> but found <a:{}>",
                root.local_name()
            )));
        }
        let clr_scheme = child(root, ns, "clrScheme")
            .map(|el| ColorScheme::build(&el, conformance))
            .transpose()?;
        let font_scheme = child(root, ns, "fontScheme")
            .map(|el| FontScheme::build(&el, conformance))
            .transpose()?;
        let fmt_scheme = child(root, ns, "fmtScheme")
            .map(|el| StyleMatrix::build(&el, conformance))
            .transpose()?;
        Ok(Self {
            conformance,
            clr_scheme,
            font_scheme,
            fmt_scheme,
        })
    }

    /// Serialize the theme override to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = Document::new();
        let ns = self.ns();
        let mut root = a_el(&doc, "themeOverride", ns);
        root.declare_namespace(Some(NS_PREFIX), ns)
            .expect("xmlns:a");
        if let Some(v) = &self.clr_scheme {
            let mut el = a_el(&doc, "clrScheme", ns);
            v.append_into(&mut el, &doc, ns);
            root.append_child(el).expect("append a:clrScheme");
        }
        if let Some(v) = &self.font_scheme {
            let mut el = a_el(&doc, "fontScheme", ns);
            v.append_into(&mut el, &doc, ns);
            root.append_child(el).expect("append a:fontScheme");
        }
        if let Some(v) = &self.fmt_scheme {
            let mut el = a_el(&doc, "fmtScheme", ns);
            v.append_into(&mut el, &doc, ns);
            root.append_child(el).expect("append a:fmtScheme");
        }
        doc.append_child(root).expect("append a:themeOverride");
        doc.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRICT_NS: &str = "http://purl.oclc.org/ooxml/drawingml/main";
    const TRANSITIONAL_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

    fn minimal_theme_xml(ns: &str) -> String {
        format!(
            concat!(
                "<a:theme xmlns:a=\"{ns}\" name=\"Office\">",
                "<a:themeElements>",
                "<a:clrScheme name=\"Office\">",
                "<a:dk1><a:sysClr val=\"windowText\" lastClr=\"000000\"/></a:dk1>",
                "<a:lt1><a:sysClr val=\"window\" lastClr=\"FFFFFF\"/></a:lt1>",
                "<a:dk2><a:srgbClr val=\"1F497D\"/></a:dk2>",
                "<a:lt2><a:srgbClr val=\"EEECE1\"/></a:lt2>",
                "<a:accent1><a:srgbClr val=\"4F81BD\"/></a:accent1>",
                "<a:accent2><a:srgbClr val=\"C0504D\"/></a:accent2>",
                "<a:accent3><a:srgbClr val=\"9BBB59\"/></a:accent3>",
                "<a:accent4><a:srgbClr val=\"8064A2\"/></a:accent4>",
                "<a:accent5><a:srgbClr val=\"4BACC6\"/></a:accent5>",
                "<a:accent6><a:srgbClr val=\"F79646\"/></a:accent6>",
                "<a:hlink><a:srgbClr val=\"0000FF\"/></a:hlink>",
                "<a:folHlink><a:srgbClr val=\"800080\"/></a:folHlink>",
                "</a:clrScheme>",
                "<a:fontScheme name=\"Office\">",
                "<a:majorFont>",
                "<a:latin typeface=\"Cambria\"/>",
                "<a:ea typeface=\"\"/>",
                "<a:cs typeface=\"\"/>",
                "</a:majorFont>",
                "<a:minorFont>",
                "<a:latin typeface=\"Calibri\"/>",
                "<a:ea typeface=\"\"/>",
                "<a:cs typeface=\"\"/>",
                "</a:minorFont>",
                "</a:fontScheme>",
                "<a:fmtScheme name=\"Office\">",
                "<a:fillStyleLst>",
                "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>",
                "</a:fillStyleLst>",
                "<a:lnStyleLst>",
                "<a:ln w=\"9525\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>",
                "</a:lnStyleLst>",
                "<a:effectStyleLst>",
                "<a:effectStyle><a:effectLst/></a:effectStyle>",
                "</a:effectStyleLst>",
                "<a:bgFillStyleLst>",
                "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>",
                "</a:bgFillStyleLst>",
                "</a:fmtScheme>",
                "</a:themeElements>",
                "</a:theme>",
            ),
            ns = ns,
        )
    }

    #[test]
    fn parse_minimal_theme_strict() {
        let theme = Theme::from_xml(&minimal_theme_xml(STRICT_NS), ConformanceClass::Strict)
            .expect("strict theme must parse");
        assert_eq!(theme.conformance(), ConformanceClass::Strict);
        assert_eq!(theme.name(), Some("Office"));
        let elements = theme.theme_elements().expect("themeElements");
        let clr_scheme = elements.clr_scheme().expect("clrScheme");
        assert_eq!(clr_scheme.name(), "Office");
        assert_eq!(
            clr_scheme
                .slot("accent1")
                .expect("known slot")
                .map(|c| c.kind()),
            Some("srgbClr")
        );
        let font_scheme = elements.font_scheme().expect("fontScheme");
        assert_eq!(font_scheme.name(), "Office");
        assert_eq!(
            font_scheme
                .major_font()
                .expect("majorFont")
                .latin()
                .expect("latin")
                .typeface(),
            "Cambria"
        );
        assert_eq!(
            font_scheme
                .minor_font()
                .expect("minorFont")
                .latin()
                .expect("latin")
                .typeface(),
            "Calibri"
        );
        let fmt_scheme = elements.fmt_scheme().expect("fmtScheme");
        assert_eq!(fmt_scheme.name(), Some("Office"));
        assert_eq!(fmt_scheme.fill_styles().len(), 1);
        assert_eq!(fmt_scheme.line_styles().len(), 1);
        assert_eq!(fmt_scheme.effect_styles().len(), 1);
        assert_eq!(fmt_scheme.bg_fill_styles().len(), 1);
    }

    #[test]
    fn parse_minimal_theme_transitional() {
        let theme = Theme::from_xml(
            &minimal_theme_xml(TRANSITIONAL_NS),
            ConformanceClass::Transitional,
        )
        .expect("transitional theme must parse");
        assert_eq!(theme.conformance(), ConformanceClass::Transitional);
        let elements = theme.theme_elements().expect("themeElements");
        assert!(elements.clr_scheme().is_some());
        assert!(elements.font_scheme().is_some());
        assert!(elements.fmt_scheme().is_some());
    }

    #[test]
    fn wrong_root_is_rejected() {
        let xml = format!("<a:totallyBogus xmlns:a=\"{STRICT_NS}\"/>");
        assert!(Theme::from_xml(&xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_minimal_theme_strict() {
        let theme = Theme::from_xml(&minimal_theme_xml(STRICT_NS), ConformanceClass::Strict)
            .expect("strict theme must parse");
        let xml = theme.to_xml();
        assert!(xml.contains("<a:themeElements"), "xml: {xml}");
        assert!(xml.contains("xmlns:a=\""), "xml: {xml}");
        let reparsed =
            Theme::from_xml(&xml, ConformanceClass::Strict).expect("round trip must validate");
        assert_eq!(reparsed.name(), Some("Office"));
        let clr_scheme = reparsed
            .theme_elements()
            .expect("themeElements")
            .clr_scheme()
            .expect("clrScheme");
        assert_eq!(
            clr_scheme
                .slot("hlink")
                .expect("known slot")
                .and_then(|c| c.attribute("val")),
            Some("0000FF")
        );
    }

    #[test]
    fn round_trip_minimal_theme_transitional() {
        let theme = Theme::from_xml(
            &minimal_theme_xml(TRANSITIONAL_NS),
            ConformanceClass::Transitional,
        )
        .expect("transitional theme must parse");
        let xml = theme.to_xml();
        let reparsed = Theme::from_xml(&xml, ConformanceClass::Transitional)
            .expect("round trip must validate");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
        assert_eq!(
            reparsed
                .theme_elements()
                .expect("themeElements")
                .font_scheme()
                .expect("fontScheme")
                .minor_font()
                .expect("minorFont")
                .latin()
                .expect("latin")
                .typeface(),
            "Calibri"
        );
    }

    #[test]
    fn build_theme_sets_names() {
        let mut theme = Theme::with_conformance(ConformanceClass::Strict);
        theme.set_name(Some("MyTheme"));
        theme
            .theme_elements_mut()
            .set_clr_scheme(Some(ColorScheme::new("MyColors")));
        theme
            .theme_elements_mut()
            .font_scheme_mut()
            .set_name("MyFonts");
        theme
            .theme_elements_mut()
            .fmt_scheme_mut()
            .set_name(Some("MyFormats"));

        let xml = theme.to_xml();
        assert!(xml.contains("name=\"MyTheme\""), "xml: {xml}");
        assert!(xml.contains("name=\"MyColors\""), "xml: {xml}");
        assert!(xml.contains("name=\"MyFonts\""), "xml: {xml}");
        assert!(xml.contains("name=\"MyFormats\""), "xml: {xml}");
    }

    #[test]
    fn supplemental_fonts_are_preserved() {
        let mut theme = Theme::with_conformance(ConformanceClass::Strict);
        let major_font = theme
            .theme_elements_mut()
            .font_scheme_mut()
            .major_font_mut();
        major_font.push_supplemental_font(SupplementalFont::new("Jpan", "MS PGothic"));
        major_font.push_supplemental_font(SupplementalFont::new("Hans", "SimSun"));

        let xml = theme.to_xml();
        assert!(xml.contains("script=\"Jpan\""), "xml: {xml}");
        assert!(xml.contains("typeface=\"MS PGothic\""), "xml: {xml}");
        assert!(xml.contains("script=\"Hans\""), "xml: {xml}");
    }

    #[test]
    fn colour_slots_cover_the_standard_twelve() {
        let mut scheme = ColorScheme::new("C");
        for slot in COLOR_SLOTS {
            assert!(scheme.set_slot(slot, None).is_ok(), "slot {slot}");
        }
        for slot in COLOR_SLOTS {
            assert!(scheme.slot(slot).is_ok(), "slot {slot}");
        }
        assert!(scheme.slot("nope").is_err());
        assert!(scheme.set_slot("nope", None).is_err());
    }

    #[test]
    fn cust_clr_lst_round_trips() {
        // Parse a minimal theme to get valid themeElements, then add custom colors
        let mut theme = Theme::from_xml(&minimal_theme_xml(STRICT_NS), ConformanceClass::Strict)
            .expect("minimal theme must parse");
        theme.push_cust_clr(CustomColor::with("brand", Color::srgb("FF0000")));
        theme.push_cust_clr(CustomColor::with("accent", Color::scheme("accent1")));

        let xml = theme.to_xml();
        assert!(xml.contains("<a:custClrLst"), "xml: {xml}");
        assert!(xml.contains("<a:custClr"), "xml: {xml}");
        assert!(xml.contains("name=\"brand\""), "xml: {xml}");

        let reparsed =
            Theme::from_xml(&xml, ConformanceClass::Strict).expect("round trip must validate");
        let lst = reparsed.cust_clr_lst();
        assert_eq!(lst.len(), 2);
        assert_eq!(lst[0].name(), Some("brand"));
        assert_eq!(
            lst[0]
                .color()
                .map(|c| c.attribute("val").unwrap_or_default()),
            Some("FF0000")
        );
        assert_eq!(lst[1].name(), Some("accent"));
        assert_eq!(lst[1].color().map(|c| c.kind()), Some("schemeClr"));
    }

    #[test]
    fn extra_clr_scheme_lst_round_trips() {
        // Parse a minimal theme to get valid themeElements, then add extra color schemes
        let mut theme = Theme::from_xml(&minimal_theme_xml(STRICT_NS), ConformanceClass::Strict)
            .expect("minimal theme must parse");
        let mut scheme = ColorScheme::new("extra");
        // ColorScheme requires all 12 slots to be present for valid RNG
        scheme
            .set_slot("dk1", Some(Color::srgb("000000")))
            .expect("known slot");
        scheme
            .set_slot("lt1", Some(Color::srgb("FFFFFF")))
            .expect("known slot");
        scheme
            .set_slot("dk2", Some(Color::srgb("000000")))
            .expect("known slot");
        scheme
            .set_slot("lt2", Some(Color::srgb("FFFFFF")))
            .expect("known slot");
        scheme
            .set_slot("accent1", Some(Color::srgb("4F81BD")))
            .expect("known slot");
        scheme
            .set_slot("accent2", Some(Color::srgb("00FF00")))
            .expect("known slot");
        scheme
            .set_slot("accent3", Some(Color::srgb("0000FF")))
            .expect("known slot");
        scheme
            .set_slot("accent4", Some(Color::srgb("FFFF00")))
            .expect("known slot");
        scheme
            .set_slot("accent5", Some(Color::srgb("FF00FF")))
            .expect("known slot");
        scheme
            .set_slot("accent6", Some(Color::srgb("00FFFF")))
            .expect("known slot");
        scheme
            .set_slot("hlink", Some(Color::srgb("0000FF")))
            .expect("known slot");
        scheme
            .set_slot("folHlink", Some(Color::srgb("FF0000")))
            .expect("known slot");
        theme.push_extra_clr_scheme(ExtraClrScheme::with(scheme));

        let xml = theme.to_xml();
        assert!(xml.contains("<a:extraClrSchemeLst"), "xml: {xml}");
        assert!(xml.contains("<a:extraClrScheme"), "xml: {xml}");

        let reparsed =
            Theme::from_xml(&xml, ConformanceClass::Strict).expect("round trip must validate");
        let lst = reparsed.extra_clr_scheme_lst();
        assert_eq!(lst.len(), 1);
        let inner = lst[0].clr_scheme().expect("clrScheme");
        assert_eq!(inner.name(), "extra");
        assert_eq!(
            inner
                .slot("accent1")
                .expect("known slot")
                .map(|c| c.attribute("val").unwrap_or_default()),
            Some("4F81BD")
        );
    }

    #[test]
    fn object_defaults_round_trip() {
        // Parse a minimal theme to get valid themeElements, then add object defaults
        let mut theme = Theme::from_xml(&minimal_theme_xml(STRICT_NS), ConformanceClass::Strict)
            .expect("minimal theme must parse");

        // a_CT_DefaultShapeDefinition requires spPr, bodyPr, and lstStyle
        let sp_def_xml = concat!(
            "<a:spDef xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\">",
            "<a:spPr/>",
            "<a:bodyPr/>",
            "<a:lstStyle/>",
            "</a:spDef>"
        );
        theme.object_defaults_mut().set_sp_def(Some(sp_def_xml));

        let xml = theme.to_xml();
        assert!(xml.contains("<a:objectDefaults"), "xml: {xml}");

        let reparsed =
            Theme::from_xml(&xml, ConformanceClass::Strict).expect("round trip must validate");
        assert!(reparsed.object_defaults().is_some());
    }

    #[test]
    fn new_theme_root_children_are_absent_when_unused() {
        let theme = Theme::with_conformance(ConformanceClass::Strict);
        assert!(theme.object_defaults().is_none());
        assert!(theme.extra_clr_scheme_lst().is_empty());
        assert!(theme.cust_clr_lst().is_empty());
        assert!(theme.is_empty());
    }

    fn minimal_theme_override_xml(ns: &str) -> String {
        format!(
            concat!(
                "<a:themeOverride xmlns:a=\"{ns}\">",
                "<a:clrScheme name=\"Override\">",
                "<a:dk1><a:sysClr val=\"windowText\" lastClr=\"000000\"/></a:dk1>",
                "<a:lt1><a:sysClr val=\"window\" lastClr=\"FFFFFF\"/></a:lt1>",
                "<a:dk2><a:srgbClr val=\"1F497D\"/></a:dk2>",
                "<a:lt2><a:srgbClr val=\"EEECE1\"/></a:lt2>",
                "<a:accent1><a:srgbClr val=\"4F81BD\"/></a:accent1>",
                "<a:accent2><a:srgbClr val=\"C0504D\"/></a:accent2>",
                "<a:accent3><a:srgbClr val=\"9BBB59\"/></a:accent3>",
                "<a:accent4><a:srgbClr val=\"8064A2\"/></a:accent4>",
                "<a:accent5><a:srgbClr val=\"4BACC6\"/></a:accent5>",
                "<a:accent6><a:srgbClr val=\"F79646\"/></a:accent6>",
                "<a:hlink><a:srgbClr val=\"0000FF\"/></a:hlink>",
                "<a:folHlink><a:srgbClr val=\"800080\"/></a:folHlink>",
                "</a:clrScheme>",
                "<a:fontScheme name=\"Override\">",
                "<a:majorFont>",
                "<a:latin typeface=\"Cambria\"/>",
                "<a:ea typeface=\"\"/>",
                "<a:cs typeface=\"\"/>",
                "</a:majorFont>",
                "<a:minorFont>",
                "<a:latin typeface=\"Calibri\"/>",
                "<a:ea typeface=\"\"/>",
                "<a:cs typeface=\"\"/>",
                "</a:minorFont>",
                "</a:fontScheme>",
                "<a:fmtScheme name=\"Override\">",
                "<a:fillStyleLst>",
                "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>",
                "</a:fillStyleLst>",
                "<a:lnStyleLst>",
                "<a:ln w=\"9525\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>",
                "</a:lnStyleLst>",
                "<a:effectStyleLst>",
                "<a:effectStyle><a:effectLst/></a:effectStyle>",
                "</a:effectStyleLst>",
                "<a:bgFillStyleLst>",
                "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>",
                "</a:bgFillStyleLst>",
                "</a:fmtScheme>",
                "</a:themeOverride>",
            ),
            ns = ns,
        )
    }

    #[test]
    fn parse_minimal_theme_override_strict() {
        let theme_override = ThemeOverride::from_xml(
            &minimal_theme_override_xml(STRICT_NS),
            ConformanceClass::Strict,
        )
        .expect("strict theme override must parse");
        assert_eq!(theme_override.conformance(), ConformanceClass::Strict);
        assert!(!theme_override.is_empty());
        let clr_scheme = theme_override.clr_scheme().expect("clrScheme");
        assert_eq!(clr_scheme.name(), "Override");
        assert_eq!(
            clr_scheme
                .slot("hlink")
                .expect("known slot")
                .and_then(|c| c.attribute("val")),
            Some("0000FF")
        );
        let font_scheme = theme_override.font_scheme().expect("fontScheme");
        assert_eq!(
            font_scheme
                .major_font()
                .expect("majorFont")
                .latin()
                .expect("latin")
                .typeface(),
            "Cambria"
        );
        let fmt_scheme = theme_override.fmt_scheme().expect("fmtScheme");
        assert_eq!(fmt_scheme.name(), Some("Override"));
        assert_eq!(fmt_scheme.fill_styles().len(), 1);
    }

    #[test]
    fn parse_minimal_theme_override_transitional() {
        let theme_override = ThemeOverride::from_xml(
            &minimal_theme_override_xml(TRANSITIONAL_NS),
            ConformanceClass::Transitional,
        )
        .expect("transitional theme override must parse");
        assert_eq!(theme_override.conformance(), ConformanceClass::Transitional);
        assert!(theme_override.clr_scheme().is_some());
        assert!(theme_override.font_scheme().is_some());
        assert!(theme_override.fmt_scheme().is_some());
    }

    #[test]
    fn round_trip_minimal_theme_override_strict() {
        let theme_override = ThemeOverride::from_xml(
            &minimal_theme_override_xml(STRICT_NS),
            ConformanceClass::Strict,
        )
        .expect("strict theme override must parse");
        let xml = theme_override.to_xml();
        assert!(xml.contains("<a:themeOverride"), "xml: {xml}");
        assert!(xml.contains("xmlns:a=\""), "xml: {xml}");
        let reparsed = ThemeOverride::from_xml(&xml, ConformanceClass::Strict)
            .expect("round trip must validate");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
        assert_eq!(
            reparsed
                .clr_scheme()
                .expect("clrScheme")
                .slot("hlink")
                .expect("known slot")
                .and_then(|c| c.attribute("val")),
            Some("0000FF")
        );
        assert_eq!(
            reparsed.font_scheme().expect("fontScheme").name(),
            "Override"
        );
        assert_eq!(
            reparsed.fmt_scheme().expect("fmtScheme").name(),
            Some("Override")
        );
    }

    #[test]
    fn round_trip_minimal_theme_override_transitional() {
        let theme_override = ThemeOverride::from_xml(
            &minimal_theme_override_xml(TRANSITIONAL_NS),
            ConformanceClass::Transitional,
        )
        .expect("transitional theme override must parse");
        let xml = theme_override.to_xml();
        let reparsed = ThemeOverride::from_xml(&xml, ConformanceClass::Transitional)
            .expect("round trip must validate");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
        assert!(reparsed.clr_scheme().is_some());
        assert!(reparsed.font_scheme().is_some());
        assert!(reparsed.fmt_scheme().is_some());
    }

    #[test]
    fn empty_theme_override_is_empty() {
        let theme_override = ThemeOverride::with_conformance(ConformanceClass::Strict);
        assert!(theme_override.is_empty());
        assert!(theme_override.clr_scheme().is_none());
        assert!(theme_override.font_scheme().is_none());
        assert!(theme_override.fmt_scheme().is_none());
    }

    #[test]
    fn theme_override_mut_accessors_build_schemes() {
        let mut theme_override = ThemeOverride::with_conformance(ConformanceClass::Strict);
        theme_override.clr_scheme_mut().set_name("C");
        theme_override.font_scheme_mut().set_name("F");
        theme_override.fmt_scheme_mut().set_name(Some("S"));
        assert!(!theme_override.is_empty());

        let xml = theme_override.to_xml();
        assert!(xml.contains("<a:themeOverride"), "xml: {xml}");
        assert!(xml.contains("<a:clrScheme"), "xml: {xml}");
        assert!(xml.contains("<a:fontScheme"), "xml: {xml}");
        assert!(xml.contains("<a:fmtScheme"), "xml: {xml}");
    }
}
