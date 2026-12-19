//! PresentationML presentation part (ISO/IEC 29500-1, Part 4 Clause 19.2).
//!
//! A working model of the PresentationML `p:presentation` part, which is the
//! package's root content part (the part that `/ppt/presentation.xml` refers
//! to):
//!
//! ```text
//! p:presentation              -> Presentation
//!   @serverZoom?              -> Option<String>
//!   @firstSlideNum?           -> Option<i64>
//!   @showSpecialPlsOnTitleSld? -> Option<bool>
//!   @rtl?                    -> Option<bool>
//!   @removePersonalInfoOnSave? -> Option<bool>
//!   @compatMode?              -> Option<bool>
//!   @strictFirstAndLastChars? -> Option<bool>
//!   @embedTrueTypeFonts?      -> Option<bool>
//!   @saveSubsetFonts?          -> Option<bool>
//!   @autoCompressPictures?    -> Option<bool>
//!   @bookmarkIdSeed?           -> Option<u64>
//!   @conformance?              -> Option<String>
//!   p:sldMasterIdLst?       -> Option<PresentationIdList>
//!   p:notesMasterIdLst?      -> Option<PresentationIdList>
//!   p:handoutMasterIdLst?    -> Option<PresentationIdList>
//!   p:sldIdLst?              -> Option<PresentationIdList>
//!   p:sldSz?                 -> Option<SlideSize>
//!   p:notesSz (required)     -> PosSize2D
//!   p:smartTags?             -> Option<Fragment>
//!   p:embeddedFontLst?       -> Option<Fragment>
//!   p:custShowLst?           -> Option<Fragment>
//!   p:photoAlbum?            -> Option<Fragment>
//!   p:custDataLst?           -> Option<Fragment>
//!   p:kinsoku?               -> Option<Kinsoku>
//!   p:defaultTextStyle?      -> Option<Fragment>
//!   p:modifyVerifier?        -> Option<Fragment>
//!   p:extLst?                -> Option<Fragment>
//! ```
//!
//! The children that are not yet modelled (embedded fonts, custom shows, photo
//! album, customer data, smart tags, the extension list) are preserved
//! losslessly as [`Fragment`]s. The slide, slide-layout, slide-master,
//! notes-master, notes-slide, and handout-master parts (the parts the `r:id`
//! attributes and the ID lists point at) are modelled in this crate and
//! bridged to the OPC package by
//! [`PresentationML`](crate::opc::PresentationML). The DrawingML theme part
//! (`ppt/theme/theme1.xml`) and theme override parts
//! (`ppt/theme/themeOverride{n}.xml`) are modelled by [`Theme`](crate::ooxml::theme::Theme)
//! and [`ThemeOverride`](crate::ooxml::theme::ThemeOverride) and bridged by
//! [`PresentationML`](crate::opc::PresentationML).
//!
//! Both conformance classes are supported; the conformance carried on the
//! [`Presentation`] determines the default namespace used when serializing
//! ([`P_NS`] for strict, [`P_NS_TRANSITIONAL`] for transitional) and the RELAX
//! NG schema used when validating with [`Presentation::from_xml`].
//!
//! # Reference
//! - ISO/IEC 29500-1:2021, Part 4 (PresentationML)

#![allow(non_camel_case_types)]

use anyxml::sax::XMLReader;
use anyxml::tree::{Element as XmlElement, TreeBuildHandler};

use crate::ooxml::drawingml::{Fragment, Ns, PosSize2D};
use crate::ooxml::error::OOXMLPartError;
use crate::ooxml::part_name::{ConformanceClass, PartName};
use crate::ooxml::shared_types::{ST_RelationshipId, ST_Xstring};
use crate::ooxml::{P_NS, P_NS_TRANSITIONAL, validate_xml};

fn unsupported(what: impl Into<String>) -> OOXMLPartError {
    OOXMLPartError::UnsupportedContent(what.into())
}

/// Read an optional unqualified attribute of the given local name.
///
/// Only attributes without a namespace are matched; qualified attributes such
/// as `r:id` are ignored, so that reading the plain `id` attribute of an
/// ID-list entry does not pick up a same-local-name attribute in a foreign
/// namespace.
fn attr(el: &XmlElement, name: &str) -> Option<String> {
    el.attributes()
        .find(|a| a.local_name().as_ref() == name && a.namespace_name().is_none())
        .map(|a| a.value().to_string())
}

/// Read the `r:id` attribute (office-document relationships namespace) of the
/// given element. The prefix may be bound to either the strict or transitional
/// relationship namespace; both are returned as the raw value so the caller can
/// decide.
fn relationship_attr(el: &XmlElement) -> Option<String> {
    el.attributes()
        .find(|a| {
            a.local_name().as_ref() == "id"
                && (a.namespace_name().as_deref() == Some(crate::ooxml::R_NS)
                    || a.namespace_name().as_deref() == Some(crate::ooxml::R_NS_TRANSITIONAL))
        })
        .map(|a| a.value().to_string())
}

/// Parse an optional `xsd:boolean` attribute (`true`/`false`/`1`/`0`).
fn parse_bool(el: &XmlElement, name: &str) -> Result<Option<bool>, OOXMLPartError> {
    match attr(el, name) {
        None => Ok(None),
        Some(v) => match v.trim() {
            "true" | "1" => Ok(Some(true)),
            "false" | "0" => Ok(Some(false)),
            _ => Err(OOXMLPartError::SimpleType(format!("invalid {name}: {v}"))),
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

/// Read an optional `xsd:int` attribute.
fn attr_int(el: &XmlElement, name: &str) -> Result<Option<i64>, OOXMLPartError> {
    match attr(el, name) {
        None => Ok(None),
        Some(v) => v
            .trim()
            .parse::<i64>()
            .map(Some)
            .map_err(|_| OOXMLPartError::SimpleType(format!("invalid {name}: {v}"))),
    }
}

/// Set an optional boolean attribute, rendered as `1`/`0`.
fn set_bool_attr(el: &mut XmlElement, name: &str, v: Option<bool>) {
    if let Some(v) = v {
        el.set_attribute(name, None, Some(if v { "1" } else { "0" }))
            .expect("set boolean attribute");
    }
}

/// Set an optional unsigned-integer attribute.
fn set_unsigned_attr(el: &mut XmlElement, name: &str, v: Option<u64>) {
    if let Some(v) = v {
        el.set_attribute(name, None, Some(&v.to_string()))
            .expect("set unsigned attribute");
    }
}

/// Set an optional signed-integer attribute.
fn set_int_attr(el: &mut XmlElement, name: &str, v: Option<i64>) {
    if let Some(v) = v {
        el.set_attribute(name, None, Some(&v.to_string()))
            .expect("set integer attribute");
    }
}

/// Set an optional string attribute.
fn set_str_attr(el: &mut XmlElement, name: &str, v: Option<&str>) {
    if let Some(v) = v {
        el.set_attribute(name, None, Some(v))
            .expect("set string attribute");
    }
}

/// Set an optional string attribute from a literal-type wrapper.
fn set_literal_attr(el: &mut XmlElement, name: &str, v: Option<&ST_Xstring>) {
    if let Some(v) = v {
        el.set_attribute(name, None, Some(v.format()))
            .expect("set string attribute");
    }
}

/// Set an optional relationship-id attribute (`r:id`).
fn set_r_attr(el: &mut XmlElement, r_ns: &str, name: &str, v: Option<&ST_RelationshipId>) {
    if let Some(v) = v {
        el.set_attribute(name, Some(r_ns), Some(v.format()))
            .expect("set relationship attribute");
    }
}

/// Parse an optional `xsd:base64Binary` attribute, preserving the literal.
fn attr_base64(el: &XmlElement, name: &str) -> Result<Option<String>, OOXMLPartError> {
    match attr(el, name) {
        None => Ok(None),
        Some(v) => {
            let trimmed = v.trim();
            if trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=')
            {
                Ok(Some(trimmed.to_string()))
            } else {
                Err(OOXMLPartError::SimpleType(format!(
                    "invalid base64 {name}: {v}"
                )))
            }
        }
    }
}

/// Set an optional `xsd:base64Binary` attribute, verbatim.
fn set_base64_attr(el: &mut XmlElement, name: &str, v: Option<&str>) {
    if let Some(v) = v {
        el.set_attribute(name, None, Some(v))
            .expect("set base64 attribute");
    }
}

/// The drawing namespace a PresentationML namespace pairs with.
fn a_ns_for(p_ns: &str) -> &'static str {
    if p_ns == P_NS {
        crate::ooxml::A_NS
    } else {
        crate::ooxml::A_NS_TRANSITIONAL
    }
}

/// The office-document relationship namespace a PresentationML namespace pairs
/// with.
fn r_ns_for(p_ns: &str) -> &'static str {
    if p_ns == P_NS {
        crate::ooxml::R_NS
    } else {
        crate::ooxml::R_NS_TRANSITIONAL
    }
}

/// An ID-list entry (`p:sldMasterId`, `p:notesMasterId`, `p:handoutMasterId`,
/// or `p:sldId`): an optional `id` plus the required `r:id` relationship
/// reference. The slide-list entry requires its `id`; the other entry types make
/// it optional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationIdEntry {
    local_name: &'static str,
    id: Option<u64>,
    r_id: ST_RelationshipId,
}

impl PresentationIdEntry {
    /// Create an entry from an optional ID and a relationship id.
    pub fn new(id: Option<u64>, r_id: impl Into<ST_RelationshipId>) -> Self {
        Self {
            local_name: "sldId",
            id,
            r_id: r_id.into(),
        }
    }

    /// Create a slide-layout ID entry (`p:sldLayoutId`) from an optional ID
    /// and a relationship id.
    pub fn new_sld_layout_id(id: Option<u64>, r_id: impl Into<ST_RelationshipId>) -> Self {
        Self {
            local_name: "sldLayoutId",
            id,
            r_id: r_id.into(),
        }
    }

    /// Create a slide-master ID entry (`p:sldMasterId`) from an optional ID
    /// and a relationship id.
    pub fn new_sld_master_id(id: Option<u64>, r_id: impl Into<ST_RelationshipId>) -> Self {
        Self {
            local_name: "sldMasterId",
            id,
            r_id: r_id.into(),
        }
    }

    /// Create a notes-master ID entry (`p:notesMasterId`) from an optional ID
    /// and a relationship id. The notes-master ID-list entry schema has no
    /// `id` attribute, so the ID is always dropped.
    pub fn new_notes_master_id(_id: Option<u64>, r_id: impl Into<ST_RelationshipId>) -> Self {
        Self {
            local_name: "notesMasterId",
            id: None,
            r_id: r_id.into(),
        }
    }

    /// Create a handout-master ID entry (`p:handoutMasterId`) from an optional ID
    /// and a relationship id. The handout-master ID-list entry schema has no
    /// `id` attribute, so the ID is always dropped.
    pub fn new_handout_master_id(_id: Option<u64>, r_id: impl Into<ST_RelationshipId>) -> Self {
        Self {
            local_name: "handoutMasterId",
            id: None,
            r_id: r_id.into(),
        }
    }

    /// The entry's ID (`id`), if present.
    pub fn id(&self) -> Option<u64> {
        self.id
    }

    /// Set the entry's ID.
    pub fn set_id(&mut self, v: Option<u64>) {
        self.id = v;
    }

    /// The referenced relationship (`r:id`).
    pub fn r_id(&self) -> &ST_RelationshipId {
        &self.r_id
    }

    /// Set the referenced relationship.
    pub fn set_r_id(&mut self, v: impl Into<ST_RelationshipId>) {
        self.r_id = v.into();
    }

    fn build(el: &XmlElement, require_id: bool) -> Result<Self, OOXMLPartError> {
        let local_name: &'static str = match el.local_name().as_ref() {
            "sldId" => "sldId",
            "sldLayoutId" => "sldLayoutId",
            "sldMasterId" => "sldMasterId",
            "notesMasterId" => "notesMasterId",
            "handoutMasterId" => "handoutMasterId",
            other => {
                return Err(unsupported(format!("unexpected ID-list entry <{other}>")));
            }
        };
        let id = match attr(el, "id") {
            Some(v) => Some(
                v.trim()
                    .parse::<u64>()
                    .map_err(|_| OOXMLPartError::SimpleType(format!("invalid id: {v}")))?,
            ),
            None => None,
        };
        if require_id && id.is_none() {
            return Err(unsupported("missing id attribute on p:sldId entry"));
        }
        let rid = relationship_attr(el)
            .ok_or_else(|| unsupported("missing r:id attribute on ID-list entry"))?;
        let r_id = ST_RelationshipId::parse(&rid)?;
        Ok(Self {
            local_name,
            id,
            r_id,
        })
    }
}

/// A PresentationML ID list (`p:sldMasterIdLst`, `p:notesMasterIdLst`,
/// `p:handoutMasterIdLst`, or `p:sldIdLst`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PresentationIdList {
    entries: Vec<PresentationIdEntry>,
}

impl PresentationIdList {
    /// Create an empty ID list.
    pub fn new() -> Self {
        Self::default()
    }

    /// The entries, in document order.
    pub fn entries(&self) -> &[PresentationIdEntry] {
        &self.entries
    }

    /// The entries, mutably.
    pub fn entries_mut(&mut self) -> &mut Vec<PresentationIdEntry> {
        &mut self.entries
    }

    /// Append an entry.
    pub fn push(&mut self, entry: PresentationIdEntry) {
        self.entries.push(entry);
    }

    fn build(el: &XmlElement, require_id: bool) -> Result<Self, OOXMLPartError> {
        let mut entries = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            entries.push(PresentationIdEntry::build(&child, require_id)?);
        }
        Ok(Self { entries })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str, r_ns: &str) {
        for entry in &self.entries {
            let qname: String = format!("p:{}", entry.local_name);
            let mut e = doc
                .create_element(qname.as_str(), Some(ns.into()))
                .expect("id list entry");
            set_unsigned_attr(&mut e, "id", entry.id);
            set_r_attr(&mut e, r_ns, "r:id", Some(entry.r_id()));
            el.append_child(e).expect("append id list entry");
        }
    }
}

/// The presentation's slide size (`p:sldSz`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideSize {
    cx: u64,
    cy: u64,
    size_type: Option<ST_Xstring>,
}

impl SlideSize {
    /// Create a slide size from EMU extents.
    pub fn new(cx: u64, cy: u64) -> Self {
        Self {
            cx,
            cy,
            size_type: None,
        }
    }

    /// The slide width in EMUs (`cx`).
    pub fn cx(&self) -> u64 {
        self.cx
    }

    /// Set the slide width.
    pub fn set_cx(&mut self, v: u64) {
        self.cx = v;
    }

    /// The slide height in EMUs (`cy`).
    pub fn cy(&self) -> u64 {
        self.cy
    }

    /// Set the slide height.
    pub fn set_cy(&mut self, v: u64) {
        self.cy = v;
    }

    /// The slide size type (`type`).
    pub fn size_type(&self) -> Option<&ST_Xstring> {
        self.size_type.as_ref()
    }

    /// Set the slide size type.
    pub fn set_size_type(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.size_type = v.map(Into::into);
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let cx = attr(el, "cx").ok_or_else(|| unsupported("missing cx attribute on p:sldSz"))?;
        let cy = attr(el, "cy").ok_or_else(|| unsupported("missing cy attribute on p:sldSz"))?;
        let size_type = attr(el, "type").map(ST_Xstring::from);
        Ok(Self {
            cx: cx
                .trim()
                .parse::<u64>()
                .map_err(|_| OOXMLPartError::SimpleType(format!("invalid cx: {cx}")))?,
            cy: cy
                .trim()
                .parse::<u64>()
                .map_err(|_| OOXMLPartError::SimpleType(format!("invalid cy: {cy}")))?,
            size_type,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        let mut e = doc
            .create_element("p:sldSz", Some(ns.into()))
            .expect("p:sldSz");
        set_unsigned_attr(&mut e, "cx", Some(self.cx));
        set_unsigned_attr(&mut e, "cy", Some(self.cy));
        if let Some(v) = &self.size_type {
            e.set_attribute("type", None, Some(v.format()))
                .expect("set type attribute");
        }
        el.append_child(e).expect("append p:sldSz");
    }
}

/// The presentation's kinsoku settings (`p:kinsoku`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kinsoku {
    lang: Option<ST_Xstring>,
    inval_st_chars: ST_Xstring,
    inval_end_chars: ST_Xstring,
}

impl Kinsoku {
    /// Create kinsoku settings from the invalid start/end character sets.
    pub fn new(
        inval_st_chars: impl Into<ST_Xstring>,
        inval_end_chars: impl Into<ST_Xstring>,
    ) -> Self {
        Self {
            lang: None,
            inval_st_chars: inval_st_chars.into(),
            inval_end_chars: inval_end_chars.into(),
        }
    }

    /// The language (`lang`).
    pub fn lang(&self) -> Option<&ST_Xstring> {
        self.lang.as_ref()
    }

    /// Set the language.
    pub fn set_lang(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.lang = v.map(Into::into);
    }

    /// The invalid start-character set (`invalStChars`).
    pub fn inval_st_chars(&self) -> &ST_Xstring {
        &self.inval_st_chars
    }

    /// Set the invalid start-character set.
    pub fn set_inval_st_chars(&mut self, v: impl Into<ST_Xstring>) {
        self.inval_st_chars = v.into();
    }

    /// The invalid end-character set (`invalEndChars`).
    pub fn inval_end_chars(&self) -> &ST_Xstring {
        &self.inval_end_chars
    }

    /// Set the invalid end-character set.
    pub fn set_inval_end_chars(&mut self, v: impl Into<ST_Xstring>) {
        self.inval_end_chars = v.into();
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let lang = attr(el, "lang").map(ST_Xstring::from);
        let inval_st_chars = attr(el, "invalStChars")
            .map(ST_Xstring::from)
            .ok_or_else(|| unsupported("missing invalStChars attribute on p:kinsoku"))?;
        let inval_end_chars = attr(el, "invalEndChars")
            .map(ST_Xstring::from)
            .ok_or_else(|| unsupported("missing invalEndChars attribute on p:kinsoku"))?;
        Ok(Self {
            lang,
            inval_st_chars,
            inval_end_chars,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        let mut e = doc
            .create_element("p:kinsoku", Some(ns.into()))
            .expect("p:kinsoku");
        set_literal_attr(&mut e, "lang", self.lang.as_ref());
        e.set_attribute("invalStChars", None, Some(self.inval_st_chars.format()))
            .expect("set invalStChars attribute");
        e.set_attribute("invalEndChars", None, Some(self.inval_end_chars.format()))
            .expect("set invalEndChars attribute");
        el.append_child(e).expect("append p:kinsoku");
    }
}

/// The PresentationML `p:presentation` part.
#[derive(Debug, Clone, PartialEq)]
pub struct Presentation {
    conformance: ConformanceClass,
    server_zoom: Option<ST_Xstring>,
    first_slide_num: Option<i64>,
    show_special_pls_on_title_sld: Option<bool>,
    rtl: Option<bool>,
    remove_personal_info_on_save: Option<bool>,
    compat_mode: Option<bool>,
    strict_first_and_last_chars: Option<bool>,
    embed_true_type_fonts: Option<bool>,
    save_subset_fonts: Option<bool>,
    auto_compress_pictures: Option<bool>,
    bookmark_id_seed: Option<u64>,
    conformance_attr: Option<ST_Xstring>,
    sld_master_id_lst: Option<PresentationIdList>,
    notes_master_id_lst: Option<PresentationIdList>,
    handout_master_id_lst: Option<PresentationIdList>,
    sld_id_lst: Option<PresentationIdList>,
    sld_sz: Option<SlideSize>,
    notes_sz: PosSize2D,
    smart_tags: Option<ST_RelationshipId>,
    embedded_font_lst: Option<EmbeddedFontList>,
    cust_show_lst: Option<CustomShowList>,
    photo_album: Option<PhotoAlbum>,
    cust_data_lst: Option<CustomerDataList>,
    kinsoku: Option<Kinsoku>,
    default_text_style: Option<TextListStyle>,
    modify_verifier: Option<ModifyVerifier>,
    ext_lst: Option<Fragment>,
}

impl Default for Presentation {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl Presentation {
    /// Create a new empty presentation with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            server_zoom: None,
            first_slide_num: None,
            show_special_pls_on_title_sld: None,
            rtl: None,
            remove_personal_info_on_save: None,
            compat_mode: None,
            strict_first_and_last_chars: None,
            embed_true_type_fonts: None,
            save_subset_fonts: None,
            auto_compress_pictures: None,
            bookmark_id_seed: None,
            conformance_attr: None,
            sld_master_id_lst: None,
            notes_master_id_lst: None,
            handout_master_id_lst: None,
            sld_id_lst: None,
            sld_sz: None,
            notes_sz: PosSize2D::new(0, 0),
            smart_tags: None,
            embedded_font_lst: None,
            cust_show_lst: None,
            photo_album: None,
            cust_data_lst: None,
            kinsoku: None,
            default_text_style: None,
            modify_verifier: None,
            ext_lst: None,
        }
    }

    /// The conformance class this presentation targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            P_NS
        } else {
            P_NS_TRANSITIONAL
        }
    }

