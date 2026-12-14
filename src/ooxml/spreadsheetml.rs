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
//! revision logs, extension lists) are dropped. Worksheet parts (the parts the
//! `sml:sheet` relationships point at) are not yet modelled.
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
        Some(v) => v.trim().parse::<u64>().map(Some).map_err(|_| {
            OOXMLPartError::SimpleType(format!("invalid {name}: {v}"))
        }),
    }
}

/// Read an optional `xsd:int` attribute.
fn attr_int(el: &XmlElement, name: &str) -> Result<Option<i64>, OOXMLPartError> {
    match attr(el, name) {
        None => Ok(None),
        Some(v) => v.trim().parse::<i64>().map(Some).map_err(|_| {
            OOXMLPartError::SimpleType(format!("invalid {name}: {v}"))
        }),
    }
}

/// Read an optional `xsd:double` attribute.
fn attr_double(el: &XmlElement, name: &str) -> Result<Option<f64>, OOXMLPartError> {
    match attr(el, name) {
        None => Ok(None),
        Some(v) => v.trim().parse::<f64>().map(Some).map_err(|_| {
            OOXMLPartError::SimpleType(format!("invalid {name}: {v}"))
        }),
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
        el.set_attribute(name, None, Some(v)).expect("set string attribute");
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
        set_bool_attr(&mut e, "saveExternalLinkValues", self.save_external_link_values);
        set_literal_attr(&mut e, "updateLinks", self.update_links.as_ref());
        set_literal_attr(&mut e, "codeName", self.code_name.as_ref());
        set_bool_attr(&mut e, "hidePivotFieldList", self.hide_pivot_field_list);
        set_bool_attr(&mut e, "showPivotChartFilter", self.show_pivot_chart_filter);
        set_bool_attr(&mut e, "allowRefreshQuery", self.allow_refresh_query);
        set_bool_attr(&mut e, "publishItems", self.publish_items);
        set_bool_attr(&mut e, "checkCompatibility", self.check_compatibility);
        set_bool_attr(&mut e, "autoCompressPictures", self.auto_compress_pictures);
        set_bool_attr(&mut e, "refreshAllConnections", self.refresh_all_connections);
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
        set_literal_attr(&mut e, "revisionsAlgorithmName", self.revisions_algorithm_name.as_ref());
        set_literal_attr(&mut e, "revisionsHashValue", self.revisions_hash_value.as_ref());
        set_literal_attr(&mut e, "revisionsSaltValue", self.revisions_salt_value.as_ref());
        set_unsigned_attr(&mut e, "revisionsSpinCount", self.revisions_spin_count);
        set_literal_attr(&mut e, "workbookAlgorithmName", self.workbook_algorithm_name.as_ref());
        set_literal_attr(&mut e, "workbookHashValue", self.workbook_hash_value.as_ref());
        set_literal_attr(&mut e, "workbookSaltValue", self.workbook_salt_value.as_ref());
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
    pub fn new(name: impl Into<ST_Xstring>, sheet_id: u64, r_id: impl Into<ST_RelationshipId>) -> Self {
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
        set_unsigned_attr(&mut e, "concurrentManualCount", self.concurrent_manual_count);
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
                let mut cell_el = doc
                    .create_element("sml:c", Some(ns.into()))
                    .expect("sml:c");
                cell.append(&mut cell_el, ns);
                if let Some(f) = cell.f() {
                    let mut f_el = doc
                        .create_element("sml:f", Some(ns.into()))
                        .expect("sml:f");
                    f_el.append_child(doc.create_text(f).expect("text")).expect("append text");
                    cell_el.append_child(f_el).expect("append sml:f");
                }
                if let Some(v) = cell.v() {
                    let mut v_el = doc
                        .create_element("sml:v", Some(ns.into()))
                        .expect("sml:v");
                    v_el.append_child(doc.create_text(v.format()).expect("text")).expect("append text");
                    cell_el.append_child(v_el).expect("append sml:v");
                }
                if let Some(is) = cell.is() {
                    let mut is_el = doc
                        .create_element("sml:is", Some(ns.into()))
                        .expect("sml:is");
                    let mut t_el = doc
                        .create_element("sml:t", Some(ns.into()))
                        .expect("sml:t");
                    t_el.append_child(doc.create_text(is.format()).expect("text")).expect("append text");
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
            return Err(unsupported("missing required <sheetData> element in worksheet"));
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
        root.append_child(sheet_data_el).expect("append sml:sheetData");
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
/// Each `sml:si` entry is a rich-text container (`sml_CT_Rst`); the current
/// model keeps only the plain-text `sml:t` child of each entry and drops any
/// rich runs (`sml:r`), phonetic runs (`sml:rPh`), and extension lists.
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
    /// conformance class, then mapped into the current model. Rich-text runs
    /// within each `sml:si` entry are dropped.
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
                let mut t = None;
                let mut si_cursor = child.first_element_child();
                while let Some(si_child) = si_cursor {
                    si_cursor = si_child.next_element_sibling();
                    if si_child.local_name().as_ref() == "t"
                        && si_child.namespace_name().as_deref() == Some(expected_ns)
                    {
                        t = Some(ST_Xstring::new(si_child.text_content().to_string()));
                        break;
                    }
                }
                if let Some(t) = t {
                    strings.push(t);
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
            let mut t_el = doc
                .create_element("sml:t", Some(ns.into()))
                .expect("sml:t");
            t_el.append_child(doc.create_text(s.format()).expect("text")).expect("append text");
            si_el.append_child(t_el).expect("append sml:t");
            root.append_child(si_el).expect("append sml:si");
        }
        doc.append_child(root).expect("append sml:sst");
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
        wb.sheets_mut().sheets_mut()[1]
            .set_state(Some(ST_Xstring::new("hidden")));
        let mut calc = CalculationProperties::new();
        calc.set_calc_mode(Some(ST_Xstring::new("manual")));
        wb.set_calc_pr(Some(calc));

        let xml = wb.to_xml();
        let reparsed = Workbook::from_xml(&xml, ConformanceClass::Strict)
            .expect("round-tripped workbook must validate and parse");
        assert_eq!(reparsed.file_version().unwrap().app_name().unwrap().format(), "Microsoft Excel");
        assert_eq!(reparsed.workbook_pr().unwrap().date_1904(), Some(true));
        assert_eq!(reparsed.sheets().sheets().len(), 2);
        assert_eq!(reparsed.sheets().sheets()[1].state().unwrap().format(), "hidden");
        assert_eq!(reparsed.calc_pr().unwrap().calc_mode().unwrap().format(), "manual");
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
        let ws = Worksheet::from_xml(xml, ConformanceClass::Strict)
            .expect("worksheet must parse");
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
            reparsed.sheet_data().rows()[0].cells()[0].v().unwrap().format(),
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
        let sst = SharedStringTable::from_xml(xml, ConformanceClass::Strict)
            .expect("sst must parse");
        assert_eq!(sst.count(), Some(3));
        assert_eq!(sst.unique_count(), Some(3));
    }

    #[test]
    fn sst_rich_text_runs_are_dropped() {
        let xml = concat!(
            "<sml:sst xmlns:sml=\"http://purl.oclc.org/ooxml/spreadsheetml/main\">",
            "<sml:si><sml:t>plain</sml:t><sml:r><sml:rPr><sml:b/></sml:rPr><sml:t>bold</sml:t></sml:r></sml:si>",
            "</sml:sst>",
        );
        let sst = SharedStringTable::from_xml(xml, ConformanceClass::Strict)
            .expect("sst must parse");
        assert_eq!(sst.strings().len(), 1);
        assert_eq!(sst.strings()[0].format(), "plain");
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
}