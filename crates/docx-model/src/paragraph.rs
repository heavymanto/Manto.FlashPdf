// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Paragraph vocabulary (I-02): the paragraph, its formatting
//! properties (R-02, R-05), numbering references (decision 9) and
//! tab stops.

use crate::run::Run;
use mrp_units::Twips;

/// A paragraph of the body (I-02).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Paragraph {
    /// Style id; resolution belongs to `docx-styles` (I-03).
    pub style_id: Option<String>,
    /// Direct formatting (merged with the style later).
    pub props: ParagraphProps,
    /// Run sequence.
    pub runs: Vec<Run>,
}

/// Direct paragraph formatting (I-02). Every field is optional:
/// `None` means "inherit from the style chain".
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParagraphProps {
    /// Horizontal alignment of the lines.
    pub alignment: Option<Alignment>,
    /// Line spacing rule (R-02).
    pub line_spacing: Option<LineSpacing>,
    /// Space before the paragraph.
    pub spacing_before: Option<Twips>,
    /// Space after the paragraph.
    pub spacing_after: Option<Twips>,
    /// Indentation, including hanging/first-line (R-05).
    pub indent: Option<Indent>,
    /// `w:contextualSpacing`: no spacing between same-style
    /// paragraphs.
    pub contextual_spacing: bool,
    /// Force the paragraph onto a new page.
    pub page_break_before: bool,
    /// Keep the last line with the next paragraph.
    pub keep_with_next: bool,
    /// Widow/orphan control (`w:widowControl`). `None` = inherit.
    pub widow_control: Option<bool>,
    /// List membership (`w:numPr`, decision 9): parsed now,
    /// rendered later.
    pub numbering: Option<NumberingRef>,
    /// Tab stops (decision 9): ready for T07/T11.
    pub tabs: Vec<TabStop>,
}

/// Horizontal alignment (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Alignment {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// Line spacing rule (I-02, R-02).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineSpacing {
    /// Fixed line height: leading in twips.
    Exact(Twips),
    /// Minimum line height; more if the content needs it.
    AtLeast(Twips),
    /// Multiple of single line spacing (e.g. 1.15). `f32` on
    /// purpose: the XML value is a decimal like `1.15` in
    /// 240ths of a line; exact rendering math happens later.
    Multiple(f32),
}

/// Paragraph indentation (I-02, R-05). All optional: `None` =
/// inherit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Indent {
    /// Left indent.
    pub left: Option<Twips>,
    /// Right indent.
    pub right: Option<Twips>,
    /// First line indented further to the right.
    pub first_line: Option<Twips>,
    /// First line pulled back to the left (hanging indent).
    pub hanging: Option<Twips>,
}

/// Reference to a list numbering definition (I-02 decision 9):
/// `w:numPr` is parsed now, list rendering comes after the MVP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberingRef {
    /// Numbering instance id (`w:numId`).
    pub num_id: u32,
    /// Level within the numbering (0-based).
    pub level: u32,
}

/// One tab stop of a paragraph (I-02 decision 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabStop {
    /// Position of the stop, from the left text edge.
    pub position: Twips,
    /// How text aligns at the stop.
    pub alignment: TabAlignment,
    /// Leader character filling the space before the stop.
    pub leader: Option<TabLeader>,
}

/// Tab stop alignment (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum TabAlignment {
    #[default]
    Left,
    Center,
    Right,
    Decimal,
    Bar,
}

/// Tab leader character (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum TabLeader {
    #[default]
    None,
    Dots,
    Hyphens,
    Underscore,
}
