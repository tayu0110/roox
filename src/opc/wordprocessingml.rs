//! WordprocessingML (a Word document, the `.docx` family) part support.
//!
//! This bridges the OPC [`Package`](super::Package) to the WordprocessingML
//! main document model in [`crate::ooxml::wordprocessingml`]. A WordprocessingML
//! document is stored in the package as:
//!
//! - the main document part `word/document.xml`, whose media type is the
//!   well-known `application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml`;
//! - a relationship of type
//!   `application/vnd.openxmlformats-officedocument.relationships.officeDocument`
//!   from the package to that part;
//! - the optional styles part `word/styles.xml`, whose media type is
//!   `application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml`,
//!   referenced from the main document part through a `styles` relationship.
//!
//! [`WordprocessingML::from_package`] resolves the main document part through
//! the `officeDocument` relationship, validates it against the correct schema
//! for the conformance class, and maps it to the model. [`WordprocessingML::to_package`]
//! performs the inverse: it writes the part's XML, records its media type, and
//! records the `officeDocument` relationship.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 (Open Packaging Conventions)
//! - ISO/IEC 29500-1:2021, Clause 22 (WordprocessingML)

use anyxml::uri::URIString;

use crate::ooxml::ConformanceClass;
use crate::ooxml::wordprocessingml::{
    Comments, Document, Endnotes, FontTable, Footnotes, GlossaryDocument, HeaderFooter, Numbering,
    Recipients, Settings, Styles, WebSettings,
};
use crate::opc::{
    content_types::ContentTypes,
    error::PackageError,
    part::Part,
    relationships::{Relationship, RelationshipMode, Relationships},
};

/// The main document part name of a WordprocessingML package.
pub const WORD_DOCUMENT_PART_NAME: &str = "word/document.xml";

/// The styles part name of a WordprocessingML package.
pub const WORD_STYLES_PART_NAME: &str = "word/styles.xml";

/// The numbering part name of a WordprocessingML package.
pub const WORD_NUMBERING_PART_NAME: &str = "word/numbering.xml";

/// The footnotes part name of a WordprocessingML package.
pub const WORD_FOOTNOTES_PART_NAME: &str = "word/footnotes.xml";

/// The endnotes part name of a WordprocessingML package.
pub const WORD_ENDNOTES_PART_NAME: &str = "word/endnotes.xml";

/// The settings part name of a WordprocessingML package.
pub const WORD_SETTINGS_PART_NAME: &str = "word/settings.xml";

/// The comments part name of a WordprocessingML package.
pub const WORD_COMMENTS_PART_NAME: &str = "word/comments.xml";

/// The header part name of a WordprocessingML package.
pub const WORD_HEADER_PART_NAME: &str = "word/header1.xml";

/// The footer part name of a WordprocessingML package.
pub const WORD_FOOTER_PART_NAME: &str = "word/footer1.xml";

/// The font table part name of a WordprocessingML package.
pub const WORD_FONT_TABLE_PART_NAME: &str = "word/fontTable.xml";

/// The Web Settings part name of a WordprocessingML package.
pub const WORD_WEB_SETTINGS_PART_NAME: &str = "word/webSettings.xml";

/// The glossary document part name of a WordprocessingML package.
pub const WORD_GLOSSARY_DOCUMENT_PART_NAME: &str = "word/glossary/document.xml";

/// The mail merge recipient data part name of a WordprocessingML package.
pub const WORD_MAIL_MERGE_RECIPIENT_DATA_PART_NAME: &str = "word/mailMerge/recipientData1.xml";

/// The media type of a WordprocessingML main document part.
pub const WORDPROCESSINGML_MAIN_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";

/// The media type of a WordprocessingML styles part.
pub const WORDPROCESSINGML_STYLES_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml";

/// The media type of a WordprocessingML numbering part.
pub const WORDPROCESSINGML_NUMBERING_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";

/// The media type of a WordprocessingML footnotes part.
pub const WORDPROCESSINGML_FOOTNOTES_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml";

/// The media type of a WordprocessingML endnotes part.
pub const WORDPROCESSINGML_ENDNOTES_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml";

/// The media type of a WordprocessingML settings part.
pub const WORDPROCESSINGML_SETTINGS_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml";

/// The media type of a WordprocessingML comments part.
pub const WORDPROCESSINGML_COMMENTS_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml";

/// The media type of a WordprocessingML header part.
pub const WORDPROCESSINGML_HEADER_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";

/// The media type of a WordprocessingML footer part.
pub const WORDPROCESSINGML_FOOTER_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml";

/// The media type of a WordprocessingML font table part.
pub const WORDPROCESSINGML_FONT_TABLE_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml";

/// The media type of a WordprocessingML Web Settings part.
pub const WORDPROCESSINGML_WEB_SETTINGS_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.webSettings+xml";

/// The media type of a WordprocessingML glossary document part.
pub const WORDPROCESSINGML_GLOSSARY_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.glossary+xml";

/// The media type of a WordprocessingML mail merge recipient data part.
pub const WORDPROCESSINGML_MAIL_MERGE_RECIPIENT_DATA_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.mailMergeRecipientData+xml";

/// The office-document relationship type that names the main document part.
pub const OFFICE_DOCUMENT_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument";

/// The OfficeDocument relationships namespace (used in the `officeDocument`
/// relationship type). Transitional and strict document packages use the
/// corresponding `schemas.openxmlformats.org` URI.
pub const OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

/// The styles relationship type that names the styles part (strict).
pub const STYLES_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/styles";

/// The styles relationship type that names the styles part (transitional).
pub const STYLES_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";

/// The numbering relationship type that names the numbering part (strict).
pub const NUMBERING_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/numbering";

/// The numbering relationship type that names the numbering part
/// (transitional).
pub const NUMBERING_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering";

/// The footnotes relationship type that names the footnotes part (strict).
pub const FOOTNOTES_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/footnotes";

/// The footnotes relationship type that names the footnotes part
/// (transitional).
pub const FOOTNOTES_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes";

/// The endnotes relationship type that names the endnotes part (strict).
pub const ENDNOTES_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/endnotes";

/// The endnotes relationship type that names the endnotes part
/// (transitional).
pub const ENDNOTES_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes";

/// The settings relationship type that names the settings part (strict).
pub const SETTINGS_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/settings";

/// The settings relationship type that names the settings part
/// (transitional).
pub const SETTINGS_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings";

/// The comments relationship type that names the comments part (strict).
pub const COMMENTS_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/comments";

/// The comments relationship type that names the comments part
/// (transitional).
pub const COMMENTS_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments";

/// The glossary document relationship type that names the glossary document
/// part (strict).
pub const GLOSSARY_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/glossaryDocument";

/// The glossary document relationship type that names the glossary document
/// part (transitional).
pub const GLOSSARY_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/glossaryDocument";

/// The mail merge recipient data relationship type that names the mail merge
/// recipient data part (strict).
pub const MAIL_MERGE_RECIPIENT_DATA_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/mailMergeRecipientData";

/// The mail merge recipient data relationship type that names the mail merge
/// recipient data part (transitional).
pub const MAIL_MERGE_RECIPIENT_DATA_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/mailMergeRecipientData";

/// The header relationship type that names the header part (strict).
pub const HEADER_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/header";

/// The header relationship type that names the header part
/// (transitional).
pub const HEADER_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header";

/// The footer relationship type that names the footer part (strict).
pub const FOOTER_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/footer";

/// The footer relationship type that names the footer part
/// (transitional).
pub const FOOTER_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer";

/// The font table relationship type that names the font table part (strict).
pub const FONT_TABLE_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/fontTable";

/// The font table relationship type that names the font table part (transitional).
pub const FONT_TABLE_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable";

/// The Web Settings relationship type that names the Web Settings part
/// (strict).
pub const WEB_SETTINGS_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/webSettings";

/// The Web Settings relationship type that names the Web Settings part
/// (transitional).
pub const WEB_SETTINGS_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/webSettings";

/// The hyperlink relationship type that names an external hyperlink target
/// (strict).
pub const HYPERLINK_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/hyperlink";

/// The hyperlink relationship type that names an external hyperlink target
/// (transitional).
pub const HYPERLINK_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";

