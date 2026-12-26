# roox - Office Open XML implementation for Rust.

This crate reads and writes Office Open XML (OOXML) conforming to
ISO/IEC 29500. The implementation strategy is to start with a minimal
subset and grow the specification coverage with each release.

Implemented so far:

- Open Packaging Conventions (ISO/IEC 29500-2, Part 2):
  [`Package`] — a ZIP-based OPC package model with content types and
  relationships, with XML parts validated against RELAX NG schemas —
  [`ContentTypes`], [`Relationships`], [`Part`], and the core properties
  [`CoreProperties`] (including the [`W3CDTF`] date type).
- WordprocessingML (ISO/IEC 29500-1, Clause 22): the
  [WordprocessingML](https://docs.rs/roox/latest/roox/opc/struct.WordprocessingML.html)
  OPC bridge (`word/document.xml`) and the main-document model in
  [`roox::ooxml::wordprocessingml`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/index.html):
  body blocks (paragraphs and nested tables), paragraph properties,
  inline children of a paragraph (runs, hyperlinks, run-level structured
  document tags, and bookmark start/end markers), runs with the complete
  `w_EG_RunInnerContent` and `w_EG_RPrBase` content (including DrawingML
  `w:drawing` shapes and pictures), and section properties. Both strict and
  transitional conformance classes are supported, validated against the
  embedded RELAX NG schemas. The styles part (`word/styles.xml`) is modelled
  as [`Styles`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.Styles.html)
  with
  [`Style`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.Style.html),
  [`DocDefaults`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.DocDefaults.html),
  and
  [`LatentStyles`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.LatentStyles.html);
  the numbering part (`word/numbering.xml`) is modelled as
  [`Numbering`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.Numbering.html)
  with
  [`AbstractNum`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.AbstractNum.html),
  [`Lvl`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.Lvl.html),
  [`Num`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.Num.html),
  and
  [`NumPicBullet`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.NumPicBullet.html);
  the footnotes part (`word/footnotes.xml`) and the endnotes part
  (`word/endnotes.xml`) are modelled as
  [`Footnotes`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.Footnotes.html)
  and
  [`Endnotes`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.Endnotes.html),
  both holding
  [`FootnoteEndnote`](https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.FootnoteEndnote.html)
  definitions (`w:footnote` / `w:endnote`) of block-level content; the
  settings part (`word/settings.xml`), the comments part
  (`word/comments.xml`), the header and footer parts, the font table part,
  the Web Settings part, the glossary document part, and the mail-merge
  recipient data part are bridged by the
  [WordprocessingML](https://docs.rs/roox/latest/roox/opc/struct.WordprocessingML.html)
  OPC driver.
- SpreadsheetML (ISO/IEC 29500-1, Clause 18): the
  [SpreadsheetML](https://docs.rs/roox/latest/roox/opc/struct.SpreadsheetML.html)
  OPC bridge (`xl/workbook.xml`) with the workbook, worksheet, shared string
  table, styles, theme, comments, and chart parts modelled in
  [`roox::ooxml::spreadsheetml`](https://docs.rs/roox/latest/roox/ooxml/spreadsheetml/index.html)
  and
  [`roox::ooxml::drawingml_chart`](https://docs.rs/roox/latest/roox/ooxml/drawingml_chart/index.html).
- PresentationML (ISO/IEC 29500-1, Clause 19): the
  [PresentationML](https://docs.rs/roox/latest/roox/opc/struct.PresentationML.html)
  OPC bridge (`ppt/presentation.xml`) with the presentation, slide,
  slide layout, slide master, notes master, notes slide, handout master,
  view properties, presentation properties, comments, comment authors,
  user-defined tags, slide synchronization data, and theme parts modelled
  in
  [`roox::ooxml::presentationml`](https://docs.rs/roox/latest/roox/ooxml/presentationml/index.html).
- DrawingML (`w:drawing` content): the
  [Drawing](https://docs.rs/roox/latest/roox/ooxml/drawingml/struct.Drawing.html)
  model with `wp:inline` and `wp:anchor` shapes and pictures; unmodeled
  content is preserved losslessly as
  [`roox::ooxml::drawingml::Fragment`](https://docs.rs/roox/latest/roox/ooxml/drawingml/struct.Fragment.html).
  The DrawingML theme part (`a:theme`) is modelled as
  [`Theme`](https://docs.rs/roox/latest/roox/ooxml/theme/struct.Theme.html).

## Example

Creating a SpreadsheetML workbook:

```
use roox::ooxml::ConformanceClass;
use roox::opc::spreadsheetml::SpreadsheetML;

let base = anyxml::uri::URIString::parse("file:///example.xlsx").unwrap();
let mut doc = SpreadsheetML::new(ConformanceClass::Strict);
doc.push_sheet("Sheet1", 1);

let _package = doc.to_package(&base).unwrap();
```

Creating a WordprocessingML document:

```
use roox::ooxml::ConformanceClass;
use roox::opc::wordprocessingml::WordprocessingML;

let base = anyxml::uri::URIString::parse("file:///example.docx").unwrap();
let doc = WordprocessingML::text(ConformanceClass::Strict, "Hello, World.");
let _package = doc.to_package(&base).unwrap();
```

Creating a PresentationML presentation:

```
use roox::ooxml::ConformanceClass;
use roox::opc::presentationml::PresentationML;

let base = anyxml::uri::URIString::parse("file:///example.pptx").unwrap();
let mut doc = PresentationML::new(ConformanceClass::Strict);

let _package = doc.to_package(&base).unwrap();
```

[`Package`]: https://docs.rs/roox/latest/roox/opc/struct.Package.html
[`ContentTypes`]: https://docs.rs/roox/latest/roox/opc/struct.ContentTypes.html
[`Relationships`]: https://docs.rs/roox/latest/roox/opc/struct.Relationships.html
[`Part`]: https://docs.rs/roox/latest/roox/opc/struct.Part.html
[`CoreProperties`]: https://docs.rs/roox/latest/roox/opc/struct.CoreProperties.html
[`W3CDTF`]: https://docs.rs/roox/latest/roox/opc/struct.W3CDTF.html
[`roox::ooxml::wordprocessingml`]: https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/index.html
[`roox::ooxml::Document`]: https://docs.rs/roox/latest/roox/ooxml/wordprocessingml/struct.Document.html
[`Drawing`]: https://docs.rs/roox/latest/roox/ooxml/drawingml/struct.Drawing.html
[`roox::ooxml::drawingml::Fragment`]: https://docs.rs/roox/latest/roox/ooxml/drawingml/struct.Fragment.html