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

//! Document-level vocabulary (I-02): the document, its sections
//! and their page setup, the block enum, and the core properties
//! that flow into the PDF metadata.

use std::collections::BTreeMap;

use crate::fonttable::FontTableFont;
use crate::paragraph::Paragraph;
use crate::run::Color;
use crate::table::Table;
use crate::unsupported::{SkippedElement, UnsupportedFeature};
use mantoconvert_units::Twips;

/// The whole document, as left by the parser (I-02). Immutable
/// after construction, `Send + Sync`: every downstream stage reads
/// it from many threads if it wants.
///
/// Invariants **guaranteed by the parser** (T07), not by this
/// constructor: `sections` is never empty, every `ImageRef.part`
/// exists in the package, nesting depth within the limit, every
/// `Hyperlink` has at least one run. `from_parts` builds what it
/// is given: the model is a vocabulary, validation lives upstream.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    /// Document sections, in order. Never empty when parsed (T07).
    pub sections: Vec<Section>,
    /// Core properties that flow into the PDF metadata.
    pub properties: DocProperties,
    /// Unsupported features found by the parser.
    unsupported: Vec<UnsupportedFeature>,
    /// Allowlisted benign elements skipped, with counts.
    skipped: Vec<SkippedElement>,
    /// The header/footer parts referenced by some section, by
    /// canonical part name (T20a, R-09 slice): parsed with the run
    /// vocabulary, composed by the engine. A referenced part
    /// missing from the package never lands here (documented gap).
    pub header_footer_parts: BTreeMap<String, HeaderFooterPart>,
    /// The footnote entries of the `word/footnotes.xml` part, in
    /// part order (T21a, R-09 slice): the separator boilerplate
    /// included, the paragraphs parsed with the run vocabulary. The
    /// note areas render in T21b; the engine walk owns the honest
    /// reason at the carrying paragraph.
    pub footnotes: Vec<NoteEntry>,
    /// The endnote entries of the `word/endnotes.xml` part (T21a):
    /// the endnote twin of [`footnotes`](Self::footnotes).
    pub endnotes: Vec<NoteEntry>,
    /// Whether `w:evenAndOddHeaders` is switched on in
    /// `word/settings.xml` (T28d, law HF-L2): with the flag on, the
    /// even pages use the `even` header/footer references; without
    /// it the references stay inert (ECMA-376 - the DOCK-ADV shape,
    /// where Word writes even references the settings never
    /// activate). `from_parts` defaults the flag off; the parser
    /// sets it after reading the settings part.
    pub even_and_odd_headers: bool,
    /// The `w:compatSetting w:name="compatibilityMode"` value
    /// (T28x-e, I-02 amendment): the Word compatibility generation.
    /// From mode 15 on, the justified break owns the compression
    /// budget (the LibreOffice law); the corpus generator writes
    /// mode 14, so the budget never fires there. `from_parts`
    /// defaults it to `None`; the parser sets it after reading the
    /// settings part.
    pub compatibility_mode: Option<u32>,
    /// The `w:defaultTabStop` value of `word/settings.xml` in twips
    /// (DOCX-NEW causa 13, law L-NUMTAB): the step of the default
    /// tab grid the numbering tab lands on - the declared value (the
    /// DOCX-NEW corpus splits between 708 and 720; the parametric
    /// probe measures the grid following the declaration exactly).
    /// `from_parts` defaults it to `None` - the caller then applies
    /// LibreOffice's metric fallback (1.25 cm = 709 tw, the c9 probe
    /// evidence); the parser sets it after reading the settings part,
    /// to 720 when the part does not declare it (L-TABSTEP, R-20).
    pub default_tab_stop: Option<u32>,
    /// What `word/settings.xml` asks of the division of words; `None`
    /// without `w:autoHyphenation` (law L-HYPHENATE, R-47).
    pub auto_hyphenation: Option<AutoHyphenation>,
    /// Whether `w:doNotUseHTMLParagraphAutoSpacing` is switched on
    /// (G3, law L-SPACINGSUM): with the flag, the paragraph
    /// boundary step sums `after_A + before_B` instead of the max
    /// (R-04 D1 without it). `from_parts` defaults it off; the
    /// parser sets it after reading the settings part.
    pub do_not_use_html_paragraph_auto_spacing: bool,
    /// Whether the document was saved in the web view (`w:view`, law
    /// L-WEBSPACE): its automatic spacing is much smaller.
    pub web_view: bool,
    /// Whether `w:splitPgBreakAndParaMark` is switched on (law
    /// L-SPLITBREAK, R-40): the mark after a closing page break keeps
    /// its line on the new page.
    pub split_page_break: bool,
    /// Whether the settings carry `w:balanceSingleByteDoubleByteWidth`
    /// (law L-BALANCESPACE, R-10): the spaces of an East Asian font are
    /// half an em wide.
    pub balance_space_width: bool,
    /// The tracked-change authors in order of FIRST APPEARANCE
    /// (DOCX-NEW causa 19, law L-PALETTE): the palette color of a
    /// revision mark is decided by the author's index here - the
    /// body parses first, the parts append their new authors after
    /// (deduplicated by name). `from_parts` defaults it empty.
    pub revision_authors: Vec<String>,
    /// The font voices of `word/fontTable.xml` (G3 L-FONTTABLE
    /// (b), I-02 amendment): one entry per declared family, the
    /// main part first and the glossary table filling the names it
    /// does not carry. `from_parts` defaults it empty; the parser
    /// sets it after reading the part (an absent or malformed part
    /// reads as empty - the settings shape, metadata never refuses
    /// a document).
    pub font_table: Vec<FontTableFont>,
}

