//! SpreadsheetML (an Excel workbook, the `.xlsx` family) part support.
//!
//! This bridges the OPC [`Package`](super::Package) to the SpreadsheetML
//! workbook model in [`crate::ooxml::spreadsheetml`]. A SpreadsheetML
//! workbook is stored in the package as:
//!
//! - the workbook part `xl/workbook.xml`, whose media type is the
//!   well-known `application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml`;
//! - a relationship of type
//!   `http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument`
//!   (strict) or
//!   `http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument`
//!   (transitional) from the package to that part;
//! - one worksheet part per sheet declared by the workbook, whose media type
//!   is `application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml`,
//!   referenced from the workbook part through the relationship `Id` recorded
//!   in each sheet's `r:id` attribute;
//! - optionally, a shared string table part `xl/sharedStrings.xml` and a
//!   styles part `xl/styles.xml`, referenced from the workbook part through
//!   the `sharedStrings` and `styles` relationship types;
//! - optionally, a DrawingML theme part `xl/theme/theme1.xml`, referenced
//!   from the workbook part through the `theme` relationship type;
//! - optionally, one comments part `xl/comments{n}.xml` per worksheet that
//!   contains comments, whose media type is
//!   `application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml`,
//!   referenced from the worksheet part through the `comments` relationship
//!   type (written in `xl/_rels/sheet{n}.xml.rels`);
//! - optionally, one DrawingML chart part `xl/charts/chart{n}.xml`, whose
//!   media type is
//!   `application/vnd.openxmlformats-officedocument.drawingml.chart+xml`,
//!   referenced from the worksheet part through the `chart` relationship type
//!   (written in `xl/_rels/sheet{n}.xml.rels`).
//!
//! [`SpreadsheetML::from_package`] resolves the workbook part through the
//! `officeDocument` relationship, validates it against the correct schema for
//! the conformance class, and maps it to the model. [`SpreadsheetML::to_package`]
//! performs the inverse.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 (Open Packaging Conventions)
//! - ISO/IEC 29500-1:2021, Clause 18 (SpreadsheetML)

use anyxml::uri::URIString;

use crate::ooxml::ConformanceClass;
use crate::ooxml::drawingml_chart::ChartSpace;
use crate::ooxml::spreadsheetml::{
    Comments, SharedStringTable, Sheet, Styles, Workbook, Worksheet,
};
use crate::ooxml::theme::Theme;
use crate::opc::{
    content_types::ContentTypes,
    error::PackageError,
    part::Part,
    relationships::{Relationship, RelationshipMode, Relationships},
};

/// The workbook part name of a SpreadsheetML package.
pub const SPREADSHEETML_WORKBOOK_PART_NAME: &str = "xl/workbook.xml";

/// The media type of a SpreadsheetML workbook part.
pub const SPREADSHEETML_SHEET_MAIN_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";

/// The media type of a SpreadsheetML worksheet part.
pub const SPREADSHEETML_WORKSHEET_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";

/// The office-document relationship type that names the workbook part (strict).
pub const OFFICE_DOCUMENT_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument";

/// The office-document relationship type that names the workbook part
/// (transitional).
pub const OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

/// The worksheet relationship type that names a worksheet part (strict).
pub const WORKSHEET_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/worksheet";

/// The worksheet relationship type that names a worksheet part
/// (transitional).
pub const WORKSHEET_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";

/// The part name of the shared string table of a SpreadsheetML package.
pub const SPREADSHEETML_SHARED_STRINGS_PART_NAME: &str = "xl/sharedStrings.xml";

/// The media type of a SpreadsheetML shared string table part.
pub const SPREADSHEETML_SHARED_STRINGS_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml";

/// The shared-strings relationship type that names the shared string table
/// part (strict).
pub const SHARED_STRINGS_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/sharedStrings";

/// The shared-strings relationship type that names the shared string table
/// part (transitional).
pub const SHARED_STRINGS_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings";

/// The part name of the styles part of a SpreadsheetML package.
pub const SPREADSHEETML_STYLES_PART_NAME: &str = "xl/styles.xml";

/// The media type of a SpreadsheetML styles part.
pub const SPREADSHEETML_STYLES_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml";

/// The styles relationship type that names the styles part (strict).
pub const STYLES_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/styles";

/// The styles relationship type that names the styles part (transitional).
pub const STYLES_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";

/// The part name of the DrawingML theme of a SpreadsheetML package.
pub const SPREADSHEETML_THEME_PART_NAME: &str = "xl/theme/theme1.xml";

/// The media type of a DrawingML theme part.
pub const SPREADSHEETML_THEME_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.drawingml.theme+xml";

/// The theme relationship type that names the theme part (strict).
pub const THEME_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/theme";

/// The theme relationship type that names the theme part (transitional).
pub const THEME_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";

/// The media type of a SpreadsheetML comments part.
pub const SPREADSHEETML_COMMENTS_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml";

/// The comments relationship type that names a comments part (strict).
pub const COMMENTS_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/comments";

/// The comments relationship type that names a comments part
/// (transitional).
pub const COMMENTS_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments";

/// The media type of a DrawingML chart part.
pub const SPREADSHEETML_CHART_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.drawingml.chart+xml";

/// The chart relationship type that names a chart part (strict).
pub const CHART_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/chart";

/// The chart relationship type that names a chart part (transitional).
pub const CHART_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart";

/// The drawing relationship type that names a drawing part (strict).
pub const DRAWING_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/drawing";

/// The drawing relationship type that names a drawing part (transitional).
pub const DRAWING_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing";

/// The part name of the chart part of the worksheet at `index` in the
/// workbook's sheet table (0-based).
///
/// # Examples
/// ```
/// # use roox::opc::spreadsheetml::spreadsheetml_chart_part_name;
/// assert_eq!(spreadsheetml_chart_part_name(0), "xl/charts/chart1.xml");
/// ```
pub fn spreadsheetml_chart_part_name(index: usize) -> String {
    format!("xl/charts/chart{}.xml", index + 1)
}