/// An OfficeOpenXML WordprocessingML document (a Word document).
///
/// Hold one to build, read, and write WordprocessingML content from and to an
/// OPC package. The conformance class is carried from the underlying
/// [`Document`] model and selects both the media type of the main document
/// part and the RELAX NG schema used when parsing.
#[derive(Debug)]
pub struct WordprocessingML {
    /// The main document model.
    document: Document,
    /// The conformance class, mirroring `document.conformance`.
    conformance: ConformanceClass,
    /// The relationship `Id` used to reference the main document part from the
    /// package (or a specific main document part) when writing.
    main_document_rid: String,
    /// The styles part model (`word/styles.xml`).
    styles: Styles,
    /// The relationship `Id` used to reference the styles part from the main
    /// document part when writing.
    styles_rid: String,
    /// The numbering part model (`word/numbering.xml`).
    numbering: Numbering,
    /// The relationship `Id` used to reference the numbering part from the main
    /// document part when writing.
    numbering_rid: String,
    /// The footnotes part model (`word/footnotes.xml`).
    footnotes: Footnotes,
    /// The relationship `Id` used to reference the footnotes part from the main
    /// document part when writing.
    footnotes_rid: String,
    /// The endnotes part model (`word/endnotes.xml`).
    endnotes: Endnotes,
    /// The relationship `Id` used to reference the endnotes part from the main
    /// document part when writing.
    endnotes_rid: String,
    /// The settings part model (`word/settings.xml`).
    settings: Settings,
    /// The relationship `Id` used to reference the settings part from the main
    /// document part when writing.
    settings_rid: String,
    /// The comments part model (`word/comments.xml`).
    comments: Comments,
    /// The relationship `Id` used to reference the comments part from the main
    /// document part when writing.
    comments_rid: String,
    /// The header part model (`word/header1.xml`).
    header: HeaderFooter,
    /// The footer part model (`word/footer1.xml`).
    footer: HeaderFooter,
    /// The relationship `Id` used to reference the header part from the main
    /// document part when writing.
    header_rid: String,
    /// The relationship `Id` used to reference the footer part from the main
    /// document part when writing.
    footer_rid: String,
    /// The font table part model (`word/fontTable.xml`).
    font_table: FontTable,
    /// The relationship `Id` used to reference the font table part from the main
    /// document part when writing.
    font_table_rid: String,
    /// The Web Settings part model (`word/webSettings.xml`).
    web_settings: WebSettings,
    /// The relationship `Id` used to reference the Web Settings part from the
    /// main document part when writing.
    web_settings_rid: String,
    /// The glossary document part model (`word/glossary/document.xml`).
    glossary: GlossaryDocument,
    /// The relationship `Id` used to reference the glossary document part from
    /// the main document part when writing.
    glossary_rid: String,
    /// The mail merge recipient data part model
    /// (`word/mailMerge/recipientData1.xml`).
    mail_merge_recipient_data: Recipients,
    /// The relationship `Id` used to reference the mail merge recipient data
    /// part from the main document part when writing.
    mail_merge_recipient_data_rid: String,
    /// External hyperlink relationships referenced by the main document part,
    /// keyed by the `r:id` that the document's `w:hyperlink` elements refer
    /// to. Each value is the hyperlink target URL.
    hyperlink_relationships: std::collections::BTreeMap<String, String>,
}

impl WordprocessingML {
    /// Create a new, empty WordprocessingML document with the given
    /// conformance class.
    pub fn new(conformance: ConformanceClass) -> Self {
        Self {
            document: Document::with_conformance(conformance),
            conformance,
            main_document_rid: "rId1".into(),
            styles: Styles::with_conformance(conformance),
            styles_rid: "rId2".into(),
            numbering: Numbering::with_conformance(conformance),
            numbering_rid: "rId3".into(),
            footnotes: Footnotes::with_conformance(conformance),
            footnotes_rid: "rId4".into(),
            endnotes: Endnotes::with_conformance(conformance),
            endnotes_rid: "rId5".into(),
            settings: Settings::with_conformance(conformance),
            settings_rid: "rId6".into(),
            comments: Comments::with_conformance(conformance),
            comments_rid: "rId7".into(),
            header: HeaderFooter::with_conformance(conformance),
            footer: HeaderFooter::with_conformance(conformance),
            header_rid: "rId8".into(),
            footer_rid: "rId9".into(),
            font_table: FontTable::with_conformance(conformance),
            font_table_rid: "rId10".into(),
            web_settings: WebSettings::with_conformance(conformance),
            web_settings_rid: "rId11".into(),
            glossary: GlossaryDocument::with_conformance(conformance),
            glossary_rid: "rId12".into(),
            mail_merge_recipient_data: Recipients::with_conformance(conformance),
            mail_merge_recipient_data_rid: "rId13".into(),
            hyperlink_relationships: std::collections::BTreeMap::new(),
        }
    }

    /// Create a WordprocessingML document with a single body paragraph
    /// containing the given text content.
    pub fn text(conformance: ConformanceClass, s: impl Into<String>) -> Self {
        let mut doc = Self::new(conformance);
        doc.push_text_paragraph(s);
        doc
    }

    /// Push a new single-run paragraph containing only the given text item.
    /// This is the common "add a line of text" operation.
    pub fn push_text_paragraph(&mut self, s: impl Into<String>) {
        self.document
            .body_mut()
            .push_paragraph(crate::ooxml::wordprocessingml::Paragraph::text(s));
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// Register an external hyperlink relationship with the given `r:id` and
    /// target, so that a `w:hyperlink` inline carrying the `r:id` resolves to
    /// the target when the package is written.
    ///
    /// Returns the `r:id` that was registered.
    pub fn set_hyperlink_relationship(
        &mut self,
        r_id: impl Into<String>,
        target: impl Into<String>,
    ) -> String {
        let r_id = r_id.into();
        self.hyperlink_relationships
            .insert(r_id.clone(), target.into());
        r_id
    }

    /// The underlying WordprocessingML document model.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The underlying WordprocessingML document model, mutably.
    pub fn document_mut(&mut self) -> &mut Document {
        &mut self.document
    }

    /// The styles part model (`word/styles.xml`).
    pub fn styles(&self) -> &Styles {
        &self.styles
    }

    /// The styles part model, mutably.
    pub fn styles_mut(&mut self) -> &mut Styles {
        &mut self.styles
    }

    /// The numbering part model (`word/numbering.xml`).
    pub fn numbering(&self) -> &Numbering {
        &self.numbering
    }

    /// The numbering part model, mutably.
    pub fn numbering_mut(&mut self) -> &mut Numbering {
        &mut self.numbering
    }

    /// The footnotes part model (`word/footnotes.xml`).
    pub fn footnotes(&self) -> &Footnotes {
        &self.footnotes
    }

    /// The footnotes part model, mutably.
    pub fn footnotes_mut(&mut self) -> &mut Footnotes {
        &mut self.footnotes
    }

    /// The endnotes part model (`word/endnotes.xml`).
    pub fn endnotes(&self) -> &Endnotes {
        &self.endnotes
    }

    /// The endnotes part model, mutably.
    pub fn endnotes_mut(&mut self) -> &mut Endnotes {
        &mut self.endnotes
    }

    /// The settings part model (`word/settings.xml`).
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The settings part model, mutably.
    pub fn settings_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }

    /// The comments part model (`word/comments.xml`).
    pub fn comments(&self) -> &Comments {
        &self.comments
    }

    /// The comments part model, mutably.
    pub fn comments_mut(&mut self) -> &mut Comments {
        &mut self.comments
    }

    /// The header part model (`word/header1.xml`).
    pub fn header(&self) -> &HeaderFooter {
        &self.header
    }

    /// The header part model, mutably.
    pub fn header_mut(&mut self) -> &mut HeaderFooter {
        &mut self.header
    }

    /// The footer part model (`word/footer1.xml`).
    pub fn footer(&self) -> &HeaderFooter {
        &self.footer
    }

    /// The footer part model, mutably.
    pub fn footer_mut(&mut self) -> &mut HeaderFooter {
        &mut self.footer
    }

    /// The font table part model (`word/fontTable.xml`).
    pub fn font_table(&self) -> &FontTable {
        &self.font_table
    }

    /// The font table part model, mutably.
    pub fn font_table_mut(&mut self) -> &mut FontTable {
        &mut self.font_table
    }

    /// The Web Settings part model (`word/webSettings.xml`).
    pub fn web_settings(&self) -> &WebSettings {
        &self.web_settings
    }

    /// The Web Settings part model, mutably.
    pub fn web_settings_mut(&mut self) -> &mut WebSettings {
        &mut self.web_settings
    }

    /// The glossary document part model (`word/glossary/document.xml`).
    pub fn glossary(&self) -> &GlossaryDocument {
        &self.glossary
    }

    /// The glossary document part model, mutably.
    pub fn glossary_mut(&mut self) -> &mut GlossaryDocument {
        &mut self.glossary
    }

    /// The mail merge recipient data part model
    /// (`word/mailMerge/recipientData1.xml`).
    pub fn mail_merge_recipient_data(&self) -> &Recipients {
        &self.mail_merge_recipient_data
    }

    /// The mail merge recipient data part model, mutably.
    pub fn mail_merge_recipient_data_mut(&mut self) -> &mut Recipients {
        &mut self.mail_merge_recipient_data
    }

    /// Set the mail merge recipient data part model.
    pub fn set_mail_merge_recipient_data(&mut self, v: Recipients) {
        self.mail_merge_recipient_data = v;
    }

