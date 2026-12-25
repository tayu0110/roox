//! OOXML common foundation: shared types and schema validation for content parts.
//!
//! This module provides the foundation shared by the content-part
//! implementations (WordprocessingML, SpreadsheetML, PresentationML, DrawingML).
//! It currently supplies:
//!
//! - the [`ConformanceClass`] (strict / transitional) and the well-known
//!   [`PartName`]s;
//! - the embedded RELAX NG schemas and a loader that resolves their `include`
//!   directives ([`schema`]);
//! - the common shared simple types from ECMA-376 Part 1 Clause 18.18.7
//!   ([`shared_types`]).
//!
//! Validating a part's XML against its schema (for the specified conformance
//! class) is done with [`validate_xml`].
//!
//! # Reference
//! - ISO/IEC 29500-1:2021, Part 1 (ECMA-376 Part 1)

pub mod drawingml;
pub mod drawingml_chart;
pub mod error;
pub mod part_name;
pub mod presentationml;
pub mod resources;
pub mod schema;
pub mod shared_types;
pub mod spreadsheetml;
pub mod theme;
pub mod wordprocessingml;

pub use drawingml::Drawing;
pub use drawingml_chart::{C_NS, C_NS_TRANSITIONAL, Chart, ChartSpace, PlotArea};
pub use error::OOXMLPartError;
pub use part_name::{ConformanceClass, PartName};
pub use presentationml::Presentation;
pub use schema::{parse_schema, validate_xml};
pub use shared_types::{
    ST_AnnotationVMerge, ST_Border, ST_CalendarType, ST_CaptionPos, ST_ChapterSep,
    ST_CharacterSpacing, ST_CombineBrackets, ST_ConformanceClass, ST_DecimalNumber,
    ST_DisplacedByCustomXml, ST_DocGrid, ST_DocProtect, ST_DropCap, ST_EdnPos, ST_Em,
    ST_FixedPercentage, ST_FontFamily, ST_FrameLayout, ST_FrameScrollbar, ST_FtnEdn, ST_FtnPos,
    ST_Guid, ST_HAnchor, ST_HdrFtr, ST_HeightRule, ST_HexColor, ST_HexColorRGB, ST_Highlight,
    ST_Hint, ST_HpsMeasure, ST_Jc, ST_JcTable, ST_Lang, ST_LevelSuffix, ST_LineNumberRestart,
    ST_LineSpacingRule, ST_LongHexNumber, ST_MailMergeDataType, ST_MailMergeDest,
    ST_MailMergeDocType, ST_MailMergeOdsoFMDFieldType, ST_MailMergeSourceType,
    ST_MeasurementOrPercent, ST_Merge, ST_MultiLevelType, ST_NumberFormat, ST_OnOff,
    ST_PageBorderDisplay, ST_PageBorderOffset, ST_PageBorderZOrder, ST_PageOrientation, ST_Panose,
    ST_Percentage, ST_Pitch, ST_PixelsMeasure, ST_PositiveFixedPercentage, ST_PositivePercentage,
    ST_PositiveUniversalMeasure, ST_Proof, ST_RelationshipId, ST_RestartNumber, ST_SectionMark,
    ST_Shd, ST_ShortHexNumber, ST_SignedHpsMeasure, ST_SignedTwipsMeasure, ST_String, ST_StyleSort,
    ST_StyleType, ST_TabJc, ST_TabTlc, ST_TargetScreenSz, ST_TblLayoutType,
    ST_TblStyleOverrideType, ST_TblWidthType, ST_TextAlignment, ST_TextDirection, ST_TextEffect,
    ST_TextScale, ST_TextboxTightWrap, ST_Theme, ST_TwipsMeasure, ST_Underline,
    ST_UniversalMeasure, ST_UnsignedDecimalNumber, ST_VAnchor, ST_VerticalAlignRun, ST_VerticalJc,
    ST_View, ST_WmlColorSchemeIndex, ST_Wrap, ST_XAlign, ST_XmlName, ST_YAlign, ST_Zoom,
};
pub use wordprocessingml::{
    AbstractNum, BasicBookmark, Caption, ColorSchemeMapping, Comment, Comments, Compat,
    CompatSetting, Div, DivBorders, Divs, DocDefaults, DocRsids, DocVar, DocumentProtection,
    Endnotes, Font, FontRel, FontSig, FontTable, FootnoteEndnote, Footnotes, Frame, Frameset,
    FramesetSplitbar, FtnEdnDocProps, FtnEdnSepRef, HeaderFooter, HeaderFooterReference, Hyperlink,
    Kinsoku, LatentStyles, LevelText, LsdException, Lvl, LvlLegacy, MailMerge, Num, NumFmt, NumLvl,
    NumPicBullet, NumPr, Numbering, Odso, OdsoFieldMapData, OptimizeForBrowser, ParagraphInline,
    ProofState, PropertyChange, ReadingModeInkLockDown, RecipientData, Recipients, Sdt,
    SaveThroughXslt, Settings, SmartTagType, Style, StylePaneFormatFilter, ThemeFontLang,
    TrackChange, TrackChangesView, TrackedChange, WebSettings, WriteProtection, WritingStyle, Zoom,
};