    /// Parse a PresentationML presentation from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the current model. Children the
    /// current model does not implement are dropped.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLPresentation, conformance, xml)?;
        Self::build(&root, conformance)
    }

    /// Parse without RELAX NG validation.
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
        if root.local_name().as_ref() != "presentation" {
            return Err(unsupported(format!(
                "expected <presentation> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "presentation root namespace does not match conformance {conformance:?} (expected {expected_ns})"
            )));
        }
        let server_zoom = attr(root, "serverZoom").map(ST_Xstring::from);
        let first_slide_num = attr_int(root, "firstSlideNum")?;
        let show_special_pls_on_title_sld = parse_bool(root, "showSpecialPlsOnTitleSld")?;
        let rtl = parse_bool(root, "rtl")?;
        let remove_personal_info_on_save = parse_bool(root, "removePersonalInfoOnSave")?;
        let compat_mode = parse_bool(root, "compatMode")?;
        let strict_first_and_last_chars = parse_bool(root, "strictFirstAndLastChars")?;
        let embed_true_type_fonts = parse_bool(root, "embedTrueTypeFonts")?;
        let save_subset_fonts = parse_bool(root, "saveSubsetFonts")?;
        let auto_compress_pictures = parse_bool(root, "autoCompressPictures")?;
        let bookmark_id_seed = attr_unsigned_int(root, "bookmarkIdSeed")?;
        let conformance_attr = attr(root, "conformance").map(ST_Xstring::from);
        let mut sld_master_id_lst = None;
        let mut notes_master_id_lst = None;
        let mut handout_master_id_lst = None;
        let mut sld_id_lst = None;
        let mut sld_sz = None;
        let mut notes_sz = None;
        let mut smart_tags = None;
        let mut embedded_font_lst = None;
        let mut cust_show_lst = None;
        let mut photo_album = None;
        let mut cust_data_lst = None;
        let mut kinsoku = None;
        let mut default_text_style = None;
        let mut modify_verifier = None;
        let mut ext_lst = None;
        let a_ns = a_ns_for(expected_ns);
        let dml_ns = Ns {
            a: a_ns,
            ..Ns::for_a(conformance)
        };
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "sldMasterIdLst" if sld_master_id_lst.is_none() => {
                    sld_master_id_lst = Some(PresentationIdList::build(&child, false)?);
                }
                "notesMasterIdLst" if notes_master_id_lst.is_none() => {
                    notes_master_id_lst = Some(PresentationIdList::build(&child, false)?);
                }
                "handoutMasterIdLst" if handout_master_id_lst.is_none() => {
                    handout_master_id_lst = Some(PresentationIdList::build(&child, false)?);
                }
                "sldIdLst" if sld_id_lst.is_none() => {
                    sld_id_lst = Some(PresentationIdList::build(&child, true)?);
                }
                "sldSz" if sld_sz.is_none() => {
                    sld_sz = Some(SlideSize::build(&child)?);
                }
                "notesSz" if notes_sz.is_none() => {
                    notes_sz = Some(PosSize2D::build(&child, &dml_ns)?);
                }
                "kinsoku" if kinsoku.is_none() => {
                    kinsoku = Some(Kinsoku::build(&child)?);
                }
                "smartTags" if smart_tags.is_none() => {
                    let rid = relationship_attr(&child)
                        .ok_or_else(|| unsupported("missing r:id on p:smartTags"))?;
                    smart_tags = Some(ST_RelationshipId::parse(&rid)?);
                }
                "embeddedFontLst" if embedded_font_lst.is_none() => {
                    embedded_font_lst = Some(EmbeddedFontList::build(&child, conformance)?);
                }
                "custShowLst" if cust_show_lst.is_none() => {
                    cust_show_lst = Some(CustomShowList::build(&child, conformance)?);
                }
                "photoAlbum" if photo_album.is_none() => {
                    photo_album = Some(PhotoAlbum::build(&child, conformance)?);
                }
                "custDataLst" if cust_data_lst.is_none() => {
                    cust_data_lst = Some(CustomerDataList::build(&child, conformance)?);
                }
                "defaultTextStyle" if default_text_style.is_none() => {
                    default_text_style = Some(TextListStyle::build(&child, conformance)?);
                }
                "modifyVerifier" if modify_verifier.is_none() => {
                    modify_verifier = Some(ModifyVerifier::build(&child, conformance)?);
                }
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        let Some(notes_sz) = notes_sz else {
            return Err(unsupported(
                "missing required <notesSz> element in presentation",
            ));
        };
        Ok(Self {
            conformance,
            server_zoom,
            first_slide_num,
            show_special_pls_on_title_sld,
            rtl,
            remove_personal_info_on_save,
            compat_mode,
            strict_first_and_last_chars,
            embed_true_type_fonts,
            save_subset_fonts,
            auto_compress_pictures,
            bookmark_id_seed,
            conformance_attr,
            sld_master_id_lst,
            notes_master_id_lst,
            handout_master_id_lst,
            sld_id_lst,
            sld_sz,
            notes_sz,
            kinsoku,
            smart_tags,
            embedded_font_lst,
            cust_show_lst,
            photo_album,
            cust_data_lst,
            default_text_style,
            modify_verifier,
            ext_lst,
        })
    }

    /// Serialize the presentation to an XML string.
    ///
    /// The default namespace used is determined by the conformance class.
    /// Children that are not set are omitted.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let r_ns = r_ns_for(ns);
        let mut root = doc
            .create_element("p:presentation", Some(ns.into()))
            .expect("p:presentation");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        root.declare_namespace(Some("r"), r_ns).expect("xmlns:r");
        set_str_attr(
            &mut root,
            "serverZoom",
            self.server_zoom.as_ref().map(|v| v.format()),
        );
        set_int_attr(&mut root, "firstSlideNum", self.first_slide_num);
        set_bool_attr(
            &mut root,
            "showSpecialPlsOnTitleSld",
            self.show_special_pls_on_title_sld,
        );
        set_bool_attr(&mut root, "rtl", self.rtl);
        set_bool_attr(
            &mut root,
            "removePersonalInfoOnSave",
            self.remove_personal_info_on_save,
        );
        set_bool_attr(&mut root, "compatMode", self.compat_mode);
        set_bool_attr(
            &mut root,
            "strictFirstAndLastChars",
            self.strict_first_and_last_chars,
        );
        set_bool_attr(&mut root, "embedTrueTypeFonts", self.embed_true_type_fonts);
        set_bool_attr(&mut root, "saveSubsetFonts", self.save_subset_fonts);
        set_bool_attr(
            &mut root,
            "autoCompressPictures",
            self.auto_compress_pictures,
        );
        set_unsigned_attr(&mut root, "bookmarkIdSeed", self.bookmark_id_seed);
        set_str_attr(
            &mut root,
            "conformance",
            self.conformance_attr.as_ref().map(|v| v.format()),
        );
        if let Some(v) = &self.sld_master_id_lst {
            let mut el = doc
                .create_element("p:sldMasterIdLst", Some(ns.into()))
                .expect("p:sldMasterIdLst");
            v.append(&mut el, &doc, ns, r_ns);
            root.append_child(el).expect("append p:sldMasterIdLst");
        }
        if let Some(v) = &self.notes_master_id_lst {
            let mut el = doc
                .create_element("p:notesMasterIdLst", Some(ns.into()))
                .expect("p:notesMasterIdLst");
            v.append(&mut el, &doc, ns, r_ns);
            root.append_child(el).expect("append p:notesMasterIdLst");
        }
        if let Some(v) = &self.handout_master_id_lst {
            let mut el = doc
                .create_element("p:handoutMasterIdLst", Some(ns.into()))
                .expect("p:handoutMasterIdLst");
            v.append(&mut el, &doc, ns, r_ns);
            root.append_child(el).expect("append p:handoutMasterIdLst");
        }
        if let Some(v) = &self.sld_id_lst {
            let mut el = doc
                .create_element("p:sldIdLst", Some(ns.into()))
                .expect("p:sldIdLst");
            v.append(&mut el, &doc, ns, r_ns);
            root.append_child(el).expect("append p:sldIdLst");
        }
        if let Some(v) = &self.sld_sz {
            v.append(&mut root, &doc, ns);
        }
        let a_ns = a_ns_for(ns);
        let dml_ns = Ns {
            a: a_ns,
            ..Ns::for_a(self.conformance)
        };
        let mut notes_sz_el = doc
            .create_element("p:notesSz", Some(a_ns.into()))
            .expect("p:notesSz");
        self.notes_sz.append(&mut notes_sz_el, &dml_ns);
        root.append_child(notes_sz_el).expect("append p:notesSz");
        if let Some(v) = &self.smart_tags {
            let mut el = doc
                .create_element("p:smartTags", Some(ns.into()))
                .expect("p:smartTags");
            el.declare_namespace(Some("r"), r_ns).expect("xmlns:r");
            set_r_attr(&mut el, r_ns, "r:id", Some(v));
            root.append_child(el).expect("append p:smartTags");
        }
        if let Some(v) = &self.embedded_font_lst {
            let xml = v.to_xml();
            let fragment = Fragment::new(xml);
            fragment.append_into(&mut root);
        }
        if let Some(v) = &self.cust_show_lst {
            let xml = v.to_xml();
            let fragment = Fragment::new(xml);
            fragment.append_into(&mut root);
        }
        if let Some(v) = &self.photo_album {
            let xml = v.to_xml();
            let fragment = Fragment::new(xml);
            fragment.append_into(&mut root);
        }
        if let Some(v) = &self.cust_data_lst {
            let xml = v.to_xml();
            let fragment = Fragment::new(xml);
            fragment.append_into(&mut root);
        }
        if let Some(v) = &self.kinsoku {
            v.append(&mut root, &doc, ns);
        }
        if let Some(v) = &self.default_text_style {
            let mut el = doc
                .create_element("p:defaultTextStyle", Some(ns.into()))
                .expect("p:defaultTextStyle");
            v.append_children(&mut el);
            root.append_child(el).expect("append p:defaultTextStyle");
        }
        if let Some(v) = &self.modify_verifier {
            let xml = v.to_xml();
            let fragment = Fragment::new(xml);
            fragment.append_into(&mut root);
        }
        if let Some(v) = &self.ext_lst {
            let mut el = doc
                .create_element("p:extLst", Some(ns.into()))
                .expect("p:extLst");
            v.append_into(&mut el);
            root.append_child(el).expect("append p:extLst");
        }
        doc.append_child(root).expect("append p:presentation");
        doc.to_string()
    }

    /// The server zoom (`@serverZoom`).
    pub fn server_zoom(&self) -> Option<&ST_Xstring> {
        self.server_zoom.as_ref()
    }

    /// Set the server zoom.
    pub fn set_server_zoom(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.server_zoom = v.map(Into::into);
    }

    /// The first slide number (`@firstSlideNum`).
    pub fn first_slide_num(&self) -> Option<i64> {
        self.first_slide_num
    }

    /// Set the first slide number.
    pub fn set_first_slide_num(&mut self, v: Option<i64>) {
        self.first_slide_num = v;
    }

    /// Whether to show special placeholders on title slides
    /// (`@showSpecialPlsOnTitleSld`).
    pub fn show_special_pls_on_title_sld(&self) -> Option<bool> {
        self.show_special_pls_on_title_sld
    }

    /// Set the special-placeholder-on-title-slides flag.
    pub fn set_show_special_pls_on_title_sld(&mut self, v: Option<bool>) {
        self.show_special_pls_on_title_sld = v;
    }

    /// Whether the presentation is right-to-left (`@rtl`).
    pub fn rtl(&self) -> Option<bool> {
        self.rtl
    }

    /// Set the right-to-left flag.
    pub fn set_rtl(&mut self, v: Option<bool>) {
        self.rtl = v;
    }

    /// Whether to remove personal info on save
    /// (`@removePersonalInfoOnSave`).
    pub fn remove_personal_info_on_save(&self) -> Option<bool> {
        self.remove_personal_info_on_save
    }

    /// Set the remove-personal-info-on-save flag.
    pub fn set_remove_personal_info_on_save(&mut self, v: Option<bool>) {
        self.remove_personal_info_on_save = v;
    }

    /// Whether compatibility mode is on (`@compatMode`).
    pub fn compat_mode(&self) -> Option<bool> {
        self.compat_mode
    }

    /// Set the compatibility-mode flag.
    pub fn set_compat_mode(&mut self, v: Option<bool>) {
        self.compat_mode = v;
    }

    /// Whether the first/last character rules are strict
    /// (`@strictFirstAndLastChars`).
    pub fn strict_first_and_last_chars(&self) -> Option<bool> {
        self.strict_first_and_last_chars
    }

    /// Set the strict-first-and-last-chars flag.
    pub fn set_strict_first_and_last_chars(&mut self, v: Option<bool>) {
        self.strict_first_and_last_chars = v;
    }

    /// Whether to embed TrueType fonts (`@embedTrueTypeFonts`).
    pub fn embed_true_type_fonts(&self) -> Option<bool> {
        self.embed_true_type_fonts
    }

    /// Set the embed-TrueType-fonts flag.
    pub fn set_embed_true_type_fonts(&mut self, v: Option<bool>) {
        self.embed_true_type_fonts = v;
    }

    /// Whether to save subset fonts (`@saveSubsetFonts`).
    pub fn save_subset_fonts(&self) -> Option<bool> {
        self.save_subset_fonts
    }

    /// Set the save-subset-fonts flag.
    pub fn set_save_subset_fonts(&mut self, v: Option<bool>) {
        self.save_subset_fonts = v;
    }

    /// Whether to auto-compress pictures (`@autoCompressPictures`).
    pub fn auto_compress_pictures(&self) -> Option<bool> {
        self.auto_compress_pictures
    }

    /// Set the auto-compress-pictures flag.
    pub fn set_auto_compress_pictures(&mut self, v: Option<bool>) {
        self.auto_compress_pictures = v;
    }

    /// The bookmark ID seed (`@bookmarkIdSeed`).
    pub fn bookmark_id_seed(&self) -> Option<u64> {
        self.bookmark_id_seed
    }

    /// Set the bookmark ID seed.
    pub fn set_bookmark_id_seed(&mut self, v: Option<u64>) {
        self.bookmark_id_seed = v;
    }

    /// The conformance attribute (`@conformance`).
    pub fn conformance_attr(&self) -> Option<&ST_Xstring> {
        self.conformance_attr.as_ref()
    }

    /// Set the conformance attribute.
    pub fn set_conformance_attr(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.conformance_attr = v.map(Into::into);
    }

    /// The slide-master ID list (`p:sldMasterIdLst`).
    pub fn sld_master_id_lst(&self) -> Option<&PresentationIdList> {
        self.sld_master_id_lst.as_ref()
    }

    /// The slide-master ID list (`p:sldMasterIdLst`), mutably. Creates the
    /// list if absent.
    pub fn sld_master_id_lst_mut(&mut self) -> &mut PresentationIdList {
        if self.sld_master_id_lst.is_none() {
            self.sld_master_id_lst = Some(PresentationIdList::new());
        }
        self.sld_master_id_lst
            .as_mut()
            .expect("sldMasterIdLst must exist after initialization")
    }

    /// Set the slide-master ID list.
    pub fn set_sld_master_id_lst(&mut self, v: Option<PresentationIdList>) {
        self.sld_master_id_lst = v;
    }

    /// The notes-master ID list (`p:notesMasterIdLst`).
    pub fn notes_master_id_lst(&self) -> Option<&PresentationIdList> {
        self.notes_master_id_lst.as_ref()
    }

    /// The notes-master ID list (`p:notesMasterIdLst`), mutably. Creates the
    /// list if absent.
    pub fn notes_master_id_lst_mut(&mut self) -> &mut PresentationIdList {
        if self.notes_master_id_lst.is_none() {
            self.notes_master_id_lst = Some(PresentationIdList::new());
        }
        self.notes_master_id_lst
            .as_mut()
            .expect("notesMasterIdLst must exist after initialization")
    }

    /// Set the notes-master ID list.
    pub fn set_notes_master_id_lst(&mut self, v: Option<PresentationIdList>) {
        self.notes_master_id_lst = v;
    }

    /// The handout-master ID list (`p:handoutMasterIdLst`).
    pub fn handout_master_id_lst(&self) -> Option<&PresentationIdList> {
        self.handout_master_id_lst.as_ref()
    }

    /// Set the handout-master ID list.
    pub fn set_handout_master_id_lst(&mut self, v: Option<PresentationIdList>) {
        self.handout_master_id_lst = v;
    }

    /// The handout-master ID list (`p:handoutMasterIdLst`), mutably. Creates the
    /// list if absent.
    pub fn handout_master_id_lst_mut(&mut self) -> &mut PresentationIdList {
        if self.handout_master_id_lst.is_none() {
            self.handout_master_id_lst = Some(PresentationIdList::new());
        }
        self.handout_master_id_lst
            .as_mut()
            .expect("handoutMasterIdLst must exist after initialization")
    }

    /// The slide ID list (`p:sldIdLst`).
    pub fn sld_id_lst(&self) -> Option<&PresentationIdList> {
        self.sld_id_lst.as_ref()
    }

    /// The slide ID list (`p:sldIdLst`), mutably. Creates the list if absent.
    pub fn sld_id_lst_mut(&mut self) -> &mut PresentationIdList {
        if self.sld_id_lst.is_none() {
            self.sld_id_lst = Some(PresentationIdList::new());
        }
        self.sld_id_lst
            .as_mut()
            .expect("sldIdLst must exist after initialization")
    }

    /// Set the slide ID list.
    pub fn set_sld_id_lst(&mut self, v: Option<PresentationIdList>) {
        self.sld_id_lst = v;
    }

    /// The slide size (`p:sldSz`).
    pub fn sld_sz(&self) -> Option<&SlideSize> {
        self.sld_sz.as_ref()
    }

    /// Set the slide size.
    pub fn set_sld_sz(&mut self, v: Option<SlideSize>) {
        self.sld_sz = v;
    }

    /// The notes size (`p:notesSz`).
    pub fn notes_sz(&self) -> &PosSize2D {
        &self.notes_sz
    }

    /// Set the notes size.
    pub fn set_notes_sz(&mut self, v: PosSize2D) {
        self.notes_sz = v;
    }

    /// The kinsoku settings (`p:kinsoku`).
    pub fn kinsoku(&self) -> Option<&Kinsoku> {
        self.kinsoku.as_ref()
    }

    /// Set the kinsoku settings.
    pub fn set_kinsoku(&mut self, v: Option<Kinsoku>) {
        self.kinsoku = v;
    }

    /// The smart tags (`p:smartTags`): a relationship id referencing the
    /// smart-tags definition part.
    pub fn smart_tags(&self) -> Option<&ST_RelationshipId> {
        self.smart_tags.as_ref()
    }

    /// Set the smart tags relationship, or `None` to clear.
    pub fn set_smart_tags(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.smart_tags = v.map(Into::into);
    }

    /// The embedded font list (`p:embeddedFontLst`).
    pub fn embedded_font_lst(&self) -> Option<&EmbeddedFontList> {
        self.embedded_font_lst.as_ref()
    }

    /// Set the embedded font list.
    pub fn set_embedded_font_lst(&mut self, v: Option<EmbeddedFontList>) {
        self.embedded_font_lst = v;
    }

    /// The custom-show list (`p:custShowLst`).
    pub fn cust_show_lst(&self) -> Option<&CustomShowList> {
        self.cust_show_lst.as_ref()
    }

    /// Set the custom-show list.
    pub fn set_cust_show_lst(&mut self, v: Option<CustomShowList>) {
        self.cust_show_lst = v;
    }

    /// The photo album (`p:photoAlbum`).
    pub fn photo_album(&self) -> Option<&PhotoAlbum> {
        self.photo_album.as_ref()
    }

    /// Set the photo album.
    pub fn set_photo_album(&mut self, v: Option<PhotoAlbum>) {
        self.photo_album = v;
    }

    /// The customer-data list (`p:custDataLst`).
    pub fn cust_data_lst(&self) -> Option<&CustomerDataList> {
        self.cust_data_lst.as_ref()
    }

    /// Set the customer-data list.
    pub fn set_cust_data_lst(&mut self, v: Option<CustomerDataList>) {
        self.cust_data_lst = v;
    }

    /// The default text style (`p:defaultTextStyle`).
    pub fn default_text_style(&self) -> Option<&TextListStyle> {
        self.default_text_style.as_ref()
    }

    /// Set the default text style.
    pub fn set_default_text_style(&mut self, v: Option<TextListStyle>) {
        self.default_text_style = v;
    }

    /// The modify verifier (`p:modifyVerifier`).
    pub fn modify_verifier(&self) -> Option<&ModifyVerifier> {
        self.modify_verifier.as_ref()
    }

    /// Set the modify verifier.
    pub fn set_modify_verifier(&mut self, v: Option<ModifyVerifier>) {
        self.modify_verifier = v;
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }
}

// ===========================================================================
// Slide parts
// ===========================================================================