    /// Write this document to an OPC package, producing a fully-populated
    /// package (Media Types, root relationships, and the main document part).
    ///
    /// The returned package's `base_uri` is `base_uri`, its Media Types stream
    /// declares the main document part's media type, and its root relationships
    /// name the main document part with
    /// [`OFFICE_DOCUMENT_RELATIONSHIP_TYPE`].
    ///
    /// # Errors
    /// Returns [`PackageError`] if the package base URI is not absolute, if an
    /// XML or ZIP operation fails, or if any underlying OOXML operation fails.
    pub fn to_package(&self, base_uri: &URIString) -> Result<crate::opc::Package, PackageError> {
        use crate::opc::Package;

        if !base_uri.is_absolute() {
            return Err(PackageError::BaseURINotAbsolute);
        }

        let xml = self.document.to_xml();
        let styles_xml = self.styles.to_xml();
        let numbering_xml = self.numbering.to_xml();
        let footnotes_xml = self.footnotes.to_xml();
        let endnotes_xml = self.endnotes.to_xml();
        let settings_xml = self.settings.to_xml();
        let comments_xml = self.comments.to_xml();
        let glossary_xml = self.glossary.to_xml();

        let mut package = Package::new(base_uri)?;

        let mut content_types = ContentTypes::default();
        content_types.set_default(
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        );
        content_types.set_override(WORD_DOCUMENT_PART_NAME, WORDPROCESSINGML_MAIN_MEDIA_TYPE);
        content_types.set_override(WORD_STYLES_PART_NAME, WORDPROCESSINGML_STYLES_MEDIA_TYPE);
        content_types.set_override(
            WORD_NUMBERING_PART_NAME,
            WORDPROCESSINGML_NUMBERING_MEDIA_TYPE,
        );
        content_types.set_override(
            WORD_FOOTNOTES_PART_NAME,
            WORDPROCESSINGML_FOOTNOTES_MEDIA_TYPE,
        );
        content_types.set_override(
            WORD_ENDNOTES_PART_NAME,
            WORDPROCESSINGML_ENDNOTES_MEDIA_TYPE,
        );
        content_types.set_override(
            WORD_SETTINGS_PART_NAME,
            WORDPROCESSINGML_SETTINGS_MEDIA_TYPE,
        );
        content_types.set_override(
            WORD_COMMENTS_PART_NAME,
            WORDPROCESSINGML_COMMENTS_MEDIA_TYPE,
        );
        if !self.header.is_empty() {
            content_types.set_override(WORD_HEADER_PART_NAME, WORDPROCESSINGML_HEADER_MEDIA_TYPE);
        }
        if !self.footer.is_empty() {
            content_types.set_override(WORD_FOOTER_PART_NAME, WORDPROCESSINGML_FOOTER_MEDIA_TYPE);
        }
        content_types.set_override(
            WORD_FONT_TABLE_PART_NAME,
            WORDPROCESSINGML_FONT_TABLE_MEDIA_TYPE,
        );
        content_types.set_override(
            WORD_WEB_SETTINGS_PART_NAME,
            WORDPROCESSINGML_WEB_SETTINGS_MEDIA_TYPE,
        );
        if !self.glossary.doc_parts().is_none_or(|dp| dp.is_empty()) {
            content_types.set_override(
                WORD_GLOSSARY_DOCUMENT_PART_NAME,
                WORDPROCESSINGML_GLOSSARY_MEDIA_TYPE,
            );
        }
        if !self.mail_merge_recipient_data.is_empty() {
            content_types.set_override(
                WORD_MAIL_MERGE_RECIPIENT_DATA_PART_NAME,
                WORDPROCESSINGML_MAIL_MERGE_RECIPIENT_DATA_MEDIA_TYPE,
            );
        }
        package.replace_content_types(content_types);

        let relationship_type = match self.conformance {
            ConformanceClass::Strict => OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let styles_relationship_type = match self.conformance {
            ConformanceClass::Strict => STYLES_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => STYLES_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let numbering_relationship_type = match self.conformance {
            ConformanceClass::Strict => NUMBERING_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => NUMBERING_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let footnotes_relationship_type = match self.conformance {
            ConformanceClass::Strict => FOOTNOTES_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => FOOTNOTES_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let endnotes_relationship_type = match self.conformance {
            ConformanceClass::Strict => ENDNOTES_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => ENDNOTES_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let settings_relationship_type = match self.conformance {
            ConformanceClass::Strict => SETTINGS_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => SETTINGS_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let comments_relationship_type = match self.conformance {
            ConformanceClass::Strict => COMMENTS_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => COMMENTS_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let header_relationship_type = match self.conformance {
            ConformanceClass::Strict => HEADER_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => HEADER_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let footer_relationship_type = match self.conformance {
            ConformanceClass::Strict => FOOTER_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => FOOTER_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let font_table_relationship_type = match self.conformance {
            ConformanceClass::Strict => FONT_TABLE_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => FONT_TABLE_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let web_settings_relationship_type = match self.conformance {
            ConformanceClass::Strict => WEB_SETTINGS_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => WEB_SETTINGS_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let hyperlink_relationship_type = match self.conformance {
            ConformanceClass::Strict => HYPERLINK_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => HYPERLINK_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let glossary_relationship_type = match self.conformance {
            ConformanceClass::Strict => GLOSSARY_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => GLOSSARY_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let mail_merge_recipient_data_relationship_type = match self.conformance {
            ConformanceClass::Strict => MAIL_MERGE_RECIPIENT_DATA_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => {
                MAIL_MERGE_RECIPIENT_DATA_RELATIONSHIP_TYPE_TRANSITIONAL
            }
        };

        let mut root = Relationships::new(base_uri, "")?;
        root.insert(Relationship::new(
            self.main_document_rid.clone(),
            relationship_type,
            WORD_DOCUMENT_PART_NAME,
            RelationshipMode::Internal,
        )?);
        package.replace_root_relationships(root);

        // The styles, numbering, footnotes, and endnotes parts are referenced
        // from the main document part through their relationships, written in
        // `word/_rels/document.xml.rels`.
        let mut document_rels = Relationships::new(base_uri, WORD_DOCUMENT_PART_NAME)?;
        document_rels.insert(Relationship::new(
            self.styles_rid.clone(),
            styles_relationship_type,
            "styles.xml",
            RelationshipMode::Internal,
        )?);
        document_rels.insert(Relationship::new(
            self.numbering_rid.clone(),
            numbering_relationship_type,
            "numbering.xml",
            RelationshipMode::Internal,
        )?);
        document_rels.insert(Relationship::new(
            self.footnotes_rid.clone(),
            footnotes_relationship_type,
            "footnotes.xml",
            RelationshipMode::Internal,
        )?);
        document_rels.insert(Relationship::new(
            self.endnotes_rid.clone(),
            endnotes_relationship_type,
            "endnotes.xml",
            RelationshipMode::Internal,
        )?);
        document_rels.insert(Relationship::new(
            self.settings_rid.clone(),
            settings_relationship_type,
            "settings.xml",
            RelationshipMode::Internal,
        )?);
        document_rels.insert(Relationship::new(
            self.comments_rid.clone(),
            comments_relationship_type,
            "comments.xml",
            RelationshipMode::Internal,
        )?);
        if !self.glossary.doc_parts().is_none_or(|dp| dp.is_empty()) {
            document_rels.insert(Relationship::new(
                self.glossary_rid.clone(),
                glossary_relationship_type,
                "glossary/document.xml",
                RelationshipMode::Internal,
            )?);
        }
        if !self.mail_merge_recipient_data.is_empty() {
            document_rels.insert(Relationship::new(
                self.mail_merge_recipient_data_rid.clone(),
                mail_merge_recipient_data_relationship_type,
                "mailMerge/recipientData1.xml",
                RelationshipMode::Internal,
            )?);
        }
        if !self.header.is_empty() {
            document_rels.insert(Relationship::new(
                self.header_rid.clone(),
                header_relationship_type,
                "header1.xml",
                RelationshipMode::Internal,
            )?);
        }
        if !self.footer.is_empty() {
            document_rels.insert(Relationship::new(
                self.footer_rid.clone(),
                footer_relationship_type,
                "footer1.xml",
                RelationshipMode::Internal,
            )?);
        }
        document_rels.insert(Relationship::new(
            self.font_table_rid.clone(),
            font_table_relationship_type,
            "fontTable.xml",
            RelationshipMode::Internal,
        )?);
        document_rels.insert(Relationship::new(
            self.web_settings_rid.clone(),
            web_settings_relationship_type,
            "webSettings.xml",
            RelationshipMode::Internal,
        )?);
        // External hyperlink relationships referenced by the document's
        // `w:hyperlink` elements.
        for (rid, target) in &self.hyperlink_relationships {
            document_rels.insert(Relationship::new(
                rid.clone(),
                hyperlink_relationship_type,
                target.clone(),
                RelationshipMode::External,
            )?);
        }
        package.insert_relationships(WORD_DOCUMENT_PART_NAME, document_rels);

        let part = Part::new(
            WORD_DOCUMENT_PART_NAME,
            Some(WORDPROCESSINGML_MAIN_MEDIA_TYPE),
            xml,
        );
        package.insert_part(part);

        let styles_part = Part::new(
            WORD_STYLES_PART_NAME,
            Some(WORDPROCESSINGML_STYLES_MEDIA_TYPE),
            styles_xml,
        );
        package.insert_part(styles_part);

        let numbering_part = Part::new(
            WORD_NUMBERING_PART_NAME,
            Some(WORDPROCESSINGML_NUMBERING_MEDIA_TYPE),
            numbering_xml,
        );
        package.insert_part(numbering_part);

        let footnotes_part = Part::new(
            WORD_FOOTNOTES_PART_NAME,
            Some(WORDPROCESSINGML_FOOTNOTES_MEDIA_TYPE),
            footnotes_xml,
        );
        package.insert_part(footnotes_part);

        let endnotes_part = Part::new(
            WORD_ENDNOTES_PART_NAME,
            Some(WORDPROCESSINGML_ENDNOTES_MEDIA_TYPE),
            endnotes_xml,
        );
        package.insert_part(endnotes_part);

        let settings_part = Part::new(
            WORD_SETTINGS_PART_NAME,
            Some(WORDPROCESSINGML_SETTINGS_MEDIA_TYPE),
            settings_xml,
        );
        package.insert_part(settings_part);

        let comments_part = Part::new(
            WORD_COMMENTS_PART_NAME,
            Some(WORDPROCESSINGML_COMMENTS_MEDIA_TYPE),
            comments_xml,
        );
        package.insert_part(comments_part);

        if !self.header.is_empty() {
            let header_xml = self.header.to_xml();
            let header_part = Part::new(
                WORD_HEADER_PART_NAME,
                Some(WORDPROCESSINGML_HEADER_MEDIA_TYPE),
                header_xml,
            );
            package.insert_part(header_part);
        }

        if !self.footer.is_empty() {
            let footer_xml = self.footer.to_footer_xml();
            let footer_part = Part::new(
                WORD_FOOTER_PART_NAME,
                Some(WORDPROCESSINGML_FOOTER_MEDIA_TYPE),
                footer_xml,
            );
            package.insert_part(footer_part);
        }

        let font_table_xml = self.font_table.to_xml();
        let font_table_part = Part::new(
            WORD_FONT_TABLE_PART_NAME,
            Some(WORDPROCESSINGML_FONT_TABLE_MEDIA_TYPE),
            font_table_xml,
        );
        package.insert_part(font_table_part);

        let web_settings_xml = self.web_settings.to_xml();
        let web_settings_part = Part::new(
            WORD_WEB_SETTINGS_PART_NAME,
            Some(WORDPROCESSINGML_WEB_SETTINGS_MEDIA_TYPE),
            web_settings_xml,
        );
        package.insert_part(web_settings_part);

        if !self.glossary.doc_parts().is_none_or(|dp| dp.is_empty()) {
            let glossary_part = Part::new(
                WORD_GLOSSARY_DOCUMENT_PART_NAME,
                Some(WORDPROCESSINGML_GLOSSARY_MEDIA_TYPE),
                glossary_xml,
            );
            package.insert_part(glossary_part);
        }

        if !self.mail_merge_recipient_data.is_empty() {
            let mail_merge_recipient_data_xml = self.mail_merge_recipient_data.to_xml();
            let mail_merge_recipient_data_part = Part::new(
                WORD_MAIL_MERGE_RECIPIENT_DATA_PART_NAME,
                Some(WORDPROCESSINGML_MAIL_MERGE_RECIPIENT_DATA_MEDIA_TYPE),
                mail_merge_recipient_data_xml,
            );
            package.insert_part(mail_merge_recipient_data_part);
        }

        Ok(package)
    }

    /// Read a WordprocessingML document from an OPC package.
    ///
    /// The main document part is resolved via the package's `officeDocument`
    /// relationship, validated against the schema for the specified
    /// conformance class, and mapped to the model.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the package is malformed, the main
    /// document part is not present or cannot be resolved, or the part's XML
    /// does not validate.
    pub fn from_package(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Self, PackageError> {
        let part = Self::resolve_main_part(package)?;
        let xml = part.text()?;
        let document = Document::from_xml(xml, conformance)?;
        let styles = Self::resolve_styles_part(package, conformance)?;
        let numbering = Self::resolve_numbering_part(package, conformance)?;
        let footnotes = Self::resolve_footnotes_part(package, conformance)?;
        let endnotes = Self::resolve_endnotes_part(package, conformance)?;
        let settings = Self::resolve_settings_part(package, conformance)?;
        let comments = Self::resolve_comments_part(package, conformance)?;
        let header = Self::resolve_header_part(package, conformance)?;
        let footer = Self::resolve_footer_part(package, conformance)?;
        let font_table = Self::resolve_font_table_part(package, conformance)?;
        let web_settings = Self::resolve_web_settings_part(package, conformance)?;
        let glossary = Self::resolve_glossary_part(package, conformance)?;
        let mail_merge_recipient_data =
            Self::resolve_mail_merge_recipient_data_part(package, conformance)?;
        // Each optional part model defaults to the requested conformance class,
        // so that a document read as Transitional re-exports Transitional
        // namespaces for the absent parts.
        Ok(Self {
            document,
            conformance,
            main_document_rid: "rId1".into(),
            styles: styles.unwrap_or_else(|| Styles::with_conformance(conformance)),
            styles_rid: "rId2".into(),
            numbering: numbering.unwrap_or_else(|| Numbering::with_conformance(conformance)),
            numbering_rid: "rId3".into(),
            footnotes: footnotes.unwrap_or_else(|| Footnotes::with_conformance(conformance)),
            footnotes_rid: "rId4".into(),
            endnotes: endnotes.unwrap_or_else(|| Endnotes::with_conformance(conformance)),
            endnotes_rid: "rId5".into(),
            settings: settings.unwrap_or_else(|| Settings::with_conformance(conformance)),
            settings_rid: "rId6".into(),
            comments: comments.unwrap_or_else(|| Comments::with_conformance(conformance)),
            comments_rid: "rId7".into(),
            header: header.unwrap_or_else(|| HeaderFooter::with_conformance(conformance)),
            header_rid: "rId8".into(),
            footer: footer.unwrap_or_else(|| HeaderFooter::with_conformance(conformance)),
            footer_rid: "rId9".into(),
            font_table: font_table.unwrap_or_else(|| FontTable::with_conformance(conformance)),
            font_table_rid: "rId10".into(),
            web_settings: web_settings
                .unwrap_or_else(|| WebSettings::with_conformance(conformance)),
            web_settings_rid: "rId11".into(),
            glossary: glossary.unwrap_or_else(|| GlossaryDocument::with_conformance(conformance)),
            glossary_rid: "rId12".into(),
            mail_merge_recipient_data: mail_merge_recipient_data
                .unwrap_or_else(|| Recipients::with_conformance(conformance)),
            mail_merge_recipient_data_rid: "rId13".into(),
            hyperlink_relationships: Self::resolve_hyperlink_relationships(package, conformance),
        })
    }

    /// Resolve the external hyperlink relationships of the main document part,
    /// keyed by the `r:id` that the document's `w:hyperlink` elements refer to.
    fn resolve_hyperlink_relationships(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> std::collections::BTreeMap<String, String> {
        let mut map = std::collections::BTreeMap::new();
        let Some(main_part_name) = Self::main_part_name(package) else {
            return map;
        };
        let Some(rels) = package.relationships_of(&main_part_name) else {
            return map;
        };
        let hyperlink_type = match conformance {
            ConformanceClass::Strict => HYPERLINK_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => HYPERLINK_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        for rel in rels.iter() {
            if rel.r#type() == hyperlink_type
                || rel.r#type() == HYPERLINK_RELATIONSHIP_TYPE
                || rel.r#type() == HYPERLINK_RELATIONSHIP_TYPE_TRANSITIONAL
            {
                map.insert(rel.id().to_string(), rel.target().to_string());
            }
        }
        map
    }

    /// Resolve the main document part of a WordprocessingML package, using the
    /// package's `officeDocument` relationship to find its part name.
    fn resolve_main_part(package: &crate::opc::Package) -> Result<&Part, PackageError> {
        let part_name = Self::main_part_name(package).ok_or_else(|| {
            PackageError::MissingRequiredPart(
                "officeDocument relationship to the main document part".to_string(),
            )
        })?;
        package.part(&part_name).ok_or_else(|| {
            PackageError::MissingRequiredPart(format!("main document part: {part_name}"))
        })
    }

    /// The resolved part name of the main document part, if the package's root
    /// relationships name one through an `officeDocument` relationship.
    fn main_part_name(package: &crate::opc::Package) -> Option<String> {
        let root = package.root_relationships()?;
        let is_office = |r: &Relationship| {
            r.r#type() == OFFICE_DOCUMENT_RELATIONSHIP_TYPE
                || r.r#type() == OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let rel = root.iter().find(|r| is_office(r))?;
        root.resolved(rel).ok()
    }

    /// Resolve the styles part of a WordprocessingML package, using the main
    /// document part's `styles` relationship to find its part name. The styles
    /// part is optional; returns `Ok(None)` if no `styles` relationship or part
    /// is present.
    fn resolve_styles_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<Styles>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_styles = |r: &Relationship| {
            r.r#type() == STYLES_RELATIONSHIP_TYPE
                || r.r#type() == STYLES_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(styles_rel) = rels.iter().find(|r| is_styles(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(styles_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let styles = Styles::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(styles))
    }

    /// Resolve the numbering part of a WordprocessingML package, using the main
    /// document part's `numbering` relationship to find its part name. The
    /// numbering part is optional; returns `Ok(None)` if no `numbering`
    /// relationship or part is present.
    fn resolve_numbering_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<Numbering>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_numbering = |r: &Relationship| {
            r.r#type() == NUMBERING_RELATIONSHIP_TYPE
                || r.r#type() == NUMBERING_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(numbering_rel) = rels.iter().find(|r| is_numbering(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(numbering_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let numbering = Numbering::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(numbering))
    }

    /// Resolve the footnotes part of a WordprocessingML package, using the main
    /// document part's `footnotes` relationship to find its part name. The
    /// footnotes part is optional; returns `Ok(None)` if no `footnotes`
    /// relationship or part is present.
    fn resolve_footnotes_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<Footnotes>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_footnotes = |r: &Relationship| {
            r.r#type() == FOOTNOTES_RELATIONSHIP_TYPE
                || r.r#type() == FOOTNOTES_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(footnotes_rel) = rels.iter().find(|r| is_footnotes(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(footnotes_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let footnotes = Footnotes::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(footnotes))
    }

    /// Resolve the endnotes part of a WordprocessingML package, using the main
    /// document part's `endnotes` relationship to find its part name. The
    /// endnotes part is optional; returns `Ok(None)` if no `endnotes`
    /// relationship or part is present.
    fn resolve_endnotes_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<Endnotes>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_endnotes = |r: &Relationship| {
            r.r#type() == ENDNOTES_RELATIONSHIP_TYPE
                || r.r#type() == ENDNOTES_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(endnotes_rel) = rels.iter().find(|r| is_endnotes(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(endnotes_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let endnotes = Endnotes::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(endnotes))
    }

    /// Resolve the settings part of a WordprocessingML package, using the main
    /// document part's `settings` relationship to find its part name. The
    /// settings part is optional; returns `Ok(None)` if no `settings`
    /// relationship or part is present.
    fn resolve_settings_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<Settings>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_settings = |r: &Relationship| {
            r.r#type() == SETTINGS_RELATIONSHIP_TYPE
                || r.r#type() == SETTINGS_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(settings_rel) = rels.iter().find(|r| is_settings(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(settings_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let settings = Settings::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(settings))
    }

    /// Resolve the comments part of a WordprocessingML package, using the main
    /// document part's `comments` relationship to find its part name. The
    /// comments part is optional; returns `Ok(None)` if no `comments`
    /// relationship or part is present.
    fn resolve_comments_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<Comments>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_comments = |r: &Relationship| {
            r.r#type() == COMMENTS_RELATIONSHIP_TYPE
                || r.r#type() == COMMENTS_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(comments_rel) = rels.iter().find(|r| is_comments(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(comments_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let comments = Comments::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(comments))
    }

    /// Resolve the header part of a WordprocessingML package, using the main
    /// document part's `header` relationship to find its part name. The header
    /// part is optional; returns `Ok(None)` if no `header` relationship or part
    /// is present.
    fn resolve_header_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<HeaderFooter>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_header = |r: &Relationship| {
            r.r#type() == HEADER_RELATIONSHIP_TYPE
                || r.r#type() == HEADER_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(header_rel) = rels.iter().find(|r| is_header(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(header_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let header = HeaderFooter::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(header))
    }

    /// Resolve the footer part of a WordprocessingML package, using the main
    /// document part's `footer` relationship to find its part name. The footer
    /// part is optional; returns `Ok(None)` if no `footer` relationship or part
    /// is present.
    fn resolve_footer_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<HeaderFooter>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_footer = |r: &Relationship| {
            r.r#type() == FOOTER_RELATIONSHIP_TYPE
                || r.r#type() == FOOTER_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(footer_rel) = rels.iter().find(|r| is_footer(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(footer_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let footer = HeaderFooter::from_footer_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(footer))
    }

    /// Resolve the font table part of a WordprocessingML package, using the main
    /// document part's `fontTable` relationship to find its part name. The font
    /// table part is optional; returns `Ok(None)` if no `fontTable` relationship
    /// or part is present.
    fn resolve_font_table_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<FontTable>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_font_table = |r: &Relationship| {
            r.r#type() == FONT_TABLE_RELATIONSHIP_TYPE
                || r.r#type() == FONT_TABLE_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(font_table_rel) = rels.iter().find(|r| is_font_table(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(font_table_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let font_table = FontTable::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(font_table))
    }

    /// Resolve the Web Settings part of a WordprocessingML package, using the
    /// main document part's `webSettings` relationship to find its part name.
    /// The Web Settings part is optional; returns `Ok(None)` if no
    /// `webSettings` relationship or part is present.
    fn resolve_web_settings_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<WebSettings>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_web_settings = |r: &Relationship| {
            r.r#type() == WEB_SETTINGS_RELATIONSHIP_TYPE
                || r.r#type() == WEB_SETTINGS_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(web_settings_rel) = rels.iter().find(|r| is_web_settings(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(web_settings_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let web_settings = WebSettings::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(web_settings))
    }

    /// Resolve the glossary document part of a WordprocessingML package, using
    /// the main document part's `glossaryDocument` relationship to find its
    /// part name. The glossary document part is optional; returns `Ok(None)` if
    /// no `glossaryDocument` relationship or part is present.
    fn resolve_glossary_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<GlossaryDocument>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_glossary = |r: &Relationship| {
            r.r#type() == GLOSSARY_RELATIONSHIP_TYPE
                || r.r#type() == GLOSSARY_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(glossary_rel) = rels.iter().find(|r| is_glossary(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(glossary_rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let glossary = GlossaryDocument::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(glossary))
    }

    /// Resolve the mail merge recipient data part of a WordprocessingML
    /// package, using the main document part's `mailMergeRecipientData`
    /// relationship to find its part name. The part is optional; returns
    /// `Ok(None)` if no `mailMergeRecipientData` relationship or part is
    /// present.
    fn resolve_mail_merge_recipient_data_part(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<Recipients>, PackageError> {
        let main_part_name = match Self::main_part_name(package) {
            Some(name) => name,
            None => return Ok(None),
        };
        let rels = match package.relationships_of(&main_part_name) {
            Some(rels) => rels,
            None => return Ok(None),
        };
        let is_mail_merge_recipient_data = |r: &Relationship| {
            r.r#type() == MAIL_MERGE_RECIPIENT_DATA_RELATIONSHIP_TYPE
                || r.r#type() == MAIL_MERGE_RECIPIENT_DATA_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(|r| is_mail_merge_recipient_data(r)) else {
            return Ok(None);
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Ok(None);
        };
        let xml = part.text()?;
        let recipients = Recipients::from_xml(xml, conformance).map_err(PackageError::from)?;
        Ok(Some(recipients))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The strict office-document relationship type is the canonical one.
    #[test]
    fn relationship_types_are_distinct() {
        assert_ne!(
            OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL
        );
        assert!(OFFICE_DOCUMENT_RELATIONSHIP_TYPE.starts_with("http://"));
    }

    #[test]
    fn text_document_round_trip_strict() {
        let base = URIString::parse("file:///w.docx").unwrap();
        let doc = WordprocessingML::text(ConformanceClass::Strict, "Hello, World.");
        let package = doc.to_package(&base).unwrap();

        // The main document part must be present through the officeDocument link.
        assert!(package.part(WORD_DOCUMENT_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_DOCUMENT_PART_NAME)
                == Some(WORDPROCESSINGML_MAIN_MEDIA_TYPE)
        );

        // Read it back via from_package.
        let doc2 = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.conformance(), ConformanceClass::Strict);
        let p = &doc2.document().body().paragraphs()[0];
        let r = &p.runs()[0];
        match &r.content()[0] {
            crate::ooxml::wordprocessingml::RunContent::Text(t) => {
                assert_eq!(t.content(), "Hello, World.")
            }
            other => panic!("expected Text, got {other:?}"),
        }
    }

    #[test]
    fn text_document_round_trip_transitional() {
        let base = URIString::parse("file:///w.docx").unwrap();
        let doc = WordprocessingML::text(ConformanceClass::Transitional, "Transitional");
        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_DOCUMENT_PART_NAME).is_some());

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        let p = &doc2.document().body().paragraphs()[0];
        let r = &p.runs()[0];
        match &r.content()[0] {
            crate::ooxml::wordprocessingml::RunContent::Text(t) => {
                assert_eq!(t.content(), "Transitional")
            }
            other => panic!("expected Text, got {other:?}"),
        }
    }

    #[test]
    fn missing_office_document_relationship_rejected() {
        use crate::opc::{ContentTypes, Package, Relationships};
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut package = Package::new(&base).unwrap();
        package.replace_content_types(ContentTypes::default());
        let mut root = Relationships::new(&base, "").unwrap();
        root.insert(
            Relationship::new(
                "rId1",
                "http://example.com/other",
                "word/document.xml",
                RelationshipMode::Internal,
            )
            .unwrap(),
        );
        package.replace_root_relationships(root);
        package.insert_part(Part::new(
            WORD_DOCUMENT_PART_NAME,
            Some(WORDPROCESSINGML_MAIN_MEDIA_TYPE),
            "<w:document/>",
        ));
        // The main document part exists, but is not named by an officeDocument
        // relationship, so it must not be found.
        assert!(WordprocessingML::from_package(&package, ConformanceClass::Strict).is_err());
    }

    #[test]
    fn styles_part_round_trip_strict() {
        use crate::ooxml::{ST_String, ST_StyleType, wordprocessingml::Style};

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        let mut s = Style::with_identity(ST_StyleType::Paragraph, "MyStyle");
        s.set_name(Some(ST_String::new("My Style")));
        doc.styles_mut().push_style(s);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_STYLES_PART_NAME).is_some());
        assert!(
            package.content_types().media_type_of(WORD_STYLES_PART_NAME)
                == Some(WORDPROCESSINGML_STYLES_MEDIA_TYPE)
        );

        let doc2 = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.styles().styles().len(), 1);
        assert_eq!(
            doc2.styles().style_by_id("MyStyle").unwrap().style_id(),
            Some("MyStyle")
        );
    }

    #[test]
    fn styles_part_round_trip_transitional() {
        use crate::ooxml::{ST_String, ST_StyleType, wordprocessingml::Style};

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Transitional);
        let mut s = Style::with_identity(ST_StyleType::Character, "Emphasis");
        s.set_name(Some(ST_String::new("Emphasis")));
        doc.styles_mut().push_style(s);

        let package = doc.to_package(&base).unwrap();
        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        assert_eq!(doc2.styles().styles().len(), 1);
        assert_eq!(doc2.styles().styles()[0].style_id(), Some("Emphasis"));
    }

    #[test]
    fn package_without_styles_part_reads_empty_styles() {
        use crate::opc::{ContentTypes, Package, Relationships};
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut package = Package::new(&base).unwrap();
        package.replace_content_types(ContentTypes::default());
        let mut root = Relationships::new(&base, "").unwrap();
        root.insert(
            Relationship::new(
                "rId1",
                OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
                WORD_DOCUMENT_PART_NAME,
                RelationshipMode::Internal,
            )
            .unwrap(),
        );
        package.replace_root_relationships(root);
        let doc_xml =
            crate::ooxml::wordprocessingml::Document::with_conformance(ConformanceClass::Strict)
                .to_xml();
        package.insert_part(Part::new(
            WORD_DOCUMENT_PART_NAME,
            Some(WORDPROCESSINGML_MAIN_MEDIA_TYPE),
            doc_xml,
        ));
        let doc = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc.styles().styles().len(), 0);
    }

    #[test]
    fn numbering_part_round_trip_strict() {
        use crate::ooxml::ST_DecimalNumber;

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        doc.numbering_mut().push_abstract_num(
            crate::ooxml::wordprocessingml::AbstractNum::with_id(
                ST_DecimalNumber::parse("1").unwrap(),
            ),
        );

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_NUMBERING_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_NUMBERING_PART_NAME)
                == Some(WORDPROCESSINGML_NUMBERING_MEDIA_TYPE)
        );

        let doc2 = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.numbering().abstract_nums().len(), 1);
        assert_eq!(
            doc2.numbering().abstract_nums()[0]
                .abstract_num_id()
                .map(|v| v.as_i64()),
            Some(1)
        );
    }

    #[test]
    fn numbering_part_round_trip_transitional() {
        use crate::ooxml::ST_DecimalNumber;

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Transitional);
        doc.numbering_mut().push_abstract_num(
            crate::ooxml::wordprocessingml::AbstractNum::with_id(
                ST_DecimalNumber::parse("2").unwrap(),
            ),
        );

        let package = doc.to_package(&base).unwrap();
        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        assert_eq!(doc2.numbering().abstract_nums().len(), 1);
    }

    #[test]
    fn package_without_numbering_part_reads_empty_numbering() {
        use crate::opc::{ContentTypes, Package, Relationships};
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut package = Package::new(&base).unwrap();
        package.replace_content_types(ContentTypes::default());
        let mut root = Relationships::new(&base, "").unwrap();
        root.insert(
            Relationship::new(
                "rId1",
                OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
                WORD_DOCUMENT_PART_NAME,
                RelationshipMode::Internal,
            )
            .unwrap(),
        );
        package.replace_root_relationships(root);
        let doc_xml =
            crate::ooxml::wordprocessingml::Document::with_conformance(ConformanceClass::Strict)
                .to_xml();
        package.insert_part(Part::new(
            WORD_DOCUMENT_PART_NAME,
            Some(WORDPROCESSINGML_MAIN_MEDIA_TYPE),
            doc_xml,
        ));
        let doc = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc.numbering().abstract_nums().len(), 0);
    }

    #[test]
    fn footnotes_part_round_trip_strict() {
        use crate::ooxml::ST_DecimalNumber;

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        doc.footnotes_mut()
            .push_note(crate::ooxml::wordprocessingml::FootnoteEndnote::with_id(
                ST_DecimalNumber::parse("1").unwrap(),
                vec![],
            ));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_FOOTNOTES_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_FOOTNOTES_PART_NAME)
                == Some(WORDPROCESSINGML_FOOTNOTES_MEDIA_TYPE)
        );

        let doc2 = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.footnotes().notes().len(), 1);
        assert_eq!(
            doc2.footnotes()
                .note_by_id(1)
                .unwrap()
                .id()
                .map(|v| v.as_i64()),
            Some(1)
        );
    }

    #[test]
    fn endnotes_part_round_trip_strict() {
        use crate::ooxml::ST_DecimalNumber;

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        doc.endnotes_mut()
            .push_note(crate::ooxml::wordprocessingml::FootnoteEndnote::with_id(
                ST_DecimalNumber::parse("42").unwrap(),
                vec![],
            ));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_ENDNOTES_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_ENDNOTES_PART_NAME)
                == Some(WORDPROCESSINGML_ENDNOTES_MEDIA_TYPE)
        );

        let doc2 = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.endnotes().notes().len(), 1);
        assert_eq!(
            doc2.endnotes()
                .note_by_id(42)
                .unwrap()
                .id()
                .map(|v| v.as_i64()),
            Some(42)
        );
    }