/// Content-part default namespaces for each conformance class, as specified by
/// the RELAX NG schemas. Strict (ISO/IEC 29500-1) uses the `purl.oclc.org`
/// (OCFL) namespaces; Transitional (ECMA-376) uses the
/// `schemas.openxmlformats.org` 2006 namespaces.
///
/// Office document relationships (ISO/IEC 29500-1 Part 1,
/// shared-relationshipReference), strict conformance.
pub const R_NS: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";
/// Office document relationships, transitional conformance.
pub const R_NS_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// WordprocessingML.
pub const W_NS: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";
/// WordprocessingML, transitional conformance.
pub const W_NS_TRANSITIONAL: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
/// SpreadsheetML.
pub const SML_NS: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";
/// SpreadsheetML, transitional conformance.
pub const SML_NS_TRANSITIONAL: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
/// PresentationML.
pub const P_NS: &str = "http://purl.oclc.org/ooxml/presentationml/main";
/// PresentationML, transitional conformance.
pub const P_NS_TRANSITIONAL: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
/// DrawingML.
pub const A_NS: &str = "http://purl.oclc.org/ooxml/drawingml/main";
/// DrawingML, transitional conformance.
pub const A_NS_TRANSITIONAL: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// Validate an OOXML part's XML against the RELAX NG schema for the given part
/// name and conformance class, returning the parsed document.
///
/// # Errors
/// Returns [`OOXMLPartError`] if the part does not validate.
pub fn validate_part(
    name: PartName,
    conformance: ConformanceClass,
    xml: &str,
) -> Result<anyxml::tree::Element, OOXMLPartError> {
    validate_xml(name, conformance, xml)
}

/// Size of the stack an OOXML schema validator may need. Transitional
/// grammars (WordprocessingML main document and its VML/DrawingML includes)
/// are deep enough that the RELAX NG validator recurses well past the
/// default thread stack, so validation that can be deep is run on a thread
/// with a generous stack.
const VALIDATION_STACK: usize = 64 * 1024 * 1024;

