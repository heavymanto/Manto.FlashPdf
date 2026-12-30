// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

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
mod fonttable;
mod image;
mod line_dash;
mod math;
mod paragraph;
mod parser;
mod run;
mod table;
mod unsupported;

pub use document::{
    AutoHyphenation, Block, ColumnLayout, DocProperties, Document, FootnoteNumRestart,
    HeaderFooterPart, HeadersFooters, LineNumberRestart, LineNumbering, Margins, NoteEntry,
    NoteKind, Orientation, PageBorderSide, PageBorders, PageNumFmt, PageSetup, Section,
    SectionBreakKind,
};
pub use error::ModelError;
pub use extract::ParagraphText;
pub use fonttable::{FontFamilyClass, FontPitch, FontTableFont};
pub use image::{
    AnchorAxis, AnchorPosition, AnchorWrap, Dimensions, ImageRef, PosOrAlign, RelativeFrom,
    SrcRect, WrapKind,
};
pub use line_dash::{LineCap, LineDash};
pub use math::{MathNode, MathZone};
pub use paragraph::{
    Alignment, BorderBottom, FrameProps, Indent, IndentChars, LineSpacing, NumberingRef, Paragraph,
    ParagraphFill, ParagraphProps, TabAlignment, TabLeader, TabStop,
};
pub use parser::parse;
pub use run::{
    BreakKind, CheckBox, Color, Connector, FieldRef, FontHint, FootnoteId, Hyperlink, LineEnd,
    LineEndShape, LineEndSize, PositionalTab, PtabAlignment, PtabRelative, Revision, RevisionKind,
    Run, RunContent, RunProps, Shadow, TextWarp, Textbox, TextboxPosition, TextboxRelative,
    ThemeFontKind, UnderlineStyle, VertAlign, VmlFreeform, VmlGroupTransform, VmlStroke, WpgLine,
};
pub use table::{
    Border, BorderStyle, CellBorderDecls, CellMarginDecls, FloatSide, FloatingTableProps,
    HeightRule, HorzAnchor, Table, TableAlignment, TableBorders, TableCell, TableLook, TableProps,
    TableRow, TableWidth, TextDirection, TrHeight, VAlign, VMerge, VertAnchor,
};
pub use unsupported::{Feature, SkippedElement, Stage, UnsupportedFeature};
