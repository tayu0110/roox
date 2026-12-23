//! DrawingML chart part (`c:chartSpace`), stored as
//! `xl/charts/chart{n}.xml` in a SpreadsheetML package or
//! `ppt/charts/chart{n}.xml` in a PresentationML package.
//!
//! A chart space ([`ChartSpace`]) is the root element of a chart part. It
//! carries the chart definition ([`Chart`]), which contains the plot area
//! ([`PlotArea`]), the axes, the legend, and the chart title.
//!
//! ```text
//! c:chartSpace
//!   c:date1904?         -> Option<Boolean>
//!   c:lang?             -> Option<LanguageId>
//!   c:roundedCorners?    -> Option<Boolean>
//!   c:style?             -> Option<Style>
//!   c:clrMapOvr?         -> Option<Fragment>
//!   c:pivotSource?       -> Option<Fragment>
//!   c:protection?        -> Option<Fragment>
//!   c:chart              -> Chart (required)
//!   c:spPr?              -> Option<Fragment>
//!   c:txPr?              -> Option<Fragment>
//!   c:externalData?      -> Option<Fragment>
//!   c:printSettings?     -> Option<Fragment>
//!   c:userShapes?         -> Option<Fragment>
//!   c:extLst?            -> Option<Fragment>
//! ```
//!
//! # Reference
//! - ISO/IEC 29500-1:2021, Part 1, Clause 21 (DrawingML)
//! - ECMA-376 Part 1, Clause 21 (DrawingML)

use anyxml::sax::XMLReader;
use anyxml::tree::{Document, Element as XmlElement, TreeBuildHandler};

use crate::ooxml::drawingml::Fragment;
use crate::ooxml::error::OOXMLPartError;
use crate::ooxml::part_name::{ConformanceClass, PartName};
use crate::ooxml::{A_NS, A_NS_TRANSITIONAL, validate_xml};

/// The DrawingML chart (`c`) namespace, strict.
pub const C_NS: &str = "http://purl.oclc.org/ooxml/drawingml/chart";
/// The DrawingML chart (`c`) namespace, transitional.
pub const C_NS_TRANSITIONAL: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";

fn unsupported(what: impl Into<String>) -> OOXMLPartError {
    OOXMLPartError::UnsupportedContent(what.into())
}

fn expected_ns(conformance: ConformanceClass) -> &'static str {
    if conformance == ConformanceClass::Strict {
        C_NS
    } else {
        C_NS_TRANSITIONAL
    }
}

/// Read an optional attribute of the given local name, whatever its namespace.
fn attr(el: &XmlElement, name: &str) -> Option<String> {
    el.attributes()
        .find(|a| a.local_name().as_ref() == name)
        .map(|a| a.value().to_string())
}

/// Parse an optional `xsd:boolean` attribute (`true`/`false`).
fn parse_bool(el: &XmlElement, name: &str) -> Result<Option<bool>, OOXMLPartError> {
    match attr(el, name) {
        None => Ok(None),
        Some(v) => match v.trim() {
            "true" | "1" => Ok(Some(true)),
            "false" | "0" => Ok(Some(false)),
            _ => Err(OOXMLPartError::SimpleType(name.to_string())),
        },
    }
}

/// Read an optional `xsd:unsignedInt` attribute.
fn attr_unsigned_int(el: &XmlElement, name: &str) -> Result<Option<u64>, OOXMLPartError> {
    match attr(el, name) {
        None => Ok(None),
        Some(v) => v
            .trim()
            .parse::<u64>()
            .map(Some)
            .map_err(|_| OOXMLPartError::SimpleType(format!("invalid {name}: {v}"))),
    }
}

/// The first child element with the given local name in the chart namespace.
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

/// A DrawingML chart space (the root of a chart part).
#[derive(Debug, Clone)]
pub struct ChartSpace {
    conformance: ConformanceClass,
    date1904: Option<bool>,
    lang: Option<String>,
    rounded_corners: Option<bool>,
    style: Option<u8>,
    clr_map_ovr: Option<Fragment>,
    pivot_source: Option<Fragment>,
    protection: Option<Fragment>,
    chart: Option<Chart>,
    sp_pr: Option<Fragment>,
    tx_pr: Option<Fragment>,
    external_data: Option<Fragment>,
    print_settings: Option<Fragment>,
    user_shapes: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl Default for ChartSpace {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl ChartSpace {
    /// Create a new empty chart space with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            date1904: None,
            lang: None,
            rounded_corners: None,
            style: None,
            clr_map_ovr: None,
            pivot_source: None,
            protection: None,
            chart: None,
            sp_pr: None,
            tx_pr: None,
            external_data: None,
            print_settings: None,
            user_shapes: None,
            ext_lst: None,
        }
    }