/// The PresentationML slide part (`p:sld`).
///
/// Models the `p:sld` root element: the common slide data (`p:cSld`) plus the
/// optional color-map override, transition, timing, and extension-list
/// children. The shape tree (`p:cSld/p:spTree`) and the transition are kept as
/// lossless [`Fragment`]s.
#[derive(Debug, Clone, PartialEq)]
pub struct Slide {
    conformance: ConformanceClass,
    show_master_sp: Option<bool>,
    show_master_ph_anim: Option<bool>,
    show: Option<bool>,
    c_sld: CommonSlideData,
    clr_map_ovr: Option<Fragment>,
    transition: Option<Fragment>,
    timing: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl Default for Slide {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl Slide {
    /// Create a new empty slide with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            show_master_sp: None,
            show_master_ph_anim: None,
            show: None,
            c_sld: CommonSlideData::with_conformance(conformance),
            clr_map_ovr: None,
            transition: None,
            timing: None,
            ext_lst: None,
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// Whether shapes from the slide master are shown (`@showMasterSp`).
    pub fn show_master_sp(&self) -> Option<bool> {
        self.show_master_sp
    }

    /// Set the show-master-shapes flag.
    pub fn set_show_master_sp(&mut self, v: Option<bool>) {
        self.show_master_sp = v;
    }

    /// Whether master placeholder animations are shown
    /// (`@showMasterPhAnim`).
    pub fn show_master_ph_anim(&self) -> Option<bool> {
        self.show_master_ph_anim
    }

    /// Set the show-master-placeholder-animation flag.
    pub fn set_show_master_ph_anim(&mut self, v: Option<bool>) {
        self.show_master_ph_anim = v;
    }

    /// Whether the slide is shown (`@show`).
    pub fn show(&self) -> Option<bool> {
        self.show
    }

    /// Set the show flag.
    pub fn set_show(&mut self, v: Option<bool>) {
        self.show = v;
    }

    /// The common slide data (`p:cSld`).
    pub fn c_sld(&self) -> &CommonSlideData {
        &self.c_sld
    }

    /// The common slide data, mutably.
    pub fn c_sld_mut(&mut self) -> &mut CommonSlideData {
        &mut self.c_sld
    }

    /// The color-map override (`p:clrMapOvr`), as a lossless fragment.
    pub fn clr_map_ovr(&self) -> Option<&Fragment> {
        self.clr_map_ovr.as_ref()
    }

    /// Set the color-map override.
    pub fn set_clr_map_ovr(&mut self, v: Option<impl Into<Fragment>>) {
        self.clr_map_ovr = v.map(Into::into);
    }

    /// The slide transition (`p:transition`), as a lossless fragment.
    pub fn transition(&self) -> Option<&Fragment> {
        self.transition.as_ref()
    }

    /// Set the slide transition.
    pub fn set_transition(&mut self, v: Option<impl Into<Fragment>>) {
        self.transition = v.map(Into::into);
    }

    /// The slide timing (`p:timing`), as a lossless fragment.
    pub fn timing(&self) -> Option<&Fragment> {
        self.timing.as_ref()
    }

    /// Set the slide timing.
    pub fn set_timing(&mut self, v: Option<impl Into<Fragment>>) {
        self.timing = v.map(Into::into);
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    /// Parse a PresentationML slide from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the current model. Children the
    /// current model does not implement are dropped.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:sld` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLSlide, conformance, xml)?;
        Self::build(&root, conformance)
    }

    fn build(root: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if root.local_name().as_ref() != "sld" {
            return Err(unsupported(format!(
                "expected <sld> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "slide root namespace does not match conformance {conformance:?} (expected {expected_ns})"
            )));
        }
        let show_master_sp = parse_bool(root, "showMasterSp")?;
        let show_master_ph_anim = parse_bool(root, "showMasterPhAnim")?;
        let show = parse_bool(root, "show")?;
        let mut c_sld = None;
        let mut clr_map_ovr = None;
        let mut transition = None;
        let mut timing = None;
        let mut ext_lst = None;
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "cSld" if c_sld.is_none() => {
                    c_sld = Some(CommonSlideData::build(&child, conformance)?);
                }
                "clrMapOvr" if clr_map_ovr.is_none() => {
                    clr_map_ovr = Some(Fragment::from_element(&child));
                }
                "transition" if transition.is_none() => {
                    transition = Some(Fragment::from_element(&child));
                }
                "timing" if timing.is_none() => {
                    timing = Some(Fragment::from_element(&child));
                }
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        let c_sld = c_sld.ok_or_else(|| unsupported("missing <cSld> on p:sld"))?;
        Ok(Self {
            conformance,
            show_master_sp,
            show_master_ph_anim,
            show,
            c_sld,
            clr_map_ovr,
            transition,
            timing,
            ext_lst,
        })
    }

    /// Serialize the slide to an XML string.
    ///
    /// The default namespace used is determined by the conformance class.
    /// Children that are not set are omitted.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc.create_element("p:sld", Some(ns.into())).expect("p:sld");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        set_bool_attr(&mut root, "showMasterSp", self.show_master_sp);
        set_bool_attr(&mut root, "showMasterPhAnim", self.show_master_ph_anim);
        set_bool_attr(&mut root, "show", self.show);
        let c_sld_el = self.c_sld.to_element(&doc, self.conformance);
        root.append_child(c_sld_el).expect("append p:cSld");
        if let Some(v) = &self.clr_map_ovr {
            let mut el = doc
                .create_element("p:clrMapOvr", Some(ns.into()))
                .expect("p:clrMapOvr");
            v.append_into(&mut el);
            root.append_child(el).expect("append p:clrMapOvr");
        }
        if let Some(v) = &self.transition {
            let mut el = doc
                .create_element("p:transition", Some(ns.into()))
                .expect("p:transition");
            v.append_into(&mut el);
            root.append_child(el).expect("append p:transition");
        }
        if let Some(v) = &self.timing {
            let mut el = doc
                .create_element("p:timing", Some(ns.into()))
                .expect("p:timing");
            v.append_into(&mut el);
            root.append_child(el).expect("append p:timing");
        }
        if let Some(v) = &self.ext_lst {
            let mut el = doc
                .create_element("p:extLst", Some(ns.into()))
                .expect("p:extLst");
            v.append_into(&mut el);
            root.append_child(el).expect("append p:extLst");
        }
        doc.append_child(root).expect("append p:sld");
        doc.to_string()
    }
}

/// The common slide data (`p:cSld`): the shape tree plus the optional
/// background, customer-data list, controls, and extension list.
#[derive(Debug, Clone, PartialEq)]
pub struct CommonSlideData {
    conformance: ConformanceClass,
    name: Option<ST_Xstring>,
    bg: Option<Fragment>,
    sp_tree: Fragment,
    cust_data_lst: Option<Fragment>,
    controls: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl CommonSlideData {
    /// Create empty common slide data with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            name: None,
            bg: None,
            sp_tree: Fragment::new(empty_sp_tree(conformance)),
            cust_data_lst: None,
            controls: None,
            ext_lst: None,
        }
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let name = attr(el, "name").map(ST_Xstring::from);
        let mut bg = None;
        let mut sp_tree = None;
        let mut cust_data_lst = None;
        let mut controls = None;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(P_NS)
                && child.namespace_name().as_deref() != Some(P_NS_TRANSITIONAL)
            {
                continue;
            }
            match child.local_name().as_ref() {
                "bg" if bg.is_none() => bg = Some(Fragment::from_element(&child)),
                "spTree" if sp_tree.is_none() => sp_tree = Some(Fragment::from_element(&child)),
                "custDataLst" if cust_data_lst.is_none() => {
                    cust_data_lst = Some(Fragment::from_element(&child));
                }
                "controls" if controls.is_none() => controls = Some(Fragment::from_element(&child)),
                "extLst" if ext_lst.is_none() => ext_lst = Some(Fragment::from_element(&child)),
                _ => {}
            }
        }
        let sp_tree = sp_tree.ok_or_else(|| unsupported("missing <spTree> on p:cSld"))?;
        Ok(Self {
            conformance,
            name,
            bg,
            sp_tree,
            cust_data_lst,
            controls,
            ext_lst,
        })
    }

    fn to_element(
        &self,
        doc: &anyxml::tree::Document,
        conformance: ConformanceClass,
    ) -> XmlElement {
        let ns = Presentation::expected_ns(conformance);
        let mut el = doc
            .create_element("p:cSld", Some(ns.into()))
            .expect("p:cSld");
        set_literal_attr(&mut el, "name", self.name.as_ref());
        if let Some(v) = &self.bg {
            let mut bg_el = doc.create_element("p:bg", Some(ns.into())).expect("p:bg");
            v.append_into(&mut bg_el);
            el.append_child(bg_el).expect("append p:bg");
        }
        self.sp_tree.append_into(&mut el);
        if let Some(v) = &self.cust_data_lst {
            let mut el2 = doc
                .create_element("p:custDataLst", Some(ns.into()))
                .expect("p:custDataLst");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append p:custDataLst");
        }
        if let Some(v) = &self.controls {
            let mut el2 = doc
                .create_element("p:controls", Some(ns.into()))
                .expect("p:controls");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append p:controls");
        }
        if let Some(v) = &self.ext_lst {
            let mut el2 = doc
                .create_element("p:extLst", Some(ns.into()))
                .expect("p:extLst");
            v.append_into(&mut el2);
            el.append_child(el2).expect("append p:extLst");
        }
        el
    }

    /// The slide name (`@name`).
    pub fn name(&self) -> Option<&ST_Xstring> {
        self.name.as_ref()
    }

    /// Set the slide name.
    pub fn set_name(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.name = v.map(Into::into);
    }

    /// The background (`p:bg`), as a lossless fragment.
    pub fn bg(&self) -> Option<&Fragment> {
        self.bg.as_ref()
    }

    /// Set the background.
    pub fn set_bg(&mut self, v: Option<impl Into<Fragment>>) {
        self.bg = v.map(Into::into);
    }

    /// The shape tree (`p:spTree`), as a lossless fragment.
    pub fn sp_tree(&self) -> &Fragment {
        &self.sp_tree
    }

    /// Replace the shape tree.
    pub fn set_sp_tree(&mut self, v: impl Into<Fragment>) {
        self.sp_tree = v.into();
    }

    /// The customer-data list (`p:custDataLst`), as a lossless fragment.
    pub fn cust_data_lst(&self) -> Option<&Fragment> {
        self.cust_data_lst.as_ref()
    }

    /// Set the customer-data list.
    pub fn set_cust_data_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.cust_data_lst = v.map(Into::into);
    }

    /// The controls (`p:controls`), as a lossless fragment.
    pub fn controls(&self) -> Option<&Fragment> {
        self.controls.as_ref()
    }

    /// Set the controls.
    pub fn set_controls(&mut self, v: Option<impl Into<Fragment>>) {
        self.controls = v.map(Into::into);
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }
}

/// An empty shape tree for the given conformance class, used as the default
/// `p:spTree`.
fn empty_sp_tree(conformance: ConformanceClass) -> &'static str {
    match conformance {
        ConformanceClass::Strict => EMPTY_SP_TREE_STRICT,
        ConformanceClass::Transitional => EMPTY_SP_TREE_TRANSITIONAL,
    }
}

/// An empty strict-conformance shape tree.
const EMPTY_SP_TREE_STRICT: &str = concat!(
    "<p:spTree xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
    "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\">",
    "<p:nvGrpSpPr>",
    "<p:cNvPr id=\"0\" name=\"\"/>",
    "<p:cNvGrpSpPr/>",
    "<p:nvPr/>",
    "</p:nvGrpSpPr>",
    "<p:grpSpPr/>",
    "</p:spTree>",
);

/// An empty transitional-conformance shape tree.
const EMPTY_SP_TREE_TRANSITIONAL: &str = concat!(
    "<p:spTree xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
    "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">",
    "<p:nvGrpSpPr>",
    "<p:cNvPr id=\"0\" name=\"\"/>",
    "<p:cNvGrpSpPr/>",
    "<p:nvPr/>",
    "</p:nvGrpSpPr>",
    "<p:grpSpPr/>",
    "</p:spTree>",
);

// ===========================================================================
// Slide layout and slide master parts
// ===========================================================================

/// The PresentationML slide layout part (`p:sldLayout`).
///
/// Models the `p:sldLayout` root element: the common slide data (`p:cSld`)
/// plus the optional color-map override, transition, timing, header/footer,
/// and extension-list children. The shape tree is kept as a lossless
/// [`Fragment`].
#[derive(Debug, Clone, PartialEq)]
pub struct SlideLayout {
    conformance: ConformanceClass,
    show_master_sp: Option<bool>,
    show_master_ph_anim: Option<bool>,
    matching_name: Option<ST_Xstring>,
    layout_type: Option<ST_Xstring>,
    preserve: Option<bool>,
    user_drawn: Option<bool>,
    c_sld: CommonSlideData,
    clr_map_ovr: Option<Fragment>,
    transition: Option<Fragment>,
    timing: Option<Fragment>,
    hf: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl Default for SlideLayout {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl SlideLayout {
    /// Create a new empty slide layout with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            show_master_sp: None,
            show_master_ph_anim: None,
            matching_name: None,
            layout_type: None,
            preserve: None,
            user_drawn: None,
            c_sld: CommonSlideData::with_conformance(conformance),
            clr_map_ovr: None,
            transition: None,
            timing: None,
            hf: None,
            ext_lst: None,
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// Whether shapes from the slide master are shown (`@showMasterSp`).
    pub fn show_master_sp(&self) -> Option<bool> {
        self.show_master_sp
    }

    /// Set the show-master-shapes flag.
    pub fn set_show_master_sp(&mut self, v: Option<bool>) {
        self.show_master_sp = v;
    }

    /// Whether master placeholder animations are shown
    /// (`@showMasterPhAnim`).
    pub fn show_master_ph_anim(&self) -> Option<bool> {
        self.show_master_ph_anim
    }

    /// Set the show-master-placeholder-animation flag.
    pub fn set_show_master_ph_anim(&mut self, v: Option<bool>) {
        self.show_master_ph_anim = v;
    }

    /// The layout name matched by the master (`@matchingName`).
    pub fn matching_name(&self) -> Option<&ST_Xstring> {
        self.matching_name.as_ref()
    }

    /// Set the layout name matched by the master.
    pub fn set_matching_name(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.matching_name = v.map(Into::into);
    }

    /// The layout type (`@type`).
    pub fn layout_type(&self) -> Option<&ST_Xstring> {
        self.layout_type.as_ref()
    }

    /// Set the layout type.
    pub fn set_layout_type(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.layout_type = v.map(Into::into);
    }

    /// Whether the layout is preserved (`@preserve`).
    pub fn preserve(&self) -> Option<bool> {
        self.preserve
    }

    /// Set the preserve flag.
    pub fn set_preserve(&mut self, v: Option<bool>) {
        self.preserve = v;
    }

    /// Whether the layout was drawn by the user (`@userDrawn`).
    pub fn user_drawn(&self) -> Option<bool> {
        self.user_drawn
    }

    /// Set the user-drawn flag.
    pub fn set_user_drawn(&mut self, v: Option<bool>) {
        self.user_drawn = v;
    }

    /// The common slide data (`p:cSld`).
    pub fn c_sld(&self) -> &CommonSlideData {
        &self.c_sld
    }

    /// The common slide data, mutably.
    pub fn c_sld_mut(&mut self) -> &mut CommonSlideData {
        &mut self.c_sld
    }

    /// The color-map override (`p:clrMapOvr`), as a lossless fragment.
    pub fn clr_map_ovr(&self) -> Option<&Fragment> {
        self.clr_map_ovr.as_ref()
    }

    /// Set the color-map override.
    pub fn set_clr_map_ovr(&mut self, v: Option<impl Into<Fragment>>) {
        self.clr_map_ovr = v.map(Into::into);
    }

    /// The slide transition (`p:transition`), as a lossless fragment.
    pub fn transition(&self) -> Option<&Fragment> {
        self.transition.as_ref()
    }

    /// Set the slide transition.
    pub fn set_transition(&mut self, v: Option<impl Into<Fragment>>) {
        self.transition = v.map(Into::into);
    }

    /// The slide timing (`p:timing`), as a lossless fragment.
    pub fn timing(&self) -> Option<&Fragment> {
        self.timing.as_ref()
    }

    /// Set the slide timing.
    pub fn set_timing(&mut self, v: Option<impl Into<Fragment>>) {
        self.timing = v.map(Into::into);
    }

    /// The header/footer (`p:hf`), as a lossless fragment.
    pub fn hf(&self) -> Option<&Fragment> {
        self.hf.as_ref()
    }

    /// Set the header/footer.
    pub fn set_hf(&mut self, v: Option<impl Into<Fragment>>) {
        self.hf = v.map(Into::into);
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    /// Parse a PresentationML slide layout from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:sldLayout` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLSlideLayout, conformance, xml)?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "sldLayout" {
            return Err(unsupported(format!(
                "expected <sldLayout> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "slide layout root namespace does not match conformance {conformance:?}"
            )));
        }
        let show_master_sp = parse_bool(el, "showMasterSp")?;
        let show_master_ph_anim = parse_bool(el, "showMasterPhAnim")?;
        let matching_name = attr(el, "matchingName").map(ST_Xstring::from);
        let layout_type = attr(el, "type").map(ST_Xstring::from);
        let preserve = parse_bool(el, "preserve")?;
        let user_drawn = parse_bool(el, "userDrawn")?;
        let mut c_sld = None;
        let mut clr_map_ovr = None;
        let mut transition = None;
        let mut timing = None;
        let mut hf = None;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "cSld" if c_sld.is_none() => {
                    c_sld = Some(CommonSlideData::build(&child, conformance)?);
                }
                "clrMapOvr" if clr_map_ovr.is_none() => {
                    clr_map_ovr = Some(Fragment::from_element(&child));
                }
                "transition" if transition.is_none() => {
                    transition = Some(Fragment::from_element(&child));
                }
                "timing" if timing.is_none() => {
                    timing = Some(Fragment::from_element(&child));
                }
                "hf" if hf.is_none() => hf = Some(Fragment::from_element(&child)),
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        let c_sld = c_sld.ok_or_else(|| unsupported("missing <cSld> on p:sldLayout"))?;
        Ok(Self {
            conformance,
            show_master_sp,
            show_master_ph_anim,
            matching_name,
            layout_type,
            preserve,
            user_drawn,
            c_sld,
            clr_map_ovr,
            transition,
            timing,
            hf,
            ext_lst,
        })
    }

    /// Serialize the slide layout to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:sldLayout", Some(ns.into()))
            .expect("p:sldLayout");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        set_bool_attr(&mut root, "showMasterSp", self.show_master_sp);
        set_bool_attr(&mut root, "showMasterPhAnim", self.show_master_ph_anim);
        set_str_attr(
            &mut root,
            "matchingName",
            self.matching_name.as_ref().map(|v| v.format()),
        );
        set_str_attr(
            &mut root,
            "type",
            self.layout_type.as_ref().map(|v| v.format()),
        );
        set_bool_attr(&mut root, "preserve", self.preserve);
        set_bool_attr(&mut root, "userDrawn", self.user_drawn);
        let c_sld_el = self.c_sld.to_element(&doc, self.conformance);
        root.append_child(c_sld_el).expect("append p:cSld");
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:clrMapOvr",
            self.clr_map_ovr.as_ref(),
        );
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:transition",
            self.transition.as_ref(),
        );
        append_fragment(&mut root, &doc, ns, "p:timing", self.timing.as_ref());
        append_fragment(&mut root, &doc, ns, "p:hf", self.hf.as_ref());
        append_fragment(&mut root, &doc, ns, "p:extLst", self.ext_lst.as_ref());
        doc.append_child(root).expect("append p:sldLayout");
        doc.to_string()
    }
}

/// The PresentationML slide master part (`p:sldMaster`).
///
/// Models the `p:sldMaster` root element: the common slide data (`p:cSld`),
/// the required color map (`p:clrMap`), and the optional layout ID list,
/// transition, timing, header/footer, text styles, and extension-list
/// children.
#[derive(Debug, Clone, PartialEq)]
pub struct SlideMaster {
    conformance: ConformanceClass,
    preserve: Option<bool>,
    c_sld: CommonSlideData,
    clr_map: Fragment,
    sld_layout_id_lst: Option<PresentationIdList>,
    transition: Option<Fragment>,
    timing: Option<Fragment>,
    hf: Option<Fragment>,
    tx_styles: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl Default for SlideMaster {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl SlideMaster {
    /// Create a new empty slide master with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            preserve: None,
            c_sld: CommonSlideData::with_conformance(conformance),
            clr_map: Fragment::new(empty_clr_map(conformance)),
            sld_layout_id_lst: None,
            transition: None,
            timing: None,
            hf: None,
            tx_styles: None,
            ext_lst: None,
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// Whether the master is preserved (`@preserve`).
    pub fn preserve(&self) -> Option<bool> {
        self.preserve
    }

    /// Set the preserve flag.
    pub fn set_preserve(&mut self, v: Option<bool>) {
        self.preserve = v;
    }

    /// The common slide data (`p:cSld`).
    pub fn c_sld(&self) -> &CommonSlideData {
        &self.c_sld
    }

    /// The common slide data, mutably.
    pub fn c_sld_mut(&mut self) -> &mut CommonSlideData {
        &mut self.c_sld
    }

    /// The color map (`p:clrMap`), as a lossless fragment.
    pub fn clr_map(&self) -> &Fragment {
        &self.clr_map
    }

    /// Replace the color map.
    pub fn set_clr_map(&mut self, v: impl Into<Fragment>) {
        self.clr_map = v.into();
    }

    /// The slide layout ID list (`p:sldLayoutIdLst`).
    pub fn sld_layout_id_lst(&self) -> Option<&PresentationIdList> {
        self.sld_layout_id_lst.as_ref()
    }

    /// The slide layout ID list (`p:sldLayoutIdLst`), mutably. Creates the
    /// list if absent.
    pub fn sld_layout_id_lst_mut(&mut self) -> &mut PresentationIdList {
        if self.sld_layout_id_lst.is_none() {
            self.sld_layout_id_lst = Some(PresentationIdList::new());
        }
        self.sld_layout_id_lst
            .as_mut()
            .expect("sldLayoutIdLst must exist after initialization")
    }

    /// Set the slide layout ID list.
    pub fn set_sld_layout_id_lst(&mut self, v: Option<PresentationIdList>) {
        self.sld_layout_id_lst = v;
    }

    /// The slide transition (`p:transition`), as a lossless fragment.
    pub fn transition(&self) -> Option<&Fragment> {
        self.transition.as_ref()
    }

    /// Set the slide transition.
    pub fn set_transition(&mut self, v: Option<impl Into<Fragment>>) {
        self.transition = v.map(Into::into);
    }

    /// The slide timing (`p:timing`), as a lossless fragment.
    pub fn timing(&self) -> Option<&Fragment> {
        self.timing.as_ref()
    }

    /// Set the slide timing.
    pub fn set_timing(&mut self, v: Option<impl Into<Fragment>>) {
        self.timing = v.map(Into::into);
    }

    /// The header/footer (`p:hf`), as a lossless fragment.
    pub fn hf(&self) -> Option<&Fragment> {
        self.hf.as_ref()
    }

    /// Set the header/footer.
    pub fn set_hf(&mut self, v: Option<impl Into<Fragment>>) {
        self.hf = v.map(Into::into);
    }

    /// The text styles (`p:txStyles`), as a lossless fragment.
    pub fn tx_styles(&self) -> Option<&Fragment> {
        self.tx_styles.as_ref()
    }

    /// Set the text styles.
    pub fn set_tx_styles(&mut self, v: Option<impl Into<Fragment>>) {
        self.tx_styles = v.map(Into::into);
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    /// Parse a PresentationML slide master from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:sldMaster` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLSlideMaster, conformance, xml)?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "sldMaster" {
            return Err(unsupported(format!(
                "expected <sldMaster> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "slide master root namespace does not match conformance {conformance:?}"
            )));
        }
        let preserve = parse_bool(el, "preserve")?;
        let mut c_sld = None;
        let mut clr_map = None;
        let mut sld_layout_id_lst = None;
        let mut transition = None;
        let mut timing = None;
        let mut hf = None;
        let mut tx_styles = None;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "cSld" if c_sld.is_none() => {
                    c_sld = Some(CommonSlideData::build(&child, conformance)?);
                }
                "clrMap" if clr_map.is_none() => {
                    clr_map = Some(Fragment::from_element(&child));
                }
                "sldLayoutIdLst" if sld_layout_id_lst.is_none() => {
                    sld_layout_id_lst = Some(PresentationIdList::build(&child, false)?);
                }
                "transition" if transition.is_none() => {
                    transition = Some(Fragment::from_element(&child));
                }
                "timing" if timing.is_none() => {
                    timing = Some(Fragment::from_element(&child));
                }
                "hf" if hf.is_none() => hf = Some(Fragment::from_element(&child)),
                "txStyles" if tx_styles.is_none() => {
                    tx_styles = Some(Fragment::from_element(&child));
                }
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        let c_sld = c_sld.ok_or_else(|| unsupported("missing <cSld> on p:sldMaster"))?;
        let clr_map = clr_map.ok_or_else(|| unsupported("missing <clrMap> on p:sldMaster"))?;
        Ok(Self {
            conformance,
            preserve,
            c_sld,
            clr_map,
            sld_layout_id_lst,
            transition,
            timing,
            hf,
            tx_styles,
            ext_lst,
        })
    }

    /// Serialize the slide master to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:sldMaster", Some(ns.into()))
            .expect("p:sldMaster");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        let r_ns = r_ns_for(ns);
        root.declare_namespace(Some("r"), r_ns).expect("xmlns:r");
        set_bool_attr(&mut root, "preserve", self.preserve);
        let c_sld_el = self.c_sld.to_element(&doc, self.conformance);
        root.append_child(c_sld_el).expect("append p:cSld");
        self.clr_map.append_into(&mut root);
        if let Some(v) = &self.sld_layout_id_lst {
            let r_ns = r_ns_for(ns);
            let mut el = doc
                .create_element("p:sldLayoutIdLst", Some(ns.into()))
                .expect("p:sldLayoutIdLst");
            for entry in v.entries() {
                let qname: String = format!("p:{}", entry.local_name);
                let mut e = doc
                    .create_element(qname.as_str(), Some(ns.into()))
                    .expect("sldLayoutId entry");
                set_unsigned_attr(&mut e, "id", entry.id);
                set_r_attr(&mut e, r_ns, "r:id", Some(entry.r_id()));
                el.append_child(e).expect("append sldLayoutId entry");
            }
            root.append_child(el).expect("append p:sldLayoutIdLst");
        }
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:transition",
            self.transition.as_ref(),
        );
        append_fragment(&mut root, &doc, ns, "p:timing", self.timing.as_ref());
        append_fragment(&mut root, &doc, ns, "p:hf", self.hf.as_ref());
        append_fragment(&mut root, &doc, ns, "p:txStyles", self.tx_styles.as_ref());
        append_fragment(&mut root, &doc, ns, "p:extLst", self.ext_lst.as_ref());
        doc.append_child(root).expect("append p:sldMaster");
        doc.to_string()
    }
}

