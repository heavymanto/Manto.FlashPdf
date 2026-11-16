// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Internal document model and WordprocessingML parser
//! (interface I-02): the vocabulary the whole pipeline speaks.
//!
//! The model is **faithful to the format, not to editing** (I-02
//! principle 1): it represents what the `.docx` declares, with no
//! mutation API. What is not supported is not hidden: it becomes
//! an [`UnsupportedFeature`] that the engine reads to decide the
//! fallback (principles 2 and 3). Units are the typed values of
//! [`mantoconvert_units`] (I-11, ADR-0001): twips, half points, EMU never
//! mix by accident.
//!
//! Status: the vocabulary landed in T06; the body parser
//! [`parse`] and the R-13 text extract
//! [`Document::text_paragraphs`](crate::Document::text_paragraphs)
//! landed in T07. Style resolution (T08) and the rest of the
//! pipeline come next.

mod document;
mod error;
mod extract;
mod image;
mod paragraph;
mod parser;
mod run;
mod table;
mod unsupported;

pub use document::{
    Block, ColumnLayout, DocProperties, Document, HeaderFooterPart, HeadersFooters, Margins,
    NoteEntry, NoteKind, Orientation, PageSetup, Section,
};
pub use error::ModelError;
pub use extract::ParagraphText;
pub use image::{
    AnchorAxis, AnchorPosition, Dimensions, ImageRef, PosOrAlign, RelativeFrom, WrapKind,
};
pub use paragraph::{
    Alignment, BorderBottom, Indent, LineSpacing, NumberingRef, Paragraph, ParagraphProps,
    TabAlignment, TabLeader, TabStop,
};
pub use parser::parse;
pub use run::{
    BreakKind, Color, FieldRef, FootnoteId, Hyperlink, Run, RunContent, RunProps, ThemeFontKind,
    Textbox, TextboxPosition, TextboxRelative,
    UnderlineStyle, VertAlign,
};
pub use table::{
    Border, BorderStyle, Table, TableBorders, TableCell, TableProps, TableRow, TableWidth, VMerge,
};
pub use unsupported::{Feature, SkippedElement, Stage, UnsupportedFeature};