    /// The conformance class this chart space targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// Whether the 1904 date system is used.
    pub fn date1904(&self) -> Option<bool> {
        self.date1904
    }

    /// Set the 1904 date system flag.
    pub fn set_date1904(&mut self, v: Option<bool>) {
        self.date1904 = v;
    }

    /// The language identifier.
    pub fn lang(&self) -> Option<&str> {
        self.lang.as_deref()
    }

    /// Set the language identifier.
    pub fn set_lang(&mut self, v: Option<impl Into<String>>) {
        self.lang = v.map(Into::into);
    }

    /// Whether rounded corners are used.
    pub fn rounded_corners(&self) -> Option<bool> {
        self.rounded_corners
    }

    /// Set the rounded corners flag.
    pub fn set_rounded_corners(&mut self, v: Option<bool>) {
        self.rounded_corners = v;
    }

    /// The chart style identifier (1..=48).
    pub fn style(&self) -> Option<u8> {
        self.style
    }

    /// Set the chart style.
    pub fn set_style(&mut self, v: Option<u8>) {
        self.style = v;
    }

    /// The color map override.
    pub fn clr_map_ovr(&self) -> Option<&Fragment> {
        self.clr_map_ovr.as_ref()
    }

    /// Set the color map override.
    pub fn set_clr_map_ovr(&mut self, v: Option<impl Into<Fragment>>) {
        self.clr_map_ovr = v.map(Into::into);
    }

    /// The pivot source.
    pub fn pivot_source(&self) -> Option<&Fragment> {
        self.pivot_source.as_ref()
    }

    /// Set the pivot source.
    pub fn set_pivot_source(&mut self, v: Option<impl Into<Fragment>>) {
        self.pivot_source = v.map(Into::into);
    }

    /// The protection settings.
    pub fn protection(&self) -> Option<&Fragment> {
        self.protection.as_ref()
    }

    /// Set the protection settings.
    pub fn set_protection(&mut self, v: Option<impl Into<Fragment>>) {
        self.protection = v.map(Into::into);
    }

    /// The chart definition.
    pub fn chart(&self) -> Option<&Chart> {
        self.chart.as_ref()
    }

    /// Set the chart definition.
    pub fn set_chart(&mut self, v: Option<Chart>) {
        self.chart = v;
    }

    /// The shape properties.
    pub fn sp_pr(&self) -> Option<&Fragment> {
        self.sp_pr.as_ref()
    }

    /// Set the shape properties.
    pub fn set_sp_pr(&mut self, v: Option<impl Into<Fragment>>) {
        self.sp_pr = v.map(Into::into);
    }

    /// The text properties.
    pub fn tx_pr(&self) -> Option<&Fragment> {
        self.tx_pr.as_ref()
    }

    /// Set the text properties.
    pub fn set_tx_pr(&mut self, v: Option<impl Into<Fragment>>) {
        self.tx_pr = v.map(Into::into);
    }

    /// The external data reference.
    pub fn external_data(&self) -> Option<&Fragment> {
        self.external_data.as_ref()
    }

    /// Set the external data reference.
    pub fn set_external_data(&mut self, v: Option<impl Into<Fragment>>) {
        self.external_data = v.map(Into::into);
    }

    /// The print settings.
    pub fn print_settings(&self) -> Option<&Fragment> {
        self.print_settings.as_ref()
    }

    /// Set the print settings.
    pub fn set_print_settings(&mut self, v: Option<impl Into<Fragment>>) {
        self.print_settings = v.map(Into::into);
    }

    /// The user shapes.
    pub fn user_shapes(&self) -> Option<&Fragment> {
        self.user_shapes.as_ref()
    }

    /// Set the user shapes.
    pub fn set_user_shapes(&mut self, v: Option<impl Into<Fragment>>) {
        self.user_shapes = v.map(Into::into);
    }