/// Append an optional child element, moving the fragment's root element into the parent.
fn append_fragment(
    parent: &mut XmlElement,
    _doc: &anyxml::tree::Document,
    _ns: &str,
    _qname: &str,
    fragment: Option<&Fragment>,
) {
    if let Some(fragment) = fragment {
        fragment.append_into(parent);
    }
}

/// The PresentationML notes slide part (`p:notes`, the `notes/note{n}.xml`
/// part family; ISO/IEC 29500-1 19.3.1.6, `p_CT_NotesSlide`).
///
/// The content model mirrors `p_CT_NotesSlide`: the shared child-slide group
/// attributes (`@showMasterSp`, `@showMasterPhAnim`), the required `p:cSld`,
/// the optional `p:clrMapOvr`, and the optional `p:extLst`.
#[derive(Debug, Clone)]
pub struct NotesSlide {
    conformance: ConformanceClass,
    show_master_sp: Option<bool>,
    show_master_ph_anim: Option<bool>,
    c_sld: CommonSlideData,
    clr_map_ovr: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl Default for NotesSlide {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl NotesSlide {
    /// Create a new empty notes slide with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            show_master_sp: None,
            show_master_ph_anim: None,
            c_sld: CommonSlideData::with_conformance(conformance),
            clr_map_ovr: None,
            ext_lst: None,
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// Whether shapes from the slide master are shown (`@showMasterSp`).
    pub fn show_master_sp(&self) -> Option<bool> {
        self.show_master_sp
    }

    /// Set the show-master-shapes flag.
    pub fn set_show_master_sp(&mut self, v: Option<bool>) {
        self.show_master_sp = v;
    }

    /// Whether master placeholder animations are shown
    /// (`@showMasterPhAnim`).
    pub fn show_master_ph_anim(&self) -> Option<bool> {
        self.show_master_ph_anim
    }

    /// Set the show-master-placeholder-animation flag.
    pub fn set_show_master_ph_anim(&mut self, v: Option<bool>) {
        self.show_master_ph_anim = v;
    }

    /// The common slide data (`p:cSld`).
    pub fn c_sld(&self) -> &CommonSlideData {
        &self.c_sld
    }

    /// The common slide data, mutably.
    pub fn c_sld_mut(&mut self) -> &mut CommonSlideData {
        &mut self.c_sld
    }

    /// The color-map override (`p:clrMapOvr`), as a lossless fragment.
    pub fn clr_map_ovr(&self) -> Option<&Fragment> {
        self.clr_map_ovr.as_ref()
    }

    /// Set the color-map override.
    pub fn set_clr_map_ovr(&mut self, v: Option<impl Into<Fragment>>) {
        self.clr_map_ovr = v.map(Into::into);
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    /// Parse a PresentationML notes slide from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:notes` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLNotesSlide, conformance, xml)?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "notes" {
            return Err(unsupported(format!(
                "expected <notes> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "notes slide root namespace does not match conformance {conformance:?}"
            )));
        }
        let show_master_sp = parse_bool(el, "showMasterSp")?;
        let show_master_ph_anim = parse_bool(el, "showMasterPhAnim")?;
        let mut c_sld = None;
        let mut clr_map_ovr = None;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "cSld" if c_sld.is_none() => {
                    c_sld = Some(CommonSlideData::build(&child, conformance)?);
                }
                "clrMapOvr" if clr_map_ovr.is_none() => {
                    clr_map_ovr = Some(Fragment::from_element(&child));
                }
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        let c_sld = c_sld.ok_or_else(|| unsupported("missing <cSld> on p:notes"))?;
        Ok(Self {
            conformance,
            show_master_sp,
            show_master_ph_anim,
            c_sld,
            clr_map_ovr,
            ext_lst,
        })
    }

    /// Serialize the notes slide to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:notes", Some(ns.into()))
            .expect("p:notes");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        set_bool_attr(&mut root, "showMasterSp", self.show_master_sp);
        set_bool_attr(&mut root, "showMasterPhAnim", self.show_master_ph_anim);
        let c_sld_el = self.c_sld.to_element(&doc, self.conformance);
        root.append_child(c_sld_el).expect("append p:cSld");
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:clrMapOvr",
            self.clr_map_ovr.as_ref(),
        );
        append_fragment(&mut root, &doc, ns, "p:extLst", self.ext_lst.as_ref());
        doc.append_child(root).expect("append p:notes");
        doc.to_string()
    }
}

/// The PresentationML notes master part (`p:notesMaster`; ISO/IEC 29500-1
/// 19.3.1.7, `p_CT_NotesMaster`).
///
/// The content model mirrors `p_CT_NotesMaster`: the required `p:cSld`, the
/// required `p:clrMap`, the optional `p:hf`, the optional `p:notesStyle`
/// (modeled losslessly as a fragment), and the optional `p:extLst`.
#[derive(Debug, Clone)]
pub struct NotesMaster {
    conformance: ConformanceClass,
    c_sld: CommonSlideData,
    clr_map: Fragment,
    hf: Option<Fragment>,
    notes_style: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl Default for NotesMaster {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl NotesMaster {
    /// Create a new empty notes master with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            c_sld: CommonSlideData::with_conformance(conformance),
            clr_map: Fragment::new(empty_clr_map(conformance)),
            hf: None,
            notes_style: None,
            ext_lst: None,
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// The common slide data (`p:cSld`).
    pub fn c_sld(&self) -> &CommonSlideData {
        &self.c_sld
    }

    /// The common slide data, mutably.
    pub fn c_sld_mut(&mut self) -> &mut CommonSlideData {
        &mut self.c_sld
    }

    /// The color map (`p:clrMap`), as a lossless fragment.
    pub fn clr_map(&self) -> &Fragment {
        &self.clr_map
    }

    /// Replace the color map.
    pub fn set_clr_map(&mut self, v: impl Into<Fragment>) {
        self.clr_map = v.into();
    }

    /// The header/footer (`p:hf`), as a lossless fragment.
    pub fn hf(&self) -> Option<&Fragment> {
        self.hf.as_ref()
    }

    /// Set the header/footer.
    pub fn set_hf(&mut self, v: Option<impl Into<Fragment>>) {
        self.hf = v.map(Into::into);
    }

    /// The notes text style (`p:notesStyle`), as a lossless fragment.
    pub fn notes_style(&self) -> Option<&Fragment> {
        self.notes_style.as_ref()
    }

    /// Set the notes text style.
    pub fn set_notes_style(&mut self, v: Option<impl Into<Fragment>>) {
        self.notes_style = v.map(Into::into);
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    /// Parse a PresentationML notes master from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:notesMaster` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLNotesMaster, conformance, xml)?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "notesMaster" {
            return Err(unsupported(format!(
                "expected <notesMaster> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "notes master root namespace does not match conformance {conformance:?}"
            )));
        }
        let mut c_sld = None;
        let mut clr_map = None;
        let mut hf = None;
        let mut notes_style = None;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "cSld" if c_sld.is_none() => {
                    c_sld = Some(CommonSlideData::build(&child, conformance)?);
                }
                "clrMap" if clr_map.is_none() => {
                    clr_map = Some(Fragment::from_element(&child));
                }
                "hf" if hf.is_none() => hf = Some(Fragment::from_element(&child)),
                "notesStyle" if notes_style.is_none() => {
                    notes_style = Some(Fragment::from_element(&child));
                }
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        let c_sld = c_sld.ok_or_else(|| unsupported("missing <cSld> on p:notesMaster"))?;
        let clr_map = clr_map.ok_or_else(|| unsupported("missing <clrMap> on p:notesMaster"))?;
        Ok(Self {
            conformance,
            c_sld,
            clr_map,
            hf,
            notes_style,
            ext_lst,
        })
    }

    /// Serialize the notes master to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:notesMaster", Some(ns.into()))
            .expect("p:notesMaster");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        let c_sld_el = self.c_sld.to_element(&doc, self.conformance);
        root.append_child(c_sld_el).expect("append p:cSld");
        self.clr_map.append_into(&mut root);
        append_fragment(&mut root, &doc, ns, "p:hf", self.hf.as_ref());
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:notesStyle",
            self.notes_style.as_ref(),
        );
        append_fragment(&mut root, &doc, ns, "p:extLst", self.ext_lst.as_ref());
        doc.append_child(root).expect("append p:notesMaster");
        doc.to_string()
    }
}

/// The PresentationML handout master part (`p:handoutMaster`, the
/// `handout/handoutmaster{n}.xml` part family; ISO/IEC 29500-1 19.3.1.7,
/// `p_CT_HandoutMaster`).
///
/// The content model mirrors `p_CT_HandoutMaster`: the required `p:cSld`,
/// the required `p:clrMap`, the optional `p:hf`, and the optional `p:extLst`.
#[derive(Debug, Clone)]
pub struct HandoutMaster {
    conformance: ConformanceClass,
    c_sld: CommonSlideData,
    clr_map: Fragment,
    hf: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl Default for HandoutMaster {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl HandoutMaster {
    /// Create a new empty handout master with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            c_sld: CommonSlideData::with_conformance(conformance),
            clr_map: Fragment::new(empty_clr_map(conformance)),
            hf: None,
            ext_lst: None,
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// The common slide data (`p:cSld`).
    pub fn c_sld(&self) -> &CommonSlideData {
        &self.c_sld
    }

    /// The common slide data, mutably.
    pub fn c_sld_mut(&mut self) -> &mut CommonSlideData {
        &mut self.c_sld
    }

    /// The color map (`p:clrMap`), as a lossless fragment.
    pub fn clr_map(&self) -> &Fragment {
        &self.clr_map
    }

    /// Replace the color map.
    pub fn set_clr_map(&mut self, v: impl Into<Fragment>) {
        self.clr_map = v.into();
    }

    /// The header/footer (`p:hf`), as a lossless fragment.
    pub fn hf(&self) -> Option<&Fragment> {
        self.hf.as_ref()
    }

    /// Set the header/footer.
    pub fn set_hf(&mut self, v: Option<impl Into<Fragment>>) {
        self.hf = v.map(Into::into);
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    /// Parse a PresentationML handout master from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:handoutMaster` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLHandoutMaster, conformance, xml)?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "handoutMaster" {
            return Err(unsupported(format!(
                "expected <handoutMaster> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "handout master root namespace does not match conformance {conformance:?}"
            )));
        }
        let mut c_sld = None;
        let mut clr_map = None;
        let mut hf = None;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "cSld" if c_sld.is_none() => {
                    c_sld = Some(CommonSlideData::build(&child, conformance)?);
                }
                "clrMap" if clr_map.is_none() => {
                    clr_map = Some(Fragment::from_element(&child));
                }
                "hf" if hf.is_none() => hf = Some(Fragment::from_element(&child)),
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        let c_sld = c_sld.ok_or_else(|| unsupported("missing <cSld> on p:handoutMaster"))?;
        let clr_map = clr_map.ok_or_else(|| unsupported("missing <clrMap> on p:handoutMaster"))?;
        Ok(Self {
            conformance,
            c_sld,
            clr_map,
            hf,
            ext_lst,
        })
    }

    /// Serialize the handout master to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:handoutMaster", Some(ns.into()))
            .expect("p:handoutMaster");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        let c_sld_el = self.c_sld.to_element(&doc, self.conformance);
        root.append_child(c_sld_el).expect("append p:cSld");
        self.clr_map.append_into(&mut root);
        append_fragment(&mut root, &doc, ns, "p:hf", self.hf.as_ref());
        append_fragment(&mut root, &doc, ns, "p:extLst", self.ext_lst.as_ref());
        doc.append_child(root).expect("append p:handoutMaster");
        doc.to_string()
    }
}

/// The PresentationML view properties part (`p:viewPr`, the
/// `docProps/view{n}.xml` part family; ISO/IEC 29500-1 19.3.1.13,
/// `p_CT_ViewProperties`).
///
/// The content model mirrors `p_CT_ViewProperties`: the optional attributes
/// `lastView` and `showComments`, and the optional child elements for various
/// view properties.
#[derive(Debug, Clone)]
pub struct ViewProps {
    conformance: ConformanceClass,
    last_view: Option<String>,
    show_comments: Option<bool>,
    normal_view_pr: Option<Fragment>,
    slide_view_pr: Option<Fragment>,
    outline_view_pr: Option<Fragment>,
    notes_text_view_pr: Option<Fragment>,
    sorter_view_pr: Option<Fragment>,
    notes_view_pr: Option<Fragment>,
    grid_spacing: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl Default for ViewProps {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl ViewProps {
    /// Create a new empty view properties with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            last_view: None,
            show_comments: None,
            normal_view_pr: None,
            slide_view_pr: None,
            outline_view_pr: None,
            notes_text_view_pr: None,
            sorter_view_pr: None,
            notes_view_pr: None,
            grid_spacing: None,
            ext_lst: None,
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// The last view type (`lastView` attribute).
    pub fn last_view(&self) -> Option<&str> {
        self.last_view.as_deref()
    }

    /// Set the last view type.
    pub fn set_last_view(&mut self, v: Option<impl Into<String>>) {
        self.last_view = v.map(Into::into);
    }

    /// The show comments flag (`showComments` attribute).
    pub fn show_comments(&self) -> Option<bool> {
        self.show_comments
    }

    /// Set the show comments flag.
    pub fn set_show_comments(&mut self, v: Option<bool>) {
        self.show_comments = v;
    }

    /// The normal view properties (`p:normalViewPr`), as a lossless fragment.
    pub fn normal_view_pr(&self) -> Option<&Fragment> {
        self.normal_view_pr.as_ref()
    }

    /// Set the normal view properties.
    pub fn set_normal_view_pr(&mut self, v: Option<impl Into<Fragment>>) {
        self.normal_view_pr = v.map(Into::into);
    }

    /// The slide view properties (`p:slideViewPr`), as a lossless fragment.
    pub fn slide_view_pr(&self) -> Option<&Fragment> {
        self.slide_view_pr.as_ref()
    }

    /// Set the slide view properties.
    pub fn set_slide_view_pr(&mut self, v: Option<impl Into<Fragment>>) {
        self.slide_view_pr = v.map(Into::into);
    }

    /// The outline view properties (`p:outlineViewPr`), as a lossless fragment.
    pub fn outline_view_pr(&self) -> Option<&Fragment> {
        self.outline_view_pr.as_ref()
    }

    /// Set the outline view properties.
    pub fn set_outline_view_pr(&mut self, v: Option<impl Into<Fragment>>) {
        self.outline_view_pr = v.map(Into::into);
    }

    /// The notes text view properties (`p:notesTextViewPr`), as a lossless fragment.
    pub fn notes_text_view_pr(&self) -> Option<&Fragment> {
        self.notes_text_view_pr.as_ref()
    }

    /// Set the notes text view properties.
    pub fn set_notes_text_view_pr(&mut self, v: Option<impl Into<Fragment>>) {
        self.notes_text_view_pr = v.map(Into::into);
    }

    /// The sorter view properties (`p:sorterViewPr`), as a lossless fragment.
    pub fn sorter_view_pr(&self) -> Option<&Fragment> {
        self.sorter_view_pr.as_ref()
    }

    /// Set the sorter view properties.
    pub fn set_sorter_view_pr(&mut self, v: Option<impl Into<Fragment>>) {
        self.sorter_view_pr = v.map(Into::into);
    }

    /// The notes view properties (`p:notesViewPr`), as a lossless fragment.
    pub fn notes_view_pr(&self) -> Option<&Fragment> {
        self.notes_view_pr.as_ref()
    }

    /// Set the notes view properties.
    pub fn set_notes_view_pr(&mut self, v: Option<impl Into<Fragment>>) {
        self.notes_view_pr = v.map(Into::into);
    }

    /// The grid spacing (`p:gridSpacing`), as a lossless fragment.
    pub fn grid_spacing(&self) -> Option<&Fragment> {
        self.grid_spacing.as_ref()
    }

    /// Set the grid spacing.
    pub fn set_grid_spacing(&mut self, v: Option<impl Into<Fragment>>) {
        self.grid_spacing = v.map(Into::into);
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    /// Parse a PresentationML view properties from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:viewPr` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLViewProperties, conformance, xml)?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "viewPr" {
            return Err(unsupported(format!(
                "expected <viewPr> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "view properties root namespace does not match conformance {conformance:?}"
            )));
        }
        let last_view = attr(el, "lastView");
        let show_comments = attr(el, "showComments")
            .map(|v| v.trim() == "1" || v.trim().eq_ignore_ascii_case("true"));
        let mut normal_view_pr = None;
        let mut slide_view_pr = None;
        let mut outline_view_pr = None;
        let mut notes_text_view_pr = None;
        let mut sorter_view_pr = None;
        let mut notes_view_pr = None;
        let mut grid_spacing = None;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "normalViewPr" if normal_view_pr.is_none() => {
                    normal_view_pr = Some(Fragment::from_element(&child));
                }
                "slideViewPr" if slide_view_pr.is_none() => {
                    slide_view_pr = Some(Fragment::from_element(&child));
                }
                "outlineViewPr" if outline_view_pr.is_none() => {
                    outline_view_pr = Some(Fragment::from_element(&child));
                }
                "notesTextViewPr" if notes_text_view_pr.is_none() => {
                    notes_text_view_pr = Some(Fragment::from_element(&child));
                }
                "sorterViewPr" if sorter_view_pr.is_none() => {
                    sorter_view_pr = Some(Fragment::from_element(&child));
                }
                "notesViewPr" if notes_view_pr.is_none() => {
                    notes_view_pr = Some(Fragment::from_element(&child));
                }
                "gridSpacing" if grid_spacing.is_none() => {
                    grid_spacing = Some(Fragment::from_element(&child));
                }
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        Ok(Self {
            conformance,
            last_view,
            show_comments,
            normal_view_pr,
            slide_view_pr,
            outline_view_pr,
            notes_text_view_pr,
            sorter_view_pr,
            notes_view_pr,
            grid_spacing,
            ext_lst,
        })
    }

    /// Serialize the view properties to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:viewPr", Some(ns.into()))
            .expect("p:viewPr");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        if let Some(last_view) = &self.last_view {
            root.set_attribute("lastView", None, Some(last_view))
                .expect("set lastView");
        }
        if let Some(show_comments) = self.show_comments {
            root.set_attribute(
                "showComments",
                None,
                Some(if show_comments { "1" } else { "0" }),
            )
            .expect("set showComments");
        }
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:normalViewPr",
            self.normal_view_pr.as_ref(),
        );
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:slideViewPr",
            self.slide_view_pr.as_ref(),
        );
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:outlineViewPr",
            self.outline_view_pr.as_ref(),
        );
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:notesTextViewPr",
            self.notes_text_view_pr.as_ref(),
        );
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:sorterViewPr",
            self.sorter_view_pr.as_ref(),
        );
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:notesViewPr",
            self.notes_view_pr.as_ref(),
        );
        append_fragment(
            &mut root,
            &doc,
            ns,
            "p:gridSpacing",
            self.grid_spacing.as_ref(),
        );
        append_fragment(&mut root, &doc, ns, "p:extLst", self.ext_lst.as_ref());
        doc.append_child(root).expect("append p:viewPr");
        doc.to_string()
    }
}

