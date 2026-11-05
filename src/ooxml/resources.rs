//! Embedded OOXML compact-syntax (RNC) schemas.

//! The schemas are the compact-syntax (`.rnc`) versions of the XSD schemas in
//! `resources/xsd/ooxml`, embedded at compile time with `include_str!` so a part
//! can be validated without the schema files being readable on disk. This mirrors
//! the OPC schemas, which are embedded the same way.

//! Schemas that `include` other schemas (for example `WordprocessingML_Main_Document.rnc`)
//! are resolved against these embedded resources by the [`super::schema`] module,
//! which implements the anyxml `EntityResolver` trait.

//! ISO/IEC 29500-1:2021, Part 1 (ECMA-376 Part 1).

// The embedded schema constants are named after the RNC file they embed so that
// the source and the resource stay one-to-one (hence the mixed-case names).
#![allow(non_upper_case_globals)]

pub(crate) mod strict {
    pub(crate) const DrawingML_Chart: &str =
        include_str!("../../resources/rnc/ooxml/strict/DrawingML_Chart.rnc");
    pub(crate) const DrawingML_Chart_Drawing: &str =
        include_str!("../../resources/rnc/ooxml/strict/DrawingML_Chart_Drawing.rnc");
    pub(crate) const DrawingML_Diagram_Colors: &str =
        include_str!("../../resources/rnc/ooxml/strict/DrawingML_Diagram_Colors.rnc");
    pub(crate) const DrawingML_Diagram_Data: &str =
        include_str!("../../resources/rnc/ooxml/strict/DrawingML_Diagram_Data.rnc");
    pub(crate) const DrawingML_Diagram_Layout_Definition: &str =
        include_str!("../../resources/rnc/ooxml/strict/DrawingML_Diagram_Layout_Definition.rnc");
    pub(crate) const DrawingML_Diagram_Style: &str =
        include_str!("../../resources/rnc/ooxml/strict/DrawingML_Diagram_Style.rnc");
    pub(crate) const DrawingML_Table_Styles: &str =
        include_str!("../../resources/rnc/ooxml/strict/DrawingML_Table_Styles.rnc");
    pub(crate) const DrawingML_Theme: &str =
        include_str!("../../resources/rnc/ooxml/strict/DrawingML_Theme.rnc");
    pub(crate) const DrawingML_Theme_Override: &str =
        include_str!("../../resources/rnc/ooxml/strict/DrawingML_Theme_Override.rnc");
    pub(crate) const PresentationML_Comment_Authors: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_Comment_Authors.rnc");
    pub(crate) const PresentationML_Comments: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_Comments.rnc");
    pub(crate) const PresentationML_Handout_Master: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_Handout_Master.rnc");
    pub(crate) const PresentationML_Notes_Master: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_Notes_Master.rnc");
    pub(crate) const PresentationML_Notes_Slide: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_Notes_Slide.rnc");
    pub(crate) const PresentationML_Presentation: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_Presentation.rnc");
    pub(crate) const PresentationML_Presentation_Properties: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_Presentation_Properties.rnc");
    pub(crate) const PresentationML_Slide: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_Slide.rnc");
    pub(crate) const PresentationML_Slide_Layout: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_Slide_Layout.rnc");
    pub(crate) const PresentationML_Slide_Master: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_Slide_Master.rnc");
    pub(crate) const PresentationML_Slide_Synchronization_Data: &str = include_str!(
        "../../resources/rnc/ooxml/strict/PresentationML_Slide_Synchronization_Data.rnc"
    );
    pub(crate) const PresentationML_User_Defined_Tags: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_User-Defined_Tags.rnc");
    pub(crate) const PresentationML_View_Properties: &str =
        include_str!("../../resources/rnc/ooxml/strict/PresentationML_View_Properties.rnc");
    pub(crate) const Shared_Additional_Characteristics: &str =
        include_str!("../../resources/rnc/ooxml/strict/Shared_Additional_Characteristics.rnc");
    pub(crate) const Shared_Bibliography: &str =
        include_str!("../../resources/rnc/ooxml/strict/Shared_Bibliography.rnc");
    pub(crate) const Shared_Custom_File_Properties: &str =
        include_str!("../../resources/rnc/ooxml/strict/Shared_Custom_File_Properties.rnc");
    pub(crate) const Shared_Custom_XML_Data_Storage_Properties: &str = include_str!(
        "../../resources/rnc/ooxml/strict/Shared_Custom_XML_Data_Storage_Properties.rnc"
    );
    pub(crate) const Shared_Extended_File_Properties: &str =
        include_str!("../../resources/rnc/ooxml/strict/Shared_Extended_File_Properties.rnc");
    pub(crate) const SpreadsheetML_Calculation_Chain: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Calculation_Chain.rnc");
    pub(crate) const SpreadsheetML_Chartsheet: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Chartsheet.rnc");
    pub(crate) const SpreadsheetML_Comments: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Comments.rnc");
    pub(crate) const SpreadsheetML_Connections: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Connections.rnc");
    pub(crate) const SpreadsheetML_Custom_XML_Mappings: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Custom_XML_Mappings.rnc");
    pub(crate) const SpreadsheetML_Dialogsheet: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Dialogsheet.rnc");
    pub(crate) const SpreadsheetML_Drawing: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Drawing.rnc");
    pub(crate) const SpreadsheetML_External_Workbook_References: &str = include_str!(
        "../../resources/rnc/ooxml/strict/SpreadsheetML_External_Workbook_References.rnc"
    );
    pub(crate) const SpreadsheetML_Metadata: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Metadata.rnc");
    pub(crate) const SpreadsheetML_Pivot_Table: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Pivot_Table.rnc");
    pub(crate) const SpreadsheetML_Pivot_Table_Cache_Definition: &str = include_str!(
        "../../resources/rnc/ooxml/strict/SpreadsheetML_Pivot_Table_Cache_Definition.rnc"
    );
    pub(crate) const SpreadsheetML_Pivot_Table_Cache_Records: &str = include_str!(
        "../../resources/rnc/ooxml/strict/SpreadsheetML_Pivot_Table_Cache_Records.rnc"
    );
    pub(crate) const SpreadsheetML_Query_Table: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Query_Table.rnc");
    pub(crate) const SpreadsheetML_Shared_String_Table: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Shared_String_Table.rnc");
    pub(crate) const SpreadsheetML_Shared_Workbook_Revision_Headers: &str = include_str!(
        "../../resources/rnc/ooxml/strict/SpreadsheetML_Shared_Workbook_Revision_Headers.rnc"
    );
    pub(crate) const SpreadsheetML_Shared_Workbook_Revision_Log: &str = include_str!(
        "../../resources/rnc/ooxml/strict/SpreadsheetML_Shared_Workbook_Revision_Log.rnc"
    );
    pub(crate) const SpreadsheetML_Shared_Workbook_User_Data: &str = include_str!(
        "../../resources/rnc/ooxml/strict/SpreadsheetML_Shared_Workbook_User_Data.rnc"
    );
    pub(crate) const SpreadsheetML_Single_Cell_Table_Definitions: &str = include_str!(
        "../../resources/rnc/ooxml/strict/SpreadsheetML_Single_Cell_Table_Definitions.rnc"
    );
    pub(crate) const SpreadsheetML_Styles: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Styles.rnc");
    pub(crate) const SpreadsheetML_Table_Definitions: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Table_Definitions.rnc");
    pub(crate) const SpreadsheetML_Volatile_Dependencies: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Volatile_Dependencies.rnc");
    pub(crate) const SpreadsheetML_Workbook: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Workbook.rnc");
    pub(crate) const SpreadsheetML_Worksheet: &str =
        include_str!("../../resources/rnc/ooxml/strict/SpreadsheetML_Worksheet.rnc");
    pub(crate) const WordprocessingML_Comments: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Comments.rnc");
    pub(crate) const WordprocessingML_Document_Settings: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Document_Settings.rnc");
    pub(crate) const WordprocessingML_Endnotes: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Endnotes.rnc");
    pub(crate) const WordprocessingML_Font_Table: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Font_Table.rnc");
    pub(crate) const WordprocessingML_Footer: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Footer.rnc");
    pub(crate) const WordprocessingML_Footnotes: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Footnotes.rnc");
    pub(crate) const WordprocessingML_Glossary_Document: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Glossary_Document.rnc");
    pub(crate) const WordprocessingML_Header: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Header.rnc");
    pub(crate) const WordprocessingML_Mail_Merge_Recipient_Data: &str = include_str!(
        "../../resources/rnc/ooxml/strict/WordprocessingML_Mail_Merge_Recipient_Data.rnc"
    );
    pub(crate) const WordprocessingML_Main_Document: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Main_Document.rnc");
    pub(crate) const WordprocessingML_Numbering_Definitions: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Numbering_Definitions.rnc");
    pub(crate) const WordprocessingML_Style_Definitions: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Style_Definitions.rnc");
    pub(crate) const WordprocessingML_Web_Settings: &str =
        include_str!("../../resources/rnc/ooxml/strict/WordprocessingML_Web_Settings.rnc");
    pub(crate) const any: &str = include_str!("../../resources/rnc/ooxml/strict/any.rnc");
    pub(crate) const dml_chart: &str =
        include_str!("../../resources/rnc/ooxml/strict/dml-chart.rnc");
    pub(crate) const dml_chartDrawing: &str =
        include_str!("../../resources/rnc/ooxml/strict/dml-chartDrawing.rnc");
    pub(crate) const dml_diagram: &str =
        include_str!("../../resources/rnc/ooxml/strict/dml-diagram.rnc");
    pub(crate) const dml_lockedCanvas: &str =
        include_str!("../../resources/rnc/ooxml/strict/dml-lockedCanvas.rnc");
    pub(crate) const dml_main: &str = include_str!("../../resources/rnc/ooxml/strict/dml-main.rnc");
    pub(crate) const dml_picture: &str =
        include_str!("../../resources/rnc/ooxml/strict/dml-picture.rnc");
    pub(crate) const dml_spreadsheetDrawing: &str =
        include_str!("../../resources/rnc/ooxml/strict/dml-spreadsheetDrawing.rnc");
    pub(crate) const dml_wordprocessingDrawing: &str =
        include_str!("../../resources/rnc/ooxml/strict/dml-wordprocessingDrawing.rnc");
    pub(crate) const pml: &str = include_str!("../../resources/rnc/ooxml/strict/pml.rnc");
    pub(crate) const shared_additionalCharacteristics: &str =
        include_str!("../../resources/rnc/ooxml/strict/shared-additionalCharacteristics.rnc");
    pub(crate) const shared_bibliography: &str =
        include_str!("../../resources/rnc/ooxml/strict/shared-bibliography.rnc");
    pub(crate) const shared_commonSimpleTypes: &str =
        include_str!("../../resources/rnc/ooxml/strict/shared-commonSimpleTypes.rnc");
    pub(crate) const shared_customXmlDataProperties: &str =
        include_str!("../../resources/rnc/ooxml/strict/shared-customXmlDataProperties.rnc");
    pub(crate) const shared_customXmlSchemaProperties: &str =
        include_str!("../../resources/rnc/ooxml/strict/shared-customXmlSchemaProperties.rnc");
    pub(crate) const shared_documentPropertiesCustom: &str =
        include_str!("../../resources/rnc/ooxml/strict/shared-documentPropertiesCustom.rnc");
    pub(crate) const shared_documentPropertiesExtended: &str =
        include_str!("../../resources/rnc/ooxml/strict/shared-documentPropertiesExtended.rnc");
    pub(crate) const shared_documentPropertiesVariantTypes: &str =
        include_str!("../../resources/rnc/ooxml/strict/shared-documentPropertiesVariantTypes.rnc");
    pub(crate) const shared_math: &str =
        include_str!("../../resources/rnc/ooxml/strict/shared-math.rnc");
    pub(crate) const shared_relationshipReference: &str =
        include_str!("../../resources/rnc/ooxml/strict/shared-relationshipReference.rnc");
    pub(crate) const sml: &str = include_str!("../../resources/rnc/ooxml/strict/sml.rnc");
    pub(crate) const wml: &str = include_str!("../../resources/rnc/ooxml/strict/wml.rnc");
    pub(crate) const xml: &str = include_str!("../../resources/rnc/ooxml/strict/xml.rnc");