impl Document {
    /// Assemble a document from its parts. The parser (T07) is the
    /// intended caller; tests use it to build documents directly.
    pub fn from_parts(
        sections: Vec<Section>,
        properties: DocProperties,
        unsupported: Vec<UnsupportedFeature>,
        skipped: Vec<SkippedElement>,
        header_footer_parts: BTreeMap<String, HeaderFooterPart>,
        footnotes: Vec<NoteEntry>,
        endnotes: Vec<NoteEntry>,
    ) -> Self {
        Self {
            sections,
            properties,
            unsupported,
            skipped,
            header_footer_parts,
            footnotes,
            endnotes,
            even_and_odd_headers: false,
            compatibility_mode: None,
            default_tab_stop: None,
            auto_hyphenation: None,
            do_not_use_html_paragraph_auto_spacing: false,
            web_view: false,
            split_page_break: false,
            balance_space_width: false,
            revision_authors: Vec::new(),
            font_table: Vec::new(),
        }
    }

    /// One fontTable voice, folded (trim + lowercase, the R-10
    /// par. 4.2 normalization): the declaration whose name matches
    /// the requested family, main part first.
    pub fn font_table_entry(&self, family: &str) -> Option<&FontTableFont> {
        let key = family.trim().to_lowercase();
        self.font_table.iter().find(|font| font.key() == key)
    }

    /// Unsupported features found by the parser (stage Parser).
    /// The fallback list is composed by the engine, merging
    /// parser, layout and its own contributions (decision 7).
    pub fn unsupported_features(&self) -> &[UnsupportedFeature] {
        &self.unsupported
    }

    /// Allowlisted benign elements skipped by the parser, with
    /// counts (decision 8): transparency for the report.
    pub fn skipped_elements(&self) -> &[SkippedElement] {
        &self.skipped
    }
}