/// The PresentationML presentation properties part (`p:presentationPr`, the
/// `docProps/presProps{n}.xml` part family; ISO/IEC 29500-1 19.3.1.12,
/// `p_CT_PresentationProperties`).
///
/// The content model mirrors `p_CT_PresentationProperties`: the optional child
/// elements for print properties, show properties, color MRU, and extension list.
#[derive(Debug, Clone)]
pub struct PresProps {
    conformance: ConformanceClass,
    prn_pr: Option<Fragment>,
    show_pr: Option<Fragment>,
    clr_mru: Option<Fragment>,
    ext_lst: Option<Fragment>,
}

impl Default for PresProps {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl PresProps {
    /// Create a new empty presentation properties with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            prn_pr: None,
            show_pr: None,
            clr_mru: None,
            ext_lst: None,
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// The print properties (`p:prnPr`), as a lossless fragment.
    pub fn prn_pr(&self) -> Option<&Fragment> {
        self.prn_pr.as_ref()
    }

    /// Set the print properties.
    pub fn set_prn_pr(&mut self, v: Option<impl Into<Fragment>>) {
        self.prn_pr = v.map(Into::into);
    }

    /// The show properties (`p:showPr`), as a lossless fragment.
    pub fn show_pr(&self) -> Option<&Fragment> {
        self.show_pr.as_ref()
    }

    /// Set the show properties.
    pub fn set_show_pr(&mut self, v: Option<impl Into<Fragment>>) {
        self.show_pr = v.map(Into::into);
    }

    /// The color MRU (`p:clrMru`), as a lossless fragment.
    pub fn clr_mru(&self) -> Option<&Fragment> {
        self.clr_mru.as_ref()
    }

    /// Set the color MRU.
    pub fn set_clr_mru(&mut self, v: Option<impl Into<Fragment>>) {
        self.clr_mru = v.map(Into::into);
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    /// Parse a PresentationML presentation properties from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:presentationPr` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(
            PartName::PresentationMLPresentationProperties,
            conformance,
            xml,
        )?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "presentationPr" {
            return Err(unsupported(format!(
                "expected <presentationPr> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "presentation properties root namespace does not match conformance {conformance:?}"
            )));
        }
        let mut prn_pr = None;
        let mut show_pr = None;
        let mut clr_mru = None;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "prnPr" if prn_pr.is_none() => {
                    prn_pr = Some(Fragment::from_element(&child));
                }
                "showPr" if show_pr.is_none() => {
                    show_pr = Some(Fragment::from_element(&child));
                }
                "clrMru" if clr_mru.is_none() => {
                    clr_mru = Some(Fragment::from_element(&child));
                }
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        Ok(Self {
            conformance,
            prn_pr,
            show_pr,
            clr_mru,
            ext_lst,
        })
    }

    /// Serialize the presentation properties to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:presentationPr", Some(ns.into()))
            .expect("p:presentationPr");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        append_fragment(&mut root, &doc, ns, "p:prnPr", self.prn_pr.as_ref());
        append_fragment(&mut root, &doc, ns, "p:showPr", self.show_pr.as_ref());
        append_fragment(&mut root, &doc, ns, "p:clrMru", self.clr_mru.as_ref());
        append_fragment(&mut root, &doc, ns, "p:extLst", self.ext_lst.as_ref());
        doc.append_child(root).expect("append p:presentationPr");
        doc.to_string()
    }
}

/// The PresentationML comments part (`p:cmLst`, the `comments/comment{n}.xml`
/// part family; ISO/IEC 29500-1 19.3.1.8, `p_CT_CommentList`).
///
/// The content model mirrors `p_CT_CommentList`: a list of `p:cm` elements.
#[derive(Debug, Clone)]
pub struct Comments {
    conformance: ConformanceClass,
    comments: Vec<Comment>,
}

impl Default for Comments {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl Comments {
    /// Create a new empty comments list with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            comments: Vec::new(),
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// The comments.
    pub fn comments(&self) -> &[Comment] {
        &self.comments
    }

    /// Add a comment.
    pub fn push_comment(&mut self, comment: Comment) {
        self.comments.push(comment);
    }

    /// Parse a PresentationML comments list from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:cmLst` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLComments, conformance, xml)?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "cmLst" {
            return Err(unsupported(format!(
                "expected <cmLst> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "comments root namespace does not match conformance {conformance:?}"
            )));
        }
        let mut comments = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            if child.local_name().as_ref() == "cm" {
                comments.push(Comment::build(&child, conformance)?);
            }
        }
        Ok(Self {
            conformance,
            comments,
        })
    }

    /// Serialize the comments list to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:cmLst", Some(ns.into()))
            .expect("p:cmLst");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        for comment in &self.comments {
            let comment_el = comment.to_element(&doc, self.conformance);
            root.append_child(comment_el).expect("append p:cm");
        }
        doc.append_child(root).expect("append p:cmLst");
        doc.to_string()
    }
}

/// A single comment in a PresentationML comments list.
#[derive(Debug, Clone)]
pub struct Comment {
    author_id: u64,
    dt: Option<String>,
    idx: String,
    pos: Fragment,
    text: String,
    ext_lst: Option<Fragment>,
}

impl Comment {
    /// Create a new comment with the given author id, index, position, and text.
    pub fn new(
        author_id: u64,
        idx: impl Into<String>,
        pos: impl Into<Fragment>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            author_id,
            dt: None,
            idx: idx.into(),
            pos: pos.into(),
            text: text.into(),
            ext_lst: None,
        }
    }

    /// The comment's author id.
    pub fn author_id(&self) -> u64 {
        self.author_id
    }

    /// The comment's index (`@idx`).
    pub fn idx(&self) -> &str {
        &self.idx
    }

    /// Set the comment's index.
    pub fn set_idx(&mut self, v: impl Into<String>) {
        self.idx = v.into();
    }

    /// The comment's position (`p:pos`), as a lossless fragment.
    pub fn pos(&self) -> &Fragment {
        &self.pos
    }

    /// Set the comment's position.
    pub fn set_pos(&mut self, v: impl Into<Fragment>) {
        self.pos = v.into();
    }

    /// The comment text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Set the comment text.
    pub fn set_text(&mut self, v: impl Into<String>) {
        self.text = v.into();
    }

    /// The comment's date (`@dt`), if present.
    pub fn dt(&self) -> Option<&str> {
        self.dt.as_deref()
    }

    /// Set the comment's date, or `None` to clear.
    pub fn set_dt(&mut self, v: Option<impl Into<String>>) {
        self.dt = v.map(Into::into);
    }

    /// The comment's extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the comment's extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn build(el: &XmlElement, _conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let author_id = attr(el, "authorId")
            .ok_or_else(|| unsupported("missing authorId attribute on p:cm"))?
            .trim()
            .parse::<u64>()
            .map_err(|_| unsupported("invalid authorId attribute on p:cm"))?;
        let dt = attr(el, "dt");
        let idx = attr(el, "idx").ok_or_else(|| unsupported("missing idx attribute on p:cm"))?;
        let mut pos = None;
        let mut text = None;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            match child.local_name().as_ref() {
                "pos" if pos.is_none() => {
                    pos = Some(Fragment::from_element(&child));
                }
                "text" if text.is_none() => {
                    text = Some(child.text_content().to_string());
                }
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        let pos = pos.ok_or_else(|| unsupported("missing pos element on p:cm"))?;
        let text = text.ok_or_else(|| unsupported("missing text element on p:cm"))?;
        Ok(Self {
            author_id,
            dt,
            idx,
            pos,
            text,
            ext_lst,
        })
    }

    fn to_element(
        &self,
        doc: &anyxml::tree::Document,
        _conformance: ConformanceClass,
    ) -> anyxml::tree::Element {
        let ns = Presentation::expected_ns(_conformance);
        let mut el = doc.create_element("p:cm", Some(ns.into())).expect("p:cm");
        el.declare_namespace(Some("p"), ns).expect("xmlns:p");
        el.set_attribute("authorId", None, Some(&self.author_id.to_string()))
            .expect("set authorId");
        el.set_attribute("idx", None, Some(&self.idx))
            .expect("set idx");
        if let Some(dt) = &self.dt {
            el.set_attribute("dt", None, Some(dt)).expect("set dt");
        }
        self.pos.append_into(&mut el);
        let mut text_el = doc
            .create_element("p:text", Some(ns.into()))
            .expect("p:text");
        text_el.declare_namespace(Some("p"), ns).expect("xmlns:p");
        let text_node = doc.create_text(&self.text).expect("text");
        text_el.append_child(text_node).expect("append text");
        el.append_child(text_el).expect("append p:text");
        if let Some(ext_lst) = &self.ext_lst {
            ext_lst.append_into(&mut el);
        }
        el
    }
}

/// The PresentationML comment authors part (`p:cmAuthorLst`, the
/// `commentAuthors/authors{n}.xml` part family; ISO/IEC 29500-1 19.3.1.9,
/// `p_CT_CommentAuthorList`).
///
/// The content model mirrors `p_CT_CommentAuthorList`: a list of `p:cmAuthor`
/// elements.
#[derive(Debug, Clone)]
pub struct CommentAuthors {
    conformance: ConformanceClass,
    authors: Vec<CommentAuthor>,
}

impl Default for CommentAuthors {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl CommentAuthors {
    /// Create a new empty comment authors list with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            authors: Vec::new(),
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// The comment authors.
    pub fn authors(&self) -> &[CommentAuthor] {
        &self.authors
    }

    /// Add a comment author.
    pub fn push_author(&mut self, author: CommentAuthor) {
        self.authors.push(author);
    }

    /// Parse a PresentationML comment authors list from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:cmAuthorLst` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLCommentAuthors, conformance, xml)?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "cmAuthorLst" {
            return Err(unsupported(format!(
                "expected <cmAuthorLst> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "comment authors root namespace does not match conformance {conformance:?}"
            )));
        }
        let mut authors = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            if child.local_name().as_ref() == "cmAuthor" {
                authors.push(CommentAuthor::build(&child, conformance)?);
            }
        }
        Ok(Self {
            conformance,
            authors,
        })
    }

    /// Serialize the comment authors list to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:cmAuthorLst", Some(ns.into()))
            .expect("p:cmAuthorLst");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        for author in &self.authors {
            let author_el = author.to_element(&doc, self.conformance);
            root.append_child(author_el).expect("append p:cmAuthor");
        }
        doc.append_child(root).expect("append p:cmAuthorLst");
        doc.to_string()
    }
}

/// A single comment author in a PresentationML comment authors list.
#[derive(Debug, Clone)]
pub struct CommentAuthor {
    id: u64,
    name: String,
    initials: String,
    last_idx: u64,
    clr_idx: u64,
    ext_lst: Option<Fragment>,
}

impl CommentAuthor {
    /// Create a new comment author with the given id, name, initials, last
    /// index, and color index.
    pub fn new(
        id: u64,
        name: impl Into<String>,
        initials: impl Into<String>,
        last_idx: u64,
        clr_idx: u64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            initials: initials.into(),
            last_idx,
            clr_idx,
            ext_lst: None,
        }
    }

    /// The author's id.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The author's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Set the author's name.
    pub fn set_name(&mut self, v: impl Into<String>) {
        self.name = v.into();
    }

    /// The author's initials.
    pub fn initials(&self) -> &str {
        &self.initials
    }

    /// Set the author's initials.
    pub fn set_initials(&mut self, v: impl Into<String>) {
        self.initials = v.into();
    }

    /// The author's last comment index (`@lastIdx`).
    pub fn last_idx(&self) -> u64 {
        self.last_idx
    }

    /// Set the author's last comment index.
    pub fn set_last_idx(&mut self, v: u64) {
        self.last_idx = v;
    }

    /// The author's color index (`@clrIdx`).
    pub fn clr_idx(&self) -> u64 {
        self.clr_idx
    }

    /// Set the author's color index.
    pub fn set_clr_idx(&mut self, v: u64) {
        self.clr_idx = v;
    }

    /// The author's extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the author's extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn build(el: &XmlElement, _conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let id = attr(el, "id")
            .ok_or_else(|| unsupported("missing id attribute on p:cmAuthor"))?
            .trim()
            .parse::<u64>()
            .map_err(|_| unsupported("invalid id attribute on p:cmAuthor"))?;
        let name =
            attr(el, "name").ok_or_else(|| unsupported("missing name attribute on p:cmAuthor"))?;
        let initials = attr(el, "initials")
            .ok_or_else(|| unsupported("missing initials attribute on p:cmAuthor"))?;
        let last_idx = attr(el, "lastIdx")
            .ok_or_else(|| unsupported("missing lastIdx attribute on p:cmAuthor"))?
            .trim()
            .parse::<u64>()
            .map_err(|_| unsupported("invalid lastIdx attribute on p:cmAuthor"))?;
        let clr_idx = attr(el, "clrIdx")
            .ok_or_else(|| unsupported("missing clrIdx attribute on p:cmAuthor"))?
            .trim()
            .parse::<u64>()
            .map_err(|_| unsupported("invalid clrIdx attribute on p:cmAuthor"))?;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "extLst" && ext_lst.is_none() {
                ext_lst = Some(Fragment::from_element(&child));
            }
        }
        Ok(Self {
            id,
            name,
            initials,
            last_idx,
            clr_idx,
            ext_lst,
        })
    }

    fn to_element(
        &self,
        doc: &anyxml::tree::Document,
        _conformance: ConformanceClass,
    ) -> anyxml::tree::Element {
        let ns = Presentation::expected_ns(_conformance);
        let mut el = doc
            .create_element("p:cmAuthor", Some(ns.into()))
            .expect("p:cmAuthor");
        el.declare_namespace(Some("p"), ns).expect("xmlns:p");
        el.set_attribute("id", None, Some(&self.id.to_string()))
            .expect("set id");
        el.set_attribute("name", None, Some(&self.name))
            .expect("set name");
        el.set_attribute("initials", None, Some(&self.initials))
            .expect("set initials");
        el.set_attribute("lastIdx", None, Some(&self.last_idx.to_string()))
            .expect("set lastIdx");
        el.set_attribute("clrIdx", None, Some(&self.clr_idx.to_string()))
            .expect("set clrIdx");
        if let Some(ext_lst) = &self.ext_lst {
            ext_lst.append_into(&mut el);
        }
        el
    }
}

/// The PresentationML user-defined tags part (`p:tagLst`, the
/// `customXml/item{n}.xml` part family; ISO/IEC 29500-1 19.3.1.14,
/// `p_CT_TagList`).
///
/// The content model mirrors `p_CT_TagList`: a list of `p:tag` elements.
#[derive(Debug, Clone)]
pub struct UserDefinedTags {
    conformance: ConformanceClass,
    tags: Vec<StringTag>,
}

impl Default for UserDefinedTags {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl UserDefinedTags {
    /// Create a new empty user-defined tags list with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            tags: Vec::new(),
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// The user-defined tags.
    pub fn tags(&self) -> &[StringTag] {
        &self.tags
    }

    /// Add a user-defined tag.
    pub fn push_tag(&mut self, tag: StringTag) {
        self.tags.push(tag);
    }

    /// Parse a PresentationML user-defined tags list from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:tagLst` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::PresentationMLUserDefinedTags, conformance, xml)?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "tagLst" {
            return Err(unsupported(format!(
                "expected <tagLst> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "user-defined tags root namespace does not match conformance {conformance:?}"
            )));
        }
        let mut tags = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            if child.local_name().as_ref() == "tag" {
                tags.push(StringTag::build(&child, conformance)?);
            }
        }
        Ok(Self { conformance, tags })
    }

    /// Serialize the user-defined tags list to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:tagLst", Some(ns.into()))
            .expect("p:tagLst");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        for tag in &self.tags {
            let tag_el = tag.to_element(&doc, self.conformance);
            root.append_child(tag_el).expect("append p:tag");
        }
        doc.append_child(root).expect("append p:tagLst");
        doc.to_string()
    }
}

/// A single user-defined tag in a PresentationML user-defined tags list.
#[derive(Debug, Clone)]
pub struct StringTag {
    name: String,
    val: String,
}

impl StringTag {
    /// Create a new user-defined tag with the given name and value.
    pub fn new(name: impl Into<String>, val: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            val: val.into(),
        }
    }

    /// The tag's name (`@name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Set the tag's name.
    pub fn set_name(&mut self, v: impl Into<String>) {
        self.name = v.into();
    }

    /// The tag's value (`@val`).
    pub fn val(&self) -> &str {
        &self.val
    }

    /// Set the tag's value.
    pub fn set_val(&mut self, v: impl Into<String>) {
        self.val = v.into();
    }

    fn build(el: &XmlElement, _conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let name =
            attr(el, "name").ok_or_else(|| unsupported("missing name attribute on p:tag"))?;
        let val = attr(el, "val").ok_or_else(|| unsupported("missing val attribute on p:tag"))?;
        Ok(Self { name, val })
    }

    fn to_element(
        &self,
        doc: &anyxml::tree::Document,
        _conformance: ConformanceClass,
    ) -> anyxml::tree::Element {
        let ns = Presentation::expected_ns(_conformance);
        let mut el = doc.create_element("p:tag", Some(ns.into())).expect("p:tag");
        el.declare_namespace(Some("p"), ns).expect("xmlns:p");
        el.set_attribute("name", None, Some(&self.name))
            .expect("set name");
        el.set_attribute("val", None, Some(&self.val))
            .expect("set val");
        el
    }
}

/// The PresentationML slide synchronization data part (`p:sldSyncPr`, the
/// `slideSyncData/slide{n}.xml` part family; ISO/IEC 29500-1 19.3.1.15,
/// `p_CT_SlideSyncProperties`).
///
/// The content model mirrors `p_CT_SlideSyncProperties`: the required attributes
/// `serverSldId`, `serverSldModifiedTime`, and `clientInsertedTime`, and the
/// optional `p:extLst`.
#[derive(Debug, Clone)]
pub struct SlideSyncData {
    conformance: ConformanceClass,
    server_sld_id: String,
    server_sld_modified_time: String,
    client_inserted_time: String,
    ext_lst: Option<Fragment>,
}

impl SlideSyncData {
    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        Presentation::expected_ns(conformance)
    }

    /// Create a new empty slide synchronization data with the given
    /// conformance class. The server slide ID, the server slide modified time
    /// and the client inserted time are empty strings.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            server_sld_id: String::new(),
            server_sld_modified_time: String::new(),
            client_inserted_time: String::new(),
            ext_lst: None,
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The server slide ID (`@serverSldId`).
    pub fn server_sld_id(&self) -> &str {
        &self.server_sld_id
    }

    /// Set the server slide ID.
    pub fn set_server_sld_id(&mut self, v: impl Into<String>) {
        self.server_sld_id = v.into();
    }

    /// The server slide modified time (`@serverSldModifiedTime`).
    pub fn server_sld_modified_time(&self) -> &str {
        &self.server_sld_modified_time
    }

    /// Set the server slide modified time.
    pub fn set_server_sld_modified_time(&mut self, v: impl Into<String>) {
        self.server_sld_modified_time = v.into();
    }

    /// The client inserted time (`@clientInsertedTime`).
    pub fn client_inserted_time(&self) -> &str {
        &self.client_inserted_time
    }

    /// Set the client inserted time.
    pub fn set_client_inserted_time(&mut self, v: impl Into<String>) {
        self.client_inserted_time = v.into();
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    /// Parse a PresentationML slide synchronization data from XML.
    ///
    /// # Errors
    /// Returns [`OOXMLPartError`] if the XML fails validation or the root
    /// element is not a `p:sldSyncPr` in the expected namespace.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(
            PartName::PresentationMLSlideSynchronizationData,
            conformance,
            xml,
        )?;
        Self::build(&root, conformance)
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if el.local_name().as_ref() != "sldSyncPr" {
            return Err(unsupported(format!(
                "expected <sldSyncPr> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "slide sync data root namespace does not match conformance {conformance:?}"
            )));
        }
        let server_sld_id = attr(el, "serverSldId")
            .ok_or_else(|| unsupported("missing serverSldId attribute on p:sldSyncPr"))?;
        let server_sld_modified_time = attr(el, "serverSldModifiedTime")
            .ok_or_else(|| unsupported("missing serverSldModifiedTime attribute on p:sldSyncPr"))?;
        let client_inserted_time = attr(el, "clientInsertedTime")
            .ok_or_else(|| unsupported("missing clientInsertedTime attribute on p:sldSyncPr"))?;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "extLst" && ext_lst.is_none() {
                ext_lst = Some(Fragment::from_element(&child));
            }
        }
        Ok(Self {
            conformance,
            server_sld_id,
            server_sld_modified_time,
            client_inserted_time,
            ext_lst,
        })
    }

    /// Serialize the slide synchronization data to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:sldSyncPr", Some(ns.into()))
            .expect("p:sldSyncPr");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        root.set_attribute("serverSldId", None, Some(&self.server_sld_id))
            .expect("set serverSldId");
        root.set_attribute(
            "serverSldModifiedTime",
            None,
            Some(&self.server_sld_modified_time),
        )
        .expect("set serverSldModifiedTime");
        root.set_attribute("clientInsertedTime", None, Some(&self.client_inserted_time))
            .expect("set clientInsertedTime");
        if let Some(ext_lst) = &self.ext_lst {
            ext_lst.append_into(&mut root);
        }
        doc.append_child(root).expect("append p:sldSyncPr");
        doc.to_string()
    }
}

/// An empty color map for the given conformance class, used as the default
/// `p:clrMap` on a slide master.
fn empty_clr_map(conformance: ConformanceClass) -> &'static str {
    match conformance {
        ConformanceClass::Strict => EMPTY_CLR_MAP_STRICT,
        ConformanceClass::Transitional => EMPTY_CLR_MAP_TRANSITIONAL,
    }
}

// ===========================================================================
// Presentation children (custShowLst, custDataLst, embeddedFontLst,
// defaultTextStyle, modifyVerifier, smartTags, photoAlbum)
// ===========================================================================

/// A custom-show slide list entry (`p:sld`, the child of `p:sldLst` inside a
/// `p:custShow`): a relationship id referencing a slide part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomShowSlideRef {
    r_id: ST_RelationshipId,
}

impl CustomShowSlideRef {
    /// Create a slide reference from a relationship id.
    pub fn new(r_id: impl Into<ST_RelationshipId>) -> Self {
        Self { r_id: r_id.into() }
    }

    /// The referenced relationship (`r:id`).
    pub fn r_id(&self) -> &ST_RelationshipId {
        &self.r_id
    }

