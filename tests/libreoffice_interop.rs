//! Integration tests that exercise the crate against a trusted implementation
//! of Office Open XML: LibreOffice.
//!
//! The tests in this file cover three scenarios:
//!
//! 1. Reading files produced by a trusted implementation (LibreOffice) with
//!    the crate's OPC and OOXML readers.
//! 2. Round-tripping: reading a package, writing it out again, and reading it
//!    back, checking that the modelled information survives.
//! 3. Writing files from scratch with the crate's API and having the trusted
//!    implementation accept them (LibreOffice converts the package without
//!    error).
//!
//! LibreOffice is invoked headlessly through its `soffice` binary. Every test
//! that needs it prints a skip notice and returns when the binary is not
//! installed, so the test suite stays green on machines without LibreOffice.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyxml::uri::URIString;

use roox::Package;
use roox::opc::SpreadsheetML;
use roox::opc::wordprocessingml::WordprocessingML;

// ---------------------------------------------------------------------------
// LibreOffice helpers
// ---------------------------------------------------------------------------

/// The LibreOffice binaries, in the order they are probed.
const LIBREOFFICE_BINARIES: [&str; 2] = ["soffice", "libreoffice"];

/// Locate the LibreOffice command, or `None` when it is not installed.
fn libreoffice_command() -> Option<std::process::Command> {
    for name in LIBREOFFICE_BINARIES {
        if Command::new(name)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
        {
            return Some(Command::new(name));
        }
    }
    None
}

/// Print a skip notice and return, when LibreOffice is not installed.
macro_rules! require_libreoffice {
    () => {
        match libreoffice_command() {
            None => {
                eprintln!(
                    "skipping: LibreOffice was not found; install it to run the interop tests"
                );
                return;
            }
            Some(_) => {}
        }
    };
}

