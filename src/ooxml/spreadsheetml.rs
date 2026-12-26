//! SpreadsheetML workbook part (ISO/IEC 29500-1, Part 4 Clause 18.2).
//!
//! A working model of the SpreadsheetML `sml:workbook` part, which is the
//! package's root content part (the part that `/xl/workbook.xml` refers to):
//!
//! ```text
//! sml:workbook            -> Workbook
//!   sml:fileVersion?      -> Option<WorkbookFileVersion>
//!   sml:fileSharing?       -> Option<WorkbookFileSharing>
//!   sml:workbookPr?        -> Option<WorkbookProperties>
//!   sml:workbookProtection?-> Option<WorkbookProtection>
//!   sml:bookViews?         -> Option<WorkbookViews>
//!   sml:sheets             -> WorkbookSheets (required)
//!   sml:definedNames?      -> Option<DefinedNames>
//!   sml:calcPr?            -> Option<CalculationProperties>
//! ```
//!
//! Only the workbook-level children the current model covers are preserved by
//! [`Workbook::from_xml`]; the remaining children the schema allows (function
//! groups, external references, pivot caches, smart tags, web publishing,
//! revision logs, extension lists) are dropped.
//!
//! In addition to the workbook part, this module also models the shared string
//! table part ([`SharedStringTable`], the `sml:sst` part,
//! `/xl/sharedStrings.xml`), the styles part ([`Styles`], the
//! `sml:styleSheet` part, `/xl/styles.xml`), and the comment part:
//! [`Comments`] (the `sml:comments` part, `/xl/comments{n}.xml`), with
//! [`Comment`], [`CommentPr`], [`CommentAnchor`], [`AnchorMarker`],
//! [`CommentText`] and [`CommentTextRun`].
//!
//! Both conformance classes are supported; the conformance carried on the
//! [`Workbook`] determines the default namespace used when serializing
//! ([`SML_NS`] for strict, [`SML_NS_TRANSITIONAL`] for transitional) and the
//! RELAX NG schema used when validating with [`Workbook::from_xml`].
//!
//! # Reference
//! - ISO/IEC 29500-1:2021, Part 4 (SpreadsheetML)

#![allow(non_camel_case_types)]

use anyxml::sax::XMLReader;
use anyxml::tree::{Element as XmlElement, TreeBuildHandler};

use crate::ooxml::drawingml::Fragment;
use crate::ooxml::error::OOXMLPartError;
use crate::ooxml::part_name::{ConformanceClass, PartName};
use crate::ooxml::shared_types::{ST_Guid, ST_RelationshipId, ST_Xstring};
use crate::ooxml::{R_NS, R_NS_TRANSITIONAL, SML_NS, SML_NS_TRANSITIONAL, validate_xml};

/// Derive the office-document relationship namespace from the SpreadsheetML
/// namespace (they are in lockstep per conformance class).
fn r_ns_for(sml_ns: &str) -> &'static str {
    if sml_ns == SML_NS {
        R_NS
    } else {
        R_NS_TRANSITIONAL
    }
}

fn unsupported(what: impl Into<String>) -> OOXMLPartError {
    OOXMLPartError::UnsupportedContent(what.into())
}

/// Read an optional attribute of the given local name, whatever its namespace.
///
/// The workbook's own attributes (`conformance`, and the attributes of the
/// child elements) are unqualified in the schema, while foreign attributes
/// (`r:id`, `conformance` collisions across namespaces) can be qualified; the
/// lookup ignores the namespace to stay lenient.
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

/// Read an optional `xsd:double` attribute.
fn attr_double(el: &XmlElement, name: &str) -> Result<Option<f64>, OOXMLPartError> {
    match attr(el, name) {
        None => Ok(None),
        Some(v) => v
            .trim()
            .parse::<f64>()
            .map(Some)
            .map_err(|_| OOXMLPartError::SimpleType(format!("invalid {name}: {v}"))),
    }
}

/// Set an optional `xsd:boolean` attribute.
fn set_bool_attr(el: &mut XmlElement, name: &str, v: Option<bool>) {
    if let Some(v) = v {
        el.set_attribute(name, None, Some(if v { "true" } else { "false" }))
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

/// `sml_CT_FileVersion` — the workbook's file format identification.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkbookFileVersion {
    app_name: Option<ST_Xstring>,
    last_edited: Option<ST_Xstring>,
    lowest_edited: Option<ST_Xstring>,
    rup_build: Option<ST_Xstring>,
    code_name: Option<ST_Guid>,
}

impl WorkbookFileVersion {
    /// Create an empty file-version element.
    pub fn new() -> Self {
        Self::default()
    }

    /// The application that last saved the workbook (`appName`).
    pub fn app_name(&self) -> Option<&ST_Xstring> {
        self.app_name.as_ref()
    }

    /// Set the application name.
    pub fn set_app_name(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.app_name = v.map(Into::into);
    }

    /// The last-edited format version (`lastEdited`).
    pub fn last_edited(&self) -> Option<&ST_Xstring> {
        self.last_edited.as_ref()
    }

    /// Set the last-edited version.
    pub fn set_last_edited(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.last_edited = v.map(Into::into);
    }

    /// The lowest-edited format version (`lowestEdited`).
    pub fn lowest_edited(&self) -> Option<&ST_Xstring> {
        self.lowest_edited.as_ref()
    }

    /// Set the lowest-edited version.
    pub fn set_lowest_edited(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.lowest_edited = v.map(Into::into);
    }

    /// The build version (`rupBuild`).
    pub fn rup_build(&self) -> Option<&ST_Xstring> {
        self.rup_build.as_ref()
    }

    /// Set the build version.
    pub fn set_rup_build(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.rup_build = v.map(Into::into);
    }

    /// The VBA project code name (`codeName`).
    pub fn code_name(&self) -> Option<&ST_Guid> {
        self.code_name.as_ref()
    }

    /// Set the VBA project code name.
    pub fn set_code_name(&mut self, v: Option<impl Into<ST_Guid>>) {
        self.code_name = v.map(Into::into);
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let app_name = attr(el, "appName").map(ST_Xstring::from);
        let last_edited = attr(el, "lastEdited").map(ST_Xstring::from);
        let lowest_edited = attr(el, "lowestEdited").map(ST_Xstring::from);
        let rup_build = attr(el, "rupBuild").map(ST_Xstring::from);
        let code_name = match attr(el, "codeName") {
            Some(v) => Some(ST_Guid::parse(&v)?),
            None => None,
        };
        Ok(Self {
            app_name,
            last_edited,
            lowest_edited,
            rup_build,
            code_name,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        let mut e = doc
            .create_element("sml:fileVersion", Some(ns.into()))
            .expect("sml:fileVersion");
        set_literal_attr(&mut e, "appName", self.app_name.as_ref());
        set_literal_attr(&mut e, "lastEdited", self.last_edited.as_ref());
        set_literal_attr(&mut e, "lowestEdited", self.lowest_edited.as_ref());
        set_literal_attr(&mut e, "rupBuild", self.rup_build.as_ref());
        if let Some(v) = &self.code_name {
            e.set_attribute("codeName", None, Some(v.format()))
                .expect("set codeName attribute");
        }
        el.append_child(e).expect("append sml:fileVersion");
    }
}

/// `sml_CT_FileSharing` — workbook read-only sharing settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkbookFileSharing {
    read_only_recommended: Option<bool>,
    user_name: Option<ST_Xstring>,
    algorithm_name: Option<ST_Xstring>,
    hash_value: Option<ST_Xstring>,
    salt_value: Option<ST_Xstring>,
    spin_count: Option<u64>,
}

impl WorkbookFileSharing {
    /// Create an empty file-sharing element.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether read-only access is recommended (`readOnlyRecommended`).
    pub fn read_only_recommended(&self) -> Option<bool> {
        self.read_only_recommended
    }

    /// Set the read-only recommendation.
    pub fn set_read_only_recommended(&mut self, v: Option<bool>) {
        self.read_only_recommended = v;
    }

    /// The user name (`userName`).
    pub fn user_name(&self) -> Option<&ST_Xstring> {
        self.user_name.as_ref()
    }

    /// Set the user name.
    pub fn set_user_name(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.user_name = v.map(Into::into);
    }

    /// The encryption algorithm name (`algorithmName`).
    pub fn algorithm_name(&self) -> Option<&ST_Xstring> {
        self.algorithm_name.as_ref()
    }

    /// Set the encryption algorithm name.
    pub fn set_algorithm_name(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.algorithm_name = v.map(Into::into);
    }

    /// The encryption hash value (`hashValue`).
    pub fn hash_value(&self) -> Option<&ST_Xstring> {
        self.hash_value.as_ref()
    }

    /// Set the encryption hash value.
    pub fn set_hash_value(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.hash_value = v.map(Into::into);
    }

    /// The encryption salt value (`saltValue`).
    pub fn salt_value(&self) -> Option<&ST_Xstring> {
        self.salt_value.as_ref()
    }

    /// Set the encryption salt value.
    pub fn set_salt_value(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.salt_value = v.map(Into::into);
    }

    /// The encryption spin count (`spinCount`).
    pub fn spin_count(&self) -> Option<u64> {
        self.spin_count
    }

    /// Set the encryption spin count.
    pub fn set_spin_count(&mut self, v: Option<u64>) {
        self.spin_count = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let read_only_recommended = parse_bool(el, "readOnlyRecommended")?;
        let user_name = attr(el, "userName").map(ST_Xstring::from);
        let algorithm_name = attr(el, "algorithmName").map(ST_Xstring::from);
        let hash_value = attr(el, "hashValue").map(ST_Xstring::from);
        let salt_value = attr(el, "saltValue").map(ST_Xstring::from);
        let spin_count = attr_unsigned_int(el, "spinCount")?;
        Ok(Self {
            read_only_recommended,
            user_name,
            algorithm_name,
            hash_value,
            salt_value,
            spin_count,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        let mut e = doc
            .create_element("sml:fileSharing", Some(ns.into()))
            .expect("sml:fileSharing");
        set_bool_attr(&mut e, "readOnlyRecommended", self.read_only_recommended);
        set_literal_attr(&mut e, "userName", self.user_name.as_ref());
        set_literal_attr(&mut e, "algorithmName", self.algorithm_name.as_ref());
        set_literal_attr(&mut e, "hashValue", self.hash_value.as_ref());
        set_literal_attr(&mut e, "saltValue", self.salt_value.as_ref());
        set_unsigned_attr(&mut e, "spinCount", self.spin_count);
        el.append_child(e).expect("append sml:fileSharing");
    }
}

/// `sml_CT_WorkbookPr` — workbook properties.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkbookProperties {
    date_1904: Option<bool>,
    date_compatibility: Option<bool>,
    show_objects: Option<ST_Xstring>,
    show_border_unselected_tables: Option<bool>,
    filter_privacy: Option<bool>,
    prompted_solutions: Option<bool>,
    show_ink_annotation: Option<bool>,
    backup_file: Option<bool>,
    save_external_link_values: Option<bool>,
    update_links: Option<ST_Xstring>,
    code_name: Option<ST_Xstring>,
    hide_pivot_field_list: Option<bool>,
    show_pivot_chart_filter: Option<bool>,
    allow_refresh_query: Option<bool>,
    publish_items: Option<bool>,
    check_compatibility: Option<bool>,
    auto_compress_pictures: Option<bool>,
    refresh_all_connections: Option<bool>,
    default_theme_version: Option<u64>,
}

impl WorkbookProperties {
    /// Create an empty workbook-properties element.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether dates are based on the 1904 epoch (`date1904`).
    pub fn date_1904(&self) -> Option<bool> {
        self.date_1904
    }

    /// Set the 1904 date epoch flag.
    pub fn set_date_1904(&mut self, v: Option<bool>) {
        self.date_1904 = v;
    }

    /// The date compatibility setting (`dateCompatibility`).
    pub fn date_compatibility(&self) -> Option<bool> {
        self.date_compatibility
    }

    /// Set the date compatibility flag.
    pub fn set_date_compatibility(&mut self, v: Option<bool>) {
        self.date_compatibility = v;
    }

    /// The object display mode (`showObjects`).
    pub fn show_objects(&self) -> Option<&ST_Xstring> {
        self.show_objects.as_ref()
    }

    /// Set the object display mode.
    pub fn set_show_objects(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.show_objects = v.map(Into::into);
    }

    /// Whether borders of unselected tables are shown
    /// (`showBorderUnselectedTables`).
    pub fn show_border_unselected_tables(&self) -> Option<bool> {
        self.show_border_unselected_tables
    }

    /// Set the border display flag.
    pub fn set_show_border_unselected_tables(&mut self, v: Option<bool>) {
        self.show_border_unselected_tables = v;
    }

    /// Whether filter results are private (`filterPrivacy`).
    pub fn filter_privacy(&self) -> Option<bool> {
        self.filter_privacy
    }

    /// Set the filter privacy flag.
    pub fn set_filter_privacy(&mut self, v: Option<bool>) {
        self.filter_privacy = v;
    }

    /// Whether the user is prompted for solutions (`promptedSolutions`).
    pub fn prompted_solutions(&self) -> Option<bool> {
        self.prompted_solutions
    }

    /// Set the prompted-solutions flag.
    pub fn set_prompted_solutions(&mut self, v: Option<bool>) {
        self.prompted_solutions = v;
    }

    /// Whether ink annotations are shown (`showInkAnnotation`).
    pub fn show_ink_annotation(&self) -> Option<bool> {
        self.show_ink_annotation
    }

    /// Set the ink annotation flag.
    pub fn set_show_ink_annotation(&mut self, v: Option<bool>) {
        self.show_ink_annotation = v;
    }

    /// Whether a backup file is saved (`backupFile`).
    pub fn backup_file(&self) -> Option<bool> {
        self.backup_file
    }

    /// Set the backup-file flag.
    pub fn set_backup_file(&mut self, v: Option<bool>) {
        self.backup_file = v;
    }

    /// Whether external link values are saved (`saveExternalLinkValues`).
    pub fn save_external_link_values(&self) -> Option<bool> {
        self.save_external_link_values
    }

    /// Set the external-link-values flag.
    pub fn set_save_external_link_values(&mut self, v: Option<bool>) {
        self.save_external_link_values = v;
    }

    /// The link update mode (`updateLinks`).
    pub fn update_links(&self) -> Option<&ST_Xstring> {
        self.update_links.as_ref()
    }

    /// Set the link update mode.
    pub fn set_update_links(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.update_links = v.map(Into::into);
    }

    /// The VBA project code name (`codeName`).
    pub fn code_name(&self) -> Option<&ST_Xstring> {
        self.code_name.as_ref()
    }

    /// Set the VBA project code name.
    pub fn set_code_name(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.code_name = v.map(Into::into);
    }

    /// Whether the pivot field list is hidden (`hidePivotFieldList`).
    pub fn hide_pivot_field_list(&self) -> Option<bool> {
        self.hide_pivot_field_list
    }

    /// Set the hide-pivot-field-list flag.
    pub fn set_hide_pivot_field_list(&mut self, v: Option<bool>) {
        self.hide_pivot_field_list = v;
    }

    /// Whether the pivot chart filter is shown (`showPivotChartFilter`).
    pub fn show_pivot_chart_filter(&self) -> Option<bool> {
        self.show_pivot_chart_filter
    }

    /// Set the pivot chart filter flag.
    pub fn set_show_pivot_chart_filter(&mut self, v: Option<bool>) {
        self.show_pivot_chart_filter = v;
    }

    /// Whether query refresh is allowed (`allowRefreshQuery`).
    pub fn allow_refresh_query(&self) -> Option<bool> {
        self.allow_refresh_query
    }

    /// Set the query refresh flag.
    pub fn set_allow_refresh_query(&mut self, v: Option<bool>) {
        self.allow_refresh_query = v;
    }

    /// Whether items are published (`publishItems`).
    pub fn publish_items(&self) -> Option<bool> {
        self.publish_items
    }

    /// Set the publish-items flag.
    pub fn set_publish_items(&mut self, v: Option<bool>) {
        self.publish_items = v;
    }

    /// Whether compatibility checking is enabled (`checkCompatibility`).
    pub fn check_compatibility(&self) -> Option<bool> {
        self.check_compatibility
    }

    /// Set the compatibility-check flag.
    pub fn set_check_compatibility(&mut self, v: Option<bool>) {
        self.check_compatibility = v;
    }

    /// Whether pictures are auto-compressed (`autoCompressPictures`).
    pub fn auto_compress_pictures(&self) -> Option<bool> {
        self.auto_compress_pictures
    }

    /// Set the auto-compress-pictures flag.
    pub fn set_auto_compress_pictures(&mut self, v: Option<bool>) {
        self.auto_compress_pictures = v;
    }

    /// Whether all connections are refreshed (`refreshAllConnections`).
    pub fn refresh_all_connections(&self) -> Option<bool> {
        self.refresh_all_connections
    }

    /// Set the refresh-all-connections flag.
    pub fn set_refresh_all_connections(&mut self, v: Option<bool>) {
        self.refresh_all_connections = v;
    }

    /// The default theme version (`defaultThemeVersion`).
    pub fn default_theme_version(&self) -> Option<u64> {
        self.default_theme_version
    }

    /// Set the default theme version.
    pub fn set_default_theme_version(&mut self, v: Option<u64>) {
        self.default_theme_version = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            date_1904: parse_bool(el, "date1904")?,
            date_compatibility: parse_bool(el, "dateCompatibility")?,
            show_objects: attr(el, "showObjects").map(ST_Xstring::from),
            show_border_unselected_tables: parse_bool(el, "showBorderUnselectedTables")?,
            filter_privacy: parse_bool(el, "filterPrivacy")?,
            prompted_solutions: parse_bool(el, "promptedSolutions")?,
            show_ink_annotation: parse_bool(el, "showInkAnnotation")?,
            backup_file: parse_bool(el, "backupFile")?,
            save_external_link_values: parse_bool(el, "saveExternalLinkValues")?,
            update_links: attr(el, "updateLinks").map(ST_Xstring::from),
            code_name: attr(el, "codeName").map(ST_Xstring::from),
            hide_pivot_field_list: parse_bool(el, "hidePivotFieldList")?,
            show_pivot_chart_filter: parse_bool(el, "showPivotChartFilter")?,
            allow_refresh_query: parse_bool(el, "allowRefreshQuery")?,
            publish_items: parse_bool(el, "publishItems")?,
            check_compatibility: parse_bool(el, "checkCompatibility")?,
            auto_compress_pictures: parse_bool(el, "autoCompressPictures")?,
            refresh_all_connections: parse_bool(el, "refreshAllConnections")?,
            default_theme_version: attr_unsigned_int(el, "defaultThemeVersion")?,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        let mut e = doc
            .create_element("sml:workbookPr", Some(ns.into()))
            .expect("sml:workbookPr");
        set_bool_attr(&mut e, "date1904", self.date_1904);
        set_bool_attr(&mut e, "dateCompatibility", self.date_compatibility);
        set_literal_attr(&mut e, "showObjects", self.show_objects.as_ref());
        set_bool_attr(
            &mut e,
            "showBorderUnselectedTables",
            self.show_border_unselected_tables,
        );
        set_bool_attr(&mut e, "filterPrivacy", self.filter_privacy);
        set_bool_attr(&mut e, "promptedSolutions", self.prompted_solutions);
        set_bool_attr(&mut e, "showInkAnnotation", self.show_ink_annotation);
        set_bool_attr(&mut e, "backupFile", self.backup_file);
        set_bool_attr(
            &mut e,
            "saveExternalLinkValues",
            self.save_external_link_values,
        );
        set_literal_attr(&mut e, "updateLinks", self.update_links.as_ref());
        set_literal_attr(&mut e, "codeName", self.code_name.as_ref());
        set_bool_attr(&mut e, "hidePivotFieldList", self.hide_pivot_field_list);
        set_bool_attr(&mut e, "showPivotChartFilter", self.show_pivot_chart_filter);
        set_bool_attr(&mut e, "allowRefreshQuery", self.allow_refresh_query);
        set_bool_attr(&mut e, "publishItems", self.publish_items);
        set_bool_attr(&mut e, "checkCompatibility", self.check_compatibility);
        set_bool_attr(&mut e, "autoCompressPictures", self.auto_compress_pictures);
        set_bool_attr(
            &mut e,
            "refreshAllConnections",
            self.refresh_all_connections,
        );
        set_unsigned_attr(&mut e, "defaultThemeVersion", self.default_theme_version);
        el.append_child(e).expect("append sml:workbookPr");
    }
}

/// `sml_CT_WorkbookProtection` — workbook structure and window protection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkbookProtection {
    lock_structure: Option<bool>,
    lock_windows: Option<bool>,
    lock_revision: Option<bool>,
    revisions_algorithm_name: Option<ST_Xstring>,
    revisions_hash_value: Option<ST_Xstring>,
    revisions_salt_value: Option<ST_Xstring>,
    revisions_spin_count: Option<u64>,
    workbook_algorithm_name: Option<ST_Xstring>,
    workbook_hash_value: Option<ST_Xstring>,
    workbook_salt_value: Option<ST_Xstring>,
    workbook_spin_count: Option<u64>,
}

impl WorkbookProtection {
    /// Create an empty workbook-protection element.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the workbook structure is locked (`lockStructure`).
    pub fn lock_structure(&self) -> Option<bool> {
        self.lock_structure
    }

    /// Set the structure-lock flag.
    pub fn set_lock_structure(&mut self, v: Option<bool>) {
        self.lock_structure = v;
    }

    /// Whether windows are locked (`lockWindows`).
    pub fn lock_windows(&self) -> Option<bool> {
        self.lock_windows
    }

    /// Set the window-lock flag.
    pub fn set_lock_windows(&mut self, v: Option<bool>) {
        self.lock_windows = v;
    }

    /// Whether revision logging is locked (`lockRevision`).
    pub fn lock_revision(&self) -> Option<bool> {
        self.lock_revision
    }

    /// Set the revision-lock flag.
    pub fn set_lock_revision(&mut self, v: Option<bool>) {
        self.lock_revision = v;
    }

    /// The revision encryption algorithm name (`revisionsAlgorithmName`).
    pub fn revisions_algorithm_name(&self) -> Option<&ST_Xstring> {
        self.revisions_algorithm_name.as_ref()
    }

    /// Set the revision encryption algorithm name.
    pub fn set_revisions_algorithm_name(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.revisions_algorithm_name = v.map(Into::into);
    }

    /// The revision encryption hash value (`revisionsHashValue`).
    pub fn revisions_hash_value(&self) -> Option<&ST_Xstring> {
        self.revisions_hash_value.as_ref()
    }

    /// Set the revision encryption hash value.
    pub fn set_revisions_hash_value(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.revisions_hash_value = v.map(Into::into);
    }

    /// The revision encryption salt value (`revisionsSaltValue`).
    pub fn revisions_salt_value(&self) -> Option<&ST_Xstring> {
        self.revisions_salt_value.as_ref()
    }

    /// Set the revision encryption salt value.
    pub fn set_revisions_salt_value(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.revisions_salt_value = v.map(Into::into);
    }

    /// The revision encryption spin count (`revisionsSpinCount`).
    pub fn revisions_spin_count(&self) -> Option<u64> {
        self.revisions_spin_count
    }

    /// Set the revision encryption spin count.
    pub fn set_revisions_spin_count(&mut self, v: Option<u64>) {
        self.revisions_spin_count = v;
    }

    /// The workbook encryption algorithm name (`workbookAlgorithmName`).
    pub fn workbook_algorithm_name(&self) -> Option<&ST_Xstring> {
        self.workbook_algorithm_name.as_ref()
    }

    /// Set the workbook encryption algorithm name.
    pub fn set_workbook_algorithm_name(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.workbook_algorithm_name = v.map(Into::into);
    }

    /// The workbook encryption hash value (`workbookHashValue`).
    pub fn workbook_hash_value(&self) -> Option<&ST_Xstring> {
        self.workbook_hash_value.as_ref()
    }

    /// Set the workbook encryption hash value.
    pub fn set_workbook_hash_value(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.workbook_hash_value = v.map(Into::into);
    }

    /// The workbook encryption salt value (`workbookSaltValue`).
    pub fn workbook_salt_value(&self) -> Option<&ST_Xstring> {
        self.workbook_salt_value.as_ref()
    }

    /// Set the workbook encryption salt value.
    pub fn set_workbook_salt_value(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.workbook_salt_value = v.map(Into::into);
    }

    /// The workbook encryption spin count (`workbookSpinCount`).
    pub fn workbook_spin_count(&self) -> Option<u64> {
        self.workbook_spin_count
    }

    /// Set the workbook encryption spin count.
    pub fn set_workbook_spin_count(&mut self, v: Option<u64>) {
        self.workbook_spin_count = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            lock_structure: parse_bool(el, "lockStructure")?,
            lock_windows: parse_bool(el, "lockWindows")?,
            lock_revision: parse_bool(el, "lockRevision")?,
            revisions_algorithm_name: attr(el, "revisionsAlgorithmName").map(ST_Xstring::from),
            revisions_hash_value: attr(el, "revisionsHashValue").map(ST_Xstring::from),
            revisions_salt_value: attr(el, "revisionsSaltValue").map(ST_Xstring::from),
            revisions_spin_count: attr_unsigned_int(el, "revisionsSpinCount")?,
            workbook_algorithm_name: attr(el, "workbookAlgorithmName").map(ST_Xstring::from),
            workbook_hash_value: attr(el, "workbookHashValue").map(ST_Xstring::from),
            workbook_salt_value: attr(el, "workbookSaltValue").map(ST_Xstring::from),
            workbook_spin_count: attr_unsigned_int(el, "workbookSpinCount")?,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        let mut e = doc
            .create_element("sml:workbookProtection", Some(ns.into()))
            .expect("sml:workbookProtection");
        set_bool_attr(&mut e, "lockStructure", self.lock_structure);
        set_bool_attr(&mut e, "lockWindows", self.lock_windows);
        set_bool_attr(&mut e, "lockRevision", self.lock_revision);
        set_literal_attr(
            &mut e,
            "revisionsAlgorithmName",
            self.revisions_algorithm_name.as_ref(),
        );
        set_literal_attr(
            &mut e,
            "revisionsHashValue",
            self.revisions_hash_value.as_ref(),
        );
        set_literal_attr(
            &mut e,
            "revisionsSaltValue",
            self.revisions_salt_value.as_ref(),
        );
        set_unsigned_attr(&mut e, "revisionsSpinCount", self.revisions_spin_count);
        set_literal_attr(
            &mut e,
            "workbookAlgorithmName",
            self.workbook_algorithm_name.as_ref(),
        );
        set_literal_attr(
            &mut e,
            "workbookHashValue",
            self.workbook_hash_value.as_ref(),
        );
        set_literal_attr(
            &mut e,
            "workbookSaltValue",
            self.workbook_salt_value.as_ref(),
        );
        set_unsigned_attr(&mut e, "workbookSpinCount", self.workbook_spin_count);
        el.append_child(e).expect("append sml:workbookProtection");
    }
}

/// `sml_CT_BookView` — a workbook window view.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkbookView {
    visibility: Option<ST_Xstring>,
    minimized: Option<bool>,
    show_horizontal_scroll: Option<bool>,
    show_vertical_scroll: Option<bool>,
    show_sheet_tabs: Option<bool>,
    x_window: Option<i64>,
    y_window: Option<i64>,
    window_width: Option<u64>,
    window_height: Option<u64>,
    tab_ratio: Option<u64>,
    first_sheet: Option<u64>,
    active_tab: Option<u64>,
    auto_filter_date_grouping: Option<bool>,
}

impl WorkbookView {
    /// Create an empty workbook-view element.
    pub fn new() -> Self {
        Self::default()
    }

    /// The window visibility (`visibility`).
    pub fn visibility(&self) -> Option<&ST_Xstring> {
        self.visibility.as_ref()
    }

    /// Set the window visibility.
    pub fn set_visibility(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.visibility = v.map(Into::into);
    }

    /// Whether the window is minimized (`minimized`).
    pub fn minimized(&self) -> Option<bool> {
        self.minimized
    }

    /// Set the minimized flag.
    pub fn set_minimized(&mut self, v: Option<bool>) {
        self.minimized = v;
    }

    /// Whether the horizontal scroll bar is shown (`showHorizontalScroll`).
    pub fn show_horizontal_scroll(&self) -> Option<bool> {
        self.show_horizontal_scroll
    }

    /// Set the horizontal scroll flag.
    pub fn set_show_horizontal_scroll(&mut self, v: Option<bool>) {
        self.show_horizontal_scroll = v;
    }

    /// Whether the vertical scroll bar is shown (`showVerticalScroll`).
    pub fn show_vertical_scroll(&self) -> Option<bool> {
        self.show_vertical_scroll
    }

    /// Set the vertical scroll flag.
    pub fn set_show_vertical_scroll(&mut self, v: Option<bool>) {
        self.show_vertical_scroll = v;
    }

    /// Whether the sheet tabs are shown (`showSheetTabs`).
    pub fn show_sheet_tabs(&self) -> Option<bool> {
        self.show_sheet_tabs
    }

    /// Set the sheet-tabs flag.
    pub fn set_show_sheet_tabs(&mut self, v: Option<bool>) {
        self.show_sheet_tabs = v;
    }

    /// The window x position (`xWindow`).
    pub fn x_window(&self) -> Option<i64> {
        self.x_window
    }

    /// Set the window x position.
    pub fn set_x_window(&mut self, v: Option<i64>) {
        self.x_window = v;
    }

    /// The window y position (`yWindow`).
    pub fn y_window(&self) -> Option<i64> {
        self.y_window
    }

    /// Set the window y position.
    pub fn set_y_window(&mut self, v: Option<i64>) {
        self.y_window = v;
    }

    /// The window width (`windowWidth`).
    pub fn window_width(&self) -> Option<u64> {
        self.window_width
    }

    /// Set the window width.
    pub fn set_window_width(&mut self, v: Option<u64>) {
        self.window_width = v;
    }

    /// The window height (`windowHeight`).
    pub fn window_height(&self) -> Option<u64> {
        self.window_height
    }

    /// Set the window height.
    pub fn set_window_height(&mut self, v: Option<u64>) {
        self.window_height = v;
    }

    /// The tab ratio (`tabRatio`).
    pub fn tab_ratio(&self) -> Option<u64> {
        self.tab_ratio
    }

    /// Set the tab ratio.
    pub fn set_tab_ratio(&mut self, v: Option<u64>) {
        self.tab_ratio = v;
    }

    /// The first visible sheet (`firstSheet`).
    pub fn first_sheet(&self) -> Option<u64> {
        self.first_sheet
    }

    /// Set the first visible sheet.
    pub fn set_first_sheet(&mut self, v: Option<u64>) {
        self.first_sheet = v;
    }

    /// The active tab (`activeTab`).
    pub fn active_tab(&self) -> Option<u64> {
        self.active_tab
    }

    /// Set the active tab.
    pub fn set_active_tab(&mut self, v: Option<u64>) {
        self.active_tab = v;
    }

    /// Whether date grouping is auto-filtered (`autoFilterDateGrouping`).
    pub fn auto_filter_date_grouping(&self) -> Option<bool> {
        self.auto_filter_date_grouping
    }

    /// Set the auto-filter date grouping flag.
    pub fn set_auto_filter_date_grouping(&mut self, v: Option<bool>) {
        self.auto_filter_date_grouping = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            visibility: attr(el, "visibility").map(ST_Xstring::from),
            minimized: parse_bool(el, "minimized")?,
            show_horizontal_scroll: parse_bool(el, "showHorizontalScroll")?,
            show_vertical_scroll: parse_bool(el, "showVerticalScroll")?,
            show_sheet_tabs: parse_bool(el, "showSheetTabs")?,
            x_window: attr_int(el, "xWindow")?,
            y_window: attr_int(el, "yWindow")?,
            window_width: attr_unsigned_int(el, "windowWidth")?,
            window_height: attr_unsigned_int(el, "windowHeight")?,
            tab_ratio: attr_unsigned_int(el, "tabRatio")?,
            first_sheet: attr_unsigned_int(el, "firstSheet")?,
            active_tab: attr_unsigned_int(el, "activeTab")?,
            auto_filter_date_grouping: parse_bool(el, "autoFilterDateGrouping")?,
        })
    }

    fn append(&self, el: &mut XmlElement, ns: &str) {
        set_literal_attr(el, "visibility", self.visibility.as_ref());
        set_bool_attr(el, "minimized", self.minimized);
        set_bool_attr(el, "showHorizontalScroll", self.show_horizontal_scroll);
        set_bool_attr(el, "showVerticalScroll", self.show_vertical_scroll);
        set_bool_attr(el, "showSheetTabs", self.show_sheet_tabs);
        set_int_attr(el, "xWindow", self.x_window);
        set_int_attr(el, "yWindow", self.y_window);
        set_unsigned_attr(el, "windowWidth", self.window_width);
        set_unsigned_attr(el, "windowHeight", self.window_height);
        set_unsigned_attr(el, "tabRatio", self.tab_ratio);
        set_unsigned_attr(el, "firstSheet", self.first_sheet);
        set_unsigned_attr(el, "activeTab", self.active_tab);
        set_bool_attr(el, "autoFilterDateGrouping", self.auto_filter_date_grouping);
        let _ = ns;
    }
}