    /// Set the referenced relationship.
    pub fn set_r_id(&mut self, v: impl Into<ST_RelationshipId>) {
        self.r_id = v.into();
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let rid = relationship_attr(el)
            .ok_or_else(|| unsupported("missing r:id attribute on custom-show slide reference"))?;
        Ok(Self {
            r_id: ST_RelationshipId::parse(&rid)?,
        })
    }
}

/// The slide list of a custom show (`p:sldLst` inside `p:custShow`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomShowSlideList {
    refs: Vec<CustomShowSlideRef>,
}

impl CustomShowSlideList {
    /// Create an empty slide list.
    pub fn new() -> Self {
        Self::default()
    }

    /// The slide references, in document order.
    pub fn refs(&self) -> &[CustomShowSlideRef] {
        &self.refs
    }

    /// Append a slide reference.
    pub fn push(&mut self, r: CustomShowSlideRef) {
        self.refs.push(r);
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let mut refs = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "sld" {
                refs.push(CustomShowSlideRef::build(&child)?);
            }
        }
        Ok(Self { refs })
    }
}

/// A custom show (`p:custShow`, the child of `p:custShowLst`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomShow {
    name: ST_Xstring,
    id: u64,
    sld_lst: CustomShowSlideList,
    ext_lst: Option<Fragment>,
}

impl CustomShow {
    /// Create a custom show from a name, an ID, and its slide list.
    pub fn new(name: impl Into<ST_Xstring>, id: u64, sld_lst: CustomShowSlideList) -> Self {
        Self {
            name: name.into(),
            id,
            sld_lst,
            ext_lst: None,
        }
    }

    /// The custom show's name (`@name`).
    pub fn name(&self) -> &ST_Xstring {
        &self.name
    }

    /// Set the custom show's name.
    pub fn set_name(&mut self, v: impl Into<ST_Xstring>) {
        self.name = v.into();
    }

    /// The custom show's ID (`@id`).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Set the custom show's ID.
    pub fn set_id(&mut self, v: u64) {
        self.id = v;
    }

    /// The custom show's slide list.
    pub fn sld_lst(&self) -> &CustomShowSlideList {
        &self.sld_lst
    }

    /// Set the custom show's slide list.
    pub fn set_sld_lst(&mut self, v: CustomShowSlideList) {
        self.sld_lst = v;
    }

    /// The custom show's extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the custom show's extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let name = attr(el, "name")
            .map(ST_Xstring::from)
            .ok_or_else(|| unsupported("missing name attribute on p:custShow"))?;
        let id = attr_unsigned_int(el, "id")?
            .ok_or_else(|| unsupported("missing id attribute on p:custShow"))?;
        let mut sld_lst = None;
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            match child.local_name().as_ref() {
                "sldLst" if sld_lst.is_none() => {
                    sld_lst = Some(CustomShowSlideList::build(&child)?);
                }
                "extLst" if ext_lst.is_none() => {
                    ext_lst = Some(Fragment::from_element(&child));
                }
                _ => {}
            }
        }
        let sld_lst = sld_lst.ok_or_else(|| unsupported("missing sldLst on p:custShow"))?;
        Ok(Self {
            name,
            id,
            sld_lst,
            ext_lst,
        })
    }
}

/// The custom-show list (`p:custShowLst`, the child of `p:presentation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomShowList {
    conformance: ConformanceClass,
    shows: Vec<CustomShow>,
}

impl Default for CustomShowList {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl CustomShowList {
    /// Create a new empty custom-show list.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            shows: Vec::new(),
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// The custom shows, in document order.
    pub fn shows(&self) -> &[CustomShow] {
        &self.shows
    }

    /// Append a custom show.
    pub fn push(&mut self, show: CustomShow) {
        self.shows.push(show);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Presentation::expected_ns(conformance);
        if el.local_name().as_ref() != "custShowLst" {
            return Err(unsupported(format!(
                "expected <custShowLst> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "custShowLst root namespace does not match conformance {conformance:?}"
            )));
        }
        let mut shows = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "custShow" {
                shows.push(CustomShow::build(&child)?);
            }
        }
        Ok(Self { conformance, shows })
    }

    /// Serialize the custom-show list to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Presentation::expected_ns(self.conformance);
        let r_ns = r_ns_for(ns);
        let mut root = doc
            .create_element("p:custShowLst", Some(ns.into()))
            .expect("p:custShowLst");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        root.declare_namespace(Some("r"), r_ns).expect("xmlns:r");
        for show in &self.shows {
            let mut e = doc
                .create_element("p:custShow", Some(ns.into()))
                .expect("p:custShow");
            e.set_attribute("name", None, Some(show.name.format()))
                .expect("set name attribute");
            set_unsigned_attr(&mut e, "id", Some(show.id));
            let mut sld_lst = doc
                .create_element("p:sldLst", Some(ns.into()))
                .expect("p:sldLst");
            for r in show.sld_lst.refs() {
                let mut sld = doc.create_element("p:sld", Some(ns.into())).expect("p:sld");
                set_r_attr(&mut sld, r_ns, "r:id", Some(r.r_id()));
                sld_lst.append_child(sld).expect("append p:sld");
            }
            e.append_child(sld_lst).expect("append p:sldLst");
            if let Some(ext_lst) = &show.ext_lst {
                ext_lst.append_into(&mut e);
            }
            root.append_child(e).expect("append p:custShow");
        }
        doc.append_child(root).expect("append p:custShowLst");
        doc.to_string()
    }
}

/// The presentation's photo album (`p:photoAlbum`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoAlbum {
    conformance: ConformanceClass,
    bw: Option<bool>,
    show_captions: Option<bool>,
    layout: Option<String>,
    frame: Option<String>,
    ext_lst: Option<Fragment>,
}

impl PhotoAlbum {
    /// Create an empty photo album.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            bw: None,
            show_captions: None,
            layout: None,
            frame: None,
            ext_lst: None,
        }
    }

    /// Whether the album is black-and-white (`@bw`).
    pub fn bw(&self) -> Option<bool> {
        self.bw
    }

    /// Set the black-and-white flag.
    pub fn set_bw(&mut self, v: Option<bool>) {
        self.bw = v;
    }

    /// Whether captions are shown (`@showCaptions`).
    pub fn show_captions(&self) -> Option<bool> {
        self.show_captions
    }

    /// Set the show-captions flag.
    pub fn set_show_captions(&mut self, v: Option<bool>) {
        self.show_captions = v;
    }

    /// The album layout (`@layout`).
    pub fn layout(&self) -> Option<&str> {
        self.layout.as_deref()
    }

    /// Set the album layout.
    pub fn set_layout(&mut self, v: Option<impl Into<String>>) {
        self.layout = v.map(Into::into);
    }

    /// The frame shape (`@frame`).
    pub fn frame(&self) -> Option<&str> {
        self.frame.as_deref()
    }

    /// Set the frame shape.
    pub fn set_frame(&mut self, v: Option<impl Into<String>>) {
        self.frame = v.map(Into::into);
    }

    /// The extension list (`p:extLst`), as a lossless fragment.
    pub fn ext_lst(&self) -> Option<&Fragment> {
        self.ext_lst.as_ref()
    }

    /// Set the extension list.
    pub fn set_ext_lst(&mut self, v: Option<impl Into<Fragment>>) {
        self.ext_lst = v.map(Into::into);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let bw = parse_bool(el, "bw")?;
        let show_captions = parse_bool(el, "showCaptions")?;
        let layout = attr(el, "layout");
        let frame = attr(el, "frame");
        let mut ext_lst = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "extLst" && ext_lst.is_none() {
                ext_lst = Some(Fragment::from_element(&child));
            }
        }
        Ok(Self {
            conformance,
            bw,
            show_captions,
            layout,
            frame,
            ext_lst,
        })
    }

    /// Serialize the photo album to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Presentation::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:photoAlbum", Some(ns.into()))
            .expect("p:photoAlbum");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        set_bool_attr(&mut root, "bw", self.bw);
        set_bool_attr(&mut root, "showCaptions", self.show_captions);
        set_str_attr(&mut root, "layout", self.layout.as_deref());
        set_str_attr(&mut root, "frame", self.frame.as_deref());
        if let Some(ext_lst) = &self.ext_lst {
            ext_lst.append_into(&mut root);
        }
        doc.append_child(root).expect("append p:photoAlbum");
        doc.to_string()
    }
}

/// A customer-data entry (`p:custData`, the child of `p:custDataLst`): a
/// relationship id referencing external customer data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerData {
    r_id: ST_RelationshipId,
}

impl CustomerData {
    /// Create a customer-data entry from a relationship id.
    pub fn new(r_id: impl Into<ST_RelationshipId>) -> Self {
        Self { r_id: r_id.into() }
    }

    /// The referenced relationship (`r:id`).
    pub fn r_id(&self) -> &ST_RelationshipId {
        &self.r_id
    }

    /// Set the referenced relationship.
    pub fn set_r_id(&mut self, v: impl Into<ST_RelationshipId>) {
        self.r_id = v.into();
    }
}

/// The customer-data list (`p:custDataLst`, the child of `p:presentation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerDataList {
    conformance: ConformanceClass,
    cust_data: Vec<CustomerData>,
    tags: Option<ST_RelationshipId>,
}

impl Default for CustomerDataList {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl CustomerDataList {
    /// Create a new empty customer-data list.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            cust_data: Vec::new(),
            tags: None,
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// The customer-data entries, in document order.
    pub fn cust_data(&self) -> &[CustomerData] {
        &self.cust_data
    }

    /// Append a customer-data entry.
    pub fn push(&mut self, entry: CustomerData) {
        self.cust_data.push(entry);
    }

    /// The tags relationship (`p:tags`, optional).
    pub fn tags(&self) -> Option<&ST_RelationshipId> {
        self.tags.as_ref()
    }

    /// Set the tags relationship, or `None` to clear.
    pub fn set_tags(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.tags = v.map(Into::into);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Presentation::expected_ns(conformance);
        if el.local_name().as_ref() != "custDataLst" {
            return Err(unsupported(format!(
                "expected <custDataLst> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "custDataLst root namespace does not match conformance {conformance:?}"
            )));
        }
        let mut cust_data = Vec::new();
        let mut tags = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            match child.local_name().as_ref() {
                "custData" => {
                    let rid = relationship_attr(&child)
                        .ok_or_else(|| unsupported("missing r:id on p:custData"))?;
                    cust_data.push(CustomerData::new(ST_RelationshipId::parse(&rid)?));
                }
                "tags" if tags.is_none() => {
                    let rid = relationship_attr(&child)
                        .ok_or_else(|| unsupported("missing r:id on p:tags"))?;
                    tags = Some(ST_RelationshipId::parse(&rid)?);
                }
                _ => {}
            }
        }
        Ok(Self {
            conformance,
            cust_data,
            tags,
        })
    }

    /// Serialize the customer-data list to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Presentation::expected_ns(self.conformance);
        let r_ns = r_ns_for(ns);
        let mut root = doc
            .create_element("p:custDataLst", Some(ns.into()))
            .expect("p:custDataLst");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        root.declare_namespace(Some("r"), r_ns).expect("xmlns:r");
        for entry in &self.cust_data {
            let mut e = doc
                .create_element("p:custData", Some(ns.into()))
                .expect("p:custData");
            set_r_attr(&mut e, r_ns, "r:id", Some(entry.r_id()));
            root.append_child(e).expect("append p:custData");
        }
        if let Some(tags) = &self.tags {
            let mut e = doc
                .create_element("p:tags", Some(ns.into()))
                .expect("p:tags");
            set_r_attr(&mut e, r_ns, "r:id", Some(tags));
            root.append_child(e).expect("append p:tags");
        }
        doc.append_child(root).expect("append p:custDataLst");
        doc.to_string()
    }
}

/// One embedded font of the embedded-font list (`p:embeddedFont`, the child of
/// `p:embeddedFontLst`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmbeddedFont {
    typeface: Option<String>,
    regular: Option<ST_RelationshipId>,
    bold: Option<ST_RelationshipId>,
    italic: Option<ST_RelationshipId>,
    bold_italic: Option<ST_RelationshipId>,
}

impl EmbeddedFont {
    /// Create an embedded font entry with the given typeface.
    pub fn new(typeface: impl Into<String>) -> Self {
        Self {
            typeface: Some(typeface.into()),
            ..Self::default()
        }
    }

    /// The font's `typeface` attribute.
    pub fn typeface(&self) -> Option<&str> {
        self.typeface.as_deref()
    }

    /// Set the font's `typeface` attribute, or `None` to clear.
    pub fn set_typeface(&mut self, v: Option<impl Into<String>>) {
        self.typeface = v.map(Into::into);
    }

    /// The `r:id` of the regular font face part.
    pub fn regular(&self) -> Option<&ST_RelationshipId> {
        self.regular.as_ref()
    }

    /// Set the regular font face relationship, or `None` to clear.
    pub fn set_regular(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.regular = v.map(Into::into);
    }

    /// The `r:id` of the bold font face part.
    pub fn bold(&self) -> Option<&ST_RelationshipId> {
        self.bold.as_ref()
    }

    /// Set the bold font face relationship, or `None` to clear.
    pub fn set_bold(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.bold = v.map(Into::into);
    }

    /// The `r:id` of the italic font face part.
    pub fn italic(&self) -> Option<&ST_RelationshipId> {
        self.italic.as_ref()
    }

    /// Set the italic font face relationship, or `None` to clear.
    pub fn set_italic(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.italic = v.map(Into::into);
    }

    /// The `r:id` of the bold-italic font face part.
    pub fn bold_italic(&self) -> Option<&ST_RelationshipId> {
        self.bold_italic.as_ref()
    }

    /// Set the bold-italic font face relationship, or `None` to clear.
    pub fn set_bold_italic(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.bold_italic = v.map(Into::into);
    }
}

/// The embedded-font list (`p:embeddedFontLst`, the child of `p:presentation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedFontList {
    conformance: ConformanceClass,
    fonts: Vec<EmbeddedFont>,
}

impl Default for EmbeddedFontList {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl EmbeddedFontList {
    /// Create a new empty embedded-font list.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            fonts: Vec::new(),
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// The embedded fonts, in document order.
    pub fn fonts(&self) -> &[EmbeddedFont] {
        &self.fonts
    }

    /// Append an embedded font.
    pub fn push(&mut self, font: EmbeddedFont) {
        self.fonts.push(font);
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let expected_ns = Presentation::expected_ns(conformance);
        if el.local_name().as_ref() != "embeddedFontLst" {
            return Err(unsupported(format!(
                "expected <embeddedFontLst> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "embeddedFontLst root namespace does not match conformance {conformance:?}"
            )));
        }
        let mut fonts = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "embeddedFont" {
                fonts.push(build_embedded_font(&child)?);
            }
        }
        Ok(Self { conformance, fonts })
    }

    /// Serialize the embedded-font list to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Presentation::expected_ns(self.conformance);
        let r_ns = r_ns_for(ns);
        let a_ns = a_ns_for(ns);
        let mut root = doc
            .create_element("p:embeddedFontLst", Some(ns.into()))
            .expect("p:embeddedFontLst");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        root.declare_namespace(Some("r"), r_ns).expect("xmlns:r");
        root.declare_namespace(Some("a"), a_ns).expect("xmlns:a");
        for font in &self.fonts {
            let mut e = doc
                .create_element("p:embeddedFont", Some(ns.into()))
                .expect("p:embeddedFont");
            if let Some(typeface) = &font.typeface {
                let mut font_el = doc
                    .create_element("p:font", Some(ns.into()))
                    .expect("p:font");
                font_el
                    .set_attribute("typeface", None, Some(typeface))
                    .expect("set typeface");
                e.append_child(font_el).expect("append p:font");
            }
            set_r_child(&mut e, &doc, ns, r_ns, "regular", font.regular());
            set_r_child(&mut e, &doc, ns, r_ns, "bold", font.bold());
            set_r_child(&mut e, &doc, ns, r_ns, "italic", font.italic());
            set_r_child(&mut e, &doc, ns, r_ns, "boldItalic", font.bold_italic());
            root.append_child(e).expect("append p:embeddedFont");
        }
        doc.append_child(root).expect("append p:embeddedFontLst");
        doc.to_string()
    }
}

/// Build an [`EmbeddedFont`] from an `p:embeddedFont` element.
fn build_embedded_font(el: &XmlElement) -> Result<EmbeddedFont, OOXMLPartError> {
    let mut typeface = None;
    let mut regular = None;
    let mut bold = None;
    let mut italic = None;
    let mut bold_italic = None;
    let mut cursor = el.first_element_child();
    while let Some(child) = cursor {
        cursor = child.next_element_sibling();
        match child.local_name().as_ref() {
            "font" if typeface.is_none() => {
                typeface = attr(&child, "typeface");
            }
            "regular" if regular.is_none() => {
                regular = relationship_attr(&child).map(ST_RelationshipId::new);
            }
            "bold" if bold.is_none() => {
                bold = relationship_attr(&child).map(ST_RelationshipId::new);
            }
            "italic" if italic.is_none() => {
                italic = relationship_attr(&child).map(ST_RelationshipId::new);
            }
            "boldItalic" if bold_italic.is_none() => {
                bold_italic = relationship_attr(&child).map(ST_RelationshipId::new);
            }
            _ => {}
        }
    }
    Ok(EmbeddedFont {
        typeface,
        regular,
        bold,
        italic,
        bold_italic,
    })
}

/// Append an optional `p:`-namespaced child element carrying an `r:id`.
fn set_r_child(
    parent: &mut XmlElement,
    doc: &anyxml::tree::Document,
    ns: &str,
    r_ns: &str,
    local: &str,
    v: Option<&ST_RelationshipId>,
) {
    if let Some(v) = v {
        let qname: String = format!("p:{local}");
        let mut e = doc
            .create_element(qname.as_str(), Some(ns.into()))
            .expect("p: child");
        set_r_attr(&mut e, r_ns, "r:id", Some(v));
        parent.append_child(e).expect("append p: child");
    }
}

/// A text list style (`a:lstStyle` content model: `defPPr` plus `lvl1pPr` ..
/// `lvl9pPr`). Used for the presentation's default text style and the notes
/// master's style slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextListStyle {
    conformance: ConformanceClass,
    def_ppr: Vec<Fragment>,
    lvl_ppr: Vec<Vec<Fragment>>,
}

impl TextListStyle {
    /// Create a new empty text list style.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            def_ppr: Vec::new(),
            lvl_ppr: vec![Vec::new(); 9],
        }
    }

    /// The default paragraph properties (`defPPr`), as lossless fragments.
    pub fn def_ppr(&self) -> &[Fragment] {
        &self.def_ppr
    }

    /// Set the default paragraph properties.
    pub fn set_def_ppr(&mut self, v: Vec<impl Into<Fragment>>) {
        self.def_ppr = v.into_iter().map(Into::into).collect();
    }

    /// The level-`n` paragraph properties (`lvl{n}pPr`), 1-based, as lossless
    /// fragments.
    pub fn lvl_ppr(&self, level: usize) -> &[Fragment] {
        self.lvl_ppr
            .get(level.saturating_sub(1))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Set the level-`n` paragraph properties (`lvl{n}pPr`), 1-based.
    pub fn set_lvl_ppr(&mut self, level: usize, v: Vec<impl Into<Fragment>>) {
        if (1..=9).contains(&level) {
            self.lvl_ppr[level - 1] = v.into_iter().map(Into::into).collect();
        }
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let mut def_ppr = Vec::new();
        let mut lvl_ppr = vec![Vec::new(); 9];
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            let name: String = child.local_name().as_ref().to_string();
            if name == "defPPr" {
                def_ppr.push(Fragment::from_element(&child));
            } else if let Some(rest) = name.strip_prefix("lvl").and_then(|r| r.strip_suffix("pPr"))
                && let Ok(level) = rest.parse::<usize>()
                && (1..=9).contains(&level)
            {
                lvl_ppr[level - 1].push(Fragment::from_element(&child));
            }
        }
        Ok(Self {
            conformance,
            def_ppr,
            lvl_ppr,
        })
    }

    /// Append the list-style child elements (`defPPr`, `lvl1pPr`-`lvl9pPr`,
    /// `extLst`) to `parent`, which is the schema-valid parent element
    /// (`p:defaultTextStyle` or `a:lstStyle`).
    pub fn append_children(&self, parent: &mut XmlElement) {
        for ppr in &self.def_ppr {
            ppr.append_into(parent);
        }
        for lvl in &self.lvl_ppr {
            for ppr in lvl {
                ppr.append_into(parent);
            }
        }
    }

    /// Serialize the text list style to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let a_ns = if self.conformance == ConformanceClass::Strict {
            crate::ooxml::A_NS
        } else {
            crate::ooxml::A_NS_TRANSITIONAL
        };
        let mut root = doc
            .create_element("a:lstStyle", Some(a_ns.into()))
            .expect("a:lstStyle");
        root.declare_namespace(Some("a"), a_ns).expect("xmlns:a");
        self.append_children(&mut root);
        doc.append_child(root).expect("append a:lstStyle");
        doc.to_string()
    }
}

/// The presentation's modify verifier (`p:modifyVerifier`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModifyVerifier {
    conformance: ConformanceClass,
    algorithm_name: Option<String>,
    hash_value: Option<String>,
    salt_value: Option<String>,
    spin_value: Option<u64>,
    crypt_provider_type: Option<String>,
    crypt_algorithm_class: Option<String>,
    crypt_algorithm_type: Option<String>,
    crypt_algorithm_sid: Option<u64>,
    spin_count: Option<u64>,
    salt_data: Option<String>,
    hash_data: Option<String>,
    crypt_provider: Option<String>,
    alg_id_ext: Option<u64>,
    alg_id_ext_source: Option<String>,
    crypt_provider_type_ext: Option<u64>,
}