/// Run `f` on a dedicated thread with an enlarged stack, propagating its
/// result back to the caller. A panic in the worker is re-raised here so the
/// real failure reaches the test runner.
pub(crate) fn with_large_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        let handle = std::thread::Builder::new()
            .stack_size(VALIDATION_STACK)
            .spawn_scoped(scope, f)
            .expect("could not spawn validation thread");
        match handle.join() {
            Ok(result) => result,
            Err(payload) => {
                if let Some(message) = payload.downcast_ref::<String>() {
                    panic!("{}", message);
                }
                let payload = if let Some(message) = payload.downcast_ref::<&str>() {
                    (*message).to_string()
                } else {
                    "panic in validation thread".to_string()
                };
                panic!("{payload}");
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal valid WordprocessingML main document.
    const WML_DOC: &str = concat!(
        "<w:document xmlns:w=\"http://purl.oclc.org/ooxml/wordprocessingml/main\">",
        "<w:body/>",
        "</w:document>",
    );

    /// A minimal valid SpreadsheetML workbook (requires at least one sheet).
    const SML_WB: &str = concat!(
        "<sml:workbook ",
        "xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\" ",
        "xmlns:r=\"http://purl.oclc.org/ooxml/officeDocument/relationships\">",
        "<sml:sheets>",
        "<sml:sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/>",
        "</sml:sheets>",
        "</sml:workbook>",
    );

    /// A minimal valid DrawingML theme element (color scheme, font scheme,
    /// and a one-entry style matrix).
    const DML_THEME: &str = concat!(
        "<a:theme ",
        "xmlns:a=\"http://purl.oclc.org/ooxml/drawingml/main\">",
        "<a:themeElements>",
        "<a:clrScheme name=\"Default\">",
        "<a:dk1><a:srgbClr val=\"000000\"/></a:dk1>",
        "<a:lt1><a:srgbClr val=\"FFFFFF\"/></a:lt1>",
        "<a:dk2><a:srgbClr val=\"000000\"/></a:dk2>",
        "<a:lt2><a:srgbClr val=\"FFFFFF\"/></a:lt2>",
        "<a:accent1><a:srgbClr val=\"FF0000\"/></a:accent1>",
        "<a:accent2><a:srgbClr val=\"00FF00\"/></a:accent2>",
        "<a:accent3><a:srgbClr val=\"0000FF\"/></a:accent3>",
        "<a:accent4><a:srgbClr val=\"FFFF00\"/></a:accent4>",
        "<a:accent5><a:srgbClr val=\"FF00FF\"/></a:accent5>",
        "<a:accent6><a:srgbClr val=\"00FFFF\"/></a:accent6>",
        "<a:hlink><a:srgbClr val=\"0000FF\"/></a:hlink>",
        "<a:folHlink><a:srgbClr val=\"FF0000\"/></a:folHlink>",
        "</a:clrScheme>",
        "<a:fontScheme name=\"Default\">",
        "<a:majorFont><a:latin typeface=\"Times New Roman\"/><a:ea typeface=\"Times New Roman\"/><a:cs typeface=\"Times New Roman\"/></a:majorFont>",
        "<a:minorFont><a:latin typeface=\"Times New Roman\"/><a:ea typeface=\"Times New Roman\"/><a:cs typeface=\"Times New Roman\"/></a:minorFont>",
        "</a:fontScheme>",
        "<a:fmtScheme name=\"Default\">",
        "<a:fillStyleLst><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill></a:fillStyleLst>",
        "<a:lnStyleLst><a:ln/></a:lnStyleLst>",
        "<a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>",
        "<a:bgFillStyleLst><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill></a:bgFillStyleLst>",
        "</a:fmtScheme>",
        "</a:themeElements>",
        "</a:theme>",
    );

    #[test]
    fn validate_wordprocessingml_strict() {
        let el = validate_xml(
            PartName::WordprocessingMLMainDocument,
            ConformanceClass::Strict,
            WML_DOC,
        )
        .expect("strict wml main document must validate");
        assert_eq!(&*el.local_name(), "document");
    }

    #[test]
    fn validate_spreadsheetml_strict() {
        let el = validate_xml(
            PartName::SpreadsheetMLWorkbook,
            ConformanceClass::Strict,
            SML_WB,
        )
        .expect("strict sml workbook must validate");
        assert_eq!(&*el.local_name(), "workbook");
    }

    #[test]
    fn validate_drawingml_strict() {
        let el = validate_xml(
            PartName::DrawingMLTheme,
            ConformanceClass::Strict,
            DML_THEME,
        )
        .expect("strict dml theme must validate");
        assert_eq!(&*el.local_name(), "theme");
    }

    /// WML doc in the transitional (schemas.openxmlformats.org) namespace.
    const WML_DOC_TRANS: &str = concat!(
        "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
        "<w:body/>",
        "</w:document>",
    );

    /// SML workbook in the transitional namespace.
    const SML_WB_TRANS: &str = concat!(
        "<sml:workbook ",
        "xmlns:sml=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" ",
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
        "<sml:sheets>",
        "<sml:sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/>",
        "</sml:sheets>",
        "</sml:workbook>",
    );

    /// DML theme in the transitional (2006) namespace.
    const DML_THEME_TRANS: &str = concat!(
        "<a:theme ",
        "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">",
        "<a:themeElements>",
        "<a:clrScheme name=\"Default\">",
        "<a:dk1><a:srgbClr val=\"000000\"/></a:dk1>",
        "<a:lt1><a:srgbClr val=\"FFFFFF\"/></a:lt1>",
        "<a:dk2><a:srgbClr val=\"000000\"/></a:dk2>",
        "<a:lt2><a:srgbClr val=\"FFFFFF\"/></a:lt2>",
        "<a:accent1><a:srgbClr val=\"FF0000\"/></a:accent1>",
        "<a:accent2><a:srgbClr val=\"00FF00\"/></a:accent2>",
        "<a:accent3><a:srgbClr val=\"0000FF\"/></a:accent3>",
        "<a:accent4><a:srgbClr val=\"FFFF00\"/></a:accent4>",
        "<a:accent5><a:srgbClr val=\"FF00FF\"/></a:accent5>",
        "<a:accent6><a:srgbClr val=\"00FFFF\"/></a:accent6>",
        "<a:hlink><a:srgbClr val=\"0000FF\"/></a:hlink>",
        "<a:folHlink><a:srgbClr val=\"FF0000\"/></a:folHlink>",
        "</a:clrScheme>",
        "<a:fontScheme name=\"Default\">",
        "<a:majorFont><a:latin typeface=\"Times New Roman\"/><a:ea typeface=\"Times New Roman\"/><a:cs typeface=\"Times New Roman\"/></a:majorFont>",
        "<a:minorFont><a:latin typeface=\"Times New Roman\"/><a:ea typeface=\"Times New Roman\"/><a:cs typeface=\"Times New Roman\"/></a:minorFont>",
        "</a:fontScheme>",
        "<a:fmtScheme name=\"Default\">",
        "<a:fillStyleLst><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill></a:fillStyleLst>",
        "<a:lnStyleLst><a:ln/></a:lnStyleLst>",
        "<a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>",
        "<a:bgFillStyleLst><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill></a:bgFillStyleLst>",
        "</a:fmtScheme>",
        "</a:themeElements>",
        "</a:theme>",
    );

    #[test]
    fn transitional_conformance_loads_and_validates() {
        with_large_stack(|| {
            let _ = validate_xml(
                PartName::WordprocessingMLMainDocument,
                ConformanceClass::Transitional,
                WML_DOC_TRANS,
            )
            .expect("transitional wml main document must validate");
            let _ = validate_xml(
                PartName::SpreadsheetMLWorkbook,
                ConformanceClass::Transitional,
                SML_WB_TRANS,
            )
            .expect("transitional sml workbook must validate");
            let _ = validate_xml(
                PartName::DrawingMLTheme,
                ConformanceClass::Transitional,
                DML_THEME_TRANS,
            )
            .expect("transitional dml theme must validate");
        });
    }

    #[test]
    fn schema_rejects_bogus_child_element() {
        let xml = concat!(
            "<w:document xmlns:w=\"http://purl.oclc.org/ooxml/wordprocessingml/main\">",
            "<w:totallyBogus/>",
            "</w:document>",
        );
        assert!(
            validate_xml(
                PartName::WordprocessingMLMainDocument,
                ConformanceClass::Strict,
                xml
            )
            .is_err()
        );
    }

    #[test]
    fn schema_rejects_wrong_root_element() {
        let xml = concat!(
            "<w:totallyBogus ",
            "xmlns:w=\"http://purl.oclc.org/ooxml/wordprocessingml/main\"/>",
        );
        assert!(
            validate_xml(
                PartName::WordprocessingMLMainDocument,
                ConformanceClass::Strict,
                xml
            )
            .is_err()
        );
    }

    #[test]
    fn part_name_file_name_is_stable() {
        assert_eq!(
            PartName::WordprocessingMLMainDocument.file_name(),
            "WordprocessingML_Main_Document.rnc",
        );
        assert_eq!(
            PartName::SpreadsheetMLWorkbook.file_name(),
            "SpreadsheetML_Workbook.rnc",
        );
        assert_eq!(ConformanceClass::Strict.as_str(), "strict");
        assert_eq!(ConformanceClass::Transitional.as_str(), "transitional");
    }
}