    /// The extension list.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn ns_of(conformance: ConformanceClass) -> &'static str {
        expected_ns(conformance)
    }

    /// Parse a chart space from XML, validating it against the schema.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML does not validate.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        crate::ooxml::with_large_stack(move || {
            let root = validate_xml(PartName::DrawingMLChart, conformance, xml)?;
            Self::build(&root, conformance)
        })
    }

    /// Parse a chart space from XML without validating it.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML is not well-formed.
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
        if root.local_name().as_ref() != "chartSpace" {
            return Err(unsupported(format!(
                "expected <chartSpace> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(ns) {
            return Err(unsupported(format!(
                "chartSpace root namespace does not match conformance {conformance:?}"
            )));
        }
        let date1904 = child(root, ns, "date1904")
            .map(|el| parse_bool(&el, "val"))
            .transpose()?
            .flatten();
        let lang = child(root, ns, "lang").and_then(|el| attr(&el, "val"));
        let rounded_corners = child(root, ns, "roundedCorners")
            .map(|el| parse_bool(&el, "val"))
            .transpose()?
            .flatten();
        let style = child(root, ns, "style")
            .map(|el| attr_unsigned_int(&el, "val"))
            .transpose()?
            .flatten()
            .map(|v| v as u8);
        let clr_map_ovr = child(root, ns, "clrMapOvr").map(|e| Fragment::from_element(&e));
        let pivot_source = child(root, ns, "pivotSource").map(|e| Fragment::from_element(&e));
        let protection = child(root, ns, "protection").map(|e| Fragment::from_element(&e));
        let chart = child(root, ns, "chart")
            .map(|el| Chart::build(&el, conformance))
            .transpose()?;
        let sp_pr = child(root, ns, "spPr").map(|e| Fragment::from_element(&e));
        let tx_pr = child(root, ns, "txPr").map(|e| Fragment::from_element(&e));
        let external_data = child(root, ns, "externalData").map(|e| Fragment::from_element(&e));
        let print_settings = child(root, ns, "printSettings").map(|e| Fragment::from_element(&e));
        let user_shapes = child(root, ns, "userShapes").map(|e| Fragment::from_element(&e));
        let ext_lst = child(root, ns, "extLst").map(|e| Fragment::from_element(&e));
        Ok(Self {
            conformance,
            date1904,
            lang,
            rounded_corners,
            style,
            clr_map_ovr,
            pivot_source,
            protection,
            chart,
            sp_pr,
            tx_pr,
            external_data,
            print_settings,
            user_shapes,
            ext_lst,
        })
    }

    /// Serialize the chart space to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = Document::new();
        let ns = Self::ns_of(self.conformance);
        let mut root = doc
            .create_element("c:chartSpace", Some(ns.into()))
            .expect("c:chartSpace");
        root.declare_namespace(Some("c"), ns).expect("xmlns:c");
        root.declare_namespace(
            Some("a"),
            if self.conformance == ConformanceClass::Strict {
                A_NS
            } else {
                A_NS_TRANSITIONAL
            },
        )
        .expect("xmlns:a");
        if let Some(v) = self.date1904 {
            let mut el = doc
                .create_element("c:date1904", Some(ns.into()))
                .expect("c:date1904");
            set_val_attr(&mut el, if v { "true" } else { "false" });
            root.append_child(el).expect("append c:date1904");
        }
        if let Some(v) = &self.lang {
            let mut el = doc
                .create_element("c:lang", Some(ns.into()))
                .expect("c:lang");
            set_val_attr(&mut el, v);
            root.append_child(el).expect("append c:lang");
        }
        if let Some(v) = self.rounded_corners {
            let mut el = doc
                .create_element("c:roundedCorners", Some(ns.into()))
                .expect("c:roundedCorners");
            set_val_attr(&mut el, if v { "true" } else { "false" });
            root.append_child(el).expect("append c:roundedCorners");
        }
        if let Some(v) = self.style {
            let mut el = doc
                .create_element("c:style", Some(ns.into()))
                .expect("c:style");
            set_val_attr(&mut el, &v.to_string());
            root.append_child(el).expect("append c:style");
        }
        if let Some(v) = &self.clr_map_ovr {
            let mut el = doc
                .create_element("c:clrMapOvr", Some(ns.into()))
                .expect("c:clrMapOvr");
            v.append_into(&mut el);
            root.append_child(el).expect("append c:clrMapOvr");
        }
        if let Some(v) = &self.pivot_source {
            let mut el = doc
                .create_element("c:pivotSource", Some(ns.into()))
                .expect("c:pivotSource");
            v.append_into(&mut el);
            root.append_child(el).expect("append c:pivotSource");
        }
        if let Some(v) = &self.protection {
            let mut el = doc
                .create_element("c:protection", Some(ns.into()))
                .expect("c:protection");
            v.append_into(&mut el);
            root.append_child(el).expect("append c:protection");
        }
        if let Some(v) = &self.chart {
            let el = v.to_element(&doc, self.conformance);
            root.append_child(el).expect("append c:chart");
        }
        if let Some(v) = &self.sp_pr {
            let mut el = doc
                .create_element("c:spPr", Some(ns.into()))
                .expect("c:spPr");
            v.append_into(&mut el);
            root.append_child(el).expect("append c:spPr");
        }
        if let Some(v) = &self.tx_pr {
            let mut el = doc
                .create_element("c:txPr", Some(ns.into()))
                .expect("c:txPr");
            v.append_into(&mut el);
            root.append_child(el).expect("append c:txPr");
        }
        if let Some(v) = &self.external_data {
            let mut el = doc
                .create_element("c:externalData", Some(ns.into()))
                .expect("c:externalData");
            v.append_into(&mut el);
            root.append_child(el).expect("append c:externalData");
        }
        if let Some(v) = &self.print_settings {
            let mut el = doc
                .create_element("c:printSettings", Some(ns.into()))
                .expect("c:printSettings");
            v.append_into(&mut el);
            root.append_child(el).expect("append c:printSettings");
        }
        if let Some(v) = &self.user_shapes {
            let mut el = doc
                .create_element("c:userShapes", Some(ns.into()))
                .expect("c:userShapes");
            v.append_into(&mut el);
            root.append_child(el).expect("append c:userShapes");
        }
        if let Some(v) = &self.ext_lst {
            let mut el = doc
                .create_element("c:extLst", Some(ns.into()))
                .expect("c:extLst");
            v.append_into(&mut el);
            root.append_child(el).expect("append c:extLst");
        }
        doc.append_child(root).expect("append c:chartSpace");
        doc.to_string()
    }
}