/// One section of the document (I-02): page setup, header/footer
/// references and the section's body.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// Page format, orientation and margins.
    pub page: PageSetup,
    /// Header/footer part references; the referenced parts are
    /// parsed with the run vocabulary (T20a, R-09 slice).
    pub headers_footers: HeadersFooters,
    /// `w:titlePg` (T20a, law L2): suppresses the default
    /// header/footer on the first page of this section.
    pub title_page: bool,
    /// Column layout (T22a): the equal-width grid is modeled; the
    /// explicit unequal grid keeps its `Feature::MultiColumn`
    /// reason.
    pub columns: ColumnLayout,
    /// Explicit per-column widths of the unequal grid (L-COLW, I-02
    /// amendment): one `w:col/@w:w` per column, in order. Empty for
    /// the equal grid, so every pre-existing section is unchanged.
    pub column_widths: Vec<mantoconvert_units::Twips>,
    /// Per-column gaps of the unequal grid (L-COLWIDTH, I-02
    /// amendment): the `w:space` of each `w:col`, the gap AFTER that
    /// column. A `w:col` without `w:space` takes the section-level
    /// gap. Empty for the equal grid.
    pub column_spaces: Vec<mantoconvert_units::Twips>,
    /// The decorative page borders of `w:pgBorders` (h24, law
    /// L-PGBORDERS): `None` leaves the section unframed. Only the
    /// `single` style is modeled - any other non-nil style keeps
    /// the honest `Feature::Other` reason.
    pub page_borders: Option<PageBorders>,
    /// `w:footnotePr/w:numRestart` (T31s, I-02 amendment): how the
    /// note numbering restarts. `EachSection` is LibreOffice's
    /// per-CHAPTER restart - the counter resets at every Heading-1
    /// paragraph (outlineLvl 0), measured on 07725's three
    /// numbering streams; inside a chapter the numbering stays by
    /// reference order (T21b L6). `EachPage` is parsed but not
    /// modeled downstream (declared lacuna, zero instances in the
    /// park).
    pub footnote_num_restart: FootnoteNumRestart,
    /// N2-3 (law L-PN1): `w:pgNumType/@w:start` - the section's page
    /// numbering restarts from N. `None` means no restart: the
    /// numbering continues from the previous section (L-PN3).
    pub page_num_start: Option<u32>,
    /// N2-3 (law L-PN2): `w:pgNumType/@w:fmt` - the shape of the
    /// page number. The engine renders it through the shared
    /// counter formats.
    pub page_num_fmt: PageNumFmt,
    /// N2-4 (L-WT1): the break kind of `w:sectPr/w:type`. `NextPage`
    /// is the ECMA default (and the golden master's `oddPage`,
    /// L-WT6); `Continuous` keeps the flow on the same page.
    pub break_kind: SectionBreakKind,
    /// L-GRIDLAW (`TMP\gridlaw\verbale.md`, I-02 amendment): the
    /// document-grid line pitch of an active `w:docGrid
    /// w:type="lines"`, in twips. `None` leaves the lines unsnapped
    /// (the inert form, the boilerplate of every Word sectPr). The
    /// pitch belongs to the section, as `column_count` does.
    pub grid_line_pitch: Option<u32>,
    /// `w:charSpace` of a `linesAndChars` grid (I-02 amendment, R-37), in
    /// 4096ths of a point: what each East Asian character takes more.
    pub grid_char_space: Option<i32>,
    /// The line numbering of `w:lnNumType` (C3a, G3, law L-LN):
    /// `None` leaves the section unnumbered. The declaration
    /// numbers every placed body line (empty lines included,
    /// table cell lines excluded, L-LN1), with a count that never
    /// resets across pages under `continuous` (L-LN2); the
    /// header/footer lines of each page carry a counter of their
    /// own (L-LN3).
    pub line_numbering: Option<LineNumbering>,
    /// `w:textDirection` (L-TBRLPAGE, I-02 amendment): `None` is the
    /// horizontal text.
    pub text_direction: Option<crate::TextDirection>,
    /// The section body: paragraphs and tables, in order.
    pub body: Vec<Block>,
}

