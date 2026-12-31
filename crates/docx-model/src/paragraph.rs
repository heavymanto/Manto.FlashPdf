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

//! Paragraph vocabulary (I-02): the paragraph, its formatting
//! properties (R-02, R-05), numbering references (decision 9) and
//! tab stops.

use crate::run::{Color, Run};
use crate::table::BorderStyle;
use mantoconvert_units::Twips;

/// A paragraph of the body (I-02).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Paragraph {
    /// Style id; resolution belongs to `docx-styles` (I-03).
    pub style_id: Option<String>,
    /// Direct formatting (merged with the style later).
    pub props: ParagraphProps,
    /// The paragraph-MARK run (`w:pPr/w:rPr`, I-02 amendment T28m,
    /// law M1): the direct character formatting of the pilcrow.
    /// The single line of an EMPTY paragraph resolves it through
    /// the ordinary run cascade (mark > style > docDefaults); a
    /// nonempty paragraph never reads it. Direct-only: a
    /// style-declared mark does not join the cascade (declared
    /// lacuna - the acts declare it in the document part).
    pub mark: Option<Run>,
    /// The change-bar flag (DOCX-NEW causa 19, law L-CHANGE-BAR):
    /// this paragraph carries a tracked change - a run-level
    /// revision, a moved fragment, or a deleted/inserted pilcrow in
    /// the mark rPr. The golden L4-70 draws one 0.1 pt vertical bar
    /// per changed paragraph; the pilcrow-only paragraphs draw it
    /// too.
    pub mark_revision: bool,
    /// The L-C2 flag (DOCX-NEW causa C2): this paragraph FOLLOWS a
    /// TOC field in document order. On such documents LibreOffice
    /// resolves the direct `w:spacing` before/after of the
    /// style-carrying paragraphs from the STYLE chain, ignoring the
    /// direct values (measured on the golden: a Heading3 direct
    /// before=280 renders as the style's 320 - fixed even at
    /// before=2000 - and a Heading2 direct after=80 as the style's
    /// 120; a PAGE field does not trigger, the TOC field does even
    /// unbalanced, and paragraphs without a resolved style keep
    /// their direct spacing). `docx-styles` honors the flag at
    /// `resolve_paragraph`.
    pub after_toc_field: bool,
    /// Run sequence.
    pub runs: Vec<Run>,
}