fn set_val_attr(el: &mut XmlElement, value: &str) {
    el.set_attribute("val", None, Some(value))
        .expect("val attribute");
}

/// A DrawingML chart definition (`c:chart`).
#[derive(Debug, Clone)]
pub struct Chart {
    conformance: ConformanceClass,
    title: Option<Fragment>,
    auto_title_deleted: Option<bool>,
    pivot_fmts: Option<Fragment>,
    view3d: Option<Fragment>,
    floor: Option<Fragment>,
    side_wall: Option<Fragment>,
    back_wall: Option<Fragment>,
    plot_area: Option<PlotArea>,
    legend: Option<Fragment>,
    plot_vis_only: Option<bool>,
    disp_blanks_as: Option<String>,
    show_d_lbls_over_max: Option<bool>,
    ext_lst: Option<Fragment>,
}

impl Chart {
    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let ns = expected_ns(conformance);
        let title = child(el, ns, "title").map(|e| Fragment::from_element(&e));
        let auto_title_deleted = child(el, ns, "autoTitleDeleted")
            .map(|e| parse_bool(&e, "val"))
            .transpose()?
            .flatten();
        let pivot_fmts = child(el, ns, "pivotFmts").map(|e| Fragment::from_element(&e));
        let view3d = child(el, ns, "view3D").map(|e| Fragment::from_element(&e));
        let floor = child(el, ns, "floor").map(|e| Fragment::from_element(&e));
        let side_wall = child(el, ns, "sideWall").map(|e| Fragment::from_element(&e));
        let back_wall = child(el, ns, "backWall").map(|e| Fragment::from_element(&e));
        let plot_area = child(el, ns, "plotArea")
            .map(|e| PlotArea::build(&e, conformance))
            .transpose()?;
        let legend = child(el, ns, "legend").map(|e| Fragment::from_element(&e));
        let plot_vis_only = child(el, ns, "plotVisOnly")
            .map(|e| parse_bool(&e, "val"))
            .transpose()?
            .flatten();
        let disp_blanks_as = child(el, ns, "dispBlanksAs").and_then(|e| attr(&e, "val"));
        let show_d_lbls_over_max = child(el, ns, "showDLblsOverMax")
            .map(|e| parse_bool(&e, "val"))
            .transpose()?
            .flatten();
        let ext_lst = child(el, ns, "extLst").map(|e| Fragment::from_element(&e));
        Ok(Self {
            conformance,
            title,
            auto_title_deleted,
            pivot_fmts,
            view3d,
            floor,
            side_wall,
            back_wall,
            plot_area,
            legend,
            plot_vis_only,
            disp_blanks_as,
            show_d_lbls_over_max,
            ext_lst,
        })
    }

    fn to_element(&self, doc: &Document, conformance: ConformanceClass) -> XmlElement {
        let ns = expected_ns(conformance);
        let mut el = doc
            .create_element("c:chart", Some(ns.into()))
            .expect("c:chart");
        if let Some(v) = &self.title {
            let mut title_el = doc
                .create_element("c:title", Some(ns.into()))
                .expect("c:title");
            v.append_into(&mut title_el);
            el.append_child(title_el).expect("append c:title");
        }
        if let Some(v) = self.auto_title_deleted {
            let mut title_el = doc
                .create_element("c:autoTitleDeleted", Some(ns.into()))
                .expect("c:autoTitleDeleted");
            set_val_attr(&mut title_el, if v { "true" } else { "false" });
            el.append_child(title_el)
                .expect("append c:autoTitleDeleted");
        }
        if let Some(v) = &self.pivot_fmts {
            let mut el2 = doc
                .create_element("c:pivotFmts", Some(ns.into()))
                .expect("c:pivotFmts");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:pivotFmts");
        }
        if let Some(v) = &self.view3d {
            let mut el2 = doc
                .create_element("c:view3D", Some(ns.into()))
                .expect("c:view3D");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:view3D");
        }
        if let Some(v) = &self.floor {
            let mut el2 = doc
                .create_element("c:floor", Some(ns.into()))
                .expect("c:floor");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:floor");
        }
        if let Some(v) = &self.side_wall {
            let mut el2 = doc
                .create_element("c:sideWall", Some(ns.into()))
                .expect("c:sideWall");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:sideWall");
        }
        if let Some(v) = &self.back_wall {
            let mut el2 = doc
                .create_element("c:backWall", Some(ns.into()))
                .expect("c:backWall");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:backWall");
        }
        if let Some(v) = &self.plot_area {
            let el2 = v.to_element(doc, conformance);
            el.append_child(el2).expect("append c:plotArea");
        }
        if let Some(v) = &self.legend {
            let mut el2 = doc
                .create_element("c:legend", Some(ns.into()))
                .expect("c:legend");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:legend");
        }
        if let Some(v) = self.plot_vis_only {
            let mut el2 = doc
                .create_element("c:plotVisOnly", Some(ns.into()))
                .expect("c:plotVisOnly");
            set_val_attr(&mut el2, if v { "true" } else { "false" });
            el.append_child(el2).expect("append c:plotVisOnly");
        }
        if let Some(v) = &self.disp_blanks_as {
            let mut el2 = doc
                .create_element("c:dispBlanksAs", Some(ns.into()))
                .expect("c:dispBlanksAs");
            set_val_attr(&mut el2, v);
            el.append_child(el2).expect("append c:dispBlanksAs");
        }
        if let Some(v) = self.show_d_lbls_over_max {
            let mut el2 = doc
                .create_element("c:showDLblsOverMax", Some(ns.into()))
                .expect("c:showDLblsOverMax");
            set_val_attr(&mut el2, if v { "true" } else { "false" });
            el.append_child(el2).expect("append c:showDLblsOverMax");
        }
        if let Some(v) = &self.ext_lst {
            let mut el2 = doc
                .create_element("c:extLst", Some(ns.into()))
                .expect("c:extLst");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:extLst");
        }
        el
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// The chart title.
    pub fn title(&self) -> Option<&Fragment> {
        self.title.as_ref()
    }

    /// Whether the automatic title is deleted.
    pub fn auto_title_deleted(&self) -> Option<bool> {
        self.auto_title_deleted
    }

    /// The pivot formats.
    pub fn pivot_fmts(&self) -> Option<&Fragment> {
        self.pivot_fmts.as_ref()
    }

    /// The 3D view settings.
    pub fn view3d(&self) -> Option<&Fragment> {
        self.view3d.as_ref()
    }

    /// The floor settings.
    pub fn floor(&self) -> Option<&Fragment> {
        self.floor.as_ref()
    }

    /// The side wall settings.
    pub fn side_wall(&self) -> Option<&Fragment> {
        self.side_wall.as_ref()
    }

    /// The back wall settings.
    pub fn back_wall(&self) -> Option<&Fragment> {
        self.back_wall.as_ref()
    }

    /// The plot area.
    pub fn plot_area(&self) -> Option<&PlotArea> {
        self.plot_area.as_ref()
    }

    /// The legend.
    pub fn legend(&self) -> Option<&Fragment> {
        self.legend.as_ref()
    }

    /// Whether only plot visibility is used.
    pub fn plot_vis_only(&self) -> Option<bool> {
        self.plot_vis_only
    }

    /// How to display blank cells.
    pub fn disp_blanks_as(&self) -> Option<&str> {
        self.disp_blanks_as.as_deref()
    }

    /// Whether to show data labels over max.
    pub fn show_d_lbls_over_max(&self) -> Option<bool> {
        self.show_d_lbls_over_max
    }

    /// The extension list.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }
}