/// The decorative page borders of one section (I-02 amendment,
/// h24 law L-PGBORDERS, `TMP/g3/pgborders/verbale-passo0.md`):
/// the `w:pgBorders` element of `w:sectPr`. Only the `single`
/// style is measured on the golden master; any other non-nil
/// style keeps the element out of the vocabulary (the honest
/// `Feature::Other` reason).
#[derive(Debug, Clone, PartialEq)]
pub struct PageBorders {
    /// `w:offsetFrom`: `true` measures `w:space` from the text
    /// margins (the ECMA default), `false` from the page edges.
    /// The measured bands: page mode hugs the page edge with the
    /// outer edge at `space`; text mode hugs the margin with the
    /// inner edge at `space` outside it.
    pub from_text: bool,
    /// The four sides; `None` is an undeclared or explicitly
    /// `nil` side (no stroke).
    pub top: Option<PageBorderSide>,
    pub left: Option<PageBorderSide>,
    pub bottom: Option<PageBorderSide>,
    pub right: Option<PageBorderSide>,
}

/// One side of the page border frame (I-02 amendment, h24): the
/// `single` stroke of a `w:pgBorders` side, field-compatible
/// with the pBdr `BorderBottom` law (T12c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageBorderSide {
    /// `w:sz`, eighths of a point (the stroke thickness).
    pub width_eighths: u8,
    /// `w:space`, points (the offset from the page edge or the
    /// text margin, per `offsetFrom`).
    pub space_pt: u8,
    /// `w:color` under the run-color law D7: `None` is the Word
    /// default (black at drawing time).
    pub color: Option<Color>,
    /// `w:shadow`: the right/bottom sides shift inward by the
    /// thickness and a black band occupies the vacated outer
    /// ring (measured on the L4-98 carrier).
    pub shadow: bool,
}

/// The line numbering of `w:lnNumType` (C3a, G3, law L-LN,
/// `TMP\g3\verbale-c3-passo0.md`): the measured declaration of
/// the 13 carrier documents - every line, the count continuous,
/// the column hanging 283tw left of the text edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineNumbering {
    /// `w:countBy`: the display increment. 1 numbers every line
    /// (the whole carrier park); the general `counter % count_by
    /// == 0` reading is the ECMA increment, unmeasured above 1
    /// (declared lacuna, zero instances).
    pub count_by: u32,
    /// `w:restart`.
    pub restart: LineNumberRestart,
    /// `w:distance` in twips: the gap between the number column's
    /// right edge and the text left edge. The default is 283tw
    /// (0.5cm quantized, LNNUM-DRIFT errata of L-LN4).
    pub distance_tw: Twips,
}

/// The restart of the line-number count (C3a, law L-LN2).
/// `newSection` and every other unmeasured value keeps its honest
/// `Feature::Other` reason - the section stays unnumbered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineNumberRestart {
    /// `continuous` or absent: the count never resets.
    #[default]
    Continuous,
    /// `newPage`: the count resets on every page.
    NewPage,
}

/// The section-break kind of `w:sectPr/w:type` (N2-4, laws
/// L-WT1..L-WT6): `continuous` keeps the flow on the same page
/// (the modeled change); the ECMA default and the golden master's
/// `oddPage` both behave as `NextPage` (L-WT6: no canonical skip
/// measured in either probed break position). `evenPage` has zero
/// instances and no measurement - the parser keeps its honest
/// reason for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionBreakKind {
    /// `nextPage`, `oddPage` or absent: the section opens a new
    /// page (the ECMA default, the pre-N2-4 behavior).
    #[default]
    NextPage,
    /// `continuous`: the flow continues on the same page from the
    /// current content bottom (L-WT1), with the section's own
    /// columns (L-WT2) and margins (-WT3).
    Continuous,
}