/// The part name of the worksheet part of the worksheet at `index` in the
/// workbook's sheet table (0-based).
///
/// # Examples
/// ```
/// # use roox::opc::spreadsheetml::spreadsheetml_worksheet_part_name;
/// assert_eq!(spreadsheetml_worksheet_part_name(0), "xl/worksheets/sheet1.xml");
/// ```
pub fn spreadsheetml_worksheet_part_name(index: usize) -> String {
    format!("xl/worksheets/sheet{}.xml", index + 1)
}

/// The part name of the comments part of the worksheet at `index` in the
/// workbook's sheet table (0-based).
///
/// # Examples
/// ```
/// # use roox::opc::spreadsheetml::spreadsheetml_comments_part_name;
/// assert_eq!(spreadsheetml_comments_part_name(0), "xl/comments1.xml");
/// assert_eq!(spreadsheetml_comments_part_name(1), "xl/comments2.xml");
/// ```
pub fn spreadsheetml_comments_part_name(index: usize) -> String {
    format!("xl/comments{}.xml", index + 1)
}

/// An Office Open XML SpreadsheetML workbook (an Excel workbook).
///
/// Hold one to build, read, and write SpreadsheetML content from and to an
/// OPC package. The workbook part carries the sheet table; the worksheet parts
/// and the optional shared string table and styles parts are written alongside
/// it and resolved back through the workbook part's relationships.
#[derive(Debug)]
pub struct SpreadsheetML {
    /// The workbook model.
    workbook: Workbook,
    /// The conformance class, mirroring `workbook.conformance`.
    conformance: ConformanceClass,
    /// The relationship `Id` used to reference the workbook part from the
    /// package when writing.
    workbook_rid: String,
    /// The relationship `Id` of each sheet entry in the workbook's sheet
    /// table, in order. Each references the sheet's worksheet part
    /// `xl/worksheets/sheet{index + 1}.xml`. When the workbook was read from
    /// a package, these are the producer's `r:id` values; when the workbook
    /// was built through [`SpreadsheetML::push_sheet`], they are assigned
    /// sequentially from `rId2`.
    sheet_rids: Vec<String>,
    /// The worksheet models, one per entry of the workbook's sheet table, in
    /// order.
    worksheets: Vec<Worksheet>,
    /// The shared string table, if the workbook declares string cells.
    shared_strings: SharedStringTable,
    /// The styles part, if the workbook declares any formatting.
    styles: Styles,
    /// The DrawingML theme part, if the workbook declares one.
    theme: Theme,
    /// The comments parts, one per entry of the workbook's sheet table that
    /// declares comments, in sheet-table order. A sheet's comments part is
    /// only written when its `Comments` model holds at least one comment.
    comments: Vec<Comments>,
    /// The DrawingML chart parts, one per entry of the workbook's sheet table
    /// that declares a chart, in sheet-table order. A sheet's chart part is
    /// only written when its [`ChartSpace`] model holds a chart.
    charts: Vec<ChartSpace>,
}