/// `sml_CT_BookViews` — the workbook window views.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkbookViews {
    views: Vec<WorkbookView>,
}

impl WorkbookViews {
    /// Create an empty book-views element.
    pub fn new() -> Self {
        Self::default()
    }

    /// The workbook views.
    pub fn views(&self) -> &[WorkbookView] {
        &self.views
    }

    /// The workbook views, mutably.
    pub fn views_mut(&mut self) -> &mut Vec<WorkbookView> {
        &mut self.views
    }

    /// Append a workbook view.
    pub fn push(&mut self, v: WorkbookView) {
        self.views.push(v);
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let mut views = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            if child.local_name().as_ref() == "workbookView" {
                views.push(WorkbookView::build(&child)?);
            }
            cursor = child.next_element_sibling();
        }
        Ok(Self { views })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        for v in &self.views {
            let mut view_el = doc
                .create_element("sml:workbookView", Some(ns.into()))
                .expect("sml:workbookView");
            v.append(&mut view_el, ns);
            el.append_child(view_el).expect("append sml:workbookView");
        }
    }
}

/// `sml_CT_Sheet` — one sheet entry in the workbook's sheet table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    name: ST_Xstring,
    sheet_id: u64,
    state: Option<ST_Xstring>,
    r_id: ST_RelationshipId,
}

impl Sheet {
    /// Create a sheet entry.
    pub fn new(
        name: impl Into<ST_Xstring>,
        sheet_id: u64,
        r_id: impl Into<ST_RelationshipId>,
    ) -> Self {
        Self {
            name: name.into(),
            sheet_id,
            state: None,
            r_id: r_id.into(),
        }
    }

    /// The sheet name (`name`).
    pub fn name(&self) -> &ST_Xstring {
        &self.name
    }

    /// Set the sheet name.
    pub fn set_name(&mut self, v: impl Into<ST_Xstring>) {
        self.name = v.into();
    }

    /// The sheet id (`sheetId`).
    pub fn sheet_id(&self) -> u64 {
        self.sheet_id
    }

    /// Set the sheet id.
    pub fn set_sheet_id(&mut self, v: u64) {
        self.sheet_id = v;
    }

    /// The sheet visibility state (`state`).
    pub fn state(&self) -> Option<&ST_Xstring> {
        self.state.as_ref()
    }

    /// Set the sheet visibility state.
    pub fn set_state(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.state = v.map(Into::into);
    }

    /// The relationship id (`r:id`) of the sheet part.
    pub fn r_id(&self) -> &ST_RelationshipId {
        &self.r_id
    }

    /// Set the relationship id of the sheet part.
    pub fn set_r_id(&mut self, v: impl Into<ST_RelationshipId>) {
        self.r_id = v.into();
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let name = attr(el, "name")
            .map(ST_Xstring::from)
            .ok_or_else(|| unsupported("missing name attribute on sml:sheet"))?;
        let sheet_id = attr_unsigned_int(el, "sheetId")?
            .ok_or_else(|| unsupported("missing sheetId attribute on sml:sheet"))?;
        let state = attr(el, "state").map(ST_Xstring::from);
        let r_id = attr(el, "id")
            .map(ST_RelationshipId::from)
            .ok_or_else(|| unsupported("missing r:id attribute on sml:sheet"))?;
        Ok(Self {
            name,
            sheet_id,
            state,
            r_id,
        })
    }

    fn append(&self, el: &mut XmlElement, ns: &str, r_ns: &str) {
        let _ = ns;
        el.set_attribute("name", None, Some(self.name.format()))
            .expect("set name attribute");
        el.set_attribute("sheetId", None, Some(&self.sheet_id.to_string()))
            .expect("set sheetId attribute");
        if let Some(state) = &self.state {
            el.set_attribute("state", None, Some(state.format()))
                .expect("set state attribute");
        }
        el.set_attribute("r:id", Some(r_ns), Some(self.r_id.format()))
            .expect("set r:id attribute");
    }
}

/// `sml_CT_Sheets` — the workbook's sheet table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkbookSheets {
    sheets: Vec<Sheet>,
}

impl WorkbookSheets {
    /// Create an empty sheet table.
    pub fn new() -> Self {
        Self::default()
    }

    /// The sheets.
    pub fn sheets(&self) -> &[Sheet] {
        &self.sheets
    }

    /// The sheets, mutably.
    pub fn sheets_mut(&mut self) -> &mut Vec<Sheet> {
        &mut self.sheets
    }

    /// Append a sheet.
    pub fn push(&mut self, v: Sheet) {
        self.sheets.push(v);
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let mut sheets = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            if child.local_name().as_ref() == "sheet" {
                sheets.push(Sheet::build(&child)?);
            }
            cursor = child.next_element_sibling();
        }
        Ok(Self { sheets })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str, r_ns: &str) {
        for s in &self.sheets {
            let mut sheet_el = doc
                .create_element("sml:sheet", Some(ns.into()))
                .expect("sml:sheet");
            s.append(&mut sheet_el, ns, r_ns);
            el.append_child(sheet_el).expect("append sml:sheet");
        }
    }
}

/// `sml_CT_DefinedName` — a workbook-defined name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinedName {
    name: ST_Xstring,
    data: Option<ST_Xstring>,
    comment: Option<ST_Xstring>,
    custom_menu: Option<ST_Xstring>,
    description: Option<ST_Xstring>,
    help: Option<ST_Xstring>,
    status_bar: Option<ST_Xstring>,
    local_sheet_id: Option<u64>,
    hidden: Option<bool>,
    function: Option<bool>,
    vb_procedure: Option<bool>,
    xlm: Option<bool>,
    function_group_id: Option<u64>,
    shortcut_key: Option<ST_Xstring>,
    publish_to_server: Option<bool>,
    workbook_parameter: Option<bool>,
}

impl DefinedName {
    /// Create a defined name with the given name and formula text.
    pub fn new(name: impl Into<ST_Xstring>, data: impl Into<ST_Xstring>) -> Self {
        Self {
            name: name.into(),
            data: Some(data.into()),
            comment: None,
            custom_menu: None,
            description: None,
            help: None,
            status_bar: None,
            local_sheet_id: None,
            hidden: None,
            function: None,
            vb_procedure: None,
            xlm: None,
            function_group_id: None,
            shortcut_key: None,
            publish_to_server: None,
            workbook_parameter: None,
        }
    }

    /// The defined name (`name`).
    pub fn name(&self) -> &ST_Xstring {
        &self.name
    }

    /// Set the defined name.
    pub fn set_name(&mut self, v: impl Into<ST_Xstring>) {
        self.name = v.into();
    }

    /// The formula text (`data`).
    pub fn data(&self) -> Option<&ST_Xstring> {
        self.data.as_ref()
    }

    /// Set the formula text.
    pub fn set_data(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.data = v.map(Into::into);
    }

    /// The comment (`comment`).
    pub fn comment(&self) -> Option<&ST_Xstring> {
        self.comment.as_ref()
    }

    /// Set the comment.
    pub fn set_comment(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.comment = v.map(Into::into);
    }

    /// The custom menu (`customMenu`).
    pub fn custom_menu(&self) -> Option<&ST_Xstring> {
        self.custom_menu.as_ref()
    }

    /// Set the custom menu.
    pub fn set_custom_menu(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.custom_menu = v.map(Into::into);
    }

    /// The description (`description`).
    pub fn description(&self) -> Option<&ST_Xstring> {
        self.description.as_ref()
    }

    /// Set the description.
    pub fn set_description(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.description = v.map(Into::into);
    }

    /// The help text (`help`).
    pub fn help(&self) -> Option<&ST_Xstring> {
        self.help.as_ref()
    }

    /// Set the help text.
    pub fn set_help(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.help = v.map(Into::into);
    }

    /// The status bar text (`statusBar`).
    pub fn status_bar(&self) -> Option<&ST_Xstring> {
        self.status_bar.as_ref()
    }

    /// Set the status bar text.
    pub fn set_status_bar(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.status_bar = v.map(Into::into);
    }

    /// The local sheet id (`localSheetId`).
    pub fn local_sheet_id(&self) -> Option<u64> {
        self.local_sheet_id
    }

    /// Set the local sheet id.
    pub fn set_local_sheet_id(&mut self, v: Option<u64>) {
        self.local_sheet_id = v;
    }

    /// Whether the name is hidden (`hidden`).
    pub fn hidden(&self) -> Option<bool> {
        self.hidden
    }

    /// Set the hidden flag.
    pub fn set_hidden(&mut self, v: Option<bool>) {
        self.hidden = v;
    }

    /// Whether the name is a function (`function`).
    pub fn function(&self) -> Option<bool> {
        self.function
    }

    /// Set the function flag.
    pub fn set_function(&mut self, v: Option<bool>) {
        self.function = v;
    }

    /// Whether the name is a VBA procedure (`vbProcedure`).
    pub fn vb_procedure(&self) -> Option<bool> {
        self.vb_procedure
    }

    /// Set the VBA procedure flag.
    pub fn set_vb_procedure(&mut self, v: Option<bool>) {
        self.vb_procedure = v;
    }

    /// Whether the name is an XLM macro (`xlm`).
    pub fn xlm(&self) -> Option<bool> {
        self.xlm
    }

    /// Set the XLM macro flag.
    pub fn set_xlm(&mut self, v: Option<bool>) {
        self.xlm = v;
    }

    /// The function group id (`functionGroupId`).
    pub fn function_group_id(&self) -> Option<u64> {
        self.function_group_id
    }

    /// Set the function group id.
    pub fn set_function_group_id(&mut self, v: Option<u64>) {
        self.function_group_id = v;
    }

    /// The shortcut key (`shortcutKey`).
    pub fn shortcut_key(&self) -> Option<&ST_Xstring> {
        self.shortcut_key.as_ref()
    }

    /// Set the shortcut key.
    pub fn set_shortcut_key(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.shortcut_key = v.map(Into::into);
    }

    /// Whether the name is published to the server (`publishToServer`).
    pub fn publish_to_server(&self) -> Option<bool> {
        self.publish_to_server
    }

    /// Set the publish-to-server flag.
    pub fn set_publish_to_server(&mut self, v: Option<bool>) {
        self.publish_to_server = v;
    }

    /// Whether the name is a workbook parameter (`workbookParameter`).
    pub fn workbook_parameter(&self) -> Option<bool> {
        self.workbook_parameter
    }

    /// Set the workbook-parameter flag.
    pub fn set_workbook_parameter(&mut self, v: Option<bool>) {
        self.workbook_parameter = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let name = attr(el, "name")
            .map(ST_Xstring::from)
            .ok_or_else(|| unsupported("missing name attribute on sml:definedName"))?;
        let data = attr(el, "value").map(ST_Xstring::from);
        Ok(Self {
            name,
            data,
            comment: attr(el, "comment").map(ST_Xstring::from),
            custom_menu: attr(el, "customMenu").map(ST_Xstring::from),
            description: attr(el, "description").map(ST_Xstring::from),
            help: attr(el, "help").map(ST_Xstring::from),
            status_bar: attr(el, "statusBar").map(ST_Xstring::from),
            local_sheet_id: attr_unsigned_int(el, "localSheetId")?,
            hidden: parse_bool(el, "hidden")?,
            function: parse_bool(el, "function")?,
            vb_procedure: parse_bool(el, "vbProcedure")?,
            xlm: parse_bool(el, "xlm")?,
            function_group_id: attr_unsigned_int(el, "functionGroupId")?,
            shortcut_key: attr(el, "shortcutKey").map(ST_Xstring::from),
            publish_to_server: parse_bool(el, "publishToServer")?,
            workbook_parameter: parse_bool(el, "workbookParameter")?,
        })
    }

    fn append(&self, el: &mut XmlElement, ns: &str) {
        let _ = ns;
        el.set_attribute("name", None, Some(self.name.format()))
            .expect("set name attribute");
        if let Some(data) = &self.data {
            el.set_attribute("value", None, Some(data.format()))
                .expect("set value attribute");
        }
        set_literal_attr(el, "comment", self.comment.as_ref());
        set_literal_attr(el, "customMenu", self.custom_menu.as_ref());
        set_literal_attr(el, "description", self.description.as_ref());
        set_literal_attr(el, "help", self.help.as_ref());
        set_literal_attr(el, "statusBar", self.status_bar.as_ref());
        set_unsigned_attr(el, "localSheetId", self.local_sheet_id);
        set_bool_attr(el, "hidden", self.hidden);
        set_bool_attr(el, "function", self.function);
        set_bool_attr(el, "vbProcedure", self.vb_procedure);
        set_bool_attr(el, "xlm", self.xlm);
        set_unsigned_attr(el, "functionGroupId", self.function_group_id);
        set_literal_attr(el, "shortcutKey", self.shortcut_key.as_ref());
        set_bool_attr(el, "publishToServer", self.publish_to_server);
        set_bool_attr(el, "workbookParameter", self.workbook_parameter);
    }
}

/// `sml_CT_DefinedNames` — the workbook's defined names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DefinedNames {
    names: Vec<DefinedName>,
}

impl DefinedNames {
    /// Create an empty defined-names container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The defined names.
    pub fn names(&self) -> &[DefinedName] {
        &self.names
    }

    /// The defined names, mutably.
    pub fn names_mut(&mut self) -> &mut Vec<DefinedName> {
        &mut self.names
    }

    /// Append a defined name.
    pub fn push(&mut self, v: DefinedName) {
        self.names.push(v);
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let mut names = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            if child.local_name().as_ref() == "definedName" {
                names.push(DefinedName::build(&child)?);
            }
            cursor = child.next_element_sibling();
        }
        Ok(Self { names })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        for n in &self.names {
            let mut name_el = doc
                .create_element("sml:definedName", Some(ns.into()))
                .expect("sml:definedName");
            n.append(&mut name_el, ns);
            el.append_child(name_el).expect("append sml:definedName");
        }
    }
}

/// `sml_CT_CalcPr` — the workbook's calculation properties.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CalculationProperties {
    calc_id: Option<u64>,
    calc_mode: Option<ST_Xstring>,
    full_calc_on_load: Option<bool>,
    ref_mode: Option<ST_Xstring>,
    iterate: Option<bool>,
    iterate_count: Option<u64>,
    iterate_delta: Option<String>,
    full_precision: Option<bool>,
    calc_completed: Option<bool>,
    calc_on_save: Option<bool>,
    concurrent_calc: Option<bool>,
    concurrent_manual_count: Option<u64>,
    force_full_calc: Option<bool>,
}

impl CalculationProperties {
    /// Create an empty calculation-properties element.
    pub fn new() -> Self {
        Self::default()
    }

    /// The calculation id (`calcId`).
    pub fn calc_id(&self) -> Option<u64> {
        self.calc_id
    }

    /// Set the calculation id.
    pub fn set_calc_id(&mut self, v: Option<u64>) {
        self.calc_id = v;
    }

    /// The calculation mode (`calcMode`).
    pub fn calc_mode(&self) -> Option<&ST_Xstring> {
        self.calc_mode.as_ref()
    }

    /// Set the calculation mode.
    pub fn set_calc_mode(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.calc_mode = v.map(Into::into);
    }

    /// Whether a full calculation runs on load (`fullCalcOnLoad`).
    pub fn full_calc_on_load(&self) -> Option<bool> {
        self.full_calc_on_load
    }

    /// Set the full-calc-on-load flag.
    pub fn set_full_calc_on_load(&mut self, v: Option<bool>) {
        self.full_calc_on_load = v;
    }

    /// The reference mode (`refMode`).
    pub fn ref_mode(&self) -> Option<&ST_Xstring> {
        self.ref_mode.as_ref()
    }

    /// Set the reference mode.
    pub fn set_ref_mode(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.ref_mode = v.map(Into::into);
    }

    /// Whether iterative calculation is enabled (`iterate`).
    pub fn iterate(&self) -> Option<bool> {
        self.iterate
    }

    /// Set the iterative-calculation flag.
    pub fn set_iterate(&mut self, v: Option<bool>) {
        self.iterate = v;
    }

