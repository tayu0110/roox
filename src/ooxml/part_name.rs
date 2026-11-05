//! Conformance classes and the part names of the well-known OOXML content parts.
//!
//! A content part is identified by a `PartName` and a `ConformanceClass`.
//! The pair selects one of the embedded RELAX NG schemas under
//! `resources/rnc/ooxml/{strict,transitional}/` that defines the part's XML
//! content and, transitively, the shared simple types it may reference.
//!
//! ISO/IEC 29500-1:2021, Part 1.

/// Conformance class for an OOXML part, ISO/IEC 29500-1:2021 17.8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConformanceClass {
    /// The strict conformance class.
    Strict,
    /// The transitional conformance class.
    Transitional,
}

impl ConformanceClass {
    /// The conformance class identifier, `strict` or `transitional`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Transitional => "transitional",
        }
    }
}

/// The part names of the well-known OOXML content parts.
///
/// See ECMA-376 Part 1, Clause 12, for the part structure and the part names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartName {
    /// `DrawingML_Chart.rnc`
    DrawingMLChart,
    /// `DrawingML_Chart_Drawing.rnc`
    DrawingMLChartDrawing,
    /// `DrawingML_Diagram_Colors.rnc`
    DrawingMLDiagramColors,
    /// `DrawingML_Diagram_Data.rnc`
    DrawingMLDiagramData,
    /// `DrawingML_Diagram_Layout_Definition.rnc`
    DrawingMLDiagramLayoutDefinition,
    /// `DrawingML_Diagram_Style.rnc`
    DrawingMLDiagramStyle,
    /// `DrawingML_Table_Styles.rnc`
    DrawingMLTableStyles,
    /// `DrawingML_Theme.rnc`
    DrawingMLTheme,
    /// `DrawingML_Theme_Override.rnc`
    DrawingMLThemeOverride,
    /// `PresentationML_Comment_Authors.rnc`
    PresentationMLCommentAuthors,
    /// `PresentationML_Comments.rnc`
    PresentationMLComments,
    /// `PresentationML_Handout_Master.rnc`
    PresentationMLHandoutMaster,
    /// `PresentationML_Notes_Master.rnc`
    PresentationMLNotesMaster,
    /// `PresentationML_Notes_Slide.rnc`
    PresentationMLNotesSlide,
    /// `PresentationML_Presentation.rnc`
    PresentationMLPresentation,
    /// `PresentationML_Presentation_Properties.rnc`
    PresentationMLPresentationProperties,
    /// `PresentationML_Slide.rnc`
    PresentationMLSlide,
    /// `PresentationML_Slide_Layout.rnc`
    PresentationMLSlideLayout,
    /// `PresentationML_Slide_Master.rnc`
    PresentationMLSlideMaster,
    /// `PresentationML_Slide_Synchronization_Data.rnc`
    PresentationMLSlideSynchronizationData,
    /// `PresentationML_User-Defined_Tags.rnc`
    PresentationMLUserDefinedTags,
    /// `PresentationML_View_Properties.rnc`
    PresentationMLViewProperties,
    /// `Shared_Additional_Characteristics.rnc`
    SharedAdditionalCharacteristics,
    /// `Shared_Bibliography.rnc`
    SharedBibliography,
    /// `Shared_Custom_File_Properties.rnc`
    SharedCustomFileProperties,
    /// `Shared_Custom_XML_Data_Storage_Properties.rnc`
    SharedCustomXMLDataStorageProperties,
    /// `Shared_Extended_File_Properties.rnc`
    SharedExtendedFileProperties,
    /// `SpreadsheetML_Calculation_Chain.rnc`
    SpreadsheetMLCalculationChain,
    /// `SpreadsheetML_Chartsheet.rnc`
    SpreadsheetMLChartsheet,
    /// `SpreadsheetML_Comments.rnc`
    SpreadsheetMLComments,
    /// `SpreadsheetML_Connections.rnc`
    SpreadsheetMLConnections,
    /// `SpreadsheetML_Custom_XML_Mappings.rnc`
    SpreadsheetMLCustomXMLMappings,
    /// `SpreadsheetML_Dialogsheet.rnc`
    SpreadsheetMLDialogsheet,
    /// `SpreadsheetML_Drawing.rnc`
    SpreadsheetMLDrawing,
    /// `SpreadsheetML_External_Workbook_References.rnc`
    SpreadsheetMLExternalWorkbookReferences,
    /// `SpreadsheetML_Metadata.rnc`
    SpreadsheetMLMetadata,
    /// `SpreadsheetML_Pivot_Table.rnc`
    SpreadsheetMLPivotTable,
    /// `SpreadsheetML_Pivot_Table_Cache_Definition.rnc`
    SpreadsheetMLPivotTableCacheDefinition,
    /// `SpreadsheetML_Pivot_Table_Cache_Records.rnc`
    SpreadsheetMLPivotTableCacheRecords,
    /// `SpreadsheetML_Query_Table.rnc`
    SpreadsheetMLQueryTable,
    /// `SpreadsheetML_Shared_String_Table.rnc`
    SpreadsheetMLSharedStringTable,
    /// `SpreadsheetML_Shared_Workbook_Revision_Headers.rnc`
    SpreadsheetMLSharedWorkbookRevisionHeaders,
    /// `SpreadsheetML_Shared_Workbook_Revision_Log.rnc`
    SpreadsheetMLSharedWorkbookRevisionLog,
    /// `SpreadsheetML_Shared_Workbook_User_Data.rnc`
    SpreadsheetMLSharedWorkbookUserData,
    /// `SpreadsheetML_Single_Cell_Table_Definitions.rnc`
    SpreadsheetMLSingleCellTableDefinitions,
    /// `SpreadsheetML_Styles.rnc`
    SpreadsheetMLStyles,
    /// `SpreadsheetML_Table_Definitions.rnc`
    SpreadsheetMLTableDefinitions,
    /// `SpreadsheetML_Volatile_Dependencies.rnc`
    SpreadsheetMLVolatileDependencies,
    /// `SpreadsheetML_Workbook.rnc`
    SpreadsheetMLWorkbook,
    /// `SpreadsheetML_Worksheet.rnc`
    SpreadsheetMLWorksheet,
    /// `WordprocessingML_Comments.rnc`
    WordprocessingMLComments,
    /// `WordprocessingML_Document_Settings.rnc`
    WordprocessingMLDocumentSettings,
    /// `WordprocessingML_Endnotes.rnc`
    WordprocessingMLEndnotes,
    /// `WordprocessingML_Font_Table.rnc`
    WordprocessingMLFontTable,
    /// `WordprocessingML_Footer.rnc`
    WordprocessingMLFooter,
    /// `WordprocessingML_Footnotes.rnc`
    WordprocessingMLFootnotes,
    /// `WordprocessingML_Glossary_Document.rnc`
    WordprocessingMLGlossaryDocument,
    /// `WordprocessingML_Header.rnc`
    WordprocessingMLHeader,
    /// `WordprocessingML_Mail_Merge_Recipient_Data.rnc`
    WordprocessingMLMailMergeRecipientData,
    /// `WordprocessingML_Main_Document.rnc`
    WordprocessingMLMainDocument,
    /// `WordprocessingML_Numbering_Definitions.rnc`
    WordprocessingMLNumberingDefinitions,
    /// `WordprocessingML_Style_Definitions.rnc`
    WordprocessingMLStyleDefinitions,
    /// `WordprocessingML_Web_Settings.rnc`
    WordprocessingMLWebSettings,
    /// `VML_Drawing.rnc` (transitional only)
    VMLDrawing,
}