/// Paragraph frame (`w:framePr`, I-02 amendment L-DIAG-210): the
/// absolute or margin-relative placement of a paragraph taken out of
/// the flow. Each field is optional; the style chain fills the gaps
/// (the Briefdatum shape carries x/y/wrap directly, the size and the
/// anchors from the style).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FrameProps {
    /// Frame width in twips (`w:w`).
    pub width: Option<Twips>,
    /// Frame height in twips (`w:h`).
    pub height: Option<Twips>,
    /// Horizontal position in twips (`w:x`), from the anchor.
    pub x: Option<Twips>,
    /// Vertical position in twips (`w:y`), from the anchor.
    pub y: Option<Twips>,
    /// Horizontal anchor: `page`, `margin` or `text`.
    pub h_anchor: Option<String>,
    /// Vertical anchor: `page`, `margin` or `text`.
    pub v_anchor: Option<String>,
    /// Text wrapping (`w:wrap`): `notBeside`, `around`, ...
    pub wrap: Option<String>,
    /// Horizontal alignment within the anchor (`w:xAlign`): `left`,
    /// `center`, `right`. L-DIAG-093-B: the footer frame's x follows
    /// it (right = the right margin), the body frame ignores it.
    pub x_align: Option<String>,
    /// Vertical alignment within the anchor (`w:yAlign`).
    pub y_align: Option<String>,
    /// How the height binds (`w:hRule`): `exact`, `atLeast` or `auto`.
    pub height_rule: Option<String>,
    /// Distance of the text at the sides, in twips (`w:hSpace`).
    pub h_space: Option<Twips>,
    /// Distance of the text above and below, in twips (`w:vSpace`).
    pub v_space: Option<Twips>,
    /// The frame is a drop cap (`w:dropCap`: `drop` or `margin`).
    pub drop_cap: Option<String>,
    /// The lines a drop cap spans (`w:lines`).
    pub lines: Option<u32>,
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
    /// paragraphs. G3 (law L-CTX-BEFORE, batch 16, `TMP\g3\
    /// consentement\verbale.md` law D1, the L-PBB-DIRECT pattern):
    /// an explicit off is a VALUE - `Some(false)` direct suppresses
    /// a style-declared on; `None` (absent) inherits the chain. The
    /// engine normalizes the merged flag (`unwrap_or(false)`).
    pub contextual_spacing: Option<bool>,
    /// `w:snapToGrid` (I-02 amendment, R-37): an explicit off takes the
    /// paragraph off the document grid; `None` inherits the chain.
    pub snap_to_grid: Option<bool>,
    /// `w:suppressAutoHyphens` (law L-HYPHENATE, R-47).
    pub suppress_auto_hyphens: Option<bool>,
    /// Force the paragraph onto a new page. `None` = inherit from
    /// the style chain; `Some(false)` is the explicit OFF Word
    /// writes on the first part after the document start (G3 batch
    /// 15, law L-PBB-DIRECT: the direct off suppresses a
    /// style-declared break - the L4-105 "Index" shape; probes in
    /// `TMP\g3\wt-pbb-direct\passo0.txt`, bidirectional).
    pub page_break_before: Option<bool>,
    /// Keep the last line with the next paragraph.
    pub keep_with_next: bool,
    /// The change-bar flag (causa 19, L-CHANGE-BAR): raised by the
    /// parser for a paragraph carrying any tracked change.
    pub mark_revision: bool,
    /// Keep all lines of the paragraph on one page (`w:keepLines`,
    /// R-12 D7; I-02 amendment T11b). Plain flag like
    /// `keep_with_next`: an explicit off cannot suppress a chain
    /// declaration (OR merge, declared T08 limitation).
    pub keep_lines: bool,
    /// Paragraph frame (`w:framePr`, I-02 amendment L-DIAG-210, ratifica
    /// differita). `None` = inherit from the style chain.
    pub frame: Option<FrameProps>,
    /// Widow/orphan control (`w:widowControl`). `None` = inherit.
    pub widow_control: Option<bool>,
    /// List membership (`w:numPr`, decision 9): parsed now,
    /// rendered later.
    pub numbering: Option<NumberingRef>,
    /// Tab stops (decision 9): ready for T07/T11.
    pub tabs: Vec<TabStop>,
    /// Bottom paragraph border (`w:pBdr/w:bottom`, I-02 amendment
    /// of 11 Nov 2026): feeds the paragraph-boundary step (R-04
    /// section 4.1 errata). `None` = inherit from the style chain.
    pub border_bottom: Option<BorderBottom>,
    /// Top paragraph border (`w:pBdr/w:top`, L-SSIM-136-P41 law
    /// L-BORDERTOP, I-02 amendment pending ratification): feeds the
    /// arriving-side term of the paragraph boundary. `None` = inherit.
    pub border_top: Option<BorderBottom>,
    /// Left paragraph border (`w:pBdr/w:left`, law L-PBDRSIDE, R-26):
    /// drawing only, the text keeps its place. `None` = inherit.
    pub border_left: Option<Box<BorderBottom>>,
    /// Right paragraph border (`w:pBdr/w:right`), same contract.
    pub border_right: Option<Box<BorderBottom>>,
    /// The paragraph itself declares `w:pBdr/w:between`, whatever its value
    /// (law L-PBDRBETWEEN, R-26, I-02 amendment). The rule is not drawn.
    pub border_between: bool,
    /// A style or the document defaults declare `w:between` (law
    /// L-PBDRBETWEEN, R-26, I-02 amendment).
    pub border_between_inherited: bool,
    /// The direct `w:ind` in characters (law L-INDCHARS, R-05, I-02
    /// amendment).
    pub indent_chars: IndentChars,
    /// The fill behind the paragraph (`w:shd`, law L-PARASHD, R-26).
    /// `None` = inherit.
    pub shading: Option<ParagraphFill>,
    /// ERRATA L-LISTSPACING (batch 10, `TMP\g3\lsp-errata\
    /// verbale-passo0.md`): `w:beforeAutospacing` declared on this
    /// paragraph's `w:spacing`. `Some` means PRESENT - the value is
    /// inert for the list boundary (LibreOffice ignores it: "0"
    /// activates the auto mode too, matrix auto0-both == auto1-both)
    /// and is carried for the record (the ="1" HTML constant is the
    /// declared L-AUTOSPACE follow-up). In the auto mode the term
    /// drops at a same-list boundary and keeps its declared value
    /// elsewhere.
    pub before_autospacing: Option<bool>,
    /// `w:afterAutospacing`, same contract as
    /// [`ParagraphProps::before_autospacing`].
    pub after_autospacing: Option<bool>,
    /// The paragraph's own `w:spacing` declares `w:before` (not
    /// inherited from the style). Under an inherited active
    /// `beforeAutospacing`, LibreOffice keeps this declared term
    /// instead of the HTML constant (verbale L4-136, probes
    /// `TMP\l-ssim-083-136\probe1`).
    pub before_declared_directly: bool,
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
    /// `distribute` (R-03, L-DISTRIBUTE): every line is justified,
    /// the last one of the paragraph too.
    Distribute,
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