    /// The iteration count (`iterateCount`).
    pub fn iterate_count(&self) -> Option<u64> {
        self.iterate_count
    }

    /// Set the iteration count.
    pub fn set_iterate_count(&mut self, v: Option<u64>) {
        self.iterate_count = v;
    }

    /// The iteration delta (`iterateDelta`).
    pub fn iterate_delta(&self) -> Option<&str> {
        self.iterate_delta.as_deref()
    }

    /// Set the iteration delta.
    pub fn set_iterate_delta(&mut self, v: Option<impl Into<String>>) {
        self.iterate_delta = v.map(Into::into);
    }

    /// Whether full precision is used (`fullPrecision`).
    pub fn full_precision(&self) -> Option<bool> {
        self.full_precision
    }

    /// Set the full-precision flag.
    pub fn set_full_precision(&mut self, v: Option<bool>) {
        self.full_precision = v;
    }

    /// Whether calculation is complete (`calcCompleted`).
    pub fn calc_completed(&self) -> Option<bool> {
        self.calc_completed
    }

    /// Set the calc-completed flag.
    pub fn set_calc_completed(&mut self, v: Option<bool>) {
        self.calc_completed = v;
    }

    /// Whether calculation runs on save (`calcOnSave`).
    pub fn calc_on_save(&self) -> Option<bool> {
        self.calc_on_save
    }

    /// Set the calc-on-save flag.
    pub fn set_calc_on_save(&mut self, v: Option<bool>) {
        self.calc_on_save = v;
    }

    /// Whether concurrent calculation is enabled (`concurrentCalc`).
    pub fn concurrent_calc(&self) -> Option<bool> {
        self.concurrent_calc
    }

    /// Set the concurrent-calc flag.
    pub fn set_concurrent_calc(&mut self, v: Option<bool>) {
        self.concurrent_calc = v;
    }

    /// The concurrent manual count (`concurrentManualCount`).
    pub fn concurrent_manual_count(&self) -> Option<u64> {
        self.concurrent_manual_count
    }

    /// Set the concurrent manual count.
    pub fn set_concurrent_manual_count(&mut self, v: Option<u64>) {
        self.concurrent_manual_count = v;
    }

    /// Whether a full calculation is forced (`forceFullCalc`).
    pub fn force_full_calc(&self) -> Option<bool> {
        self.force_full_calc
    }

    /// Set the force-full-calc flag.
    pub fn set_force_full_calc(&mut self, v: Option<bool>) {
        self.force_full_calc = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        Ok(Self {
            calc_id: attr_unsigned_int(el, "calcId")?,
            calc_mode: attr(el, "calcMode").map(ST_Xstring::from),
            full_calc_on_load: parse_bool(el, "fullCalcOnLoad")?,
            ref_mode: attr(el, "refMode").map(ST_Xstring::from),
            iterate: parse_bool(el, "iterate")?,
            iterate_count: attr_unsigned_int(el, "iterateCount")?,
            iterate_delta: attr(el, "iterateDelta"),
            full_precision: parse_bool(el, "fullPrecision")?,
            calc_completed: parse_bool(el, "calcCompleted")?,
            calc_on_save: parse_bool(el, "calcOnSave")?,
            concurrent_calc: parse_bool(el, "concurrentCalc")?,
            concurrent_manual_count: attr_unsigned_int(el, "concurrentManualCount")?,
            force_full_calc: parse_bool(el, "forceFullCalc")?,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        let mut e = doc
            .create_element("sml:calcPr", Some(ns.into()))
            .expect("sml:calcPr");
        set_unsigned_attr(&mut e, "calcId", self.calc_id);
        set_literal_attr(&mut e, "calcMode", self.calc_mode.as_ref());
        set_bool_attr(&mut e, "fullCalcOnLoad", self.full_calc_on_load);
        set_literal_attr(&mut e, "refMode", self.ref_mode.as_ref());
        set_bool_attr(&mut e, "iterate", self.iterate);
        set_unsigned_attr(&mut e, "iterateCount", self.iterate_count);
        set_str_attr(&mut e, "iterateDelta", self.iterate_delta.as_deref());
        set_bool_attr(&mut e, "fullPrecision", self.full_precision);
        set_bool_attr(&mut e, "calcCompleted", self.calc_completed);
        set_bool_attr(&mut e, "calcOnSave", self.calc_on_save);
        set_bool_attr(&mut e, "concurrentCalc", self.concurrent_calc);
        set_unsigned_attr(
            &mut e,
            "concurrentManualCount",
            self.concurrent_manual_count,
        );
        set_bool_attr(&mut e, "forceFullCalc", self.force_full_calc);
        el.append_child(e).expect("append sml:calcPr");
    }
}

/// A SpreadsheetML workbook (`sml:workbook`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workbook {
    conformance: ConformanceClass,
    file_version: Option<WorkbookFileVersion>,
    file_sharing: Option<WorkbookFileSharing>,
    workbook_pr: Option<WorkbookProperties>,
    workbook_protection: Option<WorkbookProtection>,
    book_views: Option<WorkbookViews>,
    sheets: WorkbookSheets,
    defined_names: Option<DefinedNames>,
    calc_pr: Option<CalculationProperties>,
}

impl Default for Workbook {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl Workbook {
    /// Create a new empty workbook with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            file_version: None,
            file_sharing: None,
            workbook_pr: None,
            workbook_protection: None,
            book_views: None,
            sheets: WorkbookSheets::default(),
            defined_names: None,
            calc_pr: None,
        }
    }

    /// The conformance class this workbook targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The file version (`sml:fileVersion`).
    pub fn file_version(&self) -> Option<&WorkbookFileVersion> {
        self.file_version.as_ref()
    }

    /// Set the file version.
    pub fn set_file_version(&mut self, v: Option<WorkbookFileVersion>) {
        self.file_version = v;
    }

    /// The file sharing settings (`sml:fileSharing`).
    pub fn file_sharing(&self) -> Option<&WorkbookFileSharing> {
        self.file_sharing.as_ref()
    }

    /// Set the file sharing settings.
    pub fn set_file_sharing(&mut self, v: Option<WorkbookFileSharing>) {
        self.file_sharing = v;
    }

    /// The workbook properties (`sml:workbookPr`).
    pub fn workbook_pr(&self) -> Option<&WorkbookProperties> {
        self.workbook_pr.as_ref()
    }

    /// Set the workbook properties.
    pub fn set_workbook_pr(&mut self, v: Option<WorkbookProperties>) {
        self.workbook_pr = v;
    }

    /// The workbook protection (`sml:workbookProtection`).
    pub fn workbook_protection(&self) -> Option<&WorkbookProtection> {
        self.workbook_protection.as_ref()
    }

    /// Set the workbook protection.
    pub fn set_workbook_protection(&mut self, v: Option<WorkbookProtection>) {
        self.workbook_protection = v;
    }

    /// The workbook views (`sml:bookViews`).
    pub fn book_views(&self) -> Option<&WorkbookViews> {
        self.book_views.as_ref()
    }

    /// Set the workbook views.
    pub fn set_book_views(&mut self, v: Option<WorkbookViews>) {
        self.book_views = v;
    }

    /// The sheet table (`sml:sheets`).
    pub fn sheets(&self) -> &WorkbookSheets {
        &self.sheets
    }

    /// The sheet table, mutably.
    pub fn sheets_mut(&mut self) -> &mut WorkbookSheets {
        &mut self.sheets
    }

    /// Set the sheet table.
    pub fn set_sheets(&mut self, v: WorkbookSheets) {
        self.sheets = v;
    }

    /// The defined names (`sml:definedNames`).
    pub fn defined_names(&self) -> Option<&DefinedNames> {
        self.defined_names.as_ref()
    }

    /// Set the defined names.
    pub fn set_defined_names(&mut self, v: Option<DefinedNames>) {
        self.defined_names = v;
    }

    /// The calculation properties (`sml:calcPr`).
    pub fn calc_pr(&self) -> Option<&CalculationProperties> {
        self.calc_pr.as_ref()
    }

    /// Set the calculation properties.
    pub fn set_calc_pr(&mut self, v: Option<CalculationProperties>) {
        self.calc_pr = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            SML_NS
        } else {
            SML_NS_TRANSITIONAL
        }
    }

    /// Parse a SpreadsheetML workbook from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the current model. Children the
    /// current model does not implement are dropped.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        let root = validate_xml(PartName::SpreadsheetMLWorkbook, conformance, xml)?;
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
        if root.local_name().as_ref() != "workbook" {
            return Err(unsupported(format!(
                "expected <workbook> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "workbook root namespace does not match conformance {conformance:?} (expected {expected_ns})"
            )));
        }
        let mut file_version = None;
        let mut file_sharing = None;
        let mut workbook_pr = None;
        let mut workbook_protection = None;
        let mut book_views = None;
        let mut sheets = None;
        let mut defined_names = None;
        let mut calc_pr = None;
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "fileVersion" if file_version.is_none() => {
                    file_version = Some(WorkbookFileVersion::build(&child)?);
                }
                "fileSharing" if file_sharing.is_none() => {
                    file_sharing = Some(WorkbookFileSharing::build(&child)?);
                }
                "workbookPr" if workbook_pr.is_none() => {
                    workbook_pr = Some(WorkbookProperties::build(&child)?);
                }
                "workbookProtection" if workbook_protection.is_none() => {
                    workbook_protection = Some(WorkbookProtection::build(&child)?);
                }
                "bookViews" if book_views.is_none() => {
                    book_views = Some(WorkbookViews::build(&child)?);
                }
                "sheets" if sheets.is_none() => {
                    sheets = Some(WorkbookSheets::build(&child)?);
                }
                "definedNames" if defined_names.is_none() => {
                    defined_names = Some(DefinedNames::build(&child)?);
                }
                "calcPr" if calc_pr.is_none() => {
                    calc_pr = Some(CalculationProperties::build(&child)?);
                }
                _ => {}
            }
        }
        let Some(sheets) = sheets else {
            return Err(unsupported("missing required <sheets> element in workbook"));
        };
        Ok(Self {
            conformance,
            file_version,
            file_sharing,
            workbook_pr,
            workbook_protection,
            book_views,
            sheets,
            defined_names,
            calc_pr,
        })
    }

    /// Serialize the workbook to an XML string.
    ///
    /// The default namespace used is determined by the conformance class.
    /// Children that are not set are omitted.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let r_ns = r_ns_for(ns);
        let mut root = doc
            .create_element("sml:workbook", Some(ns.into()))
            .expect("sml:workbook");
        root.declare_namespace(Some("sml"), ns).expect("xmlns:sml");
        root.declare_namespace(Some("r"), r_ns).expect("xmlns:r");
        if let Some(v) = &self.file_version {
            v.append(&mut root, &doc, ns);
        }
        if let Some(v) = &self.file_sharing {
            v.append(&mut root, &doc, ns);
        }
        if let Some(v) = &self.workbook_pr {
            v.append(&mut root, &doc, ns);
        }
        if let Some(v) = &self.workbook_protection {
            v.append(&mut root, &doc, ns);
        }
        if let Some(v) = &self.book_views {
            let mut el = doc
                .create_element("sml:bookViews", Some(ns.into()))
                .expect("sml:bookViews");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:bookViews");
        }
        let mut sheets_el = doc
            .create_element("sml:sheets", Some(ns.into()))
            .expect("sml:sheets");
        self.sheets.append(&mut sheets_el, &doc, ns, r_ns);
        root.append_child(sheets_el).expect("append sml:sheets");
        if let Some(v) = &self.defined_names {
            let mut el = doc
                .create_element("sml:definedNames", Some(ns.into()))
                .expect("sml:definedNames");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:definedNames");
        }
        if let Some(v) = &self.calc_pr {
            v.append(&mut root, &doc, ns);
        }
        doc.append_child(root).expect("append sml:workbook");
        doc.to_string()
    }
}

/// The worksheet's used-range hint (`dimension`'s `ref` attribute).
pub type SheetDimension = ST_Xstring;

/// The shared-string index of a cell (`c`'s `t="s"` value element).
pub type SharedStringIndex = u64;

/// `sml_CT_Cell` — one cell in a worksheet row.
///
/// A cell carries a reference (`r`), a style index (`s`), a type (`t`), an
/// optional formula (`f`), and a value: either a plain value element (`v`,
/// whose meaning depends on the type), or an inline string (`is`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    r: Option<ST_Xstring>,
    s: Option<u64>,
    t: Option<ST_Xstring>,
    cm: Option<u64>,
    vm: Option<u64>,
    ph: Option<bool>,
    f: Option<String>,
    v: Option<ST_Xstring>,
    is: Option<ST_Xstring>,
}

impl Default for Cell {
    fn default() -> Self {
        Self::new()
    }
}

impl Cell {
    /// Create an empty cell.
    pub fn new() -> Self {
        Self {
            r: None,
            s: None,
            t: None,
            cm: None,
            vm: None,
            ph: None,
            f: None,
            v: None,
            is: None,
        }
    }

    /// The cell reference (`r`), e.g. `B3`.
    pub fn r(&self) -> Option<&ST_Xstring> {
        self.r.as_ref()
    }

    /// Set the cell reference.
    pub fn set_r(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.r = v.map(Into::into);
    }

    /// The style index (`s`).
    pub fn s(&self) -> Option<u64> {
        self.s
    }

    /// Set the style index.
    pub fn set_s(&mut self, v: Option<u64>) {
        self.s = v;
    }

    /// The cell type (`t`).
    pub fn t(&self) -> Option<&ST_Xstring> {
        self.t.as_ref()
    }

    /// Set the cell type (one of `b`, `d`, `n`, `e`, `s`, `str`, `inlineStr`
    /// in strict conformance; the transitional schema omits `d`).
    pub fn set_t(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.t = v.map(Into::into);
    }

    /// The comment index (`cm`).
    pub fn cm(&self) -> Option<u64> {
        self.cm
    }

    /// Set the comment index.
    pub fn set_cm(&mut self, v: Option<u64>) {
        self.cm = v;
    }

    /// The value-metadata index (`vm`).
    pub fn vm(&self) -> Option<u64> {
        self.vm
    }

    /// Set the value-metadata index.
    pub fn set_vm(&mut self, v: Option<u64>) {
        self.vm = v;
    }

    /// Whether the cell is a placeholder (`ph`).
    pub fn ph(&self) -> Option<bool> {
        self.ph
    }

    /// Set the placeholder flag.
    pub fn set_ph(&mut self, v: Option<bool>) {
        self.ph = v;
    }

    /// The cell formula text (`f`).
    pub fn f(&self) -> Option<&str> {
        self.f.as_deref()
    }

    /// Set the cell formula text.
    pub fn set_f(&mut self, v: Option<impl Into<String>>) {
        self.f = v.map(Into::into);
    }

    /// The cell value (`v`).
    pub fn v(&self) -> Option<&ST_Xstring> {
        self.v.as_ref()
    }

    /// Set the cell value.
    pub fn set_v(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.v = v.map(Into::into);
    }

    /// The inline string value (`is`).
    pub fn is(&self) -> Option<&ST_Xstring> {
        self.is.as_ref()
    }

    /// Set the inline string value.
    pub fn set_is(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.is = v.map(Into::into);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:c is in {:?} but the document namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let mut cell = Self::new();
        cell.r = attr(el, "r").map(ST_Xstring::new);
        cell.s = attr_unsigned_int(el, "s")?;
        cell.t = attr(el, "t").map(ST_Xstring::new);
        cell.cm = attr_unsigned_int(el, "cm")?;
        cell.vm = attr_unsigned_int(el, "vm")?;
        cell.ph = parse_bool(el, "ph")?;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "f" if cell.f.is_none() => {
                    cell.f = Some(child.text_content().to_string());
                }
                "v" if cell.v.is_none() => {
                    cell.v = Some(ST_Xstring::new(child.text_content().to_string()));
                }
                "is" if cell.is.is_none() => {
                    cell.is = child.first_element_child().and_then(|t| {
                        if t.local_name().as_ref() == "t" {
                            Some(ST_Xstring::new(t.text_content().to_string()))
                        } else {
                            None
                        }
                    });
                }
                _ => {}
            }
        }
        Ok(cell)
    }

    fn append(&self, el: &mut XmlElement, ns: &str) {
        let _ = ns;
        set_str_attr(el, "r", self.r.as_ref().map(|v| v.format()));
        set_unsigned_attr(el, "s", self.s);
        set_str_attr(el, "t", self.t.as_ref().map(|v| v.format()));
        set_unsigned_attr(el, "cm", self.cm);
        set_unsigned_attr(el, "vm", self.vm);
        set_bool_attr(el, "ph", self.ph);
    }
}

/// `sml_CT_Row` — one row in a worksheet's sheet data.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    r: Option<u64>,
    spans: Option<ST_Xstring>,
    s: Option<u64>,
    custom_format: Option<bool>,
    ht: Option<f64>,
    hidden: Option<bool>,
    custom_height: Option<bool>,
    outline_level: Option<u64>,
    collapsed: Option<bool>,
    thick_top: Option<bool>,
    thick_bot: Option<bool>,
    ph: Option<bool>,
    cells: Vec<Cell>,
}

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

impl Row {
    /// Create an empty row.
    pub fn new() -> Self {
        Self {
            r: None,
            spans: None,
            s: None,
            custom_format: None,
            ht: None,
            hidden: None,
            custom_height: None,
            outline_level: None,
            collapsed: None,
            thick_top: None,
            thick_bot: None,
            ph: None,
            cells: Vec::new(),
        }
    }

    /// The row index (`r`, 1-based).
    pub fn r(&self) -> Option<u64> {
        self.r
    }

    /// Set the row index.
    pub fn set_r(&mut self, v: Option<u64>) {
        self.r = v;
    }

    /// The cell spans (`spans`).
    pub fn spans(&self) -> Option<&ST_Xstring> {
        self.spans.as_ref()
    }

    /// Set the cell spans.
    pub fn set_spans(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.spans = v.map(Into::into);
    }

    /// The row style index (`s`).
    pub fn s(&self) -> Option<u64> {
        self.s
    }

    /// Set the row style index.
    pub fn set_s(&mut self, v: Option<u64>) {
        self.s = v;
    }

    /// Whether the row uses a custom format (`customFormat`).
    pub fn custom_format(&self) -> Option<bool> {
        self.custom_format
    }

    /// Set the custom-format flag.
    pub fn set_custom_format(&mut self, v: Option<bool>) {
        self.custom_format = v;
    }

    /// The row height (`ht`).
    pub fn ht(&self) -> Option<f64> {
        self.ht
    }

    /// Set the row height.
    pub fn set_ht(&mut self, v: Option<f64>) {
        self.ht = v;
    }

    /// Whether the row is hidden.
    pub fn hidden(&self) -> Option<bool> {
        self.hidden
    }

    /// Set the hidden flag.
    pub fn set_hidden(&mut self, v: Option<bool>) {
        self.hidden = v;
    }

    /// Whether the row height is custom (`customHeight`).
    pub fn custom_height(&self) -> Option<bool> {
        self.custom_height
    }

    /// Set the custom-height flag.
    pub fn set_custom_height(&mut self, v: Option<bool>) {
        self.custom_height = v;
    }

    /// The outline level (`outlineLevel`).
    pub fn outline_level(&self) -> Option<u64> {
        self.outline_level
    }

    /// Set the outline level.
    pub fn set_outline_level(&mut self, v: Option<u64>) {
        self.outline_level = v;
    }

    /// Whether the row is collapsed.
    pub fn collapsed(&self) -> Option<bool> {
        self.collapsed
    }

    /// Set the collapsed flag.
    pub fn set_collapsed(&mut self, v: Option<bool>) {
        self.collapsed = v;
    }

    /// Whether the row has a thick top border (`thickTop`).
    pub fn thick_top(&self) -> Option<bool> {
        self.thick_top
    }

    /// Set the thick-top flag.
    pub fn set_thick_top(&mut self, v: Option<bool>) {
        self.thick_top = v;
    }

    /// Whether the row has a thick bottom border (`thickBot`).
    pub fn thick_bot(&self) -> Option<bool> {
        self.thick_bot
    }

    /// Set the thick-bottom flag.
    pub fn set_thick_bot(&mut self, v: Option<bool>) {
        self.thick_bot = v;
    }

    /// Whether the row is a placeholder (`ph`).
    pub fn ph(&self) -> Option<bool> {
        self.ph
    }

    /// Set the placeholder flag.
    pub fn set_ph(&mut self, v: Option<bool>) {
        self.ph = v;
    }

    /// The cells in this row.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// The cells in this row, mutably.
    pub fn cells_mut(&mut self) -> &mut Vec<Cell> {
        &mut self.cells
    }

    /// Append a cell to this row.
    pub fn push_cell(&mut self, cell: Cell) {
        self.cells.push(cell);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:row is in {:?} but the document namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let mut row = Self::new();
        row.r = attr_unsigned_int(el, "r")?;
        row.spans = attr(el, "spans").map(ST_Xstring::new);
        row.s = attr_unsigned_int(el, "s")?;
        row.custom_format = parse_bool(el, "customFormat")?;
        row.ht = attr_double(el, "ht")?;
        row.hidden = parse_bool(el, "hidden")?;
        row.custom_height = parse_bool(el, "customHeight")?;
        row.outline_level = attr_unsigned_int(el, "outlineLevel")?;
        row.collapsed = parse_bool(el, "collapsed")?;
        row.thick_top = parse_bool(el, "thickTop")?;
        row.thick_bot = parse_bool(el, "thickBot")?;
        row.ph = parse_bool(el, "ph")?;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "c"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                row.cells.push(Cell::build(&child, expected_ns)?);
            }
        }
        Ok(row)
    }

    fn append(&self, el: &mut XmlElement, ns: &str) {
        let _ = ns;
        set_unsigned_attr(el, "r", self.r);
        set_str_attr(el, "spans", self.spans.as_ref().map(|v| v.format()));
        set_unsigned_attr(el, "s", self.s);
        set_bool_attr(el, "customFormat", self.custom_format);
        if let Some(v) = self.ht {
            el.set_attribute("ht", None, Some(&v.to_string()))
                .expect("set ht attribute");
        }
        set_bool_attr(el, "hidden", self.hidden);
        set_bool_attr(el, "customHeight", self.custom_height);
        set_unsigned_attr(el, "outlineLevel", self.outline_level);
        set_bool_attr(el, "collapsed", self.collapsed);
        set_bool_attr(el, "thickTop", self.thick_top);
        set_bool_attr(el, "thickBot", self.thick_bot);
        set_bool_attr(el, "ph", self.ph);
    }
}

/// The worksheet's sheet data (`sml:sheetData`): the rows of cells.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SheetData {
    rows: Vec<Row>,
}

impl SheetData {
    /// Create an empty sheet data container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The rows.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The rows, mutably.
    pub fn rows_mut(&mut self) -> &mut Vec<Row> {
        &mut self.rows
    }

    /// Append a row.
    pub fn push(&mut self, row: Row) {
        self.rows.push(row);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:sheetData is in {:?} but the document namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let mut rows = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "row"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                rows.push(Row::build(&child, expected_ns)?);
            }
        }
        Ok(Self { rows })
    }

    fn append(&self, el: &mut XmlElement, ns: &str, doc: &anyxml::tree::Document) {
        for row in &self.rows {
            let mut row_el = doc
                .create_element("sml:row", Some(ns.into()))
                .expect("sml:row");
            row.append(&mut row_el, ns);
            for cell in &row.cells {
                let mut cell_el = doc.create_element("sml:c", Some(ns.into())).expect("sml:c");
                cell.append(&mut cell_el, ns);
                if let Some(f) = cell.f() {
                    let mut f_el = doc.create_element("sml:f", Some(ns.into())).expect("sml:f");
                    f_el.append_child(doc.create_text(f).expect("text"))
                        .expect("append text");
                    cell_el.append_child(f_el).expect("append sml:f");
                }
                if let Some(v) = cell.v() {
                    let mut v_el = doc.create_element("sml:v", Some(ns.into())).expect("sml:v");
                    v_el.append_child(doc.create_text(v.format()).expect("text"))
                        .expect("append text");
                    cell_el.append_child(v_el).expect("append sml:v");
                }
                if let Some(is) = cell.is() {
                    let mut is_el = doc
                        .create_element("sml:is", Some(ns.into()))
                        .expect("sml:is");
                    let mut t_el = doc.create_element("sml:t", Some(ns.into())).expect("sml:t");
                    t_el.append_child(doc.create_text(is.format()).expect("text"))
                        .expect("append text");
                    is_el.append_child(t_el).expect("append sml:t");
                    cell_el.append_child(is_el).expect("append sml:is");
                }
                row_el.append_child(cell_el).expect("append sml:c");
            }
            el.append_child(row_el).expect("append sml:row");
        }
    }
}