impl PartName {
    /// The file name (including the `.rnc` extension) of the schema that defines this part.
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::DrawingMLChart => "DrawingML_Chart.rnc",
            Self::DrawingMLChartDrawing => "DrawingML_Chart_Drawing.rnc",
            Self::DrawingMLDiagramColors => "DrawingML_Diagram_Colors.rnc",
            Self::DrawingMLDiagramData => "DrawingML_Diagram_Data.rnc",
            Self::DrawingMLDiagramLayoutDefinition => "DrawingML_Diagram_Layout_Definition.rnc",
            Self::DrawingMLDiagramStyle => "DrawingML_Diagram_Style.rnc",
            Self::DrawingMLTableStyles => "DrawingML_Table_Styles.rnc",
            Self::DrawingMLTheme => "DrawingML_Theme.rnc",
            Self::DrawingMLThemeOverride => "DrawingML_Theme_Override.rnc",
            Self::PresentationMLCommentAuthors => "PresentationML_Comment_Authors.rnc",
            Self::PresentationMLComments => "PresentationML_Comments.rnc",
            Self::PresentationMLHandoutMaster => "PresentationML_Handout_Master.rnc",
            Self::PresentationMLNotesMaster => "PresentationML_Notes_Master.rnc",
            Self::PresentationMLNotesSlide => "PresentationML_Notes_Slide.rnc",
            Self::PresentationMLPresentation => "PresentationML_Presentation.rnc",
            Self::PresentationMLPresentationProperties => {
                "PresentationML_Presentation_Properties.rnc"
            }
            Self::PresentationMLSlide => "PresentationML_Slide.rnc",
            Self::PresentationMLSlideLayout => "PresentationML_Slide_Layout.rnc",
            Self::PresentationMLSlideMaster => "PresentationML_Slide_Master.rnc",
            Self::PresentationMLSlideSynchronizationData => {
                "PresentationML_Slide_Synchronization_Data.rnc"
            }
            Self::PresentationMLUserDefinedTags => "PresentationML_User-Defined_Tags.rnc",
            Self::PresentationMLViewProperties => "PresentationML_View_Properties.rnc",
            Self::SharedAdditionalCharacteristics => "Shared_Additional_Characteristics.rnc",
            Self::SharedBibliography => "Shared_Bibliography.rnc",
            Self::SharedCustomFileProperties => "Shared_Custom_File_Properties.rnc",
            Self::SharedCustomXMLDataStorageProperties => {
                "Shared_Custom_XML_Data_Storage_Properties.rnc"
            }
            Self::SharedExtendedFileProperties => "Shared_Extended_File_Properties.rnc",
            Self::SpreadsheetMLCalculationChain => "SpreadsheetML_Calculation_Chain.rnc",
            Self::SpreadsheetMLChartsheet => "SpreadsheetML_Chartsheet.rnc",
            Self::SpreadsheetMLComments => "SpreadsheetML_Comments.rnc",
            Self::SpreadsheetMLConnections => "SpreadsheetML_Connections.rnc",
            Self::SpreadsheetMLCustomXMLMappings => "SpreadsheetML_Custom_XML_Mappings.rnc",
            Self::SpreadsheetMLDialogsheet => "SpreadsheetML_Dialogsheet.rnc",
            Self::SpreadsheetMLDrawing => "SpreadsheetML_Drawing.rnc",
            Self::SpreadsheetMLExternalWorkbookReferences => {
                "SpreadsheetML_External_Workbook_References.rnc"
            }
            Self::SpreadsheetMLMetadata => "SpreadsheetML_Metadata.rnc",
            Self::SpreadsheetMLPivotTable => "SpreadsheetML_Pivot_Table.rnc",
            Self::SpreadsheetMLPivotTableCacheDefinition => {
                "SpreadsheetML_Pivot_Table_Cache_Definition.rnc"
            }
            Self::SpreadsheetMLPivotTableCacheRecords => {
                "SpreadsheetML_Pivot_Table_Cache_Records.rnc"
            }
            Self::SpreadsheetMLQueryTable => "SpreadsheetML_Query_Table.rnc",
            Self::SpreadsheetMLSharedStringTable => "SpreadsheetML_Shared_String_Table.rnc",
            Self::SpreadsheetMLSharedWorkbookRevisionHeaders => {
                "SpreadsheetML_Shared_Workbook_Revision_Headers.rnc"
            }
            Self::SpreadsheetMLSharedWorkbookRevisionLog => {
                "SpreadsheetML_Shared_Workbook_Revision_Log.rnc"
            }
            Self::SpreadsheetMLSharedWorkbookUserData => {
                "SpreadsheetML_Shared_Workbook_User_Data.rnc"
            }
            Self::SpreadsheetMLSingleCellTableDefinitions => {
                "SpreadsheetML_Single_Cell_Table_Definitions.rnc"
            }
            Self::SpreadsheetMLStyles => "SpreadsheetML_Styles.rnc",
            Self::SpreadsheetMLTableDefinitions => "SpreadsheetML_Table_Definitions.rnc",
            Self::SpreadsheetMLVolatileDependencies => "SpreadsheetML_Volatile_Dependencies.rnc",
            Self::SpreadsheetMLWorkbook => "SpreadsheetML_Workbook.rnc",
            Self::SpreadsheetMLWorksheet => "SpreadsheetML_Worksheet.rnc",
            Self::WordprocessingMLComments => "WordprocessingML_Comments.rnc",
            Self::WordprocessingMLDocumentSettings => "WordprocessingML_Document_Settings.rnc",
            Self::WordprocessingMLEndnotes => "WordprocessingML_Endnotes.rnc",
            Self::WordprocessingMLFontTable => "WordprocessingML_Font_Table.rnc",
            Self::WordprocessingMLFooter => "WordprocessingML_Footer.rnc",
            Self::WordprocessingMLFootnotes => "WordprocessingML_Footnotes.rnc",
            Self::WordprocessingMLGlossaryDocument => "WordprocessingML_Glossary_Document.rnc",
            Self::WordprocessingMLHeader => "WordprocessingML_Header.rnc",
            Self::WordprocessingMLMailMergeRecipientData => {
                "WordprocessingML_Mail_Merge_Recipient_Data.rnc"
            }
            Self::WordprocessingMLMainDocument => "WordprocessingML_Main_Document.rnc",
            Self::WordprocessingMLNumberingDefinitions => {
                "WordprocessingML_Numbering_Definitions.rnc"
            }
            Self::WordprocessingMLStyleDefinitions => "WordprocessingML_Style_Definitions.rnc",
            Self::WordprocessingMLWebSettings => "WordprocessingML_Web_Settings.rnc",
            Self::VMLDrawing => "VML_Drawing.rnc",
        }
    }
}
