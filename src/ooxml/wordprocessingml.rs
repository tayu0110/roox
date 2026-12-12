//! WordprocessingML main document part (ECMA-376 Part 1, Clause 22).
//!
//! A working model of a WordprocessingML `w:document` part:
//!
//! ```text
//! w:document            -> Document
//!   w:body              -> Body            (Vec<Block>, Option<SectionProperties>)
//!     w:p*              -> Block::Paragraph(Paragraph)
//!        w:pPr?         -> Option<ParagraphProperties>
//!                                (pStyle, keepNext, keepLines,
//!                                 pageBreakBefore, widowControl,
//!                                 suppressLineNumbers, bidi, wordWrap,
//!                                 w:spacing -> Spacing,
//!                                 w:ind     -> Indent,
//!                                 contextualSpacing, jc, outlineLvl)
//!        w:r*           -> Vec<Run>
//!           w:rPr?      -> Option<RunProperties>   (the complete
//!                                     w_EG_RPrBase: rStyle / bold / italic /
//!                                     caps / smallCaps / strike / dstrike /
//!                                     outline / shadow / emboss / imprint /
//!                                     noProof / snapToGrid / vanish / webHidden /
//!                                     color / u / highlight / sz / szCs /
//!                                     position / vertAlign / lang / rFonts /
//!                                     cs / em / kern / spacing / scale / w /
//!                                     fitText / bdr / shd / effect / rtl /
//!                                     eastAsianLayout / specVanish / oMath ...)
//!           w:t/cr/br/tab/... -> RunContent (the complete
//!                                     w_EG_RunInnerContent: Text, DelText,
//!                                     ContentPart, Cr, Br(LineBreak), Tab,
//!                                     NoBreakHyphen, SoftHyphen, PTab,
//!                                     Object(w:object), Ruby(w:ruby),
//!                                     InstrText, FldChar,
//!                                     FootnoteReference, EndnoteReference,
//!                                     CommentReference, Symbol, Drawing
//!                                     (w:drawing), pgNum, dates,
//!                                     separators, lastRenderedPageBreak)
//!     w:tbl*            -> Block::Table(Table)
//!        w:tblPr?      -> Option<TableProperties>
//!                                 (tblStyle, cnfStyle, tblW, jc, tblCellSpacing,
//!                                  tblInd, tblLayout, tblBorders, shd, tblCellMar)
//!        w:tblGrid?    -> TableGrid (Vec<TableGridColumn>)
//!        w:tr*          -> Vec<TableRow>
//!           w:trPr?      -> Option<TableRowProperties>
//!                                 (cnfStyle, divId, gridBefore, gridAfter,
//!                                  wBefore, wAfter, cantSplit, trHeight,
//!                                  tblHeader, tblCellSpacing, jc, hidden)
//!        w:tc*          -> Vec<TableCell>   (Vec<Block>, so tables nest)
//!           w:tcPr?      -> Option<TableCellProperties>
//!                                 (cnfStyle, tcW, gridSpan, vMerge, tcBorders,
//!                                  shd, noWrap, tcMar, textDirection,
//!                                  tcFitText, vAlign, hideMark, headers)
//!           w:p/w:tbl+   -> Vec<Block>
//!     w:sectPr?         -> Option<SectionProperties>   (footnotePr, endnotePr,
//!                                                       type, pgSz, pgMar, paperSrc,
//!                                                       pgBorders, lnNumType,
//!                                                       pgNumType, cols, formProt,
//!                                                       vAlign, noEndnote, titlePg,
//!                                                       docGrid)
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

// The simple types retain their specification names (ECMA-376 `ST_*`) rather
// than the conventional upper-camel-case Rust type names.
#![allow(non_camel_case_types)]

use anyxml::sax::XMLReader;
use anyxml::tree::{Element as XmlElement, TreeBuildHandler};

use crate::ooxml::error::OOXMLPartError;
use crate::ooxml::part_name::{ConformanceClass, PartName};
use crate::ooxml::shared_types::{
    ST_Border, ST_CaptionPos, ST_ChapterSep, ST_CharacterSpacing, ST_CombineBrackets,
    ST_DecimalNumber, ST_DocGrid, ST_DocProtect, ST_Em, ST_FrameLayout, ST_FrameScrollbar,
    ST_FtnEdn, ST_FontFamily, ST_Guid, ST_HdrFtr, ST_HeightRule, ST_HexColor, ST_Highlight,
    ST_Hint, ST_HpsMeasure, ST_Jc, ST_JcTable, ST_Lang, ST_LevelSuffix, ST_LineNumberRestart,
    ST_LineSpacingRule, ST_LongHexNumber, ST_MailMergeDataType, ST_MailMergeDest,
    ST_MailMergeDocType, ST_MailMergeOdsoFMDFieldType, ST_MailMergeSourceType,
    ST_MeasurementOrPercent, ST_Merge, ST_MultiLevelType, ST_NumberFormat, ST_OnOff,
    ST_PageBorderDisplay, ST_PageBorderOffset, ST_PageBorderZOrder, ST_PageOrientation,
    ST_Panose, ST_Pitch, ST_PixelsMeasure, ST_Proof, ST_RelationshipId, ST_SectionMark, ST_Shd,
    ST_ShortHexNumber, ST_SignedHpsMeasure, ST_SignedTwipsMeasure, ST_String, ST_StyleSort,
    ST_StyleType, ST_TargetScreenSz, ST_TblLayoutType, ST_TblStyleOverrideType, ST_TblWidthType,
    ST_TextDirection, ST_TextEffect, ST_TextScale, ST_Theme, ST_TwipsMeasure, ST_Underline,
    ST_UnsignedDecimalNumber, ST_VerticalAlignRun, ST_VerticalJc, ST_View, ST_WmlColorSchemeIndex,
    ST_Zoom,
};
use crate::ooxml::{R_NS, R_NS_TRANSITIONAL, W_NS, W_NS_TRANSITIONAL, drawingml, validate_xml};

const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

/// Derive the office-document relationship namespace from the WordprocessingML
/// namespace (they are in lockstep per conformance class).
fn r_ns_for(w_ns: &str) -> &'static str {
    if w_ns == W_NS {
        R_NS
    } else {
        R_NS_TRANSITIONAL
    }
}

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
    /// A deleted text item (`w:delText`), a tracked deletion of `w:t` content.
    DelText(Text),
    /// A deleted field instruction (`w:delInstrText`), a tracked deletion of
    /// `w:instrText` content.
    DelInstrText(Text),
    /// A reference to an embedded content part (`w:contentPart`); the value is
    /// the `r:id` of the relevant relationship in the document part.
    ContentPart(ST_RelationshipId),
    /// A positioning tab (`w:ptab`), a tab stop with alignment, relative
    /// position, and leader.
    PTab(PTab),
    /// An embedded object (`w:object`): a control, OLE object (embedded or
    /// linked), or a movie reference.
    Object(Object),
    /// A ruby annotation (`w:ruby`): ruby base, ruby text, and properties.
    RB(Ruby),
    /// A line break (`w:br`), with optional `w:type`/`w:clear`.
    Br(LineBreak),
    /// A tab (`w:tab`).
    Tab,
    /// A non-breaking hyphen (`w:noBreakHyphen`).
    NoBreakHyphen,
    /// A soft hyphen (`w:softHyphen`).
    SoftHyphen,
    /// The instruction text of a field (`w:instrText`).
    InstrText(Text),
    /// A field character marker: `begin`, `separate`, or `end` (`w:fldChar`).
    FldChar(FldChar),
    /// A footnote reference (`w:footnoteReference`).
    FootnoteReference(FootnoteEndnoteReference),
    /// An endnote reference (`w:endnoteReference`).
    EndnoteReference(FootnoteEndnoteReference),
    /// A comment reference; the `w:id` of the comment (`w:commentReference`).
    CommentReference(ST_DecimalNumber),
    /// A symbol character from a symbol font (`w:sym`).
    Symbol(Symbol),
    /// The page number within a field (`w:pgNum`).
    PgNum,
    /// Day (two-digit) part of a fielded date (`w:dayShort`).
    DayShort,
    /// Month (three-letter) part of a fielded date (`w:monthShort`).
    MonthShort,
    /// Year (two-digit) part of a fielded date (`w:yearShort`).
    YearShort,
    /// Day part of a fielded date (`w:dayLong`).
    DayLong,
    /// Month (month name) part of a fielded date (`w:monthLong`).
    MonthLong,
    /// Year part of a fielded date (`w:yearLong`).
    YearLong,
    /// An annotation (comment) reference (`w:annotationRef`).
    AnnotationRef,
    /// A drawing (DrawingML) shape or picture (`w:drawing`).
    ///
    /// Contains one or more inline or anchored DrawingML objects (an inline
    /// picture, shape, or graphic frame, or an anchored / floating version of
    /// them). See [`crate::ooxml::drawingml::Drawing`].
    Drawing(drawingml::Drawing),
    /// A footnote reference marker inside a footnote (`w:footnoteRef`).
    FootnoteRef,
    /// An endnote reference marker inside an endnote (`w:endnoteRef`).
    EndnoteRef,
    /// A footnote/endnote separator (`w:separator`).
    Separator,
    /// A footnote/endnote continuation separator (`w:continuationSeparator`).
    ContinuationSeparator,
    /// A last-rendered page break marker (`w:lastRenderedPageBreak`).
    LastRenderedPageBreak,
    /// A tracked insertion (`w:ins`): a run-level revision that marks the
    /// enclosed run content as inserted by the given author.
    Ins(TrackedChange),
    /// A tracked deletion (`w:del`): a run-level revision that marks the
    /// enclosed run content as deleted by the given author.
    Del(TrackedChange),
    /// A tracked move origin (`w:moveFrom`): a run-level revision that marks
    /// the enclosed run content as moved from another location.
    MoveFrom(TrackedChange),
    /// A tracked move destination (`w:moveTo`): a run-level revision that
    /// marks the enclosed run content as moved to this location.
    MoveTo(TrackedChange),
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

/// The type of a line break (`w_ST_BrType`): the kind of break a `w:br` makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineBreakType {
    /// `page` — break to a new page (the default).
    Page,
    /// `column` — break to a new column.
    Column,
    /// `textWrapping` — break the text flow around an object.
    TextWrapping,
}

impl LineBreakType {
    /// Parse a `w_ST_BrType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use LineBreakType::*;
        Ok(match s.trim() {
            "page" => Page,
            "column" => Column,
            "textWrapping" => TextWrapping,
            other => return Err(OOXMLPartError::SimpleType(other.to_string())),
        })
    }

    /// The canonical literal form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Column => "column",
            Self::TextWrapping => "textWrapping",
        }
    }
}

/// How a line break clears surrounding content (`w_ST_BrClear`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineBreakClear {
    /// `none` — no directional clearing.
    None,
    /// `left` — content clears to the left.
    Left,
    /// `right` — content clears to the right.
    Right,
    /// `all` — content clears on both sides.
    All,
}

impl LineBreakClear {
    /// Parse a `w_ST_BrClear` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use LineBreakClear::*;
        Ok(match s.trim() {
            "none" => None,
            "left" => Left,
            "right" => Right,
            "all" => All,
            other => return Err(OOXMLPartError::SimpleType(other.to_string())),
        })
    }

    /// The canonical literal form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Left => "left",
            Self::Right => "right",
            Self::All => "all",
        }
    }
}

/// A line break (`w:br` element, `w_CT_Br`).
///
/// Both attributes are optional; a bare `<w:br/>` is a plain line break.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineBreak {
    /// `w:type` — the kind of break.
    t_type: Option<LineBreakType>,
    /// `w:clear` — how surrounding content is cleared.
    clear: Option<LineBreakClear>,
}

impl LineBreak {
    /// Create an unadorned line break (no `w:type`, no `w:clear`).
    pub fn new() -> Self {
        Self::default()
    }

    /// A line break of a specific type.
    pub fn of_type(t_type: LineBreakType) -> Self {
        Self {
            t_type: Some(t_type),
            ..Self::default()
        }
    }

    /// A page break.
    pub fn page() -> Self {
        Self::of_type(LineBreakType::Page)
    }

    /// A column break.
    pub fn column() -> Self {
        Self::of_type(LineBreakType::Column)
    }

    /// The break type, if set.
    pub fn t_type(&self) -> Option<LineBreakType> {
        self.t_type
    }

    /// The clearing direction, if set.
    pub fn clear(&self) -> Option<LineBreakClear> {
        self.clear
    }

    /// Set the break type, or `None` to clear.
    pub fn set_t_type(&mut self, v: Option<LineBreakType>) {
        self.t_type = v;
    }

    /// Set the clearing direction, or `None` to clear.
    pub fn set_clear(&mut self, v: Option<LineBreakClear>) {
        self.clear = v;
    }
}

/// The horizontal alignment of a positioning tab (`w_ST_PTabAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PTabAlignment {
    /// `left` — aligned to the left.
    Left,
    /// `center` — aligned to the center.
    Center,
    /// `right` — aligned to the right.
    Right,
}

impl PTabAlignment {
    /// Parse a `w_ST_PTabAlignment` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use PTabAlignment::*;
        Ok(match s.trim() {
            "left" => Left,
            "center" => Center,
            "right" => Right,
            other => return Err(OOXMLPartError::SimpleType(other.to_string())),
        })
    }

    /// The canonical literal form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
        }
    }
}

/// The relative position of a positioning tab (`w_ST_PTabRelativeTo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PTabRelativeTo {
    /// `margin` — positioned relative to the page margin.
    Margin,
    /// `indent` — positioned relative to the paragraph indent.
    Indent,
}

impl PTabRelativeTo {
    /// Parse a `w_ST_PTabRelativeTo` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use PTabRelativeTo::*;
        Ok(match s.trim() {
            "margin" => Margin,
            "indent" => Indent,
            other => return Err(OOXMLPartError::SimpleType(other.to_string())),
        })
    }

    /// The canonical literal form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Margin => "margin",
            Self::Indent => "indent",
        }
    }
}

/// The leader used to fill the space before a positioning tab (`w_ST_PTabLeader`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PTabLeader {
    /// `none` — no leader.
    None,
    /// `dot` — dotted leader.
    Dot,
    /// `hyphen` — hyphen leader.
    Hyphen,
    /// `underscore` — underscore leader.
    Underscore,
    /// `middleDot` — middle-dot leader.
    MiddleDot,
}

impl PTabLeader {
    /// Parse a `w_ST_PTabLeader` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use PTabLeader::*;
        Ok(match s.trim() {
            "none" => None,
            "dot" => Dot,
            "hyphen" => Hyphen,
            "underscore" => Underscore,
            "middleDot" => MiddleDot,
            other => return Err(OOXMLPartError::SimpleType(other.to_string())),
        })
    }

    /// The canonical literal form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Dot => "dot",
            Self::Hyphen => "hyphen",
            Self::Underscore => "underscore",
            Self::MiddleDot => "middleDot",
        }
    }
}

/// A positioning tab (`w:ptab` element, `w_CT_PTab`).
///
/// All three attributes are required by `w_CT_PTab`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PTab {
    /// `w:alignment` — the horizontal alignment.
    alignment: PTabAlignment,
    /// `w:relativeTo` — the reference for the position.
    relative_to: PTabRelativeTo,
    /// `w:leader` — the leader filling the tabbed distance.
    leader: PTabLeader,
}

impl PTab {
    /// Create a positioning tab with the given attributes.
    pub fn new(alignment: PTabAlignment, relative_to: PTabRelativeTo, leader: PTabLeader) -> Self {
        Self {
            alignment,
            relative_to,
            leader,
        }
    }

    /// The horizontal alignment.
    pub fn alignment(&self) -> PTabAlignment {
        self.alignment
    }

    /// The reference the position is measured from.
    pub fn relative_to(&self) -> PTabRelativeTo {
        self.relative_to
    }

    /// The leader for the tabbed distance.
    pub fn leader(&self) -> PTabLeader {
        self.leader
    }

    /// Set the alignment.
    pub fn set_alignment(&mut self, v: PTabAlignment) {
        self.alignment = v;
    }

    /// Set the reference.
    pub fn set_relative_to(&mut self, v: PTabRelativeTo) {
        self.relative_to = v;
    }

    /// Set the leader.
    pub fn set_leader(&mut self, v: PTabLeader) {
        self.leader = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let alignment = optional_w_attr(el, expected_ns, "alignment")
            .ok_or_else(|| unsupported("w:ptab requires w:alignment"))?;
        let relative_to = optional_w_attr(el, expected_ns, "relativeTo")
            .ok_or_else(|| unsupported("w:ptab requires w:relativeTo"))?;
        let leader = optional_w_attr(el, expected_ns, "leader")
            .ok_or_else(|| unsupported("w:ptab requires w:leader"))?;
        Ok(Self {
            alignment: PTabAlignment::parse(&alignment)?,
            relative_to: PTabRelativeTo::parse(&relative_to)?,
            leader: PTabLeader::parse(&leader)?,
        })
    }
}

/// The rendered aspect of an embedded object (`w_ST_ObjectDrawAspect`):
/// `content` (the object's rendered content) or `icon` (its icon).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectDrawAspect {
    /// `content` — render the embedded object's content.
    Content,
    /// `icon` — render the embedded object's icon.
    Icon,
}

impl ObjectDrawAspect {
    /// Parse a `w_ST_ObjectDrawAspect` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ObjectDrawAspect::*;
        Ok(match s.trim() {
            "content" => Content,
            "icon" => Icon,
            other => return Err(OOXMLPartError::SimpleType(other.to_string())),
        })
    }

    /// The canonical literal form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Content => "content",
            Self::Icon => "icon",
        }
    }
}

/// The update mode of an OLE object link (`w_ST_ObjectUpdateMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectUpdateMode {
    /// `always` — update the link on every open.
    Always,
    /// `onCall` — update the link only when requested.
    OnCall,
}

impl ObjectUpdateMode {
    /// Parse a `w_ST_ObjectUpdateMode` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use ObjectUpdateMode::*;
        Ok(match s.trim() {
            "always" => Always,
            "onCall" => OnCall,
            other => return Err(OOXMLPartError::SimpleType(other.to_string())),
        })
    }

    /// The canonical literal form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::OnCall => "onCall",
        }
    }
}

/// An `w:objectEmbed` element (`w_CT_ObjectEmbed`).
///
/// `r:id` (the embedded object part's relationship id) is required; the other
/// attributes are optional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectEmbed {
    /// `w:drawAspect` — how to draw the embedded object.
    draw_aspect: Option<ObjectDrawAspect>,
    /// `r:id` — the embedded object's relationship id (required).
    rid: ST_RelationshipId,
    /// `w:progId` — the OLE program id.
    prog_id: Option<ST_String>,
    /// `w:shapeId` — the OLE shape id.
    shape_id: Option<ST_String>,
    /// `w:fieldCodes` — OLE field codes.
    field_codes: Option<ST_String>,
}

impl ObjectEmbed {
    /// Create an embedded-object descriptor with the given relationship id.
    pub fn new(rid: impl Into<ST_RelationshipId>) -> Self {
        Self {
            draw_aspect: None,
            rid: rid.into(),
            prog_id: None,
            shape_id: None,
            field_codes: None,
        }
    }

    /// The draw aspect, if set.
    pub fn draw_aspect(&self) -> Option<ObjectDrawAspect> {
        self.draw_aspect
    }

    /// The embedded object's relationship id.
    pub fn rid(&self) -> &ST_RelationshipId {
        &self.rid
    }

    /// The OLE program id, if set.
    pub fn prog_id(&self) -> Option<&ST_String> {
        self.prog_id.as_ref()
    }

    /// The OLE shape id, if set.
    pub fn shape_id(&self) -> Option<&ST_String> {
        self.shape_id.as_ref()
    }

    /// The OLE field codes, if set.
    pub fn field_codes(&self) -> Option<&ST_String> {
        self.field_codes.as_ref()
    }

    /// Set the draw aspect, or `None` to clear.
    pub fn set_draw_aspect(&mut self, v: Option<ObjectDrawAspect>) {
        self.draw_aspect = v;
    }

    /// Set the relationship id.
    pub fn set_rid(&mut self, v: impl Into<ST_RelationshipId>) {
        self.rid = v.into();
    }

    /// Set the OLE program id, or `None` to clear.
    pub fn set_prog_id(&mut self, v: Option<impl Into<ST_String>>) {
        self.prog_id = v.map(Into::into);
    }

    /// Set the OLE shape id, or `None` to clear.
    pub fn set_shape_id(&mut self, v: Option<impl Into<ST_String>>) {
        self.shape_id = v.map(Into::into);
    }

    /// Set the OLE field codes, or `None` to clear.
    pub fn set_field_codes(&mut self, v: Option<impl Into<ST_String>>) {
        self.field_codes = v.map(Into::into);
    }
}

impl ObjectEmbed {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let draw_aspect = optional_w_attr(el, expected_ns, "drawAspect")
            .map(|v| ObjectDrawAspect::parse(&v))
            .transpose()?;
        let rid =
            relationship_attr(el).ok_or_else(|| unsupported("w:objectEmbed requires r:id"))?;
        let proj = optional_w_attr(el, expected_ns, "progId").map(ST_String::new);
        let shape = optional_w_attr(el, expected_ns, "shapeId").map(ST_String::new);
        let codes = optional_w_attr(el, expected_ns, "fieldCodes").map(ST_String::new);
        Ok(Self {
            draw_aspect,
            rid: ST_RelationshipId::parse(&rid)?,
            prog_id: proj,
            shape_id: shape,
            field_codes: codes,
        })
    }
}

/// An `w:objectLink` element (`w_CT_ObjectLink`).
///
/// `w:objectLink` composes `w_CT_ObjectEmbed` (all its attributes, including
/// the required `r:id`) with `w:updateMode` (required) and `w:lockedField`
/// (optional).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectLink {
    embed: ObjectEmbed,
    /// `w:updateMode` — when to update the linked object (required).
    update_mode: ObjectUpdateMode,
    /// `w:lockedField` — whether the field is locked.
    locked_field: Option<ST_OnOff>,
}

impl ObjectLink {
    /// Create a link with the given embed and update mode.
    pub fn new(embed: ObjectEmbed, update_mode: ObjectUpdateMode) -> Self {
        Self {
            embed,
            update_mode,
            locked_field: None,
        }
    }

    /// The embedded-object portion.
    pub fn embed(&self) -> &ObjectEmbed {
        &self.embed
    }

    /// The embedded-object portion (mutable).
    pub fn embed_mut(&mut self) -> &mut ObjectEmbed {
        &mut self.embed
    }

    /// The update mode.
    pub fn update_mode(&self) -> ObjectUpdateMode {
        self.update_mode
    }

    /// Whether the field is locked, if set.
    pub fn locked_field(&self) -> Option<ST_OnOff> {
        self.locked_field
    }

    /// Set the update mode.
    pub fn set_update_mode(&mut self, v: ObjectUpdateMode) {
        self.update_mode = v;
    }

    /// Set the locked-field flag, or `None` to clear.
    pub fn set_locked_field(&mut self, v: Option<ST_OnOff>) {
        self.locked_field = v;
    }
}

impl ObjectLink {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let embed = ObjectEmbed::build(el, expected_ns)?;
        let update_mode = optional_w_attr(el, expected_ns, "updateMode")
            .ok_or_else(|| unsupported("w:objectLink requires w:updateMode"))?;
        let locked_field = optional_w_attr(el, expected_ns, "lockedField")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        Ok(Self {
            embed,
            update_mode: ObjectUpdateMode::parse(&update_mode)?,
            locked_field,
        })
    }
}

/// An `w:control` element (`w_CT_Control`).
///
/// All attributes are optional: `w:name`, `w:shapeid`, and `r:id`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Control {
    /// `w:name` — the control's name.
    name: Option<ST_String>,
    /// `w:shapeid` — the OLE shape id.
    shape_id: Option<ST_String>,
    /// `r:id` — the control's relationship id.
    rid: Option<ST_RelationshipId>,
}

impl Control {
    /// Create an empty control (no name, no shape id, no relationship id).
    pub fn new() -> Self {
        Self::default()
    }

    /// The control's name, if set.
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// The OLE shape id, if set.
    pub fn shape_id(&self) -> Option<&ST_String> {
        self.shape_id.as_ref()
    }

    /// The control's relationship id, if set.
    pub fn rid(&self) -> Option<&ST_RelationshipId> {
        self.rid.as_ref()
    }

    /// Set the name, or `None` to clear.
    pub fn set_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.name = v.map(Into::into);
    }

    /// Set the OLE shape id, or `None` to clear.
    pub fn set_shape_id(&mut self, v: Option<impl Into<ST_String>>) {
        self.shape_id = v.map(Into::into);
    }

    /// Set the relationship id, or `None` to clear.
    pub fn set_rid(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.rid = v.map(Into::into);
    }
}

impl Control {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let name = optional_w_attr(el, expected_ns, "name").map(ST_String::new);
        let shape_id = optional_w_attr(el, expected_ns, "shapeid").map(ST_String::new);
        let rid = relationship_attr(el)
            .map(|v| ST_RelationshipId::parse(&v))
            .transpose()?;
        Ok(Self {
            name,
            shape_id,
            rid,
        })
    }
}

impl Control {
    fn append(&self, e: &mut XmlElement, ns: &str) {
        if let Some(n) = self.name.as_ref() {
            e.set_attribute("w:name", Some(ns), Some(n.format()))
                .expect("w:name");
        }
        if let Some(sid) = self.shape_id.as_ref() {
            e.set_attribute("w:shapeid", Some(ns), Some(sid.format()))
                .expect("w:shapeid");
        }
        if let Some(rid) = self.rid.as_ref() {
            e.set_attribute("r:id", Some(r_ns_for(ns)), Some(rid.format()))
                .expect("r:id");
        }
    }
}

impl ObjectEmbed {
    fn append(&self, e: &mut XmlElement, ns: &str) {
        if let Some(d) = self.draw_aspect {
            e.set_attribute("w:drawAspect", Some(ns), Some(d.as_str()))
                .expect("w:drawAspect");
        }
        e.set_attribute("r:id", Some(r_ns_for(ns)), Some(self.rid.format()))
            .expect("r:id");
        if let Some(p) = self.prog_id.as_ref() {
            e.set_attribute("w:progId", Some(ns), Some(p.format()))
                .expect("w:progId");
        }
        if let Some(s) = self.shape_id.as_ref() {
            e.set_attribute("w:shapeId", Some(ns), Some(s.format()))
                .expect("w:shapeId");
        }
        if let Some(c) = self.field_codes.as_ref() {
            e.set_attribute("w:fieldCodes", Some(ns), Some(c.format()))
                .expect("w:fieldCodes");
        }
    }
}

/// The mutually-exclusive child element of an `w:object` (`w_CT_Object`).
///
/// The schema allows at most one of these: `w:control`, `w:objectLink`,
/// `w:objectEmbed`, or `w:movie`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectChild {
    /// A control (`w:control`).
    Control(Control),
    /// An OLE object link (`w:objectLink`).
    ObjectLink(ObjectLink),
    /// An embedded OLE object (`w:objectEmbed`).
    ObjectEmbed(ObjectEmbed),
    /// A movie reference (`w:movie`), an `r:id` to a media part.
    Movie(ST_RelationshipId),
}

/// An `w:object` element (`w_CT_Object`).
///
/// `w:dxaOrig` and `w:dyaOrig` are optional original dimensions; an optional
/// `w:drawing` child (DrawingML) provides the visual representation of the
/// object (e.g. an inline picture or shape); and the object child is optional
/// (at most one of control / objectLink / objectEmbed / movie).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Object {
    /// `w:dxaOrig` — the original width in twips.
    dxa_orig: Option<ST_TwipsMeasure>,
    /// `w:dyaOrig` — the original height in twips.
    dya_orig: Option<ST_TwipsMeasure>,
    /// The optional DrawingML representation (`w:drawing`).
    drawing: Option<drawingml::Drawing>,
    /// The object child (one of control / objectLink / objectEmbed / movie).
    child: Option<ObjectChild>,
}

impl Object {
    /// Create an empty object (no dimensions, no child).
    pub fn new() -> Self {
        Self::default()
    }

    /// An object wrapping the given child.
    pub fn with_child(child: ObjectChild) -> Self {
        Self {
            child: Some(child),
            ..Self::default()
        }
    }

    /// The original width, if set.
    pub fn dxa_orig(&self) -> Option<&ST_TwipsMeasure> {
        self.dxa_orig.as_ref()
    }

    /// The original height, if set.
    pub fn dya_orig(&self) -> Option<&ST_TwipsMeasure> {
        self.dya_orig.as_ref()
    }

    /// The DrawingML representation, if present.
    pub fn drawing(&self) -> Option<&drawingml::Drawing> {
        self.drawing.as_ref()
    }

    /// Set the DrawingML representation, or `None` to clear.
    pub fn set_drawing(&mut self, v: Option<drawingml::Drawing>) {
        self.drawing = v;
    }

    /// The object child, if present.
    pub fn child(&self) -> Option<&ObjectChild> {
        self.child.as_ref()
    }

    /// Set the original width, or `None` to clear.
    pub fn set_dxa_orig(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.dxa_orig = v.map(Into::into);
    }

    /// Set the original height, or `None` to clear.
    pub fn set_dya_orig(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.dya_orig = v.map(Into::into);
    }

    /// Set the object child, or `None` to clear.
    pub fn set_child(&mut self, v: Option<ObjectChild>) {
        self.child = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let dxa_orig = optional_w_attr(el, expected_ns, "dxaOrig")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let dya_orig = optional_w_attr(el, expected_ns, "dyaOrig")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;

        let mut child = None;
        let mut drawing = None;
        let mut cursor = el.first_element_child();
        while let Some(c) = cursor {
            if c.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:object>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    c.local_name(),
                    c.namespace_name().as_deref()
                )));
            }
            match c.local_name().as_ref() {
                "control" => {
                    child = Some(ObjectChild::Control(Control::build(&c, expected_ns)?));
                }
                "objectLink" => {
                    child = Some(ObjectChild::ObjectLink(ObjectLink::build(&c, expected_ns)?));
                }
                "objectEmbed" => {
                    child = Some(ObjectChild::ObjectEmbed(ObjectEmbed::build(
                        &c,
                        expected_ns,
                    )?));
                }
                "movie" => {
                    let rid = relationship_attr(&c)
                        .ok_or_else(|| unsupported("w:movie requires r:id"))?;
                    child = Some(ObjectChild::Movie(ST_RelationshipId::parse(&rid)?));
                }
                "drawing" => {
                    drawing = Some(drawingml::Drawing::build(&c, expected_ns)?);
                }
                other => {
                    return Err(unsupported(format!(
                        "object child <{other}> is not supported (yet)"
                    )));
                }
            }
            cursor = c.next_element_sibling();
        }
        Ok(Self {
            dxa_orig,
            dya_orig,
            drawing,
            child,
        })
    }

    fn append(&self, e: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = self.dxa_orig.as_ref() {
            e.set_attribute("w:dxaOrig", Some(ns), Some(v.format()))
                .expect("w:dxaOrig");
        }
        if let Some(v) = self.dya_orig.as_ref() {
            e.set_attribute("w:dyaOrig", Some(ns), Some(v.format()))
                .expect("w:dyaOrig");
        }
        if let Some(d) = self.drawing.as_ref() {
            let mut de = doc
                .create_element("w:drawing", Some(ns.into()))
                .expect("w:drawing");
            d.append(&mut de, doc, ns);
            e.append_child(de).expect("append w:drawing");
        }
        if let Some(child) = self.child.as_ref() {
            match child {
                ObjectChild::Control(c) => {
                    let mut ce = doc
                        .create_element("w:control", Some(ns.into()))
                        .expect("w:control");
                    c.append(&mut ce, ns);
                    e.append_child(ce).expect("append w:control");
                }
                ObjectChild::ObjectLink(l) => {
                    let mut le = doc
                        .create_element("w:objectLink", Some(ns.into()))
                        .expect("w:objectLink");
                    l.embed().append(&mut le, ns);
                    le.set_attribute("w:updateMode", Some(ns), Some(l.update_mode().as_str()))
                        .expect("w:updateMode");
                    if let Some(lf) = l.locked_field() {
                        le.set_attribute("w:lockedField", Some(ns), Some(lf.format()))
                            .expect("w:lockedField");
                    }
                    e.append_child(le).expect("append w:objectLink");
                }
                ObjectChild::ObjectEmbed(em) => {
                    let mut ee = doc
                        .create_element("w:objectEmbed", Some(ns.into()))
                        .expect("w:objectEmbed");
                    em.append(&mut ee, ns);
                    e.append_child(ee).expect("append w:objectEmbed");
                }
                ObjectChild::Movie(rid) => {
                    let mut me = doc
                        .create_element("w:movie", Some(ns.into()))
                        .expect("w:movie");
                    me.set_attribute("r:id", Some(r_ns_for(ns)), Some(rid.format()))
                        .expect("r:id");
                    e.append_child(me).expect("append w:movie");
                }
            }
        }
    }
}

impl From<ObjectChild> for Object {
    fn from(child: ObjectChild) -> Self {
        Object::with_child(child)
    }
}

/// The alignment of ruby text (`w_ST_RubyAlign`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RubyAlign {
    /// `center` — vertically center the ruby text in the ruby gutter.
    Center,
    /// `distributeLetter` — distribute the ruby text across the ruby base, aligning by letter.
    DistributeLetter,
    /// `distributeSpace` — distribute the ruby text across the ruby base, aligning by space.
    DistributeSpace,
    /// `left` — left-align the ruby text in the ruby gutter.
    Left,
    /// `right` — right-align the ruby text in the ruby gutter.
    Right,
    /// `rightVertical` — right-align, with the ruby text oriented for vertical text flow.
    RightVertical,
}

impl RubyAlign {
    /// Parse a `w_ST_RubyAlign` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use RubyAlign::*;
        Ok(match s.trim() {
            "center" => Center,
            "distributeLetter" => DistributeLetter,
            "distributeSpace" => DistributeSpace,
            "left" => Left,
            "right" => Right,
            "rightVertical" => RightVertical,
            other => return Err(OOXMLPartError::SimpleType(other.to_string())),
        })
    }

    /// The canonical literal form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::DistributeLetter => "distributeLetter",
            Self::DistributeSpace => "distributeSpace",
            Self::Left => "left",
            Self::Right => "right",
            Self::RightVertical => "rightVertical",
        }
    }
}

/// `w:rubyPr` (`w_CT_RubyPr`) — ruby properties.
///
/// All of `rubyAlign`, `hps`, `hpsRaise`, `hpsBaseText`, and `lid` are
/// required; `dirty` is optional. Each of the required children is
/// `w:CT_RubyAlign` / `w_CT_HpsMeasure` / `w_CT_Lang`, i.e. an element with
/// a single `w:val` attribute (e.g. `<w:rubyAlign w:val="center"/>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RubyPr {
    /// `w:rubyAlign` (required).
    ruby_align: RubyAlign,
    /// `w:hps` (required) — the ruby text height.
    hps: ST_HpsMeasure,
    /// `w:hpsRaise` (required) — the ruby vertical raise.
    hps_raise: ST_HpsMeasure,
    /// `w:hpsBaseText` (required) — the ruby-base text height.
    hps_base_text: ST_HpsMeasure,
    /// `w:lid` (required) — the language of the ruby text.
    lid: ST_Lang,
    /// `w:dirty` (optional).
    dirty: Option<ST_OnOff>,
}

impl RubyPr {
    /// Create ruby properties with the required fields and no `dirty`.
    pub fn new(
        ruby_align: RubyAlign,
        hps: impl Into<ST_HpsMeasure>,
        hps_raise: impl Into<ST_HpsMeasure>,
        hps_base_text: impl Into<ST_HpsMeasure>,
        lid: impl Into<ST_Lang>,
    ) -> Self {
        Self {
            ruby_align,
            hps: hps.into(),
            hps_raise: hps_raise.into(),
            hps_base_text: hps_base_text.into(),
            lid: lid.into(),
            dirty: None,
        }
    }

    /// The ruby alignment.
    pub fn ruby_align(&self) -> RubyAlign {
        self.ruby_align
    }

    /// The ruby text height.
    pub fn hps(&self) -> &ST_HpsMeasure {
        &self.hps
    }

    /// The ruby vertical raise.
    pub fn hps_raise(&self) -> &ST_HpsMeasure {
        &self.hps_raise
    }

    /// The ruby-base text height.
    pub fn hps_base_text(&self) -> &ST_HpsMeasure {
        &self.hps_base_text
    }

    /// The language of the ruby text.
    pub fn lid(&self) -> &ST_Lang {
        &self.lid
    }

    /// The `dirty` flag, if set.
    pub fn dirty(&self) -> Option<ST_OnOff> {
        self.dirty
    }

    /// Set the ruby alignment.
    pub fn set_ruby_align(&mut self, v: RubyAlign) {
        self.ruby_align = v;
    }

    /// Set the ruby text height.
    pub fn set_hps(&mut self, v: impl Into<ST_HpsMeasure>) {
        self.hps = v.into();
    }

    /// Set the ruby vertical raise.
    pub fn set_hps_raise(&mut self, v: impl Into<ST_HpsMeasure>) {
        self.hps_raise = v.into();
    }

    /// Set the ruby-base text height.
    pub fn set_hps_base_text(&mut self, v: impl Into<ST_HpsMeasure>) {
        self.hps_base_text = v.into();
    }

    /// Set the language.
    pub fn set_lid(&mut self, v: impl Into<ST_Lang>) {
        self.lid = v.into();
    }

    /// Set the `dirty` flag, or `None` to clear.
    pub fn set_dirty(&mut self, v: Option<ST_OnOff>) {
        self.dirty = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut ruby_align = None;
        let mut hps = None;
        let mut hps_raise = None;
        let mut hps_base_text = None;
        let mut lid = None;
        let mut dirty = None;
        let mut cursor = el.first_element_child();
        while let Some(c) = cursor {
            if c.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:rubyPr>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    c.local_name(),
                    c.namespace_name().as_deref()
                )));
            }
            let val_attr = optional_w_attr(&c, expected_ns, "val").ok_or_else(|| {
                unsupported(format!(
                    "w:rubyPr child <{}> requires w:val on the child element",
                    c.local_name()
                ))
            })?;
            match c.local_name().as_ref() {
                "rubyAlign" => ruby_align = Some(RubyAlign::parse(&val_attr)?),
                "hps" => hps = Some(ST_HpsMeasure::parse(&val_attr)?),
                "hpsRaise" => hps_raise = Some(ST_HpsMeasure::parse(&val_attr)?),
                "hpsBaseText" => hps_base_text = Some(ST_HpsMeasure::parse(&val_attr)?),
                "lid" => lid = Some(ST_Lang::parse(&val_attr)?),
                "dirty" => dirty = Some(ST_OnOff::parse(&val_attr)?),
                other => {
                    return Err(unsupported(format!(
                        "w:rubyPr child <{other}> is not supported (yet)"
                    )));
                }
            }
            cursor = c.next_element_sibling();
        }
        Ok(Self {
            ruby_align: ruby_align.ok_or_else(|| unsupported("w:rubyPr requires w:rubyAlign"))?,
            hps: hps.ok_or_else(|| unsupported("w:rubyPr requires w:hps"))?,
            hps_raise: hps_raise.ok_or_else(|| unsupported("w:rubyPr requires w:hpsRaise"))?,
            hps_base_text: hps_base_text
                .ok_or_else(|| unsupported("w:rubyPr requires w:hpsBaseText"))?,
            lid: lid.ok_or_else(|| unsupported("w:rubyPr requires w:lid"))?,
            dirty,
        })
    }

    fn append_to(&self, e: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        let mut el = doc
            .create_element("w:rubyPr", Some(ns.into()))
            .expect("w:rubyPr");
        let mut child = |qname: &str, value: &str| {
            let mut c = doc
                .create_element(qname, Some(ns.into()))
                .expect("rubyPr child");
            c.set_attribute("w:val", Some(ns), Some(value))
                .expect("w:val on rubyPr child");
            el.append_child(c).expect("append rubyPr child");
        };
        child("w:rubyAlign", self.ruby_align.as_str());
        child("w:hps", self.hps.format());
        child("w:hpsRaise", self.hps_raise.format());
        child("w:hpsBaseText", self.hps_base_text.format());
        child("w:lid", self.lid.format());
        if let Some(d) = self.dirty {
            child("w:dirty", d.format());
        }
        e.append_child(el).expect("append w:rubyPr");
    }
}

/// `w:ruby` (`w_CT_Ruby`) — a ruby annotation: a ruby base (`w:rubyBase`)
/// and the ruby text (`w:rt`), plus ruby properties (`w:rubyPr`).
///
/// All three children are required. Both `w:rt` and `w:rubyBase` are
/// `w_CT_RubyContent` = a (possibly zero) sequence of `w:r` runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ruby {
    /// `w:rubyPr` (required).
    pr: RubyPr,
    /// `w:rt` (required) — the ruby-text runs.
    ruby_text: Vec<Run>,
    /// `w:rubyBase` (required) — the ruby-base runs.
    ruby_base: Vec<Run>,
}

impl Ruby {
    /// Create a ruby annotation with the given properties and runs.
    pub fn new(pr: RubyPr, ruby_text: Vec<Run>, ruby_base: Vec<Run>) -> Self {
        Self {
            pr,
            ruby_text,
            ruby_base,
        }
    }

    /// The ruby properties.
    pub fn properties(&self) -> &RubyPr {
        &self.pr
    }

    /// The ruby properties (mutable).
    pub fn properties_mut(&mut self) -> &mut RubyPr {
        &mut self.pr
    }

    /// The ruby-text (reading) runs.
    pub fn ruby_text(&self) -> &[Run] {
        &self.ruby_text
    }

    /// The ruby-text runs, mutable.
    pub fn ruby_text_mut(&mut self) -> &mut Vec<Run> {
        &mut self.ruby_text
    }

    /// Append a run to the ruby text, in order.
    pub fn push_ruby_text(&mut self, r: Run) {
        self.ruby_text.push(r);
    }

    /// The ruby-base (annotated) runs.
    pub fn ruby_base(&self) -> &[Run] {
        &self.ruby_base
    }

    /// The ruby-base runs, mutable.
    pub fn ruby_base_mut(&mut self) -> &mut Vec<Run> {
        &mut self.ruby_base
    }

    /// Append a run to the ruby base, in order.
    pub fn push_ruby_base(&mut self, r: Run) {
        self.ruby_base.push(r);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut pr = None;
        let mut ruby_text: Vec<Run> = Vec::new();
        let mut ruby_base: Vec<Run> = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(c) = cursor {
            if c.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:ruby>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    c.local_name(),
                    c.namespace_name().as_deref()
                )));
            }
            match c.local_name().as_ref() {
                "rubyPr" => {
                    if pr.is_some() {
                        return Err(unsupported("w:ruby must have exactly one w:rubyPr"));
                    }
                    pr = Some(RubyPr::build(&c, expected_ns)?);
                }
                "rt" => {
                    ruby_text.extend(parse_ruby_content(&c, expected_ns)?);
                }
                "rubyBase" => {
                    ruby_base.extend(parse_ruby_content(&c, expected_ns)?);
                }
                other => {
                    return Err(unsupported(format!(
                        "w:ruby child <{other}> is not supported (yet)"
                    )));
                }
            }
            cursor = c.next_element_sibling();
        }
        Ok(Self {
            pr: pr.ok_or_else(|| unsupported("w:ruby requires w:rubyPr"))?,
            ruby_text,
            ruby_base,
        })
    }

    fn append(&self, e: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        self.pr.append_to(e, doc, ns);

        let mut rt_el = doc.create_element("w:rt", Some(ns.into())).expect("w:rt");
        for r in &self.ruby_text {
            let mut r_el = doc.create_element("w:r", Some(ns.into())).expect("w:r");
            Run::append(r, &mut r_el, doc, ns);
            rt_el.append_child(r_el).expect("append w:r to w:rt");
        }
        e.append_child(rt_el).expect("append w:rt");

        let mut base_el = doc
            .create_element("w:rubyBase", Some(ns.into()))
            .expect("w:rubyBase");
        for r in &self.ruby_base {
            let mut r_el = doc.create_element("w:r", Some(ns.into())).expect("w:r");
            Run::append(r, &mut r_el, doc, ns);
            base_el
                .append_child(r_el)
                .expect("append w:r to w:rubyBase");
        }
        e.append_child(base_el).expect("append w:rubyBase");
    }
}

/// Parse the children of `w:rt` or `w:rubyBase` (`w_CT_RubyContent`) into
/// `w:r` runs. Other `w_EG_RunLevelElts` items are not yet modelled and will
/// return an unsupported error.
fn parse_ruby_content(el: &XmlElement, expected_ns: &str) -> Result<Vec<Run>, OOXMLPartError> {
    let mut out = Vec::new();
    let mut cursor = el.first_element_child();
    while let Some(c) = cursor {
        if c.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "within <w:rt>/<w:rubyBase>: <{}> is in {:?} but the document namespace is {expected_ns}",
                c.local_name(),
                c.namespace_name().as_deref()
            )));
        }
        match c.local_name().as_ref() {
            "r" => out.push(Run::build(&c, expected_ns)?),
            other => {
                return Err(unsupported(format!(
                    "w:rt/w:rubyBase child <{other}> is not supported (yet)"
                )));
            }
        }
        cursor = c.next_element_sibling();
    }
    Ok(out)
}

/// The role of a field character (`w_ST_FldCharType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FldCharType {
    /// `begin` — the start of a field.
    Begin,
    /// `separate` — the boundary between the field instruction and its result.
    Separate,
    /// `end` — the end of a field.
    End,
}

impl FldCharType {
    /// Parse a `w_ST_FldCharType` value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use FldCharType::*;
        Ok(match s.trim() {
            "begin" => Begin,
            "separate" => Separate,
            "end" => End,
            other => return Err(OOXMLPartError::SimpleType(other.to_string())),
        })
    }

    /// The canonical literal form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Begin => "begin",
            Self::Separate => "separate",
            Self::End => "end",
        }
    }
}

/// A field character marker (`w:fldChar` element, `w_CT_FldChar`).
///
/// `w:fldCharType` is required; `w:fldLock` (lock the field) and `w:dirty`
/// (the result is stale and must be recomputed) are optional on/off flags.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FldChar {
    /// `w:fldCharType` — `begin`, `separate`, or `end`.
    t_type: Option<FldCharType>,
    /// `w:fldLock` — lock the field against recalculation.
    fld_lock: Option<ST_OnOff>,
    /// `w:dirty` — the cached result is stale.
    dirty: Option<ST_OnOff>,
}

impl FldChar {
    /// Create an empty field character (no `w:fldCharType`); not valid alone.
    pub fn new() -> Self {
        Self::default()
    }

    /// A field character of the given type.
    pub fn of_type(t_type: FldCharType) -> Self {
        Self {
            t_type: Some(t_type),
            ..Self::default()
        }
    }

    /// A field `begin` marker.
    pub fn begin() -> Self {
        Self::of_type(FldCharType::Begin)
    }

    /// A field `separate` marker.
    pub fn separate() -> Self {
        Self::of_type(FldCharType::Separate)
    }

    /// A field `end` marker.
    pub fn end() -> Self {
        Self::of_type(FldCharType::End)
    }

    /// The role, if set.
    pub fn t_type(&self) -> Option<FldCharType> {
        self.t_type
    }

    /// Whether the field is locked, if set.
    pub fn fld_lock(&self) -> Option<ST_OnOff> {
        self.fld_lock
    }

    /// Whether the result is stale, if set.
    pub fn dirty(&self) -> Option<ST_OnOff> {
        self.dirty
    }

    /// Set the role, or `None` to clear.
    pub fn set_t_type(&mut self, v: Option<FldCharType>) {
        self.t_type = v;
    }

    /// Set the lock flag, or `None` to clear.
    pub fn set_fld_lock(&mut self, v: Option<ST_OnOff>) {
        self.fld_lock = v;
    }

    /// Set the dirty flag, or `None` to clear.
    pub fn set_dirty(&mut self, v: Option<ST_OnOff>) {
        self.dirty = v;
    }
}

/// A footnote or endnote reference (`w_CT_FtnEdnRef`).
///
/// Used by both `w:footnoteReference` and `w:endnoteReference`; the element
/// name in the surrounding run distinguishes the two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FootnoteEndnoteReference {
    /// `w:id` — the identifier of the referenced footnote/endnote (required).
    t_id: ST_DecimalNumber,
    /// `w:customMarkFollows` — the note has a custom marking that follows.
    custom_mark_follows: Option<ST_OnOff>,
}

impl FootnoteEndnoteReference {
    /// Create a reference to the footnote/endnote with the given id.
    pub fn new(t_id: impl Into<ST_DecimalNumber>) -> Self {
        Self {
            t_id: t_id.into(),
            custom_mark_follows: None,
        }
    }

    /// The referenced footnote/endnote id.
    pub fn t_id(&self) -> ST_DecimalNumber {
        self.t_id
    }

    /// Whether a custom marking follows, if set.
    pub fn custom_mark_follows(&self) -> Option<ST_OnOff> {
        self.custom_mark_follows
    }

    /// Set the id.
    pub fn set_t_id(&mut self, v: impl Into<ST_DecimalNumber>) {
        self.t_id = v.into();
    }

    /// Set the custom-marking flag, or `None` to clear.
    pub fn set_custom_mark_follows(&mut self, v: Option<ST_OnOff>) {
        self.custom_mark_follows = v;
    }
}

/// A symbol glyph from a symbol font (`w:sym` element, `w_CT_Sym`).
///
/// Both attributes are optional. `w:char` names the character in the symbol
/// font by its hexadecimal code point (two bytes, i.e. four hex digits per the
/// schema); `w:font` names that font.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Symbol {
    /// `w:char` — the character code in the symbol font.
    t_char: Option<ST_ShortHexNumber>,
    /// `w:font` — the name of the symbol font.
    t_font: Option<ST_String>,
}

impl Symbol {
    /// Create an empty symbol (neither `w:char` nor `w:font`); typically one
    /// attribute is set.
    pub fn new() -> Self {
        Self::default()
    }

    /// A symbol character of the given code point in the given font.
    pub fn of(char_code: u16, t_font: impl Into<ST_String>) -> Self {
        Self {
            t_char: Some(ST_ShortHexNumber::from_code(char_code)),
            t_font: Some(t_font.into()),
        }
    }

    /// The character code, if set.
    pub fn t_char(&self) -> Option<&ST_ShortHexNumber> {
        self.t_char.as_ref()
    }

    /// The symbol font name, if set.
    pub fn t_font(&self) -> Option<&ST_String> {
        self.t_font.as_ref()
    }

    /// Set the character code, or `None` to clear.
    pub fn set_t_char(&mut self, v: Option<impl Into<ST_ShortHexNumber>>) {
        self.t_char = v.map(Into::into);
    }

    /// Set the font name, or `None` to clear.
    pub fn set_t_font(&mut self, v: Option<impl Into<ST_String>>) {
        self.t_font = v.map(Into::into);
    }
}

/// A run's font specification (`w:rFonts` element, `w_CT_Fonts`).
///
/// Every attribute is optional (`w_CT_Fonts` carries only `?` attributes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fonts {
    /// `w:hint` — the font-selection hint (`default` or `eastAsia`).
    hint: Option<ST_Hint>,
    /// `w:ascii` — the font used for ASCII characters.
    ascii: Option<ST_String>,
    /// `w:hAnsi` — the font used for high-ANSI characters.
    h_ansi: Option<ST_String>,
    /// `w:eastAsia` — the font used for East-Asian characters.
    east_asia: Option<ST_String>,
    /// `w:cs` — the font used for complex-script characters.
    cs: Option<ST_String>,
    /// `w:asciiTheme` — a theme font for ASCII characters.
    ascii_theme: Option<ST_Theme>,
    /// `w:hAnsiTheme` — a theme font for high-ANSI characters.
    h_ansi_theme: Option<ST_Theme>,
    /// `w:eastAsiaTheme` — a theme font for East-Asian characters.
    east_asia_theme: Option<ST_Theme>,
    /// `w:cstheme` — a theme font for complex-script characters.
    cs_theme: Option<ST_Theme>,
}

impl Fonts {
    /// Create an empty font specification.
    pub fn new() -> Self {
        Self::default()
    }

    /// The font-selection hint, if set.
    pub fn hint(&self) -> Option<&ST_Hint> {
        self.hint.as_ref()
    }

    /// The ascii font name, if set.
    pub fn ascii(&self) -> Option<&ST_String> {
        self.ascii.as_ref()
    }

    /// The high-ansi font name, if set.
    pub fn h_ansi(&self) -> Option<&ST_String> {
        self.h_ansi.as_ref()
    }

    /// The East-Asian font name, if set.
    pub fn east_asia(&self) -> Option<&ST_String> {
        self.east_asia.as_ref()
    }

    /// The complex-script font name, if set.
    pub fn cs(&self) -> Option<&ST_String> {
        self.cs.as_ref()
    }

    /// The ascii theme font, if set.
    pub fn ascii_theme(&self) -> Option<&ST_Theme> {
        self.ascii_theme.as_ref()
    }

    /// The high-ansi theme font, if set.
    pub fn h_ansi_theme(&self) -> Option<&ST_Theme> {
        self.h_ansi_theme.as_ref()
    }

    /// The East-Asian theme font, if set.
    pub fn east_asia_theme(&self) -> Option<&ST_Theme> {
        self.east_asia_theme.as_ref()
    }

    /// The complex-script theme font, if set.
    pub fn cs_theme(&self) -> Option<&ST_Theme> {
        self.cs_theme.as_ref()
    }

    /// Set the font-selection hint, or `None` to clear.
    pub fn set_hint(&mut self, v: Option<ST_Hint>) {
        self.hint = v;
    }

    /// Set the ascii font name, or `None` to clear.
    pub fn set_ascii(&mut self, v: Option<ST_String>) {
        self.ascii = v;
    }

    /// Set the high-ansi font name, or `None` to clear.
    pub fn set_h_ansi(&mut self, v: Option<ST_String>) {
        self.h_ansi = v;
    }

    /// Set the East-Asian font name, or `None` to clear.
    pub fn set_east_asia(&mut self, v: Option<ST_String>) {
        self.east_asia = v;
    }

    /// Set the complex-script font name, or `None` to clear.
    pub fn set_cs(&mut self, v: Option<ST_String>) {
        self.cs = v;
    }

    /// Set the ascii theme font, or `None` to clear.
    pub fn set_ascii_theme(&mut self, v: Option<ST_Theme>) {
        self.ascii_theme = v;
    }

    /// Set the high-ansi theme font, or `None` to clear.
    pub fn set_h_ansi_theme(&mut self, v: Option<ST_Theme>) {
        self.h_ansi_theme = v;
    }

    /// Set the East-Asian theme font, or `None` to clear.
    pub fn set_east_asia_theme(&mut self, v: Option<ST_Theme>) {
        self.east_asia_theme = v;
    }

    /// Set the complex-script theme font, or `None` to clear.
    pub fn set_cs_theme(&mut self, v: Option<ST_Theme>) {
        self.cs_theme = v;
    }
}

/// A run's fit-to-text specification (`w:fitText` element, `w_CT_FitText`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FitText {
    /// `w:val` — the fit-to-text target in twips.
    val: Option<ST_TwipsMeasure>,
    /// `w:id` — the fit-to-text identifier.
    id: Option<ST_DecimalNumber>,
}

impl FitText {
    /// Create an empty fit-to-text specification.
    pub fn new() -> Self {
        Self::default()
    }

    /// The fit-to-text target in twips, if set.
    pub fn val(&self) -> Option<&ST_TwipsMeasure> {
        self.val.as_ref()
    }

    /// The fit-to-text identifier, if set.
    pub fn id(&self) -> Option<i64> {
        self.id.map(|v| v.as_i64())
    }

    /// Set the fit-to-text target, or `None` to clear.
    pub fn set_val(&mut self, v: Option<ST_TwipsMeasure>) {
        self.val = v;
    }

    /// Set the fit-to-text identifier, or `None` to clear.
    pub fn set_id(&mut self, v: Option<i64>) {
        self.id = v.map(ST_DecimalNumber::from);
    }
}

/// East-Asian text layout properties (`w:eastAsianLayout` element,
/// `w_CT_EastAsianLayout`).
///
/// Every attribute is optional (`w_CT_EastAsianLayout` carries only `?`
/// attributes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EastAsianLayout {
    /// `w:id` — the layout identifier.
    id: Option<ST_DecimalNumber>,
    /// `w:combine` — whether to combine CJK characters.
    combine: Option<ST_OnOff>,
    /// `w:combineBrackets` — the bracket style used when combining.
    combine_brackets: Option<ST_CombineBrackets>,
    /// `w:vert` — whether to enable vertical text.
    vert: Option<ST_OnOff>,
    /// `w:vertCompress` — whether to vertically compress CJK spacing.
    vert_compress: Option<ST_OnOff>,
}

impl EastAsianLayout {
    /// Create an empty East-Asian layout specification.
    pub fn new() -> Self {
        Self::default()
    }

    /// The layout identifier, if set.
    pub fn id(&self) -> Option<i64> {
        self.id.map(|v| v.as_i64())
    }

    /// Whether to combine CJK characters, if set.
    pub fn combine(&self) -> Option<bool> {
        self.combine.map(|v| v.as_bool())
    }

    /// The combine-bracket style, if set.
    pub fn combine_brackets(&self) -> Option<&ST_CombineBrackets> {
        self.combine_brackets.as_ref()
    }

    /// Whether to enable vertical text, if set.
    pub fn vert(&self) -> Option<bool> {
        self.vert.map(|v| v.as_bool())
    }

    /// Whether to vertically compress CJK spacing, if set.
    pub fn vert_compress(&self) -> Option<bool> {
        self.vert_compress.map(|v| v.as_bool())
    }

    /// Set the layout identifier, or `None` to clear.
    pub fn set_id(&mut self, v: Option<i64>) {
        self.id = v.map(ST_DecimalNumber::from);
    }

    /// Set the combine flag, or `None` to clear.
    pub fn set_combine(&mut self, v: Option<ST_OnOff>) {
        self.combine = v;
    }

    /// Set the combine-bracket style, or `None` to clear.
    pub fn set_combine_brackets(&mut self, v: Option<ST_CombineBrackets>) {
        self.combine_brackets = v;
    }

    /// Set the vertical-text flag, or `None` to clear.
    pub fn set_vert(&mut self, v: Option<ST_OnOff>) {
        self.vert = v;
    }

    /// Set the vertical-compress flag, or `None` to clear.
    pub fn set_vert_compress(&mut self, v: Option<ST_OnOff>) {
        self.vert_compress = v;
    }
}

/// Run properties (`w_CT_RPr`).
///
/// Covers `w_EG_RPrBase` (each element is `&`-separated in the schema, so
/// source order is not semantically significant). `w:rPrChange` is ignored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunProperties {
    r_style: Option<ST_String>,
    bold: Option<ST_OnOff>,
    italic: Option<ST_OnOff>,
    caps: Option<ST_OnOff>,
    strike: Option<ST_OnOff>,
    small_caps: Option<ST_OnOff>,
    color: Option<ST_HexColor>,
    /// Underline style. `None` means no `w:u` element (no underline).
    /// A bare `<w:u/>` (no `w:val`) is interpreted as [`ST_Underline::Single`].
    underline: Option<ST_Underline>,
    /// Highlight colour, if a `w:highlight` element is present.
    highlight: Option<ST_Highlight>,
    /// Text size in half-points (`w:sz`).
    sz: Option<ST_HpsMeasure>,
    /// Complex-script text size in half-points (`w:szCs`).
    sz_cs: Option<ST_HpsMeasure>,
    /// Text position in half-points (`w:position`); negative raises (superscript-style).
    position: Option<ST_SignedHpsMeasure>,
    vert_align: Option<ST_VerticalAlignRun>,
    /// Language identifier (`w:lang` val, an `s_ST_Lang`).
    lang: Option<ST_Lang>,
    // 25 additional `w_EG_RPrBase` fields:
    /// Font specification (`w:rFonts`).
    r_fonts: Option<Fonts>,
    /// Complex-script bold (`w:bCs`).
    b_cs: Option<ST_OnOff>,
    /// Complex-script italic (`w:iCs`).
    i_cs: Option<ST_OnOff>,
    /// Double strike (`w:dstrike`).
    dstrike: Option<ST_OnOff>,
    /// Outline text (`w:outline`).
    outline: Option<ST_OnOff>,
    /// Shadowed text (`w:shadow`).
    shadow: Option<ST_OnOff>,
    /// Embossed text (`w:emboss`).
    emboss: Option<ST_OnOff>,
    /// Imprinted text (`w:imprint`).
    imprint: Option<ST_OnOff>,
    /// Not proofed (`w:noProof`).
    no_proof: Option<ST_OnOff>,
    /// Snap to grid (`w:snapToGrid`).
    snap_to_grid: Option<ST_OnOff>,
    /// Vanish (`w:vanish`).
    vanish: Option<ST_OnOff>,
    /// Web-hidden (`w:webHidden`).
    web_hidden: Option<ST_OnOff>,
    /// Character spacing in twips (`w:spacing`).
    char_spacing: Option<ST_SignedTwipsMeasure>,
    /// Character width scale percentage (`w:w`).
    scale: Option<ST_TextScale>,
    /// Minimum letter kerning size (`w:kern`).
    kern: Option<ST_HpsMeasure>,
    /// Text effect (`w:effect`).
    effect: Option<ST_TextEffect>,
    /// Run border (`w:bdr`).
    bdr: Option<Border>,
    /// Run shading (`w:shd`).
    shd: Option<Shading>,
    /// Fit-to-text width (`w:fitText`).
    fit_text: Option<FitText>,
    /// Right-to-left (`w:rtl`).
    rtl: Option<ST_OnOff>,
    /// Complex-script (`w:cs`).
    cs: Option<ST_OnOff>,
    /// Emphasis mark (`w:em`).
    em: Option<ST_Em>,
    /// East-Asian text layout (`w:eastAsianLayout`).
    east_asian_layout: Option<EastAsianLayout>,
    /// Spec-driven vanish (`w:specVanish`).
    spec_vanish: Option<ST_OnOff>,
    /// OMML run (`w:oMath`).
    o_math: Option<ST_OnOff>,
    /// `w:rPrChange` — the tracked change to the run properties.
    rpr_change: Option<TrackedChange>,
}

impl RunProperties {
    /// Create an empty run properties set.
    pub fn new() -> Self {
        Self::default()
    }

    /// The character style reference (`w:rStyle`), if set.
    pub fn r_style(&self) -> Option<&ST_String> {
        self.r_style.as_ref()
    }

    /// Bold or not.
    pub fn bold(&self) -> Option<bool> {
        self.bold.map(|v| v.as_bool())
    }

    /// Italic or not.
    pub fn italic(&self) -> Option<bool> {
        self.italic.map(|v| v.as_bool())
    }

    /// All-caps or not.
    pub fn caps(&self) -> Option<bool> {
        self.caps.map(|v| v.as_bool())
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

    /// The highlight colour, if a `w:highlight` element is present.
    pub fn highlight(&self) -> Option<ST_Highlight> {
        self.highlight
    }

    /// Text size in half-points (`w:sz`), if set.
    pub fn sz(&self) -> Option<&ST_HpsMeasure> {
        self.sz.as_ref()
    }

    /// Complex-script text size in half-points (`w:szCs`), if set.
    pub fn sz_cs(&self) -> Option<&ST_HpsMeasure> {
        self.sz_cs.as_ref()
    }

    /// Text position in half-points (`w:position`), if set.
    pub fn position(&self) -> Option<&ST_SignedHpsMeasure> {
        self.position.as_ref()
    }

    /// Vertical alignment (subscript, superscript, ...), if set.
    pub fn vert_align(&self) -> Option<&ST_VerticalAlignRun> {
        self.vert_align.as_ref()
    }

    /// The run language identifier (`w:lang`), if set.
    pub fn lang(&self) -> Option<&ST_Lang> {
        self.lang.as_ref()
    }

    /// The font specification (`w:rFonts`), if set.
    pub fn r_fonts(&self) -> Option<&Fonts> {
        self.r_fonts.as_ref()
    }

    /// Complex-script bold (`w:bCs`), if set.
    pub fn b_cs(&self) -> Option<bool> {
        self.b_cs.map(|v| v.as_bool())
    }

    /// Complex-script italic (`w:iCs`), if set.
    pub fn i_cs(&self) -> Option<bool> {
        self.i_cs.map(|v| v.as_bool())
    }

    /// Double-strike (`w:dstrike`), if set.
    pub fn dstrike(&self) -> Option<bool> {
        self.dstrike.map(|v| v.as_bool())
    }

    /// Outline effect (`w:outline`), if set.
    pub fn outline(&self) -> Option<bool> {
        self.outline.map(|v| v.as_bool())
    }

    /// Shadow effect (`w:shadow`), if set.
    pub fn shadow(&self) -> Option<bool> {
        self.shadow.map(|v| v.as_bool())
    }

    /// Emboss effect (`w:emboss`), if set.
    pub fn emboss(&self) -> Option<bool> {
        self.emboss.map(|v| v.as_bool())
    }

    /// Imprint effect (`w:imprint`), if set.
    pub fn imprint(&self) -> Option<bool> {
        self.imprint.map(|v| v.as_bool())
    }

    /// Not proofed (`w:noProof`), if set.
    pub fn no_proof(&self) -> Option<bool> {
        self.no_proof.map(|v| v.as_bool())
    }

    /// Snap to grid (`w:snapToGrid`), if set.
    pub fn snap_to_grid(&self) -> Option<bool> {
        self.snap_to_grid.map(|v| v.as_bool())
    }

    /// Hidden run (`w:vanish`), if set.
    pub fn vanish(&self) -> Option<bool> {
        self.vanish.map(|v| v.as_bool())
    }

    /// Hidden on web (`w:webHidden`), if set.
    pub fn web_hidden(&self) -> Option<bool> {
        self.web_hidden.map(|v| v.as_bool())
    }

    /// Character spacing in twips (`w:spacing`), if set.
    pub fn char_spacing(&self) -> Option<&ST_SignedTwipsMeasure> {
        self.char_spacing.as_ref()
    }

    /// Character width scale (`w:w`), if set.
    pub fn scale(&self) -> Option<&ST_TextScale> {
        self.scale.as_ref()
    }

    /// Minimum kern distance (`w:kern`), if set.
    pub fn kern(&self) -> Option<&ST_HpsMeasure> {
        self.kern.as_ref()
    }

    /// Character width effect (`w:effect`), if set.
    pub fn effect(&self) -> Option<ST_TextEffect> {
        self.effect
    }

    /// Run border (`w:bdr`), if set.
    pub fn bdr(&self) -> Option<&Border> {
        self.bdr.as_ref()
    }

    /// Run shading (`w:shd`), if set.
    pub fn shd(&self) -> Option<&Shading> {
        self.shd.as_ref()
    }

    /// Fit-to-text specification (`w:fitText`), if set.
    pub fn fit_text(&self) -> Option<&FitText> {
        self.fit_text.as_ref()
    }

    /// Complex-script run (`w:rtl`), if set.
    pub fn rtl(&self) -> Option<bool> {
        self.rtl.map(|v| v.as_bool())
    }

    /// Complex-script (`w:cs`), if set.
    pub fn cs(&self) -> Option<bool> {
        self.cs.map(|v| v.as_bool())
    }

    /// Emphasis mark (`w:em`), if set.
    pub fn em(&self) -> Option<ST_Em> {
        self.em
    }

    /// East-Asian text layout (`w:eastAsianLayout`), if set.
    pub fn east_asian_layout(&self) -> Option<&EastAsianLayout> {
        self.east_asian_layout.as_ref()
    }

    /// Spec-driven vanish (`w:specVanish`), if set.
    pub fn spec_vanish(&self) -> Option<bool> {
        self.spec_vanish.map(|v| v.as_bool())
    }

    /// OMML math (`w:oMath`), if set.
    pub fn o_math(&self) -> Option<bool> {
        self.o_math.map(|v| v.as_bool())
    }

    /// Set the character style reference, or `None` to clear.
    pub fn set_r_style(&mut self, v: Option<impl Into<ST_String>>) {
        self.r_style = v.map(Into::into);
    }

    /// Set bold.
    pub fn set_bold(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.bold = v.map(Into::into);
    }

    /// Set italic.
    pub fn set_italic(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.italic = v.map(Into::into);
    }

    /// Set all-caps.
    pub fn set_caps(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.caps = v.map(Into::into);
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

    /// Set highlight colour, or `None` to remove the highlight element.
    pub fn set_highlight(&mut self, v: Option<ST_Highlight>) {
        self.highlight = v;
    }

    /// Set text size in half-points, or `None` to clear.
    pub fn set_sz(&mut self, v: Option<impl Into<ST_HpsMeasure>>) {
        self.sz = v.map(Into::into);
    }

    /// Set complex-script text size in half-points, or `None` to clear.
    pub fn set_sz_cs(&mut self, v: Option<impl Into<ST_HpsMeasure>>) {
        self.sz_cs = v.map(Into::into);
    }

    /// Set text position in half-points, or `None` to clear.
    pub fn set_position(&mut self, v: Option<impl Into<ST_SignedHpsMeasure>>) {
        self.position = v.map(Into::into);
    }

    /// Set vertical alignment, or `None` to clear.
    pub fn set_vert_align(&mut self, v: Option<ST_VerticalAlignRun>) {
        self.vert_align = v;
    }

    /// Set the run language identifier, or `None` to clear.
    pub fn set_lang(&mut self, v: Option<impl Into<ST_Lang>>) {
        self.lang = v.map(Into::into);
    }

    /// Set the font specification, or `None` to clear.
    pub fn set_r_fonts(&mut self, v: Option<Fonts>) {
        self.r_fonts = v;
    }

    /// Set complex-script bold, or `None` to clear.
    pub fn set_b_cs(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.b_cs = v.map(Into::into);
    }

    /// Set complex-script italic, or `None` to clear.
    pub fn set_i_cs(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.i_cs = v.map(Into::into);
    }

    /// Set double-strike, or `None` to clear.
    pub fn set_dstrike(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.dstrike = v.map(Into::into);
    }

    /// Set outline, or `None` to clear.
    pub fn set_outline(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.outline = v.map(Into::into);
    }

    /// Set shadow, or `None` to clear.
    pub fn set_shadow(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.shadow = v.map(Into::into);
    }

    /// Set emboss, or `None` to clear.
    pub fn set_emboss(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.emboss = v.map(Into::into);
    }

    /// Set imprint, or `None` to clear.
    pub fn set_imprint(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.imprint = v.map(Into::into);
    }

    /// Set the not-proofed flag, or `None` to clear.
    pub fn set_no_proof(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.no_proof = v.map(Into::into);
    }

    /// Set snap-to-grid, or `None` to clear.
    pub fn set_snap_to_grid(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.snap_to_grid = v.map(Into::into);
    }

    /// Set the hidden flag, or `None` to clear.
    pub fn set_vanish(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.vanish = v.map(Into::into);
    }

    /// Set web-hidden, or `None` to clear.
    pub fn set_web_hidden(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.web_hidden = v.map(Into::into);
    }

    /// Set character spacing in twips, or `None` to clear.
    pub fn set_char_spacing(&mut self, v: Option<impl Into<ST_SignedTwipsMeasure>>) {
        self.char_spacing = v.map(Into::into);
    }

    /// Set the character width scale, or `None` to clear.
    pub fn set_scale(&mut self, v: Option<ST_TextScale>) {
        self.scale = v;
    }

    /// Set the kern threshold, or `None` to clear.
    pub fn set_kern(&mut self, v: Option<impl Into<ST_HpsMeasure>>) {
        self.kern = v.map(Into::into);
    }

    /// Set the text effect, or `None` to remove the `w:effect` element.
    pub fn set_effect(&mut self, v: Option<ST_TextEffect>) {
        self.effect = v;
    }

    /// Set the run border, or `None` to clear.
    pub fn set_bdr(&mut self, v: Option<Border>) {
        self.bdr = v;
    }

    /// Set the run shading, or `None` to clear.
    pub fn set_shd(&mut self, v: Option<Shading>) {
        self.shd = v;
    }

    /// Set the fit-to-text specification, or `None` to clear.
    pub fn set_fit_text(&mut self, v: Option<FitText>) {
        self.fit_text = v;
    }

    /// Set the complex-script run flag, or `None` to clear.
    pub fn set_rtl(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.rtl = v.map(Into::into);
    }

    /// Set the complex-script flag, or `None` to clear.
    pub fn set_cs(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.cs = v.map(Into::into);
    }

    /// Set the emphasis mark, or `None` to remove the `w:em` element.
    pub fn set_em(&mut self, v: Option<ST_Em>) {
        self.em = v;
    }

    /// Set the East-Asian text layout specification, or `None` to clear.
    pub fn set_east_asian_layout(&mut self, v: Option<EastAsianLayout>) {
        self.east_asian_layout = v;
    }

    /// Set the spec-driven vanish flag, or `None` to clear.
    pub fn set_spec_vanish(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.spec_vanish = v.map(Into::into);
    }

    /// Set the OMML flag, or `None` to clear.
    pub fn set_o_math(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.o_math = v.map(Into::into);
    }

    /// The tracked change to the run properties (`w:rPrChange`), if set.
    pub fn rpr_change(&self) -> Option<&TrackedChange> {
        self.rpr_change.as_ref()
    }

    /// Set the tracked change to the run properties, or `None` to clear.
    pub fn set_rpr_change(&mut self, v: Option<TrackedChange>) {
        self.rpr_change = v;
    }
}

/// Spacing around a paragraph (`w:spacing` element, `w_CT_Spacing`).
///
/// Every attribute is optional (`w_CT_Spacing` carries only `?` attributes),
/// so `Spacing::new()` is a valid, empty element with no attributes at all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spacing {
    before: Option<ST_TwipsMeasure>,
    before_lines: Option<ST_DecimalNumber>,
    after: Option<ST_TwipsMeasure>,
    after_lines: Option<ST_DecimalNumber>,
    line: Option<ST_SignedTwipsMeasure>,
    line_rule: Option<ST_LineSpacingRule>,
}

impl Spacing {
    /// Create an empty spacing definition (no attributes set).
    pub fn new() -> Self {
        Self::default()
    }

    /// Spacing before the paragraph (`w:before`).
    pub fn before(&self) -> Option<&ST_TwipsMeasure> {
        self.before.as_ref()
    }

    /// Spacing before, in lines (`w:beforeLines`).
    pub fn before_lines(&self) -> Option<ST_DecimalNumber> {
        self.before_lines
    }

    /// Spacing after the paragraph (`w:after`).
    pub fn after(&self) -> Option<&ST_TwipsMeasure> {
        self.after.as_ref()
    }

    /// Spacing after, in lines (`w:afterLines`).
    pub fn after_lines(&self) -> Option<ST_DecimalNumber> {
        self.after_lines
    }

    /// Line height (`w:line`).
    pub fn line(&self) -> Option<&ST_SignedTwipsMeasure> {
        self.line.as_ref()
    }

    /// Line-interpretation rule (`w:lineRule`).
    pub fn line_rule(&self) -> Option<ST_LineSpacingRule> {
        self.line_rule
    }

    /// Set spacing before the paragraph, or `None` to clear.
    pub fn set_before(&mut self, v: Option<ST_TwipsMeasure>) {
        self.before = v;
    }

    /// Set spacing before, in lines, or `None` to clear.
    pub fn set_before_lines(&mut self, v: Option<ST_DecimalNumber>) {
        self.before_lines = v;
    }

    /// Set spacing after the paragraph, or `None` to clear.
    pub fn set_after(&mut self, v: Option<ST_TwipsMeasure>) {
        self.after = v;
    }

    /// Set spacing after, in lines, or `None` to clear.
    pub fn set_after_lines(&mut self, v: Option<ST_DecimalNumber>) {
        self.after_lines = v;
    }

    /// Set the line height, or `None` to clear.
    pub fn set_line(&mut self, v: Option<ST_SignedTwipsMeasure>) {
        self.line = v;
    }

    /// Set the line-interpretation rule, or `None` to clear.
    pub fn set_line_rule(&mut self, v: Option<ST_LineSpacingRule>) {
        self.line_rule = v;
    }
}

/// Indentation for a paragraph (`w:ind` element, `w_CT_Ind`).
///
/// Like [`Spacing`], all attributes are optional and unset ones are omitted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Indent {
    start: Option<ST_SignedTwipsMeasure>,
    start_chars: Option<ST_DecimalNumber>,
    end: Option<ST_SignedTwipsMeasure>,
    end_chars: Option<ST_DecimalNumber>,
    hanging: Option<ST_TwipsMeasure>,
    hanging_chars: Option<ST_DecimalNumber>,
    first_line: Option<ST_TwipsMeasure>,
    first_line_chars: Option<ST_DecimalNumber>,
}

impl Indent {
    /// Create an empty indentation definition (no attributes set).
    pub fn new() -> Self {
        Self::default()
    }

    /// Left (start) indent (`w:start`).
    pub fn start(&self) -> Option<&ST_SignedTwipsMeasure> {
        self.start.as_ref()
    }

    /// Left (start) indent, in characters (`w:startChars`).
    pub fn start_chars(&self) -> Option<ST_DecimalNumber> {
        self.start_chars
    }

    /// Right (end) indent (`w:end`).
    pub fn end(&self) -> Option<&ST_SignedTwipsMeasure> {
        self.end.as_ref()
    }

    /// Right (end) indent, in characters (`w:endChars`).
    pub fn end_chars(&self) -> Option<ST_DecimalNumber> {
        self.end_chars
    }

    /// Hanging indent (`w:hanging`).
    pub fn hanging(&self) -> Option<&ST_TwipsMeasure> {
        self.hanging.as_ref()
    }

    /// Hanging indent, in characters (`w:hangingChars`).
    pub fn hanging_chars(&self) -> Option<ST_DecimalNumber> {
        self.hanging_chars
    }

    /// First-line indent (`w:firstLine`).
    pub fn first_line(&self) -> Option<&ST_TwipsMeasure> {
        self.first_line.as_ref()
    }

    /// First-line indent, in characters (`w:firstLineChars`).
    pub fn first_line_chars(&self) -> Option<ST_DecimalNumber> {
        self.first_line_chars
    }

    /// Set the left (start) indent, or `None` to clear.
    pub fn set_start(&mut self, v: Option<ST_SignedTwipsMeasure>) {
        self.start = v;
    }

    /// Set the left (start) indent, in characters, or `None` to clear.
    pub fn set_start_chars(&mut self, v: Option<ST_DecimalNumber>) {
        self.start_chars = v;
    }

    /// Set the right (end) indent, or `None` to clear.
    pub fn set_end(&mut self, v: Option<ST_SignedTwipsMeasure>) {
        self.end = v;
    }

    /// Set the right (end) indent, in characters, or `None` to clear.
    pub fn set_end_chars(&mut self, v: Option<ST_DecimalNumber>) {
        self.end_chars = v;
    }

    /// Set the hanging indent, or `None` to clear.
    pub fn set_hanging(&mut self, v: Option<ST_TwipsMeasure>) {
        self.hanging = v;
    }

    /// Set the hanging indent, in characters, or `None` to clear.
    pub fn set_hanging_chars(&mut self, v: Option<ST_DecimalNumber>) {
        self.hanging_chars = v;
    }

    /// Set the first-line indent, or `None` to clear.
    pub fn set_first_line(&mut self, v: Option<ST_TwipsMeasure>) {
        self.first_line = v;
    }

    /// Set the first-line indent, in characters, or `None` to clear.
    pub fn set_first_line_chars(&mut self, v: Option<ST_DecimalNumber>) {
        self.first_line_chars = v;
    }
}

impl Spacing {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        fn read(el: &XmlElement, expected_ns: &str, name: &str) -> Option<String> {
            el.attributes()
                .find(|a| {
                    a.local_name().as_ref() == name
                        && a.namespace_name().as_deref() == Some(expected_ns)
                })
                .map(|a| a.value())
        }
        Ok(Self {
            before: read(el, expected_ns, "before")
                .map(|v| ST_TwipsMeasure::parse(&v))
                .transpose()?,
            before_lines: read(el, expected_ns, "beforeLines")
                .map(|v| ST_DecimalNumber::parse(&v))
                .transpose()?,
            after: read(el, expected_ns, "after")
                .map(|v| ST_TwipsMeasure::parse(&v))
                .transpose()?,
            after_lines: read(el, expected_ns, "afterLines")
                .map(|v| ST_DecimalNumber::parse(&v))
                .transpose()?,
            line: read(el, expected_ns, "line")
                .map(|v| ST_SignedTwipsMeasure::parse(&v))
                .transpose()?,
            line_rule: read(el, expected_ns, "lineRule")
                .map(|v| ST_LineSpacingRule::parse(&v))
                .transpose()?,
        })
    }

    fn append(s: &Spacing, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &s.before {
            el.set_attribute("w:before", Some(ns), Some(v.format()))
                .expect("w:before");
        }
        if let Some(v) = &s.before_lines {
            let val = v.to_string();
            el.set_attribute("w:beforeLines", Some(ns), Some(&val))
                .expect("w:beforeLines");
        }
        if let Some(v) = &s.after {
            el.set_attribute("w:after", Some(ns), Some(v.format()))
                .expect("w:after");
        }
        if let Some(v) = &s.after_lines {
            let val = v.to_string();
            el.set_attribute("w:afterLines", Some(ns), Some(&val))
                .expect("w:afterLines");
        }
        if let Some(v) = &s.line {
            el.set_attribute("w:line", Some(ns), Some(v.format()))
                .expect("w:line");
        }
        if let Some(v) = &s.line_rule {
            el.set_attribute("w:lineRule", Some(ns), Some(v.format()))
                .expect("w:lineRule");
        }
    }
}

impl Indent {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        fn read(el: &XmlElement, expected_ns: &str, name: &str) -> Option<String> {
            el.attributes()
                .find(|a| {
                    a.local_name().as_ref() == name
                        && a.namespace_name().as_deref() == Some(expected_ns)
                })
                .map(|a| a.value())
        }
        Ok(Self {
            start: read(el, expected_ns, "start")
                .map(|v| ST_SignedTwipsMeasure::parse(&v))
                .transpose()?,
            start_chars: read(el, expected_ns, "startChars")
                .map(|v| ST_DecimalNumber::parse(&v))
                .transpose()?,
            end: read(el, expected_ns, "end")
                .map(|v| ST_SignedTwipsMeasure::parse(&v))
                .transpose()?,
            end_chars: read(el, expected_ns, "endChars")
                .map(|v| ST_DecimalNumber::parse(&v))
                .transpose()?,
            hanging: read(el, expected_ns, "hanging")
                .map(|v| ST_TwipsMeasure::parse(&v))
                .transpose()?,
            hanging_chars: read(el, expected_ns, "hangingChars")
                .map(|v| ST_DecimalNumber::parse(&v))
                .transpose()?,
            first_line: read(el, expected_ns, "firstLine")
                .map(|v| ST_TwipsMeasure::parse(&v))
                .transpose()?,
            first_line_chars: read(el, expected_ns, "firstLineChars")
                .map(|v| ST_DecimalNumber::parse(&v))
                .transpose()?,
        })
    }

    fn append(s: &Indent, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &s.start {
            el.set_attribute("w:start", Some(ns), Some(v.format()))
                .expect("w:start");
        }
        if let Some(v) = &s.start_chars {
            let val = v.to_string();
            el.set_attribute("w:startChars", Some(ns), Some(&val))
                .expect("w:startChars");
        }
        if let Some(v) = &s.end {
            el.set_attribute("w:end", Some(ns), Some(v.format()))
                .expect("w:end");
        }
        if let Some(v) = &s.end_chars {
            let val = v.to_string();
            el.set_attribute("w:endChars", Some(ns), Some(&val))
                .expect("w:endChars");
        }
        if let Some(v) = &s.hanging {
            el.set_attribute("w:hanging", Some(ns), Some(v.format()))
                .expect("w:hanging");
        }
        if let Some(v) = &s.hanging_chars {
            let val = v.to_string();
            el.set_attribute("w:hangingChars", Some(ns), Some(&val))
                .expect("w:hangingChars");
        }
        if let Some(v) = &s.first_line {
            el.set_attribute("w:firstLine", Some(ns), Some(v.format()))
                .expect("w:firstLine");
        }
        if let Some(v) = &s.first_line_chars {
            let val = v.to_string();
            el.set_attribute("w:firstLineChars", Some(ns), Some(&val))
                .expect("w:firstLineChars");
        }
    }
}

/// Paragraph properties (a subset of `w_CT_PPr`, i.e. a subset of
/// `w_CT_PPrBase`).
///
/// The schema treats the properties in `w_CT_PPrBase` as a set (`&`-separated,
/// order-independent) but real documents conventionally carry them in
/// declaration order. Serialization therefore emits them in the canonical
/// order from the schema so that output is deterministic regardless of the
/// order properties were set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParagraphProperties {
    /// `w:pStyle` — the style this paragraph draws from.
    p_style: Option<ST_String>,
    /// `w:keepNext` — keep this paragraph with the next one.
    keep_next: Option<ST_OnOff>,
    /// `w:keepLines` — keep all lines of this paragraph on the same page.
    keep_lines: Option<ST_OnOff>,
    /// `w:pageBreakBefore` — break the page before this paragraph.
    page_break_before: Option<ST_OnOff>,
    /// `w:widowControl` — control widows/orphans (default on).
    widow_control: Option<ST_OnOff>,
    /// `w:suppressLineNumbers` — do not show this paragraph in line-numbering.
    suppress_line_numbers: Option<ST_OnOff>,
    /// `w:bidi` — paragraph flows right-to-left (Arabic/Hebrew).
    bidi: Option<ST_OnOff>,
    /// `w:wordWrap` — allow word-wrap (default on).
    word_wrap: Option<ST_OnOff>,
    /// `w:spacing` — vertical spacing around the paragraph and line height.
    spacing: Option<Spacing>,
    /// `w:ind` — indentation of the paragraph.
    ind: Option<Indent>,
    /// `w:contextualSpacing` — suppress space before first/after last lines
    /// of a block of paragraphs.
    contextual_spacing: Option<ST_OnOff>,
    /// `w:jc` — alignment (justify).
    jc: Option<ST_Jc>,
    /// `w:outlineLvl` — outline level for navigation panes.
    outline_lvl: Option<ST_DecimalNumber>,
    /// `w:pPrChange` — the tracked change to the paragraph properties.
    ppr_change: Option<TrackedChange>,
}

impl ParagraphProperties {
    /// Create an empty paragraph-properties set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Alignment (justify), if set.
    pub fn alignment(&self) -> Option<ST_Jc> {
        self.jc
    }

    /// The paragraph-style name, if set.
    pub fn p_style(&self) -> Option<&ST_String> {
        self.p_style.as_ref()
    }

    /// `w:keepNext`, if set.
    pub fn keep_next(&self) -> Option<bool> {
        self.keep_next.map(|v| v.as_bool())
    }

    /// `w:keepLines`, if set.
    pub fn keep_lines(&self) -> Option<bool> {
        self.keep_lines.map(|v| v.as_bool())
    }

    /// `w:pageBreakBefore`, if set.
    pub fn page_break_before(&self) -> Option<bool> {
        self.page_break_before.map(|v| v.as_bool())
    }

    /// `w:widowControl`, if set.
    pub fn widow_control(&self) -> Option<bool> {
        self.widow_control.map(|v| v.as_bool())
    }

    /// `w:suppressLineNumbers`, if set.
    pub fn suppress_line_numbers(&self) -> Option<bool> {
        self.suppress_line_numbers.map(|v| v.as_bool())
    }

    /// `w:bidi`, if set.
    pub fn bidi(&self) -> Option<bool> {
        self.bidi.map(|v| v.as_bool())
    }

    /// `w:wordWrap`, if set.
    pub fn word_wrap(&self) -> Option<bool> {
        self.word_wrap.map(|v| v.as_bool())
    }

    /// Spacing around the paragraph, if a `w:spacing` element is present.
    pub fn spacing(&self) -> Option<&Spacing> {
        self.spacing.as_ref()
    }

    /// Indentation for the paragraph, if a `w:ind` element is present.
    pub fn ind(&self) -> Option<&Indent> {
        self.ind.as_ref()
    }

    /// `w:contextualSpacing`, if set.
    pub fn contextual_spacing(&self) -> Option<bool> {
        self.contextual_spacing.map(|v| v.as_bool())
    }

    /// `w:outlineLvl`, if set.
    pub fn outline_lvl(&self) -> Option<ST_DecimalNumber> {
        self.outline_lvl
    }

    /// Set alignment (justify), or `None` to clear.
    pub fn set_alignment(&mut self, v: Option<ST_Jc>) {
        self.jc = v;
    }

    /// Set the paragraph style, or `None` to clear.
    pub fn set_p_style(&mut self, v: Option<impl Into<ST_String>>) {
        self.p_style = v.map(Into::into);
    }

    /// Set keep-next, or `None` to clear.
    pub fn set_keep_next(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.keep_next = v.map(Into::into);
    }

    /// Set keep-lines, or `None` to clear.
    pub fn set_keep_lines(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.keep_lines = v.map(Into::into);
    }

    /// Set page-break-before, or `None` to clear.
    pub fn set_page_break_before(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.page_break_before = v.map(Into::into);
    }

    /// Set widow-control, or `None` to clear.
    pub fn set_widow_control(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.widow_control = v.map(Into::into);
    }

    /// Set suppress-line-numbers, or `None` to clear.
    pub fn set_suppress_line_numbers(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.suppress_line_numbers = v.map(Into::into);
    }

    /// Set bidi, or `None` to clear.
    pub fn set_bidi(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.bidi = v.map(Into::into);
    }

    /// Set word-wrap, or `None` to clear.
    pub fn set_word_wrap(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.word_wrap = v.map(Into::into);
    }

    /// Set spacing, or `None` to clear.
    pub fn set_spacing(&mut self, v: Option<Spacing>) {
        self.spacing = v;
    }

    /// Set indentation, or `None` to clear.
    pub fn set_ind(&mut self, v: Option<Indent>) {
        self.ind = v;
    }

    /// Set contextual-spacing, or `None` to clear.
    pub fn set_contextual_spacing(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.contextual_spacing = v.map(Into::into);
    }

    /// Set outline level, or `None` to clear.
    pub fn set_outline_lvl(&mut self, v: Option<ST_DecimalNumber>) {
        self.outline_lvl = v;
    }

    /// The tracked change to the paragraph properties (`w:pPrChange`), if set.
    pub fn ppr_change(&self) -> Option<&TrackedChange> {
        self.ppr_change.as_ref()
    }

    /// Set the tracked change to the paragraph properties, or `None` to clear.
    pub fn set_ppr_change(&mut self, v: Option<TrackedChange>) {
        self.ppr_change = v;
    }
}

impl ParagraphProperties {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        fn read(el: &XmlElement, expected_ns: &str, name: &str) -> Option<String> {
            el.attributes()
                .find(|a| {
                    a.local_name().as_ref() == name
                        && a.namespace_name().as_deref() == Some(expected_ns)
                })
                .map(|a| a.value())
        }
        let mut p_style = None;
        let mut keep_next = None;
        let mut keep_lines = None;
        let mut page_break_before = None;
        let mut widow_control = None;
        let mut suppress_line_numbers = None;
        let mut bidi = None;
        let mut word_wrap = None;
        let mut spacing = None;
        let mut ind = None;
        let mut contextual_spacing = None;
        let mut jc = None;
        let mut outline_lvl = None;
        let mut ppr_change = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:pPr>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "pStyle" => {
                    let v = read(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:pStyle requires w:val"))?;
                    p_style = Some(ST_String::new(v));
                    cursor = child.next_element_sibling();
                }
                "keepNext" => {
                    keep_next = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "keepLines" => {
                    keep_lines = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "pageBreakBefore" => {
                    page_break_before = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "widowControl" => {
                    widow_control = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "suppressLineNumbers" => {
                    suppress_line_numbers = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "bidi" => {
                    bidi = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "wordWrap" => {
                    word_wrap = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "spacing" => {
                    spacing = Some(Spacing::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "ind" => {
                    ind = Some(Indent::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "contextualSpacing" => {
                    contextual_spacing = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "jc" => {
                    let v = read(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:jc requires w:val"))?;
                    jc = Some(ST_Jc::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "outlineLvl" => {
                    let v = read(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:outlineLvl requires w:val"))?;
                    outline_lvl = Some(ST_DecimalNumber::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "pPrChange" => {
                    ppr_change = Some(TrackedChange::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                // Members of w_CT_PPrBase not yet modelled (accepted so that
                // valid documents still parse), plus w_CT_PPr's rPr and sectPr.
                "rPr" | "sectPr" | "numPr" | "textDirection" | "textAlignment"
                | "textboxTightWrap" | "divId" | "cnfStyle" => {
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "paragraph property <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            p_style,
            keep_next,
            keep_lines,
            page_break_before,
            widow_control,
            suppress_line_numbers,
            bidi,
            word_wrap,
            spacing,
            ind,
            contextual_spacing,
            jc,
            outline_lvl,
            ppr_change,
        })
    }

    fn append(
        p: &ParagraphProperties,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
    ) {
        if let Some(v) = &p.p_style {
            let mut e = doc
                .create_element("w:pStyle", Some(ns.into()))
                .expect("w:pStyle");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:pStyle val");
            el.append_child(e).expect("append w:pStyle");
        }
        if let Some(v) = &p.keep_next {
            append_onoff_el(doc, "w:keepNext", v, el, ns);
        }
        if let Some(v) = &p.keep_lines {
            append_onoff_el(doc, "w:keepLines", v, el, ns);
        }
        if let Some(v) = &p.page_break_before {
            append_onoff_el(doc, "w:pageBreakBefore", v, el, ns);
        }
        if let Some(v) = &p.widow_control {
            append_onoff_el(doc, "w:widowControl", v, el, ns);
        }
        if let Some(v) = &p.suppress_line_numbers {
            append_onoff_el(doc, "w:suppressLineNumbers", v, el, ns);
        }
        if let Some(v) = &p.word_wrap {
            append_onoff_el(doc, "w:wordWrap", v, el, ns);
        }
        if let Some(v) = &p.bidi {
            append_onoff_el(doc, "w:bidi", v, el, ns);
        }
        if let Some(v) = &p.spacing {
            let mut e = doc
                .create_element("w:spacing", Some(ns.into()))
                .expect("w:spacing");
            Spacing::append(v, &mut e, ns);
            el.append_child(e).expect("append w:spacing");
        }
        if let Some(v) = &p.ind {
            let mut e = doc.create_element("w:ind", Some(ns.into())).expect("w:ind");
            Indent::append(v, &mut e, ns);
            el.append_child(e).expect("append w:ind");
        }
        if let Some(v) = &p.contextual_spacing {
            append_onoff_el(doc, "w:contextualSpacing", v, el, ns);
        }
        if let Some(v) = &p.jc {
            let mut e = doc.create_element("w:jc", Some(ns.into())).expect("w:jc");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:jc val");
            el.append_child(e).expect("append w:jc");
        }
        if let Some(v) = &p.outline_lvl {
            let mut e = doc
                .create_element("w:outlineLvl", Some(ns.into()))
                .expect("w:outlineLvl");
            let val = v.to_string();
            e.set_attribute("w:val", Some(ns), Some(&val))
                .expect("w:outlineLvl val");
            el.append_child(e).expect("append w:outlineLvl");
        }
        if let Some(v) = &p.ppr_change {
            tracked_change_append("w:pPrChange", v, el, doc, ns);
        }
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

    /// Create a run that is a tab (`w:tab`).
    pub fn tab() -> Self {
        Self {
            properties: None,
            content: vec![RunContent::Tab],
        }
    }

    /// Create a run that is a non-breaking hyphen (`w:noBreakHyphen`).
    pub fn no_break_hyphen() -> Self {
        Self {
            properties: None,
            content: vec![RunContent::NoBreakHyphen],
        }
    }

    /// Create a run that is a soft hyphen (`w:softHyphen`).
    pub fn soft_hyphen() -> Self {
        Self {
            properties: None,
            content: vec![RunContent::SoftHyphen],
        }
    }

    /// Create a run that is a line break (`w:br`).
    pub fn br() -> Self {
        Self {
            properties: None,
            content: vec![RunContent::Br(LineBreak::new())],
        }
    }

    /// Create a run that is a page break (`w:br w:type="page"`).
    pub fn page_break() -> Self {
        Self {
            properties: None,
            content: vec![RunContent::Br(LineBreak::page())],
        }
    }

    /// Create a run that carries a foot/endnote or comment reference, symbol,
    /// or a bare field character; useful for composing field code sequences.
    pub fn with_content(content: Vec<RunContent>) -> Self {
        Self {
            properties: None,
            content,
        }
    }

    /// A single field character marker (`w:fldChar`).
    pub fn fld_char(t_type: FldCharType) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::FldChar(FldChar::of_type(t_type))],
        }
    }

    /// A field instruction text (`w:instrText`).
    pub fn instr(s: impl Into<String>) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::InstrText(Text::new(s))],
        }
    }

    /// A deleted text item (`w:delText`), a tracked deletion of `w:t` content.
    pub fn del_text(s: impl Into<String>) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::DelText(Text::new(s))],
        }
    }

    /// A deleted field instruction (`w:delInstrText`).
    pub fn del_instr(s: impl Into<String>) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::DelInstrText(Text::new(s))],
        }
    }

    /// A reference to an embedded content part (`w:contentPart`); `rid` is
    /// the `r:id` of the corresponding relationship in the document part.
    pub fn content_part(rid: impl Into<ST_RelationshipId>) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::ContentPart(rid.into())],
        }
    }

    /// A positioning tab (`w:ptab`).
    pub fn ptab(alignment: PTabAlignment, relative_to: PTabRelativeTo, leader: PTabLeader) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::PTab(PTab::new(alignment, relative_to, leader))],
        }
    }

    /// An embedded object (`w:object`).
    pub fn object(object: impl Into<Object>) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::Object(object.into())],
        }
    }

    /// A DrawingML shape or picture (`w:drawing`).
    ///
    /// The [`crate::ooxml::drawingml::Drawing`] must already carry at
    /// least one inline or anchored shape. See
    /// [`crate::ooxml::drawingml::Drawing`] for the supported content (inline
    pub fn drawing(drawing: drawingml::Drawing) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::Drawing(drawing)],
        }
    }

    /// A ruby annotation (`w:ruby`). The ruby must already carry its required
    /// `rubyPr` child.
    pub fn ruby(ruby: Ruby) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::RB(ruby)],
        }
    }

    /// A footnote or endnote reference (`w:footnoteReference` /
    /// `w:endnoteReference`) to the note with the given id.
    pub fn footnote_reference(t_id: impl Into<ST_DecimalNumber>) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::FootnoteReference(
                FootnoteEndnoteReference::new(t_id),
            )],
        }
    }

    /// A symbol glyph (`w:sym`) in the given font at the given code point.
    pub fn symbol(t_font: impl Into<ST_String>, char_code: u16) -> Self {
        Self {
            properties: None,
            content: vec![RunContent::Symbol(Symbol::of(char_code, t_font))],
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
    properties: Option<ParagraphProperties>,
    runs: Vec<Run>,
    tracked_changes: Vec<TrackedChange>,
}

impl Paragraph {
    /// Create an empty paragraph.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a paragraph with a single text run.
    pub fn text(s: impl Into<String>) -> Self {
        Self {
            properties: None,
            runs: vec![Run::text(s)],
            tracked_changes: Vec::new(),
        }
    }

    /// Create a paragraph with a single text run and the given properties.
    pub fn text_with_properties(s: impl Into<String>, properties: ParagraphProperties) -> Self {
        Self {
            properties: Some(properties),
            runs: vec![Run::text(s)],
            tracked_changes: Vec::new(),
        }
    }

    /// The paragraph properties, if any.
    pub fn properties(&self) -> Option<&ParagraphProperties> {
        self.properties.as_ref()
    }

    /// Set the paragraph properties, or `None` to clear.
    pub fn set_properties(&mut self, v: Option<ParagraphProperties>) {
        self.properties = v;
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

    /// The paragraph-level tracked changes (`w:ins`, `w:del`, `w:moveFrom`,
    /// `w:moveTo`).
    pub fn tracked_changes(&self) -> &[TrackedChange] {
        &self.tracked_changes
    }

    /// The paragraph-level tracked changes, as a mutable slice.
    pub fn tracked_changes_mut(&mut self) -> &mut Vec<TrackedChange> {
        &mut self.tracked_changes
    }

    /// Append a paragraph-level tracked change.
    pub fn push_tracked_change(&mut self, tc: TrackedChange) {
        self.tracked_changes.push(tc);
    }
}

/// A table or cell width value (`w_CT_TblWidth`).
///
/// A value of [`ST_MeasurementOrPercent`] paired with a
/// [`ST_TblWidthType`] descriptor. The two fields are independent: an empty
/// `<w:tblW/>` element is valid (no `w:w`, no `w:type`) and so is
/// `<w:tblW w:w="50%"/>` (no `w:type`) or `<w:tblW w:type="dxa"/>` (no `w:w`),
/// each of which the model represents by leaving the corresponding field as
/// `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TblWidth {
    /// `w:w` — the width value, if set.
    w: Option<ST_MeasurementOrPercent>,
    /// `w:type` — the width interpretation, if set.
    t_type: Option<ST_TblWidthType>,
}

impl TblWidth {
    /// Create an empty `TblWidth` (no `w:w`, no `w:type`).
    pub fn new() -> Self {
        Self::default()
    }

    /// The width value, if set.
    pub fn w(&self) -> Option<&ST_MeasurementOrPercent> {
        self.w.as_ref()
    }

    /// The width interpretation, if set.
    pub fn t_type(&self) -> Option<ST_TblWidthType> {
        self.t_type
    }

    /// Set the width value, or `None` to clear.
    pub fn set_w(&mut self, v: Option<impl Into<ST_MeasurementOrPercent>>) {
        self.w = v.map(Into::into);
    }

    /// Set the width interpretation, or `None` to clear.
    pub fn set_t_type(&mut self, v: Option<ST_TblWidthType>) {
        self.t_type = v;
    }
}

/// A table width that is a plain number of twentieths of a point (twips).
impl TblWidth {
    /// A plain twips width (e.g. `5cm` or `50%` also work via
    /// [`TblWidth::w`]).
    pub fn twips(v: u64) -> Self {
        Self {
            w: Some(ST_MeasurementOrPercent::new(v.to_string())),
            t_type: Some(ST_TblWidthType::Dxa),
        }
    }

    /// A percentage width (e.g. `50%`).
    pub fn pct(v: u64) -> Self {
        Self {
            w: Some(ST_MeasurementOrPercent::new(format!("{v}%"))),
            t_type: Some(ST_TblWidthType::Pct),
        }
    }

    /// An auto width (the `auto` type, no `w:w`).
    pub fn auto() -> Self {
        Self {
            w: None,
            t_type: Some(ST_TblWidthType::Auto),
        }
    }
}

/// A table grid column (`w:gridCol`).
///
/// The schema requires only the (optional) `w:w` attribute; a bare
/// `<w:gridCol/>` is valid.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableGridColumn {
    /// `w:w` — the column width, in twentieths of a point, if set.
    w: Option<ST_TwipsMeasure>,
}

impl TableGridColumn {
    /// Create an empty grid column.
    pub fn new() -> Self {
        Self::default()
    }

    /// The column width, if set.
    pub fn w(&self) -> Option<&ST_TwipsMeasure> {
        self.w.as_ref()
    }

    /// Set the column width, or `None` to clear.
    pub fn set_w(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.w = v.map(Into::into);
    }

    /// A grid column with a width, in twentieths of a point.
    pub fn twips(v: u64) -> Self {
        Self {
            w: Some(ST_TwipsMeasure::twips(v)),
        }
    }
}

/// A table grid (`w:tblGrid` element).
///
/// The schema requires at least one `w:gridCol` child; the grid columns are
/// the canonical reference for the column widths of the table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableGrid {
    /// The grid columns in declaration order.
    grid_cols: Vec<TableGridColumn>,
}

impl TableGrid {
    /// Create an empty table grid.
    pub fn new() -> Self {
        Self::default()
    }

    /// The grid columns in declaration order.
    pub fn grid_cols(&self) -> &[TableGridColumn] {
        &self.grid_cols
    }

    /// The grid columns, as a mutable slice.
    pub fn grid_cols_mut(&mut self) -> &mut Vec<TableGridColumn> {
        &mut self.grid_cols
    }

    /// Append a grid column.
    pub fn push_grid_col(&mut self, c: TableGridColumn) {
        self.grid_cols.push(c);
    }
}

/// A single side of a table or cell border (`w_CT_Border`).
///
/// `w:val` is the (required) border style; the remaining attributes are
/// optional. Theme colour attributes (`w:themeColor`, `w:themeTint`,
/// `w:themeShade`) and `w:frame` are not yet modelled and are accepted (and
/// dropped) when parsing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Border {
    /// `w:val` — the border style.
    val: Option<ST_Border>,
    /// `w:color` — the border colour (default `auto`).
    color: Option<ST_HexColor>,
    /// `w:sz` — the border thickness, in eighth of a point.
    sz: Option<ST_UnsignedDecimalNumber>,
    /// `w:space` — the space between border and content, in points.
    space: Option<ST_UnsignedDecimalNumber>,
    /// `w:shadow` — whether to draw a drop shadow.
    shadow: Option<ST_OnOff>,
}

impl Border {
    /// Create an empty border (no `w:val`); not usually valid on its own.
    pub fn new() -> Self {
        Self::default()
    }

    /// A border with the given style (and no other attributes).
    pub fn of_style(style: ST_Border) -> Self {
        Self {
            val: Some(style),
            ..Self::default()
        }
    }

    /// A `single`-style border.
    pub fn single() -> Self {
        Self::of_style(ST_Border::new("single"))
    }

    /// A `thick`-style border.
    pub fn thick() -> Self {
        Self::of_style(ST_Border::new("thick"))
    }

    /// A `double`-style border.
    pub fn double() -> Self {
        Self::of_style(ST_Border::new("double"))
    }

    /// A `dashed`-style border.
    pub fn dashed() -> Self {
        Self::of_style(ST_Border::new("dashed"))
    }

    /// The border style, if set.
    pub fn val(&self) -> Option<&ST_Border> {
        self.val.as_ref()
    }

    /// The border colour, if set.
    pub fn color(&self) -> Option<&ST_HexColor> {
        self.color.as_ref()
    }

    /// The thickness in eighth of a point, if set.
    pub fn sz(&self) -> Option<u64> {
        self.sz.map(|v| v.as_u64())
    }

    /// The space in points, if set.
    pub fn space(&self) -> Option<u64> {
        self.space.map(|v| v.as_u64())
    }

    /// Whether to draw a drop shadow, if set.
    pub fn shadow(&self) -> Option<ST_OnOff> {
        self.shadow
    }

    /// Set the border style, or `None` to clear.
    pub fn set_val(&mut self, v: Option<impl Into<ST_Border>>) {
        self.val = v.map(Into::into);
    }

    /// Set the border colour, or `None` to clear.
    pub fn set_color(&mut self, v: Option<impl Into<ST_HexColor>>) {
        self.color = v.map(Into::into);
    }

    /// Set the thickness, or `None` to clear.
    pub fn set_sz(&mut self, v: Option<u64>) {
        self.sz = v.map(ST_UnsignedDecimalNumber::from);
    }

    /// Set the space, or `None` to clear.
    pub fn set_space(&mut self, v: Option<u64>) {
        self.space = v.map(ST_UnsignedDecimalNumber::from);
    }

    /// Set the shadow flag, or `None` to clear.
    pub fn set_shadow(&mut self, v: Option<ST_OnOff>) {
        self.shadow = v;
    }
}

/// A shading specification (`w_CT_Shd`).
///
/// `w:val` is the (required) shading style (`clear`, `solid`, ...). The
/// colour attributes `w:color` and `w:fill` are optional; the theme-related
/// attributes are accepted (and dropped) when parsing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shading {
    /// `w:val` — the shading style.
    val: Option<ST_Shd>,
    /// `w:color` — the pattern/background colour.
    color: Option<ST_HexColor>,
    /// `w:fill` — the pattern foreground colour.
    fill: Option<ST_HexColor>,
}

impl Shading {
    /// Create a default shading (only `w:val:``clear`).
    pub fn new() -> Self {
        Self {
            val: Some(ST_Shd::new("clear")),
            ..Self::default()
        }
    }

    /// A solid shading of the given fill colour.
    pub fn solid(color: impl Into<ST_HexColor>) -> Self {
        Self {
            val: Some(ST_Shd::new("solid")),
            color: Some(color.into()),
            ..Self::default()
        }
    }

    /// The shading style, if set.
    pub fn val(&self) -> Option<&ST_Shd> {
        self.val.as_ref()
    }

    /// The background colour, if set.
    pub fn color(&self) -> Option<&ST_HexColor> {
        self.color.as_ref()
    }

    /// The foreground/fill colour, if set.
    pub fn fill(&self) -> Option<&ST_HexColor> {
        self.fill.as_ref()
    }

    /// Set the shading style, or `None` to clear.
    pub fn set_val(&mut self, v: Option<impl Into<ST_Shd>>) {
        self.val = v.map(Into::into);
    }

    /// Set the background colour, or `None` to clear.
    pub fn set_color(&mut self, v: Option<impl Into<ST_HexColor>>) {
        self.color = v.map(Into::into);
    }

    /// Set the foreground/fill colour, or `None` to clear.
    pub fn set_fill(&mut self, v: Option<impl Into<ST_HexColor>>) {
        self.fill = v.map(Into::into);
    }
}

/// Cell borders (`w_CT_TcBorders`), i.e. the per-side borders of a table
/// cell. All sides are optional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TcBorders {
    /// `w:top`.
    top: Option<Border>,
    /// `w:start`.
    start: Option<Border>,
    /// `w:bottom`.
    bottom: Option<Border>,
    /// `w:end`.
    end: Option<Border>,
    /// `w:insideH`.
    inside_h: Option<Border>,
    /// `w:insideV`.
    inside_v: Option<Border>,
    /// `w:tl2br`.
    tl2br: Option<Border>,
    /// `w:tr2bl`.
    tr2bl: Option<Border>,
}

impl TcBorders {
    /// Create an empty set of cell borders.
    pub fn new() -> Self {
        Self::default()
    }

    /// A symmetric solid border on every side of the same style.
    pub fn all(style: ST_Border) -> Self {
        let b = Border::of_style(style);
        Self {
            top: Some(b.clone()),
            start: Some(b.clone()),
            bottom: Some(b.clone()),
            end: Some(b.clone()),
            inside_h: Some(b.clone()),
            inside_v: Some(b.clone()),
            tl2br: Some(b.clone()),
            tr2bl: Some(b),
        }
    }

    /// `w:top`, if set.
    pub fn top(&self) -> Option<&Border> {
        self.top.as_ref()
    }
    /// `w:start`, if set.
    pub fn start(&self) -> Option<&Border> {
        self.start.as_ref()
    }
    /// `w:bottom`, if set.
    pub fn bottom(&self) -> Option<&Border> {
        self.bottom.as_ref()
    }
    /// `w:end`, if set.
    pub fn end(&self) -> Option<&Border> {
        self.end.as_ref()
    }
    /// `w:insideH`, if set.
    pub fn inside_h(&self) -> Option<&Border> {
        self.inside_h.as_ref()
    }
    /// `w:insideV`, if set.
    pub fn inside_v(&self) -> Option<&Border> {
        self.inside_v.as_ref()
    }
    /// `w:tl2br`, if set.
    pub fn tl2br(&self) -> Option<&Border> {
        self.tl2br.as_ref()
    }
    /// `w:tr2bl`, if set.
    pub fn tr2bl(&self) -> Option<&Border> {
        self.tr2bl.as_ref()
    }

    /// Set `w:top`, or `None` to clear.
    pub fn set_top(&mut self, v: Option<Border>) {
        self.top = v;
    }
    /// Set `w:start`, or `None` to clear.
    pub fn set_start(&mut self, v: Option<Border>) {
        self.start = v;
    }
    /// Set `w:bottom`, or `None` to clear.
    pub fn set_bottom(&mut self, v: Option<Border>) {
        self.bottom = v;
    }
    /// Set `w:end`, or `None` to clear.
    pub fn set_end(&mut self, v: Option<Border>) {
        self.end = v;
    }
    /// Set `w:insideH`, or `None` to clear.
    pub fn set_inside_h(&mut self, v: Option<Border>) {
        self.inside_h = v;
    }
    /// Set `w:insideV`, or `None` to clear.
    pub fn set_inside_v(&mut self, v: Option<Border>) {
        self.inside_v = v;
    }
    /// Set `w:tl2br`, or `None` to clear.
    pub fn set_tl2br(&mut self, v: Option<Border>) {
        self.tl2br = v;
    }
    /// Set `w:tr2bl`, or `None` to clear.
    pub fn set_tr2bl(&mut self, v: Option<Border>) {
        self.tr2bl = v;
    }
}

/// Table borders (`w_CT_TblBorders`), i.e. the per-side borders of a table.
/// All sides are optional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableBorders {
    /// `w:top`.
    top: Option<Border>,
    /// `w:start`.
    start: Option<Border>,
    /// `w:bottom`.
    bottom: Option<Border>,
    /// `w:end`.
    end: Option<Border>,
    /// `w:insideH`.
    inside_h: Option<Border>,
    /// `w:insideV`.
    inside_v: Option<Border>,
}

impl TableBorders {
    /// Create an empty set of table borders.
    pub fn new() -> Self {
        Self::default()
    }

    /// A symmetric solid border on every outer and inner side of the same style.
    pub fn all(style: ST_Border) -> Self {
        let b = Border::of_style(style);
        Self {
            top: Some(b.clone()),
            start: Some(b.clone()),
            bottom: Some(b.clone()),
            end: Some(b.clone()),
            inside_h: Some(b.clone()),
            inside_v: Some(b),
        }
    }

    /// `w:top`, if set.
    pub fn top(&self) -> Option<&Border> {
        self.top.as_ref()
    }
    /// `w:start`, if set.
    pub fn start(&self) -> Option<&Border> {
        self.start.as_ref()
    }
    /// `w:bottom`, if set.
    pub fn bottom(&self) -> Option<&Border> {
        self.bottom.as_ref()
    }
    /// `w:end`, if set.
    pub fn end(&self) -> Option<&Border> {
        self.end.as_ref()
    }
    /// `w:insideH`, if set.
    pub fn inside_h(&self) -> Option<&Border> {
        self.inside_h.as_ref()
    }
    /// `w:insideV`, if set.
    pub fn inside_v(&self) -> Option<&Border> {
        self.inside_v.as_ref()
    }

    /// Set `w:top`, or `None` to clear.
    pub fn set_top(&mut self, v: Option<Border>) {
        self.top = v;
    }
    /// Set `w:start`, or `None` to clear.
    pub fn set_start(&mut self, v: Option<Border>) {
        self.start = v;
    }
    /// Set `w:bottom`, or `None` to clear.
    pub fn set_bottom(&mut self, v: Option<Border>) {
        self.bottom = v;
    }
    /// Set `w:end`, or `None` to clear.
    pub fn set_end(&mut self, v: Option<Border>) {
        self.end = v;
    }
    /// Set `w:insideH`, or `None` to clear.
    pub fn set_inside_h(&mut self, v: Option<Border>) {
        self.inside_h = v;
    }
    /// Set `w:insideV`, or `None` to clear.
    pub fn set_inside_v(&mut self, v: Option<Border>) {
        self.inside_v = v;
    }
}

/// Cell margins — shared by a cell (`w:tcMar`, `w_CT_TcMar`) and by the table
/// as a whole (`w:tblCellMar`, `w_CT_TblCellMar`).
///
/// Both `w_CT_TcMar` and `w_CT_TblCellMar` are the same shape (a sequence of
/// up to four optional `w_CT_TblWidth` elements: `top`, `start`, `bottom`,
/// `end`), so a single type serves both uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CellMargins {
    /// `w:top`.
    top: Option<TblWidth>,
    /// `w:start`.
    start: Option<TblWidth>,
    /// `w:bottom`.
    bottom: Option<TblWidth>,
    /// `w:end`.
    end: Option<TblWidth>,
}

impl CellMargins {
    /// Create an empty set of cell margins.
    pub fn new() -> Self {
        Self::default()
    }

    /// A symmetric margin of the given width on every side.
    pub fn all(v: TblWidth) -> Self {
        Self {
            top: Some(v.clone()),
            start: Some(v.clone()),
            bottom: Some(v.clone()),
            end: Some(v),
        }
    }

    /// `w:top`, if set.
    pub fn top(&self) -> Option<&TblWidth> {
        self.top.as_ref()
    }
    /// `w:start`, if set.
    pub fn start(&self) -> Option<&TblWidth> {
        self.start.as_ref()
    }
    /// `w:bottom`, if set.
    pub fn bottom(&self) -> Option<&TblWidth> {
        self.bottom.as_ref()
    }
    /// `w:end`, if set.
    pub fn end(&self) -> Option<&TblWidth> {
        self.end.as_ref()
    }

    /// Set `w:top`, or `None` to clear.
    pub fn set_top(&mut self, v: Option<TblWidth>) {
        self.top = v;
    }
    /// Set `w:start`, or `None` to clear.
    pub fn set_start(&mut self, v: Option<TblWidth>) {
        self.start = v;
    }
    /// Set `w:bottom`, or `None` to clear.
    pub fn set_bottom(&mut self, v: Option<TblWidth>) {
        self.bottom = v;
    }
    /// Set `w:end`, or `None` to clear.
    pub fn set_end(&mut self, v: Option<TblWidth>) {
        self.end = v;
    }
}

impl CellMargins {
    fn append(m: &CellMargins, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        // `w_CT_TcMar` / `w_CT_TblCellMar`: emit in declaration order.
        let sides: [(&str, Option<&TblWidth>); 4] = [
            ("top", m.top.as_ref()),
            ("start", m.start.as_ref()),
            ("bottom", m.bottom.as_ref()),
            ("end", m.end.as_ref()),
        ];
        for (name, v) in sides {
            if let Some(w) = v {
                append_tbl_width_el(doc, &format!("w:{name}"), w, el, ns);
            }
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        // Accept both `tcMar` (a `w:tc` child) and `tblCellMar` (a
        // `w:tblPr` child); they are structurally identical.
        let local = el.local_name();
        if local.as_ref() != "tcMar" && local.as_ref() != "tblCellMar" {
            return Err(unsupported(format!(
                "expected w:tcMar or w:tblCellMar but got <{}>",
                local.as_ref()
            )));
        }
        Ok(Self {
            top: read_width_child(el, expected_ns, "top").transpose()?,
            start: read_width_child(el, expected_ns, "start").transpose()?,
            bottom: read_width_child(el, expected_ns, "bottom").transpose()?,
            end: read_width_child(el, expected_ns, "end").transpose()?,
        })
    }
}

/// Cell-style conflict flags (`w_CT_Cnf`, used by `w:cnfStyle`).
///
/// Each flag is an on/off attribute (all optional). In addition to the single
/// row/column/band flags there are four corner flags (e.g.
/// `firstRowFirstColumn`) that describe the overlap of two bands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CnfStyle {
    /// `w:firstRow`.
    first_row: Option<ST_OnOff>,
    /// `w:lastRow`.
    last_row: Option<ST_OnOff>,
    /// `w:firstColumn`.
    first_column: Option<ST_OnOff>,
    /// `w:lastColumn`.
    last_column: Option<ST_OnOff>,
    /// `w:oddVBand`.
    odd_v_band: Option<ST_OnOff>,
    /// `w:evenVBand`.
    even_v_band: Option<ST_OnOff>,
    /// `w:oddHBand`.
    odd_h_band: Option<ST_OnOff>,
    /// `w:evenHBand`.
    even_h_band: Option<ST_OnOff>,
    /// `w:firstRowFirstColumn`.
    first_row_first_column: Option<ST_OnOff>,
    /// `w:firstRowLastColumn`.
    first_row_last_column: Option<ST_OnOff>,
    /// `w:lastRowFirstColumn`.
    last_row_first_column: Option<ST_OnOff>,
    /// `w:lastRowLastColumn`.
    last_row_last_column: Option<ST_OnOff>,
}

impl CnfStyle {
    /// Create an empty set of conflict flags.
    pub fn new() -> Self {
        Self::default()
    }

    /// `w:firstRow`, if set.
    pub fn first_row(&self) -> Option<ST_OnOff> {
        self.first_row
    }
    /// `w:lastRow`, if set.
    pub fn last_row(&self) -> Option<ST_OnOff> {
        self.last_row
    }
    /// `w:firstColumn`, if set.
    pub fn first_column(&self) -> Option<ST_OnOff> {
        self.first_column
    }
    /// `w:lastColumn`, if set.
    pub fn last_column(&self) -> Option<ST_OnOff> {
        self.last_column
    }
    /// `w:oddVBand`, if set.
    pub fn odd_v_band(&self) -> Option<ST_OnOff> {
        self.odd_v_band
    }
    /// `w:evenVBand`, if set.
    pub fn even_v_band(&self) -> Option<ST_OnOff> {
        self.even_v_band
    }
    /// `w:oddHBand`, if set.
    pub fn odd_h_band(&self) -> Option<ST_OnOff> {
        self.odd_h_band
    }
    /// `w:evenHBand`, if set.
    pub fn even_h_band(&self) -> Option<ST_OnOff> {
        self.even_h_band
    }
    /// `w:firstRowFirstColumn`, if set.
    pub fn first_row_first_column(&self) -> Option<ST_OnOff> {
        self.first_row_first_column
    }
    /// `w:firstRowLastColumn`, if set.
    pub fn first_row_last_column(&self) -> Option<ST_OnOff> {
        self.first_row_last_column
    }
    /// `w:lastRowFirstColumn`, if set.
    pub fn last_row_first_column(&self) -> Option<ST_OnOff> {
        self.last_row_first_column
    }
    /// `w:lastRowLastColumn`, if set.
    pub fn last_row_last_column(&self) -> Option<ST_OnOff> {
        self.last_row_last_column
    }

    /// Set `w:firstRow`, or `None` to clear.
    pub fn set_first_row(&mut self, v: Option<ST_OnOff>) {
        self.first_row = v;
    }
    /// Set `w:lastRow`, or `None` to clear.
    pub fn set_last_row(&mut self, v: Option<ST_OnOff>) {
        self.last_row = v;
    }
    /// Set `w:firstColumn`, or `None` to clear.
    pub fn set_first_column(&mut self, v: Option<ST_OnOff>) {
        self.first_column = v;
    }
    /// Set `w:lastColumn`, or `None` to clear.
    pub fn set_last_column(&mut self, v: Option<ST_OnOff>) {
        self.last_column = v;
    }
    /// Set `w:oddVBand`, or `None` to clear.
    pub fn set_odd_v_band(&mut self, v: Option<ST_OnOff>) {
        self.odd_v_band = v;
    }
    /// Set `w:evenVBand`, or `None` to clear.
    pub fn set_even_v_band(&mut self, v: Option<ST_OnOff>) {
        self.even_v_band = v;
    }
    /// Set `w:oddHBand`, or `None` to clear.
    pub fn set_odd_h_band(&mut self, v: Option<ST_OnOff>) {
        self.odd_h_band = v;
    }
    /// Set `w:evenHBand`, or `None` to clear.
    pub fn set_even_h_band(&mut self, v: Option<ST_OnOff>) {
        self.even_h_band = v;
    }
    /// Set `w:firstRowFirstColumn`, or `None` to clear.
    pub fn set_first_row_first_column(&mut self, v: Option<ST_OnOff>) {
        self.first_row_first_column = v;
    }
    /// Set `w:firstRowLastColumn`, or `None` to clear.
    pub fn set_first_row_last_column(&mut self, v: Option<ST_OnOff>) {
        self.first_row_last_column = v;
    }
    /// Set `w:lastRowFirstColumn`, or `None` to clear.
    pub fn set_last_row_first_column(&mut self, v: Option<ST_OnOff>) {
        self.last_row_first_column = v;
    }
    /// Set `w:lastRowLastColumn`, or `None` to clear.
    pub fn set_last_row_last_column(&mut self, v: Option<ST_OnOff>) {
        self.last_row_last_column = v;
    }
}

impl CnfStyle {
    fn append(c: &CnfStyle, el: &mut XmlElement, ns: &str) {
        // `w_CT_Cnf`: attribute-only, so set on the `w:cnfStyle` element itself.
        let on: [(&str, Option<ST_OnOff>); 12] = [
            ("firstRow", c.first_row),
            ("lastRow", c.last_row),
            ("firstColumn", c.first_column),
            ("lastColumn", c.last_column),
            ("oddVBand", c.odd_v_band),
            ("evenVBand", c.even_v_band),
            ("oddHBand", c.odd_h_band),
            ("evenHBand", c.even_h_band),
            ("firstRowFirstColumn", c.first_row_first_column),
            ("firstRowLastColumn", c.first_row_last_column),
            ("lastRowFirstColumn", c.last_row_first_column),
            ("lastRowLastColumn", c.last_row_last_column),
        ];
        for (name, v) in on {
            if let Some(flag) = v {
                el.set_attribute(&format!("w:{name}"), Some(ns), Some(flag.format()))
                    .expect("w:cnfStyle attribute");
            }
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "cnfStyle" {
            return Err(unsupported(format!(
                "expected w:cnfStyle but got <{}>",
                el.local_name()
            )));
        }
        fn attr(el: &XmlElement, ns: &str, name: &str) -> Option<ST_OnOff> {
            el.attributes()
                .find(|a| {
                    a.local_name().as_ref() == name && a.namespace_name().as_deref() == Some(ns)
                })
                .and_then(|a| ST_OnOff::parse(&a.value()).ok())
        }
        Ok(Self {
            first_row: attr(el, expected_ns, "firstRow"),
            last_row: attr(el, expected_ns, "lastRow"),
            first_column: attr(el, expected_ns, "firstColumn"),
            last_column: attr(el, expected_ns, "lastColumn"),
            odd_v_band: attr(el, expected_ns, "oddVBand"),
            even_v_band: attr(el, expected_ns, "evenVBand"),
            odd_h_band: attr(el, expected_ns, "oddHBand"),
            even_h_band: attr(el, expected_ns, "evenHBand"),
            first_row_first_column: attr(el, expected_ns, "firstRowFirstColumn"),
            first_row_last_column: attr(el, expected_ns, "firstRowLastColumn"),
            last_row_first_column: attr(el, expected_ns, "lastRowFirstColumn"),
            last_row_last_column: attr(el, expected_ns, "lastRowLastColumn"),
        })
    }
}

/// Cell headers (`w_CT_Headers`), the list of named header bands that identify
/// a cell (`w:headers` -> `w:header+`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Headers {
    /// The header names, in declaration order (each `w:header`).
    headers: Vec<ST_String>,
}

impl Headers {
    /// Create an empty list of headers.
    pub fn new() -> Self {
        Self::default()
    }

    /// The header names, in declaration order.
    pub fn headers(&self) -> &[ST_String] {
        &self.headers
    }

    /// The header names, as a mutable slice.
    pub fn headers_mut(&mut self) -> &mut Vec<ST_String> {
        &mut self.headers
    }

    /// Append a header name.
    pub fn push(&mut self, name: impl Into<Box<str>>) {
        self.headers.push(ST_String::new(name));
    }
}

impl Headers {
    fn append(h: &Headers, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        for name in &h.headers {
            let mut e = doc
                .create_element("w:header", Some(ns.into()))
                .expect("w:header");
            e.set_attribute("w:val", Some(ns), Some(name.format()))
                .expect("w:header val");
            el.append_child(e).expect("append w:header");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "headers" {
            return Err(unsupported(format!(
                "expected w:headers but got <{}>",
                el.local_name()
            )));
        }
        let mut headers = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:headers>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "header" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:header requires w:val"))?;
                    headers.push(ST_String::new(v));
                    cursor = child.next_element_sibling();
                }
                _ => {
                    cursor = child.next_element_sibling();
                }
            }
        }
        Ok(Self { headers })
    }
}

// -- Section properties types ------------------------------------------------
//
// The section-properties types below model `w_CT_SectPrBase` and its
// sub-elements. They share the naming and access conventions used by the rest
// of the WordprocessingML types: each field is an `Option`, the getter method
// is named after the field (with underscores replaced by the type name), and
// the builder/appender methods are `build` and `append`.

/// Page size (`w_CT_PageSz`): `w:pgSz` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageSize {
    /// `w:w` — the width of the page.
    w: Option<ST_TwipsMeasure>,
    /// `w:h` — the height of the page.
    h: Option<ST_TwipsMeasure>,
    /// `w:orient` — the orientation of the page.
    orient: Option<ST_PageOrientation>,
    /// `w:code` — the paper code.
    code: Option<ST_DecimalNumber>,
}

impl PageSize {
    /// Create a `PageSize`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The width, if set.
    pub fn w(&self) -> Option<&ST_TwipsMeasure> {
        self.w.as_ref()
    }

    /// The height, if set.
    pub fn h(&self) -> Option<&ST_TwipsMeasure> {
        self.h.as_ref()
    }

    /// The orientation, if set.
    pub fn orient(&self) -> Option<ST_PageOrientation> {
        self.orient
    }

    /// The paper code, if set.
    pub fn code(&self) -> Option<ST_DecimalNumber> {
        self.code
    }

    /// Set the width.
    pub fn set_w(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.w = v.map(Into::into);
    }

    /// Set the height.
    pub fn set_h(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.h = v.map(Into::into);
    }

    /// Set the orientation.
    pub fn set_orient(&mut self, v: Option<ST_PageOrientation>) {
        self.orient = v;
    }

    /// Set the paper code.
    pub fn set_code(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.code = v.map(Into::into);
    }
}

impl PageSize {
    fn append(s: &PageSize, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &s.w {
            el.set_attribute("w:w", Some(ns), Some(v.format()))
                .expect("w:w");
        }
        if let Some(v) = &s.h {
            el.set_attribute("w:h", Some(ns), Some(v.format()))
                .expect("w:h");
        }
        if let Some(v) = s.orient {
            el.set_attribute("w:orient", Some(ns), Some(v.format()))
                .expect("w:orient");
        }
        if let Some(v) = s.code {
            let val = v.to_string();
            el.set_attribute("w:code", Some(ns), Some(&val))
                .expect("w:code");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let w = tbl_width_attr(el, expected_ns, "w")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let h = tbl_width_attr(el, expected_ns, "h")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let orient = tbl_width_attr(el, expected_ns, "orient")
            .map(|v| ST_PageOrientation::parse(&v))
            .transpose()?;
        let code = tbl_width_attr(el, expected_ns, "code")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        Ok(Self { w, h, orient, code })
    }
}

/// Page margins (`w_CT_PageMar`): `w:pgMar` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageMargins {
    /// `w:top` — the top margin.
    top: Option<ST_SignedTwipsMeasure>,
    /// `w:right` — the right margin.
    right: Option<ST_TwipsMeasure>,
    /// `w:bottom` — the bottom margin.
    bottom: Option<ST_SignedTwipsMeasure>,
    /// `w:left` — the left margin.
    left: Option<ST_TwipsMeasure>,
    /// `w:header` — the header distance from the page edge.
    header: Option<ST_TwipsMeasure>,
    /// `w:footer` — the footer distance from the page edge.
    footer: Option<ST_TwipsMeasure>,
    /// `w:gutter` — the gutter.
    gutter: Option<ST_TwipsMeasure>,
}

impl PageMargins {
    /// Create a `PageMargins`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The top margin, if set.
    pub fn top(&self) -> Option<&ST_SignedTwipsMeasure> {
        self.top.as_ref()
    }

    /// The right margin, if set.
    pub fn right(&self) -> Option<&ST_TwipsMeasure> {
        self.right.as_ref()
    }

    /// The bottom margin, if set.
    pub fn bottom(&self) -> Option<&ST_SignedTwipsMeasure> {
        self.bottom.as_ref()
    }

    /// The left margin, if set.
    pub fn left(&self) -> Option<&ST_TwipsMeasure> {
        self.left.as_ref()
    }

    /// The header distance, if set.
    pub fn header(&self) -> Option<&ST_TwipsMeasure> {
        self.header.as_ref()
    }

    /// The footer distance, if set.
    pub fn footer(&self) -> Option<&ST_TwipsMeasure> {
        self.footer.as_ref()
    }

    /// The gutter, if set.
    pub fn gutter(&self) -> Option<&ST_TwipsMeasure> {
        self.gutter.as_ref()
    }

    /// Set the top margin.
    pub fn set_top(&mut self, v: Option<impl Into<ST_SignedTwipsMeasure>>) {
        self.top = v.map(Into::into);
    }

    /// Set the right margin.
    pub fn set_right(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.right = v.map(Into::into);
    }

    /// Set the bottom margin.
    pub fn set_bottom(&mut self, v: Option<impl Into<ST_SignedTwipsMeasure>>) {
        self.bottom = v.map(Into::into);
    }

    /// Set the left margin.
    pub fn set_left(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.left = v.map(Into::into);
    }

    /// Set the header distance.
    pub fn set_header(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.header = v.map(Into::into);
    }

    /// Set the footer distance.
    pub fn set_footer(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.footer = v.map(Into::into);
    }

    /// Set the gutter.
    pub fn set_gutter(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.gutter = v.map(Into::into);
    }
}

impl PageMargins {
    fn append(s: &PageMargins, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &s.top {
            el.set_attribute("w:top", Some(ns), Some(v.format()))
                .expect("w:top");
        }
        if let Some(v) = &s.right {
            el.set_attribute("w:right", Some(ns), Some(v.format()))
                .expect("w:right");
        }
        if let Some(v) = &s.bottom {
            el.set_attribute("w:bottom", Some(ns), Some(v.format()))
                .expect("w:bottom");
        }
        if let Some(v) = &s.left {
            el.set_attribute("w:left", Some(ns), Some(v.format()))
                .expect("w:left");
        }
        if let Some(v) = &s.header {
            el.set_attribute("w:header", Some(ns), Some(v.format()))
                .expect("w:header");
        }
        if let Some(v) = &s.footer {
            el.set_attribute("w:footer", Some(ns), Some(v.format()))
                .expect("w:footer");
        }
        if let Some(v) = &s.gutter {
            el.set_attribute("w:gutter", Some(ns), Some(v.format()))
                .expect("w:gutter");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let top = tbl_width_attr(el, expected_ns, "top")
            .map(|v| ST_SignedTwipsMeasure::parse(&v))
            .transpose()?;
        let right = tbl_width_attr(el, expected_ns, "right")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let bottom = tbl_width_attr(el, expected_ns, "bottom")
            .map(|v| ST_SignedTwipsMeasure::parse(&v))
            .transpose()?;
        let left = tbl_width_attr(el, expected_ns, "left")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let header = tbl_width_attr(el, expected_ns, "header")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let footer = tbl_width_attr(el, expected_ns, "footer")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let gutter = tbl_width_attr(el, expected_ns, "gutter")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        Ok(Self {
            top,
            right,
            bottom,
            left,
            header,
            footer,
            gutter,
        })
    }
}

/// Paper source (`w_CT_PaperSource`): `w:paperSrc` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaperSource {
    /// `w:first` — the paper source for the first page.
    first: Option<ST_DecimalNumber>,
    /// `w:other` — the paper source for the other pages.
    other: Option<ST_DecimalNumber>,
}

impl PaperSource {
    /// Create a `PaperSource`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The paper source for the first page, if set.
    pub fn first(&self) -> Option<ST_DecimalNumber> {
        self.first
    }

    /// The paper source for the other pages, if set.
    pub fn other(&self) -> Option<ST_DecimalNumber> {
        self.other
    }

    /// Set the paper source for the first page.
    pub fn set_first(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.first = v.map(Into::into);
    }

    /// Set the paper source for the other pages.
    pub fn set_other(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.other = v.map(Into::into);
    }
}

impl PaperSource {
    fn append(s: &PaperSource, el: &mut XmlElement, ns: &str) {
        if let Some(v) = s.first {
            let val = v.to_string();
            el.set_attribute("w:first", Some(ns), Some(&val))
                .expect("w:first");
        }
        if let Some(v) = s.other {
            let val = v.to_string();
            el.set_attribute("w:other", Some(ns), Some(&val))
                .expect("w:other");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let first = tbl_width_attr(el, expected_ns, "first")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let other = tbl_width_attr(el, expected_ns, "other")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        Ok(Self { first, other })
    }
}

/// Page borders (`w_CT_PageBorders`): `w:pgBorders` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageBorders {
    /// `w:zOrder` — the z-order of the page border.
    z_order: Option<ST_PageBorderZOrder>,
    /// `w:display` — the pages on which the border is drawn.
    display: Option<ST_PageBorderDisplay>,
    /// `w:offsetFrom` — the reference frame for the border.
    offset_from: Option<ST_PageBorderOffset>,
    /// `w:top` — the top edge border.
    top: Option<Border>,
    /// `w:left` — the left edge border.
    left: Option<Border>,
    /// `w:bottom` — the bottom edge border.
    bottom: Option<Border>,
    /// `w:right` — the right edge border.
    right: Option<Border>,
}

impl PageBorders {
    /// Create a `PageBorders`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The z-order, if set.
    pub fn z_order(&self) -> Option<ST_PageBorderZOrder> {
        self.z_order
    }

    /// The display setting, if set.
    pub fn display(&self) -> Option<ST_PageBorderDisplay> {
        self.display
    }

    /// The offset reference frame, if set.
    pub fn offset_from(&self) -> Option<ST_PageBorderOffset> {
        self.offset_from
    }

    /// The top border, if set.
    pub fn top(&self) -> Option<&Border> {
        self.top.as_ref()
    }

    /// The left border, if set.
    pub fn left(&self) -> Option<&Border> {
        self.left.as_ref()
    }

    /// The bottom border, if set.
    pub fn bottom(&self) -> Option<&Border> {
        self.bottom.as_ref()
    }

    /// The right border, if set.
    pub fn right(&self) -> Option<&Border> {
        self.right.as_ref()
    }

    /// Set the z-order.
    pub fn set_z_order(&mut self, v: Option<ST_PageBorderZOrder>) {
        self.z_order = v;
    }

    /// Set the display setting.
    pub fn set_display(&mut self, v: Option<ST_PageBorderDisplay>) {
        self.display = v;
    }

    /// Set the offset reference frame.
    pub fn set_offset_from(&mut self, v: Option<ST_PageBorderOffset>) {
        self.offset_from = v;
    }

    /// Set the top border.
    pub fn set_top(&mut self, v: Option<Border>) {
        self.top = v;
    }

    /// Set the left border.
    pub fn set_left(&mut self, v: Option<Border>) {
        self.left = v;
    }

    /// Set the bottom border.
    pub fn set_bottom(&mut self, v: Option<Border>) {
        self.bottom = v;
    }

    /// Set the right border.
    pub fn set_right(&mut self, v: Option<Border>) {
        self.right = v;
    }
}

impl PageBorders {
    fn append(b: &PageBorders, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = b.z_order {
            el.set_attribute("w:zOrder", Some(ns), Some(v.format()))
                .expect("w:zOrder");
        }
        if let Some(v) = b.display {
            el.set_attribute("w:display", Some(ns), Some(v.format()))
                .expect("w:display");
        }
        if let Some(v) = b.offset_from {
            el.set_attribute("w:offsetFrom", Some(ns), Some(v.format()))
                .expect("w:offsetFrom");
        }
        let sides: [(&str, Option<&Border>); 4] = [
            ("top", b.top.as_ref()),
            ("left", b.left.as_ref()),
            ("bottom", b.bottom.as_ref()),
            ("right", b.right.as_ref()),
        ];
        for (name, v) in sides {
            if let Some(border) = v {
                let mut e = doc
                    .create_element(format!("w:{name}"), Some(ns.into()))
                    .expect("page border child");
                Border::append(border, &mut e, ns);
                el.append_child(e).expect("append child");
            }
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let z_order = tbl_width_attr(el, expected_ns, "zOrder")
            .map(|v| ST_PageBorderZOrder::parse(&v))
            .transpose()?;
        let display = tbl_width_attr(el, expected_ns, "display")
            .map(|v| ST_PageBorderDisplay::parse(&v))
            .transpose()?;
        let offset_from = tbl_width_attr(el, expected_ns, "offsetFrom")
            .map(|v| ST_PageBorderOffset::parse(&v))
            .transpose()?;
        Ok(Self {
            z_order,
            display,
            offset_from,
            top: read_border_child(el, expected_ns, "top").transpose()?,
            left: read_border_child(el, expected_ns, "left").transpose()?,
            bottom: read_border_child(el, expected_ns, "bottom").transpose()?,
            right: read_border_child(el, expected_ns, "right").transpose()?,
        })
    }
}

/// A single column definition within `w:cols` (`w_CT_Column`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Column {
    /// `w:w` — the column width.
    w: Option<ST_TwipsMeasure>,
    /// `w:space` — the spacing to the next column.
    space: Option<ST_TwipsMeasure>,
}

impl Column {
    /// Create a column with the given width.
    pub fn with_width(w: impl Into<ST_TwipsMeasure>) -> Self {
        Self {
            w: Some(w.into()),
            space: None,
        }
    }

    /// The column width, if set.
    pub fn w(&self) -> Option<&ST_TwipsMeasure> {
        self.w.as_ref()
    }

    /// The spacing to the next column, if set.
    pub fn space(&self) -> Option<&ST_TwipsMeasure> {
        self.space.as_ref()
    }

    /// Set the column width.
    pub fn set_w(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.w = v.map(Into::into);
    }

    /// Set the spacing to the next column.
    pub fn set_space(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.space = v.map(Into::into);
    }
}

impl Column {
    fn append(c: &Column, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &c.w {
            el.set_attribute("w:w", Some(ns), Some(v.format()))
                .expect("w:w");
        }
        if let Some(v) = &c.space {
            el.set_attribute("w:space", Some(ns), Some(v.format()))
                .expect("w:space");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let w = tbl_width_attr(el, expected_ns, "w")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let space = tbl_width_attr(el, expected_ns, "space")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        Ok(Self { w, space })
    }
}

/// Columns (`w_CT_Columns`): `w:cols` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Columns {
    /// `w:equalWidth` — true when all columns have the same width.
    equal_width: Option<ST_OnOff>,
    /// `w:space` — the spacing between columns (default 720 twips).
    space: Option<ST_TwipsMeasure>,
    /// `w:num` — the approximate number of columns (default 1).
    num: Option<ST_DecimalNumber>,
    /// `w:sep` — true when the columns are separated by a line.
    sep: Option<ST_OnOff>,
    /// `w:col` — the individual column definitions, in order.
    cols: Vec<Column>,
}

impl Columns {
    /// Create a `Columns`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The equalWidth flag, if set.
    pub fn equal_width(&self) -> Option<ST_OnOff> {
        self.equal_width
    }

    /// The column spacing, if set.
    pub fn space(&self) -> Option<&ST_TwipsMeasure> {
        self.space.as_ref()
    }

    /// The approximate number of columns, if set.
    pub fn num(&self) -> Option<ST_DecimalNumber> {
        self.num
    }

    /// The sep flag, if set.
    pub fn sep(&self) -> Option<ST_OnOff> {
        self.sep
    }

    /// The column definitions, in order.
    pub fn cols(&self) -> &[Column] {
        &self.cols
    }

    /// The column definitions, as a mutable slice.
    pub fn cols_mut(&mut self) -> &mut Vec<Column> {
        &mut self.cols
    }

    /// Append a column definition.
    pub fn push_col(&mut self, c: Column) {
        self.cols.push(c);
    }

    /// Set the equalWidth flag.
    pub fn set_equal_width(&mut self, v: Option<ST_OnOff>) {
        self.equal_width = v;
    }

    /// Set the column spacing.
    pub fn set_space(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.space = v.map(Into::into);
    }

    /// Set the approximate number of columns.
    pub fn set_num(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.num = v.map(Into::into);
    }

    /// Set the sep flag.
    pub fn set_sep(&mut self, v: Option<ST_OnOff>) {
        self.sep = v;
    }
}

impl Columns {
    fn append(c: &Columns, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = c.equal_width {
            el.set_attribute("w:equalWidth", Some(ns), Some(v.format()))
                .expect("w:equalWidth");
        }
        if let Some(v) = &c.space {
            el.set_attribute("w:space", Some(ns), Some(v.format()))
                .expect("w:space");
        }
        if let Some(v) = c.num {
            let val = v.to_string();
            el.set_attribute("w:num", Some(ns), Some(&val))
                .expect("w:num");
        }
        if let Some(v) = c.sep {
            el.set_attribute("w:sep", Some(ns), Some(v.format()))
                .expect("w:sep");
        }
        for col in &c.cols {
            let mut e = doc.create_element("w:col", Some(ns.into())).expect("w:col");
            Column::append(col, &mut e, ns);
            el.append_child(e).expect("append w:col");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let equal_width = tbl_width_attr(el, expected_ns, "equalWidth")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let space = tbl_width_attr(el, expected_ns, "space")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let num = tbl_width_attr(el, expected_ns, "num")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let sep = tbl_width_attr(el, expected_ns, "sep")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let mut cols = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:cols>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "col" => {
                    cols.push(Column::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "col element <{other}> is not supported"
                    )));
                }
            }
        }
        Ok(Self {
            equal_width,
            space,
            num,
            sep,
            cols,
        })
    }
}

/// Line-numbering properties (`w_CT_LineNumber`): `w:lnNumType` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineNumberType {
    /// `w:countBy` — number of lines between line numbers.
    count_by: Option<ST_DecimalNumber>,
    /// `w:start` — the starting line number.
    start: Option<ST_DecimalNumber>,
    /// `w:distance` — the distance from the line of text (twips).
    distance: Option<ST_TwipsMeasure>,
    /// `w:restart` — when line numbering restarts.
    restart: Option<ST_LineNumberRestart>,
}

impl LineNumberType {
    /// Create a `LineNumberType`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The number of lines between line numbers, if set.
    pub fn count_by(&self) -> Option<ST_DecimalNumber> {
        self.count_by
    }

    /// The starting line number, if set.
    pub fn start(&self) -> Option<ST_DecimalNumber> {
        self.start
    }

    /// The distance from the line of text, if set.
    pub fn distance(&self) -> Option<&ST_TwipsMeasure> {
        self.distance.as_ref()
    }

    /// The restart rule, if set.
    pub fn restart(&self) -> Option<ST_LineNumberRestart> {
        self.restart
    }

    /// Set the number of lines between line numbers.
    pub fn set_count_by(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.count_by = v.map(Into::into);
    }

    /// Set the starting line number.
    pub fn set_start(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.start = v.map(Into::into);
    }

    /// Set the distance from the line of text.
    pub fn set_distance(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.distance = v.map(Into::into);
    }

    /// Set the restart rule.
    pub fn set_restart(&mut self, v: Option<ST_LineNumberRestart>) {
        self.restart = v;
    }
}

impl LineNumberType {
    fn append(s: &LineNumberType, el: &mut XmlElement, ns: &str) {
        if let Some(v) = s.count_by {
            let val = v.to_string();
            el.set_attribute("w:countBy", Some(ns), Some(&val))
                .expect("w:countBy");
        }
        if let Some(v) = s.start {
            let val = v.to_string();
            el.set_attribute("w:start", Some(ns), Some(&val))
                .expect("w:start");
        }
        if let Some(v) = &s.distance {
            el.set_attribute("w:distance", Some(ns), Some(v.format()))
                .expect("w:distance");
        }
        if let Some(v) = s.restart {
            el.set_attribute("w:restart", Some(ns), Some(v.format()))
                .expect("w:restart");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let count_by = tbl_width_attr(el, expected_ns, "countBy")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let start = tbl_width_attr(el, expected_ns, "start")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let distance = tbl_width_attr(el, expected_ns, "distance")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let restart = tbl_width_attr(el, expected_ns, "restart")
            .map(|v| ST_LineNumberRestart::parse(&v))
            .transpose()?;
        Ok(Self {
            count_by,
            start,
            distance,
            restart,
        })
    }
}

/// Page-numbering properties (`w_CT_PageNumber`): `w:pgNumType` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageNumberType {
    /// `w:fmt` — the number format.
    fmt: Option<ST_NumberFormat>,
    /// `w:start` — the starting page number.
    start: Option<ST_DecimalNumber>,
    /// `w:chapStyle` — the chapter number style.
    chap_style: Option<ST_DecimalNumber>,
    /// `w:chapSep` — the chapter separator.
    chap_sep: Option<ST_ChapterSep>,
}

impl PageNumberType {
    /// Create a `PageNumberType`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The number format, if set.
    pub fn fmt(&self) -> Option<&ST_NumberFormat> {
        self.fmt.as_ref()
    }

    /// The starting page number, if set.
    pub fn start(&self) -> Option<ST_DecimalNumber> {
        self.start
    }

    /// The chapter number style, if set.
    pub fn chap_style(&self) -> Option<ST_DecimalNumber> {
        self.chap_style
    }

    /// The chapter separator, if set.
    pub fn chap_sep(&self) -> Option<ST_ChapterSep> {
        self.chap_sep
    }

    /// Set the number format.
    pub fn set_fmt(&mut self, v: Option<impl Into<ST_NumberFormat>>) {
        self.fmt = v.map(Into::into);
    }

    /// Set the starting page number.
    pub fn set_start(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.start = v.map(Into::into);
    }

    /// Set the chapter number style.
    pub fn set_chap_style(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.chap_style = v.map(Into::into);
    }

    /// Set the chapter separator.
    pub fn set_chap_sep(&mut self, v: Option<ST_ChapterSep>) {
        self.chap_sep = v;
    }
}

impl PageNumberType {
    fn append(s: &PageNumberType, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &s.fmt {
            el.set_attribute("w:fmt", Some(ns), Some(v.format()))
                .expect("w:fmt");
        }
        if let Some(v) = s.start {
            let val = v.to_string();
            el.set_attribute("w:start", Some(ns), Some(&val))
                .expect("w:start");
        }
        if let Some(v) = s.chap_style {
            let val = v.to_string();
            el.set_attribute("w:chapStyle", Some(ns), Some(&val))
                .expect("w:chapStyle");
        }
        if let Some(v) = s.chap_sep {
            el.set_attribute("w:chapSep", Some(ns), Some(v.format()))
                .expect("w:chapSep");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let fmt = tbl_width_attr(el, expected_ns, "fmt").map(ST_NumberFormat::new);
        let start = tbl_width_attr(el, expected_ns, "start")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let chap_style = tbl_width_attr(el, expected_ns, "chapStyle")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let chap_sep = tbl_width_attr(el, expected_ns, "chapSep")
            .map(|v| ST_ChapterSep::parse(&v))
            .transpose()?;
        Ok(Self {
            fmt,
            start,
            chap_style,
            chap_sep,
        })
    }
}

/// Document content grid (`w_CT_DocGrid`): `w:docGrid` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocGrid {
    /// `w:type` — the content grid type.
    grid_type: Option<ST_DocGrid>,
    /// `w:linePitch` — the line pitch (twips).
    line_pitch: Option<ST_DecimalNumber>,
    /// `w:charSpace` — the character space (twips).
    char_space: Option<ST_DecimalNumber>,
}

impl DocGrid {
    /// Create a `DocGrid`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The content grid type, if set.
    pub fn grid_type(&self) -> Option<ST_DocGrid> {
        self.grid_type
    }

    /// The line pitch, if set.
    pub fn line_pitch(&self) -> Option<ST_DecimalNumber> {
        self.line_pitch
    }

    /// The character space, if set.
    pub fn char_space(&self) -> Option<ST_DecimalNumber> {
        self.char_space
    }

    /// Set the content grid type.
    pub fn set_grid_type(&mut self, v: Option<ST_DocGrid>) {
        self.grid_type = v;
    }

    /// Set the line pitch.
    pub fn set_line_pitch(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.line_pitch = v.map(Into::into);
    }

    /// Set the character space.
    pub fn set_char_space(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.char_space = v.map(Into::into);
    }
}

impl DocGrid {
    fn append(s: &DocGrid, el: &mut XmlElement, ns: &str) {
        if let Some(v) = s.grid_type {
            el.set_attribute("w:type", Some(ns), Some(v.format()))
                .expect("w:type");
        }
        if let Some(v) = s.line_pitch {
            let val = v.to_string();
            el.set_attribute("w:linePitch", Some(ns), Some(&val))
                .expect("w:linePitch");
        }
        if let Some(v) = s.char_space {
            let val = v.to_string();
            el.set_attribute("w:charSpace", Some(ns), Some(&val))
                .expect("w:charSpace");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let grid_type = tbl_width_attr(el, expected_ns, "type")
            .map(|v| ST_DocGrid::parse(&v))
            .transpose()?;
        let line_pitch = tbl_width_attr(el, expected_ns, "linePitch")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let char_space = tbl_width_attr(el, expected_ns, "charSpace")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        Ok(Self {
            grid_type,
            line_pitch,
            char_space,
        })
    }
}

/// Footnote number position within the paragraph
/// (`w_CT_FtnEdnPos`, used by `w_CT_FtnProps.pos` and `w_CT_EdnProps.pos`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FtnEdnPos {
    /// `bottom` — the footnote/endnote number appears at the bottom of the
    /// page (the default).
    Bottom,
    /// `side` — it appears in the margin alongside the text.
    Side,
}

impl FtnEdnPos {
    /// Parse a footnote/endnote position value.
    pub fn parse(s: &str) -> Result<Self, OOXMLPartError> {
        use FtnEdnPos::*;
        Ok(match s.trim() {
            "bottom" => Bottom,
            "side" => Side,
            other => return Err(OOXMLPartError::SimpleType(other.to_string())),
        })
    }

    /// The canonical literal form.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bottom => "bottom",
            Self::Side => "side",
        }
    }
}

/// Footnote or endnote properties (`w_CT_FtnProps` / `w_CT_EdnProps`):
/// `w:footnotePr` / `w:endnotePr` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FtnEdnProps {
    /// `w:pos` — the position of the footnote/endnote numbers.
    pos: Option<FtnEdnPos>,
    /// `w:numFmt` — the number format.
    num_fmt: Option<ST_NumberFormat>,
    /// `w:numStart` — the starting number for the section.
    num_start: Option<ST_DecimalNumber>,
    /// `w:numRestart` — when the numbering restarts.
    num_restart: Option<ST_LineNumberRestart>,
}

impl FtnEdnProps {
    /// Create a `FtnEdnProps`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The position of the footnote/endnote numbers, if set.
    pub fn pos(&self) -> Option<FtnEdnPos> {
        self.pos
    }

    /// The number format, if set.
    pub fn num_fmt(&self) -> Option<&ST_NumberFormat> {
        self.num_fmt.as_ref()
    }

    /// The starting number, if set.
    pub fn num_start(&self) -> Option<ST_DecimalNumber> {
        self.num_start
    }

    /// When the numbering restarts, if set.
    pub fn num_restart(&self) -> Option<ST_LineNumberRestart> {
        self.num_restart
    }

    /// Set the position of the numbers.
    pub fn set_pos(&mut self, v: Option<FtnEdnPos>) {
        self.pos = v;
    }

    /// Set the number format.
    pub fn set_num_fmt(&mut self, v: Option<impl Into<ST_NumberFormat>>) {
        self.num_fmt = v.map(Into::into);
    }

    /// Set the starting number.
    pub fn set_num_start(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.num_start = v.map(Into::into);
    }

    /// Set when the numbering restarts.
    pub fn set_num_restart(&mut self, v: Option<ST_LineNumberRestart>) {
        self.num_restart = v;
    }
}

impl FtnEdnProps {
    fn append(p: &FtnEdnProps, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = p.pos {
            let mut e = doc.create_element("w:pos", Some(ns.into())).expect("w:pos");
            e.set_attribute("w:val", Some(ns), Some(v.as_str()))
                .expect("w:val");
            el.append_child(e).expect("append w:pos");
        }
        if let Some(v) = &p.num_fmt {
            let mut e = doc
                .create_element("w:numFmt", Some(ns.into()))
                .expect("w:numFmt");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:numFmt");
        }
        if let Some(v) = p.num_start {
            let val = v.to_string();
            let mut e = doc
                .create_element("w:numStart", Some(ns.into()))
                .expect("w:numStart");
            e.set_attribute("w:val", Some(ns), Some(&val))
                .expect("w:val");
            el.append_child(e).expect("append w:numStart");
        }
        if let Some(v) = p.num_restart {
            let mut e = doc
                .create_element("w:numRestart", Some(ns.into()))
                .expect("w:numRestart");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:numRestart");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut pos = None;
        let mut num_fmt = None;
        let mut num_start = None;
        let mut num_restart = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:footnotePr>/<w:endnotePr>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "pos" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:pos requires w:val"))?;
                    pos = Some(FtnEdnPos::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "numFmt" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:numFmt requires w:val"))?;
                    num_fmt = Some(ST_NumberFormat::new(v));
                    cursor = child.next_element_sibling();
                }
                "numStart" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:numStart requires w:val"))?;
                    num_start = Some(ST_DecimalNumber::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "numRestart" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:numRestart requires w:val"))?;
                    num_restart = Some(ST_LineNumberRestart::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                _ => {
                    cursor = child.next_element_sibling();
                }
            }
        }
        Ok(Self {
            pos,
            num_fmt,
            num_start,
            num_restart,
        })
    }
}

/// Section properties (`w_CT_SectPr`): `w:sectPr` element.
///
/// The schema orders the members as: `w_EG_HdrFtrReferences*`, then
/// `w_EG_SectPrContents?`, then `w:sectPrChange?`. Only the content group is
/// modelled; `w:sectPrChange`, `w:headerReference`/`w:footerReference`,
/// `w:textDirection` (inside the section, not a cell), and `w:bidi` are not
/// modelled (accepted and skipped when parsing).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SectionProperties {
    /// `w:headerReference*` — the header references for the section.
    header_references: Vec<HeaderFooterReference>,
    /// `w:footerReference*` — the footer references for the section.
    footer_references: Vec<HeaderFooterReference>,
    /// `w:footnotePr` — the footnote properties for the section.
    footnote_pr: Option<FtnEdnProps>,
    /// `w:endnotePr` — the endnote properties for the section.
    endnote_pr: Option<FtnEdnProps>,
    /// `w:type` — the type of section break.
    sect_type: Option<ST_SectionMark>,
    /// `w:pgSz` — the page size.
    pg_sz: Option<PageSize>,
    /// `w:pgMar` — the page margins.
    pg_mar: Option<PageMargins>,
    /// `w:paperSrc` — the paper source.
    paper_src: Option<PaperSource>,
    /// `w:pgBorders` — the page borders.
    pg_borders: Option<PageBorders>,
    /// `w:lnNumType` — the line-numbering properties.
    ln_num_type: Option<LineNumberType>,
    /// `w:pgNumType` — the page-numbering properties.
    pg_num_type: Option<PageNumberType>,
    /// `w:cols` — the column definitions.
    cols: Option<Columns>,
    /// `w:formProt` — true when the form is protected.
    form_prot: Option<ST_OnOff>,
    /// `w:vAlign` — the vertical alignment of the section.
    v_align: Option<ST_VerticalJc>,
    /// `w:noEndnote` — true when the section has no endnote.
    no_endnote: Option<ST_OnOff>,
    /// `w:titlePg` — true when the first page has a title-page header/footer.
    title_pg: Option<ST_OnOff>,
    /// `w:docGrid` — the content grid properties.
    doc_grid: Option<DocGrid>,
    /// `w:sectPrChange` — the tracked change to the section properties.
    sectpr_change: Option<TrackedChange>,
}

impl SectionProperties {
    /// Create a `SectionProperties`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The header references for the section, in declaration order.
    pub fn header_references(&self) -> &[HeaderFooterReference] {
        &self.header_references
    }

    /// The header references, as a mutable slice.
    pub fn header_references_mut(&mut self) -> &mut Vec<HeaderFooterReference> {
        &mut self.header_references
    }

    /// Append a header reference.
    pub fn push_header_reference(&mut self, r: HeaderFooterReference) {
        self.header_references.push(r);
    }

    /// The footer references for the section, in declaration order.
    pub fn footer_references(&self) -> &[HeaderFooterReference] {
        &self.footer_references
    }

    /// The footer references, as a mutable slice.
    pub fn footer_references_mut(&mut self) -> &mut Vec<HeaderFooterReference> {
        &mut self.footer_references
    }

    /// Append a footer reference.
    pub fn push_footer_reference(&mut self, r: HeaderFooterReference) {
        self.footer_references.push(r);
    }

    /// The footnote properties, if set.
    pub fn footnote_pr(&self) -> Option<&FtnEdnProps> {
        self.footnote_pr.as_ref()
    }

    /// The endnote properties, if set.
    pub fn endnote_pr(&self) -> Option<&FtnEdnProps> {
        self.endnote_pr.as_ref()
    }

    /// The type of section break, if set.
    pub fn sect_type(&self) -> Option<ST_SectionMark> {
        self.sect_type
    }

    /// The page size, if set.
    pub fn pg_sz(&self) -> Option<&PageSize> {
        self.pg_sz.as_ref()
    }

    /// The page margins, if set.
    pub fn pg_mar(&self) -> Option<&PageMargins> {
        self.pg_mar.as_ref()
    }

    /// The paper source, if set.
    pub fn paper_src(&self) -> Option<&PaperSource> {
        self.paper_src.as_ref()
    }

    /// The page borders, if set.
    pub fn pg_borders(&self) -> Option<&PageBorders> {
        self.pg_borders.as_ref()
    }

    /// The line-numbering properties, if set.
    pub fn ln_num_type(&self) -> Option<&LineNumberType> {
        self.ln_num_type.as_ref()
    }

    /// The page-numbering properties, if set.
    pub fn pg_num_type(&self) -> Option<&PageNumberType> {
        self.pg_num_type.as_ref()
    }

    /// The column definitions, if set.
    pub fn cols(&self) -> Option<&Columns> {
        self.cols.as_ref()
    }

    /// The formProt flag, if set.
    pub fn form_prot(&self) -> Option<ST_OnOff> {
        self.form_prot
    }

    /// The vertical alignment, if set.
    pub fn v_align(&self) -> Option<ST_VerticalJc> {
        self.v_align
    }

    /// The noEndnote flag, if set.
    pub fn no_endnote(&self) -> Option<ST_OnOff> {
        self.no_endnote
    }

    /// The titlePg flag, if set.
    pub fn title_pg(&self) -> Option<ST_OnOff> {
        self.title_pg
    }

    /// The content grid properties, if set.
    pub fn doc_grid(&self) -> Option<&DocGrid> {
        self.doc_grid.as_ref()
    }

    /// Set the footnote properties.
    pub fn set_footnote_pr(&mut self, v: Option<FtnEdnProps>) {
        self.footnote_pr = v;
    }

    /// Set the endnote properties.
    pub fn set_endnote_pr(&mut self, v: Option<FtnEdnProps>) {
        self.endnote_pr = v;
    }

    /// Set the type of section break.
    pub fn set_sect_type(&mut self, v: Option<ST_SectionMark>) {
        self.sect_type = v;
    }

    /// Set the page size.
    pub fn set_pg_sz(&mut self, v: Option<PageSize>) {
        self.pg_sz = v;
    }

    /// Set the page margins.
    pub fn set_pg_mar(&mut self, v: Option<PageMargins>) {
        self.pg_mar = v;
    }

    /// Set the paper source.
    pub fn set_paper_src(&mut self, v: Option<PaperSource>) {
        self.paper_src = v;
    }

    /// Set the page borders.
    pub fn set_pg_borders(&mut self, v: Option<PageBorders>) {
        self.pg_borders = v;
    }

    /// Set the line-numbering properties.
    pub fn set_ln_num_type(&mut self, v: Option<LineNumberType>) {
        self.ln_num_type = v;
    }

    /// Set the page-numbering properties.
    pub fn set_pg_num_type(&mut self, v: Option<PageNumberType>) {
        self.pg_num_type = v;
    }

    /// Set the column definitions.
    pub fn set_cols(&mut self, v: Option<Columns>) {
        self.cols = v;
    }

    /// Set the formProt flag.
    pub fn set_form_prot(&mut self, v: Option<ST_OnOff>) {
        self.form_prot = v;
    }

    /// Set the vertical alignment.
    pub fn set_v_align(&mut self, v: Option<ST_VerticalJc>) {
        self.v_align = v;
    }

    /// Set the noEndnote flag.
    pub fn set_no_endnote(&mut self, v: Option<ST_OnOff>) {
        self.no_endnote = v;
    }

    /// Set the titlePg flag.
    pub fn set_title_pg(&mut self, v: Option<ST_OnOff>) {
        self.title_pg = v;
    }

    /// Set the content grid properties.
    pub fn set_doc_grid(&mut self, v: Option<DocGrid>) {
        self.doc_grid = v;
    }

    /// The tracked change to the section properties (`w:sectPrChange`), if set.
    pub fn sectpr_change(&self) -> Option<&TrackedChange> {
        self.sectpr_change.as_ref()
    }

    /// Set the tracked change to the section properties, or `None` to clear.
    pub fn set_sectpr_change(&mut self, v: Option<TrackedChange>) {
        self.sectpr_change = v;
    }
}

impl SectionProperties {
    /// Serialize the section properties into an already-created `w:sectPr`
    /// element (in the given namespace).
    fn append(s: &SectionProperties, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        // Order: w_EG_HdrFtrReferences* first, then w_EG_SectPrContents.
        for r in &s.header_references {
            let mut e = doc
                .create_element("w:headerReference", Some(ns.into()))
                .expect("w:headerReference");
            HeaderFooterReference::append(r, &mut e, ns);
            el.append_child(e).expect("append w:headerReference");
        }
        for r in &s.footer_references {
            let mut e = doc
                .create_element("w:footerReference", Some(ns.into()))
                .expect("w:footerReference");
            HeaderFooterReference::append(r, &mut e, ns);
            el.append_child(e).expect("append w:footerReference");
        }
        if let Some(v) = &s.footnote_pr {
            let mut e = doc
                .create_element("w:footnotePr", Some(ns.into()))
                .expect("w:footnotePr");
            FtnEdnProps::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:footnotePr");
        }
        if let Some(v) = &s.endnote_pr {
            let mut e = doc
                .create_element("w:endnotePr", Some(ns.into()))
                .expect("w:endnotePr");
            FtnEdnProps::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:endnotePr");
        }
        if let Some(v) = s.sect_type {
            let mut e = doc
                .create_element("w:type", Some(ns.into()))
                .expect("w:type");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:type");
        }
        if let Some(v) = &s.pg_sz {
            let mut e = doc
                .create_element("w:pgSz", Some(ns.into()))
                .expect("w:pgSz");
            PageSize::append(v, &mut e, ns);
            el.append_child(e).expect("append w:pgSz");
        }
        if let Some(v) = &s.pg_mar {
            let mut e = doc
                .create_element("w:pgMar", Some(ns.into()))
                .expect("w:pgMar");
            PageMargins::append(v, &mut e, ns);
            el.append_child(e).expect("append w:pgMar");
        }
        if let Some(v) = &s.paper_src {
            let mut e = doc
                .create_element("w:paperSrc", Some(ns.into()))
                .expect("w:paperSrc");
            PaperSource::append(v, &mut e, ns);
            el.append_child(e).expect("append w:paperSrc");
        }
        if let Some(v) = &s.pg_borders {
            let mut e = doc
                .create_element("w:pgBorders", Some(ns.into()))
                .expect("w:pgBorders");
            PageBorders::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:pgBorders");
        }
        if let Some(v) = &s.ln_num_type {
            let mut e = doc
                .create_element("w:lnNumType", Some(ns.into()))
                .expect("w:lnNumType");
            LineNumberType::append(v, &mut e, ns);
            el.append_child(e).expect("append w:lnNumType");
        }
        if let Some(v) = &s.pg_num_type {
            let mut e = doc
                .create_element("w:pgNumType", Some(ns.into()))
                .expect("w:pgNumType");
            PageNumberType::append(v, &mut e, ns);
            el.append_child(e).expect("append w:pgNumType");
        }
        if let Some(v) = &s.cols {
            let mut e = doc
                .create_element("w:cols", Some(ns.into()))
                .expect("w:cols");
            Columns::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:cols");
        }
        if let Some(v) = s.form_prot {
            let mut e = doc
                .create_element("w:formProt", Some(ns.into()))
                .expect("w:formProt");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:formProt");
        }
        if let Some(v) = s.v_align {
            let mut e = doc
                .create_element("w:vAlign", Some(ns.into()))
                .expect("w:vAlign");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:vAlign");
        }
        if let Some(v) = s.no_endnote {
            let mut e = doc
                .create_element("w:noEndnote", Some(ns.into()))
                .expect("w:noEndnote");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:noEndnote");
        }
        if let Some(v) = s.title_pg {
            let mut e = doc
                .create_element("w:titlePg", Some(ns.into()))
                .expect("w:titlePg");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:titlePg");
        }
        if let Some(v) = &s.doc_grid {
            let mut e = doc
                .create_element("w:docGrid", Some(ns.into()))
                .expect("w:docGrid");
            DocGrid::append(v, &mut e, ns);
            el.append_child(e).expect("append w:docGrid");
        }
        if let Some(v) = &s.sectpr_change {
            tracked_change_append("w:sectPrChange", v, el, doc, ns);
        }
    }

    /// Parse `w:sectPr` (or `w:sectPr`-compatible content). Unrecognised
    /// children are skipped (e.g. `w:textDirection`).
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut header_references = Vec::new();
        let mut footer_references = Vec::new();
        let mut footnote_pr = None;
        let mut endnote_pr = None;
        let mut sect_type = None;
        let mut pg_sz = None;
        let mut pg_mar = None;
        let mut paper_src = None;
        let mut pg_borders = None;
        let mut ln_num_type = None;
        let mut pg_num_type = None;
        let mut cols = None;
        let mut form_prot = None;
        let mut v_align = None;
        let mut no_endnote = None;
        let mut title_pg = None;
        let mut doc_grid = None;
        let mut sectpr_change = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:sectPr>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "footnotePr" => {
                    footnote_pr = Some(FtnEdnProps::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "endnotePr" => {
                    endnote_pr = Some(FtnEdnProps::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "type" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .map(|v| ST_SectionMark::parse(&v))
                        .transpose()?;
                    // val is optional: leave sect_type alone when not present.
                    if let Some(v) = v {
                        sect_type = Some(v);
                    }
                    cursor = child.next_element_sibling();
                }
                "pgSz" => {
                    pg_sz = Some(PageSize::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "pgMar" => {
                    pg_mar = Some(PageMargins::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "paperSrc" => {
                    paper_src = Some(PaperSource::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "pgBorders" => {
                    pg_borders = Some(PageBorders::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "lnNumType" => {
                    ln_num_type = Some(LineNumberType::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "pgNumType" => {
                    pg_num_type = Some(PageNumberType::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "cols" => {
                    cols = Some(Columns::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "formProt" => {
                    form_prot = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "vAlign" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:vAlign requires w:val"))?;
                    v_align = Some(ST_VerticalJc::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "noEndnote" => {
                    no_endnote = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "titlePg" => {
                    title_pg = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "docGrid" => {
                    doc_grid = Some(DocGrid::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "headerReference" => {
                    header_references.push(HeaderFooterReference::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "footerReference" => {
                    footer_references.push(HeaderFooterReference::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "sectPrChange" => {
                    sectpr_change = Some(TrackedChange::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                // Accepted and skipped: not modelled (textDirection, bidi,
                // rtlGutter, printerSettings).
                "textDirection" | "bidi" | "rtlGutter" | "printerSettings" => {
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "section-property <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            header_references,
            footer_references,
            footnote_pr,
            endnote_pr,
            sect_type,
            pg_sz,
            pg_mar,
            paper_src,
            pg_borders,
            ln_num_type,
            pg_num_type,
            cols,
            form_prot,
            v_align,
            no_endnote,
            title_pg,
            doc_grid,
            sectpr_change,
        })
    }
}

/// Table properties (a subset of `w_CT_TblPr`, i.e. a subset of
/// `w_CT_TblPrBase`).
///
/// The schema treats the properties in `w_CT_TblPrBase` as a sequence.
/// Serialization emits them in the canonical declaration order from the
/// schema so that output is deterministic regardless of the order properties
/// were set.
///
/// Fields that are part of `w_CT_TblPrBase` but not yet modelled (e.g.
/// `tblpPr`, `tblOverlap`, `bidiVisual`, `tblStyleRowBandSize`,
/// `tblStyleColBandSize`, `tblLook`, `tblCaption`, `tblDescription`) are
/// accepted (and skipped) when parsing so that valid documents continue
/// to parse.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableProperties {
    /// `tblStyle` — the table-style name.
    tbl_style: Option<ST_String>,
    /// `tblW` — the table width.
    tbl_w: Option<TblWidth>,
    /// `jc` — the table alignment (justify).
    jc: Option<ST_JcTable>,
    /// `tblCellSpacing` — the spacing between cells.
    tbl_cell_spacing: Option<TblWidth>,
    /// `tblInd` — the table indent.
    tbl_ind: Option<TblWidth>,
    /// `tblLayout` — the table layout (fixed or autofit).
    tbl_layout: Option<ST_TblLayoutType>,
    /// `tblBorders` — the table borders.
    tbl_borders: Option<TableBorders>,
    /// `shd` — table shading.
    shd: Option<Shading>,
    /// `tblCellMar` — the default cell margins for all cells in the table.
    tbl_cell_mar: Option<CellMargins>,
    /// `tblPrChange` — the tracked change to the table properties.
    tblpr_change: Option<TrackedChange>,
}

impl Border {
    fn append(b: &Border, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &b.val {
            el.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
        }
        if let Some(v) = &b.color {
            el.set_attribute("w:color", Some(ns), Some(v.format()))
                .expect("w:color");
        }
        if let Some(v) = b.sz {
            el.set_attribute("w:sz", Some(ns), Some(&v.to_string()))
                .expect("w:sz");
        }
        if let Some(v) = b.space {
            el.set_attribute("w:space", Some(ns), Some(&v.to_string()))
                .expect("w:space");
        }
        if let Some(v) = b.shadow {
            el.set_attribute("w:shadow", Some(ns), Some(v.format()))
                .expect("w:shadow");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let val = tbl_width_attr(el, expected_ns, "val")
            .map(|v| ST_Border::parse(&v))
            .transpose()?;
        let color = tbl_width_attr(el, expected_ns, "color")
            .map(|v| ST_HexColor::parse(&v))
            .transpose()?;
        let sz = tbl_width_attr(el, expected_ns, "sz")
            .map(|v| ST_UnsignedDecimalNumber::parse(&v))
            .transpose()?;
        let space = tbl_width_attr(el, expected_ns, "space")
            .map(|v| ST_UnsignedDecimalNumber::parse(&v))
            .transpose()?;
        let shadow = tbl_width_attr(el, expected_ns, "shadow")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        Ok(Self {
            val,
            color,
            sz,
            space,
            shadow,
        })
    }
}

impl Shading {
    fn append(s: &Shading, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &s.val {
            el.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
        }
        if let Some(v) = &s.color {
            el.set_attribute("w:color", Some(ns), Some(v.format()))
                .expect("w:color");
        }
        if let Some(v) = &s.fill {
            el.set_attribute("w:fill", Some(ns), Some(v.format()))
                .expect("w:fill");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let val = tbl_width_attr(el, expected_ns, "val")
            .map(|v| ST_Shd::parse(&v))
            .transpose()?;
        let color = tbl_width_attr(el, expected_ns, "color")
            .map(|v| ST_HexColor::parse(&v))
            .transpose()?;
        let fill = tbl_width_attr(el, expected_ns, "fill")
            .map(|v| ST_HexColor::parse(&v))
            .transpose()?;
        Ok(Self { val, color, fill })
    }
}

impl Fonts {
    fn append(f: &Fonts, el: &mut XmlElement, ns: &str) {
        if let Some(v) = f.hint {
            el.set_attribute("w:hint", Some(ns), Some(v.format()))
                .expect("w:hint");
        }
        if let Some(v) = &f.ascii {
            el.set_attribute("w:ascii", Some(ns), Some(v.format()))
                .expect("w:ascii");
        }
        if let Some(v) = &f.h_ansi {
            el.set_attribute("w:hAnsi", Some(ns), Some(v.format()))
                .expect("w:hAnsi");
        }
        if let Some(v) = &f.east_asia {
            el.set_attribute("w:eastAsia", Some(ns), Some(v.format()))
                .expect("w:eastAsia");
        }
        if let Some(v) = &f.cs {
            el.set_attribute("w:cs", Some(ns), Some(v.format()))
                .expect("w:cs");
        }
        if let Some(v) = f.ascii_theme {
            el.set_attribute("w:asciiTheme", Some(ns), Some(v.format()))
                .expect("w:asciiTheme");
        }
        if let Some(v) = f.h_ansi_theme {
            el.set_attribute("w:hAnsiTheme", Some(ns), Some(v.format()))
                .expect("w:hAnsiTheme");
        }
        if let Some(v) = f.east_asia_theme {
            el.set_attribute("w:eastAsiaTheme", Some(ns), Some(v.format()))
                .expect("w:eastAsiaTheme");
        }
        if let Some(v) = f.cs_theme {
            el.set_attribute("w:cstheme", Some(ns), Some(v.format()))
                .expect("w:cstheme");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let hint = tbl_width_attr(el, expected_ns, "hint")
            .map(|v| ST_Hint::parse(&v))
            .transpose()?;
        let ascii = tbl_width_attr(el, expected_ns, "ascii").map(ST_String::new);
        let h_ansi = tbl_width_attr(el, expected_ns, "hAnsi").map(ST_String::new);
        let east_asia = tbl_width_attr(el, expected_ns, "eastAsia").map(ST_String::new);
        let cs = tbl_width_attr(el, expected_ns, "cs").map(ST_String::new);
        let ascii_theme = tbl_width_attr(el, expected_ns, "asciiTheme")
            .map(|v| ST_Theme::parse(&v))
            .transpose()?;
        let h_ansi_theme = tbl_width_attr(el, expected_ns, "hAnsiTheme")
            .map(|v| ST_Theme::parse(&v))
            .transpose()?;
        let east_asia_theme = tbl_width_attr(el, expected_ns, "eastAsiaTheme")
            .map(|v| ST_Theme::parse(&v))
            .transpose()?;
        let cs_theme = tbl_width_attr(el, expected_ns, "cstheme")
            .map(|v| ST_Theme::parse(&v))
            .transpose()?;
        Ok(Self {
            hint,
            ascii,
            h_ansi,
            east_asia,
            cs,
            ascii_theme,
            h_ansi_theme,
            east_asia_theme,
            cs_theme,
        })
    }
}

impl FitText {
    fn append(f: &FitText, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &f.val {
            el.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
        }
        if let Some(v) = f.id {
            el.set_attribute("w:id", Some(ns), Some(&v.to_string()))
                .expect("w:id");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let val = tbl_width_attr(el, expected_ns, "val")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let id = tbl_width_attr(el, expected_ns, "id")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        Ok(Self { val, id })
    }
}

impl EastAsianLayout {
    fn append(e: &EastAsianLayout, el: &mut XmlElement, ns: &str) {
        if let Some(v) = e.id {
            el.set_attribute("w:id", Some(ns), Some(&v.to_string()))
                .expect("w:id");
        }
        if let Some(v) = e.combine {
            el.set_attribute("w:combine", Some(ns), Some(v.format()))
                .expect("w:combine");
        }
        if let Some(v) = e.combine_brackets {
            el.set_attribute("w:combineBrackets", Some(ns), Some(v.format()))
                .expect("w:combineBrackets");
        }
        if let Some(v) = e.vert {
            el.set_attribute("w:vert", Some(ns), Some(v.format()))
                .expect("w:vert");
        }
        if let Some(v) = e.vert_compress {
            el.set_attribute("w:vertCompress", Some(ns), Some(v.format()))
                .expect("w:vertCompress");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let id = tbl_width_attr(el, expected_ns, "id")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let combine = tbl_width_attr(el, expected_ns, "combine")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let combine_brackets = tbl_width_attr(el, expected_ns, "combineBrackets")
            .map(|v| ST_CombineBrackets::parse(&v))
            .transpose()?;
        let vert = tbl_width_attr(el, expected_ns, "vert")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let vert_compress = tbl_width_attr(el, expected_ns, "vertCompress")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        Ok(Self {
            id,
            combine,
            combine_brackets,
            vert,
            vert_compress,
        })
    }
}

impl TcBorders {
    fn append(b: &TcBorders, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        // `w_CT_TcBorders`: emit in declaration order.
        let sides: [(&str, Option<&Border>); 8] = [
            ("top", b.top.as_ref()),
            ("start", b.start.as_ref()),
            ("bottom", b.bottom.as_ref()),
            ("end", b.end.as_ref()),
            ("insideH", b.inside_h.as_ref()),
            ("insideV", b.inside_v.as_ref()),
            ("tl2br", b.tl2br.as_ref()),
            ("tr2bl", b.tr2bl.as_ref()),
        ];
        for (name, v) in sides {
            if let Some(border) = v {
                let qname = format!("w:{}", name);
                let mut e = doc
                    .create_element(qname.as_str(), Some(ns.into()))
                    .expect("w:tcBorders child");
                Border::append(border, &mut e, ns);
                el.append_child(e).expect("append child");
            }
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "tcBorders" {
            return Err(unsupported(format!(
                "expected w:tcBorders but got <{}>",
                el.local_name()
            )));
        }
        Ok(Self {
            top: read_border_child(el, expected_ns, "top").transpose()?,
            start: read_border_child(el, expected_ns, "start").transpose()?,
            bottom: read_border_child(el, expected_ns, "bottom").transpose()?,
            end: read_border_child(el, expected_ns, "end").transpose()?,
            inside_h: read_border_child(el, expected_ns, "insideH").transpose()?,
            inside_v: read_border_child(el, expected_ns, "insideV").transpose()?,
            tl2br: read_border_child(el, expected_ns, "tl2br").transpose()?,
            tr2bl: read_border_child(el, expected_ns, "tr2bl").transpose()?,
        })
    }
}

impl TableBorders {
    fn append(b: &TableBorders, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        // `w_CT_TblBorders`: emit in declaration order.
        let sides: [(&str, Option<&Border>); 6] = [
            ("top", b.top.as_ref()),
            ("start", b.start.as_ref()),
            ("bottom", b.bottom.as_ref()),
            ("end", b.end.as_ref()),
            ("insideH", b.inside_h.as_ref()),
            ("insideV", b.inside_v.as_ref()),
        ];
        for (name, v) in sides {
            if let Some(border) = v {
                let qname = format!("w:{}", name);
                let mut e = doc
                    .create_element(qname.as_str(), Some(ns.into()))
                    .expect("w:tblBorders child");
                Border::append(border, &mut e, ns);
                el.append_child(e).expect("append child");
            }
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "tblBorders" {
            return Err(unsupported(format!(
                "expected w:tblBorders but got <{}>",
                el.local_name()
            )));
        }
        Ok(Self {
            top: read_border_child(el, expected_ns, "top").transpose()?,
            start: read_border_child(el, expected_ns, "start").transpose()?,
            bottom: read_border_child(el, expected_ns, "bottom").transpose()?,
            end: read_border_child(el, expected_ns, "end").transpose()?,
            inside_h: read_border_child(el, expected_ns, "insideH").transpose()?,
            inside_v: read_border_child(el, expected_ns, "insideV").transpose()?,
        })
    }
}

impl TableProperties {
    /// Create an empty table-properties set.
    pub fn new() -> Self {
        Self::default()
    }

    /// The table-style name (`w:tblStyle`), if set.
    pub fn tbl_style(&self) -> Option<&ST_String> {
        self.tbl_style.as_ref()
    }

    /// The table width (`w:tblW`), if set.
    pub fn tbl_w(&self) -> Option<&TblWidth> {
        self.tbl_w.as_ref()
    }

    /// The table alignment (`w:jc`), if set.
    pub fn jc(&self) -> Option<ST_JcTable> {
        self.jc
    }

    /// The spacing between cells (`w:tblCellSpacing`), if set.
    pub fn tbl_cell_spacing(&self) -> Option<&TblWidth> {
        self.tbl_cell_spacing.as_ref()
    }

    /// The table indent (`w:tblInd`), if set.
    pub fn tbl_ind(&self) -> Option<&TblWidth> {
        self.tbl_ind.as_ref()
    }

    /// The table layout (`w:tblLayout`), if set.
    pub fn tbl_layout(&self) -> Option<ST_TblLayoutType> {
        self.tbl_layout
    }

    /// Set the table style, or `None` to clear.
    pub fn set_tbl_style(&mut self, v: Option<impl Into<ST_String>>) {
        self.tbl_style = v.map(Into::into);
    }

    /// Set the table width, or `None` to clear.
    pub fn set_tbl_w(&mut self, v: Option<TblWidth>) {
        self.tbl_w = v;
    }

    /// Set the table alignment, or `None` to clear.
    pub fn set_jc(&mut self, v: Option<ST_JcTable>) {
        self.jc = v;
    }

    /// Set the cell spacing, or `None` to clear.
    pub fn set_tbl_cell_spacing(&mut self, v: Option<TblWidth>) {
        self.tbl_cell_spacing = v;
    }

    /// Set the table indent, or `None` to clear.
    pub fn set_tbl_ind(&mut self, v: Option<TblWidth>) {
        self.tbl_ind = v;
    }

    /// Set the table layout, or `None` to clear.
    pub fn set_tbl_layout(&mut self, v: Option<ST_TblLayoutType>) {
        self.tbl_layout = v;
    }

    /// The table borders (`w:tblBorders`), if set.
    pub fn tbl_borders(&self) -> Option<&TableBorders> {
        self.tbl_borders.as_ref()
    }

    /// Set the table borders, or `None` to clear.
    pub fn set_tbl_borders(&mut self, v: Option<TableBorders>) {
        self.tbl_borders = v;
    }

    /// Table shading (`w:shd`), if set.
    pub fn shd(&self) -> Option<&Shading> {
        self.shd.as_ref()
    }

    /// Set table shading, or `None` to clear.
    pub fn set_shd(&mut self, v: Option<Shading>) {
        self.shd = v;
    }

    /// The default cell margins (`w:tblCellMar`), if set.
    pub fn tbl_cell_mar(&self) -> Option<&CellMargins> {
        self.tbl_cell_mar.as_ref()
    }

    /// Set the default cell margins, or `None` to clear.
    pub fn set_tbl_cell_mar(&mut self, v: Option<CellMargins>) {
        self.tbl_cell_mar = v;
    }

    /// The tracked change to the table properties (`w:tblPrChange`), if set.
    pub fn tblpr_change(&self) -> Option<&TrackedChange> {
        self.tblpr_change.as_ref()
    }

    /// Set the tracked change to the table properties, or `None` to clear.
    pub fn set_tblpr_change(&mut self, v: Option<TrackedChange>) {
        self.tblpr_change = v;
    }
}

impl TableGrid {
    fn append(grid: &TableGrid, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        for col in &grid.grid_cols {
            let mut col_el = doc
                .create_element("w:gridCol", Some(ns.into()))
                .expect("w:gridCol");
            if let Some(v) = &col.w {
                col_el
                    .set_attribute("w:w", Some(ns), Some(v.format()))
                    .expect("w:gridCol w:w");
            }
            el.append_child(col_el).expect("append w:gridCol");
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "tblGrid" {
            return Err(unsupported(format!(
                "expected w:tblGrid but got <{}>",
                el.local_name()
            )));
        }
        let mut grid_cols = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:tblGrid>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "gridCol" => {
                    let w = tbl_width_attr(&child, expected_ns, "w")
                        .map(|v| ST_TwipsMeasure::parse(&v))
                        .transpose()?;
                    grid_cols.push(TableGridColumn { w });
                    cursor = child.next_element_sibling();
                }
                // `w:tblGridChange` is part of `w_CT_TblGrid` but not modelled.
                "tblGridChange" => {
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "grid child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self { grid_cols })
    }
}

/// Read an optional (by local name) attribute of an element that
/// `w_CT_TblWidth`-style elements carry (`w:w`, `w:type`).
/// Find a named child element of `el` (in the expected namespace) and build a
/// `Border` from it. Returns `None` if the child is absent.
fn read_border_child(
    el: &XmlElement,
    expected_ns: &str,
    name: &str,
) -> Option<Result<Border, OOXMLPartError>> {
    let mut cursor = el.first_element_child();
    while let Some(child) = cursor {
        if child.local_name().as_ref() == name
            && child.namespace_name().as_deref() == Some(expected_ns)
        {
            return Some(Border::build(&child, expected_ns));
        }
        cursor = child.next_element_sibling();
    }
    None
}

/// Find a named child element (in the expected namespace) of `el` and build a
/// `TblWidth` from it. Returns `None` if the child is absent.
fn read_width_child(
    el: &XmlElement,
    expected_ns: &str,
    name: &str,
) -> Option<Result<TblWidth, OOXMLPartError>> {
    let mut cursor = el.first_element_child();
    while let Some(child) = cursor {
        if child.local_name().as_ref() == name
            && child.namespace_name().as_deref() == Some(expected_ns)
        {
            return Some(
                tbl_width_build(&child, expected_ns).map(|(w, t)| TblWidth { w, t_type: t }),
            );
        }
        cursor = child.next_element_sibling();
    }
    None
}

fn tbl_width_attr(el: &XmlElement, expected_ns: &str, name: &str) -> Option<String> {
    el.attributes()
        .find(|a| {
            a.local_name().as_ref() == name && a.namespace_name().as_deref() == Some(expected_ns)
        })
        .map(|a| a.value())
}

fn append_tbl_width_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    tw: &TblWidth,
    el: &mut XmlElement,
    ns: &str,
) {
    let mut c_el = doc
        .create_element(qname, Some(ns.into()))
        .expect("tbl width element");
    if let Some(v) = &tw.w {
        c_el.set_attribute("w:w", Some(ns), Some(v.format()))
            .expect("w:w");
    }
    if let Some(v) = tw.t_type {
        c_el.set_attribute("w:type", Some(ns), Some(v.format()))
            .expect("w:type");
    }
    el.append_child(c_el).expect("append tbl width element");
}

/// Read the (optional) `w:w` and `w:type` of a `w_CT_TblWidth` element.
fn tbl_width_build(
    el: &XmlElement,
    expected_ns: &str,
) -> Result<(Option<ST_MeasurementOrPercent>, Option<ST_TblWidthType>), OOXMLPartError> {
    let w = tbl_width_attr(el, expected_ns, "w")
        .map(|v| ST_MeasurementOrPercent::parse(&v))
        .transpose()?;
    let t_type = tbl_width_attr(el, expected_ns, "type")
        .map(|v| ST_TblWidthType::parse(&v))
        .transpose()?;
    Ok((w, t_type))
}

impl TableProperties {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<TableProperties, OOXMLPartError> {
        if el.local_name().as_ref() != "tblPr" {
            return Err(unsupported(format!(
                "expected w:tblPr but got <{}>",
                el.local_name()
            )));
        }
        let mut tbl_style = None;
        let mut tbl_w = None;
        let mut jc = None;
        let mut tbl_cell_spacing = None;
        let mut tbl_ind = None;
        let mut tbl_layout = None;
        let mut tbl_borders = None;
        let mut shd = None;
        let mut tbl_cell_mar = None;
        let mut tblpr_change = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:tblPr>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "tblStyle" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:tblStyle requires w:val"))?;
                    tbl_style = Some(ST_String::new(v));
                    cursor = child.next_element_sibling();
                }
                "tblW" => {
                    let (w, t) = tbl_width_build(&child, expected_ns)?;
                    tbl_w = Some(TblWidth { w, t_type: t });
                    cursor = child.next_element_sibling();
                }
                "jc" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:jc requires w:val"))?;
                    jc = Some(ST_JcTable::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "tblCellSpacing" => {
                    let (w, t) = tbl_width_build(&child, expected_ns)?;
                    tbl_cell_spacing = Some(TblWidth { w, t_type: t });
                    cursor = child.next_element_sibling();
                }
                "tblInd" => {
                    let (w, t) = tbl_width_build(&child, expected_ns)?;
                    tbl_ind = Some(TblWidth { w, t_type: t });
                    cursor = child.next_element_sibling();
                }
                "tblBorders" => {
                    tbl_borders = Some(TableBorders::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "shd" => {
                    shd = Some(Shading::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tblLayout" => {
                    let v = tbl_width_attr(&child, expected_ns, "type")
                        .ok_or_else(|| unsupported("w:tblLayout requires w:type"))?;
                    tbl_layout = Some(ST_TblLayoutType::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "tblCellMar" => {
                    tbl_cell_mar = Some(CellMargins::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tblPrChange" => {
                    tblpr_change = Some(TrackedChange::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                // Other members of `w_CT_TblPrBase` (e.g. `tblpPr`,
                // `tblOverlap`, `bidiVisual`, `tblStyleRowBandSize`,
                // `tblStyleColBandSize`, `tblLook`,
                // `tblCaption`, `tblDescription`): accepted but not modelled.
                _ => {
                    cursor = child.next_element_sibling();
                }
            }
        }
        Ok(Self {
            tbl_style,
            tbl_w,
            jc,
            tbl_cell_spacing,
            tbl_ind,
            tbl_layout,
            tbl_borders,
            shd,
            tbl_cell_mar,
            tblpr_change,
        })
    }

    fn append(p: &TableProperties, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        // `w_CT_TblPrBase` is a sequence; emit in declaration order.
        if let Some(v) = &p.tbl_style {
            let mut e = doc
                .create_element("w:tblStyle", Some(ns.into()))
                .expect("w:tblStyle");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:tblStyle val");
            el.append_child(e).expect("append w:tblStyle");
        }
        if let Some(v) = &p.tbl_w {
            append_tbl_width_el(doc, "w:tblW", v, el, ns);
        }
        if let Some(v) = p.jc {
            let mut e = doc.create_element("w:jc", Some(ns.into())).expect("w:jc");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:jc val");
            el.append_child(e).expect("append w:jc");
        }
        if let Some(v) = &p.tbl_cell_spacing {
            append_tbl_width_el(doc, "w:tblCellSpacing", v, el, ns);
        }
        if let Some(v) = &p.tbl_ind {
            append_tbl_width_el(doc, "w:tblInd", v, el, ns);
        }
        if let Some(v) = &p.tbl_borders {
            let mut e = doc
                .create_element("w:tblBorders", Some(ns.into()))
                .expect("w:tblBorders");
            TableBorders::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:tblBorders");
        }
        if let Some(v) = &p.shd {
            let mut e = doc.create_element("w:shd", Some(ns.into())).expect("w:shd");
            Shading::append(v, &mut e, ns);
            el.append_child(e).expect("append w:shd");
        }
        if let Some(v) = p.tbl_layout {
            let mut e = doc
                .create_element("w:tblLayout", Some(ns.into()))
                .expect("w:tblLayout");
            e.set_attribute("w:type", Some(ns), Some(v.format()))
                .expect("w:tblLayout type");
            el.append_child(e).expect("append w:tblLayout");
        }
        if let Some(v) = &p.tbl_cell_mar {
            let mut e = doc
                .create_element("w:tblCellMar", Some(ns.into()))
                .expect("w:tblCellMar");
            CellMargins::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:tblCellMar");
        }
        if let Some(v) = &p.tblpr_change {
            tracked_change_append("w:tblPrChange", v, el, doc, ns);
        }
    }
}

/// Cell properties (a subset of `w_CT_TcPr`, i.e. a subset of
/// `w_CT_TcPrBase`).
///
/// All members of `w_CT_TcPrBase` are modelled. `w_EG_CellMarkupElements` and
/// `tcPrChange` are accepted (and skipped) when parsing so that valid
/// documents continue to parse.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableCellProperties {
    /// `cnfStyle` — style-conflict flags for this cell.
    cnf_style: Option<CnfStyle>,
    /// `tcW` — the cell width.
    tc_w: Option<TblWidth>,
    /// `gridSpan` — the number of grid columns this cell spans.
    grid_span: Option<ST_UnsignedDecimalNumber>,
    /// `vMerge` — the vertical merge rule of the cell.
    v_merge: Option<ST_Merge>,
    /// `tcBorders` — the cell borders.
    tc_borders: Option<TcBorders>,
    /// `shd` — the cell shading.
    shd: Option<Shading>,
    /// `noWrap` — prevent the cell contents from wrapping.
    no_wrap: Option<ST_OnOff>,
    /// `tcMar` — the cell's margins (overriding the table's `tblCellMar`).
    tc_mar: Option<CellMargins>,
    /// `textDirection` — the text direction of the cell contents.
    text_direction: Option<ST_TextDirection>,
    /// `tcFitText` — fit the cell contents to the cell width.
    tc_fit_text: Option<ST_OnOff>,
    /// `vAlign` — the vertical alignment of the cell contents.
    v_align: Option<ST_VerticalJc>,
    /// `hideMark` — hide the end-of-paragraph marker.
    hide_mark: Option<ST_OnOff>,
    /// `headers` — the list of named header bands that identify this cell.
    headers: Option<Headers>,
    /// `cellIns` — the tracked insertion of this cell.
    cell_ins: Option<TrackedChange>,
    /// `cellDel` — the tracked deletion of this cell.
    cell_del: Option<TrackedChange>,
    /// `cellMerge` — the tracked merge of this cell.
    cell_merge: Option<TrackedChange>,
}
impl TableCellProperties {
    /// Create an empty cell-properties set.
    pub fn new() -> Self {
        Self::default()
    }

    /// The cell-style conflict flags (`w:cnfStyle`), if set.
    pub fn cnf_style(&self) -> Option<&CnfStyle> {
        self.cnf_style.as_ref()
    }

    /// The cell width (`w:tcW`), if set.
    pub fn tc_w(&self) -> Option<&TblWidth> {
        self.tc_w.as_ref()
    }
    /// The number of grid columns this cell spans (`w:gridSpan`), if set.
    pub fn grid_span(&self) -> Option<u64> {
        self.grid_span.map(|v| v.as_u64())
    }

    /// The vertical merge rule (`w:vMerge`), if set.
    pub fn v_merge(&self) -> Option<ST_Merge> {
        self.v_merge
    }

    /// The cell borders (`w:tcBorders`), if set.
    pub fn tc_borders(&self) -> Option<&TcBorders> {
        self.tc_borders.as_ref()
    }

    /// The cell shading (`w:shd`), if set.
    pub fn shd(&self) -> Option<&Shading> {
        self.shd.as_ref()
    }

    /// Whether the cell contents should not wrap (`w:noWrap`), if set.
    pub fn no_wrap(&self) -> Option<ST_OnOff> {
        self.no_wrap
    }

    /// The cell's margins (`w:tcMar`), if set.
    pub fn tc_mar(&self) -> Option<&CellMargins> {
        self.tc_mar.as_ref()
    }

    /// The text direction of the cell contents (`w:textDirection`), if set.
    pub fn text_direction(&self) -> Option<ST_TextDirection> {
        self.text_direction
    }

    /// Whether the cell contents should fit the cell width (`w:tcFitText`),
    /// if set.
    pub fn tc_fit_text(&self) -> Option<ST_OnOff> {
        self.tc_fit_text
    }

    /// The vertical alignment of the cell contents (`w:vAlign`), if set.
    pub fn v_align(&self) -> Option<ST_VerticalJc> {
        self.v_align
    }

    /// Whether the end-of-paragraph marker is hidden (`w:hideMark`), if set.
    pub fn hide_mark(&self) -> Option<ST_OnOff> {
        self.hide_mark
    }

    /// The cell's header-band names (`w:headers`), if set.
    pub fn headers(&self) -> Option<&Headers> {
        self.headers.as_ref()
    }

    /// Set the cell-style conflict flags, or `None` to clear.
    pub fn set_cnf_style(&mut self, v: Option<CnfStyle>) {
        self.cnf_style = v;
    }

    /// Set the cell width, or `None` to clear.
    pub fn set_tc_w(&mut self, v: Option<TblWidth>) {
        self.tc_w = v;
    }

    /// Set the grid-span width (number of grid columns spanned), or `None`
    /// to clear.
    pub fn set_grid_span(&mut self, v: Option<u64>) {
        self.grid_span = v.map(ST_UnsignedDecimalNumber::from);
    }

    /// Set the vertical merge rule, or `None` to clear.
    pub fn set_v_merge(&mut self, v: Option<ST_Merge>) {
        self.v_merge = v;
    }

    /// Set the cell borders, or `None` to clear.
    pub fn set_tc_borders(&mut self, v: Option<TcBorders>) {
        self.tc_borders = v;
    }

    /// Set the cell shading, or `None` to clear.
    pub fn set_shd(&mut self, v: Option<Shading>) {
        self.shd = v;
    }

    /// Set the no-wrap flag, or `None` to clear.
    pub fn set_no_wrap(&mut self, v: Option<ST_OnOff>) {
        self.no_wrap = v;
    }

    /// Set the cell's margins, or `None` to clear.
    pub fn set_tc_mar(&mut self, v: Option<CellMargins>) {
        self.tc_mar = v;
    }

    /// Set the text direction of the cell contents, or `None` to clear.
    pub fn set_text_direction(&mut self, v: Option<ST_TextDirection>) {
        self.text_direction = v;
    }

    /// Set the fit-text flag, or `None` to clear.
    pub fn set_tc_fit_text(&mut self, v: Option<ST_OnOff>) {
        self.tc_fit_text = v;
    }

    /// Set the vertical alignment of the cell contents, or `None` to clear.
    pub fn set_v_align(&mut self, v: Option<ST_VerticalJc>) {
        self.v_align = v;
    }

    /// Set the hide-mark flag, or `None` to clear.
    pub fn set_hide_mark(&mut self, v: Option<ST_OnOff>) {
        self.hide_mark = v;
    }

    /// Set the cell's header-band names, or `None` to clear.
    pub fn set_headers(&mut self, v: Option<Headers>) {
        self.headers = v;
    }

    /// The tracked insertion of this cell (`w:cellIns`), if set.
    pub fn cell_ins(&self) -> Option<&TrackedChange> {
        self.cell_ins.as_ref()
    }

    /// The tracked deletion of this cell (`w:cellDel`), if set.
    pub fn cell_del(&self) -> Option<&TrackedChange> {
        self.cell_del.as_ref()
    }

    /// The tracked merge of this cell (`w:cellMerge`), if set.
    pub fn cell_merge(&self) -> Option<&TrackedChange> {
        self.cell_merge.as_ref()
    }

    /// Set the tracked insertion of this cell, or `None` to clear.
    pub fn set_cell_ins(&mut self, v: Option<TrackedChange>) {
        self.cell_ins = v;
    }

    /// Set the tracked deletion of this cell, or `None` to clear.
    pub fn set_cell_del(&mut self, v: Option<TrackedChange>) {
        self.cell_del = v;
    }

    /// Set the tracked merge of this cell, or `None` to clear.
    pub fn set_cell_merge(&mut self, v: Option<TrackedChange>) {
        self.cell_merge = v;
    }
}

impl TableCellProperties {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<TableCellProperties, OOXMLPartError> {
        if el.local_name().as_ref() != "tcPr" {
            return Err(unsupported(format!(
                "expected w:tcPr but got <{}>",
                el.local_name()
            )));
        }
        let mut cnf_style = None;
        let mut tc_w = None;
        let mut grid_span = None;
        let mut v_merge = None;
        let mut tc_borders = None;
        let mut shd = None;
        let mut no_wrap = None;
        let mut tc_mar = None;
        let mut text_direction = None;
        let mut tc_fit_text = None;
        let mut v_align = None;
        let mut hide_mark = None;
        let mut headers = None;
        let mut cell_ins = None;
        let mut cell_del = None;
        let mut cell_merge = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:tcPr>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "cnfStyle" => {
                    cnf_style = Some(CnfStyle::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tcW" => {
                    let (w, t) = tbl_width_build(&child, expected_ns)?;
                    tc_w = Some(TblWidth { w, t_type: t });
                    cursor = child.next_element_sibling();
                }
                "gridSpan" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:gridSpan requires w:val"))?;
                    grid_span = Some(ST_UnsignedDecimalNumber::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "vMerge" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:vMerge requires w:val"))?;
                    v_merge = Some(ST_Merge::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "tcBorders" => {
                    tc_borders = Some(TcBorders::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "shd" => {
                    shd = Some(Shading::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noWrap" => {
                    no_wrap = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tcMar" => {
                    tc_mar = Some(CellMargins::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "textDirection" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:textDirection requires w:val"))?;
                    text_direction = Some(ST_TextDirection::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "tcFitText" => {
                    tc_fit_text = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "vAlign" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:vAlign requires w:val"))?;
                    v_align = Some(ST_VerticalJc::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "hideMark" => {
                    hide_mark = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "headers" => {
                    headers = Some(Headers::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "cellIns" => {
                    cell_ins = Some(TrackedChange::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "cellDel" => {
                    cell_del = Some(TrackedChange::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "cellMerge" => {
                    cell_merge = Some(TrackedChange::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                // `tcPrChange`: accepted but not modelled.
                _ => {
                    cursor = child.next_element_sibling();
                }
            }
        }
        Ok(Self {
            cnf_style,
            tc_w,
            grid_span,
            v_merge,
            tc_borders,
            shd,
            no_wrap,
            tc_mar,
            text_direction,
            tc_fit_text,
            v_align,
            hide_mark,
            headers,
            cell_ins,
            cell_del,
            cell_merge,
        })
    }

    fn append(
        p: &TableCellProperties,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
    ) {
        // `w_CT_TcPrBase` is a sequence; emit in declaration order.
        if let Some(v) = &p.cnf_style {
            let mut e = doc
                .create_element("w:cnfStyle", Some(ns.into()))
                .expect("w:cnfStyle");
            CnfStyle::append(v, &mut e, ns);
            el.append_child(e).expect("append w:cnfStyle");
        }
        if let Some(v) = &p.tc_w {
            append_tbl_width_el(doc, "w:tcW", v, el, ns);
        }
        if let Some(v) = p.grid_span {
            let mut e = doc
                .create_element("w:gridSpan", Some(ns.into()))
                .expect("w:gridSpan");
            e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
                .expect("w:gridSpan val");
            el.append_child(e).expect("append w:gridSpan");
        }
        if let Some(v) = p.v_merge {
            let mut e = doc
                .create_element("w:vMerge", Some(ns.into()))
                .expect("w:vMerge");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:vMerge val");
            el.append_child(e).expect("append w:vMerge");
        }
        if let Some(v) = &p.tc_borders {
            let mut e = doc
                .create_element("w:tcBorders", Some(ns.into()))
                .expect("w:tcBorders");
            TcBorders::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:tcBorders");
        }
        if let Some(v) = &p.shd {
            let mut e = doc.create_element("w:shd", Some(ns.into())).expect("w:shd");
            Shading::append(v, &mut e, ns);
            el.append_child(e).expect("append w:shd");
        }
        if let Some(v) = p.no_wrap {
            let mut e = doc
                .create_element("w:noWrap", Some(ns.into()))
                .expect("w:noWrap");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:noWrap val");
            el.append_child(e).expect("append w:noWrap");
        }
        if let Some(v) = &p.tc_mar {
            let mut e = doc
                .create_element("w:tcMar", Some(ns.into()))
                .expect("w:tcMar");
            CellMargins::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:tcMar");
        }
        if let Some(v) = p.text_direction {
            let mut e = doc
                .create_element("w:textDirection", Some(ns.into()))
                .expect("w:textDirection");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:textDirection val");
            el.append_child(e).expect("append w:textDirection");
        }
        if let Some(v) = p.tc_fit_text {
            let mut e = doc
                .create_element("w:tcFitText", Some(ns.into()))
                .expect("w:tcFitText");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:tcFitText val");
            el.append_child(e).expect("append w:tcFitText");
        }
        if let Some(v) = p.v_align {
            let mut e = doc
                .create_element("w:vAlign", Some(ns.into()))
                .expect("w:vAlign");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:vAlign val");
            el.append_child(e).expect("append w:vAlign");
        }
        if let Some(v) = p.hide_mark {
            let mut e = doc
                .create_element("w:hideMark", Some(ns.into()))
                .expect("w:hideMark");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:hideMark val");
            el.append_child(e).expect("append w:hideMark");
        }
        if let Some(v) = &p.headers {
            let mut e = doc
                .create_element("w:headers", Some(ns.into()))
                .expect("w:headers");
            Headers::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:headers");
        }
        if let Some(v) = &p.cell_ins {
            tracked_change_append("w:cellIns", v, el, doc, ns);
        }
        if let Some(v) = &p.cell_del {
            tracked_change_append("w:cellDel", v, el, doc, ns);
        }
        if let Some(v) = &p.cell_merge {
            tracked_change_append("w:cellMerge", v, el, doc, ns);
        }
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
    properties: Option<TableCellProperties>,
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
            properties: None,
            blocks: vec![Block::Paragraph(Paragraph::text(s))],
        }
    }

    /// The cell properties, if any.
    pub fn properties(&self) -> Option<&TableCellProperties> {
        self.properties.as_ref()
    }

    /// The cell properties, if any, mutably.
    pub fn properties_mut(&mut self) -> Option<&mut TableCellProperties> {
        self.properties.as_mut()
    }

    /// Set the cell properties, or `None` to clear.
    pub fn set_properties(&mut self, v: Option<TableCellProperties>) {
        self.properties = v;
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

/// A table-row height (`w_CT_Height`).
///
/// `w:val` is an (optional) `s_ST_TwipsMeasure`; `w:hRule` (an optional
/// `w_ST_HeightRule`) interprets it. A bare `<w:trHeight/>` is valid and means
/// the default height with the default rule.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowHeight {
    /// `w:val` — the height value, if set.
    val: Option<ST_TwipsMeasure>,
    /// `w:hRule` — the rule interpreting the height, if set.
    h_rule: Option<ST_HeightRule>,
}

impl RowHeight {
    /// Create an empty `RowHeight` (no `w:val`, no `w:hRule`).
    pub fn new() -> Self {
        Self::default()
    }

    /// The height value, if set.
    pub fn val(&self) -> Option<&ST_TwipsMeasure> {
        self.val.as_ref()
    }

    /// The height rule, if set.
    pub fn h_rule(&self) -> Option<ST_HeightRule> {
        self.h_rule
    }

    /// Set the height value, or `None` to clear.
    pub fn set_val(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.val = v.map(Into::into);
    }

    /// Set the height rule, or `None` to clear.
    pub fn set_h_rule(&mut self, v: Option<ST_HeightRule>) {
        self.h_rule = v;
    }
}

impl RowHeight {
    /// A height in twentieths of a point with the given rule.
    pub fn twips(v: u64, rule: ST_HeightRule) -> Self {
        Self {
            val: Some(ST_TwipsMeasure::twips(v)),
            h_rule: Some(rule),
        }
    }
}

/// Row properties (a subset of `w_CT_TrPr`, i.e. a subset of
/// `w_CT_TrPrBase`).
///
/// `w_CT_TrPrBase` is a choice group (any subset of its members, in any
/// order). Serialization emits the members in the canonical declaration order
/// from the schema so that output is deterministic regardless of the order
/// properties were set.
///
/// All members of `w_CT_TrPrBase` are modelled. `ins`, `del`, and `trPrChange`
/// are accepted (and skipped) when parsing so that valid documents continue to
/// parse.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableRowProperties {
    /// `cnfStyle` — style-conflict flags for this row.
    cnf_style: Option<CnfStyle>,
    /// `divId` — the division number.
    div_id: Option<ST_DecimalNumber>,
    /// `gridBefore` — the number of empty grid columns before the row.
    grid_before: Option<ST_DecimalNumber>,
    /// `gridAfter` — the number of empty grid columns after the row.
    grid_after: Option<ST_DecimalNumber>,
    /// `wBefore` — the cell spacing before the row.
    w_before: Option<TblWidth>,
    /// `wAfter` — the cell spacing after the row.
    w_after: Option<TblWidth>,
    /// `cantSplit` — prevent the row from splitting across pages.
    cant_split: Option<ST_OnOff>,
    /// `trHeight` — the row height.
    tr_height: Option<RowHeight>,
    /// `tblHeader` — treat the row as a header, repeated on each page.
    tbl_header: Option<ST_OnOff>,
    /// `tblCellSpacing` — the spacing between cells for this row.
    tbl_cell_spacing: Option<TblWidth>,
    /// `jc` — the row alignment (justify).
    jc: Option<ST_JcTable>,
    /// `hidden` — hide the row.
    hidden: Option<ST_OnOff>,
    /// `trPrChange` — the tracked change to the row properties.
    trpr_change: Option<TrackedChange>,
}

impl TableRowProperties {
    /// Create an empty row-properties set.
    pub fn new() -> Self {
        Self::default()
    }

    /// The style-conflict flags (`w:cnfStyle`), if set.
    pub fn cnf_style(&self) -> Option<&CnfStyle> {
        self.cnf_style.as_ref()
    }

    /// The division number (`w:divId`), if set.
    pub fn div_id(&self) -> Option<i64> {
        self.div_id.map(|v| v.as_i64())
    }
    /// The number of empty grid columns before the row (`w:gridBefore`), if set.
    pub fn grid_before(&self) -> Option<i64> {
        self.grid_before.map(|v| v.as_i64())
    }

    /// The number of empty grid columns after the row (`w:gridAfter`), if set.
    pub fn grid_after(&self) -> Option<i64> {
        self.grid_after.map(|v| v.as_i64())
    }

    /// The cell spacing before the row (`w:wBefore`), if set.
    pub fn w_before(&self) -> Option<&TblWidth> {
        self.w_before.as_ref()
    }

    /// The cell spacing after the row (`w:wAfter`), if set.
    pub fn w_after(&self) -> Option<&TblWidth> {
        self.w_after.as_ref()
    }

    /// Whether the row should be kept unsplit across pages (`w:cantSplit`), if set.
    pub fn cant_split(&self) -> Option<ST_OnOff> {
        self.cant_split
    }

    /// The row height (`w:trHeight`), if set.
    pub fn tr_height(&self) -> Option<&RowHeight> {
        self.tr_height.as_ref()
    }

    /// Whether the row is a repeated header (`w:tblHeader`), if set.
    pub fn tbl_header(&self) -> Option<ST_OnOff> {
        self.tbl_header
    }

    /// The cell spacing for this row (`w:tblCellSpacing`), if set.
    pub fn tbl_cell_spacing(&self) -> Option<&TblWidth> {
        self.tbl_cell_spacing.as_ref()
    }

    /// The row alignment (`w:jc`), if set.
    pub fn jc(&self) -> Option<ST_JcTable> {
        self.jc
    }

    /// Whether the row is hidden (`w:hidden`), if set.
    pub fn hidden(&self) -> Option<ST_OnOff> {
        self.hidden
    }

    /// Set the style-conflict flags, or `None` to clear.
    pub fn set_cnf_style(&mut self, v: Option<CnfStyle>) {
        self.cnf_style = v;
    }

    /// Set the division number, or `None` to clear.
    pub fn set_div_id(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.div_id = v.map(Into::into);
    }

    /// Set the grid-before column count, or `None` to clear.
    pub fn set_grid_before(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.grid_before = v.map(Into::into);
    }

    /// Set the grid-after column count, or `None` to clear.
    pub fn set_grid_after(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.grid_after = v.map(Into::into);
    }

    /// Set the cell spacing before the row, or `None` to clear.
    pub fn set_w_before(&mut self, v: Option<TblWidth>) {
        self.w_before = v;
    }

    /// Set the cell spacing after the row, or `None` to clear.
    pub fn set_w_after(&mut self, v: Option<TblWidth>) {
        self.w_after = v;
    }

    /// Set the keep-unsplit flag, or `None` to clear.
    pub fn set_cant_split(&mut self, v: Option<ST_OnOff>) {
        self.cant_split = v;
    }

    /// Set the row height, or `None` to clear.
    pub fn set_tr_height(&mut self, v: Option<RowHeight>) {
        self.tr_height = v;
    }

    /// Set the repeated-header flag, or `None` to clear.
    pub fn set_tbl_header(&mut self, v: Option<ST_OnOff>) {
        self.tbl_header = v;
    }

    /// Set the cell spacing for this row, or `None` to clear.
    pub fn set_tbl_cell_spacing(&mut self, v: Option<TblWidth>) {
        self.tbl_cell_spacing = v;
    }

    /// Set the row alignment, or `None` to clear.
    pub fn set_jc(&mut self, v: Option<ST_JcTable>) {
        self.jc = v;
    }

    /// Set the hidden flag, or `None` to clear.
    pub fn set_hidden(&mut self, v: Option<ST_OnOff>) {
        self.hidden = v;
    }

    /// The tracked change to the row properties (`w:trPrChange`), if set.
    pub fn trpr_change(&self) -> Option<&TrackedChange> {
        self.trpr_change.as_ref()
    }

    /// Set the tracked change to the row properties, or `None` to clear.
    pub fn set_trpr_change(&mut self, v: Option<TrackedChange>) {
        self.trpr_change = v;
    }
}

impl TableRowProperties {
    fn append(p: &TableRowProperties, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        // `w_CT_TrPrBase` is a choice group; emit members in canonical
        // declaration order.
        if let Some(v) = &p.cnf_style {
            let mut e = doc
                .create_element("w:cnfStyle", Some(ns.into()))
                .expect("w:cnfStyle");
            CnfStyle::append(v, &mut e, ns);
            el.append_child(e).expect("append w:cnfStyle");
        }
        if let Some(v) = p.div_id {
            let mut e = doc
                .create_element("w:divId", Some(ns.into()))
                .expect("w:divId");
            e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
                .expect("w:divId val");
            el.append_child(e).expect("append w:divId");
        }
        if let Some(v) = p.grid_before {
            let mut e = doc
                .create_element("w:gridBefore", Some(ns.into()))
                .expect("w:gridBefore");
            e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
                .expect("w:gridBefore val");
            el.append_child(e).expect("append w:gridBefore");
        }
        if let Some(v) = p.grid_after {
            let mut e = doc
                .create_element("w:gridAfter", Some(ns.into()))
                .expect("w:gridAfter");
            e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
                .expect("w:gridAfter val");
            el.append_child(e).expect("append w:gridAfter");
        }
        if let Some(v) = &p.w_before {
            append_tbl_width_el(doc, "w:wBefore", v, el, ns);
        }
        if let Some(v) = &p.w_after {
            append_tbl_width_el(doc, "w:wAfter", v, el, ns);
        }
        if let Some(v) = p.cant_split {
            append_onoff_el(doc, "w:cantSplit", &v, el, ns);
        }
        if let Some(v) = &p.tr_height {
            let mut e = doc
                .create_element("w:trHeight", Some(ns.into()))
                .expect("w:trHeight");
            if let Some(val) = &v.val {
                e.set_attribute("w:val", Some(ns), Some(val.format()))
                    .expect("w:trHeight val");
            }
            if let Some(rule) = v.h_rule {
                e.set_attribute("w:hRule", Some(ns), Some(rule.format()))
                    .expect("w:trHeight hRule");
            }
            el.append_child(e).expect("append w:trHeight");
        }
        if let Some(v) = &p.tbl_header {
            append_onoff_el(doc, "w:tblHeader", v, el, ns);
        }
        if let Some(v) = &p.tbl_cell_spacing {
            append_tbl_width_el(doc, "w:tblCellSpacing", v, el, ns);
        }
        if let Some(v) = p.jc {
            let mut e = doc.create_element("w:jc", Some(ns.into())).expect("w:jc");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:jc val");
            el.append_child(e).expect("append w:jc");
        }
        if let Some(v) = p.hidden {
            append_onoff_el(doc, "w:hidden", &v, el, ns);
        }
        if let Some(v) = &p.trpr_change {
            tracked_change_append("w:trPrChange", v, el, doc, ns);
        }
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "trPr" {
            return Err(unsupported(format!(
                "expected w:trPr but got <{}>",
                el.local_name()
            )));
        }
        let mut cnf_style = None;
        let mut div_id = None;
        let mut grid_before = None;
        let mut grid_after = None;
        let mut w_before = None;
        let mut w_after = None;
        let mut cant_split = None;
        let mut tr_height = None;
        let mut tbl_header = None;
        let mut tbl_cell_spacing = None;
        let mut jc = None;
        let mut hidden = None;
        let mut trpr_change = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:trPr>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "cnfStyle" => {
                    cnf_style = Some(CnfStyle::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "divId" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:divId requires w:val"))?;
                    div_id = Some(ST_DecimalNumber::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "gridBefore" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:gridBefore requires w:val"))?;
                    grid_before = Some(ST_DecimalNumber::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "gridAfter" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:gridAfter requires w:val"))?;
                    grid_after = Some(ST_DecimalNumber::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "wBefore" => {
                    let (w, t) = tbl_width_build(&child, expected_ns)?;
                    w_before = Some(TblWidth { w, t_type: t });
                    cursor = child.next_element_sibling();
                }
                "wAfter" => {
                    let (w, t) = tbl_width_build(&child, expected_ns)?;
                    w_after = Some(TblWidth { w, t_type: t });
                    cursor = child.next_element_sibling();
                }
                "cantSplit" => {
                    cant_split = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "trHeight" => {
                    let val = tbl_width_attr(&child, expected_ns, "val")
                        .map(|v| ST_TwipsMeasure::parse(&v))
                        .transpose()?;
                    let h_rule = tbl_width_attr(&child, expected_ns, "hRule")
                        .map(|v| ST_HeightRule::parse(&v))
                        .transpose()?;
                    tr_height = Some(RowHeight { val, h_rule });
                    cursor = child.next_element_sibling();
                }
                "tblHeader" => {
                    tbl_header = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tblCellSpacing" => {
                    let (w, t) = tbl_width_build(&child, expected_ns)?;
                    tbl_cell_spacing = Some(TblWidth { w, t_type: t });
                    cursor = child.next_element_sibling();
                }
                "jc" => {
                    let v = tbl_width_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:jc requires w:val"))?;
                    jc = Some(ST_JcTable::parse(&v)?);
                    cursor = child.next_element_sibling();
                }
                "hidden" => {
                    hidden = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "trPrChange" => {
                    trpr_change = Some(TrackedChange::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                // `ins` and `del`: accepted but not modelled.
                _ => {
                    cursor = child.next_element_sibling();
                }
            }
        }
        Ok(Self {
            cnf_style,
            div_id,
            grid_before,
            grid_after,
            w_before,
            w_after,
            cant_split,
            tr_height,
            tbl_header,
            tbl_cell_spacing,
            jc,
            hidden,
            trpr_change,
        })
    }
}

/// A row in a table (`w:tr` element).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableRow {
    /// Properties of the row (`w:trPr`), if set.
    properties: Option<TableRowProperties>,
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
            ..Self::default()
        }
    }

    /// The row properties (`w:trPr`), if set.
    pub fn properties(&self) -> Option<&TableRowProperties> {
        self.properties.as_ref()
    }

    /// The row properties, as a mutable reference, or `None` if not set.
    pub fn properties_mut(&mut self) -> Option<&mut TableRowProperties> {
        self.properties.as_mut()
    }

    /// Set the row properties, or `None` to clear.
    pub fn set_properties(&mut self, p: Option<TableRowProperties>) {
        self.properties = p;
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
/// The schema requires `w:tblPr` and `w:tblGrid` children. When they are
/// not set (i.e. `properties` is `None` and `grid` is empty), they are
/// emitted as empty elements, which is the minimal form the schema allows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    properties: Option<TableProperties>,
    grid: TableGrid,
    rows: Vec<TableRow>,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            properties: None,
            grid: TableGrid::new(),
            rows: Vec::new(),
        }
    }
}

impl Table {
    /// Create an empty table (no rows).
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a table from a rectangular grid of cell text items
    /// (each inner vector is one row). Grid columns are omitted (an empty
    /// `<w:tblGrid/>`); use [`Table::set_grid_cols`] to set column widths.
    pub fn grid(grid: impl IntoIterator<Item = Vec<String>>) -> Self {
        Self {
            properties: None,
            grid: TableGrid::new(),
            rows: grid.into_iter().map(TableRow::of_cells).collect(),
        }
    }

    /// The table properties, if any.
    pub fn properties(&self) -> Option<&TableProperties> {
        self.properties.as_ref()
    }

    /// The table properties, mutably.
    pub fn properties_mut(&mut self) -> Option<&mut TableProperties> {
        self.properties.as_mut()
    }

    /// Set the table properties, or `None` to clear.
    pub fn set_properties(&mut self, v: Option<TableProperties>) {
        self.properties = v;
    }

    /// The table grid columns in declaration order.
    pub fn grid_cols(&self) -> &[TableGridColumn] {
        &self.grid.grid_cols
    }

    /// The table grid columns, mutably.
    pub fn grid_cols_mut(&mut self) -> &mut Vec<TableGridColumn> {
        &mut self.grid.grid_cols
    }

    /// Set the table grid columns.
    pub fn set_grid_cols(&mut self, cols: impl IntoIterator<Item = TableGridColumn>) {
        self.grid.grid_cols = cols.into_iter().collect();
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
#[allow(clippy::large_enum_variant)]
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
    section: Option<SectionProperties>,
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
            section: None,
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

    /// The section properties of the body (a document has at most one section,
    /// held here), if present.
    pub fn section(&self) -> Option<&SectionProperties> {
        self.section.as_ref()
    }

    /// The section properties of the body, if present, mutable.
    pub fn section_mut(&mut self) -> Option<&mut SectionProperties> {
        self.section.as_mut()
    }

    /// Set the section properties of the body.
    pub fn set_section(&mut self, s: Option<SectionProperties>) {
        self.section = s;
    }
}

/// The styles part of a WordprocessingML document (`w:styles` element,
/// `word/styles.xml`; ECMA-376 18.6.31).
///
/// The model mirrors `w_CT_Styles`: an optional [`DocDefaults`]
/// (`w:docDefaults`), an optional [`LatentStyles`] (`w:latentStyles`), and a
/// list of [`Style`] definitions (`w:style*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Styles {
    conformance: ConformanceClass,
    doc_defaults: Option<DocDefaults>,
    latent_styles: Option<LatentStyles>,
    styles: Vec<Style>,
}

impl Default for Styles {
    fn default() -> Self {
        Self {
            conformance: ConformanceClass::Strict,
            doc_defaults: None,
            latent_styles: None,
            styles: Vec::new(),
        }
    }
}

impl Styles {
    /// Create an empty styles part.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty styles part targeting the given conformance class. The
    /// conformance class selects the namespace used by [`Styles::to_xml`].
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            ..Self::default()
        }
    }

    /// The conformance class this styles part targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The document default properties (`w:docDefaults`), if present.
    pub fn doc_defaults(&self) -> Option<&DocDefaults> {
        self.doc_defaults.as_ref()
    }

    /// The document default properties, mutably.
    pub fn doc_defaults_mut(&mut self) -> Option<&mut DocDefaults> {
        self.doc_defaults.as_mut()
    }

    /// Set the document default properties, or `None` to clear.
    pub fn set_doc_defaults(&mut self, v: Option<DocDefaults>) {
        self.doc_defaults = v;
    }

    /// The latent style definitions (`w:latentStyles`), if present.
    pub fn latent_styles(&self) -> Option<&LatentStyles> {
        self.latent_styles.as_ref()
    }

    /// The latent style definitions, mutably.
    pub fn latent_styles_mut(&mut self) -> Option<&mut LatentStyles> {
        self.latent_styles.as_mut()
    }

    /// Set the latent style definitions, or `None` to clear.
    pub fn set_latent_styles(&mut self, v: Option<LatentStyles>) {
        self.latent_styles = v;
    }

    /// The style definitions (`w:style*`), in declaration order.
    pub fn styles(&self) -> &[Style] {
        &self.styles
    }

    /// The style definitions, as a mutable slice.
    pub fn styles_mut(&mut self) -> &mut Vec<Style> {
        &mut self.styles
    }

    /// Append a style definition.
    pub fn push_style(&mut self, s: Style) {
        self.styles.push(s);
    }

    /// The style definition with the given `w:styleId`, if any.
    pub fn style_by_id(&self, style_id: &str) -> Option<&Style> {
        self.styles.iter().find(|s| s.style_id() == Some(style_id))
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        }
    }

    /// Parse a WordprocessingML styles part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the model. Content that the current
    /// model does not implement produces [`OOXMLPartError::UnsupportedContent`].
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::WordprocessingMLStyleDefinitions, conformance, xml)?;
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
        if root.local_name().as_ref() != "styles" {
            return Err(unsupported(format!(
                "expected <styles> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "styles root namespace {:#?} does not match conformance {conformance:?} (expected {expected_ns})",
                root.namespace_name().as_deref()
            )));
        }
        let mut doc_defaults = None;
        let mut latent_styles = None;
        let mut styles = Vec::new();
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:styles>: <{}> is in {:?} but the styles namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "docDefaults" => {
                    if doc_defaults.is_some() {
                        return Err(unsupported(
                            "w:styles may contain at most one w:docDefaults",
                        ));
                    }
                    doc_defaults = Some(DocDefaults::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "latentStyles" => {
                    if latent_styles.is_some() {
                        return Err(unsupported(
                            "w:styles may contain at most one w:latentStyles",
                        ));
                    }
                    latent_styles = Some(LatentStyles::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "style" => {
                    styles.push(Style::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "styles child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            conformance,
            doc_defaults,
            latent_styles,
            styles,
        })
    }

    /// Serialize the styles part to an XML string.
    ///
    /// The default namespace used is determined by the conformance class of the
    /// underlying styles. Properties that are not set are omitted.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let prefix = "w";
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("w:styles", Some(ns.into()))
            .expect("w:styles");
        root.declare_namespace(Some(prefix), ns).expect("xmlns:w");
        if let Some(dd) = &self.doc_defaults {
            let mut e = doc
                .create_element("w:docDefaults", Some(ns.into()))
                .expect("w:docDefaults");
            DocDefaults::append(dd, &mut e, &doc, ns);
            root.append_child(e).expect("append w:docDefaults");
        }
        if let Some(ls) = &self.latent_styles {
            let mut e = doc
                .create_element("w:latentStyles", Some(ns.into()))
                .expect("w:latentStyles");
            LatentStyles::append(ls, &mut e, &doc, ns);
            root.append_child(e).expect("append w:latentStyles");
        }
        for s in &self.styles {
            let mut e = doc
                .create_element("w:style", Some(ns.into()))
                .expect("w:style");
            Style::append(s, &mut e, &doc, ns);
            root.append_child(e).expect("append w:style");
        }
        doc.append_child(root).expect("append w:styles");
        doc.to_string()
    }
}

/// The document default properties of a styles part (`w_CT_DocDefaults`):
/// the default run properties (`w:rPrDefault`) and the default paragraph
/// properties (`w:pPrDefault`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocDefaults {
    r_pr_default: Option<RunProperties>,
    p_pr_default: Option<ParagraphProperties>,
}

impl DocDefaults {
    /// Create empty document defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// The default run properties (`w:rPrDefault/w:rPr`), if present.
    pub fn r_pr_default(&self) -> Option<&RunProperties> {
        self.r_pr_default.as_ref()
    }

    /// The default run properties, mutably.
    pub fn r_pr_default_mut(&mut self) -> Option<&mut RunProperties> {
        self.r_pr_default.as_mut()
    }

    /// Set the default run properties, or `None` to clear.
    pub fn set_r_pr_default(&mut self, v: Option<RunProperties>) {
        self.r_pr_default = v;
    }

    /// The default paragraph properties (`w:pPrDefault/w:pPr`), if present.
    pub fn p_pr_default(&self) -> Option<&ParagraphProperties> {
        self.p_pr_default.as_ref()
    }

    /// The default paragraph properties, mutably.
    pub fn p_pr_default_mut(&mut self) -> Option<&mut ParagraphProperties> {
        self.p_pr_default.as_mut()
    }

    /// Set the default paragraph properties, or `None` to clear.
    pub fn set_p_pr_default(&mut self, v: Option<ParagraphProperties>) {
        self.p_pr_default = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "docDefaults" {
            return Err(unsupported(format!(
                "expected w:docDefaults but got <{}>",
                el.local_name()
            )));
        }
        let mut r_pr_default = None;
        let mut p_pr_default = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:docDefaults>: <{}> is in {:?} but the styles namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "rPrDefault" => {
                    if r_pr_default.is_some() {
                        return Err(unsupported(
                            "w:docDefaults may contain at most one w:rPrDefault",
                        ));
                    }
                    r_pr_default = build_wrapped_r_pr_child(&child, expected_ns)?;
                    cursor = child.next_element_sibling();
                }
                "pPrDefault" => {
                    if p_pr_default.is_some() {
                        return Err(unsupported(
                            "w:docDefaults may contain at most one w:pPrDefault",
                        ));
                    }
                    p_pr_default = build_wrapped_p_pr_child(&child, expected_ns)?;
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "docDefaults child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            r_pr_default,
            p_pr_default,
        })
    }

    fn append(d: &DocDefaults, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(r_pr) = &d.r_pr_default {
            let mut e = doc
                .create_element("w:rPrDefault", Some(ns.into()))
                .expect("w:rPrDefault");
            let mut r_pr_el = doc.create_element("w:rPr", Some(ns.into())).expect("w:rPr");
            RunProperties::append(r_pr, &mut r_pr_el, doc, ns);
            e.append_child(r_pr_el).expect("append w:rPr");
            el.append_child(e).expect("append w:rPrDefault");
        }
        if let Some(p_pr) = &d.p_pr_default {
            let mut e = doc
                .create_element("w:pPrDefault", Some(ns.into()))
                .expect("w:pPrDefault");
            let mut p_pr_el = doc.create_element("w:pPr", Some(ns.into())).expect("w:pPr");
            ParagraphProperties::append(p_pr, &mut p_pr_el, doc, ns);
            e.append_child(p_pr_el).expect("append w:pPr");
            el.append_child(e).expect("append w:pPrDefault");
        }
    }
}

/// Build a [`RunProperties`] or [`ParagraphProperties`] from a wrapper
/// element (`w:rPrDefault` or `w:pPrDefault`) that contains exactly one
/// property element with the given local name.
fn build_wrapped_r_pr_child(
    el: &XmlElement,
    expected_ns: &str,
) -> Result<Option<crate::ooxml::wordprocessingml::RunProperties>, OOXMLPartError> {
    let mut cursor = el.first_element_child();
    let mut result = None;
    while let Some(child) = cursor {
        if child.local_name().as_ref() == "rPr"
            && child.namespace_name().as_deref() == Some(expected_ns)
        {
            if result.is_some() {
                return Err(unsupported("duplicate w:rPr in wrapper element"));
            }
            result = Some(RunProperties::build(&child, expected_ns)?);
        }
        cursor = child.next_element_sibling();
    }
    Ok(result)
}

fn build_wrapped_p_pr_child(
    el: &XmlElement,
    expected_ns: &str,
) -> Result<Option<crate::ooxml::wordprocessingml::ParagraphProperties>, OOXMLPartError> {
    let mut cursor = el.first_element_child();
    let mut result = None;
    while let Some(child) = cursor {
        if child.local_name().as_ref() == "pPr"
            && child.namespace_name().as_deref() == Some(expected_ns)
        {
            if result.is_some() {
                return Err(unsupported("duplicate w:pPr in wrapper element"));
            }
            result = Some(ParagraphProperties::build(&child, expected_ns)?);
        }
        cursor = child.next_element_sibling();
    }
    Ok(result)
}

/// A latent style definition (`w_CT_LsdException`): an override of the
/// built-in latent style behaviour for the style named `w:name`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LsdException {
    /// `w:name` — the style name this exception applies to (required).
    name: Option<ST_String>,
    /// `w:locked` — the style cannot be redefined.
    locked: Option<ST_OnOff>,
    /// `w:uiPriority` — the style's priority in the UI.
    ui_priority: Option<ST_DecimalNumber>,
    /// `w:semiHidden` — the style is hidden unless its contents are used.
    semi_hidden: Option<ST_OnOff>,
    /// `w:unhideWhenUsed` — the style is shown when used.
    unhide_when_used: Option<ST_OnOff>,
    /// `w:qFormat` — the style is shown in the style gallery.
    q_format: Option<ST_OnOff>,
}

impl LsdException {
    /// Create an empty latent-style exception (no `w:name`; not valid alone).
    pub fn new() -> Self {
        <Self as Default>::default()
    }

    /// The style name this exception applies to (`w:name`).
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// Set the style name, or `None` to clear.
    pub fn set_name(&mut self, v: Option<ST_String>) {
        self.name = v;
    }

    /// `w:locked`, if set.
    pub fn locked(&self) -> Option<bool> {
        self.locked.map(|v| v.as_bool())
    }

    /// Set `w:locked`, or `None` to clear.
    pub fn set_locked(&mut self, v: Option<bool>) {
        self.locked = v.map(ST_OnOff::from);
    }

    /// `w:uiPriority`, if set.
    pub fn ui_priority(&self) -> Option<ST_DecimalNumber> {
        self.ui_priority
    }

    /// Set `w:uiPriority`, or `None` to clear.
    pub fn set_ui_priority(&mut self, v: Option<ST_DecimalNumber>) {
        self.ui_priority = v;
    }

    /// `w:semiHidden`, if set.
    pub fn semi_hidden(&self) -> Option<bool> {
        self.semi_hidden.map(|v| v.as_bool())
    }

    /// Set `w:semiHidden`, or `None` to clear.
    pub fn set_semi_hidden(&mut self, v: Option<bool>) {
        self.semi_hidden = v.map(ST_OnOff::from);
    }

    /// `w:unhideWhenUsed`, if set.
    pub fn unhide_when_used(&self) -> Option<bool> {
        self.unhide_when_used.map(|v| v.as_bool())
    }

    /// Set `w:unhideWhenUsed`, or `None` to clear.
    pub fn set_unhide_when_used(&mut self, v: Option<bool>) {
        self.unhide_when_used = v.map(ST_OnOff::from);
    }

    /// `w:qFormat`, if set.
    pub fn q_format(&self) -> Option<bool> {
        self.q_format.map(|v| v.as_bool())
    }

    /// Set `w:qFormat`, or `None` to clear.
    pub fn set_q_format(&mut self, v: Option<bool>) {
        self.q_format = v.map(ST_OnOff::from);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "lsdException" {
            return Err(unsupported(format!(
                "expected w:lsdException but got <{}>",
                el.local_name()
            )));
        }
        let name = optional_w_attr(el, expected_ns, "name").map(ST_String::new);
        let locked = optional_w_attr(el, expected_ns, "locked")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let ui_priority = optional_w_attr(el, expected_ns, "uiPriority")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let semi_hidden = optional_w_attr(el, expected_ns, "semiHidden")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let unhide_when_used = optional_w_attr(el, expected_ns, "unhideWhenUsed")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let q_format = optional_w_attr(el, expected_ns, "qFormat")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        Ok(Self {
            name,
            locked,
            ui_priority,
            semi_hidden,
            unhide_when_used,
            q_format,
        })
    }

    fn append(e: &LsdException, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(name) = &e.name {
            el.set_attribute("w:name", Some(ns), Some(name.format()))
                .expect("w:name");
        }
        set_optional_onoff(el, ns, "w:locked", e.locked);
        if let Some(v) = e.ui_priority {
            el.set_attribute("w:uiPriority", Some(ns), Some(&v.to_string()))
                .expect("w:uiPriority");
        }
        set_optional_onoff(el, ns, "w:semiHidden", e.semi_hidden);
        set_optional_onoff(el, ns, "w:unhideWhenUsed", e.unhide_when_used);
        set_optional_onoff(el, ns, "w:qFormat", e.q_format);
    }
}

/// The latent style definitions of a styles part (`w_CT_LatentStyles`).
///
/// Carries the six default attributes (`w:defLockedState`,
/// `w:defUIPriority`, `w:defSemiHidden`, `w:defUnhideWhenUsed`,
/// `w:defQFormat`, `w:count`) and the list of
/// [`LsdException`] overrides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LatentStyles {
    def_locked_state: Option<ST_OnOff>,
    def_ui_priority: Option<ST_DecimalNumber>,
    def_semi_hidden: Option<ST_OnOff>,
    def_unhide_when_used: Option<ST_OnOff>,
    def_q_format: Option<ST_OnOff>,
    count: Option<ST_DecimalNumber>,
    lsd_exceptions: Vec<LsdException>,
}

impl LatentStyles {
    /// Create empty latent style definitions.
    pub fn new() -> Self {
        Self::default()
    }

    /// `w:defLockedState`, if set.
    pub fn def_locked_state(&self) -> Option<bool> {
        self.def_locked_state.map(|v| v.as_bool())
    }

    /// Set `w:defLockedState`, or `None` to clear.
    pub fn set_def_locked_state(&mut self, v: Option<bool>) {
        self.def_locked_state = v.map(ST_OnOff::from);
    }

    /// `w:defUIPriority`, if set.
    pub fn def_ui_priority(&self) -> Option<ST_DecimalNumber> {
        self.def_ui_priority
    }

    /// Set `w:defUIPriority`, or `None` to clear.
    pub fn set_def_ui_priority(&mut self, v: Option<ST_DecimalNumber>) {
        self.def_ui_priority = v;
    }

    /// `w:defSemiHidden`, if set.
    pub fn def_semi_hidden(&self) -> Option<bool> {
        self.def_semi_hidden.map(|v| v.as_bool())
    }

    /// Set `w:defSemiHidden`, or `None` to clear.
    pub fn set_def_semi_hidden(&mut self, v: Option<bool>) {
        self.def_semi_hidden = v.map(ST_OnOff::from);
    }

    /// `w:defUnhideWhenUsed`, if set.
    pub fn def_unhide_when_used(&self) -> Option<bool> {
        self.def_unhide_when_used.map(|v| v.as_bool())
    }

    /// Set `w:defUnhideWhenUsed`, or `None` to clear.
    pub fn set_def_unhide_when_used(&mut self, v: Option<bool>) {
        self.def_unhide_when_used = v.map(ST_OnOff::from);
    }

    /// `w:defQFormat`, if set.
    pub fn def_q_format(&self) -> Option<bool> {
        self.def_q_format.map(|v| v.as_bool())
    }

    /// Set `w:defQFormat`, or `None` to clear.
    pub fn set_def_q_format(&mut self, v: Option<bool>) {
        self.def_q_format = v.map(ST_OnOff::from);
    }

    /// `w:count`, if set.
    pub fn count(&self) -> Option<ST_DecimalNumber> {
        self.count
    }

    /// Set `w:count`, or `None` to clear.
    pub fn set_count(&mut self, v: Option<ST_DecimalNumber>) {
        self.count = v;
    }

    /// The latent style exceptions (`w:lsdException*`), in declaration order.
    pub fn lsd_exceptions(&self) -> &[LsdException] {
        &self.lsd_exceptions
    }

    /// The latent style exceptions, as a mutable slice.
    pub fn lsd_exceptions_mut(&mut self) -> &mut Vec<LsdException> {
        &mut self.lsd_exceptions
    }

    /// Append a latent style exception.
    pub fn push_lsd_exception(&mut self, e: LsdException) {
        self.lsd_exceptions.push(e);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "latentStyles" {
            return Err(unsupported(format!(
                "expected w:latentStyles but got <{}>",
                el.local_name()
            )));
        }
        let def_locked_state = optional_w_attr(el, expected_ns, "defLockedState")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let def_ui_priority = optional_w_attr(el, expected_ns, "defUIPriority")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let def_semi_hidden = optional_w_attr(el, expected_ns, "defSemiHidden")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let def_unhide_when_used = optional_w_attr(el, expected_ns, "defUnhideWhenUsed")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let def_q_format = optional_w_attr(el, expected_ns, "defQFormat")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let count = optional_w_attr(el, expected_ns, "count")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let mut lsd_exceptions = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:latentStyles>: <{}> is in {:?} but the styles namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "lsdException" => {
                    lsd_exceptions.push(LsdException::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "latentStyles child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            def_locked_state,
            def_ui_priority,
            def_semi_hidden,
            def_unhide_when_used,
            def_q_format,
            count,
            lsd_exceptions,
        })
    }

    fn append(e: &LatentStyles, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_optional_onoff(el, ns, "w:defLockedState", e.def_locked_state);
        if let Some(v) = e.def_ui_priority {
            el.set_attribute("w:defUIPriority", Some(ns), Some(&v.to_string()))
                .expect("w:defUIPriority");
        }
        set_optional_onoff(el, ns, "w:defSemiHidden", e.def_semi_hidden);
        set_optional_onoff(el, ns, "w:defUnhideWhenUsed", e.def_unhide_when_used);
        set_optional_onoff(el, ns, "w:defQFormat", e.def_q_format);
        if let Some(v) = e.count {
            el.set_attribute("w:count", Some(ns), Some(&v.to_string()))
                .expect("w:count");
        }
        for ex in &e.lsd_exceptions {
            let mut child = doc
                .create_element("w:lsdException", Some(ns.into()))
                .expect("w:lsdException");
            LsdException::append(ex, &mut child, doc, ns);
            el.append_child(child).expect("append w:lsdException");
        }
    }
}

/// A table style conditional property override (`w_CT_TblStylePr`): the
/// paragraph, run, table, row, and cell properties that apply to a particular
/// part of a table (a whole table, first/last row, banding, or corner cell)
/// when the table style is applied.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableStyleProperties {
    /// `w:type` — the kind of override (required).
    t_type: Option<ST_TblStyleOverrideType>,
    /// `w:pPr` — paragraph properties for the part.
    p_pr: Option<ParagraphProperties>,
    /// `w:rPr` — run properties for the part.
    r_pr: Option<RunProperties>,
    /// `w:tblPr` — table properties for the part.
    tbl_pr: Option<TableProperties>,
    /// `w:trPr` — row properties for the part.
    tr_pr: Option<TableRowProperties>,
    /// `w:tcPr` — cell properties for the part.
    tc_pr: Option<TableCellProperties>,
}

impl TableStyleProperties {
    /// Create an empty table-style override (no `w:type`; not valid alone).
    pub fn new() -> Self {
        Self::default()
    }

    /// The kind of override (`w:type`).
    pub fn t_type(&self) -> Option<ST_TblStyleOverrideType> {
        self.t_type
    }

    /// Set the kind of override, or `None` to clear.
    pub fn set_t_type(&mut self, v: Option<ST_TblStyleOverrideType>) {
        self.t_type = v;
    }

    /// The paragraph properties (`w:pPr`), if set.
    pub fn p_pr(&self) -> Option<&ParagraphProperties> {
        self.p_pr.as_ref()
    }

    /// Set the paragraph properties, or `None` to clear.
    pub fn set_p_pr(&mut self, v: Option<ParagraphProperties>) {
        self.p_pr = v;
    }

    /// The run properties (`w:rPr`), if set.
    pub fn r_pr(&self) -> Option<&RunProperties> {
        self.r_pr.as_ref()
    }

    /// Set the run properties, or `None` to clear.
    pub fn set_r_pr(&mut self, v: Option<RunProperties>) {
        self.r_pr = v;
    }

    /// The table properties (`w:tblPr`), if set.
    pub fn tbl_pr(&self) -> Option<&TableProperties> {
        self.tbl_pr.as_ref()
    }

    /// Set the table properties, or `None` to clear.
    pub fn set_tbl_pr(&mut self, v: Option<TableProperties>) {
        self.tbl_pr = v;
    }

    /// The row properties (`w:trPr`), if set.
    pub fn tr_pr(&self) -> Option<&TableRowProperties> {
        self.tr_pr.as_ref()
    }

    /// Set the row properties, or `None` to clear.
    pub fn set_tr_pr(&mut self, v: Option<TableRowProperties>) {
        self.tr_pr = v;
    }

    /// The cell properties (`w:tcPr`), if set.
    pub fn tc_pr(&self) -> Option<&TableCellProperties> {
        self.tc_pr.as_ref()
    }

    /// Set the cell properties, or `None` to clear.
    pub fn set_tc_pr(&mut self, v: Option<TableCellProperties>) {
        self.tc_pr = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "tblStylePr" {
            return Err(unsupported(format!(
                "expected w:tblStylePr but got <{}>",
                el.local_name()
            )));
        }
        let t_type = optional_w_attr(el, expected_ns, "type")
            .map(|v| ST_TblStyleOverrideType::parse(&v))
            .transpose()?;
        let mut p_pr = None;
        let mut r_pr = None;
        let mut tbl_pr = None;
        let mut tr_pr = None;
        let mut tc_pr = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:tblStylePr>: <{}> is in {:?} but the styles namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "pPr" => {
                    if p_pr.is_some() {
                        return Err(unsupported("w:tblStylePr may contain at most one w:pPr"));
                    }
                    p_pr = Some(ParagraphProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "rPr" => {
                    if r_pr.is_some() {
                        return Err(unsupported("w:tblStylePr may contain at most one w:rPr"));
                    }
                    r_pr = Some(RunProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tblPr" => {
                    if tbl_pr.is_some() {
                        return Err(unsupported("w:tblStylePr may contain at most one w:tblPr"));
                    }
                    tbl_pr = Some(TableProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "trPr" => {
                    if tr_pr.is_some() {
                        return Err(unsupported("w:tblStylePr may contain at most one w:trPr"));
                    }
                    tr_pr = Some(TableRowProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tcPr" => {
                    if tc_pr.is_some() {
                        return Err(unsupported("w:tblStylePr may contain at most one w:tcPr"));
                    }
                    tc_pr = Some(TableCellProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "tblStylePr child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            t_type,
            p_pr,
            r_pr,
            tbl_pr,
            tr_pr,
            tc_pr,
        })
    }

    fn append(
        e: &TableStyleProperties,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
    ) {
        if let Some(v) = e.t_type {
            el.set_attribute("w:type", Some(ns), Some(v.format()))
                .expect("w:type");
        }
        if let Some(v) = &e.p_pr {
            let mut child = doc.create_element("w:pPr", Some(ns.into())).expect("w:pPr");
            ParagraphProperties::append(v, &mut child, doc, ns);
            el.append_child(child).expect("append w:pPr");
        }
        if let Some(v) = &e.r_pr {
            let mut child = doc.create_element("w:rPr", Some(ns.into())).expect("w:rPr");
            RunProperties::append(v, &mut child, doc, ns);
            el.append_child(child).expect("append w:rPr");
        }
        if let Some(v) = &e.tbl_pr {
            let mut child = doc
                .create_element("w:tblPr", Some(ns.into()))
                .expect("w:tblPr");
            TableProperties::append(v, &mut child, doc, ns);
            el.append_child(child).expect("append w:tblPr");
        }
        if let Some(v) = &e.tr_pr {
            let mut child = doc
                .create_element("w:trPr", Some(ns.into()))
                .expect("w:trPr");
            TableRowProperties::append(v, &mut child, doc, ns);
            el.append_child(child).expect("append w:trPr");
        }
        if let Some(v) = &e.tc_pr {
            let mut child = doc
                .create_element("w:tcPr", Some(ns.into()))
                .expect("w:tcPr");
            TableCellProperties::append(v, &mut child, doc, ns);
            el.append_child(child).expect("append w:tcPr");
        }
    }
}

/// A style definition (`w_CT_Style`): one `w:style` element of the styles
/// part.
///
/// The attribute members (`w:type`, `w:styleId`, `w:default`,
/// `w:customStyle`) and the element members of `w_CT_Style` are modelled;
/// `w:pPr`, `w:rPr`, `w:tblPr`, `w:trPr`, and `w:tcPr` reuse the main
/// document's property types.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Style {
    /// `w:type` — the style type.
    t_type: Option<ST_StyleType>,
    /// `w:styleId` — the style identifier.
    style_id: Option<ST_String>,
    /// `w:default` — this is the default style of its type.
    default: Option<ST_OnOff>,
    /// `w:customStyle` — the style is user-defined.
    custom_style: Option<ST_OnOff>,
    /// `w:name` — the style's display name.
    name: Option<ST_String>,
    /// `w:aliases` — comma-separated aliases.
    aliases: Option<ST_String>,
    /// `w:basedOn` — the style this style is based on.
    based_on: Option<ST_String>,
    /// `w:next` — the style to apply after this style.
    next: Option<ST_String>,
    /// `w:link` — the linked style (character style for a paragraph style).
    link: Option<ST_String>,
    /// `w:autoRedefine` — redefine all instances automatically.
    auto_redefine: Option<ST_OnOff>,
    /// `w:hidden` — the style is hidden.
    hidden: Option<ST_OnOff>,
    /// `w:uiPriority` — the style's priority in the UI.
    ui_priority: Option<ST_DecimalNumber>,
    /// `w:semiHidden` — the style is hidden unless its contents are used.
    semi_hidden: Option<ST_OnOff>,
    /// `w:unhideWhenUsed` — the style is shown when used.
    unhide_when_used: Option<ST_OnOff>,
    /// `w:qFormat` — the style is shown in the style gallery.
    q_format: Option<ST_OnOff>,
    /// `w:locked` — the style cannot be redefined.
    locked: Option<ST_OnOff>,
    /// `w:personal` — the style is a personal style.
    personal: Option<ST_OnOff>,
    /// `w:personalCompose` — the style is a personal reply style.
    personal_compose: Option<ST_OnOff>,
    /// `w:personalReply` — the style is a personal reply style.
    personal_reply: Option<ST_OnOff>,
    /// `w:rsid` — the revision save ID the style was created/last modified in.
    rsid: Option<ST_LongHexNumber>,
    /// `w:pPr` — paragraph properties of the style.
    p_pr: Option<ParagraphProperties>,
    /// `w:rPr` — run properties of the style.
    r_pr: Option<RunProperties>,
    /// `w:tblPr` — table properties of the style.
    tbl_pr: Option<TableProperties>,
    /// `w:trPr` — row properties of the style.
    tr_pr: Option<TableRowProperties>,
    /// `w:tcPr` — cell properties of the style.
    tc_pr: Option<TableCellProperties>,
    /// `w:tblStylePr*` — conditional table style overrides.
    tbl_style_pr: Vec<TableStyleProperties>,
}

impl Style {
    /// Create a style definition of the given type and id.
    pub fn with_identity(t_type: ST_StyleType, style_id: impl Into<String>) -> Self {
        Self {
            t_type: Some(t_type),
            style_id: Some(ST_String::new(style_id.into())),
            ..<Self as Default>::default()
        }
    }

    /// The style type (`w:type`).
    pub fn t_type(&self) -> Option<ST_StyleType> {
        self.t_type
    }

    /// Set the style type, or `None` to clear.
    pub fn set_t_type(&mut self, v: Option<ST_StyleType>) {
        self.t_type = v;
    }

    /// The style id (`w:styleId`).
    pub fn style_id(&self) -> Option<&str> {
        self.style_id.as_ref().map(|s| s.format())
    }

    /// Set the style id, or `None` to clear.
    pub fn set_style_id(&mut self, v: Option<impl Into<String>>) {
        self.style_id = v.map(|v| ST_String::new(v.into()));
    }

    /// `w:default`, if set.
    pub fn default(&self) -> Option<bool> {
        self.default.map(|v| v.as_bool())
    }

    /// Set `w:default`, or `None` to clear.
    pub fn set_default(&mut self, v: Option<bool>) {
        self.default = v.map(ST_OnOff::from);
    }

    /// `w:customStyle`, if set.
    pub fn custom_style(&self) -> Option<bool> {
        self.custom_style.map(|v| v.as_bool())
    }

    /// Set `w:customStyle`, or `None` to clear.
    pub fn set_custom_style(&mut self, v: Option<bool>) {
        self.custom_style = v.map(ST_OnOff::from);
    }

    /// The style's display name (`w:name`), if set.
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// Set the style's display name, or `None` to clear.
    pub fn set_name(&mut self, v: Option<ST_String>) {
        self.name = v;
    }

    /// The style aliases (`w:aliases`), if set.
    pub fn aliases(&self) -> Option<&ST_String> {
        self.aliases.as_ref()
    }

    /// Set the style aliases, or `None` to clear.
    pub fn set_aliases(&mut self, v: Option<ST_String>) {
        self.aliases = v;
    }

    /// The based-on style (`w:basedOn`), if set.
    pub fn based_on(&self) -> Option<&ST_String> {
        self.based_on.as_ref()
    }

    /// Set the based-on style, or `None` to clear.
    pub fn set_based_on(&mut self, v: Option<ST_String>) {
        self.based_on = v;
    }

    /// The next style (`w:next`), if set.
    pub fn next(&self) -> Option<&ST_String> {
        self.next.as_ref()
    }

    /// Set the next style, or `None` to clear.
    pub fn set_next(&mut self, v: Option<ST_String>) {
        self.next = v;
    }

    /// The linked style (`w:link`), if set.
    pub fn link(&self) -> Option<&ST_String> {
        self.link.as_ref()
    }

    /// Set the linked style, or `None` to clear.
    pub fn set_link(&mut self, v: Option<ST_String>) {
        self.link = v;
    }

    /// `w:autoRedefine`, if set.
    pub fn auto_redefine(&self) -> Option<bool> {
        self.auto_redefine.map(|v| v.as_bool())
    }

    /// Set `w:autoRedefine`, or `None` to clear.
    pub fn set_auto_redefine(&mut self, v: Option<bool>) {
        self.auto_redefine = v.map(ST_OnOff::from);
    }

    /// `w:hidden`, if set.
    pub fn hidden(&self) -> Option<bool> {
        self.hidden.map(|v| v.as_bool())
    }

    /// Set `w:hidden`, or `None` to clear.
    pub fn set_hidden(&mut self, v: Option<bool>) {
        self.hidden = v.map(ST_OnOff::from);
    }

    /// `w:uiPriority`, if set.
    pub fn ui_priority(&self) -> Option<ST_DecimalNumber> {
        self.ui_priority
    }

    /// Set `w:uiPriority`, or `None` to clear.
    pub fn set_ui_priority(&mut self, v: Option<ST_DecimalNumber>) {
        self.ui_priority = v;
    }

    /// `w:semiHidden`, if set.
    pub fn semi_hidden(&self) -> Option<bool> {
        self.semi_hidden.map(|v| v.as_bool())
    }

    /// Set `w:semiHidden`, or `None` to clear.
    pub fn set_semi_hidden(&mut self, v: Option<bool>) {
        self.semi_hidden = v.map(ST_OnOff::from);
    }

    /// `w:unhideWhenUsed`, if set.
    pub fn unhide_when_used(&self) -> Option<bool> {
        self.unhide_when_used.map(|v| v.as_bool())
    }

    /// Set `w:unhideWhenUsed`, or `None` to clear.
    pub fn set_unhide_when_used(&mut self, v: Option<bool>) {
        self.unhide_when_used = v.map(ST_OnOff::from);
    }

    /// `w:qFormat`, if set.
    pub fn q_format(&self) -> Option<bool> {
        self.q_format.map(|v| v.as_bool())
    }

    /// Set `w:qFormat`, or `None` to clear.
    pub fn set_q_format(&mut self, v: Option<bool>) {
        self.q_format = v.map(ST_OnOff::from);
    }

    /// `w:locked`, if set.
    pub fn locked(&self) -> Option<bool> {
        self.locked.map(|v| v.as_bool())
    }

    /// Set `w:locked`, or `None` to clear.
    pub fn set_locked(&mut self, v: Option<bool>) {
        self.locked = v.map(ST_OnOff::from);
    }

    /// `w:personal`, if set.
    pub fn personal(&self) -> Option<bool> {
        self.personal.map(|v| v.as_bool())
    }

    /// Set `w:personal`, or `None` to clear.
    pub fn set_personal(&mut self, v: Option<bool>) {
        self.personal = v.map(ST_OnOff::from);
    }

    /// `w:personalCompose`, if set.
    pub fn personal_compose(&self) -> Option<bool> {
        self.personal_compose.map(|v| v.as_bool())
    }

    /// Set `w:personalCompose`, or `None` to clear.
    pub fn set_personal_compose(&mut self, v: Option<bool>) {
        self.personal_compose = v.map(ST_OnOff::from);
    }

    /// `w:personalReply`, if set.
    pub fn personal_reply(&self) -> Option<bool> {
        self.personal_reply.map(|v| v.as_bool())
    }

    /// Set `w:personalReply`, or `None` to clear.
    pub fn set_personal_reply(&mut self, v: Option<bool>) {
        self.personal_reply = v.map(ST_OnOff::from);
    }

    /// The revision save ID (`w:rsid`), if set.
    pub fn rsid(&self) -> Option<&ST_LongHexNumber> {
        self.rsid.as_ref()
    }

    /// Set the revision save ID, or `None` to clear.
    pub fn set_rsid(&mut self, v: Option<ST_LongHexNumber>) {
        self.rsid = v;
    }

    /// The paragraph properties (`w:pPr`), if set.
    pub fn p_pr(&self) -> Option<&ParagraphProperties> {
        self.p_pr.as_ref()
    }

    /// Set the paragraph properties, or `None` to clear.
    pub fn set_p_pr(&mut self, v: Option<ParagraphProperties>) {
        self.p_pr = v;
    }

    /// The run properties (`w:rPr`), if set.
    pub fn r_pr(&self) -> Option<&RunProperties> {
        self.r_pr.as_ref()
    }

    /// Set the run properties, or `None` to clear.
    pub fn set_r_pr(&mut self, v: Option<RunProperties>) {
        self.r_pr = v;
    }

    /// The table properties (`w:tblPr`), if set.
    pub fn tbl_pr(&self) -> Option<&TableProperties> {
        self.tbl_pr.as_ref()
    }

    /// Set the table properties, or `None` to clear.
    pub fn set_tbl_pr(&mut self, v: Option<TableProperties>) {
        self.tbl_pr = v;
    }

    /// The row properties (`w:trPr`), if set.
    pub fn tr_pr(&self) -> Option<&TableRowProperties> {
        self.tr_pr.as_ref()
    }

    /// Set the row properties, or `None` to clear.
    pub fn set_tr_pr(&mut self, v: Option<TableRowProperties>) {
        self.tr_pr = v;
    }

    /// The cell properties (`w:tcPr`), if set.
    pub fn tc_pr(&self) -> Option<&TableCellProperties> {
        self.tc_pr.as_ref()
    }

    /// Set the cell properties, or `None` to clear.
    pub fn set_tc_pr(&mut self, v: Option<TableCellProperties>) {
        self.tc_pr = v;
    }

    /// The conditional table style overrides (`w:tblStylePr*`), in declaration
    /// order.
    pub fn tbl_style_pr(&self) -> &[TableStyleProperties] {
        &self.tbl_style_pr
    }

    /// The conditional table style overrides, as a mutable slice.
    pub fn tbl_style_pr_mut(&mut self) -> &mut Vec<TableStyleProperties> {
        &mut self.tbl_style_pr
    }

    /// Append a conditional table style override.
    pub fn push_tbl_style_pr(&mut self, v: TableStyleProperties) {
        self.tbl_style_pr.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "style" {
            return Err(unsupported(format!(
                "expected w:style but got <{}>",
                el.local_name()
            )));
        }
        let t_type = optional_w_attr(el, expected_ns, "type")
            .map(|v| ST_StyleType::parse(&v))
            .transpose()?;
        let style_id = optional_w_attr(el, expected_ns, "styleId").map(ST_String::new);
        let default = optional_w_attr(el, expected_ns, "default")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let custom_style = optional_w_attr(el, expected_ns, "customStyle")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let mut name = None;
        let mut aliases = None;
        let mut based_on = None;
        let mut next = None;
        let mut link = None;
        let mut auto_redefine = None;
        let mut hidden = None;
        let mut ui_priority = None;
        let mut semi_hidden = None;
        let mut unhide_when_used = None;
        let mut q_format = None;
        let mut locked = None;
        let mut personal = None;
        let mut personal_compose = None;
        let mut personal_reply = None;
        let mut rsid = None;
        let mut p_pr = None;
        let mut r_pr = None;
        let mut tbl_pr = None;
        let mut tr_pr = None;
        let mut tc_pr = None;
        let mut tbl_style_pr = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:style>: <{}> is in {:?} but the styles namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "name" => {
                    name = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "aliases" => {
                    aliases = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "basedOn" => {
                    based_on = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "next" => {
                    next = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "link" => {
                    link = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "autoRedefine" => {
                    auto_redefine = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "hidden" => {
                    hidden = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "uiPriority" => {
                    // w:uiPriority is w_CT_DecimalNumber = attribute w:val { w_ST_DecimalNumber }
                    ui_priority = optional_w_attr(&child, expected_ns, "val")
                        .map(|v| ST_DecimalNumber::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "semiHidden" => {
                    semi_hidden = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "unhideWhenUsed" => {
                    unhide_when_used = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "qFormat" => {
                    q_format = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "locked" => {
                    locked = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "personal" => {
                    personal = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "personalCompose" => {
                    personal_compose = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "personalReply" => {
                    personal_reply = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "rsid" => {
                    rsid = Some(w_val_long_hex(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "pPr" => {
                    if p_pr.is_some() {
                        return Err(unsupported("w:style may contain at most one w:pPr"));
                    }
                    p_pr = Some(ParagraphProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "rPr" => {
                    if r_pr.is_some() {
                        return Err(unsupported("w:style may contain at most one w:rPr"));
                    }
                    r_pr = Some(RunProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tblPr" => {
                    if tbl_pr.is_some() {
                        return Err(unsupported("w:style may contain at most one w:tblPr"));
                    }
                    tbl_pr = Some(TableProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "trPr" => {
                    if tr_pr.is_some() {
                        return Err(unsupported("w:style may contain at most one w:trPr"));
                    }
                    tr_pr = Some(TableRowProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tcPr" => {
                    if tc_pr.is_some() {
                        return Err(unsupported("w:style may contain at most one w:tcPr"));
                    }
                    tc_pr = Some(TableCellProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tblStylePr" => {
                    tbl_style_pr.push(TableStyleProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "style child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            t_type,
            style_id,
            default,
            custom_style,
            name,
            aliases,
            based_on,
            next,
            link,
            auto_redefine,
            hidden,
            ui_priority,
            semi_hidden,
            unhide_when_used,
            q_format,
            locked,
            personal,
            personal_compose,
            personal_reply,
            rsid,
            p_pr,
            r_pr,
            tbl_pr,
            tr_pr,
            tc_pr,
            tbl_style_pr,
        })
    }

    fn append(s: &Style, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = s.t_type {
            el.set_attribute("w:type", Some(ns), Some(v.format()))
                .expect("w:type");
        }
        if let Some(v) = &s.style_id {
            el.set_attribute("w:styleId", Some(ns), Some(v.format()))
                .expect("w:styleId");
        }
        set_optional_onoff(el, ns, "w:default", s.default);
        set_optional_onoff(el, ns, "w:customStyle", s.custom_style);
        append_w_ct_string_el(doc, "w:name", s.name.as_ref(), el, ns);
        append_w_ct_string_el(doc, "w:aliases", s.aliases.as_ref(), el, ns);
        append_w_ct_string_el(doc, "w:basedOn", s.based_on.as_ref(), el, ns);
        append_w_ct_string_el(doc, "w:next", s.next.as_ref(), el, ns);
        append_w_ct_string_el(doc, "w:link", s.link.as_ref(), el, ns);
        append_style_flag_el(doc, "w:autoRedefine", s.auto_redefine, el, ns);
        append_style_flag_el(doc, "w:hidden", s.hidden, el, ns);
        if let Some(v) = s.ui_priority {
            let mut e = doc
                .create_element("w:uiPriority", Some(ns.into()))
                .expect("w:uiPriority");
            e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
                .expect("w:uiPriority val");
            el.append_child(e).expect("append w:uiPriority");
        }
        append_style_flag_el(doc, "w:semiHidden", s.semi_hidden, el, ns);
        append_style_flag_el(doc, "w:unhideWhenUsed", s.unhide_when_used, el, ns);
        append_style_flag_el(doc, "w:qFormat", s.q_format, el, ns);
        append_style_flag_el(doc, "w:locked", s.locked, el, ns);
        append_style_flag_el(doc, "w:personal", s.personal, el, ns);
        append_style_flag_el(doc, "w:personalCompose", s.personal_compose, el, ns);
        append_style_flag_el(doc, "w:personalReply", s.personal_reply, el, ns);
        if let Some(v) = &s.rsid {
            let mut e = doc
                .create_element("w:rsid", Some(ns.into()))
                .expect("w:rsid");
            e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
                .expect("w:rsid val");
            el.append_child(e).expect("append w:rsid");
        }
        if let Some(v) = &s.p_pr {
            let mut e = doc.create_element("w:pPr", Some(ns.into())).expect("w:pPr");
            ParagraphProperties::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:pPr");
        }
        if let Some(v) = &s.r_pr {
            let mut e = doc.create_element("w:rPr", Some(ns.into())).expect("w:rPr");
            RunProperties::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:rPr");
        }
        if let Some(v) = &s.tbl_pr {
            let mut e = doc
                .create_element("w:tblPr", Some(ns.into()))
                .expect("w:tblPr");
            TableProperties::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:tblPr");
        }
        if let Some(v) = &s.tr_pr {
            let mut e = doc
                .create_element("w:trPr", Some(ns.into()))
                .expect("w:trPr");
            TableRowProperties::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:trPr");
        }
        if let Some(v) = &s.tc_pr {
            let mut e = doc
                .create_element("w:tcPr", Some(ns.into()))
                .expect("w:tcPr");
            TableCellProperties::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:tcPr");
        }
        for tsp in &s.tbl_style_pr {
            let mut e = doc
                .create_element("w:tblStylePr", Some(ns.into()))
                .expect("w:tblStylePr");
            TableStyleProperties::append(tsp, &mut e, doc, ns);
            el.append_child(e).expect("append w:tblStylePr");
        }
    }
}

/// Append an optional `w_CT_String` element (attribute `w:val`).
fn append_w_ct_string_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<&ST_String>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        let mut e = doc
            .create_element(qname, Some(ns.into()))
            .expect("w_CT_String");
        e.set_attribute("w:val", Some(ns), Some(v.format()))
            .expect("w:val");
        el.append_child(e).expect("append w_CT_String");
    }
}

/// Append an optional on/off style element (`w_CT_OnOff` with optional
/// `w:val`; a bare element means on).
fn append_style_flag_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<ST_OnOff>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        append_onoff_el(doc, qname, &v, el, ns);
    }
}

/// Read the required `w:val` of a `w_CT_LongHexNumber` element
/// (an [`ST_LongHexNumber`]).
fn w_val_long_hex(el: &XmlElement, expected_ns: &str) -> Result<ST_LongHexNumber, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_LongHexNumber::parse(&attr.value());
        }
    }
    Err(unsupported("w:rsid requires a w:val of w_ST_LongHexNumber"))
}

/// Read the required `w:val` of a `w_CT_DecimalNumber` element
/// (an [`ST_DecimalNumber`]).
fn w_val_decimal_number(
    el: &XmlElement,
    expected_ns: &str,
) -> Result<ST_DecimalNumber, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_DecimalNumber::parse(&attr.value());
        }
    }
    Err(unsupported("w:val requires a w:val of w_ST_DecimalNumber"))
}

/// Append an optional `w_CT_DecimalNumber` element (attribute `w:val`) with
/// the given qualified name.
fn append_decimal_number_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<ST_DecimalNumber>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        let mut e = doc
            .create_element(qname, Some(ns.into()))
            .expect("w_CT_DecimalNumber");
        let val = v.to_string();
        e.set_attribute("w:val", Some(ns), Some(&val))
            .expect("w:val");
        el.append_child(e).expect("append w_CT_DecimalNumber");
    }
}

/// Read the optional `w:val` attribute of an element in the given namespace.
fn w_val_optional_attr(el: &XmlElement, expected_ns: &str, name: &str) -> Option<String> {
    optional_w_attr(el, expected_ns, name)
}

/// Append an optional element with an `r:id` attribute holding an
/// [`ST_RelationshipId`] value.
fn append_rel_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<&ST_RelationshipId>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        let mut e = doc.create_element(qname, Some(ns.into())).expect("w:rel");
        e.set_attribute("r:id", Some(r_ns_for(ns)), Some(v.format()))
            .expect("r:id");
        el.append_child(e).expect("append w:rel");
    }
}

/// Append an optional element with a `w:val` attribute holding a
/// [`ST_PixelsMeasure`] value.
fn append_pixels_measure_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<ST_PixelsMeasure>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        let mut e = doc.create_element(qname, Some(ns.into())).expect("w:pixels");
        e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
            .expect("w:val");
        el.append_child(e).expect("append w:pixels");
    }
}

/// Append an optional element with a `w:val` attribute holding an
/// [`ST_FrameScrollbar`] value.
fn append_scrollbar_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<ST_FrameScrollbar>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        let mut e = doc.create_element(qname, Some(ns.into())).expect("w:scrollbar");
        e.set_attribute("w:val", Some(ns), Some(v.format()))
            .expect("w:val");
        el.append_child(e).expect("append w:scrollbar");
    }
}

/// Append an optional element with a `w:val` attribute holding an
/// [`ST_FrameLayout`] value.
fn append_frame_layout_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<ST_FrameLayout>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        let mut e = doc.create_element(qname, Some(ns.into())).expect("w:frameLayout");
        e.set_attribute("w:val", Some(ns), Some(v.format()))
            .expect("w:val");
        el.append_child(e).expect("append w:frameLayout");
    }
}

/// Append an optional element with a `w:val` attribute holding a
/// [`ST_TwipsMeasure`] value.
fn append_twips_measure_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<ST_TwipsMeasure>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        let mut e = doc.create_element(qname, Some(ns.into())).expect("w:twips");
        e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
            .expect("w:val");
        el.append_child(e).expect("append w:twips");
    }
}

/// Append an optional element with a `w:val` attribute holding an
/// [`ST_HexColor`] value.
fn append_hexcolor_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<&ST_HexColor>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        let mut e = doc.create_element(qname, Some(ns.into())).expect("w:color");
        let val = v.to_string();
        e.set_attribute("w:val", Some(ns), Some(&val))
            .expect("w:val");
        el.append_child(e).expect("append w:color");
    }
}

/// Append an optional element with a `w:val` attribute holding an
/// [`ST_SignedTwipsMeasure`] value.
fn append_signed_twips_measure_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: &ST_SignedTwipsMeasure,
    el: &mut XmlElement,
    ns: &str,
) {
    let mut e = doc.create_element(qname, Some(ns.into())).expect("w:signedTwips");
    e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
        .expect("w:val");
    el.append_child(e).expect("append w:signedTwips");
}

/// Append an optional element with a `w:val` attribute holding a border style
/// name (a [`literal_type!` value, stored verbatim]).
fn append_border_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<&ST_Border>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        let mut e = doc.create_element(qname, Some(ns.into())).expect("w:border");
        e.set_attribute("w:val", Some(ns), Some(v.format()))
            .expect("w:val");
        el.append_child(e).expect("append w:border");
    }
}

/// Append an optional element with a `w:val` attribute holding an
/// [`ST_TargetScreenSz`] value.
fn append_target_screen_sz_el(
    doc: &anyxml::tree::Document,
    qname: &str,
    v: Option<ST_TargetScreenSz>,
    el: &mut XmlElement,
    ns: &str,
) {
    if let Some(v) = v {
        let mut e = doc.create_element(qname, Some(ns.into())).expect("w:targetScreenSz");
        e.set_attribute("w:val", Some(ns), Some(v.format()))
            .expect("w:val");
        el.append_child(e).expect("append w:targetScreenSz");
    }
}

/// Read the required `w:val` of a `w_CT_Jc` element (an [`ST_Jc`]).
fn w_val_jc(el: &XmlElement, expected_ns: &str) -> Result<ST_Jc, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_Jc::parse(&attr.value());
        }
    }
    Err(unsupported("w:jc requires a w:val of w_ST_Jc"))
}

/// Read the required `w:val` of a `w_CT_LevelSuffix` element
/// (an [`ST_LevelSuffix`]).
fn w_val_level_suffix(
    el: &XmlElement,
    expected_ns: &str,
) -> Result<ST_LevelSuffix, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_LevelSuffix::parse(&attr.value());
        }
    }
    Err(unsupported("w:suff requires a w:val of w_ST_LevelSuffix"))
}

/// Read the required `w:val` of a `w_CT_MultiLevelType` element
/// (an [`ST_MultiLevelType`]).
fn w_val_multi_level_type(
    el: &XmlElement,
    expected_ns: &str,
) -> Result<ST_MultiLevelType, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_MultiLevelType::parse(&attr.value());
        }
    }
    Err(unsupported(
        "w:multiLevelType requires a w:val of w_ST_MultiLevelType",
    ))
}

/// A WordprocessingML numbering part (`w:numbering` element,
/// `word/numbering.xml`; ECMA-376 18.6.27).
///
/// The model mirrors `w_CT_Numbering`: zero or more picture-bullet
/// definitions ([`NumPicBullet`] / `w:numPicBullet`), zero or more abstract
/// numbering definitions ([`AbstractNum`] / `w:abstractNum`), zero or more
/// concrete numbering definitions ([`Num`] / `w:num`), and an optional
/// `w:numIdMacAtCleanup`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbering {
    conformance: ConformanceClass,
    num_pic_bullets: Vec<NumPicBullet>,
    abstract_nums: Vec<AbstractNum>,
    nums: Vec<Num>,
    num_id_mac_at_cleanup: Option<ST_DecimalNumber>,
}

impl Default for Numbering {
    fn default() -> Self {
        Self {
            conformance: ConformanceClass::Strict,
            num_pic_bullets: Vec::new(),
            abstract_nums: Vec::new(),
            nums: Vec::new(),
            num_id_mac_at_cleanup: None,
        }
    }
}

impl Numbering {
    /// Create an empty numbering part.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty numbering part targeting the given conformance class.
    /// The conformance class selects the namespace used by
    /// [`Numbering::to_xml`].
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            ..Self::default()
        }
    }

    /// The conformance class this numbering part targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The picture-bullet definitions (`w:numPicBullet*`), in declaration
    /// order.
    pub fn num_pic_bullets(&self) -> &[NumPicBullet] {
        &self.num_pic_bullets
    }

    /// The picture-bullet definitions, as a mutable slice.
    pub fn num_pic_bullets_mut(&mut self) -> &mut Vec<NumPicBullet> {
        &mut self.num_pic_bullets
    }

    /// Append a picture-bullet definition.
    pub fn push_num_pic_bullet(&mut self, v: NumPicBullet) {
        self.num_pic_bullets.push(v);
    }

    /// The picture-bullet definition with the given
    /// `w:numPicBulletId`, if any.
    pub fn num_pic_bullet_by_id(&self, num_pic_bullet_id: i64) -> Option<&NumPicBullet> {
        self.num_pic_bullets.iter().find(|npb| {
            npb.num_pic_bullet_id()
                .is_some_and(|v| v.as_i64() == num_pic_bullet_id)
        })
    }

    /// The abstract numbering definitions (`w:abstractNum*`), in declaration
    /// order.
    pub fn abstract_nums(&self) -> &[AbstractNum] {
        &self.abstract_nums
    }

    /// The abstract numbering definitions, as a mutable slice.
    pub fn abstract_nums_mut(&mut self) -> &mut Vec<AbstractNum> {
        &mut self.abstract_nums
    }

    /// Append an abstract numbering definition.
    pub fn push_abstract_num(&mut self, v: AbstractNum) {
        self.abstract_nums.push(v);
    }

    /// The abstract numbering definition with the given `w:abstractNumId`, if
    /// any.
    pub fn abstract_num_by_id(&self, abstract_num_id: i64) -> Option<&AbstractNum> {
        self.abstract_nums.iter().find(|an| {
            an.abstract_num_id()
                .is_some_and(|v| v.as_i64() == abstract_num_id)
        })
    }

    /// The concrete numbering definitions (`w:num*`), in declaration order.
    pub fn nums(&self) -> &[Num] {
        &self.nums
    }

    /// The concrete numbering definitions, as a mutable slice.
    pub fn nums_mut(&mut self) -> &mut Vec<Num> {
        &mut self.nums
    }

    /// Append a concrete numbering definition.
    pub fn push_num(&mut self, v: Num) {
        self.nums.push(v);
    }

    /// The concrete numbering definition with the given `w:numId`, if any.
    pub fn num_by_id(&self, num_id: i64) -> Option<&Num> {
        self.nums
            .iter()
            .find(|n| n.num_id().is_some_and(|v| v.as_i64() == num_id))
    }

    /// The `w:numIdMacAtCleanup` value, if present.
    pub fn num_id_mac_at_cleanup(&self) -> Option<ST_DecimalNumber> {
        self.num_id_mac_at_cleanup
    }

    /// Set `w:numIdMacAtCleanup`, or `None` to clear.
    pub fn set_num_id_mac_at_cleanup(&mut self, v: Option<ST_DecimalNumber>) {
        self.num_id_mac_at_cleanup = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        }
    }

    /// Parse a WordprocessingML numbering part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the model. Content that the current
    /// model does not implement produces [`OOXMLPartError::UnsupportedContent`].
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(
            PartName::WordprocessingMLNumberingDefinitions,
            conformance,
            xml,
        )?;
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
        if root.local_name().as_ref() != "numbering" {
            return Err(unsupported(format!(
                "expected <numbering> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "numbering root namespace {:#?} does not match conformance {conformance:?} (expected {expected_ns})",
                root.namespace_name().as_deref()
            )));
        }
        let mut num_pic_bullets = Vec::new();
        let mut abstract_nums = Vec::new();
        let mut nums = Vec::new();
        let mut num_id_mac_at_cleanup = None;
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:numbering>: <{}> is in {:?} but the numbering namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "numPicBullet" => {
                    num_pic_bullets.push(NumPicBullet::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "abstractNum" => {
                    abstract_nums.push(AbstractNum::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "num" => {
                    nums.push(Num::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "numIdMacAtCleanup" => {
                    if num_id_mac_at_cleanup.is_some() {
                        return Err(unsupported(
                            "w:numbering may contain at most one w:numIdMacAtCleanup",
                        ));
                    }
                    num_id_mac_at_cleanup = Some(w_val_decimal_number(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "numbering child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            conformance,
            num_pic_bullets,
            abstract_nums,
            nums,
            num_id_mac_at_cleanup,
        })
    }

    /// Serialize the numbering part to an XML string.
    ///
    /// The default namespace used is determined by the conformance class.
    /// Definitions that are not set are omitted.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let prefix = "w";
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("w:numbering", Some(ns.into()))
            .expect("w:numbering");
        root.declare_namespace(Some(prefix), ns).expect("xmlns:w");
        for npb in &self.num_pic_bullets {
            let mut e = doc
                .create_element("w:numPicBullet", Some(ns.into()))
                .expect("w:numPicBullet");
            NumPicBullet::append(npb, &mut e, &doc, ns);
            root.append_child(e).expect("append w:numPicBullet");
        }
        for an in &self.abstract_nums {
            let mut e = doc
                .create_element("w:abstractNum", Some(ns.into()))
                .expect("w:abstractNum");
            AbstractNum::append(an, &mut e, &doc, ns);
            root.append_child(e).expect("append w:abstractNum");
        }
        for n in &self.nums {
            let mut e = doc.create_element("w:num", Some(ns.into())).expect("w:num");
            Num::append(n, &mut e, &doc, ns);
            root.append_child(e).expect("append w:num");
        }
        if let Some(v) = self.num_id_mac_at_cleanup {
            append_decimal_number_el(&doc, "w:numIdMacAtCleanup", Some(v), &mut root, ns);
        }
        doc.append_child(root).expect("append w:numbering");
        doc.to_string()
    }
}

/// An abstract numbering definition (`w_CT_AbstractNum`): one
/// `w:abstractNum` element of the numbering part.
///
/// Defines the number format, level text, and other properties of each level
/// of a multi-level list, independent of any concrete list instance.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AbstractNum {
    /// `w:abstractNumId` — the abstract numbering identifier (required).
    abstract_num_id: Option<ST_DecimalNumber>,
    /// `w:nsid` — the namespace ID of the numbering (a hex value).
    nsid: Option<ST_LongHexNumber>,
    /// `w:multiLevelType` — the multi-level type of this definition.
    multi_level_type: Option<ST_MultiLevelType>,
    /// `w:tmpl` — the template the numbering is based on.
    tmpl: Option<ST_LongHexNumber>,
    /// `w:name` — the display name of the numbering.
    name: Option<ST_String>,
    /// `w:styleLink` — the style link for the numbering.
    style_link: Option<ST_String>,
    /// `w:numStyleLink` — the numbering style link for the numbering.
    num_style_link: Option<ST_String>,
    /// `w:lvl*` — the level definitions of this abstract numbering.
    lvl: Vec<Lvl>,
}

impl AbstractNum {
    /// Create an empty abstract numbering definition (no
    /// `w:abstractNumId`; not valid alone).
    pub fn new() -> Self {
        <Self as Default>::default()
    }

    /// Create an abstract numbering definition with the given
    /// `w:abstractNumId`.
    pub fn with_id(abstract_num_id: impl Into<ST_DecimalNumber>) -> Self {
        Self {
            abstract_num_id: Some(abstract_num_id.into()),
            ..<Self as Default>::default()
        }
    }

    /// The abstract numbering identifier (`w:abstractNumId`).
    pub fn abstract_num_id(&self) -> Option<ST_DecimalNumber> {
        self.abstract_num_id
    }

    /// Set the abstract numbering identifier, or `None` to clear.
    pub fn set_abstract_num_id(&mut self, v: Option<ST_DecimalNumber>) {
        self.abstract_num_id = v;
    }

    /// The namespace ID (`w:nsid`), if set.
    pub fn nsid(&self) -> Option<&ST_LongHexNumber> {
        self.nsid.as_ref()
    }

    /// Set the namespace ID, or `None` to clear.
    pub fn set_nsid(&mut self, v: Option<ST_LongHexNumber>) {
        self.nsid = v;
    }

    /// The multi-level type (`w:multiLevelType`), if set.
    pub fn multi_level_type(&self) -> Option<ST_MultiLevelType> {
        self.multi_level_type
    }

    /// Set the multi-level type, or `None` to clear.
    pub fn set_multi_level_type(&mut self, v: Option<ST_MultiLevelType>) {
        self.multi_level_type = v;
    }

    /// The template (`w:tmpl`), if set.
    pub fn tmpl(&self) -> Option<&ST_LongHexNumber> {
        self.tmpl.as_ref()
    }

    /// Set the template, or `None` to clear.
    pub fn set_tmpl(&mut self, v: Option<ST_LongHexNumber>) {
        self.tmpl = v;
    }

    /// The display name (`w:name`), if set.
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// Set the display name, or `None` to clear.
    pub fn set_name(&mut self, v: Option<ST_String>) {
        self.name = v;
    }

    /// The style link (`w:styleLink`), if set.
    pub fn style_link(&self) -> Option<&ST_String> {
        self.style_link.as_ref()
    }

    /// Set the style link, or `None` to clear.
    pub fn set_style_link(&mut self, v: Option<ST_String>) {
        self.style_link = v;
    }

    /// The numbering style link (`w:numStyleLink`), if set.
    pub fn num_style_link(&self) -> Option<&ST_String> {
        self.num_style_link.as_ref()
    }

    /// Set the numbering style link, or `None` to clear.
    pub fn set_num_style_link(&mut self, v: Option<ST_String>) {
        self.num_style_link = v;
    }

    /// The level definitions (`w:lvl*`), in declaration order.
    pub fn lvl(&self) -> &[Lvl] {
        &self.lvl
    }

    /// The level definitions, as a mutable slice.
    pub fn lvl_mut(&mut self) -> &mut Vec<Lvl> {
        &mut self.lvl
    }

    /// Append a level definition.
    pub fn push_lvl(&mut self, v: Lvl) {
        self.lvl.push(v);
    }

    /// The level definition for the given `w:ilvl`, if any.
    pub fn lvl_by_ilvl(&self, ilvl: i64) -> Option<&Lvl> {
        self.lvl
            .iter()
            .find(|l| l.ilvl().is_some_and(|v| v.as_i64() == ilvl))
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "abstractNum" {
            return Err(unsupported(format!(
                "expected <abstractNum> but got <{}>",
                el.local_name()
            )));
        }
        let abstract_num_id = optional_w_attr(el, expected_ns, "abstractNumId")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let mut nsid = None;
        let mut multi_level_type = None;
        let mut tmpl = None;
        let mut name = None;
        let mut style_link = None;
        let mut num_style_link = None;
        let mut lvl = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:abstractNum>: <{}> is in {:?} but the numbering namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "nsid" => {
                    nsid = Some(w_val_long_hex(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "multiLevelType" => {
                    multi_level_type = Some(w_val_multi_level_type(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "tmpl" => {
                    tmpl = Some(w_val_long_hex(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "name" => {
                    name = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "styleLink" => {
                    style_link = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "numStyleLink" => {
                    num_style_link = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "lvl" => {
                    lvl.push(Lvl::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "abstractNum child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            abstract_num_id,
            nsid,
            multi_level_type,
            tmpl,
            name,
            style_link,
            num_style_link,
            lvl,
        })
    }

    fn append(an: &AbstractNum, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = an.abstract_num_id {
            el.set_attribute("w:abstractNumId", Some(ns), Some(&v.to_string()))
                .expect("w:abstractNumId");
        }
        if let Some(v) = &an.nsid {
            let mut e = doc
                .create_element("w:nsid", Some(ns.into()))
                .expect("w:nsid");
            e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
                .expect("w:nsid val");
            el.append_child(e).expect("append w:nsid");
        }
        if let Some(v) = an.multi_level_type {
            let mut e = doc
                .create_element("w:multiLevelType", Some(ns.into()))
                .expect("w:multiLevelType");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:multiLevelType");
        }
        if let Some(v) = &an.tmpl {
            let mut e = doc
                .create_element("w:tmpl", Some(ns.into()))
                .expect("w:tmpl");
            e.set_attribute("w:val", Some(ns), Some(&v.to_string()))
                .expect("w:tmpl val");
            el.append_child(e).expect("append w:tmpl");
        }
        append_w_ct_string_el(doc, "w:name", an.name.as_ref(), el, ns);
        append_w_ct_string_el(doc, "w:styleLink", an.style_link.as_ref(), el, ns);
        append_w_ct_string_el(doc, "w:numStyleLink", an.num_style_link.as_ref(), el, ns);
        for l in &an.lvl {
            let mut e = doc.create_element("w:lvl", Some(ns.into())).expect("w:lvl");
            Lvl::append(l, &mut e, doc, ns);
            el.append_child(e).expect("append w:lvl");
        }
    }
}

/// A level definition (`w_CT_Lvl`): one `w:lvl` element of an abstract
/// numbering or a numbering-level override.
///
/// Defines the number format, level text, and other properties of a single
/// level of a list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lvl {
    /// `w:ilvl` — the level index (0-8) (required).
    ilvl: Option<ST_DecimalNumber>,
    /// `w:tplc` — the template ID of this level.
    tplc: Option<ST_LongHexNumber>,
    /// `w:tentative` — this level is tentative.
    tentative: Option<ST_OnOff>,
    /// `w:start` — the starting number of this level.
    start: Option<ST_DecimalNumber>,
    /// `w:numFmt` — the number format of this level.
    num_fmt: Option<NumFmt>,
    /// `w:lvlRestart` — the level at which this level restarts.
    lvl_restart: Option<ST_DecimalNumber>,
    /// `w:pStyle` — the paragraph style for this level.
    p_style: Option<ST_String>,
    /// `w:isLgl` — the number is displayed as legal (e.g. `1` not `one`).
    is_lgl: Option<ST_OnOff>,
    /// `w:suff` — the suffix after the number (tab, space, nothing).
    suff: Option<ST_LevelSuffix>,
    /// `w:lvlText` — the level text (the number format pattern).
    lvl_text: Option<LevelText>,
    /// `w:lvlPicBulletId` — the picture bullet for this level.
    lvl_pic_bullet_id: Option<ST_DecimalNumber>,
    /// `w:legacy` — the legacy numbering properties (transitional only).
    legacy: Option<LvlLegacy>,
    /// `w:lvlJc` — the alignment of the level.
    lvl_jc: Option<ST_Jc>,
    /// `w:pPr` — the paragraph properties of this level.
    p_pr: Option<ParagraphProperties>,
    /// `w:rPr` — the run properties of this level.
    r_pr: Option<RunProperties>,
}

impl Lvl {
    /// Create an empty level definition (no `w:ilvl`; not valid alone).
    pub fn new() -> Self {
        <Self as Default>::default()
    }

    /// Create a level definition with the given `w:ilvl`.
    pub fn with_ilvl(ilvl: impl Into<ST_DecimalNumber>) -> Self {
        Self {
            ilvl: Some(ilvl.into()),
            ..<Self as Default>::default()
        }
    }

    /// The level index (`w:ilvl`).
    pub fn ilvl(&self) -> Option<ST_DecimalNumber> {
        self.ilvl
    }

    /// Set the level index, or `None` to clear.
    pub fn set_ilvl(&mut self, v: Option<ST_DecimalNumber>) {
        self.ilvl = v;
    }

    /// The template ID (`w:tplc`), if set.
    pub fn tplc(&self) -> Option<&ST_LongHexNumber> {
        self.tplc.as_ref()
    }

    /// Set the template ID, or `None` to clear.
    pub fn set_tplc(&mut self, v: Option<ST_LongHexNumber>) {
        self.tplc = v;
    }

    /// `w:tentative`, if set.
    pub fn tentative(&self) -> Option<bool> {
        self.tentative.map(|v| v.as_bool())
    }

    /// Set `w:tentative`, or `None` to clear.
    pub fn set_tentative(&mut self, v: Option<bool>) {
        self.tentative = v.map(ST_OnOff::from);
    }

    /// The starting number (`w:start`), if set.
    pub fn start(&self) -> Option<ST_DecimalNumber> {
        self.start
    }

    /// Set the starting number, or `None` to clear.
    pub fn set_start(&mut self, v: Option<ST_DecimalNumber>) {
        self.start = v;
    }

    /// The number format (`w:numFmt`), if set.
    pub fn num_fmt(&self) -> Option<&NumFmt> {
        self.num_fmt.as_ref()
    }

    /// Set the number format, or `None` to clear.
    pub fn set_num_fmt(&mut self, v: Option<NumFmt>) {
        self.num_fmt = v;
    }

    /// The restart level (`w:lvlRestart`), if set.
    pub fn lvl_restart(&self) -> Option<ST_DecimalNumber> {
        self.lvl_restart
    }

    /// Set the restart level, or `None` to clear.
    pub fn set_lvl_restart(&mut self, v: Option<ST_DecimalNumber>) {
        self.lvl_restart = v;
    }

    /// The paragraph style for this level (`w:pStyle`), if set.
    pub fn p_style(&self) -> Option<&ST_String> {
        self.p_style.as_ref()
    }

    /// Set the paragraph style, or `None` to clear.
    pub fn set_p_style(&mut self, v: Option<ST_String>) {
        self.p_style = v;
    }

    /// `w:isLgl`, if set.
    pub fn is_lgl(&self) -> Option<bool> {
        self.is_lgl.map(|v| v.as_bool())
    }

    /// Set `w:isLgl`, or `None` to clear.
    pub fn set_is_lgl(&mut self, v: Option<bool>) {
        self.is_lgl = v.map(ST_OnOff::from);
    }

    /// The suffix after the number (`w:suff`), if set.
    pub fn suff(&self) -> Option<ST_LevelSuffix> {
        self.suff
    }

    /// Set the suffix, or `None` to clear.
    pub fn set_suff(&mut self, v: Option<ST_LevelSuffix>) {
        self.suff = v;
    }

    /// The level text (`w:lvlText`), if set.
    pub fn lvl_text(&self) -> Option<&LevelText> {
        self.lvl_text.as_ref()
    }

    /// Set the level text, or `None` to clear.
    pub fn set_lvl_text(&mut self, v: Option<LevelText>) {
        self.lvl_text = v;
    }

    /// The picture bullet ID (`w:lvlPicBulletId`), if set.
    pub fn lvl_pic_bullet_id(&self) -> Option<ST_DecimalNumber> {
        self.lvl_pic_bullet_id
    }

    /// Set the picture bullet ID, or `None` to clear.
    pub fn set_lvl_pic_bullet_id(&mut self, v: Option<ST_DecimalNumber>) {
        self.lvl_pic_bullet_id = v;
    }

    /// The legacy numbering properties (`w:legacy`, transitional only), if
    /// set.
    pub fn legacy(&self) -> Option<&LvlLegacy> {
        self.legacy.as_ref()
    }

    /// Set the legacy numbering properties, or `None` to clear.
    pub fn set_legacy(&mut self, v: Option<LvlLegacy>) {
        self.legacy = v;
    }

    /// The alignment of the level (`w:lvlJc`), if set.
    pub fn lvl_jc(&self) -> Option<ST_Jc> {
        self.lvl_jc
    }

    /// Set the alignment, or `None` to clear.
    pub fn set_lvl_jc(&mut self, v: Option<ST_Jc>) {
        self.lvl_jc = v;
    }

    /// The paragraph properties (`w:pPr`), if set.
    pub fn p_pr(&self) -> Option<&ParagraphProperties> {
        self.p_pr.as_ref()
    }

    /// Set the paragraph properties, or `None` to clear.
    pub fn set_p_pr(&mut self, v: Option<ParagraphProperties>) {
        self.p_pr = v;
    }

    /// The run properties (`w:rPr`), if set.
    pub fn r_pr(&self) -> Option<&RunProperties> {
        self.r_pr.as_ref()
    }

    /// Set the run properties, or `None` to clear.
    pub fn set_r_pr(&mut self, v: Option<RunProperties>) {
        self.r_pr = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "lvl" {
            return Err(unsupported(format!(
                "expected <lvl> but got <{}>",
                el.local_name()
            )));
        }
        let ilvl = optional_w_attr(el, expected_ns, "ilvl")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let tplc = optional_w_attr(el, expected_ns, "tplc")
            .map(|v| ST_LongHexNumber::parse(&v))
            .transpose()?;
        let tentative = optional_w_attr(el, expected_ns, "tentative")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let mut start = None;
        let mut num_fmt = None;
        let mut lvl_restart = None;
        let mut p_style = None;
        let mut is_lgl = None;
        let mut suff = None;
        let mut lvl_text = None;
        let mut lvl_pic_bullet_id = None;
        let mut legacy = None;
        let mut lvl_jc = None;
        let mut p_pr = None;
        let mut r_pr = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:lvl>: <{}> is in {:?} but the numbering namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "start" => {
                    start = Some(w_val_decimal_number(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "numFmt" => {
                    num_fmt = Some(NumFmt::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "lvlRestart" => {
                    lvl_restart = Some(w_val_decimal_number(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "pStyle" => {
                    p_style = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "isLgl" => {
                    is_lgl = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "suff" => {
                    suff = Some(w_val_level_suffix(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "lvlText" => {
                    lvl_text = Some(LevelText::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "lvlPicBulletId" => {
                    lvl_pic_bullet_id = Some(w_val_decimal_number(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "legacy" => {
                    legacy = Some(LvlLegacy::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "lvlJc" => {
                    lvl_jc = Some(w_val_jc(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "pPr" => {
                    if p_pr.is_some() {
                        return Err(unsupported("w:lvl may contain at most one w:pPr"));
                    }
                    p_pr = Some(ParagraphProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "rPr" => {
                    if r_pr.is_some() {
                        return Err(unsupported("w:lvl may contain at most one w:rPr"));
                    }
                    r_pr = Some(RunProperties::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "lvl child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            ilvl,
            tplc,
            tentative,
            start,
            num_fmt,
            lvl_restart,
            p_style,
            is_lgl,
            suff,
            lvl_text,
            lvl_pic_bullet_id,
            legacy,
            lvl_jc,
            p_pr,
            r_pr,
        })
    }

    fn append(l: &Lvl, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = l.ilvl {
            el.set_attribute("w:ilvl", Some(ns), Some(&v.to_string()))
                .expect("w:ilvl");
        }
        if let Some(v) = &l.tplc {
            el.set_attribute("w:tplc", Some(ns), Some(&v.to_string()))
                .expect("w:tplc");
        }
        set_optional_onoff(el, ns, "w:tentative", l.tentative);
        append_decimal_number_el(doc, "w:start", l.start, el, ns);
        if let Some(v) = &l.num_fmt {
            let mut e = doc
                .create_element("w:numFmt", Some(ns.into()))
                .expect("w:numFmt");
            NumFmt::append(v, &mut e, ns);
            el.append_child(e).expect("append w:numFmt");
        }
        append_decimal_number_el(doc, "w:lvlRestart", l.lvl_restart, el, ns);
        append_w_ct_string_el(doc, "w:pStyle", l.p_style.as_ref(), el, ns);
        append_style_flag_el(doc, "w:isLgl", l.is_lgl, el, ns);
        if let Some(v) = l.suff {
            let mut e = doc
                .create_element("w:suff", Some(ns.into()))
                .expect("w:suff");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:suff");
        }
        if let Some(v) = &l.lvl_text {
            let mut e = doc
                .create_element("w:lvlText", Some(ns.into()))
                .expect("w:lvlText");
            LevelText::append(v, &mut e, ns);
            el.append_child(e).expect("append w:lvlText");
        }
        append_decimal_number_el(doc, "w:lvlPicBulletId", l.lvl_pic_bullet_id, el, ns);
        if let Some(v) = &l.legacy {
            let mut e = doc
                .create_element("w:legacy", Some(ns.into()))
                .expect("w:legacy");
            LvlLegacy::append(v, &mut e, ns);
            el.append_child(e).expect("append w:legacy");
        }
        if let Some(v) = l.lvl_jc {
            let mut e = doc
                .create_element("w:lvlJc", Some(ns.into()))
                .expect("w:lvlJc");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:lvlJc");
        }
        if let Some(v) = &l.p_pr {
            let mut e = doc.create_element("w:pPr", Some(ns.into())).expect("w:pPr");
            ParagraphProperties::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:pPr");
        }
        if let Some(v) = &l.r_pr {
            let mut e = doc.create_element("w:rPr", Some(ns.into())).expect("w:rPr");
            RunProperties::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:rPr");
        }
    }
}

/// A number format (`w_CT_NumFmt`): the `w:numFmt` element of a level
/// definition, specifying the format of the level number.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NumFmt {
    /// `w:val` — the number format.
    val: Option<ST_NumberFormat>,
    /// `w:format` — the format string (custom format).
    format: Option<ST_String>,
}

impl NumFmt {
    /// Create an empty number format.
    pub fn new() -> Self {
        <Self as Default>::default()
    }

    /// Create a number format with the given [`ST_NumberFormat`].
    pub fn with_val(val: impl Into<ST_NumberFormat>) -> Self {
        Self {
            val: Some(val.into()),
            format: None,
        }
    }

    /// The number format (`w:val`).
    pub fn val(&self) -> Option<&ST_NumberFormat> {
        self.val.as_ref()
    }

    /// Set the number format, or `None` to clear.
    pub fn set_val(&mut self, v: Option<ST_NumberFormat>) {
        self.val = v;
    }

    /// The format string (`w:format`), if set.
    pub fn format(&self) -> Option<&ST_String> {
        self.format.as_ref()
    }

    /// Set the format string, or `None` to clear.
    pub fn set_format(&mut self, v: Option<ST_String>) {
        self.format = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "numFmt" {
            return Err(unsupported(format!(
                "expected <numFmt> but got <{}>",
                el.local_name()
            )));
        }
        let val = optional_w_attr(el, expected_ns, "val").map(ST_NumberFormat::new);
        let format = optional_w_attr(el, expected_ns, "format").map(ST_String::new);
        Ok(Self { val, format })
    }

    fn append(f: &NumFmt, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &f.val {
            el.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
        }
        if let Some(v) = &f.format {
            el.set_attribute("w:format", Some(ns), Some(v.format()))
                .expect("w:format");
        }
    }
}

/// A level text (`w_CT_LevelText`): the `w:lvlText` element of a level
/// definition, specifying the text (pattern) that precedes the number.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LevelText {
    /// `w:val` — the level text pattern.
    val: Option<ST_String>,
    /// `w:null` — the level text is null (the number is not displayed).
    null: Option<ST_OnOff>,
}

impl LevelText {
    /// Create an empty level text.
    pub fn new() -> Self {
        <Self as Default>::default()
    }

    /// Create a level text with the given pattern.
    pub fn with_val(val: impl Into<ST_String>) -> Self {
        Self {
            val: Some(val.into()),
            null: None,
        }
    }

    /// The level text pattern (`w:val`).
    pub fn val(&self) -> Option<&ST_String> {
        self.val.as_ref()
    }

    /// Set the level text pattern, or `None` to clear.
    pub fn set_val(&mut self, v: Option<ST_String>) {
        self.val = v;
    }

    /// `w:null`, if set.
    pub fn null(&self) -> Option<bool> {
        self.null.map(|v| v.as_bool())
    }

    /// Set `w:null`, or `None` to clear.
    pub fn set_null(&mut self, v: Option<bool>) {
        self.null = v.map(ST_OnOff::from);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "lvlText" {
            return Err(unsupported(format!(
                "expected <lvlText> but got <{}>",
                el.local_name()
            )));
        }
        let val = optional_w_attr(el, expected_ns, "val").map(ST_String::new);
        let null = optional_w_attr(el, expected_ns, "null")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        Ok(Self { val, null })
    }

    fn append(t: &LevelText, el: &mut XmlElement, ns: &str) {
        if let Some(v) = &t.val {
            el.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
        }
        if let Some(v) = t.null {
            el.set_attribute("w:null", Some(ns), Some(v.format()))
                .expect("w:null");
        }
    }
}

/// The legacy numbering properties of a level definition
/// (`w_CT_LvlLegacy`): the `w:legacy` element of a level (transitional
/// conformance only).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LvlLegacy {
    /// `w:legacy` — the legacy numbering is enabled.
    legacy: Option<ST_OnOff>,
    /// `w:legacySpace` — the legacy spacing after the number.
    legacy_space: Option<ST_TwipsMeasure>,
    /// `w:legacyIndent` — the legacy indentation of the number.
    legacy_indent: Option<ST_SignedTwipsMeasure>,
}

impl LvlLegacy {
    /// Create empty legacy numbering properties.
    pub fn new() -> Self {
        <Self as Default>::default()
    }

    /// `w:legacy`, if set.
    pub fn legacy(&self) -> Option<bool> {
        self.legacy.map(|v| v.as_bool())
    }

    /// Set `w:legacy`, or `None` to clear.
    pub fn set_legacy(&mut self, v: Option<bool>) {
        self.legacy = v.map(ST_OnOff::from);
    }

    /// The legacy spacing (`w:legacySpace`), if set.
    pub fn legacy_space(&self) -> Option<&ST_TwipsMeasure> {
        self.legacy_space.as_ref()
    }

    /// Set the legacy spacing, or `None` to clear.
    pub fn set_legacy_space(&mut self, v: Option<ST_TwipsMeasure>) {
        self.legacy_space = v;
    }

    /// The legacy indentation (`w:legacyIndent`), if set.
    pub fn legacy_indent(&self) -> Option<&ST_SignedTwipsMeasure> {
        self.legacy_indent.as_ref()
    }

    /// Set the legacy indentation, or `None` to clear.
    pub fn set_legacy_indent(&mut self, v: Option<ST_SignedTwipsMeasure>) {
        self.legacy_indent = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "legacy" {
            return Err(unsupported(format!(
                "expected <legacy> but got <{}>",
                el.local_name()
            )));
        }
        let legacy = optional_w_attr(el, expected_ns, "legacy")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let legacy_space = optional_w_attr(el, expected_ns, "legacySpace")
            .map(|v| ST_TwipsMeasure::parse(&v))
            .transpose()?;
        let legacy_indent = optional_w_attr(el, expected_ns, "legacyIndent")
            .map(|v| ST_SignedTwipsMeasure::parse(&v))
            .transpose()?;
        Ok(Self {
            legacy,
            legacy_space,
            legacy_indent,
        })
    }

    fn append(l: &LvlLegacy, el: &mut XmlElement, ns: &str) {
        set_optional_onoff(el, ns, "w:legacy", l.legacy);
        if let Some(v) = &l.legacy_space {
            el.set_attribute("w:legacySpace", Some(ns), Some(v.format()))
                .expect("w:legacySpace");
        }
        if let Some(v) = &l.legacy_indent {
            el.set_attribute("w:legacyIndent", Some(ns), Some(v.format()))
                .expect("w:legacyIndent");
        }
    }
}

/// A numbering-level override (`w_CT_NumLvl`): one `w:lvlOverride` element
/// of a concrete numbering definition, overriding a single level of the
/// referenced abstract numbering.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NumLvl {
    /// `w:ilvl` — the level index being overridden (required).
    ilvl: Option<ST_DecimalNumber>,
    /// `w:startOverride` — the starting number override for this level.
    start_override: Option<ST_DecimalNumber>,
    /// `w:lvl` — the full level definition override, if present.
    lvl: Option<Lvl>,
}

impl NumLvl {
    /// Create an empty numbering-level override (no `w:ilvl`; not valid alone).
    pub fn new() -> Self {
        <Self as Default>::default()
    }

    /// Create a numbering-level override for the given `w:ilvl`.
    pub fn with_ilvl(ilvl: impl Into<ST_DecimalNumber>) -> Self {
        Self {
            ilvl: Some(ilvl.into()),
            ..<Self as Default>::default()
        }
    }

    /// The level index being overridden (`w:ilvl`).
    pub fn ilvl(&self) -> Option<ST_DecimalNumber> {
        self.ilvl
    }

    /// Set the level index, or `None` to clear.
    pub fn set_ilvl(&mut self, v: Option<ST_DecimalNumber>) {
        self.ilvl = v;
    }

    /// The starting number override (`w:startOverride`), if set.
    pub fn start_override(&self) -> Option<ST_DecimalNumber> {
        self.start_override
    }

    /// Set the starting number override, or `None` to clear.
    pub fn set_start_override(&mut self, v: Option<ST_DecimalNumber>) {
        self.start_override = v;
    }

    /// The full level definition override (`w:lvl`), if set.
    pub fn lvl(&self) -> Option<&Lvl> {
        self.lvl.as_ref()
    }

    /// Set the level definition override, or `None` to clear.
    pub fn set_lvl(&mut self, v: Option<Lvl>) {
        self.lvl = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "lvlOverride" {
            return Err(unsupported(format!(
                "expected <lvlOverride> but got <{}>",
                el.local_name()
            )));
        }
        let ilvl = optional_w_attr(el, expected_ns, "ilvl")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let mut start_override = None;
        let mut lvl = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:lvlOverride>: <{}> is in {:?} but the numbering namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "startOverride" => {
                    start_override = Some(w_val_decimal_number(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "lvl" => {
                    if lvl.is_some() {
                        return Err(unsupported("w:lvlOverride may contain at most one w:lvl"));
                    }
                    lvl = Some(Lvl::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "lvlOverride child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            ilvl,
            start_override,
            lvl,
        })
    }

    fn append(nl: &NumLvl, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = nl.ilvl {
            el.set_attribute("w:ilvl", Some(ns), Some(&v.to_string()))
                .expect("w:ilvl");
        }
        append_decimal_number_el(doc, "w:startOverride", nl.start_override, el, ns);
        if let Some(v) = &nl.lvl {
            let mut e = doc.create_element("w:lvl", Some(ns.into())).expect("w:lvl");
            Lvl::append(v, &mut e, doc, ns);
            el.append_child(e).expect("append w:lvl");
        }
    }
}

/// A concrete numbering definition (`w_CT_Num`): one `w:num` element of the
/// numbering part, referencing an abstract numbering definition and optionally
/// overriding individual levels.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Num {
    /// `w:numId` — the numbering identifier (required).
    num_id: Option<ST_DecimalNumber>,
    /// `w:abstractNumId` — the referenced abstract numbering (required).
    abstract_num_id: Option<ST_DecimalNumber>,
    /// `w:lvlOverride*` — the level overrides of this numbering.
    lvl_override: Vec<NumLvl>,
}

impl Num {
    /// Create an empty concrete numbering definition (no `w:numId`; not valid
    /// alone).
    pub fn new() -> Self {
        <Self as Default>::default()
    }

    /// Create a concrete numbering definition with the given `w:numId`.
    pub fn with_id(num_id: impl Into<ST_DecimalNumber>) -> Self {
        Self {
            num_id: Some(num_id.into()),
            ..<Self as Default>::default()
        }
    }

    /// The numbering identifier (`w:numId`).
    pub fn num_id(&self) -> Option<ST_DecimalNumber> {
        self.num_id
    }

    /// Set the numbering identifier, or `None` to clear.
    pub fn set_num_id(&mut self, v: Option<ST_DecimalNumber>) {
        self.num_id = v;
    }

    /// The referenced abstract numbering (`w:abstractNumId`).
    pub fn abstract_num_id(&self) -> Option<ST_DecimalNumber> {
        self.abstract_num_id
    }

    /// Set the referenced abstract numbering, or `None` to clear.
    pub fn set_abstract_num_id(&mut self, v: Option<ST_DecimalNumber>) {
        self.abstract_num_id = v;
    }

    /// The level overrides (`w:lvlOverride*`), in declaration order.
    pub fn lvl_override(&self) -> &[NumLvl] {
        &self.lvl_override
    }

    /// The level overrides, as a mutable slice.
    pub fn lvl_override_mut(&mut self) -> &mut Vec<NumLvl> {
        &mut self.lvl_override
    }

    /// Append a level override.
    pub fn push_lvl_override(&mut self, v: NumLvl) {
        self.lvl_override.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "num" {
            return Err(unsupported(format!(
                "expected <num> but got <{}>",
                el.local_name()
            )));
        }
        let num_id = optional_w_attr(el, expected_ns, "numId")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let mut abstract_num_id = None;
        let mut lvl_override = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:num>: <{}> is in {:?} but the numbering namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "abstractNumId" => {
                    if abstract_num_id.is_some() {
                        return Err(unsupported("w:num may contain at most one w:abstractNumId"));
                    }
                    abstract_num_id = Some(w_val_decimal_number(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "lvlOverride" => {
                    lvl_override.push(NumLvl::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "num child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            num_id,
            abstract_num_id,
            lvl_override,
        })
    }

    fn append(n: &Num, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = n.num_id {
            el.set_attribute("w:numId", Some(ns), Some(&v.to_string()))
                .expect("w:numId");
        }
        append_decimal_number_el(doc, "w:abstractNumId", n.abstract_num_id, el, ns);
        for nl in &n.lvl_override {
            let mut e = doc
                .create_element("w:lvlOverride", Some(ns.into()))
                .expect("w:lvlOverride");
            NumLvl::append(nl, &mut e, doc, ns);
            el.append_child(e).expect("append w:lvlOverride");
        }
    }
}

/// A picture-bullet definition (`w_CT_NumPicBullet`): one `w:numPicBullet`
/// element of the numbering part, defining a picture bullet that a level can
/// reference.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NumPicBullet {
    /// `w:numPicBulletId` — the picture-bullet identifier (required).
    num_pic_bullet_id: Option<ST_DecimalNumber>,
    /// The picture (DrawingML drawing) used as the bullet.
    drawing: Option<drawingml::Drawing>,
}

impl NumPicBullet {
    /// Create an empty picture-bullet definition (no
    /// `w:numPicBulletId`; not valid alone).
    pub fn new() -> Self {
        <Self as Default>::default()
    }

    /// Create a picture-bullet definition with the given
    /// `w:numPicBulletId`.
    pub fn with_id(num_pic_bullet_id: impl Into<ST_DecimalNumber>) -> Self {
        Self {
            num_pic_bullet_id: Some(num_pic_bullet_id.into()),
            ..<Self as Default>::default()
        }
    }

    /// The picture-bullet identifier (`w:numPicBulletId`).
    pub fn num_pic_bullet_id(&self) -> Option<ST_DecimalNumber> {
        self.num_pic_bullet_id
    }

    /// Set the picture-bullet identifier, or `None` to clear.
    pub fn set_num_pic_bullet_id(&mut self, v: Option<ST_DecimalNumber>) {
        self.num_pic_bullet_id = v;
    }

    /// The picture used as the bullet, if set.
    pub fn drawing(&self) -> Option<&drawingml::Drawing> {
        self.drawing.as_ref()
    }

    /// Set the picture, or `None` to clear.
    pub fn set_drawing(&mut self, v: Option<drawingml::Drawing>) {
        self.drawing = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != "numPicBullet" {
            return Err(unsupported(format!(
                "expected <numPicBullet> but got <{}>",
                el.local_name()
            )));
        }
        let num_pic_bullet_id = optional_w_attr(el, expected_ns, "numPicBulletId")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let mut drawing = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:numPicBullet>: <{}> is in {:?} but the numbering namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "drawing" => {
                    if drawing.is_some() {
                        return Err(unsupported(
                            "w:numPicBullet may contain at most one w:drawing",
                        ));
                    }
                    drawing = Some(drawingml::Drawing::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "pict" => {
                    return Err(unsupported(
                        "w:pict (VML picture) in w:numPicBullet is not supported (yet)",
                    ));
                }
                other => {
                    return Err(unsupported(format!(
                        "numPicBullet child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            num_pic_bullet_id,
            drawing,
        })
    }

    fn append(npb: &NumPicBullet, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = npb.num_pic_bullet_id {
            el.set_attribute("w:numPicBulletId", Some(ns), Some(&v.to_string()))
                .expect("w:numPicBulletId");
        }
        if let Some(v) = &npb.drawing {
            let mut e = doc
                .create_element("w:drawing", Some(ns.into()))
                .expect("w:drawing");
            v.append(&mut e, doc, ns);
            el.append_child(e).expect("append w:drawing");
        }
    }
}

/// A single footnote (`w:footnote` element) or endnote (`w:endnote` element)
/// of a footnotes/endnotes part (`w_CT_FtnEdn`).
///
/// The attribute members are the optional `w:type` (`w_ST_FtnEdn`) and the
/// required `w:id` (`w_ST_DecimalNumber`); the element members are the
/// block-level content (`w_EG_BlockLevelElts+`), modelled as the existing
/// [`Block`] type.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FootnoteEndnote {
    /// `w:type` — the note type (separator, continuation, ...).
    t_type: Option<ST_FtnEdn>,
    /// `w:id` — the note identifier (required).
    id: Option<ST_DecimalNumber>,
    /// The block-level content of the note (paragraphs and tables).
    blocks: Vec<Block>,
}

impl FootnoteEndnote {
    /// Create a note with the given id and the given block content.
    pub fn with_id(id: impl Into<ST_DecimalNumber>, blocks: Vec<Block>) -> Self {
        Self {
            t_type: None,
            id: Some(id.into()),
            blocks,
        }
    }

    /// The note type (`w:type`), if set.
    pub fn t_type(&self) -> Option<ST_FtnEdn> {
        self.t_type
    }

    /// Set the note type, or `None` to clear.
    pub fn set_t_type(&mut self, v: Option<ST_FtnEdn>) {
        self.t_type = v;
    }

    /// The note id (`w:id`).
    pub fn id(&self) -> Option<ST_DecimalNumber> {
        self.id
    }

    /// Set the note id, or `None` to clear.
    pub fn set_id(&mut self, v: Option<ST_DecimalNumber>) {
        self.id = v;
    }

    /// The block-level content of the note (paragraphs and tables).
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The block-level content, as a mutable slice.
    pub fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    /// Append a block to the note.
    pub fn push_block(&mut self, b: Block) {
        self.blocks.push(b);
    }

    /// Append a paragraph to the note.
    pub fn push_paragraph(&mut self, p: Paragraph) {
        self.blocks.push(Block::Paragraph(p));
    }

    /// Append a table to the note.
    pub fn push_table(&mut self, t: Table) {
        self.blocks.push(Block::Table(t));
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let t_type = optional_w_attr(el, expected_ns, "type")
            .map(|v| ST_FtnEdn::parse(&v))
            .transpose()?;
        let id = optional_w_attr(el, expected_ns, "id")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let blocks = build_blocks(el, expected_ns, &[])?;
        Ok(Self { t_type, id, blocks })
    }

    fn append(
        n: &FootnoteEndnote,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
        prefix: &str,
    ) {
        if let Some(t_type) = n.t_type {
            el.set_attribute("w:type", Some(ns), Some(t_type.format()))
                .expect("w:type");
        }
        if let Some(id) = n.id {
            el.set_attribute("w:id", Some(ns), Some(&id.to_string()))
                .expect("w:id");
        }
        for b in &n.blocks {
            let mut child = create_block_element(b, doc, ns);
            append_block(b, &mut child, doc, ns, prefix);
            el.append_child(child).expect("append block");
        }
    }
}

/// The footnotes part of a WordprocessingML document (`w:footnotes` element,
/// `word/footnotes.xml`; ISO/IEC 29500-1 11.3.7).
///
/// The model mirrors `w_CT_Footnotes`: zero or more [`FootnoteEndnote`]
/// definitions (`w:footnote*`), each holding block-level content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Footnotes {
    conformance: ConformanceClass,
    notes: Vec<FootnoteEndnote>,
}

impl Default for Footnotes {
    fn default() -> Self {
        Self {
            conformance: ConformanceClass::Strict,
            notes: Vec::new(),
        }
    }
}

impl Footnotes {
    /// Create an empty footnotes part.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty footnotes part targeting the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            ..Self::default()
        }
    }

    /// The conformance class this footnotes part targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The footnote definitions (`w:footnote*`), in declaration order.
    pub fn notes(&self) -> &[FootnoteEndnote] {
        &self.notes
    }

    /// The footnote definitions, as a mutable slice.
    pub fn notes_mut(&mut self) -> &mut Vec<FootnoteEndnote> {
        &mut self.notes
    }

    /// Append a footnote definition.
    pub fn push_note(&mut self, n: FootnoteEndnote) {
        self.notes.push(n);
    }

    /// The footnote with the given id, if any.
    pub fn note_by_id(&self, id: i64) -> Option<&FootnoteEndnote> {
        self.notes
            .iter()
            .find(|n| n.id.is_some_and(|v| v.as_i64() == id))
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        }
    }

    /// Parse a WordprocessingML footnotes part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the model. Content that the current
    /// model does not implement produces [`OOXMLPartError::UnsupportedContent`].
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::WordprocessingMLFootnotes, conformance, xml)?;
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
        if root.local_name().as_ref() != "footnotes" {
            return Err(unsupported(format!(
                "expected <footnotes> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "footnotes root namespace {:#?} does not match conformance {conformance:?} (expected {expected_ns})",
                root.namespace_name().as_deref()
            )));
        }
        let mut notes = Vec::new();
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:footnotes>: <{}> is in {:?} but the footnotes namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "footnote" => {
                    notes.push(FootnoteEndnote::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "footnotes child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self { conformance, notes })
    }

    /// Serialize the footnotes part to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let prefix = "w";
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("w:footnotes", Some(ns.into()))
            .expect("w:footnotes");
        root.declare_namespace(Some(prefix), ns).expect("xmlns:w");
        for n in &self.notes {
            let mut e = doc
                .create_element("w:footnote", Some(ns.into()))
                .expect("w:footnote");
            FootnoteEndnote::append(n, &mut e, &doc, ns, prefix);
            root.append_child(e).expect("append w:footnote");
        }
        doc.append_child(root).expect("append w:footnotes");
        doc.to_string()
    }
}

/// The endnotes part of a WordprocessingML document (`w:endnotes` element,
/// `word/endnotes.xml`; ISO/IEC 29500-1 11.3.4).
///
/// The model mirrors `w_CT_Endnotes`: zero or more [`FootnoteEndnote`]
/// definitions (`w:endnote*`), each holding block-level content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endnotes {
    conformance: ConformanceClass,
    notes: Vec<FootnoteEndnote>,
}

impl Default for Endnotes {
    fn default() -> Self {
        Self {
            conformance: ConformanceClass::Strict,
            notes: Vec::new(),
        }
    }
}

impl Endnotes {
    /// Create an empty endnotes part.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty endnotes part targeting the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            ..Self::default()
        }
    }

    /// The conformance class this endnotes part targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The endnote definitions (`w:endnote*`), in declaration order.
    pub fn notes(&self) -> &[FootnoteEndnote] {
        &self.notes
    }

    /// The endnote definitions, as a mutable slice.
    pub fn notes_mut(&mut self) -> &mut Vec<FootnoteEndnote> {
        &mut self.notes
    }

    /// Append an endnote definition.
    pub fn push_note(&mut self, n: FootnoteEndnote) {
        self.notes.push(n);
    }

    /// The endnote with the given id, if any.
    pub fn note_by_id(&self, id: i64) -> Option<&FootnoteEndnote> {
        self.notes
            .iter()
            .find(|n| n.id.is_some_and(|v| v.as_i64() == id))
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        }
    }

    /// Parse a WordprocessingML endnotes part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the model. Content that the current
    /// model does not implement produces [`OOXMLPartError::UnsupportedContent`].
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::WordprocessingMLEndnotes, conformance, xml)?;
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
        if root.local_name().as_ref() != "endnotes" {
            return Err(unsupported(format!(
                "expected <endnotes> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "endnotes root namespace {:#?} does not match conformance {conformance:?} (expected {expected_ns})",
                root.namespace_name().as_deref()
            )));
        }
        let mut notes = Vec::new();
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:endnotes>: <{}> is in {:?} but the endnotes namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "endnote" => {
                    notes.push(FootnoteEndnote::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "endnotes child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self { conformance, notes })
    }

    /// Serialize the endnotes part to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let prefix = "w";
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("w:endnotes", Some(ns.into()))
            .expect("w:endnotes");
        root.declare_namespace(Some(prefix), ns).expect("xmlns:w");
        for n in &self.notes {
            let mut e = doc
                .create_element("w:endnote", Some(ns.into()))
                .expect("w:endnote");
            FootnoteEndnote::append(n, &mut e, &doc, ns, prefix);
            root.append_child(e).expect("append w:endnote");
        }
        doc.append_child(root).expect("append w:endnotes");
        doc.to_string()
    }
}

/// A comment (`w:comment` element, the child of the comments part;
/// `w_CT_Comment`).
///
/// A comment carries the track-change markup attributes (`w:id`, `w:author`,
/// and the optional `w:date`) plus the optional `w:initials` attribute, and
/// holds the block-level content of the comment body (`w_EG_BlockLevelElts*`,
/// modelled as the existing [`Block`] type).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// `w:id` — the comment identifier (required, `w_CT_Markup`).
    id: Option<ST_DecimalNumber>,
    /// `w:author` — the comment author (required, `w_CT_TrackChange`).
    author: Option<ST_String>,
    /// `w:date` — the date the comment was made (optional, `w_ST_DateTime`).
    date: Option<ST_String>,
    /// `w:initials` — the comment author's initials (optional).
    initials: Option<ST_String>,
    /// The block-level content of the comment (paragraphs and tables).
    blocks: Vec<Block>,
}

impl Comment {
    /// Create a comment with the given id, author, and block content.
    pub fn with_id(
        id: impl Into<ST_DecimalNumber>,
        author: impl Into<ST_String>,
        blocks: Vec<Block>,
    ) -> Self {
        Self {
            id: Some(id.into()),
            author: Some(author.into()),
            date: None,
            initials: None,
            blocks,
        }
    }

    /// The comment id (`w:id`).
    pub fn id(&self) -> Option<ST_DecimalNumber> {
        self.id
    }

    /// Set the comment id, or `None` to clear.
    pub fn set_id(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.id = v.map(Into::into);
    }

    /// The comment author (`w:author`).
    pub fn author(&self) -> Option<&ST_String> {
        self.author.as_ref()
    }

    /// Set the comment author, or `None` to clear.
    pub fn set_author(&mut self, v: Option<impl Into<ST_String>>) {
        self.author = v.map(Into::into);
    }

    /// The comment date (`w:date`), if set.
    pub fn date(&self) -> Option<&ST_String> {
        self.date.as_ref()
    }

    /// Set the comment date, or `None` to clear.
    pub fn set_date(&mut self, v: Option<impl Into<ST_String>>) {
        self.date = v.map(Into::into);
    }

    /// The comment author's initials (`w:initials`), if set.
    pub fn initials(&self) -> Option<&ST_String> {
        self.initials.as_ref()
    }

    /// Set the comment author's initials, or `None` to clear.
    pub fn set_initials(&mut self, v: Option<impl Into<ST_String>>) {
        self.initials = v.map(Into::into);
    }

    /// The block-level content of the comment (paragraphs and tables).
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The block-level content, as a mutable slice.
    pub fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    /// Append a block to the comment.
    pub fn push_block(&mut self, b: Block) {
        self.blocks.push(b);
    }

    /// Append a paragraph to the comment.
    pub fn push_paragraph(&mut self, p: Paragraph) {
        self.blocks.push(Block::Paragraph(p));
    }

    /// Append a table to the comment.
    pub fn push_table(&mut self, t: Table) {
        self.blocks.push(Block::Table(t));
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let id = optional_w_attr(el, expected_ns, "id")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let author = optional_w_attr(el, expected_ns, "author").map(ST_String::new);
        let date = optional_w_attr(el, expected_ns, "date").map(ST_String::new);
        let initials = optional_w_attr(el, expected_ns, "initials").map(ST_String::new);
        let blocks = build_blocks(el, expected_ns, &[])?;
        Ok(Self {
            id,
            author,
            date,
            initials,
            blocks,
        })
    }

    fn append(
        c: &Comment,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
        _prefix: &str,
    ) {
        if let Some(id) = c.id {
            el.set_attribute("w:id", Some(ns), Some(&id.to_string()))
                .expect("w:id");
        }
        if let Some(author) = &c.author {
            el.set_attribute("w:author", Some(ns), Some(author.format()))
                .expect("w:author");
        }
        if let Some(date) = &c.date {
            el.set_attribute("w:date", Some(ns), Some(date.format()))
                .expect("w:date");
        }
        if let Some(initials) = &c.initials {
            el.set_attribute("w:initials", Some(ns), Some(initials.format()))
                .expect("w:initials");
        }
        for b in &c.blocks {
            let mut child = create_block_element(b, doc, ns);
            append_block(b, &mut child, doc, ns, _prefix);
            el.append_child(child).expect("append block");
        }
    }
}

/// The track-change markup attributes shared by the revision-marking elements
/// (`w:id`, `w:author`, and the optional `w:date`), corresponding to the
/// `w_CT_TrackChange` group (ISO/IEC 29500-1 18.4.145).
///
/// The tracked-change elements (`w:ins`, `w:del`, `w:moveFrom`, `w:moveTo`,
/// the `w:cellIns`/`w:cellDel`/`w:cellMerge` cell markup, and the property
/// change elements `w:pPrChange`, `w:rPrChange`, `w:trPrChange`,
/// `w:tblPrChange`, `w:sectPrChange`, and `w:numberingChange`) all carry
/// these attributes; this struct models them once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackChange {
    /// `w:id` — the revision identifier (required, `w_CT_Markup`).
    id: Option<ST_DecimalNumber>,
    /// `w:author` — the author of the revision (required).
    author: Option<ST_String>,
    /// `w:date` — the date of the revision (optional, `w_ST_DateTime`).
    date: Option<ST_String>,
}

impl TrackChange {
    /// Create an empty track-change markup.
    pub fn new() -> Self {
        Self::default()
    }

    /// The revision identifier (`w:id`).
    pub fn id(&self) -> Option<ST_DecimalNumber> {
        self.id
    }

    /// Set the revision identifier, or `None` to clear.
    pub fn set_id(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.id = v.map(Into::into);
    }

    /// The author of the revision (`w:author`).
    pub fn author(&self) -> Option<&ST_String> {
        self.author.as_ref()
    }

    /// Set the author, or `None` to clear.
    pub fn set_author(&mut self, v: Option<impl Into<ST_String>>) {
        self.author = v.map(Into::into);
    }

    /// The date of the revision (`w:date`), if set.
    pub fn date(&self) -> Option<&ST_String> {
        self.date.as_ref()
    }

    /// Set the date, or `None` to clear.
    pub fn set_date(&mut self, v: Option<impl Into<ST_String>>) {
        self.date = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let id = optional_w_attr(el, expected_ns, "id")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?;
        let author = optional_w_attr(el, expected_ns, "author").map(ST_String::new);
        let date = optional_w_attr(el, expected_ns, "date").map(ST_String::new);
        Ok(Self { id, author, date })
    }

    fn append(&self, el: &mut XmlElement, ns: &str) {
        if let Some(id) = self.id {
            el.set_attribute("w:id", Some(ns), Some(&id.to_string()))
                .expect("w:id");
        }
        if let Some(author) = &self.author {
            el.set_attribute("w:author", Some(ns), Some(author.format()))
                .expect("w:author");
        }
        if let Some(date) = &self.date {
            el.set_attribute("w:date", Some(ns), Some(date.format()))
                .expect("w:date");
        }
    }
}

/// A run-level tracked change (`w:ins`, `w:del`, `w:moveFrom`, `w:moveTo`;
/// `w_CT_RunTrackChange`), pairing the track-change markup attributes with the
/// run content the revision encloses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedChange {
    qname: &'static str,
    markup: TrackChange,
    content: Vec<RunContent>,
}

impl TrackedChange {
    /// Create a tracked change with the given markup and content.
    pub fn new(markup: TrackChange, content: Vec<RunContent>) -> Self {
        Self {
            qname: "w:ins",
            markup,
            content,
        }
    }

    /// The schema local name of the tracked-change element (`ins`, `del`,
    /// `moveFrom`, or `moveTo`).
    pub fn local_name(&self) -> &'static str {
        match self.qname {
            "w:ins" => "ins",
            "w:del" => "del",
            "w:moveFrom" => "moveFrom",
            "w:moveTo" => "moveTo",
            _ => "ins",
        }
    }

    /// The track-change markup attributes (`w:id`, `w:author`, `w:date`).
    pub fn markup(&self) -> &TrackChange {
        &self.markup
    }

    /// The track-change markup attributes, as a mutable reference.
    pub fn markup_mut(&mut self) -> &mut TrackChange {
        &mut self.markup
    }

    /// The run content enclosed by the revision.
    pub fn content(&self) -> &[RunContent] {
        &self.content
    }

    /// The run content enclosed by the revision, as a mutable slice.
    pub fn content_mut(&mut self) -> &mut Vec<RunContent> {
        &mut self.content
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let markup = TrackChange::build(el, expected_ns)?;
        let content = build_run_content_list(el, expected_ns)?;
        Ok(Self {
            qname: tracked_change_qname(el.local_name().as_ref()),
            markup,
            content,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        self.markup.append(el, ns);
        append_run_content_list(&self.content, el, doc, ns);
    }
}

/// The comments part of a WordprocessingML document (`w:comments` element,
/// `word/comments.xml`; ISO/IEC 29500-1 11.3.6).
///
/// The model mirrors `w_CT_Comments`: zero or more [`Comment`] definitions
/// (`w:comment*`), each holding block-level content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comments {
    conformance: ConformanceClass,
    comments: Vec<Comment>,
}

impl Default for Comments {
    fn default() -> Self {
        Self {
            conformance: ConformanceClass::Strict,
            comments: Vec::new(),
        }
    }
}

impl Comments {
    /// Create an empty comments part.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty comments part targeting the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            ..Self::default()
        }
    }

    /// The conformance class this comments part targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The comment definitions (`w:comment*`), in declaration order.
    pub fn comments(&self) -> &[Comment] {
        &self.comments
    }

    /// The comment definitions, as a mutable slice.
    pub fn comments_mut(&mut self) -> &mut Vec<Comment> {
        &mut self.comments
    }

    /// Append a comment definition.
    pub fn push_comment(&mut self, c: Comment) {
        self.comments.push(c);
    }

    /// The comment with the given id, if any.
    pub fn comment_by_id(&self, id: i64) -> Option<&Comment> {
        self.comments
            .iter()
            .find(|c| c.id.is_some_and(|v| v.as_i64() == id))
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        }
    }

    /// Parse a WordprocessingML comments part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the model. Content that the current
    /// model does not implement produces [`OOXMLPartError::UnsupportedContent`].
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::WordprocessingMLComments, conformance, xml)?;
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
        if root.local_name().as_ref() != "comments" {
            return Err(unsupported(format!(
                "expected <comments> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "comments root namespace {:#?} does not match conformance {conformance:?} (expected {expected_ns})",
                root.namespace_name().as_deref()
            )));
        }
        let mut comments = Vec::new();
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:comments>: <{}> is in {:?} but the comments namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "comment" => {
                    comments.push(Comment::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "comments child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            conformance,
            comments,
        })
    }

    /// Serialize the comments part to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let prefix = "w";
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("w:comments", Some(ns.into()))
            .expect("w:comments");
        root.declare_namespace(Some(prefix), ns).expect("xmlns:w");
        for c in &self.comments {
            let mut e = doc
                .create_element("w:comment", Some(ns.into()))
                .expect("w:comment");
            Comment::append(c, &mut e, &doc, ns, prefix);
            root.append_child(e).expect("append w:comment");
        }
        doc.append_child(root).expect("append w:comments");
        doc.to_string()
    }
}

/// A header or footer reference (`w:headerReference` / `w:footerReference`
/// element, the child of `w:sectPr`; `w_CT_HdrFtrRef`).
///
/// A reference names the relationship id of the header/footer part and the kind
/// of header/footer it is (`w_ST_HdrFtr`: even, default, or first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderFooterReference {
    /// `r:id` — the relationship id of the header/footer part (required).
    rid: ST_RelationshipId,
    /// `w:type` — the kind of header/footer (required).
    t_type: ST_HdrFtr,
}

impl HeaderFooterReference {
    /// Create a header/footer reference with the given relationship id and type.
    pub fn new(rid: impl Into<ST_RelationshipId>, t_type: ST_HdrFtr) -> Self {
        Self {
            rid: rid.into(),
            t_type,
        }
    }

    /// The relationship id of the referenced header/footer part.
    pub fn rid(&self) -> &ST_RelationshipId {
        &self.rid
    }

    /// The kind of header/footer (even, default, or first).
    pub fn t_type(&self) -> ST_HdrFtr {
        self.t_type
    }

    /// Set the relationship id.
    pub fn set_rid(&mut self, v: impl Into<ST_RelationshipId>) {
        self.rid = v.into();
    }

    /// Set the kind of header/footer.
    pub fn set_t_type(&mut self, v: ST_HdrFtr) {
        self.t_type = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let rid = relationship_attr(el)
            .map(|v| ST_RelationshipId::parse(&v))
            .transpose()?
            .ok_or_else(|| unsupported("w:headerReference/w:footerReference requires r:id"))?;
        let t_type = optional_w_attr(el, expected_ns, "type")
            .map(|v| ST_HdrFtr::parse(&v))
            .transpose()?
            .ok_or_else(|| unsupported("w:headerReference/w:footerReference requires w:type"))?;
        Ok(Self { rid, t_type })
    }

    fn append(r: &HeaderFooterReference, el: &mut XmlElement, ns: &str) {
        el.set_attribute("r:id", Some(r_ns_for(ns)), Some(r.rid.format()))
            .expect("r:id");
        el.set_attribute("w:type", Some(ns), Some(r.t_type.format()))
            .expect("w:type");
    }
}

/// The header or footer part of a WordprocessingML document (`w:hdr` or
/// `w:ftr` element; `w_CT_HdrFtr`).
///
/// The model mirrors `w_CT_HdrFtr`: the block-level content of the header or
/// footer (`w_EG_BlockLevelElts+`, modelled as the existing [`Block`] type).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderFooter {
    conformance: ConformanceClass,
    blocks: Vec<Block>,
}

impl Default for HeaderFooter {
    fn default() -> Self {
        Self {
            conformance: ConformanceClass::Strict,
            blocks: Vec::new(),
        }
    }
}

impl HeaderFooter {
    /// Create an empty header/footer part.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty header/footer part targeting the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            ..Self::default()
        }
    }

    /// The conformance class this header/footer part targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The block-level content of the header/footer (paragraphs and tables).
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Whether the header/footer part has no block-level content.
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// The block-level content, as a mutable slice.
    pub fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    /// Append a block to the header/footer.
    pub fn push_block(&mut self, b: Block) {
        self.blocks.push(b);
    }

    /// Append a paragraph to the header/footer.
    pub fn push_paragraph(&mut self, p: Paragraph) {
        self.blocks.push(Block::Paragraph(p));
    }

    /// Append a table to the header/footer.
    pub fn push_table(&mut self, t: Table) {
        self.blocks.push(Block::Table(t));
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        }
    }

    /// Parse a WordprocessingML header or footer part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the model. Content that the current
    /// model does not implement produces [`OOXMLPartError::UnsupportedContent`].
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::WordprocessingMLHeader, conformance, xml)?;
        Self::build(&root, conformance, "hdr")
    }

    /// Parse a WordprocessingML footer part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the model. Content that the current
    /// model does not implement produces [`OOXMLPartError::UnsupportedContent`].
    pub fn from_footer_xml(
        xml: &str,
        conformance: ConformanceClass,
    ) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::WordprocessingMLFooter, conformance, xml)?;
        Self::build(&root, conformance, "ftr")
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
        Self::build(&root, conformance, "hdr")
    }

    fn build(
        root: &XmlElement,
        conformance: ConformanceClass,
        expected_local: &str,
    ) -> Result<Self, OOXMLPartError> {
        let expected_ns = Self::expected_ns(conformance);
        if root.local_name().as_ref() != expected_local {
            return Err(unsupported(format!(
                "expected <{expected_local}> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "{expected_local} root namespace {:#?} does not match conformance {conformance:?} (expected {expected_ns})",
                root.namespace_name().as_deref()
            )));
        }
        let blocks = build_blocks(root, expected_ns, &[])?;
        Ok(Self {
            conformance,
            blocks,
        })
    }

    /// Serialize the header/footer part to an XML string.
    ///
    /// `local` is the schema local name of the root element (`hdr` for a
    /// header, `ftr` for a footer).
    pub fn to_xml_with_local(&self, local: &str) -> String {
        let mut doc = anyxml::tree::Document::new();
        let prefix = "w";
        let ns = Self::expected_ns(self.conformance);
        let qname = format!("w:{local}");
        let mut root = doc
            .create_element(qname, Some(ns.into()))
            .expect("create header/footer root");
        root.declare_namespace(Some(prefix), ns).expect("xmlns:w");
        for b in &self.blocks {
            let mut child = create_block_element(b, &doc, ns);
            append_block(b, &mut child, &doc, ns, prefix);
            root.append_child(child).expect("append block");
        }
        doc.append_child(root).expect("append header/footer root");
        doc.to_string()
    }

    /// Serialize the header part to an XML string.
    pub fn to_xml(&self) -> String {
        self.to_xml_with_local("hdr")
    }

    /// Serialize the footer part to an XML string.
    pub fn to_footer_xml(&self) -> String {
        self.to_xml_with_local("ftr")
    }
}

/// A font signature (`w:sig` child of `w:font`; `w_CT_FontSig`).
///
/// Six eight-digit hexadecimal attributes (`w:usb0`..`w:usb3`,
/// `w:csb0`/`w:csb1`) describing the font's Unicode ranges and code-page
/// coverage. All six attributes are required by the schema; unset fields
/// default to `00000000`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontSig {
    usb0: ST_LongHexNumber,
    usb1: ST_LongHexNumber,
    usb2: ST_LongHexNumber,
    usb3: ST_LongHexNumber,
    csb0: ST_LongHexNumber,
    csb1: ST_LongHexNumber,
}

impl Default for FontSig {
    fn default() -> Self {
        let zero = ST_LongHexNumber::parse("00000000").expect("eight hex digits");
        Self {
            usb0: zero.clone(),
            usb1: zero.clone(),
            usb2: zero.clone(),
            usb3: zero.clone(),
            csb0: zero.clone(),
            csb1: zero,
        }
    }
}

impl FontSig {
    /// Create a font signature with all six values set to `00000000`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:usb0` value.
    pub fn usb0(&self) -> &ST_LongHexNumber {
        &self.usb0
    }

    /// The `w:usb1` value.
    pub fn usb1(&self) -> &ST_LongHexNumber {
        &self.usb1
    }

    /// The `w:usb2` value.
    pub fn usb2(&self) -> &ST_LongHexNumber {
        &self.usb2
    }

    /// The `w:usb3` value.
    pub fn usb3(&self) -> &ST_LongHexNumber {
        &self.usb3
    }

    /// The `w:csb0` value.
    pub fn csb0(&self) -> &ST_LongHexNumber {
        &self.csb0
    }

    /// The `w:csb1` value.
    pub fn csb1(&self) -> &ST_LongHexNumber {
        &self.csb1
    }

    /// Set the `w:usb0` value.
    pub fn set_usb0(&mut self, v: impl Into<ST_LongHexNumber>) {
        self.usb0 = v.into();
    }

    /// Set the `w:usb1` value.
    pub fn set_usb1(&mut self, v: impl Into<ST_LongHexNumber>) {
        self.usb1 = v.into();
    }

    /// Set the `w:usb2` value.
    pub fn set_usb2(&mut self, v: impl Into<ST_LongHexNumber>) {
        self.usb2 = v.into();
    }

    /// Set the `w:usb3` value.
    pub fn set_usb3(&mut self, v: impl Into<ST_LongHexNumber>) {
        self.usb3 = v.into();
    }

    /// Set the `w:csb0` value.
    pub fn set_csb0(&mut self, v: impl Into<ST_LongHexNumber>) {
        self.csb0 = v.into();
    }

    /// Set the `w:csb1` value.
    pub fn set_csb1(&mut self, v: impl Into<ST_LongHexNumber>) {
        self.csb1 = v.into();
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let parse = |name: &str| -> Result<ST_LongHexNumber, OOXMLPartError> {
            match optional_w_attr(el, expected_ns, name) {
                Some(v) => ST_LongHexNumber::parse(&v),
                None => Ok(ST_LongHexNumber::parse("00000000").expect("eight hex digits")),
            }
        };
        Ok(Self {
            usb0: parse("usb0")?,
            usb1: parse("usb1")?,
            usb2: parse("usb2")?,
            usb3: parse("usb3")?,
            csb0: parse("csb0")?,
            csb1: parse("csb1")?,
        })
    }

    fn append(sig: &FontSig, el: &mut XmlElement, ns: &str) {
        for (name, v) in [
            ("usb0", sig.usb0()),
            ("usb1", sig.usb1()),
            ("usb2", sig.usb2()),
            ("usb3", sig.usb3()),
            ("csb0", sig.csb0()),
            ("csb1", sig.csb1()),
        ] {
            el.set_attribute(&format!("w:{name}"), Some(ns), Some(v.to_string().as_str()))
                .expect(name);
        }
    }
}

/// An embedded-font relationship (`w:embedRegular` etc. child of `w:font`;
/// `w_CT_FontRel`).
///
/// Carries the relationship id (`r:id`) plus the optional `w:fontKey` GUID and
/// `w:subsetted` flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontRel {
    rid: Option<ST_RelationshipId>,
    font_key: Option<ST_Guid>,
    subsetted: Option<ST_OnOff>,
}

impl FontRel {
    /// Create an embedded-font relationship.
    pub fn new(rid: impl Into<ST_RelationshipId>) -> Self {
        Self {
            rid: Some(rid.into()),
            font_key: None,
            subsetted: None,
        }
    }

    /// The relationship id, if set.
    pub fn rid(&self) -> Option<&ST_RelationshipId> {
        self.rid.as_ref()
    }

    /// The `w:fontKey` GUID, if set.
    pub fn font_key(&self) -> Option<&ST_Guid> {
        self.font_key.as_ref()
    }

    /// The `w:subsetted` flag, if set.
    pub fn subsetted(&self) -> Option<ST_OnOff> {
        self.subsetted
    }

    /// Set the relationship id, or `None` to clear.
    pub fn set_rid(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.rid = v.map(Into::into);
    }

    /// Set the `w:fontKey` GUID, or `None` to clear.
    pub fn set_font_key(&mut self, v: Option<impl Into<ST_Guid>>) {
        self.font_key = v.map(Into::into);
    }

    /// Set the `w:subsetted` flag, or `None` to clear.
    pub fn set_subsetted(&mut self, v: Option<ST_OnOff>) {
        self.subsetted = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let rid = relationship_attr(el)
            .map(|v| ST_RelationshipId::parse(&v))
            .transpose()?;
        let font_key = optional_w_attr(el, expected_ns, "fontKey")
            .map(|v| ST_Guid::parse(&v))
            .transpose()?;
        let subsetted = optional_w_attr(el, expected_ns, "subsetted")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        Ok(Self {
            rid,
            font_key,
            subsetted,
        })
    }

    fn append(rel: &FontRel, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(rid) = &rel.rid {
            el.set_attribute("r:id", Some(r_ns_for(ns)), Some(rid.format()))
                .expect("r:id");
        }
        if let Some(k) = &rel.font_key {
            el.set_attribute("w:fontKey", Some(ns), Some(k.format()))
                .expect("w:fontKey");
        }
        if let Some(s) = rel.subsetted {
            el.set_attribute("w:subsetted", Some(ns), Some(s.format()))
                .expect("w:subsetted");
        }
        let _ = doc;
    }
}

/// A font definition in the font table (`w:font` element, the child of the
/// font table part; `w_CT_Font`).
///
/// The only required attribute is `w:name`; every child element is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Font {
    /// `w:name` — the font's name (required).
    name: Option<ST_String>,
    /// `w:altName` child (`w_CT_String` — the `w:val` attribute).
    alt_name: Option<ST_String>,
    /// `w:panose1` child (`w:val` attribute, ten hex digits).
    panose1: Option<ST_Panose>,
    /// `w:charset` child (`w:characterSet` attribute, `s_ST_String`).
    charset: Option<ST_String>,
    /// `w:family` child (`w:val` attribute).
    family: Option<ST_FontFamily>,
    /// `w:notTrueType` child (`w:val` attribute, `w_CT_OnOff`).
    not_true_type: Option<ST_OnOff>,
    /// `w:pitch` child (`w:val` attribute).
    pitch: Option<ST_Pitch>,
    /// `w:sig` child (six `w:usb`/`w:csb` attributes).
    sig: Option<FontSig>,
    /// `w:embedRegular` child.
    embed_regular: Option<FontRel>,
    /// `w:embedBold` child.
    embed_bold: Option<FontRel>,
    /// `w:embedItalic` child.
    embed_italic: Option<FontRel>,
    /// `w:embedBoldItalic` child.
    embed_bold_italic: Option<FontRel>,
}

impl Font {
    /// Create a font definition with the given name.
    pub fn with_name(name: impl Into<ST_String>) -> Self {
        Self {
            name: Some(name.into()),
            ..Self::default()
        }
    }

    /// The font name, if set.
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// The alternate font name (`w:altName` child), if set.
    pub fn alt_name(&self) -> Option<&ST_String> {
        self.alt_name.as_ref()
    }

    /// The Panose identifier (`w:panose1` child), if set.
    pub fn panose1(&self) -> Option<&ST_Panose> {
        self.panose1.as_ref()
    }

    /// The character set (`w:charset` child), if set.
    pub fn charset(&self) -> Option<&ST_String> {
        self.charset.as_ref()
    }

    /// The font family (`w:family` child), if set.
    pub fn family(&self) -> Option<ST_FontFamily> {
        self.family
    }

    /// The not-TrueType flag (`w:notTrueType` child), if set.
    pub fn not_true_type(&self) -> Option<ST_OnOff> {
        self.not_true_type
    }

    /// The pitch (`w:pitch` child), if set.
    pub fn pitch(&self) -> Option<ST_Pitch> {
        self.pitch
    }

    /// The font signature (`w:sig` child), if set.
    pub fn sig(&self) -> Option<&FontSig> {
        self.sig.as_ref()
    }

    /// The regular-weight embedded font (`w:embedRegular` child), if set.
    pub fn embed_regular(&self) -> Option<&FontRel> {
        self.embed_regular.as_ref()
    }

    /// The bold-weight embedded font (`w:embedBold` child), if set.
    pub fn embed_bold(&self) -> Option<&FontRel> {
        self.embed_bold.as_ref()
    }

    /// The italic-weight embedded font (`w:embedItalic` child), if set.
    pub fn embed_italic(&self) -> Option<&FontRel> {
        self.embed_italic.as_ref()
    }

    /// The bold-italic-weight embedded font (`w:embedBoldItalic` child), if
    /// set.
    pub fn embed_bold_italic(&self) -> Option<&FontRel> {
        self.embed_bold_italic.as_ref()
    }

    /// Set the font name, or `None` to clear.
    pub fn set_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.name = v.map(Into::into);
    }

    /// Set the alternate font name, or `None` to clear.
    pub fn set_alt_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.alt_name = v.map(Into::into);
    }

    /// Set the Panose identifier, or `None` to clear.
    pub fn set_panose1(&mut self, v: Option<impl Into<ST_Panose>>) {
        self.panose1 = v.map(Into::into);
    }

    /// Set the character set, or `None` to clear.
    pub fn set_charset(&mut self, v: Option<impl Into<ST_String>>) {
        self.charset = v.map(Into::into);
    }

    /// Set the font family, or `None` to clear.
    pub fn set_family(&mut self, v: Option<ST_FontFamily>) {
        self.family = v;
    }

    /// Set the not-TrueType flag, or `None` to clear.
    pub fn set_not_true_type(&mut self, v: Option<ST_OnOff>) {
        self.not_true_type = v;
    }

    /// Set the pitch, or `None` to clear.
    pub fn set_pitch(&mut self, v: Option<ST_Pitch>) {
        self.pitch = v;
    }

    /// Set the font signature, or `None` to clear.
    pub fn set_sig(&mut self, v: Option<FontSig>) {
        self.sig = v;
    }

    /// Set the regular-weight embedded font, or `None` to clear.
    pub fn set_embed_regular(&mut self, v: Option<FontRel>) {
        self.embed_regular = v;
    }

    /// Set the bold-weight embedded font, or `None` to clear.
    pub fn set_embed_bold(&mut self, v: Option<FontRel>) {
        self.embed_bold = v;
    }

    /// Set the italic-weight embedded font, or `None` to clear.
    pub fn set_embed_italic(&mut self, v: Option<FontRel>) {
        self.embed_italic = v;
    }

    /// Set the bold-italic-weight embedded font, or `None` to clear.
    pub fn set_embed_bold_italic(&mut self, v: Option<FontRel>) {
        self.embed_bold_italic = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut name = None;
        let mut alt_name = None;
        let mut panose1 = None;
        let mut charset = None;
        let mut family = None;
        let mut not_true_type = None;
        let mut pitch = None;
        let mut sig = None;
        let mut embed_regular = None;
        let mut embed_bold = None;
        let mut embed_italic = None;
        let mut embed_bold_italic = None;
        if let Some(v) = optional_w_attr(el, expected_ns, "name") {
            name = Some(ST_String::new(v));
        }
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:font>: <{}> is in {:?} but the font-table namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "altName" => {
                    alt_name = optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "panose1" => {
                    panose1 = optional_w_attr(&child, expected_ns, "val")
                        .map(|v| ST_Panose::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "charset" => {
                    charset = optional_w_attr(&child, expected_ns, "characterSet")
                        .map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "family" => {
                    family = optional_w_attr(&child, expected_ns, "val")
                        .map(|v| ST_FontFamily::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "notTrueType" => {
                    not_true_type = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "pitch" => {
                    pitch = optional_w_attr(&child, expected_ns, "val")
                        .map(|v| ST_Pitch::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "sig" => {
                    sig = Some(FontSig::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "embedRegular" => {
                    embed_regular = Some(FontRel::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "embedBold" => {
                    embed_bold = Some(FontRel::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "embedItalic" => {
                    embed_italic = Some(FontRel::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "embedBoldItalic" => {
                    embed_bold_italic = Some(FontRel::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "font-table font child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            name,
            alt_name,
            panose1,
            charset,
            family,
            not_true_type,
            pitch,
            sig,
            embed_regular,
            embed_bold,
            embed_italic,
            embed_bold_italic,
        })
    }

    fn append(f: &Font, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(name) = &f.name {
            el.set_attribute("w:name", Some(ns), Some(name.format()))
                .expect("w:name");
        }
        if let Some(alt) = &f.alt_name {
            let mut e = doc.create_element("w:altName", Some(ns.into())).expect("w:altName");
            e.set_attribute("w:val", Some(ns), Some(alt.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:altName");
        }
        if let Some(panose) = &f.panose1 {
            let mut e = doc.create_element("w:panose1", Some(ns.into())).expect("w:panose1");
            e.set_attribute("w:val", Some(ns), Some(panose.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:panose1");
        }
        if let Some(charset) = &f.charset {
            let mut e = doc.create_element("w:charset", Some(ns.into())).expect("w:charset");
            e.set_attribute("w:characterSet", Some(ns), Some(charset.format()))
                .expect("w:characterSet");
            el.append_child(e).expect("append w:charset");
        }
        if let Some(family) = f.family {
            let mut e = doc.create_element("w:family", Some(ns.into())).expect("w:family");
            e.set_attribute("w:val", Some(ns), Some(family.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:family");
        }
        if let Some(nott) = f.not_true_type {
            let mut e = doc.create_element("w:notTrueType", Some(ns.into())).expect("w:notTrueType");
            e.set_attribute("w:val", Some(ns), Some(nott.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:notTrueType");
        }
        if let Some(pitch) = f.pitch {
            let mut e = doc.create_element("w:pitch", Some(ns.into())).expect("w:pitch");
            e.set_attribute("w:val", Some(ns), Some(pitch.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:pitch");
        }
        if let Some(sig) = &f.sig {
            let mut e = doc.create_element("w:sig", Some(ns.into())).expect("w:sig");
            FontSig::append(sig, &mut e, ns);
            el.append_child(e).expect("append w:sig");
        }
        for (rel, qname) in [
            (&f.embed_regular, "w:embedRegular"),
            (&f.embed_bold, "w:embedBold"),
            (&f.embed_italic, "w:embedItalic"),
            (&f.embed_bold_italic, "w:embedBoldItalic"),
        ] {
            if let Some(rel) = rel {
                let mut e = doc.create_element(qname, Some(ns.into())).expect(qname);
                FontRel::append(rel, &mut e, doc, ns);
                el.append_child(e).expect(qname);
            }
        }
    }
}

/// The font table part of a WordprocessingML document (`w:fonts` element;
/// `w_CT_FontsList`).
///
/// The model mirrors `w_CT_FontsList`: a sequence of `w:font` definitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontTable {
    conformance: ConformanceClass,
    fonts: Vec<Font>,
}

impl Default for FontTable {
    fn default() -> Self {
        Self {
            conformance: ConformanceClass::Strict,
            fonts: Vec::new(),
        }
    }
}

impl FontTable {
    /// Create an empty font table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty font table targeting the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            ..Self::default()
        }
    }

    /// The conformance class this font table targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The font definitions (`w:font*`), in declaration order.
    pub fn fonts(&self) -> &[Font] {
        &self.fonts
    }

    /// The font definitions, as a mutable slice.
    pub fn fonts_mut(&mut self) -> &mut Vec<Font> {
        &mut self.fonts
    }

    /// Append a font definition.
    pub fn push_font(&mut self, f: Font) {
        self.fonts.push(f);
    }

    /// The font with the given name, if any.
    pub fn font_by_name(&self, name: &str) -> Option<&Font> {
        self.fonts
            .iter()
            .find(|f| f.name.as_ref().is_some_and(|v| v.format() == name))
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        }
    }

    /// Parse a WordprocessingML font table part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the model. Content that the current
    /// model does not implement produces [`OOXMLPartError::UnsupportedContent`].
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::WordprocessingMLFontTable, conformance, xml)?;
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
        if root.local_name().as_ref() != "fonts" {
            return Err(unsupported(format!(
                "expected <fonts> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "fonts root namespace {:#?} does not match conformance {conformance:?} (expected {expected_ns})",
                root.namespace_name().as_deref()
            )));
        }
        let mut fonts = Vec::new();
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:fonts>: <{}> is in {:?} but the font-table namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "font" => {
                    fonts.push(Font::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "font-table child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self { conformance, fonts })
    }

    /// Serialize the font table part to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let prefix = "w";
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("w:fonts", Some(ns.into()))
            .expect("w:fonts");
        root.declare_namespace(Some(prefix), ns).expect("xmlns:w");
        for f in &self.fonts {
            let mut e = doc
                .create_element("w:font", Some(ns.into()))
                .expect("w:font");
            Font::append(f, &mut e, &doc, ns);
            root.append_child(e).expect("append w:font");
        }
        doc.append_child(root).expect("append w:fonts");
        doc.to_string()
    }
}

/// A frameset frame (`w:frame` child of `w:frameset`; `w_CT_Frame`).
///
/// A frame locates another WordprocessingML package (the frame content) through
/// a relationship; the relationship is external per ISO/IEC 29500-1 §11.5.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frame {
    /// `w:sz` child — the frame size (`w_CT_String`).
    sz: Option<ST_String>,
    /// `w:name` child — the frame name (`w_CT_String`).
    name: Option<ST_String>,
    /// `w:title` child — the frame title (`w_CT_String`).
    title: Option<ST_String>,
    /// `w:longDesc` child — the long description (`w_CT_Rel`).
    long_desc: Option<ST_RelationshipId>,
    /// `w:sourceFileName` child — the frame source (`w_CT_Rel`).
    source_file_name: Option<ST_RelationshipId>,
    /// `w:marW` child — the left/right margin in pixels.
    mar_w: Option<ST_PixelsMeasure>,
    /// `w:marH` child — the top/bottom margin in pixels.
    mar_h: Option<ST_PixelsMeasure>,
    /// `w:scrollbar` child — the scrollbar visibility.
    scrollbar: Option<ST_FrameScrollbar>,
    /// `w:noResizeAllowed` child — disallow resizing.
    no_resize_allowed: Option<ST_OnOff>,
    /// `w:linkedToFile` child — the frame is linked to its source file.
    linked_to_file: Option<ST_OnOff>,
}

impl Frame {
    /// Create an empty frame.
    pub fn new() -> Self {
        Self::default()
    }

    /// The frame size (`w:sz` child), if set.
    pub fn sz(&self) -> Option<&ST_String> {
        self.sz.as_ref()
    }

    /// The frame name (`w:name` child), if set.
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// The frame title (`w:title` child), if set.
    pub fn title(&self) -> Option<&ST_String> {
        self.title.as_ref()
    }

    /// The long description (`w:longDesc` child), if set.
    pub fn long_desc(&self) -> Option<&ST_RelationshipId> {
        self.long_desc.as_ref()
    }

    /// The frame source (`w:sourceFileName` child), if set.
    pub fn source_file_name(&self) -> Option<&ST_RelationshipId> {
        self.source_file_name.as_ref()
    }

    /// The left/right margin (`w:marW` child), if set.
    pub fn mar_w(&self) -> Option<ST_PixelsMeasure> {
        self.mar_w
    }

    /// The top/bottom margin (`w:marH` child), if set.
    pub fn mar_h(&self) -> Option<ST_PixelsMeasure> {
        self.mar_h
    }

    /// The scrollbar visibility (`w:scrollbar` child), if set.
    pub fn scrollbar(&self) -> Option<ST_FrameScrollbar> {
        self.scrollbar
    }

    /// The no-resize-allowed flag (`w:noResizeAllowed` child), if set.
    pub fn no_resize_allowed(&self) -> Option<ST_OnOff> {
        self.no_resize_allowed
    }

    /// The linked-to-file flag (`w:linkedToFile` child), if set.
    pub fn linked_to_file(&self) -> Option<ST_OnOff> {
        self.linked_to_file
    }

    /// Set the frame size, or `None` to clear.
    pub fn set_sz(&mut self, v: Option<impl Into<ST_String>>) {
        self.sz = v.map(Into::into);
    }

    /// Set the frame name, or `None` to clear.
    pub fn set_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.name = v.map(Into::into);
    }

    /// Set the frame title, or `None` to clear.
    pub fn set_title(&mut self, v: Option<impl Into<ST_String>>) {
        self.title = v.map(Into::into);
    }

    /// Set the long description, or `None` to clear.
    pub fn set_long_desc(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.long_desc = v.map(Into::into);
    }

    /// Set the frame source, or `None` to clear.
    pub fn set_source_file_name(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.source_file_name = v.map(Into::into);
    }

    /// Set the left/right margin, or `None` to clear.
    pub fn set_mar_w(&mut self, v: Option<impl Into<ST_PixelsMeasure>>) {
        self.mar_w = v.map(Into::into);
    }

    /// Set the top/bottom margin, or `None` to clear.
    pub fn set_mar_h(&mut self, v: Option<impl Into<ST_PixelsMeasure>>) {
        self.mar_h = v.map(Into::into);
    }

    /// Set the scrollbar visibility, or `None` to clear.
    pub fn set_scrollbar(&mut self, v: Option<ST_FrameScrollbar>) {
        self.scrollbar = v;
    }

    /// Set the no-resize-allowed flag, or `None` to clear.
    pub fn set_no_resize_allowed(&mut self, v: Option<ST_OnOff>) {
        self.no_resize_allowed = v;
    }

    /// Set the linked-to-file flag, or `None` to clear.
    pub fn set_linked_to_file(&mut self, v: Option<ST_OnOff>) {
        self.linked_to_file = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:frame>: <{}> is in {:?} but the web-settings namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "sz" => {
                    this.sz = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "name" => {
                    this.name = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "title" => {
                    this.title = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "longDesc" => {
                    this.long_desc = relationship_attr(&child).map(ST_RelationshipId::new);
                    cursor = child.next_element_sibling();
                }
                "sourceFileName" => {
                    this.source_file_name = relationship_attr(&child).map(ST_RelationshipId::new);
                    cursor = child.next_element_sibling();
                }
                "marW" => {
                    this.mar_w = w_val_optional_attr(&child, expected_ns, "val")
                        .map(|v| ST_PixelsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "marH" => {
                    this.mar_h = w_val_optional_attr(&child, expected_ns, "val")
                        .map(|v| ST_PixelsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "scrollbar" => {
                    this.scrollbar = w_val_optional_attr(&child, expected_ns, "val")
                        .map(|v| ST_FrameScrollbar::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "noResizeAllowed" => {
                    this.no_resize_allowed = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "linkedToFile" => {
                    this.linked_to_file = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "web-settings frame child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(f: &Frame, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        append_w_ct_string_el(doc, "w:sz", f.sz.as_ref(), el, ns);
        append_w_ct_string_el(doc, "w:name", f.name.as_ref(), el, ns);
        append_w_ct_string_el(doc, "w:title", f.title.as_ref(), el, ns);
        append_rel_el(doc, "w:longDesc", f.long_desc.as_ref(), el, ns);
        append_rel_el(doc, "w:sourceFileName", f.source_file_name.as_ref(), el, ns);
        append_pixels_measure_el(doc, "w:marW", f.mar_w, el, ns);
        append_pixels_measure_el(doc, "w:marH", f.mar_h, el, ns);
        append_scrollbar_el(doc, "w:scrollbar", f.scrollbar, el, ns);
        append_style_flag_el(doc, "w:noResizeAllowed", f.no_resize_allowed, el, ns);
        append_style_flag_el(doc, "w:linkedToFile", f.linked_to_file, el, ns);
    }
}

/// A frameset (`w:frameset` child of the Web Settings part; `w_CT_Frameset`).
///
/// A frameset locates and places other WordprocessingML packages (frames), or
/// nests further framesets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frameset {
    /// `w:sz` child — the frameset size (`w_CT_String`).
    sz: Option<ST_String>,
    /// `w:framesetSplitbar` child — the split bar between frames.
    frameset_splitbar: Option<FramesetSplitbar>,
    /// `w:frameLayout` child — the layout of the frames.
    frame_layout: Option<ST_FrameLayout>,
    /// `w:title` child — the frameset title (`w_CT_String`).
    title: Option<ST_String>,
    /// Nested framesets (`w:frameset*`).
    framesets: Vec<Frameset>,
    /// Frames (`w:frame*`).
    frames: Vec<Frame>,
}

impl Frameset {
    /// Create an empty frameset.
    pub fn new() -> Self {
        Self::default()
    }

    /// The frameset size (`w:sz` child), if set.
    pub fn sz(&self) -> Option<&ST_String> {
        self.sz.as_ref()
    }

    /// The frameset split bar (`w:framesetSplitbar` child), if set.
    pub fn frameset_splitbar(&self) -> Option<&FramesetSplitbar> {
        self.frameset_splitbar.as_ref()
    }

    /// The frame layout (`w:frameLayout` child), if set.
    pub fn frame_layout(&self) -> Option<ST_FrameLayout> {
        self.frame_layout
    }

    /// The frameset title (`w:title` child), if set.
    pub fn title(&self) -> Option<&ST_String> {
        self.title.as_ref()
    }

    /// The nested framesets, in declaration order.
    pub fn framesets(&self) -> &[Frameset] {
        &self.framesets
    }

    /// The nested framesets, as a mutable slice.
    pub fn framesets_mut(&mut self) -> &mut Vec<Frameset> {
        &mut self.framesets
    }

    /// The frames, in declaration order.
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    /// The frames, as a mutable slice.
    pub fn frames_mut(&mut self) -> &mut Vec<Frame> {
        &mut self.frames
    }

    /// Append a nested frameset.
    pub fn push_frameset(&mut self, f: Frameset) {
        self.framesets.push(f);
    }

    /// Append a frame.
    pub fn push_frame(&mut self, f: Frame) {
        self.frames.push(f);
    }

    /// Set the frameset size, or `None` to clear.
    pub fn set_sz(&mut self, v: Option<impl Into<ST_String>>) {
        self.sz = v.map(Into::into);
    }

    /// Set the frameset split bar, or `None` to clear.
    pub fn set_frameset_splitbar(&mut self, v: Option<FramesetSplitbar>) {
        self.frameset_splitbar = v;
    }

    /// Set the frame layout, or `None` to clear.
    pub fn set_frame_layout(&mut self, v: Option<ST_FrameLayout>) {
        self.frame_layout = v;
    }

    /// Set the frameset title, or `None` to clear.
    pub fn set_title(&mut self, v: Option<impl Into<ST_String>>) {
        self.title = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:frameset>: <{}> is in {:?} but the web-settings namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "sz" => {
                    this.sz = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "framesetSplitbar" => {
                    this.frameset_splitbar = Some(FramesetSplitbar::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "frameLayout" => {
                    this.frame_layout = w_val_optional_attr(&child, expected_ns, "val")
                        .map(|v| ST_FrameLayout::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "title" => {
                    this.title = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "frameset" => {
                    this.framesets.push(Frameset::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "frame" => {
                    this.frames.push(Frame::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "web-settings frameset child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(fs: &Frameset, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        append_w_ct_string_el(doc, "w:sz", fs.sz.as_ref(), el, ns);
        if let Some(sb) = &fs.frameset_splitbar {
            let mut e = doc
                .create_element("w:framesetSplitbar", Some(ns.into()))
                .expect("w:framesetSplitbar");
            FramesetSplitbar::append(sb, &mut e, doc, ns);
            el.append_child(e).expect("append w:framesetSplitbar");
        }
        append_frame_layout_el(doc, "w:frameLayout", fs.frame_layout, el, ns);
        append_w_ct_string_el(doc, "w:title", fs.title.as_ref(), el, ns);
        for fs2 in &fs.framesets {
            let mut e = doc
                .create_element("w:frameset", Some(ns.into()))
                .expect("w:frameset");
            Frameset::append(fs2, &mut e, doc, ns);
            el.append_child(e).expect("append w:frameset");
        }
        for f in &fs.frames {
            let mut e = doc
                .create_element("w:frame", Some(ns.into()))
                .expect("w:frame");
            Frame::append(f, &mut e, doc, ns);
            el.append_child(e).expect("append w:frame");
        }
    }
}

/// The split bar between frames in a frameset (`w:framesetSplitbar` child of
/// `w:frameset`; `w_CT_FramesetSplitbar`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FramesetSplitbar {
    /// `w:w` child — the split bar width in twips.
    w: Option<ST_TwipsMeasure>,
    /// `w:color` child — the split bar colour.
    color: Option<ST_HexColor>,
    /// `w:noBorder` child — hide the split bar border.
    no_border: Option<ST_OnOff>,
    /// `w:flatBorders` child — use flat borders.
    flat_borders: Option<ST_OnOff>,
}

impl FramesetSplitbar {
    /// Create an empty split bar.
    pub fn new() -> Self {
        Self::default()
    }

    /// The split bar width (`w:w` child), if set.
    pub fn w(&self) -> Option<ST_TwipsMeasure> {
        self.w.clone()
    }

    /// The split bar colour (`w:color` child), if set.
    pub fn color(&self) -> Option<&ST_HexColor> {
        self.color.as_ref()
    }

    /// The no-border flag (`w:noBorder` child), if set.
    pub fn no_border(&self) -> Option<ST_OnOff> {
        self.no_border
    }

    /// The flat-borders flag (`w:flatBorders` child), if set.
    pub fn flat_borders(&self) -> Option<ST_OnOff> {
        self.flat_borders
    }

    /// Set the split bar width, or `None` to clear.
    pub fn set_w(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.w = v.map(Into::into);
    }

    /// Set the split bar colour, or `None` to clear.
    pub fn set_color(&mut self, v: Option<impl Into<ST_HexColor>>) {
        self.color = v.map(Into::into);
    }

    /// Set the no-border flag, or `None` to clear.
    pub fn set_no_border(&mut self, v: Option<ST_OnOff>) {
        self.no_border = v;
    }

    /// Set the flat-borders flag, or `None` to clear.
    pub fn set_flat_borders(&mut self, v: Option<ST_OnOff>) {
        self.flat_borders = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:framesetSplitbar>: <{}> is in {:?} but the web-settings namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "w" => {
                    this.w = w_val_optional_attr(&child, expected_ns, "val")
                        .map(|v| ST_TwipsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "color" => {
                    this.color = Some(w_val_hexcolor(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noBorder" => {
                    this.no_border = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "flatBorders" => {
                    this.flat_borders = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "web-settings splitbar child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(sb: &FramesetSplitbar, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        append_twips_measure_el(doc, "w:w", sb.w.clone(), el, ns);
        append_hexcolor_el(doc, "w:color", sb.color.as_ref(), el, ns);
        append_style_flag_el(doc, "w:noBorder", sb.no_border, el, ns);
        append_style_flag_el(doc, "w:flatBorders", sb.flat_borders, el, ns);
    }
}

/// A division (`w:div` child of `w:divs`; `w_CT_Div`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Div {
    /// `w:id` attribute — the division identifier (required).
    id: ST_DecimalNumber,
    /// `w:blockQuote` child.
    block_quote: Option<ST_OnOff>,
    /// `w:bodyDiv` child.
    body_div: Option<ST_OnOff>,
    /// `w:marLeft` child — the left margin (required).
    mar_left: ST_SignedTwipsMeasure,
    /// `w:marRight` child — the right margin (required).
    mar_right: ST_SignedTwipsMeasure,
    /// `w:marTop` child — the top margin (required).
    mar_top: ST_SignedTwipsMeasure,
    /// `w:marBottom` child — the bottom margin (required).
    mar_bottom: ST_SignedTwipsMeasure,
    /// `w:divBdr` child — the division borders.
    div_bdr: Option<DivBorders>,
    /// Nested divisions (`w:divsChild*`).
    divs_child: Vec<Divs>,
}

impl Div {
    /// Create a division with the given identifier and margins.
    pub fn new(
        id: impl Into<ST_DecimalNumber>,
        mar_left: impl Into<ST_SignedTwipsMeasure>,
        mar_right: impl Into<ST_SignedTwipsMeasure>,
        mar_top: impl Into<ST_SignedTwipsMeasure>,
        mar_bottom: impl Into<ST_SignedTwipsMeasure>,
    ) -> Self {
        Self {
            id: id.into(),
            block_quote: None,
            body_div: None,
            mar_left: mar_left.into(),
            mar_right: mar_right.into(),
            mar_top: mar_top.into(),
            mar_bottom: mar_bottom.into(),
            div_bdr: None,
            divs_child: Vec::new(),
        }
    }

    /// The division identifier (`w:id`).
    pub fn id(&self) -> &ST_DecimalNumber {
        &self.id
    }

    /// The block-quote flag (`w:blockQuote` child), if set.
    pub fn block_quote(&self) -> Option<ST_OnOff> {
        self.block_quote
    }

    /// The body-division flag (`w:bodyDiv` child), if set.
    pub fn body_div(&self) -> Option<ST_OnOff> {
        self.body_div
    }

    /// The left margin (`w:marLeft` child).
    pub fn mar_left(&self) -> &ST_SignedTwipsMeasure {
        &self.mar_left
    }

    /// The right margin (`w:marRight` child).
    pub fn mar_right(&self) -> &ST_SignedTwipsMeasure {
        &self.mar_right
    }

    /// The top margin (`w:marTop` child).
    pub fn mar_top(&self) -> &ST_SignedTwipsMeasure {
        &self.mar_top
    }

    /// The bottom margin (`w:marBottom` child).
    pub fn mar_bottom(&self) -> &ST_SignedTwipsMeasure {
        &self.mar_bottom
    }

    /// The division borders (`w:divBdr` child), if set.
    pub fn div_bdr(&self) -> Option<&DivBorders> {
        self.div_bdr.as_ref()
    }

    /// The nested divisions, in declaration order.
    pub fn divs_child(&self) -> &[Divs] {
        &self.divs_child
    }

    /// Set the block-quote flag, or `None` to clear.
    pub fn set_block_quote(&mut self, v: Option<ST_OnOff>) {
        self.block_quote = v;
    }

    /// Set the body-division flag, or `None` to clear.
    pub fn set_body_div(&mut self, v: Option<ST_OnOff>) {
        self.body_div = v;
    }

    /// Set the left margin.
    pub fn set_mar_left(&mut self, v: impl Into<ST_SignedTwipsMeasure>) {
        self.mar_left = v.into();
    }

    /// Set the right margin.
    pub fn set_mar_right(&mut self, v: impl Into<ST_SignedTwipsMeasure>) {
        self.mar_right = v.into();
    }

    /// Set the top margin.
    pub fn set_mar_top(&mut self, v: impl Into<ST_SignedTwipsMeasure>) {
        self.mar_top = v.into();
    }

    /// Set the bottom margin.
    pub fn set_mar_bottom(&mut self, v: impl Into<ST_SignedTwipsMeasure>) {
        self.mar_bottom = v.into();
    }

    /// Set the division borders, or `None` to clear.
    pub fn set_div_bdr(&mut self, v: Option<DivBorders>) {
        self.div_bdr = v;
    }

    /// Append a nested division.
    pub fn push_divs_child(&mut self, d: Divs) {
        self.divs_child.push(d);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let id = optional_w_attr(el, expected_ns, "id")
            .map(|v| ST_DecimalNumber::parse(&v))
            .transpose()?
            .ok_or_else(|| unsupported("w:div requires w:id"))?;
        let mut block_quote = None;
        let mut body_div = None;
        let mut mar_left = None;
        let mut mar_right = None;
        let mut mar_top = None;
        let mut mar_bottom = None;
        let mut div_bdr = None;
        let mut divs_child = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:div>: <{}> is in {:?} but the web-settings namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "blockQuote" => {
                    block_quote = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "bodyDiv" => {
                    body_div = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "marLeft" => {
                    mar_left = w_val_optional_attr(&child, expected_ns, "val")
                        .map(|v| ST_SignedTwipsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "marRight" => {
                    mar_right = w_val_optional_attr(&child, expected_ns, "val")
                        .map(|v| ST_SignedTwipsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "marTop" => {
                    mar_top = w_val_optional_attr(&child, expected_ns, "val")
                        .map(|v| ST_SignedTwipsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "marBottom" => {
                    mar_bottom = w_val_optional_attr(&child, expected_ns, "val")
                        .map(|v| ST_SignedTwipsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "divBdr" => {
                    div_bdr = Some(DivBorders::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "divsChild" => {
                    divs_child.push(Divs::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "web-settings div child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        let mar_left = mar_left
            .ok_or_else(|| unsupported("w:div requires w:marLeft"))?;
        let mar_right = mar_right
            .ok_or_else(|| unsupported("w:div requires w:marRight"))?;
        let mar_top = mar_top.ok_or_else(|| unsupported("w:div requires w:marTop"))?;
        let mar_bottom = mar_bottom.ok_or_else(|| unsupported("w:div requires w:marBottom"))?;
        Ok(Self {
            id,
            block_quote,
            body_div,
            mar_left,
            mar_right,
            mar_top,
            mar_bottom,
            div_bdr,
            divs_child,
        })
    }

    fn append(d: &Div, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        el.set_attribute("w:id", Some(ns), Some(&d.id.to_string()))
            .expect("w:id");
        append_style_flag_el(doc, "w:blockQuote", d.block_quote, el, ns);
        append_style_flag_el(doc, "w:bodyDiv", d.body_div, el, ns);
        append_signed_twips_measure_el(doc, "w:marLeft", &d.mar_left, el, ns);
        append_signed_twips_measure_el(doc, "w:marRight", &d.mar_right, el, ns);
        append_signed_twips_measure_el(doc, "w:marTop", &d.mar_top, el, ns);
        append_signed_twips_measure_el(doc, "w:marBottom", &d.mar_bottom, el, ns);
        if let Some(bdr) = &d.div_bdr {
            let mut e = doc
                .create_element("w:divBdr", Some(ns.into()))
                .expect("w:divBdr");
            DivBorders::append(bdr, &mut e, doc, ns);
            el.append_child(e).expect("append w:divBdr");
        }
        for dc in &d.divs_child {
            let mut e = doc
                .create_element("w:divsChild", Some(ns.into()))
                .expect("w:divsChild");
            Divs::append(dc, &mut e, doc, ns);
            el.append_child(e).expect("append w:divsChild");
        }
    }
}

/// A division border (`w:divBdr` child of `w:div`; `w_CT_DivBdr`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DivBorders {
    /// `w:top` child — the top border.
    top: Option<ST_Border>,
    /// `w:left` child — the left border.
    left: Option<ST_Border>,
    /// `w:bottom` child — the bottom border.
    bottom: Option<ST_Border>,
    /// `w:right` child — the right border.
    right: Option<ST_Border>,
}

impl DivBorders {
    /// Create empty division borders.
    pub fn new() -> Self {
        Self::default()
    }

    /// The top border, if set.
    pub fn top(&self) -> Option<&ST_Border> {
        self.top.as_ref()
    }

    /// The left border, if set.
    pub fn left(&self) -> Option<&ST_Border> {
        self.left.as_ref()
    }

    /// The bottom border, if set.
    pub fn bottom(&self) -> Option<&ST_Border> {
        self.bottom.as_ref()
    }

    /// The right border, if set.
    pub fn right(&self) -> Option<&ST_Border> {
        self.right.as_ref()
    }

    /// Set the top border, or `None` to clear.
    pub fn set_top(&mut self, v: Option<impl Into<ST_Border>>) {
        self.top = v.map(Into::into);
    }

    /// Set the left border, or `None` to clear.
    pub fn set_left(&mut self, v: Option<impl Into<ST_Border>>) {
        self.left = v.map(Into::into);
    }

    /// Set the bottom border, or `None` to clear.
    pub fn set_bottom(&mut self, v: Option<impl Into<ST_Border>>) {
        self.bottom = v.map(Into::into);
    }

    /// Set the right border, or `None` to clear.
    pub fn set_right(&mut self, v: Option<impl Into<ST_Border>>) {
        self.right = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:divBdr>: <{}> is in {:?} but the web-settings namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "top" => {
                    this.top = Some(ST_Border::parse(&w_val_optional_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:divBdr requires w:val"))?)?);
                    cursor = child.next_element_sibling();
                }
                "left" => {
                    this.left = Some(ST_Border::parse(&w_val_optional_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:divBdr requires w:val"))?)?);
                    cursor = child.next_element_sibling();
                }
                "bottom" => {
                    this.bottom = Some(ST_Border::parse(&w_val_optional_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:divBdr requires w:val"))?)?);
                    cursor = child.next_element_sibling();
                }
                "right" => {
                    this.right = Some(ST_Border::parse(&w_val_optional_attr(&child, expected_ns, "val")
                        .ok_or_else(|| unsupported("w:divBdr requires w:val"))?)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "web-settings divBdr child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(bdr: &DivBorders, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        append_border_el(doc, "w:top", bdr.top.as_ref(), el, ns);
        append_border_el(doc, "w:left", bdr.left.as_ref(), el, ns);
        append_border_el(doc, "w:bottom", bdr.bottom.as_ref(), el, ns);
        append_border_el(doc, "w:right", bdr.right.as_ref(), el, ns);
    }
}

/// A list of divisions (`w:divs` element; `w_CT_Divs`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Divs {
    divisions: Vec<Div>,
}

impl Divs {
    /// Create an empty division list.
    pub fn new() -> Self {
        Self::default()
    }

    /// The divisions, in declaration order.
    pub fn divisions(&self) -> &[Div] {
        &self.divisions
    }

    /// The divisions, as a mutable slice.
    pub fn divisions_mut(&mut self) -> &mut Vec<Div> {
        &mut self.divisions
    }

    /// Append a division.
    pub fn push_div(&mut self, d: Div) {
        self.divisions.push(d);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut divisions = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:divs>: <{}> is in {:?} but the web-settings namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "div" => {
                    divisions.push(Div::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "web-settings divs child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self { divisions })
    }

    fn append(d: &Divs, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        for div in &d.divisions {
            let mut e = doc.create_element("w:div", Some(ns.into())).expect("w:div");
            Div::append(div, &mut e, doc, ns);
            el.append_child(e).expect("append w:div");
        }
    }
}

/// The optimize-for-browser setting (`w:optimizeForBrowser` child of the Web
/// Settings part; `w_CT_OptimizeForBrowser`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptimizeForBrowser {
    /// The on/off value (`w:val`, default on).
    val: ST_OnOff,
    /// The optional `w:target` attribute.
    target: Option<ST_String>,
}

impl OptimizeForBrowser {
    /// Create the setting with the given value.
    pub fn new(val: impl Into<ST_OnOff>) -> Self {
        Self {
            val: val.into(),
            target: None,
        }
    }

    /// The on/off value.
    pub fn val(&self) -> ST_OnOff {
        self.val
    }

    /// The optional target string.
    pub fn target(&self) -> Option<&ST_String> {
        self.target.as_ref()
    }

    /// Set the on/off value.
    pub fn set_val(&mut self, v: impl Into<ST_OnOff>) {
        self.val = v.into();
    }

    /// Set the target string, or `None` to clear.
    pub fn set_target(&mut self, v: Option<impl Into<ST_String>>) {
        self.target = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let val = w_val_onoff(el, expected_ns)?;
        let target = optional_w_attr(el, expected_ns, "target").map(ST_String::new);
        Ok(Self { val, target })
    }

    fn append(o: &OptimizeForBrowser, el: &mut XmlElement, ns: &str) {
        el.set_attribute("w:val", Some(ns), Some(o.val.format()))
            .expect("w:val");
        if let Some(t) = &o.target {
            el.set_attribute("w:target", Some(ns), Some(t.format()))
                .expect("w:target");
        }
    }
}

/// The Web Settings part of a WordprocessingML document (`w:webSettings`
/// element; `w_CT_WebSettings`).
///
/// The Web Settings part carries the web-specific output settings (frameset,
/// divisions, encoding, browser optimization, and the various `doNot*` flags).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSettings {
    conformance: ConformanceClass,
    /// The `w:frameset` child, if set.
    frameset: Option<Frameset>,
    /// The `w:divs` child, if set.
    divs: Option<Divs>,
    /// The `w:encoding` child, if set.
    encoding: Option<ST_String>,
    /// The `w:optimizeForBrowser` child, if set.
    optimize_for_browser: Option<OptimizeForBrowser>,
    /// The `w:relyOnVML` child (transitional only), if set.
    rely_on_vml: Option<ST_OnOff>,
    /// The `w:allowPNG` child, if set.
    allow_png: Option<ST_OnOff>,
    /// The `w:doNotRelyOnCSS` child, if set.
    do_not_rely_on_css: Option<ST_OnOff>,
    /// The `w:doNotSaveAsSingleFile` child, if set.
    do_not_save_as_single_file: Option<ST_OnOff>,
    /// The `w:doNotOrganizeInFolder` child, if set.
    do_not_organize_in_folder: Option<ST_OnOff>,
    /// The `w:doNotUseLongFileNames` child, if set.
    do_not_use_long_file_names: Option<ST_OnOff>,
    /// The `w:pixelsPerInch` child, if set.
    pixels_per_inch: Option<ST_DecimalNumber>,
    /// The `w:targetScreenSz` child, if set.
    target_screen_sz: Option<ST_TargetScreenSz>,
    /// The `w:saveSmartTagsAsXml` child, if set.
    save_smart_tags_as_xml: Option<ST_OnOff>,
}

impl Default for WebSettings {
    fn default() -> Self {
        Self {
            conformance: ConformanceClass::Strict,
            frameset: None,
            divs: None,
            encoding: None,
            optimize_for_browser: None,
            rely_on_vml: None,
            allow_png: None,
            do_not_rely_on_css: None,
            do_not_save_as_single_file: None,
            do_not_organize_in_folder: None,
            do_not_use_long_file_names: None,
            pixels_per_inch: None,
            target_screen_sz: None,
            save_smart_tags_as_xml: None,
        }
    }
}

impl WebSettings {
    /// Create an empty Web Settings part.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty Web Settings part targeting the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            ..Self::default()
        }
    }

    /// The conformance class this part targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The frameset, if set.
    pub fn frameset(&self) -> Option<&Frameset> {
        self.frameset.as_ref()
    }

    /// The divisions, if set.
    pub fn divs(&self) -> Option<&Divs> {
        self.divs.as_ref()
    }

    /// The encoding, if set.
    pub fn encoding(&self) -> Option<&ST_String> {
        self.encoding.as_ref()
    }

    /// The optimize-for-browser setting, if set.
    pub fn optimize_for_browser(&self) -> Option<&OptimizeForBrowser> {
        self.optimize_for_browser.as_ref()
    }

    /// The rely-on-VML flag (transitional only), if set.
    pub fn rely_on_vml(&self) -> Option<ST_OnOff> {
        self.rely_on_vml
    }

    /// The allow-PNG flag, if set.
    pub fn allow_png(&self) -> Option<ST_OnOff> {
        self.allow_png
    }

    /// The do-not-rely-on-CSS flag, if set.
    pub fn do_not_rely_on_css(&self) -> Option<ST_OnOff> {
        self.do_not_rely_on_css
    }

    /// The do-not-save-as-single-file flag, if set.
    pub fn do_not_save_as_single_file(&self) -> Option<ST_OnOff> {
        self.do_not_save_as_single_file
    }

    /// The do-not-organize-in-folder flag, if set.
    pub fn do_not_organize_in_folder(&self) -> Option<ST_OnOff> {
        self.do_not_organize_in_folder
    }

    /// The do-not-use-long-file-names flag, if set.
    pub fn do_not_use_long_file_names(&self) -> Option<ST_OnOff> {
        self.do_not_use_long_file_names
    }

    /// The pixels-per-inch value, if set.
    pub fn pixels_per_inch(&self) -> Option<ST_DecimalNumber> {
        self.pixels_per_inch
    }

    /// The target screen size, if set.
    pub fn target_screen_sz(&self) -> Option<ST_TargetScreenSz> {
        self.target_screen_sz
    }

    /// The save-smart-tags-as-XML flag, if set.
    pub fn save_smart_tags_as_xml(&self) -> Option<ST_OnOff> {
        self.save_smart_tags_as_xml
    }

    /// Set the frameset, or `None` to clear.
    pub fn set_frameset(&mut self, v: Option<Frameset>) {
        self.frameset = v;
    }

    /// Set the divisions, or `None` to clear.
    pub fn set_divs(&mut self, v: Option<Divs>) {
        self.divs = v;
    }

    /// Set the encoding, or `None` to clear.
    pub fn set_encoding(&mut self, v: Option<impl Into<ST_String>>) {
        self.encoding = v.map(Into::into);
    }

    /// Set the optimize-for-browser setting, or `None` to clear.
    pub fn set_optimize_for_browser(&mut self, v: Option<OptimizeForBrowser>) {
        self.optimize_for_browser = v;
    }

    /// Set the rely-on-VML flag, or `None` to clear.
    pub fn set_rely_on_vml(&mut self, v: Option<ST_OnOff>) {
        self.rely_on_vml = v;
    }

    /// Set the allow-PNG flag, or `None` to clear.
    pub fn set_allow_png(&mut self, v: Option<ST_OnOff>) {
        self.allow_png = v;
    }

    /// Set the do-not-rely-on-CSS flag, or `None` to clear.
    pub fn set_do_not_rely_on_css(&mut self, v: Option<ST_OnOff>) {
        self.do_not_rely_on_css = v;
    }

    /// Set the do-not-save-as-single-file flag, or `None` to clear.
    pub fn set_do_not_save_as_single_file(&mut self, v: Option<ST_OnOff>) {
        self.do_not_save_as_single_file = v;
    }

    /// Set the do-not-organize-in-folder flag, or `None` to clear.
    pub fn set_do_not_organize_in_folder(&mut self, v: Option<ST_OnOff>) {
        self.do_not_organize_in_folder = v;
    }

    /// Set the do-not-use-long-file-names flag, or `None` to clear.
    pub fn set_do_not_use_long_file_names(&mut self, v: Option<ST_OnOff>) {
        self.do_not_use_long_file_names = v;
    }

    /// Set the pixels-per-inch value, or `None` to clear.
    pub fn set_pixels_per_inch(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.pixels_per_inch = v.map(Into::into);
    }

    /// Set the target screen size, or `None` to clear.
    pub fn set_target_screen_sz(&mut self, v: Option<ST_TargetScreenSz>) {
        self.target_screen_sz = v;
    }

    /// Set the save-smart-tags-as-XML flag, or `None` to clear.
    pub fn set_save_smart_tags_as_xml(&mut self, v: Option<ST_OnOff>) {
        self.save_smart_tags_as_xml = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        }
    }

    /// Parse a WordprocessingML Web Settings part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the model. Content that the current
    /// model does not implement produces [`OOXMLPartError::UnsupportedContent`].
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::WordprocessingMLWebSettings, conformance, xml)?;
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
        if root.local_name().as_ref() != "webSettings" {
            return Err(unsupported(format!(
                "expected <webSettings> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "webSettings root namespace {:#?} does not match conformance {conformance:?} (expected {expected_ns})",
                root.namespace_name().as_deref()
            )));
        }
        let mut this = Self::with_conformance(conformance);
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:webSettings>: <{}> is in {:?} but the web-settings namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "frameset" => {
                    this.frameset = Some(Frameset::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "divs" => {
                    this.divs = Some(Divs::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "encoding" => {
                    this.encoding = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "optimizeForBrowser" => {
                    this.optimize_for_browser = Some(OptimizeForBrowser::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "relyOnVML" => {
                    this.rely_on_vml = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "allowPNG" => {
                    this.allow_png = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "doNotRelyOnCSS" => {
                    this.do_not_rely_on_css = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "doNotSaveAsSingleFile" => {
                    this.do_not_save_as_single_file = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "doNotOrganizeInFolder" => {
                    this.do_not_organize_in_folder = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "doNotUseLongFileNames" => {
                    this.do_not_use_long_file_names = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "pixelsPerInch" => {
                    this.pixels_per_inch = w_val_decimal_number(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                "targetScreenSz" => {
                    this.target_screen_sz = w_val_optional_attr(&child, expected_ns, "val")
                        .map(|v| ST_TargetScreenSz::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "saveSmartTagsAsXml" => {
                    this.save_smart_tags_as_xml = w_val_onoff(&child, expected_ns).ok();
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "web-settings child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(this)
    }

    /// Serialize the Web Settings part to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let prefix = "w";
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("w:webSettings", Some(ns.into()))
            .expect("w:webSettings");
        root.declare_namespace(Some(prefix), ns).expect("xmlns:w");
        if let Some(fs) = &self.frameset {
            let mut e = doc
                .create_element("w:frameset", Some(ns.into()))
                .expect("w:frameset");
            Frameset::append(fs, &mut e, &doc, ns);
            root.append_child(e).expect("append w:frameset");
        }
        if let Some(divs) = &self.divs {
            let mut e = doc
                .create_element("w:divs", Some(ns.into()))
                .expect("w:divs");
            Divs::append(divs, &mut e, &doc, ns);
            root.append_child(e).expect("append w:divs");
        }
        append_w_ct_string_el(&doc, "w:encoding", self.encoding.as_ref(), &mut root, ns);
        if let Some(o) = &self.optimize_for_browser {
            let mut e = doc
                .create_element("w:optimizeForBrowser", Some(ns.into()))
                .expect("w:optimizeForBrowser");
            OptimizeForBrowser::append(o, &mut e, ns);
            root.append_child(e).expect("append w:optimizeForBrowser");
        }
        append_style_flag_el(&doc, "w:relyOnVML", self.rely_on_vml, &mut root, ns);
        append_style_flag_el(&doc, "w:allowPNG", self.allow_png, &mut root, ns);
        append_style_flag_el(&doc, "w:doNotRelyOnCSS", self.do_not_rely_on_css, &mut root, ns);
        append_style_flag_el(&doc, "w:doNotSaveAsSingleFile", self.do_not_save_as_single_file, &mut root, ns);
        append_style_flag_el(&doc, "w:doNotOrganizeInFolder", self.do_not_organize_in_folder, &mut root, ns);
        append_style_flag_el(&doc, "w:doNotUseLongFileNames", self.do_not_use_long_file_names, &mut root, ns);
        append_decimal_number_el(&doc, "w:pixelsPerInch", self.pixels_per_inch, &mut root, ns);
        append_target_screen_sz_el(&doc, "w:targetScreenSz", self.target_screen_sz, &mut root, ns);
        append_style_flag_el(&doc, "w:saveSmartTagsAsXml", self.save_smart_tags_as_xml, &mut root, ns);
        doc.append_child(root).expect("append w:webSettings");
        doc.to_string()
    }
}
// BEGIN generated wml settings section
/// ProofState (`w_CT_Proof`): the proofreading state of a document region
/// (the `w:proofState` child of document settings).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProofState {
    /// The `w:spelling` attribute.
    spelling: Option<ST_Proof>,
    /// The `w:grammar` attribute.
    grammar: Option<ST_Proof>,
}

impl ProofState {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:spelling` attribute, if set.
    pub fn spelling(&self) -> Option<&ST_Proof> {
        self.spelling.as_ref()
    }

    /// Set the `w:spelling` attribute.
    pub fn set_spelling(&mut self, v: Option<impl Into<ST_Proof>>) {
        self.spelling = v.map(Into::into);
    }

    /// The `w:grammar` attribute, if set.
    pub fn grammar(&self) -> Option<&ST_Proof> {
        self.grammar.as_ref()
    }

    /// Set the `w:grammar` attribute.
    pub fn set_grammar(&mut self, v: Option<impl Into<ST_Proof>>) {
        self.grammar = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            spelling: optional_w_attr(el, expected_ns, "spelling")
                .and_then(|v| ST_Proof::parse(&v).ok()),
            grammar: optional_w_attr(el, expected_ns, "grammar")
                .and_then(|v| ST_Proof::parse(&v).ok()),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.spelling {
            el.set_attribute("w:spelling", Some(ns), Some(v.format()))
                .expect("w:spelling");
        }
        if let Some(v) = &self.grammar {
            el.set_attribute("w:grammar", Some(ns), Some(v.format()))
                .expect("w:grammar");
        }
    }
}

/// DocumentProtection (w_CT_DocProtect): the document protection settings (`w:documentProtection`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentProtection {
    /// The `w:edit` attribute.
    edit: Option<ST_DocProtect>,
    /// The `w:formatting` attribute.
    formatting: Option<ST_OnOff>,
    /// The `w:enforcement` attribute.
    enforcement: Option<ST_OnOff>,
}

impl DocumentProtection {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:edit` attribute, if set.
    pub fn edit(&self) -> Option<&ST_DocProtect> {
        self.edit.as_ref()
    }

    /// Set the `w:edit` attribute.
    pub fn set_edit(&mut self, v: Option<impl Into<ST_DocProtect>>) {
        self.edit = v.map(Into::into);
    }

    /// The `w:formatting` attribute, if set.
    pub fn formatting(&self) -> Option<&ST_OnOff> {
        self.formatting.as_ref()
    }

    /// Set the `w:formatting` attribute.
    pub fn set_formatting(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.formatting = v.map(Into::into);
    }

    /// The `w:enforcement` attribute, if set.
    pub fn enforcement(&self) -> Option<&ST_OnOff> {
        self.enforcement.as_ref()
    }

    /// Set the `w:enforcement` attribute.
    pub fn set_enforcement(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.enforcement = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            edit: optional_w_attr(el, expected_ns, "edit")
                .and_then(|v| ST_DocProtect::parse(&v).ok()),
            formatting: optional_w_attr(el, expected_ns, "formatting")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            enforcement: optional_w_attr(el, expected_ns, "enforcement")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.edit {
            el.set_attribute("w:edit", Some(ns), Some(v.format()))
                .expect("w:edit");
        }
        if let Some(v) = &self.formatting {
            el.set_attribute("w:formatting", Some(ns), Some(v.format()))
                .expect("w:formatting");
        }
        if let Some(v) = &self.enforcement {
            el.set_attribute("w:enforcement", Some(ns), Some(v.format()))
                .expect("w:enforcement");
        }
    }
}

/// WriteProtection (w_CT_WriteProtection): the write protection settings (`w:writeProtection`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WriteProtection {
    /// The `w:recommended` attribute.
    recommended: Option<ST_OnOff>,
}

impl WriteProtection {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:recommended` attribute, if set.
    pub fn recommended(&self) -> Option<&ST_OnOff> {
        self.recommended.as_ref()
    }

    /// Set the `w:recommended` attribute.
    pub fn set_recommended(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.recommended = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            recommended: optional_w_attr(el, expected_ns, "recommended")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.recommended {
            el.set_attribute("w:recommended", Some(ns), Some(v.format()))
                .expect("w:recommended");
        }
    }
}

/// Zoom (w_CT_Zoom): the zoom settings (`w:zoom`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Zoom {
    /// The `w:val` attribute.
    val: Option<ST_Zoom>,
    /// The required `w:percent` attribute.
    percent: Option<ST_MeasurementOrPercent>,
}

impl Zoom {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:val` attribute, if set.
    pub fn val(&self) -> Option<&ST_Zoom> {
        self.val.as_ref()
    }

    /// Set the `w:val` attribute.
    pub fn set_val(&mut self, v: Option<impl Into<ST_Zoom>>) {
        self.val = v.map(Into::into);
    }

    /// The `w:percent` attribute, if set.
    pub fn percent(&self) -> Option<&ST_MeasurementOrPercent> {
        self.percent.as_ref()
    }

    /// Set the `w:percent` attribute.
    pub fn set_percent(&mut self, v: Option<impl Into<ST_MeasurementOrPercent>>) {
        self.percent = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            val: optional_w_attr(el, expected_ns, "val").and_then(|v| ST_Zoom::parse(&v).ok()),
            percent: optional_w_attr(el, expected_ns, "percent").map(ST_MeasurementOrPercent::new),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.val {
            el.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
        }
        if let Some(v) = &self.percent {
            el.set_attribute("w:percent", Some(ns), Some(v.format()))
                .expect("w:percent");
        }
    }
}

/// Kinsoku (w_CT_Kinsoku): the kinsoku (line-breaking) settings (`w:noLineBreaksAfter` / `w:noLineBreaksBefore`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kinsoku {
    /// The required `w:lang` attribute.
    lang: Option<ST_Lang>,
    /// The required `w:val` attribute.
    val: Option<ST_String>,
}

impl Kinsoku {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:lang` attribute, if set.
    pub fn lang(&self) -> Option<&ST_Lang> {
        self.lang.as_ref()
    }

    /// Set the `w:lang` attribute.
    pub fn set_lang(&mut self, v: Option<impl Into<ST_Lang>>) {
        self.lang = v.map(Into::into);
    }

    /// The `w:val` attribute, if set.
    pub fn val(&self) -> Option<&ST_String> {
        self.val.as_ref()
    }

    /// Set the `w:val` attribute.
    pub fn set_val(&mut self, v: Option<impl Into<ST_String>>) {
        self.val = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            lang: optional_w_attr(el, expected_ns, "lang").and_then(|v| ST_Lang::parse(&v).ok()),
            val: optional_w_attr(el, expected_ns, "val").map(ST_String::new),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.lang {
            el.set_attribute("w:lang", Some(ns), Some(v.format()))
                .expect("w:lang");
        }
        if let Some(v) = &self.val {
            el.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
        }
    }
}

/// StylePaneFormatFilter (w_CT_StylePaneFilter): the style pane format filter (`w:stylePaneFormatFilter`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StylePaneFormatFilter {
    /// The `w:allStyles` attribute.
    all_styles: Option<ST_OnOff>,
    /// The `w:customStyles` attribute.
    custom_styles: Option<ST_OnOff>,
    /// The `w:latentStyles` attribute.
    latent_styles: Option<ST_OnOff>,
    /// The `w:stylesInUse` attribute.
    styles_in_use: Option<ST_OnOff>,
    /// The `w:headingStyles` attribute.
    heading_styles: Option<ST_OnOff>,
    /// The `w:numberingStyles` attribute.
    numbering_styles: Option<ST_OnOff>,
    /// The `w:tableStyles` attribute.
    table_styles: Option<ST_OnOff>,
    /// The `w:directFormattingOnRuns` attribute.
    direct_formatting_on_runs: Option<ST_OnOff>,
    /// The `w:directFormattingOnParagraphs` attribute.
    direct_formatting_on_paragraphs: Option<ST_OnOff>,
    /// The `w:directFormattingOnNumbering` attribute.
    direct_formatting_on_numbering: Option<ST_OnOff>,
    /// The `w:directFormattingOnTables` attribute.
    direct_formatting_on_tables: Option<ST_OnOff>,
    /// The `w:clearFormatting` attribute.
    clear_formatting: Option<ST_OnOff>,
    /// The `w:top3HeadingStyles` attribute.
    top3_heading_styles: Option<ST_OnOff>,
    /// The `w:visibleStyles` attribute.
    visible_styles: Option<ST_OnOff>,
    /// The `w:alternateStyleNames` attribute.
    alternate_style_names: Option<ST_OnOff>,
}

impl StylePaneFormatFilter {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:allStyles` attribute, if set.
    pub fn all_styles(&self) -> Option<&ST_OnOff> {
        self.all_styles.as_ref()
    }

    /// Set the `w:allStyles` attribute.
    pub fn set_all_styles(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.all_styles = v.map(Into::into);
    }

    /// The `w:customStyles` attribute, if set.
    pub fn custom_styles(&self) -> Option<&ST_OnOff> {
        self.custom_styles.as_ref()
    }

    /// Set the `w:customStyles` attribute.
    pub fn set_custom_styles(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.custom_styles = v.map(Into::into);
    }

    /// The `w:latentStyles` attribute, if set.
    pub fn latent_styles(&self) -> Option<&ST_OnOff> {
        self.latent_styles.as_ref()
    }

    /// Set the `w:latentStyles` attribute.
    pub fn set_latent_styles(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.latent_styles = v.map(Into::into);
    }

    /// The `w:stylesInUse` attribute, if set.
    pub fn styles_in_use(&self) -> Option<&ST_OnOff> {
        self.styles_in_use.as_ref()
    }

    /// Set the `w:stylesInUse` attribute.
    pub fn set_styles_in_use(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.styles_in_use = v.map(Into::into);
    }

    /// The `w:headingStyles` attribute, if set.
    pub fn heading_styles(&self) -> Option<&ST_OnOff> {
        self.heading_styles.as_ref()
    }

    /// Set the `w:headingStyles` attribute.
    pub fn set_heading_styles(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.heading_styles = v.map(Into::into);
    }

    /// The `w:numberingStyles` attribute, if set.
    pub fn numbering_styles(&self) -> Option<&ST_OnOff> {
        self.numbering_styles.as_ref()
    }

    /// Set the `w:numberingStyles` attribute.
    pub fn set_numbering_styles(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.numbering_styles = v.map(Into::into);
    }

    /// The `w:tableStyles` attribute, if set.
    pub fn table_styles(&self) -> Option<&ST_OnOff> {
        self.table_styles.as_ref()
    }

    /// Set the `w:tableStyles` attribute.
    pub fn set_table_styles(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.table_styles = v.map(Into::into);
    }

    /// The `w:directFormattingOnRuns` attribute, if set.
    pub fn direct_formatting_on_runs(&self) -> Option<&ST_OnOff> {
        self.direct_formatting_on_runs.as_ref()
    }

    /// Set the `w:directFormattingOnRuns` attribute.
    pub fn set_direct_formatting_on_runs(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.direct_formatting_on_runs = v.map(Into::into);
    }

    /// The `w:directFormattingOnParagraphs` attribute, if set.
    pub fn direct_formatting_on_paragraphs(&self) -> Option<&ST_OnOff> {
        self.direct_formatting_on_paragraphs.as_ref()
    }

    /// Set the `w:directFormattingOnParagraphs` attribute.
    pub fn set_direct_formatting_on_paragraphs(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.direct_formatting_on_paragraphs = v.map(Into::into);
    }

    /// The `w:directFormattingOnNumbering` attribute, if set.
    pub fn direct_formatting_on_numbering(&self) -> Option<&ST_OnOff> {
        self.direct_formatting_on_numbering.as_ref()
    }

    /// Set the `w:directFormattingOnNumbering` attribute.
    pub fn set_direct_formatting_on_numbering(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.direct_formatting_on_numbering = v.map(Into::into);
    }

    /// The `w:directFormattingOnTables` attribute, if set.
    pub fn direct_formatting_on_tables(&self) -> Option<&ST_OnOff> {
        self.direct_formatting_on_tables.as_ref()
    }

    /// Set the `w:directFormattingOnTables` attribute.
    pub fn set_direct_formatting_on_tables(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.direct_formatting_on_tables = v.map(Into::into);
    }

    /// The `w:clearFormatting` attribute, if set.
    pub fn clear_formatting(&self) -> Option<&ST_OnOff> {
        self.clear_formatting.as_ref()
    }

    /// Set the `w:clearFormatting` attribute.
    pub fn set_clear_formatting(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.clear_formatting = v.map(Into::into);
    }

    /// The `w:top3HeadingStyles` attribute, if set.
    pub fn top3_heading_styles(&self) -> Option<&ST_OnOff> {
        self.top3_heading_styles.as_ref()
    }

    /// Set the `w:top3HeadingStyles` attribute.
    pub fn set_top3_heading_styles(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.top3_heading_styles = v.map(Into::into);
    }

    /// The `w:visibleStyles` attribute, if set.
    pub fn visible_styles(&self) -> Option<&ST_OnOff> {
        self.visible_styles.as_ref()
    }

    /// Set the `w:visibleStyles` attribute.
    pub fn set_visible_styles(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.visible_styles = v.map(Into::into);
    }

    /// The `w:alternateStyleNames` attribute, if set.
    pub fn alternate_style_names(&self) -> Option<&ST_OnOff> {
        self.alternate_style_names.as_ref()
    }

    /// Set the `w:alternateStyleNames` attribute.
    pub fn set_alternate_style_names(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.alternate_style_names = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            all_styles: optional_w_attr(el, expected_ns, "allStyles")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            custom_styles: optional_w_attr(el, expected_ns, "customStyles")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            latent_styles: optional_w_attr(el, expected_ns, "latentStyles")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            styles_in_use: optional_w_attr(el, expected_ns, "stylesInUse")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            heading_styles: optional_w_attr(el, expected_ns, "headingStyles")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            numbering_styles: optional_w_attr(el, expected_ns, "numberingStyles")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            table_styles: optional_w_attr(el, expected_ns, "tableStyles")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            direct_formatting_on_runs: optional_w_attr(el, expected_ns, "directFormattingOnRuns")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            direct_formatting_on_paragraphs: optional_w_attr(
                el,
                expected_ns,
                "directFormattingOnParagraphs",
            )
            .and_then(|v| ST_OnOff::parse(&v).ok()),
            direct_formatting_on_numbering: optional_w_attr(
                el,
                expected_ns,
                "directFormattingOnNumbering",
            )
            .and_then(|v| ST_OnOff::parse(&v).ok()),
            direct_formatting_on_tables: optional_w_attr(
                el,
                expected_ns,
                "directFormattingOnTables",
            )
            .and_then(|v| ST_OnOff::parse(&v).ok()),
            clear_formatting: optional_w_attr(el, expected_ns, "clearFormatting")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            top3_heading_styles: optional_w_attr(el, expected_ns, "top3HeadingStyles")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            visible_styles: optional_w_attr(el, expected_ns, "visibleStyles")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            alternate_style_names: optional_w_attr(el, expected_ns, "alternateStyleNames")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.all_styles {
            el.set_attribute("w:allStyles", Some(ns), Some(v.format()))
                .expect("w:allStyles");
        }
        if let Some(v) = &self.custom_styles {
            el.set_attribute("w:customStyles", Some(ns), Some(v.format()))
                .expect("w:customStyles");
        }
        if let Some(v) = &self.latent_styles {
            el.set_attribute("w:latentStyles", Some(ns), Some(v.format()))
                .expect("w:latentStyles");
        }
        if let Some(v) = &self.styles_in_use {
            el.set_attribute("w:stylesInUse", Some(ns), Some(v.format()))
                .expect("w:stylesInUse");
        }
        if let Some(v) = &self.heading_styles {
            el.set_attribute("w:headingStyles", Some(ns), Some(v.format()))
                .expect("w:headingStyles");
        }
        if let Some(v) = &self.numbering_styles {
            el.set_attribute("w:numberingStyles", Some(ns), Some(v.format()))
                .expect("w:numberingStyles");
        }
        if let Some(v) = &self.table_styles {
            el.set_attribute("w:tableStyles", Some(ns), Some(v.format()))
                .expect("w:tableStyles");
        }
        if let Some(v) = &self.direct_formatting_on_runs {
            el.set_attribute("w:directFormattingOnRuns", Some(ns), Some(v.format()))
                .expect("w:directFormattingOnRuns");
        }
        if let Some(v) = &self.direct_formatting_on_paragraphs {
            el.set_attribute("w:directFormattingOnParagraphs", Some(ns), Some(v.format()))
                .expect("w:directFormattingOnParagraphs");
        }
        if let Some(v) = &self.direct_formatting_on_numbering {
            el.set_attribute("w:directFormattingOnNumbering", Some(ns), Some(v.format()))
                .expect("w:directFormattingOnNumbering");
        }
        if let Some(v) = &self.direct_formatting_on_tables {
            el.set_attribute("w:directFormattingOnTables", Some(ns), Some(v.format()))
                .expect("w:directFormattingOnTables");
        }
        if let Some(v) = &self.clear_formatting {
            el.set_attribute("w:clearFormatting", Some(ns), Some(v.format()))
                .expect("w:clearFormatting");
        }
        if let Some(v) = &self.top3_heading_styles {
            el.set_attribute("w:top3HeadingStyles", Some(ns), Some(v.format()))
                .expect("w:top3HeadingStyles");
        }
        if let Some(v) = &self.visible_styles {
            el.set_attribute("w:visibleStyles", Some(ns), Some(v.format()))
                .expect("w:visibleStyles");
        }
        if let Some(v) = &self.alternate_style_names {
            el.set_attribute("w:alternateStyleNames", Some(ns), Some(v.format()))
                .expect("w:alternateStyleNames");
        }
    }
}

/// TrackChangesView (w_CT_TrackChangesView): the revision view settings (`w:revisionView`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackChangesView {
    /// The `w:markup` attribute.
    markup: Option<ST_OnOff>,
    /// The `w:comments` attribute.
    comments: Option<ST_OnOff>,
    /// The `w:insDel` attribute.
    ins_del: Option<ST_OnOff>,
    /// The `w:formatting` attribute.
    formatting: Option<ST_OnOff>,
    /// The `w:inkAnnotations` attribute.
    ink_annotations: Option<ST_OnOff>,
}

impl TrackChangesView {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:markup` attribute, if set.
    pub fn markup(&self) -> Option<&ST_OnOff> {
        self.markup.as_ref()
    }

    /// Set the `w:markup` attribute.
    pub fn set_markup(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.markup = v.map(Into::into);
    }

    /// The `w:comments` attribute, if set.
    pub fn comments(&self) -> Option<&ST_OnOff> {
        self.comments.as_ref()
    }

    /// Set the `w:comments` attribute.
    pub fn set_comments(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.comments = v.map(Into::into);
    }

    /// The `w:insDel` attribute, if set.
    pub fn ins_del(&self) -> Option<&ST_OnOff> {
        self.ins_del.as_ref()
    }

    /// Set the `w:insDel` attribute.
    pub fn set_ins_del(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.ins_del = v.map(Into::into);
    }

    /// The `w:formatting` attribute, if set.
    pub fn formatting(&self) -> Option<&ST_OnOff> {
        self.formatting.as_ref()
    }

    /// Set the `w:formatting` attribute.
    pub fn set_formatting(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.formatting = v.map(Into::into);
    }

    /// The `w:inkAnnotations` attribute, if set.
    pub fn ink_annotations(&self) -> Option<&ST_OnOff> {
        self.ink_annotations.as_ref()
    }

    /// Set the `w:inkAnnotations` attribute.
    pub fn set_ink_annotations(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.ink_annotations = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            markup: optional_w_attr(el, expected_ns, "markup")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            comments: optional_w_attr(el, expected_ns, "comments")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            ins_del: optional_w_attr(el, expected_ns, "insDel")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            formatting: optional_w_attr(el, expected_ns, "formatting")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            ink_annotations: optional_w_attr(el, expected_ns, "inkAnnotations")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.markup {
            el.set_attribute("w:markup", Some(ns), Some(v.format()))
                .expect("w:markup");
        }
        if let Some(v) = &self.comments {
            el.set_attribute("w:comments", Some(ns), Some(v.format()))
                .expect("w:comments");
        }
        if let Some(v) = &self.ins_del {
            el.set_attribute("w:insDel", Some(ns), Some(v.format()))
                .expect("w:insDel");
        }
        if let Some(v) = &self.formatting {
            el.set_attribute("w:formatting", Some(ns), Some(v.format()))
                .expect("w:formatting");
        }
        if let Some(v) = &self.ink_annotations {
            el.set_attribute("w:inkAnnotations", Some(ns), Some(v.format()))
                .expect("w:inkAnnotations");
        }
    }
}

/// ColorSchemeMapping (w_CT_ColorSchemeMapping): the colour scheme mapping (`w:clrSchemeMapping`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ColorSchemeMapping {
    /// The `w:bg1` attribute.
    bg1: Option<ST_WmlColorSchemeIndex>,
    /// The `w:t1` attribute.
    t1: Option<ST_WmlColorSchemeIndex>,
    /// The `w:bg2` attribute.
    bg2: Option<ST_WmlColorSchemeIndex>,
    /// The `w:t2` attribute.
    t2: Option<ST_WmlColorSchemeIndex>,
    /// The `w:accent1` attribute.
    accent1: Option<ST_WmlColorSchemeIndex>,
    /// The `w:accent2` attribute.
    accent2: Option<ST_WmlColorSchemeIndex>,
    /// The `w:accent3` attribute.
    accent3: Option<ST_WmlColorSchemeIndex>,
    /// The `w:accent4` attribute.
    accent4: Option<ST_WmlColorSchemeIndex>,
    /// The `w:accent5` attribute.
    accent5: Option<ST_WmlColorSchemeIndex>,
    /// The `w:accent6` attribute.
    accent6: Option<ST_WmlColorSchemeIndex>,
    /// The `w:hyperlink` attribute.
    hyperlink: Option<ST_WmlColorSchemeIndex>,
    /// The `w:followedHyperlink` attribute.
    followed_hyperlink: Option<ST_WmlColorSchemeIndex>,
}

impl ColorSchemeMapping {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:bg1` attribute, if set.
    pub fn bg1(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.bg1.as_ref()
    }

    /// Set the `w:bg1` attribute.
    pub fn set_bg1(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.bg1 = v.map(Into::into);
    }

    /// The `w:t1` attribute, if set.
    pub fn t1(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.t1.as_ref()
    }

    /// Set the `w:t1` attribute.
    pub fn set_t1(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.t1 = v.map(Into::into);
    }

    /// The `w:bg2` attribute, if set.
    pub fn bg2(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.bg2.as_ref()
    }

    /// Set the `w:bg2` attribute.
    pub fn set_bg2(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.bg2 = v.map(Into::into);
    }

    /// The `w:t2` attribute, if set.
    pub fn t2(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.t2.as_ref()
    }

    /// Set the `w:t2` attribute.
    pub fn set_t2(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.t2 = v.map(Into::into);
    }

    /// The `w:accent1` attribute, if set.
    pub fn accent1(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.accent1.as_ref()
    }

    /// Set the `w:accent1` attribute.
    pub fn set_accent1(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.accent1 = v.map(Into::into);
    }

    /// The `w:accent2` attribute, if set.
    pub fn accent2(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.accent2.as_ref()
    }

    /// Set the `w:accent2` attribute.
    pub fn set_accent2(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.accent2 = v.map(Into::into);
    }

    /// The `w:accent3` attribute, if set.
    pub fn accent3(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.accent3.as_ref()
    }

    /// Set the `w:accent3` attribute.
    pub fn set_accent3(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.accent3 = v.map(Into::into);
    }

    /// The `w:accent4` attribute, if set.
    pub fn accent4(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.accent4.as_ref()
    }

    /// Set the `w:accent4` attribute.
    pub fn set_accent4(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.accent4 = v.map(Into::into);
    }

    /// The `w:accent5` attribute, if set.
    pub fn accent5(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.accent5.as_ref()
    }

    /// Set the `w:accent5` attribute.
    pub fn set_accent5(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.accent5 = v.map(Into::into);
    }

    /// The `w:accent6` attribute, if set.
    pub fn accent6(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.accent6.as_ref()
    }

    /// Set the `w:accent6` attribute.
    pub fn set_accent6(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.accent6 = v.map(Into::into);
    }

    /// The `w:hyperlink` attribute, if set.
    pub fn hyperlink(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.hyperlink.as_ref()
    }

    /// Set the `w:hyperlink` attribute.
    pub fn set_hyperlink(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.hyperlink = v.map(Into::into);
    }

    /// The `w:followedHyperlink` attribute, if set.
    pub fn followed_hyperlink(&self) -> Option<&ST_WmlColorSchemeIndex> {
        self.followed_hyperlink.as_ref()
    }

    /// Set the `w:followedHyperlink` attribute.
    pub fn set_followed_hyperlink(&mut self, v: Option<impl Into<ST_WmlColorSchemeIndex>>) {
        self.followed_hyperlink = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            bg1: optional_w_attr(el, expected_ns, "bg1")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            t1: optional_w_attr(el, expected_ns, "t1")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            bg2: optional_w_attr(el, expected_ns, "bg2")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            t2: optional_w_attr(el, expected_ns, "t2")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            accent1: optional_w_attr(el, expected_ns, "accent1")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            accent2: optional_w_attr(el, expected_ns, "accent2")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            accent3: optional_w_attr(el, expected_ns, "accent3")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            accent4: optional_w_attr(el, expected_ns, "accent4")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            accent5: optional_w_attr(el, expected_ns, "accent5")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            accent6: optional_w_attr(el, expected_ns, "accent6")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            hyperlink: optional_w_attr(el, expected_ns, "hyperlink")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
            followed_hyperlink: optional_w_attr(el, expected_ns, "followedHyperlink")
                .and_then(|v| ST_WmlColorSchemeIndex::parse(&v).ok()),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.bg1 {
            el.set_attribute("w:bg1", Some(ns), Some(v.format()))
                .expect("w:bg1");
        }
        if let Some(v) = &self.t1 {
            el.set_attribute("w:t1", Some(ns), Some(v.format()))
                .expect("w:t1");
        }
        if let Some(v) = &self.bg2 {
            el.set_attribute("w:bg2", Some(ns), Some(v.format()))
                .expect("w:bg2");
        }
        if let Some(v) = &self.t2 {
            el.set_attribute("w:t2", Some(ns), Some(v.format()))
                .expect("w:t2");
        }
        if let Some(v) = &self.accent1 {
            el.set_attribute("w:accent1", Some(ns), Some(v.format()))
                .expect("w:accent1");
        }
        if let Some(v) = &self.accent2 {
            el.set_attribute("w:accent2", Some(ns), Some(v.format()))
                .expect("w:accent2");
        }
        if let Some(v) = &self.accent3 {
            el.set_attribute("w:accent3", Some(ns), Some(v.format()))
                .expect("w:accent3");
        }
        if let Some(v) = &self.accent4 {
            el.set_attribute("w:accent4", Some(ns), Some(v.format()))
                .expect("w:accent4");
        }
        if let Some(v) = &self.accent5 {
            el.set_attribute("w:accent5", Some(ns), Some(v.format()))
                .expect("w:accent5");
        }
        if let Some(v) = &self.accent6 {
            el.set_attribute("w:accent6", Some(ns), Some(v.format()))
                .expect("w:accent6");
        }
        if let Some(v) = &self.hyperlink {
            el.set_attribute("w:hyperlink", Some(ns), Some(v.format()))
                .expect("w:hyperlink");
        }
        if let Some(v) = &self.followed_hyperlink {
            el.set_attribute("w:followedHyperlink", Some(ns), Some(v.format()))
                .expect("w:followedHyperlink");
        }
    }
}

/// ThemeFontLang (w_CT_Language): the theme font language settings (`w:themeFontLang`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeFontLang {
    /// The `w:val` attribute.
    val: Option<ST_Lang>,
    /// The `w:eastAsia` attribute.
    east_asia: Option<ST_Lang>,
    /// The `w:bidi` attribute.
    bidi: Option<ST_Lang>,
}

impl ThemeFontLang {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:val` attribute, if set.
    pub fn val(&self) -> Option<&ST_Lang> {
        self.val.as_ref()
    }

    /// Set the `w:val` attribute.
    pub fn set_val(&mut self, v: Option<impl Into<ST_Lang>>) {
        self.val = v.map(Into::into);
    }

    /// The `w:eastAsia` attribute, if set.
    pub fn east_asia(&self) -> Option<&ST_Lang> {
        self.east_asia.as_ref()
    }

    /// Set the `w:eastAsia` attribute.
    pub fn set_east_asia(&mut self, v: Option<impl Into<ST_Lang>>) {
        self.east_asia = v.map(Into::into);
    }

    /// The `w:bidi` attribute, if set.
    pub fn bidi(&self) -> Option<&ST_Lang> {
        self.bidi.as_ref()
    }

    /// Set the `w:bidi` attribute.
    pub fn set_bidi(&mut self, v: Option<impl Into<ST_Lang>>) {
        self.bidi = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            val: optional_w_attr(el, expected_ns, "val").and_then(|v| ST_Lang::parse(&v).ok()),
            east_asia: optional_w_attr(el, expected_ns, "eastAsia")
                .and_then(|v| ST_Lang::parse(&v).ok()),
            bidi: optional_w_attr(el, expected_ns, "bidi").and_then(|v| ST_Lang::parse(&v).ok()),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.val {
            el.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
        }
        if let Some(v) = &self.east_asia {
            el.set_attribute("w:eastAsia", Some(ns), Some(v.format()))
                .expect("w:eastAsia");
        }
        if let Some(v) = &self.bidi {
            el.set_attribute("w:bidi", Some(ns), Some(v.format()))
                .expect("w:bidi");
        }
    }
}

/// ReadingModeInkLockDown (w_CT_ReadingModeInkLockDown): the reading mode ink lock-down settings (`w:readModeInkLockDown`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadingModeInkLockDown {
    /// The required `w:actualPg` attribute.
    actual_pg: Option<ST_OnOff>,
    /// The required `w:w` attribute.
    w: Option<ST_UnsignedDecimalNumber>,
    /// The required `w:h` attribute.
    h: Option<ST_UnsignedDecimalNumber>,
    /// The required `w:fontSz` attribute.
    font_sz: Option<ST_MeasurementOrPercent>,
}

impl ReadingModeInkLockDown {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:actualPg` attribute, if set.
    pub fn actual_pg(&self) -> Option<&ST_OnOff> {
        self.actual_pg.as_ref()
    }

    /// Set the `w:actualPg` attribute.
    pub fn set_actual_pg(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.actual_pg = v.map(Into::into);
    }

    /// The `w:w` attribute, if set.
    pub fn w(&self) -> Option<&ST_UnsignedDecimalNumber> {
        self.w.as_ref()
    }

    /// Set the `w:w` attribute.
    pub fn set_w(&mut self, v: Option<impl Into<ST_UnsignedDecimalNumber>>) {
        self.w = v.map(Into::into);
    }

    /// The `w:h` attribute, if set.
    pub fn h(&self) -> Option<&ST_UnsignedDecimalNumber> {
        self.h.as_ref()
    }

    /// Set the `w:h` attribute.
    pub fn set_h(&mut self, v: Option<impl Into<ST_UnsignedDecimalNumber>>) {
        self.h = v.map(Into::into);
    }

    /// The `w:fontSz` attribute, if set.
    pub fn font_sz(&self) -> Option<&ST_MeasurementOrPercent> {
        self.font_sz.as_ref()
    }

    /// Set the `w:fontSz` attribute.
    pub fn set_font_sz(&mut self, v: Option<impl Into<ST_MeasurementOrPercent>>) {
        self.font_sz = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            actual_pg: optional_w_attr(el, expected_ns, "actualPg")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            w: optional_w_attr(el, expected_ns, "w")
                .and_then(|v| ST_UnsignedDecimalNumber::parse(&v).ok()),
            h: optional_w_attr(el, expected_ns, "h")
                .and_then(|v| ST_UnsignedDecimalNumber::parse(&v).ok()),
            font_sz: optional_w_attr(el, expected_ns, "fontSz").map(ST_MeasurementOrPercent::new),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.actual_pg {
            el.set_attribute("w:actualPg", Some(ns), Some(v.format()))
                .expect("w:actualPg");
        }
        if let Some(v) = &self.w {
            let _s = v.to_string();
            el.set_attribute("w:w", Some(ns), Some(&_s)).expect("w:w");
        }
        if let Some(v) = &self.h {
            let _s = v.to_string();
            el.set_attribute("w:h", Some(ns), Some(&_s)).expect("w:h");
        }
        if let Some(v) = &self.font_sz {
            el.set_attribute("w:fontSz", Some(ns), Some(v.format()))
                .expect("w:fontSz");
        }
    }
}

/// SmartTagType (w_CT_SmartTagType): the smart tag type (`w:smartTagType`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmartTagType {
    /// The `w:namespaceuri` attribute.
    namespaceuri: Option<ST_String>,
    /// The `w:name` attribute.
    name: Option<ST_String>,
    /// The `w:url` attribute.
    url: Option<ST_String>,
}

impl SmartTagType {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:namespaceuri` attribute, if set.
    pub fn namespaceuri(&self) -> Option<&ST_String> {
        self.namespaceuri.as_ref()
    }

    /// Set the `w:namespaceuri` attribute.
    pub fn set_namespaceuri(&mut self, v: Option<impl Into<ST_String>>) {
        self.namespaceuri = v.map(Into::into);
    }

    /// The `w:name` attribute, if set.
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// Set the `w:name` attribute.
    pub fn set_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.name = v.map(Into::into);
    }

    /// The `w:url` attribute, if set.
    pub fn url(&self) -> Option<&ST_String> {
        self.url.as_ref()
    }

    /// Set the `w:url` attribute.
    pub fn set_url(&mut self, v: Option<impl Into<ST_String>>) {
        self.url = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            namespaceuri: optional_w_attr(el, expected_ns, "namespaceuri").map(ST_String::new),
            name: optional_w_attr(el, expected_ns, "name").map(ST_String::new),
            url: optional_w_attr(el, expected_ns, "url").map(ST_String::new),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.namespaceuri {
            el.set_attribute("w:namespaceuri", Some(ns), Some(v.format()))
                .expect("w:namespaceuri");
        }
        if let Some(v) = &self.name {
            el.set_attribute("w:name", Some(ns), Some(v.format()))
                .expect("w:name");
        }
        if let Some(v) = &self.url {
            el.set_attribute("w:url", Some(ns), Some(v.format()))
                .expect("w:url");
        }
    }
}

/// WritingStyle (w_CT_WritingStyle): the active writing style (`w:activeWritingStyle`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WritingStyle {
    /// The required `w:lang` attribute.
    lang: Option<ST_Lang>,
    /// The required `w:vendorID` attribute.
    vendor_id: Option<ST_String>,
    /// The required `w:dllVersion` attribute.
    dll_version: Option<ST_String>,
    /// The `w:nlCheck` attribute.
    nl_check: Option<ST_OnOff>,
    /// The required `w:checkStyle` attribute.
    check_style: Option<ST_OnOff>,
    /// The required `w:appName` attribute.
    app_name: Option<ST_String>,
}

impl WritingStyle {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:lang` attribute, if set.
    pub fn lang(&self) -> Option<&ST_Lang> {
        self.lang.as_ref()
    }

    /// Set the `w:lang` attribute.
    pub fn set_lang(&mut self, v: Option<impl Into<ST_Lang>>) {
        self.lang = v.map(Into::into);
    }

    /// The `w:vendorID` attribute, if set.
    pub fn vendor_id(&self) -> Option<&ST_String> {
        self.vendor_id.as_ref()
    }

    /// Set the `w:vendorID` attribute.
    pub fn set_vendor_id(&mut self, v: Option<impl Into<ST_String>>) {
        self.vendor_id = v.map(Into::into);
    }

    /// The `w:dllVersion` attribute, if set.
    pub fn dll_version(&self) -> Option<&ST_String> {
        self.dll_version.as_ref()
    }

    /// Set the `w:dllVersion` attribute.
    pub fn set_dll_version(&mut self, v: Option<impl Into<ST_String>>) {
        self.dll_version = v.map(Into::into);
    }

    /// The `w:nlCheck` attribute, if set.
    pub fn nl_check(&self) -> Option<&ST_OnOff> {
        self.nl_check.as_ref()
    }

    /// Set the `w:nlCheck` attribute.
    pub fn set_nl_check(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.nl_check = v.map(Into::into);
    }

    /// The `w:checkStyle` attribute, if set.
    pub fn check_style(&self) -> Option<&ST_OnOff> {
        self.check_style.as_ref()
    }

    /// Set the `w:checkStyle` attribute.
    pub fn set_check_style(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.check_style = v.map(Into::into);
    }

    /// The `w:appName` attribute, if set.
    pub fn app_name(&self) -> Option<&ST_String> {
        self.app_name.as_ref()
    }

    /// Set the `w:appName` attribute.
    pub fn set_app_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.app_name = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            lang: optional_w_attr(el, expected_ns, "lang").and_then(|v| ST_Lang::parse(&v).ok()),
            vendor_id: optional_w_attr(el, expected_ns, "vendorID").map(ST_String::new),
            dll_version: optional_w_attr(el, expected_ns, "dllVersion").map(ST_String::new),
            nl_check: optional_w_attr(el, expected_ns, "nlCheck")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            check_style: optional_w_attr(el, expected_ns, "checkStyle")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            app_name: optional_w_attr(el, expected_ns, "appName").map(ST_String::new),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.lang {
            el.set_attribute("w:lang", Some(ns), Some(v.format()))
                .expect("w:lang");
        }
        if let Some(v) = &self.vendor_id {
            el.set_attribute("w:vendorID", Some(ns), Some(v.format()))
                .expect("w:vendorID");
        }
        if let Some(v) = &self.dll_version {
            el.set_attribute("w:dllVersion", Some(ns), Some(v.format()))
                .expect("w:dllVersion");
        }
        if let Some(v) = &self.nl_check {
            el.set_attribute("w:nlCheck", Some(ns), Some(v.format()))
                .expect("w:nlCheck");
        }
        if let Some(v) = &self.check_style {
            el.set_attribute("w:checkStyle", Some(ns), Some(v.format()))
                .expect("w:checkStyle");
        }
        if let Some(v) = &self.app_name {
            el.set_attribute("w:appName", Some(ns), Some(v.format()))
                .expect("w:appName");
        }
    }
}

/// DocVar (w_CT_DocVar): a document variable (`w:docVars`/`w:docVar`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocVar {
    /// The required `w:name` attribute.
    name: Option<ST_String>,
    /// The required `w:val` attribute.
    val: Option<ST_String>,
}

impl DocVar {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:name` attribute, if set.
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// Set the `w:name` attribute.
    pub fn set_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.name = v.map(Into::into);
    }

    /// The `w:val` attribute, if set.
    pub fn val(&self) -> Option<&ST_String> {
        self.val.as_ref()
    }

    /// Set the `w:val` attribute.
    pub fn set_val(&mut self, v: Option<impl Into<ST_String>>) {
        self.val = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            name: optional_w_attr(el, expected_ns, "name").map(ST_String::new),
            val: optional_w_attr(el, expected_ns, "val").map(ST_String::new),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.name {
            el.set_attribute("w:name", Some(ns), Some(v.format()))
                .expect("w:name");
        }
        if let Some(v) = &self.val {
            el.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
        }
    }
}

/// Caption (w_CT_Caption): a caption definition (`w:captions`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Caption {
    /// The required `w:name` attribute.
    name: Option<ST_String>,
    /// The `w:pos` attribute.
    pos: Option<ST_CaptionPos>,
    /// The `w:chapNum` attribute.
    chap_num: Option<ST_OnOff>,
    /// The `w:heading` attribute.
    heading: Option<ST_DecimalNumber>,
    /// The `w:noLabel` attribute.
    no_label: Option<ST_OnOff>,
    /// The `w:numFmt` attribute.
    num_fmt: Option<ST_NumberFormat>,
    /// The `w:sep` attribute.
    sep: Option<ST_ChapterSep>,
}

impl Caption {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:name` attribute, if set.
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// Set the `w:name` attribute.
    pub fn set_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.name = v.map(Into::into);
    }

    /// The `w:pos` attribute, if set.
    pub fn pos(&self) -> Option<&ST_CaptionPos> {
        self.pos.as_ref()
    }

    /// Set the `w:pos` attribute.
    pub fn set_pos(&mut self, v: Option<impl Into<ST_CaptionPos>>) {
        self.pos = v.map(Into::into);
    }

    /// The `w:chapNum` attribute, if set.
    pub fn chap_num(&self) -> Option<&ST_OnOff> {
        self.chap_num.as_ref()
    }

    /// Set the `w:chapNum` attribute.
    pub fn set_chap_num(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.chap_num = v.map(Into::into);
    }

    /// The `w:heading` attribute, if set.
    pub fn heading(&self) -> Option<&ST_DecimalNumber> {
        self.heading.as_ref()
    }

    /// Set the `w:heading` attribute.
    pub fn set_heading(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.heading = v.map(Into::into);
    }

    /// The `w:noLabel` attribute, if set.
    pub fn no_label(&self) -> Option<&ST_OnOff> {
        self.no_label.as_ref()
    }

    /// Set the `w:noLabel` attribute.
    pub fn set_no_label(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.no_label = v.map(Into::into);
    }

    /// The `w:numFmt` attribute, if set.
    pub fn num_fmt(&self) -> Option<&ST_NumberFormat> {
        self.num_fmt.as_ref()
    }

    /// Set the `w:numFmt` attribute.
    pub fn set_num_fmt(&mut self, v: Option<impl Into<ST_NumberFormat>>) {
        self.num_fmt = v.map(Into::into);
    }

    /// The `w:sep` attribute, if set.
    pub fn sep(&self) -> Option<&ST_ChapterSep> {
        self.sep.as_ref()
    }

    /// Set the `w:sep` attribute.
    pub fn set_sep(&mut self, v: Option<impl Into<ST_ChapterSep>>) {
        self.sep = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            name: optional_w_attr(el, expected_ns, "name").map(ST_String::new),
            pos: optional_w_attr(el, expected_ns, "pos")
                .and_then(|v| ST_CaptionPos::parse(&v).ok()),
            chap_num: optional_w_attr(el, expected_ns, "chapNum")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            heading: optional_w_attr(el, expected_ns, "heading")
                .and_then(|v| ST_DecimalNumber::parse(&v).ok()),
            no_label: optional_w_attr(el, expected_ns, "noLabel")
                .and_then(|v| ST_OnOff::parse(&v).ok()),
            num_fmt: optional_w_attr(el, expected_ns, "numFmt").map(ST_NumberFormat::new),
            sep: optional_w_attr(el, expected_ns, "sep")
                .and_then(|v| ST_ChapterSep::parse(&v).ok()),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.name {
            el.set_attribute("w:name", Some(ns), Some(v.format()))
                .expect("w:name");
        }
        if let Some(v) = &self.pos {
            el.set_attribute("w:pos", Some(ns), Some(v.format()))
                .expect("w:pos");
        }
        if let Some(v) = &self.chap_num {
            el.set_attribute("w:chapNum", Some(ns), Some(v.format()))
                .expect("w:chapNum");
        }
        if let Some(v) = &self.heading {
            let _s = v.to_string();
            el.set_attribute("w:heading", Some(ns), Some(&_s))
                .expect("w:heading");
        }
        if let Some(v) = &self.no_label {
            el.set_attribute("w:noLabel", Some(ns), Some(v.format()))
                .expect("w:noLabel");
        }
        if let Some(v) = &self.num_fmt {
            el.set_attribute("w:numFmt", Some(ns), Some(v.format()))
                .expect("w:numFmt");
        }
        if let Some(v) = &self.sep {
            el.set_attribute("w:sep", Some(ns), Some(v.format()))
                .expect("w:sep");
        }
    }
}

/// FtnEdnSepRef (w_CT_FtnEdnSepRef): a separator note reference (`w:footnotePr`/`w:endnotePr`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FtnEdnSepRef {
    /// The required `w:id` attribute.
    id: Option<ST_DecimalNumber>,
}

impl FtnEdnSepRef {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:id` attribute, if set.
    pub fn id(&self) -> Option<&ST_DecimalNumber> {
        self.id.as_ref()
    }

    /// Set the `w:id` attribute.
    pub fn set_id(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.id = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let this = Self {
            id: optional_w_attr(el, expected_ns, "id")
                .and_then(|v| ST_DecimalNumber::parse(&v).ok()),
        };
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.id {
            let _s = v.to_string();
            el.set_attribute("w:id", Some(ns), Some(&_s)).expect("w:id");
        }
    }
}

/// DocRsids (w_CT_DocRsids): the document revision save IDs (`w:rsids`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocRsids {
    /// The `w:rsidRoot` child.
    rsid_root: Option<ST_LongHexNumber>,
    /// The `w:rsid` child.
    rsid: Option<ST_LongHexNumber>,
}

impl DocRsids {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:rsidRoot` child, if set.
    pub fn rsid_root(&self) -> Option<&ST_LongHexNumber> {
        self.rsid_root.as_ref()
    }

    /// Set the `w:rsidRoot` child.
    pub fn set_rsid_root(&mut self, v: Option<impl Into<ST_LongHexNumber>>) {
        self.rsid_root = v.map(Into::into);
    }

    /// The `w:rsid` child, if set.
    pub fn rsid(&self) -> Option<&ST_LongHexNumber> {
        self.rsid.as_ref()
    }

    /// Set the `w:rsid` child.
    pub fn set_rsid(&mut self, v: Option<impl Into<ST_LongHexNumber>>) {
        self.rsid = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:docrsids>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "rsidRoot" => {
                    this.rsid_root = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_LongHexNumber::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "rsid" => {
                    this.rsid = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_LongHexNumber::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "unexpected child <{other}> within this element"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.rsid_root {
            let mut e = doc
                .create_element("w:rsidRoot", Some(ns.into()))
                .expect("element");
            let _s = v.to_string();
            e.set_attribute("w:val", Some(ns), Some(&_s))
                .expect("w:val");
            el.append_child(e).expect("append w:rsidRoot");
        }
        if let Some(v) = &self.rsid {
            let mut e = doc
                .create_element("w:rsid", Some(ns.into()))
                .expect("element");
            let _s = v.to_string();
            e.set_attribute("w:val", Some(ns), Some(&_s))
                .expect("w:val");
            el.append_child(e).expect("append w:rsid");
        }
    }
}

/// SaveThroughXslt (w_CT_SaveThroughXslt): the save-through-XSLT settings (`w:saveThroughXslt`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveThroughXslt {
    /// The `w:solutionID` child.
    solution_id: Option<ST_String>,
}

impl SaveThroughXslt {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:solutionID` child, if set.
    pub fn solution_id(&self) -> Option<&ST_String> {
        self.solution_id.as_ref()
    }

    /// Set the `w:solutionID` child.
    pub fn set_solution_id(&mut self, v: Option<impl Into<ST_String>>) {
        self.solution_id = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:savethroughxslt>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "solutionID" => {
                    this.solution_id =
                        optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "unexpected child <{other}> within this element"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.solution_id {
            let mut e = doc
                .create_element("w:solutionID", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:solutionID");
        }
    }
}

/// FtnEdnDocProps (w_CT_FtnDocProps / w_CT_EdnDocProps): the footnote/endnote document properties (`w:footnotePr` / `w:endnotePr`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FtnEdnDocProps {
    /// The `w:pos` child.
    pos: Option<FtnEdnPos>,
    /// The `w:numFmt` child.
    num_fmt: Option<ST_NumberFormat>,
    /// The `w:numStart` child.
    num_start: Option<ST_DecimalNumber>,
    /// The `w:numRestart` child.
    num_restart: Option<ST_LineNumberRestart>,
    /// The `w:footnote` child.
    footnote: Option<FtnEdnSepRef>,
    /// The `w:endnote` child.
    endnote: Option<FtnEdnSepRef>,
}

impl FtnEdnDocProps {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:pos` child, if set.
    pub fn pos(&self) -> Option<&FtnEdnPos> {
        self.pos.as_ref()
    }

    /// Set the `w:pos` child.
    pub fn set_pos(&mut self, v: Option<impl Into<FtnEdnPos>>) {
        self.pos = v.map(Into::into);
    }

    /// The `w:numFmt` child, if set.
    pub fn num_fmt(&self) -> Option<&ST_NumberFormat> {
        self.num_fmt.as_ref()
    }

    /// Set the `w:numFmt` child.
    pub fn set_num_fmt(&mut self, v: Option<impl Into<ST_NumberFormat>>) {
        self.num_fmt = v.map(Into::into);
    }

    /// The `w:numStart` child, if set.
    pub fn num_start(&self) -> Option<&ST_DecimalNumber> {
        self.num_start.as_ref()
    }

    /// Set the `w:numStart` child.
    pub fn set_num_start(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.num_start = v.map(Into::into);
    }

    /// The `w:numRestart` child, if set.
    pub fn num_restart(&self) -> Option<&ST_LineNumberRestart> {
        self.num_restart.as_ref()
    }

    /// Set the `w:numRestart` child.
    pub fn set_num_restart(&mut self, v: Option<impl Into<ST_LineNumberRestart>>) {
        self.num_restart = v.map(Into::into);
    }

    /// The `w:footnote` child, if set.
    pub fn footnote(&self) -> Option<&FtnEdnSepRef> {
        self.footnote.as_ref()
    }

    /// Set the `w:footnote` child.
    pub fn set_footnote(&mut self, v: Option<impl Into<FtnEdnSepRef>>) {
        self.footnote = v.map(Into::into);
    }

    /// The `w:endnote` child, if set.
    pub fn endnote(&self) -> Option<&FtnEdnSepRef> {
        self.endnote.as_ref()
    }

    /// Set the `w:endnote` child.
    pub fn set_endnote(&mut self, v: Option<impl Into<FtnEdnSepRef>>) {
        self.endnote = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:ftnedndocprops>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "pos" => {
                    this.pos = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| FtnEdnPos::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "numFmt" => {
                    this.num_fmt =
                        optional_w_attr(&child, expected_ns, "val").map(ST_NumberFormat::new);
                    cursor = child.next_element_sibling();
                }
                "numStart" => {
                    this.num_start = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_DecimalNumber::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "numRestart" => {
                    this.num_restart = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_LineNumberRestart::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "footnote" => {
                    this.footnote = Some(FtnEdnSepRef::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "endnote" => {
                    this.endnote = Some(FtnEdnSepRef::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "unexpected child <{other}> within this element"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.pos {
            let mut e = doc
                .create_element("w:pos", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.as_str()))
                .expect("w:val");
            el.append_child(e).expect("append w:pos");
        }
        if let Some(v) = &self.num_fmt {
            let mut e = doc
                .create_element("w:numFmt", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:numFmt");
        }
        if let Some(v) = &self.num_start {
            let mut e = doc
                .create_element("w:numStart", Some(ns.into()))
                .expect("element");
            let _s = v.to_string();
            e.set_attribute("w:val", Some(ns), Some(&_s))
                .expect("w:val");
            el.append_child(e).expect("append w:numStart");
        }
        if let Some(v) = &self.num_restart {
            let mut e = doc
                .create_element("w:numRestart", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:numRestart");
        }
        if let Some(v) = &self.footnote {
            let mut e = doc
                .create_element("w:footnote", Some(ns.into()))
                .expect("w:footnote");
            v.append(&mut e, doc, ns);
            el.append_child(e).expect("append w:footnote");
        }
        if let Some(v) = &self.endnote {
            let mut e = doc
                .create_element("w:endnote", Some(ns.into()))
                .expect("w:endnote");
            v.append(&mut e, doc, ns);
            el.append_child(e).expect("append w:endnote");
        }
    }
}

/// OdsoFieldMapData (w_CT_OdsoFieldMapData): the ODSO field map data (`w:odso`/`w:fieldMapData`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OdsoFieldMapData {
    /// The `w:type` child.
    field_type: Option<ST_MailMergeOdsoFMDFieldType>,
    /// The `w:name` child.
    name: Option<ST_String>,
    /// The `w:mappedName` child.
    mapped_name: Option<ST_String>,
    /// The `w:column` child.
    column: Option<ST_DecimalNumber>,
    /// The `w:lid` child.
    lid: Option<ST_Lang>,
    /// The `w:dynamicAddress` child.
    dynamic_address: Option<ST_OnOff>,
}

impl OdsoFieldMapData {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:type` child, if set.
    pub fn field_type(&self) -> Option<&ST_MailMergeOdsoFMDFieldType> {
        self.field_type.as_ref()
    }

    /// Set the `w:type` child.
    pub fn set_field_type(&mut self, v: Option<impl Into<ST_MailMergeOdsoFMDFieldType>>) {
        self.field_type = v.map(Into::into);
    }

    /// The `w:name` child, if set.
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// Set the `w:name` child.
    pub fn set_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.name = v.map(Into::into);
    }

    /// The `w:mappedName` child, if set.
    pub fn mapped_name(&self) -> Option<&ST_String> {
        self.mapped_name.as_ref()
    }

    /// Set the `w:mappedName` child.
    pub fn set_mapped_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.mapped_name = v.map(Into::into);
    }

    /// The `w:column` child, if set.
    pub fn column(&self) -> Option<&ST_DecimalNumber> {
        self.column.as_ref()
    }

    /// Set the `w:column` child.
    pub fn set_column(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.column = v.map(Into::into);
    }

    /// The `w:lid` child, if set.
    pub fn lid(&self) -> Option<&ST_Lang> {
        self.lid.as_ref()
    }

    /// Set the `w:lid` child.
    pub fn set_lid(&mut self, v: Option<impl Into<ST_Lang>>) {
        self.lid = v.map(Into::into);
    }

    /// The `w:dynamicAddress` child, if set.
    pub fn dynamic_address(&self) -> Option<bool> {
        self.dynamic_address.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:dynamicAddress` child.
    pub fn set_dynamic_address(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.dynamic_address = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:odsofieldmapdata>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "type" => {
                    this.field_type = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_MailMergeOdsoFMDFieldType::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "name" => {
                    this.name = optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "mappedName" => {
                    this.mapped_name =
                        optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "column" => {
                    this.column = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_DecimalNumber::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "lid" => {
                    this.lid = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_Lang::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "dynamicAddress" => {
                    this.dynamic_address = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "unexpected child <{other}> within this element"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.field_type {
            let mut e = doc
                .create_element("w:type", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:type");
        }
        if let Some(v) = &self.name {
            let mut e = doc
                .create_element("w:name", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:name");
        }
        if let Some(v) = &self.mapped_name {
            let mut e = doc
                .create_element("w:mappedName", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:mappedName");
        }
        if let Some(v) = &self.column {
            let mut e = doc
                .create_element("w:column", Some(ns.into()))
                .expect("element");
            let _s = v.to_string();
            e.set_attribute("w:val", Some(ns), Some(&_s))
                .expect("w:val");
            el.append_child(e).expect("append w:column");
        }
        if let Some(v) = &self.lid {
            let mut e = doc
                .create_element("w:lid", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:lid");
        }
        if let Some(v) = &self.dynamic_address {
            let mut e = doc
                .create_element("w:dynamicAddress", Some(ns.into()))
                .expect("w:dynamicAddress");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:dynamicAddress");
        }
    }
}

/// Odso (w_CT_Odso): the ODSO (Office Data Source Object) settings (`w:mailMerge`/`w:odso`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Odso {
    /// The `w:udl` child.
    udl: Option<ST_String>,
    /// The `w:table` child.
    table: Option<ST_String>,
    /// The `w:src` child.
    src: Option<ST_RelationshipId>,
    /// The `w:colDelim` child.
    col_delim: Option<ST_DecimalNumber>,
    /// The `w:type` child.
    source_type: Option<ST_MailMergeSourceType>,
    /// The `w:fHdr` child.
    f_hdr: Option<ST_OnOff>,
    /// The `w:fieldMapData` child.
    field_map_data: Option<OdsoFieldMapData>,
    /// The `w:recipientData` child.
    recipient_data: Option<ST_RelationshipId>,
}

impl Odso {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:udl` child, if set.
    pub fn udl(&self) -> Option<&ST_String> {
        self.udl.as_ref()
    }

    /// Set the `w:udl` child.
    pub fn set_udl(&mut self, v: Option<impl Into<ST_String>>) {
        self.udl = v.map(Into::into);
    }

    /// The `w:table` child, if set.
    pub fn table(&self) -> Option<&ST_String> {
        self.table.as_ref()
    }

    /// Set the `w:table` child.
    pub fn set_table(&mut self, v: Option<impl Into<ST_String>>) {
        self.table = v.map(Into::into);
    }

    /// The `w:src` child, if set.
    pub fn src(&self) -> Option<&ST_RelationshipId> {
        self.src.as_ref()
    }

    /// Set the `w:src` child.
    pub fn set_src(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.src = v.map(Into::into);
    }

    /// The `w:colDelim` child, if set.
    pub fn col_delim(&self) -> Option<&ST_DecimalNumber> {
        self.col_delim.as_ref()
    }

    /// Set the `w:colDelim` child.
    pub fn set_col_delim(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.col_delim = v.map(Into::into);
    }

    /// The `w:type` child, if set.
    pub fn source_type(&self) -> Option<&ST_MailMergeSourceType> {
        self.source_type.as_ref()
    }

    /// Set the `w:type` child.
    pub fn set_source_type(&mut self, v: Option<impl Into<ST_MailMergeSourceType>>) {
        self.source_type = v.map(Into::into);
    }

    /// The `w:fHdr` child, if set.
    pub fn f_hdr(&self) -> Option<bool> {
        self.f_hdr.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:fHdr` child.
    pub fn set_f_hdr(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.f_hdr = v.map(Into::into);
    }

    /// The `w:fieldMapData` child, if set.
    pub fn field_map_data(&self) -> Option<&OdsoFieldMapData> {
        self.field_map_data.as_ref()
    }

    /// Set the `w:fieldMapData` child.
    pub fn set_field_map_data(&mut self, v: Option<impl Into<OdsoFieldMapData>>) {
        self.field_map_data = v.map(Into::into);
    }

    /// The `w:recipientData` child, if set.
    pub fn recipient_data(&self) -> Option<&ST_RelationshipId> {
        self.recipient_data.as_ref()
    }

    /// Set the `w:recipientData` child.
    pub fn set_recipient_data(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.recipient_data = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:odso>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "udl" => {
                    this.udl = optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "table" => {
                    this.table = optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "src" => {
                    this.src = relationship_attr(&child).map(ST_RelationshipId::new);
                    cursor = child.next_element_sibling();
                }
                "colDelim" => {
                    this.col_delim = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_DecimalNumber::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "type" => {
                    this.source_type = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_MailMergeSourceType::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "fHdr" => {
                    this.f_hdr = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "fieldMapData" => {
                    this.field_map_data = Some(OdsoFieldMapData::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "recipientData" => {
                    this.recipient_data = relationship_attr(&child).map(ST_RelationshipId::new);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "unexpected child <{other}> within this element"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.udl {
            let mut e = doc
                .create_element("w:udl", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:udl");
        }
        if let Some(v) = &self.table {
            let mut e = doc
                .create_element("w:table", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:table");
        }
        if let Some(v) = &self.src {
            let mut e = doc.create_element("w:src", Some(ns.into())).expect("w:src");
            e.set_attribute("r:id", Some(r_ns_for(ns)), Some(v.format()))
                .expect("r:id");
            el.append_child(e).expect("append w:src");
        }
        if let Some(v) = &self.col_delim {
            let mut e = doc
                .create_element("w:colDelim", Some(ns.into()))
                .expect("element");
            let _s = v.to_string();
            e.set_attribute("w:val", Some(ns), Some(&_s))
                .expect("w:val");
            el.append_child(e).expect("append w:colDelim");
        }
        if let Some(v) = &self.source_type {
            let mut e = doc
                .create_element("w:type", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:type");
        }
        if let Some(v) = &self.f_hdr {
            let mut e = doc
                .create_element("w:fHdr", Some(ns.into()))
                .expect("w:fHdr");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:fHdr");
        }
        if let Some(v) = &self.field_map_data {
            let mut e = doc
                .create_element("w:fieldMapData", Some(ns.into()))
                .expect("w:fieldMapData");
            v.append(&mut e, doc, ns);
            el.append_child(e).expect("append w:fieldMapData");
        }
        if let Some(v) = &self.recipient_data {
            let mut e = doc
                .create_element("w:recipientData", Some(ns.into()))
                .expect("w:recipientData");
            e.set_attribute("r:id", Some(r_ns_for(ns)), Some(v.format()))
                .expect("r:id");
            el.append_child(e).expect("append w:recipientData");
        }
    }
}

/// MailMerge (w_CT_MailMerge): the mail merge settings (`w:mailMerge`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailMerge {
    /// The `w:mainDocumentType` child.
    main_document_type: Option<ST_MailMergeDocType>,
    /// The `w:linkToQuery` child.
    link_to_query: Option<ST_OnOff>,
    /// The `w:dataType` child.
    data_type: Option<ST_MailMergeDataType>,
    /// The `w:connectString` child.
    connect_string: Option<ST_String>,
    /// The `w:query` child.
    query: Option<ST_String>,
    /// The `w:dataSource` child.
    data_source: Option<ST_RelationshipId>,
    /// The `w:headerSource` child.
    header_source: Option<ST_RelationshipId>,
    /// The `w:doNotSuppressBlankLines` child.
    do_not_suppress_blank_lines: Option<ST_OnOff>,
    /// The `w:destination` child.
    destination: Option<ST_MailMergeDest>,
    /// The `w:addressFieldName` child.
    address_field_name: Option<ST_String>,
    /// The `w:mailSubject` child.
    mail_subject: Option<ST_String>,
    /// The `w:mailAsAttachment` child.
    mail_as_attachment: Option<ST_OnOff>,
    /// The `w:viewMergedData` child.
    view_merged_data: Option<ST_OnOff>,
    /// The `w:activeRecord` child.
    active_record: Option<ST_DecimalNumber>,
    /// The `w:checkErrors` child.
    check_errors: Option<ST_DecimalNumber>,
    /// The `w:odso` child.
    odso: Option<Odso>,
}

impl MailMerge {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:mainDocumentType` child, if set.
    pub fn main_document_type(&self) -> Option<&ST_MailMergeDocType> {
        self.main_document_type.as_ref()
    }

    /// Set the `w:mainDocumentType` child.
    pub fn set_main_document_type(&mut self, v: Option<impl Into<ST_MailMergeDocType>>) {
        self.main_document_type = v.map(Into::into);
    }

    /// The `w:linkToQuery` child, if set.
    pub fn link_to_query(&self) -> Option<bool> {
        self.link_to_query.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:linkToQuery` child.
    pub fn set_link_to_query(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.link_to_query = v.map(Into::into);
    }

    /// The `w:dataType` child, if set.
    pub fn data_type(&self) -> Option<&ST_MailMergeDataType> {
        self.data_type.as_ref()
    }

    /// Set the `w:dataType` child.
    pub fn set_data_type(&mut self, v: Option<impl Into<ST_MailMergeDataType>>) {
        self.data_type = v.map(Into::into);
    }

    /// The `w:connectString` child, if set.
    pub fn connect_string(&self) -> Option<&ST_String> {
        self.connect_string.as_ref()
    }

    /// Set the `w:connectString` child.
    pub fn set_connect_string(&mut self, v: Option<impl Into<ST_String>>) {
        self.connect_string = v.map(Into::into);
    }

    /// The `w:query` child, if set.
    pub fn query(&self) -> Option<&ST_String> {
        self.query.as_ref()
    }

    /// Set the `w:query` child.
    pub fn set_query(&mut self, v: Option<impl Into<ST_String>>) {
        self.query = v.map(Into::into);
    }

    /// The `w:dataSource` child, if set.
    pub fn data_source(&self) -> Option<&ST_RelationshipId> {
        self.data_source.as_ref()
    }

    /// Set the `w:dataSource` child.
    pub fn set_data_source(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.data_source = v.map(Into::into);
    }

    /// The `w:headerSource` child, if set.
    pub fn header_source(&self) -> Option<&ST_RelationshipId> {
        self.header_source.as_ref()
    }

    /// Set the `w:headerSource` child.
    pub fn set_header_source(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.header_source = v.map(Into::into);
    }

    /// The `w:doNotSuppressBlankLines` child, if set.
    pub fn do_not_suppress_blank_lines(&self) -> Option<bool> {
        self.do_not_suppress_blank_lines
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotSuppressBlankLines` child.
    pub fn set_do_not_suppress_blank_lines(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_suppress_blank_lines = v.map(Into::into);
    }

    /// The `w:destination` child, if set.
    pub fn destination(&self) -> Option<&ST_MailMergeDest> {
        self.destination.as_ref()
    }

    /// Set the `w:destination` child.
    pub fn set_destination(&mut self, v: Option<impl Into<ST_MailMergeDest>>) {
        self.destination = v.map(Into::into);
    }

    /// The `w:addressFieldName` child, if set.
    pub fn address_field_name(&self) -> Option<&ST_String> {
        self.address_field_name.as_ref()
    }

    /// Set the `w:addressFieldName` child.
    pub fn set_address_field_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.address_field_name = v.map(Into::into);
    }

    /// The `w:mailSubject` child, if set.
    pub fn mail_subject(&self) -> Option<&ST_String> {
        self.mail_subject.as_ref()
    }

    /// Set the `w:mailSubject` child.
    pub fn set_mail_subject(&mut self, v: Option<impl Into<ST_String>>) {
        self.mail_subject = v.map(Into::into);
    }

    /// The `w:mailAsAttachment` child, if set.
    pub fn mail_as_attachment(&self) -> Option<bool> {
        self.mail_as_attachment.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:mailAsAttachment` child.
    pub fn set_mail_as_attachment(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.mail_as_attachment = v.map(Into::into);
    }

    /// The `w:viewMergedData` child, if set.
    pub fn view_merged_data(&self) -> Option<bool> {
        self.view_merged_data.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:viewMergedData` child.
    pub fn set_view_merged_data(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.view_merged_data = v.map(Into::into);
    }

    /// The `w:activeRecord` child, if set.
    pub fn active_record(&self) -> Option<&ST_DecimalNumber> {
        self.active_record.as_ref()
    }

    /// Set the `w:activeRecord` child.
    pub fn set_active_record(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.active_record = v.map(Into::into);
    }

    /// The `w:checkErrors` child, if set.
    pub fn check_errors(&self) -> Option<&ST_DecimalNumber> {
        self.check_errors.as_ref()
    }

    /// Set the `w:checkErrors` child.
    pub fn set_check_errors(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.check_errors = v.map(Into::into);
    }

    /// The `w:odso` child, if set.
    pub fn odso(&self) -> Option<&Odso> {
        self.odso.as_ref()
    }

    /// Set the `w:odso` child.
    pub fn set_odso(&mut self, v: Option<impl Into<Odso>>) {
        self.odso = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:mailmerge>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "mainDocumentType" => {
                    this.main_document_type = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_MailMergeDocType::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "linkToQuery" => {
                    this.link_to_query = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "dataType" => {
                    this.data_type = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_MailMergeDataType::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "connectString" => {
                    this.connect_string =
                        optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "query" => {
                    this.query = optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "dataSource" => {
                    this.data_source = relationship_attr(&child).map(ST_RelationshipId::new);
                    cursor = child.next_element_sibling();
                }
                "headerSource" => {
                    this.header_source = relationship_attr(&child).map(ST_RelationshipId::new);
                    cursor = child.next_element_sibling();
                }
                "doNotSuppressBlankLines" => {
                    this.do_not_suppress_blank_lines = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "destination" => {
                    this.destination = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_MailMergeDest::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "addressFieldName" => {
                    this.address_field_name =
                        optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "mailSubject" => {
                    this.mail_subject =
                        optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "mailAsAttachment" => {
                    this.mail_as_attachment = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "viewMergedData" => {
                    this.view_merged_data = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "activeRecord" => {
                    this.active_record = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_DecimalNumber::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "checkErrors" => {
                    this.check_errors = optional_w_attr(&child, expected_ns, "val")
                        .and_then(|v| ST_DecimalNumber::parse(&v).ok());
                    cursor = child.next_element_sibling();
                }
                "odso" => {
                    this.odso = Some(Odso::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "unexpected child <{other}> within this element"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.main_document_type {
            let mut e = doc
                .create_element("w:mainDocumentType", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:mainDocumentType");
        }
        if let Some(v) = &self.link_to_query {
            let mut e = doc
                .create_element("w:linkToQuery", Some(ns.into()))
                .expect("w:linkToQuery");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:linkToQuery");
        }
        if let Some(v) = &self.data_type {
            let mut e = doc
                .create_element("w:dataType", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:dataType");
        }
        if let Some(v) = &self.connect_string {
            let mut e = doc
                .create_element("w:connectString", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:connectString");
        }
        if let Some(v) = &self.query {
            let mut e = doc
                .create_element("w:query", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:query");
        }
        if let Some(v) = &self.data_source {
            let mut e = doc
                .create_element("w:dataSource", Some(ns.into()))
                .expect("w:dataSource");
            e.set_attribute("r:id", Some(r_ns_for(ns)), Some(v.format()))
                .expect("r:id");
            el.append_child(e).expect("append w:dataSource");
        }
        if let Some(v) = &self.header_source {
            let mut e = doc
                .create_element("w:headerSource", Some(ns.into()))
                .expect("w:headerSource");
            e.set_attribute("r:id", Some(r_ns_for(ns)), Some(v.format()))
                .expect("r:id");
            el.append_child(e).expect("append w:headerSource");
        }
        if let Some(v) = &self.do_not_suppress_blank_lines {
            let mut e = doc
                .create_element("w:doNotSuppressBlankLines", Some(ns.into()))
                .expect("w:doNotSuppressBlankLines");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotSuppressBlankLines");
        }
        if let Some(v) = &self.destination {
            let mut e = doc
                .create_element("w:destination", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:destination");
        }
        if let Some(v) = &self.address_field_name {
            let mut e = doc
                .create_element("w:addressFieldName", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:addressFieldName");
        }
        if let Some(v) = &self.mail_subject {
            let mut e = doc
                .create_element("w:mailSubject", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:mailSubject");
        }
        if let Some(v) = &self.mail_as_attachment {
            let mut e = doc
                .create_element("w:mailAsAttachment", Some(ns.into()))
                .expect("w:mailAsAttachment");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:mailAsAttachment");
        }
        if let Some(v) = &self.view_merged_data {
            let mut e = doc
                .create_element("w:viewMergedData", Some(ns.into()))
                .expect("w:viewMergedData");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:viewMergedData");
        }
        if let Some(v) = &self.active_record {
            let mut e = doc
                .create_element("w:activeRecord", Some(ns.into()))
                .expect("element");
            let _s = v.to_string();
            e.set_attribute("w:val", Some(ns), Some(&_s))
                .expect("w:val");
            el.append_child(e).expect("append w:activeRecord");
        }
        if let Some(v) = &self.check_errors {
            let mut e = doc
                .create_element("w:checkErrors", Some(ns.into()))
                .expect("element");
            let _s = v.to_string();
            e.set_attribute("w:val", Some(ns), Some(&_s))
                .expect("w:val");
            el.append_child(e).expect("append w:checkErrors");
        }
        if let Some(v) = &self.odso {
            let mut e = doc
                .create_element("w:odso", Some(ns.into()))
                .expect("w:odso");
            v.append(&mut e, doc, ns);
            el.append_child(e).expect("append w:odso");
        }
    }
}

/// CompatSetting (w_CT_CompatSetting): a compatibility setting (`w:compat`/`w:compatSetting`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompatSetting {
    /// The `w:name` child.
    name: Option<ST_String>,
    /// The `w:uri` child.
    uri: Option<ST_String>,
    /// The `w:val` child.
    val: Option<ST_String>,
}

impl CompatSetting {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:name` child, if set.
    pub fn name(&self) -> Option<&ST_String> {
        self.name.as_ref()
    }

    /// Set the `w:name` child.
    pub fn set_name(&mut self, v: Option<impl Into<ST_String>>) {
        self.name = v.map(Into::into);
    }

    /// The `w:uri` child, if set.
    pub fn uri(&self) -> Option<&ST_String> {
        self.uri.as_ref()
    }

    /// Set the `w:uri` child.
    pub fn set_uri(&mut self, v: Option<impl Into<ST_String>>) {
        self.uri = v.map(Into::into);
    }

    /// The `w:val` child, if set.
    pub fn val(&self) -> Option<&ST_String> {
        self.val.as_ref()
    }

    /// Set the `w:val` child.
    pub fn set_val(&mut self, v: Option<impl Into<ST_String>>) {
        self.val = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:compatsetting>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "name" => {
                    this.name = optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "uri" => {
                    this.uri = optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                "val" => {
                    this.val = optional_w_attr(&child, expected_ns, "val").map(ST_String::new);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "unexpected child <{other}> within this element"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.name {
            let mut e = doc
                .create_element("w:name", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:name");
        }
        if let Some(v) = &self.uri {
            let mut e = doc
                .create_element("w:uri", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:uri");
        }
        if let Some(v) = &self.val {
            let mut e = doc
                .create_element("w:val", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:val");
        }
    }
}

/// Compat (w_CT_Compat): the compatibility settings (`w:compat`)
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Compat {
    /// The `w:useSingleBorderforContiguousCells` child.
    use_single_borderfor_contiguous_cells: Option<ST_OnOff>,
    /// The `w:wpJustification` child.
    wp_justification: Option<ST_OnOff>,
    /// The `w:noTabHangInd` child.
    no_tab_hang_ind: Option<ST_OnOff>,
    /// The `w:noLeading` child.
    no_leading: Option<ST_OnOff>,
    /// The `w:spaceForUL` child.
    space_for_ul: Option<ST_OnOff>,
    /// The `w:noColumnBalance` child.
    no_column_balance: Option<ST_OnOff>,
    /// The `w:balanceSingleByteDoubleByteWidth` child.
    balance_single_byte_double_byte_width: Option<ST_OnOff>,
    /// The `w:noExtraLineSpacing` child.
    no_extra_line_spacing: Option<ST_OnOff>,
    /// The `w:doNotLeaveBackslashAlone` child.
    do_not_leave_backslash_alone: Option<ST_OnOff>,
    /// The `w:ulTrailSpace` child.
    ul_trail_space: Option<ST_OnOff>,
    /// The `w:doNotExpandShiftReturn` child.
    do_not_expand_shift_return: Option<ST_OnOff>,
    /// The `w:spacingInWholePoints` child.
    spacing_in_whole_points: Option<ST_OnOff>,
    /// The `w:lineWrapLikeWord6` child.
    line_wrap_like_word6: Option<ST_OnOff>,
    /// The `w:printBodyTextBeforeHeader` child.
    print_body_text_before_header: Option<ST_OnOff>,
    /// The `w:printColBlack` child.
    print_col_black: Option<ST_OnOff>,
    /// The `w:wpSpaceWidth` child.
    wp_space_width: Option<ST_OnOff>,
    /// The `w:showBreaksInFrames` child.
    show_breaks_in_frames: Option<ST_OnOff>,
    /// The `w:subFontBySize` child.
    sub_font_by_size: Option<ST_OnOff>,
    /// The `w:suppressBottomSpacing` child.
    suppress_bottom_spacing: Option<ST_OnOff>,
    /// The `w:suppressTopSpacing` child.
    suppress_top_spacing: Option<ST_OnOff>,
    /// The `w:suppressSpacingAtTopOfPage` child.
    suppress_spacing_at_top_of_page: Option<ST_OnOff>,
    /// The `w:suppressTopSpacingWP` child.
    suppress_top_spacing_wp: Option<ST_OnOff>,
    /// The `w:suppressSpBfAfterPgBrk` child.
    suppress_sp_bf_after_pg_brk: Option<ST_OnOff>,
    /// The `w:swapBordersFacingPages` child.
    swap_borders_facing_pages: Option<ST_OnOff>,
    /// The `w:convMailMergeEsc` child.
    conv_mail_merge_esc: Option<ST_OnOff>,
    /// The `w:truncateFontHeightsLikeWP6` child.
    truncate_font_heights_like_wp6: Option<ST_OnOff>,
    /// The `w:mwSmallCaps` child.
    mw_small_caps: Option<ST_OnOff>,
    /// The `w:usePrinterMetrics` child.
    use_printer_metrics: Option<ST_OnOff>,
    /// The `w:doNotSuppressParagraphBorders` child.
    do_not_suppress_paragraph_borders: Option<ST_OnOff>,
    /// The `w:wrapTrailSpaces` child.
    wrap_trail_spaces: Option<ST_OnOff>,
    /// The `w:footnoteLayoutLikeWW8` child.
    footnote_layout_like_ww8: Option<ST_OnOff>,
    /// The `w:shapeLayoutLikeWW8` child.
    shape_layout_like_ww8: Option<ST_OnOff>,
    /// The `w:alignTablesRowByRow` child.
    align_tables_row_by_row: Option<ST_OnOff>,
    /// The `w:forgetLastTabAlignment` child.
    forget_last_tab_alignment: Option<ST_OnOff>,
    /// The `w:adjustLineHeightInTable` child.
    adjust_line_height_in_table: Option<ST_OnOff>,
    /// The `w:autoSpaceLikeWord95` child.
    auto_space_like_word95: Option<ST_OnOff>,
    /// The `w:noSpaceRaiseLower` child.
    no_space_raise_lower: Option<ST_OnOff>,
    /// The `w:doNotUseHTMLParagraphAutoSpacing` child.
    do_not_use_html_paragraph_auto_spacing: Option<ST_OnOff>,
    /// The `w:layoutRawTableWidth` child.
    layout_raw_table_width: Option<ST_OnOff>,
    /// The `w:layoutTableRowsApart` child.
    layout_table_rows_apart: Option<ST_OnOff>,
    /// The `w:useWord97LineBreakRules` child.
    use_word97_line_break_rules: Option<ST_OnOff>,
    /// The `w:doNotBreakWrappedTables` child.
    do_not_break_wrapped_tables: Option<ST_OnOff>,
    /// The `w:doNotSnapToGridInCell` child.
    do_not_snap_to_grid_in_cell: Option<ST_OnOff>,
    /// The `w:selectFldWithFirstOrLastChar` child.
    select_fld_with_first_or_last_char: Option<ST_OnOff>,
    /// The `w:applyBreakingRules` child.
    apply_breaking_rules: Option<ST_OnOff>,
    /// The `w:doNotWrapTextWithPunct` child.
    do_not_wrap_text_with_punct: Option<ST_OnOff>,
    /// The `w:doNotUseEastAsianBreakRules` child.
    do_not_use_east_asian_break_rules: Option<ST_OnOff>,
    /// The `w:useWord2002TableStyleRules` child.
    use_word2002_table_style_rules: Option<ST_OnOff>,
    /// The `w:growAutofit` child.
    grow_autofit: Option<ST_OnOff>,
    /// The `w:useFELayout` child.
    use_fe_layout: Option<ST_OnOff>,
    /// The `w:useNormalStyleForList` child.
    use_normal_style_for_list: Option<ST_OnOff>,
    /// The `w:doNotUseIndentAsNumberingTabStop` child.
    do_not_use_indent_as_numbering_tab_stop: Option<ST_OnOff>,
    /// The `w:useAltKinsokuLineBreakRules` child.
    use_alt_kinsoku_line_break_rules: Option<ST_OnOff>,
    /// The `w:allowSpaceOfSameStyleInTable` child.
    allow_space_of_same_style_in_table: Option<ST_OnOff>,
    /// The `w:doNotSuppressIndentation` child.
    do_not_suppress_indentation: Option<ST_OnOff>,
    /// The `w:doNotAutofitConstrainedTables` child.
    do_not_autofit_constrained_tables: Option<ST_OnOff>,
    /// The `w:autofitToFirstFixedWidthCell` child.
    autofit_to_first_fixed_width_cell: Option<ST_OnOff>,
    /// The `w:underlineTabInNumList` child.
    underline_tab_in_num_list: Option<ST_OnOff>,
    /// The `w:displayHangulFixedWidth` child.
    display_hangul_fixed_width: Option<ST_OnOff>,
    /// The `w:splitPgBreakAndParaMark` child.
    split_pg_break_and_para_mark: Option<ST_OnOff>,
    /// The `w:doNotVertAlignCellWithSp` child.
    do_not_vert_align_cell_with_sp: Option<ST_OnOff>,
    /// The `w:doNotBreakConstrainedForcedTable` child.
    do_not_break_constrained_forced_table: Option<ST_OnOff>,
    /// The `w:doNotVertAlignInTxbx` child.
    do_not_vert_align_in_txbx: Option<ST_OnOff>,
    /// The `w:useAnsiKerningPairs` child.
    use_ansi_kerning_pairs: Option<ST_OnOff>,
    /// The `w:cachedColBalance` child.
    cached_col_balance: Option<ST_OnOff>,
    /// The `w:compatSetting*` children, in declaration order.
    compat_setting: Vec<CompatSetting>,
}

impl Compat {
    /// Create an empty one.
    pub fn new() -> Self {
        Self::default()
    }

    /// The `w:useSingleBorderforContiguousCells` child, if set.
    pub fn use_single_borderfor_contiguous_cells(&self) -> Option<bool> {
        self.use_single_borderfor_contiguous_cells
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:useSingleBorderforContiguousCells` child.
    pub fn set_use_single_borderfor_contiguous_cells(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.use_single_borderfor_contiguous_cells = v.map(Into::into);
    }

    /// The `w:wpJustification` child, if set.
    pub fn wp_justification(&self) -> Option<bool> {
        self.wp_justification.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:wpJustification` child.
    pub fn set_wp_justification(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.wp_justification = v.map(Into::into);
    }

    /// The `w:noTabHangInd` child, if set.
    pub fn no_tab_hang_ind(&self) -> Option<bool> {
        self.no_tab_hang_ind.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:noTabHangInd` child.
    pub fn set_no_tab_hang_ind(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.no_tab_hang_ind = v.map(Into::into);
    }

    /// The `w:noLeading` child, if set.
    pub fn no_leading(&self) -> Option<bool> {
        self.no_leading.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:noLeading` child.
    pub fn set_no_leading(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.no_leading = v.map(Into::into);
    }

    /// The `w:spaceForUL` child, if set.
    pub fn space_for_ul(&self) -> Option<bool> {
        self.space_for_ul.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:spaceForUL` child.
    pub fn set_space_for_ul(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.space_for_ul = v.map(Into::into);
    }

    /// The `w:noColumnBalance` child, if set.
    pub fn no_column_balance(&self) -> Option<bool> {
        self.no_column_balance.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:noColumnBalance` child.
    pub fn set_no_column_balance(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.no_column_balance = v.map(Into::into);
    }

    /// The `w:balanceSingleByteDoubleByteWidth` child, if set.
    pub fn balance_single_byte_double_byte_width(&self) -> Option<bool> {
        self.balance_single_byte_double_byte_width
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:balanceSingleByteDoubleByteWidth` child.
    pub fn set_balance_single_byte_double_byte_width(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.balance_single_byte_double_byte_width = v.map(Into::into);
    }

    /// The `w:noExtraLineSpacing` child, if set.
    pub fn no_extra_line_spacing(&self) -> Option<bool> {
        self.no_extra_line_spacing.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:noExtraLineSpacing` child.
    pub fn set_no_extra_line_spacing(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.no_extra_line_spacing = v.map(Into::into);
    }

    /// The `w:doNotLeaveBackslashAlone` child, if set.
    pub fn do_not_leave_backslash_alone(&self) -> Option<bool> {
        self.do_not_leave_backslash_alone
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotLeaveBackslashAlone` child.
    pub fn set_do_not_leave_backslash_alone(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_leave_backslash_alone = v.map(Into::into);
    }

    /// The `w:ulTrailSpace` child, if set.
    pub fn ul_trail_space(&self) -> Option<bool> {
        self.ul_trail_space.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:ulTrailSpace` child.
    pub fn set_ul_trail_space(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.ul_trail_space = v.map(Into::into);
    }

    /// The `w:doNotExpandShiftReturn` child, if set.
    pub fn do_not_expand_shift_return(&self) -> Option<bool> {
        self.do_not_expand_shift_return
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotExpandShiftReturn` child.
    pub fn set_do_not_expand_shift_return(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_expand_shift_return = v.map(Into::into);
    }

    /// The `w:spacingInWholePoints` child, if set.
    pub fn spacing_in_whole_points(&self) -> Option<bool> {
        self.spacing_in_whole_points.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:spacingInWholePoints` child.
    pub fn set_spacing_in_whole_points(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.spacing_in_whole_points = v.map(Into::into);
    }

    /// The `w:lineWrapLikeWord6` child, if set.
    pub fn line_wrap_like_word6(&self) -> Option<bool> {
        self.line_wrap_like_word6.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:lineWrapLikeWord6` child.
    pub fn set_line_wrap_like_word6(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.line_wrap_like_word6 = v.map(Into::into);
    }

    /// The `w:printBodyTextBeforeHeader` child, if set.
    pub fn print_body_text_before_header(&self) -> Option<bool> {
        self.print_body_text_before_header
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:printBodyTextBeforeHeader` child.
    pub fn set_print_body_text_before_header(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.print_body_text_before_header = v.map(Into::into);
    }

    /// The `w:printColBlack` child, if set.
    pub fn print_col_black(&self) -> Option<bool> {
        self.print_col_black.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:printColBlack` child.
    pub fn set_print_col_black(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.print_col_black = v.map(Into::into);
    }

    /// The `w:wpSpaceWidth` child, if set.
    pub fn wp_space_width(&self) -> Option<bool> {
        self.wp_space_width.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:wpSpaceWidth` child.
    pub fn set_wp_space_width(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.wp_space_width = v.map(Into::into);
    }

    /// The `w:showBreaksInFrames` child, if set.
    pub fn show_breaks_in_frames(&self) -> Option<bool> {
        self.show_breaks_in_frames.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:showBreaksInFrames` child.
    pub fn set_show_breaks_in_frames(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.show_breaks_in_frames = v.map(Into::into);
    }

    /// The `w:subFontBySize` child, if set.
    pub fn sub_font_by_size(&self) -> Option<bool> {
        self.sub_font_by_size.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:subFontBySize` child.
    pub fn set_sub_font_by_size(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.sub_font_by_size = v.map(Into::into);
    }

    /// The `w:suppressBottomSpacing` child, if set.
    pub fn suppress_bottom_spacing(&self) -> Option<bool> {
        self.suppress_bottom_spacing.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:suppressBottomSpacing` child.
    pub fn set_suppress_bottom_spacing(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.suppress_bottom_spacing = v.map(Into::into);
    }

    /// The `w:suppressTopSpacing` child, if set.
    pub fn suppress_top_spacing(&self) -> Option<bool> {
        self.suppress_top_spacing.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:suppressTopSpacing` child.
    pub fn set_suppress_top_spacing(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.suppress_top_spacing = v.map(Into::into);
    }

    /// The `w:suppressSpacingAtTopOfPage` child, if set.
    pub fn suppress_spacing_at_top_of_page(&self) -> Option<bool> {
        self.suppress_spacing_at_top_of_page
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:suppressSpacingAtTopOfPage` child.
    pub fn set_suppress_spacing_at_top_of_page(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.suppress_spacing_at_top_of_page = v.map(Into::into);
    }

    /// The `w:suppressTopSpacingWP` child, if set.
    pub fn suppress_top_spacing_wp(&self) -> Option<bool> {
        self.suppress_top_spacing_wp.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:suppressTopSpacingWP` child.
    pub fn set_suppress_top_spacing_wp(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.suppress_top_spacing_wp = v.map(Into::into);
    }

    /// The `w:suppressSpBfAfterPgBrk` child, if set.
    pub fn suppress_sp_bf_after_pg_brk(&self) -> Option<bool> {
        self.suppress_sp_bf_after_pg_brk
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:suppressSpBfAfterPgBrk` child.
    pub fn set_suppress_sp_bf_after_pg_brk(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.suppress_sp_bf_after_pg_brk = v.map(Into::into);
    }

    /// The `w:swapBordersFacingPages` child, if set.
    pub fn swap_borders_facing_pages(&self) -> Option<bool> {
        self.swap_borders_facing_pages
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:swapBordersFacingPages` child.
    pub fn set_swap_borders_facing_pages(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.swap_borders_facing_pages = v.map(Into::into);
    }

    /// The `w:convMailMergeEsc` child, if set.
    pub fn conv_mail_merge_esc(&self) -> Option<bool> {
        self.conv_mail_merge_esc.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:convMailMergeEsc` child.
    pub fn set_conv_mail_merge_esc(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.conv_mail_merge_esc = v.map(Into::into);
    }

    /// The `w:truncateFontHeightsLikeWP6` child, if set.
    pub fn truncate_font_heights_like_wp6(&self) -> Option<bool> {
        self.truncate_font_heights_like_wp6
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:truncateFontHeightsLikeWP6` child.
    pub fn set_truncate_font_heights_like_wp6(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.truncate_font_heights_like_wp6 = v.map(Into::into);
    }

    /// The `w:mwSmallCaps` child, if set.
    pub fn mw_small_caps(&self) -> Option<bool> {
        self.mw_small_caps.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:mwSmallCaps` child.
    pub fn set_mw_small_caps(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.mw_small_caps = v.map(Into::into);
    }

    /// The `w:usePrinterMetrics` child, if set.
    pub fn use_printer_metrics(&self) -> Option<bool> {
        self.use_printer_metrics.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:usePrinterMetrics` child.
    pub fn set_use_printer_metrics(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.use_printer_metrics = v.map(Into::into);
    }

    /// The `w:doNotSuppressParagraphBorders` child, if set.
    pub fn do_not_suppress_paragraph_borders(&self) -> Option<bool> {
        self.do_not_suppress_paragraph_borders
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotSuppressParagraphBorders` child.
    pub fn set_do_not_suppress_paragraph_borders(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_suppress_paragraph_borders = v.map(Into::into);
    }

    /// The `w:wrapTrailSpaces` child, if set.
    pub fn wrap_trail_spaces(&self) -> Option<bool> {
        self.wrap_trail_spaces.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:wrapTrailSpaces` child.
    pub fn set_wrap_trail_spaces(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.wrap_trail_spaces = v.map(Into::into);
    }

    /// The `w:footnoteLayoutLikeWW8` child, if set.
    pub fn footnote_layout_like_ww8(&self) -> Option<bool> {
        self.footnote_layout_like_ww8
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:footnoteLayoutLikeWW8` child.
    pub fn set_footnote_layout_like_ww8(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.footnote_layout_like_ww8 = v.map(Into::into);
    }

    /// The `w:shapeLayoutLikeWW8` child, if set.
    pub fn shape_layout_like_ww8(&self) -> Option<bool> {
        self.shape_layout_like_ww8.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:shapeLayoutLikeWW8` child.
    pub fn set_shape_layout_like_ww8(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.shape_layout_like_ww8 = v.map(Into::into);
    }

    /// The `w:alignTablesRowByRow` child, if set.
    pub fn align_tables_row_by_row(&self) -> Option<bool> {
        self.align_tables_row_by_row.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:alignTablesRowByRow` child.
    pub fn set_align_tables_row_by_row(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.align_tables_row_by_row = v.map(Into::into);
    }

    /// The `w:forgetLastTabAlignment` child, if set.
    pub fn forget_last_tab_alignment(&self) -> Option<bool> {
        self.forget_last_tab_alignment
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:forgetLastTabAlignment` child.
    pub fn set_forget_last_tab_alignment(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.forget_last_tab_alignment = v.map(Into::into);
    }

    /// The `w:adjustLineHeightInTable` child, if set.
    pub fn adjust_line_height_in_table(&self) -> Option<bool> {
        self.adjust_line_height_in_table
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:adjustLineHeightInTable` child.
    pub fn set_adjust_line_height_in_table(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.adjust_line_height_in_table = v.map(Into::into);
    }

    /// The `w:autoSpaceLikeWord95` child, if set.
    pub fn auto_space_like_word95(&self) -> Option<bool> {
        self.auto_space_like_word95.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:autoSpaceLikeWord95` child.
    pub fn set_auto_space_like_word95(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.auto_space_like_word95 = v.map(Into::into);
    }

    /// The `w:noSpaceRaiseLower` child, if set.
    pub fn no_space_raise_lower(&self) -> Option<bool> {
        self.no_space_raise_lower.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:noSpaceRaiseLower` child.
    pub fn set_no_space_raise_lower(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.no_space_raise_lower = v.map(Into::into);
    }

    /// The `w:doNotUseHTMLParagraphAutoSpacing` child, if set.
    pub fn do_not_use_html_paragraph_auto_spacing(&self) -> Option<bool> {
        self.do_not_use_html_paragraph_auto_spacing
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotUseHTMLParagraphAutoSpacing` child.
    pub fn set_do_not_use_html_paragraph_auto_spacing(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_use_html_paragraph_auto_spacing = v.map(Into::into);
    }

    /// The `w:layoutRawTableWidth` child, if set.
    pub fn layout_raw_table_width(&self) -> Option<bool> {
        self.layout_raw_table_width.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:layoutRawTableWidth` child.
    pub fn set_layout_raw_table_width(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.layout_raw_table_width = v.map(Into::into);
    }

    /// The `w:layoutTableRowsApart` child, if set.
    pub fn layout_table_rows_apart(&self) -> Option<bool> {
        self.layout_table_rows_apart.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:layoutTableRowsApart` child.
    pub fn set_layout_table_rows_apart(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.layout_table_rows_apart = v.map(Into::into);
    }

    /// The `w:useWord97LineBreakRules` child, if set.
    pub fn use_word97_line_break_rules(&self) -> Option<bool> {
        self.use_word97_line_break_rules
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:useWord97LineBreakRules` child.
    pub fn set_use_word97_line_break_rules(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.use_word97_line_break_rules = v.map(Into::into);
    }

    /// The `w:doNotBreakWrappedTables` child, if set.
    pub fn do_not_break_wrapped_tables(&self) -> Option<bool> {
        self.do_not_break_wrapped_tables
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotBreakWrappedTables` child.
    pub fn set_do_not_break_wrapped_tables(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_break_wrapped_tables = v.map(Into::into);
    }

    /// The `w:doNotSnapToGridInCell` child, if set.
    pub fn do_not_snap_to_grid_in_cell(&self) -> Option<bool> {
        self.do_not_snap_to_grid_in_cell
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotSnapToGridInCell` child.
    pub fn set_do_not_snap_to_grid_in_cell(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_snap_to_grid_in_cell = v.map(Into::into);
    }

    /// The `w:selectFldWithFirstOrLastChar` child, if set.
    pub fn select_fld_with_first_or_last_char(&self) -> Option<bool> {
        self.select_fld_with_first_or_last_char
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:selectFldWithFirstOrLastChar` child.
    pub fn set_select_fld_with_first_or_last_char(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.select_fld_with_first_or_last_char = v.map(Into::into);
    }

    /// The `w:applyBreakingRules` child, if set.
    pub fn apply_breaking_rules(&self) -> Option<bool> {
        self.apply_breaking_rules.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:applyBreakingRules` child.
    pub fn set_apply_breaking_rules(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.apply_breaking_rules = v.map(Into::into);
    }

    /// The `w:doNotWrapTextWithPunct` child, if set.
    pub fn do_not_wrap_text_with_punct(&self) -> Option<bool> {
        self.do_not_wrap_text_with_punct
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotWrapTextWithPunct` child.
    pub fn set_do_not_wrap_text_with_punct(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_wrap_text_with_punct = v.map(Into::into);
    }

    /// The `w:doNotUseEastAsianBreakRules` child, if set.
    pub fn do_not_use_east_asian_break_rules(&self) -> Option<bool> {
        self.do_not_use_east_asian_break_rules
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotUseEastAsianBreakRules` child.
    pub fn set_do_not_use_east_asian_break_rules(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_use_east_asian_break_rules = v.map(Into::into);
    }

    /// The `w:useWord2002TableStyleRules` child, if set.
    pub fn use_word2002_table_style_rules(&self) -> Option<bool> {
        self.use_word2002_table_style_rules
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:useWord2002TableStyleRules` child.
    pub fn set_use_word2002_table_style_rules(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.use_word2002_table_style_rules = v.map(Into::into);
    }

    /// The `w:growAutofit` child, if set.
    pub fn grow_autofit(&self) -> Option<bool> {
        self.grow_autofit.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:growAutofit` child.
    pub fn set_grow_autofit(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.grow_autofit = v.map(Into::into);
    }

    /// The `w:useFELayout` child, if set.
    pub fn use_fe_layout(&self) -> Option<bool> {
        self.use_fe_layout.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:useFELayout` child.
    pub fn set_use_fe_layout(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.use_fe_layout = v.map(Into::into);
    }

    /// The `w:useNormalStyleForList` child, if set.
    pub fn use_normal_style_for_list(&self) -> Option<bool> {
        self.use_normal_style_for_list
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:useNormalStyleForList` child.
    pub fn set_use_normal_style_for_list(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.use_normal_style_for_list = v.map(Into::into);
    }

    /// The `w:doNotUseIndentAsNumberingTabStop` child, if set.
    pub fn do_not_use_indent_as_numbering_tab_stop(&self) -> Option<bool> {
        self.do_not_use_indent_as_numbering_tab_stop
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotUseIndentAsNumberingTabStop` child.
    pub fn set_do_not_use_indent_as_numbering_tab_stop(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_use_indent_as_numbering_tab_stop = v.map(Into::into);
    }

    /// The `w:useAltKinsokuLineBreakRules` child, if set.
    pub fn use_alt_kinsoku_line_break_rules(&self) -> Option<bool> {
        self.use_alt_kinsoku_line_break_rules
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:useAltKinsokuLineBreakRules` child.
    pub fn set_use_alt_kinsoku_line_break_rules(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.use_alt_kinsoku_line_break_rules = v.map(Into::into);
    }

    /// The `w:allowSpaceOfSameStyleInTable` child, if set.
    pub fn allow_space_of_same_style_in_table(&self) -> Option<bool> {
        self.allow_space_of_same_style_in_table
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:allowSpaceOfSameStyleInTable` child.
    pub fn set_allow_space_of_same_style_in_table(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.allow_space_of_same_style_in_table = v.map(Into::into);
    }

    /// The `w:doNotSuppressIndentation` child, if set.
    pub fn do_not_suppress_indentation(&self) -> Option<bool> {
        self.do_not_suppress_indentation
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotSuppressIndentation` child.
    pub fn set_do_not_suppress_indentation(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_suppress_indentation = v.map(Into::into);
    }

    /// The `w:doNotAutofitConstrainedTables` child, if set.
    pub fn do_not_autofit_constrained_tables(&self) -> Option<bool> {
        self.do_not_autofit_constrained_tables
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotAutofitConstrainedTables` child.
    pub fn set_do_not_autofit_constrained_tables(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_autofit_constrained_tables = v.map(Into::into);
    }

    /// The `w:autofitToFirstFixedWidthCell` child, if set.
    pub fn autofit_to_first_fixed_width_cell(&self) -> Option<bool> {
        self.autofit_to_first_fixed_width_cell
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:autofitToFirstFixedWidthCell` child.
    pub fn set_autofit_to_first_fixed_width_cell(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.autofit_to_first_fixed_width_cell = v.map(Into::into);
    }

    /// The `w:underlineTabInNumList` child, if set.
    pub fn underline_tab_in_num_list(&self) -> Option<bool> {
        self.underline_tab_in_num_list
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:underlineTabInNumList` child.
    pub fn set_underline_tab_in_num_list(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.underline_tab_in_num_list = v.map(Into::into);
    }

    /// The `w:displayHangulFixedWidth` child, if set.
    pub fn display_hangul_fixed_width(&self) -> Option<bool> {
        self.display_hangul_fixed_width
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:displayHangulFixedWidth` child.
    pub fn set_display_hangul_fixed_width(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.display_hangul_fixed_width = v.map(Into::into);
    }

    /// The `w:splitPgBreakAndParaMark` child, if set.
    pub fn split_pg_break_and_para_mark(&self) -> Option<bool> {
        self.split_pg_break_and_para_mark
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:splitPgBreakAndParaMark` child.
    pub fn set_split_pg_break_and_para_mark(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.split_pg_break_and_para_mark = v.map(Into::into);
    }

    /// The `w:doNotVertAlignCellWithSp` child, if set.
    pub fn do_not_vert_align_cell_with_sp(&self) -> Option<bool> {
        self.do_not_vert_align_cell_with_sp
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotVertAlignCellWithSp` child.
    pub fn set_do_not_vert_align_cell_with_sp(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_vert_align_cell_with_sp = v.map(Into::into);
    }

    /// The `w:doNotBreakConstrainedForcedTable` child, if set.
    pub fn do_not_break_constrained_forced_table(&self) -> Option<bool> {
        self.do_not_break_constrained_forced_table
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotBreakConstrainedForcedTable` child.
    pub fn set_do_not_break_constrained_forced_table(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_break_constrained_forced_table = v.map(Into::into);
    }

    /// The `w:doNotVertAlignInTxbx` child, if set.
    pub fn do_not_vert_align_in_txbx(&self) -> Option<bool> {
        self.do_not_vert_align_in_txbx
            .as_ref()
            .map(ST_OnOff::as_bool)
    }

    /// Set the `w:doNotVertAlignInTxbx` child.
    pub fn set_do_not_vert_align_in_txbx(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_vert_align_in_txbx = v.map(Into::into);
    }

    /// The `w:useAnsiKerningPairs` child, if set.
    pub fn use_ansi_kerning_pairs(&self) -> Option<bool> {
        self.use_ansi_kerning_pairs.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:useAnsiKerningPairs` child.
    pub fn set_use_ansi_kerning_pairs(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.use_ansi_kerning_pairs = v.map(Into::into);
    }

    /// The `w:cachedColBalance` child, if set.
    pub fn cached_col_balance(&self) -> Option<bool> {
        self.cached_col_balance.as_ref().map(ST_OnOff::as_bool)
    }

    /// Set the `w:cachedColBalance` child.
    pub fn set_cached_col_balance(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.cached_col_balance = v.map(Into::into);
    }

    /// The `w:compatSetting` children, in declaration order.
    pub fn compat_setting(&self) -> &[CompatSetting] {
        &self.compat_setting
    }

    /// The `w:compatSetting` children, as a mutable slice.
    pub fn compat_setting_mut(&mut self) -> &mut Vec<CompatSetting> {
        &mut self.compat_setting
    }

    /// Append a `w:compatSetting` child.
    pub fn push_compat_setting(&mut self, v: CompatSetting) {
        self.compat_setting.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut this = Self::default();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:compat>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "useSingleBorderforContiguousCells" => {
                    this.use_single_borderfor_contiguous_cells =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "wpJustification" => {
                    this.wp_justification = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noTabHangInd" => {
                    this.no_tab_hang_ind = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noLeading" => {
                    this.no_leading = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "spaceForUL" => {
                    this.space_for_ul = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noColumnBalance" => {
                    this.no_column_balance = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "balanceSingleByteDoubleByteWidth" => {
                    this.balance_single_byte_double_byte_width =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noExtraLineSpacing" => {
                    this.no_extra_line_spacing = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotLeaveBackslashAlone" => {
                    this.do_not_leave_backslash_alone = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "ulTrailSpace" => {
                    this.ul_trail_space = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotExpandShiftReturn" => {
                    this.do_not_expand_shift_return = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "spacingInWholePoints" => {
                    this.spacing_in_whole_points = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "lineWrapLikeWord6" => {
                    this.line_wrap_like_word6 = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "printBodyTextBeforeHeader" => {
                    this.print_body_text_before_header = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "printColBlack" => {
                    this.print_col_black = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "wpSpaceWidth" => {
                    this.wp_space_width = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "showBreaksInFrames" => {
                    this.show_breaks_in_frames = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "subFontBySize" => {
                    this.sub_font_by_size = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "suppressBottomSpacing" => {
                    this.suppress_bottom_spacing = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "suppressTopSpacing" => {
                    this.suppress_top_spacing = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "suppressSpacingAtTopOfPage" => {
                    this.suppress_spacing_at_top_of_page = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "suppressTopSpacingWP" => {
                    this.suppress_top_spacing_wp = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "suppressSpBfAfterPgBrk" => {
                    this.suppress_sp_bf_after_pg_brk = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "swapBordersFacingPages" => {
                    this.swap_borders_facing_pages = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "convMailMergeEsc" => {
                    this.conv_mail_merge_esc = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "truncateFontHeightsLikeWP6" => {
                    this.truncate_font_heights_like_wp6 = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "mwSmallCaps" => {
                    this.mw_small_caps = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "usePrinterMetrics" => {
                    this.use_printer_metrics = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotSuppressParagraphBorders" => {
                    this.do_not_suppress_paragraph_borders =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "wrapTrailSpaces" => {
                    this.wrap_trail_spaces = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "footnoteLayoutLikeWW8" => {
                    this.footnote_layout_like_ww8 = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "shapeLayoutLikeWW8" => {
                    this.shape_layout_like_ww8 = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "alignTablesRowByRow" => {
                    this.align_tables_row_by_row = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "forgetLastTabAlignment" => {
                    this.forget_last_tab_alignment = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "adjustLineHeightInTable" => {
                    this.adjust_line_height_in_table = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "autoSpaceLikeWord95" => {
                    this.auto_space_like_word95 = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noSpaceRaiseLower" => {
                    this.no_space_raise_lower = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotUseHTMLParagraphAutoSpacing" => {
                    this.do_not_use_html_paragraph_auto_spacing =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "layoutRawTableWidth" => {
                    this.layout_raw_table_width = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "layoutTableRowsApart" => {
                    this.layout_table_rows_apart = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "useWord97LineBreakRules" => {
                    this.use_word97_line_break_rules = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotBreakWrappedTables" => {
                    this.do_not_break_wrapped_tables = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotSnapToGridInCell" => {
                    this.do_not_snap_to_grid_in_cell = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "selectFldWithFirstOrLastChar" => {
                    this.select_fld_with_first_or_last_char =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "applyBreakingRules" => {
                    this.apply_breaking_rules = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotWrapTextWithPunct" => {
                    this.do_not_wrap_text_with_punct = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotUseEastAsianBreakRules" => {
                    this.do_not_use_east_asian_break_rules =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "useWord2002TableStyleRules" => {
                    this.use_word2002_table_style_rules = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "growAutofit" => {
                    this.grow_autofit = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "useFELayout" => {
                    this.use_fe_layout = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "useNormalStyleForList" => {
                    this.use_normal_style_for_list = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotUseIndentAsNumberingTabStop" => {
                    this.do_not_use_indent_as_numbering_tab_stop =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "useAltKinsokuLineBreakRules" => {
                    this.use_alt_kinsoku_line_break_rules = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "allowSpaceOfSameStyleInTable" => {
                    this.allow_space_of_same_style_in_table =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotSuppressIndentation" => {
                    this.do_not_suppress_indentation = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotAutofitConstrainedTables" => {
                    this.do_not_autofit_constrained_tables =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "autofitToFirstFixedWidthCell" => {
                    this.autofit_to_first_fixed_width_cell =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "underlineTabInNumList" => {
                    this.underline_tab_in_num_list = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "displayHangulFixedWidth" => {
                    this.display_hangul_fixed_width = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "splitPgBreakAndParaMark" => {
                    this.split_pg_break_and_para_mark = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotVertAlignCellWithSp" => {
                    this.do_not_vert_align_cell_with_sp = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotBreakConstrainedForcedTable" => {
                    this.do_not_break_constrained_forced_table =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotVertAlignInTxbx" => {
                    this.do_not_vert_align_in_txbx = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "useAnsiKerningPairs" => {
                    this.use_ansi_kerning_pairs = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "cachedColBalance" => {
                    this.cached_col_balance = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "compatSetting" => {
                    this.compat_setting
                        .push(CompatSetting::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "unexpected child <{other}> within this element"
                    )));
                }
            }
        }
        Ok(this)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.use_single_borderfor_contiguous_cells {
            let mut e = doc
                .create_element("w:useSingleBorderforContiguousCells", Some(ns.into()))
                .expect("w:useSingleBorderforContiguousCells");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:useSingleBorderforContiguousCells");
        }
        if let Some(v) = &self.wp_justification {
            let mut e = doc
                .create_element("w:wpJustification", Some(ns.into()))
                .expect("w:wpJustification");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:wpJustification");
        }
        if let Some(v) = &self.no_tab_hang_ind {
            let mut e = doc
                .create_element("w:noTabHangInd", Some(ns.into()))
                .expect("w:noTabHangInd");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:noTabHangInd");
        }
        if let Some(v) = &self.no_leading {
            let mut e = doc
                .create_element("w:noLeading", Some(ns.into()))
                .expect("w:noLeading");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:noLeading");
        }
        if let Some(v) = &self.space_for_ul {
            let mut e = doc
                .create_element("w:spaceForUL", Some(ns.into()))
                .expect("w:spaceForUL");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:spaceForUL");
        }
        if let Some(v) = &self.no_column_balance {
            let mut e = doc
                .create_element("w:noColumnBalance", Some(ns.into()))
                .expect("w:noColumnBalance");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:noColumnBalance");
        }
        if let Some(v) = &self.balance_single_byte_double_byte_width {
            let mut e = doc
                .create_element("w:balanceSingleByteDoubleByteWidth", Some(ns.into()))
                .expect("w:balanceSingleByteDoubleByteWidth");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:balanceSingleByteDoubleByteWidth");
        }
        if let Some(v) = &self.no_extra_line_spacing {
            let mut e = doc
                .create_element("w:noExtraLineSpacing", Some(ns.into()))
                .expect("w:noExtraLineSpacing");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:noExtraLineSpacing");
        }
        if let Some(v) = &self.do_not_leave_backslash_alone {
            let mut e = doc
                .create_element("w:doNotLeaveBackslashAlone", Some(ns.into()))
                .expect("w:doNotLeaveBackslashAlone");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotLeaveBackslashAlone");
        }
        if let Some(v) = &self.ul_trail_space {
            let mut e = doc
                .create_element("w:ulTrailSpace", Some(ns.into()))
                .expect("w:ulTrailSpace");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:ulTrailSpace");
        }
        if let Some(v) = &self.do_not_expand_shift_return {
            let mut e = doc
                .create_element("w:doNotExpandShiftReturn", Some(ns.into()))
                .expect("w:doNotExpandShiftReturn");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:doNotExpandShiftReturn");
        }
        if let Some(v) = &self.spacing_in_whole_points {
            let mut e = doc
                .create_element("w:spacingInWholePoints", Some(ns.into()))
                .expect("w:spacingInWholePoints");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:spacingInWholePoints");
        }
        if let Some(v) = &self.line_wrap_like_word6 {
            let mut e = doc
                .create_element("w:lineWrapLikeWord6", Some(ns.into()))
                .expect("w:lineWrapLikeWord6");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:lineWrapLikeWord6");
        }
        if let Some(v) = &self.print_body_text_before_header {
            let mut e = doc
                .create_element("w:printBodyTextBeforeHeader", Some(ns.into()))
                .expect("w:printBodyTextBeforeHeader");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:printBodyTextBeforeHeader");
        }
        if let Some(v) = &self.print_col_black {
            let mut e = doc
                .create_element("w:printColBlack", Some(ns.into()))
                .expect("w:printColBlack");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:printColBlack");
        }
        if let Some(v) = &self.wp_space_width {
            let mut e = doc
                .create_element("w:wpSpaceWidth", Some(ns.into()))
                .expect("w:wpSpaceWidth");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:wpSpaceWidth");
        }
        if let Some(v) = &self.show_breaks_in_frames {
            let mut e = doc
                .create_element("w:showBreaksInFrames", Some(ns.into()))
                .expect("w:showBreaksInFrames");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:showBreaksInFrames");
        }
        if let Some(v) = &self.sub_font_by_size {
            let mut e = doc
                .create_element("w:subFontBySize", Some(ns.into()))
                .expect("w:subFontBySize");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:subFontBySize");
        }
        if let Some(v) = &self.suppress_bottom_spacing {
            let mut e = doc
                .create_element("w:suppressBottomSpacing", Some(ns.into()))
                .expect("w:suppressBottomSpacing");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:suppressBottomSpacing");
        }
        if let Some(v) = &self.suppress_top_spacing {
            let mut e = doc
                .create_element("w:suppressTopSpacing", Some(ns.into()))
                .expect("w:suppressTopSpacing");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:suppressTopSpacing");
        }
        if let Some(v) = &self.suppress_spacing_at_top_of_page {
            let mut e = doc
                .create_element("w:suppressSpacingAtTopOfPage", Some(ns.into()))
                .expect("w:suppressSpacingAtTopOfPage");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:suppressSpacingAtTopOfPage");
        }
        if let Some(v) = &self.suppress_top_spacing_wp {
            let mut e = doc
                .create_element("w:suppressTopSpacingWP", Some(ns.into()))
                .expect("w:suppressTopSpacingWP");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:suppressTopSpacingWP");
        }
        if let Some(v) = &self.suppress_sp_bf_after_pg_brk {
            let mut e = doc
                .create_element("w:suppressSpBfAfterPgBrk", Some(ns.into()))
                .expect("w:suppressSpBfAfterPgBrk");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:suppressSpBfAfterPgBrk");
        }
        if let Some(v) = &self.swap_borders_facing_pages {
            let mut e = doc
                .create_element("w:swapBordersFacingPages", Some(ns.into()))
                .expect("w:swapBordersFacingPages");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:swapBordersFacingPages");
        }
        if let Some(v) = &self.conv_mail_merge_esc {
            let mut e = doc
                .create_element("w:convMailMergeEsc", Some(ns.into()))
                .expect("w:convMailMergeEsc");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:convMailMergeEsc");
        }
        if let Some(v) = &self.truncate_font_heights_like_wp6 {
            let mut e = doc
                .create_element("w:truncateFontHeightsLikeWP6", Some(ns.into()))
                .expect("w:truncateFontHeightsLikeWP6");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:truncateFontHeightsLikeWP6");
        }
        if let Some(v) = &self.mw_small_caps {
            let mut e = doc
                .create_element("w:mwSmallCaps", Some(ns.into()))
                .expect("w:mwSmallCaps");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:mwSmallCaps");
        }
        if let Some(v) = &self.use_printer_metrics {
            let mut e = doc
                .create_element("w:usePrinterMetrics", Some(ns.into()))
                .expect("w:usePrinterMetrics");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:usePrinterMetrics");
        }
        if let Some(v) = &self.do_not_suppress_paragraph_borders {
            let mut e = doc
                .create_element("w:doNotSuppressParagraphBorders", Some(ns.into()))
                .expect("w:doNotSuppressParagraphBorders");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotSuppressParagraphBorders");
        }
        if let Some(v) = &self.wrap_trail_spaces {
            let mut e = doc
                .create_element("w:wrapTrailSpaces", Some(ns.into()))
                .expect("w:wrapTrailSpaces");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:wrapTrailSpaces");
        }
        if let Some(v) = &self.footnote_layout_like_ww8 {
            let mut e = doc
                .create_element("w:footnoteLayoutLikeWW8", Some(ns.into()))
                .expect("w:footnoteLayoutLikeWW8");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:footnoteLayoutLikeWW8");
        }
        if let Some(v) = &self.shape_layout_like_ww8 {
            let mut e = doc
                .create_element("w:shapeLayoutLikeWW8", Some(ns.into()))
                .expect("w:shapeLayoutLikeWW8");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:shapeLayoutLikeWW8");
        }
        if let Some(v) = &self.align_tables_row_by_row {
            let mut e = doc
                .create_element("w:alignTablesRowByRow", Some(ns.into()))
                .expect("w:alignTablesRowByRow");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:alignTablesRowByRow");
        }
        if let Some(v) = &self.forget_last_tab_alignment {
            let mut e = doc
                .create_element("w:forgetLastTabAlignment", Some(ns.into()))
                .expect("w:forgetLastTabAlignment");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:forgetLastTabAlignment");
        }
        if let Some(v) = &self.adjust_line_height_in_table {
            let mut e = doc
                .create_element("w:adjustLineHeightInTable", Some(ns.into()))
                .expect("w:adjustLineHeightInTable");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:adjustLineHeightInTable");
        }
        if let Some(v) = &self.auto_space_like_word95 {
            let mut e = doc
                .create_element("w:autoSpaceLikeWord95", Some(ns.into()))
                .expect("w:autoSpaceLikeWord95");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:autoSpaceLikeWord95");
        }
        if let Some(v) = &self.no_space_raise_lower {
            let mut e = doc
                .create_element("w:noSpaceRaiseLower", Some(ns.into()))
                .expect("w:noSpaceRaiseLower");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:noSpaceRaiseLower");
        }
        if let Some(v) = &self.do_not_use_html_paragraph_auto_spacing {
            let mut e = doc
                .create_element("w:doNotUseHTMLParagraphAutoSpacing", Some(ns.into()))
                .expect("w:doNotUseHTMLParagraphAutoSpacing");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotUseHTMLParagraphAutoSpacing");
        }
        if let Some(v) = &self.layout_raw_table_width {
            let mut e = doc
                .create_element("w:layoutRawTableWidth", Some(ns.into()))
                .expect("w:layoutRawTableWidth");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:layoutRawTableWidth");
        }
        if let Some(v) = &self.layout_table_rows_apart {
            let mut e = doc
                .create_element("w:layoutTableRowsApart", Some(ns.into()))
                .expect("w:layoutTableRowsApart");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:layoutTableRowsApart");
        }
        if let Some(v) = &self.use_word97_line_break_rules {
            let mut e = doc
                .create_element("w:useWord97LineBreakRules", Some(ns.into()))
                .expect("w:useWord97LineBreakRules");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:useWord97LineBreakRules");
        }
        if let Some(v) = &self.do_not_break_wrapped_tables {
            let mut e = doc
                .create_element("w:doNotBreakWrappedTables", Some(ns.into()))
                .expect("w:doNotBreakWrappedTables");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotBreakWrappedTables");
        }
        if let Some(v) = &self.do_not_snap_to_grid_in_cell {
            let mut e = doc
                .create_element("w:doNotSnapToGridInCell", Some(ns.into()))
                .expect("w:doNotSnapToGridInCell");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:doNotSnapToGridInCell");
        }
        if let Some(v) = &self.select_fld_with_first_or_last_char {
            let mut e = doc
                .create_element("w:selectFldWithFirstOrLastChar", Some(ns.into()))
                .expect("w:selectFldWithFirstOrLastChar");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:selectFldWithFirstOrLastChar");
        }
        if let Some(v) = &self.apply_breaking_rules {
            let mut e = doc
                .create_element("w:applyBreakingRules", Some(ns.into()))
                .expect("w:applyBreakingRules");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:applyBreakingRules");
        }
        if let Some(v) = &self.do_not_wrap_text_with_punct {
            let mut e = doc
                .create_element("w:doNotWrapTextWithPunct", Some(ns.into()))
                .expect("w:doNotWrapTextWithPunct");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:doNotWrapTextWithPunct");
        }
        if let Some(v) = &self.do_not_use_east_asian_break_rules {
            let mut e = doc
                .create_element("w:doNotUseEastAsianBreakRules", Some(ns.into()))
                .expect("w:doNotUseEastAsianBreakRules");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotUseEastAsianBreakRules");
        }
        if let Some(v) = &self.use_word2002_table_style_rules {
            let mut e = doc
                .create_element("w:useWord2002TableStyleRules", Some(ns.into()))
                .expect("w:useWord2002TableStyleRules");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:useWord2002TableStyleRules");
        }
        if let Some(v) = &self.grow_autofit {
            let mut e = doc
                .create_element("w:growAutofit", Some(ns.into()))
                .expect("w:growAutofit");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:growAutofit");
        }
        if let Some(v) = &self.use_fe_layout {
            let mut e = doc
                .create_element("w:useFELayout", Some(ns.into()))
                .expect("w:useFELayout");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:useFELayout");
        }
        if let Some(v) = &self.use_normal_style_for_list {
            let mut e = doc
                .create_element("w:useNormalStyleForList", Some(ns.into()))
                .expect("w:useNormalStyleForList");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:useNormalStyleForList");
        }
        if let Some(v) = &self.do_not_use_indent_as_numbering_tab_stop {
            let mut e = doc
                .create_element("w:doNotUseIndentAsNumberingTabStop", Some(ns.into()))
                .expect("w:doNotUseIndentAsNumberingTabStop");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotUseIndentAsNumberingTabStop");
        }
        if let Some(v) = &self.use_alt_kinsoku_line_break_rules {
            let mut e = doc
                .create_element("w:useAltKinsokuLineBreakRules", Some(ns.into()))
                .expect("w:useAltKinsokuLineBreakRules");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:useAltKinsokuLineBreakRules");
        }
        if let Some(v) = &self.allow_space_of_same_style_in_table {
            let mut e = doc
                .create_element("w:allowSpaceOfSameStyleInTable", Some(ns.into()))
                .expect("w:allowSpaceOfSameStyleInTable");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:allowSpaceOfSameStyleInTable");
        }
        if let Some(v) = &self.do_not_suppress_indentation {
            let mut e = doc
                .create_element("w:doNotSuppressIndentation", Some(ns.into()))
                .expect("w:doNotSuppressIndentation");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotSuppressIndentation");
        }
        if let Some(v) = &self.do_not_autofit_constrained_tables {
            let mut e = doc
                .create_element("w:doNotAutofitConstrainedTables", Some(ns.into()))
                .expect("w:doNotAutofitConstrainedTables");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotAutofitConstrainedTables");
        }
        if let Some(v) = &self.autofit_to_first_fixed_width_cell {
            let mut e = doc
                .create_element("w:autofitToFirstFixedWidthCell", Some(ns.into()))
                .expect("w:autofitToFirstFixedWidthCell");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:autofitToFirstFixedWidthCell");
        }
        if let Some(v) = &self.underline_tab_in_num_list {
            let mut e = doc
                .create_element("w:underlineTabInNumList", Some(ns.into()))
                .expect("w:underlineTabInNumList");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:underlineTabInNumList");
        }
        if let Some(v) = &self.display_hangul_fixed_width {
            let mut e = doc
                .create_element("w:displayHangulFixedWidth", Some(ns.into()))
                .expect("w:displayHangulFixedWidth");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:displayHangulFixedWidth");
        }
        if let Some(v) = &self.split_pg_break_and_para_mark {
            let mut e = doc
                .create_element("w:splitPgBreakAndParaMark", Some(ns.into()))
                .expect("w:splitPgBreakAndParaMark");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:splitPgBreakAndParaMark");
        }
        if let Some(v) = &self.do_not_vert_align_cell_with_sp {
            let mut e = doc
                .create_element("w:doNotVertAlignCellWithSp", Some(ns.into()))
                .expect("w:doNotVertAlignCellWithSp");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotVertAlignCellWithSp");
        }
        if let Some(v) = &self.do_not_break_constrained_forced_table {
            let mut e = doc
                .create_element("w:doNotBreakConstrainedForcedTable", Some(ns.into()))
                .expect("w:doNotBreakConstrainedForcedTable");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e)
                .expect("append w:doNotBreakConstrainedForcedTable");
        }
        if let Some(v) = &self.do_not_vert_align_in_txbx {
            let mut e = doc
                .create_element("w:doNotVertAlignInTxbx", Some(ns.into()))
                .expect("w:doNotVertAlignInTxbx");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:doNotVertAlignInTxbx");
        }
        if let Some(v) = &self.use_ansi_kerning_pairs {
            let mut e = doc
                .create_element("w:useAnsiKerningPairs", Some(ns.into()))
                .expect("w:useAnsiKerningPairs");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:useAnsiKerningPairs");
        }
        if let Some(v) = &self.cached_col_balance {
            let mut e = doc
                .create_element("w:cachedColBalance", Some(ns.into()))
                .expect("w:cachedColBalance");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            el.append_child(e).expect("append w:cachedColBalance");
        }
        for v in &self.compat_setting {
            let mut e = doc
                .create_element("w:compatSetting", Some(ns.into()))
                .expect("w:compatSetting");
            v.append(&mut e, doc, ns);
            el.append_child(e).expect("append w:compatSetting");
        }
    }
}

/// The document settings part of a WordprocessingML document (`w:settings`
/// element, `word/settings.xml`; ISO/IEC 29500-1 11.3.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    conformance: ConformanceClass,
    /// The `w:writeProtection` child.
    write_protection: Option<WriteProtection>,
    /// The `w:view` child.
    view: Option<ST_View>,
    /// The `w:zoom` child.
    zoom: Option<Zoom>,
    /// The `w:removePersonalInformation` child.
    remove_personal_information: Option<ST_OnOff>,
    /// The `w:removeDateAndTime` child.
    remove_date_and_time: Option<ST_OnOff>,
    /// The `w:doNotDisplayPageBoundaries` child.
    do_not_display_page_boundaries: Option<ST_OnOff>,
    /// The `w:displayBackgroundShape` child.
    display_background_shape: Option<ST_OnOff>,
    /// The `w:printPostScriptOverText` child.
    print_post_script_over_text: Option<ST_OnOff>,
    /// The `w:printFractionalCharacterWidth` child.
    print_fractional_character_width: Option<ST_OnOff>,
    /// The `w:printFormsData` child.
    print_forms_data: Option<ST_OnOff>,
    /// The `w:embedTrueTypeFonts` child.
    embed_true_type_fonts: Option<ST_OnOff>,
    /// The `w:embedSystemFonts` child.
    embed_system_fonts: Option<ST_OnOff>,
    /// The `w:saveSubsetFonts` child.
    save_subset_fonts: Option<ST_OnOff>,
    /// The `w:saveFormsData` child.
    save_forms_data: Option<ST_OnOff>,
    /// The `w:mirrorMargins` child.
    mirror_margins: Option<ST_OnOff>,
    /// The `w:alignBordersAndEdges` child.
    align_borders_and_edges: Option<ST_OnOff>,
    /// The `w:bordersDoNotSurroundHeader` child.
    borders_do_not_surround_header: Option<ST_OnOff>,
    /// The `w:bordersDoNotSurroundFooter` child.
    borders_do_not_surround_footer: Option<ST_OnOff>,
    /// The `w:gutterAtTop` child.
    gutter_at_top: Option<ST_OnOff>,
    /// The `w:hideSpellingErrors` child.
    hide_spelling_errors: Option<ST_OnOff>,
    /// The `w:hideGrammaticalErrors` child.
    hide_grammatical_errors: Option<ST_OnOff>,
    /// The `w:activeWritingStyle*` children, in declaration order.
    active_writing_style: Vec<WritingStyle>,
    /// The `w:proofState` child.
    proof_state: Option<ProofState>,
    /// The `w:formsDesign` child.
    forms_design: Option<ST_OnOff>,
    /// The `w:attachedTemplate` child.
    attached_template: Option<ST_RelationshipId>,
    /// The `w:linkStyles` child.
    link_styles: Option<ST_OnOff>,
    /// The `w:stylePaneFormatFilter` child.
    style_pane_format_filter: Option<StylePaneFormatFilter>,
    /// The `w:stylePaneSortMethod` child.
    style_pane_sort_method: Option<ST_StyleSort>,
    /// The `w:documentType` child.
    document_type: Option<ST_String>,
    /// The `w:mailMerge` child.
    mail_merge: Option<MailMerge>,
    /// The `w:revisionView` child.
    revision_view: Option<TrackChangesView>,
    /// The `w:trackRevisions` child.
    track_revisions: Option<ST_OnOff>,
    /// The `w:doNotTrackMoves` child.
    do_not_track_moves: Option<ST_OnOff>,
    /// The `w:doNotTrackFormatting` child.
    do_not_track_formatting: Option<ST_OnOff>,
    /// The `w:documentProtection` child.
    document_protection: Option<DocumentProtection>,
    /// The `w:autoFormatOverride` child.
    auto_format_override: Option<ST_OnOff>,
    /// The `w:styleLockTheme` child.
    style_lock_theme: Option<ST_OnOff>,
    /// The `w:styleLockQFSet` child.
    style_lock_qf_set: Option<ST_OnOff>,
    /// The `w:defaultTabStop` child.
    default_tab_stop: Option<ST_TwipsMeasure>,
    /// The `w:autoHyphenation` child.
    auto_hyphenation: Option<ST_OnOff>,
    /// The `w:consecutiveHyphenLimit` child.
    consecutive_hyphen_limit: Option<ST_DecimalNumber>,
    /// The `w:hyphenationZone` child.
    hyphenation_zone: Option<ST_TwipsMeasure>,
    /// The `w:doNotHyphenateCaps` child.
    do_not_hyphenate_caps: Option<ST_OnOff>,
    /// The `w:showEnvelope` child.
    show_envelope: Option<ST_OnOff>,
    /// The `w:summaryLength` child.
    summary_length: Option<ST_MeasurementOrPercent>,
    /// The `w:clickAndTypeStyle` child.
    click_and_type_style: Option<ST_String>,
    /// The `w:defaultTableStyle` child.
    default_table_style: Option<ST_String>,
    /// The `w:evenAndOddHeaders` child.
    even_and_odd_headers: Option<ST_OnOff>,
    /// The `w:bookFoldRevPrinting` child.
    book_fold_rev_printing: Option<ST_OnOff>,
    /// The `w:bookFoldPrinting` child.
    book_fold_printing: Option<ST_OnOff>,
    /// The `w:bookFoldPrintingSheets` child.
    book_fold_printing_sheets: Option<ST_DecimalNumber>,
    /// The `w:drawingGridHorizontalSpacing` child.
    drawing_grid_horizontal_spacing: Option<ST_TwipsMeasure>,
    /// The `w:drawingGridVerticalSpacing` child.
    drawing_grid_vertical_spacing: Option<ST_TwipsMeasure>,
    /// The `w:displayHorizontalDrawingGridEvery` child.
    display_horizontal_drawing_grid_every: Option<ST_DecimalNumber>,
    /// The `w:displayVerticalDrawingGridEvery` child.
    display_vertical_drawing_grid_every: Option<ST_DecimalNumber>,
    /// The `w:doNotUseMarginsForDrawingGridOrigin` child.
    do_not_use_margins_for_drawing_grid_origin: Option<ST_OnOff>,
    /// The `w:drawingGridHorizontalOrigin` child.
    drawing_grid_horizontal_origin: Option<ST_TwipsMeasure>,
    /// The `w:drawingGridVerticalOrigin` child.
    drawing_grid_vertical_origin: Option<ST_TwipsMeasure>,
    /// The `w:doNotShadeFormData` child.
    do_not_shade_form_data: Option<ST_OnOff>,
    /// The `w:noPunctuationKerning` child.
    no_punctuation_kerning: Option<ST_OnOff>,
    /// The `w:characterSpacingControl` child.
    character_spacing_control: Option<ST_CharacterSpacing>,
    /// The `w:printTwoOnOne` child.
    print_two_on_one: Option<ST_OnOff>,
    /// The `w:strictFirstAndLastChars` child.
    strict_first_and_last_chars: Option<ST_OnOff>,
    /// The `w:noLineBreaksAfter` child.
    no_line_breaks_after: Option<Kinsoku>,
    /// The `w:noLineBreaksBefore` child.
    no_line_breaks_before: Option<Kinsoku>,
    /// The `w:savePreviewPicture` child.
    save_preview_picture: Option<ST_OnOff>,
    /// The `w:doNotValidateAgainstSchema` child.
    do_not_validate_against_schema: Option<ST_OnOff>,
    /// The `w:saveInvalidXml` child.
    save_invalid_xml: Option<ST_OnOff>,
    /// The `w:ignoreMixedContent` child.
    ignore_mixed_content: Option<ST_OnOff>,
    /// The `w:alwaysShowPlaceholderText` child.
    always_show_placeholder_text: Option<ST_OnOff>,
    /// The `w:doNotDemarcateInvalidXml` child.
    do_not_demarcate_invalid_xml: Option<ST_OnOff>,
    /// The `w:saveXmlDataOnly` child.
    save_xml_data_only: Option<ST_OnOff>,
    /// The `w:useXSLTWhenSaving` child.
    use_xslt_when_saving: Option<ST_OnOff>,
    /// The `w:saveThroughXslt` child.
    save_through_xslt: Option<SaveThroughXslt>,
    /// The `w:showXMLTags` child.
    show_xml_tags: Option<ST_OnOff>,
    /// The `w:alwaysMergeEmptyNamespace` child.
    always_merge_empty_namespace: Option<ST_OnOff>,
    /// The `w:updateFields` child.
    update_fields: Option<ST_OnOff>,
    /// The `w:footnotePr` child.
    footnote_pr: Option<FtnEdnDocProps>,
    /// The `w:endnotePr` child.
    endnote_pr: Option<FtnEdnDocProps>,
    /// The `w:compat` child.
    compat: Option<Compat>,
    /// The `w:docVars` child.
    doc_vars: Vec<DocVar>,
    /// The `w:rsids` child.
    rsids: Option<DocRsids>,
    /// The `w:attachedSchema*` children, in declaration order.
    attached_schema: Vec<ST_String>,
    /// The `w:themeFontLang` child.
    theme_font_lang: Option<ThemeFontLang>,
    /// The `w:clrSchemeMapping` child.
    clr_scheme_mapping: Option<ColorSchemeMapping>,
    /// The `w:doNotIncludeSubdocsInStats` child.
    do_not_include_subdocs_in_stats: Option<ST_OnOff>,
    /// The `w:doNotAutoCompressPictures` child.
    do_not_auto_compress_pictures: Option<ST_OnOff>,
    /// The `w:forceUpgrade` child.
    force_upgrade: Option<bool>,
    /// The `w:captions` child.
    captions: Vec<Caption>,
    /// The `w:readModeInkLockDown` child.
    read_mode_ink_lock_down: Option<ReadingModeInkLockDown>,
    /// The `w:smartTagType*` children, in declaration order.
    smart_tag_type: Vec<SmartTagType>,
    /// The `w:doNotEmbedSmartTags` child.
    do_not_embed_smart_tags: Option<ST_OnOff>,
    /// The `w:decimalSymbol` child.
    decimal_symbol: Option<ST_String>,
    /// The `w:listSeparator` child.
    list_separator: Option<ST_String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            conformance: ConformanceClass::Strict,
            write_protection: None,
            view: None,
            zoom: None,
            remove_personal_information: None,
            remove_date_and_time: None,
            do_not_display_page_boundaries: None,
            display_background_shape: None,
            print_post_script_over_text: None,
            print_fractional_character_width: None,
            print_forms_data: None,
            embed_true_type_fonts: None,
            embed_system_fonts: None,
            save_subset_fonts: None,
            save_forms_data: None,
            mirror_margins: None,
            align_borders_and_edges: None,
            borders_do_not_surround_header: None,
            borders_do_not_surround_footer: None,
            gutter_at_top: None,
            hide_spelling_errors: None,
            hide_grammatical_errors: None,
            active_writing_style: Vec::new(),
            proof_state: None,
            forms_design: None,
            attached_template: None,
            link_styles: None,
            style_pane_format_filter: None,
            style_pane_sort_method: None,
            document_type: None,
            mail_merge: None,
            revision_view: None,
            track_revisions: None,
            do_not_track_moves: None,
            do_not_track_formatting: None,
            document_protection: None,
            auto_format_override: None,
            style_lock_theme: None,
            style_lock_qf_set: None,
            default_tab_stop: None,
            auto_hyphenation: None,
            consecutive_hyphen_limit: None,
            hyphenation_zone: None,
            do_not_hyphenate_caps: None,
            show_envelope: None,
            summary_length: None,
            click_and_type_style: None,
            default_table_style: None,
            even_and_odd_headers: None,
            book_fold_rev_printing: None,
            book_fold_printing: None,
            book_fold_printing_sheets: None,
            drawing_grid_horizontal_spacing: None,
            drawing_grid_vertical_spacing: None,
            display_horizontal_drawing_grid_every: None,
            display_vertical_drawing_grid_every: None,
            do_not_use_margins_for_drawing_grid_origin: None,
            drawing_grid_horizontal_origin: None,
            drawing_grid_vertical_origin: None,
            do_not_shade_form_data: None,
            no_punctuation_kerning: None,
            character_spacing_control: None,
            print_two_on_one: None,
            strict_first_and_last_chars: None,
            no_line_breaks_after: None,
            no_line_breaks_before: None,
            save_preview_picture: None,
            do_not_validate_against_schema: None,
            save_invalid_xml: None,
            ignore_mixed_content: None,
            always_show_placeholder_text: None,
            do_not_demarcate_invalid_xml: None,
            save_xml_data_only: None,
            use_xslt_when_saving: None,
            save_through_xslt: None,
            show_xml_tags: None,
            always_merge_empty_namespace: None,
            update_fields: None,
            footnote_pr: None,
            endnote_pr: None,
            compat: None,
            doc_vars: Vec::new(),
            rsids: None,
            attached_schema: Vec::new(),
            theme_font_lang: None,
            clr_scheme_mapping: None,
            do_not_include_subdocs_in_stats: None,
            do_not_auto_compress_pictures: None,
            force_upgrade: None,
            captions: Vec::new(),
            read_mode_ink_lock_down: None,
            smart_tag_type: Vec::new(),
            do_not_embed_smart_tags: None,
            decimal_symbol: None,
            list_separator: None,
        }
    }
}

impl Settings {
    /// Create an empty settings part.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create an empty settings part targeting the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            ..Self::default()
        }
    }

    /// The conformance class this settings part targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            W_NS
        } else {
            W_NS_TRANSITIONAL
        }
    }

    /// Parse a WordprocessingML settings part from XML.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::WordprocessingMLDocumentSettings, conformance, xml)?;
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
        if root.local_name().as_ref() != "settings" {
            return Err(unsupported(format!(
                "expected <settings> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "settings root namespace {:#?} does not match conformance {conformance:?} (expected {expected_ns})",
                root.namespace_name().as_deref()
            )));
        }
        let mut this = Self {
            conformance,
            ..Self::default()
        };
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:settings>: <{}> is in {:?} but the settings namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            match local.as_ref() {
                "writeProtection" => {
                    this.write_protection = Some(WriteProtection::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "view" => {
                    this.view = Some(ST_View::parse(w_val_string(&child, expected_ns)?.format())?);
                    cursor = child.next_element_sibling();
                }
                "zoom" => {
                    this.zoom = Some(Zoom::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "removePersonalInformation" => {
                    this.remove_personal_information = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "removeDateAndTime" => {
                    this.remove_date_and_time = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotDisplayPageBoundaries" => {
                    this.do_not_display_page_boundaries = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "displayBackgroundShape" => {
                    this.display_background_shape = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "printPostScriptOverText" => {
                    this.print_post_script_over_text = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "printFractionalCharacterWidth" => {
                    this.print_fractional_character_width = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "printFormsData" => {
                    this.print_forms_data = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "embedTrueTypeFonts" => {
                    this.embed_true_type_fonts = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "embedSystemFonts" => {
                    this.embed_system_fonts = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "saveSubsetFonts" => {
                    this.save_subset_fonts = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "saveFormsData" => {
                    this.save_forms_data = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "mirrorMargins" => {
                    this.mirror_margins = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "alignBordersAndEdges" => {
                    this.align_borders_and_edges = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "bordersDoNotSurroundHeader" => {
                    this.borders_do_not_surround_header = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "bordersDoNotSurroundFooter" => {
                    this.borders_do_not_surround_footer = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "gutterAtTop" => {
                    this.gutter_at_top = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "hideSpellingErrors" => {
                    this.hide_spelling_errors = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "hideGrammaticalErrors" => {
                    this.hide_grammatical_errors = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "activeWritingStyle" => {
                    this.active_writing_style
                        .push(WritingStyle::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "proofState" => {
                    this.proof_state = Some(ProofState::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "formsDesign" => {
                    this.forms_design = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "attachedTemplate" => {
                    this.attached_template = relationship_attr(&child).map(ST_RelationshipId::new);
                    cursor = child.next_element_sibling();
                }
                "linkStyles" => {
                    this.link_styles = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "stylePaneFormatFilter" => {
                    this.style_pane_format_filter =
                        Some(StylePaneFormatFilter::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "stylePaneSortMethod" => {
                    this.style_pane_sort_method = Some(ST_StyleSort::parse(
                        w_val_string(&child, expected_ns)?.format(),
                    )?);
                    cursor = child.next_element_sibling();
                }
                "documentType" => {
                    this.document_type = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "mailMerge" => {
                    this.mail_merge = Some(MailMerge::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "revisionView" => {
                    this.revision_view = Some(TrackChangesView::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "trackRevisions" => {
                    this.track_revisions = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotTrackMoves" => {
                    this.do_not_track_moves = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotTrackFormatting" => {
                    this.do_not_track_formatting = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "documentProtection" => {
                    this.document_protection =
                        Some(DocumentProtection::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "autoFormatOverride" => {
                    this.auto_format_override = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "styleLockTheme" => {
                    this.style_lock_theme = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "styleLockQFSet" => {
                    this.style_lock_qf_set = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "defaultTabStop" => {
                    this.default_tab_stop = tbl_width_attr(&child, expected_ns, "val")
                        .map(|v| ST_TwipsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "autoHyphenation" => {
                    this.auto_hyphenation = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "consecutiveHyphenLimit" => {
                    this.consecutive_hyphen_limit =
                        Some(w_val_decimal_number(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "hyphenationZone" => {
                    this.hyphenation_zone = tbl_width_attr(&child, expected_ns, "val")
                        .map(|v| ST_TwipsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "doNotHyphenateCaps" => {
                    this.do_not_hyphenate_caps = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "showEnvelope" => {
                    this.show_envelope = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "summaryLength" => {
                    this.summary_length = tbl_width_attr(&child, expected_ns, "val")
                        .map(ST_MeasurementOrPercent::new);
                    cursor = child.next_element_sibling();
                }
                "clickAndTypeStyle" => {
                    this.click_and_type_style = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "defaultTableStyle" => {
                    this.default_table_style = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "evenAndOddHeaders" => {
                    this.even_and_odd_headers = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "bookFoldRevPrinting" => {
                    this.book_fold_rev_printing = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "bookFoldPrinting" => {
                    this.book_fold_printing = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "bookFoldPrintingSheets" => {
                    this.book_fold_printing_sheets =
                        Some(w_val_decimal_number(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "drawingGridHorizontalSpacing" => {
                    this.drawing_grid_horizontal_spacing =
                        tbl_width_attr(&child, expected_ns, "val")
                            .map(|v| ST_TwipsMeasure::parse(&v))
                            .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "drawingGridVerticalSpacing" => {
                    this.drawing_grid_vertical_spacing = tbl_width_attr(&child, expected_ns, "val")
                        .map(|v| ST_TwipsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "displayHorizontalDrawingGridEvery" => {
                    this.display_horizontal_drawing_grid_every =
                        Some(w_val_decimal_number(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "displayVerticalDrawingGridEvery" => {
                    this.display_vertical_drawing_grid_every =
                        Some(w_val_decimal_number(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotUseMarginsForDrawingGridOrigin" => {
                    this.do_not_use_margins_for_drawing_grid_origin =
                        Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "drawingGridHorizontalOrigin" => {
                    this.drawing_grid_horizontal_origin =
                        tbl_width_attr(&child, expected_ns, "val")
                            .map(|v| ST_TwipsMeasure::parse(&v))
                            .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "drawingGridVerticalOrigin" => {
                    this.drawing_grid_vertical_origin = tbl_width_attr(&child, expected_ns, "val")
                        .map(|v| ST_TwipsMeasure::parse(&v))
                        .transpose()?;
                    cursor = child.next_element_sibling();
                }
                "doNotShadeFormData" => {
                    this.do_not_shade_form_data = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noPunctuationKerning" => {
                    this.no_punctuation_kerning = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "characterSpacingControl" => {
                    this.character_spacing_control = Some(ST_CharacterSpacing::parse(
                        w_val_string(&child, expected_ns)?.format(),
                    )?);
                    cursor = child.next_element_sibling();
                }
                "printTwoOnOne" => {
                    this.print_two_on_one = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "strictFirstAndLastChars" => {
                    this.strict_first_and_last_chars = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noLineBreaksAfter" => {
                    this.no_line_breaks_after = Some(Kinsoku::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noLineBreaksBefore" => {
                    this.no_line_breaks_before = Some(Kinsoku::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "savePreviewPicture" => {
                    this.save_preview_picture = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotValidateAgainstSchema" => {
                    this.do_not_validate_against_schema = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "saveInvalidXml" => {
                    this.save_invalid_xml = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "ignoreMixedContent" => {
                    this.ignore_mixed_content = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "alwaysShowPlaceholderText" => {
                    this.always_show_placeholder_text = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotDemarcateInvalidXml" => {
                    this.do_not_demarcate_invalid_xml = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "saveXmlDataOnly" => {
                    this.save_xml_data_only = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "useXSLTWhenSaving" => {
                    this.use_xslt_when_saving = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "saveThroughXslt" => {
                    this.save_through_xslt = Some(SaveThroughXslt::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "showXMLTags" => {
                    this.show_xml_tags = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "alwaysMergeEmptyNamespace" => {
                    this.always_merge_empty_namespace = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "updateFields" => {
                    this.update_fields = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "footnotePr" => {
                    this.footnote_pr = Some(FtnEdnDocProps::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "endnotePr" => {
                    this.endnote_pr = Some(FtnEdnDocProps::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "compat" => {
                    this.compat = Some(Compat::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "docVars" => {
                    let mut inner = child.first_element_child();
                    while let Some(item) = inner {
                        if item.local_name().as_ref() != "docVar" {
                            return Err(unsupported(format!(
                                "expected <docVar> within <docVars> but got <{}>",
                                item.local_name().as_ref()
                            )));
                        }
                        this.doc_vars.push(DocVar::build(&item, expected_ns)?);
                        inner = item.next_element_sibling();
                    }
                    cursor = child.next_element_sibling();
                }
                "rsids" => {
                    this.rsids = Some(DocRsids::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "attachedSchema" => {
                    this.attached_schema
                        .push(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "themeFontLang" => {
                    this.theme_font_lang = Some(ThemeFontLang::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "clrSchemeMapping" => {
                    this.clr_scheme_mapping = Some(ColorSchemeMapping::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotIncludeSubdocsInStats" => {
                    this.do_not_include_subdocs_in_stats = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotAutoCompressPictures" => {
                    this.do_not_auto_compress_pictures = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "forceUpgrade" => {
                    this.force_upgrade = Some(true);
                    cursor = child.next_element_sibling();
                }
                "captions" => {
                    let mut inner = child.first_element_child();
                    while let Some(item) = inner {
                        if item.local_name().as_ref() != "caption" {
                            return Err(unsupported(format!(
                                "expected <caption> within <captions> but got <{}>",
                                item.local_name().as_ref()
                            )));
                        }
                        this.captions.push(Caption::build(&item, expected_ns)?);
                        inner = item.next_element_sibling();
                    }
                    cursor = child.next_element_sibling();
                }
                "readModeInkLockDown" => {
                    this.read_mode_ink_lock_down =
                        Some(ReadingModeInkLockDown::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "smartTagType" => {
                    this.smart_tag_type
                        .push(SmartTagType::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "doNotEmbedSmartTags" => {
                    this.do_not_embed_smart_tags = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "decimalSymbol" => {
                    this.decimal_symbol = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "listSeparator" => {
                    this.list_separator = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                other => {
                    return Err(unsupported(format!(
                        "settings child <{other}> is not supported (yet)"
                    )));
                }
            }
        }
        Ok(this)
    }

    /// Serialize the settings part to an XML string.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("w:settings", Some(ns.into()))
            .expect("w:settings");
        root.declare_namespace(Some("w"), ns).expect("xmlns:w");
        if let Some(v) = &self.write_protection {
            let mut e = doc
                .create_element("w:writeProtection", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.view {
            let mut e = doc
                .create_element("w:view", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.zoom {
            let mut e = doc
                .create_element("w:zoom", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.remove_personal_information {
            let mut e = doc
                .create_element("w:removePersonalInformation", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.remove_date_and_time {
            let mut e = doc
                .create_element("w:removeDateAndTime", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_display_page_boundaries {
            let mut e = doc
                .create_element("w:doNotDisplayPageBoundaries", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.display_background_shape {
            let mut e = doc
                .create_element("w:displayBackgroundShape", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.print_post_script_over_text {
            let mut e = doc
                .create_element("w:printPostScriptOverText", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.print_fractional_character_width {
            let mut e = doc
                .create_element("w:printFractionalCharacterWidth", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.print_forms_data {
            let mut e = doc
                .create_element("w:printFormsData", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.embed_true_type_fonts {
            let mut e = doc
                .create_element("w:embedTrueTypeFonts", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.embed_system_fonts {
            let mut e = doc
                .create_element("w:embedSystemFonts", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.save_subset_fonts {
            let mut e = doc
                .create_element("w:saveSubsetFonts", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.save_forms_data {
            let mut e = doc
                .create_element("w:saveFormsData", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.mirror_margins {
            let mut e = doc
                .create_element("w:mirrorMargins", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.align_borders_and_edges {
            let mut e = doc
                .create_element("w:alignBordersAndEdges", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.borders_do_not_surround_header {
            let mut e = doc
                .create_element("w:bordersDoNotSurroundHeader", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.borders_do_not_surround_footer {
            let mut e = doc
                .create_element("w:bordersDoNotSurroundFooter", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.gutter_at_top {
            let mut e = doc
                .create_element("w:gutterAtTop", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.hide_spelling_errors {
            let mut e = doc
                .create_element("w:hideSpellingErrors", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.hide_grammatical_errors {
            let mut e = doc
                .create_element("w:hideGrammaticalErrors", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        for v in &self.active_writing_style {
            let mut e = doc
                .create_element("w:activeWritingStyle", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.proof_state {
            let mut e = doc
                .create_element("w:proofState", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.forms_design {
            let mut e = doc
                .create_element("w:formsDesign", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.attached_template {
            let mut e = doc
                .create_element("w:attachedTemplate", Some(ns.into()))
                .expect("element");
            e.set_attribute("r:id", Some(r_ns_for(ns)), Some(v.format()))
                .expect("r:id");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.link_styles {
            let mut e = doc
                .create_element("w:linkStyles", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.style_pane_format_filter {
            let mut e = doc
                .create_element("w:stylePaneFormatFilter", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.style_pane_sort_method {
            let mut e = doc
                .create_element("w:stylePaneSortMethod", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.document_type {
            let mut e = doc
                .create_element("w:documentType", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.mail_merge {
            let mut e = doc
                .create_element("w:mailMerge", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.revision_view {
            let mut e = doc
                .create_element("w:revisionView", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.track_revisions {
            let mut e = doc
                .create_element("w:trackRevisions", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_track_moves {
            let mut e = doc
                .create_element("w:doNotTrackMoves", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_track_formatting {
            let mut e = doc
                .create_element("w:doNotTrackFormatting", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.document_protection {
            let mut e = doc
                .create_element("w:documentProtection", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.auto_format_override {
            let mut e = doc
                .create_element("w:autoFormatOverride", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.style_lock_theme {
            let mut e = doc
                .create_element("w:styleLockTheme", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.style_lock_qf_set {
            let mut e = doc
                .create_element("w:styleLockQFSet", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.default_tab_stop {
            let mut e = doc
                .create_element("w:defaultTabStop", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.auto_hyphenation {
            let mut e = doc
                .create_element("w:autoHyphenation", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.consecutive_hyphen_limit {
            let val = v.to_string();
            let mut e = doc
                .create_element("w:consecutiveHyphenLimit", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(&val))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.hyphenation_zone {
            let mut e = doc
                .create_element("w:hyphenationZone", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_hyphenate_caps {
            let mut e = doc
                .create_element("w:doNotHyphenateCaps", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.show_envelope {
            let mut e = doc
                .create_element("w:showEnvelope", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.summary_length {
            let mut e = doc
                .create_element("w:summaryLength", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.click_and_type_style {
            let mut e = doc
                .create_element("w:clickAndTypeStyle", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.default_table_style {
            let mut e = doc
                .create_element("w:defaultTableStyle", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.even_and_odd_headers {
            let mut e = doc
                .create_element("w:evenAndOddHeaders", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.book_fold_rev_printing {
            let mut e = doc
                .create_element("w:bookFoldRevPrinting", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.book_fold_printing {
            let mut e = doc
                .create_element("w:bookFoldPrinting", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.book_fold_printing_sheets {
            let val = v.to_string();
            let mut e = doc
                .create_element("w:bookFoldPrintingSheets", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(&val))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.drawing_grid_horizontal_spacing {
            let mut e = doc
                .create_element("w:drawingGridHorizontalSpacing", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.drawing_grid_vertical_spacing {
            let mut e = doc
                .create_element("w:drawingGridVerticalSpacing", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.display_horizontal_drawing_grid_every {
            let val = v.to_string();
            let mut e = doc
                .create_element("w:displayHorizontalDrawingGridEvery", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(&val))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.display_vertical_drawing_grid_every {
            let val = v.to_string();
            let mut e = doc
                .create_element("w:displayVerticalDrawingGridEvery", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(&val))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_use_margins_for_drawing_grid_origin {
            let mut e = doc
                .create_element("w:doNotUseMarginsForDrawingGridOrigin", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.drawing_grid_horizontal_origin {
            let mut e = doc
                .create_element("w:drawingGridHorizontalOrigin", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.drawing_grid_vertical_origin {
            let mut e = doc
                .create_element("w:drawingGridVerticalOrigin", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_shade_form_data {
            let mut e = doc
                .create_element("w:doNotShadeFormData", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.no_punctuation_kerning {
            let mut e = doc
                .create_element("w:noPunctuationKerning", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.character_spacing_control {
            let mut e = doc
                .create_element("w:characterSpacingControl", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.print_two_on_one {
            let mut e = doc
                .create_element("w:printTwoOnOne", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.strict_first_and_last_chars {
            let mut e = doc
                .create_element("w:strictFirstAndLastChars", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.no_line_breaks_after {
            let mut e = doc
                .create_element("w:noLineBreaksAfter", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.no_line_breaks_before {
            let mut e = doc
                .create_element("w:noLineBreaksBefore", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.save_preview_picture {
            let mut e = doc
                .create_element("w:savePreviewPicture", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_validate_against_schema {
            let mut e = doc
                .create_element("w:doNotValidateAgainstSchema", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.save_invalid_xml {
            let mut e = doc
                .create_element("w:saveInvalidXml", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.ignore_mixed_content {
            let mut e = doc
                .create_element("w:ignoreMixedContent", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.always_show_placeholder_text {
            let mut e = doc
                .create_element("w:alwaysShowPlaceholderText", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_demarcate_invalid_xml {
            let mut e = doc
                .create_element("w:doNotDemarcateInvalidXml", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.save_xml_data_only {
            let mut e = doc
                .create_element("w:saveXmlDataOnly", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.use_xslt_when_saving {
            let mut e = doc
                .create_element("w:useXSLTWhenSaving", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.save_through_xslt {
            let mut e = doc
                .create_element("w:saveThroughXslt", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.show_xml_tags {
            let mut e = doc
                .create_element("w:showXMLTags", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.always_merge_empty_namespace {
            let mut e = doc
                .create_element("w:alwaysMergeEmptyNamespace", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.update_fields {
            let mut e = doc
                .create_element("w:updateFields", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.footnote_pr {
            let mut e = doc
                .create_element("w:footnotePr", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.endnote_pr {
            let mut e = doc
                .create_element("w:endnotePr", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.compat {
            let mut e = doc
                .create_element("w:compat", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if !self.doc_vars.is_empty() {
            let mut wrapper = doc
                .create_element("w:docVars", Some(ns.into()))
                .expect("wrapper");
            for v in &self.doc_vars {
                let mut e = doc
                    .create_element("w:docVar", Some(ns.into()))
                    .expect("element");
                v.append(&mut e, &doc, ns);
                wrapper.append_child(e).expect("append docVar");
            }
            root.append_child(wrapper).expect("append docVars");
        }
        if let Some(v) = &self.rsids {
            let mut e = doc
                .create_element("w:rsids", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        for v in &self.attached_schema {
            let mut e = doc
                .create_element("w:attachedSchema", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.theme_font_lang {
            let mut e = doc
                .create_element("w:themeFontLang", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.clr_scheme_mapping {
            let mut e = doc
                .create_element("w:clrSchemeMapping", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_include_subdocs_in_stats {
            let mut e = doc
                .create_element("w:doNotIncludeSubdocsInStats", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_auto_compress_pictures {
            let mut e = doc
                .create_element("w:doNotAutoCompressPictures", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if self.force_upgrade.unwrap_or(false) {
            let e = doc
                .create_element("w:forceUpgrade", Some(ns.into()))
                .expect("element");
            root.append_child(e).expect("append");
        }
        if !self.captions.is_empty() {
            let mut wrapper = doc
                .create_element("w:captions", Some(ns.into()))
                .expect("wrapper");
            for v in &self.captions {
                let mut e = doc
                    .create_element("w:caption", Some(ns.into()))
                    .expect("element");
                v.append(&mut e, &doc, ns);
                wrapper.append_child(e).expect("append caption");
            }
            root.append_child(wrapper).expect("append captions");
        }
        if let Some(v) = &self.read_mode_ink_lock_down {
            let mut e = doc
                .create_element("w:readModeInkLockDown", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        for v in &self.smart_tag_type {
            let mut e = doc
                .create_element("w:smartTagType", Some(ns.into()))
                .expect("element");
            v.append(&mut e, &doc, ns);
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.do_not_embed_smart_tags {
            let mut e = doc
                .create_element("w:doNotEmbedSmartTags", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.decimal_symbol {
            let mut e = doc
                .create_element("w:decimalSymbol", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        if let Some(v) = &self.list_separator {
            let mut e = doc
                .create_element("w:listSeparator", Some(ns.into()))
                .expect("element");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:val");
            root.append_child(e).expect("append");
        }
        doc.append_child(root).expect("append w:settings");
        doc.to_string()
    }
}

impl Settings {
    /// The `w:writeProtection` child, if set.
    pub fn write_protection(&self) -> Option<&WriteProtection> {
        self.write_protection.as_ref()
    }

    /// Set the `w:writeProtection` child.
    pub fn set_write_protection(&mut self, v: Option<impl Into<WriteProtection>>) {
        self.write_protection = v.map(Into::into);
    }

    /// The `w:view` child, if set.
    pub fn view(&self) -> Option<&ST_View> {
        self.view.as_ref()
    }

    /// Set the `w:view` child.
    pub fn set_view(&mut self, v: Option<impl Into<ST_View>>) {
        self.view = v.map(Into::into);
    }

    /// The `w:zoom` child, if set.
    pub fn zoom(&self) -> Option<&Zoom> {
        self.zoom.as_ref()
    }

    /// Set the `w:zoom` child.
    pub fn set_zoom(&mut self, v: Option<impl Into<Zoom>>) {
        self.zoom = v.map(Into::into);
    }

    /// The `w:removePersonalInformation` child, if set.
    pub fn remove_personal_information(&self) -> Option<bool> {
        self.remove_personal_information.map(|v| v.as_bool())
    }

    /// Set the `w:removePersonalInformation` child.
    pub fn set_remove_personal_information(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.remove_personal_information = v.map(Into::into);
    }

    /// The `w:removeDateAndTime` child, if set.
    pub fn remove_date_and_time(&self) -> Option<bool> {
        self.remove_date_and_time.map(|v| v.as_bool())
    }

    /// Set the `w:removeDateAndTime` child.
    pub fn set_remove_date_and_time(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.remove_date_and_time = v.map(Into::into);
    }

    /// The `w:doNotDisplayPageBoundaries` child, if set.
    pub fn do_not_display_page_boundaries(&self) -> Option<bool> {
        self.do_not_display_page_boundaries.map(|v| v.as_bool())
    }

    /// Set the `w:doNotDisplayPageBoundaries` child.
    pub fn set_do_not_display_page_boundaries(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_display_page_boundaries = v.map(Into::into);
    }

    /// The `w:displayBackgroundShape` child, if set.
    pub fn display_background_shape(&self) -> Option<bool> {
        self.display_background_shape.map(|v| v.as_bool())
    }

    /// Set the `w:displayBackgroundShape` child.
    pub fn set_display_background_shape(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.display_background_shape = v.map(Into::into);
    }

    /// The `w:printPostScriptOverText` child, if set.
    pub fn print_post_script_over_text(&self) -> Option<bool> {
        self.print_post_script_over_text.map(|v| v.as_bool())
    }

    /// Set the `w:printPostScriptOverText` child.
    pub fn set_print_post_script_over_text(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.print_post_script_over_text = v.map(Into::into);
    }

    /// The `w:printFractionalCharacterWidth` child, if set.
    pub fn print_fractional_character_width(&self) -> Option<bool> {
        self.print_fractional_character_width.map(|v| v.as_bool())
    }

    /// Set the `w:printFractionalCharacterWidth` child.
    pub fn set_print_fractional_character_width(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.print_fractional_character_width = v.map(Into::into);
    }

    /// The `w:printFormsData` child, if set.
    pub fn print_forms_data(&self) -> Option<bool> {
        self.print_forms_data.map(|v| v.as_bool())
    }

    /// Set the `w:printFormsData` child.
    pub fn set_print_forms_data(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.print_forms_data = v.map(Into::into);
    }

    /// The `w:embedTrueTypeFonts` child, if set.
    pub fn embed_true_type_fonts(&self) -> Option<bool> {
        self.embed_true_type_fonts.map(|v| v.as_bool())
    }

    /// Set the `w:embedTrueTypeFonts` child.
    pub fn set_embed_true_type_fonts(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.embed_true_type_fonts = v.map(Into::into);
    }

    /// The `w:embedSystemFonts` child, if set.
    pub fn embed_system_fonts(&self) -> Option<bool> {
        self.embed_system_fonts.map(|v| v.as_bool())
    }

    /// Set the `w:embedSystemFonts` child.
    pub fn set_embed_system_fonts(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.embed_system_fonts = v.map(Into::into);
    }

    /// The `w:saveSubsetFonts` child, if set.
    pub fn save_subset_fonts(&self) -> Option<bool> {
        self.save_subset_fonts.map(|v| v.as_bool())
    }

    /// Set the `w:saveSubsetFonts` child.
    pub fn set_save_subset_fonts(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.save_subset_fonts = v.map(Into::into);
    }

    /// The `w:saveFormsData` child, if set.
    pub fn save_forms_data(&self) -> Option<bool> {
        self.save_forms_data.map(|v| v.as_bool())
    }

    /// Set the `w:saveFormsData` child.
    pub fn set_save_forms_data(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.save_forms_data = v.map(Into::into);
    }

    /// The `w:mirrorMargins` child, if set.
    pub fn mirror_margins(&self) -> Option<bool> {
        self.mirror_margins.map(|v| v.as_bool())
    }

    /// Set the `w:mirrorMargins` child.
    pub fn set_mirror_margins(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.mirror_margins = v.map(Into::into);
    }

    /// The `w:alignBordersAndEdges` child, if set.
    pub fn align_borders_and_edges(&self) -> Option<bool> {
        self.align_borders_and_edges.map(|v| v.as_bool())
    }

    /// Set the `w:alignBordersAndEdges` child.
    pub fn set_align_borders_and_edges(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.align_borders_and_edges = v.map(Into::into);
    }

    /// The `w:bordersDoNotSurroundHeader` child, if set.
    pub fn borders_do_not_surround_header(&self) -> Option<bool> {
        self.borders_do_not_surround_header.map(|v| v.as_bool())
    }

    /// Set the `w:bordersDoNotSurroundHeader` child.
    pub fn set_borders_do_not_surround_header(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.borders_do_not_surround_header = v.map(Into::into);
    }

    /// The `w:bordersDoNotSurroundFooter` child, if set.
    pub fn borders_do_not_surround_footer(&self) -> Option<bool> {
        self.borders_do_not_surround_footer.map(|v| v.as_bool())
    }

    /// Set the `w:bordersDoNotSurroundFooter` child.
    pub fn set_borders_do_not_surround_footer(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.borders_do_not_surround_footer = v.map(Into::into);
    }

    /// The `w:gutterAtTop` child, if set.
    pub fn gutter_at_top(&self) -> Option<bool> {
        self.gutter_at_top.map(|v| v.as_bool())
    }

    /// Set the `w:gutterAtTop` child.
    pub fn set_gutter_at_top(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.gutter_at_top = v.map(Into::into);
    }

    /// The `w:hideSpellingErrors` child, if set.
    pub fn hide_spelling_errors(&self) -> Option<bool> {
        self.hide_spelling_errors.map(|v| v.as_bool())
    }

    /// Set the `w:hideSpellingErrors` child.
    pub fn set_hide_spelling_errors(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.hide_spelling_errors = v.map(Into::into);
    }

    /// The `w:hideGrammaticalErrors` child, if set.
    pub fn hide_grammatical_errors(&self) -> Option<bool> {
        self.hide_grammatical_errors.map(|v| v.as_bool())
    }

    /// Set the `w:hideGrammaticalErrors` child.
    pub fn set_hide_grammatical_errors(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.hide_grammatical_errors = v.map(Into::into);
    }

    /// The `w:activeWritingStyle*` children, in declaration order.
    pub fn active_writing_style(&self) -> &[WritingStyle] {
        &self.active_writing_style
    }

    /// The `w:activeWritingStyle*` children, as a mutable slice.
    pub fn active_writing_style_mut(&mut self) -> &mut Vec<WritingStyle> {
        &mut self.active_writing_style
    }

    /// Append a `w:activeWritingStyle` child.
    pub fn push_active_writing_style(&mut self, v: WritingStyle) {
        self.active_writing_style.push(v);
    }

    /// The `w:proofState` child, if set.
    pub fn proof_state(&self) -> Option<&ProofState> {
        self.proof_state.as_ref()
    }

    /// Set the `w:proofState` child.
    pub fn set_proof_state(&mut self, v: Option<impl Into<ProofState>>) {
        self.proof_state = v.map(Into::into);
    }

    /// The `w:formsDesign` child, if set.
    pub fn forms_design(&self) -> Option<bool> {
        self.forms_design.map(|v| v.as_bool())
    }

    /// Set the `w:formsDesign` child.
    pub fn set_forms_design(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.forms_design = v.map(Into::into);
    }

    /// The `w:attachedTemplate` child, if set.
    pub fn attached_template(&self) -> Option<&ST_RelationshipId> {
        self.attached_template.as_ref()
    }

    /// Set the `w:attachedTemplate` child.
    pub fn set_attached_template(&mut self, v: Option<impl Into<ST_RelationshipId>>) {
        self.attached_template = v.map(Into::into);
    }

    /// The `w:linkStyles` child, if set.
    pub fn link_styles(&self) -> Option<bool> {
        self.link_styles.map(|v| v.as_bool())
    }

    /// Set the `w:linkStyles` child.
    pub fn set_link_styles(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.link_styles = v.map(Into::into);
    }

    /// The `w:stylePaneFormatFilter` child, if set.
    pub fn style_pane_format_filter(&self) -> Option<&StylePaneFormatFilter> {
        self.style_pane_format_filter.as_ref()
    }

    /// Set the `w:stylePaneFormatFilter` child.
    pub fn set_style_pane_format_filter(&mut self, v: Option<impl Into<StylePaneFormatFilter>>) {
        self.style_pane_format_filter = v.map(Into::into);
    }

    /// The `w:stylePaneSortMethod` child, if set.
    pub fn style_pane_sort_method(&self) -> Option<&ST_StyleSort> {
        self.style_pane_sort_method.as_ref()
    }

    /// Set the `w:stylePaneSortMethod` child.
    pub fn set_style_pane_sort_method(&mut self, v: Option<impl Into<ST_StyleSort>>) {
        self.style_pane_sort_method = v.map(Into::into);
    }

    /// The `w:documentType` child, if set.
    pub fn document_type(&self) -> Option<&ST_String> {
        self.document_type.as_ref()
    }

    /// Set the `w:documentType` child.
    pub fn set_document_type(&mut self, v: Option<impl Into<ST_String>>) {
        self.document_type = v.map(Into::into);
    }

    /// The `w:mailMerge` child, if set.
    pub fn mail_merge(&self) -> Option<&MailMerge> {
        self.mail_merge.as_ref()
    }

    /// Set the `w:mailMerge` child.
    pub fn set_mail_merge(&mut self, v: Option<impl Into<MailMerge>>) {
        self.mail_merge = v.map(Into::into);
    }

    /// The `w:revisionView` child, if set.
    pub fn revision_view(&self) -> Option<&TrackChangesView> {
        self.revision_view.as_ref()
    }

    /// Set the `w:revisionView` child.
    pub fn set_revision_view(&mut self, v: Option<impl Into<TrackChangesView>>) {
        self.revision_view = v.map(Into::into);
    }

    /// The `w:trackRevisions` child, if set.
    pub fn track_revisions(&self) -> Option<bool> {
        self.track_revisions.map(|v| v.as_bool())
    }

    /// Set the `w:trackRevisions` child.
    pub fn set_track_revisions(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.track_revisions = v.map(Into::into);
    }

    /// The `w:doNotTrackMoves` child, if set.
    pub fn do_not_track_moves(&self) -> Option<bool> {
        self.do_not_track_moves.map(|v| v.as_bool())
    }

    /// Set the `w:doNotTrackMoves` child.
    pub fn set_do_not_track_moves(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_track_moves = v.map(Into::into);
    }

    /// The `w:doNotTrackFormatting` child, if set.
    pub fn do_not_track_formatting(&self) -> Option<bool> {
        self.do_not_track_formatting.map(|v| v.as_bool())
    }

    /// Set the `w:doNotTrackFormatting` child.
    pub fn set_do_not_track_formatting(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_track_formatting = v.map(Into::into);
    }

    /// The `w:documentProtection` child, if set.
    pub fn document_protection(&self) -> Option<&DocumentProtection> {
        self.document_protection.as_ref()
    }

    /// Set the `w:documentProtection` child.
    pub fn set_document_protection(&mut self, v: Option<impl Into<DocumentProtection>>) {
        self.document_protection = v.map(Into::into);
    }

    /// The `w:autoFormatOverride` child, if set.
    pub fn auto_format_override(&self) -> Option<bool> {
        self.auto_format_override.map(|v| v.as_bool())
    }

    /// Set the `w:autoFormatOverride` child.
    pub fn set_auto_format_override(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.auto_format_override = v.map(Into::into);
    }

    /// The `w:styleLockTheme` child, if set.
    pub fn style_lock_theme(&self) -> Option<bool> {
        self.style_lock_theme.map(|v| v.as_bool())
    }

    /// Set the `w:styleLockTheme` child.
    pub fn set_style_lock_theme(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.style_lock_theme = v.map(Into::into);
    }

    /// The `w:styleLockQFSet` child, if set.
    pub fn style_lock_qf_set(&self) -> Option<bool> {
        self.style_lock_qf_set.map(|v| v.as_bool())
    }

    /// Set the `w:styleLockQFSet` child.
    pub fn set_style_lock_qf_set(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.style_lock_qf_set = v.map(Into::into);
    }

    /// The `w:defaultTabStop` child, if set.
    pub fn default_tab_stop(&self) -> Option<&ST_TwipsMeasure> {
        self.default_tab_stop.as_ref()
    }

    /// Set the `w:defaultTabStop` child.
    pub fn set_default_tab_stop(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.default_tab_stop = v.map(Into::into);
    }

    /// The `w:autoHyphenation` child, if set.
    pub fn auto_hyphenation(&self) -> Option<bool> {
        self.auto_hyphenation.map(|v| v.as_bool())
    }

    /// Set the `w:autoHyphenation` child.
    pub fn set_auto_hyphenation(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.auto_hyphenation = v.map(Into::into);
    }

    /// The `w:consecutiveHyphenLimit` child, if set.
    pub fn consecutive_hyphen_limit(&self) -> Option<&ST_DecimalNumber> {
        self.consecutive_hyphen_limit.as_ref()
    }

    /// Set the `w:consecutiveHyphenLimit` child.
    pub fn set_consecutive_hyphen_limit(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.consecutive_hyphen_limit = v.map(Into::into);
    }

    /// The `w:hyphenationZone` child, if set.
    pub fn hyphenation_zone(&self) -> Option<&ST_TwipsMeasure> {
        self.hyphenation_zone.as_ref()
    }

    /// Set the `w:hyphenationZone` child.
    pub fn set_hyphenation_zone(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.hyphenation_zone = v.map(Into::into);
    }

    /// The `w:doNotHyphenateCaps` child, if set.
    pub fn do_not_hyphenate_caps(&self) -> Option<bool> {
        self.do_not_hyphenate_caps.map(|v| v.as_bool())
    }

    /// Set the `w:doNotHyphenateCaps` child.
    pub fn set_do_not_hyphenate_caps(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_hyphenate_caps = v.map(Into::into);
    }

    /// The `w:showEnvelope` child, if set.
    pub fn show_envelope(&self) -> Option<bool> {
        self.show_envelope.map(|v| v.as_bool())
    }

    /// Set the `w:showEnvelope` child.
    pub fn set_show_envelope(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.show_envelope = v.map(Into::into);
    }

    /// The `w:summaryLength` child, if set.
    pub fn summary_length(&self) -> Option<&ST_MeasurementOrPercent> {
        self.summary_length.as_ref()
    }

    /// Set the `w:summaryLength` child.
    pub fn set_summary_length(&mut self, v: Option<impl Into<ST_MeasurementOrPercent>>) {
        self.summary_length = v.map(Into::into);
    }

    /// The `w:clickAndTypeStyle` child, if set.
    pub fn click_and_type_style(&self) -> Option<&ST_String> {
        self.click_and_type_style.as_ref()
    }

    /// Set the `w:clickAndTypeStyle` child.
    pub fn set_click_and_type_style(&mut self, v: Option<impl Into<ST_String>>) {
        self.click_and_type_style = v.map(Into::into);
    }

    /// The `w:defaultTableStyle` child, if set.
    pub fn default_table_style(&self) -> Option<&ST_String> {
        self.default_table_style.as_ref()
    }

    /// Set the `w:defaultTableStyle` child.
    pub fn set_default_table_style(&mut self, v: Option<impl Into<ST_String>>) {
        self.default_table_style = v.map(Into::into);
    }

    /// The `w:evenAndOddHeaders` child, if set.
    pub fn even_and_odd_headers(&self) -> Option<bool> {
        self.even_and_odd_headers.map(|v| v.as_bool())
    }

    /// Set the `w:evenAndOddHeaders` child.
    pub fn set_even_and_odd_headers(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.even_and_odd_headers = v.map(Into::into);
    }

    /// The `w:bookFoldRevPrinting` child, if set.
    pub fn book_fold_rev_printing(&self) -> Option<bool> {
        self.book_fold_rev_printing.map(|v| v.as_bool())
    }

    /// Set the `w:bookFoldRevPrinting` child.
    pub fn set_book_fold_rev_printing(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.book_fold_rev_printing = v.map(Into::into);
    }

    /// The `w:bookFoldPrinting` child, if set.
    pub fn book_fold_printing(&self) -> Option<bool> {
        self.book_fold_printing.map(|v| v.as_bool())
    }

    /// Set the `w:bookFoldPrinting` child.
    pub fn set_book_fold_printing(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.book_fold_printing = v.map(Into::into);
    }

    /// The `w:bookFoldPrintingSheets` child, if set.
    pub fn book_fold_printing_sheets(&self) -> Option<&ST_DecimalNumber> {
        self.book_fold_printing_sheets.as_ref()
    }

    /// Set the `w:bookFoldPrintingSheets` child.
    pub fn set_book_fold_printing_sheets(&mut self, v: Option<impl Into<ST_DecimalNumber>>) {
        self.book_fold_printing_sheets = v.map(Into::into);
    }

    /// The `w:drawingGridHorizontalSpacing` child, if set.
    pub fn drawing_grid_horizontal_spacing(&self) -> Option<&ST_TwipsMeasure> {
        self.drawing_grid_horizontal_spacing.as_ref()
    }

    /// Set the `w:drawingGridHorizontalSpacing` child.
    pub fn set_drawing_grid_horizontal_spacing(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.drawing_grid_horizontal_spacing = v.map(Into::into);
    }

    /// The `w:drawingGridVerticalSpacing` child, if set.
    pub fn drawing_grid_vertical_spacing(&self) -> Option<&ST_TwipsMeasure> {
        self.drawing_grid_vertical_spacing.as_ref()
    }

    /// Set the `w:drawingGridVerticalSpacing` child.
    pub fn set_drawing_grid_vertical_spacing(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.drawing_grid_vertical_spacing = v.map(Into::into);
    }

    /// The `w:displayHorizontalDrawingGridEvery` child, if set.
    pub fn display_horizontal_drawing_grid_every(&self) -> Option<&ST_DecimalNumber> {
        self.display_horizontal_drawing_grid_every.as_ref()
    }

    /// Set the `w:displayHorizontalDrawingGridEvery` child.
    pub fn set_display_horizontal_drawing_grid_every(
        &mut self,
        v: Option<impl Into<ST_DecimalNumber>>,
    ) {
        self.display_horizontal_drawing_grid_every = v.map(Into::into);
    }

    /// The `w:displayVerticalDrawingGridEvery` child, if set.
    pub fn display_vertical_drawing_grid_every(&self) -> Option<&ST_DecimalNumber> {
        self.display_vertical_drawing_grid_every.as_ref()
    }

    /// Set the `w:displayVerticalDrawingGridEvery` child.
    pub fn set_display_vertical_drawing_grid_every(
        &mut self,
        v: Option<impl Into<ST_DecimalNumber>>,
    ) {
        self.display_vertical_drawing_grid_every = v.map(Into::into);
    }

    /// The `w:doNotUseMarginsForDrawingGridOrigin` child, if set.
    pub fn do_not_use_margins_for_drawing_grid_origin(&self) -> Option<bool> {
        self.do_not_use_margins_for_drawing_grid_origin
            .map(|v| v.as_bool())
    }

    /// Set the `w:doNotUseMarginsForDrawingGridOrigin` child.
    pub fn set_do_not_use_margins_for_drawing_grid_origin(
        &mut self,
        v: Option<impl Into<ST_OnOff>>,
    ) {
        self.do_not_use_margins_for_drawing_grid_origin = v.map(Into::into);
    }

    /// The `w:drawingGridHorizontalOrigin` child, if set.
    pub fn drawing_grid_horizontal_origin(&self) -> Option<&ST_TwipsMeasure> {
        self.drawing_grid_horizontal_origin.as_ref()
    }

    /// Set the `w:drawingGridHorizontalOrigin` child.
    pub fn set_drawing_grid_horizontal_origin(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.drawing_grid_horizontal_origin = v.map(Into::into);
    }

    /// The `w:drawingGridVerticalOrigin` child, if set.
    pub fn drawing_grid_vertical_origin(&self) -> Option<&ST_TwipsMeasure> {
        self.drawing_grid_vertical_origin.as_ref()
    }

    /// Set the `w:drawingGridVerticalOrigin` child.
    pub fn set_drawing_grid_vertical_origin(&mut self, v: Option<impl Into<ST_TwipsMeasure>>) {
        self.drawing_grid_vertical_origin = v.map(Into::into);
    }

    /// The `w:doNotShadeFormData` child, if set.
    pub fn do_not_shade_form_data(&self) -> Option<bool> {
        self.do_not_shade_form_data.map(|v| v.as_bool())
    }

    /// Set the `w:doNotShadeFormData` child.
    pub fn set_do_not_shade_form_data(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_shade_form_data = v.map(Into::into);
    }

    /// The `w:noPunctuationKerning` child, if set.
    pub fn no_punctuation_kerning(&self) -> Option<bool> {
        self.no_punctuation_kerning.map(|v| v.as_bool())
    }

    /// Set the `w:noPunctuationKerning` child.
    pub fn set_no_punctuation_kerning(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.no_punctuation_kerning = v.map(Into::into);
    }

    /// The `w:characterSpacingControl` child, if set.
    pub fn character_spacing_control(&self) -> Option<&ST_CharacterSpacing> {
        self.character_spacing_control.as_ref()
    }

    /// Set the `w:characterSpacingControl` child.
    pub fn set_character_spacing_control(&mut self, v: Option<impl Into<ST_CharacterSpacing>>) {
        self.character_spacing_control = v.map(Into::into);
    }

    /// The `w:printTwoOnOne` child, if set.
    pub fn print_two_on_one(&self) -> Option<bool> {
        self.print_two_on_one.map(|v| v.as_bool())
    }

    /// Set the `w:printTwoOnOne` child.
    pub fn set_print_two_on_one(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.print_two_on_one = v.map(Into::into);
    }

    /// The `w:strictFirstAndLastChars` child, if set.
    pub fn strict_first_and_last_chars(&self) -> Option<bool> {
        self.strict_first_and_last_chars.map(|v| v.as_bool())
    }

    /// Set the `w:strictFirstAndLastChars` child.
    pub fn set_strict_first_and_last_chars(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.strict_first_and_last_chars = v.map(Into::into);
    }

    /// The `w:noLineBreaksAfter` child, if set.
    pub fn no_line_breaks_after(&self) -> Option<&Kinsoku> {
        self.no_line_breaks_after.as_ref()
    }

    /// Set the `w:noLineBreaksAfter` child.
    pub fn set_no_line_breaks_after(&mut self, v: Option<impl Into<Kinsoku>>) {
        self.no_line_breaks_after = v.map(Into::into);
    }

    /// The `w:noLineBreaksBefore` child, if set.
    pub fn no_line_breaks_before(&self) -> Option<&Kinsoku> {
        self.no_line_breaks_before.as_ref()
    }

    /// Set the `w:noLineBreaksBefore` child.
    pub fn set_no_line_breaks_before(&mut self, v: Option<impl Into<Kinsoku>>) {
        self.no_line_breaks_before = v.map(Into::into);
    }

    /// The `w:savePreviewPicture` child, if set.
    pub fn save_preview_picture(&self) -> Option<bool> {
        self.save_preview_picture.map(|v| v.as_bool())
    }

    /// Set the `w:savePreviewPicture` child.
    pub fn set_save_preview_picture(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.save_preview_picture = v.map(Into::into);
    }

    /// The `w:doNotValidateAgainstSchema` child, if set.
    pub fn do_not_validate_against_schema(&self) -> Option<bool> {
        self.do_not_validate_against_schema.map(|v| v.as_bool())
    }

    /// Set the `w:doNotValidateAgainstSchema` child.
    pub fn set_do_not_validate_against_schema(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_validate_against_schema = v.map(Into::into);
    }

    /// The `w:saveInvalidXml` child, if set.
    pub fn save_invalid_xml(&self) -> Option<bool> {
        self.save_invalid_xml.map(|v| v.as_bool())
    }

    /// Set the `w:saveInvalidXml` child.
    pub fn set_save_invalid_xml(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.save_invalid_xml = v.map(Into::into);
    }

    /// The `w:ignoreMixedContent` child, if set.
    pub fn ignore_mixed_content(&self) -> Option<bool> {
        self.ignore_mixed_content.map(|v| v.as_bool())
    }

    /// Set the `w:ignoreMixedContent` child.
    pub fn set_ignore_mixed_content(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.ignore_mixed_content = v.map(Into::into);
    }

    /// The `w:alwaysShowPlaceholderText` child, if set.
    pub fn always_show_placeholder_text(&self) -> Option<bool> {
        self.always_show_placeholder_text.map(|v| v.as_bool())
    }

    /// Set the `w:alwaysShowPlaceholderText` child.
    pub fn set_always_show_placeholder_text(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.always_show_placeholder_text = v.map(Into::into);
    }

    /// The `w:doNotDemarcateInvalidXml` child, if set.
    pub fn do_not_demarcate_invalid_xml(&self) -> Option<bool> {
        self.do_not_demarcate_invalid_xml.map(|v| v.as_bool())
    }

    /// Set the `w:doNotDemarcateInvalidXml` child.
    pub fn set_do_not_demarcate_invalid_xml(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_demarcate_invalid_xml = v.map(Into::into);
    }

    /// The `w:saveXmlDataOnly` child, if set.
    pub fn save_xml_data_only(&self) -> Option<bool> {
        self.save_xml_data_only.map(|v| v.as_bool())
    }

    /// Set the `w:saveXmlDataOnly` child.
    pub fn set_save_xml_data_only(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.save_xml_data_only = v.map(Into::into);
    }

    /// The `w:useXSLTWhenSaving` child, if set.
    pub fn use_xslt_when_saving(&self) -> Option<bool> {
        self.use_xslt_when_saving.map(|v| v.as_bool())
    }

    /// Set the `w:useXSLTWhenSaving` child.
    pub fn set_use_xslt_when_saving(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.use_xslt_when_saving = v.map(Into::into);
    }

    /// The `w:saveThroughXslt` child, if set.
    pub fn save_through_xslt(&self) -> Option<&SaveThroughXslt> {
        self.save_through_xslt.as_ref()
    }

    /// Set the `w:saveThroughXslt` child.
    pub fn set_save_through_xslt(&mut self, v: Option<impl Into<SaveThroughXslt>>) {
        self.save_through_xslt = v.map(Into::into);
    }

    /// The `w:showXMLTags` child, if set.
    pub fn show_xml_tags(&self) -> Option<bool> {
        self.show_xml_tags.map(|v| v.as_bool())
    }

    /// Set the `w:showXMLTags` child.
    pub fn set_show_xml_tags(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.show_xml_tags = v.map(Into::into);
    }

    /// The `w:alwaysMergeEmptyNamespace` child, if set.
    pub fn always_merge_empty_namespace(&self) -> Option<bool> {
        self.always_merge_empty_namespace.map(|v| v.as_bool())
    }

    /// Set the `w:alwaysMergeEmptyNamespace` child.
    pub fn set_always_merge_empty_namespace(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.always_merge_empty_namespace = v.map(Into::into);
    }

    /// The `w:updateFields` child, if set.
    pub fn update_fields(&self) -> Option<bool> {
        self.update_fields.map(|v| v.as_bool())
    }

    /// Set the `w:updateFields` child.
    pub fn set_update_fields(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.update_fields = v.map(Into::into);
    }

    /// The `w:footnotePr` child, if set.
    pub fn footnote_pr(&self) -> Option<&FtnEdnDocProps> {
        self.footnote_pr.as_ref()
    }

    /// Set the `w:footnotePr` child.
    pub fn set_footnote_pr(&mut self, v: Option<impl Into<FtnEdnDocProps>>) {
        self.footnote_pr = v.map(Into::into);
    }

    /// The `w:endnotePr` child, if set.
    pub fn endnote_pr(&self) -> Option<&FtnEdnDocProps> {
        self.endnote_pr.as_ref()
    }

    /// Set the `w:endnotePr` child.
    pub fn set_endnote_pr(&mut self, v: Option<impl Into<FtnEdnDocProps>>) {
        self.endnote_pr = v.map(Into::into);
    }

    /// The `w:compat` child, if set.
    pub fn compat(&self) -> Option<&Compat> {
        self.compat.as_ref()
    }

    /// Set the `w:compat` child.
    pub fn set_compat(&mut self, v: Option<impl Into<Compat>>) {
        self.compat = v.map(Into::into);
    }

    /// The `w:docVar` children of the `w:docVars` wrapper, in declaration order.
    pub fn doc_vars(&self) -> &[DocVar] {
        &self.doc_vars
    }

    /// The `w:docVar` children of the `w:docVars` wrapper, as a mutable slice.
    pub fn doc_vars_mut(&mut self) -> &mut Vec<DocVar> {
        &mut self.doc_vars
    }

    /// Append a `w:docVar` child.
    pub fn push_doc_vars(&mut self, v: DocVar) {
        self.doc_vars.push(v);
    }

    /// The `w:rsids` child, if set.
    pub fn rsids(&self) -> Option<&DocRsids> {
        self.rsids.as_ref()
    }

    /// Set the `w:rsids` child.
    pub fn set_rsids(&mut self, v: Option<impl Into<DocRsids>>) {
        self.rsids = v.map(Into::into);
    }

    /// The `w:attachedSchema*` children, in declaration order.
    pub fn attached_schema(&self) -> &[ST_String] {
        &self.attached_schema
    }

    /// The `w:attachedSchema*` children, as a mutable slice.
    pub fn attached_schema_mut(&mut self) -> &mut Vec<ST_String> {
        &mut self.attached_schema
    }

    /// Append a `w:attachedSchema` child.
    pub fn push_attached_schema(&mut self, v: ST_String) {
        self.attached_schema.push(v);
    }

    /// The `w:themeFontLang` child, if set.
    pub fn theme_font_lang(&self) -> Option<&ThemeFontLang> {
        self.theme_font_lang.as_ref()
    }

    /// Set the `w:themeFontLang` child.
    pub fn set_theme_font_lang(&mut self, v: Option<impl Into<ThemeFontLang>>) {
        self.theme_font_lang = v.map(Into::into);
    }

    /// The `w:clrSchemeMapping` child, if set.
    pub fn clr_scheme_mapping(&self) -> Option<&ColorSchemeMapping> {
        self.clr_scheme_mapping.as_ref()
    }

    /// Set the `w:clrSchemeMapping` child.
    pub fn set_clr_scheme_mapping(&mut self, v: Option<impl Into<ColorSchemeMapping>>) {
        self.clr_scheme_mapping = v.map(Into::into);
    }

    /// The `w:doNotIncludeSubdocsInStats` child, if set.
    pub fn do_not_include_subdocs_in_stats(&self) -> Option<bool> {
        self.do_not_include_subdocs_in_stats.map(|v| v.as_bool())
    }

    /// Set the `w:doNotIncludeSubdocsInStats` child.
    pub fn set_do_not_include_subdocs_in_stats(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_include_subdocs_in_stats = v.map(Into::into);
    }

    /// The `w:doNotAutoCompressPictures` child, if set.
    pub fn do_not_auto_compress_pictures(&self) -> Option<bool> {
        self.do_not_auto_compress_pictures.map(|v| v.as_bool())
    }

    /// Set the `w:doNotAutoCompressPictures` child.
    pub fn set_do_not_auto_compress_pictures(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_auto_compress_pictures = v.map(Into::into);
    }

    /// The `w:forceUpgrade` element, if present.
    pub fn force_upgrade(&self) -> Option<bool> {
        self.force_upgrade
    }

    /// Set the `w:forceUpgrade` element (present emits an empty element).
    pub fn set_force_upgrade(&mut self, v: Option<bool>) {
        self.force_upgrade = v;
    }

    /// The `w:caption` children of the `w:captions` wrapper, in declaration order.
    pub fn captions(&self) -> &[Caption] {
        &self.captions
    }

    /// The `w:caption` children of the `w:captions` wrapper, as a mutable slice.
    pub fn captions_mut(&mut self) -> &mut Vec<Caption> {
        &mut self.captions
    }

    /// Append a `w:caption` child.
    pub fn push_captions(&mut self, v: Caption) {
        self.captions.push(v);
    }

    /// The `w:readModeInkLockDown` child, if set.
    pub fn read_mode_ink_lock_down(&self) -> Option<&ReadingModeInkLockDown> {
        self.read_mode_ink_lock_down.as_ref()
    }

    /// Set the `w:readModeInkLockDown` child.
    pub fn set_read_mode_ink_lock_down(&mut self, v: Option<impl Into<ReadingModeInkLockDown>>) {
        self.read_mode_ink_lock_down = v.map(Into::into);
    }

    /// The `w:smartTagType*` children, in declaration order.
    pub fn smart_tag_type(&self) -> &[SmartTagType] {
        &self.smart_tag_type
    }

    /// The `w:smartTagType*` children, as a mutable slice.
    pub fn smart_tag_type_mut(&mut self) -> &mut Vec<SmartTagType> {
        &mut self.smart_tag_type
    }

    /// Append a `w:smartTagType` child.
    pub fn push_smart_tag_type(&mut self, v: SmartTagType) {
        self.smart_tag_type.push(v);
    }

    /// The `w:doNotEmbedSmartTags` child, if set.
    pub fn do_not_embed_smart_tags(&self) -> Option<bool> {
        self.do_not_embed_smart_tags.map(|v| v.as_bool())
    }

    /// Set the `w:doNotEmbedSmartTags` child.
    pub fn set_do_not_embed_smart_tags(&mut self, v: Option<impl Into<ST_OnOff>>) {
        self.do_not_embed_smart_tags = v.map(Into::into);
    }

    /// The `w:decimalSymbol` child, if set.
    pub fn decimal_symbol(&self) -> Option<&ST_String> {
        self.decimal_symbol.as_ref()
    }

    /// Set the `w:decimalSymbol` child.
    pub fn set_decimal_symbol(&mut self, v: Option<impl Into<ST_String>>) {
        self.decimal_symbol = v.map(Into::into);
    }

    /// The `w:listSeparator` child, if set.
    pub fn list_separator(&self) -> Option<&ST_String> {
        self.list_separator.as_ref()
    }

    /// Set the `w:listSeparator` child.
    pub fn set_list_separator(&mut self, v: Option<impl Into<ST_String>>) {
        self.list_separator = v.map(Into::into);
    }
}

// END generated wml settings section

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
    /// conformance class, then mapped into the current model. Content that the
    /// current model does not implement produces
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
        let r_ns = r_ns_for(ns);
        let mut root = doc
            .create_element("w:document", Some(ns.into()))
            .expect("w:document");
        root.declare_namespace(Some(prefix), ns).expect("xmlns:w");
        root.declare_namespace(Some("r"), r_ns).expect("xmlns:r");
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
        let blocks = build_blocks(el, expected_ns, &["sectPr"])?;
        // `w:sectPr` is a single optional trailing child of `w:body`.
        let mut section = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            if child.local_name().as_ref() == "sectPr"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                section = Some(SectionProperties::build(&child, expected_ns)?);
            }
            cursor = child.next_element_sibling();
        }
        Ok(Self { blocks, section })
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
        if let Some(section) = &body.section {
            let mut sect_pr = doc
                .create_element("w:sectPr", Some(ns.into()))
                .expect("w:sectPr");
            SectionProperties::append(section, &mut sect_pr, doc, ns);
            el.append_child(sect_pr).expect("append w:sectPr");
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
        Block::Table(t) => Table::append(t, el, doc, ns, prefix),
    }
}

impl Table {
    /// Serialize a table (`w:tbl` element and its children).
    ///
    /// `w:tblPr` and `w:tblGrid` are always present (the schema requires
    /// them); when the corresponding model fields are empty they are emitted
    /// as bare elements.
    fn append(
        t: &Table,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
        prefix: &str,
    ) {
        let mut tbl_pr = doc
            .create_element("w:tblPr", Some(ns.into()))
            .expect("w:tblPr");
        if let Some(props) = &t.properties {
            TableProperties::append(props, &mut tbl_pr, doc, ns);
        }
        el.append_child(tbl_pr).expect("append w:tblPr");

        let mut tbl_grid = doc
            .create_element("w:tblGrid", Some(ns.into()))
            .expect("w:tblGrid");
        TableGrid::append(&t.grid, &mut tbl_grid, doc, ns);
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
        let mut properties = None;
        let mut grid = TableGrid::new();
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
                "tblPr" => {
                    if properties.is_some() {
                        return Err(unsupported("w:tbl may contain at most one w:tblPr"));
                    }
                    let next = child.next_element_sibling();
                    properties = Some(TableProperties::build(&child, expected_ns)?);
                    cursor = next;
                }
                "tblGrid" => {
                    let next = child.next_element_sibling();
                    grid = TableGrid::build(&child, expected_ns)?;
                    cursor = next;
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
        Ok(Self {
            properties,
            grid,
            rows,
        })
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
        if let Some(props) = &r.properties {
            let mut tr_pr = doc
                .create_element("w:trPr", Some(ns.into()))
                .expect("w:trPr");
            TableRowProperties::append(props, &mut tr_pr, doc, ns);
            el.append_child(tr_pr).expect("append w:trPr");
        }
        for cell in &r.cells {
            let mut cell_el = doc.create_element("w:tc", Some(ns.into())).expect("w:tc");
            TableCell::append(cell, &mut cell_el, doc, ns, prefix);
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
        let mut properties = None;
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
                "trPr" => {
                    if properties.is_some() {
                        return Err(unsupported("w:tr may contain at most one w:trPr"));
                    }
                    let next = child.next_element_sibling();
                    properties = Some(TableRowProperties::build(&child, expected_ns)?);
                    cursor = next;
                }
                // Not modelled: skip.
                "tblPrEx" => {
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
        Ok(Self { properties, cells })
    }
}

impl TableCell {
    fn append(
        c: &TableCell,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
        prefix: &str,
    ) {
        if let Some(props) = &c.properties {
            let mut tc_pr = doc
                .create_element("w:tcPr", Some(ns.into()))
                .expect("w:tcPr");
            TableCellProperties::append(props, &mut tc_pr, doc, ns);
            el.append_child(tc_pr).expect("append w:tcPr");
        }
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
        // `w:tcPr` appears at most once and is, in the schema, before any
        // content; take the first occurrence.
        let mut properties = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            let local = child.local_name();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                return Err(unsupported(format!(
                    "within <w:tc>: <{}> is in {:?} but the document namespace is {expected_ns}",
                    local.as_ref(),
                    child.namespace_name().as_deref()
                )));
            }
            if local.as_ref() == "tcPr" {
                if properties.is_some() {
                    return Err(unsupported("w:tc may contain at most one w:tcPr"));
                }
                let next = child.next_element_sibling();
                properties = Some(TableCellProperties::build(&child, expected_ns)?);
                cursor = next;
            } else {
                cursor = child.next_element_sibling();
            }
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
        Ok(Self { properties, blocks })
    }
}

impl Paragraph {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut properties = None;
        let mut runs = Vec::new();
        let mut tracked_changes = Vec::new();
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
                // `w:pPr` appears at most once and, in the schema, before any
                // content; we accept wherever it is parsed once and take the
                // first occurrence.
                "pPr" => {
                    if properties.is_some() {
                        return Err(unsupported("w:p may contain at most one w:pPr"));
                    }
                    let next = child.next_element_sibling();
                    properties = Some(ParagraphProperties::build(&child, expected_ns)?);
                    cursor = next;
                }
                "r" => {
                    let next = child.next_element_sibling();
                    runs.push(Run::build(&child, expected_ns)?);
                    cursor = next;
                }
                "ins" | "del" | "moveFrom" | "moveTo" => {
                    let next = child.next_element_sibling();
                    tracked_changes.push(TrackedChange::build(&child, expected_ns)?);
                    cursor = next;
                }
                other => {
                    return Err(unsupported(format!(
                        "run-level content <{other}> inside w:p is not supported (yet)"
                    )));
                }
            }
        }
        Ok(Self {
            properties,
            runs,
            tracked_changes,
        })
    }

    fn append(
        p: &Paragraph,
        el: &mut XmlElement,
        doc: &anyxml::tree::Document,
        ns: &str,
        _prefix: &str,
    ) {
        if let Some(props) = &p.properties {
            let mut ppr = doc.create_element("w:pPr", Some(ns.into())).expect("w:pPr");
            ParagraphProperties::append(props, &mut ppr, doc, ns);
            el.append_child(ppr).expect("append w:pPr");
        }
        for r in &p.runs {
            let mut r_el = doc.create_element("w:r", Some(ns.into())).expect("w:r");
            Run::append(r, &mut r_el, doc, ns);
            el.append_child(r_el).expect("append w:r");
        }
        for tc in &p.tracked_changes {
            tracked_change_append(tc.qname, tc, el, doc, ns);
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
                    let mut lb = LineBreak::new();
                    if let Some(v) = optional_w_attr(&child, expected_ns, "type") {
                        lb.set_t_type(Some(LineBreakType::parse(&v)?));
                    }
                    if let Some(v) = optional_w_attr(&child, expected_ns, "clear") {
                        lb.set_clear(Some(LineBreakClear::parse(&v)?));
                    }
                    content.push(RunContent::Br(lb));
                    cursor = child.next_element_sibling();
                }
                "tab" => {
                    content.push(RunContent::Tab);
                    cursor = child.next_element_sibling();
                }
                "noBreakHyphen" => {
                    content.push(RunContent::NoBreakHyphen);
                    cursor = child.next_element_sibling();
                }
                "softHyphen" => {
                    content.push(RunContent::SoftHyphen);
                    cursor = child.next_element_sibling();
                }
                "instrText" => {
                    let t = Text::build_text(&child, expected_ns, "instrText")?;
                    content.push(RunContent::InstrText(t));
                    cursor = child.next_element_sibling();
                }
                "delText" => {
                    let t = Text::build_text(&child, expected_ns, "delText")?;
                    content.push(RunContent::DelText(t));
                    cursor = child.next_element_sibling();
                }
                "delInstrText" => {
                    let t = Text::build_text(&child, expected_ns, "delInstrText")?;
                    content.push(RunContent::DelInstrText(t));
                    cursor = child.next_element_sibling();
                }
                "contentPart" => {
                    let rid = relationship_attr(&child)
                        .ok_or_else(|| unsupported("w:contentPart requires r:id"))?;
                    content.push(RunContent::ContentPart(ST_RelationshipId::parse(&rid)?));
                    cursor = child.next_element_sibling();
                }
                "ptab" => {
                    let next = child.next_element_sibling();
                    content.push(RunContent::PTab(PTab::build(&child, expected_ns)?));
                    cursor = next;
                }
                "object" => {
                    let next = child.next_element_sibling();
                    content.push(RunContent::Object(Object::build(&child, expected_ns)?));
                    cursor = next;
                }
                "ruby" => {
                    let next = child.next_element_sibling();
                    content.push(RunContent::RB(Ruby::build(&child, expected_ns)?));
                    cursor = next;
                }
                "fldChar" => {
                    let next = child.next_element_sibling();
                    content.push(RunContent::FldChar(FldChar::build(&child, expected_ns)?));
                    cursor = next;
                }
                "footnoteReference" => {
                    let next = child.next_element_sibling();
                    content.push(RunContent::FootnoteReference(
                        FootnoteEndnoteReference::build(&child, expected_ns, true)?,
                    ));
                    cursor = next;
                }
                "endnoteReference" => {
                    let next = child.next_element_sibling();
                    content.push(RunContent::EndnoteReference(
                        FootnoteEndnoteReference::build(&child, expected_ns, false)?,
                    ));
                    cursor = next;
                }
                "commentReference" => {
                    let id = optional_w_attr(&child, expected_ns, "id")
                        .ok_or_else(|| unsupported("w:commentReference requires w:id"))?;
                    content.push(RunContent::CommentReference(ST_DecimalNumber::parse(&id)?));
                    cursor = child.next_element_sibling();
                }
                "sym" => {
                    let next = child.next_element_sibling();
                    content.push(RunContent::Symbol(Symbol::build(&child, expected_ns)?));
                    cursor = next;
                }
                "pgNum" => {
                    content.push(RunContent::PgNum);
                    cursor = child.next_element_sibling();
                }
                "dayShort" => {
                    content.push(RunContent::DayShort);
                    cursor = child.next_element_sibling();
                }
                "monthShort" => {
                    content.push(RunContent::MonthShort);
                    cursor = child.next_element_sibling();
                }
                "yearShort" => {
                    content.push(RunContent::YearShort);
                    cursor = child.next_element_sibling();
                }
                "dayLong" => {
                    content.push(RunContent::DayLong);
                    cursor = child.next_element_sibling();
                }
                "monthLong" => {
                    content.push(RunContent::MonthLong);
                    cursor = child.next_element_sibling();
                }
                "yearLong" => {
                    content.push(RunContent::YearLong);
                    cursor = child.next_element_sibling();
                }
                "annotationRef" => {
                    content.push(RunContent::AnnotationRef);
                    cursor = child.next_element_sibling();
                }
                "footnoteRef" => {
                    content.push(RunContent::FootnoteRef);
                    cursor = child.next_element_sibling();
                }
                "endnoteRef" => {
                    content.push(RunContent::EndnoteRef);
                    cursor = child.next_element_sibling();
                }
                "separator" => {
                    content.push(RunContent::Separator);
                    cursor = child.next_element_sibling();
                }
                "continuationSeparator" => {
                    content.push(RunContent::ContinuationSeparator);
                    cursor = child.next_element_sibling();
                }
                "lastRenderedPageBreak" => {
                    content.push(RunContent::LastRenderedPageBreak);
                    cursor = child.next_element_sibling();
                }
                "drawing" => {
                    let next = child.next_element_sibling();
                    let d = drawingml::Drawing::build(&child, expected_ns)?;
                    content.push(RunContent::Drawing(d));
                    cursor = next;
                }
                "ins" | "del" | "moveFrom" | "moveTo" => {
                    let next = child.next_element_sibling();
                    let tc = TrackedChange::build(&child, expected_ns)?;
                    let variant = match local.as_ref() {
                        "ins" => RunContent::Ins(tc),
                        "del" => RunContent::Del(tc),
                        "moveFrom" => RunContent::MoveFrom(tc),
                        "moveTo" => RunContent::MoveTo(tc),
                        _ => unreachable!("matched above"),
                    };
                    content.push(variant);
                    cursor = next;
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
                RunContent::Br(lb) => {
                    let mut br = doc.create_element("w:br", Some(ns.into())).expect("w:br");
                    if let Some(t_type) = lb.t_type() {
                        br.set_attribute("w:type", Some(ns), Some(t_type.as_str()))
                            .expect("w:type");
                    }
                    if let Some(clear) = lb.clear() {
                        br.set_attribute("w:clear", Some(ns), Some(clear.as_str()))
                            .expect("w:clear");
                    }
                    el.append_child(br).expect("append w:br");
                }
                RunContent::Tab => {
                    let tab = doc.create_element("w:tab", Some(ns.into())).expect("w:tab");
                    el.append_child(tab).expect("append w:tab");
                }
                RunContent::NoBreakHyphen => {
                    let nbh = doc
                        .create_element("w:noBreakHyphen", Some(ns.into()))
                        .expect("w:noBreakHyphen");
                    el.append_child(nbh).expect("append w:noBreakHyphen");
                }
                RunContent::SoftHyphen => {
                    let sh = doc
                        .create_element("w:softHyphen", Some(ns.into()))
                        .expect("w:softHyphen");
                    el.append_child(sh).expect("append w:softHyphen");
                }
                RunContent::InstrText(t) => {
                    run_content_text_append("w:instrText", t, el, doc, ns);
                }
                RunContent::DelText(t) => {
                    run_content_text_append("w:delText", t, el, doc, ns);
                }
                RunContent::DelInstrText(t) => {
                    run_content_text_append("w:delInstrText", t, el, doc, ns);
                }
                RunContent::ContentPart(rid) => {
                    let mut e = doc
                        .create_element("w:contentPart", Some(ns.into()))
                        .expect("w:contentPart");
                    e.set_attribute("r:id", Some(r_ns_for(ns)), Some(rid.format()))
                        .expect("r:id");
                    el.append_child(e).expect("append w:contentPart");
                }
                RunContent::PTab(t) => {
                    let mut e = doc
                        .create_element("w:ptab", Some(ns.into()))
                        .expect("w:ptab");
                    e.set_attribute("w:alignment", Some(ns), Some(t.alignment().as_str()))
                        .expect("w:alignment");
                    e.set_attribute("w:relativeTo", Some(ns), Some(t.relative_to().as_str()))
                        .expect("w:relativeTo");
                    e.set_attribute("w:leader", Some(ns), Some(t.leader().as_str()))
                        .expect("w:leader");
                    el.append_child(e).expect("append w:ptab");
                }
                RunContent::Object(o) => {
                    let mut e = doc
                        .create_element("w:object", Some(ns.into()))
                        .expect("w:object");
                    o.append(&mut e, doc, ns);
                    el.append_child(e).expect("append w:object");
                }
                RunContent::RB(r) => {
                    let mut e = doc
                        .create_element("w:ruby", Some(ns.into()))
                        .expect("w:ruby");
                    r.append(&mut e, doc, ns);
                    el.append_child(e).expect("append w:ruby");
                }
                RunContent::FldChar(fc) => {
                    let mut e = doc
                        .create_element("w:fldChar", Some(ns.into()))
                        .expect("w:fldChar");
                    if let Some(t_type) = fc.t_type() {
                        e.set_attribute("w:fldCharType", Some(ns), Some(t_type.as_str()))
                            .expect("w:fldCharType");
                    }
                    set_optional_onoff(&mut e, ns, "w:fldLock", fc.fld_lock());
                    set_optional_onoff(&mut e, ns, "w:dirty", fc.dirty());
                    el.append_child(e).expect("append w:fldChar");
                }
                RunContent::FootnoteReference(r) => {
                    run_content_ref_append("w:footnoteReference", r, el, doc, ns);
                }
                RunContent::EndnoteReference(r) => {
                    run_content_ref_append("w:endnoteReference", r, el, doc, ns);
                }
                RunContent::CommentReference(id) => {
                    let mut e = doc
                        .create_element("w:commentReference", Some(ns.into()))
                        .expect("w:commentReference");
                    e.set_attribute("w:id", Some(ns), Some(&id.to_string()))
                        .expect("w:id");
                    el.append_child(e).expect("append w:commentReference");
                }
                RunContent::Symbol(s) => {
                    let mut e = doc.create_element("w:sym", Some(ns.into())).expect("w:sym");
                    if let Some(t_char) = s.t_char() {
                        e.set_attribute("w:char", Some(ns), Some(t_char.format()))
                            .expect("w:char");
                    }
                    if let Some(t_font) = s.t_font() {
                        e.set_attribute("w:font", Some(ns), Some(t_font.format()))
                            .expect("w:font");
                    }
                    el.append_child(e).expect("append w:sym");
                }
                RunContent::PgNum => {
                    let e = doc
                        .create_element("w:pgNum", Some(ns.into()))
                        .expect("w:pgNum");
                    el.append_child(e).expect("append w:pgNum");
                }
                RunContent::DayShort => {
                    emit_empty_run_element("w:dayShort", el, doc, ns);
                }
                RunContent::MonthShort => {
                    emit_empty_run_element("w:monthShort", el, doc, ns);
                }
                RunContent::YearShort => {
                    emit_empty_run_element("w:yearShort", el, doc, ns);
                }
                RunContent::DayLong => {
                    emit_empty_run_element("w:dayLong", el, doc, ns);
                }
                RunContent::MonthLong => {
                    emit_empty_run_element("w:monthLong", el, doc, ns);
                }
                RunContent::YearLong => {
                    emit_empty_run_element("w:yearLong", el, doc, ns);
                }
                RunContent::AnnotationRef => {
                    emit_empty_run_element("w:annotationRef", el, doc, ns);
                }
                RunContent::FootnoteRef => {
                    emit_empty_run_element("w:footnoteRef", el, doc, ns);
                }
                RunContent::EndnoteRef => {
                    emit_empty_run_element("w:endnoteRef", el, doc, ns);
                }
                RunContent::Separator => {
                    emit_empty_run_element("w:separator", el, doc, ns);
                }
                RunContent::ContinuationSeparator => {
                    emit_empty_run_element("w:continuationSeparator", el, doc, ns);
                }
                RunContent::LastRenderedPageBreak => {
                    emit_empty_run_element("w:lastRenderedPageBreak", el, doc, ns);
                }
                RunContent::Drawing(d) => {
                    let mut e = doc
                        .create_element("w:drawing", Some(ns.into()))
                        .expect("w:drawing");
                    d.append(&mut e, doc, ns);
                    el.append_child(e).expect("append w:drawing");
                }
                RunContent::Ins(tc) => {
                    tracked_change_append("w:ins", tc, el, doc, ns);
                }
                RunContent::Del(tc) => {
                    tracked_change_append("w:del", tc, el, doc, ns);
                }
                RunContent::MoveFrom(tc) => {
                    tracked_change_append("w:moveFrom", tc, el, doc, ns);
                }
                RunContent::MoveTo(tc) => {
                    tracked_change_append("w:moveTo", tc, el, doc, ns);
                }
            }
        }
    }
}

impl RunProperties {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let mut r_style = None;
        let mut bold = None;
        let mut italic = None;
        let mut caps = None;
        let mut strike = None;
        let mut small_caps = None;
        let mut color = None;
        let mut underline = None;
        let mut highlight = None;
        let mut sz = None;
        let mut sz_cs = None;
        let mut position = None;
        let mut vert_align = None;
        let mut lang = None;
        let mut r_fonts = None;
        let mut b_cs = None;
        let mut i_cs = None;
        let mut dstrike = None;
        let mut outline = None;
        let mut shadow = None;
        let mut emboss = None;
        let mut imprint = None;
        let mut no_proof = None;
        let mut snap_to_grid = None;
        let mut vanish = None;
        let mut web_hidden = None;
        let mut char_spacing = None;
        let mut scale = None;
        let mut kern = None;
        let mut effect = None;
        let mut bdr = None;
        let mut shd = None;
        let mut fit_text = None;
        let mut rtl = None;
        let mut cs = None;
        let mut em = None;
        let mut east_asian_layout = None;
        let mut spec_vanish = None;
        let mut o_math = None;
        let mut rpr_change = None;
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
                "rStyle" => {
                    r_style = Some(w_val_string(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "b" => {
                    bold = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "i" => {
                    italic = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "caps" => {
                    caps = Some(w_val_onoff(&child, expected_ns)?);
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
                "highlight" => {
                    highlight = Some(w_val_highlight(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "sz" => {
                    sz = Some(w_val_hps(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "szCs" => {
                    sz_cs = Some(w_val_hps(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "position" => {
                    position = Some(w_val_signed_hps(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "vertAlign" => {
                    vert_align = Some(w_val_vert_align(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "lang" => {
                    lang = Some(w_val_lang(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "rFonts" => {
                    r_fonts = Some(Fonts::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "bCs" => {
                    b_cs = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "iCs" => {
                    i_cs = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "dstrike" => {
                    dstrike = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "outline" => {
                    outline = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "shadow" => {
                    shadow = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "emboss" => {
                    emboss = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "imprint" => {
                    imprint = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "noProof" => {
                    no_proof = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "snapToGrid" => {
                    snap_to_grid = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "vanish" => {
                    vanish = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "webHidden" => {
                    web_hidden = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "spacing" => {
                    char_spacing = Some(w_val_signed_twips(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "w" => {
                    scale = Some(w_val_text_scale(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "kern" => {
                    kern = Some(w_val_hps(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "effect" => {
                    effect = Some(w_val_text_effect(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "bdr" => {
                    bdr = Some(Border::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "shd" => {
                    shd = Some(Shading::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "fitText" => {
                    fit_text = Some(FitText::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "rtl" => {
                    rtl = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "cs" => {
                    cs = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "em" => {
                    em = Some(w_val_em(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "eastAsianLayout" => {
                    east_asian_layout = Some(EastAsianLayout::build(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "specVanish" => {
                    spec_vanish = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "oMath" => {
                    o_math = Some(w_val_onoff(&child, expected_ns)?);
                    cursor = child.next_element_sibling();
                }
                "rPrChange" => {
                    rpr_change = Some(TrackedChange::build(&child, expected_ns)?);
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
            r_style,
            bold,
            italic,
            caps,
            strike,
            small_caps,
            color,
            underline,
            highlight,
            sz,
            sz_cs,
            position,
            vert_align,
            lang,
            r_fonts,
            b_cs,
            i_cs,
            dstrike,
            outline,
            shadow,
            emboss,
            imprint,
            no_proof,
            snap_to_grid,
            vanish,
            web_hidden,
            char_spacing,
            scale,
            kern,
            effect,
            bdr,
            shd,
            fit_text,
            rtl,
            cs,
            em,
            east_asian_layout,
            spec_vanish,
            o_math,
            rpr_change,
        })
    }

    /// Elements in `w_CT_RPr` are defined as `&`-separated (interleave) members, so
    /// their source order is not semantically significant. Emitting in a fixed
    /// canonical order (the schema declaration order) keeps output deterministic.
    fn append(p: &RunProperties, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &p.r_style {
            let mut e = doc
                .create_element("w:rStyle", Some(ns.into()))
                .expect("w:rStyle");
            e.set_attribute("w:val", Some(ns), Some(v.format()))
                .expect("w:rStyle val");
            el.append_child(e).expect("append w:rStyle");
        }
        if let Some(f) = &p.r_fonts {
            let mut e = doc
                .create_element("w:rFonts", Some(ns.into()))
                .expect("w:rFonts");
            Fonts::append(f, &mut e, ns);
            el.append_child(e).expect("append w:rFonts");
        }
        if let Some(b) = &p.bold {
            append_onoff_el(doc, "w:b", b, el, ns);
        }
        if let Some(b_cs) = &p.b_cs {
            append_onoff_el(doc, "w:bCs", b_cs, el, ns);
        }
        if let Some(i) = &p.italic {
            append_onoff_el(doc, "w:i", i, el, ns);
        }
        if let Some(i_cs) = &p.i_cs {
            append_onoff_el(doc, "w:iCs", i_cs, el, ns);
        }
        if let Some(c) = &p.caps {
            append_onoff_el(doc, "w:caps", c, el, ns);
        }
        if let Some(sc) = &p.small_caps {
            append_onoff_el(doc, "w:smallCaps", sc, el, ns);
        }
        if let Some(s) = &p.strike {
            append_onoff_el(doc, "w:strike", s, el, ns);
        }
        if let Some(ds) = &p.dstrike {
            append_onoff_el(doc, "w:dstrike", ds, el, ns);
        }
        if let Some(o) = &p.outline {
            append_onoff_el(doc, "w:outline", o, el, ns);
        }
        if let Some(sh) = &p.shadow {
            append_onoff_el(doc, "w:shadow", sh, el, ns);
        }
        if let Some(emb) = &p.emboss {
            append_onoff_el(doc, "w:emboss", emb, el, ns);
        }
        if let Some(imp) = &p.imprint {
            append_onoff_el(doc, "w:imprint", imp, el, ns);
        }
        if let Some(np) = &p.no_proof {
            append_onoff_el(doc, "w:noProof", np, el, ns);
        }
        if let Some(ng) = &p.snap_to_grid {
            append_onoff_el(doc, "w:snapToGrid", ng, el, ns);
        }
        if let Some(va) = &p.vanish {
            append_onoff_el(doc, "w:vanish", va, el, ns);
        }
        if let Some(wh) = &p.web_hidden {
            append_onoff_el(doc, "w:webHidden", wh, el, ns);
        }
        if let Some(c) = &p.color {
            let mut c_el = doc
                .create_element("w:color", Some(ns.into()))
                .expect("w:color");
            c_el.set_attribute("w:val", Some(ns), Some(c.format()))
                .expect("w:color val");
            el.append_child(c_el).expect("append w:color");
        }
        if let Some(cs) = &p.char_spacing {
            let mut e = doc
                .create_element("w:spacing", Some(ns.into()))
                .expect("w:spacing");
            e.set_attribute("w:val", Some(ns), Some(cs.format()))
                .expect("w:spacing val");
            el.append_child(e).expect("append w:spacing");
        }
        if let Some(sc) = &p.scale {
            let mut e = doc.create_element("w:w", Some(ns.into())).expect("w:w");
            e.set_attribute("w:val", Some(ns), Some(sc.format().as_str()))
                .expect("w:w val");
            el.append_child(e).expect("append w:w");
        }
        if let Some(k) = &p.kern {
            let mut e = doc
                .create_element("w:kern", Some(ns.into()))
                .expect("w:kern");
            e.set_attribute("w:val", Some(ns), Some(k.format()))
                .expect("w:kern val");
            el.append_child(e).expect("append w:kern");
        }
        if let Some(pos) = &p.position {
            let mut e = doc
                .create_element("w:position", Some(ns.into()))
                .expect("w:position");
            e.set_attribute("w:val", Some(ns), Some(pos.format()))
                .expect("w:position val");
            el.append_child(e).expect("append w:position");
        }
        if let Some(sz) = &p.sz {
            let mut e = doc.create_element("w:sz", Some(ns.into())).expect("w:sz");
            e.set_attribute("w:val", Some(ns), Some(sz.format()))
                .expect("w:sz val");
            el.append_child(e).expect("append w:sz");
        }
        if let Some(sz_cs) = &p.sz_cs {
            let mut e = doc
                .create_element("w:szCs", Some(ns.into()))
                .expect("w:szCs");
            e.set_attribute("w:val", Some(ns), Some(sz_cs.format()))
                .expect("w:szCs val");
            el.append_child(e).expect("append w:szCs");
        }
        if let Some(h) = &p.highlight {
            let mut e = doc
                .create_element("w:highlight", Some(ns.into()))
                .expect("w:highlight");
            e.set_attribute("w:val", Some(ns), Some(h.format()))
                .expect("w:highlight val");
            el.append_child(e).expect("append w:highlight");
        }
        if let Some(u) = &p.underline {
            let mut u_el = doc.create_element("w:u", Some(ns.into())).expect("w:u");
            u_el.set_attribute("w:val", Some(ns), Some(u.format()))
                .expect("w:u val");
            el.append_child(u_el).expect("append w:u");
        }
        if let Some(ef) = p.effect {
            let mut e = doc
                .create_element("w:effect", Some(ns.into()))
                .expect("w:effect");
            e.set_attribute("w:val", Some(ns), Some(ef.format()))
                .expect("w:effect val");
            el.append_child(e).expect("append w:effect");
        }
        if let Some(bd) = &p.bdr {
            let mut e = doc.create_element("w:bdr", Some(ns.into())).expect("w:bdr");
            Border::append(bd, &mut e, ns);
            el.append_child(e).expect("append w:bdr");
        }
        if let Some(shd) = &p.shd {
            let mut e = doc.create_element("w:shd", Some(ns.into())).expect("w:shd");
            Shading::append(shd, &mut e, ns);
            el.append_child(e).expect("append w:shd");
        }
        if let Some(ft) = &p.fit_text {
            let mut e = doc
                .create_element("w:fitText", Some(ns.into()))
                .expect("w:fitText");
            FitText::append(ft, &mut e, ns);
            el.append_child(e).expect("append w:fitText");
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
        if let Some(rt) = &p.rtl {
            append_onoff_el(doc, "w:rtl", rt, el, ns);
        }
        if let Some(c) = &p.cs {
            append_onoff_el(doc, "w:cs", c, el, ns);
        }
        if let Some(em) = p.em {
            let mut e = doc.create_element("w:em", Some(ns.into())).expect("w:em");
            e.set_attribute("w:val", Some(ns), Some(em.format()))
                .expect("w:em val");
            el.append_child(e).expect("append w:em");
        }
        if let Some(l) = &p.lang {
            let mut e = doc
                .create_element("w:lang", Some(ns.into()))
                .expect("w:lang");
            e.set_attribute("w:val", Some(ns), Some(l.format()))
                .expect("w:lang val");
            el.append_child(e).expect("append w:lang");
        }
        if let Some(ea) = &p.east_asian_layout {
            let mut e = doc
                .create_element("w:eastAsianLayout", Some(ns.into()))
                .expect("w:eastAsianLayout");
            EastAsianLayout::append(ea, &mut e, ns);
            el.append_child(e).expect("append w:eastAsianLayout");
        }
        if let Some(sv) = &p.spec_vanish {
            append_onoff_el(doc, "w:specVanish", sv, el, ns);
        }
        if let Some(om) = &p.o_math {
            append_onoff_el(doc, "w:oMath", om, el, ns);
        }
        if let Some(v) = &p.rpr_change {
            tracked_change_append("w:rPrChange", v, el, doc, ns);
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

/// Read the required `w:val` of a `w_CT_String` (an `s_ST_String`).
fn w_val_string(el: &XmlElement, expected_ns: &str) -> Result<ST_String, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return Ok(ST_String::new(attr.value()));
        }
    }
    Err(unsupported("w:rStyle requires a w:val of s_ST_String"))
}

/// Read the required `w:val` of a `w_CT_HpsMeasure` (an `w_ST_HpsMeasure`).
fn w_val_hps(el: &XmlElement, expected_ns: &str) -> Result<ST_HpsMeasure, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_HpsMeasure::parse(&attr.value());
        }
    }
    Err(unsupported(
        "w:sz/w:szCs requires a w:val of w_ST_HpsMeasure",
    ))
}

/// Read the required `w:val` of a `w_CT_SignedHpsMeasure`.
fn w_val_signed_hps(
    el: &XmlElement,
    expected_ns: &str,
) -> Result<ST_SignedHpsMeasure, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_SignedHpsMeasure::parse(&attr.value());
        }
    }
    Err(unsupported(
        "w:position requires a w:val of w_ST_SignedHpsMeasure",
    ))
}

/// Read the required `w:val` of a `w_CT_Highlight` (an `w_ST_HighlightColor`).
fn w_val_highlight(el: &XmlElement, expected_ns: &str) -> Result<ST_Highlight, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_Highlight::parse(&attr.value());
        }
    }
    Err(unsupported(
        "w:highlight requires a w:val of w_ST_HighlightColor",
    ))
}

/// Read the required `w:val` of a `w_CT_Lang` (an `s_ST_Lang`).
fn w_val_lang(el: &XmlElement, expected_ns: &str) -> Result<ST_Lang, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_Lang::parse(&attr.value());
        }
    }
    Err(unsupported("w:lang requires a w:val of s_ST_Lang"))
}

/// Read the required `w:val` of a `w_CT_SignedTwipsMeasure`.
fn w_val_signed_twips(
    el: &XmlElement,
    expected_ns: &str,
) -> Result<ST_SignedTwipsMeasure, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_SignedTwipsMeasure::parse(&attr.value());
        }
    }
    Err(unsupported(
        "w:spacing requires a w:val of w_CT_SignedTwipsMeasure",
    ))
}

/// Read the required `w:val` of a `w_CT_TextScale` (a `w_ST_TextScale`).
fn w_val_text_scale(el: &XmlElement, expected_ns: &str) -> Result<ST_TextScale, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_TextScale::parse(&attr.value());
        }
    }
    Err(unsupported("w:w requires a w:val of w_ST_TextScale"))
}

/// Read the required `w:val` of a `w_CT_TextEffect` (a `w_ST_TextEffect`).
fn w_val_text_effect(el: &XmlElement, expected_ns: &str) -> Result<ST_TextEffect, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_TextEffect::parse(&attr.value());
        }
    }
    Err(unsupported("w:effect requires a w:val of w_ST_TextEffect"))
}

/// Read the required `w:val` of a `w_CT_Em` (a `w_ST_Em`).
fn w_val_em(el: &XmlElement, expected_ns: &str) -> Result<ST_Em, OOXMLPartError> {
    for attr in el.attributes() {
        if attr.local_name().as_ref() == "val"
            && attr.namespace_name().as_deref() == Some(expected_ns)
        {
            return ST_Em::parse(&attr.value());
        }
    }
    Err(unsupported("w:em requires a w:val of w_ST_Em"))
}

impl Text {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        Self::build_text(el, expected_ns, "t")
    }

    /// Build a `w_CT_Text` from an element whose local name is `expected_local`
    /// (e.g. `t` or `instrText`).
    fn build_text(
        el: &XmlElement,
        expected_ns: &str,
        expected_local: &str,
    ) -> Result<Self, OOXMLPartError> {
        if el.local_name().as_ref() != expected_local {
            return Err(unsupported(format!(
                "expected <w:{expected_local}> but got <{}>",
                el.local_name()
            )));
        }
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "w:{expected_local} is in {:?} but the document namespace is {expected_ns}",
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

impl FldChar {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let t_type = optional_w_attr(el, expected_ns, "fldCharType")
            .ok_or_else(|| unsupported("w:fldChar requires w:fldCharType"))?;
        let fld_lock = optional_w_attr(el, expected_ns, "fldLock")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        let dirty = optional_w_attr(el, expected_ns, "dirty")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        Ok(Self {
            t_type: Some(FldCharType::parse(&t_type)?),
            fld_lock,
            dirty,
        })
    }
}

impl FootnoteEndnoteReference {
    fn build(el: &XmlElement, expected_ns: &str, footnote: bool) -> Result<Self, OOXMLPartError> {
        let what = if footnote {
            "w:footnoteReference"
        } else {
            "w:endnoteReference"
        };
        let t_id = optional_w_attr(el, expected_ns, "id")
            .ok_or_else(|| unsupported(format!("{what} requires w:id")))?;
        let custom_mark_follows = optional_w_attr(el, expected_ns, "customMarkFollows")
            .map(|v| ST_OnOff::parse(&v))
            .transpose()?;
        Ok(Self {
            t_id: ST_DecimalNumber::parse(&t_id)?,
            custom_mark_follows,
        })
    }
}

impl Symbol {
    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let t_char = optional_w_attr(el, expected_ns, "char")
            .map(|v| ST_ShortHexNumber::parse(&v))
            .transpose()?;
        let t_font = optional_w_attr(el, expected_ns, "font").map(ST_String::new);
        Ok(Self { t_char, t_font })
    }
}

/// Read an optional `w:`-namespaced attribute of the given local name.
fn optional_w_attr(el: &XmlElement, expected_ns: &str, name: &str) -> Option<String> {
    el.attributes()
        .find(|a| {
            a.local_name().as_ref() == name && a.namespace_name().as_deref() == Some(expected_ns)
        })
        .map(|a| a.value().to_string())
}

/// Read the `r:id` attribute (office-document relationships namespace) of the
/// given element. The prefix may be bound to either the strict or transitional
/// relationship namespace; both are returned as the raw value so the caller
/// can decide.
fn relationship_attr(el: &XmlElement) -> Option<String> {
    el.attributes()
        .find(|a| {
            a.local_name().as_ref() == "id"
                && (a.namespace_name().as_deref() == Some(R_NS)
                    || a.namespace_name().as_deref() == Some(R_NS_TRANSITIONAL))
        })
        .map(|a| a.value())
}

/// Append a `w_CT_Text` element (`w:t` for [`RunContent::Text`], `w:instrText`
/// for [`RunContent::InstrText`]).
fn run_content_text_append(
    qname: &str,
    t: &Text,
    el: &mut XmlElement,
    doc: &anyxml::tree::Document,
    ns: &str,
) {
    let mut t_el = doc
        .create_element(qname, Some(ns.into()))
        .expect("text element");
    if let Some(space) = t.xml_space() {
        t_el.set_attribute("xml:space", Some(XML_NS), Some(space.as_str()))
            .expect("xml:space");
    }
    t_el.append_child(doc.create_text(t.content()).expect("text"))
        .expect("text content");
    el.append_child(t_el).expect("append text");
}

/// Append a footnote/endnote reference element.
fn run_content_ref_append(
    qname: &str,
    r: &FootnoteEndnoteReference,
    el: &mut XmlElement,
    doc: &anyxml::tree::Document,
    ns: &str,
) {
    let mut e = doc
        .create_element(qname, Some(ns.into()))
        .expect("reference");
    if let Some(flag) = r.custom_mark_follows() {
        e.set_attribute("w:customMarkFollows", Some(ns), Some(flag.format()))
            .expect("w:customMarkFollows");
    }
    e.set_attribute("w:id", Some(ns), Some(&r.t_id().to_string()))
        .expect("w:id");
    el.append_child(e).expect("append reference");
}

/// Append an empty (`w_CT_Empty`) run-content element.
fn emit_empty_run_element(
    qname: &str,
    el: &mut XmlElement,
    doc: &anyxml::tree::Document,
    ns: &str,
) {
    let e = doc.create_element(qname, Some(ns.into())).expect("element");
    el.append_child(e).expect("append empty element");
}

/// Append an optional on/off attribute onto an element.
fn set_optional_onoff(el: &mut XmlElement, ns: &str, name: &str, value: Option<ST_OnOff>) {
    if let Some(flag) = value {
        el.set_attribute(name, Some(ns), Some(flag.format()))
            .expect("attr");
    }
}

/// Parse the run-level content children of an element (the
/// `w_EG_ContentRunContent` / `w_EG_RunLevelElts` group) into a list of
/// [`RunContent`]. Used by the run-level tracked-change elements (`w:ins`,
/// `w:del`, `w:moveFrom`, `w:moveTo`).
fn build_run_content_list(
    el: &XmlElement,
    expected_ns: &str,
) -> Result<Vec<RunContent>, OOXMLPartError> {
    let mut content = Vec::new();
    let mut cursor = el.first_element_child();
    while let Some(child) = cursor {
        let local = child.local_name();
        if child.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "within tracked change: <{}> is in {:?} but the document namespace is {expected_ns}",
                local.as_ref(),
                child.namespace_name().as_deref()
            )));
        }
        match local.as_ref() {
            "r" => {
                let next = child.next_element_sibling();
                let run = Run::build(&child, expected_ns)?;
                for item in run.content {
                    content.push(item);
                }
                cursor = next;
            }
            other => {
                return Err(unsupported(format!(
                    "tracked-change content <{other}> is not supported (yet)"
                )));
            }
        }
    }
    Ok(content)
}

/// Append a list of [`RunContent`] items onto an element, wrapping them in a
/// single `w:r` run element as required by the schema.
fn append_run_content_list(
    content: &[RunContent],
    el: &mut XmlElement,
    doc: &anyxml::tree::Document,
    ns: &str,
) {
    if content.is_empty() {
        return;
    }
    let mut r_el = doc.create_element("w:r", Some(ns.into())).expect("w:r");
    for item in content {
        match item {
            RunContent::Text(t) => {
                run_content_text_append("w:t", t, &mut r_el, doc, ns);
            }
            RunContent::Cr => {
                emit_empty_run_element("w:cr", &mut r_el, doc, ns);
            }
            RunContent::DelText(t) => {
                run_content_text_append("w:delText", t, &mut r_el, doc, ns);
            }
            RunContent::Br(lb) => {
                let mut br = doc.create_element("w:br", Some(ns.into())).expect("w:br");
                if let Some(t_type) = lb.t_type() {
                    br.set_attribute("w:type", Some(ns), Some(t_type.as_str()))
                        .expect("w:type");
                }
                if let Some(clear) = lb.clear() {
                    br.set_attribute("w:clear", Some(ns), Some(clear.as_str()))
                        .expect("w:clear");
                }
                r_el.append_child(br).expect("append w:br");
            }
            RunContent::Tab => {
                emit_empty_run_element("w:tab", &mut r_el, doc, ns);
            }
            RunContent::NoBreakHyphen => {
                emit_empty_run_element("w:noBreakHyphen", &mut r_el, doc, ns);
            }
            RunContent::SoftHyphen => {
                emit_empty_run_element("w:softHyphen", &mut r_el, doc, ns);
            }
            RunContent::InstrText(t) => {
                run_content_text_append("w:instrText", t, &mut r_el, doc, ns);
            }
            RunContent::DelInstrText(t) => {
                run_content_text_append("w:delInstrText", t, &mut r_el, doc, ns);
            }
            RunContent::AnnotationRef => {
                emit_empty_run_element("w:annotationRef", &mut r_el, doc, ns);
            }
            RunContent::LastRenderedPageBreak => {
                emit_empty_run_element("w:lastRenderedPageBreak", &mut r_el, doc, ns);
            }
            other => {
                // The remaining run-content kinds are not expected inside a
                // tracked change in the current model; emit nothing rather than
                // panicking, mirroring the lenient approach used elsewhere.
                let _ = other;
            }
        }
    }
    el.append_child(r_el).expect("append w:r");
}

/// Append a run-level tracked-change element (`w:ins`, `w:del`,
/// `w:moveFrom`, or `w:moveTo`) with its markup attributes and content.
fn tracked_change_append(
    qname: &str,
    tc: &TrackedChange,
    el: &mut XmlElement,
    doc: &anyxml::tree::Document,
    ns: &str,
) {
    let mut e = doc.create_element(qname, Some(ns.into())).expect("tracked change");
    tc.append(&mut e, doc, ns);
    el.append_child(e).expect("append tracked change");
}

/// Map a tracked-change element's local name to its qualified name.
fn tracked_change_qname(local: &str) -> &'static str {
    match local {
        "ins" => "w:ins",
        "del" => "w:del",
        "moveFrom" => "w:moveFrom",
        "moveTo" => "w:moveTo",
        _ => "w:ins",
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
    fn run_content_tab_hyphens_round_trip_strict() {
        let mut p = Paragraph::new();
        let mut r = Run::new();
        r.content_mut().push(RunContent::Text(Text::new("label")));
        r.content_mut().push(RunContent::Tab);
        r.content_mut().push(RunContent::Text(Text::new("value")));
        r.content_mut().push(RunContent::NoBreakHyphen);
        r.content_mut().push(RunContent::Text(Text::new("a")));
        r.content_mut().push(RunContent::SoftHyphen);
        r.content_mut().push(RunContent::Text(Text::new("b")));
        p.push_run(r);
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);

        let xml = doc.to_xml();
        assert!(xml.contains("w:tab"), "w:tab missing: {xml}");
        assert!(
            xml.contains("w:noBreakHyphen"),
            "w:noBreakHyphen missing: {xml}"
        );
        assert!(xml.contains("w:softHyphen"), "w:softHyphen missing: {xml}");

        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml, ConformanceClass::Strict).expect("run content round-trip")
        });
        let r = &doc2.body().paragraphs()[0].runs()[0];
        assert_eq!(
            r.content(),
            &[
                RunContent::Text(Text::new("label")),
                RunContent::Tab,
                RunContent::Text(Text::new("value")),
                RunContent::NoBreakHyphen,
                RunContent::Text(Text::new("a")),
                RunContent::SoftHyphen,
                RunContent::Text(Text::new("b")),
            ],
            "{:?}",
            r.content()
        );
    }

    #[test]
    fn run_content_tab_hyphens_round_trip_transitional() {
        let mut p = Paragraph::new();
        let mut r = Run::new();
        r.content_mut().push(RunContent::Text(Text::new("tab")));
        r.content_mut().push(RunContent::Tab);
        r.content_mut().push(RunContent::NoBreakHyphen);
        r.content_mut().push(RunContent::SoftHyphen);
        p.push_run(r);
        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut().push_paragraph(p);

        let xml = doc.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "{xml}"
        );
        let xml2 = xml.clone();
        super::super::with_large_stack(move || {
            let doc2 = Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("transitional run content round-trip");
            let r = &doc2.body().paragraphs()[0].runs()[0];
            let content = r.content();
            assert_eq!(
                content,
                &[
                    RunContent::Text(Text::new("tab")),
                    RunContent::Tab,
                    RunContent::NoBreakHyphen,
                    RunContent::SoftHyphen,
                ],
                "{content:?}"
            );
        });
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
    fn run_properties_extended_strict() {
        use crate::ooxml::{ST_Highlight, ST_HpsMeasure, ST_Lang, ST_SignedHpsMeasure, ST_String};

        let mut props = RunProperties::new();
        props.set_r_style(Some(ST_String::new("Title")));
        props.set_bold(Some(true));
        props.set_caps(Some(true));
        props.set_highlight(Some(ST_Highlight::Yellow));
        props.set_sz(Some(ST_HpsMeasure::hps(50)));
        props.set_sz_cs(Some(ST_HpsMeasure::hps(50)));
        props.set_position(Some(ST_SignedHpsMeasure::hps(-20)));
        props.set_lang(Some(ST_Lang::parse("en").unwrap()));

        let mut p = Paragraph::new();
        let mut r = Run::new();
        r.set_properties(Some(props));
        r.content_mut().push(RunContent::Text(Text::new("styled")));
        p.push_run(r);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(xml.contains("<w:rStyle "), "rStyle: {xml}");
        assert!(xml.contains("w:val=\"Title\""), "rStyle val: {xml}");
        assert!(xml.contains("<w:caps "), "caps: {xml}");
        assert!(xml.contains("w:val=\"yellow\""), "highlight: {xml}");
        assert!(xml.contains("w:val=\"50\""), "sz/szCs: {xml}");
        assert!(xml.contains("w:val=\"-20\""), "position: {xml}");
        assert!(xml.contains("w:val=\"en\""), "lang: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("extended strict run properties round-trip")
        });
        let parsed = doc2.body().paragraphs()[0].runs()[0]
            .properties()
            .expect("props");
        assert_eq!(
            parsed.r_style().map(|s| s.format().to_string()),
            Some("Title".to_string())
        );
        assert_eq!(parsed.bold(), Some(true));
        assert_eq!(parsed.caps(), Some(true));
        assert_eq!(parsed.highlight(), Some(ST_Highlight::Yellow));
        assert_eq!(
            parsed.sz().map(|v| v.format().to_string()),
            Some("50".to_string())
        );
        assert_eq!(
            parsed.sz_cs().map(|v| v.format().to_string()),
            Some("50".to_string())
        );
        assert_eq!(
            parsed.position().map(|v| v.format().to_string()),
            Some("-20".to_string())
        );
        assert_eq!(
            parsed.lang().map(|v| v.format().to_string()),
            Some("en".to_string())
        );
    }

    #[test]
    fn run_properties_extended_transitional() {
        use crate::ooxml::{ST_Highlight, ST_HpsMeasure};

        let mut props = RunProperties::new();
        props.set_caps(Some(false));
        props.set_highlight(Some(ST_Highlight::DarkGray));
        props.set_sz(Some(ST_HpsMeasure::hps(21)));
        props.set_position(Some(crate::ooxml::ST_SignedHpsMeasure::hps(3)));

        let mut p = Paragraph::new();
        let mut r = Run::new();
        r.set_properties(Some(props));
        r.content_mut().push(RunContent::Text(Text::new("t")));
        p.push_run(r);

        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();
        assert!(xml.contains("w:val=\"darkGray\""), "highlight: {xml}");
        assert!(xml.contains("w:val=\"21\""), "sz: {xml}");
        assert!(xml.contains("w:val=\"3\""), "position: {xml}");
        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("extended transitional run props round-trip")
        });
        let parsed = doc2.body().paragraphs()[0].runs()[0]
            .properties()
            .expect("props");
        assert_eq!(parsed.caps(), Some(false));
        assert_eq!(parsed.highlight(), Some(ST_Highlight::DarkGray));
        assert_eq!(
            parsed.sz().map(|v| v.format().to_string()),
            Some("21".to_string())
        );
        assert_eq!(
            parsed.position().map(|v| v.format().to_string()),
            Some("3".to_string())
        );
    }

    #[test]
    fn full_run_props_round_trip_strict() {
        use crate::ooxml::wordprocessingml::{Border, EastAsianLayout, FitText, Fonts, Shading};
        use crate::ooxml::{
            ST_CombineBrackets, ST_Em, ST_Hint, ST_HpsMeasure, ST_OnOff, ST_SignedHpsMeasure,
            ST_SignedTwipsMeasure, ST_String, ST_TextEffect, ST_TextScale, ST_Theme,
        };

        let mut fonts = Fonts::new();
        fonts.set_hint(Some(ST_Hint::EastAsia));
        fonts.set_ascii(Some(ST_String::new("Cambria")));
        fonts.set_h_ansi(Some(ST_String::new("Calibri")));
        fonts.set_east_asia(Some(ST_String::new("MS Mincho")));
        fonts.set_cs(Some(ST_String::new("Tahoma")));
        fonts.set_ascii_theme(Some(ST_Theme::MinorAscii));
        fonts.set_h_ansi_theme(Some(ST_Theme::MinorHAnsi));
        fonts.set_east_asia_theme(Some(ST_Theme::MinorEastAsia));
        fonts.set_cs_theme(Some(ST_Theme::MinorBidi));

        let mut fit = FitText::new();
        fit.set_val(Some(crate::ooxml::ST_TwipsMeasure::twips(2048)));
        fit.set_id(Some(42));

        let mut eal = EastAsianLayout::new();
        eal.set_id(Some(7));
        eal.set_combine(Some(ST_OnOff::from(false)));
        eal.set_combine_brackets(Some(ST_CombineBrackets::Round));
        eal.set_vert(Some(ST_OnOff::from(true)));
        eal.set_vert_compress(Some(ST_OnOff::from(true)));

        let mut props = RunProperties::new();
        props.set_r_style(Some(ST_String::new("Title")));
        props.set_r_fonts(Some(fonts));
        props.set_bold(Some(true));
        props.set_b_cs(Some(false));
        props.set_italic(Some(false));
        props.set_i_cs(Some(true));
        props.set_caps(Some(true));
        props.set_small_caps(Some(false));
        props.set_strike(Some(true));
        props.set_dstrike(Some(false));
        props.set_outline(Some(true));
        props.set_shadow(Some(true));
        props.set_emboss(Some(false));
        props.set_imprint(Some(true));
        props.set_no_proof(Some(true));
        props.set_snap_to_grid(Some(false));
        props.set_vanish(Some(true));
        props.set_web_hidden(Some(false));
        props.set_color(Some(crate::ooxml::ST_HexColor::parse("00FF00").unwrap()));
        props.set_char_spacing(Some(ST_SignedTwipsMeasure::twips(-20)));
        props.set_scale(Some(ST_TextScale::percent(150).unwrap()));
        props.set_kern(Some(ST_HpsMeasure::hps(2)));
        props.set_position(Some(ST_SignedHpsMeasure::hps(-12)));
        props.set_sz(Some(ST_HpsMeasure::hps(40)));
        props.set_sz_cs(Some(ST_HpsMeasure::hps(44)));
        props.set_highlight(Some(crate::ooxml::ST_Highlight::Yellow));
        props.set_underline(Some(crate::ooxml::ST_Underline::Double));
        props.set_effect(Some(ST_TextEffect::Shimmer));
        let mut bdr = Border::thick();
        bdr.set_color(Some(crate::ooxml::ST_HexColor::parse("FF0000").unwrap()));
        props.set_bdr(Some(bdr));
        let mut shd = Shading::default();
        shd.set_val(Some(crate::ooxml::ST_Shd::new("clear")));
        shd.set_fill(Some(crate::ooxml::ST_HexColor::parse("EEEEEE").unwrap()));
        props.set_shd(Some(shd));
        props.set_fit_text(Some(fit));
        props.set_vert_align(Some(
            crate::ooxml::ST_VerticalAlignRun::parse("superscript").unwrap(),
        ));
        props.set_rtl(Some(true));
        props.set_cs(Some(false));
        props.set_em(Some(ST_Em::Dot));
        props.set_lang(Some(crate::ooxml::ST_Lang::parse("en-US").unwrap()));
        props.set_east_asian_layout(Some(eal));
        props.set_spec_vanish(Some(true));
        props.set_o_math(Some(false));

        let mut p = Paragraph::new();
        let mut r = Run::new();
        r.set_properties(Some(props.clone()));
        r.content_mut()
            .push(RunContent::Text(Text::new("all fields")));
        p.push_run(r);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        // Spot-check the XML carries each of the 25 new elements.
        assert!(xml.contains("<w:rFonts "), "w:rFonts: {xml}");
        assert!(xml.contains("w:hint=\"eastAsia\""), "w:hint: {xml}");
        assert!(xml.contains("w:ascii=\"Cambria\""), "w:ascii: {xml}");
        assert!(
            xml.contains("w:asciiTheme=\"minorAscii\""),
            "w:asciiTheme: {xml}"
        );
        assert!(xml.contains("<w:bCs "), "w:bCs: {xml}");
        assert!(xml.contains("<w:iCs "), "w:iCs: {xml}");
        assert!(xml.contains("<w:dstrike "), "w:dstrike: {xml}");
        assert!(xml.contains("<w:outline "), "w:outline: {xml}");
        assert!(xml.contains("<w:shadow "), "w:shadow: {xml}");
        assert!(xml.contains("<w:emboss "), "w:emboss: {xml}");
        assert!(xml.contains("<w:imprint "), "w:imprint: {xml}");
        assert!(xml.contains("<w:noProof "), "w:noProof: {xml}");
        assert!(xml.contains("<w:snapToGrid "), "w:snapToGrid: {xml}");
        assert!(xml.contains("<w:vanish "), "w:vanish: {xml}");
        assert!(xml.contains("<w:webHidden "), "w:webHidden: {xml}");
        assert!(xml.contains("<w:spacing "), "w:spacing: {xml}");
        assert!(xml.contains("w:val=\"-20\""), "w:spacing val: {xml}");
        assert!(xml.contains("<w:w "), "w:w: {xml}");
        assert!(xml.contains("w:val=\"150%\""), "w:w val: {xml}");
        assert!(xml.contains("<w:kern "), "w:kern: {xml}");
        assert!(xml.contains("w:val=\"2\""), "w:kern val: {xml}");
        assert!(xml.contains("<w:effect "), "w:effect: {xml}");
        assert!(xml.contains("w:val=\"shimmer\""), "w:effect val: {xml}");
        assert!(xml.contains("<w:bdr "), "w:bdr: {xml}");
        assert!(xml.contains("w:val=\"thick\""), "w:bdr val: {xml}");
        assert!(xml.contains("w:val=\"clear\""), "w:shd val: {xml}");
        assert!(xml.contains("w:fill=\"EEEEEE\""), "w:shd fill: {xml}");
        assert!(xml.contains("<w:fitText "), "w:fitText: {xml}");
        assert!(xml.contains("w:val=\"2048\""), "w:fitText val: {xml}");
        assert!(xml.contains("w:id=\"42\""), "w:fitText id: {xml}");
        assert!(xml.contains("<w:vertAlign "), "w:vertAlign: {xml}");
        assert!(
            xml.contains("w:val=\"superscript\""),
            "w:vertAlign val: {xml}"
        );
        assert!(xml.contains("<w:rtl "), "w:rtl: {xml}");
        assert!(xml.contains("<w:cs "), "w:cs: {xml}");
        assert!(xml.contains("<w:em "), "w:em: {xml}");
        assert!(xml.contains("w:val=\"dot\""), "w:em val: {xml}");
        assert!(
            xml.contains("<w:eastAsianLayout "),
            "w:eastAsianLayout: {xml}"
        );
        assert!(xml.contains("w:combine=\"0\""), "w:combine: {xml}");
        assert!(
            xml.contains("w:combineBrackets=\"round\""),
            "w:combineBrackets: {xml}"
        );
        assert!(xml.contains("w:vert=\"1\""), "w:vert: {xml}");
        assert!(
            xml.contains("w:vertCompress=\"1\""),
            "w:vertCompress: {xml}"
        );
        assert!(xml.contains("<w:specVanish "), "w:specVanish: {xml}");
        assert!(xml.contains("<w:oMath "), "w:oMath: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("full strict run properties round-trip")
        });
        let parsed = doc2.body().paragraphs()[0].runs()[0]
            .properties()
            .expect("props");
        assert_eq!(parsed, &props);
    }

    #[test]
    fn full_run_props_round_trip_transitional() {
        use crate::ooxml::{
            ST_CombineBrackets, ST_Em, ST_Hint, ST_OnOff, ST_SignedTwipsMeasure, ST_TextEffect,
            ST_TextScale, ST_Theme,
        };

        let mut fonts = crate::ooxml::wordprocessingml::Fonts::new();
        fonts.set_hint(Some(ST_Hint::Default));
        fonts.set_ascii(Some(crate::ooxml::ST_String::new("Arial")));
        fonts.set_east_asia_theme(Some(ST_Theme::MajorEastAsia));

        let mut eal = crate::ooxml::wordprocessingml::EastAsianLayout::new();
        eal.set_combine(Some(ST_OnOff::from(true)));
        eal.set_combine_brackets(Some(ST_CombineBrackets::Square));

        let mut fit = crate::ooxml::wordprocessingml::FitText::new();
        fit.set_val(Some(crate::ooxml::ST_TwipsMeasure::twips(1024)));

        let mut props = RunProperties::new();
        props.set_r_fonts(Some(fonts));
        props.set_b_cs(Some(true));
        props.set_i_cs(Some(true));
        props.set_dstrike(Some(true));
        props.set_outline(Some(true));
        props.set_shadow(Some(false));
        props.set_emboss(Some(true));
        props.set_imprint(Some(true));
        props.set_no_proof(Some(true));
        props.set_snap_to_grid(Some(true));
        props.set_vanish(Some(true));
        props.set_web_hidden(Some(true));
        props.set_char_spacing(Some(ST_SignedTwipsMeasure::twips(20)));
        props.set_scale(Some(ST_TextScale::percent(80).unwrap()));
        props.set_effect(Some(ST_TextEffect::Sparkle));
        let mut bdr = Border::single();
        bdr.set_color(Some(crate::ooxml::ST_HexColor::parse("000000").unwrap()));
        props.set_bdr(Some(bdr));
        let mut shd = Shading::default();
        shd.set_val(Some(crate::ooxml::ST_Shd::new("clear")));
        shd.set_fill(Some(crate::ooxml::ST_HexColor::parse("FFFF00").unwrap()));
        props.set_shd(Some(shd));
        props.set_fit_text(Some(fit));
        props.set_rtl(Some(true));
        props.set_cs(Some(true));
        props.set_em(Some(ST_Em::UnderDot));
        props.set_east_asian_layout(Some(eal));
        props.set_spec_vanish(Some(true));
        props.set_o_math(Some(true));

        let mut p = Paragraph::new();
        let mut r = Run::new();
        r.set_properties(Some(props.clone()));
        r.content_mut()
            .push(RunContent::Text(Text::new("transitional")));
        p.push_run(r);

        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "{xml}"
        );
        assert!(xml.contains("<w:rFonts "), "w:rFonts: {xml}");
        assert!(xml.contains("<w:fitText "), "w:fitText: {xml}");
        assert!(xml.contains("w:val=\"80%\""), "w:w: {xml}");
        assert!(xml.contains("w:val=\"sparkle\""), "w:effect: {xml}");
        assert!(xml.contains("w:val=\"single\""), "w:bdr: {xml}");
        assert!(xml.contains("w:val=\"clear\""), "w:shd: {xml}");
        assert!(
            xml.contains("w:id=\"\"") || xml.contains("<w:fitText "),
            "w:fitText: {xml}"
        );
        assert!(xml.contains("w:combine=\"1\""), "w:combine: {xml}");
        assert!(
            xml.contains("w:combineBrackets=\"square\""),
            "w:combineBrackets: {xml}"
        );

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("full transitional run properties round-trip")
        });
        let parsed = doc2.body().paragraphs()[0].runs()[0]
            .properties()
            .expect("props");
        assert_eq!(props.b_cs(), parsed.b_cs());
        assert_eq!(props.i_cs(), parsed.i_cs());
        assert_eq!(props.dstrike(), parsed.dstrike());
        assert_eq!(props.outline(), parsed.outline());
        assert_eq!(props.shadow(), parsed.shadow());
        assert_eq!(props.emboss(), parsed.emboss());
        assert_eq!(props.imprint(), parsed.imprint());
        assert_eq!(props.no_proof(), parsed.no_proof());
        assert_eq!(props.snap_to_grid(), parsed.snap_to_grid());
        assert_eq!(props.vanish(), parsed.vanish());
        assert_eq!(props.web_hidden(), parsed.web_hidden());
        assert_eq!(
            props.char_spacing().map(|v| v.format().to_string()),
            parsed.char_spacing().map(|v| v.format().to_string())
        );
        assert_eq!(
            props.scale().map(|v| v.as_percent()),
            parsed.scale().map(|v| v.as_percent())
        );
        assert_eq!(props.effect(), parsed.effect());
        assert!(parsed.bdr().is_some());
        assert!(parsed.shd().is_some());
        assert!(parsed.fit_text().is_some());
        assert_eq!(props.rtl(), parsed.rtl());
        assert_eq!(props.cs(), parsed.cs());
        assert_eq!(props.em(), parsed.em());
        assert!(parsed.east_asian_layout().is_some());
        assert_eq!(props.spec_vanish(), parsed.spec_vanish());
        assert_eq!(props.o_math(), parsed.o_math());
    }

    #[test]
    fn paragraph_properties_round_trip_strict() {
        use crate::ooxml::{
            ST_DecimalNumber, ST_Jc, ST_LineSpacingRule, ST_SignedTwipsMeasure, ST_TwipsMeasure,
        };

        let mut spacing = Spacing::new();
        spacing.set_before(Some(ST_TwipsMeasure::twips(240)));
        spacing.set_line(Some(ST_SignedTwipsMeasure::twips(240)));
        spacing.set_line_rule(Some(ST_LineSpacingRule::AtLeast));

        let mut ind = Indent::new();
        ind.set_start(Some(ST_SignedTwipsMeasure::twips(720)));
        ind.set_first_line(Some(ST_TwipsMeasure::twips(360)));
        ind.set_first_line_chars(Some(ST_DecimalNumber::parse("18").unwrap()));

        let mut props = ParagraphProperties::new();
        props.set_p_style(Some(crate::ooxml::ST_String::new("Heading1")));
        props.set_keep_next(Some(true));
        props.set_keep_lines(Some(false));
        props.set_page_break_before(Some(true));
        props.set_bidi(Some(false));
        props.set_word_wrap(Some(true));
        props.set_contextual_spacing(Some(true));
        props.set_alignment(Some(ST_Jc::Center));
        props.set_outline_lvl(Some(ST_DecimalNumber::parse("2").unwrap()));
        props.set_spacing(Some(spacing));
        props.set_ind(Some(ind));

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut()
            .push_paragraph(Paragraph::text_with_properties("styled para", props));
        let xml = doc.to_xml();

        // Sanity-check the XML actually carries each element / attribute.
        assert!(xml.contains("<w:pPr"), "w:pPr missing: {xml}");
        assert!(
            xml.contains("<w:pStyle ") && xml.contains("Heading1"),
            "pStyle: {xml}"
        );
        assert!(xml.contains("w:before=\"240\""), "w:before: {xml}");
        assert!(xml.contains("w:lineRule=\"atLeast\""), "w:lineRule: {xml}");
        assert!(xml.contains("w:start=\"720\""), "w:start: {xml}");
        assert!(xml.contains("w:firstLineChar"), "w:firstLine*: {xml}");
        assert!(xml.contains("w:val=\"center\""), "w:jc val: {xml}");
        assert!(
            xml.contains("<w:outlineLvl ") && xml.contains("w:val=\"2\""),
            "w:outlineLvl: {xml}"
        );

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("paragraph properties round-trip")
        });
        let parsed = doc2.body().paragraphs()[0].properties().expect("w:pPr");
        // Order-independence of pPr members (w_CT_PPrBase is a set): we
        // should get the same parsed values regardless of how many times
        // the spec allows them to appear.
        assert_eq!(
            parsed.p_style().map(|s| s.format().to_string()),
            Some("Heading1".to_string())
        );
        assert_eq!(parsed.keep_next(), Some(true));
        assert_eq!(parsed.keep_lines(), Some(false));
        assert_eq!(parsed.page_break_before(), Some(true));
        assert_eq!(parsed.bidi(), Some(false));
        assert_eq!(parsed.word_wrap(), Some(true));
        assert_eq!(parsed.contextual_spacing(), Some(true));
        assert_eq!(parsed.alignment(), Some(ST_Jc::Center));
        assert_eq!(
            parsed.outline_lvl(),
            Some(ST_DecimalNumber::parse("2").unwrap())
        );
        let spacing = parsed.spacing().expect("w:spacing");
        assert_eq!(
            spacing.before().map(|m| m.format().to_string()),
            Some("240".to_string())
        );
        assert_eq!(spacing.line_rule(), Some(ST_LineSpacingRule::AtLeast));
        let ind = parsed.ind().expect("w:ind");
        assert_eq!(
            ind.start().map(|m| m.format().to_string()),
            Some("720".to_string())
        );
        assert_eq!(
            ind.first_line().map(|m| m.format().to_string()),
            Some("360".to_string())
        );
        assert_eq!(
            ind.first_line_chars(),
            Some(ST_DecimalNumber::parse("18").unwrap())
        );
    }

    #[test]
    fn paragraph_properties_round_trip_transitional() {
        use crate::ooxml::{ST_DecimalNumber, ST_Jc, ST_SignedTwipsMeasure, ST_TwipsMeasure};

        let mut spacing = Spacing::new();
        spacing.set_before(Some(ST_TwipsMeasure::twips(480)));
        spacing.set_after(Some(ST_TwipsMeasure::twips(96)));
        spacing.set_line(Some(ST_SignedTwipsMeasure::twips(-120)));

        let mut ind = Indent::new();
        ind.set_start(Some(ST_SignedTwipsMeasure::twips(360)));
        ind.set_hanging(Some(ST_TwipsMeasure::twips(180)));

        let mut props = ParagraphProperties::new();
        props.set_p_style(Some(crate::ooxml::ST_String::new("Title")));
        props.set_alignment(Some(ST_Jc::Both));
        props.set_outline_lvl(Some(ST_DecimalNumber::parse("0").unwrap()));
        props.set_spacing(Some(spacing));
        props.set_ind(Some(ind));

        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut()
            .push_paragraph(Paragraph::text_with_properties("transitional", props));
        let xml = doc.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "transitional xml: {xml}"
        );
        assert!(xml.contains("w:line=\"-120\""), "w:line negative: {xml}");
        assert!(xml.contains("w:hanging=\"180\""), "w:hanging: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("transitional pPr round-trip")
        });
        let parsed = doc2.body().paragraphs()[0].properties().expect("w:pPr");
        assert_eq!(parsed.alignment(), Some(ST_Jc::Both));
        assert_eq!(
            parsed.outline_lvl(),
            Some(ST_DecimalNumber::parse("0").unwrap())
        );
        let spacing = parsed.spacing().expect("w:spacing");
        assert_eq!(
            spacing.line().map(|m| m.format().to_string()),
            Some("-120".to_string())
        );
        let ind = parsed.ind().expect("w:ind");
        assert_eq!(
            ind.hanging().map(|m| m.format().to_string()),
            Some("180".to_string())
        );
    }

    #[test]
    fn paragraph_with_ppr_and_runs_round_trip_strict() {
        // A paragraph that has both pPr and runs, to ensure ordering and
        // both parse paths work together.
        let mut props = ParagraphProperties::new();
        props.set_keep_next(Some(true));
        props.set_alignment(Some(crate::ooxml::ST_Jc::End));

        let mut p = Paragraph::text("hello");
        p.set_properties(Some(props));

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();
        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("mixed pPr+r")
        });
        let p2 = &doc2.body().paragraphs()[0];
        assert!(p2.properties().is_some());
        assert_eq!(p2.runs().len(), 1);
        match &p2.runs()[0].content()[0] {
            RunContent::Text(t) => assert_eq!(t.content(), "hello"),
            other => panic!("expected Text, got {other:?}"),
        }
    }

    #[test]
    fn table_properties_round_trip_strict() {
        use crate::ooxml::{
            ST_JcTable, ST_MeasurementOrPercent, ST_String, ST_TblLayoutType, ST_TblWidthType,
        };
        let mut props = TableProperties::new();
        props.set_tbl_style(Some(ST_String::new("TableGrid")));
        props.set_tbl_w(Some(TblWidth {
            w: Some(ST_MeasurementOrPercent::new("50%")),
            t_type: Some(ST_TblWidthType::Pct),
        }));
        props.set_jc(Some(ST_JcTable::Center));
        // `w_ST_MeasurementOrPercent` is `s_ST_Percentage | s_ST_UniversalMeasure`
        // in the strict grammar, so a bare twips integer is not accepted; use a
        // measurement with a unit.
        props.set_tbl_ind(Some(TblWidth {
            w: Some(ST_MeasurementOrPercent::new("5cm")),
            t_type: Some(ST_TblWidthType::Nil),
        }));
        props.set_tbl_layout(Some(ST_TblLayoutType::Fixed));

        let mut table = Table::grid(vec![vec!["a".to_string(), "b".to_string()]]);
        table.set_properties(Some(props));
        // Set two grid columns.
        table.grid_cols_mut().push(TableGridColumn::twips(2880));
        table.grid_cols_mut().push(TableGridColumn::new());

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(xml.contains("w:tblStyle"), "tblStyle missing: {xml}");
        assert!(xml.contains("w:tblW"), "tblW missing: {xml}");
        assert!(xml.contains("w:jc "), "jc missing: {xml}");
        assert!(xml.contains("w:tblInd"), "tblInd missing: {xml}");
        assert!(xml.contains("w:tblLayout"), "tblLayout missing: {xml}");
        assert!(
            xml.contains("w:tblGrid") && xml.contains("w:gridCol"),
            "tblGrid/gridCol missing: {xml}"
        );

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("table props round-trip")
        });
        let tbl = doc2.body().blocks()[0].as_table().expect("table");
        let props = tbl.properties().expect("table properties");
        assert_eq!(props.tbl_style().map(|s| s.format()), Some("TableGrid"));
        let tw = props.tbl_w().expect("tblW");
        assert_eq!(tw.w().map(|v| v.format()), Some("50%"));
        assert_eq!(tw.t_type(), Some(ST_TblWidthType::Pct));
        assert_eq!(props.jc(), Some(ST_JcTable::Center));
        let ind = props.tbl_ind().expect("tblInd");
        assert_eq!(ind.w().map(|v| v.format()), Some("5cm"));
        assert_eq!(ind.t_type(), Some(ST_TblWidthType::Nil));
        assert_eq!(props.tbl_layout(), Some(ST_TblLayoutType::Fixed));
        let grid_cols = tbl.grid_cols();
        assert_eq!(grid_cols.len(), 2);
        assert_eq!(grid_cols[0].w().map(|v| v.format()), Some("2880"));
        assert_eq!(grid_cols[1].w(), None);
    }

    #[test]
    fn row_properties_round_trip_strict() {
        use crate::ooxml::{
            ST_HeightRule, ST_JcTable, ST_MeasurementOrPercent, ST_OnOff, ST_TblWidthType,
        };
        let mut props = TableRowProperties::new();
        props.set_div_id(Some(7));
        props.set_grid_before(Some(1));
        props.set_grid_after(Some(2));
        props.set_w_before(Some(TblWidth {
            w: Some(ST_MeasurementOrPercent::new("5cm")),
            t_type: Some(ST_TblWidthType::Nil),
        }));
        props.set_w_after(Some(TblWidth {
            w: Some(ST_MeasurementOrPercent::new("50%")),
            t_type: Some(ST_TblWidthType::Pct),
        }));
        props.set_cant_split(Some(ST_OnOff::from(true)));
        props.set_tr_height(Some(RowHeight::twips(240, ST_HeightRule::AtLeast)));
        props.set_tbl_header(Some(ST_OnOff::from(true)));
        props.set_jc(Some(ST_JcTable::End));
        props.set_hidden(Some(ST_OnOff::from(false)));

        let mut row = TableRow::new();
        row.set_properties(Some(props));
        row.push_cell(TableCell::text("cell"));

        let mut table = Table::new();
        table.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(xml.contains("w:trPr"), "trPr missing: {xml}");
        for el in [
            "w:divId",
            "w:gridBefore",
            "w:gridAfter",
            "w:wBefore",
            "w:wAfter",
            "w:cantSplit",
            "w:trHeight",
            "w:tblHeader",
            "w:hidden",
        ] {
            assert!(xml.contains(el), "{el} missing: {xml}");
        }
        assert!(xml.contains("w:hRule"), "hRule missing: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("row props round-trip")
        });
        let row = &doc2.body().blocks()[0].as_table().expect("table").rows()[0];
        let p = row.properties().expect("row properties");
        assert_eq!(p.div_id(), Some(7));
        assert_eq!(p.grid_before(), Some(1));
        assert_eq!(p.grid_after(), Some(2));
        assert_eq!(
            p.w_before().expect("wBefore").w().map(|v| v.format()),
            Some("5cm")
        );
        assert_eq!(
            p.w_after().expect("wAfter").t_type(),
            Some(ST_TblWidthType::Pct)
        );
        assert_eq!(p.cant_split(), Some(ST_OnOff::from(true)));
        let h = p.tr_height().expect("trHeight");
        assert_eq!(h.val().map(|v| v.format()), Some("240"));
        assert_eq!(h.h_rule(), Some(ST_HeightRule::AtLeast));
        assert_eq!(p.tbl_header(), Some(ST_OnOff::from(true)));
        assert_eq!(p.jc(), Some(ST_JcTable::End));
        assert_eq!(p.hidden(), Some(ST_OnOff::from(false)));
    }

    #[test]
    fn row_without_properties_is_omitted() {
        let mut row = TableRow::new();
        row.push_cell(TableCell::text("cell"));

        let mut table = Table::new();
        table.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(
            !xml.contains("w:trPr"),
            "empty trPr must not be emitted: {xml}"
        );

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("plain row round-trip")
        });
        let row = &doc2.body().blocks()[0].as_table().expect("table").rows()[0];
        assert!(row.properties().is_none());
        assert_eq!(row.cells().len(), 1);
    }

    #[test]
    fn cell_properties_round_trip_strict() {
        use crate::ooxml::{ST_MeasurementOrPercent, ST_Merge, ST_TblWidthType, ST_VerticalJc};
        let mut cell_props = TableCellProperties::new();
        cell_props.set_tc_w(Some(TblWidth {
            w: Some(ST_MeasurementOrPercent::new("5cm")),
            t_type: Some(ST_TblWidthType::Dxa),
        }));
        cell_props.set_grid_span(Some(2));
        cell_props.set_v_merge(Some(ST_Merge::Restart));
        cell_props.set_v_align(Some(ST_VerticalJc::Bottom));

        let mut cell = TableCell::text("cell");
        cell.set_properties(Some(cell_props));

        let mut row = TableRow::new();
        row.push_cell(cell);
        let mut table = Table::new();
        table.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(xml.contains("w:tcPr"), "tcPr missing: {xml}");
        assert!(xml.contains("w:tcW"), "tcW missing: {xml}");
        assert!(xml.contains("w:gridSpan"), "gridSpan missing: {xml}");
        assert!(xml.contains("w:vMerge"), "vMerge missing: {xml}");
        assert!(xml.contains("w:vAlign"), "vAlign missing: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("cell props round-trip")
        });
        let tbl = doc2.body().blocks()[0].as_table().expect("table");
        let cell = &tbl.rows()[0].cells()[0];
        let p = cell.properties().expect("cell properties");
        assert_eq!(p.tc_w().expect("tcW").w().map(|v| v.format()), Some("5cm"));
        assert_eq!(p.tc_w().expect("tcW").t_type(), Some(ST_TblWidthType::Dxa));
        assert_eq!(p.grid_span(), Some(2));
        assert_eq!(p.v_merge(), Some(ST_Merge::Restart));
        assert_eq!(p.v_align(), Some(ST_VerticalJc::Bottom));
    }

    #[test]
    fn cell_borders_shading_round_trip_strict() {
        use crate::ooxml::{ST_Border, ST_HexColor, ST_OnOff, ST_Shd};
        let mut cell_props = TableCellProperties::new();
        cell_props.set_tc_borders(Some(TcBorders::all(ST_Border::new("single"))));
        let mut shd = Shading::new();
        shd.set_val(Some(ST_Shd::new("clear")));
        shd.set_color(Some(ST_HexColor::parse("FFFFFF").unwrap()));
        cell_props.set_shd(Some(shd));
        cell_props.set_no_wrap(Some(ST_OnOff::from(true)));

        let mut cell = TableCell::text("cell");
        cell.set_properties(Some(cell_props));
        let mut row = TableRow::new();
        row.push_cell(cell);
        let mut table = Table::new();
        table.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(xml.contains("w:tcBorders"), "tcBorders missing: {xml}");
        assert!(xml.contains("w:top "), "top missing: {xml}");
        assert!(xml.contains("w:insideH"), "insideH missing: {xml}");
        assert!(xml.contains("w:tl2br"), "tl2br missing: {xml}");
        assert!(xml.contains("w:shd"), "shd missing: {xml}");
        assert!(xml.contains("w:noWrap"), "noWrap missing: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("cell borders/shd round-trip")
        });
        let tbl = doc2.body().blocks()[0].as_table().expect("table");
        let cell = &tbl.rows()[0].cells()[0];
        let p = cell.properties().expect("cell properties");
        let b = p.tc_borders().expect("tcBorders");
        assert_eq!(
            b.top().expect("top").val().map(|v| v.format()),
            Some("single")
        );
        assert_eq!(
            b.inside_h().expect("insideH").val().map(|v| v.format()),
            Some("single")
        );
        assert!(b.tr2bl().is_some());
        let sh = p.shd().expect("shd");
        assert_eq!(sh.val().map(|v| v.format()), Some("clear"));
        assert_eq!(sh.color().map(|c| c.format()), Some("FFFFFF"));
        assert_eq!(p.no_wrap(), Some(ST_OnOff::from(true)));
    }

    #[test]
    fn table_borders_shd_round_trip_strict() {
        use crate::ooxml::{ST_Border, ST_HexColor, ST_Shd};
        let mut props = TableProperties::new();
        props.set_tbl_borders(Some(TableBorders::all(ST_Border::new("thick"))));
        let mut shd = Shading::new();
        shd.set_val(Some(ST_Shd::new("solid")));
        shd.set_fill(Some(ST_HexColor::parse("ADD8E6").unwrap()));
        props.set_shd(Some(shd));

        let cell = TableCell::text("cell");
        let mut row = TableRow::new();
        row.push_cell(cell);
        let mut table = Table::new();
        table.set_properties(Some(props));
        table.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(xml.contains("w:tblBorders"), "tblBorders missing: {xml}");
        assert!(xml.contains("w:insideH"), "insideH missing: {xml}");
        assert!(xml.contains("w:shd"), "shd missing: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("table borders/shd round-trip")
        });
        let tbl = doc2.body().blocks()[0].as_table().expect("table");
        let p = tbl.properties().expect("table props");
        let b = p.tbl_borders().expect("tblBorders");
        assert_eq!(
            b.top().expect("top").val().map(|v| v.format()),
            Some("thick")
        );
        assert_eq!(
            b.inside_v().expect("insideV").val().map(|v| v.format()),
            Some("thick")
        );
        let sh = p.shd().expect("shd");
        assert_eq!(sh.val().map(|v| v.format()), Some("solid"));
        assert_eq!(sh.fill().map(|c| c.format()), Some("ADD8E6"));
    }

    #[test]
    fn table_and_cell_properties_round_trip_transitional() {
        let mut props = TableProperties::new();
        props.set_tbl_w(Some(TblWidth::pct(100)));
        props.set_jc(Some(crate::ooxml::ST_JcTable::Start));
        props.set_tbl_layout(Some(crate::ooxml::ST_TblLayoutType::AutoFit));

        let mut cell_props = TableCellProperties::new();
        cell_props.set_grid_span(Some(1));
        cell_props.set_v_merge(Some(crate::ooxml::ST_Merge::Continue));
        cell_props.set_v_align(Some(crate::ooxml::ST_VerticalJc::Top));

        let mut row = TableRow::new();
        let mut cell = TableCell::text("x");
        cell.set_properties(Some(cell_props));
        row.push_cell(cell);

        let mut table = Table::new();
        table.set_properties(Some(props));
        table.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "transitional ns missing: {xml}"
        );
        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional).expect("transitional table")
        });
        let tbl = doc2.body().blocks()[0].as_table().expect("table");
        let p = tbl.properties().expect("table props");
        assert_eq!(
            p.tbl_w().expect("tblW").w().map(|v| v.format()),
            Some("100%")
        );
        assert_eq!(p.jc(), Some(crate::ooxml::ST_JcTable::Start));
        let cell = &tbl.rows()[0].cells()[0];
        let cp = cell.properties().expect("cell props");
        assert_eq!(cp.grid_span(), Some(1));
        assert_eq!(cp.v_merge(), Some(crate::ooxml::ST_Merge::Continue));
        assert_eq!(cp.v_align(), Some(crate::ooxml::ST_VerticalJc::Top));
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

    #[test]
    fn tbl_width_value_space_strict_vs_transitional() {
        use crate::ooxml::PartName;
        use crate::ooxml::schema::validate_xml;

        const STRICT_NS: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";
        const TRANS_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
        fn doc(ns: &str, tbl_ind: &str) -> String {
            format!(
                r#"<w:document xmlns:w="{ns}"><w:body><w:tbl><w:tblPr>{tbl_ind}</w:tblPr><w:tblGrid><w:gridCol w:w="200" /></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>x</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:body></w:document>"#
            )
        }

        // `w_ST_MeasurementOrPercent` in the strict grammar is
        // `s_ST_Percentage | s_ST_UniversalMeasure`, so a bare integer is not
        // a valid `w:w` value for `w:tblInd` (and therefore `w:tblW`, `w:tcW`,
        // ...) in strict documents.
        let strict_bare = super::super::with_large_stack(move || {
            validate_xml(
                PartName::WordprocessingMLMainDocument,
                ConformanceClass::Strict,
                &doc(STRICT_NS, r#"<w:tblInd w:w="180" w:type="dxa" />"#),
            )
            .is_ok()
        });
        assert!(!strict_bare, "strict must reject bare integer w:w");

        // Percentages and universal measures are accepted in strict.
        for (label, ind) in [
            ("pct", r#"<w:tblInd w:w="50%" w:type="pct" />"#),
            ("measure", r#"<w:tblInd w:w="5cm" />"#),
        ] {
            let r = super::super::with_large_stack(move || {
                validate_xml(
                    PartName::WordprocessingMLMainDocument,
                    ConformanceClass::Strict,
                    &doc(STRICT_NS, ind),
                )
                .is_ok()
            });
            assert!(r, "{label} should validate in strict");
        }

        // The transitional grammar additionally allows unqualified integers.
        let trans_bare = super::super::with_large_stack(move || {
            validate_xml(
                PartName::WordprocessingMLMainDocument,
                ConformanceClass::Transitional,
                &doc(TRANS_NS, r#"<w:tblInd w:w="180" w:type="dxa" />"#),
            )
            .is_ok()
        });
        assert!(trans_bare, "transitional should accept bare integer w:w");
    }

    #[test]
    fn cell_margins_text_direction_round_trip_strict() {
        use crate::ooxml::{ST_OnOff, ST_TextDirection, ST_VerticalJc};
        let mut cp = TableCellProperties::new();
        cp.set_tc_mar(Some(CellMargins::all(TblWidth::pct(25))));
        cp.set_text_direction(Some(ST_TextDirection::LeftToRightVertical));
        cp.set_tc_fit_text(Some(ST_OnOff::parse("1").unwrap()));
        cp.set_v_align(Some(ST_VerticalJc::Bottom));
        cp.set_hide_mark(Some(ST_OnOff::parse("1").unwrap()));

        let mut cell = TableCell::text("x");
        cell.set_properties(Some(cp));
        let mut row = TableRow::new();
        row.push_cell(cell);
        let mut table = Table::new();
        table.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(xml.contains("w:tcMar"), "tcMar missing: {xml}");
        assert!(
            xml.contains("w:textDirection"),
            "textDirection missing: {xml}"
        );
        assert!(xml.contains("w:tcFitText"), "tcFitText missing: {xml}");
        assert!(xml.contains("w:hideMark"), "hideMark missing: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("cell margins/direction round-trip")
        });
        let cell = &doc2.body().blocks()[0].as_table().expect("table").rows()[0].cells()[0];
        let c = cell.properties().expect("cell props");
        let mar = c.tc_mar().expect("tcMar");
        assert_eq!(mar.top().expect("top").w().map(|v| v.format()), Some("25%"));
        assert_eq!(
            c.text_direction(),
            Some(ST_TextDirection::LeftToRightVertical)
        );
        assert_eq!(c.tc_fit_text().map(|v| v.as_bool()), Some(true));
        assert_eq!(c.v_align(), Some(ST_VerticalJc::Bottom));
        assert_eq!(c.hide_mark().map(|v| v.as_bool()), Some(true));
    }

    #[test]
    fn table_cell_mar_round_trip_strict() {
        let mut props = TableProperties::new();
        props.set_tbl_cell_mar(Some(CellMargins::all(TblWidth::pct(50))));

        let cell = TableCell::text("cell");
        let mut row = TableRow::new();
        row.push_cell(cell);
        let mut table = Table::new();
        table.set_properties(Some(props));
        table.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(xml.contains("w:tblCellMar"), "tblCellMar missing: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("tblCellMar round-trip")
        });
        let tbl = doc2.body().blocks()[0].as_table().expect("table");
        let p = tbl.properties().expect("table props");
        let mar = p.tbl_cell_mar().expect("tblCellMar");
        for side in [mar.top(), mar.start(), mar.bottom(), mar.end()] {
            assert_eq!(side.expect("side").w().map(|v| v.format()), Some("50%"));
        }
    }

    #[test]
    fn cell_cnf_style_and_headers_round_trip_strict() {
        use crate::ooxml::ST_OnOff;
        let mut cnf = CnfStyle::new();
        cnf.set_first_row(Some(ST_OnOff::parse("1").unwrap()));
        cnf.set_first_column(Some(ST_OnOff::parse("1").unwrap()));
        cnf.set_first_row_first_column(Some(ST_OnOff::parse("1").unwrap()));

        let mut h = Headers::new();
        h.push("hdr1");
        h.push("hdr2");

        let mut cp = TableCellProperties::new();
        cp.set_cnf_style(Some(cnf));
        cp.set_headers(Some(h));

        let mut cell = TableCell::text("x");
        cell.set_properties(Some(cp));
        let mut row = TableRow::new();
        row.push_cell(cell);
        let mut table = Table::new();
        table.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(xml.contains("w:cnfStyle"), "cnfStyle missing: {xml}");
        assert!(xml.contains("w:firstRow"), "firstRow missing: {xml}");
        assert!(xml.contains("w:headers"), "headers missing: {xml}");
        assert!(xml.contains("w:header"), "header missing: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("cnfStyle/headers round-trip")
        });
        let cell = &doc2.body().blocks()[0].as_table().expect("table").rows()[0].cells()[0];
        let c = cell.properties().expect("cell props");
        let cnf = c.cnf_style().expect("cnfStyle");
        assert_eq!(cnf.first_row().map(|v| v.as_bool()), Some(true));
        assert_eq!(cnf.first_column().map(|v| v.as_bool()), Some(true));
        assert_eq!(
            cnf.first_row_first_column().map(|v| v.as_bool()),
            Some(true)
        );
        assert_eq!(cnf.last_row(), None);
        let h = c.headers().expect("headers");
        let vals: Vec<&str> = h.headers().iter().map(|s| s.format()).collect();
        assert_eq!(vals, vec!["hdr1", "hdr2"]);
    }

    #[test]
    fn tbl_cell_spacing_round_trip_strict() {
        let mut props = TableProperties::new();
        props.set_tbl_cell_spacing(Some(TblWidth::pct(25)));

        let cell = TableCell::text("cell");
        let mut row = TableRow::new();
        row.push_cell(cell);
        let mut table = Table::new();
        table.set_properties(Some(props));
        table.push_row(row);

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_block(Block::Table(table));
        let xml = doc.to_xml();
        assert!(
            xml.contains("w:tblCellSpacing"),
            "tblCellSpacing missing: {xml}"
        );

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("tblCellSpacing round-trip")
        });
        let tbl = doc2.body().blocks()[0].as_table().expect("table");
        let p = tbl.properties().expect("table props");
        assert_eq!(
            p.tbl_cell_spacing()
                .expect("spacing")
                .w()
                .map(|v| v.format()),
            Some("25%")
        );
    }

    #[test]
    fn section_properties_round_trip_strict() {
        // Build a section with a representative subset of members covering
        // every member of `w_EG_SectPrContents` we model.
        let mut props = SectionProperties::new();
        props.set_sect_type(Some(ST_SectionMark::NextPage));
        let mut pg_sz = PageSize::new();
        pg_sz.set_w(Some(ST_TwipsMeasure::twips(12240)));
        pg_sz.set_h(Some(ST_TwipsMeasure::twips(15840)));
        pg_sz.set_orient(Some(ST_PageOrientation::Portrait));
        props.set_pg_sz(Some(pg_sz));
        let mut pg_mar = PageMargins::new();
        pg_mar.set_top(Some(ST_SignedTwipsMeasure::parse("720").expect("720")));
        pg_mar.set_right(Some(ST_TwipsMeasure::parse("720").expect("720")));
        pg_mar.set_bottom(Some(ST_SignedTwipsMeasure::parse("720").expect("720")));
        pg_mar.set_left(Some(ST_TwipsMeasure::parse("720").expect("720")));
        pg_mar.set_header(Some(ST_TwipsMeasure::parse("720").expect("720")));
        pg_mar.set_footer(Some(ST_TwipsMeasure::parse("720").expect("720")));
        pg_mar.set_gutter(Some(ST_TwipsMeasure::parse("0").expect("0")));
        props.set_pg_mar(Some(pg_mar));
        let mut paper_src = PaperSource::new();
        paper_src.set_first(Some(ST_DecimalNumber::parse("0").expect("0")));
        props.set_paper_src(Some(paper_src));
        let mut borders = PageBorders::new();
        borders.set_z_order(Some(ST_PageBorderZOrder::Front));
        borders.set_display(Some(ST_PageBorderDisplay::NotFirstPage));
        borders.set_offset_from(Some(ST_PageBorderOffset::Text));
        borders.set_top(Some(border_single()));
        props.set_pg_borders(Some(borders));
        let mut ln_num = LineNumberType::new();
        ln_num.set_count_by(Some(ST_DecimalNumber::parse("1").expect("1")));
        ln_num.set_distance(Some(ST_TwipsMeasure::twips(360)));
        ln_num.set_restart(Some(ST_LineNumberRestart::NewPage));
        props.set_ln_num_type(Some(ln_num));
        let mut pg_num = PageNumberType::new();
        pg_num.set_fmt(Some(ST_NumberFormat::new(ST_NumberFormat::UPPER_ROMAN)));
        pg_num.set_start(Some(ST_DecimalNumber::parse("1").expect("1")));
        pg_num.set_chap_sep(Some(ST_ChapterSep::EmDash));
        props.set_pg_num_type(Some(pg_num));
        let mut cols = Columns::new();
        cols.set_equal_width(Some(ST_OnOff::from(true)));
        cols.set_sep(Some(ST_OnOff::from(false)));
        cols.push_col(Column::with_width(ST_TwipsMeasure::twips(4680)));
        cols.push_col(Column::with_width(ST_TwipsMeasure::twips(4680)));
        props.set_cols(Some(cols));
        props.set_form_prot(Some(ST_OnOff::from(false)));
        props.set_v_align(Some(ST_VerticalJc::Bottom));
        props.set_no_endnote(Some(ST_OnOff::from(false)));
        props.set_title_pg(Some(ST_OnOff::from(true)));
        let mut doc_grid = DocGrid::new();
        doc_grid.set_grid_type(Some(ST_DocGrid::Lines));
        doc_grid.set_line_pitch(Some(ST_DecimalNumber::parse("312").expect("312")));
        props.set_doc_grid(Some(doc_grid));

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(Paragraph::text("hello"));
        doc.body_mut().set_section(Some(props));
        let xml = doc.to_xml();

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("section round-trip (strict)")
        });
        let s = doc2.body().section().expect("section");
        assert_eq!(s.sect_type(), Some(ST_SectionMark::NextPage));
        let pg = s.pg_sz().expect("pgSz");
        assert_eq!(pg.w().map(|v| v.format()), Some("12240"));
        assert_eq!(pg.h().map(|v| v.format()), Some("15840"));
        assert_eq!(pg.orient(), Some(ST_PageOrientation::Portrait));
        let mar = s.pg_mar().expect("pgMar");
        assert_eq!(mar.top().map(|v| v.format()), Some("720"));
        let bs = s.pg_borders().expect("pgBorders");
        assert_eq!(bs.z_order(), Some(ST_PageBorderZOrder::Front));
        assert!(bs.top().is_some());
        let ln = s.ln_num_type().expect("lnNumType");
        assert_eq!(ln.count_by().map(|v| v.as_i64()), Some(1));
        assert_eq!(ln.distance().map(|v| v.format()), Some("360"));
        let pn = s.pg_num_type().expect("pgNumType");
        assert_eq!(
            pn.fmt().map(|v| v.format()),
            Some(ST_NumberFormat::UPPER_ROMAN)
        );
        let cols = s.cols().expect("cols");
        assert_eq!(cols.cols().len(), 2);
        assert_eq!(cols.cols()[0].w().map(|v| v.format()), Some("4680"));
        assert_eq!(s.form_prot(), Some(ST_OnOff::from(false)));
        assert_eq!(s.v_align(), Some(ST_VerticalJc::Bottom));
        assert_eq!(s.title_pg(), Some(ST_OnOff::from(true)));
        let dg = s.doc_grid().expect("docGrid");
        assert_eq!(dg.grid_type(), Some(ST_DocGrid::Lines));
        assert_eq!(dg.line_pitch().map(|v| v.as_i64()), Some(312));
    }

    #[test]
    fn section_properties_round_trip_transitional() {
        // Verify conformance is preserved through serialising to a different
        // namespace (transitional vs strict).
        let mut props = SectionProperties::new();
        props.set_sect_type(Some(ST_SectionMark::NextPage));
        let mut cols = Columns::new();
        cols.push_col(Column::with_width(ST_TwipsMeasure::twips(9360)));
        props.set_cols(Some(cols));
        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut().push_paragraph(Paragraph::text("hello"));
        doc.body_mut().set_section(Some(props));
        let xml = doc.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "transitional ns missing: {xml}"
        );

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("section round-trip (transitional)")
        });
        let s = doc2.body().section().expect("section");
        assert_eq!(s.sect_type(), Some(ST_SectionMark::NextPage));
        let cols = s.cols().expect("cols");
        assert_eq!(cols.cols().len(), 1);
    }

    // Helper: a single-line border (no colour, no size).
    fn border_single() -> Border {
        Border::single()
    }

    #[test]
    fn run_content_field_and_reference_round_trip_strict() {
        // A paragraph containing:
        //   a page break (w:br type=page)
        //   a field: begin + instrText "NUMPAGES" + separate + pgNum + end
        //   a footnote reference to note id 1
        //   a symbol glyph
        //   a comment reference to comment id 7
        //   a last-rendered page break marker.
        let mut p = Paragraph::new();
        p.push_run(Run::page_break());
        p.push_run(Run::fld_char(FldCharType::Begin));
        p.push_run(Run::instr(" NUMPAGES "));
        let mut sep = FldChar::separate();
        sep.set_dirty(Some(ST_OnOff::from(true)));
        p.push_run(Run::with_content(vec![RunContent::FldChar(sep)]));
        p.push_run(Run::with_content(vec![RunContent::PgNum]));
        p.push_run(Run::fld_char(FldCharType::End));
        p.push_run(Run::footnote_reference(1i64));
        p.push_run(Run::symbol(ST_String::new("Wingdings"), 0x20));
        p.push_run(Run::with_content(vec![RunContent::CommentReference(
            ST_DecimalNumber::from(7),
        )]));
        p.push_run(Run::with_content(vec![RunContent::LastRenderedPageBreak]));
        p.push_run(Run::text(" end."));

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        // Spot-check the XML carries each element.
        assert!(xml.contains("<w:br "), "w:br: {xml}");
        assert!(xml.contains("w:type=\"page\""), "br type: {xml}");
        assert!(xml.contains("<w:fldChar "), "w:fldChar: {xml}");
        assert!(
            xml.contains("w:fldCharType=\"begin\""),
            "fldCharType begin: {xml}"
        );
        assert!(
            xml.contains("w:fldCharType=\"separate\""),
            "fldCharType separate: {xml}"
        );
        assert!(
            xml.contains("w:fldCharType=\"end\""),
            "fldCharType end: {xml}"
        );
        assert!(xml.contains("<w:instrText"), "instrText: {xml}");
        assert!(xml.contains("NUMPAGES"), "instr: {xml}");
        assert!(xml.contains("w:dirty=\"1\""), "dirty: {xml}");
        assert!(xml.contains("<w:pgNum "), "pgNum: {xml}");
        assert!(
            xml.contains("<w:footnoteReference "),
            "footnoteReference: {xml}"
        );
        assert!(xml.contains("w:id=\"1\""), "fn id: {xml}");
        assert!(xml.contains("<w:sym "), "sym: {xml}");
        assert!(xml.contains("w:char=\"0020\""), "sym char: {xml}");
        assert!(xml.contains("w:font=\"Wingdings\""), "sym font: {xml}");
        assert!(
            xml.contains("<w:commentReference "),
            "commentReference: {xml}"
        );
        assert!(xml.contains("w:id=\"7\""), "comment id: {xml}");
        assert!(
            xml.contains("<w:lastRenderedPageBreak "),
            "lastRenderedPageBreak: {xml}"
        );

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("run content strict round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0];
        assert_eq!(parsed.runs().len(), 11);

        match &parsed.runs()[0].content()[0] {
            RunContent::Br(lb) => assert_eq!(lb.t_type(), Some(LineBreakType::Page)),
            other => panic!("expected Br, got {other:?}"),
        }
        match &parsed.runs()[1].content()[0] {
            RunContent::FldChar(fc) => assert_eq!(fc.t_type(), Some(FldCharType::Begin)),
            other => panic!("expected FldChar, got {other:?}"),
        }
        match &parsed.runs()[2].content()[0] {
            RunContent::InstrText(t) => assert_eq!(t.content(), " NUMPAGES "),
            other => panic!("expected InstrText, got {other:?}"),
        }
        match &parsed.runs()[3].content()[0] {
            RunContent::FldChar(fc) => {
                assert_eq!(fc.t_type(), Some(FldCharType::Separate));
                assert_eq!(fc.dirty(), Some(ST_OnOff::from(true)));
            }
            other => panic!("expected FldChar, got {other:?}"),
        }
        match &parsed.runs()[4].content()[0] {
            RunContent::PgNum => {}
            other => panic!("expected PgNum, got {other:?}"),
        }
        match &parsed.runs()[5].content()[0] {
            RunContent::FldChar(fc) => assert_eq!(fc.t_type(), Some(FldCharType::End)),
            other => panic!("expected FldChar, got {other:?}"),
        }
        match &parsed.runs()[6].content()[0] {
            RunContent::FootnoteReference(r) => assert_eq!(r.t_id().as_i64(), 1),
            other => panic!("expected FootnoteReference, got {other:?}"),
        }
        match &parsed.runs()[7].content()[0] {
            RunContent::Symbol(s) => {
                assert_eq!(s.t_char().map(|c| c.format()), Some("0020"));
                assert_eq!(s.t_font().map(|f| f.format()), Some("Wingdings"));
            }
            other => panic!("expected Symbol, got {other:?}"),
        }
        match &parsed.runs()[8].content()[0] {
            RunContent::CommentReference(id) => assert_eq!(id.as_i64(), 7),
            other => panic!("expected CommentReference, got {other:?}"),
        }
        match &parsed.runs()[9].content()[0] {
            RunContent::LastRenderedPageBreak => {}
            other => panic!("expected LastRenderedPageBreak, got {other:?}"),
        }
        match &parsed.runs()[10].content()[0] {
            RunContent::Text(t) => assert_eq!(t.content(), " end."),
            other => panic!("expected Text, got {other:?}"),
        }
    }

    #[test]
    fn endnote_reference_round_trip_transitional() {
        let mut p = Paragraph::new();
        p.push_run(Run::text("see note"));
        p.push_run(Run::with_content(vec![RunContent::EndnoteReference(
            FootnoteEndnoteReference::new(42i64),
        )]));
        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();
        assert!(
            xml.contains("<w:endnoteReference "),
            "endnoteReference: {xml}"
        );
        assert!(xml.contains("w:id=\"42\""), "endnote id: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("endnote round-trip (transitional)")
        });
        match &doc2.body().paragraphs()[0].runs()[1].content()[0] {
            RunContent::EndnoteReference(r) => assert_eq!(r.t_id().as_i64(), 42),
            other => panic!("expected EndnoteReference, got {other:?}"),
        }
    }

    #[test]
    fn run_content_del_and_content_part_round_trip_strict() {
        // A paragraph with:
        //   delText   (tracked deletion of a word)
        //   delInstrText (tracked deletion of field instruction text)
        //   contentPart r:id="rId9"
        //   trailing text
        let mut p = Paragraph::new();
        p.push_run(Run::del_text("was"));
        p.push_run(Run::del_instr(" PAGE "));
        p.push_run(Run::content_part("rId9".to_string()));
        p.push_run(Run::text(" kept."));

        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(xml.contains("<w:delText"), "delText: {xml}");
        assert!(xml.contains(">was</w:delText>"), "delText content: {xml}");
        assert!(xml.contains("<w:delInstrText"), "delInstrText: {xml}");
        assert!(xml.contains("PAGE"), "delInstrText content: {xml}");
        assert!(xml.contains("<w:contentPart "), "contentPart: {xml}");
        assert!(xml.contains("r:id=\"rId9\""), "contentPart r:id: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("del/contentPart strict round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0];
        assert_eq!(parsed.runs().len(), 4);
        match &parsed.runs()[0].content()[0] {
            RunContent::DelText(t) => assert_eq!(t.content(), "was"),
            other => panic!("expected DelText, got {other:?}"),
        }
        match &parsed.runs()[1].content()[0] {
            RunContent::DelInstrText(t) => assert_eq!(t.content(), " PAGE "),
            other => panic!("expected DelInstrText, got {other:?}"),
        }
        match &parsed.runs()[2].content()[0] {
            RunContent::ContentPart(rid) => assert_eq!(rid.format(), "rId9"),
            other => panic!("expected ContentPart, got {other:?}"),
        }
        match &parsed.runs()[3].content()[0] {
            RunContent::Text(t) => assert_eq!(t.content(), " kept."),
            other => panic!("expected Text, got {other:?}"),
        }
    }

    #[test]
    fn run_content_del_and_content_part_round_trip_transitional() {
        // Transitional r-namespace (schemas.openxmlformats.org/.../2006/relationships).
        let mut p = Paragraph::new();
        p.push_run(Run::del_text("gone"));
        p.push_run(Run::content_part("rId7".to_string()));
        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(
            xml.contains(
                "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\""
            ),
            "transitional r ns: {xml}"
        );
        assert!(xml.contains("r:id=\"rId7\""), "contentPart r:id: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("transitional del/contentPart round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0];
        assert_eq!(parsed.runs().len(), 2);
        match &parsed.runs()[0].content()[0] {
            RunContent::DelText(t) => assert_eq!(t.content(), "gone"),
            other => panic!("expected DelText, got {other:?}"),
        }
        match &parsed.runs()[1].content()[0] {
            RunContent::ContentPart(rid) => assert_eq!(rid.format(), "rId7"),
            other => panic!("expected ContentPart, got {other:?}"),
        }
    }

    #[test]
    fn run_content_ptab_round_trip_strict() {
        let mut p = Paragraph::new();
        p.push_run(Run::text("before"));
        p.push_run(Run::ptab(
            PTabAlignment::Right,
            PTabRelativeTo::Margin,
            PTabLeader::MiddleDot,
        ));
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(xml.contains("<w:ptab "), "w:ptab: {xml}");
        assert!(
            xml.contains("w:alignment=\"right\""),
            "ptab alignment: {xml}"
        );
        assert!(
            xml.contains("w:relativeTo=\"margin\""),
            "ptab relativeTo: {xml}"
        );
        assert!(xml.contains("w:leader=\"middleDot\""), "ptab leader: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("ptab strict round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0];
        assert_eq!(parsed.runs().len(), 2);
        match &parsed.runs()[1].content()[0] {
            RunContent::PTab(pt) => {
                assert_eq!(pt.alignment(), PTabAlignment::Right);
                assert_eq!(pt.relative_to(), PTabRelativeTo::Margin);
                assert_eq!(pt.leader(), PTabLeader::MiddleDot);
            }
            other => panic!("expected PTab, got {other:?}"),
        }
    }

    #[test]
    fn ptab_setters_and_getters() {
        let mut pt = PTab::new(PTabAlignment::Left, PTabRelativeTo::Indent, PTabLeader::Dot);
        assert_eq!(pt.alignment(), PTabAlignment::Left);
        assert_eq!(pt.relative_to(), PTabRelativeTo::Indent);
        assert_eq!(pt.leader(), PTabLeader::Dot);
        pt.set_alignment(PTabAlignment::Center);
        pt.set_relative_to(PTabRelativeTo::Margin);
        pt.set_leader(PTabLeader::None);
        assert_eq!(pt.alignment(), PTabAlignment::Center);
        assert_eq!(pt.relative_to(), PTabRelativeTo::Margin);
        assert_eq!(pt.leader(), PTabLeader::None);
    }

    #[test]
    fn ptab_simple_types_round_trip() {
        for (v, s) in [
            (PTabAlignment::Left, "left"),
            (PTabAlignment::Center, "center"),
            (PTabAlignment::Right, "right"),
        ] {
            let parsed = PTabAlignment::parse(s).expect("parse");
            assert_eq!(parsed, v);
            assert_eq!(parsed.as_str(), s);
        }
        for (v, s) in [
            (PTabRelativeTo::Margin, "margin"),
            (PTabRelativeTo::Indent, "indent"),
        ] {
            let parsed = PTabRelativeTo::parse(s).expect("parse");
            assert_eq!(parsed, v);
            assert_eq!(parsed.as_str(), s);
        }
        for (v, s) in [
            (PTabLeader::None, "none"),
            (PTabLeader::Dot, "dot"),
            (PTabLeader::Hyphen, "hyphen"),
            (PTabLeader::Underscore, "underscore"),
            (PTabLeader::MiddleDot, "middleDot"),
        ] {
            let parsed = PTabLeader::parse(s).expect("parse");
            assert_eq!(parsed, v);
            assert_eq!(parsed.as_str(), s);
        }
    }

    #[test]
    fn ptab_simple_types_reject_invalid() {
        for s in ["bogus", "", "LEFT", "star"] {
            assert!(
                PTabAlignment::parse(s).is_err(),
                "alignment should reject {s}"
            );
            assert!(
                PTabRelativeTo::parse(s).is_err(),
                "relativeTo should reject {s}"
            );
            assert!(PTabLeader::parse(s).is_err(), "leader should reject {s}");
        }
    }

    #[test]
    fn object_object_embed_round_trip_strict() {
        let mut p = Paragraph::new();
        p.push_run(Run::text("before"));
        let mut embed = ObjectEmbed::new("rId2".to_string());
        embed.set_draw_aspect(Some(ObjectDrawAspect::Content));
        embed.set_prog_id(Some("Excel.Sheet".to_string()));
        embed.set_shape_id(Some("shape1".to_string()));
        embed.set_field_codes(Some("F1;F2".to_string()));
        let mut obj = Object::with_child(ObjectChild::ObjectEmbed(embed));
        obj.set_dxa_orig(Some(ST_TwipsMeasure::twips(7200)));
        obj.set_dya_orig(Some(ST_TwipsMeasure::twips(3600)));
        p.push_run(Run::object(obj));
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(xml.contains("<w:object "), "w:object: {xml}");
        assert!(xml.contains("w:dxaOrig=\"7200\""), "dxaOrig: {xml}");
        assert!(xml.contains("w:dyaOrig=\"3600\""), "dyaOrig: {xml}");
        assert!(xml.contains("<w:objectEmbed "), "objectEmbed: {xml}");
        assert!(
            xml.contains("w:drawAspect=\"content\""),
            "drawAspect: {xml}"
        );
        assert!(xml.contains("w:progId=\"Excel.Sheet\""), "progId: {xml}");
        assert!(xml.contains("w:shapeId=\"shape1\""), "shapeId: {xml}");
        assert!(xml.contains("w:fieldCodes=\"F1;F2\""), "fieldCodes: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("object-embed strict round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0];
        assert_eq!(parsed.runs().len(), 2);
        match &parsed.runs()[1].content()[0] {
            RunContent::Object(o) => {
                assert_eq!(o.dxa_orig().map(|v| v.format()), Some("7200"));
                assert_eq!(o.dya_orig().map(|v| v.format()), Some("3600"));
                match o.child() {
                    Some(ObjectChild::ObjectEmbed(em)) => {
                        assert_eq!(em.draw_aspect(), Some(ObjectDrawAspect::Content));
                        assert_eq!(em.rid().format(), "rId2");
                        assert_eq!(em.prog_id().map(|v| v.format()), Some("Excel.Sheet"));
                        assert_eq!(em.shape_id().map(|v| v.format()), Some("shape1"));
                        assert_eq!(em.field_codes().map(|v| v.format()), Some("F1;F2"));
                    }
                    other => panic!("expected ObjectEmbed, got {other:?}"),
                }
            }
            other => panic!("expected Object, got {other:?}"),
        }
    }

    #[test]
    fn object_object_link_round_trip_strict() {
        let mut embed = ObjectEmbed::new("rId1".to_string());
        embed.set_draw_aspect(Some(ObjectDrawAspect::Icon));
        let mut link = ObjectLink::new(embed, ObjectUpdateMode::Always);
        link.set_locked_field(Some(ST_OnOff::from(true)));
        let obj = Object::with_child(ObjectChild::ObjectLink(link));
        let mut p = Paragraph::new();
        p.push_run(Run::object(obj));
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(xml.contains("<w:objectLink "), "objectLink: {xml}");
        assert!(xml.contains("w:updateMode=\"always\""), "updateMode: {xml}");
        assert!(xml.contains("w:lockedField=\"1\""), "lockedField: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("object-link strict round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0];
        match &parsed.runs()[0].content()[0] {
            RunContent::Object(o) => match o.child() {
                Some(ObjectChild::ObjectLink(l)) => {
                    assert_eq!(l.update_mode(), ObjectUpdateMode::Always);
                    assert_eq!(l.locked_field(), Some(ST_OnOff::from(true)));
                    assert_eq!(l.embed().rid().format(), "rId1");
                    assert_eq!(l.embed().draw_aspect(), Some(ObjectDrawAspect::Icon));
                }
                other => panic!("expected ObjectLink, got {other:?}"),
            },
            other => panic!("expected Object, got {other:?}"),
        }
    }

    #[test]
    fn object_control_round_trip_strict() {
        let mut control = Control::new();
        control.set_name(Some("button".to_string()));
        control.set_shape_id(Some("shape1".to_string()));
        control.set_rid(Some("rId3".to_string()));
        let obj = Object::with_child(ObjectChild::Control(control));
        let mut p = Paragraph::new();
        p.push_run(Run::object(obj));
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(xml.contains("<w:control "), "control: {xml}");
        assert!(xml.contains("w:name=\"button\""), "name: {xml}");
        assert!(xml.contains("w:shapeid=\"shape1\""), "shapeid: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("object-control strict round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0];
        match &parsed.runs()[0].content()[0] {
            RunContent::Object(o) => match o.child() {
                Some(ObjectChild::Control(c)) => {
                    assert_eq!(c.name().map(|v| v.format()), Some("button"));
                    assert_eq!(c.shape_id().map(|v| v.format()), Some("shape1"));
                    assert_eq!(c.rid().map(|v| v.format()), Some("rId3"));
                }
                other => panic!("expected Control, got {other:?}"),
            },
            other => panic!("expected Object, got {other:?}"),
        }
    }

    #[test]
    fn object_movie_round_trip_strict() {
        let obj = Object::with_child(ObjectChild::Movie("rId9".to_string().into()));
        let mut p = Paragraph::new();
        p.push_run(Run::object(obj));
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(xml.contains("<w:movie "), "movie: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict)
                .expect("object-movie strict round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0];
        match &parsed.runs()[0].content()[0] {
            RunContent::Object(o) => match o.child() {
                Some(ObjectChild::Movie(rid)) => {
                    assert_eq!(rid.format(), "rId9");
                }
                other => panic!("expected Movie, got {other:?}"),
            },
            other => panic!("expected Object, got {other:?}"),
        }
    }

    #[test]
    fn object_simple_types_round_trip() {
        assert_eq!(
            ObjectDrawAspect::parse("content").unwrap(),
            ObjectDrawAspect::Content
        );
        assert_eq!(
            ObjectDrawAspect::parse("icon").unwrap(),
            ObjectDrawAspect::Icon
        );
        assert_eq!(ObjectDrawAspect::Content.as_str(), "content");
        assert_eq!(ObjectDrawAspect::Icon.as_str(), "icon");
        assert!(ObjectDrawAspect::parse("bogus").is_err());
        assert!(ObjectDrawAspect::parse("").is_err());

        assert_eq!(
            ObjectUpdateMode::parse("always").unwrap(),
            ObjectUpdateMode::Always
        );
        assert_eq!(
            ObjectUpdateMode::parse("onCall").unwrap(),
            ObjectUpdateMode::OnCall
        );
        assert_eq!(ObjectUpdateMode::Always.as_str(), "always");
        assert_eq!(ObjectUpdateMode::OnCall.as_str(), "onCall");
        assert!(ObjectUpdateMode::parse("bogus").is_err());
        assert!(ObjectUpdateMode::parse("").is_err());
    }

    fn test_picture_fragment(cx: u64, cy: u64) -> crate::ooxml::drawingml::Fragment {
        use crate::ooxml::drawingml;
        drawingml::Fragment::new(format!(
            "<dpct:pic \
             xmlns:dpct=\"http://purl.oclc.org/ooxml/drawingml/picture\" \
             xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\" \
             xmlns:r=\"http://purl.oclc.org/ooxml/officeDocument/relationships\"> \
             <dpct:nvPicPr> \
             <a:cNvPr id=\"2\" name=\"pic\"/> <a:cNvPicPr/> </dpct:nvPicPr> \
             <a:blipFill><a:blip r:embed=\"rId9\"/></a:blipFill> \
             <a:spPr> <a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm> \
             <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom> </a:spPr> \
             </dpct:pic>"
        ))
    }

    #[test]
    fn run_drawing_inline_round_trip_strict() {
        // A `w:drawing` wrapping a `wp:inline` picture (`dpct:pic`), built
        // through the public API, round-tripped losslessly.
        use crate::ooxml::drawingml;

        let pic = test_picture_fragment(100, 100);
        let graphic = drawingml::Graphic::new("http://purl.oclc.org/ooxml/drawingml/picture", pic);
        let mut doc_pr = drawingml::NonVisualDrawingProps::new(1, "doc");
        doc_pr.set_descr(Some("a pic"));
        let inline = drawingml::Inline::new(100, 100, doc_pr, graphic);
        let drawing = drawingml::Drawing::with_shape(drawingml::DrawingShape::Inline(inline));

        let mut p = Paragraph::new();
        p.push_run(Run::drawing(drawing));
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();
        assert!(xml.contains("<w:drawing"), "w:drawing missing: {xml}");
        assert!(xml.contains("wp:inline"), "wp:inline missing: {xml}");
        assert!(xml.contains("dpct:pic"), "dpct:pic missing: {xml}");
        assert!(xml.contains(r#"r:embed="rId9""#), "r:embed missing: {xml}");
        // The docPr metadata must be on the wp:docPr element.
        assert!(xml.contains("wp:docPr"), "wp:docPr missing: {xml}");
        assert!(xml.contains(r#"name="doc""#), "docPr name missing: {xml}");
        assert!(
            xml.contains(r#"descr="a pic""#),
            "docPr descr missing: {xml}"
        );

        // Round-trip: re-parse (schema-validated) and compare the shape.
        super::super::with_large_stack(move || {
            let doc2 = Document::from_xml(&xml, ConformanceClass::Strict)
                .expect("strict round-trip of w:drawing");
            assert_eq!(doc2, doc, "drawing round-trip mismatch");
        });
    }

    #[test]
    fn run_drawing_anchor_round_trip_strict() {
        // An anchored (floating) shape with an explicit position and wrap.
        use crate::ooxml::drawingml;

        let pic = test_picture_fragment(200, 200);
        let graphic = drawingml::Graphic::new("http://purl.oclc.org/ooxml/drawingml/picture", pic);
        let doc_pr = drawingml::NonVisualDrawingProps::new(1, "anchor");
        let mut anchor = drawingml::Anchor::new(200, 200, doc_pr, graphic);
        anchor.set_behind_doc(true);
        anchor.set_allow_overlap(true);

        let drawing = drawingml::Drawing::with_shape(drawingml::DrawingShape::Anchor(anchor));
        let mut p = Paragraph::new();
        p.push_run(Run::drawing(drawing));
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(xml.contains("wp:anchor"), "wp:anchor missing: {xml}");
        assert!(xml.contains("positionH"), "positionH missing: {xml}");
        assert!(xml.contains("positionV"), "positionV missing: {xml}");
        assert!(xml.contains("wrapSquare"), "wrapSquare missing: {xml}");
        assert!(
            xml.contains(r#"behindDoc="1""#) || xml.contains(r#"behindDoc="true""#),
            "behindDoc missing: {xml}"
        );

        super::super::with_large_stack(move || {
            let doc2 = Document::from_xml(&xml, ConformanceClass::Strict)
                .expect("strict round-trip of wp:anchor");
            assert_eq!(doc2, doc, "anchor round-trip mismatch");
        });
    }

    fn ruby_pr_full() -> RubyPr {
        let mut pr = RubyPr::new(
            RubyAlign::Center,
            "12".to_string(),
            "4".to_string(),
            "18".to_string(),
            "ja-JP".to_string(),
        );
        pr.set_dirty(Some(ST_OnOff::from(true)));
        pr
    }

    #[test]
    fn run_ruby_round_trip_strict() {
        let mut p = Paragraph::new();
        p.push_run(Run::text("before"));
        let ruby = Ruby::new(
            ruby_pr_full(),
            vec![Run::text("すーとーる")],
            vec![Run::text("sutor"), Run::text("u")],
        );
        p.push_run(Run::ruby(ruby));
        let mut doc = Document::with_conformance(ConformanceClass::Strict);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(xml.contains("<w:ruby"), "w:ruby: {xml}");
        assert!(xml.contains("<w:rubyPr"), "rubyPr: {xml}");
        assert!(xml.contains("<w:rubyAlign"), "rubyAlign: {xml}");
        assert!(xml.contains("w:val=\"center\""), "rubyAlign val: {xml}");
        assert!(xml.contains("<w:hps"), "hps: {xml}");
        assert!(xml.contains("<w:lid"), "lid: {xml}");
        assert!(xml.contains("<w:dirty"), "dirty: {xml}");
        assert!(xml.contains("<w:rt"), "rt: {xml}");
        assert!(xml.contains("<w:rubyBase"), "rubyBase: {xml}");

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("ruby strict round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0];
        assert_eq!(parsed.runs().len(), 2);
        match &parsed.runs()[1].content()[0] {
            RunContent::RB(r) => {
                let pr = r.properties();
                assert_eq!(pr.ruby_align(), RubyAlign::Center);
                assert_eq!(pr.hps().format(), "12");
                assert_eq!(pr.hps_raise().format(), "4");
                assert_eq!(pr.hps_base_text().format(), "18");
                assert_eq!(pr.lid().format(), "ja-JP");
                assert_eq!(pr.dirty(), Some(ST_OnOff::from(true)));
                assert_eq!(r.ruby_text().len(), 1);
                assert_eq!(r.ruby_base().len(), 2);
            }
            other => panic!("expected RB, got {other:?}"),
        }
    }

    #[test]
    fn run_ruby_round_trip_transitional() {
        let ruby = Ruby::new(
            RubyPr::new(
                RubyAlign::DistributeLetter,
                "21".to_string(),
                "2".to_string(),
                "15".to_string(),
                "ar".to_string(),
            ),
            vec![Run::text("بَيِّنَة")],
            vec![Run::text("bayanah")],
        );
        let mut p = Paragraph::new();
        p.push_run(Run::ruby(ruby));
        let mut doc = Document::with_conformance(ConformanceClass::Transitional);
        doc.body_mut().push_paragraph(p);
        let xml = doc.to_xml();

        assert!(xml.contains("<w:ruby"), "w:ruby: {xml}");
        assert!(
            xml.contains("schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "transitional ns: {xml}"
        );

        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("ruby transitional round-trip")
        });
        let parsed = &doc2.body().paragraphs()[0];
        match &parsed.runs()[0].content()[0] {
            RunContent::RB(r) => {
                assert_eq!(r.properties().ruby_align(), RubyAlign::DistributeLetter);
                assert_eq!(r.properties().hps().format(), "21");
                assert_eq!(r.properties().dirty(), None);
                assert_eq!(r.ruby_text().len(), 1);
                assert_eq!(r.ruby_base().len(), 1);
            }
            other => panic!("expected RB, got {other:?}"),
        }
    }

    #[test]
    fn ruby_align_round_trip() {
        for v in [
            RubyAlign::Center,
            RubyAlign::DistributeLetter,
            RubyAlign::DistributeSpace,
            RubyAlign::Left,
            RubyAlign::Right,
            RubyAlign::RightVertical,
        ] {
            assert_eq!(RubyAlign::parse(v.as_str()).unwrap(), v);
        }
        for s in ["bogus", "", "Center", "distributeletter", "rightvertical"] {
            assert!(RubyAlign::parse(s).is_err(), "should reject {s}");
        }
    }

    #[test]
    fn ruby_pr_requires_lid() {
        // rubyBase and rt are present (both empty) but lid is missing; the
        // RNC schema (or our explicit check) should reject this.
        let xml = concat!(
            "<w:document xmlns:w=\"http://purl.oclc.org/ooxml/wordprocessingml/main\">",
            "<w:body><w:p><w:r><w:ruby><w:rubyPr>",
            "<w:rubyAlign w:val=\"center\"/><w:hps w:val=\"12\"/>",
            "<w:hpsRaise w:val=\"4\"/><w:hpsBaseText w:val=\"18\"/>",
            "</w:rubyPr><w:rt/><w:rubyBase/></w:ruby>",
            "</w:r></w:p></w:body></w:document>"
        );
        super::super::with_large_stack(move || {
            assert!(
                Document::from_xml(xml, ConformanceClass::Strict).is_err(),
                "missing w:lid should be rejected"
            );
        });
    }

    #[test]
    fn styles_round_trip_strict() {
        use crate::ooxml::{ST_DecimalNumber, ST_String, ST_StyleType};

        let mut styles = Styles::new();

        // Document defaults: a run-properties default with bold.
        let mut r_pr = RunProperties::new();
        r_pr.set_bold(Some(true));
        let mut dd = DocDefaults::new();
        dd.set_r_pr_default(Some(r_pr));
        styles.set_doc_defaults(Some(dd));

        // Latent styles with one exception.
        let mut ls = LatentStyles::new();
        ls.set_count(Some(ST_DecimalNumber::parse("1").unwrap()));
        ls.set_def_q_format(Some(true));
        let mut e = LsdException::new();
        e.set_name(Some(ST_String::new("heading 1")));
        e.set_q_format(Some(true));
        ls.push_lsd_exception(e);
        styles.set_latent_styles(Some(ls));

        // A paragraph style with name, basedOn, next, link, uiPriority, rsid,
        // and pPr/rPr.
        let mut s = Style::with_identity(ST_StyleType::Paragraph, "MyStyle");
        s.set_name(Some(ST_String::new("My Style")));
        s.set_based_on(Some(ST_String::new("Normal")));
        s.set_next(Some(ST_String::new("NextStyle")));
        s.set_link(Some(ST_String::new("MyCharStyle")));
        s.set_ui_priority(Some(ST_DecimalNumber::parse("7").unwrap()));
        s.set_default(Some(true));
        s.set_custom_style(Some(false));
        s.set_q_format(Some(true));
        {
            let mut p_pr = ParagraphProperties::new();
            p_pr.set_p_style(Some(ST_String::new("Normal")));
            s.set_p_pr(Some(p_pr));
        }
        {
            let mut r_pr = RunProperties::new();
            r_pr.set_bold(Some(true));
            s.set_r_pr(Some(r_pr));
        }
        styles.push_style(s);

        // A table style with a conditional tblStylePr override.
        let mut ts = Style::with_identity(ST_StyleType::Table, "MyTable");
        ts.set_name(Some(ST_String::new("My Table")));
        let mut tsp = TableStyleProperties::new();
        tsp.set_t_type(Some(ST_TblStyleOverrideType::FirstRow));
        let mut r_pr = RunProperties::new();
        r_pr.set_bold(Some(true));
        tsp.set_r_pr(Some(r_pr));
        ts.push_tbl_style_pr(tsp);
        styles.push_style(ts);

        let xml = styles.to_xml();
        assert!(xml.contains("w:docDefaults"), "{xml}");
        assert!(xml.contains("w:latentStyles"), "{xml}");
        assert!(xml.contains("w:lsdException"), "{xml}");
        assert!(xml.contains("w:styleId=\"MyStyle\""), "{xml}");
        assert!(xml.contains("w:styleId=\"MyTable\""), "{xml}");
        assert!(xml.contains("w:tblStylePr"), "{xml}");

        let xml2 = xml.clone();
        let styles2 = super::super::with_large_stack(move || {
            Styles::from_xml(&xml2, ConformanceClass::Strict).expect("styles round-trip")
        });
        assert_eq!(styles2.styles().len(), 2);
        let my = styles2.style_by_id("MyStyle").expect("MyStyle");
        assert_eq!(my.t_type(), Some(ST_StyleType::Paragraph));
        assert_eq!(my.style_id(), Some("MyStyle"));
        assert_eq!(my.name().map(|s| s.format()), Some("My Style"));
        assert_eq!(my.based_on().map(|s| s.format()), Some("Normal"));
        assert_eq!(my.next().map(|s| s.format()), Some("NextStyle"));
        assert_eq!(my.link().map(|s| s.format()), Some("MyCharStyle"));
        assert_eq!(
            my.ui_priority().map(|v| v.as_i64()),
            Some(ST_DecimalNumber::parse("7").unwrap().as_i64())
        );
        assert_eq!(my.default(), Some(true));
        assert_eq!(my.custom_style(), Some(false));
        assert!(my.p_pr().is_some());
        assert!(my.r_pr().is_some());
        let tbl = styles2.style_by_id("MyTable").expect("MyTable");
        assert_eq!(tbl.t_type(), Some(ST_StyleType::Table));
        assert_eq!(tbl.tbl_style_pr.len(), 1);
        assert_eq!(
            tbl.tbl_style_pr[0].t_type(),
            Some(ST_TblStyleOverrideType::FirstRow)
        );
        let dd = styles2.doc_defaults().expect("docDefaults");
        assert!(dd.r_pr_default().is_some());
        let ls = styles2.latent_styles().expect("latentStyles");
        assert_eq!(ls.lsd_exceptions().len(), 1);
        assert_eq!(
            ls.lsd_exceptions()[0].name().map(|s| s.format()),
            Some("heading 1")
        );
    }

    #[test]
    fn styles_round_trip_transitional() {
        use crate::ooxml::{ST_String, ST_StyleType};

        let mut styles = Styles::with_conformance(ConformanceClass::Transitional);
        let mut s = Style::with_identity(ST_StyleType::Character, "Emphasis");
        s.set_name(Some(ST_String::new("Emphasis")));
        styles.push_style(s);

        let xml = styles.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "transitional styles xml should use the 2006 namespace, got: {xml}"
        );
        let xml2 = xml.clone();
        let styles2 = super::super::with_large_stack(move || {
            Styles::from_xml(&xml2, ConformanceClass::Transitional).expect("transitional styles")
        });
        assert_eq!(styles2.styles().len(), 1);
        assert_eq!(styles2.styles()[0].style_id(), Some("Emphasis"));
    }

    #[test]
    fn styles_empty_round_trips() {
        let styles = Styles::new();
        let xml = styles.to_xml();
        let xml2 = xml.clone();
        let styles2 = super::super::with_large_stack(move || {
            Styles::from_xml(&xml2, ConformanceClass::Strict).expect("empty styles round-trip")
        });
        assert_eq!(styles2.styles().len(), 0);
        assert!(styles2.doc_defaults().is_none());
        assert!(styles2.latent_styles().is_none());
    }

    #[test]
    fn styles_strict_rejects_transitional_namespace() {
        use crate::ooxml::{ST_String, ST_StyleType};

        let mut transitional = Styles::with_conformance(ConformanceClass::Transitional);
        let mut s = Style::with_identity(ST_StyleType::Paragraph, "X");
        s.set_name(Some(ST_String::new("X")));
        transitional.push_style(s);
        let xml = transitional.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "{xml}"
        );
        let xml2 = xml.clone();
        let err = super::super::with_large_stack(move || {
            Styles::from_xml(&xml2, ConformanceClass::Strict).is_err()
        });
        assert!(err, "transitional styles must not validate as strict");
    }

    #[test]
    fn numbering_round_trip_strict() {
        use crate::ooxml::{
            ST_DecimalNumber, ST_LevelSuffix, ST_MultiLevelType, ST_NumberFormat, ST_String,
        };

        // A picture-bullet definition (strict: w:drawing child only).
        let mut npb = NumPicBullet::with_id(ST_DecimalNumber::parse("1").unwrap());
        {
            let graphic = crate::ooxml::drawingml::Graphic::new(
                "http://purl.oclc.org/ooxml/drawingml/picture",
                test_picture_fragment(50, 50),
            );
            let doc_pr = crate::ooxml::drawingml::NonVisualDrawingProps::new(1, "bullet");
            let inline = crate::ooxml::drawingml::Inline::new(50, 50, doc_pr, graphic);
            let drawing = crate::ooxml::drawingml::Drawing::with_shape(
                crate::ooxml::drawingml::DrawingShape::Inline(inline),
            );
            npb.set_drawing(Some(drawing));
        }

        // An abstract numbering definition with two levels.
        let mut an = AbstractNum::with_id(ST_DecimalNumber::parse("7").unwrap());
        an.set_nsid(Some(ST_LongHexNumber::parse("00A30B4E").unwrap()));
        an.set_multi_level_type(Some(ST_MultiLevelType::MultiLevel));
        an.set_name(Some(ST_String::new("My Numbering")));
        {
            let mut lvl = Lvl::with_ilvl(ST_DecimalNumber::parse("0").unwrap());
            lvl.set_start(Some(ST_DecimalNumber::parse("1").unwrap()));
            lvl.set_num_fmt(Some(NumFmt::with_val(ST_NumberFormat::UPPER_ROMAN)));
            lvl.set_lvl_text(Some(LevelText::with_val(ST_String::new("%1."))));
            lvl.set_suff(Some(ST_LevelSuffix::Tab));
            an.push_lvl(lvl);
            let mut lvl = Lvl::with_ilvl(ST_DecimalNumber::parse("1").unwrap());
            lvl.set_start(Some(ST_DecimalNumber::parse("1").unwrap()));
            lvl.set_num_fmt(Some(NumFmt::with_val(ST_NumberFormat::LOWER_LETTER)));
            lvl.set_lvl_text(Some(LevelText::with_val(ST_String::new("(%1)"))));
            an.push_lvl(lvl);
        }

        // A concrete numbering definition referencing the abstract numbering,
        // with one level override.
        let mut n = Num::with_id(ST_DecimalNumber::parse("1").unwrap());
        n.set_abstract_num_id(Some(ST_DecimalNumber::parse("7").unwrap()));
        {
            let mut nl = NumLvl::with_ilvl(ST_DecimalNumber::parse("0").unwrap());
            nl.set_start_override(Some(ST_DecimalNumber::parse("5").unwrap()));
            n.push_lvl_override(nl);
        }

        let mut numbering = Numbering::new();
        numbering.set_num_id_mac_at_cleanup(Some(ST_DecimalNumber::parse("100").unwrap()));
        numbering.push_num_pic_bullet(npb);
        numbering.push_abstract_num(an);
        numbering.push_num(n);

        let xml = numbering.to_xml();
        assert!(xml.contains("w:numPicBullet"), "{xml}");
        assert!(xml.contains(r#"w:numPicBulletId="1""#), "{xml}");
        assert!(xml.contains("w:abstractNum"), "{xml}");
        assert!(xml.contains(r#"w:abstractNumId="7""#), "{xml}");
        assert!(xml.contains("w:lvl"), "{xml}");
        assert!(xml.contains(r#"w:ilvl="0""#), "{xml}");
        assert!(xml.contains(r#"w:ilvl="1""#), "{xml}");
        assert!(xml.contains("w:numFmt"), "{xml}");
        assert!(xml.contains(r#"w:val="upperRoman""#), "{xml}");
        assert!(xml.contains("w:lvlText"), "{xml}");
        assert!(xml.contains(r#"w:val="(%1)""#), "{xml}");
        assert!(xml.contains("w:num"), "{xml}");
        assert!(xml.contains(r#"w:numId="1""#), "{xml}");
        assert!(xml.contains("w:lvlOverride"), "{xml}");
        assert!(xml.contains("w:startOverride"), "{xml}");
        assert!(xml.contains("w:numIdMacAtCleanup"), "{xml}");

        let xml2 = xml.clone();
        let numbering2 = super::super::with_large_stack(move || {
            Numbering::from_xml(&xml2, ConformanceClass::Strict).expect("numbering round-trip")
        });
        assert_eq!(numbering2.num_pic_bullets().len(), 1);
        assert_eq!(
            numbering2.num_pic_bullets()[0]
                .num_pic_bullet_id()
                .map(|v| v.as_i64()),
            Some(1)
        );
        assert!(numbering2.num_pic_bullets()[0].drawing().is_some());
        assert_eq!(numbering2.abstract_nums().len(), 1);
        let an2 = numbering2.abstract_num_by_id(7).expect("abstractNum 7");
        assert_eq!(
            an2.abstract_num_id().map(|v| v.as_i64()),
            Some(ST_DecimalNumber::parse("7").unwrap().as_i64())
        );
        assert_eq!(an2.multi_level_type(), Some(ST_MultiLevelType::MultiLevel));
        assert_eq!(an2.name().map(|s| s.format()), Some("My Numbering"));
        assert_eq!(an2.lvl().len(), 2);
        assert_eq!(an2.lvl()[0].ilvl().map(|v| v.as_i64()), Some(0));
        assert_eq!(
            an2.lvl()[0].num_fmt().map(|f| f.val().map(|v| v.format())),
            Some(Some(ST_NumberFormat::UPPER_ROMAN))
        );
        assert_eq!(an2.lvl()[0].suff(), Some(ST_LevelSuffix::Tab));
        assert_eq!(
            an2.lvl()[1].num_fmt().map(|f| f.val().map(|v| v.format())),
            Some(Some(ST_NumberFormat::LOWER_LETTER))
        );
        assert_eq!(
            an2.lvl()[0].lvl_text().map(|t| t.val().map(|s| s.format())),
            Some(Some("%1."))
        );
        assert_eq!(numbering2.nums().len(), 1);
        let n2 = numbering2.num_by_id(1).expect("num 1");
        assert_eq!(n2.num_id().map(|v| v.as_i64()), Some(1));
        assert_eq!(
            n2.abstract_num_id().map(|v| v.as_i64()),
            Some(ST_DecimalNumber::parse("7").unwrap().as_i64())
        );
        assert_eq!(n2.lvl_override().len(), 1);
        assert_eq!(
            n2.lvl_override()[0].start_override().map(|v| v.as_i64()),
            Some(5)
        );
        assert_eq!(
            numbering2.num_id_mac_at_cleanup().map(|v| v.as_i64()),
            Some(100)
        );
    }

    #[test]
    fn numbering_round_trip_transitional() {
        use crate::ooxml::{ST_DecimalNumber, ST_NumberFormat, ST_String};

        let mut an = AbstractNum::with_id(ST_DecimalNumber::parse("1").unwrap());
        {
            let mut lvl = Lvl::with_ilvl(ST_DecimalNumber::parse("0").unwrap());
            lvl.set_num_fmt(Some(NumFmt::with_val(ST_NumberFormat::DECIMAL)));
            lvl.set_lvl_text(Some(LevelText::with_val(ST_String::new("%1."))));
            an.push_lvl(lvl);
        }

        let mut numbering = Numbering::with_conformance(ConformanceClass::Transitional);
        numbering.push_abstract_num(an);

        let xml = numbering.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "transitional numbering xml should use the 2006 namespace, got: {xml}"
        );
        let xml2 = xml.clone();
        let numbering2 = super::super::with_large_stack(move || {
            Numbering::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("transitional numbering round-trip")
        });
        assert_eq!(numbering2.abstract_nums().len(), 1);
        assert_eq!(numbering2.abstract_nums()[0].lvl().len(), 1);
    }

    #[test]
    fn numbering_empty_round_trips() {
        let numbering = Numbering::new();
        let xml = numbering.to_xml();
        let xml2 = xml.clone();
        let numbering2 = super::super::with_large_stack(move || {
            Numbering::from_xml(&xml2, ConformanceClass::Strict)
                .expect("empty numbering round-trip")
        });
        assert_eq!(numbering2.num_pic_bullets().len(), 0);
        assert_eq!(numbering2.abstract_nums().len(), 0);
        assert_eq!(numbering2.nums().len(), 0);
        assert!(numbering2.num_id_mac_at_cleanup().is_none());
    }

    #[test]
    fn numbering_strict_rejects_transitional_namespace() {
        let mut transitional = Numbering::with_conformance(ConformanceClass::Transitional);
        transitional.push_abstract_num(AbstractNum::with_id(ST_DecimalNumber::parse("1").unwrap()));
        let xml = transitional.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "{xml}"
        );
        let xml2 = xml.clone();
        let err = super::super::with_large_stack(move || {
            Numbering::from_xml(&xml2, ConformanceClass::Strict).is_err()
        });
        assert!(err, "transitional numbering must not validate as strict");
    }

    #[test]
    fn numbering_strict_rejects_pict_child() {
        // The transitional schema allows w:pict (a VML picture) in
        // w:numPicBullet, but the strict schema does not, and the model rejects
        // w:pict regardless.
        let xml = "<w:numbering xmlns:w=\"http://purl.oclc.org/ooxml/wordprocessingml/main\"> \
            <w:numPicBullet w:numPicBulletId=\"1\"> \
            <w:pict xmlns:v=\"http://purl.oclc.org/ooxml/vml/main\"/> \
            </w:numPicBullet> \
            </w:numbering>";
        let err = super::super::with_large_stack(move || {
            Numbering::from_xml(xml, ConformanceClass::Strict).is_err()
        });
        assert!(err, "w:pict in w:numPicBullet must be rejected");
    }

    #[test]
    fn footnotes_round_trip_strict() {
        let mut note = FootnoteEndnote::with_id(ST_DecimalNumber::parse("1").unwrap(), vec![]);
        note.push_paragraph(Paragraph::text("The note text."));

        let mut separator = FootnoteEndnote::with_id(ST_DecimalNumber::parse("0").unwrap(), vec![]);
        separator.set_t_type(Some(ST_FtnEdn::Separator));
        separator.push_paragraph(Paragraph::text("separator"));

        let mut footnotes = Footnotes::new();
        footnotes.push_note(separator);
        footnotes.push_note(note);

        let xml = footnotes.to_xml();
        assert!(xml.contains("w:footnotes"), "{xml}");
        assert!(xml.contains("w:footnote"), "{xml}");
        assert!(xml.contains(r#"w:id="1""#), "{xml}");
        assert!(xml.contains(r#"w:type="separator""#), "{xml}");
        assert!(xml.contains("The note text."), "{xml}");

        let xml2 = xml.clone();
        let footnotes2 = super::super::with_large_stack(move || {
            Footnotes::from_xml(&xml2, ConformanceClass::Strict).expect("footnotes round-trip")
        });
        assert_eq!(footnotes2.notes().len(), 2);
        let note2 = footnotes2.note_by_id(1).expect("note 1");
        assert_eq!(note2.id().map(|v| v.as_i64()), Some(1));
        assert_eq!(note2.t_type(), None);
        assert_eq!(note2.blocks().len(), 1);
        let p = note2.blocks()[0]
            .as_paragraph()
            .expect("note block is a paragraph");
        assert_eq!(p.runs().len(), 1);
        match &p.runs()[0].content()[0] {
            RunContent::Text(t) => assert_eq!(t.content(), "The note text."),
            other => panic!("expected Text in note, got {other:?}"),
        }
        let sep2 = footnotes2.note_by_id(0).expect("separator note 0");
        assert_eq!(sep2.t_type(), Some(ST_FtnEdn::Separator));
    }

    #[test]
    fn footnotes_round_trip_transitional() {
        let note = FootnoteEndnote::with_id(ST_DecimalNumber::parse("1").unwrap(), vec![]);
        let mut footnotes = Footnotes::with_conformance(ConformanceClass::Transitional);
        footnotes.push_note(note);

        let xml = footnotes.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "transitional footnotes xml should use the 2006 namespace, got: {xml}"
        );
        let xml2 = xml.clone();
        let footnotes2 = super::super::with_large_stack(move || {
            Footnotes::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("transitional footnotes round-trip")
        });
        assert_eq!(footnotes2.notes().len(), 1);
    }

    #[test]
    fn endnotes_round_trip_strict() {
        let note = FootnoteEndnote::with_id(ST_DecimalNumber::parse("42").unwrap(), vec![]);
        let mut endnotes = Endnotes::new();
        endnotes.push_note(note);

        let xml = endnotes.to_xml();
        assert!(xml.contains("w:endnotes"), "{xml}");
        assert!(xml.contains("w:endnote"), "{xml}");
        assert!(xml.contains(r#"w:id="42""#), "{xml}");

        let xml2 = xml.clone();
        let endnotes2 = super::super::with_large_stack(move || {
            Endnotes::from_xml(&xml2, ConformanceClass::Strict).expect("endnotes round-trip")
        });
        assert_eq!(endnotes2.notes().len(), 1);
        assert_eq!(
            endnotes2.note_by_id(42).unwrap().id().map(|v| v.as_i64()),
            Some(42)
        );
    }

    #[test]
    fn endnotes_empty_round_trips() {
        let endnotes = Endnotes::new();
        let xml = endnotes.to_xml();
        let xml2 = xml.clone();
        let endnotes2 = super::super::with_large_stack(move || {
            Endnotes::from_xml(&xml2, ConformanceClass::Strict).expect("empty endnotes round-trip")
        });
        assert_eq!(endnotes2.notes().len(), 0);
    }

    #[test]
    fn footnotes_strict_rejects_transitional_namespace() {
        let mut transitional = Footnotes::with_conformance(ConformanceClass::Transitional);
        transitional.push_note(FootnoteEndnote::with_id(
            ST_DecimalNumber::parse("1").unwrap(),
            vec![],
        ));
        let xml = transitional.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "{xml}"
        );
        let xml2 = xml.clone();
        let err = super::super::with_large_stack(move || {
            Footnotes::from_xml(&xml2, ConformanceClass::Strict).is_err()
        });
        assert!(err, "transitional footnotes must not validate as strict");
    }

    #[test]
    fn settings_round_trip_strict() {
        use crate::ooxml::{
            ST_CaptionPos, ST_CharacterSpacing, ST_DecimalNumber, ST_DocProtect,
            ST_MeasurementOrPercent, ST_NumberFormat, ST_OnOff, ST_Proof, ST_String, ST_StyleSort,
            ST_TwipsMeasure, ST_View, ST_Zoom,
        };

        let mut zoom = Zoom::new();
        zoom.set_val(Some(ST_Zoom::FullPage));
        zoom.set_percent(Some(ST_MeasurementOrPercent::new("50%")));

        let mut write_protection = WriteProtection::new();
        write_protection.set_recommended(Some(ST_OnOff::parse("1").unwrap()));

        let mut doc_protection = DocumentProtection::new();
        doc_protection.set_edit(Some(ST_DocProtect::ReadOnly));
        doc_protection.set_enforcement(Some(ST_OnOff::parse("0").unwrap()));

        let mut theme_font_lang = ThemeFontLang::new();
        theme_font_lang.set_val(Some(ST_Lang::parse("en-US").unwrap()));

        let mut doc_var = DocVar::new();
        doc_var.set_name(Some(ST_String::new("MyVar")));
        doc_var.set_val(Some(ST_String::new("MyValue")));

        let mut caption = Caption::new();
        caption.set_name(Some(ST_String::new("Figure")));
        caption.set_pos(Some(ST_CaptionPos::parse("above").unwrap()));

        let mut ftn_edn_doc_props = FtnEdnDocProps::new();
        ftn_edn_doc_props.set_num_fmt(Some(ST_NumberFormat::new("decimal")));
        ftn_edn_doc_props.set_num_start(Some(ST_DecimalNumber::parse("3").unwrap()));

        let mut settings = Settings::with_conformance(ConformanceClass::Strict);
        settings.set_view(Some(ST_View::Normal));
        settings.set_zoom(Some(zoom));
        settings.set_write_protection(Some(write_protection));
        settings.set_document_protection(Some(doc_protection));
        settings.set_theme_font_lang(Some(theme_font_lang));
        settings.push_doc_vars(doc_var);
        settings.push_captions(caption);
        settings.set_footnote_pr(Some(ftn_edn_doc_props.clone()));
        settings.set_hide_grammatical_errors(Some(true));
        settings.set_default_tab_stop(Some(ST_TwipsMeasure::twips(720)));
        settings.set_character_spacing_control(Some(ST_CharacterSpacing::CompressPunctuation));
        settings.set_style_pane_sort_method(Some(ST_StyleSort::Name));
        let mut proof_state = ProofState::new();
        proof_state.set_grammar(Some(ST_Proof::Dirty));
        settings.set_proof_state(Some(proof_state));

        let xml = settings.to_xml();
        assert!(xml.contains("w:settings"), "{xml}");
        assert!(xml.contains(r#"w:view w:val="normal""#), "{xml}");
        assert!(xml.contains(r#"w:zoom w:val="fullPage""#), "{xml}");
        assert!(xml.contains(r#"w:defaultTabStop w:val="720""#), "{xml}");
        assert!(xml.contains("w:writeProtection"), "{xml}");
        assert!(xml.contains(r#"w:edit="readOnly""#), "{xml}");
        assert!(
            xml.contains(r#"w:hideGrammaticalErrors w:val="1""#),
            "{xml}"
        );
        assert!(xml.contains(r#"w:name="MyVar""#), "{xml}");
        assert!(xml.contains(r#"w:name="Figure""#), "{xml}");
        assert!(
            xml.contains(r#"w:characterSpacingControl w:val="compressPunctuation""#),
            "{xml}"
        );

        let xml2 = xml.clone();
        let settings2 = super::super::with_large_stack(move || {
            Settings::from_xml(&xml2, ConformanceClass::Strict).expect("settings round-trip")
        });
        assert_eq!(settings2.view(), Some(&ST_View::Normal));
        assert_eq!(
            settings2.zoom().and_then(|z| z.val()),
            Some(&ST_Zoom::FullPage)
        );
        assert_eq!(
            settings2.zoom().and_then(|z| z.percent()),
            Some(&ST_MeasurementOrPercent::new("50%"))
        );
        assert_eq!(
            settings2.write_protection().and_then(|w| w.recommended()),
            Some(&ST_OnOff::parse("1").unwrap())
        );
        assert_eq!(
            settings2.document_protection().and_then(|d| d.edit()),
            Some(&ST_DocProtect::ReadOnly)
        );
        assert_eq!(
            settings2
                .document_protection()
                .and_then(|d| d.enforcement()),
            Some(&ST_OnOff::parse("0").unwrap())
        );
        assert_eq!(
            settings2.theme_font_lang().and_then(|t| t.val()),
            Some(&ST_Lang::parse("en-US").unwrap())
        );
        assert_eq!(settings2.doc_vars().len(), 1);
        assert_eq!(
            settings2.doc_vars()[0].name().map(|s| s.format()),
            Some("MyVar")
        );
        assert_eq!(settings2.captions().len(), 1);
        assert_eq!(
            settings2.captions()[0].pos(),
            Some(&ST_CaptionPos::parse("above").unwrap())
        );
        assert_eq!(
            settings2.footnote_pr().and_then(|f| f.num_fmt()),
            Some(&ST_NumberFormat::new("decimal"))
        );
        assert_eq!(
            settings2.footnote_pr().and_then(|f| f.num_start()),
            Some(&ST_DecimalNumber::parse("3").unwrap())
        );
        assert_eq!(settings2.hide_grammatical_errors(), Some(true));
        assert_eq!(
            settings2.default_tab_stop().map(|m| m.format()),
            Some("720")
        );
        assert_eq!(
            settings2.character_spacing_control(),
            Some(&ST_CharacterSpacing::CompressPunctuation)
        );
        assert_eq!(
            settings2.style_pane_sort_method(),
            Some(&ST_StyleSort::Name)
        );
        assert_eq!(
            settings2.proof_state().and_then(|p| p.grammar()),
            Some(&ST_Proof::Dirty)
        );
    }

    #[test]
    fn settings_round_trip_transitional() {
        use crate::ooxml::{ST_MeasurementOrPercent, ST_Zoom};

        let mut settings = Settings::with_conformance(ConformanceClass::Transitional);
        settings.set_view(Some(ST_View::Outline));
        let mut zoom = Zoom::new();
        zoom.set_val(Some(ST_Zoom::TextFit));
        zoom.set_percent(Some(ST_MeasurementOrPercent::new("100%")));
        settings.set_zoom(Some(zoom));

        let xml = settings.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "transitional settings xml should use the 2006 namespace, got: {xml}"
        );
        let xml2 = xml.clone();
        let settings2 = super::super::with_large_stack(move || {
            Settings::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("transitional settings round-trip")
        });
        assert_eq!(settings2.view(), Some(&ST_View::Outline));
        assert_eq!(
            settings2.zoom().and_then(|z| z.val()),
            Some(&ST_Zoom::TextFit)
        );
        assert_eq!(
            settings2.zoom().and_then(|z| z.percent()),
            Some(&ST_MeasurementOrPercent::new("100%"))
        );
    }

    #[test]
    fn settings_empty_round_trips() {
        let settings = Settings::new();
        let xml = settings.to_xml();
        let xml2 = xml.clone();
        let settings2 = super::super::with_large_stack(move || {
            Settings::from_xml(&xml2, ConformanceClass::Strict).expect("empty settings round-trip")
        });
        assert_eq!(settings2.view(), None);
        assert_eq!(settings2.zoom(), None);
        assert_eq!(settings2.doc_vars().len(), 0);
        assert_eq!(settings2.captions().len(), 0);
    }

    #[test]
    fn settings_strict_rejects_transitional_namespace() {
        let mut transitional = Settings::with_conformance(ConformanceClass::Transitional);
        transitional.set_view(Some(ST_View::Normal));
        let xml = transitional.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "{xml}"
        );
        let xml2 = xml.clone();
        let err = super::super::with_large_stack(move || {
            Settings::from_xml(&xml2, ConformanceClass::Strict).is_err()
        });
        assert!(err, "transitional settings must not validate as strict");
    }

    #[test]
    fn comments_part_round_trips() {
        let mut comments = Comments::new();
        let mut c = Comment::with_id(ST_DecimalNumber::from(1), ST_String::new("Alice"), vec![]);
        c.set_initials(Some(ST_String::new("A")));
        c.set_date(Some(ST_String::new("2024-01-01T00:00:00")));
        let mut p = Paragraph::text("comment text");
        p.push_run(Run::with_content(vec![RunContent::Text(Text::new("text"))]));
        c.push_paragraph(p);
        comments.push_comment(c);

        let xml = comments.to_xml();
        assert!(xml.contains("<w:comment "), "comment element: {xml}");
        assert!(xml.contains("w:id=\"1\""), "comment id: {xml}");
        assert!(xml.contains("w:author=\"Alice\""), "comment author: {xml}");
        assert!(xml.contains("w:initials=\"A\""), "comment initials: {xml}");

        let xml2 = xml.clone();
        let comments2 = super::super::with_large_stack(move || {
            Comments::from_xml(&xml2, ConformanceClass::Strict).expect("comments round-trip")
        });
        assert_eq!(comments2.comments().len(), 1);
        let c2 = comments2.comment_by_id(1).expect("comment 1");
        assert_eq!(c2.id().map(|v| v.as_i64()), Some(1));
        assert_eq!(c2.author().map(|a| a.format()), Some("Alice"));
        assert_eq!(c2.initials().map(|i| i.format()), Some("A"));
        assert_eq!(c2.date().map(|d| d.format()), Some("2024-01-01T00:00:00"));
        assert_eq!(c2.blocks().len(), 1);
        assert!(c2.blocks()[0].as_paragraph().is_some());
    }

    #[test]
    fn comments_part_empty_round_trips() {
        let comments = Comments::new();
        let xml = comments.to_xml();
        let xml2 = xml.clone();
        let comments2 = super::super::with_large_stack(move || {
            Comments::from_xml(&xml2, ConformanceClass::Strict).expect("empty comments round-trip")
        });
        assert_eq!(comments2.comments().len(), 0);
    }

    #[test]
    fn comments_part_strict_rejects_transitional_namespace() {
        let mut transitional = Comments::with_conformance(ConformanceClass::Transitional);
        transitional.push_comment(Comment::with_id(
            ST_DecimalNumber::from(1),
            ST_String::new("Alice"),
            vec![],
        ));
        let xml = transitional.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "{xml}"
        );
        let xml2 = xml.clone();
        let err = super::super::with_large_stack(move || {
            Comments::from_xml(&xml2, ConformanceClass::Strict).is_err()
        });
        assert!(err, "transitional comments must not validate as strict");
    }

    fn tracked_change_test_doc(conformance: ConformanceClass) -> Document {
        let mut doc = Document::with_conformance(conformance);
        let mut p = Paragraph::new();
        let mut markup = TrackChange::new();
        markup.set_id(Some(ST_DecimalNumber::from(0)));
        markup.set_author(Some(ST_String::new("Alice")));
        markup.set_date(Some(ST_String::new("2024-01-01T00:00:00")));
        p.push_tracked_change(TrackedChange::new(
            markup,
            vec![RunContent::Text(Text::new("inserted"))],
        ));
        doc.body_mut().push_paragraph(p);
        doc
    }

    #[test]
    fn tracked_change_round_trip_strict() {
        let doc = tracked_change_test_doc(ConformanceClass::Strict);
        let xml = doc.to_xml();
        assert!(xml.contains("<w:ins"), "{xml}");
        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Strict).expect("strict round-trip")
        });
        let p = &doc2.body().paragraphs()[0];
        assert_eq!(p.tracked_changes().len(), 1);
        let tc = &p.tracked_changes()[0];
        assert_eq!(tc.qname, "w:ins");
        assert_eq!(tc.markup().id(), Some(ST_DecimalNumber::from(0)));
        assert_eq!(tc.markup().author().map(|a| a.format()), Some("Alice"));
        assert_eq!(
            tc.markup().date().map(|d| d.format()),
            Some("2024-01-01T00:00:00")
        );
        assert_eq!(tc.content(), &[RunContent::Text(Text::new("inserted"))]);
    }

    #[test]
    fn tracked_change_round_trip_transitional() {
        let doc = tracked_change_test_doc(ConformanceClass::Transitional);
        let xml = doc.to_xml();
        assert!(
            xml.contains("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
            "{xml}"
        );
        let xml2 = xml.clone();
        let doc2 = super::super::with_large_stack(move || {
            Document::from_xml(&xml2, ConformanceClass::Transitional)
                .expect("transitional round-trip")
        });
        let p = &doc2.body().paragraphs()[0];
        assert_eq!(p.tracked_changes().len(), 1);
        let tc = &p.tracked_changes()[0];
        assert_eq!(tc.qname, "w:ins");
        assert_eq!(tc.markup().id(), Some(ST_DecimalNumber::from(0)));
        assert_eq!(tc.markup().author().map(|a| a.format()), Some("Alice"));
        assert_eq!(tc.content(), &[RunContent::Text(Text::new("inserted"))]);
    }
}