/// The SpreadsheetML worksheet part (`sml:worksheet`).
///
/// The schema requires a `sheetData` child; every other child is optional.
/// Children the current model does not implement are dropped on read.
#[derive(Debug, Clone, PartialEq)]
pub struct Worksheet {
    conformance: ConformanceClass,
    sheet_data: SheetData,
}

impl Default for Worksheet {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl Worksheet {
    /// Create a new empty worksheet with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            sheet_data: SheetData::new(),
        }
    }

    /// The conformance class this worksheet targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            SML_NS
        } else {
            SML_NS_TRANSITIONAL
        }
    }

    /// The sheet data (the rows of cells).
    pub fn sheet_data(&self) -> &SheetData {
        &self.sheet_data
    }

    /// The sheet data, mutably.
    pub fn sheet_data_mut(&mut self) -> &mut SheetData {
        &mut self.sheet_data
    }

    /// Set the sheet data.
    pub fn set_sheet_data(&mut self, v: SheetData) {
        self.sheet_data = v;
    }

    /// Parse a SpreadsheetML worksheet from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the current model. Children the
    /// current model does not implement are dropped.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        crate::ooxml::with_large_stack(move || {
            let root = validate_xml(PartName::SpreadsheetMLWorksheet, conformance, xml)?;
            Self::build(&root, conformance)
        })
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
        if root.local_name().as_ref() != "worksheet" {
            return Err(unsupported(format!(
                "expected <worksheet> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "worksheet root namespace does not match conformance {conformance:?} (expected {expected_ns})"
            )));
        }
        let mut sheet_data = None;
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            if child.local_name().as_ref() == "sheetData" && sheet_data.is_none() {
                sheet_data = Some(SheetData::build(&child, expected_ns)?);
            }
        }
        let Some(sheet_data) = sheet_data else {
            return Err(unsupported(
                "missing required <sheetData> element in worksheet",
            ));
        };
        Ok(Self {
            conformance,
            sheet_data,
        })
    }

    /// Serialize the worksheet to an XML string.
    ///
    /// The default namespace used is determined by the conformance class.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("sml:worksheet", Some(ns.into()))
            .expect("sml:worksheet");
        root.declare_namespace(Some("sml"), ns).expect("xmlns:sml");
        let mut sheet_data_el = doc
            .create_element("sml:sheetData", Some(ns.into()))
            .expect("sml:sheetData");
        self.sheet_data.append(&mut sheet_data_el, ns, &doc);
        root.append_child(sheet_data_el)
            .expect("append sml:sheetData");
        doc.append_child(root).expect("append sml:worksheet");
        doc.to_string()
    }
}

/// The shared string table part (`sml:sst`): the workbook's string pool.
///
/// A cell whose type is `s` stores its value as an index into this table; the
/// table's `count`/`uniqueCount` attributes record how many times the strings
/// were referenced and how many distinct strings there are.
///
/// Each `sml:si` entry is a rich-text container (`sml_CT_Rst`); when reading,
/// the text of each entry's runs (`sml:t` descendants) is concatenated in
/// document order into a single plain string, so that a cell's index resolves
/// to the entry's full text. Phonetically annotated text (`sml:rPh`) and
/// extension lists are dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedStringTable {
    conformance: ConformanceClass,
    count: Option<u64>,
    unique_count: Option<u64>,
    strings: Vec<ST_Xstring>,
}

impl Default for SharedStringTable {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl SharedStringTable {
    /// Create a new empty shared string table with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            count: None,
            unique_count: None,
            strings: Vec::new(),
        }
    }

    /// The conformance class this table targets.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Set the conformance class.
    pub fn set_conformance(&mut self, v: ConformanceClass) {
        self.conformance = v;
    }

    /// The declared total reference count (`count`).
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Set the declared total reference count.
    pub fn set_count(&mut self, v: Option<u64>) {
        self.count = v;
    }

    /// The declared number of distinct strings (`uniqueCount`).
    pub fn unique_count(&self) -> Option<u64> {
        self.unique_count
    }

    /// Set the declared number of distinct strings.
    pub fn set_unique_count(&mut self, v: Option<u64>) {
        self.unique_count = v;
    }

    /// The strings in the table, in order.
    pub fn strings(&self) -> &[ST_Xstring] {
        &self.strings
    }

    /// The strings in the table, mutably.
    pub fn strings_mut(&mut self) -> &mut Vec<ST_Xstring> {
        &mut self.strings
    }

    /// Append a string to the table.
    pub fn push(&mut self, s: impl Into<ST_Xstring>) {
        self.strings.push(s.into());
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            SML_NS
        } else {
            SML_NS_TRANSITIONAL
        }
    }

    /// Parse a SpreadsheetML shared string table from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the current model. A rich-text
    /// `sml:si` entry's runs are concatenated (in document order) into a
    /// single plain string, because a string cell's value is an index into
    /// this table and must resolve to the entry's full text.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        crate::ooxml::with_large_stack(move || {
            let root = validate_xml(PartName::SpreadsheetMLSharedStringTable, conformance, xml)?;
            Self::build(&root, conformance)
        })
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
        if root.local_name().as_ref() != "sst" {
            return Err(unsupported(format!(
                "expected <sst> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sst root namespace does not match conformance {conformance:?} (expected {expected_ns})"
            )));
        }
        let mut count = attr_unsigned_int(root, "count")?;
        let mut unique_count = attr_unsigned_int(root, "uniqueCount")?;
        let mut strings = Vec::new();
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "si"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                // A simple `si` entry carries a single `<t>` child; a rich-text
                // entry carries `<r>` runs, each with its own `<t>`. The runs'
                // text is concatenated in document order into one string, which
                // is what cell references resolve against.
                let mut text = String::new();
                let mut has_text = false;
                collect_si_text(&child, expected_ns, &mut text, &mut has_text);
                if has_text {
                    strings.push(ST_Xstring::new(text));
                }
            }
        }
        if count.is_none() {
            count = Some(strings.len() as u64);
        }
        if unique_count.is_none() {
            unique_count = Some(strings.len() as u64);
        }
        Ok(Self {
            conformance,
            count,
            unique_count,
            strings,
        })
    }

    /// Serialize the shared string table to an XML string.
    ///
    /// The default namespace used is determined by the conformance class.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("sml:sst", Some(ns.into()))
            .expect("sml:sst");
        root.declare_namespace(Some("sml"), ns).expect("xmlns:sml");
        set_unsigned_attr(&mut root, "count", self.count);
        set_unsigned_attr(&mut root, "uniqueCount", self.unique_count);
        for s in &self.strings {
            let mut si_el = doc
                .create_element("sml:si", Some(ns.into()))
                .expect("sml:si");
            let mut t_el = doc.create_element("sml:t", Some(ns.into())).expect("sml:t");
            t_el.append_child(doc.create_text(s.format()).expect("text"))
                .expect("append text");
            si_el.append_child(t_el).expect("append sml:t");
            root.append_child(si_el).expect("append sml:si");
        }
        doc.append_child(root).expect("append sml:sst");
        doc.to_string()
    }
}

/// Concatenate the text of every `<t>` descendant of a shared-string `<si>`
/// entry, in document order, into `text`. `has_text` records whether any `<t>`
/// was found, so that an entry with no text at all stays distinguishable from
/// an entry with empty text.
fn collect_si_text(
    el: &XmlElement,
    expected_ns: &str,
    text: &mut String,
    has_text: &mut bool,
) {
    if el.local_name().as_ref() == "t" && el.namespace_name().as_deref() == Some(expected_ns) {
        text.push_str(&el.text_content());
        *has_text = true;
        return;
    }
    let mut cursor = el.first_element_child();
    while let Some(child) = cursor {
        cursor = child.next_element_sibling();
        collect_si_text(&child, expected_ns, text, has_text);
    }
}

/// The SpreadsheetML styles part (`sml:styleSheet` element, the package's
/// `xl/styles.xml`): the workbook's style definitions.
///
/// The model mirrors `sml_CT_Stylesheet`: optional custom number formats
/// (`numFmts`), fonts (`fonts`), fills (`fills`), borders (`borders`), the
/// cell-format tables (`cellStyleXfs`, `cellXfs`, `cellStyles`), differential
/// formats (`dxfs`), table styles (`tableStyles`), and colors (`colors`).
/// Children the current model does not implement are dropped on read.
#[derive(Debug, Clone, PartialEq)]
pub struct Styles {
    conformance: ConformanceClass,
    num_fmts: Option<NumFmts>,
    fonts: Option<Fonts>,
    fills: Option<Fills>,
    borders: Option<Borders>,
    cell_style_xfs: Option<CellXfs>,
    cell_xfs: Option<CellXfs>,
    cell_styles: Option<CellStyles>,
    dxfs: Option<Dxfs>,
    table_styles: Option<TableStyles>,
    colors: Option<Colors>,
}

impl Default for Styles {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl Styles {
    /// Create an empty styles part with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            num_fmts: None,
            fonts: None,
            fills: None,
            borders: None,
            cell_style_xfs: None,
            cell_xfs: None,
            cell_styles: None,
            dxfs: None,
            table_styles: None,
            colors: None,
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

    /// Whether this styles part carries any content at all.
    pub fn is_empty(&self) -> bool {
        self.num_fmts.is_none()
            && self.fonts.is_none()
            && self.fills.is_none()
            && self.borders.is_none()
            && self.cell_style_xfs.is_none()
            && self.cell_xfs.is_none()
            && self.cell_styles.is_none()
            && self.dxfs.is_none()
            && self.table_styles.is_none()
            && self.colors.is_none()
    }

    /// The custom number formats (`numFmts`).
    pub fn num_fmts(&self) -> Option<&NumFmts> {
        self.num_fmts.as_ref()
    }

    /// Set the custom number formats, or `None` to clear.
    pub fn set_num_fmts(&mut self, v: Option<NumFmts>) {
        self.num_fmts = v;
    }

    /// The fonts (`fonts`).
    pub fn fonts(&self) -> Option<&Fonts> {
        self.fonts.as_ref()
    }

    /// Set the fonts, or `None` to clear.
    pub fn set_fonts(&mut self, v: Option<Fonts>) {
        self.fonts = v;
    }

    /// The fills (`fills`).
    pub fn fills(&self) -> Option<&Fills> {
        self.fills.as_ref()
    }

    /// Set the fills, or `None` to clear.
    pub fn set_fills(&mut self, v: Option<Fills>) {
        self.fills = v;
    }

    /// The borders (`borders`).
    pub fn borders(&self) -> Option<&Borders> {
        self.borders.as_ref()
    }

    /// Set the borders, or `None` to clear.
    pub fn set_borders(&mut self, v: Option<Borders>) {
        self.borders = v;
    }

    /// The named-style format table (`cellStyleXfs`).
    pub fn cell_style_xfs(&self) -> Option<&CellXfs> {
        self.cell_style_xfs.as_ref()
    }

    /// Set the named-style format table, or `None` to clear.
    pub fn set_cell_style_xfs(&mut self, v: Option<CellXfs>) {
        self.cell_style_xfs = v;
    }

    /// The cell format table (`cellXfs`), indexed by each cell's `s`
    /// attribute.
    pub fn cell_xfs(&self) -> Option<&CellXfs> {
        self.cell_xfs.as_ref()
    }

    /// Set the cell format table, or `None` to clear.
    pub fn set_cell_xfs(&mut self, v: Option<CellXfs>) {
        self.cell_xfs = v;
    }

    /// The named cell styles (`cellStyles`).
    pub fn cell_styles(&self) -> Option<&CellStyles> {
        self.cell_styles.as_ref()
    }

    /// Set the named cell styles, or `None` to clear.
    pub fn set_cell_styles(&mut self, v: Option<CellStyles>) {
        self.cell_styles = v;
    }

    /// The differential formats (`dxfs`), used by conditional formatting.
    pub fn dxfs(&self) -> Option<&Dxfs> {
        self.dxfs.as_ref()
    }

    /// Set the differential formats, or `None` to clear.
    pub fn set_dxfs(&mut self, v: Option<Dxfs>) {
        self.dxfs = v;
    }

    /// The table styles (`tableStyles`).
    pub fn table_styles(&self) -> Option<&TableStyles> {
        self.table_styles.as_ref()
    }

    /// Set the table styles, or `None` to clear.
    pub fn set_table_styles(&mut self, v: Option<TableStyles>) {
        self.table_styles = v;
    }

    /// The color palettes (`colors`).
    pub fn colors(&self) -> Option<&Colors> {
        self.colors.as_ref()
    }

    /// Set the color palettes, or `None` to clear.
    pub fn set_colors(&mut self, v: Option<Colors>) {
        self.colors = v;
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            SML_NS
        } else {
            SML_NS_TRANSITIONAL
        }
    }

    /// Parse a SpreadsheetML styles part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the current model. Children the
    /// current model does not implement are dropped.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        crate::ooxml::with_large_stack(move || {
            let root = validate_xml(PartName::SpreadsheetMLStyles, conformance, xml)?;
            Self::build(&root, conformance)
        })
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
        if root.local_name().as_ref() != "styleSheet" {
            return Err(unsupported(format!(
                "expected <styleSheet> but got <{}>",
                root.local_name()
            )));
        }
        if root.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "styleSheet root namespace does not match conformance {conformance:?} (expected {expected_ns})"
            )));
        }
        let mut num_fmts = None;
        let mut fonts = None;
        let mut fills = None;
        let mut borders = None;
        let mut cell_style_xfs = None;
        let mut cell_xfs = None;
        let mut cell_styles = None;
        let mut dxfs = None;
        let mut table_styles = None;
        let mut colors = None;
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "numFmts" if num_fmts.is_none() => {
                    num_fmts = Some(NumFmts::build(&child, expected_ns)?);
                }
                "fonts" if fonts.is_none() => {
                    fonts = Some(Fonts::build(&child, expected_ns)?);
                }
                "fills" if fills.is_none() => {
                    fills = Some(Fills::build(&child, expected_ns)?);
                }
                "borders" if borders.is_none() => {
                    borders = Some(Borders::build(&child, expected_ns)?);
                }
                "cellStyleXfs" if cell_style_xfs.is_none() => {
                    cell_style_xfs = Some(CellXfs::build(&child, expected_ns)?);
                }
                "cellXfs" if cell_xfs.is_none() => {
                    cell_xfs = Some(CellXfs::build(&child, expected_ns)?);
                }
                "cellStyles" if cell_styles.is_none() => {
                    cell_styles = Some(CellStyles::build(&child, expected_ns)?);
                }
                "dxfs" if dxfs.is_none() => {
                    dxfs = Some(Dxfs::build(&child, expected_ns)?);
                }
                "tableStyles" if table_styles.is_none() => {
                    table_styles = Some(TableStyles::build(&child, expected_ns)?);
                }
                "colors" if colors.is_none() => {
                    colors = Some(Colors::build(&child, expected_ns)?);
                }
                _ => {}
            }
        }
        Ok(Self {
            conformance,
            num_fmts,
            fonts,
            fills,
            borders,
            cell_style_xfs,
            cell_xfs,
            cell_styles,
            dxfs,
            table_styles,
            colors,
        })
    }

    /// Serialize the styles part to an XML string.
    ///
    /// The default namespace used is determined by the conformance class.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("sml:styleSheet", Some(ns.into()))
            .expect("sml:styleSheet");
        root.declare_namespace(Some("sml"), ns).expect("xmlns:sml");
        if let Some(v) = &self.num_fmts {
            let mut el = doc
                .create_element("sml:numFmts", Some(ns.into()))
                .expect("sml:numFmts");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:numFmts");
        }
        if let Some(v) = &self.fonts {
            let mut el = doc
                .create_element("sml:fonts", Some(ns.into()))
                .expect("sml:fonts");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:fonts");
        }
        if let Some(v) = &self.fills {
            let mut el = doc
                .create_element("sml:fills", Some(ns.into()))
                .expect("sml:fills");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:fills");
        }
        if let Some(v) = &self.borders {
            let mut el = doc
                .create_element("sml:borders", Some(ns.into()))
                .expect("sml:borders");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:borders");
        }
        if let Some(v) = &self.cell_style_xfs {
            let mut el = doc
                .create_element("sml:cellStyleXfs", Some(ns.into()))
                .expect("sml:cellStyleXfs");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:cellStyleXfs");
        }
        if let Some(v) = &self.cell_xfs {
            let mut el = doc
                .create_element("sml:cellXfs", Some(ns.into()))
                .expect("sml:cellXfs");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:cellXfs");
        }
        if let Some(v) = &self.cell_styles {
            let mut el = doc
                .create_element("sml:cellStyles", Some(ns.into()))
                .expect("sml:cellStyles");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:cellStyles");
        }
        if let Some(v) = &self.dxfs {
            let mut el = doc
                .create_element("sml:dxfs", Some(ns.into()))
                .expect("sml:dxfs");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:dxfs");
        }
        if let Some(v) = &self.table_styles {
            let mut el = doc
                .create_element("sml:tableStyles", Some(ns.into()))
                .expect("sml:tableStyles");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:tableStyles");
        }
        if let Some(v) = &self.colors {
            let mut el = doc
                .create_element("sml:colors", Some(ns.into()))
                .expect("sml:colors");
            v.append(&mut el, &doc, ns);
            root.append_child(el).expect("append sml:colors");
        }
        doc.append_child(root).expect("append sml:styleSheet");
        doc.to_string()
    }
}

/// The custom number formats of a styles part (`sml:numFmts`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NumFmts {
    count: Option<u64>,
    num_fmts: Vec<NumFmt>,
}

impl NumFmts {
    /// Create an empty custom number formats container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The declared count attribute.
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Set the declared count attribute.
    pub fn set_count(&mut self, v: Option<u64>) {
        self.count = v;
    }

    /// The number formats, in declaration order.
    pub fn num_fmts(&self) -> &[NumFmt] {
        &self.num_fmts
    }

    /// The number formats, mutably.
    pub fn num_fmts_mut(&mut self) -> &mut Vec<NumFmt> {
        &mut self.num_fmts
    }

    /// Append a number format.
    pub fn push(&mut self, v: NumFmt) {
        self.num_fmts.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:numFmts is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let count = attr_unsigned_int(el, "count")?;
        let mut num_fmts = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "numFmt"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                num_fmts.push(NumFmt::build(&child)?);
            }
        }
        Ok(Self { count, num_fmts })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_unsigned_attr(el, "count", self.count);
        for v in &self.num_fmts {
            let mut fmt_el = doc
                .create_element("sml:numFmt", Some(ns.into()))
                .expect("sml:numFmt");
            v.append(&mut fmt_el);
            el.append_child(fmt_el).expect("append sml:numFmt");
        }
    }
}

/// One custom number format (`sml:numFmt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumFmt {
    num_fmt_id: u64,
    format_code: ST_Xstring,
}

impl NumFmt {
    /// Create a number format with the given id and format code.
    pub fn new(num_fmt_id: u64, format_code: impl Into<ST_Xstring>) -> Self {
        Self {
            num_fmt_id,
            format_code: format_code.into(),
        }
    }

    /// The format id (`numFmtId`).
    pub fn num_fmt_id(&self) -> u64 {
        self.num_fmt_id
    }

    /// Set the format id.
    pub fn set_num_fmt_id(&mut self, v: u64) {
        self.num_fmt_id = v;
    }

    /// The format code (`formatCode`).
    pub fn format_code(&self) -> &ST_Xstring {
        &self.format_code
    }

    /// Set the format code.
    pub fn set_format_code(&mut self, v: impl Into<ST_Xstring>) {
        self.format_code = v.into();
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let num_fmt_id = attr_unsigned_int(el, "numFmtId")?
            .ok_or_else(|| unsupported("missing numFmtId attribute on sml:numFmt"))?;
        let format_code = attr(el, "formatCode")
            .map(ST_Xstring::new)
            .ok_or_else(|| unsupported("missing formatCode attribute on sml:numFmt"))?;
        Ok(Self {
            num_fmt_id,
            format_code,
        })
    }

    fn append(&self, el: &mut XmlElement) {
        set_unsigned_attr(el, "numFmtId", Some(self.num_fmt_id));
        el.set_attribute("formatCode", None, Some(self.format_code.format()))
            .expect("set formatCode attribute");
    }
}

/// The fonts of a styles part (`sml:fonts`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fonts {
    count: Option<u64>,
    fonts: Vec<Font>,
}

impl Fonts {
    /// Create an empty fonts container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The declared count attribute.
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Set the declared count attribute.
    pub fn set_count(&mut self, v: Option<u64>) {
        self.count = v;
    }

    /// The fonts, in declaration order.
    pub fn fonts(&self) -> &[Font] {
        &self.fonts
    }

    /// The fonts, mutably.
    pub fn fonts_mut(&mut self) -> &mut Vec<Font> {
        &mut self.fonts
    }

    /// Append a font.
    pub fn push(&mut self, v: Font) {
        self.fonts.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:fonts is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let count = attr_unsigned_int(el, "count")?;
        let mut fonts = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "font"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                fonts.push(Font::build(&child, expected_ns)?);
            }
        }
        Ok(Self { count, fonts })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_unsigned_attr(el, "count", self.count);
        for v in &self.fonts {
            let mut font_el = doc
                .create_element("sml:font", Some(ns.into()))
                .expect("sml:font");
            v.append(&mut font_el, doc, ns);
            el.append_child(font_el).expect("append sml:font");
        }
    }
}

/// One font definition (`sml:font`).
///
/// The schema models the font as an unordered choice of property elements;
/// the model keeps the properties this crate exposes and drops the rest.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Font {
    name: Option<ST_Xstring>,
    bold: Option<bool>,
    italic: Option<bool>,
    strike: Option<bool>,
    size: Option<f64>,
    color: Option<FontColor>,
    underline: Option<ST_Xstring>,
    vert_align: Option<ST_Xstring>,
    scheme: Option<ST_Xstring>,
    family: Option<i64>,
    charset: Option<i64>,
}

impl Font {
    /// Create an empty font.
    pub fn new() -> Self {
        Self::default()
    }

    /// The font name (`name`).
    pub fn name(&self) -> Option<&ST_Xstring> {
        self.name.as_ref()
    }

    /// Set the font name.
    pub fn set_name(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.name = v.map(Into::into);
    }

    /// Whether the font is bold (`b`).
    pub fn bold(&self) -> Option<bool> {
        self.bold
    }

    /// Set the bold flag.
    pub fn set_bold(&mut self, v: Option<bool>) {
        self.bold = v;
    }

    /// Whether the font is italic (`i`).
    pub fn italic(&self) -> Option<bool> {
        self.italic
    }

    /// Set the italic flag.
    pub fn set_italic(&mut self, v: Option<bool>) {
        self.italic = v;
    }

    /// Whether the font is struck out (`strike`).
    pub fn strike(&self) -> Option<bool> {
        self.strike
    }

    /// Set the strike flag.
    pub fn set_strike(&mut self, v: Option<bool>) {
        self.strike = v;
    }

    /// The font size in points (`sz`).
    pub fn size(&self) -> Option<f64> {
        self.size
    }

    /// Set the font size.
    pub fn set_size(&mut self, v: Option<f64>) {
        self.size = v;
    }

    /// The font color (`color`).
    pub fn color(&self) -> Option<&FontColor> {
        self.color.as_ref()
    }

    /// Set the font color, or `None` to clear.
    pub fn set_color(&mut self, v: Option<FontColor>) {
        self.color = v;
    }

    /// The underline style (`u`).
    pub fn underline(&self) -> Option<&ST_Xstring> {
        self.underline.as_ref()
    }

    /// Set the underline style.
    pub fn set_underline(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.underline = v.map(Into::into);
    }

    /// The vertical alignment of the font (`vertAlign`).
    pub fn vert_align(&self) -> Option<&ST_Xstring> {
        self.vert_align.as_ref()
    }

    /// Set the vertical alignment.
    pub fn set_vert_align(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.vert_align = v.map(Into::into);
    }

    /// The font scheme (`scheme`): `none`, `major`, or `minor`.
    pub fn scheme(&self) -> Option<&ST_Xstring> {
        self.scheme.as_ref()
    }

    /// Set the font scheme.
    pub fn set_scheme(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.scheme = v.map(Into::into);
    }

    /// The font family (`family`).
    pub fn family(&self) -> Option<i64> {
        self.family
    }

    /// Set the font family.
    pub fn set_family(&mut self, v: Option<i64>) {
        self.family = v;
    }

    /// The font charset (`charset`).
    pub fn charset(&self) -> Option<i64> {
        self.charset
    }