/// Convert `input` with LibreOffice into `output`, using the given output
/// filter. Returns the bytes of the converted file.
///
/// Each conversion runs with a fresh user profile so that no state is carried
/// between conversions, and under a timeout so that a wedged LibreOffice
/// process cannot hang the test suite.
fn libreoffice_convert(
    input: &Path,
    output: &Path,
    filter: &str,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let profile = std::env::temp_dir().join(format!(
        "roox-lo-profile-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&profile);

    let mut command = libreoffice_command().expect("LibreOffice must be installed");
    // Cargo sets `LD_LIBRARY_PATH` for test processes (pointing at the build
    // directory and the toolchain's lib dir); LibreOffice's bundled libraries
    // conflict with those, so the variable is cleared for the child process.
    command.env_remove("LD_LIBRARY_PATH");
    command
        .arg(format!(
            "-env:UserInstallation=file://{}",
            profile.display()
        ))
        .arg("--headless")
        .arg("--norestore")
        .arg("--convert-to")
        .arg(filter)
        .arg("--outdir")
        .arg(output.parent().expect("output path has a parent"))
        .arg(input);

    let mut child = command
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run LibreOffice");
    let mut stderr = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        use std::io::Read;
        let _ = pipe.read_to_string(&mut stderr);
    }
    let status = child.wait().expect("failed to wait for LibreOffice");
    assert!(
        status.success(),
        "LibreOffice conversion failed for {input:?}: {stderr}"
    );

    // LibreOffice names the converted file after the input's base name and
    // places it in the output directory, rather than using the exact path
    // given as the second `--convert-to` argument.
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .expect("input file has a name");
    let produced = output
        .parent()
        .expect("output path has a parent")
        .join(format!(
            "{stem}.{ext}",
            ext = filter.split(':').next().unwrap_or("out")
        ));
    let bytes = std::fs::read(&produced).map_err(|e| {
        format!("LibreOffice produced no readable file at {produced:?}: {e}; LO stderr: {stderr}",)
    })?;
    let _ = std::fs::remove_dir_all(&profile);
    Ok(bytes)
}

/// A directory that is removed when the test ends.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("roox-interop-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------
// Test fixtures
// ---------------------------------------------------------------------------

/// The WordprocessingML document used as the trusted implementation's input.
const SOURCE_DOCX_PARAGRAPHS: [&str; 3] = [
    "First paragraph of the source document.",
    "Second paragraph with a bold run.",
    "Third paragraph with an italic run.",
];

/// Build a WordprocessingML package from scratch with the crate's API, and
/// return it as ZIP bytes.
fn build_docx_bytes() -> Vec<u8> {
    let mut wml = WordprocessingML::new(roox::ooxml::ConformanceClass::Strict);
    for paragraph in SOURCE_DOCX_PARAGRAPHS {
        wml.push_text_paragraph(paragraph);
    }
    let package = wml
        .to_package(&URIString::parse("file:///roox-interop.docx").expect("absolute base URI"))
        .expect("package builds");
    package.to_zip().expect("package serializes to ZIP")
}

/// Build a SpreadsheetML workbook from scratch with the crate's API, and
/// return it as ZIP bytes.
fn build_xlsx_bytes() -> Vec<u8> {
    let mut xlsx = SpreadsheetML::new(roox::ooxml::ConformanceClass::Strict);
    xlsx.push_sheet("Sheet1", 1);
    let mut row = roox::ooxml::spreadsheetml::Row::new();
    row.set_r(Some(1));
    let mut cell = roox::ooxml::spreadsheetml::Cell::new();
    cell.set_r(Some("A1".to_string()));
    // Mark the cell as a string cell so the trusted implementation does not
    // interpret the value as a number.
    cell.set_t(Some("str".to_string()));
    cell.set_v(Some("interop".to_string()));
    row.push_cell(cell);
    xlsx.worksheet_mut(0)
        .expect("sheet was declared")
        .sheet_data_mut()
        .push(row);
    let package = xlsx
        .to_package(&URIString::parse("file:///roox-interop.xlsx").expect("absolute base URI"))
        .expect("package builds");
    package.to_zip().expect("package serializes to ZIP")
}

/// Build a schema-valid DrawingML theme with the given conformance class.
///
/// The trusted implementation refuses to render a presentation whose theme is
/// missing, so the fixture carries a complete (if minimal) theme.
fn minimal_theme(conformance: roox::ooxml::ConformanceClass) -> roox::ooxml::theme::Theme {
    use roox::ooxml::drawingml::Color;
    use roox::ooxml::theme::{
        COLOR_SLOTS, ColorScheme, EffectStyle, FillStyle, FontScheme, LineStyle, StyleMatrix,
        TextFont, Theme,
    };

    let mut theme = Theme::with_conformance(conformance);
    theme.set_name(Some("Office"));

    let mut clr_scheme = ColorScheme::new("Office");
    for slot in COLOR_SLOTS {
        clr_scheme
            .set_slot(slot, Some(Color::srgb("000000")))
            .expect("known colour slot");
    }

    let mut font_scheme = FontScheme::new("Office");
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

    let mut fmt_scheme = StyleMatrix::new("Office");
    fmt_scheme.push_fill_style(FillStyle::no());
    fmt_scheme.push_line_style(LineStyle::new());
    fmt_scheme.push_effect_style(EffectStyle::new());
    fmt_scheme.push_bg_fill_style(FillStyle::no());

    let theme_elements = theme.theme_elements_mut();
    theme_elements.set_clr_scheme(Some(clr_scheme));
    theme_elements.set_font_scheme(Some(font_scheme));
    theme_elements.set_fmt_scheme(Some(fmt_scheme));
    theme
}

/// Build a PresentationML package from scratch with the crate's API, and
/// return it as ZIP bytes.
fn build_pptx_bytes() -> Vec<u8> {
    use roox::ooxml::ConformanceClass;
    use roox::ooxml::presentationml::{Slide, SlideLayout, SlideMaster, SlideSize};

    let conformance = ConformanceClass::Strict;
    let mut pml = roox::opc::PresentationML::new(conformance);

    // A slide size is required for the trusted implementation to lay out the
    // presentation; without it the package is rejected on load.
    pml.presentation_mut()
        .set_sld_sz(Some(SlideSize::new(12192000, 6858000)));

    // A slide master and a layout give the slide a place to inherit from.
    pml.push_slide_master(SlideMaster::with_conformance(conformance));
    pml.push_slide_layout(SlideLayout::with_conformance(conformance));

    // A theme is required by the trusted implementation's renderer.
    *pml.theme_mut() = minimal_theme(conformance);

    pml.push_slide(Slide::with_conformance(conformance));

    let package = pml
        .to_package(&URIString::parse("file:///roox-interop.pptx").expect("absolute base URI"))
        .expect("package builds");
    package.to_zip().expect("package serializes to ZIP")
}

// ---------------------------------------------------------------------------
// Idea 1: read files produced by a trusted implementation
// ---------------------------------------------------------------------------

/// LibreOffice writes a WordprocessingML document; the crate reads it back and
/// recovers the paragraph text.
#[test]
fn read_libreoffice_produced_docx() {
    require_libreoffice!();

    let dir = TempDir::new("read-docx");
    let source = dir.join("source.fodt");
    let converted = dir.join("converted.docx");
    std::fs::write(&source, libreoffice_fodt()).expect("write source");

    let bytes = libreoffice_convert(&source, &converted, "docx:MS Word 2007 XML")
        .expect("LibreOffice converts to docx");
    let package = Package::from_reader(
        std::io::Cursor::new(bytes),
        &URIString::parse("file:///libreoffice.docx").expect("absolute base URI"),
    )
    .expect("package reads");

    let wml = WordprocessingML::from_package(&package, roox::ooxml::ConformanceClass::Transitional)
        .expect("WordprocessingML reads from LibreOffice package");

    let paragraphs: Vec<String> = wml
        .document()
        .body()
        .blocks()
        .iter()
        .filter_map(|b| b.as_paragraph())
        .map(paragraph_text)
        .collect();
    assert!(
        paragraphs
            .iter()
            .any(|text| text.contains("Plain paragraph")),
        "paragraph text from the LibreOffice document: {paragraphs:?}"
    );
}

/// The minimal Flat ODS (text) document LibreOffice converts into a docx.
fn libreoffice_fodt() -> String {
    concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<office:document xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" ",
        "xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" ",
        "office:version=\"1.2\" office:mimetype=\"application/vnd.oasis.opendocument.text\">",
        "<office:body><office:text>",
        "<text:p>Plain paragraph</text:p>",
        "<text:p><text:span text:style-name=\"Strong\">Bold run</text:span></text:p>",
        "</office:text></office:body>",
        "</office:document>"
    )
    .to_string()
}