impl SectionBreakKind {
    /// The ECMA-376 `w:type` token. `None` for the values the
    /// vocabulary does not model (`evenPage` and anything else -
    /// the honest reason).
    pub fn parse(token: &str) -> Option<Self> {
        match token {
            "nextPage" | "oddPage" => Some(Self::NextPage),
            "continuous" => Some(Self::Continuous),
            _ => None,
        }
    }
}

/// The note-numbering restart of `w:numRestart` (T31s).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FootnoteNumRestart {
    /// `continuous` or absent: the numbering runs document-wide
    /// (the T21b L6 default).
    #[default]
    Continuous,
    /// `eachSect`: LibreOffice restarts per Heading-1 chapter
    /// (the measured law - one section degenerates to chapters).
    EachSection,
    /// `eachPage`: parsed, not modeled downstream (declared
    /// lacuna).
    EachPage,
}

/// The shape of the page number of `w:pgNumType/@w:fmt` (N2-3,
/// law L-PN2): the values the shared counter render knows. An
/// unknown value never parses - the parser keeps its honest
/// `Feature::Other` forever.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageNumFmt {
    /// `decimal` or absent: plain arabic digits (the default).
    #[default]
    Decimal,
    /// `lowerRoman`: i, ii, iii (measured x, xi at start=10).
    LowerRoman,
    /// `upperRoman`: I, II, III.
    UpperRoman,
    /// `lowerLetter`: a, b, c.
    LowerLetter,
    /// `upperLetter`: A, B, C.
    UpperLetter,
}

impl PageNumFmt {
    /// The ECMA-376 `w:fmt` token, `None` when unknown.
    pub fn parse(token: &str) -> Option<Self> {
        match token {
            "decimal" => Some(Self::Decimal),
            "lowerRoman" => Some(Self::LowerRoman),
            "upperRoman" => Some(Self::UpperRoman),
            "lowerLetter" => Some(Self::LowerLetter),
            "upperLetter" => Some(Self::UpperLetter),
            _ => None,
        }
    }
}

/// A body block (I-02): the two top-level content kinds.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
// Paragraphs are nearly all the blocks: boxing them would cost an
// allocation each to save the slack of the few tables.
#[allow(clippy::large_enum_variant)]
pub enum Block {
    Paragraph(Paragraph),
    Table(Table),
}

/// Page format of a section (I-02): size in twips, orientation
/// and margins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSetup {
    /// Page width, in twips (portrait orientation: the shorter
    /// side).
    pub width: Twips,
    /// Page height, in twips.
    pub height: Twips,
    /// Orientation as declared (`w:pgSz w:orient`): with
    /// Landscape, width and height are already swapped in the
    /// attribute values.
    pub orientation: Orientation,
    /// Page margins.
    pub margins: Margins,
}

/// Page orientation (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

/// Page margins of a section (I-02), in twips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Margins {
    pub top: Twips,
    pub right: Twips,
    pub bottom: Twips,
    pub left: Twips,
    /// Distance of the header from the top edge.
    pub header: Twips,
    /// Distance of the footer from the bottom edge.
    pub footer: Twips,
    /// Extra margin for the binding side.
    pub gutter: Twips,
}

/// Header/footer part references of a section (I-02 decision 5):
/// the model carries which parts the section references; their
/// *content* is parsed with R-09, post-MVP.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeadersFooters {
    /// Part name of the default page header.
    pub default_header: Option<String>,
    /// Part name of the default page footer.
    pub default_footer: Option<String>,
    /// Part name of the even-page header (requires
    /// `w:evenAndOddHeaders`).
    pub even_header: Option<String>,
    /// Part name of the even-page footer.
    pub even_footer: Option<String>,
    /// Part name of the first-page header (requires
    /// `w:titlePg`).
    pub first_header: Option<String>,
    /// Part name of the first-page footer.
    pub first_footer: Option<String>,
}