    /// Set the font charset.
    pub fn set_charset(&mut self, v: Option<i64>) {
        self.charset = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:font is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let mut font = Self::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "name" => {
                    font.name = attr(&child, "val").map(ST_Xstring::new);
                }
                "b" | "i" | "strike" => {
                    let v = parse_bool(&child, "val")?;
                    match child.local_name().as_ref() {
                        "b" => font.bold = v,
                        "i" => font.italic = v,
                        _ => font.strike = v,
                    }
                }
                "sz" => {
                    font.size = attr_double(&child, "val")?;
                }
                "color" => {
                    font.color = FontColor::build(&child)?;
                }
                "u" => {
                    font.underline = attr(&child, "val").map(ST_Xstring::new);
                }
                "vertAlign" => {
                    font.vert_align = attr(&child, "val").map(ST_Xstring::new);
                }
                "scheme" => {
                    font.scheme = attr(&child, "val").map(ST_Xstring::new);
                }
                "family" => {
                    font.family = attr_int(&child, "val")?;
                }
                "charset" => {
                    font.charset = attr_int(&child, "val")?;
                }
                _ => {}
            }
        }
        Ok(font)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.name {
            let mut name_el = doc
                .create_element("sml:name", Some(ns.into()))
                .expect("sml:name");
            name_el
                .set_attribute("val", None, Some(v.format()))
                .expect("set val attribute");
            el.append_child(name_el).expect("append sml:name");
        }
        if let Some(v) = &self.color {
            let mut color_el = doc
                .create_element("sml:color", Some(ns.into()))
                .expect("sml:color");
            v.append(&mut color_el, doc, ns);
            el.append_child(color_el).expect("append sml:color");
        }
        for (name, value) in [
            ("b", self.bold),
            ("i", self.italic),
            ("strike", self.strike),
        ] {
            if let Some(v) = value {
                let mut prop_el = doc
                    .create_element(format!("sml:{name}").as_str(), Some(ns.into()))
                    .expect("sml boolean property");
                set_bool_attr(&mut prop_el, "val", Some(v));
                el.append_child(prop_el).expect("append boolean property");
            }
        }
        if let Some(v) = self.size {
            let mut sz_el = doc
                .create_element("sml:sz", Some(ns.into()))
                .expect("sml:sz");
            sz_el
                .set_attribute("val", None, Some(&v.to_string()))
                .expect("set val attribute");
            el.append_child(sz_el).expect("append sml:sz");
        }
        for (name, value) in [
            ("u", self.underline.as_ref()),
            ("vertAlign", self.vert_align.as_ref()),
            ("scheme", self.scheme.as_ref()),
        ] {
            if let Some(v) = value {
                let mut prop_el = doc
                    .create_element(format!("sml:{name}").as_str(), Some(ns.into()))
                    .expect("sml string property");
                prop_el
                    .set_attribute("val", None, Some(v.format()))
                    .expect("set val attribute");
                el.append_child(prop_el).expect("append string property");
            }
        }
        for (name, value) in [("family", self.family), ("charset", self.charset)] {
            if let Some(v) = value {
                let mut prop_el = doc
                    .create_element(format!("sml:{name}").as_str(), Some(ns.into()))
                    .expect("sml int property");
                set_int_attr(&mut prop_el, "val", Some(v));
                el.append_child(prop_el).expect("append int property");
            }
        }
    }
}

/// A color reference (`sml_CT_Color`), shared by fonts, fills, and borders.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FontColor {
    auto: Option<bool>,
    indexed: Option<u64>,
    rgb: Option<String>,
    theme: Option<u64>,
    tint: Option<f64>,
}

impl FontColor {
    /// Create an empty color.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the color is automatic (`auto`).
    pub fn auto(&self) -> Option<bool> {
        self.auto
    }

    /// Set the automatic flag.
    pub fn set_auto(&mut self, v: Option<bool>) {
        self.auto = v;
    }

    /// The indexed color (`indexed`).
    pub fn indexed(&self) -> Option<u64> {
        self.indexed
    }

    /// Set the indexed color.
    pub fn set_indexed(&mut self, v: Option<u64>) {
        self.indexed = v;
    }

    /// The RGB color (`rgb`), an 8-digit hex string.
    pub fn rgb(&self) -> Option<&str> {
        self.rgb.as_deref()
    }

    /// Set the RGB color.
    pub fn set_rgb(&mut self, v: Option<impl Into<String>>) {
        self.rgb = v.map(Into::into);
    }

    /// The theme color index (`theme`).
    pub fn theme(&self) -> Option<u64> {
        self.theme
    }

    /// Set the theme color index.
    pub fn set_theme(&mut self, v: Option<u64>) {
        self.theme = v;
    }

    /// The tint adjustment (`tint`).
    pub fn tint(&self) -> Option<f64> {
        self.tint
    }

    /// Set the tint adjustment.
    pub fn set_tint(&mut self, v: Option<f64>) {
        self.tint = v;
    }

    fn build(el: &XmlElement) -> Result<Option<Self>, OOXMLPartError> {
        let mut color = Self::new();
        color.auto = parse_bool(el, "auto")?;
        color.indexed = attr_unsigned_int(el, "indexed")?;
        color.rgb = attr(el, "rgb");
        color.theme = attr_unsigned_int(el, "theme")?;
        color.tint = attr_double(el, "tint")?;
        Ok(Some(color))
    }

    fn append(&self, el: &mut XmlElement, _doc: &anyxml::tree::Document, _ns: &str) {
        set_bool_attr(el, "auto", self.auto);
        set_unsigned_attr(el, "indexed", self.indexed);
        set_str_attr(el, "rgb", self.rgb.as_deref());
        set_unsigned_attr(el, "theme", self.theme);
        if let Some(v) = self.tint {
            el.set_attribute("tint", None, Some(&v.to_string()))
                .expect("set tint attribute");
        }
    }
}

/// The fills of a styles part (`sml:fills`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fills {
    count: Option<u64>,
    fills: Vec<Fill>,
}

impl Fills {
    /// Create an empty fills container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The declared count attribute.
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Set the declared count attribute.
    pub fn set_count(&mut self, v: Option<u64>) {
        self.count = v;
    }

    /// The fills, in declaration order.
    pub fn fills(&self) -> &[Fill] {
        &self.fills
    }

    /// The fills, mutably.
    pub fn fills_mut(&mut self) -> &mut Vec<Fill> {
        &mut self.fills
    }

    /// Append a fill.
    pub fn push(&mut self, v: Fill) {
        self.fills.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:fills is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let count = attr_unsigned_int(el, "count")?;
        let mut fills = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "fill"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                fills.push(Fill::build(&child, expected_ns)?);
            }
        }
        Ok(Self { count, fills })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_unsigned_attr(el, "count", self.count);
        for v in &self.fills {
            let mut fill_el = doc
                .create_element("sml:fill", Some(ns.into()))
                .expect("sml:fill");
            v.append(&mut fill_el, doc, ns);
            el.append_child(fill_el).expect("append sml:fill");
        }
    }
}

/// One fill definition (`sml:fill`): a pattern fill or a gradient fill.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fill {
    pattern_type: Option<ST_Xstring>,
    fg_color: Option<FontColor>,
    bg_color: Option<FontColor>,
}

impl Fill {
    /// Create an empty fill.
    pub fn new() -> Self {
        Self::default()
    }

    /// The pattern type (`patternType`).
    pub fn pattern_type(&self) -> Option<&ST_Xstring> {
        self.pattern_type.as_ref()
    }

    /// Set the pattern type.
    pub fn set_pattern_type(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.pattern_type = v.map(Into::into);
    }

    /// The foreground color (`fgColor`).
    pub fn fg_color(&self) -> Option<&FontColor> {
        self.fg_color.as_ref()
    }

    /// Set the foreground color, or `None` to clear.
    pub fn set_fg_color(&mut self, v: Option<FontColor>) {
        self.fg_color = v;
    }

    /// The background color (`bgColor`).
    pub fn bg_color(&self) -> Option<&FontColor> {
        self.bg_color.as_ref()
    }

    /// Set the background color, or `None` to clear.
    pub fn set_bg_color(&mut self, v: Option<FontColor>) {
        self.bg_color = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:fill is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let mut fill = Self::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            if child.local_name().as_ref() == "patternFill" {
                fill.pattern_type = attr(&child, "patternType").map(ST_Xstring::new);
                let mut pf_cursor = child.first_element_child();
                while let Some(pf_child) = pf_cursor {
                    pf_cursor = pf_child.next_element_sibling();
                    if pf_child.local_name().as_ref() == "fgColor" {
                        fill.fg_color = FontColor::build(&pf_child)?;
                    } else if pf_child.local_name().as_ref() == "bgColor" {
                        fill.bg_color = FontColor::build(&pf_child)?;
                    }
                }
            }
        }
        Ok(fill)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        let mut pf_el = doc
            .create_element("sml:patternFill", Some(ns.into()))
            .expect("sml:patternFill");
        set_literal_attr(&mut pf_el, "patternType", self.pattern_type.as_ref());
        if let Some(v) = &self.fg_color {
            let mut color_el = doc
                .create_element("sml:fgColor", Some(ns.into()))
                .expect("sml:fgColor");
            v.append(&mut color_el, doc, ns);
            pf_el.append_child(color_el).expect("append sml:fgColor");
        }
        if let Some(v) = &self.bg_color {
            let mut color_el = doc
                .create_element("sml:bgColor", Some(ns.into()))
                .expect("sml:bgColor");
            v.append(&mut color_el, doc, ns);
            pf_el.append_child(color_el).expect("append sml:bgColor");
        }
        el.append_child(pf_el).expect("append sml:patternFill");
    }
}

/// The borders of a styles part (`sml:borders`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Borders {
    count: Option<u64>,
    borders: Vec<Border>,
}

impl Borders {
    /// Create an empty borders container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The declared count attribute.
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Set the declared count attribute.
    pub fn set_count(&mut self, v: Option<u64>) {
        self.count = v;
    }

    /// The borders, in declaration order.
    pub fn borders(&self) -> &[Border] {
        &self.borders
    }

    /// The borders, mutably.
    pub fn borders_mut(&mut self) -> &mut Vec<Border> {
        &mut self.borders
    }

    /// Append a border.
    pub fn push(&mut self, v: Border) {
        self.borders.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:borders is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let count = attr_unsigned_int(el, "count")?;
        let mut borders = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "border"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                borders.push(Border::build(&child, expected_ns)?);
            }
        }
        Ok(Self { count, borders })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_unsigned_attr(el, "count", self.count);
        for v in &self.borders {
            let mut border_el = doc
                .create_element("sml:border", Some(ns.into()))
                .expect("sml:border");
            v.append(&mut border_el, doc, ns);
            el.append_child(border_el).expect("append sml:border");
        }
    }
}

/// One border definition (`sml:border`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Border {
    left: Option<BorderPr>,
    right: Option<BorderPr>,
    top: Option<BorderPr>,
    bottom: Option<BorderPr>,
    diagonal: Option<BorderPr>,
    vertical: Option<BorderPr>,
    horizontal: Option<BorderPr>,
}

impl Border {
    /// Create an empty border.
    pub fn new() -> Self {
        Self::default()
    }

    /// The left border line.
    pub fn left(&self) -> Option<&BorderPr> {
        self.left.as_ref()
    }

    /// Set the left border line, or `None` to clear.
    pub fn set_left(&mut self, v: Option<BorderPr>) {
        self.left = v;
    }

    /// The right border line.
    pub fn right(&self) -> Option<&BorderPr> {
        self.right.as_ref()
    }

    /// Set the right border line, or `None` to clear.
    pub fn set_right(&mut self, v: Option<BorderPr>) {
        self.right = v;
    }

    /// The top border line.
    pub fn top(&self) -> Option<&BorderPr> {
        self.top.as_ref()
    }

    /// Set the top border line, or `None` to clear.
    pub fn set_top(&mut self, v: Option<BorderPr>) {
        self.top = v;
    }

    /// The bottom border line.
    pub fn bottom(&self) -> Option<&BorderPr> {
        self.bottom.as_ref()
    }

    /// Set the bottom border line, or `None` to clear.
    pub fn set_bottom(&mut self, v: Option<BorderPr>) {
        self.bottom = v;
    }

    /// The diagonal border line.
    pub fn diagonal(&self) -> Option<&BorderPr> {
        self.diagonal.as_ref()
    }

    /// Set the diagonal border line, or `None` to clear.
    pub fn set_diagonal(&mut self, v: Option<BorderPr>) {
        self.diagonal = v;
    }

    /// The vertical border line.
    pub fn vertical(&self) -> Option<&BorderPr> {
        self.vertical.as_ref()
    }

    /// Set the vertical border line, or `None` to clear.
    pub fn set_vertical(&mut self, v: Option<BorderPr>) {
        self.vertical = v;
    }

    /// The horizontal border line.
    pub fn horizontal(&self) -> Option<&BorderPr> {
        self.horizontal.as_ref()
    }

    /// Set the horizontal border line, or `None` to clear.
    pub fn set_horizontal(&mut self, v: Option<BorderPr>) {
        self.horizontal = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:border is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let mut border = Self::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "start" | "left" => border.left = BorderPr::build(&child)?,
                "end" | "right" => border.right = BorderPr::build(&child)?,
                "top" => border.top = BorderPr::build(&child)?,
                "bottom" => border.bottom = BorderPr::build(&child)?,
                "diagonal" => border.diagonal = BorderPr::build(&child)?,
                "vertical" => border.vertical = BorderPr::build(&child)?,
                "horizontal" => border.horizontal = BorderPr::build(&child)?,
                _ => {}
            }
        }
        Ok(border)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        for (name, value) in [
            ("start", self.left.as_ref()),
            ("end", self.right.as_ref()),
            ("top", self.top.as_ref()),
            ("bottom", self.bottom.as_ref()),
            ("diagonal", self.diagonal.as_ref()),
            ("vertical", self.vertical.as_ref()),
            ("horizontal", self.horizontal.as_ref()),
        ] {
            if let Some(v) = value {
                let mut pr_el = doc
                    .create_element(format!("sml:{name}").as_str(), Some(ns.into()))
                    .expect("sml border property");
                v.append(&mut pr_el, doc, ns);
                el.append_child(pr_el).expect("append border property");
            }
        }
    }
}

/// One border line (`sml_CT_BorderPr`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BorderPr {
    style: Option<ST_Xstring>,
    color: Option<FontColor>,
}

impl BorderPr {
    /// Create an empty border line.
    pub fn new() -> Self {
        Self::default()
    }

    /// The border style (`style`).
    pub fn style(&self) -> Option<&ST_Xstring> {
        self.style.as_ref()
    }

    /// Set the border style.
    pub fn set_style(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.style = v.map(Into::into);
    }

    /// The border color.
    pub fn color(&self) -> Option<&FontColor> {
        self.color.as_ref()
    }

    /// Set the border color, or `None` to clear.
    pub fn set_color(&mut self, v: Option<FontColor>) {
        self.color = v;
    }

    fn build(el: &XmlElement) -> Result<Option<Self>, OOXMLPartError> {
        let mut pr = Self::new();
        pr.style = attr(el, "style").map(ST_Xstring::new);
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "color" {
                pr.color = FontColor::build(&child)?;
                break;
            }
        }
        Ok(Some(pr))
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_literal_attr(el, "style", self.style.as_ref());
        if let Some(v) = &self.color {
            let mut color_el = doc
                .create_element("sml:color", Some(ns.into()))
                .expect("sml:color");
            v.append(&mut color_el, doc, ns);
            el.append_child(color_el).expect("append sml:color");
        }
    }
}

/// A cell format table (`sml:cellStyleXfs` or `sml:cellXfs`): an ordered list
/// of [`Xf`] formats.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CellXfs {
    count: Option<u64>,
    xfs: Vec<Xf>,
}

impl CellXfs {
    /// Create an empty cell format table.
    pub fn new() -> Self {
        Self::default()
    }

    /// The declared count attribute.
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Set the declared count attribute.
    pub fn set_count(&mut self, v: Option<u64>) {
        self.count = v;
    }

    /// The formats, in declaration order.
    pub fn xfs(&self) -> &[Xf] {
        &self.xfs
    }

    /// The formats, mutably.
    pub fn xfs_mut(&mut self) -> &mut Vec<Xf> {
        &mut self.xfs
    }

    /// Append a format.
    pub fn push(&mut self, v: Xf) {
        self.xfs.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "cell format table is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let count = attr_unsigned_int(el, "count")?;
        let mut xfs = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "xf"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                xfs.push(Xf::build(&child)?);
            }
        }
        Ok(Self { count, xfs })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_unsigned_attr(el, "count", self.count);
        for v in &self.xfs {
            let mut xf_el = doc
                .create_element("sml:xf", Some(ns.into()))
                .expect("sml:xf");
            v.append(&mut xf_el, doc, ns);
            el.append_child(xf_el).expect("append sml:xf");
        }
    }
}

/// One cell format (`sml_CT_Xf`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Xf {
    num_fmt_id: Option<u64>,
    font_id: Option<u64>,
    fill_id: Option<u64>,
    border_id: Option<u64>,
    xf_id: Option<u64>,
    quote_prefix: Option<bool>,
    pivot_button: Option<bool>,
    apply_number_format: Option<bool>,
    apply_font: Option<bool>,
    apply_fill: Option<bool>,
    apply_border: Option<bool>,
    apply_alignment: Option<bool>,
    apply_protection: Option<bool>,
    alignment: Option<CellAlignment>,
    protection: Option<CellProtection>,
}

impl Xf {
    /// Create an empty cell format.
    pub fn new() -> Self {
        Self::default()
    }

    /// The number format id (`numFmtId`).
    pub fn num_fmt_id(&self) -> Option<u64> {
        self.num_fmt_id
    }

    /// Set the number format id.
    pub fn set_num_fmt_id(&mut self, v: Option<u64>) {
        self.num_fmt_id = v;
    }

    /// The font id (`fontId`).
    pub fn font_id(&self) -> Option<u64> {
        self.font_id
    }

    /// Set the font id.
    pub fn set_font_id(&mut self, v: Option<u64>) {
        self.font_id = v;
    }

    /// The fill id (`fillId`).
    pub fn fill_id(&self) -> Option<u64> {
        self.fill_id
    }

    /// Set the fill id.
    pub fn set_fill_id(&mut self, v: Option<u64>) {
        self.fill_id = v;
    }

    /// The border id (`borderId`).
    pub fn border_id(&self) -> Option<u64> {
        self.border_id
    }

    /// Set the border id.
    pub fn set_border_id(&mut self, v: Option<u64>) {
        self.border_id = v;
    }

    /// The cell style xf id (`xfId`).
    pub fn xf_id(&self) -> Option<u64> {
        self.xf_id
    }

    /// Set the cell style xf id.
    pub fn set_xf_id(&mut self, v: Option<u64>) {
        self.xf_id = v;
    }

    /// Whether the cell format applies a quote prefix (`quotePrefix`).
    pub fn quote_prefix(&self) -> Option<bool> {
        self.quote_prefix
    }

    /// Set the quote-prefix flag.
    pub fn set_quote_prefix(&mut self, v: Option<bool>) {
        self.quote_prefix = v;
    }

    /// Whether the cell format is a pivot button (`pivotButton`).
    pub fn pivot_button(&self) -> Option<bool> {
        self.pivot_button
    }

    /// Set the pivot-button flag.
    pub fn set_pivot_button(&mut self, v: Option<bool>) {
        self.pivot_button = v;
    }

    /// Whether the number format is applied (`applyNumberFormat`).
    pub fn apply_number_format(&self) -> Option<bool> {
        self.apply_number_format
    }

    /// Set the apply-number-format flag.
    pub fn set_apply_number_format(&mut self, v: Option<bool>) {
        self.apply_number_format = v;
    }

    /// Whether the font is applied (`applyFont`).
    pub fn apply_font(&self) -> Option<bool> {
        self.apply_font
    }

    /// Set the apply-font flag.
    pub fn set_apply_font(&mut self, v: Option<bool>) {
        self.apply_font = v;
    }

    /// Whether the fill is applied (`applyFill`).
    pub fn apply_fill(&self) -> Option<bool> {
        self.apply_fill
    }

    /// Set the apply-fill flag.
    pub fn set_apply_fill(&mut self, v: Option<bool>) {
        self.apply_fill = v;
    }

    /// Whether the border is applied (`applyBorder`).
    pub fn apply_border(&self) -> Option<bool> {
        self.apply_border
    }

    /// Set the apply-border flag.
    pub fn set_apply_border(&mut self, v: Option<bool>) {
        self.apply_border = v;
    }

    /// Whether the alignment is applied (`applyAlignment`).
    pub fn apply_alignment(&self) -> Option<bool> {
        self.apply_alignment
    }

    /// Set the apply-alignment flag.
    pub fn set_apply_alignment(&mut self, v: Option<bool>) {
        self.apply_alignment = v;
    }

    /// Whether the protection is applied (`applyProtection`).
    pub fn apply_protection(&self) -> Option<bool> {
        self.apply_protection
    }

    /// Set the apply-protection flag.
    pub fn set_apply_protection(&mut self, v: Option<bool>) {
        self.apply_protection = v;
    }

    /// The cell alignment.
    pub fn alignment(&self) -> Option<&CellAlignment> {
        self.alignment.as_ref()
    }

    /// Set the cell alignment, or `None` to clear.
    pub fn set_alignment(&mut self, v: Option<CellAlignment>) {
        self.alignment = v;
    }

    /// The cell protection.
    pub fn protection(&self) -> Option<&CellProtection> {
        self.protection.as_ref()
    }

    /// Set the cell protection, or `None` to clear.
    pub fn set_protection(&mut self, v: Option<CellProtection>) {
        self.protection = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let mut xf = Self::new();
        xf.num_fmt_id = attr_unsigned_int(el, "numFmtId")?;
        xf.font_id = attr_unsigned_int(el, "fontId")?;
        xf.fill_id = attr_unsigned_int(el, "fillId")?;
        xf.border_id = attr_unsigned_int(el, "borderId")?;
        xf.xf_id = attr_unsigned_int(el, "xfId")?;
        xf.quote_prefix = parse_bool(el, "quotePrefix")?;
        xf.pivot_button = parse_bool(el, "pivotButton")?;
        xf.apply_number_format = parse_bool(el, "applyNumberFormat")?;
        xf.apply_font = parse_bool(el, "applyFont")?;
        xf.apply_fill = parse_bool(el, "applyFill")?;
        xf.apply_border = parse_bool(el, "applyBorder")?;
        xf.apply_alignment = parse_bool(el, "applyAlignment")?;
        xf.apply_protection = parse_bool(el, "applyProtection")?;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            match child.local_name().as_ref() {
                "alignment" => xf.alignment = CellAlignment::build(&child)?,
                "protection" => xf.protection = CellProtection::build(&child)?,
                _ => {}
            }
        }
        Ok(xf)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_unsigned_attr(el, "numFmtId", self.num_fmt_id);
        set_unsigned_attr(el, "fontId", self.font_id);
        set_unsigned_attr(el, "fillId", self.fill_id);
        set_unsigned_attr(el, "borderId", self.border_id);
        set_unsigned_attr(el, "xfId", self.xf_id);
        set_bool_attr(el, "quotePrefix", self.quote_prefix);
        set_bool_attr(el, "pivotButton", self.pivot_button);
        set_bool_attr(el, "applyNumberFormat", self.apply_number_format);
        set_bool_attr(el, "applyFont", self.apply_font);
        set_bool_attr(el, "applyFill", self.apply_fill);
        set_bool_attr(el, "applyBorder", self.apply_border);
        set_bool_attr(el, "applyAlignment", self.apply_alignment);
        set_bool_attr(el, "applyProtection", self.apply_protection);
        if let Some(v) = &self.alignment {
            let mut el2 = doc
                .create_element("sml:alignment", Some(ns.into()))
                .expect("sml:alignment");
            v.append(&mut el2);
            el.append_child(el2).expect("append sml:alignment");
        }
        if let Some(v) = &self.protection {
            let mut el2 = doc
                .create_element("sml:protection", Some(ns.into()))
                .expect("sml:protection");
            v.append(&mut el2);
            el.append_child(el2).expect("append sml:protection");
        }
    }
}

/// The cell alignment of a cell format (`sml_CT_CellAlignment`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CellAlignment {
    horizontal: Option<ST_Xstring>,
    vertical: Option<ST_Xstring>,
    text_rotation: Option<u64>,
    wrap_text: Option<bool>,
    indent: Option<u64>,
    relative_indent: Option<i64>,
    justify_last_line: Option<bool>,
    shrink_to_fit: Option<bool>,
    reading_order: Option<u64>,
}

impl CellAlignment {
    /// Create an empty cell alignment.
    pub fn new() -> Self {
        Self::default()
    }

