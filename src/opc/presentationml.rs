//! PresentationML (a PowerPoint presentation, the `.pptx` family) part support.
//!
//! This bridges the OPC [`Package`](super::Package) to the PresentationML
//! presentation model in [`crate::ooxml::presentationml`]. A PresentationML
//! presentation is stored in the package as:
//!
//! - the presentation part `ppt/presentation.xml`, whose media type is the
//!   well-known `application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml`;
//! - a relationship of type
//!   `http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument`
//!   (strict) or
//!   `http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument`
//!   (transitional) from the package to that part;
//! - one slide part per entry of the presentation's slide ID list
//!   (`p:sldIdLst`), written as `ppt/slides/slide{n}.xml`, whose media type
//!   is `application/vnd.openxmlformats-officedocument.presentationml.slide+xml`,
//!   referenced from the presentation part through the `slide` relationship
//!   type;
//! - optionally, notes master parts `ppt/notesMasters/notesMaster{n}.xml`
//!   (`application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml`),
//!   notes slide parts `ppt/notesSlides/notesSlide{n}.xml`
//!   (`application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml`),
//!   handout master parts `ppt/handoutMasters/handoutMaster{n}.xml`
//!   (`application/vnd.openxmlformats-officedocument.presentationml.handoutMaster+xml`),
//!   a view properties part `docProps/viewProps1.xml`
//!   (`application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml`),
//!   and a presentation properties part `docProps/presProps1.xml`
//!   (`application/vnd.openxmlformats-officedocument.presentationml.presProps+xml`),
//!   each referenced from the presentation part through its relationship type;
//! - optionally, a comments part `comments/comment1.xml`
//!   (`application/vnd.openxmlformats-officedocument.presentationml.comments+xml`),
//!   a comment authors part `commentAuthors/authors1.xml`
//!   (`application/vnd.openxmlformats-officedocument.presentationml.commentAuthors+xml`),
//!   a user-defined tags part `tags/tag1.xml`
//!   (`application/vnd.openxmlformats-officedocument.presentationml.tags+xml`),
//!   and a slide synchronization data part `slideSyncData/slideSyncData1.xml`
//!   (`application/vnd.openxmlformats-officedocument.presentationml.slideSyncData+xml`),
//!   each referenced from the presentation part through its relationship type;
//! - optionally, a DrawingML theme part `ppt/theme/theme1.xml`, referenced
//!   from the presentation part through the `theme` relationship type.
//!
//! [`PresentationML::from_package`] resolves the presentation part through the
//! `officeDocument` relationship, validates it against the correct schema for
//! the conformance class, and maps it to the model. [`PresentationML::to_package`]
//! performs the inverse.
//!
//! # Reference
//! - ISO/IEC 29500-2:2021 (Open Packaging Conventions)
//! - ISO/IEC 29500-1:2021, Clause 19 (PresentationML)

use anyxml::uri::URIString;

use crate::ooxml::ConformanceClass;
use crate::ooxml::presentationml::{
    CommentAuthors, Comments, HandoutMaster, NotesMaster, NotesSlide, PresProps, Presentation,
    Slide, SlideLayout, SlideMaster, SlideSyncData, UserDefinedTags, ViewProps,
};
use crate::ooxml::theme::{Theme, ThemeOverride};
use crate::opc::{
    content_types::ContentTypes,
    error::PackageError,
    part::Part,
    relationships::{Relationship, RelationshipMode, Relationships},
};

/// The presentation part name of a PresentationML package.
pub const PRESENTATION_PART_NAME: &str = "ppt/presentation.xml";

/// The media type of a PresentationML presentation part.
pub const PRESENTATION_MAIN_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";

/// The media type of a PresentationML slide part.
pub const SLIDE_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.slide+xml";

/// The media type of a PresentationML slide layout part.
pub const SLIDE_LAYOUT_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml";

/// The media type of a PresentationML slide master part.
pub const SLIDE_MASTER_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml";

/// The office-document relationship type that names the presentation part
/// (strict).
pub const OFFICE_DOCUMENT_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument";

/// The office-document relationship type that names the presentation part
/// (transitional).
pub const OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

/// The slide relationship type that names a slide part (strict).
pub const SLIDE_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/slide";

/// The slide relationship type that names a slide part (transitional).
pub const SLIDE_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide";

/// The slide layout relationship type that names a slide layout part (strict).
pub const SLIDE_LAYOUT_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/slideLayout";

/// The slide layout relationship type that names a slide layout part
/// (transitional).
pub const SLIDE_LAYOUT_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout";

/// The slide master relationship type that names a slide master part (strict).
pub const SLIDE_MASTER_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/slideMaster";

/// The slide master relationship type that names a slide master part
/// (transitional).
pub const SLIDE_MASTER_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster";

/// The media type of a PresentationML notes master part.
pub const NOTES_MASTER_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml";

/// The media type of a PresentationML notes slide part.
pub const NOTES_SLIDE_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml";

/// The notes master relationship type that names a notes master part (strict).
pub const NOTES_MASTER_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/notesMaster";

/// The notes master relationship type that names a notes master part
/// (transitional).
pub const NOTES_MASTER_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster";

/// The notes slide relationship type that names a notes slide part (strict).
pub const NOTES_SLIDE_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/notesSlide";

/// The notes slide relationship type that names a notes slide part
/// (transitional).
pub const NOTES_SLIDE_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide";

/// The media type of a PresentationML handout master part.
pub const HANDOUT_MASTER_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.handoutMaster+xml";

/// The handout master relationship type that names a handout master part
/// (strict).
pub const HANDOUT_MASTER_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/handoutMaster";

/// The handout master relationship type that names a handout master part
/// (transitional).
pub const HANDOUT_MASTER_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/handoutMaster";

/// The media type of a PresentationML view properties part.
pub const VIEW_PROPS_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml";

/// The view properties relationship type that names a view properties part
/// (strict).
pub const VIEW_PROPS_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/viewProps";

/// The view properties relationship type that names a view properties part
/// (transitional).
pub const VIEW_PROPS_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/viewProps";

/// The media type of a PresentationML presentation properties part.
pub const PRES_PROPS_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.presProps+xml";

/// The presentation properties relationship type that names a presentation
/// properties part (strict).
pub const PRES_PROPS_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/presProps";

/// The presentation properties relationship type that names a presentation
/// properties part (transitional).
pub const PRES_PROPS_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps";

/// The comments relationship type that names a comments part (strict).
pub const COMMENTS_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/comments";

/// The comments relationship type that names a comments part (transitional).
pub const COMMENTS_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments";

/// The comment authors relationship type that names a comment authors part
/// (strict).
pub const COMMENT_AUTHORS_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/commentAuthors";

/// The comment authors relationship type that names a comment authors part
/// (transitional).
pub const COMMENT_AUTHORS_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/commentAuthors";

/// The tags relationship type that names a user-defined tags part (strict).
pub const TAGS_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/tags";

/// The tags relationship type that names a user-defined tags part
/// (transitional).
pub const TAGS_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tags";

/// The slide synchronization data relationship type that names a slide sync
/// data part (strict).
pub const SLIDE_SYNC_DATA_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/slideSyncData";

/// The slide synchronization data relationship type that names a slide sync
/// data part (transitional).
pub const SLIDE_SYNC_DATA_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideSyncData";

/// The media type of a PresentationML comments part.
pub const COMMENTS_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.comments+xml";

/// The media type of a PresentationML comment authors part.
pub const COMMENT_AUTHORS_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.commentAuthors+xml";

/// The media type of a PresentationML user-defined tags part.
pub const TAGS_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.tags+xml";

/// The media type of a PresentationML slide synchronization data part.
pub const SLIDE_SYNC_DATA_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.slideSyncData+xml";

/// The part name of the DrawingML theme of a PresentationML package.
pub const THEME_PART_NAME: &str = "ppt/theme/theme1.xml";

/// The media type of a DrawingML theme part.
pub const THEME_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.drawingml.theme+xml";

/// The theme relationship type that names the theme part (strict).
pub const THEME_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/theme";

/// The theme relationship type that names the theme part (transitional).
pub const THEME_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";

/// The media type of a DrawingML theme override part.
pub const THEME_OVERRIDE_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.themeOverride+xml";

/// The theme override relationship type that names a theme override part
/// (strict).
pub const THEME_OVERRIDE_RELATIONSHIP_TYPE: &str =
    "http://purl.oclc.org/ooxml/officeDocument/relationships/themeOverride";

/// The theme override relationship type that names a theme override part
/// (transitional).
pub const THEME_OVERRIDE_RELATIONSHIP_TYPE_TRANSITIONAL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/themeOverride";

/// An Office Open XML PresentationML presentation (a PowerPoint presentation).
///
/// Hold one to build, read, and write PresentationML content from and to an
/// OPC package. The presentation part carries the slide ID list; the slide
/// parts are written alongside it and resolved back through the presentation
/// part's relationships.
#[derive(Debug)]
pub struct PresentationML {
    presentation: Presentation,
    conformance: ConformanceClass,
    slides: Vec<Slide>,
    slide_masters: Vec<SlideMaster>,
    slide_layouts: Vec<SlideLayout>,
    notes_masters: Vec<NotesMaster>,
    notes_slides: Vec<NotesSlide>,
    handout_masters: Vec<HandoutMaster>,
    view_props: Option<ViewProps>,
    pres_props: Option<PresProps>,
    comments: Option<Comments>,
    comment_authors: Option<CommentAuthors>,
    tags: Option<UserDefinedTags>,
    slide_sync_data: Option<SlideSyncData>,
    theme: Theme,
    theme_overrides: Vec<ThemeOverride>,
}