/// The `w:leftChars`, `w:firstLineChars` and `w:hangingChars` of a `w:ind`,
/// in hundredths of a character (law L-INDCHARS, R-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IndentChars {
    /// `w:leftChars`.
    pub left: Option<i32>,
    /// `w:firstLineChars`.
    pub first_line: Option<i32>,
    /// `w:hangingChars`.
    pub hanging: Option<i32>,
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

/// The bottom paragraph border (I-02 amendment, 11 Nov 2026):
/// only what the paragraph-boundary step of R-04 section 4.1
/// (errata) needs. The vertical contribution in layout is
/// `space_pt + width_eighths / 8` points; `Nil` contributes
/// nothing. Not `Copy`: the style can carry `BorderStyle::Other`.
/// The other sides stay out of MVP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorderBottom {
    /// Border style; reuses the table enum. `Nil` is the explicit
    /// "no border" and, as a value, suppresses a lower
    /// declaration in the cascade (R-01 par. 4.5).
    pub style: BorderStyle,
    /// Line width in eighths of a point (`w:sz`, 8 = 1 pt).
    pub width_eighths: u8,
    /// Gap between border and text in points (`w:space`).
    pub space_pt: u8,
    /// Border color (`w:color`, I-02 amendment 12 Nov 2026): the
    /// run-color law D7 - `w:val` wins, `auto` and a bare
    /// `w:themeColor` leave it undeclared. `None` means the Word
    /// default (black) at drawing time.
    pub color: Option<Color>,
}

/// The fill a `w:shd` declares for a paragraph (law L-PARASHD, R-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParagraphFill {
    /// A plain `auto`: no fill, whatever the style says.
    Clear,
    /// The colour the pattern gives as a whole.
    Solid(Color),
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
    /// Position of the stop, from the LEFT PAGE MARGIN of the
    /// paragraph's own section (T18c errata, ratifica differita:
    /// a paragraph indent does not shift it).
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
    /// C3c (G3, law L-STYLETABS): `w:val="clear"` removes the
    /// inherited stop at its position - the cascade consumes it in
    /// the merge, it never survives into a resolved vocabulary
    /// (the engine filters read `Right`/`Left` only).
    Clear,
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