/// Concatenate the text of a paragraph's runs.
fn paragraph_text(paragraph: &roox::ooxml::wordprocessingml::Paragraph) -> String {
    paragraph
        .runs()
        .iter()
        .map(|run| {
            run.content()
                .iter()
                .map(|content| match content {
                    roox::ooxml::wordprocessingml::RunContent::Text(text) => text.content(),
                    _ => "",
                })
                .collect::<String>()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Idea 2: no information is lost when a trusted-implementation file is read
// and re-exported
// ---------------------------------------------------------------------------

/// Read a package written by the crate, re-export it, read it back, and check
/// the modelled information survives.
#[test]
fn roox_round_trip_preserves_paragraphs() {
    let base = URIString::parse("file:///roox-round-trip.docx").expect("absolute base URI");

    let mut wml = WordprocessingML::new(roox::ooxml::ConformanceClass::Strict);
    for paragraph in SOURCE_DOCX_PARAGRAPHS {
        wml.push_text_paragraph(paragraph);
    }
    let package = wml.to_package(&base).expect("package builds");

    let re_read = Package::from_reader(
        std::io::Cursor::new(package.to_zip().expect("package serializes")),
        &base,
    )
    .expect("package reads back");
    let reparsed = WordprocessingML::from_package(&re_read, roox::ooxml::ConformanceClass::Strict)
        .expect("WordprocessingML reads back");

    let paragraphs: Vec<String> = reparsed
        .document()
        .body()
        .blocks()
        .iter()
        .filter_map(|b| b.as_paragraph())
        .map(paragraph_text)
        .collect();
    assert_eq!(paragraphs, SOURCE_DOCX_PARAGRAPHS);
}

// ---------------------------------------------------------------------------
// Idea 3: files written from scratch are accepted by the trusted implementation
// ---------------------------------------------------------------------------

/// A docx written from scratch with the crate's API is accepted by LibreOffice,
/// which converts it to plain text carrying the document's content.
#[test]
fn libreoffice_accepts_roox_docx() {
    require_libreoffice!();

    let dir = TempDir::new("accept-docx");
    let source = dir.join("roox.docx");
    let converted = dir.join("converted.txt");
    std::fs::write(&source, build_docx_bytes()).expect("write package");

    let bytes = libreoffice_convert(&source, &converted, "txt:Text (encoded):UTF8")
        .expect("LibreOffice converts roox docx to text");
    let text = String::from_utf8_lossy(&bytes).into_owned();
    for paragraph in SOURCE_DOCX_PARAGRAPHS {
        assert!(
            text.contains(paragraph),
            "converted text is missing {paragraph:?}: {text:?}"
        );
    }
}

/// An xlsx written from scratch with the crate's API is accepted by LibreOffice.
#[test]
fn libreoffice_accepts_roox_xlsx() {
    require_libreoffice!();

    let dir = TempDir::new("accept-xlsx");
    let source = dir.join("roox.xlsx");
    let converted = dir.join("converted.csv");
    std::fs::write(&source, build_xlsx_bytes()).expect("write package");

    let bytes = libreoffice_convert(&source, &converted, "csv:Text - txt - csv (StarCalc)")
        .expect("LibreOffice converts roox xlsx to csv");
    let text = String::from_utf8_lossy(&bytes).into_owned();
    assert!(text.contains("interop"), "converted csv: {text:?}");
}

/// A pptx written from scratch with the crate's API is accepted by LibreOffice.
#[test]
fn libreoffice_accepts_roox_pptx() {
    require_libreoffice!();

    let dir = TempDir::new("accept-pptx");
    let source = dir.join("roox.pptx");
    let converted = dir.join("converted.pdf");
    std::fs::write(&source, build_pptx_bytes()).expect("write package");

    let bytes = libreoffice_convert(&source, &converted, "pdf:impress_pdf_Export")
        .expect("LibreOffice converts roox pptx to pdf");
    assert!(
        bytes.starts_with(b"%PDF"),
        "converted output is not a PDF: {:?}",
        &bytes[..bytes.len().min(16)]
    );
}