    #[test]
    fn footnotes_part_round_trip_transitional() {
        use crate::ooxml::ST_DecimalNumber;

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Transitional);
        doc.footnotes_mut()
            .push_note(crate::ooxml::wordprocessingml::FootnoteEndnote::with_id(
                ST_DecimalNumber::parse("1").unwrap(),
                vec![],
            ));
        doc.endnotes_mut()
            .push_note(crate::ooxml::wordprocessingml::FootnoteEndnote::with_id(
                ST_DecimalNumber::parse("1").unwrap(),
                vec![],
            ));

        let package = doc.to_package(&base).unwrap();
        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        assert_eq!(doc2.footnotes().notes().len(), 1);
        assert_eq!(doc2.endnotes().notes().len(), 1);
    }

    #[test]
    fn package_without_footnotes_part_reads_empty_footnotes() {
        use crate::opc::{ContentTypes, Package, Relationships};
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut package = Package::new(&base).unwrap();
        package.replace_content_types(ContentTypes::default());
        let mut root = Relationships::new(&base, "").unwrap();
        root.insert(
            Relationship::new(
                "rId1",
                OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
                WORD_DOCUMENT_PART_NAME,
                RelationshipMode::Internal,
            )
            .unwrap(),
        );
        package.replace_root_relationships(root);
        let doc_xml =
            crate::ooxml::wordprocessingml::Document::with_conformance(ConformanceClass::Strict)
                .to_xml();
        package.insert_part(Part::new(
            WORD_DOCUMENT_PART_NAME,
            Some(WORDPROCESSINGML_MAIN_MEDIA_TYPE),
            doc_xml,
        ));
        let doc = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc.footnotes().notes().len(), 0);
        assert_eq!(doc.endnotes().notes().len(), 0);
    }

    #[test]
    fn settings_part_round_trip_strict() {
        use crate::ooxml::ST_String;

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        doc.settings_mut().set_hide_grammatical_errors(Some(true));
        let mut doc_var = crate::ooxml::DocVar::new();
        doc_var.set_name(Some(ST_String::new("MyVar")));
        doc_var.set_val(Some(ST_String::new("MyValue")));
        doc.settings_mut().push_doc_vars(doc_var);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_SETTINGS_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_SETTINGS_PART_NAME)
                == Some(WORDPROCESSINGML_SETTINGS_MEDIA_TYPE)
        );

        let doc2 = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.settings().hide_grammatical_errors(), Some(true));
        assert_eq!(doc2.settings().doc_vars().len(), 1);
        assert_eq!(
            doc2.settings().doc_vars()[0].name().map(|s| s.format()),
            Some("MyVar")
        );
        assert_eq!(
            doc2.settings().doc_vars()[0].val().map(|s| s.format()),
            Some("MyValue")
        );
    }

    #[test]
    fn settings_part_round_trip_transitional() {
        use crate::ooxml::ST_View;

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Transitional);
        doc.settings_mut().set_view(Some(ST_View::Normal));

        let package = doc.to_package(&base).unwrap();
        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        assert_eq!(doc2.settings().view(), Some(&ST_View::Normal));
    }

    #[test]
    fn comments_part_round_trip_strict() {
        use crate::ooxml::wordprocessingml::Comment;

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        let mut c = Comment::with_id(
            crate::ooxml::ST_DecimalNumber::parse("1").unwrap(),
            crate::ooxml::ST_String::new("Alice"),
            vec![],
        );
        c.set_initials(Some(crate::ooxml::ST_String::new("A")));
        doc.comments_mut().push_comment(c);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_COMMENTS_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_COMMENTS_PART_NAME)
                == Some(WORDPROCESSINGML_COMMENTS_MEDIA_TYPE)
        );

        let doc2 = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.comments().comments().len(), 1);
        assert_eq!(
            doc2.comments()
                .comment_by_id(1)
                .unwrap()
                .id()
                .map(|v| v.as_i64()),
            Some(1)
        );
        assert_eq!(
            doc2.comments()
                .comment_by_id(1)
                .unwrap()
                .author()
                .map(|a| a.format()),
            Some("Alice")
        );
        assert_eq!(
            doc2.comments()
                .comment_by_id(1)
                .unwrap()
                .initials()
                .map(|i| i.format()),
            Some("A")
        );
    }

    #[test]
    fn comments_part_round_trip_transitional() {
        use crate::ooxml::wordprocessingml::Comment;

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Transitional);
        let c = Comment::with_id(
            crate::ooxml::ST_DecimalNumber::parse("2").unwrap(),
            crate::ooxml::ST_String::new("Bob"),
            vec![],
        );
        doc.comments_mut().push_comment(c);

        let package = doc.to_package(&base).unwrap();
        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        assert_eq!(doc2.comments().comments().len(), 1);
        assert_eq!(
            doc2.comments()
                .comment_by_id(2)
                .unwrap()
                .author()
                .map(|a| a.format()),
            Some("Bob")
        );
    }

    #[test]
    fn package_without_comments_part_reads_empty_comments() {
        use crate::opc::{ContentTypes, Package, Relationships};
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut package = Package::new(&base).unwrap();
        package.replace_content_types(ContentTypes::default());
        let mut root = Relationships::new(&base, "").unwrap();
        root.insert(
            Relationship::new(
                "rId1",
                OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
                WORD_DOCUMENT_PART_NAME,
                RelationshipMode::Internal,
            )
            .unwrap(),
        );
        package.replace_root_relationships(root);
        let doc_xml =
            crate::ooxml::wordprocessingml::Document::with_conformance(ConformanceClass::Strict)
                .to_xml();
        package.insert_part(Part::new(
            WORD_DOCUMENT_PART_NAME,
            Some(WORDPROCESSINGML_MAIN_MEDIA_TYPE),
            doc_xml,
        ));
        let doc = WordprocessingML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc.comments().comments().len(), 0);
    }

    #[test]
    fn header_part_round_trip_strict() {
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        doc.header_mut()
            .push_paragraph(crate::ooxml::wordprocessingml::Paragraph::text(
                "Header text",
            ));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_HEADER_PART_NAME).is_some());
        assert!(
            package.content_types().media_type_of(WORD_HEADER_PART_NAME)
                == Some(WORDPROCESSINGML_HEADER_MEDIA_TYPE)
        );

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Strict)
        })
        .unwrap();
        assert_eq!(doc2.header().blocks().len(), 1);
    }

    #[test]
    fn footer_part_round_trip_strict() {
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        doc.footer_mut()
            .push_paragraph(crate::ooxml::wordprocessingml::Paragraph::text(
                "Footer text",
            ));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_FOOTER_PART_NAME).is_some());
        assert!(
            package.content_types().media_type_of(WORD_FOOTER_PART_NAME)
                == Some(WORDPROCESSINGML_FOOTER_MEDIA_TYPE)
        );

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Strict)
        })
        .unwrap();
        assert_eq!(doc2.footer().blocks().len(), 1);
    }

    #[test]
    fn header_footer_round_trip_transitional() {
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Transitional);
        doc.header_mut()
            .push_paragraph(crate::ooxml::wordprocessingml::Paragraph::text("H"));
        doc.footer_mut()
            .push_paragraph(crate::ooxml::wordprocessingml::Paragraph::text("F"));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_HEADER_PART_NAME).is_some());
        assert!(package.part(WORD_FOOTER_PART_NAME).is_some());

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        assert_eq!(doc2.header().blocks().len(), 1);
        assert_eq!(doc2.footer().blocks().len(), 1);
    }

    #[test]
    fn font_table_round_trip_strict() {
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        let mut font =
            crate::ooxml::wordprocessingml::Font::with_name(crate::ooxml::ST_String::new("Arial"));
        font.set_pitch(Some(crate::ooxml::ST_Pitch::parse("variable").unwrap()));
        font.set_family(Some(crate::ooxml::ST_FontFamily::parse("swiss").unwrap()));
        doc.font_table_mut().push_font(font);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_FONT_TABLE_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_FONT_TABLE_PART_NAME)
                == Some(WORDPROCESSINGML_FONT_TABLE_MEDIA_TYPE)
        );

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Strict)
        })
        .unwrap();
        assert_eq!(doc2.font_table().fonts().len(), 1);
        let f = doc2.font_table().font_by_name("Arial").unwrap();
        assert_eq!(
            f.pitch(),
            Some(crate::ooxml::ST_Pitch::parse("variable").unwrap())
        );
        assert_eq!(
            f.family(),
            Some(crate::ooxml::ST_FontFamily::parse("swiss").unwrap())
        );
    }

    #[test]
    fn font_table_round_trip_transitional() {
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Transitional);
        let mut font = crate::ooxml::wordprocessingml::Font::with_name(
            crate::ooxml::ST_String::new("Times New Roman"),
        );
        let mut sig = crate::ooxml::wordprocessingml::FontSig::new();
        sig.set_usb0(crate::ooxml::ST_LongHexNumber::parse("00000001").unwrap());
        font.set_sig(Some(sig));
        doc.font_table_mut().push_font(font);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_FONT_TABLE_PART_NAME).is_some());

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        assert_eq!(doc2.font_table().fonts().len(), 1);
        let f = doc2.font_table().font_by_name("Times New Roman").unwrap();
        assert_eq!(f.sig().unwrap().usb0().to_string(), "00000001");
    }

    #[test]
    fn web_settings_round_trip_strict() {
        use crate::ooxml::{
            ST_DecimalNumber, ST_FrameLayout, ST_FrameScrollbar, ST_HexColor, ST_OnOff,
            ST_PixelsMeasure, ST_String, ST_TargetScreenSz,
            wordprocessingml::{Div, Divs, Frame, Frameset, FramesetSplitbar, OptimizeForBrowser},
        };

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        let mut frame = Frame::new();
        frame.set_sz(Some(ST_String::new("100")));
        frame.set_name(Some(ST_String::new("leftFrame")));
        frame.set_title(Some(ST_String::new("Left")));
        frame.set_mar_w(Some(ST_PixelsMeasure::from(10_u64)));
        frame.set_mar_h(Some(ST_PixelsMeasure::from(20_u64)));
        frame.set_scrollbar(Some(ST_FrameScrollbar::Off));
        frame.set_no_resize_allowed(Some(ST_OnOff::parse("1").unwrap()));
        frame.set_linked_to_file(Some(ST_OnOff::parse("0").unwrap()));

        let mut splitbar = FramesetSplitbar::new();
        splitbar.set_w(Some(crate::ooxml::ST_TwipsMeasure::twips(8_u64)));
        splitbar.set_color(Some(ST_HexColor::parse("FF0000").unwrap()));
        splitbar.set_no_border(Some(ST_OnOff::parse("1").unwrap()));
        splitbar.set_flat_borders(Some(ST_OnOff::parse("0").unwrap()));

        let mut frameset = Frameset::new();
        frameset.set_sz(Some(ST_String::new("100%")));
        frameset.set_frameset_splitbar(Some(splitbar));
        frameset.set_frame_layout(Some(ST_FrameLayout::Cols));
        frameset.set_title(Some(ST_String::new("main")));
        frameset.push_frame(frame);

        let mut div = Div::new(
            ST_DecimalNumber::parse("1").unwrap(),
            crate::ooxml::ST_SignedTwipsMeasure::twips(10_i64),
            crate::ooxml::ST_SignedTwipsMeasure::twips(-10_i64),
            crate::ooxml::ST_SignedTwipsMeasure::twips(0_i64),
            crate::ooxml::ST_SignedTwipsMeasure::twips(5_i64),
        );
        div.set_block_quote(Some(ST_OnOff::parse("1").unwrap()));
        let mut divs = Divs::new();
        divs.push_div(div);

        let mut optimize = OptimizeForBrowser::new(true);
        optimize.set_target(Some(ST_String::new("IE4")));

        let ws = doc.web_settings_mut();
        ws.set_frameset(Some(frameset));
        ws.set_divs(Some(divs));
        ws.set_encoding(Some(ST_String::new("UTF-8")));
        ws.set_optimize_for_browser(Some(optimize));
        ws.set_allow_png(Some(ST_OnOff::parse("1").unwrap()));
        ws.set_do_not_rely_on_css(Some(ST_OnOff::parse("0").unwrap()));
        ws.set_do_not_save_as_single_file(Some(ST_OnOff::parse("1").unwrap()));
        ws.set_do_not_organize_in_folder(Some(ST_OnOff::parse("0").unwrap()));
        ws.set_do_not_use_long_file_names(Some(ST_OnOff::parse("1").unwrap()));
        ws.set_pixels_per_inch(Some(ST_DecimalNumber::parse("96").unwrap()));
        ws.set_target_screen_sz(Some(ST_TargetScreenSz::parse("1024x768").unwrap()));
        ws.set_save_smart_tags_as_xml(Some(ST_OnOff::parse("0").unwrap()));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_WEB_SETTINGS_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_WEB_SETTINGS_PART_NAME)
                == Some(WORDPROCESSINGML_WEB_SETTINGS_MEDIA_TYPE)
        );

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Strict)
        })
        .unwrap();
        let ws = doc2.web_settings();
        let fs = ws.frameset().expect("frameset must round-trip");
        assert_eq!(fs.sz().map(|v| v.format()), Some("100%"));
        assert_eq!(fs.frame_layout(), Some(ST_FrameLayout::Cols));
        assert_eq!(fs.title().map(|v| v.format()), Some("main"));
        assert_eq!(fs.frames().len(), 1);
        assert_eq!(fs.frames()[0].sz().map(|v| v.format()), Some("100"));
        assert_eq!(fs.frames()[0].name().map(|v| v.format()), Some("leftFrame"));
        assert_eq!(fs.frames()[0].mar_w().map(|v| v.as_u64()), Some(10_u64));
        assert_eq!(fs.frames()[0].scrollbar(), Some(ST_FrameScrollbar::Off));
        let sb = fs.frameset_splitbar().expect("splitbar must round-trip");
        assert_eq!(sb.w().map(String::from).as_deref(), Some("8"));
        assert_eq!(sb.color().map(|v| v.format()), Some("FF0000"));
        assert_eq!(sb.no_border().map(|v| v.as_bool()), Some(true));
        assert_eq!(sb.flat_borders().map(|v| v.as_bool()), Some(false));

        let divs = ws.divs().expect("divs must round-trip");
        assert_eq!(divs.divisions().len(), 1);
        let d = &divs.divisions()[0];
        assert_eq!(d.id().as_i64(), 1);
        assert_eq!(d.block_quote().map(|v| v.as_bool()), Some(true));
        assert_eq!(d.mar_left().format(), "10");
        assert_eq!(d.mar_right().format(), "-10");
        assert_eq!(d.mar_top().format(), "0");
        assert_eq!(d.mar_bottom().format(), "5");

        assert_eq!(ws.encoding().map(|v| v.format()), Some("UTF-8"));
        assert_eq!(
            ws.optimize_for_browser().map(|v| v.val().as_bool()),
            Some(true)
        );
        assert_eq!(
            ws.optimize_for_browser()
                .and_then(|v| v.target())
                .map(|v| v.format()),
            Some("IE4")
        );
        assert_eq!(ws.allow_png().map(|v| v.as_bool()), Some(true));
        assert_eq!(ws.do_not_rely_on_css().map(|v| v.as_bool()), Some(false));
        assert_eq!(
            ws.do_not_save_as_single_file().map(|v| v.as_bool()),
            Some(true)
        );
        assert_eq!(
            ws.do_not_organize_in_folder().map(|v| v.as_bool()),
            Some(false)
        );
        assert_eq!(
            ws.do_not_use_long_file_names().map(|v| v.as_bool()),
            Some(true)
        );
        assert_eq!(ws.pixels_per_inch().map(|v| v.as_i64()), Some(96_i64));
        assert_eq!(ws.target_screen_sz().map(|v| v.format()), Some("1024x768"));
        assert_eq!(
            ws.save_smart_tags_as_xml().map(|v| v.as_bool()),
            Some(false)
        );
    }

    #[test]
    fn web_settings_round_trip_transitional() {
        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Transitional);
        doc.web_settings_mut()
            .set_rely_on_vml(Some(crate::ooxml::ST_OnOff::parse("1").unwrap()));
        doc.web_settings_mut()
            .set_allow_png(Some(crate::ooxml::ST_OnOff::parse("0").unwrap()));
        doc.web_settings_mut()
            .set_pixels_per_inch(Some(crate::ooxml::ST_DecimalNumber::parse("150").unwrap()));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_WEB_SETTINGS_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_WEB_SETTINGS_PART_NAME)
                == Some(WORDPROCESSINGML_WEB_SETTINGS_MEDIA_TYPE)
        );

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        assert_eq!(
            doc2.web_settings().rely_on_vml().map(|v| v.as_bool()),
            Some(true)
        );
        assert_eq!(
            doc2.web_settings().allow_png().map(|v| v.as_bool()),
            Some(false)
        );
        assert_eq!(
            doc2.web_settings().pixels_per_inch().map(|v| v.as_i64()),
            Some(150_i64)
        );
    }

    #[test]
    fn glossary_document_round_trip_strict() {
        use crate::ooxml::wordprocessingml::{DocPart, DocPartName, DocPartPr, DocParts};

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        let mut dp = DocPart::new();
        let mut pr = DocPartPr::new();
        pr.set_name(Some(DocPartName::new(crate::ooxml::ST_String::new(
            "TestDocPart",
        ))));
        dp.set_doc_part_pr(Some(pr));
        doc.glossary_mut().set_doc_parts({
            let mut dps = DocParts::new();
            dps.push_doc_part(dp);
            Some(dps)
        });

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_GLOSSARY_DOCUMENT_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(WORD_GLOSSARY_DOCUMENT_PART_NAME)
                == Some(WORDPROCESSINGML_GLOSSARY_MEDIA_TYPE)
        );

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Strict)
        })
        .unwrap();
        assert!(doc2.glossary().doc_parts().is_some());
        assert_eq!(doc2.glossary().doc_parts().unwrap().doc_parts().len(), 1);
    }

    #[test]
    fn glossary_document_round_trip_transitional() {
        use crate::ooxml::wordprocessingml::{DocPart, DocPartName, DocPartPr, DocParts};

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Transitional);
        let mut dp = DocPart::new();
        let mut pr = DocPartPr::new();
        pr.set_name(Some(DocPartName::new(crate::ooxml::ST_String::new(
            "TransitionalDocPart",
        ))));
        dp.set_doc_part_pr(Some(pr));
        doc.glossary_mut().set_doc_parts({
            let mut dps = DocParts::new();
            dps.push_doc_part(dp);
            Some(dps)
        });

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(WORD_GLOSSARY_DOCUMENT_PART_NAME).is_some());

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Transitional)
        })
        .unwrap();
        assert!(doc2.glossary().doc_parts().is_some());
        assert_eq!(doc2.glossary().doc_parts().unwrap().doc_parts().len(), 1);
    }

    #[test]
    fn mail_merge_recipient_data_round_trip_strict() {
        use crate::ooxml::wordprocessingml::RecipientData;

        let base = URIString::parse("file:///w.docx").unwrap();
        let mut doc = WordprocessingML::new(ConformanceClass::Strict);
        let mut rd = RecipientData::new();
        rd.set_active(Some(crate::ooxml::ST_OnOff::parse("1").unwrap()));
        rd.set_column(Some(crate::ooxml::ST_DecimalNumber::parse("5").unwrap()));
        rd.set_unique_tag(Some("YWJjMTIz"));
        doc.mail_merge_recipient_data_mut().push_recipient_data(rd);

        let package = doc.to_package(&base).unwrap();
        assert!(
            package
                .part(WORD_MAIL_MERGE_RECIPIENT_DATA_PART_NAME)
                .is_some()
        );
        assert!(
            package
                .content_types()
                .media_type_of(WORD_MAIL_MERGE_RECIPIENT_DATA_PART_NAME)
                == Some(WORDPROCESSINGML_MAIL_MERGE_RECIPIENT_DATA_MEDIA_TYPE)
        );

        let doc2 = crate::ooxml::with_large_stack(move || {
            WordprocessingML::from_package(&package, ConformanceClass::Strict)
        })
        .unwrap();
        assert_eq!(doc2.mail_merge_recipient_data().recipient_data().len(), 1);
        assert_eq!(
            doc2.mail_merge_recipient_data().recipient_data()[0].active(),
            Some(true)
        );
        assert_eq!(
            doc2.mail_merge_recipient_data().recipient_data()[0]
                .column()
                .map(|v| v.as_i64()),
            Some(5)
        );
        assert_eq!(
            doc2.mail_merge_recipient_data().recipient_data()[0].unique_tag(),
            Some("YWJjMTIz")
        );
    }
}