impl PresentationML {
    /// Create a new, empty presentation with the given conformance class.
    pub fn new(conformance: ConformanceClass) -> Self {
        Self {
            presentation: Presentation::with_conformance(conformance),
            conformance,
            slides: Vec::new(),
            slide_masters: Vec::new(),
            slide_layouts: Vec::new(),
            notes_masters: Vec::new(),
            notes_slides: Vec::new(),
            handout_masters: Vec::new(),
            view_props: None,
            pres_props: None,
            comments: None,
            comment_authors: None,
            tags: None,
            slide_sync_data: None,
            theme: Theme::with_conformance(conformance),
            theme_overrides: Vec::new(),
        }
    }

    /// The conformance class.
    pub fn conformance(&self) -> ConformanceClass {
        self.conformance
    }

    /// The underlying PresentationML presentation model.
    pub fn presentation(&self) -> &Presentation {
        &self.presentation
    }

    /// The underlying PresentationML presentation model, mutably.
    pub fn presentation_mut(&mut self) -> &mut Presentation {
        &mut self.presentation
    }

    /// The slide models, one per entry of the presentation's slide ID list.
    pub fn slides(&self) -> &[Slide] {
        &self.slides
    }

    /// The slide at `index`, if present.
    pub fn slide(&self, index: usize) -> Option<&Slide> {
        self.slides.get(index)
    }

    /// The slide at `index`, mutably.
    pub fn slide_mut(&mut self, index: usize) -> Option<&mut Slide> {
        self.slides.get_mut(index)
    }

    /// The slide master models, one per entry of the presentation's slide
    /// master ID list.
    pub fn slide_masters(&self) -> &[SlideMaster] {
        &self.slide_masters
    }

    /// The slide master at `index`, if present.
    pub fn slide_master(&self, index: usize) -> Option<&SlideMaster> {
        self.slide_masters.get(index)
    }

    /// The slide master at `index`, mutably.
    pub fn slide_master_mut(&mut self, index: usize) -> Option<&mut SlideMaster> {
        self.slide_masters.get_mut(index)
    }

    /// Append a slide master to the presentation and record its
    /// `p:sldMasterIdLst` entry. Returns the index of the new slide master.
    pub fn push_slide_master(&mut self, master: SlideMaster) -> usize {
        use crate::ooxml::presentationml::PresentationIdEntry;
        use crate::ooxml::shared_types::ST_RelationshipId;

        let index = self.slide_masters.len();
        let sld_master_id: u64 = 2147483648 + index as u64;
        let r_id = format!("rId{}", index + 2);
        let entry = PresentationIdEntry::new_sld_master_id(
            Some(sld_master_id),
            ST_RelationshipId::new(r_id),
        );
        if self.presentation.sld_master_id_lst().is_none() {
            self.presentation.set_sld_master_id_lst(Some(
                crate::ooxml::presentationml::PresentationIdList::new(),
            ));
        }
        self.presentation.sld_master_id_lst_mut().push(entry);
        self.slide_masters.push(master);
        index
    }

    /// The slide layout models, one per entry of the slide master's layout ID
    /// list.
    pub fn slide_layouts(&self) -> &[SlideLayout] {
        &self.slide_layouts
    }

    /// The slide layout at `index`, if present.
    pub fn slide_layout(&self, index: usize) -> Option<&SlideLayout> {
        self.slide_layouts.get(index)
    }

    /// The slide layout at `index`, mutably.
    pub fn slide_layout_mut(&mut self, index: usize) -> Option<&mut SlideLayout> {
        self.slide_layouts.get_mut(index)
    }

    /// Append a slide layout to the presentation and record its
    /// `p:sldLayoutIdLst` entry on the first slide master. Returns the index
    /// of the new slide layout.
    pub fn push_slide_layout(&mut self, layout: SlideLayout) -> usize {
        use crate::ooxml::presentationml::PresentationIdEntry;
        use crate::ooxml::shared_types::ST_RelationshipId;

        let index = self.slide_layouts.len();
        let sld_layout_id: u64 = 2147483648 + index as u64;
        let r_id = format!("rId{}", index + 2);
        let entry = PresentationIdEntry::new_sld_layout_id(
            Some(sld_layout_id),
            ST_RelationshipId::new(r_id),
        );
        if self.slide_masters.is_empty() {
            self.push_slide_master(SlideMaster::with_conformance(self.conformance));
        }
        if let Some(master) = self.slide_masters.first_mut() {
            if master.sld_layout_id_lst().is_none() {
                master.set_sld_layout_id_lst(Some(
                    crate::ooxml::presentationml::PresentationIdList::new(),
                ));
            }
            master.sld_layout_id_lst_mut().push(entry);
        }
        self.slide_layouts.push(layout);
        index
    }

    /// Append a slide to the presentation and record its `p:sldIdLst` entry.
    /// Returns the index of the new slide.
    pub fn push_slide(&mut self, slide: Slide) -> usize {
        use crate::ooxml::presentationml::PresentationIdEntry;
        use crate::ooxml::shared_types::ST_RelationshipId;

        let index = self.slides.len();
        let sld_id: u64 = 256 + index as u64;
        let r_id = format!("rId{}", index + 2);
        let entry = PresentationIdEntry::new(Some(sld_id), ST_RelationshipId::new(r_id));
        if self.presentation.sld_id_lst().is_none() {
            self.presentation
                .set_sld_id_lst(Some(crate::ooxml::presentationml::PresentationIdList::new()));
        }
        self.presentation.sld_id_lst_mut().push(entry);
        self.slides.push(slide);
        index
    }

    /// The notes master models, one per entry of the presentation's notes
    /// master ID list.
    pub fn notes_masters(&self) -> &[NotesMaster] {
        &self.notes_masters
    }

    /// The notes master at `index`, if present.
    pub fn notes_master(&self, index: usize) -> Option<&NotesMaster> {
        self.notes_masters.get(index)
    }

    /// The notes master at `index`, mutably.
    pub fn notes_master_mut(&mut self, index: usize) -> Option<&mut NotesMaster> {
        self.notes_masters.get_mut(index)
    }

    /// Append a notes master to the presentation and record its
    /// `p:notesMasterIdLst` entry. Returns the index of the new notes master.
    ///
    /// The schema permits at most one `p:notesMasterId` entry, so the ID-list
    /// entry is only recorded for the first notes master; subsequent notes
    /// masters are still written as parts and resolved back.
    pub fn push_notes_master(&mut self, master: NotesMaster) -> usize {
        let index = self.notes_masters.len();
        self.notes_masters.push(master);
        if index == 0 {
            use crate::ooxml::presentationml::{PresentationIdEntry, PresentationIdList};
            use crate::ooxml::shared_types::ST_RelationshipId;
            let r_id = ST_RelationshipId::new(String::new());
            let entry = PresentationIdEntry::new_notes_master_id(None, r_id);
            if self.presentation.notes_master_id_lst().is_none() {
                self.presentation
                    .set_notes_master_id_lst(Some(PresentationIdList::new()));
            }
            self.presentation.notes_master_id_lst_mut().push(entry);
        }
        index
    }

    /// The notes slide models, resolved from the package's
    /// `ppt/notesSlides/notesSlide{n}.xml` parts when reading, or the notes
    /// slides appended with [`PresentationML::push_notes_slide`] when writing.
    pub fn notes_slides(&self) -> &[NotesSlide] {
        &self.notes_slides
    }

    /// The notes slide at `index`, if present.
    pub fn notes_slide(&self, index: usize) -> Option<&NotesSlide> {
        self.notes_slides.get(index)
    }

    /// The notes slide at `index`, mutably.
    pub fn notes_slide_mut(&mut self, index: usize) -> Option<&mut NotesSlide> {
        self.notes_slides.get_mut(index)
    }

    /// Append a notes slide to the presentation. Returns the index of the new
    /// notes slide.
    pub fn push_notes_slide(&mut self, slide: NotesSlide) -> usize {
        let index = self.notes_slides.len();
        self.notes_slides.push(slide);
        index
    }

    /// The next free relationship `Id` (`rIdN`, N starting at 1) not already
    /// present in `rels`.
    fn next_presentation_r_id(rels: &Relationships) -> String {
        let mut n = 1;
        while rels.by_id(&format!("rId{n}")).is_some() {
            n += 1;
        }
        format!("rId{n}")
    }