impl ModifyVerifier {
    /// Create an empty modify verifier.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            algorithm_name: None,
            hash_value: None,
            salt_value: None,
            spin_value: None,
            crypt_provider_type: None,
            crypt_algorithm_class: None,
            crypt_algorithm_type: None,
            crypt_algorithm_sid: None,
            spin_count: None,
            salt_data: None,
            hash_data: None,
            crypt_provider: None,
            alg_id_ext: None,
            alg_id_ext_source: None,
            crypt_provider_type_ext: None,
        }
    }

    /// The hashing algorithm name (`@algorithmName`).
    pub fn algorithm_name(&self) -> Option<&str> {
        self.algorithm_name.as_deref()
    }

    /// Set the hashing algorithm name.
    pub fn set_algorithm_name(&mut self, v: Option<impl Into<String>>) {
        self.algorithm_name = v.map(Into::into);
    }

    /// The hash value (`@hashValue`).
    pub fn hash_value(&self) -> Option<&str> {
        self.hash_value.as_deref()
    }

    /// Set the hash value.
    pub fn set_hash_value(&mut self, v: Option<impl Into<String>>) {
        self.hash_value = v.map(Into::into);
    }

    /// The salt value (`@saltValue`).
    pub fn salt_value(&self) -> Option<&str> {
        self.salt_value.as_deref()
    }

    /// Set the salt value.
    pub fn set_salt_value(&mut self, v: Option<impl Into<String>>) {
        self.salt_value = v.map(Into::into);
    }

    /// The spin value (`@spinValue`).
    pub fn spin_value(&self) -> Option<u64> {
        self.spin_value
    }

    /// Set the spin value.
    pub fn set_spin_value(&mut self, v: Option<u64>) {
        self.spin_value = v;
    }

    /// The cryptographic provider type (`@cryptProviderType`).
    pub fn crypt_provider_type(&self) -> Option<&str> {
        self.crypt_provider_type.as_deref()
    }

    /// Set the cryptographic provider type.
    pub fn set_crypt_provider_type(&mut self, v: Option<impl Into<String>>) {
        self.crypt_provider_type = v.map(Into::into);
    }

    /// The cryptographic algorithm class (`@cryptAlgorithmClass`).
    pub fn crypt_algorithm_class(&self) -> Option<&str> {
        self.crypt_algorithm_class.as_deref()
    }

    /// Set the cryptographic algorithm class.
    pub fn set_crypt_algorithm_class(&mut self, v: Option<impl Into<String>>) {
        self.crypt_algorithm_class = v.map(Into::into);
    }

    /// The cryptographic algorithm type (`@cryptAlgorithmType`).
    pub fn crypt_algorithm_type(&self) -> Option<&str> {
        self.crypt_algorithm_type.as_deref()
    }

    /// Set the cryptographic algorithm type.
    pub fn set_crypt_algorithm_type(&mut self, v: Option<impl Into<String>>) {
        self.crypt_algorithm_type = v.map(Into::into);
    }

    /// The cryptographic algorithm ID (`@cryptAlgorithmSid`).
    pub fn crypt_algorithm_sid(&self) -> Option<u64> {
        self.crypt_algorithm_sid
    }

    /// Set the cryptographic algorithm ID.
    pub fn set_crypt_algorithm_sid(&mut self, v: Option<u64>) {
        self.crypt_algorithm_sid = v;
    }

    /// The spin count (`@spinCount`).
    pub fn spin_count(&self) -> Option<u64> {
        self.spin_count
    }

    /// Set the spin count.
    pub fn set_spin_count(&mut self, v: Option<u64>) {
        self.spin_count = v;
    }

    /// The salt data (`@saltData`).
    pub fn salt_data(&self) -> Option<&str> {
        self.salt_data.as_deref()
    }

    /// Set the salt data.
    pub fn set_salt_data(&mut self, v: Option<impl Into<String>>) {
        self.salt_data = v.map(Into::into);
    }

    /// The hash data (`@hashData`).
    pub fn hash_data(&self) -> Option<&str> {
        self.hash_data.as_deref()
    }

    /// Set the hash data.
    pub fn set_hash_data(&mut self, v: Option<impl Into<String>>) {
        self.hash_data = v.map(Into::into);
    }

    /// The cryptographic provider (`@cryptProvider`).
    pub fn crypt_provider(&self) -> Option<&str> {
        self.crypt_provider.as_deref()
    }

    /// Set the cryptographic provider.
    pub fn set_crypt_provider(&mut self, v: Option<impl Into<String>>) {
        self.crypt_provider = v.map(Into::into);
    }

    /// The extended algorithm ID (`@algIdExt`).
    pub fn alg_id_ext(&self) -> Option<u64> {
        self.alg_id_ext
    }

    /// Set the extended algorithm ID.
    pub fn set_alg_id_ext(&mut self, v: Option<u64>) {
        self.alg_id_ext = v;
    }

    /// The extended algorithm ID source (`@algIdExtSource`).
    pub fn alg_id_ext_source(&self) -> Option<&str> {
        self.alg_id_ext_source.as_deref()
    }

    /// Set the extended algorithm ID source.
    pub fn set_alg_id_ext_source(&mut self, v: Option<impl Into<String>>) {
        self.alg_id_ext_source = v.map(Into::into);
    }

    /// The extended cryptographic provider type (`@cryptProviderTypeExt`).
    pub fn crypt_provider_type_ext(&self) -> Option<u64> {
        self.crypt_provider_type_ext
    }

    /// Set the extended cryptographic provider type.
    pub fn set_crypt_provider_type_ext(&mut self, v: Option<u64>) {
        self.crypt_provider_type_ext = v;
    }

    fn build(el: &XmlElement, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            conformance,
            algorithm_name: attr(el, "algorithmName"),
            hash_value: attr_base64(el, "hashValue")?,
            salt_value: attr_base64(el, "saltValue")?,
            spin_value: attr_unsigned_int(el, "spinValue")?,
            crypt_provider_type: attr(el, "cryptProviderType"),
            crypt_algorithm_class: attr(el, "cryptAlgorithmClass"),
            crypt_algorithm_type: attr(el, "cryptAlgorithmType"),
            crypt_algorithm_sid: attr_unsigned_int(el, "cryptAlgorithmSid")?,
            spin_count: attr_unsigned_int(el, "spinCount")?,
            salt_data: attr_base64(el, "saltData")?,
            hash_data: attr_base64(el, "hashData")?,
            crypt_provider: attr(el, "cryptProvider"),
            alg_id_ext: attr_unsigned_int(el, "algIdExt")?,
            alg_id_ext_source: attr(el, "algIdExtSource"),
            crypt_provider_type_ext: attr_unsigned_int(el, "cryptProviderTypeExt")?,
        })
    }

    /// Serialize the modify verifier to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Presentation::expected_ns(self.conformance);
        let mut root = doc
            .create_element("p:modifyVerifier", Some(ns.into()))
            .expect("p:modifyVerifier");
        root.declare_namespace(Some("p"), ns).expect("xmlns:p");
        set_str_attr(&mut root, "algorithmName", self.algorithm_name.as_deref());
        set_base64_attr(&mut root, "hashValue", self.hash_value.as_deref());
        set_base64_attr(&mut root, "saltValue", self.salt_value.as_deref());
        set_unsigned_attr(&mut root, "spinValue", self.spin_value);
        set_str_attr(
            &mut root,
            "cryptProviderType",
            self.crypt_provider_type.as_deref(),
        );
        set_str_attr(
            &mut root,
            "cryptAlgorithmClass",
            self.crypt_algorithm_class.as_deref(),
        );
        set_str_attr(
            &mut root,
            "cryptAlgorithmType",
            self.crypt_algorithm_type.as_deref(),
        );
        set_unsigned_attr(&mut root, "cryptAlgorithmSid", self.crypt_algorithm_sid);
        set_unsigned_attr(&mut root, "spinCount", self.spin_count);
        set_base64_attr(&mut root, "saltData", self.salt_data.as_deref());
        set_base64_attr(&mut root, "hashData", self.hash_data.as_deref());
        set_str_attr(&mut root, "cryptProvider", self.crypt_provider.as_deref());
        set_unsigned_attr(&mut root, "algIdExt", self.alg_id_ext);
        set_str_attr(
            &mut root,
            "algIdExtSource",
            self.alg_id_ext_source.as_deref(),
        );
        set_unsigned_attr(
            &mut root,
            "cryptProviderTypeExt",
            self.crypt_provider_type_ext,
        );
        doc.append_child(root).expect("append p:modifyVerifier");
        doc.to_string()
    }
}

/// An empty strict-conformance color map.
const EMPTY_CLR_MAP_STRICT: &str = concat!(
    "<p:clrMap xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
    "bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" ",
    "accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" ",
    "accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" ",
    "hlink=\"hlink\" folHlink=\"folHlink\"/>",
);

/// An empty transitional-conformance color map.
const EMPTY_CLR_MAP_TRANSITIONAL: &str = concat!(
    "<p:clrMap xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
    "bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" ",
    "accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" ",
    "accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" ",
    "hlink=\"hlink\" folHlink=\"folHlink\"/>",
);

#[cfg(test)]
mod slide_tests {
    use super::*;

    #[test]
    fn parse_minimal_slide_strict() {
        let slide = Slide::from_xml(SLIDE_STRICT, ConformanceClass::Strict)
            .expect("strict slide must parse");
        assert_eq!(slide.conformance(), ConformanceClass::Strict);
        assert!(slide.transition().is_none());
    }

