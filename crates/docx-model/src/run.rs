// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Run vocabulary (I-02): runs, run formatting, and the run content
//! kinds (text, breaks, tabs, images, hyperlinks, fields, footnote
//! references).

use crate::image::ImageRef;
use mrp_units::HalfPoints;

/// A run: one sequence of text with uniform formatting (I-02).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    /// Style id; resolution belongs to `docx-styles` (I-03).
    pub style_id: Option<String>,
    /// Direct character formatting.
    pub props: RunProps,
    /// What the run contains.
    pub content: Vec<RunContent>,
}

/// Direct character formatting (I-02). Every field is optional:
/// `None` means "inherit from the style chain".
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunProps {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<UnderlineStyle>,
    /// Requested font family; substitution happens in `fonts`
    /// (R-10).
    pub font_family: Option<String>,
    /// Font size in half points (24 = 12 pt).
    pub font_size: Option<HalfPoints>,
    /// Text color.
    pub color: Option<Color>,
    /// Highlight background color.
    pub highlight: Option<Color>,
    /// Superscript/subscript: parsed now, rendered post-MVP
    /// (reported as `Feature::VertAlign`).
    pub vert_align: Option<VertAlign>,
}

/// One piece of run content (I-02). Non-exhaustive: the parser
/// maps unknown run content to `Feature::Other`, and future kinds
/// (e.g. drawings) may join without a breaking change.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum RunContent {
    /// Literal text. Unicode-clean UTF-8, no normalization (I-02
    /// principle 5).
    Text(String),
    /// A line/page/column break.
    Break(BreakKind),
    /// A tab character.
    Tab,
    /// An image reference (inline is the MVP).
    Image(ImageRef),
    /// A hyperlink with its own runs (decision 10).
    Hyperlink(Hyperlink),
    /// A dynamic field reference: parsed, rendered post-MVP.
    Field(FieldRef),
    /// A footnote reference: parsed, rendered post-MVP.
    FootnoteRef(FootnoteId),
}

/// Break kinds inside a run (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BreakKind {
    /// Soft line break (`w:br` without type).
    Line,
    /// Hard page break.
    Page,
    /// Column break.
    Column,
}

/// Underline styles (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnderlineStyle {
    Single,
    Double,
    Dotted,
    Dashed,
    Wavy,
}

/// Vertical alignment of the run (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum VertAlign {
    Superscript,
    Subscript,
}

/// An RGB color (I-02 minor type, decision 6). No alpha:
/// WordprocessingML text colors are opaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// A hyperlink with its own runs (I-02 decision 10).
#[derive(Debug, Clone, PartialEq)]
pub struct Hyperlink {
    /// External URL (via relationship) or internal anchor.
    pub target: String,
    /// True when the target came from an external relationship
    /// (I-01 `TargetMode`).
    pub external: bool,
    /// The visible content of the link.
    pub runs: Vec<Run>,
}

/// Reference to a dynamic field (I-02): the raw instruction (e.g.
/// `PAGE`), resolved by the engine in a later phase.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldRef {
    /// Field instruction as written in the document.
    pub instruction: String,
}

/// Footnote identity: the `w:id` of the footnote part entry (I-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FootnoteId(pub u32);