impl SpreadsheetML {
    /// Create a new, empty workbook with the given conformance class.
    pub fn new(conformance: ConformanceClass) -> Self {
        Self {
            workbook: Workbook::with_conformance(conformance),
            conformance,
            workbook_rid: "rId1".into(),
            sheet_rids: Vec::new(),
            worksheets: Vec::new(),
            shared_strings: SharedStringTable::with_conformance(conformance),
            styles: Styles::with_conformance(conformance),
            theme: Theme::with_conformance(conformance),
            comments: Vec::new(),
            charts: Vec::new(),
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// The underlying SpreadsheetML workbook model.
    pub fn workbook(&self) -> &Workbook {
        &self.workbook
    }

    /// The underlying SpreadsheetML workbook model, mutably.
    pub fn workbook_mut(&mut self) -> &mut Workbook {
        &mut self.workbook
    }

    /// The shared string table.
    pub fn shared_strings(&self) -> &SharedStringTable {
        &self.shared_strings
    }

    /// The shared string table, mutably.
    pub fn shared_strings_mut(&mut self) -> &mut SharedStringTable {
        &mut self.shared_strings
    }

    /// The styles part.
    pub fn styles(&self) -> &Styles {
        &self.styles
    }

    /// The styles part, mutably.
    pub fn styles_mut(&mut self) -> &mut Styles {
        &mut self.styles
    }

    /// The DrawingML theme part.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// The DrawingML theme part, mutably.
    pub fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }

    /// The comments part model of the worksheet at `index` in the workbook's
    /// sheet table. A comments part is only written when the model holds at
    /// least one comment.
    pub fn comments(&self, index: usize) -> Option<&Comments> {
        self.comments.get(index)
    }

    /// The comments part model of the worksheet at `index` in the workbook's
    /// sheet table, mutably.
    pub fn comments_mut(&mut self, index: usize) -> Option<&mut Comments> {
        self.comments.get_mut(index)
    }

    /// The DrawingML chart part model of the worksheet at `index` in the
    /// workbook's sheet table. A chart part is only written when the model
    /// holds a chart.
    pub fn chart(&self, index: usize) -> Option<&ChartSpace> {
        self.charts.get(index)
    }

    /// The DrawingML chart part model of the worksheet at `index` in the
    /// workbook's sheet table, mutably.
    pub fn chart_mut(&mut self, index: usize) -> Option<&mut ChartSpace> {
        self.charts.get_mut(index)
    }

    /// Declare a sheet on the workbook and assign the relationship `Id` that
    /// will reference its worksheet part. Returns the assigned `Id`.
    ///
    /// `sheet_id` is the sheet table's `sheetId` attribute; the worksheet part
    /// is written as `xl/worksheets/sheet{n}.xml`, where `n` is the 1-based
    /// position of the sheet in the sheet table.
    pub fn push_sheet(&mut self, name: impl Into<String>, sheet_id: u64) -> String {
        let r_id = format!("rId{}", self.sheet_rids.len() + 2);
        let sheet = Sheet::new(name.into(), sheet_id, r_id.clone());
        self.workbook.sheets_mut().push(sheet);
        self.sheet_rids.push(r_id.clone());
        self.worksheets
            .push(Worksheet::with_conformance(self.conformance));
        self.comments
            .push(Comments::with_conformance(self.conformance));
        self.charts
            .push(ChartSpace::with_conformance(self.conformance));
        r_id
    }

    /// The worksheet of the sheet at `index` in the workbook's sheet table.
    pub fn worksheet(&self, index: usize) -> Option<&Worksheet> {
        self.worksheets.get(index)
    }

    /// The worksheet of the sheet at `index` in the workbook's sheet table,
    /// mutably.
    pub fn worksheet_mut(&mut self, index: usize) -> Option<&mut Worksheet> {
        self.worksheets.get_mut(index)
    }

    /// The worksheet models, one per entry of the workbook's sheet table.
    pub fn worksheets(&self) -> &[Worksheet] {
        &self.worksheets
    }

    /// The lowest relationship `Id` (`rIdN`, N starting at 1) that is not
    /// already present in `rels`.
    fn next_r_id(rels: &Relationships) -> String {
        let mut n = 1;
        while rels.by_id(&format!("rId{n}")).is_some() {
            n += 1;
        }
        format!("rId{n}")
    }

    /// Write this workbook to an OPC package, producing a fully-populated
    /// package (Media Types, root relationships, the workbook part, and a
    /// placeholder part for every declared sheet).
    ///
    /// The returned package's `base_uri` is `base_uri`, its Media Types stream
    /// declares the workbook part's media type, and its root relationships name
    /// the workbook part with the `officeDocument` relationship type.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the package base URI is not absolute, if an
    /// XML or ZIP operation fails, or if any underlying OOXML operation fails.
    pub fn to_package(&self, base_uri: &URIString) -> Result<crate::opc::Package, PackageError> {
        use crate::opc::Package;

        if !base_uri.is_absolute() {
            return Err(PackageError::BaseURINotAbsolute);
        }

        let workbook_xml = self.workbook.to_xml();

        let mut package = Package::new(base_uri)?;

        let mut content_types = ContentTypes::default();
        content_types.set_default(
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        );
        content_types.set_override(
            SPREADSHEETML_WORKBOOK_PART_NAME,
            SPREADSHEETML_SHEET_MAIN_MEDIA_TYPE,
        );
        if !self.shared_strings.strings().is_empty() {
            content_types.set_override(
                SPREADSHEETML_SHARED_STRINGS_PART_NAME,
                SPREADSHEETML_SHARED_STRINGS_MEDIA_TYPE,
            );
        }
        if !self.styles.is_empty() {
            content_types.set_override(
                SPREADSHEETML_STYLES_PART_NAME,
                SPREADSHEETML_STYLES_MEDIA_TYPE,
            );
        }
        if !self.theme.is_empty() {
            content_types.set_override(
                SPREADSHEETML_THEME_PART_NAME,
                SPREADSHEETML_THEME_MEDIA_TYPE,
            );
        }
        for (index, comments) in self.comments.iter().enumerate() {
            if !comments.comments().is_empty() {
                content_types.set_override(
                    spreadsheetml_comments_part_name(index),
                    SPREADSHEETML_COMMENTS_MEDIA_TYPE,
                );
            }
        }
        for (index, chart) in self.charts.iter().enumerate() {
            if chart.chart().is_some() {
                content_types.set_override(
                    spreadsheetml_chart_part_name(index),
                    SPREADSHEETML_CHART_MEDIA_TYPE,
                );
            }
        }
        package.replace_content_types(content_types);

        let relationship_type = match self.conformance {
            ConformanceClass::Strict => OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let worksheet_relationship_type = match self.conformance {
            ConformanceClass::Strict => WORKSHEET_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => WORKSHEET_RELATIONSHIP_TYPE_TRANSITIONAL,
        };

        let mut root = Relationships::new(base_uri, "")?;
        root.insert(Relationship::new(
            self.workbook_rid.clone(),
            relationship_type,
            SPREADSHEETML_WORKBOOK_PART_NAME,
            RelationshipMode::Internal,
        )?);
        package.replace_root_relationships(root);

        // The worksheet parts are referenced from the workbook part through
        // their relationships, written in `xl/_rels/workbook.xml.rels`.
        let mut workbook_rels = Relationships::new(base_uri, SPREADSHEETML_WORKBOOK_PART_NAME)?;
        let comments_relationship_type = match self.conformance {
            ConformanceClass::Strict => COMMENTS_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => COMMENTS_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let chart_relationship_type = match self.conformance {
            ConformanceClass::Strict => CHART_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => CHART_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        for (index, r_id) in self.sheet_rids.iter().enumerate() {
            let part_name = format!("worksheets/sheet{}.xml", index + 1);
            workbook_rels.insert(Relationship::new(
                r_id.clone(),
                worksheet_relationship_type,
                &part_name,
                RelationshipMode::Internal,
            )?);
            if !self.comments[index].comments().is_empty() {
                let mut sheet_rels = Relationships::new(base_uri, format!("xl/{part_name}"))?;
                sheet_rels.insert(Relationship::new(
                    "rId1",
                    comments_relationship_type,
                    format!("../comments{}.xml", index + 1),
                    RelationshipMode::Internal,
                )?);
                package.insert_relationships(format!("xl/{part_name}"), sheet_rels);
            }
            if self.charts[index].chart().is_some() {
                let mut sheet_rels = Relationships::new(base_uri, format!("xl/{part_name}"))?;
                sheet_rels.insert(Relationship::new(
                    "rId2",
                    chart_relationship_type,
                    format!("../charts/chart{}.xml", index + 1),
                    RelationshipMode::Internal,
                )?);
                package.insert_relationships(format!("xl/{part_name}"), sheet_rels);
            }
        }
        let shared_strings_relationship_type = match self.conformance {
            ConformanceClass::Strict => SHARED_STRINGS_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => SHARED_STRINGS_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        if !self.shared_strings.strings().is_empty() {
            let shared_strings_rid = Self::next_r_id(&workbook_rels);
            workbook_rels.insert(Relationship::new(
                shared_strings_rid,
                shared_strings_relationship_type,
                "sharedStrings.xml",
                RelationshipMode::Internal,
            )?);
        }
        let styles_relationship_type = match self.conformance {
            ConformanceClass::Strict => STYLES_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => STYLES_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        if !self.styles.is_empty() {
            let styles_rid = Self::next_r_id(&workbook_rels);
            workbook_rels.insert(Relationship::new(
                styles_rid,
                styles_relationship_type,
                "styles.xml",
                RelationshipMode::Internal,
            )?);
        }
        let theme_relationship_type = match self.conformance {
            ConformanceClass::Strict => THEME_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => THEME_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        if !self.theme.is_empty() {
            let theme_rid = Self::next_r_id(&workbook_rels);
            workbook_rels.insert(Relationship::new(
                theme_rid,
                theme_relationship_type,
                "theme/theme1.xml",
                RelationshipMode::Internal,
            )?);
        }
        package.insert_relationships(SPREADSHEETML_WORKBOOK_PART_NAME, workbook_rels);

        let workbook_part = Part::new(
            SPREADSHEETML_WORKBOOK_PART_NAME,
            Some(SPREADSHEETML_SHEET_MAIN_MEDIA_TYPE),
            workbook_xml,
        );
        package.insert_part(workbook_part);

        for (index, worksheet) in self.worksheets.iter().enumerate() {
            let part_name = spreadsheetml_worksheet_part_name(index);
            let worksheet_part = Part::new(
                &part_name,
                Some(SPREADSHEETML_WORKSHEET_MEDIA_TYPE),
                worksheet.to_xml(),
            );
            package.insert_part(worksheet_part);
        }

        if !self.shared_strings.strings().is_empty() {
            let shared_strings_part = Part::new(
                SPREADSHEETML_SHARED_STRINGS_PART_NAME,
                Some(SPREADSHEETML_SHARED_STRINGS_MEDIA_TYPE),
                self.shared_strings.to_xml(),
            );
            package.insert_part(shared_strings_part);
        }

        if !self.styles.is_empty() {
            let styles_part = Part::new(
                SPREADSHEETML_STYLES_PART_NAME,
                Some(SPREADSHEETML_STYLES_MEDIA_TYPE),
                self.styles.to_xml(),
            );
            package.insert_part(styles_part);
        }

        if !self.theme.is_empty() {
            let theme_part = Part::new(
                SPREADSHEETML_THEME_PART_NAME,
                Some(SPREADSHEETML_THEME_MEDIA_TYPE),
                self.theme.to_xml(),
            );
            package.insert_part(theme_part);
        }

        for (index, comments) in self.comments.iter().enumerate() {
            if !comments.comments().is_empty() {
                let comments_part = Part::new(
                    spreadsheetml_comments_part_name(index),
                    Some(SPREADSHEETML_COMMENTS_MEDIA_TYPE),
                    comments.to_xml(),
                );
                package.insert_part(comments_part);
            }
        }

        for (index, chart) in self.charts.iter().enumerate() {
            if chart.chart().is_some() {
                let chart_part = Part::new(
                    spreadsheetml_chart_part_name(index),
                    Some(SPREADSHEETML_CHART_MEDIA_TYPE),
                    chart.to_xml(),
                );
                package.insert_part(chart_part);
            }
        }

        Ok(package)
    }

    /// Read a SpreadsheetML workbook from an OPC package.
    ///
    /// The workbook part is resolved via the package's `officeDocument`
    /// relationship, validated against the schema for the specified
    /// conformance class, and mapped to the model.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the package is malformed, the workbook part
    /// is not present or cannot be resolved, or the part's XML does not
    /// validate.
    pub fn from_package(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Self, PackageError> {
        let part = Self::resolve_workbook_part(package).ok_or_else(|| {
            PackageError::MissingRequiredPart(
                "officeDocument relationship to the workbook part".to_string(),
            )
        })?;
        let xml = part.text()?;
        let workbook = Workbook::from_xml(xml, conformance)?;
        let sheet_rids = workbook
            .sheets()
            .sheets()
            .iter()
            .map(|s| s.r_id().format().to_string())
            .collect();
        let worksheets = Self::resolve_worksheets(package, &workbook, conformance)?;
        let shared_strings = Self::resolve_shared_strings(package, conformance)?;
        let styles = Self::resolve_styles(package, conformance)?;
        let theme = Self::resolve_theme(package, conformance)?;
        let comments = Self::resolve_comments(package, worksheets.len(), conformance)?;
        let charts = Self::resolve_charts(package, worksheets.len(), conformance)?;
        Ok(Self {
            workbook,
            conformance,
            workbook_rid: "rId1".into(),
            sheet_rids,
            worksheets,
            shared_strings,
            styles,
            theme,
            comments,
            charts,
        })
    }

    /// Resolve the workbook part of a SpreadsheetML package, using the
    /// package's `officeDocument` relationship to find its part name.
    fn resolve_workbook_part(package: &crate::opc::Package) -> Option<&Part> {
        let part_name = Self::workbook_part_name(package)?;
        package.part(&part_name)
    }

    /// Resolve one worksheet model per entry of the workbook's sheet table, in
    /// order, through the workbook part's `worksheet` relationships (matched
    /// by each sheet's `r:id`).
    fn resolve_worksheets(
        package: &crate::opc::Package,
        workbook: &Workbook,
        conformance: ConformanceClass,
    ) -> Result<Vec<Worksheet>, PackageError> {
        let Some(workbook_part_name) = Self::workbook_part_name(package) else {
            return Ok(Vec::new());
        };
        let Some(rels) = package.relationships_of(&workbook_part_name) else {
            return Ok(Vec::new());
        };
        let is_worksheet = |r: &&Relationship| {
            r.r#type() == WORKSHEET_RELATIONSHIP_TYPE
                || r.r#type() == WORKSHEET_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let mut worksheets = Vec::new();
        for sheet in workbook.sheets().sheets() {
            let r_id: &str = sheet.r_id().format();
            let Some(rel) = rels.iter().find(|r| r.id() == r_id && is_worksheet(r)) else {
                return Err(PackageError::MissingRequiredPart(format!(
                    "worksheet relationship {r_id} of sheet {}",
                    sheet.name().format()
                )));
            };
            let part_name = rels.resolved(rel)?;
            let Some(part) = package.part(&part_name) else {
                return Err(PackageError::MissingRequiredPart(part_name));
            };
            let xml = part.text()?;
            worksheets.push(Worksheet::from_xml(xml, conformance)?);
        }
        Ok(worksheets)
    }

    /// Resolve the shared string table part of a SpreadsheetML package, using
    /// the workbook part's `sharedStrings` relationship to find its part name.
    /// Returns an empty table when the relationship is absent.
    fn resolve_shared_strings(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<SharedStringTable, PackageError> {
        let Some(workbook_part_name) = Self::workbook_part_name(package) else {
            return Ok(SharedStringTable::with_conformance(conformance));
        };
        let Some(rels) = package.relationships_of(&workbook_part_name) else {
            return Ok(SharedStringTable::with_conformance(conformance));
        };
        let is_shared_strings = |r: &&Relationship| {
            r.r#type() == SHARED_STRINGS_RELATIONSHIP_TYPE
                || r.r#type() == SHARED_STRINGS_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(is_shared_strings) else {
            return Ok(SharedStringTable::with_conformance(conformance));
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Err(PackageError::MissingRequiredPart(part_name));
        };
        let xml = part.text()?;
        Ok(SharedStringTable::from_xml(xml, conformance)?)
    }

    /// Resolve the styles part of a SpreadsheetML package, using the workbook
    /// part's `styles` relationship to find its part name. Returns an empty
    /// styles part when the relationship is absent.
    fn resolve_styles(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Styles, PackageError> {
        let Some(workbook_part_name) = Self::workbook_part_name(package) else {
            return Ok(Styles::with_conformance(conformance));
        };
        let Some(rels) = package.relationships_of(&workbook_part_name) else {
            return Ok(Styles::with_conformance(conformance));
        };
        let is_styles = |r: &&Relationship| {
            r.r#type() == STYLES_RELATIONSHIP_TYPE
                || r.r#type() == STYLES_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(is_styles) else {
            return Ok(Styles::with_conformance(conformance));
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Err(PackageError::MissingRequiredPart(part_name));
        };
        let xml = part.text()?;
        Ok(Styles::from_xml(xml, conformance)?)
    }

    /// Resolve the DrawingML theme part of a SpreadsheetML package, using the
    /// workbook part's `theme` relationship to find its part name. Returns an
    /// empty theme when the relationship is absent.
    fn resolve_theme(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Theme, PackageError> {
        let Some(workbook_part_name) = Self::workbook_part_name(package) else {
            return Ok(Theme::with_conformance(conformance));
        };
        let Some(rels) = package.relationships_of(&workbook_part_name) else {
            return Ok(Theme::with_conformance(conformance));
        };
        let is_theme = |r: &&Relationship| {
            r.r#type() == THEME_RELATIONSHIP_TYPE
                || r.r#type() == THEME_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(is_theme) else {
            return Ok(Theme::with_conformance(conformance));
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Err(PackageError::MissingRequiredPart(part_name));
        };
        let xml = part.text()?;
        Ok(Theme::from_xml(xml, conformance)?)
    }

    /// Resolve the comments part of each worksheet of a SpreadsheetML
    /// package, using each worksheet part's `comments` relationship to find
    /// its part name. Returns an empty comments model for worksheets without
    /// a `comments` relationship.
    fn resolve_comments(
        package: &crate::opc::Package,
        worksheet_count: usize,
        conformance: ConformanceClass,
    ) -> Result<Vec<Comments>, PackageError> {
        let mut comments = Vec::with_capacity(worksheet_count);
        for index in 0..worksheet_count {
            let part_name = spreadsheetml_worksheet_part_name(index);
            let Some(rels) = package.relationships_of(&part_name) else {
                comments.push(Comments::with_conformance(conformance));
                continue;
            };
            let is_comments = |r: &&Relationship| {
                r.r#type() == COMMENTS_RELATIONSHIP_TYPE
                    || r.r#type() == COMMENTS_RELATIONSHIP_TYPE_TRANSITIONAL
            };
            let Some(rel) = rels.iter().find(is_comments) else {
                comments.push(Comments::with_conformance(conformance));
                continue;
            };
            let comments_part_name = rels.resolved(rel)?;
            let Some(part) = package.part(&comments_part_name) else {
                return Err(PackageError::MissingRequiredPart(comments_part_name));
            };
            let xml = part.text()?;
            comments.push(Comments::from_xml(xml, conformance)?);
        }
        Ok(comments)
    }

    /// Resolve the DrawingML chart part of each worksheet of a SpreadsheetML
    /// package, using the worksheet part's `drawing` relationship to find its
    /// drawing part, and that drawing part's `chart` relationship to find its
    /// chart part. Returns an empty chart model for worksheets without a chart.
    fn resolve_charts(
        package: &crate::opc::Package,
        worksheet_count: usize,
        conformance: ConformanceClass,
    ) -> Result<Vec<ChartSpace>, PackageError> {
        let mut charts = Vec::with_capacity(worksheet_count);
        for index in 0..worksheet_count {
            let part_name = spreadsheetml_worksheet_part_name(index);
            let Some(chart_space) = Self::resolve_chart_of_part(package, &part_name, conformance)?
            else {
                charts.push(ChartSpace::with_conformance(conformance));
                continue;
            };
            charts.push(chart_space);
        }
        Ok(charts)
    }

    /// Resolve the DrawingML chart part of the given source part. The chart
    /// part may be named directly by the source part's `chart` relationship, or
    /// indirectly through its `drawing` relationship followed by that drawing
    /// part's `chart` relationship. Returns `None` if the source part reaches
    /// no chart part.
    fn resolve_chart_of_part(
        package: &crate::opc::Package,
        source_part_name: &str,
        conformance: ConformanceClass,
    ) -> Result<Option<ChartSpace>, PackageError> {
        let Some(rels) = package.relationships_of(source_part_name) else {
            return Ok(None);
        };
        let is_chart = |r: &&Relationship| {
            r.r#type() == CHART_RELATIONSHIP_TYPE
                || r.r#type() == CHART_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        if let Some(chart_rel) = rels.iter().find(is_chart) {
            let chart_part_name = rels.resolved(chart_rel)?;
            return Self::chart_space_of_part(package, &chart_part_name, conformance);
        }
        let is_drawing = |r: &&Relationship| {
            r.r#type() == DRAWING_RELATIONSHIP_TYPE
                || r.r#type() == DRAWING_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(drawing_rel) = rels.iter().find(is_drawing) else {
            return Ok(None);
        };
        let drawing_part_name = rels.resolved(drawing_rel)?;
        let Some(drawing_rels) = package.relationships_of(&drawing_part_name) else {
            return Ok(None);
        };
        let Some(chart_rel) = drawing_rels.iter().find(is_chart) else {
            return Ok(None);
        };
        let chart_part_name = drawing_rels.resolved(chart_rel)?;
        Self::chart_space_of_part(package, &chart_part_name, conformance)
    }

    /// Build a chart model from the part with the given name.
    fn chart_space_of_part(
        package: &crate::opc::Package,
        chart_part_name: &str,
        conformance: ConformanceClass,
    ) -> Result<Option<ChartSpace>, PackageError> {
        let Some(part) = package.part(chart_part_name) else {
            return Err(PackageError::MissingRequiredPart(
                chart_part_name.to_string(),
            ));
        };
        let xml = part.text()?;
        Ok(Some(ChartSpace::from_xml(xml, conformance)?))
    }

    /// The resolved part name of the workbook part, if the package's root
    /// relationships name one through an `officeDocument` relationship.
    fn workbook_part_name(package: &crate::opc::Package) -> Option<String> {
        let root = package.root_relationships()?;
        let is_office = |r: &Relationship| {
            r.r#type() == OFFICE_DOCUMENT_RELATIONSHIP_TYPE
                || r.r#type() == OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let rel = root.iter().find(|r| is_office(r))?;
        root.resolved(rel).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ooxml::shared_types::ST_Xstring;
    use crate::ooxml::theme::TextFont;
    use crate::opc::Package;

    #[test]
    fn relationship_types_are_distinct() {
        assert_ne!(
            OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL
        );
        assert_ne!(
            WORKSHEET_RELATIONSHIP_TYPE,
            WORKSHEET_RELATIONSHIP_TYPE_TRANSITIONAL
        );
        assert!(OFFICE_DOCUMENT_RELATIONSHIP_TYPE.starts_with("http://"));
        assert!(WORKSHEET_RELATIONSHIP_TYPE.starts_with("http://"));
    }

    #[test]
    fn workbook_round_trip_strict() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(SPREADSHEETML_WORKBOOK_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(SPREADSHEETML_WORKBOOK_PART_NAME)
                == Some(SPREADSHEETML_SHEET_MAIN_MEDIA_TYPE)
        );
        assert!(package.part("xl/worksheets/sheet1.xml").is_some());

        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.conformance(), ConformanceClass::Strict);
        assert_eq!(doc2.workbook().sheets().sheets().len(), 1);
        let sheet = &doc2.workbook().sheets().sheets()[0];
        assert_eq!(sheet.name().format(), "Sheet1");
        assert_eq!(sheet.sheet_id(), 1);
        assert_eq!(sheet.r_id().format(), "rId2");
    }

    #[test]
    fn workbook_round_trip_transitional() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Transitional);
        doc.push_sheet("Sheet1", 1);
        doc.push_sheet("Sheet2", 2);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(SPREADSHEETML_WORKBOOK_PART_NAME).is_some());
        assert!(package.part("xl/worksheets/sheet1.xml").is_some());
        assert!(package.part("xl/worksheets/sheet2.xml").is_some());

        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert_eq!(doc2.conformance(), ConformanceClass::Transitional);
        assert_eq!(doc2.workbook().sheets().sheets().len(), 2);
        assert_eq!(
            doc2.workbook().sheets().sheets()[0].name().format(),
            "Sheet1"
        );
        assert_eq!(
            doc2.workbook().sheets().sheets()[1].name().format(),
            "Sheet2"
        );
    }

    #[test]
    fn worksheet_relationship_resolves() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);

        let package = doc.to_package(&base).unwrap();
        let rels = package
            .relationships_of(SPREADSHEETML_WORKBOOK_PART_NAME)
            .expect("workbook part must have relationships");
        let worksheet_rel = rels
            .iter()
            .find(|r| r.r#type() == WORKSHEET_RELATIONSHIP_TYPE)
            .expect("worksheet relationship must exist");
        assert_eq!(
            rels.resolved(worksheet_rel).unwrap(),
            "xl/worksheets/sheet1.xml"
        );
    }

    #[test]
    fn missing_office_document_relationship_rejected() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let package = Package::new(&base).unwrap();
        let result = SpreadsheetML::from_package(&package, ConformanceClass::Strict);
        assert!(result.is_err());
    }

    #[test]
    fn non_absolute_base_uri_rejected() {
        let base = URIString::parse("w.xlsx").unwrap();
        let doc = SpreadsheetML::new(ConformanceClass::Strict);
        let result = doc.to_package(&base);
        assert!(matches!(result, Err(PackageError::BaseURINotAbsolute)));
    }

    #[test]
    fn shared_strings_round_trip_strict() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);
        doc.shared_strings_mut().push(ST_Xstring::new("hello"));
        doc.shared_strings_mut().push(ST_Xstring::new("world"));

        let package = doc.to_package(&base).unwrap();
        assert!(
            package
                .part(SPREADSHEETML_SHARED_STRINGS_PART_NAME)
                .is_some()
        );
        assert!(
            package
                .content_types()
                .media_type_of(SPREADSHEETML_SHARED_STRINGS_PART_NAME)
                == Some(SPREADSHEETML_SHARED_STRINGS_MEDIA_TYPE)
        );

        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.shared_strings().strings().len(), 2);
        assert_eq!(doc2.shared_strings().strings()[0].format(), "hello");
        assert_eq!(doc2.shared_strings().strings()[1].format(), "world");
    }

    #[test]
    fn shared_strings_round_trip_transitional() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Transitional);
        doc.push_sheet("Sheet1", 1);
        doc.shared_strings_mut().push(ST_Xstring::new("hello"));

        let package = doc.to_package(&base).unwrap();
        assert!(
            package
                .part(SPREADSHEETML_SHARED_STRINGS_PART_NAME)
                .is_some()
        );

        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert_eq!(doc2.shared_strings().strings().len(), 1);
        assert_eq!(doc2.shared_strings().strings()[0].format(), "hello");
    }

    #[test]
    fn no_shared_strings_part_when_empty() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);

        let package = doc.to_package(&base).unwrap();
        assert!(
            package
                .part(SPREADSHEETML_SHARED_STRINGS_PART_NAME)
                .is_none()
        );
    }