    /// Record `r:id` references in the presentation's ID lists that match the
    /// relationships written by [`PresentationML::to_package`], so the ID lists
    /// and the relationships part stay consistent.
    fn assign_presentation_r_ids(&mut self) {
        use crate::ooxml::shared_types::ST_RelationshipId;

        let mut next = 2usize;
        {
            let lst = self.presentation.sld_master_id_lst_mut();
            for entry in lst.entries_mut() {
                entry.set_r_id(ST_RelationshipId::new(format!("rId{next}")));
                next += 1;
            }
        }
        {
            let lst = self.presentation.sld_id_lst_mut();
            for entry in lst.entries_mut() {
                entry.set_r_id(ST_RelationshipId::new(format!("rId{next}")));
                next += 1;
            }
        }
        {
            let lst = self.presentation.notes_master_id_lst_mut();
            for entry in lst.entries_mut() {
                entry.set_r_id(ST_RelationshipId::new(format!("rId{next}")));
                next += 1;
            }
        }
        {
            let lst = self.presentation.handout_master_id_lst_mut();
            for entry in lst.entries_mut() {
                entry.set_r_id(ST_RelationshipId::new(format!("rId{next}")));
                next += 1;
            }
        }
        for master in self.slide_masters.iter_mut() {
            if master.sld_layout_id_lst().is_none() {
                continue;
            }
            for (next, entry) in
                (2usize..).zip(master.sld_layout_id_lst_mut().entries_mut().iter_mut())
            {
                entry.set_r_id(ST_RelationshipId::new(format!("rId{next}")));
            }
        }
    }

    /// The relationship `Id` recorded for slide `index` in the presentation's
    /// slide ID list, or the positional `rId{index + 2}` when no ID list
    /// records it.
    fn presentation_slide_r_id(&self, index: usize) -> String {
        self.presentation
            .sld_id_lst()
            .and_then(|lst| lst.entries().get(index))
            .map(|entry| entry.r_id().format().to_string())
            .unwrap_or_else(|| format!("rId{}", index + 2))
    }

    /// The relationship `Id` recorded for slide master `index` in the
    /// presentation's slide master ID list, or the positional
    /// `rId{index + 2}` when no ID list records it.
    fn presentation_slide_master_r_id(&self, index: usize) -> String {
        self.presentation
            .sld_master_id_lst()
            .and_then(|lst| lst.entries().get(index))
            .map(|entry| entry.r_id().format().to_string())
            .unwrap_or_else(|| format!("rId{}", index + 2))
    }

    /// The handout master models, one per entry of the presentation's handout
    /// master ID list.
    pub fn handout_masters(&self) -> &[HandoutMaster] {
        &self.handout_masters
    }

    /// The handout master at `index`, if present.
    pub fn handout_master(&self, index: usize) -> Option<&HandoutMaster> {
        self.handout_masters.get(index)
    }

    /// The handout master at `index`, mutably.
    pub fn handout_master_mut(&mut self, index: usize) -> Option<&mut HandoutMaster> {
        self.handout_masters.get_mut(index)
    }

    /// Append a handout master to the presentation and record its
    /// `p:handoutMasterIdLst` entry. Returns the index of the new handout
    /// master.
    ///
    /// The schema permits at most one `p:handoutMasterId` entry, so the ID-list
    /// entry is only recorded for the first handout master; subsequent handout
    /// masters are still written as parts and resolved back.
    pub fn push_handout_master(&mut self, master: HandoutMaster) -> usize {
        let index = self.handout_masters.len();
        self.handout_masters.push(master);
        if index == 0 {
            use crate::ooxml::presentationml::{PresentationIdEntry, PresentationIdList};
            use crate::ooxml::shared_types::ST_RelationshipId;
            let r_id = ST_RelationshipId::new(String::new());
            let entry = PresentationIdEntry::new_handout_master_id(None, r_id);
            if self.presentation.handout_master_id_lst().is_none() {
                self.presentation
                    .set_handout_master_id_lst(Some(PresentationIdList::new()));
            }
            self.presentation.handout_master_id_lst_mut().push(entry);
        }
        index
    }

    /// The view properties part, if present.
    pub fn view_props(&self) -> Option<&ViewProps> {
        self.view_props.as_ref()
    }

    /// Set the view properties part.
    pub fn set_view_props(&mut self, v: Option<ViewProps>) {
        self.view_props = v;
    }

    /// The presentation properties part, if present.
    pub fn pres_props(&self) -> Option<&PresProps> {
        self.pres_props.as_ref()
    }

    /// Set the presentation properties part.
    pub fn set_pres_props(&mut self, v: Option<PresProps>) {
        self.pres_props = v;
    }

    /// The comments part, if present.
    pub fn comments(&self) -> Option<&Comments> {
        self.comments.as_ref()
    }

    /// Set the comments part.
    pub fn set_comments(&mut self, v: Option<Comments>) {
        self.comments = v;
    }

    /// The comment authors part, if present.
    pub fn comment_authors(&self) -> Option<&CommentAuthors> {
        self.comment_authors.as_ref()
    }

    /// Set the comment authors part.
    pub fn set_comment_authors(&mut self, v: Option<CommentAuthors>) {
        self.comment_authors = v;
    }

    /// The user-defined tags part, if present.
    pub fn tags(&self) -> Option<&UserDefinedTags> {
        self.tags.as_ref()
    }

    /// Set the user-defined tags part.
    pub fn set_tags(&mut self, v: Option<UserDefinedTags>) {
        self.tags = v;
    }

    /// The slide synchronization data part, if present.
    pub fn slide_sync_data(&self) -> Option<&SlideSyncData> {
        self.slide_sync_data.as_ref()
    }

    /// Set the slide synchronization data part.
    pub fn set_slide_sync_data(&mut self, v: Option<SlideSyncData>) {
        self.slide_sync_data = v;
    }