/// A plot area (`c:plotArea`).
#[derive(Debug, Clone)]
pub struct PlotArea {
    conformance: ConformanceClass,
    layout: Option<Fragment>,
    charts: Vec<Fragment>,
    axes: Vec<Fragment>,
    d_table: Option<Fragment>,
    sp_pr: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl PlotArea {
    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let ns = expected_ns(conformance);
        let layout = child(el, ns, "layout").map(|e| Fragment::from_element(&e));
        let mut charts = Vec::new();
        let mut axes = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(c) = cursor {
            cursor = c.next_element_sibling();
            if c.namespace_name().as_deref() != Some(ns) {
                continue;
            }
            match c.local_name().as_ref() {
                "areaChart" | "area3DChart" | "lineChart" | "line3DChart" | "stockChart"
                | "radarChart" | "scatterChart" | "pieChart" | "pie3DChart" | "doughnutChart"
                | "barChart" | "bar3DChart" | "ofPieChart" | "surfaceChart" | "surface3DChart"
                | "bubbleChart" => charts.push(Fragment::from_element(&c)),
                "valAx" | "catAx" | "dateAx" | "serAx" => axes.push(Fragment::from_element(&c)),
                _ => {}
            }
        }
        let d_table = child(el, ns, "dTable").map(|e| Fragment::from_element(&e));
        let sp_pr = child(el, ns, "spPr").map(|e| Fragment::from_element(&e));
        let ext_lst = child(el, ns, "extLst").map(|e| Fragment::from_element(&e));
        Ok(Self {
            conformance,
            layout,
            charts,
            axes,
            d_table,
            sp_pr,
            ext_lst,
        })
    }