    #[test]
    fn worksheet_content_round_trip_strict() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);
        {
            let mut row = crate::ooxml::spreadsheetml::Row::new();
            row.set_r(Some(1));
            let mut cell = crate::ooxml::spreadsheetml::Cell::new();
            cell.set_r(Some(ST_Xstring::new("A1")));
            cell.set_t(Some(ST_Xstring::new("inlineStr")));
            cell.set_is(Some(ST_Xstring::new("hello")));
            row.push_cell(cell);
            doc.worksheet_mut(0)
                .expect("worksheet")
                .sheet_data_mut()
                .push(row);
        }

        let package = doc.to_package(&base).unwrap();
        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Strict).unwrap();
        let rows = doc2.worksheet(0).expect("worksheet").sheet_data().rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].r(), Some(1));
        assert_eq!(rows[0].cells().len(), 1);
        let cell = &rows[0].cells()[0];
        assert_eq!(cell.r().map(|r| r.format()), Some("A1"));
        assert_eq!(cell.is().map(|v| v.format()), Some("hello"));
    }

    #[test]
    fn worksheet_content_round_trip_transitional() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Transitional);
        doc.push_sheet("Sheet1", 1);
        doc.push_sheet("Sheet2", 2);
        {
            let mut row = crate::ooxml::spreadsheetml::Row::new();
            let mut cell = crate::ooxml::spreadsheetml::Cell::new();
            cell.set_r(Some(ST_Xstring::new("A1")));
            cell.set_v(Some(ST_Xstring::new("42")));
            row.push_cell(cell);
            doc.worksheet_mut(1)
                .expect("worksheet")
                .sheet_data_mut()
                .push(row);
        }

        let package = doc.to_package(&base).unwrap();
        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert!(
            doc2.worksheet(0)
                .expect("worksheet")
                .sheet_data()
                .rows()
                .is_empty()
        );
        let rows = doc2.worksheet(1).expect("worksheet").sheet_data().rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cells()[0].v().map(|v| v.format()), Some("42"));
    }

    #[test]
    fn no_styles_part_when_empty() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(SPREADSHEETML_STYLES_PART_NAME).is_none());
    }

    #[test]
    fn styles_round_trip_strict() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);
        {
            let mut num_fmts = crate::ooxml::spreadsheetml::NumFmts::new();
            num_fmts.push(crate::ooxml::spreadsheetml::NumFmt::new(
                164,
                ST_Xstring::new("0.00%"),
            ));
            doc.styles_mut().set_num_fmts(Some(num_fmts));
        }

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(SPREADSHEETML_STYLES_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(SPREADSHEETML_STYLES_PART_NAME)
                == Some(SPREADSHEETML_STYLES_MEDIA_TYPE)
        );

        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Strict).unwrap();
        let num_fmts = doc2.styles().num_fmts().expect("numFmts");
        assert_eq!(num_fmts.num_fmts().len(), 1);
        assert_eq!(num_fmts.num_fmts()[0].num_fmt_id(), 164);
        assert_eq!(num_fmts.num_fmts()[0].format_code().format(), "0.00%");
    }

    #[test]
    fn styles_round_trip_transitional() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Transitional);
        doc.push_sheet("Sheet1", 1);
        {
            let mut fonts = crate::ooxml::spreadsheetml::Fonts::new();
            let mut font = crate::ooxml::spreadsheetml::Font::new();
            font.set_name(Some(ST_Xstring::new("Calibri")));
            font.set_bold(Some(true));
            fonts.push(font);
            doc.styles_mut().set_fonts(Some(fonts));
        }

        let package = doc.to_package(&base).unwrap();

        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Transitional).unwrap();
        let fonts = doc2.styles().fonts().expect("fonts");
        assert_eq!(fonts.fonts().len(), 1);
        assert_eq!(fonts.fonts()[0].name().map(|n| n.format()), Some("Calibri"));
        assert_eq!(fonts.fonts()[0].bold(), Some(true));
    }

    /// Build a schema-valid theme with the given conformance class, so that
    /// `Theme::from_xml` accepts it.
    fn minimal_theme(conformance: ConformanceClass) -> Theme {
        let mut theme = Theme::with_conformance(conformance);
        theme.set_name(Some("Office"));

        let mut clr = crate::ooxml::theme::ColorScheme::new("Office");
        for slot in crate::ooxml::theme::COLOR_SLOTS {
            clr.set_slot(slot, Some(crate::ooxml::drawingml::Color::srgb("000000")))
                .expect("known slot");
        }

        let mut font_scheme = crate::ooxml::theme::FontScheme::new("Office");
        {
            let major = font_scheme.major_font_mut();
            major.set_latin(Some(TextFont::new("")));
            major.set_ea(Some(TextFont::new("")));
            major.set_cs(Some(TextFont::new("")));
        }
        {
            let minor = font_scheme.minor_font_mut();
            minor.set_latin(Some(TextFont::new("")));
            minor.set_ea(Some(TextFont::new("")));
            minor.set_cs(Some(TextFont::new("")));
        }

        let mut fmt_scheme = crate::ooxml::theme::StyleMatrix::new("Office");
        fmt_scheme.push_fill_style(crate::ooxml::theme::FillStyle::no());
        fmt_scheme.push_line_style(crate::ooxml::theme::LineStyle::new());
        fmt_scheme.push_effect_style(crate::ooxml::theme::EffectStyle::new());
        fmt_scheme.push_bg_fill_style(crate::ooxml::theme::FillStyle::no());

        theme.theme_elements_mut().set_clr_scheme(Some(clr));
        theme
            .theme_elements_mut()
            .set_font_scheme(Some(font_scheme));
        theme.theme_elements_mut().set_fmt_scheme(Some(fmt_scheme));
        theme
    }

    #[test]
    fn no_theme_part_when_empty() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(SPREADSHEETML_THEME_PART_NAME).is_none());
    }

    #[test]
    fn theme_round_trip_strict() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);
        let theme = minimal_theme(ConformanceClass::Strict);
        *doc.theme_mut() = theme;

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(SPREADSHEETML_THEME_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(SPREADSHEETML_THEME_PART_NAME)
                == Some(SPREADSHEETML_THEME_MEDIA_TYPE)
        );

        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.theme().name(), Some("Office"));
        let clr_scheme = doc2
            .theme()
            .theme_elements()
            .expect("themeElements")
            .clr_scheme()
            .expect("clrScheme");
        assert_eq!(
            clr_scheme
                .slot("hlink")
                .expect("known slot")
                .and_then(|c| c.attribute("val")),
            Some("000000")
        );
    }

    #[test]
    fn theme_round_trip_transitional() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Transitional);
        doc.push_sheet("Sheet1", 1);
        let theme = minimal_theme(ConformanceClass::Transitional);
        *doc.theme_mut() = theme;

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(SPREADSHEETML_THEME_PART_NAME).is_some());

        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert_eq!(doc2.theme().name(), Some("Office"));
        assert!(
            doc2.theme()
                .theme_elements()
                .expect("themeElements")
                .font_scheme()
                .is_some()
        );
    }

    fn sample_comment_text(ns: &str) -> crate::ooxml::spreadsheetml::CommentText {
        crate::ooxml::spreadsheetml::CommentText::new(
            vec![crate::ooxml::drawingml::Fragment::new(format!(
                "<sml:t xmlns:sml=\"{ns}\">Hello</sml:t>"
            ))],
            Vec::<crate::ooxml::drawingml::Fragment>::new(),
        )
    }

    fn sample_comment(ns: &str) -> crate::ooxml::spreadsheetml::Comment {
        let mut comment =
            crate::ooxml::spreadsheetml::Comment::new("B2", 0, sample_comment_text(ns), None);
        comment.set_comment_pr(Some(crate::ooxml::spreadsheetml::CommentPr::new(
            crate::ooxml::spreadsheetml::CommentAnchor::new(
                crate::ooxml::spreadsheetml::AnchorMarker::new(
                    0,
                    Vec::<crate::ooxml::drawingml::Fragment>::new(),
                    0,
                    Vec::<crate::ooxml::drawingml::Fragment>::new(),
                ),
                crate::ooxml::spreadsheetml::AnchorMarker::new(
                    2,
                    Vec::<crate::ooxml::drawingml::Fragment>::new(),
                    3,
                    Vec::<crate::ooxml::drawingml::Fragment>::new(),
                ),
            ),
        )));
        comment
    }

    #[test]
    fn no_comments_part_when_empty() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("xl/comments1.xml").is_none());
    }

    #[test]
    fn comments_round_trip_strict() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
        doc.push_sheet("Sheet1", 1);
        {
            let comments = doc.comments_mut(0).expect("comments part");
            comments.push_author(ST_Xstring::new("Author One"));
            comments.push_comment(sample_comment(crate::ooxml::SML_NS));
        }

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("xl/comments1.xml").is_some());
        assert!(
            package.content_types().media_type_of("xl/comments1.xml")
                == Some(SPREADSHEETML_COMMENTS_MEDIA_TYPE)
        );
        let sheet_rels = package
            .relationships_of("xl/worksheets/sheet1.xml")
            .expect("sheet rels must exist");
        let comments_rel = sheet_rels
            .iter()
            .find(|r| r.r#type() == COMMENTS_RELATIONSHIP_TYPE)
            .expect("comments relationship must exist");
        assert_eq!(
            sheet_rels.resolved(comments_rel).unwrap(),
            "xl/comments1.xml"
        );

        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Strict).unwrap();
        let comments = doc2.comments(0).expect("comments part");
        assert_eq!(comments.authors().len(), 1);
        assert_eq!(comments.authors()[0].format(), "Author One");
        assert_eq!(comments.comments().len(), 1);
        assert_eq!(comments.comments()[0].r#ref(), "B2");
        assert_eq!(comments.comments()[0].author_id(), 0);
    }

    #[test]
    fn comments_round_trip_transitional() {
        let base = URIString::parse("file:///w.xlsx").unwrap();
        let mut doc = SpreadsheetML::new(ConformanceClass::Transitional);
        doc.push_sheet("Sheet1", 1);
        doc.push_sheet("Sheet2", 2);
        {
            let comments = doc.comments_mut(1).expect("comments part");
            comments.push_author(ST_Xstring::new("Author One"));
            comments.push_comment(sample_comment(crate::ooxml::SML_NS_TRANSITIONAL));
        }

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("xl/comments2.xml").is_some());
        assert!(package.part("xl/comments1.xml").is_none());

        let doc2 = SpreadsheetML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert!(
            doc2.comments(0)
                .expect("comments part")
                .comments()
                .is_empty()
        );
        let comments = doc2.comments(1).expect("comments part");
        assert_eq!(comments.comments().len(), 1);
        assert_eq!(comments.comments()[0].r#ref(), "B2");
    }
}