    /// `include` lookup table: RNC file name -> embedded content.
    pub(crate) const RESOURCES: &[(&str, &str)] = &[
        ("DrawingML_Chart.rnc", DrawingML_Chart),
        ("DrawingML_Chart_Drawing.rnc", DrawingML_Chart_Drawing),
        ("DrawingML_Diagram_Colors.rnc", DrawingML_Diagram_Colors),
        ("DrawingML_Diagram_Data.rnc", DrawingML_Diagram_Data),
        (
            "DrawingML_Diagram_Layout_Definition.rnc",
            DrawingML_Diagram_Layout_Definition,
        ),
        ("DrawingML_Diagram_Style.rnc", DrawingML_Diagram_Style),
        ("DrawingML_Table_Styles.rnc", DrawingML_Table_Styles),
        ("DrawingML_Theme.rnc", DrawingML_Theme),
        ("DrawingML_Theme_Override.rnc", DrawingML_Theme_Override),
        (
            "PresentationML_Comment_Authors.rnc",
            PresentationML_Comment_Authors,
        ),
        ("PresentationML_Comments.rnc", PresentationML_Comments),
        (
            "PresentationML_Handout_Master.rnc",
            PresentationML_Handout_Master,
        ),
        (
            "PresentationML_Notes_Master.rnc",
            PresentationML_Notes_Master,
        ),
        ("PresentationML_Notes_Slide.rnc", PresentationML_Notes_Slide),
        (
            "PresentationML_Presentation.rnc",
            PresentationML_Presentation,
        ),
        (
            "PresentationML_Presentation_Properties.rnc",
            PresentationML_Presentation_Properties,
        ),
        ("PresentationML_Slide.rnc", PresentationML_Slide),
        (
            "PresentationML_Slide_Layout.rnc",
            PresentationML_Slide_Layout,
        ),
        (
            "PresentationML_Slide_Master.rnc",
            PresentationML_Slide_Master,
        ),
        (
            "PresentationML_Slide_Synchronization_Data.rnc",
            PresentationML_Slide_Synchronization_Data,
        ),
        (
            "PresentationML_User-Defined_Tags.rnc",
            PresentationML_User_Defined_Tags,
        ),
        (
            "PresentationML_View_Properties.rnc",
            PresentationML_View_Properties,
        ),
        (
            "Shared_Additional_Characteristics.rnc",
            Shared_Additional_Characteristics,
        ),
        ("Shared_Bibliography.rnc", Shared_Bibliography),
        (
            "Shared_Custom_File_Properties.rnc",
            Shared_Custom_File_Properties,
        ),
        (
            "Shared_Custom_XML_Data_Storage_Properties.rnc",
            Shared_Custom_XML_Data_Storage_Properties,
        ),
        (
            "Shared_Extended_File_Properties.rnc",
            Shared_Extended_File_Properties,
        ),
        (
            "SpreadsheetML_Calculation_Chain.rnc",
            SpreadsheetML_Calculation_Chain,
        ),
        ("SpreadsheetML_Chartsheet.rnc", SpreadsheetML_Chartsheet),
        ("SpreadsheetML_Comments.rnc", SpreadsheetML_Comments),
        ("SpreadsheetML_Connections.rnc", SpreadsheetML_Connections),
        (
            "SpreadsheetML_Custom_XML_Mappings.rnc",
            SpreadsheetML_Custom_XML_Mappings,
        ),
        ("SpreadsheetML_Dialogsheet.rnc", SpreadsheetML_Dialogsheet),
        ("SpreadsheetML_Drawing.rnc", SpreadsheetML_Drawing),
        (
            "SpreadsheetML_External_Workbook_References.rnc",
            SpreadsheetML_External_Workbook_References,
        ),
        ("SpreadsheetML_Metadata.rnc", SpreadsheetML_Metadata),
        ("SpreadsheetML_Pivot_Table.rnc", SpreadsheetML_Pivot_Table),
        (
            "SpreadsheetML_Pivot_Table_Cache_Definition.rnc",
            SpreadsheetML_Pivot_Table_Cache_Definition,
        ),
        (
            "SpreadsheetML_Pivot_Table_Cache_Records.rnc",
            SpreadsheetML_Pivot_Table_Cache_Records,
        ),
        ("SpreadsheetML_Query_Table.rnc", SpreadsheetML_Query_Table),
        (
            "SpreadsheetML_Shared_String_Table.rnc",
            SpreadsheetML_Shared_String_Table,
        ),
        (
            "SpreadsheetML_Shared_Workbook_Revision_Headers.rnc",
            SpreadsheetML_Shared_Workbook_Revision_Headers,
        ),
        (
            "SpreadsheetML_Shared_Workbook_Revision_Log.rnc",
            SpreadsheetML_Shared_Workbook_Revision_Log,
        ),
        (
            "SpreadsheetML_Shared_Workbook_User_Data.rnc",
            SpreadsheetML_Shared_Workbook_User_Data,
        ),
        (
            "SpreadsheetML_Single_Cell_Table_Definitions.rnc",
            SpreadsheetML_Single_Cell_Table_Definitions,
        ),
        ("SpreadsheetML_Styles.rnc", SpreadsheetML_Styles),
        (
            "SpreadsheetML_Table_Definitions.rnc",
            SpreadsheetML_Table_Definitions,
        ),
        (
            "SpreadsheetML_Volatile_Dependencies.rnc",
            SpreadsheetML_Volatile_Dependencies,
        ),
        ("SpreadsheetML_Workbook.rnc", SpreadsheetML_Workbook),
        ("SpreadsheetML_Worksheet.rnc", SpreadsheetML_Worksheet),
        ("WordprocessingML_Comments.rnc", WordprocessingML_Comments),
        (
            "WordprocessingML_Document_Settings.rnc",
            WordprocessingML_Document_Settings,
        ),
        ("WordprocessingML_Endnotes.rnc", WordprocessingML_Endnotes),
        (
            "WordprocessingML_Font_Table.rnc",
            WordprocessingML_Font_Table,
        ),
        ("WordprocessingML_Footer.rnc", WordprocessingML_Footer),
        ("WordprocessingML_Footnotes.rnc", WordprocessingML_Footnotes),
        (
            "WordprocessingML_Glossary_Document.rnc",
            WordprocessingML_Glossary_Document,
        ),
        ("WordprocessingML_Header.rnc", WordprocessingML_Header),
        (
            "WordprocessingML_Mail_Merge_Recipient_Data.rnc",
            WordprocessingML_Mail_Merge_Recipient_Data,
        ),
        (
            "WordprocessingML_Main_Document.rnc",
            WordprocessingML_Main_Document,
        ),
        (
            "WordprocessingML_Numbering_Definitions.rnc",
            WordprocessingML_Numbering_Definitions,
        ),
        (
            "WordprocessingML_Style_Definitions.rnc",
            WordprocessingML_Style_Definitions,
        ),
        (
            "WordprocessingML_Web_Settings.rnc",
            WordprocessingML_Web_Settings,
        ),
        ("any.rnc", any),
        ("dml-chart.rnc", dml_chart),
        ("dml-chartDrawing.rnc", dml_chartDrawing),
        ("dml-diagram.rnc", dml_diagram),
        ("dml-lockedCanvas.rnc", dml_lockedCanvas),
        ("dml-main.rnc", dml_main),
        ("dml-picture.rnc", dml_picture),
        ("dml-spreadsheetDrawing.rnc", dml_spreadsheetDrawing),
        ("dml-wordprocessingDrawing.rnc", dml_wordprocessingDrawing),
        ("pml.rnc", pml),
        (
            "shared-additionalCharacteristics.rnc",
            shared_additionalCharacteristics,
        ),
        ("shared-bibliography.rnc", shared_bibliography),
        ("shared-commonSimpleTypes.rnc", shared_commonSimpleTypes),
        (
            "shared-customXmlDataProperties.rnc",
            shared_customXmlDataProperties,
        ),
        (
            "shared-customXmlSchemaProperties.rnc",
            shared_customXmlSchemaProperties,
        ),
        (
            "shared-documentPropertiesCustom.rnc",
            shared_documentPropertiesCustom,
        ),
        (
            "shared-documentPropertiesExtended.rnc",
            shared_documentPropertiesExtended,
        ),
        (
            "shared-documentPropertiesVariantTypes.rnc",
            shared_documentPropertiesVariantTypes,
        ),
        ("shared-math.rnc", shared_math),
        (
            "shared-relationshipReference.rnc",
            shared_relationshipReference,
        ),
        ("sml.rnc", sml),
        ("wml.rnc", wml),
        ("xml.rnc", xml),
    ];
}