impl HeadersFooters {
    /// The referenced part names, in a fixed canonical order
    /// (default first, then even, then first; header before footer):
    /// the order the parser visits them, deterministic for a
    /// deterministic document.
    pub fn part_names(&self) -> Vec<&str> {
        [
            self.default_header.as_deref(),
            self.default_footer.as_deref(),
            self.even_header.as_deref(),
            self.even_footer.as_deref(),
            self.first_header.as_deref(),
            self.first_footer.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// The content of one header/footer part (T20a, R-09 slice): the
/// part's content, parsed with the run vocabulary. DOCX-NEW causa
/// 3b adds the `blocks` composition view - the same `Block`
/// vocabulary as the body, paragraphs and tables in document order
/// (a table inside a part parses with the table walker). The
/// `paragraphs` field stays the report view the note/math/f field
/// scans read (the top-level paragraphs only).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeaderFooterPart {
    /// The part's paragraphs, in order (the report view).
    pub paragraphs: Vec<Paragraph>,
    /// The part's blocks, in document order (the composition view,
    /// DOCX-NEW causa 3b): paragraphs and tables.
    pub blocks: Vec<Block>,
}

/// The kind of one footnote/endnote part entry (I-02, T21a): Word
/// writes two boilerplate entries before the real notes - the
/// separator (id -1) and the continuation separator (id 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    /// A real note, referenced from the body.
    Normal,
    /// The separator boilerplate entry (id -1): the short rule Word
    /// draws between body and note area. Parsed, rendered by the
    /// note-area law of T21b.
    Separator,
    /// The continuation-separator boilerplate entry (id 0): the
    /// rule of a note area continued from the previous page. Parsed,
    /// never rendered (declared lacuna 2 of the T21 verbale - no
    /// note of the corpus splits across pages).
    ContinuationSeparator,
}

/// One footnote/endnote entry of a notes part (I-02, T21a): the
/// entry id (signed - the separator is -1), its kind and its
/// paragraphs, parsed with the run vocabulary.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteEntry {
    /// The `w:id` of the entry, as written: -1 for the separator,
    /// 0 for the continuation separator, positive for real notes.
    pub id: i32,
    /// The `w:type` of the entry.
    pub kind: NoteKind,
    /// The note's paragraphs, in order.
    pub paragraphs: Vec<Paragraph>,
    /// The character properties of the marker run (`w:footnoteRef`
    /// in the note's first paragraph, I-02 amendment T31x, law
    /// L6bis): the auto-mark renders in the reference style. `None`
    /// when the entry carries no marker run.
    pub mark_props: Option<crate::run::Run>,
}

/// Column layout of a section (I-02 minor enum, decision 6; T22a
/// amendment): the equal-width grid is modeled - `space_tw` is the
/// `w:space` gap (ECMA-376 default 720 twips).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColumnLayout {
    /// One text column.
    #[default]
    Single,
    /// N equal text columns, `space_tw` apart; the explicit unequal
    /// grid (`w:col` children) keeps its `Feature::MultiColumn`
    /// reason and degrades onto this equal grid.
    Multiple {
        count: u32,
        /// The `w:space` gap between adjacent columns, in twips.
        space_tw: mantoconvert_units::Twips,
    },
}

/// Core document properties (I-02, §13.2-6): the subset of
/// `docProps/core.xml` that flows into the PDF metadata.
/// `lastModifiedBy` is deliberately not modeled: it never reaches
/// the PDF.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DocProperties {
    pub title: Option<String>,
    /// `dc:creator`.
    pub author: Option<String>,
    pub subject: Option<String>,
}

/// The automatic division of words (law L-HYPHENATE).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoHyphenation {
    /// `w:hyphenationZone`, twips; 360 when the document names none.
    pub zone_tw: u32,
    /// `w:consecutiveHyphenLimit`; 0 for no limit.
    pub consecutive_limit: u32,
    /// `w:doNotHyphenateCaps`.
    pub keep_capitals: bool,
}