    /// The DrawingML theme part.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// The DrawingML theme part, mutably.
    pub fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }

    /// The DrawingML theme override models, in package order.
    pub fn theme_overrides(&self) -> &[ThemeOverride] {
        &self.theme_overrides
    }

    /// Append a theme override to the presentation. Returns the index of the
    /// new theme override.
    pub fn push_theme_override(&mut self, override_: ThemeOverride) -> usize {
        self.theme_overrides.push(override_);
        self.theme_overrides.len() - 1
    }

    /// Write this presentation to an OPC package.
    ///
    /// The returned package's `base_uri` is `base_uri`, its Media Types stream
    /// declares the presentation part's media type, and its root relationships
    /// name the presentation part with the `officeDocument` relationship type.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the package base URI is not absolute, if an
    /// XML or ZIP operation fails, or if any underlying OOXML operation fails.
    pub fn to_package(
        &mut self,
        base_uri: &URIString,
    ) -> Result<crate::opc::Package, PackageError> {
        use crate::opc::Package;

        if !base_uri.is_absolute() {
            return Err(PackageError::BaseURINotAbsolute);
        }

        let presentation_xml = {
            self.assign_presentation_r_ids();
            self.presentation.to_xml()
        };

        let mut package = Package::new(base_uri)?;

        let mut content_types = ContentTypes::default();
        content_types.set_default(
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        );
        content_types.set_override(PRESENTATION_PART_NAME, PRESENTATION_MAIN_MEDIA_TYPE);
        if !self.slides.is_empty() {
            for i in 0..self.slides.len() {
                let part_name = format!("ppt/slides/slide{}.xml", i + 1);
                content_types.set_override(&part_name, SLIDE_MEDIA_TYPE);
            }
        }
        if !self.slide_masters.is_empty() {
            for i in 0..self.slide_masters.len() {
                let part_name = format!("ppt/slideMasters/slideMaster{}.xml", i + 1);
                content_types.set_override(&part_name, SLIDE_MASTER_MEDIA_TYPE);
            }
        }
        if !self.slide_layouts.is_empty() {
            for i in 0..self.slide_layouts.len() {
                let part_name = format!("ppt/slideLayouts/slideLayout{}.xml", i + 1);
                content_types.set_override(&part_name, SLIDE_LAYOUT_MEDIA_TYPE);
            }
        }
        if !self.notes_masters.is_empty() {
            for i in 0..self.notes_masters.len() {
                let part_name = format!("ppt/notesMasters/notesMaster{}.xml", i + 1);
                content_types.set_override(&part_name, NOTES_MASTER_MEDIA_TYPE);
            }
        }
        if !self.notes_slides.is_empty() {
            for i in 0..self.notes_slides.len() {
                let part_name = format!("ppt/notesSlides/notesSlide{}.xml", i + 1);
                content_types.set_override(&part_name, NOTES_SLIDE_MEDIA_TYPE);
            }
        }
        if !self.handout_masters.is_empty() {
            for i in 0..self.handout_masters.len() {
                let part_name = format!("ppt/handoutMasters/handoutMaster{}.xml", i + 1);
                content_types.set_override(&part_name, HANDOUT_MASTER_MEDIA_TYPE);
            }
        }
        if self.view_props.is_some() {
            content_types.set_override("docProps/viewProps1.xml", VIEW_PROPS_MEDIA_TYPE);
        }
        if self.pres_props.is_some() {
            content_types.set_override("docProps/presProps1.xml", PRES_PROPS_MEDIA_TYPE);
        }
        if let Some(comments) = &self.comments
            && !comments.comments().is_empty()
        {
            content_types.set_override("comments/comment1.xml", COMMENTS_MEDIA_TYPE);
        }
        if let Some(comment_authors) = &self.comment_authors
            && !comment_authors.authors().is_empty()
        {
            content_types.set_override("commentAuthors/authors1.xml", COMMENT_AUTHORS_MEDIA_TYPE);
        }
        if let Some(tags) = &self.tags
            && !tags.tags().is_empty()
        {
            content_types.set_override("tags/tag1.xml", TAGS_MEDIA_TYPE);
        }
        if self.slide_sync_data.is_some() {
            content_types.set_override(
                "slideSyncData/slideSyncData1.xml",
                SLIDE_SYNC_DATA_MEDIA_TYPE,
            );
        }
        if !self.theme.is_empty() {
            content_types.set_override(THEME_PART_NAME, THEME_MEDIA_TYPE);
        }
        for index in 0..self.theme_overrides.len() {
            let part_name = format!("ppt/theme/themeOverride{}.xml", index + 1);
            content_types.set_override(&part_name, THEME_OVERRIDE_MEDIA_TYPE);
        }
        package.replace_content_types(content_types);

        let office_document_type = match self.conformance {
            ConformanceClass::Strict => OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let slide_relationship_type = match self.conformance {
            ConformanceClass::Strict => SLIDE_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => SLIDE_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let slide_master_relationship_type = match self.conformance {
            ConformanceClass::Strict => SLIDE_MASTER_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => SLIDE_MASTER_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let slide_layout_relationship_type = match self.conformance {
            ConformanceClass::Strict => SLIDE_LAYOUT_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => SLIDE_LAYOUT_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let notes_master_relationship_type = match self.conformance {
            ConformanceClass::Strict => NOTES_MASTER_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => NOTES_MASTER_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let notes_slide_relationship_type = match self.conformance {
            ConformanceClass::Strict => NOTES_SLIDE_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => NOTES_SLIDE_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let handout_master_relationship_type = match self.conformance {
            ConformanceClass::Strict => HANDOUT_MASTER_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => HANDOUT_MASTER_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let view_props_relationship_type = match self.conformance {
            ConformanceClass::Strict => VIEW_PROPS_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => VIEW_PROPS_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let pres_props_relationship_type = match self.conformance {
            ConformanceClass::Strict => PRES_PROPS_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => PRES_PROPS_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let comments_relationship_type = match self.conformance {
            ConformanceClass::Strict => COMMENTS_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => COMMENTS_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let comment_authors_relationship_type = match self.conformance {
            ConformanceClass::Strict => COMMENT_AUTHORS_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => COMMENT_AUTHORS_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let tags_relationship_type = match self.conformance {
            ConformanceClass::Strict => TAGS_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => TAGS_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        let slide_sync_data_relationship_type = match self.conformance {
            ConformanceClass::Strict => SLIDE_SYNC_DATA_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => SLIDE_SYNC_DATA_RELATIONSHIP_TYPE_TRANSITIONAL,
        };

        let mut root = Relationships::new(base_uri, "")?;
        root.insert(Relationship::new(
            "rId1",
            office_document_type,
            PRESENTATION_PART_NAME,
            RelationshipMode::Internal,
        )?);
        package.replace_root_relationships(root);

        let mut presentation_rels = Relationships::new(base_uri, PRESENTATION_PART_NAME)?;
        self.assign_presentation_r_ids();
        for (index, _slide) in self.slides.iter().enumerate() {
            let r_id = Self::presentation_slide_r_id(self, index);
            let part_name = format!("slides/slide{}.xml", index + 1);
            presentation_rels.insert(Relationship::new(
                r_id,
                slide_relationship_type,
                &part_name,
                RelationshipMode::Internal,
            )?);
        }
        for (index, _master) in self.slide_masters.iter().enumerate() {
            let r_id = Self::presentation_slide_master_r_id(self, index);
            let part_name = format!("slideMasters/slideMaster{}.xml", index + 1);
            presentation_rels.insert(Relationship::new(
                r_id,
                slide_master_relationship_type,
                &part_name,
                RelationshipMode::Internal,
            )?);
        }
        let theme_relationship_type = match self.conformance {
            ConformanceClass::Strict => THEME_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => THEME_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        if !self.theme.is_empty() {
            let theme_rid = Self::next_presentation_r_id(&presentation_rels);
            presentation_rels.insert(Relationship::new(
                theme_rid,
                theme_relationship_type,
                "theme/theme1.xml",
                RelationshipMode::Internal,
            )?);
        }
        let notes_master_id_lst = self.presentation.notes_master_id_lst();
        for (index, _master) in self.notes_masters.iter().enumerate() {
            let fallback = Self::next_presentation_r_id(&presentation_rels);
            let r_id = notes_master_id_lst
                .and_then(|lst| lst.entries().get(index))
                .map(|entry| entry.r_id().format().to_string())
                .unwrap_or(fallback);
            let part_name = format!("notesMasters/notesMaster{}.xml", index + 1);
            presentation_rels.insert(Relationship::new(
                r_id,
                notes_master_relationship_type,
                &part_name,
                RelationshipMode::Internal,
            )?);
        }
        let theme_override_relationship_type = match self.conformance {
            ConformanceClass::Strict => THEME_OVERRIDE_RELATIONSHIP_TYPE,
            ConformanceClass::Transitional => THEME_OVERRIDE_RELATIONSHIP_TYPE_TRANSITIONAL,
        };
        for index in 0..self.theme_overrides.len() {
            let r_id = Self::next_presentation_r_id(&presentation_rels);
            let part_name = format!("theme/themeOverride{}.xml", index + 1);
            presentation_rels.insert(Relationship::new(
                r_id,
                theme_override_relationship_type,
                &part_name,
                RelationshipMode::Internal,
            )?);
        }
        for (index, _slide) in self.notes_slides.iter().enumerate() {
            let r_id = Self::next_presentation_r_id(&presentation_rels);
            let part_name = format!("notesSlides/notesSlide{}.xml", index + 1);
            presentation_rels.insert(Relationship::new(
                r_id,
                notes_slide_relationship_type,
                &part_name,
                RelationshipMode::Internal,
            )?);
        }
        let handout_master_id_lst = self.presentation.handout_master_id_lst();
        for (index, _master) in self.handout_masters.iter().enumerate() {
            let fallback = Self::next_presentation_r_id(&presentation_rels);
            let r_id = handout_master_id_lst
                .and_then(|lst| lst.entries().get(index))
                .map(|entry| entry.r_id().format().to_string())
                .unwrap_or(fallback);
            let part_name = format!("handoutMasters/handoutMaster{}.xml", index + 1);
            presentation_rels.insert(Relationship::new(
                r_id,
                handout_master_relationship_type,
                &part_name,
                RelationshipMode::Internal,
            )?);
        }
        if self.view_props.is_some() {
            let r_id = Self::next_presentation_r_id(&presentation_rels);
            presentation_rels.insert(Relationship::new(
                r_id,
                view_props_relationship_type,
                "../docProps/viewProps1.xml",
                RelationshipMode::Internal,
            )?);
        }
        if self.pres_props.is_some() {
            let r_id = Self::next_presentation_r_id(&presentation_rels);
            presentation_rels.insert(Relationship::new(
                r_id,
                pres_props_relationship_type,
                "../docProps/presProps1.xml",
                RelationshipMode::Internal,
            )?);
        }
        if let Some(comments) = &self.comments
            && !comments.comments().is_empty()
        {
            let r_id = Self::next_presentation_r_id(&presentation_rels);
            presentation_rels.insert(Relationship::new(
                r_id,
                comments_relationship_type,
                "../comments/comment1.xml",
                RelationshipMode::Internal,
            )?);
        }
        if let Some(comment_authors) = &self.comment_authors
            && !comment_authors.authors().is_empty()
        {
            let r_id = Self::next_presentation_r_id(&presentation_rels);
            presentation_rels.insert(Relationship::new(
                r_id,
                comment_authors_relationship_type,
                "../commentAuthors/authors1.xml",
                RelationshipMode::Internal,
            )?);
        }
        if let Some(tags) = &self.tags
            && !tags.tags().is_empty()
        {
            let r_id = Self::next_presentation_r_id(&presentation_rels);
            presentation_rels.insert(Relationship::new(
                r_id,
                tags_relationship_type,
                "../tags/tag1.xml",
                RelationshipMode::Internal,
            )?);
        }
        if self.slide_sync_data.is_some() {
            let r_id = Self::next_presentation_r_id(&presentation_rels);
            presentation_rels.insert(Relationship::new(
                r_id,
                slide_sync_data_relationship_type,
                "../slideSyncData/slideSyncData1.xml",
                RelationshipMode::Internal,
            )?);
        }
        package.insert_relationships(PRESENTATION_PART_NAME, presentation_rels);

        let presentation_part = Part::new(
            PRESENTATION_PART_NAME,
            Some(PRESENTATION_MAIN_MEDIA_TYPE),
            presentation_xml,
        );
        package.insert_part(presentation_part);

        for (index, slide) in self.slides.iter().enumerate() {
            let part_name = format!("ppt/slides/slide{}.xml", index + 1);
            let slide_part = Part::new(&part_name, Some(SLIDE_MEDIA_TYPE), slide.to_xml());
            package.insert_part(slide_part);
        }

        for (index, master) in self.slide_masters.iter().enumerate() {
            let part_name = format!("ppt/slideMasters/slideMaster{}.xml", index + 1);
            let master_part = Part::new(&part_name, Some(SLIDE_MASTER_MEDIA_TYPE), master.to_xml());
            package.insert_part(master_part);

            let mut master_rels = Relationships::new(base_uri, &part_name)?;
            for (layout_index, _layout) in self.slide_layouts.iter().enumerate() {
                let r_id = format!("rId{}", layout_index + 2);
                let layout_part_name =
                    format!("../slideLayouts/slideLayout{}.xml", layout_index + 1);
                master_rels.insert(Relationship::new(
                    r_id,
                    slide_layout_relationship_type,
                    &layout_part_name,
                    RelationshipMode::Internal,
                )?);
            }
            package.insert_relationships(&part_name, master_rels);
        }

        for (index, layout) in self.slide_layouts.iter().enumerate() {
            let part_name = format!("ppt/slideLayouts/slideLayout{}.xml", index + 1);
            let layout_part = Part::new(&part_name, Some(SLIDE_LAYOUT_MEDIA_TYPE), layout.to_xml());
            package.insert_part(layout_part);
        }

        for (index, master) in self.notes_masters.iter().enumerate() {
            let part_name = format!("ppt/notesMasters/notesMaster{}.xml", index + 1);
            let master_part = Part::new(&part_name, Some(NOTES_MASTER_MEDIA_TYPE), master.to_xml());
            package.insert_part(master_part);
        }

        for (index, slide) in self.notes_slides.iter().enumerate() {
            let part_name = format!("ppt/notesSlides/notesSlide{}.xml", index + 1);
            let slide_part = Part::new(&part_name, Some(NOTES_SLIDE_MEDIA_TYPE), slide.to_xml());
            package.insert_part(slide_part);
        }

        for (index, master) in self.handout_masters.iter().enumerate() {
            let part_name = format!("ppt/handoutMasters/handoutMaster{}.xml", index + 1);
            let master_part =
                Part::new(&part_name, Some(HANDOUT_MASTER_MEDIA_TYPE), master.to_xml());
            package.insert_part(master_part);
        }

        if let Some(view_props) = &self.view_props {
            let view_props_part = Part::new(
                "docProps/viewProps1.xml",
                Some(VIEW_PROPS_MEDIA_TYPE),
                view_props.to_xml(),
            );
            package.insert_part(view_props_part);
        }

        if let Some(pres_props) = &self.pres_props {
            let pres_props_part = Part::new(
                "docProps/presProps1.xml",
                Some(PRES_PROPS_MEDIA_TYPE),
                pres_props.to_xml(),
            );
            package.insert_part(pres_props_part);
        }

        if let Some(comments) = &self.comments
            && !comments.comments().is_empty()
        {
            let comments_part = Part::new(
                "comments/comment1.xml",
                Some(COMMENTS_MEDIA_TYPE),
                comments.to_xml(),
            );
            package.insert_part(comments_part);
        }

        if let Some(comment_authors) = &self.comment_authors
            && !comment_authors.authors().is_empty()
        {
            let comment_authors_part = Part::new(
                "commentAuthors/authors1.xml",
                Some(COMMENT_AUTHORS_MEDIA_TYPE),
                comment_authors.to_xml(),
            );
            package.insert_part(comment_authors_part);
        }

        if let Some(tags) = &self.tags
            && !tags.tags().is_empty()
        {
            let tags_part = Part::new("tags/tag1.xml", Some(TAGS_MEDIA_TYPE), tags.to_xml());
            package.insert_part(tags_part);
        }

        if let Some(slide_sync_data) = &self.slide_sync_data {
            let slide_sync_data_part = Part::new(
                "slideSyncData/slideSyncData1.xml",
                Some(SLIDE_SYNC_DATA_MEDIA_TYPE),
                slide_sync_data.to_xml(),
            );
            package.insert_part(slide_sync_data_part);
        }

        if !self.theme.is_empty() {
            let theme_part =
                Part::new(THEME_PART_NAME, Some(THEME_MEDIA_TYPE), self.theme.to_xml());
            package.insert_part(theme_part);
        }

        for (index, theme_override) in self.theme_overrides.iter().enumerate() {
            let part_name = format!("ppt/theme/themeOverride{}.xml", index + 1);
            let theme_override_part = Part::new(
                &part_name,
                Some(THEME_OVERRIDE_MEDIA_TYPE),
                theme_override.to_xml(),
            );
            package.insert_part(theme_override_part);
        }

        Ok(package)
    }

    /// Read a PresentationML presentation from an OPC package.
    ///
    /// The presentation part is resolved via the package's `officeDocument`
    /// relationship, validated against the schema for the specified conformance
    /// class, and mapped to the model. Slide parts are resolved through the
    /// presentation part's `slide` relationships.
    ///
    /// # Errors
    /// Returns [`PackageError`] if the package is malformed, the presentation
    /// part is not present or cannot be resolved, or a part's XML does not
    /// validate.
    pub fn from_package(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Self, PackageError> {
        let part = Self::resolve_presentation_part(package).ok_or_else(|| {
            PackageError::MissingRequiredPart(
                "officeDocument relationship to the presentation part".to_string(),
            )
        })?;
        let xml = part.text()?;
        let presentation = Presentation::from_xml(xml, conformance)?;
        let slides = Self::resolve_slides(package, &presentation, conformance)?;
        let slide_masters = Self::resolve_slide_masters(package, &presentation, conformance)?;
        let slide_layouts = Self::resolve_slide_layouts(package, &slide_masters, conformance)?;
        let notes_masters = Self::resolve_notes_masters(package, &presentation, conformance)?;
        let notes_slides = Self::resolve_notes_slides(package, conformance)?;
        let handout_masters = Self::resolve_handout_masters(package, &presentation, conformance)?;
        let view_props = Self::resolve_view_props(package, conformance)?;
        let pres_props = Self::resolve_pres_props(package, conformance)?;
        let comments = Self::resolve_comments(package, conformance)?;
        let comment_authors = Self::resolve_comment_authors(package, conformance)?;
        let tags = Self::resolve_tags(package, conformance)?;
        let slide_sync_data = Self::resolve_slide_sync_data(package, conformance)?;
        let theme = Self::resolve_theme(package, conformance)?;
        let theme_overrides = Self::resolve_theme_overrides(package, conformance)?;
        Ok(Self {
            presentation,
            conformance,
            slides,
            slide_masters,
            slide_layouts,
            notes_masters,
            notes_slides,
            handout_masters,
            view_props,
            pres_props,
            comments,
            comment_authors,
            tags,
            slide_sync_data,
            theme,
            theme_overrides,
        })
    }

    /// Resolve the presentation part of a PresentationML package, using the
    /// package's `officeDocument` relationship to find its part name.
    fn resolve_presentation_part(package: &crate::opc::Package) -> Option<&Part> {
        let part_name = Self::presentation_part_name(package)?;
        package.part(&part_name)
    }

    /// Resolve slide models for each entry of the presentation's slide ID list,
    /// through the presentation part's `slide` relationships (matched by each
    /// entry's `r:id`).
    fn resolve_slides(
        package: &crate::opc::Package,
        presentation: &Presentation,
        conformance: ConformanceClass,
    ) -> Result<Vec<Slide>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(Vec::new());
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(Vec::new());
        };
        let is_slide = |r: &&Relationship| {
            r.r#type() == SLIDE_RELATIONSHIP_TYPE
                || r.r#type() == SLIDE_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let mut slides = Vec::new();
        if let Some(sld_id_lst) = presentation.sld_id_lst() {
            for entry in sld_id_lst.entries() {
                let r_id: &str = entry.r_id().format();
                let Some(rel) = rels.iter().find(|r| r.id() == r_id && is_slide(r)) else {
                    return Err(PackageError::MissingRequiredPart(format!(
                        "slide relationship {r_id}"
                    )));
                };
                let part_name = rels.resolved(rel)?;
                let Some(part) = package.part(&part_name) else {
                    return Err(PackageError::MissingRequiredPart(part_name));
                };
                let xml = part.text()?;
                slides.push(Slide::from_xml(xml, conformance)?);
            }
        }
        Ok(slides)
    }

    /// Resolve slide master models for each entry of the presentation's slide
    /// master ID list, through the presentation part's `slideMaster`
    /// relationships (matched by each entry's `r:id`).
    fn resolve_slide_masters(
        package: &crate::opc::Package,
        presentation: &Presentation,
        conformance: ConformanceClass,
    ) -> Result<Vec<SlideMaster>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(Vec::new());
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(Vec::new());
        };
        let is_master = |r: &&Relationship| {
            r.r#type() == SLIDE_MASTER_RELATIONSHIP_TYPE
                || r.r#type() == SLIDE_MASTER_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let mut masters = Vec::new();
        if let Some(sld_master_id_lst) = presentation.sld_master_id_lst() {
            for entry in sld_master_id_lst.entries() {
                let r_id: &str = entry.r_id().format();
                let Some(rel) = rels.iter().find(|r| r.id() == r_id && is_master(r)) else {
                    return Err(PackageError::MissingRequiredPart(format!(
                        "slideMaster relationship {r_id}"
                    )));
                };
                let part_name = rels.resolved(rel)?;
                let Some(part) = package.part(&part_name) else {
                    return Err(PackageError::MissingRequiredPart(part_name));
                };
                let xml = part.text()?;
                masters.push(SlideMaster::from_xml(xml, conformance)?);
            }
        }
        Ok(masters)
    }

    /// Resolve slide layout models for each entry of each slide master's layout
    /// ID list, through the slide master part's `slideLayout` relationships
    /// (matched by each entry's `r:id`).
    fn resolve_slide_layouts(
        package: &crate::opc::Package,
        slide_masters: &[SlideMaster],
        conformance: ConformanceClass,
    ) -> Result<Vec<SlideLayout>, PackageError> {
        let mut layouts = Vec::new();
        for (index, _master) in slide_masters.iter().enumerate() {
            let master_part_name = format!("ppt/slideMasters/slideMaster{}.xml", index + 1);
            let Some(rels) = package.relationships_of(&master_part_name) else {
                continue;
            };
            let is_layout = |r: &&Relationship| {
                r.r#type() == SLIDE_LAYOUT_RELATIONSHIP_TYPE
                    || r.r#type() == SLIDE_LAYOUT_RELATIONSHIP_TYPE_TRANSITIONAL
            };
            if let Some(sld_layout_id_lst) = slide_masters[index].sld_layout_id_lst() {
                for entry in sld_layout_id_lst.entries() {
                    let r_id: &str = entry.r_id().format();
                    let Some(rel) = rels.iter().find(|r| r.id() == r_id && is_layout(r)) else {
                        return Err(PackageError::MissingRequiredPart(format!(
                            "slideLayout relationship {r_id}"
                        )));
                    };
                    let part_name = rels.resolved(rel)?;
                    let Some(part) = package.part(&part_name) else {
                        return Err(PackageError::MissingRequiredPart(part_name));
                    };
                    let xml = part.text()?;
                    layouts.push(SlideLayout::from_xml(xml, conformance)?);
                }
            }
        }
        Ok(layouts)
    }

    /// Resolve notes master models for each entry of the presentation's notes
    /// master ID list, through the presentation part's `notesMaster`
    /// relationships (matched by each entry's `r:id`).
    fn resolve_notes_masters(
        package: &crate::opc::Package,
        presentation: &Presentation,
        conformance: ConformanceClass,
    ) -> Result<Vec<NotesMaster>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(Vec::new());
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(Vec::new());
        };
        let is_notes_master = |r: &&Relationship| {
            r.r#type() == NOTES_MASTER_RELATIONSHIP_TYPE
                || r.r#type() == NOTES_MASTER_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let mut masters = Vec::new();
        if let Some(notes_master_id_lst) = presentation.notes_master_id_lst() {
            for entry in notes_master_id_lst.entries() {
                let r_id: &str = entry.r_id().format();
                let Some(rel) = rels.iter().find(|r| r.id() == r_id && is_notes_master(r)) else {
                    return Err(PackageError::MissingRequiredPart(format!(
                        "notesMaster relationship {r_id}"
                    )));
                };
                let part_name = rels.resolved(rel)?;
                let Some(part) = package.part(&part_name) else {
                    return Err(PackageError::MissingRequiredPart(part_name));
                };
                let xml = part.text()?;
                masters.push(NotesMaster::from_xml(xml, conformance)?);
            }
        }
        Ok(masters)
    }

    /// Resolve the notes slide models of a PresentationML package by scanning
    /// the package's parts for `ppt/notesSlides/notesSlide{n}.xml`.
    ///
    /// Notes slides are referenced from the slide parts through `notesSlide`
    /// relationships, not from any ID list on the presentation part; scanning
    /// the parts resolves them without requiring every notes slide to be
    /// reachable from the presentation part's relationships.
    fn resolve_notes_slides(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Vec<NotesSlide>, PackageError> {
        let mut indexed: Vec<(u64, NotesSlide)> = Vec::new();
        for part in package.parts() {
            let Some(number) = part
                .part_name()
                .strip_prefix("ppt/notesSlides/notesSlide")
                .and_then(|s| s.strip_suffix(".xml"))
                .and_then(|s| s.parse::<u64>().ok())
            else {
                continue;
            };
            let xml = part.text()?;
            indexed.push((number, NotesSlide::from_xml(xml, conformance)?));
        }
        indexed.sort_by_key(|(number, _)| *number);
        Ok(indexed.into_iter().map(|(_, slide)| slide).collect())
    }

    /// Resolve the DrawingML theme part of a PresentationML package, using the
    /// presentation part's `theme` relationship to find its part name. Returns
    /// an empty theme when the relationship is absent.
    fn resolve_theme(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Theme, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(Theme::with_conformance(conformance));
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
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

    /// Resolve theme override models for the presentation part's
    /// `themeOverride` relationships, in relationship order.
    fn resolve_theme_overrides(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Vec<ThemeOverride>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(Vec::new());
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(Vec::new());
        };
        let is_theme_override = |r: &&Relationship| {
            r.r#type() == THEME_OVERRIDE_RELATIONSHIP_TYPE
                || r.r#type() == THEME_OVERRIDE_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let mut overrides = Vec::new();
        for rel in rels.iter().filter(is_theme_override) {
            let part_name = rels.resolved(rel)?;
            let Some(part) = package.part(&part_name) else {
                return Err(PackageError::MissingRequiredPart(part_name));
            };
            let xml = part.text()?;
            overrides.push(ThemeOverride::from_xml(xml, conformance)?);
        }
        Ok(overrides)
    }

    /// Resolve handout master models for each entry of the presentation's
    /// handout master ID list, through the presentation part's
    /// `handoutMaster` relationships (matched by each entry's `r:id`).
    fn resolve_handout_masters(
        package: &crate::opc::Package,
        presentation: &Presentation,
        conformance: ConformanceClass,
    ) -> Result<Vec<HandoutMaster>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(Vec::new());
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(Vec::new());
        };
        let is_handout_master = |r: &&Relationship| {
            r.r#type() == HANDOUT_MASTER_RELATIONSHIP_TYPE
                || r.r#type() == HANDOUT_MASTER_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let mut masters = Vec::new();
        if let Some(handout_master_id_lst) = presentation.handout_master_id_lst() {
            for entry in handout_master_id_lst.entries() {
                let r_id: &str = entry.r_id().format();
                let Some(rel) = rels.iter().find(|r| r.id() == r_id && is_handout_master(r)) else {
                    return Err(PackageError::MissingRequiredPart(format!(
                        "handoutMaster relationship {r_id}"
                    )));
                };
                let part_name = rels.resolved(rel)?;
                let Some(part) = package.part(&part_name) else {
                    return Err(PackageError::MissingRequiredPart(part_name));
                };
                let xml = part.text()?;
                masters.push(HandoutMaster::from_xml(xml, conformance)?);
            }
        }
        Ok(masters)
    }

    /// Resolve the view properties part of a PresentationML package, using the
    /// presentation part's `viewProps` relationship to find its part name.
    /// Returns `None` when the relationship is absent.
    fn resolve_view_props(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<ViewProps>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(None);
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(None);
        };
        let is_view_props = |r: &&Relationship| {
            r.r#type() == VIEW_PROPS_RELATIONSHIP_TYPE
                || r.r#type() == VIEW_PROPS_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(is_view_props) else {
            return Ok(None);
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Err(PackageError::MissingRequiredPart(part_name));
        };
        let xml = part.text()?;
        Ok(Some(ViewProps::from_xml(xml, conformance)?))
    }

    /// Resolve the presentation properties part of a PresentationML package,
    /// using the presentation part's `presProps` relationship to find its part
    /// name. Returns `None` when the relationship is absent.
    fn resolve_pres_props(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<PresProps>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(None);
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(None);
        };
        let is_pres_props = |r: &&Relationship| {
            r.r#type() == PRES_PROPS_RELATIONSHIP_TYPE
                || r.r#type() == PRES_PROPS_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(is_pres_props) else {
            return Ok(None);
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Err(PackageError::MissingRequiredPart(part_name));
        };
        let xml = part.text()?;
        Ok(Some(PresProps::from_xml(xml, conformance)?))
    }

    /// Resolve the comments part of a PresentationML package, using the
    /// presentation part's `comments` relationship to find its part name.
    /// Returns `None` when the relationship is absent.
    fn resolve_comments(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<Comments>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(None);
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(None);
        };
        let is_comments = |r: &&Relationship| {
            r.r#type() == COMMENTS_RELATIONSHIP_TYPE
                || r.r#type() == COMMENTS_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(is_comments) else {
            return Ok(None);
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Err(PackageError::MissingRequiredPart(part_name));
        };
        let xml = part.text()?;
        Ok(Some(Comments::from_xml(xml, conformance)?))
    }

    /// Resolve the comment authors part of a PresentationML package, using the
    /// presentation part's `commentAuthors` relationship to find its part name.
    /// Returns `None` when the relationship is absent.
    fn resolve_comment_authors(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<CommentAuthors>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(None);
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(None);
        };
        let is_comment_authors = |r: &&Relationship| {
            r.r#type() == COMMENT_AUTHORS_RELATIONSHIP_TYPE
                || r.r#type() == COMMENT_AUTHORS_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(is_comment_authors) else {
            return Ok(None);
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Err(PackageError::MissingRequiredPart(part_name));
        };
        let xml = part.text()?;
        Ok(Some(CommentAuthors::from_xml(xml, conformance)?))
    }

    /// Resolve the user-defined tags part of a PresentationML package, using the
    /// presentation part's `tags` relationship to find its part name. Returns
    /// `None` when the relationship is absent.
    fn resolve_tags(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<UserDefinedTags>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(None);
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(None);
        };
        let is_tags = |r: &&Relationship| {
            r.r#type() == TAGS_RELATIONSHIP_TYPE
                || r.r#type() == TAGS_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(is_tags) else {
            return Ok(None);
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Err(PackageError::MissingRequiredPart(part_name));
        };
        let xml = part.text()?;
        Ok(Some(UserDefinedTags::from_xml(xml, conformance)?))
    }

    /// Resolve the slide synchronization data part of a PresentationML package,
    /// using the presentation part's `slideSyncData` relationship to find its
    /// part name. Returns `None` when the relationship is absent.
    fn resolve_slide_sync_data(
        package: &crate::opc::Package,
        conformance: ConformanceClass,
    ) -> Result<Option<SlideSyncData>, PackageError> {
        let Some(presentation_part_name) = Self::presentation_part_name(package) else {
            return Ok(None);
        };
        let Some(rels) = package.relationships_of(&presentation_part_name) else {
            return Ok(None);
        };
        let is_slide_sync_data = |r: &&Relationship| {
            r.r#type() == SLIDE_SYNC_DATA_RELATIONSHIP_TYPE
                || r.r#type() == SLIDE_SYNC_DATA_RELATIONSHIP_TYPE_TRANSITIONAL
        };
        let Some(rel) = rels.iter().find(is_slide_sync_data) else {
            return Ok(None);
        };
        let part_name = rels.resolved(rel)?;
        let Some(part) = package.part(&part_name) else {
            return Err(PackageError::MissingRequiredPart(part_name));
        };
        let xml = part.text()?;
        Ok(Some(SlideSyncData::from_xml(xml, conformance)?))
    }

    /// The resolved part name of the presentation part, if the package's root
    /// relationships name one through an `officeDocument` relationship.
    fn presentation_part_name(package: &crate::opc::Package) -> Option<String> {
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
    use crate::ooxml::drawingml::Fragment;
    use crate::ooxml::presentationml::{Comment, CommentAuthor, StringTag};
    use crate::opc::Package;

    #[test]
    fn relationship_types_are_distinct() {
        assert_ne!(
            OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            OFFICE_DOCUMENT_RELATIONSHIP_TYPE_TRANSITIONAL
        );
        assert_ne!(
            SLIDE_RELATIONSHIP_TYPE,
            SLIDE_RELATIONSHIP_TYPE_TRANSITIONAL
        );
        assert!(OFFICE_DOCUMENT_RELATIONSHIP_TYPE.starts_with("http://"));
        assert!(SLIDE_RELATIONSHIP_TYPE.starts_with("http://"));
    }

    #[test]
    fn presentation_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        doc.push_slide(Slide::with_conformance(ConformanceClass::Strict));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(PRESENTATION_PART_NAME).is_some());
        assert!(
            package
                .content_types()
                .media_type_of(PRESENTATION_PART_NAME)
                == Some(PRESENTATION_MAIN_MEDIA_TYPE)
        );
        assert!(package.part("ppt/slides/slide1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.conformance(), ConformanceClass::Strict);
        assert_eq!(doc2.slides().len(), 1);
    }

    #[test]
    fn presentation_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        doc.push_slide(Slide::with_conformance(ConformanceClass::Transitional));
        doc.push_slide(Slide::with_conformance(ConformanceClass::Transitional));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part(PRESENTATION_PART_NAME).is_some());
        assert!(package.part("ppt/slides/slide1.xml").is_some());
        assert!(package.part("ppt/slides/slide2.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert_eq!(doc2.conformance(), ConformanceClass::Transitional);
        assert_eq!(doc2.slides().len(), 2);
    }

    #[test]
    fn missing_office_document_relationship_rejected() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let package = Package::new(&base).unwrap();
        let result = PresentationML::from_package(&package, ConformanceClass::Strict);
        assert!(result.is_err());
    }

    #[test]
    fn non_absolute_base_uri_rejected() {
        let base = URIString::parse("p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        let result = doc.to_package(&base);
        assert!(matches!(result, Err(PackageError::BaseURINotAbsolute)));
    }

    #[test]
    fn slide_master_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        doc.push_slide_master(SlideMaster::with_conformance(ConformanceClass::Strict));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("ppt/slideMasters/slideMaster1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.slide_masters().len(), 1);
    }

    #[test]
    fn slide_layout_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        doc.push_slide_layout(SlideLayout::with_conformance(ConformanceClass::Strict));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("ppt/slideLayouts/slideLayout1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.slide_layouts().len(), 1);
        assert_eq!(doc2.slide_masters().len(), 1);
    }

    #[test]
    fn slide_master_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        doc.push_slide_master(SlideMaster::with_conformance(
            ConformanceClass::Transitional,
        ));
        doc.push_slide_master(SlideMaster::with_conformance(
            ConformanceClass::Transitional,
        ));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("ppt/slideMasters/slideMaster1.xml").is_some());
        assert!(package.part("ppt/slideMasters/slideMaster2.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert_eq!(doc2.slide_masters().len(), 2);
    }

    #[test]
    fn notes_master_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        doc.push_notes_master(NotesMaster::with_conformance(ConformanceClass::Strict));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("ppt/notesMasters/notesMaster1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.notes_masters().len(), 1);
    }

    #[test]
    fn notes_slide_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        doc.push_notes_slide(NotesSlide::with_conformance(ConformanceClass::Strict));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("ppt/notesSlides/notesSlide1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.notes_slides().len(), 1);
    }

    #[test]
    fn notes_master_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        // The schema permits at most one `p:notesMasterId` entry, so the
        // transitional round trip covers a single notes master.
        doc.push_notes_master(NotesMaster::with_conformance(
            ConformanceClass::Transitional,
        ));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("ppt/notesMasters/notesMaster1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert_eq!(doc2.notes_masters().len(), 1);
    }

    #[test]
    fn handout_master_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        doc.push_handout_master(HandoutMaster::with_conformance(ConformanceClass::Strict));

        let package = doc.to_package(&base).unwrap();
        assert!(
            package
                .part("ppt/handoutMasters/handoutMaster1.xml")
                .is_some()
        );

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.handout_masters().len(), 1);
    }

    #[test]
    fn handout_master_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        // The schema permits at most one `p:handoutMasterId` entry, so the
        // transitional round trip covers a single handout master.
        doc.push_handout_master(HandoutMaster::with_conformance(
            ConformanceClass::Transitional,
        ));

        let package = doc.to_package(&base).unwrap();
        assert!(
            package
                .part("ppt/handoutMasters/handoutMaster1.xml")
                .is_some()
        );

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert_eq!(doc2.handout_masters().len(), 1);
    }

    #[test]
    fn view_props_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        doc.set_view_props(Some(ViewProps::with_conformance(ConformanceClass::Strict)));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("docProps/viewProps1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert!(doc2.view_props().is_some());
    }

    #[test]
    fn pres_props_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        doc.set_pres_props(Some(PresProps::with_conformance(ConformanceClass::Strict)));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("docProps/presProps1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert!(doc2.pres_props().is_some());
    }

    #[test]
    fn view_props_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        doc.set_view_props(Some(ViewProps::with_conformance(
            ConformanceClass::Transitional,
        )));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("docProps/viewProps1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert!(doc2.view_props().is_some());
    }

    #[test]
    fn pres_props_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        doc.set_pres_props(Some(PresProps::with_conformance(
            ConformanceClass::Transitional,
        )));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("docProps/presProps1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert!(doc2.pres_props().is_some());
    }

    #[test]
    fn comments_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        let mut comments = Comments::with_conformance(ConformanceClass::Strict);
        comments.push_comment(Comment::new(
            1,
            "1",
            Fragment::new(
                "<pos xmlns=\"http://purl.oclc.org/ooxml/presentationml/main\" x=\"0\" y=\"0\"/>",
            ),
            "hello",
        ));
        doc.set_comments(Some(comments));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("comments/comment1.xml").is_some());
        assert!(
            package
                .content_types()
                .media_type_of("comments/comment1.xml")
                == Some(COMMENTS_MEDIA_TYPE)
        );

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        let comments = doc2.comments().expect("comments part must round trip");
        assert_eq!(comments.comments().len(), 1);
        assert_eq!(comments.comments()[0].author_id(), 1);
        assert_eq!(comments.comments()[0].idx(), "1");
        assert_eq!(comments.comments()[0].text(), "hello");
    }

    #[test]
    fn comments_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        let mut comments = Comments::with_conformance(ConformanceClass::Transitional);
        comments.push_comment(Comment::new(
            2,
            "2",
            Fragment::new("<pos xmlns=\"http://schemas.openxmlformats.org/presentationml/2006/main\" x=\"0\" y=\"0\"/>"),
            "transitional comment",
        ));
        doc.set_comments(Some(comments));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("comments/comment1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        let comments = doc2.comments().expect("comments part must round trip");
        assert_eq!(comments.comments().len(), 1);
        assert_eq!(comments.comments()[0].author_id(), 2);
        assert_eq!(comments.comments()[0].text(), "transitional comment");
    }

    #[test]
    fn comment_authors_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        let mut authors = CommentAuthors::with_conformance(ConformanceClass::Strict);
        authors.push_author(CommentAuthor::new(1, "Alice", "A", 0, 0));
        doc.set_comment_authors(Some(authors));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("commentAuthors/authors1.xml").is_some());
        assert!(
            package
                .content_types()
                .media_type_of("commentAuthors/authors1.xml")
                == Some(COMMENT_AUTHORS_MEDIA_TYPE)
        );

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        let authors = doc2
            .comment_authors()
            .expect("comment authors part must round trip");
        assert_eq!(authors.authors().len(), 1);
        assert_eq!(authors.authors()[0].name(), "Alice");
        assert_eq!(authors.authors()[0].initials(), "A");
    }

    #[test]
    fn comment_authors_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        let mut authors = CommentAuthors::with_conformance(ConformanceClass::Transitional);
        authors.push_author(CommentAuthor::new(2, "Bob", "B", 1, 1));
        doc.set_comment_authors(Some(authors));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("commentAuthors/authors1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        let authors = doc2
            .comment_authors()
            .expect("comment authors part must round trip");
        assert_eq!(authors.authors().len(), 1);
        assert_eq!(authors.authors()[0].name(), "Bob");
    }

    #[test]
    fn tags_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        let mut tags = UserDefinedTags::with_conformance(ConformanceClass::Strict);
        tags.push_tag(StringTag::new("name", "value"));
        doc.set_tags(Some(tags));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("tags/tag1.xml").is_some());
        assert!(package.content_types().media_type_of("tags/tag1.xml") == Some(TAGS_MEDIA_TYPE));

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        let tags = doc2.tags().expect("tags part must round trip");
        assert_eq!(tags.tags().len(), 1);
        assert_eq!(tags.tags()[0].name(), "name");
        assert_eq!(tags.tags()[0].val(), "value");
    }

    #[test]
    fn tags_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        let mut tags = UserDefinedTags::with_conformance(ConformanceClass::Transitional);
        tags.push_tag(StringTag::new("k", "v"));
        doc.set_tags(Some(tags));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("tags/tag1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        let tags = doc2.tags().expect("tags part must round trip");
        assert_eq!(tags.tags().len(), 1);
        assert_eq!(tags.tags()[0].name(), "k");
        assert_eq!(tags.tags()[0].val(), "v");
    }

    #[test]
    fn slide_sync_data_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        let mut sync_data = SlideSyncData::with_conformance(ConformanceClass::Strict);
        sync_data.set_server_sld_id("slide1");
        sync_data.set_server_sld_modified_time("2024-01-01T00:00:00Z");
        sync_data.set_client_inserted_time("2024-01-01T00:00:00Z");
        doc.set_slide_sync_data(Some(sync_data));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("slideSyncData/slideSyncData1.xml").is_some());
        assert!(
            package
                .content_types()
                .media_type_of("slideSyncData/slideSyncData1.xml")
                == Some(SLIDE_SYNC_DATA_MEDIA_TYPE)
        );

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        let sync_data = doc2
            .slide_sync_data()
            .expect("slide sync data part must round trip");
        assert_eq!(sync_data.server_sld_id(), "slide1");
        assert_eq!(sync_data.server_sld_modified_time(), "2024-01-01T00:00:00Z");
        assert_eq!(sync_data.client_inserted_time(), "2024-01-01T00:00:00Z");
    }

    #[test]
    fn slide_sync_data_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        let mut sync_data = SlideSyncData::with_conformance(ConformanceClass::Transitional);
        sync_data.set_server_sld_id("slide2");
        sync_data.set_server_sld_modified_time("2025-01-01T00:00:00Z");
        sync_data.set_client_inserted_time("2025-01-01T00:00:00Z");
        doc.set_slide_sync_data(Some(sync_data));

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("slideSyncData/slideSyncData1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        let sync_data = doc2
            .slide_sync_data()
            .expect("slide sync data part must round trip");
        assert_eq!(sync_data.server_sld_id(), "slide2");
    }

    fn minimal_theme_override_xml(conformance: ConformanceClass) -> String {
        let ns = match conformance {
            ConformanceClass::Strict => crate::ooxml::A_NS,
            ConformanceClass::Transitional => crate::ooxml::A_NS_TRANSITIONAL,
        };
        format!(
            concat!(
                "<a:themeOverride xmlns:a=\"{ns}\">",
                "<a:clrScheme name=\"Override\">",
                "<a:dk1><a:sysClr val=\"windowText\" lastClr=\"000000\"/></a:dk1>",
                "<a:lt1><a:sysClr val=\"window\" lastClr=\"FFFFFF\"/></a:lt1>",
                "<a:dk2><a:srgbClr val=\"1F497D\"/></a:dk2>",
                "<a:lt2><a:srgbClr val=\"EEECE1\"/></a:lt2>",
                "<a:accent1><a:srgbClr val=\"4F81BD\"/></a:accent1>",
                "<a:accent2><a:srgbClr val=\"C0504D\"/></a:accent2>",
                "<a:accent3><a:srgbClr val=\"9BBB59\"/></a:accent3>",
                "<a:accent4><a:srgbClr val=\"8064A2\"/></a:accent4>",
                "<a:accent5><a:srgbClr val=\"4BACC6\"/></a:accent5>",
                "<a:accent6><a:srgbClr val=\"F79646\"/></a:accent6>",
                "<a:hlink><a:srgbClr val=\"0000FF\"/></a:hlink>",
                "<a:folHlink><a:srgbClr val=\"800080\"/></a:folHlink>",
                "</a:clrScheme>",
                "<a:fontScheme name=\"Override\">",
                "<a:majorFont>",
                "<a:latin typeface=\"Cambria\"/>",
                "<a:ea typeface=\"\"/>",
                "<a:cs typeface=\"\"/>",
                "</a:majorFont>",
                "<a:minorFont>",
                "<a:latin typeface=\"Calibri\"/>",
                "<a:ea typeface=\"\"/>",
                "<a:cs typeface=\"\"/>",
                "</a:minorFont>",
                "</a:fontScheme>",
                "</a:themeOverride>",
            ),
            ns = ns,
        )
    }

    #[test]
    fn theme_override_round_trip_strict() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        let theme_override = ThemeOverride::from_xml(
            &minimal_theme_override_xml(ConformanceClass::Strict),
            ConformanceClass::Strict,
        )
        .expect("theme override must parse");
        doc.push_theme_override(theme_override);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("ppt/theme/themeOverride1.xml").is_some());
        assert!(
            package
                .content_types()
                .media_type_of("ppt/theme/themeOverride1.xml")
                == Some(THEME_OVERRIDE_MEDIA_TYPE)
        );

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.theme_overrides().len(), 1);
        let theme_override = &doc2.theme_overrides()[0];
        assert!(!theme_override.is_empty());
        let clr_scheme = theme_override.clr_scheme().expect("clrScheme");
        assert_eq!(clr_scheme.name(), "Override");
        assert_eq!(
            clr_scheme
                .slot("hlink")
                .expect("known slot")
                .and_then(|c| c.attribute("val")),
            Some("0000FF")
        );
        assert!(theme_override.font_scheme().is_some());
    }

    #[test]
    fn theme_override_round_trip_transitional() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Transitional);
        let theme_override = ThemeOverride::from_xml(
            &minimal_theme_override_xml(ConformanceClass::Transitional),
            ConformanceClass::Transitional,
        )
        .expect("theme override must parse");
        doc.push_theme_override(theme_override);

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("ppt/theme/themeOverride1.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Transitional).unwrap();
        assert_eq!(doc2.theme_overrides().len(), 1);
        assert_eq!(
            doc2.theme_overrides()[0]
                .clr_scheme()
                .expect("clrScheme")
                .name(),
            "Override"
        );
    }

    #[test]
    fn theme_override_round_trip_multiple() {
        let base = URIString::parse("file:///p.pptx").unwrap();
        let mut doc = PresentationML::new(ConformanceClass::Strict);
        doc.push_theme_override(
            ThemeOverride::from_xml(
                &minimal_theme_override_xml(ConformanceClass::Strict),
                ConformanceClass::Strict,
            )
            .expect("theme override must parse"),
        );
        doc.push_theme_override(
            ThemeOverride::from_xml(
                &minimal_theme_override_xml(ConformanceClass::Strict),
                ConformanceClass::Strict,
            )
            .expect("theme override must parse"),
        );

        let package = doc.to_package(&base).unwrap();
        assert!(package.part("ppt/theme/themeOverride1.xml").is_some());
        assert!(package.part("ppt/theme/themeOverride2.xml").is_some());

        let doc2 = PresentationML::from_package(&package, ConformanceClass::Strict).unwrap();
        assert_eq!(doc2.theme_overrides().len(), 2);
    }
}