pub(crate) mod transitional {
    pub(crate) const DrawingML_Chart: &str =
        include_str!("../../resources/rnc/ooxml/transitional/DrawingML_Chart.rnc");
    pub(crate) const DrawingML_Chart_Drawing: &str =
        include_str!("../../resources/rnc/ooxml/transitional/DrawingML_Chart_Drawing.rnc");
    pub(crate) const DrawingML_Diagram_Colors: &str =
        include_str!("../../resources/rnc/ooxml/transitional/DrawingML_Diagram_Colors.rnc");
    pub(crate) const DrawingML_Diagram_Data: &str =
        include_str!("../../resources/rnc/ooxml/transitional/DrawingML_Diagram_Data.rnc");
    pub(crate) const DrawingML_Diagram_Layout_Definition: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/DrawingML_Diagram_Layout_Definition.rnc"
    );
    pub(crate) const DrawingML_Diagram_Style: &str =
        include_str!("../../resources/rnc/ooxml/transitional/DrawingML_Diagram_Style.rnc");
    pub(crate) const DrawingML_Table_Styles: &str =
        include_str!("../../resources/rnc/ooxml/transitional/DrawingML_Table_Styles.rnc");
    pub(crate) const DrawingML_Theme: &str =
        include_str!("../../resources/rnc/ooxml/transitional/DrawingML_Theme.rnc");
    pub(crate) const DrawingML_Theme_Override: &str =
        include_str!("../../resources/rnc/ooxml/transitional/DrawingML_Theme_Override.rnc");
    pub(crate) const PresentationML_Comment_Authors: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_Comment_Authors.rnc");
    pub(crate) const PresentationML_Comments: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_Comments.rnc");
    pub(crate) const PresentationML_Handout_Master: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_Handout_Master.rnc");
    pub(crate) const PresentationML_Notes_Master: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_Notes_Master.rnc");
    pub(crate) const PresentationML_Notes_Slide: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_Notes_Slide.rnc");
    pub(crate) const PresentationML_Presentation: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_Presentation.rnc");
    pub(crate) const PresentationML_Presentation_Properties: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/PresentationML_Presentation_Properties.rnc"
    );
    pub(crate) const PresentationML_Slide: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_Slide.rnc");
    pub(crate) const PresentationML_Slide_Layout: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_Slide_Layout.rnc");
    pub(crate) const PresentationML_Slide_Master: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_Slide_Master.rnc");
    pub(crate) const PresentationML_Slide_Synchronization_Data: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/PresentationML_Slide_Synchronization_Data.rnc"
    );
    pub(crate) const PresentationML_User_Defined_Tags: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_User-Defined_Tags.rnc");
    pub(crate) const PresentationML_View_Properties: &str =
        include_str!("../../resources/rnc/ooxml/transitional/PresentationML_View_Properties.rnc");
    pub(crate) const Shared_Additional_Characteristics: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/Shared_Additional_Characteristics.rnc"
    );
    pub(crate) const Shared_Bibliography: &str =
        include_str!("../../resources/rnc/ooxml/transitional/Shared_Bibliography.rnc");
    pub(crate) const Shared_Custom_File_Properties: &str =
        include_str!("../../resources/rnc/ooxml/transitional/Shared_Custom_File_Properties.rnc");
    pub(crate) const Shared_Custom_XML_Data_Storage_Properties: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/Shared_Custom_XML_Data_Storage_Properties.rnc"
    );
    pub(crate) const Shared_Extended_File_Properties: &str =
        include_str!("../../resources/rnc/ooxml/transitional/Shared_Extended_File_Properties.rnc");
    pub(crate) const SpreadsheetML_Calculation_Chain: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Calculation_Chain.rnc");
    pub(crate) const SpreadsheetML_Chartsheet: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Chartsheet.rnc");
    pub(crate) const SpreadsheetML_Comments: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Comments.rnc");
    pub(crate) const SpreadsheetML_Connections: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Connections.rnc");
    pub(crate) const SpreadsheetML_Custom_XML_Mappings: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/SpreadsheetML_Custom_XML_Mappings.rnc"
    );
    pub(crate) const SpreadsheetML_Dialogsheet: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Dialogsheet.rnc");
    pub(crate) const SpreadsheetML_Drawing: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Drawing.rnc");
    pub(crate) const SpreadsheetML_External_Workbook_References: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/SpreadsheetML_External_Workbook_References.rnc"
    );
    pub(crate) const SpreadsheetML_Metadata: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Metadata.rnc");
    pub(crate) const SpreadsheetML_Pivot_Table: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Pivot_Table.rnc");
    pub(crate) const SpreadsheetML_Pivot_Table_Cache_Definition: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/SpreadsheetML_Pivot_Table_Cache_Definition.rnc"
    );
    pub(crate) const SpreadsheetML_Pivot_Table_Cache_Records: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/SpreadsheetML_Pivot_Table_Cache_Records.rnc"
    );
    pub(crate) const SpreadsheetML_Query_Table: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Query_Table.rnc");
    pub(crate) const SpreadsheetML_Shared_String_Table: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/SpreadsheetML_Shared_String_Table.rnc"
    );
    pub(crate) const SpreadsheetML_Shared_Workbook_Revision_Headers: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/SpreadsheetML_Shared_Workbook_Revision_Headers.rnc"
    );
    pub(crate) const SpreadsheetML_Shared_Workbook_Revision_Log: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/SpreadsheetML_Shared_Workbook_Revision_Log.rnc"
    );
    pub(crate) const SpreadsheetML_Shared_Workbook_User_Data: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/SpreadsheetML_Shared_Workbook_User_Data.rnc"
    );
    pub(crate) const SpreadsheetML_Single_Cell_Table_Definitions: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/SpreadsheetML_Single_Cell_Table_Definitions.rnc"
    );
    pub(crate) const SpreadsheetML_Styles: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Styles.rnc");
    pub(crate) const SpreadsheetML_Table_Definitions: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Table_Definitions.rnc");
    pub(crate) const SpreadsheetML_Volatile_Dependencies: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/SpreadsheetML_Volatile_Dependencies.rnc"
    );
    pub(crate) const SpreadsheetML_Workbook: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Workbook.rnc");
    pub(crate) const SpreadsheetML_Worksheet: &str =
        include_str!("../../resources/rnc/ooxml/transitional/SpreadsheetML_Worksheet.rnc");
    pub(crate) const VML_Drawing: &str =
        include_str!("../../resources/rnc/ooxml/transitional/VML_Drawing.rnc");
    pub(crate) const WordprocessingML_Comments: &str =
        include_str!("../../resources/rnc/ooxml/transitional/WordprocessingML_Comments.rnc");
    pub(crate) const WordprocessingML_Document_Settings: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/WordprocessingML_Document_Settings.rnc"
    );
    pub(crate) const WordprocessingML_Endnotes: &str =
        include_str!("../../resources/rnc/ooxml/transitional/WordprocessingML_Endnotes.rnc");
    pub(crate) const WordprocessingML_Font_Table: &str =
        include_str!("../../resources/rnc/ooxml/transitional/WordprocessingML_Font_Table.rnc");
    pub(crate) const WordprocessingML_Footer: &str =
        include_str!("../../resources/rnc/ooxml/transitional/WordprocessingML_Footer.rnc");
    pub(crate) const WordprocessingML_Footnotes: &str =
        include_str!("../../resources/rnc/ooxml/transitional/WordprocessingML_Footnotes.rnc");
    pub(crate) const WordprocessingML_Glossary_Document: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/WordprocessingML_Glossary_Document.rnc"
    );
    pub(crate) const WordprocessingML_Header: &str =
        include_str!("../../resources/rnc/ooxml/transitional/WordprocessingML_Header.rnc");
    pub(crate) const WordprocessingML_Mail_Merge_Recipient_Data: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/WordprocessingML_Mail_Merge_Recipient_Data.rnc"
    );
    pub(crate) const WordprocessingML_Main_Document: &str =
        include_str!("../../resources/rnc/ooxml/transitional/WordprocessingML_Main_Document.rnc");
    pub(crate) const WordprocessingML_Numbering_Definitions: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/WordprocessingML_Numbering_Definitions.rnc"
    );
    pub(crate) const WordprocessingML_Style_Definitions: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/WordprocessingML_Style_Definitions.rnc"
    );
    pub(crate) const WordprocessingML_Web_Settings: &str =
        include_str!("../../resources/rnc/ooxml/transitional/WordprocessingML_Web_Settings.rnc");
    pub(crate) const any: &str = include_str!("../../resources/rnc/ooxml/transitional/any.rnc");
    pub(crate) const dml_chart: &str =
        include_str!("../../resources/rnc/ooxml/transitional/dml-chart.rnc");
    pub(crate) const dml_chartDrawing: &str =
        include_str!("../../resources/rnc/ooxml/transitional/dml-chartDrawing.rnc");
    pub(crate) const dml_diagram: &str =
        include_str!("../../resources/rnc/ooxml/transitional/dml-diagram.rnc");
    pub(crate) const dml_lockedCanvas: &str =
        include_str!("../../resources/rnc/ooxml/transitional/dml-lockedCanvas.rnc");
    pub(crate) const dml_main: &str =
        include_str!("../../resources/rnc/ooxml/transitional/dml-main.rnc");
    pub(crate) const dml_picture: &str =
        include_str!("../../resources/rnc/ooxml/transitional/dml-picture.rnc");
    pub(crate) const dml_spreadsheetDrawing: &str =
        include_str!("../../resources/rnc/ooxml/transitional/dml-spreadsheetDrawing.rnc");
    pub(crate) const dml_wordprocessingDrawing: &str =
        include_str!("../../resources/rnc/ooxml/transitional/dml-wordprocessingDrawing.rnc");
    pub(crate) const pml: &str = include_str!("../../resources/rnc/ooxml/transitional/pml.rnc");
    pub(crate) const shared_additionalCharacteristics: &str =
        include_str!("../../resources/rnc/ooxml/transitional/shared-additionalCharacteristics.rnc");
    pub(crate) const shared_bibliography: &str =
        include_str!("../../resources/rnc/ooxml/transitional/shared-bibliography.rnc");
    pub(crate) const shared_commonSimpleTypes: &str =
        include_str!("../../resources/rnc/ooxml/transitional/shared-commonSimpleTypes.rnc");
    pub(crate) const shared_customXmlDataProperties: &str =
        include_str!("../../resources/rnc/ooxml/transitional/shared-customXmlDataProperties.rnc");
    pub(crate) const shared_customXmlSchemaProperties: &str =
        include_str!("../../resources/rnc/ooxml/transitional/shared-customXmlSchemaProperties.rnc");
    pub(crate) const shared_documentPropertiesCustom: &str =
        include_str!("../../resources/rnc/ooxml/transitional/shared-documentPropertiesCustom.rnc");
    pub(crate) const shared_documentPropertiesExtended: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/shared-documentPropertiesExtended.rnc"
    );
    pub(crate) const shared_documentPropertiesVariantTypes: &str = include_str!(
        "../../resources/rnc/ooxml/transitional/shared-documentPropertiesVariantTypes.rnc"
    );
    pub(crate) const shared_math: &str =
        include_str!("../../resources/rnc/ooxml/transitional/shared-math.rnc");
    pub(crate) const shared_relationshipReference: &str =
        include_str!("../../resources/rnc/ooxml/transitional/shared-relationshipReference.rnc");
    pub(crate) const sml: &str = include_str!("../../resources/rnc/ooxml/transitional/sml.rnc");
    pub(crate) const vml_main: &str =
        include_str!("../../resources/rnc/ooxml/transitional/vml-main.rnc");
    pub(crate) const vml_officeDrawing: &str =
        include_str!("../../resources/rnc/ooxml/transitional/vml-officeDrawing.rnc");
    pub(crate) const vml_presentationDrawing: &str =
        include_str!("../../resources/rnc/ooxml/transitional/vml-presentationDrawing.rnc");
    pub(crate) const vml_spreadsheetDrawing: &str =
        include_str!("../../resources/rnc/ooxml/transitional/vml-spreadsheetDrawing.rnc");
    pub(crate) const vml_wordprocessingDrawing: &str =
        include_str!("../../resources/rnc/ooxml/transitional/vml-wordprocessingDrawing.rnc");
    pub(crate) const wml: &str = include_str!("../../resources/rnc/ooxml/transitional/wml.rnc");
    pub(crate) const xml: &str = include_str!("../../resources/rnc/ooxml/transitional/xml.rnc");

    /// `include` lookup table: RNC file name -> embedded content.
    pub(crate) const RESOURCES: &[(&str, &str)] = &[
        ("DrawingML_Chart.rnc", DrawingML_Chart),
        ("DrawingML_Chart_Drawing.rnc", DrawingML_Chart_Drawing),
        ("DrawingML_Diagram_Colors.rnc", DrawingML_Diagram_Colors),
        ("DrawingML_Diagram_Data.rnc", DrawingML_Diagram_Data),
        (
            "DrawingML_Diagram_Layout_Definition.rnc",
            DrawingML_Diagram_Layout_Definition,
        ),
        ("DrawingML_Diagram_Style.rnc", DrawingML_Diagram_Style),
        ("DrawingML_Table_Styles.rnc", DrawingML_Table_Styles),
        ("DrawingML_Theme.rnc", DrawingML_Theme),
        ("DrawingML_Theme_Override.rnc", DrawingML_Theme_Override),
        (
            "PresentationML_Comment_Authors.rnc",
            PresentationML_Comment_Authors,
        ),
        ("PresentationML_Comments.rnc", PresentationML_Comments),
        (
            "PresentationML_Handout_Master.rnc",
            PresentationML_Handout_Master,
        ),
        (
            "PresentationML_Notes_Master.rnc",
            PresentationML_Notes_Master,
        ),
        ("PresentationML_Notes_Slide.rnc", PresentationML_Notes_Slide),
        (
            "PresentationML_Presentation.rnc",
            PresentationML_Presentation,
        ),
        (
            "PresentationML_Presentation_Properties.rnc",
            PresentationML_Presentation_Properties,
        ),
        ("PresentationML_Slide.rnc", PresentationML_Slide),
        (
            "PresentationML_Slide_Layout.rnc",
            PresentationML_Slide_Layout,
        ),
        (
            "PresentationML_Slide_Master.rnc",
            PresentationML_Slide_Master,
        ),
        (
            "PresentationML_Slide_Synchronization_Data.rnc",
            PresentationML_Slide_Synchronization_Data,
        ),
        (
            "PresentationML_User-Defined_Tags.rnc",
            PresentationML_User_Defined_Tags,
        ),
        (
            "PresentationML_View_Properties.rnc",
            PresentationML_View_Properties,
        ),
        (
            "Shared_Additional_Characteristics.rnc",
            Shared_Additional_Characteristics,
        ),
        ("Shared_Bibliography.rnc", Shared_Bibliography),
        (
            "Shared_Custom_File_Properties.rnc",
            Shared_Custom_File_Properties,
        ),
        (
            "Shared_Custom_XML_Data_Storage_Properties.rnc",
            Shared_Custom_XML_Data_Storage_Properties,
        ),
        (
            "Shared_Extended_File_Properties.rnc",
            Shared_Extended_File_Properties,
        ),
        (
            "SpreadsheetML_Calculation_Chain.rnc",
            SpreadsheetML_Calculation_Chain,
        ),
        ("SpreadsheetML_Chartsheet.rnc", SpreadsheetML_Chartsheet),
        ("SpreadsheetML_Comments.rnc", SpreadsheetML_Comments),
        ("SpreadsheetML_Connections.rnc", SpreadsheetML_Connections),
        (
            "SpreadsheetML_Custom_XML_Mappings.rnc",
            SpreadsheetML_Custom_XML_Mappings,
        ),
        ("SpreadsheetML_Dialogsheet.rnc", SpreadsheetML_Dialogsheet),
        ("SpreadsheetML_Drawing.rnc", SpreadsheetML_Drawing),
        (
            "SpreadsheetML_External_Workbook_References.rnc",
            SpreadsheetML_External_Workbook_References,
        ),
        ("SpreadsheetML_Metadata.rnc", SpreadsheetML_Metadata),
        ("SpreadsheetML_Pivot_Table.rnc", SpreadsheetML_Pivot_Table),
        (
            "SpreadsheetML_Pivot_Table_Cache_Definition.rnc",
            SpreadsheetML_Pivot_Table_Cache_Definition,
        ),
        (
            "SpreadsheetML_Pivot_Table_Cache_Records.rnc",
            SpreadsheetML_Pivot_Table_Cache_Records,
        ),
        ("SpreadsheetML_Query_Table.rnc", SpreadsheetML_Query_Table),
        (
            "SpreadsheetML_Shared_String_Table.rnc",
            SpreadsheetML_Shared_String_Table,
        ),
        (
            "SpreadsheetML_Shared_Workbook_Revision_Headers.rnc",
            SpreadsheetML_Shared_Workbook_Revision_Headers,
        ),
        (
            "SpreadsheetML_Shared_Workbook_Revision_Log.rnc",
            SpreadsheetML_Shared_Workbook_Revision_Log,
        ),
        (
            "SpreadsheetML_Shared_Workbook_User_Data.rnc",
            SpreadsheetML_Shared_Workbook_User_Data,
        ),
        (
            "SpreadsheetML_Single_Cell_Table_Definitions.rnc",
            SpreadsheetML_Single_Cell_Table_Definitions,
        ),
        ("SpreadsheetML_Styles.rnc", SpreadsheetML_Styles),
        (
            "SpreadsheetML_Table_Definitions.rnc",
            SpreadsheetML_Table_Definitions,
        ),
        (
            "SpreadsheetML_Volatile_Dependencies.rnc",
            SpreadsheetML_Volatile_Dependencies,
        ),
        ("SpreadsheetML_Workbook.rnc", SpreadsheetML_Workbook),
        ("SpreadsheetML_Worksheet.rnc", SpreadsheetML_Worksheet),
        ("VML_Drawing.rnc", VML_Drawing),
        ("WordprocessingML_Comments.rnc", WordprocessingML_Comments),
        (
            "WordprocessingML_Document_Settings.rnc",
            WordprocessingML_Document_Settings,
        ),
        ("WordprocessingML_Endnotes.rnc", WordprocessingML_Endnotes),
        (
            "WordprocessingML_Font_Table.rnc",
            WordprocessingML_Font_Table,
        ),
        ("WordprocessingML_Footer.rnc", WordprocessingML_Footer),
        ("WordprocessingML_Footnotes.rnc", WordprocessingML_Footnotes),
        (
            "WordprocessingML_Glossary_Document.rnc",
            WordprocessingML_Glossary_Document,
        ),
        ("WordprocessingML_Header.rnc", WordprocessingML_Header),
        (
            "WordprocessingML_Mail_Merge_Recipient_Data.rnc",
            WordprocessingML_Mail_Merge_Recipient_Data,
        ),
        (
            "WordprocessingML_Main_Document.rnc",
            WordprocessingML_Main_Document,
        ),
        (
            "WordprocessingML_Numbering_Definitions.rnc",
            WordprocessingML_Numbering_Definitions,
        ),
        (
            "WordprocessingML_Style_Definitions.rnc",
            WordprocessingML_Style_Definitions,
        ),
        (
            "WordprocessingML_Web_Settings.rnc",
            WordprocessingML_Web_Settings,
        ),
        ("any.rnc", any),
        ("dml-chart.rnc", dml_chart),
        ("dml-chartDrawing.rnc", dml_chartDrawing),
        ("dml-diagram.rnc", dml_diagram),
        ("dml-lockedCanvas.rnc", dml_lockedCanvas),
        ("dml-main.rnc", dml_main),
        ("dml-picture.rnc", dml_picture),
        ("dml-spreadsheetDrawing.rnc", dml_spreadsheetDrawing),
        ("dml-wordprocessingDrawing.rnc", dml_wordprocessingDrawing),
        ("pml.rnc", pml),
        (
            "shared-additionalCharacteristics.rnc",
            shared_additionalCharacteristics,
        ),
        ("shared-bibliography.rnc", shared_bibliography),
        ("shared-commonSimpleTypes.rnc", shared_commonSimpleTypes),
        (
            "shared-customXmlDataProperties.rnc",
            shared_customXmlDataProperties,
        ),
        (
            "shared-customXmlSchemaProperties.rnc",
            shared_customXmlSchemaProperties,
        ),
        (
            "shared-documentPropertiesCustom.rnc",
            shared_documentPropertiesCustom,
        ),
        (
            "shared-documentPropertiesExtended.rnc",
            shared_documentPropertiesExtended,
        ),
        (
            "shared-documentPropertiesVariantTypes.rnc",
            shared_documentPropertiesVariantTypes,
        ),
        ("shared-math.rnc", shared_math),
        (
            "shared-relationshipReference.rnc",
            shared_relationshipReference,
        ),
        ("sml.rnc", sml),
        ("vml-main.rnc", vml_main),
        ("vml-officeDrawing.rnc", vml_officeDrawing),
        ("vml-presentationDrawing.rnc", vml_presentationDrawing),
        ("vml-spreadsheetDrawing.rnc", vml_spreadsheetDrawing),
        ("vml-wordprocessingDrawing.rnc", vml_wordprocessingDrawing),
        ("wml.rnc", wml),
        ("xml.rnc", xml),
    ];
}