    #[test]
    fn parse_minimal_slide_transitional() {
        let slide = Slide::from_xml(SLIDE_TRANSITIONAL, ConformanceClass::Transitional)
            .expect("transitional slide must parse");
        assert_eq!(slide.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn missing_csld_is_rejected() {
        let xml = concat!(
            "<p:sld xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
            "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\"/>",
        );
        assert!(Slide::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn wrong_root_is_rejected() {
        let xml = "<p:totallyBogus xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\"/>";
        assert!(Slide::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_minimal_slide() {
        let slide = Slide::with_conformance(ConformanceClass::Strict);
        let xml = slide.to_xml();
        let reparsed = Slide::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal slide must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
        assert!(reparsed.show().is_none());
    }

    #[test]
    fn round_trip_populated_slide() {
        let mut slide = Slide::with_conformance(ConformanceClass::Strict);
        slide.set_show(Some(false));
        slide.set_show_master_sp(Some(true));
        slide.c_sld_mut().set_name(Some(ST_Xstring::new("Slide1")));
        slide
            .c_sld_mut()
            .set_sp_tree(Fragment::new(EMPTY_SP_TREE_STRICT));

        let xml = slide.to_xml();
        let reparsed = Slide::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped slide must validate and parse");
        assert_eq!(reparsed.show(), Some(false));
        assert_eq!(reparsed.c_sld().name().map(|n| n.format()), Some("Slide1"));
    }

    #[test]
    fn round_trip_populated_slide_transitional() {
        let mut slide = Slide::with_conformance(ConformanceClass::Transitional);
        slide.set_show(Some(true));
        let xml = slide.to_xml();
        let reparsed = Slide::from_xml(&xml, ConformanceClass::Transitional)
            .expect("round-tripped transitional slide must validate and parse");
        assert_eq!(reparsed.show(), Some(true));
    }

    const SLIDE_STRICT: &str = concat!(
        "<p:sld xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
        "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\" ",
        "xmlns:r=\"http://purl.oclc.org/ooxml/officeDocument/relationships\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "</p:sld>",
    );

    const SLIDE_TRANSITIONAL: &str = concat!(
        "<p:sld xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
        "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" ",
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "</p:sld>",
    );
}

#[cfg(test)]
mod master_tests {
    use super::*;

    #[test]
    fn parse_minimal_slide_master_strict() {
        let master = SlideMaster::from_xml(SLIDE_MASTER_STRICT, ConformanceClass::Strict)
            .expect("strict slide master must parse");
        assert_eq!(master.conformance(), ConformanceClass::Strict);
        assert!(master.sld_layout_id_lst().is_none());
    }

    #[test]
    fn parse_minimal_slide_master_transitional() {
        let master =
            SlideMaster::from_xml(SLIDE_MASTER_TRANSITIONAL, ConformanceClass::Transitional)
                .expect("transitional slide master must parse");
        assert_eq!(master.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn missing_clr_map_is_rejected() {
        let xml = concat!(
            "<p:sldMaster xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
            "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\">",
            "<p:cSld>",
            "<p:spTree>",
            "<p:nvGrpSpPr>",
            "<p:cNvPr id=\"1\" name=\"\"/>",
            "<p:cNvGrpSpPr/>",
            "<p:nvPr/>",
            "</p:nvGrpSpPr>",
            "<p:grpSpPr/>",
            "</p:spTree>",
            "</p:cSld>",
            "</p:sldMaster>",
        );
        assert!(SlideMaster::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_minimal_slide_master() {
        let master = SlideMaster::with_conformance(ConformanceClass::Strict);
        let xml = master.to_xml();
        let reparsed = SlideMaster::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal slide master must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
    }

    #[test]
    fn round_trip_populated_slide_master() {
        let mut master = SlideMaster::with_conformance(ConformanceClass::Strict);
        master.set_preserve(Some(false));
        let mut lst = PresentationIdList::new();
        lst.push(PresentationIdEntry::new_sld_layout_id(
            Some(2147483648),
            ST_RelationshipId::new("rId1"),
        ));
        master.set_sld_layout_id_lst(Some(lst));

        let xml = master.to_xml();
        let reparsed = SlideMaster::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped slide master must validate and parse");
        assert_eq!(reparsed.preserve(), Some(false));
        assert_eq!(reparsed.sld_layout_id_lst().unwrap().entries().len(), 1);
    }

    #[test]
    fn round_trip_populated_slide_master_transitional() {
        let master = SlideMaster::with_conformance(ConformanceClass::Transitional);
        let xml = master.to_xml();
        let reparsed = SlideMaster::from_xml(&xml, ConformanceClass::Transitional)
            .expect("round-tripped transitional slide master must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
    }

    const SLIDE_MASTER_STRICT: &str = concat!(
        "<p:sldMaster xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
        "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\" ",
        "xmlns:r=\"http://purl.oclc.org/ooxml/officeDocument/relationships\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" ",
        "accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" ",
        "accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" ",
        "hlink=\"hlink\" folHlink=\"folHlink\"/>",
        "</p:sldMaster>",
    );

    const SLIDE_MASTER_TRANSITIONAL: &str = concat!(
        "<p:sldMaster xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
        "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" ",
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" ",
        "accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" ",
        "accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" ",
        "hlink=\"hlink\" folHlink=\"folHlink\"/>",
        "</p:sldMaster>",
    );
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn parse_minimal_slide_layout_strict() {
        let layout = SlideLayout::from_xml(SLIDE_LAYOUT_STRICT, ConformanceClass::Strict)
            .expect("strict slide layout must parse");
        assert_eq!(layout.conformance(), ConformanceClass::Strict);
    }

    #[test]
    fn parse_minimal_slide_layout_transitional() {
        let layout =
            SlideLayout::from_xml(SLIDE_LAYOUT_TRANSITIONAL, ConformanceClass::Transitional)
                .expect("transitional slide layout must parse");
        assert_eq!(layout.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn missing_csld_is_rejected() {
        let xml = concat!(
            "<p:sldLayout xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
            "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\"/>",
        );
        assert!(SlideLayout::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_minimal_slide_layout() {
        let layout = SlideLayout::with_conformance(ConformanceClass::Strict);
        let xml = layout.to_xml();
        let reparsed = SlideLayout::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal slide layout must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
    }

    #[test]
    fn round_trip_populated_slide_layout() {
        let mut layout = SlideLayout::with_conformance(ConformanceClass::Strict);
        layout.set_layout_type(Some(ST_Xstring::new("titleOnly")));
        layout.set_preserve(Some(true));
        layout
            .c_sld_mut()
            .set_name(Some(ST_Xstring::new("Layout1")));

        let xml = layout.to_xml();
        let reparsed = SlideLayout::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped slide layout must validate and parse");
        assert_eq!(reparsed.layout_type().unwrap().format(), "titleOnly");
        assert_eq!(reparsed.preserve(), Some(true));
        assert_eq!(reparsed.c_sld().name().map(|n| n.format()), Some("Layout1"));
    }

    #[test]
    fn round_trip_populated_slide_layout_transitional() {
        let mut layout = SlideLayout::with_conformance(ConformanceClass::Transitional);
        layout.set_user_drawn(Some(true));
        let xml = layout.to_xml();
        let reparsed = SlideLayout::from_xml(&xml, ConformanceClass::Transitional)
            .expect("round-tripped transitional slide layout must validate and parse");
        assert_eq!(reparsed.user_drawn(), Some(true));
    }

    const SLIDE_LAYOUT_STRICT: &str = concat!(
        "<p:sldLayout xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
        "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\" ",
        "xmlns:r=\"http://purl.oclc.org/ooxml/officeDocument/relationships\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "</p:sldLayout>",
    );

    const SLIDE_LAYOUT_TRANSITIONAL: &str = concat!(
        "<p:sldLayout xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
        "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" ",
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "</p:sldLayout>",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRES_STRICT: &str = concat!(
        "<p:presentation xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
        "xmlns:r=\"http://purl.oclc.org/ooxml/officeDocument/relationships\">",
        "<p:sldIdLst>",
        "<p:sldId id=\"256\" r:id=\"rId1\"/>",
        "</p:sldIdLst>",
        "<p:notesSz cx=\"6858000\" cy=\"9144000\"/>",
        "</p:presentation>",
    );

    const PRES_TRANSITIONAL: &str = concat!(
        "<p:presentation xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
        "<p:sldIdLst>",
        "<p:sldId id=\"256\" r:id=\"rId1\"/>",
        "</p:sldIdLst>",
        "<p:notesSz cx=\"6858000\" cy=\"9144000\"/>",
        "</p:presentation>",
    );

    #[test]
    fn parse_minimal_presentation_strict() {
        let pres = Presentation::from_xml(PRES_STRICT, ConformanceClass::Strict)
            .expect("strict presentation must parse");
        assert_eq!(pres.conformance(), ConformanceClass::Strict);
        let lst = pres.sld_id_lst().expect("sldIdLst");
        assert_eq!(lst.entries().len(), 1);
        assert_eq!(lst.entries()[0].id(), Some(256));
        assert_eq!(lst.entries()[0].r_id().format(), "rId1");
        assert_eq!(pres.notes_sz().cx().to_string(), "6858000");
        assert_eq!(pres.notes_sz().cy().to_string(), "9144000");
    }

    #[test]
    fn parse_minimal_presentation_transitional() {
        let pres = Presentation::from_xml(PRES_TRANSITIONAL, ConformanceClass::Transitional)
            .expect("transitional presentation must parse");
        assert_eq!(pres.conformance(), ConformanceClass::Transitional);
        assert_eq!(pres.sld_id_lst().unwrap().entries().len(), 1);
    }

    #[test]
    fn missing_notes_sz_is_rejected() {
        let xml = concat!(
            "<p:presentation xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\">",
            "</p:presentation>",
        );
        assert!(Presentation::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn wrong_root_is_rejected() {
        let xml = "<p:totallyBogus xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\"/>";
        assert!(Presentation::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_minimal_presentation() {
        let pres = Presentation::with_conformance(ConformanceClass::Strict);
        let xml = pres.to_xml();
        // The default presentation serializes a valid minimal document
        // (the schema requires p:notesSz), so it must round-trip cleanly.
        let reparsed = Presentation::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal presentation must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
        assert!(reparsed.sld_id_lst().is_none());
        assert!(reparsed.sld_sz().is_none());
    }

    #[test]
    fn round_trip_populated_presentation() {
        let mut pres = Presentation::with_conformance(ConformanceClass::Strict);
        pres.set_server_zoom(Some(ST_Xstring::new("50%")));
        pres.set_first_slide_num(Some(1));
        pres.set_rtl(Some(true));
        pres.set_bookmark_id_seed(Some(1));
        let mut lst = PresentationIdList::new();
        lst.push(PresentationIdEntry::new(
            Some(256),
            ST_RelationshipId::new("rId1"),
        ));
        lst.push(PresentationIdEntry::new(
            Some(257),
            ST_RelationshipId::new("rId2"),
        ));
        pres.set_sld_id_lst(Some(lst));
        pres.set_sld_sz(Some(SlideSize::new(9144000, 6858000)));
        pres.set_notes_sz(PosSize2D::new(6858000, 9144000));
        pres.set_kinsoku(Some(Kinsoku::new(
            ST_Xstring::new("(![{"),
            ST_Xstring::new(")]}"),
        )));

        let xml = pres.to_xml();
        let reparsed = Presentation::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped presentation must validate and parse");
        assert_eq!(reparsed.server_zoom().unwrap().format(), "50%");
        assert_eq!(reparsed.first_slide_num(), Some(1));
        assert_eq!(reparsed.rtl(), Some(true));
        assert_eq!(reparsed.bookmark_id_seed(), Some(1));
        assert_eq!(reparsed.sld_id_lst().unwrap().entries().len(), 2);
        assert_eq!(reparsed.sld_sz().unwrap().cx(), 9144000);
        assert_eq!(reparsed.notes_sz().cx().to_string(), "6858000");
        assert_eq!(
            reparsed.kinsoku().unwrap().inval_st_chars().format(),
            "(![{"
        );
    }

    #[test]
    fn round_trip_presentation_children_strict() {
        let mut pres = Presentation::with_conformance(ConformanceClass::Strict);
        pres.set_smart_tags(Some(ST_RelationshipId::new("rId10")));
        let mut fonts = EmbeddedFontList::with_conformance(ConformanceClass::Strict);
        fonts.push(EmbeddedFont::new("Arial"));
        pres.set_embedded_font_lst(Some(fonts));
        let mut shows = CustomShowList::with_conformance(ConformanceClass::Strict);
        let mut sld_lst = CustomShowSlideList::new();
        sld_lst.push(CustomShowSlideRef::new(ST_RelationshipId::new("rId1")));
        shows.push(CustomShow::new(ST_Xstring::new("My Show"), 1, sld_lst));
        pres.set_cust_show_lst(Some(shows));
        pres.set_photo_album(Some(PhotoAlbum::with_conformance(ConformanceClass::Strict)));
        let mut cust = CustomerDataList::with_conformance(ConformanceClass::Strict);
        cust.push(CustomerData::new(ST_RelationshipId::new("rId20")));
        cust.set_tags(Some(ST_RelationshipId::new("rId21")));
        pres.set_cust_data_lst(Some(cust));
        let mut style = TextListStyle::with_conformance(ConformanceClass::Strict);
        style.set_def_ppr(vec![Fragment::new(
            "<a:defPPr xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\"><a:defRPr/></a:defPPr>",
        )]);
        pres.set_default_text_style(Some(style));
        let mut verifier = ModifyVerifier::with_conformance(ConformanceClass::Strict);
        verifier.set_algorithm_name(Some("SHA-512"));
        verifier.set_spin_value(Some(100000));
        pres.set_modify_verifier(Some(verifier));

        let xml = pres.to_xml();
        let reparsed = Presentation::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped presentation with children must validate and parse");
        assert_eq!(reparsed.smart_tags().unwrap().format(), "rId10");
        assert_eq!(reparsed.embedded_font_lst().unwrap().fonts().len(), 1);
        assert_eq!(
            reparsed.embedded_font_lst().unwrap().fonts()[0].typeface(),
            Some("Arial")
        );
        assert_eq!(reparsed.cust_show_lst().unwrap().shows().len(), 1);
        assert_eq!(
            reparsed.cust_show_lst().unwrap().shows()[0].name().format(),
            "My Show"
        );
        assert_eq!(
            reparsed.cust_show_lst().unwrap().shows()[0]
                .sld_lst()
                .refs()
                .len(),
            1
        );
        assert!(reparsed.photo_album().is_some());
        assert_eq!(reparsed.cust_data_lst().unwrap().cust_data().len(), 1);
        assert_eq!(
            reparsed.cust_data_lst().unwrap().tags().unwrap().format(),
            "rId21"
        );
        assert_eq!(reparsed.default_text_style().unwrap().def_ppr().len(), 1);
        assert_eq!(
            reparsed.modify_verifier().unwrap().algorithm_name(),
            Some("SHA-512")
        );
        assert_eq!(
            reparsed.modify_verifier().unwrap().spin_value(),
            Some(100000)
        );
    }

    #[test]
    fn round_trip_presentation_children_transitional() {
        let mut pres = Presentation::with_conformance(ConformanceClass::Transitional);
        pres.set_smart_tags(Some(ST_RelationshipId::new("rId10")));
        let mut fonts = EmbeddedFontList::with_conformance(ConformanceClass::Transitional);
        fonts.push(EmbeddedFont::new("Arial"));
        pres.set_embedded_font_lst(Some(fonts));
        let mut shows = CustomShowList::with_conformance(ConformanceClass::Transitional);
        let mut sld_lst = CustomShowSlideList::new();
        sld_lst.push(CustomShowSlideRef::new(ST_RelationshipId::new("rId1")));
        shows.push(CustomShow::new(ST_Xstring::new("My Show"), 1, sld_lst));
        pres.set_cust_show_lst(Some(shows));
        let mut cust = CustomerDataList::with_conformance(ConformanceClass::Transitional);
        cust.push(CustomerData::new(ST_RelationshipId::new("rId20")));
        pres.set_cust_data_lst(Some(cust));

        let xml = pres.to_xml();
        let reparsed = Presentation::from_xml(&xml, ConformanceClass::Transitional).expect(
            "round-tripped transitional presentation with children must validate and parse",
        );
        assert_eq!(reparsed.smart_tags().unwrap().format(), "rId10");
        assert_eq!(reparsed.embedded_font_lst().unwrap().fonts().len(), 1);
        assert_eq!(reparsed.cust_show_lst().unwrap().shows().len(), 1);
        assert_eq!(reparsed.cust_data_lst().unwrap().cust_data().len(), 1);
    }
}

#[cfg(test)]
mod notes_master_tests {
    use super::*;

    #[test]
    fn parse_minimal_notes_master_strict() {
        let master = NotesMaster::from_xml(NOTES_MASTER_STRICT, ConformanceClass::Strict)
            .expect("strict notes master must parse");
        assert_eq!(master.conformance(), ConformanceClass::Strict);
        assert!(master.hf().is_none());
        assert!(master.notes_style().is_none());
    }

    #[test]
    fn parse_minimal_notes_master_transitional() {
        let master =
            NotesMaster::from_xml(NOTES_MASTER_TRANSITIONAL, ConformanceClass::Transitional)
                .expect("transitional notes master must parse");
        assert_eq!(master.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn missing_clr_map_is_rejected() {
        let xml = concat!(
            "<p:notesMaster xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
            "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\">",
            "<p:cSld>",
            "<p:spTree>",
            "<p:nvGrpSpPr>",
            "<p:cNvPr id=\"1\" name=\"\"/>",
            "<p:cNvGrpSpPr/>",
            "<p:nvPr/>",
            "</p:nvGrpSpPr>",
            "<p:grpSpPr/>",
            "</p:spTree>",
            "</p:cSld>",
            "</p:notesMaster>",
        );
        assert!(NotesMaster::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_minimal_notes_master() {
        let master = NotesMaster::with_conformance(ConformanceClass::Strict);
        let xml = master.to_xml();
        let reparsed = NotesMaster::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal notes master must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
    }

    #[test]
    fn round_trip_minimal_notes_master_transitional() {
        let master = NotesMaster::with_conformance(ConformanceClass::Transitional);
        let xml = master.to_xml();
        let reparsed = NotesMaster::from_xml(&xml, ConformanceClass::Transitional)
            .expect("minimal transitional notes master must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn round_trip_populated_notes_master() {
        let mut master = NotesMaster::with_conformance(ConformanceClass::Strict);
        master
            .c_sld_mut()
            .set_name(Some(ST_Xstring::new("NotesMaster")));
        master.set_notes_style(Some(Fragment::new(EMPTY_NOTES_STYLE_STRICT)));

        let xml = master.to_xml();
        let reparsed = NotesMaster::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped notes master must validate and parse");
        assert!(reparsed.c_sld().name().is_some());
        assert!(reparsed.notes_style().is_some());
    }

    const NOTES_MASTER_STRICT: &str = concat!(
        "<p:notesMaster xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
        "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" ",
        "accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" ",
        "accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" ",
        "hlink=\"hlink\" folHlink=\"folHlink\"/>",
        "</p:notesMaster>",
    );

    const NOTES_MASTER_TRANSITIONAL: &str = concat!(
        "<p:notesMaster xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
        "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" ",
        "accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" ",
        "accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" ",
        "hlink=\"hlink\" folHlink=\"folHlink\"/>",
        "</p:notesMaster>",
    );

    const EMPTY_NOTES_STYLE_STRICT: &str = concat!(
        "<p:notesStyle xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
        "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\"/>",
    );
}

#[cfg(test)]
mod notes_slide_tests {
    use super::*;

    #[test]
    fn parse_minimal_notes_slide_strict() {
        let notes = NotesSlide::from_xml(NOTES_SLIDE_STRICT, ConformanceClass::Strict)
            .expect("strict notes slide must parse");
        assert_eq!(notes.conformance(), ConformanceClass::Strict);
        assert!(notes.clr_map_ovr().is_none());
    }

    #[test]
    fn parse_minimal_notes_slide_transitional() {
        let notes = NotesSlide::from_xml(NOTES_SLIDE_TRANSITIONAL, ConformanceClass::Transitional)
            .expect("transitional notes slide must parse");
        assert_eq!(notes.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn missing_csld_is_rejected() {
        let xml = concat!(
            "<p:notes xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
            "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\"/>",
        );
        assert!(NotesSlide::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_minimal_notes_slide() {
        let notes = NotesSlide::with_conformance(ConformanceClass::Strict);
        let xml = notes.to_xml();
        let reparsed = NotesSlide::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal notes slide must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
    }

    #[test]
    fn round_trip_populated_notes_slide() {
        let mut notes = NotesSlide::with_conformance(ConformanceClass::Strict);
        notes.set_show_master_sp(Some(false));
        notes.c_sld_mut().set_name(Some(ST_Xstring::new("Notes1")));

        let xml = notes.to_xml();
        let reparsed = NotesSlide::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped notes slide must validate and parse");
        assert_eq!(reparsed.show_master_sp(), Some(false));
        assert_eq!(reparsed.c_sld().name().map(|n| n.format()), Some("Notes1"));
    }

    #[test]
    fn round_trip_populated_notes_slide_transitional() {
        let mut notes = NotesSlide::with_conformance(ConformanceClass::Transitional);
        notes.set_show_master_ph_anim(Some(true));
        let xml = notes.to_xml();
        let reparsed = NotesSlide::from_xml(&xml, ConformanceClass::Transitional)
            .expect("round-tripped transitional notes slide must validate and parse");
        assert_eq!(reparsed.show_master_ph_anim(), Some(true));
    }

    const NOTES_SLIDE_STRICT: &str = concat!(
        "<p:notes xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
        "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "</p:notes>",
    );

    const NOTES_SLIDE_TRANSITIONAL: &str = concat!(
        "<p:notes xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
        "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "</p:notes>",
    );
}

#[cfg(test)]
mod handout_master_tests {
    use super::*;

    #[test]
    fn parse_minimal_handout_master_strict() {
        let master = HandoutMaster::from_xml(HANDOUT_MASTER_STRICT, ConformanceClass::Strict)
            .expect("strict handout master must parse");
        assert_eq!(master.conformance(), ConformanceClass::Strict);
        assert!(master.hf().is_none());
    }

    #[test]
    fn parse_minimal_handout_master_transitional() {
        let master =
            HandoutMaster::from_xml(HANDOUT_MASTER_TRANSITIONAL, ConformanceClass::Transitional)
                .expect("transitional handout master must parse");
        assert_eq!(master.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn missing_clr_map_is_rejected() {
        let xml = concat!(
            "<p:handoutMaster xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
            "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\">",
            "<p:cSld>",
            "<p:spTree>",
            "<p:nvGrpSpPr>",
            "<p:cNvPr id=\"1\" name=\"\"/>",
            "<p:cNvGrpSpPr/>",
            "<p:nvPr/>",
            "</p:nvGrpSpPr>",
            "<p:grpSpPr/>",
            "</p:spTree>",
            "</p:cSld>",
            "</p:handoutMaster>",
        );
        assert!(HandoutMaster::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_minimal_handout_master() {
        let master = HandoutMaster::with_conformance(ConformanceClass::Strict);
        let xml = master.to_xml();
        let reparsed = HandoutMaster::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal handout master must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
    }

    #[test]
    fn round_trip_minimal_handout_master_transitional() {
        let master = HandoutMaster::with_conformance(ConformanceClass::Transitional);
        let xml = master.to_xml();
        let reparsed = HandoutMaster::from_xml(&xml, ConformanceClass::Transitional)
            .expect("minimal transitional handout master must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn round_trip_populated_handout_master() {
        let mut master = HandoutMaster::with_conformance(ConformanceClass::Strict);
        master
            .c_sld_mut()
            .set_name(Some(ST_Xstring::new("HandoutMaster")));

        let xml = master.to_xml();
        let reparsed = HandoutMaster::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped handout master must validate and parse");
        assert!(reparsed.c_sld().name().is_some());
    }

    const HANDOUT_MASTER_STRICT: &str = concat!(
        "<p:handoutMaster xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
        "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" ",
        "accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" ",
        "accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" ",
        "hlink=\"hlink\" folHlink=\"folHlink\"/>",
        "</p:handoutMaster>",
    );

    const HANDOUT_MASTER_TRANSITIONAL: &str = concat!(
        "<p:handoutMaster xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
        "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">",
        "<p:cSld>",
        "<p:spTree>",
        "<p:nvGrpSpPr>",
        "<p:cNvPr id=\"1\" name=\"\"/>",
        "<p:cNvGrpSpPr/>",
        "<p:nvPr/>",
        "</p:nvGrpSpPr>",
        "<p:grpSpPr/>",
        "</p:spTree>",
        "</p:cSld>",
        "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" ",
        "accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" ",
        "accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" ",
        "hlink=\"hlink\" folHlink=\"folHlink\"/>",
        "</p:handoutMaster>",
    );
}

#[cfg(test)]
mod view_props_tests {
    use super::*;

    #[test]
    fn parse_minimal_view_props_strict() {
        let xml = "<p:viewPr xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\"/>";
        let view_props = ViewProps::from_xml(xml, ConformanceClass::Strict)
            .expect("strict view properties must parse");
        assert_eq!(view_props.conformance(), ConformanceClass::Strict);
        assert!(view_props.last_view().is_none());
        assert!(view_props.show_comments().is_none());
    }

    #[test]
    fn parse_minimal_view_props_transitional() {
        let view_props =
            ViewProps::from_xml(VIEW_PROPS_TRANSITIONAL, ConformanceClass::Transitional)
                .expect("transitional view properties must parse");
        assert_eq!(view_props.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn parse_view_props_with_attributes() {
        let xml = concat!(
            "<p:viewPr xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
            "lastView=\"sldView\" showComments=\"1\"/>",
        );
        let view_props = ViewProps::from_xml(xml, ConformanceClass::Strict)
            .expect("view properties with attributes must parse");
        assert!(view_props.last_view().is_some());
        assert_eq!(view_props.show_comments(), Some(true));
    }

    #[test]
    fn round_trip_minimal_view_props() {
        let view_props = ViewProps::with_conformance(ConformanceClass::Strict);
        let xml = view_props.to_xml();
        let reparsed = ViewProps::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal view properties must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
    }

    #[test]
    fn round_trip_minimal_view_props_transitional() {
        let view_props = ViewProps::with_conformance(ConformanceClass::Transitional);
        let xml = view_props.to_xml();
        let reparsed = ViewProps::from_xml(&xml, ConformanceClass::Transitional)
            .expect("minimal transitional view properties must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn round_trip_view_props_with_attributes() {
        let mut view_props = ViewProps::with_conformance(ConformanceClass::Strict);
        view_props.set_last_view(Some("sldView".to_string()));
        view_props.set_show_comments(Some(true));

        let xml = view_props.to_xml();
        let reparsed = ViewProps::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped view properties must validate and parse");
        assert_eq!(reparsed.last_view(), Some("sldView"));
        assert_eq!(reparsed.show_comments(), Some(true));
    }

    const VIEW_PROPS_TRANSITIONAL: &str = concat!(
        "<p:viewPr xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
        "lastView=\"sldView\" showComments=\"1\"/>",
    );
}

#[cfg(test)]
mod pres_props_tests {
    use super::*;

    #[test]
    fn parse_minimal_pres_props_strict() {
        let xml = "<p:presentationPr xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\"/>";
        let pres_props = PresProps::from_xml(xml, ConformanceClass::Strict)
            .expect("strict presentation properties must parse");
        assert_eq!(pres_props.conformance(), ConformanceClass::Strict);
        assert!(pres_props.prn_pr().is_none());
        assert!(pres_props.show_pr().is_none());
        assert!(pres_props.clr_mru().is_none());
        assert!(pres_props.ext_lst().is_none());
    }

    #[test]
    fn parse_minimal_pres_props_transitional() {
        let xml = "<p:presentationPr xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"/>";
        let pres_props = PresProps::from_xml(xml, ConformanceClass::Transitional)
            .expect("transitional presentation properties must parse");
        assert_eq!(pres_props.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn round_trip_minimal_pres_props() {
        let pres_props = PresProps::with_conformance(ConformanceClass::Strict);
        let xml = pres_props.to_xml();
        let reparsed = PresProps::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal presentation properties must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
    }

    #[test]
    fn round_trip_minimal_pres_props_transitional() {
        let pres_props = PresProps::with_conformance(ConformanceClass::Transitional);
        let xml = pres_props.to_xml();
        let reparsed = PresProps::from_xml(&xml, ConformanceClass::Transitional)
            .expect("minimal transitional presentation properties must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
    }
}

#[cfg(test)]
mod comments_tests {
    use super::*;

    #[test]
    fn parse_minimal_comments_strict() {
        let xml = "<p:cmLst xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\"/>";
        let comments =
            Comments::from_xml(xml, ConformanceClass::Strict).expect("strict comments must parse");
        assert_eq!(comments.conformance(), ConformanceClass::Strict);
        assert!(comments.comments().is_empty());
    }

    #[test]
    fn parse_minimal_comments_transitional() {
        let xml =
            "<p:cmLst xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"/>";
        let comments = Comments::from_xml(xml, ConformanceClass::Transitional)
            .expect("transitional comments must parse");
        assert_eq!(comments.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn round_trip_minimal_comments() {
        let comments = Comments::with_conformance(ConformanceClass::Strict);
        let xml = comments.to_xml();
        let reparsed = Comments::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal comments must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
        assert!(reparsed.comments().is_empty());
    }

    #[test]
    fn round_trip_minimal_comments_transitional() {
        let comments = Comments::with_conformance(ConformanceClass::Transitional);
        let xml = comments.to_xml();
        let reparsed = Comments::from_xml(&xml, ConformanceClass::Transitional)
            .expect("minimal transitional comments must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
        assert!(reparsed.comments().is_empty());
    }
}

#[cfg(test)]
mod comment_authors_tests {
    use super::*;

    #[test]
    fn parse_minimal_comment_authors_strict() {
        let xml = "<p:cmAuthorLst xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\"/>";
        let authors = CommentAuthors::from_xml(xml, ConformanceClass::Strict)
            .expect("strict comment authors must parse");
        assert_eq!(authors.conformance(), ConformanceClass::Strict);
        assert!(authors.authors().is_empty());
    }

    #[test]
    fn parse_minimal_comment_authors_transitional() {
        let xml = "<p:cmAuthorLst xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"/>";
        let authors = CommentAuthors::from_xml(xml, ConformanceClass::Transitional)
            .expect("transitional comment authors must parse");
        assert_eq!(authors.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn round_trip_minimal_comment_authors() {
        let authors = CommentAuthors::with_conformance(ConformanceClass::Strict);
        let xml = authors.to_xml();
        let reparsed = CommentAuthors::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal comment authors must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
        assert!(reparsed.authors().is_empty());
    }

    #[test]
    fn round_trip_minimal_comment_authors_transitional() {
        let authors = CommentAuthors::with_conformance(ConformanceClass::Transitional);
        let xml = authors.to_xml();
        let reparsed = CommentAuthors::from_xml(&xml, ConformanceClass::Transitional)
            .expect("minimal transitional comment authors must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
        assert!(reparsed.authors().is_empty());
    }
}

#[cfg(test)]
mod user_defined_tags_tests {
    use super::*;

    #[test]
    fn parse_minimal_user_defined_tags_strict() {
        let xml = "<p:tagLst xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\"/>";
        let tags = UserDefinedTags::from_xml(xml, ConformanceClass::Strict)
            .expect("strict user-defined tags must parse");
        assert_eq!(tags.conformance(), ConformanceClass::Strict);
        assert!(tags.tags().is_empty());
    }

    #[test]
    fn parse_minimal_user_defined_tags_transitional() {
        let xml =
            "<p:tagLst xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"/>";
        let tags = UserDefinedTags::from_xml(xml, ConformanceClass::Transitional)
            .expect("transitional user-defined tags must parse");
        assert_eq!(tags.conformance(), ConformanceClass::Transitional);
    }

    #[test]
    fn round_trip_minimal_user_defined_tags() {
        let tags = UserDefinedTags::with_conformance(ConformanceClass::Strict);
        let xml = tags.to_xml();
        let reparsed = UserDefinedTags::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal user-defined tags must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
        assert!(reparsed.tags().is_empty());
    }

    #[test]
    fn round_trip_minimal_user_defined_tags_transitional() {
        let tags = UserDefinedTags::with_conformance(ConformanceClass::Transitional);
        let xml = tags.to_xml();
        let reparsed = UserDefinedTags::from_xml(&xml, ConformanceClass::Transitional)
            .expect("minimal transitional user-defined tags must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
        assert!(reparsed.tags().is_empty());
    }
}

#[cfg(test)]
mod slide_sync_data_tests {
    use super::*;

    #[test]
    fn parse_minimal_slide_sync_data_strict() {
        let xml = concat!(
            "<p:sldSyncPr xmlns:p=\"http://purl.oclc.org/ooxml/presentationml/main\" ",
            "serverSldId=\"slide1\" ",
            "serverSldModifiedTime=\"2024-01-01T00:00:00Z\" ",
            "clientInsertedTime=\"2024-01-01T00:00:00Z\"/>",
        );
        let sync_data = SlideSyncData::from_xml(xml, ConformanceClass::Strict)
            .expect("strict slide sync data must parse");
        assert_eq!(sync_data.conformance, ConformanceClass::Strict);
    }

    #[test]
    fn parse_minimal_slide_sync_data_transitional() {
        let xml = concat!(
            "<p:sldSyncPr xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" ",
            "serverSldId=\"slide1\" ",
            "serverSldModifiedTime=\"2024-01-01T00:00:00Z\" ",
            "clientInsertedTime=\"2024-01-01T00:00:00Z\"/>",
        );
        let sync_data = SlideSyncData::from_xml(xml, ConformanceClass::Transitional)
            .expect("transitional slide sync data must parse");
        assert_eq!(sync_data.conformance, ConformanceClass::Transitional);
    }

    #[test]
    fn round_trip_minimal_slide_sync_data() {
        let sync_data = SlideSyncData {
            conformance: ConformanceClass::Strict,
            server_sld_id: "slide1".to_string(),
            server_sld_modified_time: "2024-01-01T00:00:00Z".to_string(),
            client_inserted_time: "2024-01-01T00:00:00Z".to_string(),
            ext_lst: None,
        };
        let xml = sync_data.to_xml();
        let reparsed = SlideSyncData::from_xml(&xml, ConformanceClass::Strict)
            .expect("minimal slide sync data must validate and parse");
        assert_eq!(reparsed.conformance, ConformanceClass::Strict);
    }

    #[test]
    fn round_trip_minimal_slide_sync_data_transitional() {
        let sync_data = SlideSyncData {
            conformance: ConformanceClass::Transitional,
            server_sld_id: "slide1".to_string(),
            server_sld_modified_time: "2024-01-01T00:00:00Z".to_string(),
            client_inserted_time: "2024-01-01T00:00:00Z".to_string(),
            ext_lst: None,
        };
        let xml = sync_data.to_xml();
        let reparsed = SlideSyncData::from_xml(&xml, ConformanceClass::Transitional)
            .expect("minimal transitional slide sync data must validate and parse");
        assert_eq!(reparsed.conformance, ConformanceClass::Transitional);
    }
}