    /// The horizontal alignment.
    pub fn horizontal(&self) -> Option<&ST_Xstring> {
        self.horizontal.as_ref()
    }

    /// Set the horizontal alignment.
    pub fn set_horizontal(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.horizontal = v.map(Into::into);
    }

    /// The vertical alignment.
    pub fn vertical(&self) -> Option<&ST_Xstring> {
        self.vertical.as_ref()
    }

    /// Set the vertical alignment.
    pub fn set_vertical(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.vertical = v.map(Into::into);
    }

    /// The text rotation.
    pub fn text_rotation(&self) -> Option<u64> {
        self.text_rotation
    }

    /// Set the text rotation.
    pub fn set_text_rotation(&mut self, v: Option<u64>) {
        self.text_rotation = v;
    }

    /// Whether the text wraps (`wrapText`).
    pub fn wrap_text(&self) -> Option<bool> {
        self.wrap_text
    }

    /// Set the wrap-text flag.
    pub fn set_wrap_text(&mut self, v: Option<bool>) {
        self.wrap_text = v;
    }

    /// The indent.
    pub fn indent(&self) -> Option<u64> {
        self.indent
    }

    /// Set the indent.
    pub fn set_indent(&mut self, v: Option<u64>) {
        self.indent = v;
    }

    /// The relative indent.
    pub fn relative_indent(&self) -> Option<i64> {
        self.relative_indent
    }

    /// Set the relative indent.
    pub fn set_relative_indent(&mut self, v: Option<i64>) {
        self.relative_indent = v;
    }

    /// Whether the last line is justified (`justifyLastLine`).
    pub fn justify_last_line(&self) -> Option<bool> {
        self.justify_last_line
    }

    /// Set the justify-last-line flag.
    pub fn set_justify_last_line(&mut self, v: Option<bool>) {
        self.justify_last_line = v;
    }

    /// Whether the cell shrinks to fit (`shrinkToFit`).
    pub fn shrink_to_fit(&self) -> Option<bool> {
        self.shrink_to_fit
    }

    /// Set the shrink-to-fit flag.
    pub fn set_shrink_to_fit(&mut self, v: Option<bool>) {
        self.shrink_to_fit = v;
    }

    /// The reading order.
    pub fn reading_order(&self) -> Option<u64> {
        self.reading_order
    }

    /// Set the reading order.
    pub fn set_reading_order(&mut self, v: Option<u64>) {
        self.reading_order = v;
    }

    fn build(el: &XmlElement) -> Result<Option<Self>, OOXMLPartError> {
        let mut a = Self::new();
        a.horizontal = attr(el, "horizontal").map(ST_Xstring::new);
        a.vertical = attr(el, "vertical").map(ST_Xstring::new);
        a.text_rotation = attr_unsigned_int(el, "textRotation")?;
        a.wrap_text = parse_bool(el, "wrapText")?;
        a.indent = attr_unsigned_int(el, "indent")?;
        a.relative_indent = attr_int(el, "relativeIndent")?;
        a.justify_last_line = parse_bool(el, "justifyLastLine")?;
        a.shrink_to_fit = parse_bool(el, "shrinkToFit")?;
        a.reading_order = attr_unsigned_int(el, "readingOrder")?;
        Ok(Some(a))
    }

    fn append(&self, el: &mut XmlElement) {
        set_literal_attr(el, "horizontal", self.horizontal.as_ref());
        set_literal_attr(el, "vertical", self.vertical.as_ref());
        set_unsigned_attr(el, "textRotation", self.text_rotation);
        set_bool_attr(el, "wrapText", self.wrap_text);
        set_unsigned_attr(el, "indent", self.indent);
        set_int_attr(el, "relativeIndent", self.relative_indent);
        set_bool_attr(el, "justifyLastLine", self.justify_last_line);
        set_bool_attr(el, "shrinkToFit", self.shrink_to_fit);
        set_unsigned_attr(el, "readingOrder", self.reading_order);
    }
}

/// The cell protection of a cell format (`sml_CT_CellProtection`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CellProtection {
    locked: Option<bool>,
    hidden: Option<bool>,
}

impl CellProtection {
    /// Create an empty cell protection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the cell is locked (`locked`).
    pub fn locked(&self) -> Option<bool> {
        self.locked
    }

    /// Set the locked flag.
    pub fn set_locked(&mut self, v: Option<bool>) {
        self.locked = v;
    }

    /// Whether the cell is hidden (`hidden`).
    pub fn hidden(&self) -> Option<bool> {
        self.hidden
    }

    /// Set the hidden flag.
    pub fn set_hidden(&mut self, v: Option<bool>) {
        self.hidden = v;
    }

    fn build(el: &XmlElement) -> Result<Option<Self>, OOXMLPartError> {
        let mut p = Self::new();
        p.locked = parse_bool(el, "locked")?;
        p.hidden = parse_bool(el, "hidden")?;
        Ok(Some(p))
    }

    fn append(&self, el: &mut XmlElement) {
        set_bool_attr(el, "locked", self.locked);
        set_bool_attr(el, "hidden", self.hidden);
    }
}

/// The named cell styles of a styles part (`sml:cellStyles`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CellStyles {
    count: Option<u64>,
    cell_styles: Vec<CellStyle>,
}

impl CellStyles {
    /// Create an empty named cell styles container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The declared count attribute.
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Set the declared count attribute.
    pub fn set_count(&mut self, v: Option<u64>) {
        self.count = v;
    }

    /// The named cell styles, in declaration order.
    pub fn cell_styles(&self) -> &[CellStyle] {
        &self.cell_styles
    }

    /// The named cell styles, mutably.
    pub fn cell_styles_mut(&mut self) -> &mut Vec<CellStyle> {
        &mut self.cell_styles
    }

    /// Append a named cell style.
    pub fn push(&mut self, v: CellStyle) {
        self.cell_styles.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:cellStyles is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let count = attr_unsigned_int(el, "count")?;
        let mut cell_styles = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "cellStyle"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                cell_styles.push(CellStyle::build(&child)?);
            }
        }
        Ok(Self { count, cell_styles })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_unsigned_attr(el, "count", self.count);
        for v in &self.cell_styles {
            let mut cs_el = doc
                .create_element("sml:cellStyle", Some(ns.into()))
                .expect("sml:cellStyle");
            v.append(&mut cs_el);
            el.append_child(cs_el).expect("append sml:cellStyle");
        }
    }
}

/// One named cell style (`sml_CT_CellStyle`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CellStyle {
    name: Option<ST_Xstring>,
    xf_id: u64,
    builtin_id: Option<u64>,
    i_level: Option<u64>,
    hidden: Option<bool>,
    custom_builtin: Option<bool>,
}

impl CellStyle {
    /// Create an empty named cell style.
    pub fn new() -> Self {
        Self::default()
    }

    /// The style name.
    pub fn name(&self) -> Option<&ST_Xstring> {
        self.name.as_ref()
    }

    /// Set the style name.
    pub fn set_name(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.name = v.map(Into::into);
    }

    /// The cell format xf id (`xfId`).
    pub fn xf_id(&self) -> u64 {
        self.xf_id
    }

    /// Set the cell format xf id.
    pub fn set_xf_id(&mut self, v: u64) {
        self.xf_id = v;
    }

    /// The builtin id (`builtinId`).
    pub fn builtin_id(&self) -> Option<u64> {
        self.builtin_id
    }

    /// Set the builtin id.
    pub fn set_builtin_id(&mut self, v: Option<u64>) {
        self.builtin_id = v;
    }

    /// The outline iLevel (`iLevel`).
    pub fn i_level(&self) -> Option<u64> {
        self.i_level
    }

    /// Set the outline iLevel.
    pub fn set_i_level(&mut self, v: Option<u64>) {
        self.i_level = v;
    }

    /// Whether the style is hidden (`hidden`).
    pub fn hidden(&self) -> Option<bool> {
        self.hidden
    }

    /// Set the hidden flag.
    pub fn set_hidden(&mut self, v: Option<bool>) {
        self.hidden = v;
    }

    /// Whether the style is a custom builtin (`customBuiltin`).
    pub fn custom_builtin(&self) -> Option<bool> {
        self.custom_builtin
    }

    /// Set the custom-builtin flag.
    pub fn set_custom_builtin(&mut self, v: Option<bool>) {
        self.custom_builtin = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let name = attr(el, "name").map(ST_Xstring::new);
        let xf_id = attr_unsigned_int(el, "xfId")?
            .ok_or_else(|| unsupported("missing xfId attribute on sml:cellStyle"))?;
        let builtin_id = attr_unsigned_int(el, "builtinId")?;
        let i_level = attr_unsigned_int(el, "iLevel")?;
        let hidden = parse_bool(el, "hidden")?;
        let custom_builtin = parse_bool(el, "customBuiltin")?;
        Ok(Self {
            name,
            xf_id,
            builtin_id,
            i_level,
            hidden,
            custom_builtin,
        })
    }

    fn append(&self, el: &mut XmlElement) {
        set_literal_attr(el, "name", self.name.as_ref());
        set_unsigned_attr(el, "xfId", Some(self.xf_id));
        set_unsigned_attr(el, "builtinId", self.builtin_id);
        set_unsigned_attr(el, "iLevel", self.i_level);
        set_bool_attr(el, "hidden", self.hidden);
        set_bool_attr(el, "customBuiltin", self.custom_builtin);
    }
}

/// The differential formats of a styles part (`sml:dxfs`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dxfs {
    count: Option<u64>,
    dxfs: Vec<Dxf>,
}

impl Dxfs {
    /// Create an empty differential formats container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The declared count attribute.
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Set the declared count attribute.
    pub fn set_count(&mut self, v: Option<u64>) {
        self.count = v;
    }

    /// The differential formats, in declaration order.
    pub fn dxfs(&self) -> &[Dxf] {
        &self.dxfs
    }

    /// The differential formats, mutably.
    pub fn dxfs_mut(&mut self) -> &mut Vec<Dxf> {
        &mut self.dxfs
    }

    /// Append a differential format.
    pub fn push(&mut self, v: Dxf) {
        self.dxfs.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:dxfs is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let count = attr_unsigned_int(el, "count")?;
        let mut dxfs = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "dxf"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                dxfs.push(Dxf::build(&child, expected_ns)?);
            }
        }
        Ok(Self { count, dxfs })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_unsigned_attr(el, "count", self.count);
        for v in &self.dxfs {
            let mut dxf_el = doc
                .create_element("sml:dxf", Some(ns.into()))
                .expect("sml:dxf");
            v.append(&mut dxf_el, doc, ns);
            el.append_child(dxf_el).expect("append sml:dxf");
        }
    }
}

/// One differential format (`sml_CT_Dxf`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dxf {
    font: Option<Font>,
    num_fmt: Option<NumFmt>,
    fill: Option<Fill>,
    alignment: Option<CellAlignment>,
    border: Option<Border>,
    protection: Option<CellProtection>,
}

impl Dxf {
    /// Create an empty differential format.
    pub fn new() -> Self {
        Self::default()
    }

    /// The font override.
    pub fn font(&self) -> Option<&Font> {
        self.font.as_ref()
    }

    /// Set the font override, or `None` to clear.
    pub fn set_font(&mut self, v: Option<Font>) {
        self.font = v;
    }

    /// The number format override.
    pub fn num_fmt(&self) -> Option<&NumFmt> {
        self.num_fmt.as_ref()
    }

    /// Set the number format override, or `None` to clear.
    pub fn set_num_fmt(&mut self, v: Option<NumFmt>) {
        self.num_fmt = v;
    }

    /// The fill override.
    pub fn fill(&self) -> Option<&Fill> {
        self.fill.as_ref()
    }

    /// Set the fill override, or `None` to clear.
    pub fn set_fill(&mut self, v: Option<Fill>) {
        self.fill = v;
    }

    /// The alignment override.
    pub fn alignment(&self) -> Option<&CellAlignment> {
        self.alignment.as_ref()
    }

    /// Set the alignment override, or `None` to clear.
    pub fn set_alignment(&mut self, v: Option<CellAlignment>) {
        self.alignment = v;
    }

    /// The border override.
    pub fn border(&self) -> Option<&Border> {
        self.border.as_ref()
    }

    /// Set the border override, or `None` to clear.
    pub fn set_border(&mut self, v: Option<Border>) {
        self.border = v;
    }

    /// The protection override.
    pub fn protection(&self) -> Option<&CellProtection> {
        self.protection.as_ref()
    }

    /// Set the protection override, or `None` to clear.
    pub fn set_protection(&mut self, v: Option<CellProtection>) {
        self.protection = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:dxf is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let mut dxf = Self::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "font" => dxf.font = Some(Font::build(&child, expected_ns)?),
                "numFmt" => dxf.num_fmt = Some(NumFmt::build(&child)?),
                "fill" => dxf.fill = Some(Fill::build(&child, expected_ns)?),
                "alignment" => dxf.alignment = CellAlignment::build(&child)?,
                "border" => dxf.border = Some(Border::build(&child, expected_ns)?),
                "protection" => dxf.protection = CellProtection::build(&child)?,
                _ => {}
            }
        }
        Ok(dxf)
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.font {
            let mut font_el = doc
                .create_element("sml:font", Some(ns.into()))
                .expect("sml:font");
            v.append(&mut font_el, doc, ns);
            el.append_child(font_el).expect("append sml:font");
        }
        if let Some(v) = &self.num_fmt {
            let mut fmt_el = doc
                .create_element("sml:numFmt", Some(ns.into()))
                .expect("sml:numFmt");
            v.append(&mut fmt_el);
            el.append_child(fmt_el).expect("append sml:numFmt");
        }
        if let Some(v) = &self.fill {
            let mut fill_el = doc
                .create_element("sml:fill", Some(ns.into()))
                .expect("sml:fill");
            v.append(&mut fill_el, doc, ns);
            el.append_child(fill_el).expect("append sml:fill");
        }
        if let Some(v) = &self.alignment {
            let mut a_el = doc
                .create_element("sml:alignment", Some(ns.into()))
                .expect("sml:alignment");
            v.append(&mut a_el);
            el.append_child(a_el).expect("append sml:alignment");
        }
        if let Some(v) = &self.border {
            let mut border_el = doc
                .create_element("sml:border", Some(ns.into()))
                .expect("sml:border");
            v.append(&mut border_el, doc, ns);
            el.append_child(border_el).expect("append sml:border");
        }
        if let Some(v) = &self.protection {
            let mut p_el = doc
                .create_element("sml:protection", Some(ns.into()))
                .expect("sml:protection");
            v.append(&mut p_el);
            el.append_child(p_el).expect("append sml:protection");
        }
    }
}

/// The table styles of a styles part (`sml:tableStyles`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableStyles {
    count: Option<u64>,
    default_table_style: Option<String>,
    default_pivot_style: Option<String>,
    table_styles: Vec<TableStyle>,
}

impl TableStyles {
    /// Create an empty table styles container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The declared count attribute.
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Set the declared count attribute.
    pub fn set_count(&mut self, v: Option<u64>) {
        self.count = v;
    }

    /// The default table style name.
    pub fn default_table_style(&self) -> Option<&str> {
        self.default_table_style.as_deref()
    }

    /// Set the default table style name.
    pub fn set_default_table_style(&mut self, v: Option<impl Into<String>>) {
        self.default_table_style = v.map(Into::into);
    }

    /// The default pivot style name.
    pub fn default_pivot_style(&self) -> Option<&str> {
        self.default_pivot_style.as_deref()
    }

    /// Set the default pivot style name.
    pub fn set_default_pivot_style(&mut self, v: Option<impl Into<String>>) {
        self.default_pivot_style = v.map(Into::into);
    }

    /// The table styles, in declaration order.
    pub fn table_styles(&self) -> &[TableStyle] {
        &self.table_styles
    }

    /// The table styles, mutably.
    pub fn table_styles_mut(&mut self) -> &mut Vec<TableStyle> {
        &mut self.table_styles
    }

    /// Append a table style.
    pub fn push(&mut self, v: TableStyle) {
        self.table_styles.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:tableStyles is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let count = attr_unsigned_int(el, "count")?;
        let default_table_style = attr(el, "defaultTableStyle");
        let default_pivot_style = attr(el, "defaultPivotStyle");
        let mut table_styles = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "tableStyle"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                table_styles.push(TableStyle::build(&child, expected_ns)?);
            }
        }
        Ok(Self {
            count,
            default_table_style,
            default_pivot_style,
            table_styles,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        set_unsigned_attr(el, "count", self.count);
        set_str_attr(el, "defaultTableStyle", self.default_table_style.as_deref());
        set_str_attr(el, "defaultPivotStyle", self.default_pivot_style.as_deref());
        for v in &self.table_styles {
            let mut ts_el = doc
                .create_element("sml:tableStyle", Some(ns.into()))
                .expect("sml:tableStyle");
            v.append(&mut ts_el, doc, ns);
            el.append_child(ts_el).expect("append sml:tableStyle");
        }
    }
}

/// One table style (`sml_CT_TableStyle`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableStyle {
    name: String,
    pivot: Option<bool>,
    table: Option<bool>,
    count: Option<u64>,
    table_style_elements: Vec<TableStyleElement>,
}

impl TableStyle {
    /// Create an empty table style with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// The style name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Set the style name.
    pub fn set_name(&mut self, v: impl Into<String>) {
        self.name = v.into();
    }

    /// Whether the style applies to pivot tables (`pivot`).
    pub fn pivot(&self) -> Option<bool> {
        self.pivot
    }

    /// Set the pivot flag.
    pub fn set_pivot(&mut self, v: Option<bool>) {
        self.pivot = v;
    }

    /// Whether the style applies to tables (`table`).
    pub fn table(&self) -> Option<bool> {
        self.table
    }

    /// Set the table flag.
    pub fn set_table(&mut self, v: Option<bool>) {
        self.table = v;
    }

    /// The declared count attribute.
    pub fn count(&self) -> Option<u64> {
        self.count
    }

    /// Set the declared count attribute.
    pub fn set_count(&mut self, v: Option<u64>) {
        self.count = v;
    }

    /// The table style elements, in declaration order.
    pub fn table_style_elements(&self) -> &[TableStyleElement] {
        &self.table_style_elements
    }

    /// The table style elements, mutably.
    pub fn table_style_elements_mut(&mut self) -> &mut Vec<TableStyleElement> {
        &mut self.table_style_elements
    }

    /// Append a table style element.
    pub fn push_table_style_element(&mut self, v: TableStyleElement) {
        self.table_style_elements.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:tableStyle is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let name = attr(el, "name")
            .ok_or_else(|| unsupported("missing name attribute on sml:tableStyle"))?;
        let pivot = parse_bool(el, "pivot")?;
        let table = parse_bool(el, "table")?;
        let count = attr_unsigned_int(el, "count")?;
        let mut table_style_elements = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "tableStyleElement"
                && child.namespace_name().as_deref() == Some(expected_ns)
            {
                table_style_elements.push(TableStyleElement::build(&child)?);
            }
        }
        Ok(Self {
            name,
            pivot,
            table,
            count,
            table_style_elements,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        el.set_attribute("name", None, Some(&self.name))
            .expect("set name attribute");
        set_bool_attr(el, "pivot", self.pivot);
        set_bool_attr(el, "table", self.table);
        set_unsigned_attr(el, "count", self.count);
        for v in &self.table_style_elements {
            let mut tse_el = doc
                .create_element("sml:tableStyleElement", Some(ns.into()))
                .expect("sml:tableStyleElement");
            v.append(&mut tse_el);
            el.append_child(tse_el)
                .expect("append sml:tableStyleElement");
        }
    }
}

/// One table style element (`sml_CT_TableStyleElement`).
#[derive(Debug, Clone, PartialEq)]
pub struct TableStyleElement {
    style_type: ST_Xstring,
    size: Option<u64>,
    dxf_id: Option<u64>,
}

impl Default for TableStyleElement {
    fn default() -> Self {
        Self {
            style_type: ST_Xstring::new(String::new()),
            size: None,
            dxf_id: None,
        }
    }
}

impl TableStyleElement {
    /// Create an empty table style element.
    pub fn new(style_type: impl Into<ST_Xstring>) -> Self {
        Self {
            style_type: style_type.into(),
            size: None,
            dxf_id: None,
        }
    }

    /// The element type (`type`).
    pub fn style_type(&self) -> &ST_Xstring {
        &self.style_type
    }

    /// Set the element type.
    pub fn set_style_type(&mut self, v: impl Into<ST_Xstring>) {
        self.style_type = v.into();
    }

    /// The size (`size`).
    pub fn size(&self) -> Option<u64> {
        self.size
    }

    /// Set the size.
    pub fn set_size(&mut self, v: Option<u64>) {
        self.size = v;
    }

    /// The differential format id (`dxfId`).
    pub fn dxf_id(&self) -> Option<u64> {
        self.dxf_id
    }

    /// Set the differential format id.
    pub fn set_dxf_id(&mut self, v: Option<u64>) {
        self.dxf_id = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let style_type = attr(el, "type")
            .map(ST_Xstring::new)
            .ok_or_else(|| unsupported("missing type attribute on sml:tableStyleElement"))?;
        let size = attr_unsigned_int(el, "size")?;
        let dxf_id = attr_unsigned_int(el, "dxfId")?;
        Ok(Self {
            style_type,
            size,
            dxf_id,
        })
    }

    fn append(&self, el: &mut XmlElement) {
        el.set_attribute("type", None, Some(self.style_type.format()))
            .expect("set type attribute");
        set_unsigned_attr(el, "size", self.size);
        set_unsigned_attr(el, "dxfId", self.dxf_id);
    }
}

/// The color palettes of a styles part (`sml:colors`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Colors {
    indexed_colors: Option<IndexedColors>,
    mru_colors: Option<MRUColors>,
}

impl Colors {
    /// Create an empty color palettes container.
    pub fn new() -> Self {
        Self::default()
    }

    /// The indexed colors palette.
    pub fn indexed_colors(&self) -> Option<&IndexedColors> {
        self.indexed_colors.as_ref()
    }

    /// Set the indexed colors palette, or `None` to clear.
    pub fn set_indexed_colors(&mut self, v: Option<IndexedColors>) {
        self.indexed_colors = v;
    }

    /// The most-recently-used colors palette.
    pub fn mru_colors(&self) -> Option<&MRUColors> {
        self.mru_colors.as_ref()
    }

    /// Set the most-recently-used colors palette, or `None` to clear.
    pub fn set_mru_colors(&mut self, v: Option<MRUColors>) {
        self.mru_colors = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:colors is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let mut indexed_colors = None;
        let mut mru_colors = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "indexedColors" if indexed_colors.is_none() => {
                    indexed_colors = IndexedColors::build(&child, expected_ns)?;
                }
                "mruColors" if mru_colors.is_none() => {
                    mru_colors = MRUColors::build(&child, expected_ns)?;
                }
                _ => {}
            }
        }
        Ok(Self {
            indexed_colors,
            mru_colors,
        })
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        if let Some(v) = &self.indexed_colors {
            let mut ic_el = doc
                .create_element("sml:indexedColors", Some(ns.into()))
                .expect("sml:indexedColors");
            v.append(&mut ic_el, doc, ns);
            el.append_child(ic_el).expect("append sml:indexedColors");
        }
        if let Some(v) = &self.mru_colors {
            let mut mru_el = doc
                .create_element("sml:mruColors", Some(ns.into()))
                .expect("sml:mruColors");
            v.append(&mut mru_el, doc, ns);
            el.append_child(mru_el).expect("append sml:mruColors");
        }
    }
}

/// The indexed colors palette (`sml_CT_IndexedColors`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct IndexedColors {
    rgb_colors: Vec<String>,
}

impl IndexedColors {
    /// Create an empty indexed colors palette.
    pub fn new() -> Self {
        Self::default()
    }

    /// The RGB colors, in declaration order.
    pub fn rgb_colors(&self) -> &[String] {
        &self.rgb_colors
    }

    /// The RGB colors, mutably.
    pub fn rgb_colors_mut(&mut self) -> &mut Vec<String> {
        &mut self.rgb_colors
    }

    /// Append an RGB color.
    pub fn push_rgb_color(&mut self, v: impl Into<String>) {
        self.rgb_colors.push(v.into());
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Option<Self>, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:indexedColors is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let mut rgb_colors = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "rgbColor"
                && child.namespace_name().as_deref() == Some(expected_ns)
                && let Some(rgb) = attr(&child, "rgb")
            {
                rgb_colors.push(rgb);
            }
        }
        Ok(Some(Self { rgb_colors }))
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        for rgb in &self.rgb_colors {
            let mut rgb_el = doc
                .create_element("sml:rgbColor", Some(ns.into()))
                .expect("sml:rgbColor");
            rgb_el
                .set_attribute("rgb", None, Some(rgb))
                .expect("set rgb attribute");
            el.append_child(rgb_el).expect("append sml:rgbColor");
        }
    }
}