    fn to_element(&self, doc: &Document, conformance: ConformanceClass) -> XmlElement {
        let ns = expected_ns(conformance);
        let mut el = doc
            .create_element("c:plotArea", Some(ns.into()))
            .expect("c:plotArea");
        if let Some(v) = &self.layout {
            let mut el2 = doc
                .create_element("c:layout", Some(ns.into()))
                .expect("c:layout");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:layout");
        }
        for chart in &self.charts {
            chart.append_into(&mut el);
        }
        for axis in &self.axes {
            axis.append_into(&mut el);
        }
        if let Some(v) = &self.d_table {
            let mut el2 = doc
                .create_element("c:dTable", Some(ns.into()))
                .expect("c:dTable");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:dTable");
        }
        if let Some(v) = &self.sp_pr {
            let mut el2 = doc
                .create_element("c:spPr", Some(ns.into()))
                .expect("c:spPr");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:spPr");
        }
        if let Some(v) = &self.ext_lst {
            let mut el2 = doc
                .create_element("c:extLst", Some(ns.into()))
                .expect("c:extLst");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append c:extLst");
        }
        el
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// The layout.
    pub fn layout(&self) -> Option<&Fragment> {
        self.layout.as_ref()
    }

    /// The chart definitions.
    pub fn charts(&self) -> &[Fragment] {
        &self.charts
    }

    /// The axes.
    pub fn axes(&self) -> &[Fragment] {
        &self.axes
    }

    /// The data table.
    pub fn d_table(&self) -> Option<&Fragment> {
        self.d_table.as_ref()
    }

    /// The shape properties.
    pub fn sp_pr(&self) -> Option<&Fragment> {
        self.sp_pr.as_ref()
    }

    /// The extension list.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }
}