/// The most-recently-used colors palette (`sml_CT_MRUColors`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MRUColors {
    colors: Vec<FontColor>,
}

impl MRUColors {
    /// Create an empty MRU colors palette.
    pub fn new() -> Self {
        Self::default()
    }

    /// The colors, in declaration order.
    pub fn colors(&self) -> &[FontColor] {
        &self.colors
    }

    /// The colors, mutably.
    pub fn colors_mut(&mut self) -> &mut Vec<FontColor> {
        &mut self.colors
    }

    /// Append a color.
    pub fn push(&mut self, v: FontColor) {
        self.colors.push(v);
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Option<Self>, OOXMLPartError> {
        if el.namespace_name().as_deref() != Some(expected_ns) {
            return Err(unsupported(format!(
                "sml:mruColors is in {:?} but the styles namespace is {expected_ns}",
                el.namespace_name().as_deref()
            )));
        }
        let mut colors = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "color"
                && child.namespace_name().as_deref() == Some(expected_ns)
                && let Some(c) = FontColor::build(&child)?
            {
                colors.push(c);
            }
        }
        Ok(Some(Self { colors }))
    }

    fn append(&self, el: &mut XmlElement, doc: &anyxml::tree::Document, ns: &str) {
        for c in &self.colors {
            let mut color_el = doc
                .create_element("sml:color", Some(ns.into()))
                .expect("sml:color");
            c.append(&mut color_el, doc, ns);
            el.append_child(color_el).expect("append sml:color");
        }
    }
}

/// The SpreadsheetML DrawingML spreadsheet-Drawing namespace (`xdr`), strict.
pub(crate) const XDR_NS: &str = "http://purl.oclc.org/ooxml/drawingml/spreadsheetDrawing";
/// The SpreadsheetML DrawingML spreadsheet-Drawing namespace (`xdr`),
/// transitional.
pub(crate) const XDR_NS_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";

/// Derive the SpreadsheetML Drawing (`xdr`) namespace from the SpreadsheetML
/// namespace (they are in lockstep per conformance class).
fn xdr_ns_for(sml_ns: &str) -> &'static str {
    if sml_ns == SML_NS {
        XDR_NS
    } else {
        XDR_NS_TRANSITIONAL
    }
}

/// A marker (`xdr:from` / `xdr:to`) locating an anchor against the sheet grid
/// (`sml_CT_ObjectAnchor`'s positioning children).
///
/// The marker's four children are unqualified in the schema (the drawing
/// grammar's default namespace is the `xdr` namespace); the offsets are
/// `a:ST_Coordinate` values kept as lossless [`Fragment`]s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorMarker {
    col: i64,
    col_off: Vec<Fragment>,
    row: i64,
    row_off: Vec<Fragment>,
}

impl AnchorMarker {
    /// Create a new marker with the given grid position and offsets.
    ///
    /// The offsets are `a:ST_Coordinate` values; pass empty vectors for the
    /// default (zero) offsets.
    pub fn new(
        col: i64,
        col_off: Vec<impl Into<Fragment>>,
        row: i64,
        row_off: Vec<impl Into<Fragment>>,
    ) -> Self {
        Self {
            col,
            col_off: col_off.into_iter().map(Into::into).collect(),
            row,
            row_off: row_off.into_iter().map(Into::into).collect(),
        }
    }

    /// The column index (`xdr:col`).
    pub fn col(&self) -> i64 {
        self.col
    }

    /// Set the column index.
    pub fn set_col(&mut self, v: i64) {
        self.col = v;
    }

    /// The column offset (`xdr:colOff`), as lossless fragments.
    pub fn col_off(&self) -> &[Fragment] {
        &self.col_off
    }

    /// The row index (`xdr:row`).
    pub fn row(&self) -> i64 {
        self.row
    }

    /// Set the row index.
    pub fn set_row(&mut self, v: i64) {
        self.row = v;
    }

    /// The row offset (`xdr:rowOff`), as lossless fragments.
    pub fn row_off(&self) -> &[Fragment] {
        &self.row_off
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let mut col = None;
        let mut col_off = Vec::new();
        let mut row = None;
        let mut row_off = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            let name: String = child.local_name().as_ref().to_string();
            match name.as_str() {
                "col" => col = child.text_content().parse::<i64>().ok(),
                "colOff" => col_off.push(Fragment::from_element(&child)),
                "row" => row = child.text_content().parse::<i64>().ok(),
                "rowOff" => row_off.push(Fragment::from_element(&child)),
                _ => {}
            }
        }
        let Some(col) = col else {
            return Err(unsupported(
                "missing required <col> element in anchor marker",
            ));
        };
        let Some(row) = row else {
            return Err(unsupported(
                "missing required <row> element in anchor marker",
            ));
        };
        Ok(Self {
            col,
            col_off,
            row,
            row_off,
        })
    }

    fn append(&self, el: &mut XmlElement, xdr_ns: &str, a_ns: &str) {
        let _ = a_ns;
        let doc = el.owner_document();
        let mut col_el = doc
            .create_element("xdr:col", Some(xdr_ns.into()))
            .expect("xdr:col");
        col_el
            .append_child(doc.create_text(self.col.to_string()).expect("text"))
            .expect("append text");
        el.append_child(col_el).expect("append xdr:col");
        if self.col_off.is_empty() {
            let mut col_off_el = doc
                .create_element("xdr:colOff", Some(xdr_ns.into()))
                .expect("xdr:colOff");
            col_off_el
                .append_child(doc.create_text("0".to_string()).expect("text"))
                .expect("append text");
            el.append_child(col_off_el).expect("append xdr:colOff");
        } else {
            for off in &self.col_off {
                off.append_into(el);
            }
        }
        let mut row_el = doc
            .create_element("xdr:row", Some(xdr_ns.into()))
            .expect("xdr:row");
        row_el
            .append_child(doc.create_text(self.row.to_string()).expect("text"))
            .expect("append text");
        el.append_child(row_el).expect("append xdr:row");
        if self.row_off.is_empty() {
            let mut row_off_el = doc
                .create_element("xdr:rowOff", Some(xdr_ns.into()))
                .expect("xdr:rowOff");
            row_off_el
                .append_child(doc.create_text("0".to_string()).expect("text"))
                .expect("append text");
            el.append_child(row_off_el).expect("append xdr:rowOff");
        } else {
            for off in &self.row_off {
                off.append_into(el);
            }
        }
    }
}

/// The anchor of a comment's shape (`sml:commentPr`'s `xdr:anchor`): the
/// comment box's two-cell anchor with its two optional positioning attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentAnchor {
    move_with_cells: Option<bool>,
    size_with_cells: Option<bool>,
    from: AnchorMarker,
    to: AnchorMarker,
}

impl CommentAnchor {
    /// Create a new two-cell anchor from `from` and `to` markers.
    pub fn new(from: AnchorMarker, to: AnchorMarker) -> Self {
        Self {
            move_with_cells: None,
            size_with_cells: None,
            from,
            to,
        }
    }

    /// Whether the comment moves with the cells (`@moveWithCells`).
    pub fn move_with_cells(&self) -> Option<bool> {
        self.move_with_cells
    }

    /// Set the move-with-cells flag.
    pub fn set_move_with_cells(&mut self, v: Option<bool>) {
        self.move_with_cells = v;
    }

    /// Whether the comment's size follows the cells (`@sizeWithCells`).
    pub fn size_with_cells(&self) -> Option<bool> {
        self.size_with_cells
    }

    /// Set the size-with-cells flag.
    pub fn set_size_with_cells(&mut self, v: Option<bool>) {
        self.size_with_cells = v;
    }

    /// The anchor's starting marker (`xdr:from`).
    pub fn from(&self) -> &AnchorMarker {
        &self.from
    }

    /// The anchor's ending marker (`xdr:to`).
    pub fn to(&self) -> &AnchorMarker {
        &self.to
    }

    /// Set the starting marker.
    pub fn set_from(&mut self, v: AnchorMarker) {
        self.from = v;
    }

    /// Set the ending marker.
    pub fn set_to(&mut self, v: AnchorMarker) {
        self.to = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let move_with_cells = parse_bool(el, "moveWithCells")?;
        let size_with_cells = parse_bool(el, "sizeWithCells")?;
        let mut from = None;
        let mut to = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            let name: String = child.local_name().as_ref().to_string();
            if name == "from" && from.is_none() {
                from = Some(AnchorMarker::build(&child)?);
            } else if name == "to" && to.is_none() {
                to = Some(AnchorMarker::build(&child)?);
            }
        }
        let Some(from) = from else {
            return Err(unsupported(
                "missing required <from> element in comment anchor",
            ));
        };
        let Some(to) = to else {
            return Err(unsupported(
                "missing required <to> element in comment anchor",
            ));
        };
        Ok(Self {
            move_with_cells,
            size_with_cells,
            from,
            to,
        })
    }

    fn append(&self, el: &mut XmlElement, xdr_ns: &str, a_ns: &str) {
        set_bool_attr(el, "moveWithCells", self.move_with_cells);
        set_bool_attr(el, "sizeWithCells", self.size_with_cells);
        let mut from_el = el
            .owner_document()
            .create_element("xdr:from", Some(xdr_ns.into()))
            .expect("xdr:from");
        self.from.append(&mut from_el, xdr_ns, a_ns);
        el.append_child(from_el).expect("append xdr:from");
        let mut to_el = el
            .owner_document()
            .create_element("xdr:to", Some(xdr_ns.into()))
            .expect("xdr:to");
        self.to.append(&mut to_el, xdr_ns, a_ns);
        el.append_child(to_el).expect("append xdr:to");
    }
}

/// The comment-shape display properties (`sml:commentPr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentPr {
    locked: Option<bool>,
    default_size: Option<bool>,
    print: Option<bool>,
    disabled: Option<bool>,
    auto_fill: Option<bool>,
    auto_line: Option<bool>,
    alt_text: Option<ST_Xstring>,
    text_h_align: Option<String>,
    text_v_align: Option<String>,
    lock_text: Option<bool>,
    just_last_x: Option<bool>,
    auto_scale: Option<bool>,
    anchor: CommentAnchor,
}

impl CommentPr {
    /// Create a new empty comment-shape property set.
    pub fn new(anchor: CommentAnchor) -> Self {
        Self {
            locked: None,
            default_size: None,
            print: None,
            disabled: None,
            auto_fill: None,
            auto_line: None,
            alt_text: None,
            text_h_align: None,
            text_v_align: None,
            lock_text: None,
            just_last_x: None,
            auto_scale: None,
            anchor,
        }
    }

    /// Whether the comment is locked (`@locked`).
    pub fn locked(&self) -> Option<bool> {
        self.locked
    }

    /// Set the locked flag.
    pub fn set_locked(&mut self, v: Option<bool>) {
        self.locked = v;
    }

    /// Whether the comment uses the default size (`@defaultSize`).
    pub fn default_size(&self) -> Option<bool> {
        self.default_size
    }

    /// Set the default-size flag.
    pub fn set_default_size(&mut self, v: Option<bool>) {
        self.default_size = v;
    }

    /// Whether the comment is printed (`@print`).
    pub fn print(&self) -> Option<bool> {
        self.print
    }

    /// Set the print flag.
    pub fn set_print(&mut self, v: Option<bool>) {
        self.print = v;
    }

    /// Whether the comment is disabled (`@disabled`).
    pub fn disabled(&self) -> Option<bool> {
        self.disabled
    }

    /// Set the disabled flag.
    pub fn set_disabled(&mut self, v: Option<bool>) {
        self.disabled = v;
    }

    /// Whether the comment auto-fills (`@autoFill`).
    pub fn auto_fill(&self) -> Option<bool> {
        self.auto_fill
    }

    /// Set the auto-fill flag.
    pub fn set_auto_fill(&mut self, v: Option<bool>) {
        self.auto_fill = v;
    }

    /// Whether the comment auto-lines (`@autoLine`).
    pub fn auto_line(&self) -> Option<bool> {
        self.auto_line
    }

    /// Set the auto-line flag.
    pub fn set_auto_line(&mut self, v: Option<bool>) {
        self.auto_line = v;
    }

    /// The alternative text (`@altText`).
    pub fn alt_text(&self) -> Option<&ST_Xstring> {
        self.alt_text.as_ref()
    }

    /// Set the alternative text.
    pub fn set_alt_text(&mut self, v: Option<impl Into<ST_Xstring>>) {
        self.alt_text = v.map(Into::into);
    }

    /// The horizontal text alignment (`@textHAlign`).
    pub fn text_h_align(&self) -> Option<&str> {
        self.text_h_align.as_deref()
    }

    /// Set the horizontal text alignment.
    pub fn set_text_h_align(&mut self, v: Option<impl Into<String>>) {
        self.text_h_align = v.map(Into::into);
    }

    /// The vertical text alignment (`@textVAlign`).
    pub fn text_v_align(&self) -> Option<&str> {
        self.text_v_align.as_deref()
    }

    /// Set the vertical text alignment.
    pub fn set_text_v_align(&mut self, v: Option<impl Into<String>>) {
        self.text_v_align = v.map(Into::into);
    }

    /// Whether the comment text is locked (`@lockText`).
    pub fn lock_text(&self) -> Option<bool> {
        self.lock_text
    }

    /// Set the lock-text flag.
    pub fn set_lock_text(&mut self, v: Option<bool>) {
        self.lock_text = v;
    }

    /// Whether only the last `X` comments are shown (`@justLastX`).
    pub fn just_last_x(&self) -> Option<bool> {
        self.just_last_x
    }

    /// Set the just-last-X flag.
    pub fn set_just_last_x(&mut self, v: Option<bool>) {
        self.just_last_x = v;
    }

    /// Whether the comment auto-scales (`@autoScale`).
    pub fn auto_scale(&self) -> Option<bool> {
        self.auto_scale
    }

    /// Set the auto-scale flag.
    pub fn set_auto_scale(&mut self, v: Option<bool>) {
        self.auto_scale = v;
    }

    /// The comment box's anchor.
    pub fn anchor(&self) -> &CommentAnchor {
        &self.anchor
    }

    /// Set the anchor.
    pub fn set_anchor(&mut self, v: CommentAnchor) {
        self.anchor = v;
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let locked = parse_bool(el, "locked")?;
        let default_size = parse_bool(el, "defaultSize")?;
        let print = parse_bool(el, "print")?;
        let disabled = parse_bool(el, "disabled")?;
        let auto_fill = parse_bool(el, "autoFill")?;
        let auto_line = parse_bool(el, "autoLine")?;
        let alt_text = attr(el, "altText").map(ST_Xstring::from);
        let text_h_align = attr(el, "textHAlign");
        let text_v_align = attr(el, "textVAlign");
        let lock_text = parse_bool(el, "lockText")?;
        let just_last_x = parse_bool(el, "justLastX")?;
        let auto_scale = parse_bool(el, "autoScale")?;
        let mut anchor = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.local_name().as_ref() == "anchor" && anchor.is_none() {
                anchor = Some(CommentAnchor::build(&child)?);
            }
        }
        let Some(anchor) = anchor else {
            return Err(unsupported(
                "missing required <anchor> element in commentPr",
            ));
        };
        Ok(Self {
            locked,
            default_size,
            print,
            disabled,
            auto_fill,
            auto_line,
            alt_text,
            text_h_align,
            text_v_align,
            lock_text,
            just_last_x,
            auto_scale,
            anchor,
        })
    }

    fn append(&self, el: &mut XmlElement, xdr_ns: &str, a_ns: &str) {
        set_bool_attr(el, "locked", self.locked);
        set_bool_attr(el, "defaultSize", self.default_size);
        set_bool_attr(el, "print", self.print);
        set_bool_attr(el, "disabled", self.disabled);
        set_bool_attr(el, "autoFill", self.auto_fill);
        set_bool_attr(el, "autoLine", self.auto_line);
        set_literal_attr(el, "altText", self.alt_text.as_ref());
        set_str_attr(el, "textHAlign", self.text_h_align.as_deref());
        set_str_attr(el, "textVAlign", self.text_v_align.as_deref());
        set_bool_attr(el, "lockText", self.lock_text);
        set_bool_attr(el, "justLastX", self.just_last_x);
        set_bool_attr(el, "autoScale", self.auto_scale);
        let mut anchor_el = el
            .owner_document()
            .create_element("sml:anchor", Some(el.namespace_name().unwrap_or_default()))
            .expect("sml:anchor");
        self.anchor.append(&mut anchor_el, xdr_ns, a_ns);
        el.append_child(anchor_el).expect("append sml:anchor");
    }
}

/// A comment text run (`sml:r` inside `sml:text`): a run's properties and its
/// text, kept as lossless fragments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentTextRun {
    r_pr: Vec<Fragment>,
    t: Vec<Fragment>,
}

impl CommentTextRun {
    /// Create a new comment text run.
    pub fn new(r_pr: Vec<impl Into<Fragment>>, t: Vec<impl Into<Fragment>>) -> Self {
        Self {
            r_pr: r_pr.into_iter().map(Into::into).collect(),
            t: t.into_iter().map(Into::into).collect(),
        }
    }

    /// The run's properties (`sml:rPr`), as lossless fragments.
    pub fn r_pr(&self) -> &[Fragment] {
        &self.r_pr
    }

    /// The run's text (`sml:t`), as lossless fragments.
    pub fn t(&self) -> &[Fragment] {
        &self.t
    }
}

/// A comment's rich text (`sml:text`, an `sml_CT_Rst`): an optional plain-text
/// child plus rich runs, kept as lossless fragments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentText {
    t: Vec<Fragment>,
    runs: Vec<Fragment>,
}

impl CommentText {
    /// Create a new comment text container.
    pub fn new(t: Vec<impl Into<Fragment>>, runs: Vec<impl Into<Fragment>>) -> Self {
        Self {
            t: t.into_iter().map(Into::into).collect(),
            runs: runs.into_iter().map(Into::into).collect(),
        }
    }

    /// The plain-text child (`sml:t`), as lossless fragments.
    pub fn t(&self) -> &[Fragment] {
        &self.t
    }

    /// The rich runs (`sml:r`), as lossless fragments.
    pub fn runs(&self) -> &[Fragment] {
        &self.runs
    }

    fn build(el: &XmlElement) -> Result<Self, OOXMLPartError> {
        let mut t = Vec::new();
        let mut runs = Vec::new();
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            let name: String = child.local_name().as_ref().to_string();
            if name == "t" {
                t.push(Fragment::from_element(&child));
            } else if name == "r" {
                runs.push(Fragment::from_element(&child));
            }
        }
        Ok(Self { t, runs })
    }
}

/// A comment (`sml:comment`): one author's note on a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    r#ref: String,
    author_id: u64,
    guid: Option<ST_Guid>,
    shape_id: Option<u64>,
    text: CommentText,
    comment_pr: Option<CommentPr>,
}

impl Comment {
    /// Create a new comment for the given cell reference and author index.
    pub fn new(
        r#ref: impl Into<String>,
        author_id: u64,
        text: CommentText,
        comment_pr: Option<CommentPr>,
    ) -> Self {
        Self {
            r#ref: r#ref.into(),
            author_id,
            guid: None,
            shape_id: None,
            text,
            comment_pr,
        }
    }

    /// The commented cell reference (`@ref`).
    pub fn r#ref(&self) -> &str {
        &self.r#ref
    }

    /// Set the commented cell reference.
    pub fn set_ref(&mut self, v: impl Into<String>) {
        self.r#ref = v.into();
    }

    /// The index of the comment's author in the part's author list
    /// (`@authorId`).
    pub fn author_id(&self) -> u64 {
        self.author_id
    }

    /// Set the author index.
    pub fn set_author_id(&mut self, v: u64) {
        self.author_id = v;
    }

    /// The comment's GUID (`@guid`).
    pub fn guid(&self) -> Option<&ST_Guid> {
        self.guid.as_ref()
    }

    /// Set the GUID.
    pub fn set_guid(&mut self, v: Option<impl Into<ST_Guid>>) {
        self.guid = v.map(Into::into);
    }

    /// The comment shape's id (`@shapeId`).
    pub fn shape_id(&self) -> Option<u64> {
        self.shape_id
    }

    /// Set the shape id.
    pub fn set_shape_id(&mut self, v: Option<u64>) {
        self.shape_id = v;
    }

    /// The comment's text.
    pub fn text(&self) -> &CommentText {
        &self.text
    }

    /// Set the text.
    pub fn set_text(&mut self, v: CommentText) {
        self.text = v;
    }

    /// The comment's shape display properties (`sml:commentPr`).
    pub fn comment_pr(&self) -> Option<&CommentPr> {
        self.comment_pr.as_ref()
    }

    /// Set the comment-shape properties.
    pub fn set_comment_pr(&mut self, v: Option<CommentPr>) {
        self.comment_pr = v;
    }

    fn build(el: &XmlElement, expected_ns: &str) -> Result<Self, OOXMLPartError> {
        let r#ref = attr(el, "ref")
            .ok_or_else(|| unsupported("missing required ref attribute on comment"))?;
        let author_id = attr_unsigned_int(el, "authorId")?
            .ok_or_else(|| unsupported("missing required authorId attribute on comment"))?;
        let guid = match attr(el, "guid") {
            Some(v) => Some(ST_Guid::parse(&v)?),
            None => None,
        };
        let shape_id = attr_unsigned_int(el, "shapeId")?;
        let mut text = None;
        let mut comment_pr = None;
        let mut cursor = el.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "text" if text.is_none() => text = Some(CommentText::build(&child)?),
                "commentPr" if comment_pr.is_none() => comment_pr = Some(CommentPr::build(&child)?),
                _ => {}
            }
        }
        let Some(text) = text else {
            return Err(unsupported("missing required text element on comment"));
        };
        Ok(Self {
            r#ref,
            author_id,
            guid,
            shape_id,
            text,
            comment_pr,
        })
    }
}

/// The SpreadsheetML comments part (`sml:comments`): the workbook's cell
/// comments and their authors.
///
/// The part maps to the schema type `sml_CT_Comments`:
///
/// ```text
/// sml:comments            -> Comments
///   sml:authors           -> (required) author name list
///   sml:commentList       -> (required) comment list
///   sml:extLst?           -> dropped (not modelled)
/// ```
///
/// Both conformance classes are supported; the conformance carried on the
/// [`Comments`] determines the default namespace used when serializing and the
/// RELAX NG schema used when validating with [`Comments::from_xml`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comments {
    conformance: ConformanceClass,
    authors: Vec<ST_Xstring>,
    comments: Vec<Comment>,
}

impl Default for Comments {
    fn default() -> Self {
        Self::with_conformance(ConformanceClass::Strict)
    }
}

impl Comments {
    /// Create a new empty comments part with the given conformance class.
    pub fn with_conformance(conformance: ConformanceClass) -> Self {
        Self {
            conformance,
            authors: Vec::new(),
            comments: Vec::new(),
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

    /// The author names, in order (the index of a name in this list is the
    /// `authorId` a comment refers to).
    pub fn authors(&self) -> &[ST_Xstring] {
        &self.authors
    }

    /// The author names, mutably.
    pub fn authors_mut(&mut self) -> &mut Vec<ST_Xstring> {
        &mut self.authors
    }

    /// Append an author name.
    pub fn push_author(&mut self, name: impl Into<ST_Xstring>) {
        self.authors.push(name.into());
    }

    /// The comments, in order.
    pub fn comments(&self) -> &[Comment] {
        &self.comments
    }

    /// The comments, mutably.
    pub fn comments_mut(&mut self) -> &mut Vec<Comment> {
        &mut self.comments
    }

    /// Append a comment.
    pub fn push_comment(&mut self, comment: Comment) {
        self.comments.push(comment);
    }

    fn expected_ns(conformance: ConformanceClass) -> &'static str {
        if conformance == ConformanceClass::Strict {
            SML_NS
        } else {
            SML_NS_TRANSITIONAL
        }
    }

    /// Parse a SpreadsheetML comments part from XML.
    ///
    /// The XML is first validated against the RELAX NG schema for the given
    /// conformance class, then mapped into the current model.
    pub fn from_xml(xml: &str, conformance: ConformanceClass) -> Result<Self, OOXMLPartError> {
        crate::ooxml::with_large_stack(move || {
            let root = validate_xml(PartName::SpreadsheetMLComments, conformance, xml)?;
            Self::build(&root, conformance)
        })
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
                "comments root namespace does not match conformance {conformance:?} (expected {expected_ns})"
            )));
        }
        let mut authors = Vec::new();
        let mut comments = Vec::new();
        let mut cursor = root.first_element_child();
        while let Some(child) = cursor {
            cursor = child.next_element_sibling();
            if child.namespace_name().as_deref() != Some(expected_ns) {
                continue;
            }
            match child.local_name().as_ref() {
                "authors" => {
                    let mut ac = child.first_element_child();
                    while let Some(author) = ac {
                        ac = author.next_element_sibling();
                        if author.local_name().as_ref() == "author"
                            && author.namespace_name().as_deref() == Some(expected_ns)
                        {
                            authors.push(ST_Xstring::from(author.text_content().to_string()));
                        }
                    }
                }
                "commentList" => {
                    let mut cc = child.first_element_child();
                    while let Some(comment) = cc {
                        cc = comment.next_element_sibling();
                        if comment.local_name().as_ref() == "comment"
                            && comment.namespace_name().as_deref() == Some(expected_ns)
                        {
                            comments.push(Comment::build(&comment, expected_ns)?);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(Self {
            conformance,
            authors,
            comments,
        })
    }

    /// Serialize the comments part to an XML string.
    ///
    /// The default namespace used is determined by the conformance class.
    pub fn to_xml(&self) -> String {
        let mut doc = anyxml::tree::Document::new();
        let ns = Self::expected_ns(self.conformance);
        let mut root = doc
            .create_element("sml:comments", Some(ns.into()))
            .expect("sml:comments");
        root.declare_namespace(Some("sml"), ns).expect("xmlns:sml");
        root.declare_namespace(Some("xdr"), xdr_ns_for(ns))
            .expect("xmlns:xdr");
        let mut authors_el = doc
            .create_element("sml:authors", Some(ns.into()))
            .expect("sml:authors");
        for author in &self.authors {
            let mut author_el = doc
                .create_element("sml:author", Some(ns.into()))
                .expect("sml:author");
            author_el
                .append_child(doc.create_text(author.format()).expect("text"))
                .expect("append text");
            authors_el
                .append_child(author_el)
                .expect("append sml:author");
        }
        root.append_child(authors_el).expect("append sml:authors");
        let mut comment_list_el = doc
            .create_element("sml:commentList", Some(ns.into()))
            .expect("sml:commentList");
        for comment in &self.comments {
            let mut comment_el = doc
                .create_element("sml:comment", Some(ns.into()))
                .expect("sml:comment");
            comment_el
                .set_attribute("ref", None, Some(comment.r#ref()))
                .expect("set ref attribute");
            comment_el
                .set_attribute("authorId", None, Some(&comment.author_id().to_string()))
                .expect("set authorId attribute");
            if let Some(guid) = comment.guid() {
                comment_el
                    .set_attribute("guid", None, Some(guid.format()))
                    .expect("set guid attribute");
            }
            if let Some(shape_id) = comment.shape_id() {
                comment_el
                    .set_attribute("shapeId", None, Some(&shape_id.to_string()))
                    .expect("set shapeId attribute");
            }
            let mut text_el = doc
                .create_element("sml:text", Some(ns.into()))
                .expect("sml:text");
            for t in comment.text().t() {
                t.append_into(&mut text_el);
            }
            for run in comment.text().runs() {
                run.append_into(&mut text_el);
            }
            comment_el.append_child(text_el).expect("append sml:text");
            if let Some(pr) = comment.comment_pr() {
                let mut pr_el = doc
                    .create_element("sml:commentPr", Some(ns.into()))
                    .expect("sml:commentPr");
                pr.append(&mut pr_el, xdr_ns_for(ns), crate::ooxml::A_NS);
                comment_el
                    .append_child(pr_el)
                    .expect("append sml:commentPr");
            }
            comment_list_el
                .append_child(comment_el)
                .expect("append sml:comment");
        }
        root.append_child(comment_list_el)
            .expect("append sml:commentList");
        doc.append_child(root).expect("append sml:comments");
        doc.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SML_WB_STRICT: &str = concat!(
        "<sml:workbook xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\" ",
        "xmlns:r=\"http://purl.oclc.org/ooxml/officeDocument/relationships\">",
        "<sml:sheets>",
        "<sml:sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/>",
        "</sml:sheets>",
        "</sml:workbook>",
    );

    const SML_WB_TRANSITIONAL: &str = concat!(
        "<sml:workbook xmlns:sml=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" ",
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
        "<sml:sheets>",
        "<sml:sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/>",
        "</sml:sheets>",
        "</sml:workbook>",
    );

    #[test]
    fn parse_minimal_workbook_strict() {
        let wb = Workbook::from_xml(SML_WB_STRICT, ConformanceClass::Strict)
            .expect("strict workbook must parse");
        assert_eq!(wb.conformance(), ConformanceClass::Strict);
        assert_eq!(wb.sheets().sheets().len(), 1);
        let sheet = &wb.sheets().sheets()[0];
        assert_eq!(sheet.name().format(), "Sheet1");
        assert_eq!(sheet.sheet_id(), 1);
        assert_eq!(sheet.r_id().format(), "rId1");
        assert!(wb.file_version().is_none());
        assert!(wb.calc_pr().is_none());
    }

    #[test]
    fn parse_minimal_workbook_transitional() {
        let wb = Workbook::from_xml(SML_WB_TRANSITIONAL, ConformanceClass::Transitional)
            .expect("transitional workbook must parse");
        assert_eq!(wb.conformance(), ConformanceClass::Transitional);
        assert_eq!(wb.sheets().sheets().len(), 1);
    }

    #[test]
    fn missing_sheets_is_rejected() {
        let xml = concat!(
            "<sml:workbook xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\">",
            "</sml:workbook>",
        );
        assert!(Workbook::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn wrong_root_is_rejected() {
        let xml = "<sml:totallyBogus xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\"/>";
        assert!(Workbook::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_minimal_workbook() {
        let wb = Workbook::with_conformance(ConformanceClass::Strict);
        let xml = wb.to_xml();
        // anyxml serializes childless elements self-closing; the schema
        // requires at least one sml:sheet, so an empty workbook must fail.
        assert!(Workbook::from_xml(&xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_populated_workbook() {
        let mut wb = Workbook::with_conformance(ConformanceClass::Strict);
        wb.set_file_version(Some({
            let mut fv = WorkbookFileVersion::new();
            fv.set_app_name(Some(ST_Xstring::new("Microsoft Excel")));
            fv
        }));
        let mut props = WorkbookProperties::new();
        props.set_date_1904(Some(true));
        wb.set_workbook_pr(Some(props));
        wb.sheets_mut().push(Sheet::new(
            ST_Xstring::new("Sheet1"),
            1,
            ST_RelationshipId::new("rId1"),
        ));
        wb.sheets_mut().push(Sheet::new(
            ST_Xstring::new("Hidden"),
            2,
            ST_RelationshipId::new("rId2"),
        ));
        wb.sheets_mut().sheets_mut()[1].set_state(Some(ST_Xstring::new("hidden")));
        let mut calc = CalculationProperties::new();
        calc.set_calc_mode(Some(ST_Xstring::new("manual")));
        wb.set_calc_pr(Some(calc));

        let xml = wb.to_xml();
        let reparsed = Workbook::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped workbook must validate and parse");
        assert_eq!(
            reparsed
                .file_version()
                .unwrap()
                .app_name()
                .unwrap()
                .format(),
            "Microsoft Excel"
        );
        assert_eq!(reparsed.workbook_pr().unwrap().date_1904(), Some(true));
        assert_eq!(reparsed.sheets().sheets().len(), 2);
        assert_eq!(
            reparsed.sheets().sheets()[1].state().unwrap().format(),
            "hidden"
        );
        assert_eq!(
            reparsed.calc_pr().unwrap().calc_mode().unwrap().format(),
            "manual"
        );
    }

    #[test]
    fn parse_minimal_worksheet_strict() {
        let xml = concat!(
            "<sml:worksheet xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\">",
            "<sml:sheetData><sml:row r=\"1\"><sml:c r=\"A1\"><sml:v>42</sml:v></sml:c></sml:row></sml:sheetData>",
            "</sml:worksheet>",
        );
        let ws = Worksheet::from_xml(xml, ConformanceClass::Strict)
            .expect("strict worksheet must parse");
        assert_eq!(ws.conformance(), ConformanceClass::Strict);
        assert_eq!(ws.sheet_data().rows().len(), 1);
        let row = &ws.sheet_data().rows()[0];
        assert_eq!(row.r(), Some(1));
        assert_eq!(row.cells().len(), 1);
        assert_eq!(row.cells()[0].r().unwrap().format(), "A1");
        assert_eq!(row.cells()[0].v().unwrap().format(), "42");
    }

    #[test]
    fn parse_minimal_worksheet_transitional() {
        let xml = concat!(
            "<sml:worksheet xmlns:sml=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
            "<sml:sheetData/>",
            "</sml:worksheet>",
        );
        let ws = Worksheet::from_xml(xml, ConformanceClass::Transitional)
            .expect("transitional worksheet must parse");
        assert_eq!(ws.conformance(), ConformanceClass::Transitional);
        assert_eq!(ws.sheet_data().rows().len(), 0);
    }

    #[test]
    fn parse_worksheet_with_formula_and_string() {
        let xml = concat!(
            "<sml:worksheet xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\">",
            "<sml:sheetData>",
            "<sml:row r=\"1\" ht=\"15.5\" customHeight=\"true\">",
            "<sml:c r=\"A1\" t=\"str\"><sml:f>B1*2</sml:f><sml:v>hello</sml:v></sml:c>",
            "<sml:c r=\"B1\" t=\"inlineStr\"><sml:is><sml:t>inline</sml:t></sml:is></sml:c>",
            "</sml:row>",
            "</sml:sheetData>",
            "</sml:worksheet>",
        );
        let ws = Worksheet::from_xml(xml, ConformanceClass::Strict).expect("worksheet must parse");
        let row = &ws.sheet_data().rows()[0];
        assert_eq!(row.ht(), Some(15.5));
        assert_eq!(row.custom_height(), Some(true));
        let c0 = &row.cells()[0];
        assert_eq!(c0.f(), Some("B1*2"));
        assert_eq!(c0.v().unwrap().format(), "hello");
        assert_eq!(c0.t().unwrap().format(), "str");
        let c1 = &row.cells()[1];
        assert_eq!(c1.is().unwrap().format(), "inline");
        assert_eq!(c1.t().unwrap().format(), "inlineStr");
    }

    #[test]
    fn round_trip_worksheet_strict() {
        let mut ws = Worksheet::with_conformance(ConformanceClass::Strict);
        let mut row = Row::new();
        row.set_r(Some(1));
        let mut cell = Cell::new();
        cell.set_r(Some(ST_Xstring::new("A1")));
        cell.set_v(Some(ST_Xstring::new("42")));
        row.push_cell(cell);
        ws.sheet_data_mut().push(row);

        let xml = ws.to_xml();
        assert!(xml.contains("<sml:row"), "xml: {xml}");
        assert!(xml.contains("A1"), "xml: {xml}");
        let reparsed = Worksheet::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped worksheet must validate and parse");
        assert_eq!(reparsed.sheet_data().rows().len(), 1);
        assert_eq!(reparsed.sheet_data().rows()[0].cells().len(), 1);
        assert_eq!(
            reparsed.sheet_data().rows()[0].cells()[0]
                .v()
                .unwrap()
                .format(),
            "42"
        );
    }

    #[test]
    fn round_trip_worksheet_transitional() {
        let mut ws = Worksheet::with_conformance(ConformanceClass::Transitional);
        let mut row = Row::new();
        row.set_r(Some(1));
        let mut cell = Cell::new();
        cell.set_r(Some(ST_Xstring::new("B2")));
        cell.set_f(Some("SUM(A1:A10)"));
        row.push_cell(cell);
        ws.sheet_data_mut().push(row);

        let xml = ws.to_xml();
        let reparsed = Worksheet::from_xml(&xml, ConformanceClass::Transitional)
            .expect("round-tripped transitional worksheet must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
        assert_eq!(reparsed.sheet_data().rows().len(), 1);
        assert_eq!(
            reparsed.sheet_data().rows()[0].cells()[0].f(),
            Some("SUM(A1:A10)")
        );
    }

    #[test]
    fn worksheet_missing_sheet_data_is_rejected() {
        let xml = concat!(
            "<sml:worksheet xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\">",
            "</sml:worksheet>",
        );
        assert!(Worksheet::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn worksheet_wrong_root_is_rejected() {
        let xml = "<sml:totallyBogus xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\"/>";
        assert!(Worksheet::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn parse_minimal_sst_strict() {
        let xml = concat!(
            "<sml:sst xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\" count=\"2\" uniqueCount=\"2\">",
            "<sml:si><sml:t>hello</sml:t></sml:si>",
            "<sml:si><sml:t>world</sml:t></sml:si>",
            "</sml:sst>",
        );
        let sst = SharedStringTable::from_xml(xml, ConformanceClass::Strict)
            .expect("strict sst must parse");
        assert_eq!(sst.conformance(), ConformanceClass::Strict);
        assert_eq!(sst.count(), Some(2));
        assert_eq!(sst.unique_count(), Some(2));
        assert_eq!(sst.strings().len(), 2);
        assert_eq!(sst.strings()[0].format(), "hello");
        assert_eq!(sst.strings()[1].format(), "world");
    }

    #[test]
    fn parse_minimal_sst_transitional() {
        let xml = concat!(
            "<sml:sst xmlns:sml=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
            "<sml:si><sml:t>hello</sml:t></sml:si>",
            "</sml:sst>",
        );
        let sst = SharedStringTable::from_xml(xml, ConformanceClass::Transitional)
            .expect("transitional sst must parse");
        assert_eq!(sst.conformance(), ConformanceClass::Transitional);
        assert_eq!(sst.strings().len(), 1);
        assert_eq!(sst.strings()[0].format(), "hello");
    }

    #[test]
    fn sst_counts_default_to_string_count() {
        let xml = concat!(
            "<sml:sst xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\">",
            "<sml:si><sml:t>a</sml:t></sml:si>",
            "<sml:si><sml:t>b</sml:t></sml:si>",
            "<sml:si><sml:t>c</sml:t></sml:si>",
            "</sml:sst>",
        );
        let sst =
            SharedStringTable::from_xml(xml, ConformanceClass::Strict).expect("sst must parse");
        assert_eq!(sst.count(), Some(3));
        assert_eq!(sst.unique_count(), Some(3));
    }

    #[test]
    fn sst_rich_text_runs_are_concatenated() {
        let xml = concat!(
            "<sml:sst xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\">",
            "<sml:si><sml:t>plain</sml:t><sml:r><sml:rPr><sml:b/></sml:rPr><sml:t>bold</sml:t></sml:r></sml:si>",
            "</sml:sst>",
        );
        let sst =
            SharedStringTable::from_xml(xml, ConformanceClass::Strict).expect("sst must parse");
        assert_eq!(sst.strings().len(), 1);
        assert_eq!(sst.strings()[0].format(), "plainbold");
    }

    #[test]
    fn round_trip_sst_strict() {
        let mut sst = SharedStringTable::with_conformance(ConformanceClass::Strict);
        sst.push(ST_Xstring::new("hello"));
        sst.push(ST_Xstring::new("world"));
        sst.set_count(Some(2));
        sst.set_unique_count(Some(2));

        let xml = sst.to_xml();
        assert!(xml.contains("<sml:si>"), "xml: {xml}");
        let reparsed = SharedStringTable::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped sst must validate and parse");
        assert_eq!(reparsed.strings().len(), 2);
        assert_eq!(reparsed.strings()[0].format(), "hello");
        assert_eq!(reparsed.strings()[1].format(), "world");
    }

    #[test]
    fn round_trip_sst_transitional() {
        let mut sst = SharedStringTable::with_conformance(ConformanceClass::Transitional);
        sst.push(ST_Xstring::new("hello"));

        let xml = sst.to_xml();
        let reparsed = SharedStringTable::from_xml(&xml, ConformanceClass::Transitional)
            .expect("round-tripped transitional sst must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
        assert_eq!(reparsed.strings().len(), 1);
        assert_eq!(reparsed.strings()[0].format(), "hello");
    }

    #[test]
    fn sst_wrong_root_is_rejected() {
        let xml = "<sml:totallyBogus xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\"/>";
        assert!(SharedStringTable::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn parse_minimal_styles_strict() {
        let xml = concat!(
            "<sml:styleSheet xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\">",
            "<sml:cellXfs count=\"1\">",
            "<sml:xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>",
            "</sml:cellXfs>",
            "</sml:styleSheet>",
        );
        let styles =
            Styles::from_xml(xml, ConformanceClass::Strict).expect("strict styles must parse");
        assert_eq!(styles.conformance(), ConformanceClass::Strict);
        let cell_xfs = styles.cell_xfs().expect("cellXfs must be present");
        assert_eq!(cell_xfs.count(), Some(1));
        assert_eq!(cell_xfs.xfs().len(), 1);
        assert_eq!(cell_xfs.xfs()[0].num_fmt_id(), Some(0));
        assert_eq!(cell_xfs.xfs()[0].font_id(), Some(0));
        assert!(styles.fonts().is_none());
        assert!(styles.num_fmts().is_none());
    }

    #[test]
    fn parse_minimal_styles_transitional() {
        let xml = concat!(
            "<sml:styleSheet xmlns:sml=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
            "<sml:fonts count=\"1\"><sml:font><sml:sz val=\"11\"/></sml:font></sml:fonts>",
            "</sml:styleSheet>",
        );
        let styles = Styles::from_xml(xml, ConformanceClass::Transitional)
            .expect("transitional styles must parse");
        assert_eq!(styles.conformance(), ConformanceClass::Transitional);
        let fonts = styles.fonts().expect("fonts must be present");
        assert_eq!(fonts.fonts().len(), 1);
        assert_eq!(fonts.fonts()[0].size(), Some(11.0));
    }

    #[test]
    fn styles_wrong_root_is_rejected() {
        let xml = "<sml:totallyBogus xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\"/>";
        assert!(Styles::from_xml(xml, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn round_trip_populated_styles_strict() {
        let mut styles = Styles::with_conformance(ConformanceClass::Strict);

        let mut num_fmts = NumFmts::new();
        num_fmts.push(NumFmt::new(164, ST_Xstring::new("0.00%")));
        styles.set_num_fmts(Some(num_fmts));

        let mut fonts = Fonts::new();
        let mut font = Font::new();
        font.set_name(Some(ST_Xstring::new("Calibri")));
        font.set_bold(Some(true));
        font.set_size(Some(12.0));
        fonts.push(font);
        styles.set_fonts(Some(fonts));

        let mut fills = Fills::new();
        let mut fill = Fill::new();
        fill.set_pattern_type(Some(ST_Xstring::new("solid")));
        fill.set_fg_color(Some(FontColor::new()));
        fills.push(fill);
        styles.set_fills(Some(fills));

        let mut borders = Borders::new();
        let mut border = Border::new();
        let mut pr = BorderPr::new();
        pr.set_style(Some(ST_Xstring::new("thin")));
        border.set_left(Some(pr));
        borders.push(border);
        styles.set_borders(Some(borders));

        let mut cell_xfs = CellXfs::new();
        cell_xfs.set_count(Some(1));
        let mut xf = Xf::new();
        xf.set_num_fmt_id(Some(0));
        xf.set_font_id(Some(0));
        xf.set_apply_font(Some(true));
        xf.set_alignment(Some(CellAlignment::new()));
        let mut alignment = CellAlignment::new();
        alignment.set_wrap_text(Some(true));
        xf.set_alignment(Some(alignment));
        cell_xfs.push(xf);
        styles.set_cell_xfs(Some(cell_xfs));

        let xml = styles.to_xml();
        assert!(xml.contains("<sml:cellXfs"), "xml: {xml}");
        let reparsed = Styles::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped styles must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
        assert_eq!(
            reparsed.num_fmts().expect("numFmts").num_fmts()[0]
                .format_code()
                .format(),
            "0.00%"
        );
        assert_eq!(
            reparsed.fonts().expect("fonts").fonts()[0]
                .name()
                .expect("name")
                .format(),
            "Calibri"
        );
        assert_eq!(
            reparsed.fonts().expect("fonts").fonts()[0].bold(),
            Some(true)
        );
        assert_eq!(
            reparsed.fonts().expect("fonts").fonts()[0].size(),
            Some(12.0)
        );
        let reparsed_xfs = reparsed.cell_xfs().expect("cellXfs");
        assert_eq!(reparsed_xfs.xfs().len(), 1);
        assert_eq!(reparsed_xfs.xfs()[0].apply_font(), Some(true));
        assert_eq!(
            reparsed_xfs.xfs()[0]
                .alignment()
                .expect("alignment")
                .wrap_text(),
            Some(true)
        );
    }

    #[test]
    fn round_trip_populated_styles_transitional() {
        let mut styles = Styles::with_conformance(ConformanceClass::Transitional);

        let mut fonts = Fonts::new();
        let mut font = Font::new();
        font.set_name(Some(ST_Xstring::new("Arial")));
        font.set_italic(Some(true));
        fonts.push(font);
        styles.set_fonts(Some(fonts));

        let mut dxfs = Dxfs::new();
        dxfs.set_count(Some(1));
        let mut dxf = Dxf::new();
        dxf.set_font(Some(Font::new()));
        dxfs.push(dxf);
        styles.set_dxfs(Some(dxfs));

        let xml = styles.to_xml();
        let reparsed = Styles::from_xml(&xml, ConformanceClass::Transitional)
            .expect("round-tripped transitional styles must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
        assert_eq!(
            reparsed.fonts().expect("fonts").fonts()[0]
                .name()
                .expect("name")
                .format(),
            "Arial"
        );
        assert_eq!(reparsed.dxfs().expect("dxfs").dxfs().len(), 1);
    }

    fn sample_anchor() -> CommentAnchor {
        CommentAnchor::new(
            AnchorMarker::new(0, Vec::<Fragment>::new(), 0, Vec::<Fragment>::new()),
            AnchorMarker::new(2, Vec::<Fragment>::new(), 3, Vec::<Fragment>::new()),
        )
    }

    fn sample_text(ns: &str) -> CommentText {
        CommentText::new(
            vec![Fragment::new(format!(
                "<sml:t xmlns:sml=\"{ns}\">Hello</sml:t>"
            ))],
            Vec::<Fragment>::new(),
        )
    }

    fn sample_comment(ns: &str) -> Comment {
        let mut comment = Comment::new("B2", 0, sample_text(ns), None);
        comment.set_comment_pr(Some(CommentPr::new(sample_anchor())));
        comment
    }

    #[test]
    fn round_trip_comments_strict() {
        let mut comments = Comments::with_conformance(ConformanceClass::Strict);
        comments.push_author(ST_Xstring::new("Author One"));
        comments.push_comment(sample_comment(SML_NS));

        let xml = comments.to_xml();
        let reparsed = Comments::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped strict comments must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Strict);
        assert_eq!(reparsed.authors().len(), 1);
        assert_eq!(reparsed.authors()[0].format(), "Author One");
        assert_eq!(reparsed.comments().len(), 1);
        assert_eq!(reparsed.comments()[0].r#ref(), "B2");
        assert_eq!(reparsed.comments()[0].author_id(), 0);
        let pr = reparsed.comments()[0].comment_pr().expect("commentPr");
        assert_eq!(pr.anchor().from().col(), 0);
        assert_eq!(pr.anchor().to().row(), 3);
    }

    #[test]
    fn round_trip_comments_transitional() {
        let mut comments = Comments::with_conformance(ConformanceClass::Transitional);
        comments.push_author(ST_Xstring::new("Author One"));
        let mut comment = sample_comment(SML_NS_TRANSITIONAL);
        comment.set_guid(Some(
            ST_Guid::parse("{11111111-2222-3333-4444-555555555555}").expect("guid"),
        ));
        comment.set_shape_id(Some(1025));
        comments.push_comment(comment);

        let xml = comments.to_xml();
        let reparsed = Comments::from_xml(&xml, ConformanceClass::Transitional)
            .expect("round-tripped transitional comments must validate and parse");
        assert_eq!(reparsed.conformance(), ConformanceClass::Transitional);
        assert_eq!(reparsed.comments().len(), 1);
        assert_eq!(
            reparsed.comments()[0].guid().expect("guid").format(),
            "{11111111-2222-3333-4444-555555555555}"
        );
        assert_eq!(reparsed.comments()[0].shape_id(), Some(1025));
    }

    #[test]
    fn empty_comments_part_round_trips() {
        let comments = Comments::with_conformance(ConformanceClass::Strict);
        let xml = comments.to_xml();
        let reparsed = Comments::from_xml(&xml, ConformanceClass::Strict)
            .expect("empty comments part must validate and parse");
        assert!(reparsed.authors().is_empty());
        assert!(reparsed.comments().is_empty());
    }
}
