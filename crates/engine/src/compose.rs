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

//! The composition (task T12 in the CLI, engine crate since T13,
//! I-08 Q5): the production promotion of the T10/T11 bench walk -
//! the same segments, the same thread, the same breaking and
//! pagination - extended with the placement side the gates never
//! needed: the glyph data of every broken line (I-05 amendment),
//! the `w:jc` law ([`crate::align`]), the render font table with
//! its ToUnicode maps (I-07) and the metadata.
//!
//! Declared simplifications, all inherited from the frozen gates:
//! `w:keepLines` is not in the I-02 vocabulary yet (micro-task
//! T11b); `w:pageBreakBefore` is parsed but not consumed;
//! first-line and hanging indents shape no line box (the T10
//! lacuna); inside a segment a tab or a hard line break mirrors as
//! one space (the R-13 channel lacuna); GPOS placement offsets are
//! parsed by the shaper but not placed (I-07 `PlacedGlyph` carries
//! no offsets - a declared gap, marks render at their advance
//! position). The tables render end-to-end since T17e: the strokes
//! and fills are pure geometry here, the cell text lands in the
//! page lines and its fonts merge into the render table.

use std::collections::{BTreeMap, HashMap, VecDeque};

use docx_model::{
    Alignment, Block, BorderBottom, BreakKind as WordBreak, Color, ColumnLayout, DocProperties,
    Document, Feature, FootnoteNumRestart, HeaderFooterPart, ImageRef, LineSpacing, MathZone,
    NoteKind, Paragraph, ParagraphFill, ParagraphProps, PosOrAlign, RelativeFrom, Run, RunContent,
    RunProps, Section, TabAlignment, TabStop, Table, TableCell, TableWidth, VMerge, VertAlign,
    WrapKind,
};
use docx_styles::{
    NumberSide, NumberSuffix, NumberingFormat, NumberingInstance, Styles, TableResolution,
};
use fonts::{FontFace, FontMetrics, FontOrigin, FontStore, FontStyle, VMetrics};
use layout::{
    CellBlock, CellParagraphFlow, Document as LayoutDocument, FlowBlock, LineFlow, LineNoteRef,
    NestedGeometry, NoteFlow, Notes, Page, PageTable, ParagraphFlow, SectionFrame, TableCellFlow,
    TableFlow, TableRowFlow,
};
use mantoconvert_units::Twips;
use ooxml_pkg::Package;
use pdf_out::{
    MathGraft, Metadata, PostUnderline, RenderDocument, RenderFill, RenderFont, RenderImagePixels,
    RenderImageXObject, RenderLine, RenderMath, RenderPage, RenderRule, RenderTable,
    RenderTableStroke, RenderTableVertical,
};
use shaping::{BreakKind, LineMetrics, LineRule, ShapeRun, ShapedText, Shaper, line_advance_tw};

use crate::EngineError;
use crate::FallbackReason;
use crate::align::{
    CheckBoxMark, ComposedLine, LineActualSpan, LineAnchor, LineGlyph, LineImage, LineRun, LineUse,
    MarkerRun, PICTURE_BULLET_TW, PICTURE_ROOM_TW, place_checkboxes, place_images,
    place_line_reanchors, place_math,
};
use crate::labels::LabelRace;
use crate::math::{ComposedMath, MathSeats};
use crate::script;

/// The cell math line's room floor (T31i-c-3, law
/// L-CELLMATH-ROOM): LibreOffice's formula-object line height at
/// the base size - FIXED, ambient- and run-size-independent (the
/// probes on the real 2608.30231v1: 18.1 pt rows = 290 + 2x36
/// spacing at every size; the synthetic s24/s48 pair
/// byte-identical).
const CELL_MATH_ROOM_FLOOR_TW: i32 = 290;

/// The dot-leader fill offset (T25 fill law refined by L-LEADGAP, G3
/// campaign): LibreOffice keeps the leader's last-dot-to-post gap
/// within `(c - 1, c + 1]` per-mille per dot - the kern is
/// `ceil(d - c)` below the plateau and `ceil(d - c) - 1` above it,
/// with `d` the even-fill pitch minus the floored natural advance.
/// Measured on ~2700 leader lines across ten faces (Calibri/Carlito
/// compress below, Arial/Times/Cambria hold the plateau, the G3 TOC
/// docs stretch; `TMP\g3\leadgap\`), pinned to three decimals by the
/// 750-row Calibri sweep (fit interval [0.577, 0.578)).
const LEADER_FILL_OFFSET_PM: f64 = 0.578;

/// The image index an inline shape holds in its line: this plus its place in
/// the inline shapes. No picture has it: the assembly takes it out again.
const SHAPE_SEAT: usize = usize::MAX / 2;

/// Builds the glyph-to-Unicode map (I-07 `to_unicode`) from the
/// shaper clusters: one entry per glyph id - a ligature covers one
/// or more characters, a decomposition shares its cluster and
/// leaves no entry of its own. First write wins: a glyph met again
/// through a different cluster keeps its first mapping.
#[derive(Debug, Default)]
pub struct ToUnicodeBuilder {
    map: BTreeMap<u16, String>,
}

impl ToUnicodeBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Notes the Unicode text one glyph covers.
    pub fn note(&mut self, id: u16, cluster: &str) {
        if !cluster.is_empty() {
            self.map.entry(id).or_insert_with(|| cluster.to_string());
        }
    }

    /// The finished map.
    pub fn finish(self) -> BTreeMap<u16, String> {
        self.map
    }
}

/// The fill color of a run: the u8 RGB of the model mapped to the
/// unit range; a run without a color fills black (the Word default
/// text color).
pub fn fill_color(color: Option<Color>) -> pdf_out::Color {
    match color {
        Some(color) => pdf_out::Color {
            r: f64::from(color.r) / 255.0,
            g: f64::from(color.g) / 255.0,
            b: f64::from(color.b) / 255.0,
        },
        None => pdf_out::Color::default(),
    }
}

/// G3 (law L-AUTOCONTRAST, `TMP\g3\diag-c2\verbale.md` §2.3): whether
/// a cell background color is DARK - the cell whose effective
/// background passes this test renders its `auto`-colored runs WHITE.
/// The decision reads the gamma-corrected relative luminance
/// Y = 0.2126 R + 0.7152 G + 0.0722 B over the linearized sRGB
/// channels, measured black-box on LO 26.2.6.3
/// (`TMP\g3\autocontrast\probe_threshold*.py`): the gray flip sits
/// between 9E9E9E (Y = 0.3419, white text) and 9F9F9F (Y = 0.3467,
/// black text), so the threshold is the bracket midpoint 0.3443. The
/// no-gamma weighted mean is falsified by 00FF00 (L = 149.7, below
/// the gray flip, yet black text) and the plain mean by the
/// primaries - only the gamma-corrected form fits all 13 samples.
fn background_is_dark(color: Color) -> bool {
    /// One sRGB channel linearized (the WCAG transfer function).
    fn linear(channel: u8) -> f64 {
        let c = f64::from(channel) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    let y = 0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b);
    y <= 0.3443
}

/// The highlight fill of a run (T23): the resolved palette color of
/// `w:highlight` mapped to the unit range; `None` leaves the run
/// unhighlighted.
fn highlight_color(color: Option<Color>) -> Option<pdf_out::Color> {
    color.map(|color| pdf_out::Color {
        r: f64::from(color.r) / 255.0,
        g: f64::from(color.g) / 255.0,
        b: f64::from(color.b) / 255.0,
    })
}

/// The stroke color of a table border (L-BORDERCOLOR, G3 diag-c3
/// verbale section 4): the declared color of a VISIBLE border side
/// mapped to the unit range; `None` keeps the Word black default of
/// the emission (an undeclared or `auto` color, or a `nil` side -
/// the D7 mirror of the T12c pBdr law).
fn border_color(border: &Option<docx_model::Border>) -> Option<pdf_out::Color> {
    match border {
        Some(border) if border.style != docx_model::BorderStyle::Nil => {
            border.color.map(|color| pdf_out::Color {
                r: f64::from(color.r) / 255.0,
                g: f64::from(color.g) / 255.0,
                b: f64::from(color.b) / 255.0,
            })
        }
        _ => None,
    }
}

/// The Info dict fields (I-07 Q4) from the core properties; the
/// producer is fixed by the product (no dates, binary determinism).
pub fn metadata(properties: &DocProperties, producer: &str) -> Metadata {
    Metadata {
        title: properties.title.clone(),
        author: properties.author.clone(),
        subject: properties.subject.clone(),
        producer: producer.to_string(),
    }
}

/// The PostScript-style name of an embedded face: the family and,
/// unless the subfamily is the plain one, the subfamily - spaces
/// stripped (`Carlito`, `Cambria-BoldItalic`).
pub fn postscript_name(family: &str, subfamily: &str) -> String {
    let family: String = family.chars().filter(|c| !c.is_whitespace()).collect();
    let subfamily: String = subfamily.chars().filter(|c| !c.is_whitespace()).collect();
    if subfamily.eq_ignore_ascii_case("regular") {
        family
    } else {
        format!("{family}-{subfamily}")
    }
}

/// The explicit column breaks of a paragraph: those before any other
/// content, and all of them.
fn column_breaks(paragraph: &Paragraph) -> (usize, usize) {
    let contents = paragraph.runs.iter().flat_map(|run| &run.content);
    let is_break = |content: &&RunContent| matches!(content, RunContent::Break(WordBreak::Column));
    let leading = contents.clone().take_while(is_break).count();
    (leading, contents.filter(is_break).count())
}

/// The label that opens the first line of a list paragraph.
struct NumberLabel {
    /// Its start, from the left indent.
    offset_tw: i32,
    advance_tw: i32,
    /// The separator of `w:suff space`.
    space_tw: i32,
    suffix: NumberSuffix,
    empty: bool,
}

impl NumberLabel {
    /// Where the text after the label starts (laws L-NUMTAB, L-NUMSTOP
    /// and L-EMPTYLABEL).
    fn text_start_tw(
        &self,
        resolved: &ParagraphProps,
        left: i32,
        level_stop: Option<i32>,
        grid_tw: i32,
    ) -> i32 {
        let end = left + self.offset_tw + self.advance_tw;
        match self.suffix {
            NumberSuffix::Space => end + self.space_tw,
            NumberSuffix::Nothing => end,
            NumberSuffix::Tab => {
                // The tab of an empty label never stays where it is.
                let from = end + i32::from(self.empty);
                number_tab_stop_tw(resolved, from, left, level_stop, grid_tw)
            }
        }
    }
}

/// Where the tab behind a list number lands (law L-NUMSTOP): the first
/// stop at or past the end of the number, among `left` - a stop of the
/// hanging geometry only, a `w:firstLine` has none - the level's own
/// stop and the left stops of the paragraph; past all of them the
/// default grid serves.
fn number_tab_stop_tw(
    resolved: &ParagraphProps,
    marker_end: i32,
    left: i32,
    level_stop: Option<i32>,
    grid_tw: i32,
) -> i32 {
    let hanging = resolved.indent.is_none_or(|ind| ind.first_line.is_none());
    resolved
        .tabs
        .iter()
        .filter(|tab| tab.alignment == docx_model::TabAlignment::Left)
        .map(|tab| tab.position.get())
        .chain(level_stop)
        .chain(hanging.then_some(left))
        .filter(|stop| *stop >= marker_end)
        .min()
        .unwrap_or_else(|| ((marker_end + grid_tw - 1) / grid_tw).max(1) * grid_tw)
}

/// The width of one glyph in the 1000-unit glyph space (I-07
/// amendment, T22g): the natural advance in font units scaled by
/// the units-per-em, FLOORED - the /W law of the golden master
/// (ENG-13: 1050 units at 2048 upem -> 512, where the pt-based
/// rounding of T12 gave 513). Size-independent by construction.
pub fn glyph_width_units(advance_units: i32, units_per_em: u16) -> u16 {
    let width = (i64::from(advance_units) * 1000).div_euclid(i64::from(units_per_em));
    width.clamp(0, i64::from(u16::MAX)) as u16
}

/// The `/W` entry of one glyph (L-WDECL, lotto 20, verbale
/// `TMP\g3\diag-c10\verbale.md` legge 4): the NATURAL hmtx advance
/// scaled by the units-per-em with the T22g floor - the same width
/// the embedded subset program declares in its own hmtx table. The
/// shaped advance the walk measured carries the kern/GPOS pair
/// adjustment of one particular occurrence; with first-write-wins
/// it poisoned the entry for the whole document, the renderer
/// computed the word boxes from the wrong width and the phantom
/// gap split words in the text channel (L4-131 '(VR)': /W 'V' 611
/// vs hmtx 722, the TNR pair V+a = -227). The shaped advance stays
/// the fallback for a glyph id the face table cannot resolve.
fn w_entry(faces: &[FontFace], font: usize, id: u16, shaped_units: i32, units_per_em: u16) -> u16 {
    let natural = faces
        .get(font)
        .and_then(|face| face.glyph_advance_units(id))
        .map_or(shaped_units, i32::from);
    glyph_width_units(natural, units_per_em)
}

/// The fixed producer string (I-07 Q4): the product name and
/// version, deterministic per build. Engine-internal since T13.
pub(crate) fn producer() -> String {
    format!("MantoFlashPdf {}", env!("CARGO_PKG_VERSION"))
}

/// The placement of one vertAlign run (T12d law, ratified 12 Nov
/// 2026): the reduced body size and the baseline offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VertAlignPlacement {
    /// The reduced body size of the run, in pt.
    pub size_pt: f64,
    /// The baseline offset in twips: positive raises the run
    /// (superscript), negative lowers it (subscript).
    pub baseline_offset_tw: i32,
}

/// The vertAlign rendering law (T12d, ratified 12 Nov 2026; black
/// box evidence in `TMP\t12d\passo0\`, no LibreOffice source read):
/// with `s` the resolved size of the run and
/// `va = round0.1(0.58 * s)`, a superscript renders at size `va`
/// raised by `round0.1((hhea asc + gap)_em * (s - va))` pt and a
/// subscript at size `va` lowered by
/// `round0.1(|hhea desc|_em * (s - va))` pt, on the hhea metrics of
/// the run's face. The reduced run aligns its top (superscript) or
/// bottom (subscript) with the body run's, so it never dominates
/// the line box: the R-02/R-04 line metrics are untouched.
///
/// The 0.1 pt grid is the emission grid the reference showed on the
/// corpus faces; the residual +/-0.1 pt wobble of three Cambria
/// curve points and the Calibri off-grid emissions are a declared
/// lacuna (bozza section 5).
pub fn vert_align_run(
    size_pt: f64,
    hhea: VMetrics,
    units_per_em: u16,
    kind: VertAlign,
) -> VertAlignPlacement {
    /// Nearest tenth of a point, half away from zero (R-06 spirit).
    fn round_tenth(points: f64) -> f64 {
        (points * 10.0).round() / 10.0
    }
    let reduced = round_tenth(0.58 * size_pt);
    let delta = size_pt - reduced;
    let em = f64::from(units_per_em);
    let offset_pt = match kind {
        VertAlign::Superscript => {
            round_tenth(f64::from(hhea.ascender + hhea.line_gap) / em * delta)
        }
        VertAlign::Subscript => -round_tenth(f64::from(-hhea.descender) / em * delta),
        // The enum is non-exhaustive (I-02 style): a future kind
        // the parser does not produce yet stays on the baseline.
        _ => 0.0,
    };
    VertAlignPlacement {
        size_pt: reduced,
        baseline_offset_tw: (offset_pt * 20.0).round() as i32,
    }
}

/// The baseline offset of a `w:position` in half points (law L-POSITION,
/// R-04): the position is a whole percentage of the body size, and the
/// shift is that share of the run's line height, cut to the twip. A
/// position of the style counts on the size of the style.
fn raise_tw(props: &RunProps, size_pt: f64, hhea: VMetrics, units_per_em: u16) -> i32 {
    let steps = f64::from(props.position.unwrap_or(0));
    let base_pt = props.position_base.map_or(size_pt, |size| size.to_points());
    if base_pt <= 0.0 {
        return 0;
    }
    let percent = (steps.abs() * 50.0 / base_pt).round();
    let units = f64::from(hhea.ascender) + f64::from(hhea.line_gap) - f64::from(hhea.descender);
    let height_tw = (units / f64::from(units_per_em) * size_pt * 20.0).round();
    (percent * height_tw / 100.0 * steps.signum()).trunc() as i32
}

/// Assembles the render document (I-07) from the paginator output
/// (I-06): every page takes the size of its section, every placed
/// line its composed glyphs through the `w:jc` law. Pages only
/// materialize with content, so an empty `pages` slice renders a
/// zero-page document. Since T17e the tables render too: every
/// placed fragment becomes strokes, fills and page lines - the
/// cell text placed through the same `w:jc` law, sorted by
/// baseline after the body lines, and the cell fonts merged into
/// the render table (a document without tables merges nothing, so
/// its bytes cannot move).
#[allow(clippy::too_many_arguments)]
// the assembly consumes the
// walk output one stream at a time: fonts, cell fonts, images and
// metadata are independent tables, bundling them into one struct
// would hide that the first three merge while the last survives
// verbatim (T19: `images` joins the list).
/// DOCX-NEW causa 19 (law L-CHANGE-BAR): the change bars of one
/// page - one 0.1 pt vertical stroke per CHANGED paragraph, at the
/// section text left minus 0.25 cm (141.7 tw, the LO measure:
/// bar x 64.95 pt with a 72 pt margin), spanning the paragraph's
/// placed lines from the first line's box top to the last line's
/// box bottom. Body flow only - the golden L4-70 draws exactly one
/// bar per changed body paragraph (five bars, four of them
/// pilcrow-only); the note and header/footer areas are a declared
/// lacuna (zero measured instances).
fn page_change_bars(page: &Page, layout: &layout::Document) -> Vec<pdf_out::RenderChangeBar> {
    let mut bars = Vec::new();
    let Some(frame) = layout.sections.get(page.section) else {
        return bars;
    };
    let bar_x = frame.text_left_tw - 142;
    let mut index = 0usize;
    while index < page.lines.len() {
        let paragraph = page.lines[index].paragraph;
        let changed = layout
            .paragraphs
            .get(paragraph)
            .is_some_and(|flow| flow.mark_revision);
        let start = index;
        while index < page.lines.len() && page.lines[index].paragraph == paragraph {
            index += 1;
        }
        if changed {
            let first = &page.lines[start];
            let last = &page.lines[index - 1];
            bars.push(pdf_out::RenderChangeBar {
                x_tw: mantoconvert_units::Twips::new(bar_x),
                top_tw: mantoconvert_units::Twips::new(first.box_tw.y0_tw),
                bottom_tw: mantoconvert_units::Twips::new(
                    last.box_tw.y0_tw + last.box_tw.height_tw,
                ),
            });
        }
    }
    bars
}

/// Causa 19: the 12th parameter is the layout document (the change
/// bars read its paragraphs and sections) - the assembly already
/// owned eleven; grouping them is a refactor outside this causa
/// (the `place_row_lines` precedent).
#[allow(clippy::too_many_arguments)]
/// The line-numbering context of the assembly (C3a, G3, law L-LN,
/// `TMP\g3\verbale-c3-passo0.md`): what the number column needs -
/// the shaper (the digits shape through the same law as any run)
/// and, per layout section, the declaration and the text left
/// edge the column hangs from.
pub struct LineNumberCtx<'a> {
    /// The shaper the digits shape through - `None` only on a
    /// context whose sections all carry no declaration (the
    /// direct-caller fixture shape; a declaring section without a
    /// shaper is the typed `Incoherent` error).
    pub shaper: Option<&'a Shaper>,
    pub sections: Vec<SectionLineNumbers>,
    /// G3 (law LNNUM-DRIFT): the DOCUMENT-DEFAULT run the column
    /// shapes on - `(render font index, size pt)`, selected once
    /// through the walk's font table from the `w:rPrDefault`
    /// resolved alone (never the numbered line's own font; the LO
    /// matrix: a 28pt-bold body line leaves the column at the
    /// docDefaults' family and size). `None` only on a context
    /// whose sections all carry no declaration - a declaring
    /// section without it is the typed `Incoherent` error.
    pub default_font: Option<(usize, f64)>,
}

/// The per-section line numbering data (C3a): the parsed
/// declaration (`None` = no numbering) and the section's text left
/// edge - the number column's right anchor.
pub struct SectionLineNumbers {
    pub numbering: Option<docx_model::LineNumbering>,
    pub text_left_tw: i32,
}

/// One digit glyph the number column introduced (C3a): the merged
/// font index, the glyph id, its Unicode cluster and its width in
/// the 1000-unit glyph space - the ToUnicode and `/W` entries the
/// text channel reads.
struct DigitNote {
    font: usize,
    id: u16,
    text: String,
    width_1000: u16,
}

/// The size of a line number on a line `height_tw` tall (law L-LNSHRINK,
/// R-02): a number taller than its line drops to 0.85 of the line height, to
/// a tenth of a point.
fn line_number_size_pt(size_pt: f64, height_tw: i32) -> f64 {
    let height_pt = f64::from(height_tw) / 20.0;
    if height_pt <= 0.0 || height_pt >= size_pt {
        return size_pt;
    }
    (height_pt * 8.5).round() / 10.0
}

/// The height of a line for its number: its box, or the minimum its
/// paragraph asks for.
fn numbered_height_tw(rule: &LineRule, box_height_tw: i32) -> i32 {
    match *rule {
        LineRule::AtLeast { twips } => box_height_tw.max(twips),
        LineRule::Exact { twips } => twips,
        LineRule::Auto { line } if line < 240 => {
            (f64::from(box_height_tw) * f64::from(line) / 240.0).round() as i32
        }
        LineRule::Auto { .. } => box_height_tw,
    }
}

/// [`numbered_height_tw`] of a placed body line.
fn body_line_height_tw(document: &layout::Document, placed: &layout::PageLine) -> i32 {
    let paragraph = &document.paragraphs[placed.paragraph];
    let metrics = &paragraph.lines[placed.line].metrics;
    numbered_height_tw(
        &paragraph.line_rule,
        ascent_tw(metrics) + descent_tw(metrics),
    )
}

/// Whether an empty paragraph is the one that ends its section: the
/// next one belongs to another.
fn is_section_mark(document: &layout::Document, index: usize) -> bool {
    let next = document.paragraphs.get(index + 1);
    next.is_some_and(|next| next.section > document.paragraphs[index].section)
        && document.mark_only.contains(&index)
}

/// The line of a floating table's anchor on a page the table goes on
/// from (L-LNFLOAT, R-02).
struct AnchorLine {
    baseline_tw: i32,
    height_tw: i32,
    /// Whether the body of the page holds it: past the bottom its
    /// number is spent and not drawn.
    fits: bool,
}

/// The anchor lines `page` repeats: one for every paragraph whose
/// floating table goes on to the `next` page while its own text is still
/// to come. Where the line stands depends on the room beside the table:
/// with some, or when the table passes both edges of the text, at its
/// own place on the first page and at the top on the others - for the
/// second kind below the last whole row; otherwise below the rows.
fn repeated_anchor_lines(
    document: &layout::Document,
    page: &Page,
    next: Option<&Page>,
) -> Vec<AnchorLine> {
    /// The least room a line of text takes beside a table, an estimate.
    const LEAST_ROOM_TW: i32 = 1134;
    let (Some(next), Some(frame)) = (next, document.sections.get(page.section)) else {
        return Vec::new();
    };
    let mut anchors: Vec<usize> = Vec::new();
    let mut lines = Vec::new();
    for fragment in &page.tables {
        let table = &document.tables[fragment.table];
        let Some(float) = table.top_float else {
            continue;
        };
        if !next
            .tables
            .iter()
            .any(|other| other.table == fragment.table)
        {
            continue;
        }
        let block =
            |block: &FlowBlock| matches!(block, FlowBlock::Table(at) if *at == fragment.table);
        let Some(at) = document.blocks.iter().position(block) else {
            continue;
        };
        let anchor = document.blocks[at..].iter().find_map(|block| match block {
            FlowBlock::Paragraph(index) => Some(*index),
            _ => None,
        });
        let Some(anchor) = anchor else {
            continue;
        };
        let paragraph = &document.paragraphs[anchor];
        let (Some(line), Some(first), Some(last)) = (
            paragraph.lines.first(),
            fragment.rows.first(),
            fragment.rows.last(),
        ) else {
            continue;
        };
        let placed = page.lines.iter().any(|line| line.paragraph == anchor);
        if placed || anchors.contains(&anchor) {
            continue;
        }
        anchors.push(anchor);
        let left = fragment.left_tw - frame.text_left_tw;
        let right = frame.column_width_tw - left - table.grid.iter().sum::<i32>();
        let past_both = left < 0 && right < 0;
        let below_tw = last.top_tw + last.height_tw;
        let top_tw = if !past_both && left.max(right) < LEAST_ROOM_TW {
            below_tw
        } else if first.row == 0 && !first.continuation && !float.y_page {
            let above = page
                .lines
                .last()
                .map(|line| &document.paragraphs[line.paragraph]);
            let after_tw = above.map_or(0, |above| above.spacing_after_tw);
            first.top_tw - float.y_tw + (paragraph.spacing_before_tw - after_tw).max(0)
        } else if past_both {
            let whole = fragment.rows.iter().rfind(|row| !row.split);
            whole.map_or(frame.text_top_tw, |row| row.top_tw + row.height_tw)
        } else {
            frame.text_top_tw
        };
        let metrics = hf_effective_metrics(&paragraph.line_rule, line);
        let height_tw = ascent_tw(&metrics) + descent_tw(&metrics);
        lines.push(AnchorLine {
            baseline_tw: top_tw + ascent_tw(&metrics),
            height_tw: numbered_height_tw(&paragraph.line_rule, height_tw),
            fits: top_tw + height_tw <= frame.text_bottom_tw,
        });
    }
    lines
}

/// Builds the number run of one numbered line (C3a, law L-LN4):
/// the value's digits shaped on the line's face - kern off, the
/// number is a run of its own - right-aligned at the column's
/// right edge (the text left minus the declared distance).
fn line_number_run(
    shaper: &Shaper,
    value: u64,
    font: usize,
    size_pt: f64,
    fonts: &[pdf_out::RenderFont],
    right_edge_tw: i32,
    notes: &mut Vec<DigitNote>,
) -> Result<Option<pdf_out::PlacedRun>, EngineError> {
    let Some(render_font) = fonts.get(font) else {
        return Ok(None);
    };
    let face = FontFace {
        bytes: render_font.bytes.clone(),
        face_index: render_font.face_index,
    };
    let shaped = shaper.shape(&[ShapeRun {
        text: value.to_string(),
        face,
        size_pt,
        // The number column is a run of its own: no kern, no
        // tracking - the plain advances.
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }])?;
    let upem = render_font.units_per_em.max(1);
    let mut glyphs = Vec::with_capacity(shaped.glyph_count());
    let mut width_pt = 0.0;
    for glyph_index in 0..shaped.glyph_count() {
        let glyph = shaped.glyph(glyph_index);
        width_pt += glyph.advance_pt;
        notes.push(DigitNote {
            font,
            id: glyph.id as u16,
            text: glyph.cluster.to_string(),
            width_1000: (glyph.advance_units as f64 * 1000.0 / upem as f64).round() as u16,
        });
        glyphs.push(pdf_out::PlacedGlyph {
            id: glyph.id as u16,
            advance_pt: glyph.advance_pt,
            x_offset_pt: glyph.x_offset_pt,
        });
    }
    if glyphs.is_empty() {
        return Ok(None);
    }
    Ok(Some(pdf_out::PlacedRun {
        font,
        size_pt,
        x_tw: mantoconvert_units::Twips::new(right_edge_tw - (width_pt * 20.0).round() as i32),
        color: pdf_out::Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
        underline: false,
        highlight: None,
        baseline_offset_tw: mantoconvert_units::Twips::new(0),
        glyphs,
        spans: Vec::new(),
        revision: None,
        text_scale: 1.0,
    }))
}

/// G3 (law L-LN3-bis, `TMP\g3\lnnum\verbale.md` §5): whether a
/// part paragraph's lines join the hf numbering - every paragraph
/// unless its pStyle names a DEFINED style of styleId
/// `Footer`/`Header`, the built-in pair LibreOffice excludes (the
/// L4-148 baseline, sonde J/B3). A dangling reference is
/// conservatively out (the sonde A2/B2 contradiction, zero
/// instances in the park); a paragraph without a pStyle numbers
/// (sonde E1, the L6-235 header).
fn hf_paragraph_numbers(style_id: Option<&str>, styles: &Styles) -> bool {
    match style_id {
        None => true,
        Some(id) => styles.style_defined(id) && id != "Footer" && id != "Header",
    }
}

/// The anchored shapes of one page's table cells, placed (G3 lotto
/// 33, law L-ANCSHAPE-CELL, verbale `TMP/g3/wt-ancshape-in-cell/`):
/// each shape resolves against the paginator's placed cell lines -
/// the HOST PARAGRAPH'S FIRST LINE BOX TOP (the L-ANCHOR-V mirror)
/// plus the VML twin's offset for a text-relative V, the CELL's
/// content-box left (the measured column origin: border 1140 +
/// cellMar 108 = 1248 tw on the L5-199 certificate, exact on every
/// wide shape) plus the twin's margin-left for a text-relative H.
/// The margin and page relatives read the section frame. A host
/// paragraph with no placed line drops its shape silently (the
/// freeform precedent - the engine walk owns the honest reasons).
fn cell_anchor_textboxes(
    page: &layout::Page,
    tables: &[ComposedTable],
    frame: &layout::SectionFrame,
) -> Vec<pdf_out::RenderTextbox> {
    let mut out = Vec::new();
    for entry in &page.tables {
        let Some(composed) = tables.get(entry.table) else {
            continue;
        };
        for shape in &composed.cell_shapes {
            if shape.image.is_some() || shape.freeform.is_some() {
                continue;
            }
            let Some((x_tw, y_tw)) = shape.seat_tw(entry, frame) else {
                continue;
            };
            out.push(pdf_out::RenderTextbox {
                x_tw: mantoconvert_units::Twips::new(x_tw),
                y_tw: mantoconvert_units::Twips::new(y_tw),
                width_tw: mantoconvert_units::Twips::new(shape.position.width_tw),
                height_tw: mantoconvert_units::Twips::new(shape.position.height_tw),
                fill: shape.fill.map(|color| fill_color(Some(color))),
                stroke: shape.stroke.map(|color| fill_color(Some(color))),
                stroke_width_tw: mantoconvert_units::Twips::new(shape.stroke_width_tw),
                corner_radius_tw: mantoconvert_units::Twips::new(corner_radius_tw(&shape.position)),
                lines: Vec::new(),
            });
        }
    }
    out
}

/// The drawings of one page's table cells (L-BLOCKARROW, R-29), on the
/// seat of the anchored shapes.
fn cell_anchor_freeforms(
    page: &layout::Page,
    tables: &[ComposedTable],
    frame: &layout::SectionFrame,
) -> Vec<layout::Freeform> {
    let mut out = Vec::new();
    for entry in &page.tables {
        let Some(composed) = tables.get(entry.table) else {
            continue;
        };
        for shape in &composed.cell_shapes {
            let Some(drawing) = &shape.freeform else {
                continue;
            };
            let Some((mut x_tw, mut y_tw)) = shape.seat_tw(entry, frame) else {
                continue;
            };
            // L5-230: the margin of a drawing in a cell is the cell's.
            if shape.position.h_relative == docx_model::TextboxRelative::Margin {
                let cell_left_tw = entry.left_tw + shape.column_left_rel_tw;
                let room_tw = match shape.position.outside_cell {
                    true => i32::MAX,
                    false => shape.content_width_tw - shape.position.width_tw,
                };
                x_tw = cell_left_tw + shape.position.left_tw.min(room_tw);
            }
            if shape.position.v_relative == docx_model::TextboxRelative::Margin {
                let cell_top_tw = owned_lines(entry, shape.row)
                    .filter(|line| line.cell == shape.cell)
                    .map(|line| line.box_tw.y0_tw)
                    .min();
                y_tw = cell_top_tw.unwrap_or(0) + shape.position.top_tw;
            }
            out.push(layout::Freeform {
                x_tw,
                y_tw,
                width_tw: drawing.position.width_tw,
                height_tw: drawing.position.height_tw,
                ..drawing.clone()
            });
        }
    }
    out
}

/// The painted form of one placed freeform.
fn render_freeform(freeform: &layout::Freeform) -> pdf_out::RenderFreeform {
    let twips = mantoconvert_units::Twips::new;
    pdf_out::RenderFreeform {
        x_tw: twips(freeform.x_tw),
        y_tw: twips(freeform.y_tw),
        width_tw: twips(freeform.width_tw),
        height_tw: twips(freeform.height_tw),
        subpaths: freeform
            .subpaths
            .iter()
            .map(|subpath| subpath.iter().map(|&(x, y)| (twips(x), twips(y))).collect())
            .collect(),
        subpaths_closed: freeform.subpaths_closed.clone(),
        fill: freeform.fill.map(|color| fill_color(Some(color))),
        stroke: freeform.stroke.map(|color| fill_color(Some(color))),
        stroke_width_tw: twips(freeform.stroke_width_tw),
        behind_text: freeform.position.z_index < 0,
    }
}

/// L-ANCHOR-CELL (emendamento I-08 additivo, ratifica differita): the
/// anchored pictures of this page's table cells, placed page-absolute
/// with the same law as the anchored shapes (X = column or margin
/// relative, Y = host paragraph top + posOffset). Shapes stay in
/// `cell_anchor_textboxes`; this twin only carries the picture seats.
fn cell_anchor_images(
    page: &layout::Page,
    tables: &[ComposedTable],
    frame: &layout::SectionFrame,
) -> Vec<pdf_out::RenderImage> {
    let mut out = Vec::new();
    for entry in &page.tables {
        let Some(composed) = tables.get(entry.table) else {
            continue;
        };
        for shape in &composed.cell_shapes {
            let Some(image) = shape.image else {
                continue;
            };
            let origin_y_tw = owned_lines(entry, shape.row)
                .find(|line| {
                    line.cell == shape.cell && line.paragraph == shape.paragraph && line.line == 0
                })
                .map(|line| line.box_tw.y0_tw);
            let Some(origin_y_tw) = origin_y_tw else {
                continue;
            };
            let x_tw = match shape.position.h_relative {
                docx_model::TextboxRelative::Margin => {
                    let cell_left_tw = entry.left_tw + shape.column_left_rel_tw;
                    (cell_left_tw + shape.position.left_tw)
                        .min(cell_left_tw + shape.content_width_tw - shape.position.width_tw)
                }
                docx_model::TextboxRelative::Page => shape.position.left_tw,
                _ => entry.left_tw + shape.column_left_rel_tw + shape.position.left_tw,
            };
            let y_tw = match shape.position.v_relative {
                docx_model::TextboxRelative::Margin => frame.text_top_tw + shape.position.top_tw,
                docx_model::TextboxRelative::Page => shape.position.top_tw,
                _ => origin_y_tw + shape.position.top_tw,
            };
            out.push(pdf_out::RenderImage {
                image,
                x_tw: mantoconvert_units::Twips::new(x_tw),
                y_tw: mantoconvert_units::Twips::new(y_tw),
                width_tw: mantoconvert_units::Twips::new(shape.position.width_tw),
                height_tw: mantoconvert_units::Twips::new(shape.position.height_tw),
                floating: true,
                behind_doc: false,
                crop: None,
            });
        }
    }
    out
}

/// The assembly walks every pipeline product at once - the pages,
/// the composed lines, the tables, the parts - and each parameter
/// is a distinct pipeline lane (the T17e/T22e precedent).
#[allow(clippy::too_many_arguments)]
pub fn assemble_document(
    section_sizes: &[(i32, i32)],
    paragraphs: &[Vec<ComposedLine>],
    pages: &[Page],
    tables: &[ComposedTable],
    hf: &[SectionHf],
    fonts: Vec<RenderFont>,
    table_fonts: Vec<RenderFont>,
    mut images: Vec<RenderImageXObject>,
    metadata: Metadata,
    textbox_lines: &[Vec<TextboxLine>],
    inline_textboxes: &[InlineTextbox],
    layout_doc: &layout::Document,
    numbers: &LineNumberCtx<'_>,
    frames: &[Option<pdf_out::RenderPageFrame>],
) -> Result<RenderDocument, EngineError> {
    // T17e: the isolation law of T17c ends here - the cell fonts
    // merge into the render table and the cell runs remap onto it.
    let (mut fonts, remap) = merge_fonts(fonts, table_fonts);
    // T22g fix4: the label race - the first-use label table that
    // decides which naked uses re-anchor. It walks the pages in the
    // reference's painting order (header, footer, body, notes,
    // tables, textboxes - `TMP\t22\fix3\stream_order5.txt`), so the
    // placement of each line consumes the re-anchor set its own
    // paint position dictates. The stable baseline sort below never
    // feeds back into it: the race follows the walk, not the emit
    // order.
    let mut race = LabelRace::new();
    // T20b: the page's position within its section - the per-page
    // slots index their lines by it, and the first page of a
    // section is where `title_page` suppresses them.
    let mut page_in_section: Vec<usize> = Vec::with_capacity(pages.len());
    let mut section_counter = 0usize;
    let mut current_section: Option<usize> = None;
    for page in pages {
        if current_section != Some(page.section) {
            current_section = Some(page.section);
            section_counter = 0;
        }
        page_in_section.push(section_counter);
        section_counter += 1;
    }
    // C3a (G3, law L-LN): the number column's state. The body
    // counter walks the pages in order - `continuous` never
    // resets, `newPage` resets on every page, a section without
    // the declaration pauses the count. The digit glyphs the
    // numbers introduce register here and patch the merged font
    // tables after the walk (the ToUnicode and `/W` entries the
    // text channel reads).
    let mut body_counter: u64 = 0;
    // G3 (law L-LN3-bis): the hf counter - its own, one per
    // document, continuous across the pages and sections,
    // independent of the body's, scanning each page's header lines
    // first and its footer lines then.
    let mut hf_counter: u64 = 0;
    let mut digit_notes: Vec<DigitNote> = Vec::new();
    // C3a: the digits shape through the context's shaper. A
    // context with no shaper serves only sections without a
    // declaration (the direct-caller fixture shape).
    let number_shaper = match numbers.shaper {
        Some(shaper) => Some(shaper),
        None if numbers
            .sections
            .iter()
            .any(|section| section.numbering.is_some()) =>
        {
            return Err(EngineError::Incoherent(
                "a section declares line numbering but the context carries no shaper".to_string(),
            ));
        }
        None => None,
    };
    // G3 (law LNNUM-DRIFT): the document-default run the column
    // shapes on - the same Incoherent guard the shaper reads (a
    // direct caller declaring numbering without the default font is
    // a broken context, not a silent skip).
    let number_font = match numbers.default_font {
        Some(font) => Some(font),
        None if numbers
            .sections
            .iter()
            .any(|section| section.numbering.is_some()) =>
        {
            return Err(EngineError::Incoherent(
                "a section declares line numbering but the context carries no default font"
                    .to_string(),
            ));
        }
        None => None,
    };
    let pages = pages
        .iter()
        .enumerate()
        .map(|(index, page)| {
            let (width_tw, height_tw) = section_sizes[page.section];
            // C3a: this page's section declaration and the number
            // column's right edge.
            let section_numbers = numbers.sections.get(page.section);
            let numbering = section_numbers.and_then(|section| section.numbering);
            let number_right_tw = section_numbers
                .map(|section| {
                    // G3 (law LNNUM-DRIFT): the column hangs from
                    // the body's OWN origin - the T22g measured
                    // calibration polarizes every law-placed line to
                    // `box left + 2tw` (both real carriers measure
                    // the golden right edge exactly there), so the
                    // raw text left would sit the column 2tw left of
                    // the reference.
                    section.text_left_tw + 2
                        - numbering
                            .map(|declared| declared.distance_tw.get())
                            // LNNUM-DRIFT errata: 0.5cm quantized.
                            .unwrap_or(283)
                })
                .unwrap_or_default();
            if numbering.is_some_and(|declared| {
                matches!(declared.restart, docx_model::LineNumberRestart::NewPage)
            }) {
                body_counter = 0;
            }
            let mut lines: Vec<RenderLine> = Vec::new();
            // T20a: the static header/footer places on every page
            // of its section - suppressed on the section's first
            // page when `w:titlePg` is set (law L2). The lines join
            // before the body lines, so the stable baseline sort
            // keeps them first at an equal baseline (the hf walked
            // first). A page always carries body content or a
            // placed table row - the hf never opens a page alone.
            // A section without an entry (the walk always builds
            // one; a direct caller may pass none) carries no hf.
            // T20b: a per-page slot places the line of this page -
            // a value that wrapped leaves the page without its
            // line (the honest multi-line reason).
            let mut hf_rules: Vec<RenderRule> = Vec::new();
            let mut rendered_tables: Vec<RenderTable> = Vec::new();
            if let Some(section_hf) = hf.get(page.section) {
                let first_of_section = page_in_section[index] == 0;
                // T28d (laws HF-L1/HF-L2): the slot pair a page
                // carries - the FIRST variants on the section's
                // first page under `title_page` (a missing first
                // slot stays blank, never the default fallback),
                // the EVEN variants on a physical even page under
                // the settings flag (blank when absent), the
                // default ones everywhere else. G3 (law
                // L-HF-SLOT): the same selection decides the
                // section's floating images below - one law, one
                // helper.
                let physical = (index + 1) as u32;
                let (header_slot, footer_slot) =
                    match page_hf_variant(section_hf, first_of_section, physical) {
                        HfSlotVariant::First => {
                            (&section_hf.first_header, &section_hf.first_footer)
                        }
                        HfSlotVariant::Even => (&section_hf.even_header, &section_hf.even_footer),
                        HfSlotVariant::Default => (&section_hf.header, &section_hf.footer),
                    };
                // G3 (law L-LN3-bis, `TMP\g3\lnnum\verbale.md`
                // §5): the hf lines NUMBER - the C3a
                // `L-LN3-confutata` lacuna closed by the
                // discriminant the verbale measured. The counter is
                // the hf's own (one per document, continuous,
                // independent of the body's), and the paragraph's
                // `numbered` flag - computed where the part
                // composed, the pStyle discriminant - decides
                // which lines join it.
                for slot in [header_slot, footer_slot] {
                    let hf_lines: &[HfLine] = match slot {
                        HfSlot::Static(lines) => lines,
                        HfSlot::PerPage(per_page) => per_page
                            .lines
                            .get(page_in_section[index])
                            .map(|lines| lines.as_slice())
                            .unwrap_or(&[]),
                    };
                    for hf_line in hf_lines {
                        rendered_tables.extend(hf_line.table.clone());
                        for rule in &hf_line.rules {
                            hf_rules.push(RenderRule {
                                x0_tw: mantoconvert_units::Twips::new(hf_line.box_left_tw),
                                x1_tw: mantoconvert_units::Twips::new(
                                    hf_line.box_left_tw + hf_line.box_width_tw,
                                ),
                                top_tw: mantoconvert_units::Twips::new(rule.top_tw),
                                thickness_tw: mantoconvert_units::Twips::new(rule.thickness_tw),
                                color: rule.color.map(|color| fill_color(Some(color))),
                            });
                        }
                        // The hf lines refine first (the
                        // reference paints them before the body
                        // - a footer cluster can define the
                        // label the body's naked uses then
                        // mismatch, the tec-05 law).
                        let extra = race.refine(&hf_line.line, |font| font);
                        let mut render_line = RenderLine {
                            rotated: false,
                            downward: false,
                            baseline_tw: mantoconvert_units::Twips::new(hf_line.baseline_tw),
                            // T27b: the parts keep the T20b/T27a
                            // perimeter - a zone in a part does
                            // not compose (zero instances).
                            math: Vec::new(),
                            runs: place_line_reanchors(
                                &hf_line.line,
                                hf_line.box_left_tw,
                                hf_line.box_width_tw,
                                &extra,
                            ),
                            // T28d (law HF-L4): an inline drawing in
                            // a part places like a body figure - the
                            // `w:jc` law on the image box.
                            images: place_images(
                                &hf_line.line,
                                hf_line.box_left_tw,
                                hf_line.box_width_tw,
                            ),
                            // G3 (law L-FORMCHECK): the part's checkbox
                            // squares place through the same law.
                            checkboxes: place_checkboxes(
                                &hf_line.line,
                                hf_line.box_left_tw,
                                hf_line.box_width_tw,
                            ),
                        };
                        // G3 (law LNNUM-DRIFT): the number shapes on
                        // the DOCUMENT-DEFAULT run, never the line's
                        // own font (the L-LN6 inheritance is
                        // abrogated for the column).
                        if let (Some(numbering), Some(shaper), Some((font, size_pt))) =
                            (numbering, number_shaper, number_font)
                            && hf_line.numbered
                        {
                            hf_counter += 1;
                            if hf_counter.is_multiple_of(numbering.count_by as u64)
                                && let Some(run) = line_number_run(
                                    shaper,
                                    hf_counter,
                                    font,
                                    line_number_size_pt(size_pt, hf_line.height_tw),
                                    &fonts,
                                    number_right_tw,
                                    &mut digit_notes,
                                )?
                            {
                                render_line.runs.push(run);
                            }
                        }
                        lines.push(render_line);
                    }
                }
            }
            // T21b: the note areas place through the same law as
            // the body lines - the footnote stack bottom-anchored
            // on this page (law L2), the endnote area in flow (law
            // L7) - and join before the sort, so the stable
            // baseline order keeps them at their own baselines.
            let place_page_line = |race: &mut LabelRace, placed: &layout::PageLine| -> RenderLine {
                let composed = &paragraphs[placed.paragraph][placed.line];
                let extra = race.refine(composed, |font| font);
                RenderLine {
                    rotated: false,
                    downward: false,
                    baseline_tw: mantoconvert_units::Twips::new(placed.baseline_tw),
                    runs: place_line_reanchors(
                        composed,
                        placed.box_tw.x0_tw,
                        placed.box_tw.width_tw,
                        &extra,
                    ),
                    images: place_images(composed, placed.box_tw.x0_tw, placed.box_tw.width_tw),
                    math: place_math(composed, placed.box_tw.x0_tw, placed.box_tw.width_tw),
                    checkboxes: place_checkboxes(
                        composed,
                        placed.box_tw.x0_tw,
                        placed.box_tw.width_tw,
                    ),
                }
            };
            // C3a (laws L-LN1/L-LN2): every placed body line numbers
            // - empty lines included - the table cell lines never do
            // (they live in the fragments, never in `page.lines`).
            // G3 (law LNNUM-DRIFT): the number shapes on the
            // DOCUMENT-DEFAULT run, never the line's own font (the
            // L-LN6 within-page inheritance is abrogated for the
            // column - the LO matrix: a 28pt-bold body line leaves
            // the numbers at the docDefaults' family and size).
            let mut body_numbers: Vec<Option<pdf_out::PlacedRun>> =
                Vec::with_capacity(page.lines.len());
            if let (Some(numbering), Some(shaper), Some((font, size_pt))) =
                (numbering, number_shaper, number_font)
            {
                for placed in &page.lines {
                    // L-LNMARK: the empty section mark is no line.
                    if is_section_mark(layout_doc, placed.paragraph) {
                        body_numbers.push(None);
                        continue;
                    }
                    body_counter += 1;
                    let number = if body_counter.is_multiple_of(numbering.count_by as u64) {
                        line_number_run(
                            shaper,
                            body_counter,
                            font,
                            line_number_size_pt(size_pt, body_line_height_tw(layout_doc, placed)),
                            &fonts,
                            number_right_tw,
                            &mut digit_notes,
                        )?
                    } else {
                        None
                    };
                    body_numbers.push(number);
                }
                // L-LNFLOAT: the anchor line of a floating table repeats
                // on every page the table goes on from.
                for line in repeated_anchor_lines(layout_doc, page, pages.get(index + 1)) {
                    body_counter += 1;
                    if !line.fits || !body_counter.is_multiple_of(numbering.count_by as u64) {
                        continue;
                    }
                    let size_pt = line_number_size_pt(size_pt, line.height_tw);
                    if let Some(run) = line_number_run(
                        shaper,
                        body_counter,
                        font,
                        size_pt,
                        &fonts,
                        number_right_tw,
                        &mut digit_notes,
                    )? {
                        lines.push(RenderLine {
                            rotated: false,
                            downward: false,
                            baseline_tw: Twips::new(line.baseline_tw),
                            runs: vec![run],
                            images: Vec::new(),
                            math: Vec::new(),
                            checkboxes: Vec::new(),
                        });
                    }
                }
            }
            lines.extend(page.lines.iter().enumerate().map(|(line_index, placed)| {
                let mut render_line = place_page_line(&mut race, placed);
                // C3a: the number run joins the line's runs - a
                // run left of the box, right-aligned in the number
                // column. `get`: without the declaration the
                // column is empty.
                if let Some(Some(run)) = body_numbers.get(line_index) {
                    render_line.runs.push(run.clone());
                }
                render_line
            }));
            lines.extend(
                page.footnotes
                    .iter()
                    .map(|placed| place_page_line(&mut race, placed)),
            );
            lines.extend(
                page.endnotes
                    .iter()
                    .map(|placed| place_page_line(&mut race, placed)),
            );
            for fragment in &page.tables {
                let composed_table = &tables[fragment.table];
                // C3c (G3, law L-VMERGE-VALIGN, the L2-054
                // supplementary table): a vertically merged cell's
                // vAlign box is the WHOLE region - LibreOffice
                // centers the merged label on the middle row of its
                // five-row region (the measured y358.2 between
                // y339.9 and y388.1). The layout left the host
                // top-anchored (`vmerge_host`); this pass computes
                // the region shift of every host cell and the
                // placement below applies it to the cell's lines.
                let mut vmerge_shifts: HashMap<(usize, usize), i32> = HashMap::new();
                for row in &fragment.rows {
                    let host_row = &composed_table.rows[row.row];
                    for (ci, cell) in host_row.cells.iter().enumerate() {
                        if cell.v_merge != VMerge::Restart
                            || cell.v_align == docx_model::VAlign::Top
                            || cell.rotated
                        {
                            continue;
                        }
                        // VF3 (the T28f quirk): a cell hosting a
                        // nested table never centers.
                        if cell.blocks.iter().any(|b| matches!(b, CellBlock::Table(_))) {
                            continue;
                        }
                        let Some(start) = fragment.rows.iter().position(|r| r.row == row.row)
                        else {
                            continue;
                        };
                        // The region: the contiguous continues
                        // below, closed inside THIS fragment.
                        let mut region_bottom = None;
                        let mut last_ri = row.row;
                        // (top_tw, height_tw) of the fragment row at
                        // `last_ri` - the cut law's box anchor.
                        let mut last_placed = None;
                        let mut closed = false;
                        let mut cut = false;
                        for region_row in &fragment.rows[start + 1..] {
                            let continues = composed_table
                                .rows
                                .get(region_row.row)
                                .is_some_and(|below| row_continues(&host_row.cells, ci, below));
                            if continues {
                                region_bottom = Some(region_row.top_tw + region_row.height_tw);
                                last_ri = region_row.row;
                                last_placed = Some((region_row.top_tw, region_row.height_tw));
                            } else {
                                closed = true;
                                break;
                            }
                        }
                        if !closed {
                            // G3 (lotto 22, law L-VMERGE-CLOSE): the
                            // walk ran out of fragment - read the
                            // NEXT TABLE ROW beyond the fragment
                            // (`rows[last_ri + 1]`, the row the old
                            // `closed` gate could not see): a
                            // non-continue row (or the table's end)
                            // means the region CLOSES exactly at the
                            // fragment boundary - the box is the
                            // FULL PLACED REGION (the 'Lif' signature,
                            // L4-121 p2: LO centers the merged label
                            // 17.45pt below the top anchor); a
                            // continue row means the fragment CUTS
                            // the region - the box is the LAST
                            // PLACED ROW ALONE (the 'Mt1g' split
                            // signature and the fG probe: a 3-row
                            // region cut after one continue centers
                            // its label on the FIRST CONTINUE row,
                            // LO 724.24, never on the placed 2-row
                            // extent). The matrix:
                            // `TMP\g3\wt-vmergeclose\`.
                            let next_continues = composed_table
                                .rows
                                .get(last_ri + 1)
                                .is_some_and(|below| row_continues(&host_row.cells, ci, below));
                            if next_continues {
                                cut = true;
                                closed = true;
                                if last_placed.is_none() {
                                    // Cut at the restart: the restart
                                    // row itself is the last placed
                                    // row of the region.
                                    last_placed = Some((row.top_tw, row.height_tw));
                                }
                            } else {
                                // Closed at the fragment boundary or
                                // with the table (the last table row
                                // is its last continue).
                                closed = true;
                            }
                        }
                        if !closed {
                            continue;
                        }
                        if cut && region_bottom.is_none() {
                            region_bottom = Some(row.top_tw + row.height_tw);
                        }
                        let Some(region_bottom) = region_bottom else {
                            continue;
                        };
                        // The cell's stack: its placed lines' boxes
                        // (the first line's top to the last line's
                        // floor - the line boxes carry the exact
                        // rule's descent).
                        let Some(first) = row.lines.iter().find(|l| l.cell == ci) else {
                            continue;
                        };
                        let Some(last) = row.lines.iter().rev().find(|l| l.cell == ci) else {
                            continue;
                        };
                        let mut stack =
                            (last.box_tw.y0_tw + last.box_tw.height_tw) - first.box_tw.y0_tw;
                        // G3 (laws L-EXIT-bis + L-VALIGN-AUTOBOX +
                        // L-TBLROW-STACK-bis, adjudicated
                        // `TMP\g3\vmergefix\`): the region stack
                        // carries the auto-N trailing lead ONCE - the
                        // S-formula `trunc((N-240)/240 * S)` with S =
                        // the paragraph's OWN style-chain single
                        // (`lead_single_tw`), on EVERY row. The sonda7
                        // probes (the real L2-047 environment, TNR
                        // 24pt cells over an 11pt default): the
                        // declared-box host centers at
                        // (box - single - S)/2 - 1598tw measured
                        // against 1597 predicted, the full-line
                        // reading 1448 refuted - and the region's
                        // text rows sit at single+S (814tw) with the
                        // one-line host landing exactly on the middle
                        // row's baseline. The pre-merge vmerge law
                        // read the FULL box (the line's own single) -
                        // an S~single artifact of the valigma matrix
                        // (TNR 12pt cells at a default whose S
                        // matched). Only when the host placed whole -
                        // a split fragment keeps its natural reading.
                        let host_cell = &composed_table.rows[row.row].cells[ci];
                        let placed_count = row.lines.iter().filter(|l| l.cell == ci).count();
                        let total_lines: usize = host_cell
                            .paragraphs
                            .iter()
                            .map(|p| p.flow_lines.len())
                            .sum();
                        if placed_count == total_lines
                            && let Some(last_para) = host_cell.paragraphs.last()
                            && let Some(last_line) = last_para.flow_lines.last()
                        {
                            stack += exit_lead_tw(
                                &last_para.line_rule,
                                last_line.metrics.single_tw,
                                last_para.lead_single_tw,
                            );
                        }
                        // The region's content box: the restart
                        // row's content top to the last continued
                        // row's content bottom (filetti and margins
                        // excluded - the T28f arithmetic). L-VMERGE
                        // CLOSE (cut): the box is the LAST PLACED
                        // ROW's own content box - its top anchors at
                        // that row, and the offset rides the distance
                        // from the label's natural position (the
                        // restart row's content top) so a cut-after-
                        // continue region centers its label on the
                        // last placed row, not on the restart row.
                        let restart = &composed_table.rows[row.row];
                        let last_composed = &composed_table.rows[last_ri];
                        let natural_top = fragment.rows[start].top_tw
                            + restart.border_top_tw
                            + restart.margin_top_tw;
                        let region_top = cut_region_top(
                            cut,
                            last_placed,
                            last_composed.border_top_tw,
                            last_composed.margin_top_tw,
                            natural_top,
                        );
                        let region_box =
                            (region_bottom - last_composed.margin_bottom_tw) - region_top;
                        if stack >= region_box {
                            continue;
                        }
                        let rel = region_top - natural_top;
                        let offset = if cell.v_align == docx_model::VAlign::Bottom {
                            rel + region_box - stack
                        } else {
                            rel + (region_box - stack) / 2
                        };
                        if offset > 0 {
                            vmerge_shifts.insert((row.row, ci), offset);
                        }
                    }
                }
                // The cell text (T17e): every placed cell line
                // resolves into its composed line and places
                // through the same law, the run fonts remapped
                // onto the merged table.
                for row in &fragment.rows {
                    for placed in &row.lines {
                        // T22b (law LN2): a nested fragment's
                        // content beyond the clip does not render -
                        // a line starting at or past the host cell's
                        // right border edge is dropped, a
                        // straddling line renders whole (declared
                        // lacuna).
                        if fragment
                            .clip_right_tw
                            .is_some_and(|clip| placed.box_tw.x0_tw >= clip)
                        {
                            continue;
                        }
                        let owner = row.owner(placed);
                        let cell = &composed_table.rows[owner].cells[placed.cell];
                        if let Some(text) = &cell.upward {
                            // L-BTLR-BOX: the text runs up from the floor
                            // of the merged rows on this page.
                            let covered = region_rows(&composed_table.rows, owner, placed.cell);
                            let last = fragment
                                .rows
                                .iter()
                                .rfind(|r| (owner..=owner + covered).contains(&r.row))
                                .unwrap_or(row);
                            let floor_tw = last.top_tw + last.height_tw
                                - composed_table.rows[last.row].margin_bottom_tw;
                            let first = fragment
                                .rows
                                .iter()
                                .find(|r| (owner..=owner + covered).contains(&r.row))
                                .unwrap_or(row);
                            let ceiling_tw = first.top_tw
                                + composed_table.rows[first.row].border_top_tw
                                + composed_table.rows[first.row].margin_top_tw;
                            let seats = if text.down {
                                downward_baselines(text, cell.v_align)
                            } else {
                                upward_baselines(text, cell.v_align)
                            };
                            for (pi, li, across_tw) in seats {
                                let paragraph = &text.paragraphs[pi];
                                let (composed, flow) =
                                    (&paragraph.lines[li], &paragraph.flow_lines[li]);
                                let extra = race.refine(composed, |font| remap[font]);
                                let runs = place_line_reanchors(
                                    composed,
                                    flow.box_left_tw,
                                    flow.box_width_tw,
                                    &extra,
                                );
                                let baseline_tw = placed.box_tw.x0_tw
                                    + if text.down {
                                        text.width_tw - across_tw
                                    } else {
                                        across_tw
                                    };
                                for mut run in runs {
                                    let along_tw = run.x_tw.get();
                                    run.font = remap[run.font];
                                    let raised_tw = run.baseline_offset_tw.get();
                                    let (x_tw, y_tw) = if text.down {
                                        (baseline_tw + raised_tw, ceiling_tw + along_tw)
                                    } else {
                                        (baseline_tw - raised_tw, floor_tw - along_tw)
                                    };
                                    run.x_tw = Twips::new(x_tw);
                                    run.baseline_offset_tw = Twips::new(0);
                                    lines.push(RenderLine {
                                        rotated: true,
                                        downward: text.down,
                                        baseline_tw: Twips::new(y_tw),
                                        runs: vec![run],
                                        images: Vec::new(),
                                        math: Vec::new(),
                                        checkboxes: Vec::new(),
                                    });
                                }
                                // What is not text stands upright in the
                                // cell (declared gap).
                                let (x0, width) = (placed.box_tw.x0_tw, text.width_tw);
                                let mut math = place_math(composed, x0, width);
                                for atom in math.iter_mut().flat_map(|zone| &mut zone.atoms) {
                                    atom.font = remap[atom.font];
                                }
                                let images = place_images(composed, x0, width);
                                let checkboxes = place_checkboxes(composed, x0, width);
                                if !(images.is_empty() && math.is_empty() && checkboxes.is_empty())
                                {
                                    lines.push(RenderLine {
                                        rotated: false,
                                        downward: false,
                                        baseline_tw: Twips::new(floor_tw),
                                        runs: Vec::new(),
                                        images,
                                        math,
                                        checkboxes,
                                    });
                                }
                            }
                            continue;
                        }
                        let composed = &cell.paragraphs[placed.paragraph].lines[placed.line];
                        // T22g fix4: the cell uses key the MERGED
                        // table - the remap closes the two font
                        // spaces for the race too (an approximation:
                        // the reference interleaves table and body
                        // text in its own paint order; declared, the
                        // faces usually differ).
                        let extra = race.refine(composed, |font| remap[font]);
                        let mut runs = place_line_reanchors(
                            composed,
                            placed.box_tw.x0_tw,
                            placed.box_tw.width_tw,
                            &extra,
                        );
                        for run in &mut runs {
                            run.font = remap[run.font];
                        }
                        // C3c (G3, law L-BTLR, stages 3-4): the
                        // ROTATED cell (`btLr`) - the assembly bakes
                        // the anchor corrections into the coordinates
                        // so the emission only swaps the matrix. The
                        // rotated baseline runs VERTICALLY at
                        // x0 + ascent (the ascender points left of
                        // it), the text starts at the content FLOOR
                        // (the baseline + descent) and flows up -
                        // the measured LibreOffice geometry (the
                        // L5-219 headers).
                        let (baseline_tw, rotated) = if cell.rotated {
                            let ascent = placed.baseline_tw - placed.box_tw.y0_tw;
                            let descent =
                                placed.box_tw.y0_tw + placed.box_tw.height_tw - placed.baseline_tw;
                            // The stage-2 composition breaks the
                            // rotated text at infinity - the `w:jc`
                            // placement would center the huge box
                            // and throw the run off page. The rotated
                            // line anchors at the content left (the
                            // vAlign-bottom shape of the measured
                            // instances); the jc-on-rotated law is a
                            // declared lacuna (zero diverging
                            // instances in the census documents).
                            for run in &mut runs {
                                run.x_tw =
                                    mantoconvert_units::Twips::new(placed.box_tw.x0_tw + ascent);
                            }
                            // C3c (law L-BTLR, calibration): the
                            // rotated text anchors at the bottom of
                            // its whole vMerge REGION - the L5-219
                            // headers span the matrix rows and
                            // LibreOffice starts the text at the
                            // region's floor (the measured y250 vs
                            // our row-0 floor y297), not the restart
                            // row's own floor.
                            let mut anchor = placed.baseline_tw + descent;
                            if let Some(start) = fragment.rows.iter().position(|r| r.row == row.row)
                            {
                                let mut bottom = None;
                                for region_row in &fragment.rows[start + 1..] {
                                    let continues = composed_table
                                        .rows
                                        .get(region_row.row)
                                        .is_some_and(|below| {
                                            let host = &composed_table.rows[row.row].cells;
                                            row_continues(host, placed.cell, below)
                                        });
                                    if continues {
                                        bottom = Some(region_row.top_tw + region_row.height_tw);
                                    } else {
                                        break;
                                    }
                                }
                                if let Some(region_bottom) = bottom {
                                    anchor = region_bottom;
                                }
                            }
                            (anchor, true)
                        } else {
                            // C3c (L-VMERGE-VALIGN): the region
                            // shift of a merged host cell rides on
                            // the baseline (the layout left it
                            // top-anchored on purpose).
                            let mut baseline = placed.baseline_tw;
                            if let Some(shift) = vmerge_shifts.get(&(row.row, placed.cell)) {
                                baseline += *shift;
                            }
                            (baseline, false)
                        };
                        // T31o (the cell-image law): the cell's image
                        // line places through the same `w:jc` law as
                        // the body figures. T31c errata (discovered
                        // at the T31o passo 0): the cell's math
                        // zones place too - they had composed since
                        // T31c but this site dropped them, so the
                        // zones never drew (30231: LO renders 46
                        // U+2192 arrows, we rendered 33).
                        let mut math =
                            place_math(composed, placed.box_tw.x0_tw, placed.box_tw.width_tw);
                        for zone in &mut math {
                            for atom in &mut zone.atoms {
                                atom.font = remap[atom.font];
                            }
                        }
                        let mut images =
                            place_images(composed, placed.box_tw.x0_tw, placed.box_tw.width_tw);
                        if !images.is_empty() && !rotated {
                            let edges = crate::cell_clip::cell_edges_tw(
                                composed_table,
                                owner,
                                placed.cell,
                                fragment.left_tw,
                            );
                            crate::cell_clip::clip_images_to_cell(
                                &mut images,
                                edges,
                                fragment.clip_right_tw,
                            );
                            let exact = matches!(
                                composed_table.rows[row.row].tr_height,
                                Some(height) if height.rule == docx_model::HeightRule::Exact
                            );
                            let floor_tw = row.top_tw + row.height_tw;
                            if exact && baseline_tw > floor_tw {
                                lines.extend(crate::cell_clip::floor_images(
                                    &mut images,
                                    baseline_tw,
                                    floor_tw,
                                ));
                            }
                        }
                        lines.push(RenderLine {
                            rotated: false,
                            downward: false,
                            baseline_tw: mantoconvert_units::Twips::new(baseline_tw),
                            runs,
                            images,
                            math,
                            checkboxes: place_checkboxes(
                                composed,
                                placed.box_tw.x0_tw,
                                placed.box_tw.width_tw,
                            ),
                        });
                        if let Some(line) = lines.last_mut() {
                            line.rotated = rotated;
                        }
                    }
                }
                rendered_tables.push(render_table(fragment, composed_table));
            }
            // Stable by baseline: the body lines precede the cell
            // lines of the same baseline (the body walked first).
            sort_lines(&mut lines);
            let to_render_rule = |rule: &layout::PageRule| RenderRule {
                x0_tw: mantoconvert_units::Twips::new(rule.x0_tw),
                x1_tw: mantoconvert_units::Twips::new(rule.x1_tw),
                top_tw: mantoconvert_units::Twips::new(rule.top_tw),
                thickness_tw: mantoconvert_units::Twips::new(rule.thickness_tw),
                // `None` stays `None`: the Word default (black)
                // is decided at drawing time (I-07).
                color: rule.color.map(|color| fill_color(Some(color))),
            };
            let mut rules: Vec<RenderRule> = page.rules.iter().map(to_render_rule).collect();
            rules.extend(hf_rules);
            // L-PARASHD (R-26): the paragraph fills paint first of all,
            // like the fill of a cell.
            if !page.fills.is_empty() {
                let fills = page.fills.iter().map(|fill| RenderFill {
                    x0_tw: Twips::new(fill.x0_tw),
                    y0_tw: Twips::new(fill.top_tw),
                    x1_tw: Twips::new(fill.x1_tw),
                    y1_tw: Twips::new(fill.top_tw + fill.thickness_tw),
                    color: fill_color(fill.color),
                });
                rendered_tables.insert(
                    0,
                    RenderTable {
                        fills: fills.collect(),
                        horizontals: Vec::new(),
                        verticals: Vec::new(),
                    },
                );
            }
            // T21b (laws L3/L4): the separator bands of the note
            // areas ride the same rule channel as the pBdr strokes
            // - a 10-twip black band is a rule like any other. The
            // T31j amendment: one separator per NOTING column.
            for rule in page
                .footnote_separators
                .iter()
                .chain([&page.endnote_separator].into_iter().flatten())
            {
                rules.push(to_render_rule(rule));
            }
            // DOCX-NEW causa 19 (law L-CHANGE-BAR): one 0.1 pt
            // vertical bar per changed paragraph of this page, at
            // the section text left minus 0.25 cm, spanning the
            // paragraph's placed lines.
            let change_bars = page_change_bars(page, layout_doc);
            // G3 (lotto 32, law INLINE-WPS): the as-character shapes
            // ride their placed line, where they hold the seat of an
            // image (L-SHAPELINE, R-43) - the content places in box
            // space exactly like the floating textboxes' (the same
            // re-anchor race and checkbox channel).
            let mut inline_boxes: Vec<pdf_out::RenderTextbox> = Vec::new();
            {
                let mut seats: Vec<(usize, i32, i32)> = Vec::new();
                for line in &mut lines {
                    let baseline_tw = line.baseline_tw.get();
                    line.images.retain(|image| {
                        if image.image >= SHAPE_SEAT {
                            let top_tw = baseline_tw - image.height_tw.get();
                            seats.push((image.image - SHAPE_SEAT, image.x_tw.get(), top_tw));
                        }
                        image.image < SHAPE_SEAT
                    });
                }
                seats.sort_unstable();
                for (shape, x_tw, y_tw) in seats {
                    let Some(tb) = inline_textboxes.get(shape) else {
                        continue;
                    };
                    // A group only keeps its room.
                    if tb.fill.is_none() && tb.stroke.is_none() && tb.lines.is_empty() {
                        continue;
                    }
                    let lines = tb
                        .lines
                        .iter()
                        .map(|tl| {
                            let placed_runs = crate::align::place_line_reanchors(
                                &tl.line,
                                tb.inset_left_tw + tl.box_left_tw,
                                tl.box_width_tw.max(1),
                                &race.refine(&tl.line, |font| font),
                            );
                            pdf_out::RenderLine {
                                rotated: false,
                                downward: false,
                                baseline_tw: mantoconvert_units::Twips::new(
                                    tl.line
                                        .runs
                                        .first()
                                        .map(|r| r.baseline_offset_tw)
                                        .unwrap_or(0),
                                ),
                                runs: placed_runs,
                                images: Vec::new(),
                                math: Vec::new(),
                                checkboxes: place_checkboxes(
                                    &tl.line,
                                    tb.inset_left_tw + tl.box_left_tw,
                                    tl.box_width_tw.max(1),
                                ),
                            }
                        })
                        .collect();
                    inline_boxes.push(pdf_out::RenderTextbox {
                        x_tw: mantoconvert_units::Twips::new(x_tw + tb.left_tw),
                        y_tw: mantoconvert_units::Twips::new(y_tw + tb.top_tw),
                        width_tw: mantoconvert_units::Twips::new(tb.width_tw),
                        height_tw: mantoconvert_units::Twips::new(tb.height_tw),
                        fill: tb.fill.map(|c| fill_color(Some(c))),
                        stroke: tb.stroke.map(|c| fill_color(Some(c))),
                        stroke_width_tw: mantoconvert_units::Twips::new(tb.stroke_width_tw),
                        corner_radius_tw: mantoconvert_units::Twips::new(tb.corner_radius_tw),
                        lines,
                    });
                }
            }
            let mut drawings = page.freeforms.clone();
            if !page.tables.is_empty() {
                let frame = &layout_doc.sections[page.section];
                drawings.extend(cell_anchor_freeforms(page, tables, frame));
            }
            let mut shadows = Vec::new();
            for drawing in &drawings {
                if let Some((seat, image)) = crate::shadow::paint(drawing, images.len()) {
                    images.push(image);
                    shadows.push(seat);
                }
            }
            Ok(RenderPage {
                width_tw: mantoconvert_units::Twips::new(width_tw),
                height_tw: mantoconvert_units::Twips::new(height_tw),
                lines,
                rules,
                tables: rendered_tables,
                change_bars,
                // h24 (law L-PGBORDERS): the section's page frame,
                // resolved by `pgframe` from the model.
                frame: frames.get(page.section).cloned().flatten(),
                anchored_images: page
                    .anchored_images
                    .iter()
                    .map(|img| pdf_out::RenderImage {
                        image: img.image_index,
                        x_tw: mantoconvert_units::Twips::new(img.x_tw),
                        y_tw: mantoconvert_units::Twips::new(img.y_tw),
                        width_tw: mantoconvert_units::Twips::new(img.width_tw),
                        height_tw: mantoconvert_units::Twips::new(img.height_tw),
                        floating: true,
                        behind_doc: img.position.behind_doc,
                        // L-SRCRECT (G3, law 4): the crop rides the
                        // position data through the layout; the
                        // placement itself reads the extent (the
                        // layout never widens, measured).
                        crop: img.position.src_rect.and_then(|src| {
                            crate::align::crop_extents(src, img.width_tw, img.height_tw)
                        }),
                    })
                    .chain(if page.tables.is_empty() {
                        Vec::new()
                    } else {
                        cell_anchor_images(page, tables, &layout_doc.sections[page.section])
                    })
                    // T28x-g: the section's header floats render
                    // page-absolute. G3 (law L-HF-SLOT): only the
                    // ones of THIS page's slot variant - the text's
                    // own T28d selection (a FIRST logo renders only
                    // on the section's first page under `titlePg`,
                    // never without it).
                    .chain(hf.get(page.section).into_iter().flat_map(|section_hf| {
                        let variant = page_hf_variant(
                            section_hf,
                            page_in_section[index] == 0,
                            (index + 1) as u32,
                        );
                        section_hf
                            .floating_images
                            .iter()
                            .filter(move |img| img.variant == variant)
                            .map(|img| pdf_out::RenderImage {
                                image: img.image_index,
                                x_tw: mantoconvert_units::Twips::new(img.x_tw),
                                y_tw: mantoconvert_units::Twips::new(img.y_tw),
                                width_tw: mantoconvert_units::Twips::new(img.width_tw),
                                height_tw: mantoconvert_units::Twips::new(img.height_tw),
                                floating: true,
                                behind_doc: img.behind_doc,
                                crop: img.crop,
                            })
                    }))
                    .chain(shadows)
                    .collect(),
                textboxes: stacked(&page.textboxes)
                    .into_iter()
                    .flat_map(|tb| {
                        // C3b (G3): the composed lines of a textbox
                        // are its OWN - the walk's parallel vectors
                        // pair by source index. The old
                        // `(paragraph_index, section_index)` match
                        // gave every textbox of one host paragraph
                        // the FIRST one's lines (the L5-198
                        // duplication: one text ~45 times, the other
                        // 65 lost).
                        let lines = textbox_lines
                            .get(tb.source_index)
                            .unwrap_or(&Vec::new())
                            .iter()
                            .map(|tl| {
                                // The box is the textbox (the
                                // paragraph lines) or the cell box
                                // (a table's lines, L-TXBX-TBL) - the
                                // line origins and the wrap live
                                // inside the VML insets (T22f second
                                // cycle), `place_line` works in box
                                // space.
                                let placed_runs = crate::align::place_line_reanchors(
                                    &tl.line,
                                    tb.position.inset_left_tw + tl.box_left_tw,
                                    tl.box_width_tw.max(1),
                                    &race.refine(&tl.line, |font| font),
                                );
                                pdf_out::RenderLine {
                                    rotated: false,
                                    downward: false,
                                    baseline_tw: mantoconvert_units::Twips::new(
                                        tl.line
                                            .runs
                                            .first()
                                            .map(|r| r.baseline_offset_tw)
                                            .unwrap_or(0),
                                    ),
                                    runs: placed_runs,
                                    images: Vec::new(),
                                    // T27b: a zone in a textbox does
                                    // not compose (zero instances).
                                    math: Vec::new(),
                                    // G3 (law L-FORMCHECK): the
                                    // textbox's checkbox squares place
                                    // in box space like the runs.
                                    checkboxes: place_checkboxes(
                                        &tl.line,
                                        tb.position.inset_left_tw + tl.box_left_tw,
                                        tl.box_width_tw.max(1),
                                    ),
                                }
                            })
                            .collect();
                        let shape = pdf_out::RenderTextbox {
                            x_tw: mantoconvert_units::Twips::new(tb.x_tw),
                            y_tw: mantoconvert_units::Twips::new(tb.y_tw),
                            width_tw: mantoconvert_units::Twips::new(tb.width_tw),
                            height_tw: mantoconvert_units::Twips::new(tb.height_tw),
                            fill: tb.fill.map(|c| pdf_out::Color {
                                r: c.r as f64 / 255.0,
                                g: c.g as f64 / 255.0,
                                b: c.b as f64 / 255.0,
                            }),
                            stroke: tb.stroke.map(|c| pdf_out::Color {
                                r: c.r as f64 / 255.0,
                                g: c.g as f64 / 255.0,
                                b: c.b as f64 / 255.0,
                            }),
                            stroke_width_tw: mantoconvert_units::Twips::new(tb.stroke_width_tw),
                            corner_radius_tw: mantoconvert_units::Twips::new(corner_radius_tw(
                                &tb.position,
                            )),
                            lines,
                        };
                        turned(shape, tb.position.rotation_60000)
                    })
                    .collect::<Vec<_>>()
                    .into_iter()
                    // DOCX-NEW causa 3c (law L-HFTXBX): the part
                    // textboxes chain after the body's -
                    // page-absolute, on the pages of their part,
                    // the lines placed in box space exactly like the
                    // body's (the insets are the box origin, the
                    // box-relative baseline rides the runs).
                    .chain(hf.get(page.section).into_iter().flat_map(|section_hf| {
                        // Collected eagerly: the `race` borrow ends
                        // inside this body (a lazy map would let the
                        // capture escape).
                        let page_number = page_in_section[index];
                        let variant =
                            page_hf_variant(section_hf, page_number == 0, (index + 1) as u32);
                        section_hf
                            .textboxes
                            .iter()
                            .filter(|tb| tb.variant == variant)
                            .filter(|tb| tb.page.is_none_or(|page| page == page_number))
                            .map(|tb| {
                                let lines = tb
                                    .lines
                                    .iter()
                                    .map(|tl| {
                                        let placed_runs = crate::align::place_line_reanchors(
                                            &tl.line,
                                            tb.inset_left_tw + tl.box_left_tw,
                                            tl.box_width_tw.max(1),
                                            &race.refine(&tl.line, |font| font),
                                        );
                                        pdf_out::RenderLine {
                                            rotated: false,
                                            downward: false,
                                            baseline_tw: mantoconvert_units::Twips::new(
                                                tl.line
                                                    .runs
                                                    .first()
                                                    .map(|r| r.baseline_offset_tw)
                                                    .unwrap_or(0),
                                            ),
                                            runs: placed_runs,
                                            images: Vec::new(),
                                            math: Vec::new(),
                                            // G3 (law L-FORMCHECK): the
                                            // part textbox places its
                                            // checkbox squares in box
                                            // space too.
                                            checkboxes: place_checkboxes(
                                                &tl.line,
                                                tb.inset_left_tw + tl.box_left_tw,
                                                tl.box_width_tw.max(1),
                                            ),
                                        }
                                    })
                                    .collect();
                                pdf_out::RenderTextbox {
                                    x_tw: mantoconvert_units::Twips::new(tb.x_tw),
                                    y_tw: mantoconvert_units::Twips::new(tb.y_tw),
                                    width_tw: mantoconvert_units::Twips::new(tb.width_tw),
                                    height_tw: mantoconvert_units::Twips::new(tb.height_tw),
                                    fill: tb.fill.map(|c| pdf_out::Color {
                                        r: c.r as f64 / 255.0,
                                        g: c.g as f64 / 255.0,
                                        b: c.b as f64 / 255.0,
                                    }),
                                    stroke: tb.stroke.map(|c| pdf_out::Color {
                                        r: c.r as f64 / 255.0,
                                        g: c.g as f64 / 255.0,
                                        b: c.b as f64 / 255.0,
                                    }),
                                    stroke_width_tw: mantoconvert_units::Twips::new(
                                        tb.stroke_width_tw,
                                    ),
                                    corner_radius_tw: mantoconvert_units::Twips::new(
                                        tb.corner_radius_tw,
                                    ),
                                    lines,
                                }
                            })
                            .collect::<Vec<_>>()
                    }))
                    // G3 (lotto 32, law INLINE-WPS): the as-character
                    // shapes close the textbox channel - after the
                    // floating ones, in walk order.
                    .chain(inline_boxes)
                    // G3 (lotto 33, law L-ANCSHAPE-CELL): the
                    // anchored shapes of this page's table cells - placed
                    // page-absolute off the host cell paragraph's first
                    // line (the golden's /Figure frames, zero flow
                    // consumption). The section frame is read lazily: a
                    // page without tables never touches the section list
                    // (the synthetic assembly probes may carry a page
                    // whose section index exceeds the probe's sections).
                    .chain(if page.tables.is_empty() {
                        Vec::new()
                    } else {
                        cell_anchor_textboxes(page, tables, &layout_doc.sections[page.section])
                    })
                    .collect(),
                // G3 (lotto 30, law L-VMFREEFORM): the painted
                // freeforms - the body's (placed by the layout, the
                // textbox twin law) chained with the section's
                // header/footer ones (page-absolute, the variant
                // selection of the floats, L-HF-SLOT).
                freeforms: drawings
                    .iter()
                    .filter(|drawing| drawing.shadow.is_none())
                    .map(render_freeform)
                    .chain(hf.get(page.section).into_iter().flat_map(|section_hf| {
                        let variant = page_hf_variant(
                            section_hf,
                            page_in_section[index] == 0,
                            (index + 1) as u32,
                        );
                        section_hf
                            .freeforms
                            .iter()
                            .filter(move |freeform| freeform.variant == variant)
                            .map(|freeform| freeform.clone().into_render())
                    }))
                    .collect(),
            })
        })
        .collect::<Result<Vec<_>, EngineError>>()?;
    // C3a: the digit glyphs the number column introduced join the
    // merged font tables - the ToUnicode map and the `/W` widths
    // the text channel reads (first-write-wins, like the merge).
    for note in digit_notes {
        if let Some(render_font) = fonts.get_mut(note.font) {
            render_font.to_unicode.entry(note.id).or_insert(note.text);
            render_font.widths.entry(note.id).or_insert(note.width_1000);
        }
    }
    // L-ZEROINK (G3): the phantom fonts leave the table.
    let mut pages = pages;
    let fonts = drop_unreferenced_fonts(&mut pages, fonts);
    Ok(RenderDocument {
        pages,
        fonts,
        images,
        metadata,
    })
}

/// L-ZEROINK (G3, `TMP\g3\diag-geom\verbale.md` LEGGE 2): a face no
/// placed structure references never joins the page resources. The
/// spaces-only runs (the rsid separators resolving the docDefaults
/// face while the letters around them carry an explicit family)
/// advance the pen but place nothing, so a face used ONLY by them
/// draws zero text ops - the reference keeps no phantom
/// Calibri/TNR on the 18 measured carriers (e.g. L4-125's /F2 on
/// 18 pages). The drop runs AFTER every consumer addressed the
/// table (the placement, the cell remap, the digit notes) and
/// rewrites the surviving references; a table where every face is
/// referenced returns unchanged - the corpus and campaign are
/// immune by construction (censuses `TMP\zeroink\`: zero
/// spaces-only runs and zero unreferenced faces on the 128).
/// Out-of-range references stay untouched: the render's validation
/// owns that error.
pub(crate) fn drop_unreferenced_fonts(
    pages: &mut [pdf_out::RenderPage],
    fonts: Vec<pdf_out::RenderFont>,
) -> Vec<pdf_out::RenderFont> {
    let mut used = vec![false; fonts.len()];
    let note_line = |line: &pdf_out::RenderLine, used: &mut Vec<bool>| {
        for run in &line.runs {
            if let Some(slot) = used.get_mut(run.font) {
                *slot = true;
            }
        }
        for zone in &line.math {
            for atom in &zone.atoms {
                if let Some(slot) = used.get_mut(atom.font) {
                    *slot = true;
                }
            }
        }
    };
    for page in pages.iter() {
        for line in &page.lines {
            note_line(line, &mut used);
        }
        for textbox in &page.textboxes {
            for line in &textbox.lines {
                note_line(line, &mut used);
            }
        }
    }
    if used.iter().all(|&referenced| referenced) {
        return fonts;
    }
    let mut remap = vec![0usize; fonts.len()];
    let mut kept = Vec::new();
    for (index, font) in fonts.into_iter().enumerate() {
        if used[index] {
            remap[index] = kept.len();
            kept.push(font);
        }
    }
    let remap_line = |line: &mut pdf_out::RenderLine| {
        for run in &mut line.runs {
            if let Some(&font) = remap.get(run.font) {
                run.font = font;
            }
        }
        for zone in &mut line.math {
            for atom in &mut zone.atoms {
                if let Some(&font) = remap.get(atom.font) {
                    atom.font = font;
                }
            }
        }
    };
    for page in pages.iter_mut() {
        for line in &mut page.lines {
            remap_line(line);
        }
        for textbox in &mut page.textboxes {
            for line in &mut textbox.lines {
                remap_line(line);
            }
        }
    }
    kept
}

/// Merges the cell composition fonts into the render fonts (T17e,
/// I-08 amendment): faces deduplicate by `(bytes, face_index)`
/// with a first-write-wins union of the Unicode and width maps -
/// the same law `pdf_out::merge` follows - and the returned remap
/// carries the old cell index of every font onto the merged
/// table. Empty `table_fonts` merges nothing: the body fonts keep
/// their indices and the bytes of a text-only document cannot
/// move.
fn merge_fonts(
    fonts: Vec<RenderFont>,
    table_fonts: Vec<RenderFont>,
) -> (Vec<RenderFont>, Vec<usize>) {
    let mut merged = fonts;
    let mut remap = Vec::with_capacity(table_fonts.len());
    for font in table_fonts {
        let index = match merged.iter().position(|existing| {
            existing.face_index == font.face_index
                && existing.synthetic == font.synthetic
                && existing.bytes == font.bytes
        }) {
            Some(index) => {
                // The same face met through the cells: the glyph
                // coverage is the union of both uses.
                let existing = &mut merged[index];
                for (id, text) in &font.to_unicode {
                    existing
                        .to_unicode
                        .entry(*id)
                        .or_insert_with(|| text.clone());
                }
                for (id, width) in &font.widths {
                    existing.widths.entry(*id).or_insert(*width);
                }
                index
            }
            None => {
                let index = merged.len();
                merged.push(font);
                index
            }
        };
        remap.push(index);
    }
    (merged, remap)
}

/// Renders one placed table fragment (T17e, I-08 amendment): pure
/// geometry in integer twips, measured from the page top like
/// every render type. The laws:
///
/// - **horizontals**: every boundary `b` carries the band
///   `[b, b + bt]` (the centerline at `b + bt/2` at emission). The
///   fragment top `rows[0].top_tw` is exterior - always emitted,
///   at a re-opening too - spanning `[L - hb, R + hb]`; each
///   interior `rows[i].top_tw` suppresses the columns a `vMerge`
///   Continue cell of that model row covers (`gridSpan` never
///   suppresses) and spans each contiguous surviving run; the
///   fragment end `rows.last().top_tw + height_tw` is exterior
///   again - closing, cut and bottom are one law.
/// - **verticals**: the outer `j = 0` and `j = n` always span
///   `[b_first, e_last + bt]`; an interior `j` is present in a
///   band iff a cell of that model row ends at `j` and one starts
///   at `j` (continue cells count), from `b_first + bt` (or the
///   first boundary that has it) to `e_last` (or the boundary
///   below its last band, plus `bt`).
/// - **fills**: every cell with `w:shd` fills its own row band
///   `[X[start], X[end]] x [row.top_tw, row.top_tw + height_tw]` -
///   border bands included, continue cells included, `bt = 0`
///   included.
///
/// `bt = 0` (a borderless chain) draws no stroke at all - the
/// text and the fills survive. Stroke colors stay `None`: the Word
/// default (black) is decided at drawing time, like the rules.
fn render_table(fragment: &PageTable, composed: &ComposedTable) -> RenderTable {
    // T28k: every stroke reads the per-cell resolved borders (law
    // L1) with the shared-edge conflict of law L2. A uniform table
    // without cell borders degenerates to the T28j/T17e emission
    // with identical bytes (the corpus invariant). The stroke
    // colors stay `None` (the Word black): carrying the declared
    // border colors is a declared lacuna - every measured border
    // is `auto` or `000000`.
    let n = composed.grid.len();
    // The absolute column edges: X[0] = L (the border's left
    // edge), X[n] = R.
    let mut x_edges = Vec::with_capacity(n + 1);
    let mut running = fragment.left_tw;
    x_edges.push(running);
    for column in &composed.grid {
        running += column.get();
        x_edges.push(running);
    }
    let left = x_edges[0];
    let right = x_edges[n];

    // The grid coverage of every model row: (start column, span,
    // continue) per cell - the suppression and presence laws read
    // it, the fill law walks the cells directly.
    let coverage: Vec<Vec<(usize, u32, bool)>> = composed
        .rows
        .iter()
        .map(|row| {
            let mut cells = Vec::with_capacity(row.cells.len());
            let mut column = 0usize;
            for cell in &row.cells {
                let start = column.min(n);
                cells.push((start, cell.span, cell.v_merge == VMerge::Continue));
                column = start + cell.span.max(1) as usize;
            }
            cells
        })
        .collect();

    let mut fills = Vec::new();
    let mut horizontals = Vec::new();
    let mut verticals = Vec::new();

    let Some(first) = fragment.rows.first() else {
        return RenderTable {
            fills,
            horizontals,
            verticals,
        };
    };
    let last = fragment.rows.last().expect("non-empty: the first exists");
    let b_first = first.top_tw;
    let e_last = last.top_tw + last.height_tw;

    // The fills: every shd cell over its own row band, whatever
    // the border thickness is.
    for row in &fragment.rows {
        let mut column = 0usize;
        for cell in &composed.rows[row.row].cells {
            let start = column.min(n);
            let end = (start + cell.span.max(1) as usize).min(n);
            if let Some(color) = cell.shd {
                fills.push(RenderFill {
                    x0_tw: Twips::new(x_edges[start]),
                    y0_tw: Twips::new(row.top_tw),
                    x1_tw: Twips::new(x_edges[end]),
                    y1_tw: Twips::new(row.top_tw + row.height_tw),
                    color: fill_color(Some(color)),
                });
            }
            column = end;
        }
    }

    // T28k: the stroke laws read the per-cell resolved borders.
    // Every shared edge draws the thicker visible resolution (law
    // L2); a `nil`+`nil` edge draws nothing; the outer edges read
    // the row's first/last cell; a uniform table without cell
    // borders degenerates to the T28j/T17e emission with identical
    // bytes (the corpus invariant). L-BORDERCOLOR (G3 diag-c3
    // verbale section 4, hunt 1): the WINNER's declared color rides
    // the pen - the color follows the same conflict resolution the
    // thickness follows, through the floor-safe T12b stroke channel
    // of the emission. An undeclared or `auto` color and a `nil`
    // side keep the Word black default (`None`); the merge key of
    // the contiguous stroke runs gains the color (adjacent bands of
    // equal thickness but different colors draw two strokes). The
    // certified 128 park declares zero non-auto border colors on
    // referenced tables (census `TMP\g3\bordercolor\`), so the
    // frozen bytes do not move.
    let band_cells = |model_row: usize| -> Vec<(usize, usize, &ComposedTableCell)> {
        composed.rows[model_row]
            .cells
            .iter()
            .scan(0usize, |column, cell| {
                let start = (*column).min(n);
                let end = (start + cell.span.max(1) as usize).min(n);
                *column = end;
                Some((start, end, cell))
            })
            .collect()
    };
    // The vertical resolution at every grid edge, per band (law L1:
    // the outer edges read the row's first/last cell, the interior
    // ones the conflict of the adjacent cells - law L2). L-BORDERCOLOR:
    // the edge carries the winner's color next to the thickness.
    let band_edges = |model_row: usize| -> Vec<EdgeBorder> {
        let cells = band_cells(model_row);
        let mut edges = vec![EdgeBorder::NONE; n + 1];
        let Some(&(_, _, first)) = cells.first() else {
            return edges;
        };
        edges[0] = EdgeBorder::of(&first.borders.left);
        edges[n] = EdgeBorder::of(&cells.last().expect("non-empty").2.borders.right);
        for (start, end, cell) in &cells {
            if *end < n {
                edges[*end] = EdgeBorder::of(&stronger(
                    &cell.borders.right,
                    &cells
                        .iter()
                        .find(|(s, _, _)| *s == *end)
                        .map(|(_, _, c)| c.borders.left.clone())
                        .unwrap_or(None),
                ));
            }
            let _ = start;
        }
        edges
    };
    // The horizontal resolution of one boundary per column: the
    // conflict of the cell above's bottom and the cell below's top
    // (law L2), with the vMerge suppression of the T17e law.
    // L-DUPBORDER: the resolution carries the winning STYLE too -
    // a `double` winner renders two pens (the thickness the
    // metrics read stays `side_border_tw`, emission only).
    let boundary_columns = |above: usize, below: usize| -> Vec<ColumnBorder> {
        let above_cells = band_cells(above);
        let below_cells = band_cells(below);
        let mut columns = vec![ColumnBorder::NONE; n];
        for (start, end, cell) in &below_cells {
            let top = stronger(
                &above_cells
                    .iter()
                    .find(|(s, e, _)| *s < *end && *e > *start)
                    .map(|(_, _, c)| c.borders.bottom.clone())
                    .unwrap_or(None),
                &cell.borders.top,
            );
            let resolution = ColumnBorder::of(&top);
            for column in &mut columns[*start..*end] {
                *column = resolution;
            }
        }
        // The vMerge suppression: a Continue cell's columns drop.
        for &(start, span, is_continue) in &coverage[below] {
            if is_continue {
                let end = (start + span.max(1) as usize).min(n);
                for column in &mut columns[start..end] {
                    *column = ColumnBorder::NONE;
                }
            }
        }
        columns
    };
    // One stroke per contiguous run of equal resolution (the merge
    // keeps the uniform emission identical). The exterior strokes
    // (top, closing) EXTEND past the outer verticals by half their
    // thickness; the interior boundaries INSET inside them (the
    // T17e/T28j measured law). L-DUPBORDER: a `double` run draws
    // TWO pens of the run's thickness - the first on the single's
    // own band [y, y+t], the second at [y+2t, y+3t] (the anchor
    // probe: same boundary top, 3x the single's total ink).
    let push_runs = |horizontals: &mut Vec<RenderTableStroke>,
                     columns: &[ColumnBorder],
                     edges: &[EdgeBorder],
                     y: i32,
                     exterior: bool| {
        let mut column = 0usize;
        while column < n {
            let resolution = columns[column];
            if resolution.thickness_tw == 0 {
                column += 1;
                continue;
            }
            let thickness = resolution.thickness_tw;
            let first = column;
            while column < n && columns[column] == resolution {
                column += 1;
            }
            let last = column - 1;
            let (x0, x1) = if exterior {
                (
                    if first == 0 {
                        left - edges[0].thickness_tw / 2
                    } else {
                        x_edges[first] - edges[first].thickness_tw / 2
                    },
                    if last == n - 1 {
                        right + edges[n].thickness_tw / 2
                    } else {
                        x_edges[last + 1] + edges[last + 1].thickness_tw / 2
                    },
                )
            } else {
                (
                    if first == 0 {
                        left + edges[0].thickness_tw / 2
                    } else {
                        x_edges[first] - edges[first].thickness_tw / 2
                    },
                    if last == n - 1 {
                        right - edges[n].thickness_tw / 2
                    } else {
                        x_edges[last + 1] + edges[last + 1].thickness_tw / 2
                    },
                )
            };
            let pen = |top: i32| RenderTableStroke {
                x0_tw: Twips::new(x0),
                x1_tw: Twips::new(x1),
                top_tw: Twips::new(top),
                thickness_tw: Twips::new(thickness),
                color: resolution.color,
            };
            horizontals.push(pen(y));
            if resolution.double {
                horizontals.push(pen(y + 2 * thickness));
            }
        }
    };

    // L-CUTBORDER (R-32): the first part of a cut table closes with the TOP
    // border of the table where its last row has none, the last part opens
    // with the BOTTOM one; every cell reads the outer cell over its first
    // column. The pen straddles the edge and takes no room.
    let last_row = composed.rows.len() - 1;
    let reopened = fragment.rows.iter().any(|row| row.continuation)
        || fragment.rows.windows(2).any(|w| w[1].row > w[0].row + 1);
    let goes_on = last.split || last.row < last_row;
    let merged = |row: usize, start: usize| {
        coverage
            .get(row)
            .is_some_and(|cells| cells.iter().any(|&(s, _, on)| s == start && on))
    };
    let push_cut = |horizontals: &mut Vec<RenderTableStroke>, closing: bool| {
        let (row, outer, y) = if closing {
            (last.row, 0, e_last)
        } else {
            (first.row, last_row, b_first)
        };
        let side = |cell: &ComposedTableCell, top: bool| {
            ColumnBorder::of(if top {
                &cell.borders.top
            } else {
                &cell.borders.bottom
            })
        };
        let over = |outer: usize, start: usize| {
            let cells = band_cells(outer).into_iter();
            cells
                .filter(|(s, e, _)| *s <= start && start < *e)
                .map(|(_, _, cell)| cell)
                .next()
        };
        let edges = band_edges(row);
        let cells = band_cells(row);
        // A vertical merge at the cut: above it ends with its own last cell or
        // stays open, below it is the only one to open again. A row cut in
        // two opens whole.
        let mut seen = std::collections::BTreeSet::new();
        let cut_row = first.lines.iter().any(|line| {
            seen.insert(line.cell)
                && line.host_row.is_none()
                && (line.paragraph, line.line) != (0, 0)
        });
        let crossed = !closing && !cut_row && cells.iter().any(|&(start, _, _)| merged(row, start));
        let mut runs: Vec<(usize, usize, ColumnBorder, bool)> = Vec::new();
        for (start, end, cell) in cells {
            if side(cell, !closing).thickness_tw > 0 {
                continue;
            }
            let (pen, inside) = if closing && (merged(row, start) || merged(row + 1, start)) {
                if !(row + 1..=last_row).all(|below| merged(below, start)) {
                    continue;
                }
                (over(last_row, start).map(|cell| side(cell, false)), true)
            } else {
                let joined = crossed && merged(row, start);
                if crossed && !joined && row != last_row {
                    continue;
                }
                let pen = over(outer, start).map(|cell| side(cell, closing));
                (pen, !closing && row == last_row && !joined)
            };
            let Some(pen) = pen.filter(|pen| pen.thickness_tw > 0) else {
                continue;
            };
            match runs.last_mut() {
                Some(run) if run.1 == start && (run.2, run.3) == (pen, inside) => run.1 = end,
                _ => runs.push((start, end, pen, inside)),
            }
        }
        for (start, end, pen, inside) in runs {
            let mut columns = vec![ColumnBorder::NONE; n];
            columns[start..end].fill(pen);
            let room = pen.thickness_tw * if pen.double { 3 } else { 1 };
            let top = if inside { y } else { y - room / 2 };
            push_runs(horizontals, &columns, &edges, top, true);
        }
    };
    if reopened && !goes_on && first.row != 0 {
        push_cut(&mut horizontals, false);
    }

    // The top exterior (also at a re-opening): the first fragment
    // row's resolved tops, per column run.
    if let Some(first_row) = fragment.rows.first() {
        let cells = band_cells(first_row.row);
        let edges = band_edges(first_row.row);
        let columns: Vec<ColumnBorder> = cells
            .iter()
            .flat_map(|(start, end, cell)| {
                vec![ColumnBorder::of(&cell.borders.top); end.saturating_sub(*start)].into_iter()
            })
            .collect();
        let columns = if columns.len() == n {
            columns
        } else {
            vec![ColumnBorder::NONE; n]
        };
        push_runs(&mut horizontals, &columns, &edges, b_first, true);
    }
    // The interior boundaries.
    for pair in fragment.rows.windows(2) {
        let columns = boundary_columns(pair[0].row, pair[1].row);
        let mut edges = band_edges(pair[1].row);
        // L-SHORTROW: over columns the row leaves out the row above decides.
        let above = band_edges(pair[0].row);
        let cells = &composed.rows[pair[1].row].cells;
        for (cell, edge) in [(cells.first(), 0), (cells.last(), n)] {
            if cell.is_some_and(|cell| cell.absent) {
                edges[edge] = above[edge];
            }
        }
        push_runs(&mut horizontals, &columns, &edges, pair[1].top_tw, false);
    }
    // The fragment end: closing, cut and bottom are one law - the
    // last fragment row's resolved bottoms.
    if let Some(last_row) = fragment.rows.last() {
        let cells = band_cells(last_row.row);
        let edges = band_edges(last_row.row);
        let columns: Vec<ColumnBorder> = cells
            .iter()
            .flat_map(|(start, end, cell)| {
                vec![ColumnBorder::of(&cell.borders.bottom); end.saturating_sub(*start)].into_iter()
            })
            .collect();
        let columns = if columns.len() == n {
            columns
        } else {
            vec![ColumnBorder::NONE; n]
        };
        push_runs(&mut horizontals, &columns, &edges, e_last, true);
    }

    if goes_on && !reopened && first.row == 0 && last.row != 0 {
        push_cut(&mut horizontals, true);
    }

    // The verticals: the outer edges per band (the row's
    // first/last cell resolution), the interior edges in the bands
    // where a cell ends at the edge and one starts at it. Adjacent
    // bands of equal thickness merge into one stroke.
    {
        let bands: Vec<(usize, i32)> = fragment
            .rows
            .iter()
            .map(|row| (row.row, row.top_tw))
            .collect();
        let closing_max = fragment
            .rows
            .last()
            .map(|row| {
                band_cells(row.row)
                    .iter()
                    .map(|(_, _, cell)| side_border_tw(&cell.borders.bottom))
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        // Outer left and right: one stroke per contiguous run of
        // equal resolution (thickness AND color), per band.
        for &edge_index in &[0usize, n] {
            let mut pending: Option<(i32, i32, i32, Option<pdf_out::Color>)> = None;
            for (bi, &(model_row, top)) in bands.iter().enumerate() {
                let edges = band_edges(model_row);
                let thickness = edges[edge_index].thickness_tw;
                let color = edges[edge_index].color;
                let y0 = if bi == 0 { b_first } else { top };
                let y1 = if bi + 1 == bands.len() {
                    e_last + closing_max
                } else {
                    bands[bi + 1].1
                };
                match (&mut pending, thickness) {
                    (Some((_, sy1, st, sc)), t) if *st == t && *sc == color && *sy1 == y0 => {
                        *sy1 = y1;
                    }
                    (Some((sy0, sy1, st, sc)), _) => {
                        // A stroke that stops dips below the top border of
                        // the band, as the interior ones do.
                        let dip = if thickness == 0 {
                            composed.rows[model_row].border_top_tw
                        } else {
                            0
                        };
                        verticals.push(RenderTableVertical {
                            x_tw: Twips::new(x_edges[edge_index]),
                            y0_tw: Twips::new(*sy0),
                            y1_tw: Twips::new(*sy1 + dip),
                            thickness_tw: Twips::new(*st),
                            color: *sc,
                        });
                        pending = (thickness > 0).then_some((y0, y1, thickness, color));
                    }
                    (None, t) if t > 0 => pending = Some((y0, y1, thickness, color)),
                    (None, _) => {}
                }
            }
            if let Some((sy0, sy1, st, sc)) = pending.take() {
                verticals.push(RenderTableVertical {
                    x_tw: Twips::new(x_edges[edge_index]),
                    y0_tw: Twips::new(sy0),
                    y1_tw: Twips::new(sy1),
                    thickness_tw: Twips::new(st),
                    color: sc,
                });
            }
        }
        // Interior edges: present in the bands where a cell ends
        // at the edge and one starts at it. Contiguous present
        // bands of equal thickness merge into one stroke; a stroke
        // that STOPS dips below the following band's top border
        // (the T17e law: `next top + bt`), one that continues
        // ends at the plain boundary.
        for (j, &x_edge) in x_edges.iter().enumerate().take(n).skip(1) {
            let mut pending: Option<(i32, i32, i32, Option<pdf_out::Color>)> = None;
            for (bi, &(model_row, top)) in bands.iter().enumerate() {
                let cells = band_cells(model_row);
                let present =
                    cells.iter().any(|(_, e, _)| *e == j) && cells.iter().any(|(s, _, _)| *s == j);
                let edges = band_edges(model_row);
                let thickness = edges[j].thickness_tw;
                let color = edges[j].color;
                let active = present && thickness > 0;
                let y0 = if bi == 0 {
                    b_first + composed.rows[model_row].border_top_tw
                } else {
                    top
                };
                if active {
                    match &mut pending {
                        Some((_, sy1, st, sc)) if *st == thickness && *sc == color => {
                            *sy1 = if bi + 1 == bands.len() {
                                e_last
                            } else {
                                bands[bi + 1].1
                            };
                        }
                        _ => {
                            if let Some((sy0, sy1, st, sc)) = pending.take() {
                                verticals.push(RenderTableVertical {
                                    x_tw: Twips::new(x_edge),
                                    y0_tw: Twips::new(sy0),
                                    y1_tw: Twips::new(sy1),
                                    thickness_tw: Twips::new(st),
                                    color: sc,
                                });
                            }
                            pending = Some((
                                y0,
                                if bi + 1 == bands.len() {
                                    e_last
                                } else {
                                    bands[bi + 1].1
                                },
                                thickness,
                                color,
                            ));
                        }
                    }
                } else if let Some((sy0, _, st, sc)) = pending.take() {
                    // The stroke stops here: it dips below this
                    // band's top border (the pending end already
                    // sits at this band's top).
                    verticals.push(RenderTableVertical {
                        x_tw: Twips::new(x_edge),
                        y0_tw: Twips::new(sy0),
                        y1_tw: Twips::new(top + composed.rows[model_row].border_top_tw),
                        thickness_tw: Twips::new(st),
                        color: sc,
                    });
                }
            }
            if let Some((sy0, sy1, st, sc)) = pending.take() {
                verticals.push(RenderTableVertical {
                    x_tw: Twips::new(x_edge),
                    y0_tw: Twips::new(sy0),
                    y1_tw: Twips::new(sy1),
                    thickness_tw: Twips::new(st),
                    color: sc,
                });
            }
        }
    }
    // The render law emits the verticals left to right: the
    // outer edges and the interior boundaries interleaved by x.
    verticals.sort_by_key(|vertical| vertical.x_tw.get());

    // L-CELLBOX (R-26): the boxes of the paragraphs, over the cell fills.
    let boxes = crate::cell_box::box_ink(fragment, composed);
    fills.extend(boxes.fills);
    horizontals.extend(boxes.horizontals);
    verticals.extend(boxes.verticals);

    // T22b (law LN2): a nested fragment renders clipped at the
    // host cell's right border edge - strokes and fills cut at the
    // clip (dropped when they start at or past it), verticals at
    // or past the clip dropped. A top-level fragment is its own
    // bound: nothing is cut.
    let clip = fragment.clip_right_tw;
    let cut = |x1: i32| -> i32 { clip.map_or(x1, |clip| x1.min(clip)) };
    fills.retain(|fill| clip.is_none_or(|clip| fill.x0_tw.get() < clip));
    for fill in &mut fills {
        fill.x1_tw = Twips::new(cut(fill.x1_tw.get()));
    }
    horizontals.retain(|stroke| clip.is_none_or(|clip| stroke.x0_tw.get() < clip));
    for stroke in &mut horizontals {
        stroke.x1_tw = Twips::new(cut(stroke.x1_tw.get()));
    }
    verticals.retain(|vertical| clip.is_none_or(|clip| vertical.x_tw.get() < clip));

    RenderTable {
        fills,
        horizontals,
        verticals,
    }
}

/// The table border thickness the render laws read (T17e): the
/// top border of the resolved chain, exactly like `table_flow` -
/// `single sz=4` is 10 tw, `nil` and absence nothing. Declared
/// duplication of `table_flow` (the T11a precedent: the consumers
/// pin the rule independently).
fn cut_region_top(
    cut: bool,
    last_placed: Option<(i32, i32)>,
    border_top_tw: i32,
    margin_top_tw: i32,
    natural_top: i32,
) -> i32 {
    if !cut {
        return natural_top;
    }
    let (top_tw, height_tw) = last_placed.expect("a cut region tracks its last row");
    if height_tw == 0 {
        return natural_top;
    }
    top_tw + border_top_tw + margin_top_tw
}

fn table_border_tw(composed: &ComposedTable) -> i32 {
    side_border_tw(&composed.resolution.borders.top)
}

/// The pen of a border style, in eighths of a point (law L-BSTYLE, R-19
/// par. 7): a `thick` one is twice the declared size, a `dashSmallGap` one
/// at least a point.
fn pen_eighths(style: &docx_model::BorderStyle, eighths: u32) -> u32 {
    match style {
        docx_model::BorderStyle::Other(name) if name == "thick" => eighths.saturating_mul(2),
        docx_model::BorderStyle::Other(name) if name == "dashSmallGap" => eighths.max(8),
        _ => eighths,
    }
}

/// Whether `style` draws two lines a line apart (law L-BSTYLE).
fn is_double(style: &docx_model::BorderStyle) -> bool {
    matches!(style, docx_model::BorderStyle::Double)
        || matches!(style, docx_model::BorderStyle::Other(name) if name == "triple")
}

/// A paragraph rule with the pen its style draws (law L-BSTYLE).
/// The sides and the fill of a paragraph box (R-26, laws L-PBDRSIDE and
/// L-PARASHD). `level_hanging_tw` is the hanging of the list level, which
/// serves when the paragraph declares none.
fn box_sides(resolved: &ParagraphProps, level_hanging_tw: i32) -> layout::BoxSides {
    let indent = resolved.indent.unwrap_or_default();
    let first = match (indent.first_line, indent.hanging) {
        (Some(first_line), _) => first_line.get(),
        (None, hanging) => -hanging.map_or(level_hanging_tw, |tw| tw.get()),
    };
    let fill = match resolved.shading {
        Some(ParagraphFill::Solid(color)) => Some(color),
        Some(ParagraphFill::Clear) | None => None,
    };
    layout::BoxSides {
        left_tw: Some(indent.left.map_or(0, |tw| tw.get()) + first.min(0)),
        left: drawn_rule(&resolved.border_left.as_deref().cloned()),
        right: drawn_rule(&resolved.border_right.as_deref().cloned()),
        between: resolved.border_between,
        between_inherited: resolved.border_between_inherited,
        fill,
    }
}

fn drawn_rule(border: &Option<BorderBottom>) -> Option<BorderBottom> {
    let mut border = border.clone()?;
    let eighths = pen_eighths(&border.style, u32::from(border.width_eighths));
    border.width_eighths = u8::try_from(eighths).unwrap_or(u8::MAX);
    if is_double(&border.style) {
        border.style = docx_model::BorderStyle::Double;
    }
    Some(border)
}

/// One border side's thickness in twips (T28j law L3): a `single`
/// sz=4 is 10 tw, `nil` and absence nothing. L-PENTRUNC: 2.5 tw per
/// eighth of a point, truncated (sz=5 is 12 tw).
fn side_border_tw(border: &Option<docx_model::Border>) -> i32 {
    match border {
        Some(border) if border.style != docx_model::BorderStyle::Nil => {
            let eighths = pen_eighths(&border.style, border.size_eighths);
            i32::try_from(u64::from(eighths) * 5 / 2).unwrap_or(i32::MAX)
        }
        _ => 0,
    }
}

/// The row-pitch contribution of one border side (L-DOUBLE): the
/// single's `sz/8`, a `double` carries three whole pens.
/// The pen's own width stays `side_border_tw`.
fn side_pitch_tw(border: &Option<docx_model::Border>) -> i32 {
    match border {
        Some(b) if is_double(&b.style) => side_border_tw(border).saturating_mul(3),
        _ => side_border_tw(border),
    }
}

/// Half the left border of the table's first cell (law L-HALFPEN, R-39):
/// what LibreOffice moves a table by.
fn half_first_border_tw(table: &Table, table_left: &Option<docx_model::Border>) -> i32 {
    let first = table.rows.first().and_then(|row| row.cells.first());
    let own = first.and_then(|cell| cell.borders.left.as_ref());
    side_pitch_tw(&own.or(table_left.as_ref()).cloned()) / 2
}

/// Half the right border of the same cell (law L-CELLROOM, R-39).
fn half_first_right_border_tw(table: &Table, table_right: &Option<docx_model::Border>) -> i32 {
    let first = table.rows.first().and_then(|row| row.cells.first());
    let own = first.and_then(|cell| cell.borders.right.as_ref());
    side_pitch_tw(&own.or(table_right.as_ref()).cloned()) / 2
}

/// The left margin of the table's first cell.
fn first_left_margin_tw(table: &Table, margins: &docx_styles::CellMargins) -> i32 {
    let first = table.rows.first().and_then(|row| row.cells.first());
    let own = first.and_then(|cell| cell.cell_margins.left);
    own.unwrap_or(margins.left).get()
}

/// The shared-edge conflict (T28k law L2): the thicker VISIBLE
/// resolution wins, order irrelevant; a `nil` or absent side never
/// wins; two non-visible resolutions draw nothing.
/// L-DUPBORDER amendment: on a thickness TIE the `double` style
/// wins (the measured L2-057 16/17 boundary - the chain insideH
/// single sz=4 above, a double sz=4 below, LO renders the pair).
/// The thickness is identical, so every metric that reads the
/// winner (bt, boxes, anchors, fit) is unchanged - only the
/// emission gains the second pen. A THICKER side still wins over a
/// double: the preference never overrides the thickness.
fn stronger(
    a: &Option<docx_model::Border>,
    b: &Option<docx_model::Border>,
) -> Option<docx_model::Border> {
    let double =
        |border: &Option<docx_model::Border>| border.as_ref().is_some_and(|b| is_double(&b.style));
    match (side_border_tw(a), side_border_tw(b)) {
        (0, 0) => None,
        (ta, tb) if tb > ta => b.clone(),
        (ta, tb) if ta > tb => a.clone(),
        _ => {
            if double(b) && !double(a) {
                b.clone()
            } else {
                a.clone()
            }
        }
    }
}

/// One horizontal boundary column's resolution (L-DUPBORDER): the
/// thickness every metric reads (unchanged by the law) plus
/// whether the winning style is `double` - a double winner emits
/// two pens instead of one, `[b, b+t]` and `[b+2t, b+3t]` (the
/// anchor probe: same boundary top, 3x the single's total ink).
/// L-BORDERCOLOR: the winner's declared color rides the pen (the
/// run merge compares it - equal thickness, different colors draw
/// two strokes).
#[derive(Debug, Clone, Copy, PartialEq)]
struct ColumnBorder {
    thickness_tw: i32,
    double: bool,
    color: Option<pdf_out::Color>,
}

impl ColumnBorder {
    const NONE: ColumnBorder = ColumnBorder {
        thickness_tw: 0,
        double: false,
        color: None,
    };

    /// The resolution of one resolved border side.
    fn of(border: &Option<docx_model::Border>) -> ColumnBorder {
        ColumnBorder {
            thickness_tw: side_border_tw(border),
            double: border.as_ref().is_some_and(|b| is_double(&b.style)),
            color: border_color(border),
        }
    }
}

/// One grid edge's vertical resolution per band (L-BORDERCOLOR):
/// the thickness the metrics read plus the winner's color - the
/// vertical strokes merge on both.
#[derive(Debug, Clone, Copy, PartialEq)]
struct EdgeBorder {
    thickness_tw: i32,
    color: Option<pdf_out::Color>,
}

impl EdgeBorder {
    const NONE: EdgeBorder = EdgeBorder {
        thickness_tw: 0,
        color: None,
    };

    /// The resolution of one resolved border side.
    fn of(border: &Option<docx_model::Border>) -> EdgeBorder {
        EdgeBorder {
            thickness_tw: side_border_tw(border),
            color: border_color(border),
        }
    }
}

/// One composed line of a textbox (G3, law L-TXBX-TBL): the line and
/// its own placement box, relative to the box content origin (the
/// left inset). The paragraphs share the content width; a table's
/// cell lines carry their own cell boxes (the `HfLine` precedent of
/// the part tables).
#[derive(Debug, Clone)]
pub struct TextboxLine {
    /// The composed line (the box-relative baseline rides the T12d
    /// run-offset channel).
    pub line: ComposedLine,
    /// The line's box left, relative to the content origin (0 for
    /// the paragraphs, the cell box for a table's line).
    pub box_left_tw: i32,
    /// The line's box width (the content width for the paragraphs,
    /// the cell box for a table's line).
    pub box_width_tw: i32,
    /// The top of the line below the box top; a table's line keeps the
    /// top of its table (L-BOXCLIP).
    pub top_tw: i32,
}

/// One inline `wps:wsp` shape collected by the walk (G3, lotto 32,
/// law INLINE-WPS, `TMP\g3\wt-inlinewps\verbale.md`): the as-character
/// object its line holds like an image (`SHAPE_SEAT`). The assembly draws
/// the box where the line puts that image.
#[derive(Debug, Clone)]
pub struct InlineTextbox {
    /// The left and top effect extents, before the box.
    pub left_tw: i32,
    pub top_tw: i32,
    /// The drawn box width in twips (the extent width, or the
    /// SWAPPED height when rotated +-90/270).
    pub width_tw: i32,
    /// The drawn box height in twips (`H_eff`).
    pub height_tw: i32,
    /// The `wps:spPr` background fill.
    pub fill: Option<docx_model::Color>,
    /// The `a:ln` stroke color.
    pub stroke: Option<docx_model::Color>,
    /// The `a:ln` stroke width in twips.
    pub stroke_width_tw: i32,
    /// The radius of the round corners, in twips (L-ROUNDBOX).
    pub corner_radius_tw: i32,
    /// The shape's left content inset (the content lines place in box
    /// space, the floating textbox law).
    pub inset_left_tw: i32,
    /// The composed content lines (the `compose_textbox` machine).
    pub lines: Vec<TextboxLine>,
}

/// The composed walk output: everything the engine needs to finish
/// the document - the paginator input plus the placement data that
/// `layout` deliberately does not carry (I-06: no text in the
/// layout input). Renamed from the T12 `Composed` when that name
/// became the public compose result (I-08 amendment).
pub(crate) struct WalkOutput {
    /// The paragraphs composed beside an object of an earlier one, as
    /// (anchor, paragraph).
    pub(crate) beside: Vec<(usize, usize)>,
    /// The paragraphs whose text runs beside an object placed on the page,
    /// with the top of the text there.
    pub(crate) page_wraps: Vec<(usize, i32)>,
    pub(crate) layout: LayoutDocument,
    /// Per paragraph, its lines in the same order as
    /// `ParagraphFlow::lines` - the placement key of I-06.
    pub(crate) lines: Vec<Vec<ComposedLine>>,
    /// Page size per section index, in twips.
    pub(crate) section_sizes: Vec<(i32, i32)>,
    /// The render font table, still open (T20b): the per-page
    /// header/footer values compose after the pagination and can
    /// carry glyphs the walk never met - the finish moves to the
    /// assembly time.
    pub(crate) fonts: FontTable,
    /// The fallback reasons the walk itself found (T16c): the
    /// numbering levels that do not count in decimal. The engine
    /// merges them with the parser's list (I-08 decision 7).
    pub(crate) fallback_reasons: Vec<FallbackReason>,
    /// The composed tables (T17c): cell composition only, consumed
    /// by the render (T17e) - the layout interleaving is T17d.
    pub(crate) tables: Vec<ComposedTable>,
    /// The fonts of the cell composition (T17c isolation law):
    /// they stay out of `fonts` until the assembly merges the two
    /// tables (T17e), so a document without tables cannot move its
    /// rendered bytes. Still open since T20b, like `fonts`.
    pub(crate) table_fonts: FontTable,
    /// The interned image XObjects (T19): one entry per distinct
    /// media part the walk placed, in first-use order - the font
    /// interning law mirrored onto the images. Still OPEN since
    /// T28d (the header/footer parts intern through the same
    /// table, before and after the pagination): the caller finishes
    /// it (`ImageTable::finish`) once the per-page pass is done.
    pub(crate) images: ImageTable,
    /// Anchored (floating) images from `wp:anchor` + `wrapNone`
    /// (T22d): collected during the walk, positioned by layout.
    #[expect(dead_code)]
    pub(crate) anchored_images: Vec<layout::AnchoredImage>,
    /// VML textbox composed lines (T22e): parallel to
    /// `LayoutDocument.textboxes` - one entry per textbox, containing
    /// its composed lines with glyphs for rendering.
    pub(crate) textbox_lines: Vec<Vec<TextboxLine>>,
    /// The inline `wps:wsp` shapes (G3, lotto 32, law INLINE-WPS):
    /// one entry per as-character shape, placed by the assembly at
    /// its host line's seat.
    pub(crate) inline_textboxes: Vec<InlineTextbox>,
    /// The static header/footer of every section (T20a): the
    /// composed line, its anchor and its clamp, consumed by the
    /// assembly when it places the pages.
    pub(crate) hf: Vec<SectionHf>,
}

/// One placed static header/footer line (T20a): the composed line
/// plus everything the assembly places it with - the anchor
/// baseline, the absolute column box and the text-area clamp the
/// paginator received for the same section.
#[derive(Debug, Clone)]
pub struct HfLine {
    /// The composed line (the run and glyph data, `w:jc` included).
    pub line: ComposedLine,
    /// The anchor baseline in twips: header `w:header + A`, footer
    /// `page height - w:footer - D` (laws L3/L4).
    pub baseline_tw: i32,
    /// Left edge of the line's column box, absolute page twips.
    pub box_left_tw: i32,
    /// Width of the line's column box.
    pub box_width_tw: i32,
    /// The text-area clamp in twips: header `w:header + A + D`
    /// (the extent bottom), footer `page height - w:footer -
    /// (A + D)` (the extent top) - law L5.
    pub clamp_tw: i32,
    /// G3 (law L-LN3-bis, `TMP\g3\lnnum\verbale.md` §5): whether
    /// this line joins the hf numbering - every part paragraph's
    /// line unless its pStyle names a DEFINED style of styleId
    /// `Footer`/`Header` (the built-in pair LibreOffice excludes;
    /// table lines stay out, an unmeasured shape).
    pub numbered: bool,
    /// The height the line number reads (law L-LNSHRINK).
    pub height_tw: i32,
    /// The paragraph borders this line opens or closes (law L-HFRULE,
    /// R-33).
    pub rules: Vec<HfRule>,
    /// L-HFTBLINK (R-33): the borders and fills of the part table this
    /// line opens.
    pub table: Option<RenderTable>,
}

/// A border rule of a header/footer line, page coordinates.
#[derive(Debug, Clone, Copy)]
pub struct HfRule {
    pub top_tw: i32,
    pub thickness_tw: i32,
    pub color: Option<docx_model::Color>,
}

/// One composed table (T17c, I-08 amendment - ratifica differita
/// alla revisione di campagna): the cell composition the render
/// consumes (T17e). The declared grid travels verbatim (law L1),
/// the style chain resolved by T17b with it; the section index
/// places the table in the document flow for the T17d
/// interleaving.
#[derive(Debug, Clone)]
pub struct ComposedTable {
    /// Section the table belongs to.
    pub section: usize,
    /// The declared column grid (`w:gridCol`), verbatim.
    pub grid: Vec<Twips>,
    /// The resolved table style chain (T17b, `resolve_table`).
    pub resolution: TableResolution,
    /// Rows, top to bottom.
    pub rows: Vec<ComposedTableRow>,
    /// The host-cell geometry of a nested table (T22b, laws
    /// LN1/LN2), in the HOST's border-edge coordinates: the
    /// content-box left (`start + the cell's left margin`) and the
    /// cell's right border edge (`start + width + bt`). `None` on
    /// a top-level table; `table_flow` folds the nested table's
    /// own indent into the LN1 left edge.
    pub host_cell_rel: Option<(i32, i32)>,
    /// The table's left edge relative to the section's text left
    /// (T28k law L7): `tblInd` minus the FIRST cell's left margin
    /// - the quirk the golden master measures.
    pub left_offset_tw: i32,
    /// The declared-alignment shift (DOCX-NEW causa 12, law
    /// L-TBLJC): CENTER half the flow-box slack, RIGHT the whole
    /// slack. Already folded into `left_offset_tw`; a NESTED table
    /// reads it here because its own left edge lives in
    /// `host_cell_rel` terms (`table_flow`).
    pub align_extra_tw: i32,
    /// The NESTED FLOATING geometry (T28h laws L1-L3), in the
    /// HOST's border-edge coordinates: the clamped cell-box left
    /// (relative to the host's grid origin) and the `tblpY`
    /// offset. `None` on every in-flow table.
    pub floating: Option<(i32, i32)>,
    /// The TOP-LEVEL floating geometry (T28x-f, laws TF1/TF2; G3
    /// L-PGFLOAT): the declared `tblpX`/`tblpY` offsets and their
    /// anchor frames - the table renders at the ordinary in-flow
    /// position plus them (the page anchors read the page edge /
    /// page top instead), and the flow after it ignores its
    /// footprint (law TF3). `None` on every in-flow and nested
    /// table.
    pub top_float: Option<layout::TopFloat>,
    /// The anchored wps shapes collected inside this table's cells
    /// (G3 lotto 33, law L-ANCSHAPE-CELL): wrapNone figures the
    /// golden places page-absolute from the HOST CELL PARAGRAPH -
    /// the assembly resolves each one against the paginator's placed
    /// cell lines (the paragraph's first line box top, the cell's
    /// content-box left). Empty on every table without in-cell
    /// anchored shapes (the whole certified park, the census).
    pub cell_shapes: Vec<CellAnchorShape>,
}

/// One anchored shape collected inside a table cell (G3 lotto 33,
/// law L-ANCSHAPE-CELL, verbale `TMP/g3/wt-ancshape-in-cell/`): the
/// wrapNone rect the golden renders as a white-filled stroked frame
/// (the L5-199 certificate boxes) or its filled preset twin (the
/// L5-230 arrows, which keep the honest reason). The seat identifies
/// the host cell paragraph the paginator places; the geometry is the
/// VML fallback twin's (the winning half per the causa-3c law) with
/// the Choice's paint stamped on top (the twin carries no paint).
#[derive(Debug, Clone)]
pub struct CellAnchorShape {
    /// The host row's index into `ComposedTable::rows`.
    pub row: usize,
    /// The host cell's index into the row's cells.
    pub cell: usize,
    /// The host paragraph's index into the cell's composed
    /// paragraphs.
    pub paragraph: usize,
    /// The cell's CONTENT-BOX left relative to the table's grid
    /// origin (`start_tw + the cell's left margin`, the geometric
    /// box - NOT the text pad of L-FILETTO-INSET): the measured
    /// column origin of the in-cell anchors (the L5-199 golden:
    /// border 1140 + cellMar 108 = 1248 tw, exact on every wide
    /// shape).
    pub column_left_rel_tw: i32,
    /// L-CELLIMG-MARGIN: the cell's content width, the right clamp of
    /// a margin-relative picture (layoutInCell).
    pub content_width_tw: i32,
    /// The shape geometry: the VML twin's position (offsets,
    /// extent) and relatives.
    pub position: docx_model::TextboxPosition,
    /// The Choice-stamped paint.
    pub fill: Option<docx_model::Color>,
    /// The stroke color.
    pub stroke: Option<docx_model::Color>,
    /// The stroke width, twips.
    pub stroke_width_tw: i32,
    /// L-ANCHOR-CELL (emendamento I-08 additivo, ratifica differita):
    /// the interned image index when the anchor is a `wp:anchor`
    /// picture rather than a shape. The position is the same law:
    /// X = content-box left + posOffset, Y = host paragraph top +
    /// posOffset. `None` for a shape.
    pub image: Option<usize>,
    /// The outline of a drawing (a line, a block arrow) that stands on
    /// the same seat; `None` for a box or a picture.
    pub freeform: Option<layout::Freeform>,
}

impl CellAnchorShape {
    /// The page position of a box or a drawing, `None` when its host
    /// paragraph has no line on this page.
    fn seat_tw(
        &self,
        entry: &layout::PageTable,
        frame: &layout::SectionFrame,
    ) -> Option<(i32, i32)> {
        let host = owned_lines(entry, self.row).find(|line| {
            line.cell == self.cell && line.paragraph == self.paragraph && line.line == 0
        })?;
        let position = &self.position;
        let x_tw = match position.h_relative {
            docx_model::TextboxRelative::Margin => frame.text_left_tw + position.left_tw,
            docx_model::TextboxRelative::Page => position.left_tw,
            _ => entry.left_tw + self.column_left_rel_tw + position.left_tw,
        };
        let y_tw = match position.v_relative {
            docx_model::TextboxRelative::Margin => frame.text_top_tw + position.top_tw,
            docx_model::TextboxRelative::Page => position.top_tw,
            _ => host.box_tw.y0_tw + position.top_tw,
        };
        Some((x_tw, y_tw))
    }
}

/// One composed table row (T17c; T28k: the per-row aggregates):
/// its height, its cells and the row-level laws the paginator
/// reads.
#[derive(Debug, Clone)]
pub struct ComposedTableRow {
    /// Row height in twips (law L2): the max across the row's
    /// non-Continue cells; a row of Continue cells only is 0.
    pub height_tw: i32,
    /// Cells, left to right.
    pub cells: Vec<ComposedTableCell>,
    /// Declared row height (`w:trHeight`, T28c laws L1-L4): travels
    /// to the paginator's flow; the natural `height_tw` above stays
    /// content-only.
    pub tr_height: Option<docx_model::TrHeight>,
    /// Header-row flag (`w:tblHeader`, T28c laws L5/L6).
    pub tbl_header: bool,
    /// `w:cantSplit` (L-ATSPLIT, G3): the row never splits at a
    /// page boundary - it moves whole.
    pub cant_split: bool,
    /// The row's top filetto (T28k laws L3/L4): the boundary
    /// aggregate - the max of the table side its position faces, the
    /// row's resolved cell tops and the shared-edge conflict with
    /// the row above's bottoms. The anchors and the fit read it.
    pub border_top_tw: i32,
    /// G3 (law L-ENTRY-BT-BIS): the max over columns of the row's
    /// shared-edge conflicts ALONE - the seed-less twin of
    /// `border_top_tw` (see `TableRowFlow::cells_top_tw` for the
    /// measured matrix). The interior advance consumes it.
    pub cells_top_tw: i32,
    /// G3 (law L-ENTRY-BT-BIS, second seat): the max over columns
    /// of the row's cells' OWN effective top borders - the
    /// conflict-less, seed-less twin of `own_border_top_tw` (see
    /// `TableRowFlow::cells_own_top_tw`). The interior atLeast
    /// declared box's own term reads it.
    pub cells_own_top_tw: i32,
    /// The row's OWN top filetto (L-EMPTYROW-H, G3): the max of the
    /// table side the row faces and its resolved cell tops WITHOUT
    /// the shared-edge conflict with the row above's bottoms - a
    /// `nil` own top is 0. The atLeast declared box reads THIS term
    /// (`own + m_top + max(stack, H) + m_bot`), not the boundary:
    /// the real L3-066 rows (top nil, bottom single sz4, trHeight
    /// 300) pitch at 300 in the golden master, 310 under the
    /// boundary reading (the black-box bisect
    /// `TMP\g3\engine-laws\sonda-emptyrow-bisect.txt`, mutant m4).
    /// Equals `border_top_tw` whenever the row's own top is at
    /// least as thick as the row above's bottom (the symmetric
    /// fixtures and the DOCK-ADV acts - the T28c reconciliation).
    pub own_border_top_tw: i32,
    /// The row's effective bottom band (T28s-bis stadio 2b): the
    /// max of the table side the row faces (`bottom` for the last
    /// row, `insideH` otherwise) and the cells' direct
    /// `w:tcBorders` bottoms. The row-box/fit seats and the float
    /// footprint read it (a cell `nil` cannot suppress the seed
    /// there); the plain table-exit step of a following paragraph
    /// reads `cells_bottom_tw` instead (G3 law L-EXIT-CELLS - the
    /// E-matrix `TMP\g3\wt-l5rhythm27\probe_exit_band.txt`: the
    /// REN3 outer kept this reading because its shape - table
    /// `none` + cell sz-4 filets - reads identically under both).
    pub border_bottom_tw: i32,
    /// G3 (law L-FLOAT-Y-ENTRY): the max of the row's cells'
    /// EFFECTIVE bottom borders alone (no table-side seed - a
    /// declared side verbatim with `nil` suppressing, an absent side
    /// inheriting the boundary the row faces). The opening boundary
    /// of a top-level float departing from this row's table consumes
    /// it (see `TableRowFlow::cells_bottom_tw` for the measured
    /// matrix).
    pub cells_bottom_tw: i32,
    /// The row's aggregated top margin (T28k law L6): the max of
    /// the table value and the cells' declared `w:tcMar` tops.
    pub margin_top_tw: i32,
    /// The row's aggregated bottom margin (T28k law L6).
    pub margin_bottom_tw: i32,
}

/// The per-row border/margin aggregates `compose_table` collects
/// before folding them into `ComposedTableRow` (the tuple grew past
/// clippy's complexity threshold with the L-ENTRY-BT-BIS seats).
#[derive(Default)]
struct RowAggregates {
    border_top_tw: i32,
    cells_top_tw: i32,
    cells_own_top_tw: i32,
    own_border_top_tw: i32,
    border_bottom_tw: i32,
    cells_bottom_tw: i32,
    margin_top: i32,
    margin_bottom: i32,
}

/// The text of a turned cell (L-BTLR-BOX, L-TBRL, R-18): its lines run up from
/// the floor of the cell - their boxes count from there - and stand
/// side by side, left to right, across the content width.
#[derive(Debug, Clone)]
pub struct UpwardText {
    /// The content width of the cell, in twips.
    pub width_tw: i32,
    /// L-TBRL: the lines run down from the ceiling instead and follow
    /// one another from right to left.
    pub down: bool,
    /// The composed paragraphs, left to right.
    pub paragraphs: Vec<ComposedCellParagraph>,
}

/// One composed table cell (T17c): the merged geometry and the
/// composed paragraphs. A `Continue` cell carries no paragraphs -
/// the merged region belongs to its restart row (law L5; the census
/// found zero continue cells with text across the campaign) - but
/// keeps its resolved borders (T28k law L8: continue cells draw).
#[derive(Debug, Clone)]
pub struct ComposedTableCell {
    /// Grid columns this cell spans (`w:gridSpan`).
    pub span: u32,
    /// Vertical merge state (`w:vMerge`).
    pub v_merge: VMerge,
    /// L-SHORTROW (R-19): the columns the row leaves out, not a cell.
    pub absent: bool,
    /// Cell background (`w:shd`, law L6): the fill renders at T17e.
    pub shd: Option<Color>,
    /// The cell's borders resolved against the table sides for its
    /// position (T28k law L1): a declared side carries verbatim
    /// (`nil` included), an absent side inherits the table side the
    /// position faces (`top`/`bottom`/`left`/`right` on the outer
    /// edges, `insideH`/`insideV` on the inner ones). A `nil`-style
    /// or absent resolution draws nothing.
    pub borders: ResolvedCellBorders,
    /// The cell's vertical alignment (T28f law VF4), verbatim from
    /// the model.
    pub v_align: docx_model::VAlign,
    /// C3c (G3, law L-BTLR): the cell renders its text rotated
    /// (`w:textDirection btLr`) - the assembly bakes the anchor
    /// corrections and the emission swaps the text matrix.
    pub rotated: bool,
    /// L-BTLR-BOX: the whole text of a rotated cell, broken against the
    /// height it runs along; `paragraphs` then holds its anchor only.
    pub upward: Option<UpwardText>,
    /// The cell's composed paragraphs, top to bottom.
    pub paragraphs: Vec<ComposedCellParagraph>,
    /// The cell's blocks in document order (T22b): paragraphs and
    /// nested tables, interleaved. The indices align with the
    /// layout's - `Paragraph(i)` into `paragraphs`, `Table(t)` into
    /// the same `tables` vector the walk builds (a nested table is
    /// interned before its host, which reserves its own index only
    /// after the composition returns). Empty reads the paragraphs
    /// in vector order - the pre-T22b convention.
    pub blocks: Vec<layout::CellBlock>,
}

/// The per-side cell borders resolved against the table (T28k law
/// L1): each side carries the effective border - the cell's own
/// declaration or the table side its position faces.
#[derive(Debug, Clone, Default)]
pub struct ResolvedCellBorders {
    pub top: Option<docx_model::Border>,
    pub bottom: Option<docx_model::Border>,
    pub left: Option<docx_model::Border>,
    pub right: Option<docx_model::Border>,
}

/// One cell paragraph composed on the cell box (T17c): the resolved
/// R-04 properties plus its broken lines. `flow_lines` and `lines`
/// stay index-aligned, like the document walk's.
#[derive(Debug, Clone)]
pub struct ComposedCellParagraph {
    /// `w:keepNext` (resolved): on the first paragraph of a row it
    /// chains the row to the next one (law L-ROWCHAIN).
    pub keep_with_next: bool,
    /// Line spacing rule of the paragraph (R-02, resolved through
    /// the L7 underlay).
    pub line_rule: LineRule,
    /// `w:spacing w:before` in twips (resolved, R-04).
    pub spacing_before_tw: i32,
    /// `w:spacing w:after` in twips (resolved, R-04).
    pub spacing_after_tw: i32,
    /// The paragraph's bottom border (R-04 section 4.1 errata).
    pub border_bottom: Option<BorderBottom>,
    /// The borders and the fill to draw (law L-CELLBOX, R-26).
    pub frame: Option<Box<crate::cell_box::CellBox>>,
    /// C3c (G3, law L-INKSTACK): the vertAlign runs' raised ink
    /// above the line box top - the vAlign-center stack grows by
    /// it (the L3-072 dagger; zero on ordinary paragraphs, T12d).
    pub ink_exceed_tw: i32,
    /// `w:widowControl` resolved (L-FLOATWIDOW, R-32).
    pub widow_control: bool,
    /// The broken lines, pagination-ready (I-06 shape).
    pub flow_lines: Vec<LineFlow>,
    /// The same lines with their glyphs (I-05 amendment).
    pub lines: Vec<ComposedLine>,
    /// L-NOTETBL: the footnote flows each line carries, index-aligned
    /// with `flow_lines`/`lines` (the cell twin of the body's
    /// `LineNoteRef` push) - the note renders in the area of the page
    /// whose placed cell line carries the reference.
    pub note_flows: Vec<Vec<usize>>,
    /// G3 (law L-TBLROW-STACK-bis): the single this paragraph's
    /// auto-N trailing lead reads - the standard-metrics single at
    /// the paragraph's STYLE-CHAIN size (see the layout twin,
    /// `CellParagraphFlow::lead_single_tw`).
    pub lead_single_tw: i32,
    /// L-CELL-CONTEXT: this paragraph's own `contextualSpacing` flag,
    /// the AND term of the same-style boundary suppression.
    pub contextual_spacing: bool,
    /// L-CELL-CONTEXT: the paragraph style id, the same-style gate of
    /// the boundary suppression.
    pub style_id: Option<String>,
    /// L-CELLAUTO: the spacing as declared, before the cell settles it.
    pub auto: AutoTerms,
}
/// Composes one document into the layout input plus the placement
/// data: every section as a frame (R-12 D1), every top-level
/// paragraph with its resolved properties (R-04) and its broken
/// lines (I-05) - the same walk the T10/T11 gates froze, now
/// retaining the glyphs. Tables compose (T17c), interleave into
/// the flow blocks the paginator reads (T17d) and render through
/// the assembly (T17e). Engine-internal since T13 (I-08 Q5): the
/// entry points are `Engine::convert`/`Engine::compose`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compose_document(
    document: &Document,
    styles: &Styles,
    store: &FontStore,
    shaper: &Shaper,
    package: &Package,
    // L-BRCLEAR: the paragraphs a clearing break opened, as (section,
    // block) indices.
    cleared: &std::collections::BTreeSet<(usize, usize)>,
    // L-BANDPAGE: the paragraphs that reach a later page than the object the
    // walk would run them beside, with their first line there.
    parted: &std::collections::BTreeMap<usize, usize>,
    // L-PAGEWRAP: how far below the top of the text the first line of the
    // `page_wraps` paragraphs stands.
    above: &std::collections::BTreeMap<usize, i32>,
    // L-COLFLOW: the columns the paragraphs stand in; without an entry the
    // explicit column breaks tell.
    column_runs: &crate::columns::ColumnRuns,
) -> Result<WalkOutput, EngineError> {
    let mut beside: Vec<(usize, usize)> = Vec::new();
    let mut page_wraps: Vec<(usize, i32)> = Vec::new();
    let mut sections: Vec<SectionFrame> = document
        .sections
        .iter()
        .map(|section| {
            let page = &section.page; // T22a (law L1): the equal grid - per-column width
            // `(filo - (N-1)*gap)/N`, the `w:space` gap, integer
            // division (the campaign references divide exactly; a
            // non-dividing filo floors - declared gap).
            let (column_count, column_gap_tw) = match section.columns {
                ColumnLayout::Single => (1u32, 0i32),
                ColumnLayout::Multiple { count, space_tw } => (count, space_tw.get()),
            };
            let filo = page.width.get() - page.margins.left.get() - page.margins.right.get();
            let widths: Vec<i32> = section.column_widths.iter().map(|w| w.get()).collect();
            let column_gaps_tw: Vec<i32> = section.column_spaces.iter().map(|s| s.get()).collect();
            // L-COLFIT (R-24): the columns fill the text area.
            let gaps: Vec<i32> = (0..widths.len())
                .map(|j| column_gaps_tw.get(j).copied().unwrap_or(column_gap_tw))
                .collect();
            SectionFrame {
                text_top_tw: page.margins.top.get(),
                text_bottom_tw: page.height.get() - page.margins.bottom.get(),
                text_left_tw: page.margins.left.get(),
                column_width_tw: if column_count > 1 {
                    (filo - (column_count as i32 - 1) * column_gap_tw) / column_count as i32
                } else {
                    filo
                },
                column_count,
                column_gap_tw,
                column_widths_tw: crate::columns::fitted_widths(&widths, &gaps, filo),
                column_gaps_tw,
                header_extent_bottom_tw: None,
                footer_extent_top_tw: None,
                title_page: false,
                hf_variants: layout::HfVariantClamps::default(),
                break_kind: section.break_kind,
                grid_line_pitch_tw: section.grid_line_pitch.map(|p| p as i32),
            }
        })
        .collect();
    // N2-4 (law L-WT7, the L5-108 regression, probe
    // `sonda_landscape.py`): a continuous section whose page FORMAT
    // differs from the previous one - a `w:pgSz` change, the
    // landscape rotations of the direzione-testo documents - BREAKS
    // the page in the golden master. The engine degrades the break
    // kind there; the layout never sees a page-format change on a
    // continuous flow. (The first section's kind is inert.)
    // L-CONTPAGE (R-12): the section stays on the page it finds, whose
    // vertical margins hold on the next pages too.
    let page_owners = page_owners(document, styles);
    for index in 1..sections.len() {
        if sections[index].break_kind != docx_model::SectionBreakKind::Continuous {
            continue;
        }
        let page = &document.sections[index].page;
        let previous = &document.sections[index - 1].page;
        if page.width != previous.width || page.height != previous.height {
            sections[index].break_kind = docx_model::SectionBreakKind::NextPage;
        } else {
            let owner = &sections[page_owners[index]];
            let (top, bottom) = (owner.text_top_tw, owner.text_bottom_tw);
            sections[index].text_top_tw = top;
            sections[index].text_bottom_tw = bottom;
        }
    }
    let turning_blocks = turning_blocks(document, styles, &page_owners);
    // T22a: the wrap width of each section's body threads - the
    // per-column box for a multi-column section, the exact pre-T22a
    // arithmetic for a single column (byte-identity of the
    // single-column corpus).
    let wrap_widths: Vec<(i32, f64)> = document
        .sections
        .iter()
        .enumerate()
        .map(|(index, section)| {
            let page = &section.page;
            match section.columns {
                ColumnLayout::Single => (
                    page.width.get() - page.margins.left.get() - page.margins.right.get(),
                    page.width.to_points()
                        - page.margins.left.to_points()
                        - page.margins.right.to_points(),
                ),
                ColumnLayout::Multiple { .. } => {
                    let tw = sections[index].column_width_tw;
                    (tw, tw as f64 / 20.0)
                }
            }
        })
        .collect();
    let section_sizes: Vec<(i32, i32)> = document
        .sections
        .iter()
        .map(|section| (section.page.width.get(), section.page.height.get()))
        .collect();
    // G3 (law L-TBLIND-UNIFIED): the document runs a legacy
    // compatibility mode (`compatibilityMode` absent or <= 14) - the
    // table border keeps the cellMar subtraction there; mode >= 15
    // (the letters, 112 of the 244 G3 documents) drops it. The same
    // read the justified-compression budget does below.
    let legacy_cellmar = document.compatibility_mode.is_none_or(|mode| mode <= 14);

    let mut table = FontTable::new();
    // T17c: the cell composition shapes on its own table - the
    // isolation law. A face only used inside cells never enters the
    // render fonts, so the PDF bytes cannot move (byte-identity
    // over the campaign pairs); T17e merges the two tables.
    let mut cell_fonts = FontTable::new();
    // N2-2: the document's embedded fonts join both tables (the
    // cell text and the parts ask for families the store may not
    // have - the embedded carry serves them too, L-EMB4).
    table.load_embedded(package);
    cell_fonts.load_embedded(package);
    table.balanced_spaces = document.balance_space_width;
    cell_fonts.balanced_spaces = document.balance_space_width;
    table.hyphenation = document.auto_hyphenation;
    cell_fonts.hyphenation = document.auto_hyphenation;
    let mut paragraphs: Vec<ParagraphFlow> = Vec::new();
    let mut lines: Vec<Vec<ComposedLine>> = Vec::new();
    let mut tables: Vec<ComposedTable> = Vec::new();
    // T22d: collect all anchored images from the document
    let mut all_anchored_images: Vec<layout::AnchoredImage> = Vec::new();
    // T22e: collect all VML textboxes from the document
    let mut all_textboxes: Vec<layout::Textbox> = Vec::new();
    // T22e: composed lines for each textbox (parallel to all_textboxes)
    let mut all_textbox_lines: Vec<Vec<TextboxLine>> = Vec::new();
    // G3 (lotto 32, law INLINE-WPS): the as-character shapes, placed
    // by the assembly at their host line's seat.
    let mut inline_textboxes: Vec<InlineTextbox> = Vec::new();
    // G3 (law L-VLINE-WRAP, lotto 25): the `v:line` stroke-box
    // barriers - the wrapped, paragraph-relative lines the layout
    // arms on their anchor paragraph's flow (the L-WPS3 textbox's
    // twin in the N2-1 machine).
    let mut all_vml_lines: Vec<layout::VmlLineBarrier> = Vec::new();
    // G3 (lotto 30, law L-VMFREEFORM): the painted freeforms - the
    // anchor-relative boxes and box-relative polygons of the body
    // walk, stably z-sorted at the end (the top-level shapes in
    // ascending z, probe E; the group members keep their document
    // order, probe D - they inherit the group's z).
    let mut all_freeforms: Vec<layout::Freeform> = Vec::new();
    // The document flow (I-06 amendment, T17d): one block per
    // paragraph and per composed table, in walk order. A table
    // without a grid composes to `None` and emits no block - the
    // parser's fallback reason already covers it.
    let mut blocks: Vec<FlowBlock> = Vec::new();
    // C3c (G3, law L-TFPUSH): the paragraphs the walker anchors
    // below a preceding top-level float's exit, and the pending
    // mark - the FIRST paragraph WITH CONTENT after a floating
    // table takes it (the empty ones flow under the overlay,
    // 013749590).
    let mut float_push: Vec<usize> = Vec::new();
    let mut list_auto: Option<ListAuto> = None;
    let mut pending_float_push = false;
    // L-FLOATBARRIER: the float leaves no room beside itself, so the
    // empty paragraphs behind it go below as well.
    let mut float_blocks = false;
    // G3 (law L-SECTMARK-COALESCE): the mark-only paragraph indices -
    // every placed line empty of content (the R-04 D3 pilcrow) and no
    // anchored shape collected. The layout coalesces the inline-sectPr
    // host's mark with the section break when it does not fit
    // (`TMP\g3\sectmark\step0_probes_v2.txt`); every other use of the
    // flag is future law.
    let mut mark_only: Vec<usize> = Vec::new();
    let mut empty_box_hosts: Vec<usize> = Vec::new();
    let mut line_drops: Vec<(usize, usize, i32)> = Vec::new();
    // Interning of the style identity (T16a): one key per distinct
    // pStyle, `None` for the default style. Built in walk order -
    // the assignment is deterministic for a deterministic input.
    let mut style_keys: HashMap<Option<String>, u32> = HashMap::new();
    // The numbering counters (T16c, golden law L2): DOCX-NEW causa 9
    // (law L-SHAREDCOUNTER) - one table per ABSTRACT (shared by every
    // numId referencing it), one counter per level. A counter first
    // read at its start; a `w:startOverride` RESETS the shared
    // counter once, at its numId's first overridden level (probe
    // `probe_c9_lo.py` G1: 1,2,5,6,7,8, R-05 L-SKIPLVL); use-then-increment; a
    // shallower paragraph resets the deeper levels.
    let mut numbering_counters: HashMap<u32, BTreeMap<u32, u32>> = HashMap::new();
    // The numIds whose startOverride already fired.
    let mut fired_resets: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut fallback_reasons: Vec<FallbackReason> = Vec::new();
    // T19: the interned image XObjects - one per distinct media
    // part the walk places, first use wins.
    let mut images = ImageTable::new();
    // L-PICBULLET (R-05): a picture that does not read leaves the sign.
    for part in crate::picture_bullet::used(document, styles) {
        if let Some(index) =
            images.intern_part(package, &part, "numbering", &mut fallback_reasons)?
        {
            table.pictures.insert(part.clone(), index);
            cell_fonts.pictures.insert(part, index);
        }
    }
    // T21b (law L6): the note numbers assigned by reference order,
    // before the body walk consumes them - the same walk order, so
    // the number a reference renders is the one its note heads with.
    let (note_numbers, footnote_drafts, endnote_drafts) = assign_note_numbers(document, styles);
    // T21b: the line-level references the layout binds a page's
    // footnote area to (law L1), in walk order.
    let mut note_refs: Vec<LineNoteRef> = Vec::new();
    // N2-1 stage B: the active beside-wrap region (None while no
    // wrapped anchor is open). A new section or a non-paragraph
    // block closes it - the flow cursor only walks paragraphs.
    let mut wrap_bands: Option<WrapBands>;
    // L-FLOATBESIDE: the room beside the floating table that opened the
    // region, `None` for the region of an anchored shape.
    let mut float_lanes: Option<FloatLanes> = None;
    // L-NBSPGLUE (re-diagnosis): the document's compatibility-mode
    // gate - shared by the body walk, the tables and the note flows.
    let glue_modern = document.compatibility_mode.is_none_or(|mode| mode >= 15);
    // L-CELL-COMPRESS (T31x): the explicit >= 15 gate the body reads
    // for the justified-compression budget - absent means no budget.
    let cell_compression = document.compatibility_mode.is_some_and(|mode| mode >= 15);

    for (section_index, section) in document.sections.iter().enumerate() {
        // N2-1 stage B: the region never crosses a section (the
        // flow cursor resets with the section frame).
        wrap_bands = None;
        // L-COLWRAP: the column the explicit breaks lead to.
        let mut column = 0usize;
        for (block_index, block) in section.body.iter().enumerate() {
            let before_turn = block_index < turning_blocks[section_index]
                && section.columns == ColumnLayout::Single
                && document.sections[section_index - 1].columns == ColumnLayout::Single;
            let wrap_width = wrap_widths[section_index - usize::from(before_turn)];
            let Block::Paragraph(paragraph) = block else {
                // N2-1 stage B: a table block closes the region
                // (the flow cursor only walks paragraphs). A float right
                // behind another one still counts it (L-FLOATSIDE).
                let above = (float_lanes.take().zip(wrap_bands.take())).filter(|_| {
                    block_index > 0 && matches!(section.body[block_index - 1], Block::Table(_))
                });
                // T17e: an in-vocabulary table is parsed (T17a),
                // composed (T17c), interleaved (T17d) and rendered
                // - the walk no longer owns a `Feature::Table`
                // reason. The parser's reasons stay honest for the
                // out-of-vocabulary shapes (no grid, nesting).
                // L-NOTETBL: whether THIS table composed - the reason
                // site below the table scope reads it (a cell
                // reference of a composed table renders, so only the
                // dangling ones keep the honest reason).
                let mut table_composed = false;
                if let Block::Table(docx_table) = block {
                    let column_left_tw = (section.columns == ColumnLayout::Single)
                        .then(|| section.page.margins.left.get());
                    let lanes = FloatLanes::of(
                        docx_table,
                        wrap_width.0,
                        column_left_tw,
                        styles,
                        legacy_cellmar,
                    );
                    // R-40: the page break around the opening cell.
                    let after_break = block_index > 0
                        && matches!(section.body[block_index - 1], Block::Paragraph(_));
                    let last_line = paragraphs
                        .last_mut()
                        .filter(|_| after_break)
                        .and_then(|above| above.lines.last_mut());
                    let mut opened = None;
                    if let Some(line) = last_line {
                        if line.page_break_after {
                            opened = without_opening_space(docx_table);
                        } else if docx_table.props.floating.is_none()
                            && opening_paragraph(docx_table).is_some_and(|first| {
                                styles.resolve_paragraph(first).page_break_before == Some(true)
                            })
                        {
                            line.page_break_after = true;
                        }
                    }
                    let docx_table = opened.as_ref().unwrap_or(docx_table);
                    // Without room beside it the table is an ordinary
                    // float of the margin frame (law L-FLOATWIDE).
                    let in_flow;
                    let docx_table = if lanes.is_none() && is_column_float(docx_table) {
                        let mut table = docx_table.clone();
                        if let Some(props) = table.props.floating.as_mut() {
                            props.horz_anchor = docx_model::HorzAnchor::Margin;
                            props.horz_anchor_absent = false;
                        }
                        in_flow = table;
                        &in_flow
                    } else {
                        docx_table
                    };
                    // T28x-f: a top-level `w:tblpPr` in the measured
                    // vocabulary (the parser owns the honest reasons
                    // for the outside shapes) FLOATS - the layout
                    // applies the declared `tblpX`/`tblpY` offsets
                    // and the flow after it ignores its footprint
                    // (laws TF1-TF3, the letter 013749590 probes).
                    // T28h: the NESTED-only floating laws stay - a
                    // top-level float with no in-vocabulary
                    // `tblpPr` (the parser's reason) flows on.
                    let page = &document.sections[section_index].page;
                    // T28h law L3: the page's right edge in
                    // text-relative coordinates (the clamp frame
                    // of a nested floating table).
                    let page_right_rel = page.width.get() - page.margins.left.get();
                    // T28n law W2: the pct base is the section's
                    // text column (the full filo, margins removed).
                    let filo =
                        page.width.get() - page.margins.left.get() - page.margins.right.get();
                    // T31c: the table-level math reason now reads what
                    // the cell composition could NOT resolve (the
                    // guard failures and the out-of-perimeter
                    // constructs) instead of the blind T27a walk - a
                    // zone that composes discharges its reason.
                    let mut cell_math: Vec<String> = Vec::new();
                    // T31o: the image services - the cell images
                    // intern into the WALK's XObject table (the
                    // dedup law of the body) and their honest
                    // reasons (the intern rejections, the non-inline
                    // wraps) surface here, once per top-level table.
                    let mut cell_images = CellImages {
                        package,
                        table: &mut images,
                        reasons: Vec::new(),
                        location: format!("body[{block_index}]"),
                    };
                    // L-CELLMARK (G3, the wrap verbale law 6): the
                    // numbering services - the cell markers count in
                    // the DOCUMENT sequence (the body walk's own
                    // counters) and their honest reasons surface
                    // here, once per table (the cell_math pattern).
                    let mut cell_numbering = CellNumbering {
                        counters: &mut numbering_counters,
                        fired_resets: &mut fired_resets,
                        reasons: Vec::new(),
                        location: format!("body[{block_index}]"),
                        default_tab_stop: document.default_tab_stop,
                        html_space: HtmlSpace::of(document),
                    };
                    let table_index = compose_table(
                        docx_table,
                        section_index,
                        styles,
                        store,
                        shaper,
                        &mut cell_fonts,
                        None,
                        page_right_rel,
                        None,
                        Some(filo),
                        // DOCX-NEW causa 12 (L-TBLJC): the alignment
                        // box is the section's COLUMN (the wrap
                        // width) - a table in a multi-column section
                        // centers inside its own column (the
                        // 07533/31041 goldens: W = column, no move).
                        Some(wrap_width.0),
                        None,
                        // L-NOTETBL: the body tables carry the note
                        // numbers - their cell references render.
                        Some(&note_numbers),
                        legacy_cellmar,
                        glue_modern,
                        cell_compression,
                        &mut tables,
                        &mut cell_math,
                        &mut cell_images,
                        &mut cell_numbering,
                    )?;
                    for reason in std::mem::take(&mut cell_numbering.reasons) {
                        push_reason_once(&mut fallback_reasons, reason.feature, &reason.location);
                    }
                    if let Some(index) = table_index {
                        if let Some(props) = &docx_table.props.floating {
                            // L-TBLPXSPEC: the centred offset is
                            // (text column - grid) / 2, the margin
                            // frame origin (the golden's centring).
                            let text_column = {
                                let page = &document.sections[section_index].page;
                                page.width.get()
                                    - page.margins.left.get()
                                    - page.margins.right.get()
                            };
                            let grid_sum: i32 = tables[index].grid.iter().map(|g| g.get()).sum();
                            let named_x = named_left_tw(props, text_column, grid_sum);
                            // G3 L-PGFLOAT: the anchor frames travel
                            // with the offsets - a page-anchored X
                            // reads the page edge, a page-anchored Y
                            // the page top (the layout's laws).
                            // Additive I-06/I-07 amendment (L-FIX-173-C):
                            // an absent-horzAnchor float inherits the
                            // NEXT table's tblW as its width.
                            let float_lanes_absent = lanes.is_none();
                            let successor_width = match section.body.get(block_index + 1) {
                                Some(Block::Table(next))
                                    if props.horz_anchor_absent && float_lanes_absent =>
                                {
                                    match next.props.width {
                                        docx_model::TableWidth::Fixed(w) if w.get() > 0 => {
                                            Some(w.get())
                                        }
                                        _ => None,
                                    }
                                }
                                _ => None,
                            };
                            if let Some(width) = successor_width {
                                let scaled = scale_grid_to(&tables[index].grid, i64::from(width));
                                tables[index].grid = scaled;
                            }
                            // L-FLOATCLEAR: outside the text column the
                            // table leaves the text alone, and counts its
                            // place from the top margin.
                            let clear = column_left_tw.is_some_and(|left_tw| {
                                clears_column(&tables[index], props, wrap_width.0, left_tw)
                            });
                            let from_margin_tw = (clear
                                && props.vert_anchor == docx_model::VertAnchor::Margin)
                                .then(|| section.page.margins.top.get());
                            tables[index].top_float = Some(layout::TopFloat {
                                width_tw: successor_width,
                                x_tw: named_x
                                    .or(props.tblp_x.map(|tw| tw.get()))
                                    .unwrap_or_default(),
                                y_tw: props.tblp_y.get() + from_margin_tw.unwrap_or(0),
                                x_page: props.horz_anchor == docx_model::HorzAnchor::Page,
                                y_page: props.vert_anchor == docx_model::VertAnchor::Page
                                    || from_margin_tw.is_some(),
                                // L-ROWFIT-BOTTOM: the page height feeds
                                // the translated-body clamp (layout law).
                                // L-FLOATDEPTH (R-32): from mode 15 on the
                                // table stops at the text bottom.
                                page_height_tw: if legacy_cellmar {
                                    section.page.height.get()
                                } else {
                                    0
                                },
                                table_gap_tw: (!props.tblp_x_spec_center)
                                    .then(|| props.right_from_text.map_or(0, |gap| gap.get())),
                                bottom_gap_tw: bottom_gap_tw(props),
                            });
                            // C3c (law L-TFPUSH): the first content
                            // paragraph after this float anchors
                            // below its exit.
                            if !clear {
                                pending_float_push = true;
                                float_blocks = !has_side_room(&tables[index], props, wrap_width.0);
                            }
                            if let Some(lanes) = lanes.filter(|_| !clear) {
                                let height_tw = tables[index]
                                    .rows
                                    .iter()
                                    .map(declared_row_height)
                                    .sum::<i32>()
                                    + bottom_gap_tw(props);
                                let mut region = lanes.region(props.tblp_y.get(), height_tw);
                                let mut free = Some(lanes);
                                if let Some((other, bands)) = above {
                                    free = free.and_then(|lanes| lanes.between(&other));
                                    region.region_top_tw =
                                        region.region_top_tw.min(bands.region_top_tw);
                                    region.region_bottom_tw =
                                        region.region_bottom_tw.max(bands.region_bottom_tw);
                                }
                                float_blocks |= free.is_none();
                                wrap_bands = free.is_some().then_some(region);
                                float_lanes = free;
                            }
                        }
                        blocks.push(FlowBlock::Table(index));
                    }
                    // T27a/T31c: a math zone inside a cell (or a
                    // nested table) that did not resolve keeps its
                    // honest `Feature::Math` reason at the table's
                    // body location, once per name - the names now
                    // come from the cell composition itself (a zone
                    // that composes discharges; the out-of-perimeter
                    // kinds stay). A table that did not compose at
                    // all falls back to the blind model walk.
                    let unresolved = if table_index.is_some() {
                        cell_math
                    } else {
                        table_math(block)
                    };
                    for name in unresolved {
                        fallback_reasons.push(FallbackReason {
                            feature: Feature::Math(name),
                            location: format!("body[{block_index}]"),
                        });
                    }
                    // T31o (law L-CELLIMG): an inline image inside a
                    // cell composes its own line - the body's own T19
                    // law on the cell box - so the blind T19 reason
                    // DISCHARGES when the table composed: the reasons
                    // that stay are the cell composition's own (the
                    // intern rejections and the non-inline wraps). A
                    // table that did not compose at all (no grid)
                    // keeps the blind reason - the model walk owns
                    // it.
                    if table_index.is_some() {
                        table_composed = true;
                        fallback_reasons.append(&mut cell_images.reasons);
                    } else if table_carries_image(block) {
                        fallback_reasons.push(FallbackReason {
                            feature: Feature::Other("image in table cell".to_string()),
                            location: format!("body[{block_index}]"),
                        });
                    }
                }
                // T21a/L-NOTETBL: a fn/en reference inside a cell
                // RENDS now (the number in the cell, the note in the
                // page's area) - a reference that resolves discharges
                // the reason. A DANGLING one - an entry the part does
                // not carry, or one without paragraphs - keeps the
                // honest reason at the table's body location, once
                // per kind, nested tables included; so does every
                // reference of a table that did not compose at all
                // (no grid: nothing renders, the parser's reason
                // owns the table).
                let notes = if table_composed {
                    table_dangling_notes(block, &note_numbers)
                } else {
                    table_notes(block)
                };
                if notes.footnote {
                    fallback_reasons.push(FallbackReason {
                        feature: Feature::Footnote,
                        location: format!("body[{block_index}]"),
                    });
                }
                if notes.endnote {
                    fallback_reasons.push(FallbackReason {
                        feature: Feature::Endnote,
                        location: format!("body[{block_index}]"),
                    });
                }
                continue;
            };
            // T21b: a fn/en reference that resolves renders (the
            // sequence number at the reference, the note in its
            // area) - no reason stands for it. A dangling one - an
            // entry the part does not carry, or one without
            // paragraphs - keeps the honest reason at the carrying
            // paragraph, once per kind (the T21a location).
            let dangling = paragraph_dangling_notes(paragraph, &note_numbers);
            if dangling.footnote {
                fallback_reasons.push(FallbackReason {
                    feature: Feature::Footnote,
                    location: format!("body[{block_index}]"),
                });
            }
            if dangling.endnote {
                fallback_reasons.push(FallbackReason {
                    feature: Feature::Endnote,
                    location: format!("body[{block_index}]"),
                });
            }
            // T27c (R-16 Q5): the zone-element reason is no longer
            // pushed statically here - the segment walk below knows
            // whether the zone composed, and only a zone that does
            // not compose (the guard probe) or an out-of-perimeter
            // construct keeps its honest reason. Zones in cells,
            // notes and parts never compose: their own sites keep
            // the static push.
            let resolved = styles.resolve_paragraph(paragraph);
            // N2-1 stage B: the wrap cursor loads the paragraph's
            // resolved rhythm (the boundary terms of the R-04
            // errata).
            let parted_line = parted.get(&paragraphs.len()).copied();
            if parted_line == Some(0) {
                wrap_bands = None;
            }
            if let Some(bands) = wrap_bands.as_mut() {
                if let Some(anchor) = bands.anchor.filter(|_| bands.is_open()) {
                    beside.push((anchor, paragraphs.len()));
                }
                bands.closes_in = parted_line;
                bands.begin_paragraph(
                    resolved.spacing_before.map(|tw| tw.get()).unwrap_or(0),
                    &paragraph.style_id,
                    resolved.contextual_spacing.unwrap_or(false),
                    line_rule(resolved.line_spacing),
                );
            }
            let (leading, breaks) = column_breaks(paragraph);
            let own_widths = &sections[section_index].column_widths_tw;
            let own_runs = column_runs
                .get(&paragraphs.len())
                .filter(|_| !own_widths.is_empty());
            let (wrap_tw, wrap_pt) = if own_widths.is_empty() {
                wrap_width
            } else {
                let own = own_runs.map_or(column + leading, |runs| runs[0].1 as usize);
                let width = own_widths[own % own_widths.len()];
                (width, f64::from(width) / 20.0)
            };
            column += breaks;
            // The lines behind the first column, each with how much wider
            // its own column is.
            let turns: Vec<(usize, i32)> = own_runs.map_or_else(Vec::new, |runs| {
                let turned = runs[1..].iter();
                turned
                    .map(|(line, own)| (*line, own_widths[*own as usize] - wrap_tw))
                    .collect()
            });
            let thread = thread(&resolved, wrap_tw, wrap_pt);
            // T18a (I-08 amendment, ratifica differita): the
            // first-line box applies unless the numbering is
            // effective - a numId defined in numbering.xml (bullets
            // included) owns its first line, the level `hanging` is
            // the marker zone of the T16 law L1 and the text stays
            // at `left`. A dangling numId keeps the T12f behavior
            // and applies its surviving indent geometry.
            // DOCX-NEW causa 13: an effective numbering WITH a
            // composed marker takes the SYNTHETIC first box below -
            // the L-NUMTAB tab pen (the narrowed wrap of the first
            // line, the T18a pattern on the numbering pen).
            let numbered = resolved
                .numbering
                .filter(|numbering| numbering.num_id != 0)
                .and_then(|numbering| styles.numbering_instance(numbering.num_id))
                .is_some();
            let walk = Walk {
                paragraph,
                styles,
                shaper,
                store,
                alignment: resolved.alignment.unwrap_or_default(),
                box_left_tw: thread.left_tw,
                box_width_tw: thread.width_tw,
                width_pt: thread.width_pt,
                // T28x-e: the justified-compression budget of a
                // compatibilityMode >= 15 document (the corpus
                // generator writes 14, so the corpus never fires it).
                justify_compression: resolved.alignment == Some(Alignment::Justify)
                    && document.compatibility_mode.is_some_and(|mode| mode >= 15),
                cond_run: Default::default(),
                dark_cell: box_sides(&resolved, 0).fill.is_some_and(background_is_dark),
                in_cell: false,
                // L-NBSPGLUE (re-diagnosis): the document's mode gate.
                glue_modern: document.compatibility_mode.is_none_or(|mode| mode >= 15),
                italic_room: document.compatibility_mode.is_some_and(|mode| mode >= 15),
            };

            // T16c/T28i: the numbering of this paragraph - the
            // counter update and the marker of its first line. A
            // DECIMAL level counts; a BULLET level renders its
            // literal lvlText through the same marker machinery
            // (T28i law B1: no counter, the level's rPr carries
            // the marker's font and size); everything else - any
            // other format, an empty bullet lvlText, a level the
            // abstract does not define - keeps the honest fallback
            // reason. A dangling numId (T12f) touches nothing here.
            let mut marker: Option<MarkerRun> = None;
            // DOCX-NEW causa 13 (laws L-FIRSTLINE-NUM + L-NUMTAB):
            // the synthetic first-line box of the numbered paragraph
            // (the tab pen) and the marker's absolute x in walk
            // coordinates - filled by the marker computation.
            let mut numbering_first: Option<FirstLineBox> = None;
            let mut marker_x_tw: i32 = 0;
            let mut numbering_suffix = NumberSuffix::Tab;
            let mut level_hanging_tw = 0;
            let mut numbering_tab_stop: Option<i32> = None;
            if let Some(numbering) = resolved.numbering.filter(|n| n.num_id != 0)
                && let Some(instance) = styles.numbering_instance(numbering.num_id)
            {
                let ilvl = numbering.level;
                let format = instance.levels.get(&ilvl).map(|level| &level.num_fmt);
                // DOCX-NEW causa 4 (law L-LETTERMARK): the counting
                // formats are decimal AND the four letter/roman
                // formats - they render through the same marker
                // machinery and use-then-increment their counter.
                // Causa 9 (law L-CUSTOM): `custom` counts in decimal
                // (from_raw maps it); law L-NONE-FMT: an explicit
                // `none` renders the literal lvlText without the
                // placeholders, never counting.
                let counts = format.is_some_and(NumberingFormat::is_counter);
                let bullet = matches!(format, Some(NumberingFormat::Bullet))
                    && instance
                        .levels
                        .get(&ilvl)
                        .is_some_and(|level| !level.lvl_text.is_empty());
                let literal = matches!(format, Some(NumberingFormat::Literal));
                if counts || bullet || literal {
                    let level = &instance.levels[&ilvl];
                    // Law L-SHAREDCOUNTER: the counters live on the
                    // abstract - numIds of one abstractNum continue
                    // one sequence; a startOverride resets the shared
                    // counter at its numId's first use of the level.
                    let counters = numbering_counters.entry(instance.abstract_id).or_default();
                    let value = next_number(
                        counters,
                        &mut fired_resets,
                        instance,
                        numbering.num_id,
                        ilvl,
                    );
                    marker = walk.marker(instance, ilvl, value, counters, &mut table)?;
                    numbering_suffix = level.suffix;
                    level_hanging_tw = level.hanging_tw.get();
                    numbering_tab_stop = level.tab_stop_tw.map(|stop| stop.get());
                    // Use-then-increment, the levels below start again (law L2);
                    // a `none` level and a bullet do the same (L-NONE-RESET,
                    // L-SKIPLVL, R-05).
                    advance_number(counters, ilvl, value);
                    if marker.is_none() && !level.lvl_text.is_empty() {
                        // The level text references a level the
                        // instance does not define: not representable,
                        // honest. An EMPTY lvlText (law L-EMPTYMARK,
                        // G3 L4-105: the DefTerm levels render no
                        // marker) shapes to nothing by design - no
                        // glyph, no reason.
                        fallback_reasons.push(FallbackReason {
                            feature: Feature::Other("numbering: marker".to_string()),
                            location: format!("body[{block_index}]"),
                        });
                    }
                } else {
                    let name = match format {
                        Some(NumberingFormat::Bullet) => "bullet".to_string(),
                        Some(NumberingFormat::Other(raw)) => raw.clone(),
                        // A level the abstract does not define: no
                        // format to read (the 360/360 geometry of
                        // T16b still applies).
                        _ => "none".to_string(),
                    };
                    fallback_reasons.push(FallbackReason {
                        feature: Feature::Other(format!("numbering: {name}")),
                        location: format!("body[{block_index}]"),
                    });
                }
            }

            // DOCX-NEW causa 13 (law L-NUMTAB): the tab pen of the
            // numbered first line - where the text after the marker
            // starts and what it wraps against (the synthetic
            // first-line box, the T18a pattern). The pen is the
            // FIRST STOP past the marker's pen end: the implicit
            // stop at `left` when the marker fits its zone (the
            // ai-06 references, the T16b num tab), else the first
            // stop of the default grid `k * defaultTabStop` anchored
            // at the section filo (walk coordinates: the wrap
            // origin is 0) - the parametric probe
            // `passo0_c13_param.py` measured both 708 and 720
            // declarations, the goldens L2-16 (k=2), L2-14 (k=3) and
            // L4-69 (every level) confirm. `w:suff` decides the
            // separator: `space` glues one space past the pen end
            // (golden L5-60), `nothing` glues the text at the pen
            // end (golden L3-112). A missing declaration reads
            // LibreOffice's metric fallback 1.25 cm = 709 tw (the c9
            // probe evidence).
            let label = walk.number_label(
                marker.as_ref(),
                numbering_suffix,
                resolved.numbering,
                &mut table,
            )?;
            if let Some(label) = label {
                let left = thread.left_tw;
                marker_x_tw = left + label.offset_tw;
                // C1 (G3, L6-241): a declared zero tab stop is
                // degenerate - it reads as absent (the 709 tw
                // LibreOffice fallback). The division below must
                // never see a zero step.
                let dts = document.default_tab_stop.filter(|v| *v > 0).unwrap_or(709) as i32;
                let pen = label.text_start_tw(&resolved, left, numbering_tab_stop, dts);
                // The pen never leaves the thread box (declared edge, zero
                // measured instances).
                let pen = pen.min(left + thread.width_tw);
                let first_width_tw = thread.width_tw - (pen - left);
                numbering_first = Some(FirstLineBox {
                    left_tw: pen,
                    width_tw: first_width_tw,
                    width_pt: first_width_tw as f64 / 20.0,
                });
            }
            // T18a (I-08 amendment): the numbered paragraph takes
            // the synthetic pen box when its marker composed, the
            // resolved first-line box otherwise (a dangling numId
            // keeps the T12f behavior).
            let first_box = if numbered {
                numbering_first.as_ref()
            } else {
                thread.first.as_ref()
            };

            // T18c: the honored stop vocabulary of the paragraph -
            // its direct right stops (the corpus shape; every other
            // val keeps the space mirror, a declared lacuna).
            // T28x-e: the LEFT stops join the vocabulary - a left
            // stop advances the pen to the stop (the letters'
            // Oggetto shape; census: tab-runs with left stops on
            // 014036635 only, the corpus never carries them).
            // T30e: a paragraph with tabs and NO declared stops
            // reads the DEFAULT grid - a left stop every 720 tw
            // from the text-column left (the letter 013749590's
            // signature: the ninth tab lands the pen at 668 +
            // 9 x 720 = 7148 tw = 357.4 pt, exactly where the
            // golden master draws the image).
            let right_stops: Vec<TabStop> = resolved
                .tabs
                .iter()
                .filter(|stop| stop.alignment == TabAlignment::Right)
                .copied()
                .collect();
            let mut left_stops: Vec<TabStop> = resolved
                .tabs
                .iter()
                .filter(|stop| stop.alignment == TabAlignment::Left)
                .copied()
                .collect();
            // L-TAB-BEHIND (G3 lotto 23): the tab predicate must see
            // the tabs nested inside `w:hyperlink` runs - the real
            // TOC entries wrap number+tab+title+tab+PAGEREF in one
            // hyperlink, and a top-level-only scan leaves the
            // paragraph without stops (the repro `repro_l6233.py`
            // v2-vs-v4 differential: the same ¶ fires the implicit
            // stop with bare runs and keeps the old leader jump with
            // hyperlink-wrapped ones). The `part_carries_fields`
            // precedent shape.
            fn run_has_tab(run: &Run) -> bool {
                run.content.iter().any(|content| {
                    matches!(content, RunContent::Tab)
                        || matches!(content, RunContent::Hyperlink(link)
                            if link.runs.iter().any(run_has_tab))
                })
            }
            let has_tabs = paragraph.runs.iter().any(run_has_tab);
            // L-CENTERTAB (R-05).
            let center_stops = crate::center_tab::stops(&resolved.tabs, &paragraph.runs);
            // The grid fires when the paragraph DECLARES no stop at all
            // and, law L-TABGRID, past the last declared stop when all of
            // them are left stops or one is a center stop.
            let only_left = left_stops.len() == resolved.tabs.len();
            if has_tabs && (only_left || !center_stops.is_empty()) {
                let filo_tw = filo(&document.sections[section_index]).0;
                let declared = resolved.tabs.iter().map(|stop| stop.position.get()).max();
                left_stops.extend(
                    (1..)
                        .map(|k| k * 720)
                        .take_while(|pos| *pos <= filo_tw + 720)
                        .filter(|pos| declared.is_none_or(|last| *pos > last))
                        .map(|pos| TabStop {
                            position: Twips::new(pos),
                            alignment: TabAlignment::Left,
                            leader: None,
                        }),
                );
            }
            // L-TAB-BEHIND (G3 lotto 23, probes `TMP\g3\tabbehind\`):
            // the paragraph's own left indent carries an IMPLICIT left
            // stop - the closing of the tab_stops.rs lacuna. The
            // measured law (LO 26.8.3.1, black-box): the tab targets
            // the NEAREST stop ahead of the pen among the declared
            // stops and this implicit one; it MASKS the default grid
            // below itself (a pen at 504 goes to the indent 2000,
            // never to the grid stop 709) while a pen PAST it falls
            // through to the grid (probe3 Zd - never a zero collapse,
            // never a one-space advance); it PREEMPTS a fitting right
            // leader stop (the TOC1 golden '1. USING', no dots) and
            // SERVES when the right post would not fit before its
            // stop (probe2 r4 - the '4.FORMATTING' face we glued at
            // the pen). The carriers: L1-008 (the golden 'Sediment'
            // at the hanging 851, we took the grid 720), the L6-233
            // TOC1/TOC2 entries (the golden titles at the style
            // `w:ind left`, we took the declared/leader stops). Only
            // the tab path reads it: a center-stops paragraph keeps
            // the space mirror (the T18c control), and the cells keep
            // their own mirror (a declared lacuna, unchanged).
            if has_tabs && thread.left_tw > 0 && (!right_stops.is_empty() || !left_stops.is_empty())
            {
                let implicit = TabStop {
                    position: Twips::new(thread.left_tw),
                    alignment: TabAlignment::Left,
                    leader: None,
                };
                if resolved.tabs.is_empty() {
                    // Grid case: the implicit stop masks every default
                    // stop below itself (probe1 Xa).
                    left_stops.retain(|stop| stop.position.get() > thread.left_tw);
                    left_stops.insert(0, implicit);
                } else {
                    // Declared case: nearest-candidate (probe1 Xg/Xi -
                    // a declared stop below the indent wins, the
                    // indent wins over a declared stop beyond it).
                    left_stops.push(implicit);
                }
            }
            // T30e: the tabs_flow flag of the segmentation - the
            // paragraph that takes the tab path keeps its inline
            // images in the chunks (the signature shape).
            let tabs_flow = has_tabs && (!right_stops.is_empty() || !left_stops.is_empty());
            let mut segment_list =
                segments_with(paragraph, None, Some(&note_numbers), tabs_flow, false);
            anchors_first(&mut segment_list);
            // G3 (law L-BRSEG): set when the leading empty
            // page-break segment is skipped below - the close rides
            // the paragraph's own pageBreakBefore.
            let mut leading_break_skipped = false;
            // T22d: collect anchored (floating) images from this paragraph
            // (L-TABIMG-DROP: the declaration moves before the tab-flow
            // interning - a floating image chunk of a tab paragraph joins
            // the collection there).
            let mut anchored_images: Vec<layout::AnchoredImage> = Vec::new();
            // G3 (law L-SECTMARK-COALESCE): the textbox watermark of
            // this paragraph - a shape anchored in it makes the
            // paragraph content-carrying for the mark-only test below.
            let textbox_mark = all_textboxes.len();
            // G3 (law L-VLINE-WRAP, lotto 25): collect this
            // paragraph's wrapped `v:line` barriers (the recursive
            // scan mirrors the segment walk's hyperlink descent;
            // the run content itself is transparent to the walk -
            // no chunk, no segment, no line). The barriers key the
            // anchor paragraph's flow, in document order.
            let vline_mark = all_vml_lines.len();
            collect_vml_line_barriers(&paragraph.runs, paragraphs.len(), &mut all_vml_lines);
            // G3 (lotto 30, law L-VMFREEFORM): collect this
            // paragraph's painted freeforms (the recursive scan
            // mirrors the barrier twin; the run content is
            // transparent to the segment walk - zero flow
            // consumption, the measured law).
            collect_freeforms(
                &paragraph.runs,
                paragraphs.len(),
                section_index,
                styles,
                // G3 (law L-VML-M28): the host's resolved left
                // indent - a Text-relative freeform rides the host
                // pen (the inline groups of L5-227).
                resolved
                    .indent
                    .as_ref()
                    .and_then(|indent| indent.left)
                    .map(|twips| twips.get())
                    .unwrap_or(0),
                &mut all_freeforms,
            );
            // T30e: intern the image chunks of a tab flow before the
            // machinery runs (the tab path owns the interning the
            // ordinary image segments do in their own branch).
            // L-TABIMG-DROP (G3, `TMP\g3\tabimg\`): an INLINE image
            // chunk takes the line slot wherever it sits (the pre
            // placement below, the T30e post ones); a FLOATING image
            // chunk never rides a line - it collects for the absolute
            // placement like the `segment.image` branch does (the
            // T22d law). Declared lacuna: the wrap bands and the
            // wrap-specific honest reasons of a floating image in a
            // tab paragraph (the tab path owns the paragraph's text
            // flow and clears the bands - zero instances in the
            // park, the L5-188 wrapNone carrier collects clean).
            if tabs_flow {
                for segment in &mut segment_list {
                    for chunk in &mut segment.chunks {
                        if let Some(image_ref) = &chunk.image {
                            let width_tw = emu_to_twips(image_ref.dimensions.width.get());
                            let height_tw = emu_to_twips(image_ref.dimensions.height.get());
                            if let Some(index) = images.intern(
                                package,
                                image_ref,
                                &format!("body[{block_index}]"),
                                &mut fallback_reasons,
                            )? {
                                if let WrapKind::Floating(position) = &image_ref.wrap {
                                    anchored_images.push(layout::AnchoredImage {
                                        image_index: index,
                                        position: position.clone(),
                                        paragraph_index: paragraphs.len(),
                                        section_index,
                                        x_tw: 0,
                                        y_tw: 0,
                                        width_tw: 0,
                                        height_tw: 0,
                                    });
                                } else {
                                    chunk.image_slot = Some((index, width_tw, height_tw));
                                }
                            }
                        }
                    }
                }
            }
            // R-12 D8: a paragraph ending with a page break closes
            // the page after its last line - the trailing empty unit
            // the page break opens would place a phantom line on the
            // next page, so it is dropped (the close already sits on
            // the unit before it). A trailing unit a hard LINE break
            // opens is NOT dropped: the reference renders the empty
            // closing line (T18b). L-SPLITBREAK (R-40): the document can
            // ask for that line.
            if !document.split_page_break
                && segment_list.len() > 1
                && segment_list
                    .last()
                    .is_some_and(|segment| segment.chunks.is_empty() && segment.after_page_break)
            {
                segment_list.pop();
            }

            // L-COLDEEP: a column break that opens the paragraph leaves no
            // line of its own - it ends the paragraph before.
            if segment_list.len() > 1
                && segment_list[0].column_break_after
                && segment_list[0].is_bare_break()
                && matches!(blocks.last(), Some(FlowBlock::Paragraph(p)) if p + 1 == paragraphs.len())
                && let Some(previous) = paragraphs.last_mut()
                && previous.section == section_index
                && let Some(line) = previous.lines.last_mut()
                && !line.column_break_after
            {
                line.column_break_after = true;
                segment_list.remove(0);
                segment_list[0].after_line_break = false;
            }
            let mut flow_lines: Vec<LineFlow> = Vec::new();
            let mut placed_lines: Vec<ComposedLine> = Vec::new();
            // T27c (R-16 Q5): the math reason names already pushed
            // for this paragraph - the once-per-name dedup of T27a,
            // now owned by the segment walk (a zone that composes
            // discharges its zone-element reason).
            let mut math_reason_names: Vec<String> = Vec::new();
            // T29c (the inline-flow law): the graft state - the last
            // composed line that can still receive a math zone, as
            // (line index, its box width in twips). The plain text
            // segments refresh it, the math segments consume it
            // (grafting the zone or keeping the own line), and every
            // other shape clears it.
            let mut graft: Option<(usize, i32)> = None;
            let mut math_seats = MathSeats::default();
            // G3 (law L-IMGLINE, the p4 probe): the image line the
            // last segment pushed - the TEXT that follows an image
            // in the same paragraph grafts onto it (the T29c
            // machinery), while math zones keep their no-graft law.
            let mut img_graft: Option<(usize, i32)> = None;
            // The wrap cursor above the last image line, which may grow.
            let mut image_bands: Option<WrapBands> = None;
            // G3 (law L-IMGLINE, the p2 probe): whether the previous
            // segment was an image that pushed its own line - the
            // space-only runs the image paragraph trails are inert.
            let mut after_image_line = false;
            // L-IMGFLOW (R-30): the width of the blanks between two images.
            let mut blank_tw = 0;
            // L-FLOATBESIDE and L-BESIDEPAGE: the table and the figure stay
            // on the page a break closes.
            if resolved.page_break_before == Some(true) {
                wrap_bands = None;
                float_lanes = None;
                pending_float_push = false;
            }
            // L-FLOATBESIDE: the paragraph runs beside the floating table
            // above it or goes below.
            if let (Some(lanes), Some(bands)) = (&float_lanes, wrap_bands.as_mut()) {
                pending_float_push = false;
                match lanes.fit(
                    &walk,
                    &segment_list,
                    tabs_flow,
                    first_box,
                    bands,
                    &mut table,
                )? {
                    LaneFit::Clear => {}
                    LaneFit::Beside { .. } if cleared.contains(&(section_index, block_index)) => {
                        wrap_bands = None;
                        float_lanes = None;
                        float_push.push(paragraphs.len());
                    }
                    LaneFit::Beside { left_tw, width_tw } => {
                        bands.side = Side::lane(left_tw, width_tw);
                    }
                    LaneFit::Below => {
                        wrap_bands = None;
                        float_lanes = None;
                        float_push.push(paragraphs.len());
                    }
                }
            }
            for (number, segment) in segment_list.iter().enumerate() {
                let seg_final = ends_flow(&segment_list, number);
                // T29c: a unit a hard break opened starts a fresh
                // line - no inline graft may cross it.
                if segment.after_line_break || segment.after_page_break {
                    graft = None;
                    img_graft = None;
                }
                if segment.after_page_break {
                    wrap_bands = None;
                }
                let prev_image_line = after_image_line;
                after_image_line = false;
                // T19: an image segment composes its own line - the
                // unbreakable inline box, bottom on the baseline,
                // always alone (mixed text+image is a declared
                // lacuna). The first line of the first segment
                // honors the first-line box, like the text.
                // T22d: an anchored (floating) image does NOT compose
                // a line - it is collected separately for absolute
                // positioning by layout. BUT if the paragraph has
                // ONLY this anchored image (no other segments), we
                // still need a pilcrow line so the paragraph exists
                // in the layout.
                if let Some(image_ref) = &segment.image {
                    // T29c: an image line never receives a graft.
                    let graft_before = graft.take();
                    // N2-1 stage B: a textbox is outside the band
                    // driver (a declared lacuna) - the region closes.
                    if matches!(image_ref.wrap, WrapKind::Textbox(_)) {
                        wrap_bands = None;
                    }
                    // T22f: a VML textbox carries no image part, so
                    // the dispatch happens BEFORE the interning -
                    // `intern("")` always failed and the whole T22e
                    // path stayed unreachable.
                    let mut seat = None;
                    if let WrapKind::Textbox(textbox) = &image_ref.wrap {
                        // G3 (lotto 32, law INLINE-WPS): the
                        // as-character shape composes its own line -
                        // the T19 image twin with the box growing DOWN
                        // from the line top (L-IW1). The content
                        // composes with the same machine as the
                        // floating boxes (the wrap at
                        // `width - lIns - rIns`, the first baseline at
                        // `tIns + A` - L-IW2, the T22f law reused);
                        // a +-90/270 rotation swaps the LINE-BOX
                        // (H_eff = cx, the drawn box swaps with it)
                        // while the content frame keeps the
                        // pre-rotation width (the L5-211 carrier: the
                        // content composes non-rotated). The whole-move
                        // fit is the line's own (L-IW4): an unbreakable
                        // line migrates whole, never split.
                        if textbox.position.inline {
                            let (textbox_composed_lines, _) = compose_textbox(
                                textbox,
                                section_index,
                                styles,
                                shaper,
                                store,
                                &mut table,
                                package,
                                &mut images,
                                &mut fallback_reasons,
                                legacy_cellmar,
                                glue_modern,
                                document.compatibility_mode.is_some_and(|mode| mode >= 15),
                                document.default_tab_stop,
                                None,
                                wrap_widths[section_index].0,
                            )?;
                            let degrees = (textbox.position.rotation_60000 / 60_000) % 360;
                            let degrees = if degrees < 0 { degrees + 360 } else { degrees };
                            let rotated = degrees % 180 == 90;
                            let h_eff_tw = if rotated {
                                textbox.position.width_tw
                            } else {
                                textbox.position.height_tw
                            };
                            let drawn_width_tw = if rotated {
                                textbox.position.height_tw
                            } else {
                                textbox.position.width_tw
                            };
                            // L-SHAPELINE (R-43): the line holds the shape
                            // with its effect extents, like an image.
                            let [left_tw, top_tw, right_tw, bottom_tw] = textbox
                                .position
                                .effect_extent
                                .map(|extent| emu_to_twips(extent.get()));
                            seat = Some((
                                SHAPE_SEAT + inline_textboxes.len(),
                                left_tw + drawn_width_tw + right_tw,
                                top_tw + h_eff_tw + bottom_tw,
                            ));
                            inline_textboxes.push(InlineTextbox {
                                left_tw,
                                top_tw,
                                width_tw: drawn_width_tw,
                                height_tw: h_eff_tw,
                                fill: textbox.fill,
                                stroke: textbox.stroke,
                                stroke_width_tw: textbox.stroke_width_tw,
                                corner_radius_tw: corner_radius_tw(&textbox.position),
                                inset_left_tw: textbox.position.inset_left_tw,
                                lines: textbox_composed_lines,
                            });
                        }
                    }
                    if seat.is_none()
                        && let WrapKind::Textbox(textbox) = &image_ref.wrap
                    {
                        // Compose the textbox blocks against the box
                        // width (the cascade resolves the runs: the
                        // mkt-10 carrier has no direct rFonts).
                        let (mut textbox_composed_lines, needed_tw) = compose_textbox(
                            textbox,
                            section_index,
                            styles,
                            shaper,
                            store,
                            &mut table,
                            package,
                            &mut images,
                            &mut fallback_reasons,
                            legacy_cellmar,
                            glue_modern,
                            document.compatibility_mode.is_some_and(|mode| mode >= 15),
                            document.default_tab_stop,
                            None,
                            wrap_widths[section_index].0,
                        )?;
                        // C3b (G3): the walk pushes the lines and
                        // the layout box in parallel - the source
                        // index pairs them whatever the host
                        // paragraph is (the L5-198 law: 66 shapes,
                        // one paragraph, each its own text).
                        let source_index = all_textbox_lines.len();
                        crate::box_align::clear_edge(textbox, false, &mut textbox_composed_lines);
                        all_textbox_lines.push(textbox_composed_lines);
                        let mut position = textbox.position.clone();
                        crate::box_align::grow(&mut position, needed_tw, holds_only_text(textbox));
                        if position.horizontal_rule {
                            position.width_tw = walk.box_width_tw;
                            // Behind a text it opens a line of its own.
                            let mark = walk.pilcrow_metrics(&mut table)?;
                            let rule = line_rule(resolved.line_spacing);
                            position.top_tw += rule_line_top_tw(&flow_lines, &mark, &rule);
                        }
                        // The text keeps clear of the grown box.
                        let anchor = anchor_position_of_textbox(&position);
                        let frame = &sections[section_index];
                        crate::box_align::settle(
                            &mut position,
                            &document.sections[section_index].page,
                            (frame.text_top_tw, frame.text_bottom_tw),
                        );
                        all_textboxes.push(layout::Textbox {
                            image_index: None,
                            position,
                            paragraph_index: paragraphs.len(),
                            section_index,
                            source_index,
                            x_tw: 0,
                            y_tw: 0,
                            width_tw: 0,
                            height_tw: 0,
                            fill: textbox.fill,
                            stroke: textbox.stroke,
                            stroke_width_tw: textbox.stroke_width_tw,
                            lines: Vec::new(), // Lines stored in WalkOutput.textbox_lines
                        });
                        // N2-5 stage B (law L-WPS3): the wrap of the
                        // shape anchor enters the N2-1 machine - the
                        // image laws L-W1..L-W6 re-apply to the
                        // shapes. A square (or a polygon-carrying
                        // tight) narrows the thread of this paragraph
                        // and the following ones; a topAndBottom
                        // collects as the layout barrier (the
                        // paragraph-relative vertical axis only, the
                        // measured law); a bare tight renders through
                        // (the probe S3 twin); everything else keeps
                        // the honest reason.
                        match &textbox.position.wrap {
                            docx_model::AnchorWrap::Square
                            | docx_model::AnchorWrap::Tight { polygon: true } => {
                                let above_tw = above.get(&paragraphs.len());
                                if anchor.vertical.relative_from != RelativeFrom::Paragraph {
                                    let text_top_tw = sections[section_index].text_top_tw;
                                    page_wraps.push((paragraphs.len(), text_top_tw));
                                }
                                match wrap_region_of(
                                    &anchor,
                                    above_tw.copied().unwrap_or(0),
                                    line_rule(resolved.line_spacing),
                                    walk.box_left_tw,
                                    walk.box_width_tw,
                                    sections[section_index].text_top_tw,
                                    sections[section_index].text_left_tw,
                                    sections[section_index].column_width_tw,
                                ) {
                                    // L-ANCBOX (R-29): without room at
                                    // the sides the box wraps like a
                                    // topAndBottom one.
                                    Some(region)
                                        if lacks_side_room(
                                            &anchor,
                                            &region,
                                            &walk,
                                            first_box,
                                            empty_host(&segment_list, number),
                                        ) && (textbox.position.v_relative
                                            == docx_model::TextboxRelative::Text
                                            || (matches!(
                                                textbox.position.v_relative,
                                                docx_model::TextboxRelative::Page
                                                    | docx_model::TextboxRelative::Margin
                                            ) && textbox.position.v_align.is_none())) =>
                                    {
                                        if let Some(shape) = all_textboxes.last_mut() {
                                            shape.position.wrap =
                                                docx_model::AnchorWrap::TopAndBottom;
                                        }
                                    }
                                    Some(mut region) => {
                                        region.closes_in = parted_line
                                            .map(|line| line.saturating_sub(flow_lines.len()));
                                        wrap_bands = Some(region);
                                    }
                                    None => {
                                        // An axis outside the measured
                                        // law: the honest reason stays.
                                        fallback_reasons.push(FallbackReason {
                                            feature: Feature::TextBox,
                                            location: format!("body[{block_index}]"),
                                        });
                                    }
                                }
                            }
                            docx_model::AnchorWrap::Tight { polygon: false } => {}
                            docx_model::AnchorWrap::TopAndBottom => {
                                // L-IMGWRAP: the margin and page
                                // axes join the barrier law (the
                                // image twin); the region reads
                                // top_tw, so a vertical ALIGN on
                                // the new axes stays unmeasured.
                                let measurable = matches!(
                                    textbox.position.v_relative,
                                    docx_model::TextboxRelative::Text
                                        | docx_model::TextboxRelative::Margin
                                        | docx_model::TextboxRelative::Page
                                ) && (textbox.position.v_relative
                                    == docx_model::TextboxRelative::Text
                                    || textbox.position.v_align.is_none());
                                if !measurable {
                                    fallback_reasons.push(FallbackReason {
                                        feature: Feature::TextBox,
                                        location: format!("body[{block_index}]"),
                                    });
                                }
                            }
                            docx_model::AnchorWrap::None => {}
                            docx_model::AnchorWrap::Other(_) => {
                                fallback_reasons.push(FallbackReason {
                                    feature: Feature::TextBox,
                                    location: format!("body[{block_index}]"),
                                });
                            }
                        }
                        // A textbox does not consume a line in the
                        // body flow; when it is the paragraph's only
                        // segment the pilcrow keeps the paragraph in
                        // the layout (the reserved space).
                        let only_segment = segment_list.len() == 1;
                        if only_segment || textbox.position.horizontal_rule {
                            let (flow, placed) = walk.pilcrow(&mut table)?;
                            if let Some(bands) = wrap_bands.as_mut() {
                                bands.land(band_effective(&bands.curr_rule, &flow.metrics));
                            }
                            flow_lines.push(flow);
                            placed_lines.push(placed);
                        }
                        continue;
                    }
                    let (seat, width_tw, height_tw) = match seat {
                        Some((index, width_tw, height_tw)) => (Some(index), width_tw, height_tw),
                        None => (
                            None,
                            emu_to_twips(image_ref.dimensions.width.get()),
                            emu_to_twips(image_ref.dimensions.height.get()),
                        ),
                    };
                    let first = if number == 0 { first_box } else { None };
                    let index = match seat {
                        Some(_) => seat,
                        None => images.intern(
                            package,
                            image_ref,
                            &format!("body[{block_index}]"),
                            &mut fallback_reasons,
                        )?,
                    };
                    match index {
                        Some(index) => {
                            // T22d: check if this is a floating (anchored) image
                            if let WrapKind::Floating(position) = &image_ref.wrap {
                                // N2-1 stage B (laws L-W1..L-W4,
                                // `TMP\docx-new2\verbale-n2-1.md`): a
                                // square or a polygon-carrying tight
                                // WRAPS - the image renders (the
                                // wrapNone collection path) and the
                                // region narrows the thread of this
                                // paragraph and the following ones. A
                                // bare tight renders without any wrap
                                // (the probe S3: the text runs
                                // through). Everything else keeps the
                                // honest reason (topAndBottom is
                                // stage C, the barrier push).
                                let mut position = position.clone();
                                let wrap = position.wrap.clone();
                                match &wrap {
                                    docx_model::AnchorWrap::Square
                                    | docx_model::AnchorWrap::Tight { polygon: true } => {
                                        let above_tw = above.get(&paragraphs.len());
                                        if position.vertical.relative_from
                                            != RelativeFrom::Paragraph
                                        {
                                            let text_top_tw = sections[section_index].text_top_tw;
                                            page_wraps.push((paragraphs.len(), text_top_tw));
                                        }
                                        match wrap_region_of(
                                            &position,
                                            above_tw.copied().unwrap_or(0),
                                            line_rule(resolved.line_spacing),
                                            walk.box_left_tw,
                                            walk.box_width_tw,
                                            sections[section_index].text_top_tw,
                                            sections[section_index].text_left_tw,
                                            sections[section_index].column_width_tw,
                                        ) {
                                            // L-ANCBOX (R-29): without room at
                                            // the sides the picture wraps like
                                            // a topAndBottom one.
                                            Some(region)
                                                if lacks_side_room(
                                                    &position,
                                                    &region,
                                                    &walk,
                                                    first_box,
                                                    empty_host(&segment_list, number),
                                                ) =>
                                            {
                                                position.wrap =
                                                    docx_model::AnchorWrap::TopAndBottom;
                                            }
                                            Some(mut region) => {
                                                region.closes_in = parted_line.map(|line| {
                                                    line.saturating_sub(flow_lines.len())
                                                });
                                                wrap_bands = Some(region);
                                            }
                                            None => {
                                                // An axis outside the
                                                // measured law: the
                                                // honest reason stays.
                                                fallback_reasons.push(FallbackReason {
                                                    feature: Feature::AnchoredImage,
                                                    location: format!("body[{block_index}]"),
                                                });
                                            }
                                        }
                                    }
                                    docx_model::AnchorWrap::Tight { polygon: false } => {}
                                    docx_model::AnchorWrap::TopAndBottom => {
                                        // N2-1 stage C (law L-W5): the
                                        // barrier lives in the layout -
                                        // the image collects when the
                                        // measured law's vertical axis
                                        // is paragraph-relative.
                                        // L-IMGWRAP (G3): the margin
                                        // and page axes join the law
                                        // (the L5-202/203/208 golden
                                        // carriers) - the barrier
                                        // region is page-absolute
                                        // there, the layout maps it.
                                        let measurable = matches!(
                                            position.vertical.relative_from,
                                            RelativeFrom::Paragraph
                                                | RelativeFrom::Margin
                                                | RelativeFrom::Page
                                        ) && matches!(
                                            position.vertical.pos_or_align,
                                            PosOrAlign::Offset(_)
                                        );
                                        if !measurable {
                                            fallback_reasons.push(FallbackReason {
                                                feature: Feature::AnchoredImage,
                                                location: format!("body[{block_index}]"),
                                            });
                                        }
                                    }
                                    // T22d: wrapNone collects and
                                    // renders with no reason - the
                                    // arm the N2-1 stage B refactor
                                    // dropped into the catch-all
                                    // (a latent defect every wrapNone
                                    // body image carried since
                                    // d7d899b; the byte gate never
                                    // saw it - the reason is not in
                                    // the PDF bytes).
                                    docx_model::AnchorWrap::None => {}
                                    _ => {
                                        fallback_reasons.push(FallbackReason {
                                            feature: Feature::AnchoredImage,
                                            location: format!("body[{block_index}]"),
                                        });
                                    }
                                }
                                // Collect for layout to position absolutely
                                // x_tw/y_tw/width_tw/height_tw will be resolved during layout
                                // The paragraph index in layout's paragraphs vector is paragraphs.len()
                                // (the index it will have after being pushed).
                                anchored_images.push(layout::AnchoredImage {
                                    image_index: index,
                                    position: position.clone(),
                                    paragraph_index: paragraphs.len(),
                                    section_index,
                                    x_tw: 0,
                                    y_tw: 0,
                                    width_tw: 0,
                                    height_tw: 0,
                                });
                                // Anchored images don't consume a line.
                                // If this is the ONLY segment in the paragraph,
                                // generate a pilcrow so the paragraph exists.
                                let only_segment = segment_list.len() == 1;
                                if only_segment {
                                    let (flow, placed) = walk.pilcrow(&mut table)?;
                                    if let Some(bands) = wrap_bands.as_mut() {
                                        bands.land(band_effective(&bands.curr_rule, &flow.metrics));
                                    }
                                    flow_lines.push(flow);
                                    placed_lines.push(placed);
                                }
                                continue;
                            }
                            // The distances of a shape take no room.
                            let dist_tw = |side: mantoconvert_units::Emu| match seat {
                                Some(_) => 0,
                                None => emu_to_twips(side.get()),
                            };
                            let dist_left_tw = dist_tw(image_ref.dist_left);
                            let dist_right_tw = dist_tw(image_ref.dist_right);
                            let (mut flow, mut placed) = walk.image_line(
                                index,
                                width_tw,
                                height_tw,
                                dist_left_tw,
                                dist_right_tw,
                                image_ref.src_rect,
                                resolved.line_spacing,
                                first,
                                &mut table,
                            )?;
                            // L-IMGLABEL (R-30): the label of a list
                            // counts as text beside the image.
                            if flow_lines.is_empty()
                                && let Some(mut label) = marker.take()
                            {
                                flow.metrics.descent_pt = 0.0;
                                flow.metrics.single_tw = 0;
                                flow.metrics = merge_metrics(flow.metrics, label.marker_metrics);
                                label.x_offset_tw = marker_x_tw - flow.box_left_tw;
                                placed.marker = Some(label);
                            }
                            // L-IMGROW (R-30): the next image of the
                            // paragraph joins the line while it fits.
                            if let Some((line_index, box_width_tw)) = img_graft
                                && line_index + 1 == flow_lines.len()
                                && join_image_row(
                                    &mut flow_lines[line_index],
                                    &mut placed_lines[line_index],
                                    &flow,
                                    &placed,
                                    box_width_tw,
                                    std::mem::take(&mut blank_tw),
                                )
                            {
                                after_image_line = true;
                                wrap_bands = image_bands
                                    .clone()
                                    .and_then(|bands| bands.past(&flow_lines[line_index].metrics));
                                continue;
                            }
                            // L-IMGAFTER (R-30): an image that fits right
                            // of the text before it stays on that line.
                            if let Some((line_index, box_width_tw)) = graft_before
                                && wrap_bands.is_none()
                                && !image_ref.group_member
                                && line_index + 1 == flow_lines.len()
                                && join_image_after_text(
                                    &mut flow_lines[line_index],
                                    &mut placed_lines[line_index],
                                    &flow,
                                    &placed,
                                    box_width_tw,
                                    segment_list[number - 1].is_space_only(),
                                )
                            {
                                img_graft = Some((line_index, box_width_tw));
                                after_image_line = true;
                                continue;
                            }
                            // G3 (law L-IMGLINE, the p4 probe): the
                            // image line can receive the TEXT that
                            // follows it in the same paragraph - the
                            // graft the math zones use (T29c), with
                            // the text's pen anchored at the image's
                            // right edge.
                            img_graft = Some((flow_lines.len(), flow.box_width_tw));
                            image_bands.clone_from(&wrap_bands);
                            wrap_bands = wrap_bands.and_then(|bands| bands.past(&flow.metrics));
                            flow_lines.push(flow);
                            placed_lines.push(placed);
                            after_image_line = true;
                        }
                        // A rejected channel (alpha, palette, 16
                        // bit...) keeps the pre-T19 shape: the
                        // figure paragraph collapses to its pilcrow
                        // line and the reason stays honest.
                        None => {
                            let (flow, placed) = walk.pilcrow(&mut table)?;
                            flow_lines.push(flow);
                            placed_lines.push(placed);
                        }
                    }
                    continue;
                }
                // G3 (law L-BRSEG): the empty segment a LEADING hard
                // page break opens costs no line in the body either -
                // the T28r cell law's mirror. When the paragraph
                // starts with `w:br type=page` and its first (empty)
                // segment does not fit, the break opens the new page
                // and the CONTENT follows there (L4-167's phantom
                // "ii" page: the cover ends 1.9 pt above the floor,
                // the empty segment slides to the next page and the
                // break then closes IT - LibreOffice anchors the TOC
                // directly on the following page). A paragraph whose
                // ONLY segment is the break keeps its line (the
                // declared gap of the trailing shape).
                if number == 0
                    && segment.chunks.is_empty()
                    && segment.closes_page
                    && segment_list.len() > 1
                {
                    // G3 (law L-BRSEG): the page close transfers to
                    // the paragraph's own `pageBreakBefore` - the
                    // law L-PBB the layout already consumes - so the
                    // following content (lines[0] after this skip)
                    // opens the new page at the natural text top.
                    leading_break_skipped = true;
                    continue;
                }
                // The unit an image opened stays empty and closes no
                // page: the image line is the content there, no
                // pilcrow follows it (T19). Also skip empty segments
                // that have no image and don't close a page, ONLY if
                // they follow a segment with an image or a math zone
                // (trailing empty segments after inline/anchored
                // images and composed zones).
                if segment.chunks.is_empty()
                    && segment.image.is_none()
                    && segment.math.is_none()
                    && !segment.closes_page
                    && number > 0
                    && (segment_list[number - 1].image.is_some()
                        || segment_list[number - 1].math.is_some())
                {
                    continue;
                }
                // G3 (law L-IMGLINE, the p2 probe): a spaces-only
                // segment after an image line owns no line - the
                // runs the image paragraph trails are inert
                // (LibreOffice's next-paragraph baseline does not
                // move; we added the whole space line).
                if prev_image_line
                    && !segment.chunks.is_empty()
                    && segment.chunks.iter().all(|chunk| {
                        !chunk.tab && !chunk.text.is_empty() && chunk.text.chars().all(|c| c == ' ')
                    })
                {
                    // L-IMGFLOW: before another image they keep their width.
                    if img_graft.is_some()
                        && segment_list.get(number + 1).is_some_and(|next| {
                            next.image.as_ref().is_some_and(|image| !image.group_member)
                        })
                    {
                        let blanks =
                            compose_segment(&walk, &segment.chunks, 1, None, &mut table, false)?;
                        blank_tw = blanks
                            .iter()
                            .map(|(_, line)| round_twips(line.width_pt))
                            .sum();
                    }
                    continue;
                }
                // T27b (R-16 Q2) + T29c (the inline-flow law): a math
                // zone composes as an unbreakable inline box. Between
                // text it GRAFTS onto the previous line when there is
                // room - the black-box law of `TMP\t29c\lo_full_dump.py`:
                // LibreOffice keeps the surrounding text on the same
                // baseline, the zone's ink starts at the text's ink
                // end and the text after the zone continues on that
                // line; a zone with no graftable line (or no room)
                // keeps its own T27b line, the sci-10 display form,
                // byte-identical. T27c (Q5): a zone that composes
                // renders - its atoms and bars draw - so the
                // zone-element reason discharges; only the
                // out-of-perimeter constructs keep theirs. A zone the
                // guard probe rejects keeps the full T27a list.
                if let Some(zone) = &segment.math {
                    // N2-1 stage B: a math zone is outside the band
                    // driver (a declared lacuna) - the region closes.
                    wrap_bands = None;
                    // L-IMGLINE: a zone between the image and the
                    // text breaks the image adjacency (the no-graft
                    // law of T29c keeps its own line).
                    img_graft = None;
                    let first = if number == 0 { first_box } else { None };
                    match table.compose_math(store, zone)? {
                        Some(composed) => {
                            let mut render = composed.render;
                            let zone_w_pt = f64::from(render.width_tw.get()) / 20.0;
                            let fits = match graft {
                                Some((index, box_w)) => {
                                    let fill_pt = placed_lines[index].width_pt;
                                    fill_pt + zone_w_pt <= f64::from(box_w) / 20.0
                                }
                                None => false,
                            };
                            if fits {
                                let (index, box_w) = graft.expect("checked above");
                                let fill_pt = placed_lines[index].width_pt;
                                // The origin: the text-origin bias
                                // plus the line's fill (the zone's
                                // ink at the text's ink end).
                                // `round_twips` converts pt to tw.
                                let origin_rel = 2 + round_twips(fill_pt);
                                let after = placed_lines[index].glyphs.len();
                                for atom in &mut render.atoms {
                                    atom.x_tw = Twips::new(atom.x_tw.get() + origin_rel);
                                }
                                for bar in &mut render.bars {
                                    bar.x0_tw = Twips::new(bar.x0_tw.get() + origin_rel);
                                    bar.x1_tw = Twips::new(bar.x1_tw.get() + origin_rel);
                                }
                                render.graft = Some(MathGraft {
                                    after,
                                    origin_rel_tw: origin_rel,
                                    width_tw: render.width_tw.get(),
                                });
                                let text = (!placed_lines[index].glyphs.is_empty()).then(|| {
                                    let metrics = flow_lines[index].metrics;
                                    (metrics.ascent_pt, metrics.descent_pt)
                                });
                                let (ascent_pt, descent_pt) = math_seats.push(
                                    index,
                                    text,
                                    (composed.box_ascent_pt, composed.box_descent_pt),
                                    &mut render,
                                );
                                placed_lines[index].math.push(render);
                                placed_lines[index].width_pt += zone_w_pt;
                                // T29c v2: the grafted line keeps its
                                // own last-line state (the pre's
                                // segment-end line IS the paragraph's
                                // end when nothing follows; the post
                                // text below overrides it when it
                                // merges or pushes lines after it) -
                                // a mid-paragraph line justifies
                                // around the zone.
                                flow_lines[index].metrics = merge_metrics(
                                    flow_lines[index].metrics,
                                    LineMetrics {
                                        ascent_pt,
                                        ambient_ascent_pt: 0.0,
                                        descent_pt,
                                        single_tw: 0,
                                        blank_single_tw: 0,
                                    },
                                );
                                graft = Some((index, box_w));
                            } else {
                                math_seats.push(
                                    flow_lines.len(),
                                    None,
                                    (composed.box_ascent_pt, composed.box_descent_pt),
                                    &mut render,
                                );
                                let (flow, placed) = walk.math_line(
                                    render,
                                    composed.box_ascent_pt,
                                    composed.box_descent_pt,
                                    first,
                                    zone.display_jc,
                                    &mut table,
                                )?;
                                let box_w = flow.box_width_tw;
                                flow_lines.push(flow);
                                placed_lines.push(placed);
                                graft = Some((flow_lines.len() - 1, box_w));
                            }
                            for name in &zone.unsupported {
                                push_math_reason(
                                    &mut fallback_reasons,
                                    &mut math_reason_names,
                                    name,
                                    block_index,
                                );
                            }
                        }
                        None => {
                            // The guard probe failed: the store resolves
                            // no real Liberation face, so the zone does
                            // not compose - the pilcrow line of T27a
                            // stays (the hermetic fixtures without the
                            // math faces), and so does the honest reason.
                            graft = None;
                            let (flow, placed) = walk.pilcrow(&mut table)?;
                            flow_lines.push(flow);
                            placed_lines.push(placed);
                            push_math_reason(
                                &mut fallback_reasons,
                                &mut math_reason_names,
                                "m:oMath",
                                block_index,
                            );
                            for name in &zone.unsupported {
                                push_math_reason(
                                    &mut fallback_reasons,
                                    &mut math_reason_names,
                                    name,
                                    block_index,
                                );
                            }
                        }
                    }
                    continue;
                }
                // Law L-ANCHOR-FIRSTLINE: an anchored shape takes no
                // line, so the text behind it still opens the
                // paragraph and owns the first-line box (L5-178); so does
                // an anchored picture (L-BESIDEINDENT). Law
                // L-BREAK-FIRSTLINE: so does the text behind a page or
                // column break that opens the paragraph (L5-227).
                let number = if segment_list[..number].iter().all(|earlier| {
                    matches!(
                        earlier.image.as_ref().map(|image| &image.wrap),
                        Some(WrapKind::Textbox(shape)) if !shape.position.inline
                    ) || matches!(
                        earlier.image.as_ref().map(|image| &image.wrap),
                        Some(WrapKind::Floating(_))
                    ) || earlier.is_bare_break()
                }) {
                    0
                } else {
                    number
                };
                // T18c: a segment carrying tabs in a paragraph that
                // owns right stops takes the tab path; every other
                // segment mirrors its tabs as spaces. T21b: a
                // segment carrying a note reference never takes the
                // tab path (a declared lacuna, zero instances - the
                // mirror path composes the number like any text).
                let takes_tab_path = segment.chunks.iter().any(|chunk| chunk.tab)
                    && !segment.chunks.iter().any(|chunk| chunk.ptab.is_some())
                    && (!right_stops.is_empty() || !left_stops.is_empty())
                    && segment.chunks.iter().all(|chunk| chunk.note.is_none());
                // DOCX-NEW causa 3a: the ptab law owns the
                // header/footer parts; in the body a modeled ptab
                // keeps its own honest reason at the carrying block
                // (zero instances in the park census) and its chunk
                // renders nothing - the text flows on unsegmented.
                if segment.chunks.iter().any(|chunk| chunk.ptab.is_some()) {
                    push_reason_once(
                        &mut fallback_reasons,
                        Feature::Other("w:ptab in body".to_string()),
                        &format!("body[{block_index}]"),
                    );
                }
                let base_line = flow_lines.len();
                let mut drops: Vec<(usize, i32)> = Vec::new();
                let mut tab_bands = wrap_bands.take_if(|_| takes_tab_path);
                // The note chunks of this segment by shape-run index
                // (T21b): `runs` skips the empty chunks on both
                // sides, so the indices stay aligned.
                let mut note_runs: Vec<Option<NoteMark>> = Vec::new();
                let mut pairs = if takes_tab_path {
                    tab_segment(
                        &walk,
                        section.page.margins.left.get(),
                        &right_stops,
                        &left_stops,
                        &center_stops,
                        None,
                        &segment.chunks,
                        number,
                        first_box,
                        // C3c (L-TABWRAP): the continuation lines of a
                        // wrapped post flow at the paragraph's own
                        // thread box (the pre line may carry the
                        // first-line hanging box instead).
                        thread.left_tw,
                        thread.width_tw,
                        resolved
                            .tabs
                            .iter()
                            .all(|stop| stop.alignment == TabAlignment::Left)
                            .then(|| filo(&document.sections[section_index]).0),
                        &mut table,
                    )?
                } else {
                    let mirrored = mirror_tabs(&segment.chunks);
                    for chunk in &mirrored {
                        if chunk.text.is_empty() && chunk.checkbox.is_none() {
                            continue;
                        }
                        note_runs.push(chunk.note);
                    }
                    // T29c: a plain text segment after a grafted zone
                    // (or a zone's own line) continues on that line -
                    // its first line breaks against the remaining
                    // width and merges into the graft line. The
                    // declared lacunae of v1: a pending marker (it
                    // owns the paragraph's first line), note chunks
                    // (the reference line arithmetic) and a first
                    // line too wide for the remaining room.
                    // N2-1 stage B: the graft path is outside the
                    // band driver too (a declared lacuna).
                    // G3 (law L-IMGLINE): the image line joins the
                    // graft sources - the text after an image in the
                    // same paragraph rides the image's line.
                    let can_graft = (graft.is_some() || img_graft.is_some())
                        && wrap_bands.is_none()
                        && marker.is_none()
                        && segment.chunks.iter().all(|chunk| chunk.note.is_none())
                        && !segment.chunks.is_empty();
                    if can_graft {
                        let from_image = graft.is_none();
                        let (index, box_w) = graft
                            .or(img_graft)
                            .expect("one graft source is checked above");
                        // The image graft is spent: only the segment
                        // right after the image may ride it.
                        img_graft = None;
                        if from_image {
                            drop_image_distances(&mut placed_lines[index]);
                        }
                        let fill_pt = placed_lines[index].width_pt;
                        let remaining_pt = (f64::from(box_w) / 20.0 - fill_pt).max(0.0);
                        let (mut grafted, first_fits, merged_compressed) = compose_beside(
                            &walk,
                            &mirrored,
                            &placed_lines[index],
                            remaining_pt,
                            walk.compression(),
                            &mut table,
                            seg_final,
                        )?;
                        if first_fits {
                            let (add_flow, add) = grafted.remove(0);
                            let run_base = placed_lines[index].runs.len();
                            let glyph_base = placed_lines[index].glyphs.len();
                            placed_lines[index].runs.extend(add.runs);
                            for mut glyph in add.glyphs {
                                glyph.run += run_base;
                                placed_lines[index].glyphs.push(glyph);
                            }
                            for mut span in add.actual {
                                span.start += glyph_base;
                                span.end += glyph_base;
                                placed_lines[index].actual.push(span);
                            }
                            for mut used in add.uses {
                                used.index += glyph_base;
                                placed_lines[index].uses.push(used);
                            }
                            // G3 (law L-FORMCHECK): the merged line
                            // keeps the post's checkbox marks - the
                            // glyph indices rebase like the spans.
                            for mut mark in add.checkboxes {
                                mark.glyph_index += glyph_base;
                                placed_lines[index].checkboxes.push(mark);
                            }
                            placed_lines[index].width_pt += add.width_pt;
                            // G3 (law L-IMGLINE, the p4 probe): the
                            // text grafted onto an IMAGE line anchors
                            // its pen at the image's right edge - the
                            // padded object's width from the box left
                            // (the probe: the text at the image's
                            // right edge, x 187.60 = 72 + 115.6).
                            if from_image {
                                stand_in_row(&mut placed_lines[index]);
                                placed_lines[index].anchors.push(LineAnchor {
                                    glyph_index: glyph_base,
                                    x_offset_tw: round_twips(fill_pt),
                                });
                            }
                            // L-COMPR-LAST: the merged line accepted
                            // through the budget - the squeeze flag
                            // rides it (the negative e-rule).
                            let room_pt = if from_image {
                                f64::from(box_w) / 20.0
                            } else {
                                remaining_pt
                            };
                            if merged_compressed
                                && (from_image || grafted.is_empty())
                                && placed_lines[index].width_pt > room_pt + 1e-9
                            {
                                placed_lines[index].compressed = true;
                            }
                            // T29c v2: the merged line's exemption
                            // follows the post's first line - the
                            // paragraph's end only when the post fit
                            // entirely (a wrapped post leaves the
                            // merged line mid-paragraph: it
                            // justifies).
                            placed_lines[index].last_line = add.last_line;
                            // L-IMGSTRUT, L-IMGNEXT (R-43): with text on
                            // the line neither the style nor the rule
                            // leaves room below the image.
                            if from_image && flow_lines[index].image_height_tw.is_some() {
                                let metrics = &mut flow_lines[index].metrics;
                                metrics.descent_pt = 0.0;
                                metrics.single_tw = 0;
                                if let Some(label) = &placed_lines[index].marker {
                                    *metrics = merge_metrics(*metrics, label.marker_metrics);
                                }
                            }
                            if let Some((ascent_pt, descent_pt)) = math_seats.join_text(
                                index,
                                (add_flow.metrics.ascent_pt, add_flow.metrics.descent_pt),
                                &mut placed_lines[index].math,
                            ) {
                                let metrics = &mut flow_lines[index].metrics;
                                metrics.ascent_pt = ascent_pt;
                                metrics.descent_pt = descent_pt;
                            }
                            flow_lines[index].metrics =
                                merge_metrics(flow_lines[index].metrics, add_flow.metrics);
                            // The paragraph's trailing hard break on a
                            // fully-merged segment still closes the
                            // page (the T28r shape on the graft line).
                            if segment.closes_page && grafted.is_empty() {
                                flow_lines[index].page_break_after = true;
                            }
                        } else {
                            // The first line does not fit the room
                            // after the zone: re-break at the full
                            // width, the post starts its own line.
                            grafted = compose_segment(
                                &walk, &mirrored, number, first_box, &mut table, seg_final,
                            )?;
                            // T29c v2: the post's lines follow the
                            // graft line - it is mid-paragraph and
                            // justifies around the zone.
                            if !grafted.is_empty() {
                                placed_lines[index].last_line = false;
                            }
                        }
                        grafted
                    } else if let (true, Some(run)) = (mirrored.is_empty(), segment.break_run) {
                        let (flow, placed) = walk.break_pilcrow(run, &mut table)?;
                        if let Some(bands) = wrap_bands.as_mut() {
                            bands.land(band_effective(&bands.curr_rule, &flow.metrics));
                        }
                        vec![(flow, placed)]
                    } else if let Some(bands) = wrap_bands.as_mut() {
                        // N2-1 stage B (law L-W4): the band driver
                        // owns the plain text of a wrapped region.
                        compose_segment_bands(
                            &walk, &mirrored, number, first_box, bands, &mut table, seg_final,
                            &mut drops,
                        )?
                    } else {
                        compose_turning_segment(
                            &walk,
                            &mirrored,
                            number,
                            first_box,
                            &mut table,
                            seg_final,
                            &turns,
                            placed_lines.len(),
                        )
                        .and_then(|mut pairs| {
                            if let Some(metrics) = walk.blank_break_metrics(segment, &mut table)? {
                                for (flow, _) in &mut pairs {
                                    flow.metrics = metrics;
                                }
                            }
                            Ok(pairs)
                        })?
                    }
                };
                walk.settle_blank_tail(number + 1 == segment_list.len(), &mut pairs, &mut table)?;
                // The lines with a tab keep the whole thread (declared
                // lacuna, R-29); the text behind them finds the region.
                if let Some(mut bands) = tab_bands.take() {
                    for (flow, _) in &pairs {
                        bands.land(band_effective(&bands.curr_rule, &flow.metrics));
                    }
                    wrap_bands = Some(bands);
                }
                if segment.closes_page
                    && let Some((flow, _)) = pairs.last_mut()
                {
                    flow.page_break_after = true;
                }
                if segment.column_break_after
                    && let Some((flow, _)) = pairs.last_mut()
                {
                    flow.column_break_after = true;
                }
                // The marker belongs to the paragraph's first line,
                // whatever segment produced it (T16c): `take` hands
                // it to the first segment that composes lines.
                // T28v: the marker's own metrics join that line's
                // R-02 metrics - the field-wise max of the two (a
                // marker on the default face is a no-op, the corpus
                // pilcrow pattern).
                if let Some(mut marker) = marker.take()
                    && let Some((flow, composed)) = pairs.first_mut()
                {
                    flow.metrics = merge_metrics(flow.metrics, marker.marker_metrics);
                    // DOCX-NEW causa 13: the marker's x_offset
                    // arrives relative to the THREAD left - rebase it
                    // onto the receiving line's box, which may be the
                    // synthetic numbering first box (its left is the
                    // tab pen). A pilcrow line keeps the walk box and
                    // the original offset.
                    marker.x_offset_tw = marker_x_tw - flow.box_left_tw;
                    composed.marker = Some(marker);
                }
                // T21b (law L1): the line-level footnote references -
                // a number is one unbreakable chunk, so every glyph
                // of the reference lands on one line; a line may
                // bring more than one note, each once.
                for (local, (_, placed)) in pairs.iter().enumerate() {
                    let mut flows: Vec<usize> = Vec::new();
                    for glyph in &placed.glyphs {
                        if let Some(Some(NoteMark::Footnote(flow))) = note_runs.get(glyph.run)
                            && !flows.contains(flow)
                        {
                            flows.push(*flow);
                        }
                    }
                    for flow in flows {
                        note_refs.push(LineNoteRef {
                            paragraph: paragraphs.len(),
                            line: base_line + local,
                            footnote: flow,
                        });
                    }
                }
                let paragraph_index = paragraphs.len();
                line_drops.extend(
                    drops
                        .into_iter()
                        .map(|(local, drop_tw)| (paragraph_index, base_line + local, drop_tw)),
                );
                for (flow, placed) in pairs {
                    flow_lines.push(flow);
                    placed_lines.push(placed);
                }
                // T29c: the last line of a plain text segment can
                // receive a following zone. The tab-anchored lines
                // (their spans own the pen), the page-closing lines
                // and the empty fallthroughs cannot - declared
                // lacunae of v1.
                graft = if takes_tab_path {
                    None
                } else if let (Some(flow), Some(placed)) = (flow_lines.last(), placed_lines.last())
                {
                    if flow.page_break_after
                        || !placed.anchors.is_empty()
                            && !placed.images.iter().any(|image| image.in_row.is_some())
                    {
                        None
                    } else {
                        Some((flow_lines.len() - 1, flow.box_width_tw))
                    }
                } else {
                    None
                };
            }

            if flow_lines.iter().any(|flow| flow.page_break_after) {
                wrap_bands = None;
                float_lanes = None;
            }
            if let Some(bands) = wrap_bands.as_mut() {
                if float_lanes.is_none() && bands.anchor.is_none() {
                    bands.anchor = Some(paragraphs.len());
                    beside.push((paragraphs.len(), paragraphs.len()));
                }
                bands.end_paragraph(
                    resolved.spacing_after.map(|tw| tw.get()).unwrap_or(0),
                    border_bottom_tw(drawn_rule(&resolved.border_bottom).as_ref()),
                    &paragraph.style_id,
                    resolved.contextual_spacing.unwrap_or(false),
                );
            }

            let style_key = match &paragraph.style_id {
                None => None,
                Some(id) => {
                    let next = style_keys.len() as u32;
                    Some(*style_keys.entry(Some(id.clone())).or_insert(next))
                }
            };
            // L-DIAG-210 (ii): a framed paragraph leaves the document
            // flow; its index is still the paragraph's own (numbering
            // unchanged) and its lines are collected aside for (iii).
            if !frame_leaves_flow(resolved.frame.as_ref()) {
                blocks.push(FlowBlock::Paragraph(paragraphs.len()));
            }
            // C3c (G3, law L-TFPUSH): the first paragraph WITH
            // CONTENT after a top-level float takes the push mark
            // (the empty ones flow under the overlay and keep the
            // mark pending for the next content paragraph).
            // L-FLOATBARRIER: without room beside the float the empty
            // ones take it too.
            if pending_float_push
                && (float_blocks
                    || cleared.contains(&(section_index, block_index))
                    || placed_lines.iter().any(|line| {
                        !line.runs.is_empty() || !line.images.is_empty() || !line.math.is_empty()
                    }))
            {
                pending_float_push = false;
                float_push.push(paragraphs.len());
            }
            // G3 (law L-SECTMARK-COALESCE): a paragraph is MARK-ONLY
            // when no placed line carries content and no shape
            // anchors in it - the pilcrow of R-04 D3 is its whole
            // rendering. The strict reading mirrors the L-TFPUSH
            // content test above (runs, images, math) extended with
            // the checkboxes and the anchored shapes, whose absolute
            // placement needs the paragraph's own line (a host the
            // layout skipped would strand them).
            let para_carries_content = !anchored_images.is_empty()
                || all_textboxes.len() > textbox_mark
                || all_vml_lines.len() > vline_mark
                || placed_lines.iter().any(|line| {
                    !line.runs.is_empty()
                        || !line.images.is_empty()
                        || !line.math.is_empty()
                        || !line.checkboxes.is_empty()
                        || !line.anchors.is_empty()
                });
            if !para_carries_content {
                mark_only.push(paragraphs.len());
            }
            if (all_textboxes.len() > textbox_mark || !anchored_images.is_empty())
                && flow_lines.len() <= 1
                && placed_lines.iter().all(|line| {
                    line.runs.is_empty() && line.images.is_empty() && line.math.is_empty()
                })
            {
                empty_box_hosts.push(paragraphs.len());
            }
            // L-BREAKSPACE (R-40): from mode 15 the paragraph's own page
            // break leaves none of its space.
            let page_break_before =
                resolved.page_break_before.unwrap_or(false) || leading_break_skipped;
            let space_dropped = page_break_before && !legacy_cellmar && block_index > 0;
            let spacing_before_tw = resolved
                .spacing_before
                .filter(|_| !space_dropped)
                .map_or(0, |space| space.get());
            let before_autospacing = resolved
                .before_autospacing
                .filter(|_| !space_dropped && !resolved.before_declared_directly);
            let para_flow = if flow_lines.is_empty() {
                // Safety net: every paragraph must have at least one line
                // (pilcrow) even if all segments were skipped.
                let (flow, placed) = walk.pilcrow(&mut table)?;
                if let Some(bands) = wrap_bands.as_mut() {
                    bands.land(band_effective(&bands.curr_rule, &flow.metrics));
                }
                flow_lines.push(flow);
                placed_lines.push(placed);
                ParagraphFlow {
                    section: section_index,
                    spacing_before_tw,
                    spacing_after_tw: resolved.spacing_after.map(|t| t.get()).unwrap_or(0),
                    line_rule: line_rule(resolved.line_spacing),
                    keep_with_next: resolved.keep_with_next,
                    keep_lines: resolved.keep_lines,
                    contextual_spacing: resolved.contextual_spacing.unwrap_or(false),
                    style_key,
                    num_id: styles.effective_num_id(&resolved),
                    // ERRATA L-LISTSPACING + L-AUTOSPACE: the
                    // effective autospacing attributes with their
                    // VALUE (direct or style cascade, direct wins) -
                    // presence drives the same-list drop, Some(true)
                    // drives the HTML constant.
                    after_autospacing: resolved.after_autospacing,
                    before_autospacing,
                    widow_control: resolved.widow_control.unwrap_or(true), // R-12 D5 default on
                    border_bottom: drawn_rule(&resolved.border_bottom),
                    border_top: drawn_rule(&resolved.border_top),
                    sides: box_sides(&resolved, level_hanging_tw),
                    out_of_flow: frame_leaves_flow(resolved.frame.as_ref()),
                    frame_at: frame_position(resolved.frame.as_ref()),
                    mark_revision: paragraph.mark_revision,
                    // G3 (law L-PBB): the resolved pageBreakBefore
                    // (direct or through the style chain); G3 (law
                    // L-BRSEG): a skipped leading break segment rides
                    // the same flag.
                    page_break_before,
                    begins_with_page_break: leading_break_skipped,
                    lines: flow_lines,
                }
            } else {
                ParagraphFlow {
                    section: section_index,
                    spacing_before_tw,
                    spacing_after_tw: resolved.spacing_after.map(|t| t.get()).unwrap_or(0),
                    line_rule: line_rule(resolved.line_spacing),
                    keep_with_next: resolved.keep_with_next,
                    keep_lines: resolved.keep_lines,
                    contextual_spacing: resolved.contextual_spacing.unwrap_or(false),
                    style_key,
                    num_id: styles.effective_num_id(&resolved),
                    // ERRATA L-LISTSPACING + L-AUTOSPACE: the
                    // effective autospacing attributes with their
                    // VALUE (direct or style cascade, direct wins) -
                    // presence drives the same-list drop, Some(true)
                    // drives the HTML constant.
                    after_autospacing: resolved.after_autospacing,
                    before_autospacing,
                    widow_control: resolved.widow_control.unwrap_or(true), // R-12 D5 default on
                    border_bottom: drawn_rule(&resolved.border_bottom),
                    border_top: drawn_rule(&resolved.border_top),
                    sides: box_sides(&resolved, level_hanging_tw),
                    out_of_flow: frame_leaves_flow(resolved.frame.as_ref()),
                    frame_at: frame_position(resolved.frame.as_ref()),
                    mark_revision: paragraph.mark_revision,
                    // G3 (law L-PBB): the resolved pageBreakBefore
                    // (direct or through the style chain); G3 (law
                    // L-BRSEG): a skipped leading break segment rides
                    // the same flag.
                    page_break_before,
                    begins_with_page_break: leading_break_skipped,
                    lines: flow_lines,
                }
            };
            let mut para_flow = para_flow;
            if crate::vertical_page::is_turned(section) {
                // L-TBRLPAGE: as in a cell that runs down.
                for (flow, placed) in para_flow.lines.iter_mut().zip(&placed_lines) {
                    let gap_tw = walk.line_gap_tw(placed, &mut table)?;
                    flow.metrics = without_gap(flow.metrics, gap_tw);
                }
            }
            if placed_lines.iter().any(carries_inline_image) {
                settle_image_lines(
                    &mut para_flow.lines,
                    &placed_lines,
                    resolved.line_spacing,
                    walk.style_single_tw(&mut table)?,
                );
            }
            let html_space_tw = HtmlSpace::of(document).tw;
            list_auto = Some(settle_list_autospacing(
                &mut para_flow,
                &paragraph.props,
                &resolved,
                html_space_tw,
                paragraphs.last().zip(list_auto),
            ));
            paragraphs.push(para_flow);
            lines.push(placed_lines);
            // T22d: collect anchored images from this paragraph
            all_anchored_images.extend(anchored_images);
        }
    }

    // T21b stage 2 (laws L1-L7): the note flows compose after the
    // body walk - their paragraphs join the tail of `paragraphs`
    // (never `blocks`), numbered by the reference order, the
    // auto-mark prepended to the note's first paragraph (law L6).
    // A document without references to resolve touches nothing: no
    // flow, no font, no reason - the layout vocabulary stays empty
    // and the certified bytes cannot move.
    let notes_start = paragraphs.len();
    // L-NOTENUM (R-27): the notes count apart from the body.
    let mut note_counters = HashMap::new();
    let mut note_resets = std::collections::HashSet::new();
    let mut note_numbering = CellNumbering {
        counters: &mut note_counters,
        fired_resets: &mut note_resets,
        reasons: Vec::new(),
        location: String::new(),
        default_tab_stop: document.default_tab_stop,
        html_space: HtmlSpace::of(document),
    };
    let mut footnote_flows: Vec<NoteFlow> = Vec::with_capacity(footnote_drafts.len());
    for draft in &footnote_drafts {
        footnote_flows.push(compose_note_flow(
            draft,
            "footnote",
            &wrap_widths,
            styles,
            store,
            shaper,
            &mut table,
            &mut paragraphs,
            &mut lines,
            &mut style_keys,
            &mut fallback_reasons,
            glue_modern,
            cell_compression,
            &mut note_numbering,
        )?);
    }
    let mut endnote_flows: Vec<NoteFlow> = Vec::with_capacity(endnote_drafts.len());
    for draft in &endnote_drafts {
        endnote_flows.push(compose_note_flow(
            draft,
            "endnote",
            &wrap_widths,
            styles,
            store,
            shaper,
            &mut table,
            &mut paragraphs,
            &mut lines,
            &mut style_keys,
            &mut fallback_reasons,
            glue_modern,
            cell_compression,
            &mut note_numbering,
        )?);
    }

    // T20a: the static header/footer of every section (laws L1-L5);
    // T20b: a part with PAGE/NUMPAGES placeholders becomes a
    // per-page slot (law L6), composed with the representative
    // value here and with the real values after the pagination. The
    // effective default references resolve by inheritance - a
    // section without its own reference carries the nearest earlier
    // section's; the first section has nothing to inherit and stays
    // blank. The lines compose after the body walk, so a document
    // without header/footer parts touches nothing: no font joins
    // the table, no reason joins the report, the bytes cannot move.
    let mut hf: Vec<SectionHf> = Vec::with_capacity(document.sections.len());
    let mut inherited_header: Option<&str> = None;
    let mut inherited_footer: Option<&str> = None;
    // T28d (law HF-L1): the first references inherit per type,
    // like the default ones.
    let mut inherited_first_header: Option<&str> = None;
    let mut inherited_first_footer: Option<&str> = None;
    let mut inherited_even_header: Option<&str> = None;
    let mut inherited_even_footer: Option<&str> = None;
    for (section_index, section) in document.sections.iter().enumerate() {
        let refs = &section.headers_footers;
        // L-CONTPAGE (R-12): the parts anchor on the page the section keeps.
        let owner = page_owners[section_index];
        let kept = (owner != section_index).then(|| Section {
            page: document.sections[owner].page,
            body: Vec::new(),
            headers_footers: section.headers_footers.clone(),
            column_widths: section.column_widths.clone(),
            column_spaces: section.column_spaces.clone(),
            page_borders: section.page_borders.clone(),
            ..*section
        });
        let section = kept.as_ref().unwrap_or(section);
        // R-25 (L-FIRSTFOOT): the section that brings the document's
        // first `first` header together with its first default footer,
        // and no default header, shows that footer on the title page
        // too; the sections behind it inherit it as their first one.
        let shared_first_footer = refs.default_footer.as_deref().filter(|_| {
            refs.first_header.is_some()
                && refs.default_header.is_none()
                && inherited_footer.is_none()
                && inherited_first_header.is_none()
        });
        let header_name = refs.default_header.as_deref().or(inherited_header);
        let footer_name = refs.default_footer.as_deref().or(inherited_footer);
        inherited_header = header_name;
        inherited_footer = footer_name;
        let first_header_name = refs.first_header.as_deref().or(inherited_first_header);
        let first_footer_name = refs
            .first_footer
            .as_deref()
            .or(inherited_first_footer)
            .or(shared_first_footer);
        inherited_first_header = first_header_name;
        inherited_first_footer = first_footer_name;
        // T28d (law HF-L2): without the settings flag every even
        // reference is inert (ECMA-376) - the slot stays blank, no
        // composition, no reason, no interned font. The inheritance
        // chain tracks the declared references all the same, so a
        // later section under the flag inherits correctly.
        let (even_header_name, even_footer_name) = if document.even_and_odd_headers {
            let even_header = refs.even_header.as_deref().or(inherited_even_header);
            let even_footer = refs.even_footer.as_deref().or(inherited_even_footer);
            inherited_even_header = even_header;
            inherited_even_footer = even_footer;
            (even_header, even_footer)
        } else {
            (None, None)
        };
        let mut section_floats: Vec<HfFloatingImage> = Vec::new();
        let mut section_textboxes: Vec<HfPartTextbox> = Vec::new();
        let mut section_freeforms: Vec<HfFreeform> = Vec::new();
        let header = hf_slot(
            HfSlotVariant::Default,
            HfKind::Header,
            header_name,
            section_index,
            section,
            document,
            styles,
            store,
            shaper,
            &mut table,
            &mut fallback_reasons,
            package,
            &mut images,
            &mut section_floats,
            &mut section_textboxes,
            &mut section_freeforms,
        )?;
        let footer = hf_slot(
            HfSlotVariant::Default,
            HfKind::Footer,
            footer_name,
            section_index,
            section,
            document,
            styles,
            store,
            shaper,
            &mut table,
            &mut fallback_reasons,
            package,
            &mut images,
            &mut section_floats,
            &mut section_textboxes,
            &mut section_freeforms,
        )?;
        let first_header = hf_slot(
            HfSlotVariant::First,
            HfKind::Header,
            first_header_name,
            section_index,
            section,
            document,
            styles,
            store,
            shaper,
            &mut table,
            &mut fallback_reasons,
            package,
            &mut images,
            &mut section_floats,
            &mut section_textboxes,
            &mut section_freeforms,
        )?;
        let first_footer = hf_slot(
            HfSlotVariant::First,
            HfKind::Footer,
            first_footer_name,
            section_index,
            section,
            document,
            styles,
            store,
            shaper,
            &mut table,
            &mut fallback_reasons,
            package,
            &mut images,
            &mut section_floats,
            &mut section_textboxes,
            &mut section_freeforms,
        )?;
        let even_header = hf_slot(
            HfSlotVariant::Even,
            HfKind::Header,
            even_header_name,
            section_index,
            section,
            document,
            styles,
            store,
            shaper,
            &mut table,
            &mut fallback_reasons,
            package,
            &mut images,
            &mut section_floats,
            &mut section_textboxes,
            &mut section_freeforms,
        )?;
        let even_footer = hf_slot(
            HfSlotVariant::Even,
            HfKind::Footer,
            even_footer_name,
            section_index,
            section,
            document,
            styles,
            store,
            shaper,
            &mut table,
            &mut fallback_reasons,
            package,
            &mut images,
            &mut section_floats,
            &mut section_textboxes,
            &mut section_freeforms,
        )?;
        // Law L5: the extents clamp the section's text area - the
        // DEFAULT pair on regular pages, the FIRST pair on the
        // first page under `title_page` (T28d: it replaces the
        // lifted clamp, a blank first slot stays lifted), the EVEN
        // pair on physical even pages under the flag (the layout
        // owns that half of the law).
        // L-SECTFIRST (G3, the hf/txbx verbale B3): the first-page
        // variants activate only on a page the section OPENS
        // through the document start or a nextPage break - the
        // document's first section always honors `titlePg` (a
        // `continuous` declaration on it is inert, the real L4-161
        // shape), every other continuous section never does (not
        // even when its content starts at a page top or a hard
        // break opens a page inside it - the t2 artifact: the D
        // pages after the hard break carry D's DEFAULT).
        let effective_title_page = section.title_page
            && (section_index == 0
                || section.break_kind != docx_model::SectionBreakKind::Continuous);
        sections[section_index].header_extent_bottom_tw = slot_clamp(&header);
        sections[section_index].footer_extent_top_tw = slot_clamp(&footer);
        sections[section_index].title_page = effective_title_page;
        sections[section_index].hf_variants = layout::HfVariantClamps {
            first_header_bottom_tw: slot_clamp(&first_header),
            first_footer_top_tw: slot_clamp(&first_footer),
            even_header_bottom_tw: slot_clamp(&even_header),
            even_footer_top_tw: slot_clamp(&even_footer),
            even_active: document.even_and_odd_headers,
        };
        // T28x-g: the section's floating images - the
        // deduplicated union of the six slots (a part composed for
        // two slots lands twice; the same coordinates mean the same
        // image). G3 (law L-HF-SLOT): the variant joins the key -
        // the same logo in the FIRST and the DEFAULT slot renders
        // on disjoint page sets, both stay.
        let mut seen = std::collections::HashSet::new();
        section_floats.retain(|image| {
            seen.insert((
                image.image_index,
                image.x_tw,
                image.y_tw,
                image.width_tw,
                image.height_tw,
                image.behind_doc,
                image.variant,
            ))
        });
        // DOCX-NEW causa 3c: the part textboxes merge across the
        // slots with the same dedup law (the floats precedent: two
        // slots landing the same box render once).
        let mut seen_boxes = std::collections::HashSet::new();
        section_textboxes.retain(|textbox| {
            seen_boxes.insert((
                textbox.x_tw,
                textbox.y_tw,
                textbox.width_tw,
                textbox.height_tw,
                textbox.variant,
            ))
        });
        // G3 (lotto 30, law L-VMFREEFORM): the section's painted
        // freeforms merge across the slots with the same dedup law. The
        // outline is part of the key: the letters of a logo share one
        // box (L-VMLNEST).
        // L-WORDART: the ones between the margins follow the text area
        // that a tall header or footer leaves.
        for freeform in &mut section_freeforms {
            if let Some(seat) = freeform.margin_seat {
                let frame = &sections[section_index];
                let (header_tw, footer_tw) = match freeform.variant {
                    HfSlotVariant::Default => {
                        (frame.header_extent_bottom_tw, frame.footer_extent_top_tw)
                    }
                    HfSlotVariant::First => (
                        frame.hf_variants.first_header_bottom_tw,
                        frame.hf_variants.first_footer_top_tw,
                    ),
                    HfSlotVariant::Even => (
                        frame.hf_variants.even_header_bottom_tw,
                        frame.hf_variants.even_footer_top_tw,
                    ),
                };
                let down_tw = header_tw.map_or(0, |edge| (edge - frame.text_top_tw).max(0));
                let up_tw = footer_tw.map_or(0, |edge| (frame.text_bottom_tw - edge).max(0));
                freeform.y_tw += ((2 - seat) * down_tw - seat * up_tw) / 2;
            }
        }
        let mut seen_freeforms = std::collections::HashSet::new();
        section_freeforms.retain(|freeform| {
            seen_freeforms.insert((
                freeform.x_tw,
                freeform.y_tw,
                freeform.variant,
                freeform.subpaths.clone(),
            ))
        });
        hf.push(SectionHf {
            // L-SECTFIRST: the effective reading (see the frame
            // assignment above) - a continuous section never
            // activates its first slot.
            title_page: effective_title_page,
            even_headers: document.even_and_odd_headers,
            header,
            footer,
            first_header,
            first_footer,
            even_header,
            even_footer,
            floating_images: section_floats,
            textboxes: section_textboxes,
            freeforms: section_freeforms,
        });
    }

    let separator_tw = if footnote_flows.is_empty() && endnote_flows.is_empty() {
        0
    } else {
        default_line_tw(styles, shaper, store, &mut table)?
    };
    let layout_tables: Vec<TableFlow> = tables.iter().map(table_flow).collect();
    Ok(WalkOutput {
        beside,
        page_wraps,
        layout: snap_to_grid(LayoutDocument {
            sections,
            // T21b: the note vocabulary - the flows whose paragraphs
            // live at the tail of `paragraphs`, and the line-level
            // references that bind each footnote to the page of its
            // reference (law L1). The endnote flows place in flow
            // after the last body block (law L7); the footnote
            // stacks bottom-anchor on their reference's page (law
            // L2).
            notes: Notes {
                start: notes_start,
                footnotes: footnote_flows,
                endnotes: endnote_flows,
                refs: note_refs,
                separator_tw,
            },
            paragraphs,
            tables: layout_tables,
            blocks,
            anchored_images: all_anchored_images.clone(),
            textboxes: all_textboxes,
            // G3 (law L-VLINE-WRAP, lotto 25): the `v:line`
            // stroke-box barriers (the L-WPS3 textbox's twin).
            vml_lines: all_vml_lines,
            // G3 (lotto 30, law L-VMFREEFORM): the painted
            // freeforms, stably z-sorted (probe E: the top-level
            // shapes in ascending z; the members ride their group's
            // z in document order, probe D).
            freeforms: {
                let mut freeforms = all_freeforms;
                freeforms.sort_by_key(|freeform| freeform.position.z_index);
                freeforms
            },
            // C3c (G3, law L-TFPUSH): the paragraphs the walker
            // anchors below a preceding top-level float's exit.
            float_push,
            // G3 (law L-SECTMARK-COALESCE): the mark-only paragraphs.
            mark_only,
            empty_box_hosts,
            line_drops,
            // G3 (law L-SPACINGSUM): the settings flag - the
            // boundary step sums after+before instead of the max.
            spacing_sum: document.do_not_use_html_paragraph_auto_spacing,
            web_view: document.web_view,
        }),
        lines,
        section_sizes,
        fonts: table,
        fallback_reasons,
        tables,
        table_fonts: cell_fonts,
        images,
        anchored_images: all_anchored_images,
        hf,
        textbox_lines: all_textbox_lines,
        inline_textboxes,
    })
}

/// The drawn size of an image (T19 law 5.2): the `wp:extent` EMU
/// quantized to the twip - `round(EMU / 635)`, half away from zero
/// (R-06 spirit; the golden master showed the twip quantization,
/// e.g. 630936 EMU -> 994 tw).
fn emu_to_twips(emu: i64) -> i32 {
    ((emu as f64) / 635.0).round() as i32
}

/// Which anchor a header/footer line belongs to (T20a): the header
/// hangs from the top of the page, the footer sits on the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HfKind {
    Header,
    Footer,
}

/// The evaluated field values of one rendered page (T20b, law L6):
/// PAGE is the document-wide page number and NUMPAGES the total
/// page count - both evaluated per page at compose time, never read
/// from the cached XML result. N2-3 (L-PN1/L-PN2): the PAGE number
/// is the LOGICAL number of the section's run - a section that
/// declares `w:start` restarts there - and `page_fmt` shapes it
/// (the section's own `w:fmt`, never inherited, measured on the
/// probe: a bare section after a lowerRoman one is decimal again).
#[derive(Debug, Clone, Copy)]
pub struct FieldValues {
    /// PAGE: the logical page number of the section's run, 1-based
    /// (a `w:start=N` section numbers its first page N, a bare one
    /// continues the document run).
    pub page: u32,
    /// N2-3: the shape of the page number (the section's own
    /// `w:pgNumType/@w:fmt`).
    pub page_fmt: docx_model::PageNumFmt,
    /// NUMPAGES: the total number of pages of the document.
    pub total_pages: u32,
}

/// Renders one logical page number in its section's shape (N2-3,
/// law L-PN2): through the shared counter formats of the numbering
/// vocabulary - the roman and letter sequences the marker walk
/// already measured.
fn render_page_number(value: u32, fmt: docx_model::PageNumFmt) -> String {
    let format = match fmt {
        docx_model::PageNumFmt::Decimal => NumberingFormat::Decimal,
        docx_model::PageNumFmt::LowerRoman => NumberingFormat::Other("lowerRoman".to_owned()),
        docx_model::PageNumFmt::UpperRoman => NumberingFormat::Other("upperRoman".to_owned()),
        docx_model::PageNumFmt::LowerLetter => NumberingFormat::Other("lowerLetter".to_owned()),
        docx_model::PageNumFmt::UpperLetter => NumberingFormat::Other("upperLetter".to_owned()),
    };
    format
        .render_counter(value)
        .unwrap_or_else(|| value.to_string())
}

thread_local! {
    /// The source file name of the document under composition (the
    /// file name with its extension, verbatim): the FILENAME field's
    /// fresh value, read by the part walk and by the body walk.
    static SOURCE_FILE_NAME: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Installs the source file name for the composition on this
/// thread; the guard clears it on drop, panic included.
pub(crate) fn set_source_file_name(name: Option<String>) -> SourceFileNameGuard {
    SOURCE_FILE_NAME.with(|slot| *slot.borrow_mut() = name);
    SourceFileNameGuard
}

pub(crate) struct SourceFileNameGuard;

impl Drop for SourceFileNameGuard {
    fn drop(&mut self) {
        SOURCE_FILE_NAME.with(|slot| *slot.borrow_mut() = None);
    }
}

/// The FILENAME value (LO law: the source file name with extension,
/// verbatim; the cached result and the switches never apply).
fn source_file_name() -> Option<String> {
    SOURCE_FILE_NAME.with(|slot| slot.borrow().clone())
}

impl FieldValues {
    /// The value of one placeholder instruction (law L6): the first
    /// whitespace token, case-insensitive. Anything else resolves
    /// to nothing - the parser only emits placeholders for
    /// PAGE/NUMPAGES/FILENAME, and a `w:fldSimple` (or a
    /// non-evaluable instruction) keeps its part unrendered through
    /// the honest `Feature::Field` reason.
    fn resolve(&self, instruction: &str) -> Option<String> {
        let token = instruction.split_whitespace().next()?;
        match token.to_ascii_lowercase().as_str() {
            "page" => Some(render_page_number(self.page, self.page_fmt)),
            "numpages" => Some(self.total_pages.to_string()),
            "filename" => source_file_name(),
            _ => None,
        }
    }
}

/// One anchored (wrapNone) image placed by a header part (T28x-g,
/// the letters' letterhead logos; laws measured black-box on the LO
/// golden master, `TMP\t28\t28x\anchorlaw*_probe`): H is the page
/// left margin plus the offset, V is the anchor paragraph's top
/// plus the offset (the first paragraph's top sits at the `w:header`
/// anchor, every preceding paragraph contributes its line step).
#[derive(Debug, Clone)]
pub struct HfFloatingImage {
    /// Index into the interned image table.
    pub image_index: usize,
    /// Absolute page x, in twips.
    pub x_tw: i32,
    /// Absolute page y (top-down), in twips.
    pub y_tw: i32,
    /// Drawn width, in twips.
    pub width_tw: i32,
    /// Drawn height, in twips.
    pub height_tw: i32,
    /// Whether the anchor is behind the document text (Z-order).
    pub behind_doc: bool,
    /// Which slot variant the anchor's part composes for (G3, law
    /// L-HF-SLOT): the image renders only on the pages that carry
    /// that variant - a FIRST reference without `w:titlePg` never
    /// renders, with it only on the section's first page.
    pub variant: HfSlotVariant,
    /// L-SRCRECT (G3, law 4): the frame extensions of the blip's
    /// `a:srcRect` crop - `None` is the plain image. The part
    /// placement reads the extent only (the layout never widens,
    /// measured); the crop rides for the renderer.
    pub crop: Option<pdf_out::ImageCrop>,
}

/// Which slot variant a header/footer part composes for (G3, law
/// L-HF-SLOT, verbale `TMP\g3\diag-img\verbale.md`): the images a
/// part places follow the SAME per-page slot selection as its text
/// (the T28d laws HF-L1/HF-L2) - a FIRST reference renders only on
/// the section's first page under `w:titlePg` (inert without it),
/// an EVEN one only on the physical even pages under the settings
/// flag, the DEFAULT one everywhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HfSlotVariant {
    Default,
    First,
    Even,
}

/// One painted VML freeform placed by a header/footer part (G3,
/// lotto 30, law L-VMFREEFORM): the anchored polygon with
/// page-absolute coordinates - the HfFloatingImage placement laws
/// (H page/margin, V page or the header's paragraph rhythm), the
/// same per-page slot selection as the part's own text (L-HF-SLOT).
#[derive(Debug, Clone)]
pub struct HfFreeform {
    /// Absolute page x, in twips.
    pub x_tw: i32,
    /// Absolute page y (top-down), in twips.
    pub y_tw: i32,
    /// Box width, in twips.
    pub width_tw: i32,
    /// Box height, in twips.
    pub height_tw: i32,
    /// The subpaths, box-relative twip offsets.
    pub subpaths: Vec<Vec<(i32, i32)>>,
    /// Whether each subpath closed with `x`.
    pub subpaths_closed: Vec<bool>,
    /// The fill color.
    pub fill: Option<docx_model::Color>,
    /// The stroke color.
    pub stroke: Option<docx_model::Color>,
    /// The stroke width in twips.
    pub stroke_width_tw: i32,
    /// Whether the shape paints behind the text (a negative
    /// z-index).
    pub behind_text: bool,
    /// Which slot variant the anchor's part composes for (G3, law
    /// L-HF-SLOT): the freeform renders only on the pages that
    /// carry that variant.
    pub variant: HfSlotVariant,
    /// Set on a shape that stands between the margins (L-WORDART): 0 at
    /// the top, 1 in the middle, 2 at the bottom of the text area.
    margin_seat: Option<i32>,
}

impl HfFreeform {
    /// The render shape of this placed freeform.
    fn into_render(self) -> pdf_out::RenderFreeform {
        pdf_out::RenderFreeform {
            x_tw: mantoconvert_units::Twips::new(self.x_tw),
            y_tw: mantoconvert_units::Twips::new(self.y_tw),
            width_tw: mantoconvert_units::Twips::new(self.width_tw),
            height_tw: mantoconvert_units::Twips::new(self.height_tw),
            subpaths: self
                .subpaths
                .into_iter()
                .map(|subpath| {
                    subpath
                        .into_iter()
                        .map(|(dx, dy)| {
                            (
                                mantoconvert_units::Twips::new(dx),
                                mantoconvert_units::Twips::new(dy),
                            )
                        })
                        .collect()
                })
                .collect(),
            subpaths_closed: self.subpaths_closed,
            fill: self.fill.map(|color| fill_color(Some(color))),
            stroke: self.stroke.map(|color| fill_color(Some(color))),
            stroke_width_tw: mantoconvert_units::Twips::new(self.stroke_width_tw),
            behind_text: self.behind_text,
        }
    }
}

/// The slot variant one page carries (G3, law L-HF-SLOT): the
/// text's own T28d selection - the FIRST pair on the section's
/// first page under `w:titlePg` (a missing first slot stays
/// blank, never the default fallback), the EVEN pair on a
/// physical even page under the settings flag, the default pair
/// everywhere else.
fn page_hf_variant(section_hf: &SectionHf, first_of_section: bool, physical: u32) -> HfSlotVariant {
    if first_of_section && section_hf.title_page {
        HfSlotVariant::First
    } else if section_hf.even_headers && physical.is_multiple_of(2) {
        HfSlotVariant::Even
    } else {
        HfSlotVariant::Default
    }
}

/// One VML textbox placed by a header/footer part (DOCX-NEW causa
/// 3c, law L-HFTXBX measured on the L5-74 golden master and the
/// `taratura-3c` probe): the box composes with the body's own law
/// (`compose_textbox` verbatim) and places page-absolute on every
/// page of the section - H is the page left margin plus the VML
/// `margin-left`, V is the ANCHOR PARAGRAPH'S TOP plus the VML
/// `margin-top` (the header's first paragraph top sits at the
/// `w:header` anchor; a footer paragraph's top comes from the
/// bottom-anchored stack - the probe moved the footer box by exactly
/// the offset delta from that top).
#[derive(Debug, Clone)]
pub struct HfPartTextbox {
    /// Absolute page x of the box, in twips.
    pub x_tw: i32,
    /// Absolute page y (top-down) of the box, in twips.
    pub y_tw: i32,
    /// Box width, in twips.
    pub width_tw: i32,
    /// Box height, in twips.
    pub height_tw: i32,
    /// Background fill color.
    pub fill: Option<docx_model::Color>,
    /// Border stroke color.
    pub stroke: Option<docx_model::Color>,
    /// Border stroke width, in twips.
    pub stroke_width_tw: i32,
    /// The radius of the round corners, in twips (L-ROUNDBOX).
    pub corner_radius_tw: i32,
    /// The text insets the placement reads (the box lines place in
    /// box space, like the body's).
    pub inset_left_tw: i32,
    pub inset_right_tw: i32,
    /// The composed lines (the body's `compose_textbox` output: the
    /// box-relative baseline rides the runs).
    pub lines: Vec<TextboxLine>,
    /// Which slot variant the anchor's part composes for: the box
    /// renders only on the pages that carry it.
    pub variant: HfSlotVariant,
    /// The page of the section (0-based) whose field values the lines
    /// carry; `None` when the part has no field.
    pub page: Option<usize>,
}

/// The static header/footer of one section (T20a, I-08 amendment -
/// ratifica differita alla chiusura campagna): the default header
/// and footer slots that place on every page of the section, plus
/// the `w:titlePg` flag that suppresses them on the section's
/// first page (law L2). A section without an effective reference
/// (its own or inherited, law L1) carries a blank slot.
#[derive(Debug, Clone)]
pub struct SectionHf {
    /// `w:titlePg`: the section's first page carries the FIRST
    /// variants instead of the default ones (T28d, law HF-L1) - a
    /// missing first slot stays blank there, never the default
    /// fallback (the suppression law).
    pub title_page: bool,
    /// `w:evenAndOddHeaders` (T28d, law HF-L2): the even physical
    /// pages carry the EVEN variants - without the flag every even
    /// reference stayed inert (ECMA-376) and every page carries the
    /// default (or first) slot.
    pub even_headers: bool,
    /// The default header slot, when the section effectively has
    /// one.
    pub header: HfSlot,
    /// The default footer slot, when the section effectively has
    /// one.
    pub footer: HfSlot,
    /// The anchored (wrapNone) images of the section's header parts
    /// (T28x-g, measured law; G3 law L-HF-SLOT): page-absolute
    /// coordinates, each rendered only on the pages that carry its
    /// slot variant - the images follow the SAME per-page selection
    /// as the text (a FIRST logo never leaks past the section's
    /// first page). The list is the deduplicated union per variant:
    /// two slots landing the same image at the same place on the
    /// SAME variant render once.
    pub floating_images: Vec<HfFloatingImage>,
    /// The VML textboxes of the section's header/footer parts
    /// (DOCX-NEW causa 3c, law L-HFTXBX): page-absolute coordinates,
    /// rendered on the pages that carry their slot variant. The list is
    /// the merged, deduplicated union of the slots (the floating-images
    /// precedent).
    pub textboxes: Vec<HfPartTextbox>,
    /// The painted VML freeforms of the section's header/footer
    /// parts (G3, lotto 30, law L-VMFREEFORM): page-absolute
    /// coordinates, the same variant selection as the floats, the
    /// same deduplicated union of the slots.
    pub freeforms: Vec<HfFreeform>,
    /// The first-page header slot (T28d): the section's own
    /// reference or the inherited one, per type like the default.
    pub first_header: HfSlot,
    /// The first-page footer slot (T28d).
    pub first_footer: HfSlot,
    /// The even-page header slot (T28d): composed only under the
    /// settings flag - an inert even reference never interns a font
    /// or joins a reason.
    pub even_header: HfSlot,
    /// The even-page footer slot (T28d).
    pub even_footer: HfSlot,
}

/// One header/footer slot of a section (T20b; the multi-line
/// content since T28d): the static lines of T20a - every page of
/// the section carries the whole stack - or, when the part carries
/// PAGE/NUMPAGES placeholders, one stack per page, each composed
/// with that page's field values (law L6).
#[derive(Debug, Clone)]
pub enum HfSlot {
    /// The part carries no evaluable field: the composed stack -
    /// one or more lines - for every page of the section, or none
    /// (a blank slot).
    Static(Vec<HfLine>),
    /// The part carries fields: one stack per page of the section,
    /// in page order.
    PerPage(PerPageHf),
}

/// The per-page half of an [`HfSlot`] (T20b): the part to compose -
/// its canonical name, with the section inheritance already
/// applied, and the anchor it belongs to - plus one line stack per
/// page of the section, filled after the pagination by
/// [`resolve_hf_pages`].
#[derive(Debug, Clone)]
pub struct PerPageHf {
    /// The part name, canonical.
    pub part: String,
    /// Which anchor the line belongs to.
    pub kind: HfKind,
    /// The text-area clamp of law L5, computed once with the
    /// representative value: the line metrics are value-independent
    /// (per-run font metrics), so every page shares it.
    pub clamp_tw: Option<i32>,
    /// One line stack per page of the section, in page order - a
    /// page whose evaluated value wraps carries an empty stack
    /// (the honest multi-line law).
    pub lines: Vec<Vec<HfLine>>,
}

/// The text-area clamp of a slot (law L5): the static stack's own,
/// or the representative clamp of a per-page part. Every line of a
/// stack carries the slot-level clamp.
fn slot_clamp(slot: &HfSlot) -> Option<i32> {
    match slot {
        HfSlot::Static(lines) => lines.first().map(|line| line.clamp_tw),
        HfSlot::PerPage(per_page) => per_page.clamp_tw,
    }
}

/// Pushes a walk reason once per (feature, location) (T20b): the
/// per-page pass composes the same part many times, and a reason
/// that holds for the part must stay one line.
fn push_reason_once(reasons: &mut Vec<FallbackReason>, feature: Feature, location: &str) {
    if !reasons
        .iter()
        .any(|reason| reason.feature == feature && reason.location == location)
    {
        reasons.push(FallbackReason {
            feature,
            location: location.to_string(),
        });
    }
}

/// Whether a header/footer part carries a field placeholder
/// anywhere (T20b): such a part composes per page with that page's
/// field values. Declared duplication of the walk half of
/// [`part_carries_image`] - the same shape, a different content
/// kind.
fn part_carries_fields(part: &HeaderFooterPart) -> bool {
    fn run_has_field(run: &Run) -> bool {
        run.content.iter().any(|content| {
            matches!(content, RunContent::Field(_))
                || matches!(content, RunContent::Hyperlink(link) if link.runs.iter().any(run_has_field))
                || matches!(content, RunContent::Textbox(textbox) if textbox.blocks.iter().any(block_has_field))
        })
    }
    fn paragraph_has_field(paragraph: &docx_model::Paragraph) -> bool {
        paragraph.runs.iter().any(run_has_field)
    }
    // DOCX-NEW causa 16 (law L-PARTFLDSIMPLE): the placeholder can
    // live inside a part TABLE cell (the L3-27 even-footer bar) -
    // the blocks walk mirrors the paragraphs one.
    fn block_has_field(block: &docx_model::Block) -> bool {
        match block {
            docx_model::Block::Paragraph(paragraph) => paragraph_has_field(paragraph),
            docx_model::Block::Table(table) => table.rows.iter().any(|row| {
                row.cells
                    .iter()
                    .any(|cell| cell.content.iter().any(block_has_field))
            }),
            _ => false,
        }
    }
    part.paragraphs.iter().any(paragraph_has_field) || part.blocks.iter().any(block_has_field)
}

/// Which fn/en reference kinds a walk found (T21a): the honest
/// reason of the note areas that wait for T21b, owned by the engine
/// walk since the parser amendment took the references out of the
/// parser's unsupported list.
#[derive(Debug, Default, Clone, Copy)]
struct NoteRefs {
    footnote: bool,
    endnote: bool,
}

impl NoteRefs {
    fn add(&mut self, other: Self) {
        self.footnote |= other.footnote;
        self.endnote |= other.endnote;
    }
}

/// The fn/en references of one run, hyperlink runs included.
fn run_notes(run: &Run, notes: &mut NoteRefs) {
    for content in &run.content {
        match content {
            RunContent::FootnoteRef(_) => notes.footnote = true,
            RunContent::EndnoteRef(_) => notes.endnote = true,
            RunContent::Hyperlink(link) => {
                for nested in &link.runs {
                    run_notes(nested, notes);
                }
            }
            _ => {}
        }
    }
}

/// The fn/en references of one paragraph (T21a).
fn paragraph_notes(paragraph: &Paragraph) -> NoteRefs {
    let mut notes = NoteRefs::default();
    for run in &paragraph.runs {
        run_notes(run, &mut notes);
    }
    notes
}

/// The fn/en references of a block's tables (T21a): cells and
/// nested tables included, the `table_carries_image` shape.
fn table_notes(block: &Block) -> NoteRefs {
    let Block::Table(table) = block else {
        return NoteRefs::default();
    };
    fn table_walk(table: &Table, notes: &mut NoteRefs) {
        for row in &table.rows {
            for cell in &row.cells {
                for block in &cell.content {
                    match block {
                        Block::Paragraph(paragraph) => notes.add(paragraph_notes(paragraph)),
                        Block::Table(nested) => table_walk(nested, notes),
                        // The enum is non-exhaustive (I-02 style): a
                        // future block carries no reference by
                        // construction.
                        _ => {}
                    }
                }
            }
        }
    }
    let mut notes = NoteRefs::default();
    table_walk(table, &mut notes);
    notes
}

/// The fn/en references of a block's tables that resolve to NOTHING
/// (L-NOTETBL): the honest reason a cell reference keeps - a dangling
/// id, an entry the part does not carry or one without paragraphs -
/// at the table's body location, once per kind, the T21a shape. A
/// reference that resolves renders inside its cell now: the declared
/// T21b lacuna closed, the reason discharges.
fn table_dangling_notes(block: &Block, numbers: &NoteNumbers) -> NoteRefs {
    let Block::Table(table) = block else {
        return NoteRefs::default();
    };
    fn run_walk(run: &Run, numbers: &NoteNumbers, notes: &mut NoteRefs) {
        for content in &run.content {
            match content {
                RunContent::FootnoteRef(id) if !numbers.footnote.contains_key(&id.0) => {
                    notes.footnote = true;
                }
                RunContent::EndnoteRef(id) if !numbers.endnote.contains_key(&id.0) => {
                    notes.endnote = true;
                }
                RunContent::Hyperlink(link) => {
                    for nested in &link.runs {
                        run_walk(nested, numbers, notes);
                    }
                }
                _ => {}
            }
        }
    }
    fn walk(table: &Table, numbers: &NoteNumbers, notes: &mut NoteRefs) {
        for row in &table.rows {
            for cell in &row.cells {
                for block in &cell.content {
                    match block {
                        Block::Paragraph(paragraph) => {
                            for run in &paragraph.runs {
                                run_walk(run, numbers, notes);
                            }
                        }
                        Block::Table(nested) => walk(nested, numbers, notes),
                        _ => {}
                    }
                }
            }
        }
    }
    let mut notes = NoteRefs::default();
    walk(table, numbers, &mut notes);
    notes
}

/// The fn/en references of a header/footer part (T21a).
fn part_notes(part: &HeaderFooterPart) -> NoteRefs {
    let mut notes = NoteRefs::default();
    for paragraph in &part.paragraphs {
        notes.add(paragraph_notes(paragraph));
    }
    notes
}

/// Push one math reason name, deduplicated (T27a).
fn push_math_name(names: &mut Vec<String>, name: &str) {
    if !names.iter().any(|found| found == name) {
        names.push(name.to_owned());
    }
}

/// Merge math reason names, deduplicated (T27a).
fn merge_math_names(names: &mut Vec<String>, more: &[String]) {
    for name in more {
        push_math_name(names, name);
    }
}

/// Pushes one math reason of the body walk (T27c, R-16 Q5): the
/// once-per-name dedup of T27a now lives at the segment level - a
/// zone that composes discharges its zone-element name, so only
/// the out-of-perimeter constructs (and the guard-probe rejections)
/// reach the decision, at the host paragraph's body location.
fn push_math_reason(
    reasons: &mut Vec<FallbackReason>,
    names: &mut Vec<String>,
    name: &str,
    block_index: usize,
) {
    if names.iter().any(|found| found == name) {
        return;
    }
    names.push(name.to_owned());
    reasons.push(FallbackReason {
        feature: Feature::Math(name.to_owned()),
        location: format!("body[{block_index}]"),
    });
}

/// The math reason names of one paragraph (T27a, pattern T21a):
/// the zone element name once when the paragraph carries any zone,
/// plus every out-of-perimeter construct name recorded on the zones
/// (R-16 Q1), deduplicated, first-encounter order. Hyperlink runs
/// included. T27c: only the never-composing sites use this walk -
/// tables (cells and nested tables) and the header/footer parts -
/// while the body walk owns the discharge law at the segment level
/// (`push_math_reason`).
fn paragraph_math(paragraph: &Paragraph) -> Vec<String> {
    fn collect(run: &Run, names: &mut Vec<String>) {
        for content in &run.content {
            match content {
                RunContent::Math(zone) => {
                    push_math_name(names, "m:oMath");
                    merge_math_names(names, &zone.unsupported);
                }
                RunContent::Hyperlink(link) => {
                    for nested in &link.runs {
                        collect(nested, names);
                    }
                }
                _ => {}
            }
        }
    }
    let mut names = Vec::new();
    for run in &paragraph.runs {
        collect(run, &mut names);
    }
    names
}

/// The math reason names of a block's tables (T27a): cells and
/// nested tables included, the `table_notes` shape.
fn table_math(block: &Block) -> Vec<String> {
    let Block::Table(table) = block else {
        return Vec::new();
    };
    fn table_walk(table: &Table, names: &mut Vec<String>) {
        for row in &table.rows {
            for cell in &row.cells {
                for block in &cell.content {
                    match block {
                        Block::Paragraph(paragraph) => {
                            merge_math_names(names, &paragraph_math(paragraph))
                        }
                        Block::Table(nested) => table_walk(nested, names),
                        // The enum is non-exhaustive (I-02 style): a
                        // future block carries no math by
                        // construction.
                        _ => {}
                    }
                }
            }
        }
    }
    let mut names = Vec::new();
    table_walk(table, &mut names);
    names
}

/// The math reason names of a header/footer part (T27a).
fn part_math(part: &HeaderFooterPart) -> Vec<String> {
    let mut names = Vec::new();
    for paragraph in &part.paragraphs {
        merge_math_names(&mut names, &paragraph_math(paragraph));
    }
    names
}

/// The resolved number of one note reference (T21b, law L6): the
/// flow the reference brings - indexed into the layout `Notes` lists
/// - and the sequence text that renders at the reference and heads
///   the note as its auto-mark.
#[derive(Debug, Clone)]
struct NoteNumber {
    flow: usize,
    text: String,
}

/// The note numbers of a document (T21b, law L6): one entry per
/// reference that resolves to a real note, keyed by the entry id the
/// reference names. A reference whose entry is missing - or carries
/// no paragraph - stays out: it renders nothing and the body walk
/// owns the honest reason.
#[derive(Debug, Default)]
struct NoteNumbers {
    footnote: HashMap<u32, NoteNumber>,
    endnote: HashMap<u32, NoteNumber>,
}

/// One note flow waiting to compose (T21b): the entry it renders,
/// its sequence text and the section of its first reference (the
/// thread the note paragraphs compose on, and the geometry of the
/// endnote area).
struct NoteFlowDraft<'a> {
    /// The entry id, as written in the part.
    id: i32,
    /// The sequence text (fn decimal, en lowercaseRoman).
    text: String,
    /// The entry's paragraphs, in order.
    paragraphs: &'a [Paragraph],
    /// The section of the paragraph carrying the first reference.
    section: usize,
}

/// The sequence text of a note counter (T21b, law L6): footnotes
/// count in decimal, endnotes in lowercase roman - the measured
/// defaults of an empty `footnotePr` (verbale lacuna 3).
fn note_text(is_endnote: bool, counter: u32) -> String {
    if !is_endnote {
        return counter.to_string();
    }
    const PAIRS: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();
    let mut rest = counter;
    for (unit, glyph) in PAIRS {
        while rest >= unit {
            out.push_str(glyph);
            rest -= unit;
        }
    }
    out
}

/// The fn/en references of one run, hyperlink runs included (T21b).
fn collect_note_refs(run: &Run, out: &mut Vec<(bool, u32)>) {
    for content in &run.content {
        match content {
            RunContent::FootnoteRef(id) => out.push((false, id.0)),
            RunContent::EndnoteRef(id) => out.push((true, id.0)),
            RunContent::Hyperlink(link) => {
                for nested in &link.runs {
                    collect_note_refs(nested, out);
                }
            }
            _ => {}
        }
    }
}

/// The fn/en references of a table, cells and nested tables included
/// (L-NOTETBL): rows in order, cells left to right, blocks in
/// document order - the same order the cell composition consumes
/// them, so the numbers the walk assigns here are the numbers the
/// cell references render.
fn table_note_refs(table: &Table, out: &mut Vec<(bool, u32)>) {
    for row in &table.rows {
        for cell in &row.cells {
            for block in &cell.content {
                match block {
                    Block::Paragraph(paragraph) => {
                        for run in &paragraph.runs {
                            collect_note_refs(run, out);
                        }
                    }
                    Block::Table(nested) => table_note_refs(nested, out),
                    // The enum is non-exhaustive (I-02 style): a
                    // future block carries no reference by
                    // construction.
                    _ => {}
                }
            }
        }
    }
}

/// Assigns the note numbers of a document (T21b, law L6): the body
/// references walk in document order - the same order the body loop
/// consumes them - and each that resolves to a real, paragraphed
/// entry counts once, in the sequence of its first reference (a
/// repeated reference reuses the number; the w:id is linkage, not
/// the number). Unresolvable references stay out: the honest reason
/// is the body walk's. L-NOTETBL (the declared T21b lacuna closed):
/// the references inside table CELLS join the same document
/// sequence, in document order - a table's refs count where the
/// table sits in the flow, nested tables included. The references
/// of the parts (header/footer) and of the notes themselves stay
/// out: they never place, so they do not count (still declared
/// lacunae, zero instances in the park).
fn assign_note_numbers<'a>(
    document: &'a Document,
    styles: &Styles,
) -> (NoteNumbers, Vec<NoteFlowDraft<'a>>, Vec<NoteFlowDraft<'a>>) {
    let mut numbers = NoteNumbers::default();
    let mut footnote_flows: Vec<NoteFlowDraft> = Vec::new();
    let mut endnote_flows: Vec<NoteFlowDraft> = Vec::new();
    let mut fn_counter = 0u32;
    let mut en_counter = 0u32;
    for (section_index, section) in document.sections.iter().enumerate() {
        // T31s (L-NUMRESTART): with `numRestart eachSect` the
        // counter restarts at every Heading-1 chapter - the measured
        // LibreOffice law (07725's three streams align with the
        // Heading-1 positions). Inside a chapter the numbering stays
        // by reference order (T21b L6); without the flag it stays
        // document-wide (the T21b default). A table never resets the
        // counter: its references count under the chapter the flow
        // sits in.
        let restart_per_chapter = section.footnote_num_restart == FootnoteNumRestart::EachSection;
        for block in &section.body {
            let refs: Vec<(bool, u32)> = match block {
                Block::Paragraph(paragraph) => {
                    if restart_per_chapter && styles.outline_level(paragraph) == Some(0) {
                        fn_counter = 0;
                        en_counter = 0;
                    }
                    let mut refs = Vec::new();
                    for run in &paragraph.runs {
                        collect_note_refs(run, &mut refs);
                    }
                    refs
                }
                // L-NOTETBL: the cells' references, nested tables
                // included.
                Block::Table(table) => {
                    let mut refs = Vec::new();
                    table_note_refs(table, &mut refs);
                    refs
                }
                _ => continue,
            };
            for (is_endnote, id) in refs {
                let map = if is_endnote {
                    &mut numbers.endnote
                } else {
                    &mut numbers.footnote
                };
                if map.contains_key(&id) {
                    continue;
                }
                let entries = if is_endnote {
                    &document.endnotes
                } else {
                    &document.footnotes
                };
                let Some(entry) = entries.iter().find(|entry| {
                    entry.id == i32::try_from(id).unwrap_or(-1)
                        && entry.kind == NoteKind::Normal
                        && !entry.paragraphs.is_empty()
                }) else {
                    continue;
                };
                let counter = if is_endnote {
                    en_counter += 1;
                    en_counter
                } else {
                    fn_counter += 1;
                    fn_counter
                };
                let flow = if is_endnote {
                    endnote_flows.len()
                } else {
                    footnote_flows.len()
                };
                let text = note_text(is_endnote, counter);
                map.insert(
                    id,
                    NoteNumber {
                        flow,
                        text: text.clone(),
                    },
                );
                let draft = NoteFlowDraft {
                    id: entry.id,
                    text,
                    paragraphs: &entry.paragraphs,
                    section: section_index,
                };
                if is_endnote {
                    endnote_flows.push(draft);
                } else {
                    footnote_flows.push(draft);
                }
            }
        }
    }
    (numbers, footnote_flows, endnote_flows)
}

/// The fn/en references of one paragraph that resolve to nothing
/// (T21b): the honest reason of a dangling id - an entry the part
/// does not carry, or one without paragraphs - owned by the body
/// walk at the carrying paragraph's location.
fn paragraph_dangling_notes(paragraph: &Paragraph, numbers: &NoteNumbers) -> NoteRefs {
    fn collect(run: &Run, numbers: &NoteNumbers, notes: &mut NoteRefs) {
        for content in &run.content {
            match content {
                RunContent::FootnoteRef(id) if !numbers.footnote.contains_key(&id.0) => {
                    notes.footnote = true;
                }
                RunContent::EndnoteRef(id) if !numbers.endnote.contains_key(&id.0) => {
                    notes.endnote = true;
                }
                RunContent::Hyperlink(link) => {
                    for nested in &link.runs {
                        collect(nested, numbers, notes);
                    }
                }
                _ => {}
            }
        }
    }
    let mut notes = NoteRefs::default();
    for run in &paragraph.runs {
        collect(run, numbers, &mut notes);
    }
    notes
}

/// The mark of a numbered note as the number of its first line.
fn note_mark(
    walk: &Walk<'_>,
    paragraph: &Paragraph,
    table: &mut FontTable,
) -> Result<Option<MarkerRun>, EngineError> {
    let segments = segments_with(paragraph, None, None, false, false);
    let Some(segment) = segments.first() else {
        return Ok(None);
    };
    let pairs = compose_segment(walk, &segment.chunks, 0, None, table, false)?;
    Ok(pairs.into_iter().next().and_then(|(flow, line)| {
        Some(MarkerRun {
            run: line.runs.into_iter().next()?,
            glyphs: line.glyphs,
            actual: line.actual,
            marker_metrics: flow.metrics,
            x_offset_tw: 0,
            space_tw: 0,
            picture: None,
        })
    }))
}

/// Composes one note flow (T21b, laws L5/L6): the entry's paragraphs
/// join the tail of the walk output - the same `ParagraphFlow` shape
/// the body composes, on the section of the note's first reference -
/// with the auto-mark prepended: a synthetic default run carrying
/// the sequence number, full size at the head of the note's first
/// paragraph, the author content right after it (the measured
/// golden shape). The tabs mirror (a declared lacuna). A reference nested inside
/// the note renders nothing and reports one honest reason at the
/// note's own location.
#[allow(clippy::too_many_arguments)] // the composition consumes the
// walk services one by one, like `compose_hf_line` above.
fn compose_note_flow(
    draft: &NoteFlowDraft<'_>,
    kind_name: &str,
    wrap_widths: &[(i32, f64)],
    styles: &Styles,
    store: &FontStore,
    shaper: &Shaper,
    table: &mut FontTable,
    paragraphs: &mut Vec<ParagraphFlow>,
    lines: &mut Vec<Vec<ComposedLine>>,
    style_keys: &mut HashMap<Option<String>, u32>,
    fallback_reasons: &mut Vec<FallbackReason>,
    // L-NBSPGLUE (re-diagnosis): the document's compatibility-mode
    // gate, threaded from the body walk (the notes share the
    // document's mode).
    glue_modern: bool,
    // L-SLANTFIT: the explicit >= 15 gate.
    italic_room: bool,
    numbering: &mut CellNumbering<'_>,
) -> Result<NoteFlow, EngineError> {
    let location = format!("{kind_name}s[{}]", draft.id);
    for original in draft.paragraphs {
        let nested = paragraph_notes(original);
        if nested.footnote {
            push_reason_once(fallback_reasons, Feature::Footnote, &location);
        }
        if nested.endnote {
            push_reason_once(fallback_reasons, Feature::Endnote, &location);
        }
        // T27a: a math zone inside the note's own paragraphs - the
        // honest `Feature::Math` reasons at the note's location
        // (pattern T21a, the nested shape of T21b).
        for name in paragraph_math(original) {
            push_reason_once(fallback_reasons, Feature::Math(name), &location);
        }
    }
    numbering.location.clone_from(&location);
    let mark_style = styles
        .note_mark_style(kind_name == "endnote")
        .map(str::to_string);
    let mut flow = NoteFlow {
        paragraphs: Vec::with_capacity(draft.paragraphs.len()),
    };
    for (index, original) in draft.paragraphs.iter().enumerate() {
        // The auto-mark (law L6, errata T31x law L6bis): the sequence
        // number as a run of the note's first paragraph, in the
        // marker's own character style (`footnotemark` in the L4-162
        // golden) - the cascade default when the entry carries none.
        let mut cloned = original.clone();
        let resolved = styles.resolve_paragraph(&cloned);
        let numbered = resolved
            .numbering
            .filter(|number| number.num_id != 0)
            .is_some_and(|number| styles.numbering_instance(number.num_id).is_some());
        let mut number_mark: Option<Paragraph> = None;
        if index == 0 {
            // R-27 (L-NOTEMARK): the named style gives the mark its look,
            // never the run that carries it.
            let mark = Run {
                style_id: mark_style.clone(),
                content: vec![RunContent::Text(draft.text.clone())],
                ..Run::default()
            };
            if numbered {
                number_mark = Some(Paragraph {
                    runs: vec![mark],
                    ..cloned.clone()
                });
            } else {
                cloned.runs.insert(0, mark);
            }
        }
        // T31j stage 2 (the T22a declared gap closed): the note
        // threads wrap at the COLUMN width of the section that
        // carries the reference - the notes render inside the
        // column that owns them and grow as tall as LibreOffice's
        // stack. Single-column sections keep the full filo (the
        // wrap width IS the filo there - byte-identity of the
        // single-column corpus).
        let (filo_tw, filo_pt) = wrap_widths[draft.section];
        let thread = thread(&resolved, filo_tw, filo_pt);
        let walk_of = |paragraph| Walk {
            paragraph,
            styles,
            shaper,
            store,
            alignment: resolved.alignment.unwrap_or_default(),
            box_left_tw: thread.left_tw,
            box_width_tw: thread.width_tw,
            width_pt: thread.width_pt,
            // L-SQUEEZEALL (R-03): the budget of the body.
            justify_compression: italic_room && resolved.alignment == Some(Alignment::Justify),
            cond_run: Default::default(),
            dark_cell: false,
            in_cell: false,
            glue_modern,
            italic_room,
        };
        let walk = walk_of(&cloned);

        // L-NOTENUM: the mark of a numbered note, composed by itself.
        let mark = match &number_mark {
            Some(paragraph) => note_mark(&walk_of(paragraph), paragraph, table)?,
            None => None,
        };
        let start = if numbered {
            number_start(&walk, &resolved, &thread, mark, numbering, table)?
        } else {
            NumberStart {
                marker: None,
                first: thread.first.clone(),
                marker_x_tw: 0,
            }
        };
        fallback_reasons.append(&mut numbering.reasons);

        let mut flow_lines: Vec<LineFlow> = Vec::new();
        let mut placed_lines: Vec<ComposedLine> = Vec::new();
        // T27b: a math zone in a note does not compose (the T27a
        // perimeter holds - the note-level reason owns it, zero
        // instances); the zone-free view keeps the T27a pilcrow
        // when nothing remains.
        let segment_list = segments_with(&cloned, None, None, false, false);
        let kept = segments_without_math(&segment_list);
        // L-NBSPGLUE: the note's flow ends on a plain text segment
        // (the `kept` view drops the zones - a note paragraph ending
        // with a zone keeps its honest reason, so the tail before it
        // is never final there).
        let glue_final = kept
            .last()
            .is_some_and(|segment| !segment.chunks.is_empty());
        if kept.is_empty() {
            let pairs = compose_segment(&walk, &[], 0, start.first.as_ref(), table, false)?;
            for (flow_line, placed) in pairs {
                flow_lines.push(flow_line);
                placed_lines.push(placed);
            }
        }
        for (number, segment) in kept.iter().enumerate() {
            let pairs = compose_segment(
                &walk,
                &mirror_tabs(&segment.chunks),
                number,
                start.first.as_ref(),
                table,
                glue_final && number + 1 == kept.len(),
            )?;
            for (flow_line, placed) in pairs {
                flow_lines.push(flow_line);
                placed_lines.push(placed);
            }
        }
        if let Some(mut marker) = start.marker
            && let (Some(flow_line), Some(placed)) =
                (flow_lines.first_mut(), placed_lines.first_mut())
        {
            flow_line.metrics = merge_metrics(flow_line.metrics, marker.marker_metrics);
            marker.x_offset_tw = start.marker_x_tw - flow_line.box_left_tw;
            placed.marker = Some(marker);
        }
        // R-27 (L-NOTEMARK): the full line of the mark's own font - not
        // the raised glyph's - counts in the first line of the note.
        if index == 0
            && let Some(first) = flow_lines.first_mut()
        {
            let probe = Run {
                style_id: mark_style.clone(),
                ..Run::default()
            };
            let mark = walk.pilcrow_metrics_of(&probe, table)?;
            let line = &mut first.metrics;
            line.ascent_pt = line.ascent_pt.max(mark.ascent_pt);
            line.descent_pt = line.descent_pt.max(mark.descent_pt);
            line.single_tw = line.single_tw.max(mark.single_tw);
        }
        let style_key = match &cloned.style_id {
            None => None,
            Some(id) => {
                let next = style_keys.len() as u32;
                Some(*style_keys.entry(Some(id.clone())).or_insert(next))
            }
        };
        flow.paragraphs.push(paragraphs.len());
        paragraphs.push(ParagraphFlow {
            section: draft.section,
            spacing_before_tw: resolved.spacing_before.map(|t| t.get()).unwrap_or(0),
            begins_with_page_break: false,
            spacing_after_tw: resolved.spacing_after.map(|t| t.get()).unwrap_or(0),
            line_rule: line_rule(resolved.line_spacing),
            keep_with_next: false, // the note areas place as one flow
            keep_lines: false,     // same gap: keepLines inside note
            // areas is not fed (T21b places the
            // stack as one flow; zero exposure
            // in the census, declared gap)
            contextual_spacing: resolved.contextual_spacing.unwrap_or(false),
            style_key,
            // The note areas place as one flow (T21b) and carry no
            // numbering markers (declared lacuna): no list identity.
            num_id: None,
            // ERRATA L-LISTSPACING + L-AUTOSPACE: the effective
            // attribute with its VALUE feeds the boundary law even
            // inside the note areas (the terms stay declared there
            // under Some(false) - no list identity, no drop).
            after_autospacing: resolved.after_autospacing,
            before_autospacing: resolved
                .before_autospacing
                .filter(|_| !resolved.before_declared_directly),
            widow_control: resolved.widow_control.unwrap_or(true), // R-12 D5 default on
            border_bottom: drawn_rule(&resolved.border_bottom),
            border_top: drawn_rule(&resolved.border_top),
            sides: box_sides(&resolved, 0),
            out_of_flow: false,
            frame_at: None,
            mark_revision: cloned.mark_revision,
            lines: flow_lines,
            page_break_before: false,
        });
        lines.push(placed_lines);
    }
    Ok(flow)
}

/// Composes one header/footer slot of a section (T20a laws L1-L5,
/// T20b law L6): a part without evaluable fields composes once -
/// the static line of T20a, on every page of the section. A part
/// with PAGE/NUMPAGES placeholders composes here with the
/// representative value "1" (the narrowest value any page can
/// carry: if it does not fit, nothing fits) and becomes a per-page
/// slot that [`resolve_hf_pages`] fills after the pagination. A
/// part whose field reason is still standing (a `w:fldSimple`, a
/// non-evaluable instruction, a stray instruction) keeps the T20a
/// behavior: the honest reason, nothing rendered.
#[allow(clippy::too_many_arguments)] // the composition consumes the
// walk services one by one, like `compose_hf_lines` below.
fn hf_slot(
    variant: HfSlotVariant,
    kind: HfKind,
    part_name: Option<&str>,
    section_index: usize,
    section: &Section,
    document: &Document,
    styles: &Styles,
    store: &FontStore,
    shaper: &Shaper,
    table: &mut FontTable,
    fallback_reasons: &mut Vec<FallbackReason>,
    package: &Package,
    images: &mut ImageTable,
    floats: &mut Vec<HfFloatingImage>,
    textboxes: &mut Vec<HfPartTextbox>,
    freeforms: &mut Vec<HfFreeform>,
) -> Result<HfSlot, EngineError> {
    let Some(name) = part_name else {
        return Ok(HfSlot::Static(Vec::new()));
    };
    let Some(part) = document.header_footer_parts.get(name) else {
        return Ok(HfSlot::Static(Vec::new()));
    };
    if !part_carries_fields(part)
        || document
            .unsupported_features()
            .iter()
            .any(|found| matches!(found.feature, Feature::Field) && found.location == name)
    {
        let (lines, part_floats, part_textboxes, part_freeforms) = compose_hf_lines(
            kind,
            Some(name),
            section_index,
            section,
            document,
            styles,
            store,
            shaper,
            table,
            fallback_reasons,
            None,
            package,
            images,
        )?;
        // G3 (law L-HF-SLOT): the floats carry the variant they
        // compose for - the assembly renders them only on the
        // pages that carry this slot.
        for mut image in part_floats {
            image.variant = variant;
            floats.push(image);
        }
        for mut textbox in part_textboxes {
            textbox.variant = variant;
            textboxes.push(textbox);
        }
        // G3 (lotto 30, law L-VMFREEFORM): the painted freeforms
        // carry the variant they compose for, the floats' law.
        for mut freeform in part_freeforms {
            freeform.variant = variant;
            freeforms.push(freeform);
        }
        return Ok(HfSlot::Static(lines));
    }
    // T20b: the representative composition fixes the clamp (law L5
    // - the line metrics are value-independent, per-run font
    // metrics) and the part's honest reasons; the per-page lines
    // compose after the pagination with the real values. A part
    // whose representative stack is empty stays blank on every
    // page. N2-3: the representative number is the section's own
    // first page (a `w:start` section shows its start - the shape
    // rides with it).
    let representative = FieldValues {
        page: section.page_num_start.unwrap_or(1),
        page_fmt: section.page_num_fmt,
        total_pages: 1,
    };
    // The boxes wait for the pages, like the lines (L-HFTXBX).
    let (lines, part_floats, _, part_freeforms) = compose_hf_lines(
        kind,
        Some(name),
        section_index,
        section,
        document,
        styles,
        store,
        shaper,
        table,
        fallback_reasons,
        Some(&representative),
        package,
        images,
    )?;
    // T28x-g: the floats are page-independent (absolute
    // coordinates) - the representative's copy is the one that
    // renders on every page. G3 (law L-HF-SLOT): the floats carry
    // the variant they compose for.
    for mut image in part_floats {
        image.variant = variant;
        floats.push(image);
    }
    // G3 (lotto 30, law L-VMFREEFORM): the freeforms follow the
    // floats' law - page-independent, variant-tagged.
    for mut freeform in part_freeforms {
        freeform.variant = variant;
        freeforms.push(freeform);
    }
    Ok(HfSlot::PerPage(PerPageHf {
        part: name.to_owned(),
        kind,
        clamp_tw: lines.first().map(|line| line.clamp_tw),
        lines: Vec::new(),
    }))
}

/// Fills the per-page header/footer slots (T20b, law L6): every
/// `PerPage` slot composes its part once per page of its section
/// with that page's field values - PAGE the document-wide page
/// number, NUMPAGES the total page count. The single-line law is
/// re-checked per page: a value that wraps leaves that page
/// without its line (the honest multi-line reason, once per part).
/// The font table is still open - the per-page values can carry
/// glyphs the representative composition never met.
pub(crate) fn resolve_hf_pages(
    document: &Document,
    styles: &Styles,
    store: &FontStore,
    shaper: &Shaper,
    package: &Package,
    pages: &[Page],
    walked: &mut WalkOutput,
) -> Result<(), EngineError> {
    let total_pages = u32::try_from(pages.len()).unwrap_or(u32::MAX);
    // The pages of every section, in document order (the global
    // number is only the fallback of the logical run below).
    let mut section_pages: Vec<Vec<u32>> = vec![Vec::new(); walked.hf.len()];
    for (index, page) in pages.iter().enumerate() {
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        if let Some(list) = section_pages.get_mut(page.section) {
            list.push(number);
        }
    }
    let mut hf = std::mem::take(&mut walked.hf);
    // N2-3 (L-PN1/L-PN3): the document page run with per-section
    // restarts - a section that declares `w:start=N` numbers its
    // first page N, a bare one continues the run (measured: after a
    // lowerRoman start=10 section of two pages, the bare section
    // renders 12, 13). The shape is the section's own (never
    // inherited, L-PN2).
    let mut natural: u32 = 1;
    for (section_index, section_hf) in hf.iter_mut().enumerate() {
        let Some(section) = document.sections.get(section_index) else {
            continue;
        };
        let base = section.page_num_start.unwrap_or(natural);
        let count = section_pages[section_index].len() as u32;
        natural = base.saturating_add(count);
        // T28d: every variant slot composes - the assembly picks
        // which one a page carries.
        let mut textboxes = Vec::new();
        for (variant, slot) in [
            (HfSlotVariant::Default, &mut section_hf.header),
            (HfSlotVariant::Default, &mut section_hf.footer),
            (HfSlotVariant::First, &mut section_hf.first_header),
            (HfSlotVariant::First, &mut section_hf.first_footer),
            (HfSlotVariant::Even, &mut section_hf.even_header),
            (HfSlotVariant::Even, &mut section_hf.even_footer),
        ] {
            let HfSlot::PerPage(per_page) = slot else {
                continue;
            };
            for (offset, _) in section_pages[section_index].iter().enumerate() {
                let values = FieldValues {
                    page: base.saturating_add(offset as u32),
                    page_fmt: section.page_num_fmt,
                    total_pages,
                };
                // T28x-g: the per-page recomposition carries the
                // same page-independent floats as the representative
                // - already collected there, dropped here.
                let (lines, _, page_textboxes, _) = compose_hf_lines(
                    per_page.kind,
                    Some(&per_page.part),
                    section_index,
                    section,
                    document,
                    styles,
                    store,
                    shaper,
                    &mut walked.fonts,
                    &mut walked.fallback_reasons,
                    Some(&values),
                    package,
                    &mut walked.images,
                )?;
                per_page.lines.push(lines);
                for mut textbox in page_textboxes {
                    textbox.variant = variant;
                    textbox.page = Some(offset);
                    textboxes.push(textbox);
                }
            }
        }
        section_hf.textboxes.append(&mut textboxes);
    }
    walked.hf = hf;
    Ok(())
}

/// Composes the header (or footer) LINES of one section (T20a laws
/// L1-L5, the field values T20b law L6, the multi-line content
/// T28d laws HF-L3/HF-L4): the effective part name comes from the
/// caller (inheritance already applied). Every paragraph of the
/// part composes - the header stacks its lines down from the
/// anchor (the first baseline at `w:header + A`), the footer
/// bottom-anchors its LAST line (baseline at `page height` minus
/// `w:footer` minus `D_last`) with the earlier ones a boundary
/// step above - the R-04 rhythm the cell composition already
/// follows (`line_advance_tw` within a paragraph; across
/// paragraphs the boundary step, `max(after, before)` and the
/// border). An inline drawing in the part composes on its own
/// line like a body figure (T19 law 5.2), with the measured part
/// divergence: an image-only line carries NO descent (HF-L4 -
/// the banner bottom sits on the anchor; the body law keeps the
/// pilcrow's 44, both measured on their own ground, the
/// divergence declared in the verbale). A field-carrying part
/// whose field reason is still standing renders nothing (the
/// parser's `Feature::Field` at the part location already carries
/// the reason); a part with no paragraphs is blank; a referenced
/// part missing from the package is the parser's documented gap.
/// DOCX-NEW causa 3a (law L-PTAB): the positional-tab line of a
/// header/footer part - one line segmented by the ptab chunks. The
/// pre text composes unbreakable from the line origin (anchored at
/// the +2 tw calibration of the emission law - the golden puts the
/// first segment at the margin plus 0.1 pt, like every plain
/// line); every post segment shapes unbreakable and anchors
/// box-relative: a `center` ptab centers the segment on the part
/// filo, a `right` ptab ends it at the filo's right edge. The ptab
/// itself renders nothing.
///
/// Declared lacunae (zero instances in the park census): a segment
/// wider than the filo overflows instead of breaking, a plain tab
/// mixed with a ptab mirrors to nothing, and `w:jc` does not shift
/// the pre (the anchored-span law of the legacy placement).
fn ptab_hf_line(
    walk: &Walk<'_>,
    chunks: &[Chunk<'_>],
    table: &mut FontTable,
) -> Result<(LineFlow, ComposedLine), EngineError> {
    // Split at the ptab chunks: the pre text, then one (ptab, post)
    // group per ptab - a post runs up to the next ptab.
    let mut pre: Vec<Chunk<'_>> = Vec::new();
    let mut groups: Vec<(docx_model::PtabAlignment, Vec<Chunk<'_>>)> = Vec::new();
    for chunk in chunks {
        if let Some(spec) = chunk.ptab {
            groups.push((spec.alignment, Vec::new()));
        } else if let Some((_, post)) = groups.last_mut() {
            post.push(chunk.clone());
        } else {
            pre.push(chunk.clone());
        }
    }
    // The line base: the pre as one unbreakable line, or the
    // pilcrow line when a ptab leads (the tab-path precedent).
    let (mut flow, mut composed) = if pre.is_empty() {
        walk.pilcrow(table)?
    } else {
        let (shape_runs, blank_blocked, no_break, line_runs, marks) = walk.runs(&pre, table)?;
        if shape_runs.is_empty() {
            walk.pilcrow(table)?
        } else {
            let shaped = walk.shape(&shape_runs, &blank_blocked, &no_break)?;
            let broken = shaped
                .break_lines(f64::INFINITY)
                .into_iter()
                .next()
                .ok_or_else(|| {
                    EngineError::Incoherent("the ptab pre produced no line".to_string())
                })?;
            walk.line(&shaped, &broken, &line_runs, &marks, None, table)?
        }
    };
    let mut metrics = flow.metrics;
    // The pre anchors at the line origin: the emission law's +2 tw
    // calibration. An empty pre (the pilcrow base) carries no
    // glyphs, so no anchor.
    if !composed.glyphs.is_empty() {
        composed.anchors.push(LineAnchor {
            glyph_index: 0,
            x_offset_tw: 2,
        });
    }
    let box_width_tw = walk.box_width_tw;
    for (alignment, post_chunks) in groups {
        let (shape_runs, blank_blocked, no_break, line_runs, marks) =
            walk.runs(&post_chunks, table)?;
        if shape_runs.is_empty() {
            continue;
        }
        let shaped = walk.shape(&shape_runs, &blank_blocked, &no_break)?;
        let broken = shaped
            .break_lines(f64::INFINITY)
            .into_iter()
            .next()
            .ok_or_else(|| EngineError::Incoherent("the ptab post produced no line".to_string()))?;
        let width_tw = round_twips(broken.width_pt);
        let x_offset_tw = if alignment == docx_model::PtabAlignment::Right {
            box_width_tw - width_tw
        } else {
            (box_width_tw - width_tw) / 2
        };
        let start = push_post(&mut composed, table, &shaped, &broken, &line_runs, &marks)?;
        composed.anchors.push(LineAnchor {
            glyph_index: start,
            x_offset_tw,
        });
        metrics = merge_metrics(metrics, broken.metrics);
    }
    flow.metrics = metrics;
    Ok((flow, composed))
}

/// One cell line of a part-table group (DOCX-NEW causa 3b stage B,
/// law L-HFTBL): the line on its own cell box (the grid cumsum plus
/// the resolved margins, shifted by the table's left offset -
/// text-left relative, like every part flow), at a baseline relative
/// to the table top.
struct HfTableEntry {
    flow: LineFlow,
    line: ComposedLine,
    baseline_rel_tw: i32,
}

/// The atomic table group of the part stack (law L-HFTBL): the whole
/// table is one stack unit - its reference is the table top, its
/// synthetic metrics carry ascent 0 (a preceding line steps to the
/// table top by its descent alone, the body's "fondo inchiostro +
/// after" opening law; a header anchors the table top at the anchor)
/// and descent = the table height (a following paragraph anchors at
/// the content bottom plus its ascent and before, the body's
/// "bottom + A + before" exit law; a footer bottom-anchors the
/// content bottom on the footer anchor).
struct HfTableGroup {
    rhythm: usize,
    metrics: LineMetrics,
    entries: Vec<HfTableEntry>,
    ink: HfTableInk,
}

/// The borders and fills of one part table (law L-HFTBLINK, R-33), drawn
/// from the page's left edge with the table top at zero.
struct HfTableInk(RenderTable);

impl HfTableInk {
    /// The same ink with the table's origin at `(left_tw, top_tw)`.
    fn at(self, left_tw: i32, top_tw: i32) -> RenderTable {
        let x = |at: Twips| Twips::new(at.get() + left_tw);
        let y = |at: Twips| Twips::new(at.get() + top_tw);
        let mut table = self.0;
        for fill in &mut table.fills {
            (fill.x0_tw, fill.x1_tw) = (x(fill.x0_tw), x(fill.x1_tw));
            (fill.y0_tw, fill.y1_tw) = (y(fill.y0_tw), y(fill.y1_tw));
        }
        for stroke in &mut table.horizontals {
            (stroke.x0_tw, stroke.x1_tw) = (x(stroke.x0_tw), x(stroke.x1_tw));
            stroke.top_tw = y(stroke.top_tw);
        }
        for stroke in &mut table.verticals {
            stroke.x_tw = x(stroke.x_tw);
            (stroke.y0_tw, stroke.y1_tw) = (y(stroke.y0_tw), y(stroke.y1_tw));
        }
        table
    }
}

/// One unit of the part stack (law L-HFTBL): an ordinary paragraph
/// line (boxed - the `ComposedLine` payload dwarfs the group), or a
/// whole table group.
enum StackUnit {
    Line(Box<(usize, LineFlow, ComposedLine)>),
    Table(HfTableGroup),
}

/// The effective vertical metrics of a part-table cell line (law
/// L-HFTBL): the declared duplication of the layout's
/// `effective_metrics` (the T12a/T28s box laws - `exact` and the
/// auto-below-single percent box replace the font parts). The parts
/// never read the box laws today (the part paragraphs use the raw
/// metrics, a declared gap); the CELL lines join through the body's
/// own composition, whose rhythm is the paginator's.
fn hf_effective_metrics(rule: &LineRule, line: &LineFlow) -> LineMetrics {
    match *rule {
        LineRule::Exact { twips } => {
            let ascent_tw = (twips as f64 * 0.8).round() as i32;
            LineMetrics {
                ascent_pt: ascent_tw as f64 / 20.0,
                ambient_ascent_pt: 0.0,
                descent_pt: (twips - ascent_tw) as f64 / 20.0,
                single_tw: line.metrics.single_tw,
                blank_single_tw: 0,
            }
        }
        LineRule::Auto { line: n } if n < 240 => {
            let (ascent_tw, descent_tw) = shaping::auto_box_tw(line.metrics.single_tw, n);
            LineMetrics {
                ascent_pt: ascent_tw as f64 / 20.0,
                ambient_ascent_pt: 0.0,
                descent_pt: descent_tw as f64 / 20.0,
                single_tw: line.metrics.single_tw,
                blank_single_tw: 0,
            }
        }
        _ => line.metrics,
    }
}

/// The vertical step between two consecutive lines of one part-table
/// cell (law L-HFTBL): the declared duplication of the layout's
/// `cell_step` - `line_advance_tw` within a cell paragraph, the R-04
/// section 4.1 errata boundary across two (the mirror the paginator
/// places the body's cell lines with).
fn hf_cell_step(
    cell: &ComposedTableCell,
    prev: (usize, usize),
    next: (usize, usize),
    next_eff: &LineMetrics,
) -> i32 {
    let prev_para = &cell.paragraphs[prev.0];
    let prev_line = &prev_para.flow_lines[prev.1];
    let prev_eff = hf_effective_metrics(&prev_para.line_rule, prev_line);
    if prev.0 == next.0 {
        line_advance_tw(&prev_eff, next_eff, &prev_para.line_rule)
    } else {
        let next_para = &cell.paragraphs[next.0];
        shaping::boundary_advance_tw(&prev_eff, next_eff, &prev_para.line_rule)
            + prev_para.spacing_after_tw.max(next_para.spacing_before_tw)
            + border_bottom_tw(prev_para.border_bottom.as_ref())
    }
}

/// Flattens one composed part table into the group entries (law
/// L-HFTBL): the rows place with the paginator's own arithmetic at
/// an unlimited bottom - the row content top below the top band and
/// the aggregated top margin, the cell lines at the cell rhythm (the
/// first paragraph's `before` at the content top, the L-CELL-AFTER
/// trailing after of every completed cell), the declared `w:trHeight`
/// box (atLeast `bt + max(stack, H) + margins`, exact `H`), the
/// `w:vAlign` shift on the completed row's content box. Returns the
/// entries and the table's content height (the exit descent). A
/// nested table inside a part-table cell is outside the stage B
/// perimeter (zero instances in the campaign census, declared
/// lacuna): it keeps an honest typed reason at the part name and
/// places no line.
fn flatten_hf_table(
    composed: &ComposedTable,
    fallback_reasons: &mut Vec<FallbackReason>,
    name: &str,
) -> (Vec<HfTableEntry>, i32, HfTableInk) {
    let mut entries: Vec<HfTableEntry> = Vec::new();
    let mut rows: Vec<layout::PageTableRow> = Vec::new();
    // L-BTLR-BOX is measured in the body only: here the text of a
    // rotated cell stays horizontal, and says so.
    let mut upright = composed.clone();
    for cell in upright.rows.iter_mut().flat_map(|row| &mut row.cells) {
        if let Some(text) = cell.upward.take() {
            cell.blocks = (0..text.paragraphs.len())
                .map(CellBlock::Paragraph)
                .collect();
            cell.paragraphs = text.paragraphs;
            let feature = Feature::Other("rotated cell text in header/footer".to_string());
            push_reason_once(fallback_reasons, feature, name);
        }
    }
    let composed = &upright;
    // The running content bottom, table-top relative.
    let mut b = 0i32;
    for row in &composed.rows {
        let bt = row.border_top_tw;
        let content_top = b + bt + row.margin_top_tw;
        // The per-cell placements: (baseline, paragraph, line).
        let mut cell_lines: Vec<Vec<(i32, usize, usize)>> = Vec::new();
        for cell in &row.cells {
            let mut baselines: Vec<(i32, usize, usize)> = Vec::new();
            let block_list: Vec<CellBlock> = if cell.blocks.is_empty() {
                (0..cell.paragraphs.len())
                    .map(CellBlock::Paragraph)
                    .collect()
            } else {
                cell.blocks.clone()
            };
            // The anchor state of this cell: the (paragraph, line,
            // baseline) of the last placed line, `None` before the
            // first (the content-top anchor).
            let mut prev: Option<(usize, usize, i32)> = None;
            for (cb, block) in block_list.iter().enumerate() {
                match block {
                    CellBlock::Paragraph(pp) => {
                        let para = &cell.paragraphs[*pp];
                        for (cl, line) in para.flow_lines.iter().enumerate() {
                            let eff = hf_effective_metrics(&para.line_rule, line);
                            let baseline = match prev {
                                // The L-BEFORE law: the cell's first
                                // paragraph carries its `w:spacing
                                // w:before` at the content top; a
                                // resumed block re-anchors bare.
                                None => {
                                    let before = if cb == 0 && cl == 0 {
                                        para.spacing_before_tw.max(0)
                                    } else {
                                        0
                                    };
                                    content_top + before + ascent_tw(&eff)
                                }
                                Some((pp2, pl2, pb)) => {
                                    pb + hf_cell_step(cell, (pp2, pl2), (*pp, cl), &eff)
                                }
                            };
                            baselines.push((baseline, *pp, cl));
                            prev = Some((*pp, cl, baseline));
                        }
                    }
                    CellBlock::Table(_) => {
                        // The stage B perimeter (census-zero).
                        push_reason_once(
                            fallback_reasons,
                            Feature::Other("nested table in header/footer".to_string()),
                            name,
                        );
                    }
                }
            }
            cell_lines.push(baselines);
        }
        // The row content bottom: the deepest line bottom, every
        // COMPLETED cell carrying its last paragraph's trailing
        // after (the L-CELL-AFTER law).
        let mut content_bottom = content_top - bt;
        for (ci, baselines) in cell_lines.iter().enumerate() {
            if let Some((baseline, pp, cl)) = baselines.last() {
                let para = &row.cells[ci].paragraphs[*pp];
                let line = &para.flow_lines[*cl];
                let eff = hf_effective_metrics(&para.line_rule, line);
                content_bottom =
                    content_bottom.max(*baseline + descent_tw(&eff) + para.spacing_after_tw.max(0));
            }
        }
        // The declared row box (T28c laws L1-L3 + L-EMPTYROW-H): the
        // atLeast floor reads the row's OWN top filetto (a `nil`
        // own top drops out - the L3-066 pitch law), exact pins the
        // whole row.
        let declared_box = row.tr_height.and_then(|tr| match tr.rule {
            docx_model::HeightRule::Auto => None,
            docx_model::HeightRule::Exact => Some(tr.val.get()),
            docx_model::HeightRule::AtLeast => {
                // The own top belongs to the floor; the text hangs from
                // the border it really has above (`sonda447.py`).
                let floor = row.own_border_top_tw + row.margin_top_tw + tr.val.get();
                Some(floor.max(content_bottom - b) + row.margin_bottom_tw)
            }
        });
        let row_bottom = match declared_box {
            Some(box_h) => b + box_h,
            None => content_bottom + row.margin_bottom_tw,
        };
        // The vAlign box (T28f laws VF1-VF3; L-HFTBL-2, the taratura
        // probe v1/v3): the cells' LINE STACKS only - the trailing
        // after (L-CELL-AFTER) and the line-rule extra extend the
        // ROW BOTTOM, they never enter the centering arithmetic.
        // The golden master keeps every baseline fixed when the
        // after moves the box bottom by its full height, and the
        // shorter cell bottom-aligns to the tallest cell's LINE
        // bottom. A declared box keeps the body law (the declared
        // area without the filetto and the margins, probe4).
        let mut stack_only_bottom = content_top;
        for (ci, baselines) in cell_lines.iter().enumerate() {
            if let Some((baseline, pp, cl)) = baselines.last() {
                let para = &row.cells[ci].paragraphs[*pp];
                let line = &para.flow_lines[*cl];
                let eff = hf_effective_metrics(&para.line_rule, line);
                stack_only_bottom = stack_only_bottom.max(*baseline + descent_tw(&eff));
            }
        }
        let centering_box = match declared_box {
            Some(box_h) => b + box_h - content_top - row.margin_bottom_tw,
            None => stack_only_bottom - content_top,
        };
        for (ci, cell) in row.cells.iter().enumerate() {
            if cell.v_align == docx_model::VAlign::Top {
                continue;
            }
            if cell
                .blocks
                .iter()
                .any(|block| matches!(block, CellBlock::Table(_)))
            {
                continue;
            }
            let mut stack_bottom: Option<i32> = None;
            for (baseline, pp, cl) in &cell_lines[ci] {
                let para = &cell.paragraphs[*pp];
                let line = &para.flow_lines[*cl];
                let eff = hf_effective_metrics(&para.line_rule, line);
                stack_bottom = stack_bottom.max(Some(*baseline + descent_tw(&eff)));
            }
            let Some(bottom) = stack_bottom else {
                continue;
            };
            let stack = bottom - content_top;
            if stack >= centering_box {
                continue;
            }
            let offset = if cell.v_align == docx_model::VAlign::Bottom {
                centering_box - stack
            } else {
                (centering_box - stack) / 2
            };
            for (baseline, _, _) in cell_lines[ci].iter_mut() {
                *baseline += offset;
            }
        }
        // The entries: each cell line on its own box, at its own
        // baseline, in row/cell order.
        for (ci, baselines) in cell_lines.into_iter().enumerate() {
            for (baseline, pp, cl) in baselines {
                let mut flow = row.cells[ci].paragraphs[pp].flow_lines[cl].clone();
                flow.box_left_tw += composed.left_offset_tw;
                entries.push(HfTableEntry {
                    flow,
                    line: row.cells[ci].paragraphs[pp].lines[cl].clone(),
                    baseline_rel_tw: baseline,
                });
            }
        }
        rows.push(layout::PageTableRow {
            row: rows.len(),
            top_tw: b,
            height_tw: row_bottom - b,
            lines: Vec::new(),
            split: false,
            continuation: false,
        });
        b = row_bottom;
    }
    let fragment = PageTable {
        table: 0,
        left_tw: composed.left_offset_tw,
        rows,
        clip_right_tw: None,
    };
    let ink = HfTableInk(render_table(&fragment, composed));
    // L-HFTBOTTOM (R-33): the pen of the last border takes room too.
    let pen_tw = composed.rows.last().map_or(0, |row| row.border_bottom_tw);
    (entries, b + pen_tw, ink)
}

/// The output of one part composition (DOCX-NEW causa 3c): the
/// placed lines, the anchored images and the part textboxes.
type HfPartOutput = (
    Vec<HfLine>,
    Vec<HfFloatingImage>,
    Vec<HfPartTextbox>,
    Vec<HfFreeform>,
);

#[allow(clippy::too_many_arguments)]
// the composition consumes the
// walk services one by one (document, styles, store, shaper, table,
// reasons, package, images): bundling them would hide that only the
// table and the image table mutate.
fn compose_hf_lines(
    kind: HfKind,
    part_name: Option<&str>,
    section_index: usize,
    section: &Section,
    document: &Document,
    styles: &Styles,
    store: &FontStore,
    shaper: &Shaper,
    table: &mut FontTable,
    fallback_reasons: &mut Vec<FallbackReason>,
    values: Option<&FieldValues>,
    package: &Package,
    images: &mut ImageTable,
) -> Result<HfPartOutput, EngineError> {
    let Some(name) = part_name else {
        return Ok((Vec::new(), Vec::new(), Vec::new(), Vec::new()));
    };
    let Some(part) = document.header_footer_parts.get(name) else {
        return Ok((Vec::new(), Vec::new(), Vec::new(), Vec::new()));
    };
    // T20b perimeter: a field in the part keeps it unrendered - the
    // parser already reported `Feature::Field` at this location, so
    // com-09/tec-09 keep their measured shape.
    if document
        .unsupported_features()
        .iter()
        .any(|found| matches!(found.feature, Feature::Field) && found.location == name)
    {
        return Ok((Vec::new(), Vec::new(), Vec::new(), Vec::new()));
    }
    // T21a: a fn/en reference inside a header/footer part renders
    // nothing and says so - but the rest of the lines still compose
    // (the reference is one silent chunk). `push_reason_once`: a
    // per-page part composes many times, the reason stays one line.
    let notes = part_notes(part);
    if notes.footnote {
        push_reason_once(fallback_reasons, Feature::Footnote, name);
    }
    if notes.endnote {
        push_reason_once(fallback_reasons, Feature::Endnote, name);
    }
    // T27a: a math zone inside the part - the honest `Feature::Math`
    // reasons at the part name, once per name (`push_reason_once`:
    // a per-page part composes many times, the reason stays one
    // line).
    for math_name in part_math(part) {
        push_reason_once(fallback_reasons, Feature::Math(math_name), name);
    }
    let page = &section.page;
    // The R-04 boundary terms of one part paragraph: its line rule
    // and its spacing (the border belongs to the departing one).
    struct ParaRhythm {
        rule: LineRule,
        after_tw: i32,
        before_tw: i32,
        border: Option<BorderBottom>,
        border_top: Option<BorderBottom>,
        /// L-PARTFRAME: the paragraph's `w:framePr` when it leaves the
        /// flow of the part; its lines then take no stack line.
        frame: Option<docx_model::FrameProps>,
        /// L-PARTEXTRA (R-33): the standard line a multiple spacing adds
        /// to below the last line.
        lead_single_tw: i32,
        /// G3 (law L-LN3-bis): whether this paragraph's lines join
        /// the hf numbering (the pStyle discriminant, computed
        /// once here where the styles closure is at hand).
        numbered: bool,
    }
    /// The room of the paragraph borders above and below each unit of a
    /// header/footer stack (law L-HFRULE, R-33): the first line of a paragraph
    /// carries its top border, the last one its bottom border. Equal borders
    /// of adjacent paragraphs join, and only the outer ones stay.
    fn border_rooms(stack: &[StackUnit], rhythms: &[ParaRhythm]) -> (Vec<i32>, Vec<i32>) {
        let rhythm_of = |unit: Option<&StackUnit>| match unit {
            Some(StackUnit::Line(inner)) => Some(inner.0),
            _ => None,
        };
        let joined = |one: Option<usize>, other: Option<usize>| match (one, other) {
            (Some(one), Some(other)) => {
                rhythms[one].border_top == rhythms[other].border_top
                    && rhythms[one].border == rhythms[other].border
            }
            _ => false,
        };
        let mut leads = vec![0; stack.len()];
        let mut trails = vec![0; stack.len()];
        for (j, unit) in stack.iter().enumerate() {
            let own = rhythm_of(Some(unit));
            let Some(rhythm) = own else { continue };
            let before = j.checked_sub(1).and_then(|k| rhythm_of(stack.get(k)));
            let after = rhythm_of(stack.get(j + 1));
            if !joined(before, own) {
                leads[j] = border_bottom_tw(rhythms[rhythm].border_top.as_ref());
            }
            if !joined(own, after) {
                trails[j] = border_bottom_tw(rhythms[rhythm].border.as_ref());
            }
        }
        (leads, trails)
    }

    let mut rhythms: Vec<ParaRhythm> = Vec::new();
    // The lines of the whole part, in document order, with the
    // paragraph each belongs to. A part table joins as one atomic
    // group (law L-HFTBL).
    let mut stack: Vec<StackUnit> = Vec::new();
    // T28x-g: the anchored (wrapNone) images collected during the
    // walk, one (rhythm, image, v-offset) per anchor - the y resolves
    // after the stack placement knows every paragraph's top.
    let mut floats_pending: Vec<(usize, HfFloatingImage, i32)> = Vec::new();
    // G3 (law L-HF-PAGEREL): the page-relative V anchors - the y is
    // final at collection (the absolute page-top coordinate), no
    // rhythm resolution.
    let mut floats_page: Vec<HfFloatingImage> = Vec::new();
    // DOCX-NEW causa 3c (law L-HFTXBX): the VML textboxes collected
    // during the walk, one (rhythm, box, v-offset) per anchor - the y
    // resolves on the anchor paragraph's top like the floats'.
    let mut textboxes_pending: Vec<(usize, HfPartTextbox, i32)> = Vec::new();
    // L-FOOTER-TXBX (DOCX-NEW): a textbox whose vertical origin is the
    // page (`relativeFrom="page"`) is final at the walk - the top is
    // the absolute page coordinate, the paragraph rhythm never moves it
    // (the floats' L-HF-PAGEREL law, the textbox twin).
    let mut textboxes_page: Vec<HfPartTextbox> = Vec::new();
    // G3 (lotto 30, law L-VMFREEFORM): the painted freeforms
    // collected during the walk - the page-relative ones are final
    // here, the paragraph-relative header ones wait for the rhythm
    // (the floats' pattern).
    let mut freeforms_page: Vec<HfFreeform> = Vec::new();
    let mut freeforms_pending: Vec<(usize, HfFreeform, i32)> = Vec::new();
    // DOCX-NEW causa 16 (law L-PARTTBLFLOAT): the floating part
    // tables composed OUT of the stack, waiting for their anchor
    // paragraph - `(entries, tblpY)` pairs; the y resolves on the
    // anchor's line top after the stack placement (the floats'
    // pattern). A part with no paragraph after the table drops the
    // float (probe v4: LO renders nothing without an anchor).
    let mut float_tables_pending: Vec<(Vec<HfTableEntry>, HfTableInk, i32)> = Vec::new();
    let mut float_tables: Vec<(usize, Vec<HfTableEntry>, HfTableInk, i32)> = Vec::new();
    // DOCX-NEW causa 3b stage A: the part composes from the blocks
    // view (paragraphs and tables in document order). A table keeps
    // an honest typed reason until stage B composes it - more
    // specific than the parser's old generic `Other(w:tbl)`, so the
    // fallback census names the channel.
    let block_frames = crate::part_frame::frames(&part.blocks, styles);
    for (block, block_frame) in part.blocks.iter().zip(block_frames) {
        // Each paragraph composes on the section's column box - the
        // same walk the cell composition follows (the cell twin of
        // the body rhythm): the style chain resolves, tabs mirror
        // as spaces, no numbering markers, no first-line box.
        let paragraph = match block {
            docx_model::Block::Paragraph(paragraph) => paragraph,
            // DOCX-NEW causa 3b stage B (law L-HFTBL): the part
            // table composes with the body's own machine - the
            // local table vector keeps it out of the document flow
            // (the parts place through the hf anchors, never the
            // paginator). A gridless table composes nothing: the
            // parser's honest `Feature::Table` at the part name
            // already covers the shape.
            docx_model::Block::Table(docx_table) => {
                let mut part_tables: Vec<ComposedTable> = Vec::new();
                // T31c mirror: the math the cell composition could
                // not resolve keeps its honest reason at the part
                // name, once per name.
                let mut cell_math: Vec<String> = Vec::new();
                // T31o mirror: the cell-image services - the
                // interning joins the WALK's XObject table (the
                // same table the part paragraphs intern into), the
                // rejections surface at the part name.
                let mut cell_images = CellImages {
                    package,
                    table: &mut *images,
                    reasons: Vec::new(),
                    location: name.to_string(),
                };
                // T28n law W2: the pct base is the section's text
                // column (the full filo).
                let (filo_tw, _) = filo(section);
                let page_right_rel = page.width.get() - page.margins.left.get();
                // L-CELLMARK: the part's own numbering services - a
                // fresh counter map (the part sequences are
                // independent of the body's, declared unmeasured)
                // and the honest reasons at the part name.
                let mut part_counters: HashMap<u32, BTreeMap<u32, u32>> = HashMap::new();
                let mut part_resets: std::collections::HashSet<u32> =
                    std::collections::HashSet::new();
                let mut part_numbering = CellNumbering {
                    counters: &mut part_counters,
                    fired_resets: &mut part_resets,
                    reasons: Vec::new(),
                    location: name.to_string(),
                    default_tab_stop: document.default_tab_stop,
                    html_space: HtmlSpace::of(document),
                };
                let index = compose_table(
                    docx_table,
                    section_index,
                    styles,
                    store,
                    shaper,
                    table,
                    None,
                    page_right_rel,
                    None,
                    Some(filo_tw),
                    // L-TBLJC: the parts are single-column by
                    // construction - their alignment box is the
                    // filo itself.
                    Some(filo_tw),
                    values.copied(),
                    // L-NOTETBL: the part tables never place note
                    // references (the parts' own declared lacuna).
                    None,
                    // G3 (L-TBLIND-UNIFIED): the same document mode
                    // gates the part tables' border law.
                    document.compatibility_mode.is_none_or(|mode| mode <= 14),
                    // L-NBSPGLUE (re-diagnosis): and the same mode
                    // gates the cell paragraphs' tail machine.
                    document.compatibility_mode.is_none_or(|mode| mode >= 15),
                    // L-CELL-COMPRESS (T31x): the part tables read the
                    // same explicit gate for the cell budget.
                    document.compatibility_mode.is_some_and(|mode| mode >= 15),
                    &mut part_tables,
                    &mut cell_math,
                    &mut cell_images,
                    &mut part_numbering,
                )?;
                for reason in std::mem::take(&mut part_numbering.reasons) {
                    push_reason_once(fallback_reasons, reason.feature, &reason.location);
                }
                if let Some(index) = index {
                    for math_name in cell_math {
                        push_reason_once(fallback_reasons, Feature::Math(math_name), name);
                    }
                    fallback_reasons.append(&mut cell_images.reasons);
                    // DOCX-NEW causa 16 (law L-PARTTBLFLOAT): a
                    // `w:tblpPr` table (`vertAnchor="text"`, no
                    // `w:horzAnchor`) ESCAPES the part stack - it
                    // composes on the body's machine but places on
                    // the anchor paragraph's line top (probe v7/v11),
                    // never joining the stack (the paragraph
                    // bottom-anchors alone, the c15 law). The X law
                    // (probes v13/v5/v6): the border at the anchor
                    // text left - here the filo, the part threads -
                    // minus the FIRST cell margin plus `tblpX` - the
                    // float's CONTENT realigns with the anchor
                    // paragraph's text, a declared `tblInd` is inert.
                    let part_float =
                        docx_table.props.floating.as_ref().filter(|props| {
                            props.horz_anchor == docx_model::HorzAnchor::AnchorText
                        });
                    if let Some(props) = part_float {
                        let first_left = docx_table
                            .rows
                            .first()
                            .and_then(|row| row.cells.first())
                            .and_then(|cell| cell.cell_margins.left)
                            .unwrap_or(part_tables[index].resolution.cell_margins.left)
                            .get();
                        let tblp_x = props.tblp_x.map(|tw| tw.get()).unwrap_or(0);
                        let part_table = &mut part_tables[index];
                        let half_tw =
                            half_first_border_tw(docx_table, &part_table.resolution.borders.left);
                        part_table.left_offset_tw = tblp_x - first_left - half_tw;
                        let (entries, _, ink) =
                            flatten_hf_table(&part_tables[index], fallback_reasons, name);
                        float_tables_pending.push((entries, ink, props.tblp_y.get()));
                        continue;
                    }
                    let (entries, height_tw, ink) =
                        flatten_hf_table(&part_tables[index], fallback_reasons, name);
                    let rhythm_index = rhythms.len();
                    rhythms.push(ParaRhythm {
                        // The exit boundary reads no extra - the
                        // body's own "bottom + A + before" table law.
                        rule: LineRule::Exact { twips: 0 },
                        after_tw: 0,
                        before_tw: 0,
                        border: None,
                        border_top: None,
                        frame: None,
                        lead_single_tw: 0,
                        // A table group's cell lines stay out of the
                        // hf numbering (an unmeasured shape, zero
                        // instances in the park).
                        numbered: false,
                    });
                    stack.push(StackUnit::Table(HfTableGroup {
                        rhythm: rhythm_index,
                        // The synthetic group metrics: ascent 0 (a
                        // preceding line steps to the table top by
                        // its descent alone; a header anchors the
                        // table top at the anchor) and descent = the
                        // table's content height.
                        metrics: LineMetrics {
                            ascent_pt: 0.0,
                            ambient_ascent_pt: 0.0,
                            descent_pt: f64::from(height_tw) / 20.0,
                            single_tw: 0,
                            blank_single_tw: 0,
                        },
                        entries,
                        ink,
                    }));
                }
                continue;
            }
            // The enum is non-exhaustive (I-02 style): a future
            // block carries no part line by construction.
            _ => continue,
        };
        let resolved = styles.resolve_paragraph(paragraph);
        // G3 (law L-LN3-bis, `TMP\g3\lnnum\verbale.md` §5): this
        // paragraph's lines join the hf numbering unless its pStyle
        // names a DEFINED style of styleId `Footer`/`Header` (the
        // built-in pair LibreOffice excludes; dangling is
        // conservatively out, zero instances).
        let numbered = hf_paragraph_numbers(paragraph.style_id.as_deref(), styles);
        // T22a: the header/footer threads wrap at the full filo.
        let (filo_tw, filo_pt) = match block_frame.as_ref().and_then(|frame| frame.width) {
            Some(width) if width.get() > 0 => (width.get(), width.to_points()),
            _ => filo(section),
        };
        let thread = thread(&resolved, filo_tw, filo_pt);
        // G3 (batch 13, law L-HFTAB): the part's tab vocabulary - the
        // STYLE CHAIN resolves (the Footer/Header pairs declare
        // center+right, the L-STYLETABS cascade merges the direct
        // stops with `clear`), and a tab past the last declared stop
        // reads the DEFAULT grid (`defaultTabStop`, LibreOffice's
        // 709 tw fallback - the u03/u04/u09 probes and the L4-081
        // golden: center, right, then six 720 steps). The T30e
        // mirror: a paragraph that declares no stop at all reads the
        // grid as LEFT stops (u05/u06: one tab = the step, two =
        // twice the step).
        let right_stops: Vec<TabStop> = resolved
            .tabs
            .iter()
            .filter(|stop| stop.alignment == TabAlignment::Right)
            .copied()
            .collect();
        let mut left_stops: Vec<TabStop> = resolved
            .tabs
            .iter()
            .filter(|stop| stop.alignment == TabAlignment::Left)
            .copied()
            .collect();
        let center_stops: Vec<TabStop> = resolved
            .tabs
            .iter()
            .filter(|stop| stop.alignment == TabAlignment::Center)
            .copied()
            .collect();
        let has_tabs = paragraph.runs.iter().any(|run| {
            run.content
                .iter()
                .any(|content| matches!(content, RunContent::Tab))
        });
        let grid_tw =
            has_tabs.then(|| document.default_tab_stop.filter(|v| *v > 0).unwrap_or(709) as i32);
        if has_tabs && resolved.tabs.is_empty() {
            let step = grid_tw.expect("has_tabs computes the grid step");
            left_stops.extend(
                (1..)
                    .map(|k| k * step)
                    .take_while(|pos| *pos <= filo_tw + step)
                    .map(|pos| TabStop {
                        position: Twips::new(pos),
                        alignment: TabAlignment::Left,
                        leader: None,
                    }),
            );
        }
        let rhythm_index = rhythms.len();
        rhythms.push(ParaRhythm {
            rule: line_rule(resolved.line_spacing),
            after_tw: resolved.spacing_after.map(|tw| tw.get()).unwrap_or(0),
            before_tw: resolved.spacing_before.map(|tw| tw.get()).unwrap_or(0),
            border: drawn_rule(&resolved.border_bottom),
            border_top: drawn_rule(&resolved.border_top),
            frame: block_frame,
            lead_single_tw: part_lead_single_tw(styles, paragraph),
            numbered,
        });
        // DOCX-NEW causa 16 (law L-PARTTBLFLOAT): this paragraph is
        // the ANCHOR of every float table declared before it - the
        // pending pairs bind to its rhythm, the resolution reads the
        // line top below.
        for (entries, ink, tblp_y) in float_tables_pending.drain(..) {
            float_tables.push((rhythm_index, entries, ink, tblp_y));
        }
        // G3 (lotto 30, law L-VMFREEFORM): the part's painted
        // freeforms collect here (before the segment walk's empty
        // early return - a freeform-only paragraph still composes
        // its pilcrow below, the v:line precedent). The placement
        // laws mirror the anchored images' (T28x-g/L-HF-PAGEREL):
        // H page is absolute, H margin/column the header's left
        // margin, V page is absolute, V paragraph the header's
        // rhythm - every other combination keeps the honest
        // `v:shape` reason at the part name (declared lacuna, the
        // floats' boundary twin).
        let mut part_freeforms: Vec<docx_model::VmlFreeform> = Vec::new();
        collect_part_freeforms(paragraph, &mut part_freeforms);
        for freeform in part_freeforms {
            let mut normalized = normalize_freeform(&freeform, 0, section_index, 0);
            let mut margin_seat = None;
            if normalized.position.v_relative == docx_model::TextboxRelative::Margin {
                margin_seat = match normalized.position.v_align.as_deref() {
                    Some("center") => Some(1),
                    Some("bottom") => Some(2),
                    _ => Some(0),
                };
                crate::box_align::settle_in_part(&mut normalized.position, page);
            }
            let behind_text = normalized.position.z_index < 0;
            let h_base = match normalized.position.h_relative {
                docx_model::TextboxRelative::Page => Some(0),
                docx_model::TextboxRelative::Margin | docx_model::TextboxRelative::Text
                    if kind == HfKind::Header =>
                {
                    Some(page.margins.left.get())
                }
                _ => None,
            };
            let v_page = matches!(
                normalized.position.v_relative,
                docx_model::TextboxRelative::Page
            );
            let v_paragraph = kind == HfKind::Header
                && matches!(
                    normalized.position.v_relative,
                    docx_model::TextboxRelative::Text | docx_model::TextboxRelative::Line
                );
            let shape = HfFreeform {
                x_tw: 0,
                y_tw: 0,
                width_tw: normalized.position.width_tw,
                height_tw: normalized.position.height_tw,
                subpaths: normalized.subpaths,
                subpaths_closed: normalized.subpaths_closed,
                fill: normalized.fill,
                stroke: normalized.stroke,
                stroke_width_tw: normalized.stroke_width_tw,
                behind_text,
                variant: HfSlotVariant::Default,
                margin_seat,
            };
            match (h_base, v_page, v_paragraph) {
                (Some(base), true, _) => {
                    freeforms_page.push(HfFreeform {
                        x_tw: base + normalized.position.left_tw,
                        y_tw: normalized.position.top_tw,
                        ..shape
                    });
                }
                (Some(base), false, true) => {
                    freeforms_pending.push((
                        rhythm_index,
                        HfFreeform {
                            x_tw: base + normalized.position.left_tw,
                            ..shape
                        },
                        normalized.position.top_tw,
                    ));
                }
                _ => {
                    push_reason_once(
                        fallback_reasons,
                        Feature::Other("v:shape in header/footer".to_string()),
                        name,
                    );
                }
            }
        }
        let walk = Walk {
            paragraph,
            styles,
            shaper,
            store,
            alignment: resolved.alignment.unwrap_or_default(),
            box_left_tw: thread.left_tw,
            box_width_tw: thread.width_tw,
            width_pt: thread.width_pt,
            // L-SQUEEZEALL (R-03): the budget of the body.
            justify_compression: document.compatibility_mode.is_some_and(|mode| mode >= 15)
                && resolved.alignment == Some(Alignment::Justify),
            cond_run: Default::default(),
            dark_cell: false,
            in_cell: false,
            // L-NBSPGLUE (re-diagnosis): the part's paragraphs share
            // the document's compatibility-mode gate.
            glue_modern: document.compatibility_mode.is_none_or(|mode| mode >= 15),
            italic_room: document.compatibility_mode.is_some_and(|mode| mode >= 15),
        };

        // T27b: a math zone in a part does not compose (the T27a
        // perimeter holds - the part-level `Feature::Math` reason
        // already says so, zero instances in the corpus); the
        // zone-free view keeps the T27a pilcrow when nothing
        // remains.
        let segment_list = segments_with(paragraph, values, None, false, false);
        let kept = segments_without_math(&segment_list);
        // L-NBSPGLUE (re-diagnosis): the part's flow ends on a plain
        // text segment of the `kept` view (a zone drops out with its
        // honest reason - declared lacuna, zero instances in the
        // parts).
        let glue_final = kept
            .last()
            .is_some_and(|segment| !segment.chunks.is_empty());
        if kept.is_empty() {
            let (flow, placed) = walk.pilcrow(table)?;
            stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
            continue;
        }
        if has_tabs && paragraph.runs.iter().all(images_follow_the_tabs) {
            let listed = segments_with(paragraph, values, None, true, false);
            let stops = PartStops {
                declared: &resolved.tabs,
                grid_tw: grid_tw.unwrap_or(709),
                box_left_tw: thread.left_tw,
                wraps: document.compatibility_mode.is_some_and(|mode| mode >= 15),
            };
            let lines = part_tab_images(
                &walk,
                &listed,
                &stops,
                resolved.line_spacing,
                table,
                &mut |image| images.intern(package, image, name, fallback_reasons),
            )?;
            if !lines.is_empty() {
                for (flow, line) in lines {
                    stack.push(StackUnit::Line(Box::new((rhythm_index, flow, line))));
                }
                continue;
            }
        }
        if mixes_images_and_text(&kept) {
            let lines = part_image_rows(
                &walk,
                &kept,
                resolved.line_spacing,
                glue_final,
                table,
                &mut |image| images.intern(package, image, name, fallback_reasons),
            )?;
            for (flow, line) in lines {
                stack.push(StackUnit::Line(Box::new((rhythm_index, flow, line))));
            }
            continue;
        }
        // L-HFANCHORLINE (R-33): the mark's line of an anchor-only paragraph
        // comes once, and never beside an inline picture's own.
        let lineless = |number: usize| {
            let mut pictures = kept
                .iter()
                .enumerate()
                .filter_map(|(at, segment)| Some((at, segment.image.as_ref()?)));
            pictures.all(|(at, picture)| at >= number && !matches!(picture.wrap, WrapKind::Inline))
        };
        let mut image_group_done = 0usize;
        for (number, segment) in kept.iter().enumerate() {
            if number < image_group_done {
                continue;
            }
            // T28d (law HF-L4): an INLINE drawing composes on its
            // own line, like a body figure (T19 law 5.2). An
            // anchored or textbox wrap inside a part keeps the
            // honest pre-T28d shape - zero instances, declared
            // lacuna. T28x-g narrows the anchored half: a wrapNone
            // anchor in a HEADER part with the measured origins (H
            // margin, V paragraph) places as a page-absolute
            // floating image - everything else keeps the reason.
            if let Some(image_ref) = &segment.image {
                // DOCX-NEW causa 3c (law L-HFTXBX): a VML textbox
                // anchored in a part paragraph composes with the
                // body's own box law (`compose_textbox` verbatim -
                // the insets, the wrap width, the first baseline at
                // the top inset) and places page-absolute on every
                // page of the section: H is the page left margin
                // plus the VML margin-left, V the anchor paragraph's
                // top plus the VML margin-top (the rhythm_top below
                // resolves it after the stack placement - the
                // floats' pattern). The textbox consumes no line; a
                // paragraph whose only segment is the anchor keeps
                // its pilcrow (the body law).
                if let WrapKind::Textbox(textbox) = &image_ref.wrap {
                    let (mut lines, needed_tw) = compose_textbox(
                        textbox,
                        section_index,
                        styles,
                        shaper,
                        store,
                        table,
                        package,
                        images,
                        fallback_reasons,
                        // G3 (law L-TBLIND-UNIFIED): the part's
                        // textbox tables follow the document's gate.
                        document.compatibility_mode.is_none_or(|mode| mode <= 14),
                        // L-NBSPGLUE (re-diagnosis): the box
                        // paragraphs' tails follow it too.
                        document.compatibility_mode.is_none_or(|mode| mode >= 15),
                        // L-CELL-COMPRESS (T31x): the explicit gate.
                        document.compatibility_mode.is_some_and(|mode| mode >= 15),
                        document.default_tab_stop,
                        values,
                        page.width.get() - page.margins.left.get() - page.margins.right.get(),
                    )?;
                    crate::box_align::clear_edge(textbox, true, &mut lines);
                    let mut position = textbox.position.clone();
                    crate::box_align::grow(&mut position, needed_tw, holds_only_text(textbox));
                    crate::box_align::settle_in_part(&mut position, page);
                    let page_textbox = position.v_relative == docx_model::TextboxRelative::Page;
                    let part_textbox = HfPartTextbox {
                        x_tw: position.left_tw,
                        y_tw: if page_textbox { position.top_tw } else { 0 },
                        width_tw: position.width_tw,
                        height_tw: position.height_tw,
                        fill: textbox.fill,
                        stroke: textbox.stroke,
                        stroke_width_tw: textbox.stroke_width_tw,
                        corner_radius_tw: corner_radius_tw(&textbox.position),
                        inset_left_tw: textbox.position.inset_left_tw,
                        inset_right_tw: textbox.position.inset_right_tw,
                        lines,
                        variant: HfSlotVariant::Default,
                        page: None,
                    };
                    if page_textbox {
                        textboxes_page.push(part_textbox);
                    } else {
                        textboxes_pending.push((
                            rhythm_index,
                            part_textbox,
                            textbox.position.top_tw,
                        ));
                    }
                    // G3 (lotto 30, law HF-FOOTER-IMG companion):
                    // the sdt-edge marker chunks are flow-transparent
                    // - a paragraph whose only chunks are shell edges
                    // still counts as anchor-only (the pilcrow keeps
                    // the paragraph alive).
                    let only_anchor = kept.iter().all(|segment| {
                        segment.chunks.is_empty()
                            || segment.chunks.iter().all(|chunk| chunk.sdt_edge.is_some())
                    });
                    if only_anchor && lineless(number) {
                        let (flow, placed) = walk.pilcrow(table)?;
                        stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
                    }
                    continue;
                }
                if let WrapKind::Floating(position) = &image_ref.wrap {
                    // The measured laws, one per axis. H: the left
                    // margin plus the offset (align left reads as
                    // zero) - DOCX-NEW causa 5 (law L-HFANCHOR
                    // extension, measured on the L0-01 golden at
                    // the tenth: H = filo 1134 + 460 = 79.7 pt): a
                    // `relativeFrom="column"` H reads the same -
                    // the part's text column is the page left
                    // margin (single-column approximation; the
                    // L0-01 probe). G3 (law L-HF-PAGEREL): a
                    // `relativeFrom="page"` H places at the
                    // absolute page coordinate, in a header AND a
                    // footer (L5-227: H page/6336030 -> x0
                    // 498,9 pt). G3 (lotto 30, law HF-FOOTER-IMG):
                    // the margin/column base and the paragraph V
                    // extend to the FOOTER parts - the L4-118
                    // golden measures the footer twin (H column
                    // + 374.9 -> 445.8 exact at the tenth; V
                    // paragraph - 0.45 -> the image top at the
                    // anchor paragraph's first-line box top of the
                    // BOTTOM-ANCHORED stack, image top 788.55 pt
                    // top-down = the rhythm top) and the L5-202
                    // banner seals both (H page + 1.05 pt absolute,
                    // V paragraph - 18.275 -> 712.85 = rhythm top
                    // - 18.275; the 612.55 pt extent passes through
                    // unclamped, the MediaBox clips). V: the
                    // paragraph law (both kinds - the footer's
                    // rhythm top comes from the bottom-anchored
                    // stack) or - G3, law L-HF-PAGEREL - the
                    // absolute page-top coordinate of a
                    // `relativeFrom="page"` V, in a header AND a
                    // footer (L4-088: V page/385445 -> 30,30 pt
                    // from the page top; L5-227: the footer twin).
                    // ANY wrap renders as floating here (the wrap
                    // never engages in an anchor-only part;
                    // wrap-around-text is a declared lacuna) - the
                    // wrap kind is data since the parse stopped
                    // rejecting it (the L4-118 carrier is
                    // wrapTight). The unmeasured combinations (a
                    // paragraph or character H) keep the honest
                    // reason below.
                    let h_base = match position.horizontal.relative_from {
                        RelativeFrom::Page => Some(0),
                        RelativeFrom::Margin | RelativeFrom::Column => {
                            Some(page.margins.left.get())
                        }
                        _ => None,
                    };
                    let v_page = matches!(position.vertical.relative_from, RelativeFrom::Page);
                    let v_paragraph =
                        matches!(position.vertical.relative_from, RelativeFrom::Paragraph);
                    let h_offset = match &position.horizontal.pos_or_align {
                        PosOrAlign::Offset(tw) => Some(*tw),
                        PosOrAlign::Align(keyword) if keyword == "left" => Some(0),
                        _ => None,
                    };
                    let v_offset = match &position.vertical.pos_or_align {
                        PosOrAlign::Offset(tw) => Some(*tw),
                        _ => None,
                    };
                    // The measured placement, when every condition
                    // of the law holds: the x base, the H offset
                    // and the V offset, with a measured V origin.
                    let placement = match (h_base, h_offset, v_offset) {
                        (Some(base), Some(h_off), Some(v_off)) if v_page || v_paragraph => {
                            Some((base + h_off, v_off, v_page))
                        }
                        _ => None,
                    };
                    if let Some((x_tw, v_off, v_page)) = placement {
                        match images.intern(package, image_ref, name, fallback_reasons)? {
                            Some(index) => {
                                let image = HfFloatingImage {
                                    image_index: index,
                                    x_tw,
                                    // G3 (law L-HF-PAGEREL): a
                                    // page-relative V is final
                                    // here - the anchor paragraph
                                    // never moves it.
                                    y_tw: if v_page { v_off } else { 0 },
                                    width_tw: emu_to_twips(position.extent_cx),
                                    height_tw: emu_to_twips(position.extent_cy),
                                    behind_doc: position.behind_doc,
                                    variant: HfSlotVariant::Default,
                                    // L-SRCRECT (G3, law 4): the
                                    // part anchor carries its crop
                                    // (the L5-185 header carrier).
                                    crop: position.src_rect.and_then(|src| {
                                        crate::align::crop_extents(
                                            src,
                                            emu_to_twips(position.extent_cx),
                                            emu_to_twips(position.extent_cy),
                                        )
                                    }),
                                };
                                if v_page {
                                    floats_page.push(image);
                                } else {
                                    floats_pending.push((rhythm_index, image, v_off));
                                }
                                // The anchor does not consume a
                                // line; a paragraph whose only
                                // content is anchors still needs
                                // its pilcrow so the paragraph
                                // exists (and its top is
                                // measurable). The walk opens an
                                // empty unit after every image,
                                // so "only the anchor" reads as
                                // "no chunk anywhere" - the sdt-edge
                                // marker chunks count as nothing
                                // here too (the HF-FOOTER-IMG
                                // companion law, the textbox twin
                                // above).
                                let only_anchor = kept.iter().all(|segment| {
                                    segment.chunks.is_empty()
                                        || segment
                                            .chunks
                                            .iter()
                                            .all(|chunk| chunk.sdt_edge.is_some())
                                });
                                if only_anchor && lineless(number) {
                                    let (flow, placed) = walk.pilcrow(table)?;
                                    stack.push(StackUnit::Line(Box::new((
                                        rhythm_index,
                                        flow,
                                        placed,
                                    ))));
                                }
                                continue;
                            }
                            // A rejected channel keeps the
                            // pre-T19 shape: the figure paragraph
                            // collapses to its pilcrow line and
                            // the reason stays honest.
                            None => {
                                let (flow, placed) = walk.pilcrow(table)?;
                                stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
                                continue;
                            }
                        }
                    }
                }
                let width_tw = emu_to_twips(image_ref.dimensions.width.get());
                let height_tw = emu_to_twips(image_ref.dimensions.height.get());
                match &image_ref.wrap {
                    WrapKind::Inline => {
                        match images.intern(package, image_ref, name, fallback_reasons)? {
                            Some(index) => {
                                let dist_left_tw = emu_to_twips(image_ref.dist_left.get());
                                let dist_right_tw = emu_to_twips(image_ref.dist_right.get());
                                let mut group = vec![(
                                    index,
                                    width_tw,
                                    height_tw,
                                    dist_left_tw,
                                    dist_right_tw,
                                    image_ref.src_rect,
                                )];
                                let mut next = number + 1;
                                let mut gap_tw = 0;
                                while let Some(adjacent) = kept.get(next) {
                                    if adjacent.image.is_none()
                                        && adjacent.math.is_none()
                                        && adjacent.chunks.iter().all(|chunk| {
                                            chunk.text.chars().all(|c| c == ' ')
                                                && !chunk.tab
                                                && chunk.ptab.is_none()
                                        })
                                        && !adjacent.chunks.is_empty()
                                    {
                                        gap_tw += walk.blanks_width_tw(&adjacent.chunks, table)?;
                                        next += 1;
                                        continue;
                                    }
                                    let Some(next_ref) = adjacent.image.as_ref() else {
                                        break;
                                    };
                                    if !adjacent.chunks.is_empty()
                                        || !matches!(next_ref.wrap, WrapKind::Inline)
                                    {
                                        break;
                                    }
                                    let Some(next_index) =
                                        images.intern(package, next_ref, name, fallback_reasons)?
                                    else {
                                        break;
                                    };
                                    // L-IMGROW (R-30): the blanks between two
                                    // images keep their width.
                                    if let Some(last) = group.last_mut() {
                                        last.4 += std::mem::take(&mut gap_tw);
                                    }
                                    group.push((
                                        next_index,
                                        emu_to_twips(next_ref.dimensions.width.get()),
                                        emu_to_twips(next_ref.dimensions.height.get()),
                                        emu_to_twips(next_ref.dist_left.get()),
                                        emu_to_twips(next_ref.dist_right.get()),
                                        next_ref.src_rect,
                                    ));
                                    next += 1;
                                }
                                image_group_done = next;
                                let (flow, placed) = walk.part_image_group_line(&group, table)?;
                                stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
                            }
                            // A rejected channel (alpha, palette,
                            // 16 bit...) keeps the pre-T19 shape:
                            // the figure paragraph collapses to its
                            // pilcrow line and the reason stays
                            // honest.
                            None => {
                                let (flow, placed) = walk.pilcrow(table)?;
                                stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
                            }
                        }
                    }
                    _ => {
                        push_reason_once(
                            fallback_reasons,
                            Feature::Other("image in header/footer".to_string()),
                            name,
                        );
                        let (flow, placed) = walk.pilcrow(table)?;
                        stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
                    }
                }
                continue;
            }
            // The unit an image opened stays empty - no pilcrow
            // follows the image line (T19 law).
            if segment.chunks.is_empty()
                && segment.image.is_none()
                && segment.math.is_none()
                && !segment.closes_page
                && number > 0
                && (kept[number - 1].image.is_some() || kept[number - 1].math.is_some())
            {
                continue;
            }
            // DOCX-NEW causa 3a (law L-PTAB): the positional-tab
            // segment takes its own path - one line, the segments
            // placed by the ptab law (pre / center / right).
            if segment.chunks.iter().any(|chunk| chunk.ptab.is_some()) {
                let (flow, placed) = ptab_hf_line(&walk, &segment.chunks, table)?;
                stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
                continue;
            }
            // G3 (batch 13, law L-HFTAB): a segment carrying tabs in
            // a part takes the tab path - the part's own stop
            // vocabulary above (the body's T18c exclusions mirror: a
            // ptab segment keeps its own law, note chunks never take
            // it). Every other segment mirrors its tabs as spaces.
            let takes_tab_path = has_tabs
                && segment.chunks.iter().any(|chunk| chunk.tab)
                && !segment.chunks.iter().any(|chunk| chunk.ptab.is_some())
                && segment.chunks.iter().all(|chunk| chunk.note.is_none());
            if takes_tab_path {
                let pairs = tab_segment(
                    &walk,
                    page.margins.left.get(),
                    &right_stops,
                    &left_stops,
                    &center_stops,
                    grid_tw,
                    &segment.chunks,
                    number,
                    // The parts keep the T20a shape: no first-line
                    // box (the mirror path breaks at the thread box
                    // alone).
                    None,
                    thread.left_tw,
                    thread.width_tw,
                    None,
                    table,
                )?;
                // G3 (law L-HFTAB, the jc clause - sonda4 v01/v03/v06
                // and the L4-076 regression): a `w:jc` shift moves
                // the WHOLE tab line of a part, the anchored posts
                // included. The shift lives in the placement
                // (`place_line_legacy` reads `line_x_tw` for the
                // anchored spans too - zero when `jc=left`, the
                // frozen body shape), NOT here: inflating the anchor
                // offsets double-counts the shift for the post's
                // later runs (the L4-076 PAGE number flew off the
                // page - a post is multi-run when it carries a
                // field).
                for (flow, placed) in pairs {
                    stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
                }
                continue;
            }
            let chunks = mirror_tabs(&segment.chunks);
            let (shape_runs, blank_blocked, no_break, line_runs, marks) =
                walk.runs(&chunks, table)?;
            let shaped = if shape_runs.is_empty() {
                None
            } else {
                Some(walk.shape(&shape_runs, &blank_blocked, &no_break)?)
            };
            match &shaped {
                None => {
                    let (flow, placed) = walk.pilcrow(table)?;
                    stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
                }
                Some(shaped) => {
                    let broken = shaped.break_lines_tail_glue_with(
                        walk.width_pt,
                        walk.width_pt,
                        walk.compression(),
                        walk.tail_glue(glue_final && number + 1 == kept.len()),
                    );
                    if broken.is_empty() {
                        let (flow, placed) = walk.pilcrow(table)?;
                        stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
                    } else {
                        for line in &broken {
                            let (flow, placed) =
                                walk.line(shaped, line, &line_runs, &marks, None, table)?;
                            stack.push(StackUnit::Line(Box::new((rhythm_index, flow, placed))));
                        }
                    }
                }
            }
        }
    }
    // L-LINEFLOOR (R-19 par. 6) and L-PARTFRAME: each line takes the box of
    // its rule here too.
    for unit in &mut stack {
        if let StackUnit::Line(inner) = unit {
            let rule = rhythms[inner.0].rule;
            inner.1.metrics = crate::part_frame::line_box(&rule, &inner.1.metrics);
        }
    }
    // L-PARTFRAME: a framed part paragraph leaves the stack - it takes no
    // line and no step. Its units wait in `framed` for the flow, below.
    let mut framed: Vec<(usize, usize, StackUnit)> = Vec::new();
    let mut flow_stack: Vec<StackUnit> = Vec::new();
    for unit in stack {
        let is_framed = matches!(
            &unit,
            StackUnit::Line(inner) if rhythms[inner.0].frame.is_some()
        );
        if is_framed {
            let StackUnit::Line(inner) = &unit else {
                unreachable!("the framed check matched a line")
            };
            framed.push((flow_stack.len(), inner.0, unit));
        } else {
            flow_stack.push(unit);
        }
    }
    let flow_len = flow_stack.len();
    let stack = flow_stack;
    if stack.is_empty() {
        return Ok((Vec::new(), Vec::new(), Vec::new(), Vec::new()));
    }
    // The R-04 rhythm across the stack (the cell law of
    // `cell_height`): within a paragraph `line_advance_tw`, across
    // paragraphs `boundary_advance_tw + max(after, before) +
    // border`. A table group joins as one atomic unit (law L-HFTBL):
    // its synthetic metrics carry ascent 0 (the step into the group
    // is the preceding line's descent alone - the body's "fondo
    // inchiostro + after" table-opening law) and descent = the table
    // height (the step out is "bottom + A + before", the Exact rule
    // reading no extra).
    // L-HFRULE (R-33): the room of the borders above and below each unit.
    let (leads, trails) = border_rooms(&stack, &rhythms);
    let steps: Vec<i32> = stack
        .windows(2)
        .enumerate()
        .map(|(k, pair)| {
            let (prev_rhythm, prev_metrics, prev_id) = match &pair[0] {
                StackUnit::Line(inner) => {
                    let (rhythm, flow, _) = &**inner;
                    (&rhythms[*rhythm], &flow.metrics, Some(*rhythm))
                }
                StackUnit::Table(group) => (&rhythms[group.rhythm], &group.metrics, None),
            };
            let (next_before, next_metrics, next_id) = match &pair[1] {
                StackUnit::Line(inner) => {
                    let (rhythm, flow, _) = &**inner;
                    (rhythms[*rhythm].before_tw, &flow.metrics, Some(*rhythm))
                }
                StackUnit::Table(group) => (rhythms[group.rhythm].before_tw, &group.metrics, None),
            };
            match (next_id, prev_id) {
                // Two lines of the same paragraph: the intra rhythm.
                (Some(next_id), Some(prev_id)) if next_id == prev_id => {
                    line_advance_tw(prev_metrics, next_metrics, &prev_rhythm.rule)
                }
                _ => {
                    shaping::boundary_advance_tw(prev_metrics, next_metrics, &prev_rhythm.rule)
                        + prev_rhythm.after_tw.max(next_before)
                        + trails[k]
                        + leads[k + 1]
                }
            }
        })
        .collect();
    // The anchors (laws L3/L4): the header stacks down from its
    // anchor, the footer bottom-anchors its last line. A table
    // group anchors its TOP at the header anchor (ascent 0) and its
    // content BOTTOM on the footer anchor (descent = the height).
    let mut baselines: Vec<i32> = vec![0; stack.len()];
    let first_metrics = match &stack[0] {
        StackUnit::Line(inner) => &inner.1.metrics,
        StackUnit::Table(group) => &group.metrics,
    };
    let last_metrics = match &stack[stack.len() - 1] {
        StackUnit::Line(inner) => &inner.1.metrics,
        StackUnit::Table(group) => &group.metrics,
    };
    let first_before = match &stack[0] {
        StackUnit::Line(inner) => rhythms[inner.0].before_tw.max(0),
        StackUnit::Table(_) => 0,
    };
    match kind {
        HfKind::Header => {
            let anchor = page.margins.header.get();
            // Law L-HEADER-BEFORE: the text opens below the first
            // paragraph's `before`.
            baselines[0] = anchor + first_before + leads[0] + ascent_tw(first_metrics);
            for k in 0..steps.len() {
                baselines[k + 1] = baselines[k] + steps[k];
            }
        }
        HfKind::Footer => {
            let anchor = page.height.get() - page.margins.footer.get();
            let last = stack.len() - 1;
            // L-FOOTER-AFTER (DOCX-NEW causa 15): the anchor counts
            // the trailing `after` of the last paragraph and the
            // auto-line rule's extra - both measured BELOW the last
            // baseline (the goldens L3-26/L3-28 sit 11.85 pt high
            // because their Footer style inherits `after=200
            // line=276` from Normal; the parametric fit
            // `probe_c15_param.py`, 8 geometries, exact). The
            // certified corpus keeps its bytes: its Footer styles
            // all carry `after=0 line=240` (census
            // `census_c15_footers.py`) - after 0, extra 0, the T20a
            // law L4 reading unchanged. A table group keeps the
            // plain descent anchor (its synthetic metrics already
            // carry the whole height; the trailing after of a
            // table-terminated part reads 0, the L5 convention).
            let (last_extra, last_after) = match &stack[last] {
                StackUnit::Line(inner) => {
                    let (rhythm, flow, _) = &**inner;
                    let ParaRhythm {
                        rule,
                        lead_single_tw,
                        ..
                    } = rhythms[*rhythm];
                    let extra = part_extra_tw(rule, &flow.metrics, lead_single_tw);
                    (extra, rhythms[*rhythm].after_tw.max(0))
                }
                StackUnit::Table(_) => (0, 0),
            };
            baselines[last] =
                anchor - descent_tw(last_metrics) - last_after - last_extra - trails[last];
            for k in (0..steps.len()).rev() {
                baselines[k] = baselines[k + 1] - steps[k];
            }
        }
    }
    // The clamps (law L5; L-HFTBL-3, the T20a L5 errata measured on
    // the L3-27 golden): the header extent bottom carries the LAST
    // paragraph's trailing `after` - the golden master's body top
    // moves by the full after when it changes. The corpus parts are
    // immune by construction (their Header style zeroes the
    // spacing), so the certified bytes do not move. A part ending
    // with a table group reads 0: the row's own after already sits
    // inside the group's descent.
    let last_after = match stack.last() {
        Some(StackUnit::Line(inner)) => rhythms[inner.0].after_tw.max(0),
        _ => 0,
    };
    let clamp_tw = match kind {
        // G3 (law L-HEADER-FLOOR, `TMP\g3\l4106-bisect\verbale.md`):
        // the extent bottom also carries the FIRST paragraph's
        // leading `before` and the LAST paragraph's auto-line extra
        // below its last line - the mirror of L-FOOTER-AFTER (causa
        // 15, the footer side). The T20a clamp read only
        // `anchor + A + D + after`, so a header whose height is all
        // spacing (the L4-106 shape: `titlePg`, `pgMar top 850`,
        // `w:header 0`, one EMPTY paragraph `before=709 after=170
        // line=360 auto`) left the body pinned at the bare margin -
        // LibreOffice pushes it below `anchor + before + line box +
        // after` = 1282 tw (the uniform dy -21.2 pt of the bisect).
        // The extra is `trunc((line - 240) / 240 * single)` of a
        // standard line (L-PARTEXTRA), below the last one. The
        // `before` arrives with the baselines
        // (L-HEADER-BEFORE). A table group reads 0 on both
        // terms (its rhythm carries `before 0`, `Exact 0`).
        HfKind::Header => {
            let last_extra = match stack.last() {
                Some(StackUnit::Line(inner)) => {
                    let rhythm = &rhythms[inner.0];
                    part_extra_tw(rhythm.rule, last_metrics, rhythm.lead_single_tw)
                }
                _ => 0,
            };
            baselines[stack.len() - 1]
                + descent_tw(last_metrics)
                + last_after
                + last_extra
                + trails[stack.len() - 1]
        }
        // Law L-FOOTER-BEFORE: the footer's extent opens with its first
        // paragraph's `before` too (the text itself does not move).
        HfKind::Footer => baselines[0] - ascent_tw(first_metrics) - first_before - leads[0],
    };
    // T28x-g: the top of each paragraph's first line (its baseline
    // minus the line's ascent), by rhythm index - the V reference of
    // the measured anchor law. The first paragraph's top is the
    // header anchor by construction (law L3), every preceding one a
    // stack step below. A table group hosts no float (its rhythm is
    // the table's own): only paragraph lines resolve a top.
    let mut rhythm_top: Vec<Option<i32>> = vec![None; rhythms.len()];
    for (j, unit) in stack.iter().enumerate() {
        if let StackUnit::Line(inner) = unit
            && rhythm_top[inner.0].is_none()
        {
            // The first header paragraph's floats keep the header
            // anchor (L-HFANCHOR), above its `before`.
            let lead = match kind {
                HfKind::Header if j == 0 => first_before + leads[0],
                _ => 0,
            };
            rhythm_top[inner.0] = Some(baselines[j] - ascent_tw(&inner.1.metrics) - lead);
        }
    }
    // L-PARTFRAME: a frame counts from the top of the unit behind it, above
    // the part of its `before` that the space above does not cover.
    let host_tops: Vec<i32> = stack
        .iter()
        .enumerate()
        .map(|(j, unit)| {
            let (rhythm, metrics) = match unit {
                StackUnit::Line(inner) => (inner.0, &inner.1.metrics),
                StackUnit::Table(group) => (group.rhythm, &group.metrics),
            };
            let above_tw = match j.checked_sub(1).map(|k| &stack[k]) {
                Some(StackUnit::Line(inner)) if inner.0 == rhythm => rhythms[rhythm].before_tw,
                Some(StackUnit::Line(inner)) => rhythms[inner.0].after_tw,
                _ => 0,
            };
            let before_tw = (rhythms[rhythm].before_tw - above_tw.max(0)).max(0);
            baselines[j] - ascent_tw(metrics) - leads[j] - before_tw
        })
        .collect();
    // G3 (law L-ANCHOR-TXBX, errata of the L-HFTXBX reading): the
    // VML margin-top anchors at the CARRIER PARAGRAPH'S FIRST LINE
    // BOX TOP - the same L-ANCH-V law the body textboxes and the
    // part's floating images follow (`rhythm_top` above). The
    // taratura-3c probe only measured offset DELTAS (top and
    // baseline shift equally) and its absolute (L5-74: 46,66 =
    // 33 + 3,6 + 10,06) reads the ¶ TOP plus the top inset plus the
    // box's own first-line ascent - the old baseline seat matched
    // only through the pilcrow/box ascent cancellation.
    let mut placed: Vec<HfLine> = Vec::new();
    for (j, unit) in stack.into_iter().enumerate() {
        match unit {
            StackUnit::Line(inner) => {
                let (rhythm, flow, line) = *inner;
                let mut rules = Vec::new();
                let mut rule = |border: &BorderBottom, top_tw: i32| {
                    let thickness_tw = round_twips(border.width_eighths as f64 / 8.0);
                    let second = is_double(&border.style).then_some(top_tw + 2 * thickness_tw);
                    for top_tw in std::iter::once(top_tw).chain(second) {
                        rules.push(HfRule {
                            top_tw,
                            thickness_tw,
                            color: border.color,
                        });
                    }
                };
                if let Some(border) = rhythms[rhythm].border_top.as_ref().filter(|_| leads[j] > 0) {
                    rule(border, baselines[j] - ascent_tw(&flow.metrics) - leads[j]);
                }
                if let Some(border) = rhythms[rhythm].border.as_ref().filter(|_| trails[j] > 0) {
                    let below_tw = descent_tw(&flow.metrics)
                        + part_extra_tw(
                            rhythms[rhythm].rule,
                            &flow.metrics,
                            rhythms[rhythm].lead_single_tw,
                        );
                    rule(
                        border,
                        baselines[j] + below_tw + round_twips(border.space_pt as f64),
                    );
                }
                placed.push(HfLine {
                    height_tw: numbered_height_tw(
                        &rhythms[rhythm].rule,
                        ascent_tw(&flow.metrics) + descent_tw(&flow.metrics),
                    ),
                    line,
                    baseline_tw: baselines[j],
                    box_left_tw: page.margins.left.get() + flow.box_left_tw,
                    box_width_tw: flow.box_width_tw,
                    clamp_tw,
                    numbered: rhythms[rhythm].numbered,
                    rules,
                    table: None,
                })
            }
            StackUnit::Table(group) => {
                let mut ink = Some(group.ink.at(page.margins.left.get(), baselines[j]));
                for entry in group.entries {
                    placed.push(HfLine {
                        line: entry.line,
                        baseline_tw: baselines[j] + entry.baseline_rel_tw,
                        box_left_tw: page.margins.left.get() + entry.flow.box_left_tw,
                        box_width_tw: entry.flow.box_width_tw,
                        clamp_tw,
                        numbered: false,
                        height_tw: 0,
                        rules: Vec::new(),
                        table: ink.take(),
                    });
                }
            }
        }
    }
    // L-PARTFRAME: equal frames in a row are one box, and its lines stack
    // like the ones of the part.
    let mut framed = framed.into_iter().peekable();
    while let Some((next, first, unit)) = framed.next() {
        let mut units = vec![unit];
        while let Some((_, _, unit)) =
            framed.next_if(|(at, id, _)| *at == next && rhythms[*id].frame == rhythms[first].frame)
        {
            units.push(unit);
        }
        let Some(frame) = rhythms[first].frame.clone() else {
            continue;
        };
        let mut lines: Vec<(usize, LineFlow, ComposedLine)> = Vec::new();
        for unit in units {
            if let StackUnit::Line(inner) = unit {
                lines.push(*inner);
            }
        }
        // The baselines from the top of the box, and what it holds.
        let mut seats = Vec::with_capacity(lines.len());
        let mut below_tw = rhythms[first].before_tw.max(0);
        for (k, (rhythm, flow, _)) in lines.iter().enumerate() {
            let seat = match k.checked_sub(1).map(|k| &lines[k]) {
                None => below_tw + ascent_tw(&flow.metrics),
                Some((above, prev, _)) if above == rhythm => {
                    seats[k - 1]
                        + line_advance_tw(&prev.metrics, &flow.metrics, &rhythms[*rhythm].rule)
                }
                Some((above, prev, _)) => {
                    seats[k - 1]
                        + shaping::boundary_advance_tw(
                            &prev.metrics,
                            &flow.metrics,
                            &rhythms[*above].rule,
                        )
                        + rhythms[*above].after_tw.max(rhythms[*rhythm].before_tw)
                }
            };
            seats.push(seat);
            below_tw = seat + descent_tw(&flow.metrics) + rhythms[*rhythm].after_tw.max(0);
        }
        // Without a width the box hugs one paragraph, and more of them take
        // the whole column.
        let many = lines.iter().any(|(rhythm, _, _)| *rhythm != first);
        let (filo_tw, _) = filo(section);
        let width_tw = match frame.width.map(|width| width.get()).filter(|w| *w > 0) {
            Some(width_tw) => width_tw,
            None if many => filo_tw,
            None => lines
                .iter()
                .map(|(_, flow, line)| {
                    let ink: i32 = line
                        .glyphs
                        .iter()
                        .map(|glyph| round_twips(glyph.advance_pt))
                        .sum();
                    let pictures: i32 = line.images.iter().map(|image| image.width_tw).sum();
                    flow.box_left_tw + (ink + pictures).min(flow.box_width_tw)
                })
                .max()
                .unwrap_or(0),
        };
        let declared_tw = frame.height.map_or(0, |height| height.get());
        let height_tw = match frame.height_rule.as_deref() {
            Some("exact") => declared_tw,
            Some("auto") => below_tw,
            _ => below_tw.max(declared_tw),
        };
        let host_tw = host_tops[next.min(flow_len.saturating_sub(1))];
        let (left_tw, top_tw) =
            crate::part_frame::seat(&frame, page, (width_tw, height_tw), host_tw);
        rhythm_top[first] = Some(top_tw);
        for ((rhythm, flow, line), seat) in lines.into_iter().zip(seats) {
            placed.push(HfLine {
                height_tw: numbered_height_tw(
                    &rhythms[rhythm].rule,
                    ascent_tw(&flow.metrics) + descent_tw(&flow.metrics),
                ),
                line,
                baseline_tw: top_tw + seat,
                box_left_tw: left_tw + flow.box_left_tw,
                box_width_tw: (width_tw - flow.box_left_tw).min(flow.box_width_tw),
                clamp_tw,
                numbered: rhythms[rhythm].numbered,
                rules: Vec::new(),
                table: None,
            });
        }
    }
    // DOCX-NEW causa 16 (law L-PARTTBLFLOAT): the floating tables
    // place OUT of the stack - the table TOP at the anchor
    // paragraph's line top plus `tblpY` (probes v7/v11: the rows
    // grow below an immovable top), every entry at its own
    // table-top-relative baseline (the L-HFTBL group convention -
    // the reference is the table top). An anchor whose rhythm never
    // resolved drops the float (the empty-stack early return above
    // already covers the anchor-less part, probe v4).
    for (rhythm, entries, ink, tblp_y) in float_tables {
        let Some(top) = rhythm_top[rhythm] else {
            continue;
        };
        let table_top = top + tblp_y;
        let mut painted = Some(ink.at(page.margins.left.get(), table_top));
        for entry in entries {
            placed.push(HfLine {
                line: entry.line,
                baseline_tw: table_top + entry.baseline_rel_tw,
                box_left_tw: page.margins.left.get() + entry.flow.box_left_tw,
                box_width_tw: entry.flow.box_width_tw,
                clamp_tw,
                numbered: false,
                height_tw: 0,
                rules: Vec::new(),
                table: painted.take(),
            });
        }
    }
    Ok((
        placed,
        {
            // G3 (law L-HF-PAGEREL): the page-relative anchors join
            // as-is - their y never read the rhythm.
            let mut floats = floats_page;
            floats.extend(
                floats_pending
                    .into_iter()
                    .filter_map(|(rhythm, mut image, v_off)| {
                        image.y_tw = rhythm_top[rhythm]? + v_off;
                        Some(image)
                    }),
            );
            floats
        },
        {
            let mut textboxes = textboxes_page;
            textboxes.extend(textboxes_pending.into_iter().filter_map(
                |(rhythm, mut textbox, v_off)| {
                    textbox.y_tw = rhythm_top[rhythm]? + v_off;
                    Some(textbox)
                },
            ));
            textboxes
        },
        {
            // G3 (lotto 30, law L-VMFREEFORM): the page-relative
            // freeforms join as-is; the paragraph-relative header
            // ones resolve on their rhythm top (the floats' law).
            let mut freeforms = freeforms_page;
            freeforms.extend(freeforms_pending.into_iter().filter_map(
                |(rhythm, mut freeform, v_off)| {
                    freeform.y_tw = rhythm_top[rhythm]? + v_off;
                    Some(freeform)
                },
            ));
            freeforms
        },
    ))
}

/// Whether a block's tables carry an inline image (T19): the cell
/// composition places no image, so the walk says so honestly -
/// nested tables included, their paragraphs' runs walked too.
fn table_carries_image(block: &Block) -> bool {
    let Block::Table(table) = block else {
        return false;
    };
    fn table_has_image(table: &Table) -> bool {
        table.rows.iter().any(|row| {
            row.cells.iter().any(|cell| {
                cell.content.iter().any(|block| match block {
                    Block::Paragraph(paragraph) => paragraph_has_image(paragraph),
                    Block::Table(nested) => table_has_image(nested),
                    // The enum is non-exhaustive (I-02 style): a
                    // future block carries no image by construction.
                    _ => false,
                })
            })
        })
    }
    fn paragraph_has_image(paragraph: &Paragraph) -> bool {
        fn run_has_image(run: &Run) -> bool {
            run.content.iter().any(|content| {
                matches!(content, RunContent::Image(_))
                    || matches!(content, RunContent::Hyperlink(link) if link.runs.iter().any(run_has_image))
            })
        }
        paragraph.runs.iter().any(run_has_image)
    }
    table_has_image(table)
}

/// The interned image table under construction (T19): selections
/// memoized by part name, first use wins - the font law mirrored
/// onto the media parts. A part that rejects (a PNG channel
/// outside the passthrough vocabulary, a missing part) reports its
/// reason once and stays rejected: the second encounter is already
/// covered.
pub(crate) struct ImageTable {
    by_part: HashMap<String, Option<usize>>,
    images: Vec<RenderImageXObject>,
    /// The vector figures (law L-FIGURE) and their XObject index:
    /// they render at [`ImageTable::finish`], where the fonts are.
    figures: Vec<(usize, Drawing)>,
}

/// A vector figure waiting for the fonts.
enum Drawing {
    Figure(crate::figure::Figure),
    /// A chart and its drawn size in points: its layout measures text.
    Chart(Box<crate::chart::Chart>, f64, f64),
}

impl ImageTable {
    fn new() -> Self {
        Self {
            by_part: HashMap::new(),
            images: Vec::new(),
            figures: Vec::new(),
        }
    }

    /// Interns one media part: reads it from the package, parses
    /// the PNG channel and pushes the XObject on first sight.
    /// `None` when the part rejects - the reason lands in the
    /// fallback list, once per part.
    fn intern(
        &mut self,
        package: &Package,
        image_ref: &ImageRef,
        location: &str,
        fallback_reasons: &mut Vec<FallbackReason>,
    ) -> Result<Option<usize>, EngineError> {
        let part = image_ref.part.as_str();
        if let Some(found) = self.by_part.get(part) {
            return Ok(*found);
        }
        if is_chart(package, part) {
            let points = |emu: i64| emu as f64 / crate::drawing::EMU;
            let size = image_ref.dimensions;
            let found = match read_chart(package, part) {
                Ok(chart) => Some(self.defer(Drawing::Chart(
                    Box::new(chart),
                    points(size.width.get()),
                    points(size.height.get()),
                ))),
                Err(reason) => {
                    fallback_reasons.push(FallbackReason {
                        feature: Feature::Other(reason),
                        location: location.to_string(),
                    });
                    None
                }
            };
            self.by_part.insert(part.to_string(), found);
            return Ok(found);
        }
        self.intern_part(package, part, location, fallback_reasons)
    }

    /// Interns a media part that is no chart.
    fn intern_part(
        &mut self,
        package: &Package,
        part: &str,
        location: &str,
        fallback_reasons: &mut Vec<FallbackReason>,
    ) -> Result<Option<usize>, EngineError> {
        if let Some(found) = self.by_part.get(part) {
            return Ok(*found);
        }
        let found = match package.read_part(part) {
            // A relationship without a part: nothing to draw, the
            // honest reason (the parser only resolves rels that
            // exist, but the target part may still be absent).
            Err(_) => Err("png: the part is missing".to_string()),
            Ok(bytes) => crate::image::parse_media(&bytes),
        };
        let found = match found {
            Ok(crate::image::MediaImage::Figure(figure)) => {
                Some(self.defer(Drawing::Figure(figure)))
            }
            Ok(media) => {
                let index = self.images.len();
                self.images.push(RenderImageXObject {
                    width_px: match &media {
                        crate::image::MediaImage::Png(png) => png.width_px,
                        // The form's own geometry is its BBox
                        // (T31h): the pixel fields stay unused.
                        crate::image::MediaImage::Pdf(_) | crate::image::MediaImage::Figure(_) => 0,
                        crate::image::MediaImage::Jpeg(jpeg) => jpeg.width_px,
                        crate::image::MediaImage::Tiff(tiff) => tiff.width_px,
                    },
                    height_px: match &media {
                        crate::image::MediaImage::Png(png) => png.height_px,
                        crate::image::MediaImage::Pdf(_) | crate::image::MediaImage::Figure(_) => 0,
                        crate::image::MediaImage::Jpeg(jpeg) => jpeg.height_px,
                        crate::image::MediaImage::Tiff(tiff) => tiff.height_px,
                    },
                    pixels: match media {
                        crate::image::MediaImage::Png(png) => match png.pixels {
                            crate::image::PngPixels::PassthroughIdat(idat) => {
                                RenderImagePixels::PassthroughIdat(idat)
                            }
                            crate::image::PngPixels::SplitPlanes { rgb, alpha } => {
                                RenderImagePixels::SplitPlanes { rgb, alpha }
                            }
                        },
                        crate::image::MediaImage::Pdf(bytes) => RenderImagePixels::Pdf(bytes),
                        crate::image::MediaImage::Figure(_) => RenderImagePixels::Pdf(Vec::new()),
                        crate::image::MediaImage::Jpeg(jpeg) => RenderImagePixels::Dct {
                            data: jpeg.data,
                            components: jpeg.components,
                        },
                        // The TIFF decode already produced the split
                        // planes (law L-TIFF-LZW): they travel as the
                        // RGBA PNGs do.
                        crate::image::MediaImage::Tiff(tiff) => match tiff.pixels {
                            crate::image::PngPixels::PassthroughIdat(idat) => {
                                RenderImagePixels::PassthroughIdat(idat)
                            }
                            crate::image::PngPixels::SplitPlanes { rgb, alpha } => {
                                RenderImagePixels::SplitPlanes { rgb, alpha }
                            }
                        },
                    },
                });
                Some(index)
            }
            Err(reason) => {
                fallback_reasons.push(FallbackReason {
                    feature: Feature::Other(reason),
                    location: location.to_string(),
                });
                None
            }
        };
        self.by_part.insert(part.to_string(), found);
        Ok(found)
    }

    /// Reserves the XObject of a vector figure.
    fn defer(&mut self, drawing: Drawing) -> usize {
        let index = self.images.len();
        self.figures.push((index, drawing));
        self.images.push(RenderImageXObject {
            width_px: 0,
            height_px: 0,
            pixels: RenderImagePixels::Pdf(Vec::new()),
        });
        index
    }

    /// The finished XObjects, in first-use order; the vector figures
    /// render here.
    pub(crate) fn finish(
        mut self,
        store: &FontStore,
        shaper: &Shaper,
    ) -> Result<Vec<RenderImageXObject>, EngineError> {
        for (index, drawing) in &self.figures {
            let bytes = match drawing {
                Drawing::Figure(figure) => figure.render(store, shaper)?,
                Drawing::Chart(chart, width, height) => {
                    let mut ruler = crate::drawing::Ruler {
                        store,
                        shaper,
                        table: FontTable::new(),
                    };
                    chart
                        .draw(*width, *height, &mut ruler)?
                        .render(store, shaper)?
                }
            };
            self.images[*index].pixels = RenderImagePixels::Pdf(bytes);
        }
        Ok(self.images)
    }
}

/// The text properties the table style gives a cell (L-CONDORDER, R-44,
/// `sonda307.py`): each comes from the first condition declaring it - row,
/// column, vertical band, horizontal band. A band skips the rows or columns
/// the look gives to a condition; the only row or column is never the last.
fn text_condition(
    look: docx_model::TableLook,
    conditional: &docx_styles::TableConditional,
    (row, row_count): (usize, usize),
    (column, reaches_end): (usize, bool),
) -> docx_styles::TableCondProps {
    let row_edge = if look.first_row && row == 0 {
        Some(&conditional.first_row)
    } else if look.last_row && row > 0 && row + 1 == row_count {
        Some(&conditional.last_row)
    } else {
        None
    };
    let column_edge = if look.first_col && column == 0 {
        Some(&conditional.first_col)
    } else if look.last_col && column > 0 && reaches_end {
        Some(&conditional.last_col)
    } else {
        None
    };
    let vertical = (!look.no_v_band && column_edge.is_none()).then(|| {
        if (column - usize::from(look.first_col)).is_multiple_of(2) {
            &conditional.band1_vert
        } else {
            &conditional.band2_vert
        }
    });
    let horizontal = (!look.no_h_band && row_edge.is_none()).then(|| {
        if (row - usize::from(look.first_row)).is_multiple_of(2) {
            &conditional.band1_horz
        } else {
            &conditional.band2_horz
        }
    });
    let mut text = docx_styles::TableCondProps::default();
    let whole = Some(&conditional.whole);
    for condition in [row_edge, column_edge, vertical, horizontal, whole]
        .into_iter()
        .flatten()
    {
        text.fill_text_from(condition);
    }
    text
}

/// Law L-VMERGE-COLUMN (L3-064): a vertical region continues in the
/// cell that starts at the same grid column - under a `gridSpan` the
/// cell index of the two rows differs.
fn continues_at(cells: impl Iterator<Item = (u32, VMerge)>, column: usize) -> bool {
    let mut start = 0usize;
    for (span, v_merge) in cells {
        if start >= column {
            return start == column && v_merge == VMerge::Continue;
        }
        start += span.max(1) as usize;
    }
    false
}

/// Law L-VMERGE-BOTTOM (R-19 par. 9): the bottom border a cell shows to
/// the row below. The cell that opens a vertical region shows the one of
/// the LAST merged cell; every other cell shows its own.
fn shown_bottom(
    rows: &[ComposedTableRow],
    ri: usize,
    column: usize,
    cell: &ComposedTableCell,
) -> Option<docx_model::Border> {
    let mut bottom = &cell.borders.bottom;
    if cell.v_merge == VMerge::Restart {
        for row in &rows[ri + 1..] {
            let mut start = 0usize;
            let merged = row.cells.iter().find(|c| {
                let here = start == column;
                start += c.span.max(1) as usize;
                here && c.v_merge == VMerge::Continue
            });
            let Some(merged) = merged else { break };
            bottom = &merged.borders.bottom;
        }
    }
    bottom.clone()
}

/// [`cell_height`] with the box each line rule really occupies: the
/// exact and percent boxes replace the font parts, an atLeast line
/// carries its extra above the ink.
fn ruled_cell_height(tables: &[ComposedTable], cell: &ComposedTableCell) -> i32 {
    let mut ruled = cell.clone();
    for paragraph in &mut ruled.paragraphs {
        for line in &mut paragraph.flow_lines {
            line.metrics = ruled_metrics(&paragraph.line_rule, line);
        }
    }
    cell_height(tables, &ruled)
}

/// The metrics of a line under its rule: what an "at least" height adds
/// goes above the text.
pub(crate) fn ruled_metrics(rule: &LineRule, line: &LineFlow) -> LineMetrics {
    let mut metrics = hf_effective_metrics(rule, line);
    if let LineRule::AtLeast { twips } = *rule {
        let extra = twips - ascent_tw(&metrics) - descent_tw(&metrics);
        metrics.ascent_pt += f64::from(extra.max(0)) / 20.0;
    }
    metrics
}

/// The plain content of a row: no continue, no region host.
fn natural_row(tables: &[ComposedTable], rows: &[ComposedTableRow], ri: usize) -> i32 {
    let row = &rows[ri];
    let hosts = |ci: usize| {
        row.cells[ci].v_merge == VMerge::Restart
            && rows
                .get(ri + 1)
                .is_some_and(|below| row_continues(&row.cells, ci, below))
    };
    (0..row.cells.len())
        .filter(|&ci| row.cells[ci].v_merge != VMerge::Continue && !hosts(ci))
        .map(|ci| ruled_cell_height(tables, &row.cells[ci]))
        .max()
        .unwrap_or(0)
}

/// The content height of a row under its declared one.
fn ruled_content(row: &ComposedTableRow, natural_tw: i32) -> i32 {
    match row.tr_height {
        Some(tr) if tr.rule == docx_model::HeightRule::AtLeast => natural_tw.max(tr.val.get()),
        _ => natural_tw,
    }
}

/// The whole height of a row: its content, its top border, its margins.
fn ruled_pitch(row: &ComposedTableRow, natural_tw: i32) -> i32 {
    match row.tr_height {
        Some(tr) if tr.rule == docx_model::HeightRule::Exact => tr.val.get(),
        _ => {
            let content = ruled_content(row, natural_tw);
            row.border_top_tw + row.margin_top_tw + content + row.margin_bottom_tw
        }
    }
}

/// [`ruled_pitch`] of a composed row.
fn row_pitch(tables: &[ComposedTable], rows: &[ComposedTableRow], ri: usize) -> i32 {
    ruled_pitch(&rows[ri], natural_row(tables, rows, ri))
}

/// Law L-VMERGE-FLOOR: a merged cell taller than the rows it covers
/// stretches the LAST of them - the rows above keep their pitch, the
/// row below the region starts under the merged content. The room
/// travels as an atLeast height; an `exact` last row stays as declared,
/// and a region that no page could hold keeps the natural rows.
fn grow_regions(tables: &[ComposedTable], rows: &mut [ComposedTableRow]) {
    use docx_model::HeightRule;
    /// Half of the tallest page Word allows (22 in).
    const MAX_FLOOR_TW: i32 = 15_840;
    let is_exact =
        |row: &ComposedTableRow| row.tr_height.is_some_and(|tr| tr.rule == HeightRule::Exact);
    let naturals: Vec<i32> = (0..rows.len())
        .map(|ri| natural_row(tables, rows, ri))
        .collect();
    for ri in 0..rows.len() {
        for ci in 0..rows[ri].cells.len() {
            let host = &rows[ri].cells[ci];
            if host.v_merge != VMerge::Restart || host.rotated {
                continue;
            }
            let covered = rows[ri + 1..]
                .iter()
                .take_while(|below| row_continues(&rows[ri].cells, ci, below))
                .count();
            let last = ri + covered;
            if covered == 0 || is_exact(&rows[last]) {
                continue;
            }
            let region: i32 = (ri..=last)
                .map(|at| ruled_pitch(&rows[at], naturals[at]))
                .sum();
            let room = region
                - rows[ri].border_top_tw
                - rows[ri].margin_top_tw
                - rows[last].margin_bottom_tw;
            let missing = ruled_cell_height(tables, host) - room;
            let floor = ruled_content(&rows[last], naturals[last]) + missing;
            if missing > 0 && floor <= MAX_FLOOR_TW {
                rows[last].tr_height = Some(docx_model::TrHeight {
                    val: mantoconvert_units::Twips::new(floor),
                    rule: HeightRule::AtLeast,
                });
            }
        }
    }
}

/// Orders the lines of a page by baseline. The pieces of a rotated line
/// follow its first one, the lowest on the page, as they are read.
fn sort_lines(lines: &mut Vec<RenderLine>) {
    let mut keyed: Vec<(i32, RenderLine)> = Vec::with_capacity(lines.len());
    let x_of = |line: &RenderLine| line.runs.first().map(|run| run.x_tw);
    for line in lines.drain(..) {
        let own = line.baseline_tw.get();
        let key = match keyed.last() {
            Some((key, before))
                if line.rotated
                    && before.rotated
                    && before.downward == line.downward
                    && x_of(before) == x_of(&line)
                    && (own < before.baseline_tw.get()) != line.downward =>
            {
                *key
            }
            _ => own,
        };
        keyed.push((key, line));
    }
    keyed.sort_by_key(|(key, _)| *key);
    lines.extend(keyed.into_iter().map(|(_, line)| line));
}

/// The lines on the page of the model row `row`, also when they stand
/// beside a later row (L-VMERGE-PAGES).
fn owned_lines(
    entry: &layout::PageTable,
    row: usize,
) -> impl Iterator<Item = &layout::PageCellLine> {
    entry.rows.iter().flat_map(move |fragment| {
        let lines = fragment.lines.iter();
        lines.filter(move |line| fragment.owner(line) == row)
    })
}

/// How many rows below `ri` the merged region of its cell `ci` covers.
/// A rotated cell keeps its text in its own row (R-18).
fn covered_rows(rows: &[ComposedTableRow], ri: usize, ci: usize) -> usize {
    if rows[ri].cells[ci].rotated {
        return 0;
    }
    region_rows(rows, ri, ci)
}

/// The rows below `ri` its cell `ci` is merged with.
fn region_rows(rows: &[ComposedTableRow], ri: usize, ci: usize) -> usize {
    if rows[ri].cells[ci].v_merge != VMerge::Restart {
        return 0;
    }
    rows[ri + 1..]
        .iter()
        .take_while(|below| row_continues(&rows[ri].cells, ci, below))
        .count()
}

/// The room a row of rotated cells alone keeps, one plain line.
const BARE_ROW_TW: i32 = 240;

/// A rotated cell whose text waits for the height of its rows.
struct UpwardSeat {
    row: usize,
    cell: usize,
    /// The content box, from the border edge of the table.
    left_tw: i32,
    width_tw: i32,
    margins: docx_styles::CellMargins,
    /// L-TBRL: the text runs down.
    down: bool,
    cond_run: docx_styles::TableCondProps,
    dark_cell: bool,
}

/// What a rotated cell leaves in the flow: one line without height at
/// the left of its content box. It holds the seat the text is drawn
/// from, and the notes the text calls.
fn upward_anchor(
    paragraphs: &[ComposedCellParagraph],
    seat: &UpwardSeat,
    bare: bool,
) -> Option<ComposedCellParagraph> {
    let host = paragraphs.iter().find(|p| !p.flow_lines.is_empty())?;
    let mut flow = host.flow_lines[0].clone();
    let height_tw = if bare { BARE_ROW_TW } else { 0 };
    flow.metrics.ascent_pt = f64::from(height_tw) / 20.0;
    flow.metrics.ambient_ascent_pt = 0.0;
    flow.metrics.descent_pt = 0.0;
    flow.metrics.single_tw = 0;
    flow.metrics.blank_single_tw = 0;
    flow.box_left_tw = seat.left_tw;
    flow.box_width_tw = seat.width_tw;
    flow.image_height_tw = None;
    Some(ComposedCellParagraph {
        // An exact rule: the document grid leaves it alone.
        line_rule: LineRule::Exact { twips: height_tw },
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        border_bottom: None,
        frame: None,
        ink_exceed_tw: 0,
        widow_control: true,
        lead_single_tw: 0,
        flow_lines: vec![flow],
        lines: vec![host.lines[0].clone()],
        note_flows: vec![
            (paragraphs.iter())
                .flat_map(|p| p.note_flows.concat())
                .collect(),
        ],
        ..host.clone()
    })
}

/// Where the lines of a rotated cell stand (L-BTLR-BOX): paragraph,
/// line and distance of the baseline from the left of the content box.
///
/// A paragraph is mirrored: what an upright cell keeps under its last
/// paragraph stands left of the lines, what it keeps above a paragraph
/// stands right of them, `after` of the previous one and `before`
/// together. The stack follows `w:vAlign`. A paragraph whose spacing
/// leaves no room is not drawn, nor a line that would start past the edge
/// without the space left of it.
fn upward_baselines(text: &UpwardText, v_align: docx_model::VAlign) -> Vec<(usize, usize, i32)> {
    let mut seats: Vec<(usize, usize, i32)> = Vec::new();
    let mut pen = 0;
    let mut previous: Option<(&ComposedCellParagraph, LineRule, LineMetrics)> = None;
    let filled = text.paragraphs.iter().enumerate();
    let filled: Vec<_> = filled.filter(|(_, p)| !p.flow_lines.is_empty()).collect();
    for (at, (pi, paragraph)) in filled.iter().enumerate() {
        // `ruled_metrics` holds an "at least" height already.
        let rule = match paragraph.line_rule {
            LineRule::AtLeast { .. } => LineRule::Auto { line: 240 },
            rule => rule,
        };
        let metrics: Vec<LineMetrics> = (paragraph.flow_lines.iter())
            .map(|line| ruled_metrics(&paragraph.line_rule, line))
            .collect();
        let above_tw = paragraph.spacing_before_tw.max(0)
            + previous.as_ref().map_or(0, |(above, rule, upper)| {
                shaping::boundary_advance_tw(upper, &metrics[0], rule)
                    - descent_tw(upper)
                    - ascent_tw(&metrics[0])
                    + above.spacing_after_tw.max(0)
                    + border_bottom_tw(above.border_bottom.as_ref())
                    - contextual_loss_tw(above, paragraph)
            });
        let last = &metrics[metrics.len() - 1];
        let below_tw = if at + 1 == filled.len() {
            let lead = paragraph.lead_single_tw;
            exit_lead_tw(&rule, last.single_tw, lead) + paragraph.spacing_after_tw.max(0)
        } else {
            0
        };
        let drawn = pen + below_tw + above_tw < text.width_tw;
        pen += below_tw + ascent_tw(&metrics[0]);
        for (li, line) in metrics.iter().enumerate() {
            if li > 0 {
                pen += shaping::line_advance_tw(&metrics[li - 1], line, &rule);
            }
            if drawn && pen - below_tw - ascent_tw(line) < text.width_tw {
                seats.push((*pi, li, pen));
            }
        }
        pen += descent_tw(last) + above_tw;
        previous = Some((paragraph, rule, *last));
    }
    let spare = (text.width_tw - pen).max(0);
    let shift = match v_align {
        docx_model::VAlign::Center => spare / 2,
        docx_model::VAlign::Bottom => spare,
        _ => 0,
    };
    for (_, _, baseline) in &mut seats {
        *baseline += shift;
    }
    seats
}

/// Where the lines of a cell that runs down stand (L-TBRL): paragraph,
/// line and distance of the baseline from the right of the content box.
///
/// The stack is the one of an upright cell, from the right edge on. A line
/// that would start past the left edge is not drawn, nor is a paragraph
/// whose spacing alone passes it.
fn downward_baselines(text: &UpwardText, v_align: docx_model::VAlign) -> Vec<(usize, usize, i32)> {
    let mut seats: Vec<(usize, usize, i32)> = Vec::new();
    let mut pen = 0;
    let mut previous: Option<(&ComposedCellParagraph, LineRule, LineMetrics)> = None;
    for (pi, paragraph) in text.paragraphs.iter().enumerate() {
        let rule = match paragraph.line_rule {
            LineRule::AtLeast { .. } => LineRule::Auto { line: 240 },
            rule => rule,
        };
        let mut above: Option<LineMetrics> = None;
        let mut drawn = true;
        for (li, line) in paragraph.flow_lines.iter().enumerate() {
            let line = ruled_metrics(&paragraph.line_rule, line);
            pen += match (&above, &previous) {
                (Some(upper), _) => shaping::line_advance_tw(upper, &line, &rule),
                (None, Some((host, host_rule, upper))) => {
                    shaping::boundary_advance_tw(upper, &line, host_rule)
                        + host.spacing_after_tw.max(0)
                        + border_bottom_tw(host.border_bottom.as_ref())
                        + paragraph.spacing_before_tw.max(0)
                        - contextual_loss_tw(host, paragraph)
                }
                (None, None) => paragraph.spacing_before_tw.max(0) + ascent_tw(&line),
            };
            let top = pen - ascent_tw(&line);
            if li == 0 {
                drawn = top + paragraph.spacing_after_tw.max(0) < text.width_tw;
            }
            if drawn && top < text.width_tw {
                seats.push((pi, li, pen));
            }
            above = Some(line);
        }
        if let Some(last) = above {
            previous = Some((paragraph, rule, last));
        }
    }
    if let Some((paragraph, rule, last)) = &previous {
        pen += descent_tw(last)
            + exit_lead_tw(rule, last.single_tw, last.single_tw)
            + paragraph.spacing_after_tw.max(0);
    }
    let spare = (text.width_tw - pen).max(0);
    let shift = match v_align {
        docx_model::VAlign::Center => spare / 2,
        docx_model::VAlign::Bottom => spare,
        _ => 0,
    };
    for (_, _, baseline) in &mut seats {
        *baseline += shift;
    }
    seats
}

/// The metrics of a line without the line gap they hold above the text.
fn without_gap(mut metrics: LineMetrics, gap_tw: i32) -> LineMetrics {
    let gap_pt = f64::from(gap_tw) / 20.0;
    metrics.ascent_pt -= gap_pt;
    metrics.ambient_ascent_pt -= gap_pt;
    metrics.single_tw -= gap_tw;
    metrics.blank_single_tw = (metrics.blank_single_tw - gap_tw).max(0);
    metrics
}

/// Whether the machine has the family itself.
pub(crate) fn is_present(store: &FontStore, family: &str) -> bool {
    let resolved = store.resolve(family);
    resolved.substituted.is_none() && resolved.origin != FontOrigin::LastResort
}

/// How a cell turns its text (R-18). A `tbRl` cell with Chinese, Japanese
/// or Korean text, whose characters stand upright, or with a table in it
/// is not measured: it stays horizontal and says so.
fn turned_direction(
    cell: &TableCell,
    reasons: &mut Vec<FallbackReason>,
    location: &str,
) -> Option<docx_model::TextDirection> {
    let direction = cell.text_direction?;
    if direction != docx_model::TextDirection::TopToBottom {
        return Some(direction);
    }
    let plain = cell.content.iter().all(|block| match block {
        Block::Paragraph(paragraph) => {
            !paragraph
                .runs
                .iter()
                .flat_map(|run| &run.content)
                .any(|content| {
                    matches!(content, RunContent::Text(text)
                    if text.chars().any(shaping::is_justified_east_asian))
                })
        }
        _ => false,
    });
    if plain {
        return Some(direction);
    }
    let feature = Feature::Other("vertical cell text".to_string());
    push_reason_once(reasons, feature, location);
    None
}

/// The part of `after` plus `before` that `w:contextualSpacing` takes
/// away between two paragraphs of one style (L-CELL-CONTEXT).
fn contextual_loss_tw(above: &ComposedCellParagraph, below: &ComposedCellParagraph) -> i32 {
    if above.style_id != below.style_id || !above.contextual_spacing {
        return 0;
    }
    let before = if below.contextual_spacing {
        below.spacing_before_tw.max(0)
    } else {
        0
    };
    above.spacing_after_tw.max(0) + before
}

/// [`continues_at`] for the composed cell `ci` of a row.
fn row_continues(cells: &[ComposedTableCell], ci: usize, below: &ComposedTableRow) -> bool {
    let column = cells[..ci].iter().map(|c| c.span.max(1) as usize).sum();
    continues_at(below.cells.iter().map(|c| (c.span, c.v_merge)), column)
}

/// Whether a drawing references a chart part (law L-CHART).
fn is_chart(package: &Package, part: &str) -> bool {
    if part.starts_with("word/charts/") {
        return true;
    }
    package
        .parts()
        .iter()
        .any(|info| info.name == part && info.content_type.ends_with("drawingml.chart+xml"))
}

/// Reads one chart with its overlay shapes and the document theme.
fn read_chart(package: &Package, part: &str) -> Result<crate::chart::Chart, String> {
    let bytes = package
        .read_part(part)
        .map_err(|_| "chart: the part is missing".to_string())?;
    let theme = package
        .theme_part()
        .and_then(|info| package.read_part(&info.name).ok())
        .map(|bytes| crate::drawing::Theme::parse(&bytes))
        .unwrap_or_default();
    let shapes = package.relationships(part).ok().and_then(|list| {
        list.iter()
            .filter(|relationship| relationship.target.contains("/drawings/"))
            .find_map(|relationship| package.read_part(&relationship.target).ok())
    });
    crate::chart::Chart::parse(&bytes, shapes.as_deref(), theme)
}

/// T31o (law L-CELLIMG, the arXiv figure tables): the image services
/// the cell composition shares with the body walk - the package the
/// interning reads, the XObject table it interns into, and the
/// honest reasons a cell image keeps (an intern rejection names its
/// channel; a non-inline wrap keeps the cell reason, the
/// anchored-shape laws being body-only). The location the reasons
/// carry, once per top-level table.
struct CellImages<'a> {
    package: &'a Package,
    table: &'a mut ImageTable,
    reasons: Vec<FallbackReason>,
    location: String,
}

/// The walk services a cell composition needs (T17c): what
/// `compose_table` already holds, with the cell font table the
/// isolation law keeps apart from the render fonts and the table
/// vector the T22b nested tables intern into.
/// The numbering services a cell composition shares with the walk
/// that owns its table (L-CELLMARK, G3 - the wrap verbale law 6):
/// the DOCUMENT-WIDE counters and reset guard (the body walk's own
/// maps - a cell paragraph counts in the same sequence, in document
/// order, the natural mirror of the body law; declared unmeasured
/// on the golden: the six carrier documents are bullets), the
/// honest reasons a cell numbering keeps, the location they surface
/// at (the cell_math pattern - the owning walk drains them once per
/// table) and the document's default tab stop (the numbering pen
/// law L-NUMTAB, shared verbatim with the body).
struct CellNumbering<'a> {
    counters: &'a mut HashMap<u32, BTreeMap<u32, u32>>,
    fired_resets: &'a mut std::collections::HashSet<u32>,
    /// Owned: the nested tables push through the shared `&mut`
    /// context and the owning walk drains once per table.
    reasons: Vec<FallbackReason>,
    location: String,
    default_tab_stop: Option<u32>,
    html_space: HtmlSpace,
}

struct CellContext<'a, 'i, 'c> {
    styles: &'a Styles,
    store: &'a FontStore,
    shaper: &'a Shaper,
    fonts: &'a mut FontTable,
    tables: &'a mut Vec<ComposedTable>,
    /// DOCX-NEW causa 16 (law L-PARTFLDSIMPLE): the per-page field
    /// values a PART composition carries - a PAGE/NUMPAGES
    /// placeholder inside a part TABLE cell resolves to its live
    /// text (the L3-27 even-footer bar). `None` everywhere else
    /// (the body cells carry no placeholders: the parser's body
    /// `w:fldSimple` law is T22c, the note walk never resolves).
    /// `FieldValues` is `Copy` - no extra lifetime.
    values: Option<FieldValues>,
    /// L-NOTETBL (G3, family D5 of `TMP\g3\diag-d2\verbale.md`): the
    /// document's note numbers, shared with the body walk - a cell
    /// reference that resolves renders its sequence number inside the
    /// cell (the body law of T21b, mirrored). `None` in the parts
    /// (header/footer) and the notes themselves: their references
    /// never place, the honest reasons own them (declared lacunae,
    /// zero instances in the park).
    notes: Option<&'a NoteNumbers>,
    /// The math names that stay honest in this table's cells (T31c):
    /// the zone element of a guard-failed zone plus the
    /// out-of-perimeter constructs of every zone - composed or not -
    /// nested tables included. The table-level reason reads it.
    math_names: &'a mut Vec<String>,
    /// T31o: the image services shared with the body walk - the
    /// package, the XObject table and the honest reasons a cell
    /// image keeps (the intern rejections and the non-inline wraps).
    /// Two own lifetimes: the context borrows the services ('i) for
    /// one composition while the services themselves borrow the
    /// walk ('c - the inner lifetime is invariant, `&'c mut`).
    images: &'i mut CellImages<'c>,
    /// C5b: the conditional run props of the cell being composed -
    /// the row condition (firstRow/lastRow/band) merged with the
    /// column condition (firstCol/lastCol) the `w:tblLook` selects.
    /// Default (all-empty) = no conditional, the ordinary
    /// resolution.
    cond_run: docx_styles::TableCondProps,
    /// C3c (G3, law L-BTLR, stage 2): this cell renders its text
    /// rotated (`w:textDirection btLr` - the L5-219 matrix
    /// headers): the composition breaks against the cell's HEIGHT
    /// (one line per paragraph), never its width.
    rotated: bool,
    /// L-TBRL (R-18): the lines leave the line gap of their font out.
    unleaded: bool,
    /// G3 (law L-TBLIND-UNIFIED): the document's legacy
    /// compatibility mode - the nested tables of this cell compose
    /// their borders under the same mode gate as the body.
    legacy_cellmar: bool,
    /// L-NBSPGLUE (G3 batch 12 re-diagnosis): the document runs a
    /// MODERN compatibility mode (absent or >= 15) - the cell
    /// paragraphs' end-of-flow tails may take the glue machine (the
    /// L4-121 mode-14 cells are the measured legacy carrier).
    glue_modern: bool,
    /// L-CELL-COMPRESS (T31x): an explicit compatibilityMode >= 15 -
    /// the cell paragraphs read the justified-compression budget.
    cell_compression: bool,
    /// L-CELLMARK (G3): the numbering services shared with the
    /// owning walk - the counters, the honest reasons and the tab
    /// stop of the numbering pen. Two lifetimes (the `CellImages`
    /// precedent: the context borrows the service ('i) for one
    /// composition while the service itself borrows the walk ('c).
    numbering: &'i mut CellNumbering<'c>,
    /// G3 (law L-AUTOCONTRAST): this cell's EFFECTIVE background is
    /// dark - its own solid/fill shading or the table-style band the
    /// caller resolved with the render's own precedence
    /// (`solid_shd.or(shd).or(band)`). The cell walk inverts its
    /// `auto`-colored runs to white.
    dark_cell: bool,
    /// G3 (lotto 33, law L-ANCSHAPE-CELL): the anchored-shape
    /// services - the table's own collection vec (the caller owns
    /// it, the ComposedTable carries it at the end).
    shapes: &'i mut Vec<CellAnchorShape>,
    /// The host seat of the cell being composed (G3 lotto 33): the
    /// row/cell indices and the column origin the collected shapes
    /// carry.
    seat: CellShapeSeat,
}

/// The host seat of one cell composition (G3 lotto 33, law
/// L-ANCSHAPE-CELL): identifies the cell the anchored shapes
/// collect against and the column origin their horizontal offsets
/// read.
#[derive(Debug, Clone, Copy)]
struct CellShapeSeat {
    row: usize,
    cell: usize,
    column_left_rel_tw: i32,
    content_width_tw: i32,
}

/// Composes one table (T17c, laws from the passo 0 black-box
/// probes): every cell paragraph shaped on the cell box (`column
/// minus 216` tw wide at `column start + 108` from the table's
/// left border, law L1; a `gridSpan` cell at the spanned width)
/// and the row height as the max across the row's non-Continue
/// cells (law L2). `None` when the table carries no grid: the
/// parser's honest reason already covers it. A nested table inside
/// a cell composes with T22b (laws LN1-LN5, verbale
/// `TMP\t22\t22b\verbale-passo0.md`) and interns into `tables`
/// BEFORE its host - the caller reserves its own index only after
/// the composition returns, so the cell block references the lower
/// index. `host` carries the cell box the nested table lives in -
/// `(column start, column width, host border thickness)`, all in
/// the HOST's border-edge coordinates - and is `None` for a
/// top-level table; the render clip and the LN1 left edge derive
/// from it. L-CELLMARK (G3, the wrap verbale law 6): a numbered
/// cell paragraph renders its marker through the same T16c/T28i
/// machinery as the body, counting in the shared document sequence;
/// the `exact` line rule keeps its font metrics
/// (the T12a box law is T17d territory, declared gap).
#[allow(clippy::too_many_arguments)]
// T22b: the nesting signature
// gains the host cell box and the intern table - the host box is
// what the LN1/LN2 geometry derives from, the vector is what the
// intern-before-host law writes into (the T19 precedent on
// `assemble_document`). T28h: the clamp frame and the floating
// pair join (laws L1-L3). T28n: the pct base (the section's text
// column) joins - the scaling law is top-level only. T31o: the
// image services join (the package, the XObject table and the
// honest reasons - the cell images intern into the WALK's table,
// the dedup law of the body).
fn compose_table<'w>(
    table: &Table,
    section: usize,
    styles: &Styles,
    store: &FontStore,
    shaper: &Shaper,
    fonts: &mut FontTable,
    host: Option<(i32, i32, i32, i32)>,
    page_right_rel: i32,
    floating: Option<(i32, i32)>,
    available_tw: Option<i32>,
    jc_box_tw: Option<i32>,
    values: Option<FieldValues>,
    // L-NOTETBL: the document's note numbers - the body walk passes
    // its own, the parts pass None (their references never place).
    notes: Option<&NoteNumbers>,
    // G3 (law L-TBLIND-UNIFIED): the document runs a legacy
    // compatibility mode (`compatibilityMode` absent or <= 14) -
    // the table border keeps the cellMar subtraction there. Mode
    // >= 15 (the letters, 112 of the 244 G3 documents) drops it.
    legacy_cellmar: bool,
    // L-NBSPGLUE (re-diagnosis): the document runs a MODERN mode
    // (absent or >= 15) - the cell paragraphs' end-of-flow tails
    // may take the glue machine.
    glue_modern: bool,
    // L-CELL-COMPRESS (T31x): an explicit compatibilityMode >= 15 -
    // the justified-compression budget the body walk reads.
    cell_compression: bool,
    tables: &mut Vec<ComposedTable>,
    math_names: &mut Vec<String>,
    // L-CELLMARK: the two cell services share the walk's region
    // ('w) - the CellContext they fill carries one 'c for both.
    images: &mut CellImages<'w>,
    numbering: &mut CellNumbering<'w>,
) -> Result<Option<usize>, EngineError> {
    if table.grid.is_empty() {
        return Ok(None);
    }
    let resolution = styles.resolve_table(table);
    // T28n laws W1-W3: a top-level percentage width quantizes down
    // to whole percent (floor), takes that share of the text
    // column, and the grid scales proportionally (the last column
    // absorbs the rounding). A nested percentage keeps its honest
    // parser reason and composes on the declared grid.
    // G3 (law L-TBLW-SCALE, lotto 33 bucket WRAP-CELLA - verbale
    // `TMP\g3\wt-wrapcella\verbale.md` par. 2.3, probes
    // `scale_multicol.py`/`scale-out.txt` and
    // `tblw_scale_probe.py`): a declared DXA width BELOW the grid
    // sum scales every column proportionally with the same W3
    // rounded cumulative boundaries - LibreOffice reuses the
    // percentage machine with `width = tblW` (the 11-column
    // L4-148 replica pins the boundaries to the twip). A zero is
    // AUTO (probe zero-0: the grid renders verbatim, errata of
    // the verbale census), a width at or above the sum never
    // scales in excess (probes F6/F7), and the law has NO host
    // gate - a NESTED table scales too (probe nested-1500: the
    // boundary lands at round(col x tblW / sum) inside the host
    // cell). Exposure: 4 docs G3 / 8 tables, zero on the
    // certificato, laundered and DOCK-ADV parks (census
    // `TMP\g3\wt-wrapcella-impl\census-v2-out.txt`).
    let grid_sum: i64 = table.grid.iter().map(|g| i64::from(g.get())).sum();
    let grid: Vec<Twips> = match (&table.props.width, available_tw) {
        (TableWidth::Percent(raw), Some(available)) if host.is_none() => {
            scale_grid(&table.grid, *raw, available)
        }
        (TableWidth::Fixed(w), _) if w.get() > 0 && i64::from(w.get()) + 5 < grid_sum => {
            scale_grid_to(&table.grid, i64::from(w.get()))
        }
        (TableWidth::Fixed(w), _) if w.get() > 0 => scale_grid_to(&table.grid, grid_sum),
        _ => scale_grid_to(&table.grid, automatic_width_tw(grid_sum)),
    };
    // The border thickness the vertical and nested-geometry laws
    // read (the ratified vocabulary: single sz=4 -> 10 tw on every
    // side; a differentiated border set is a declared gap).
    // Declared duplication of `table_flow`/`table_border_tw` (the
    // T11a precedent).
    let bt = side_border_tw(&resolution.borders.top);
    // T28j law L5: the cell content margins of THIS table - each
    // cell overlays its own `w:tcMar` on them (T28k law L5).
    let margins = resolution.cell_margins;
    // T28k law L7 / T28h law L3: the left offset (computed before
    // the rows so the nested floating clamp reads it): `tblInd`
    // minus the FIRST cell's left margin (G3 L-TBLIND-UNIFIED: the
    // subtraction is the LEGACY-mode behaviour only, see below).
    // T28x-d: a resolution with no indent at all (a styleless
    // table - the default style's tblInd is inert there) places
    // the border edge AT the margin, in every mode.
    let first_left = first_left_margin_tw(table, &margins);
    let left_offset_tw = match resolution.indent {
        // G3 (law L-TBLIND-UNIFIED, verbale
        // `TMP\g3\recon-tblind\verbale.md` par. 1): the declared
        // indent shifts the border by itself from
        // `compatibilityMode` 15 on - the cellMar subtraction is
        // the legacy behaviour (the V02/V04/V12 mode-15 rows of
        // the 47-variant matrix: LibreOffice sits at filo + ind).
        // The absent-indent rule above is mode-independent.
        Some(ind) if legacy_cellmar => ind.get() - first_left,
        Some(ind) => ind.get(),
        None => 0,
    };
    // G3 (law L-TBLIND-UNIFIED, the float half): a TOP-LEVEL float
    // (no host cell, placed by the paginator's `top_float` - the
    // parts and the body compose it with both params `None`) places
    // its border at `filo + tblpX - cm-[mode<=14]` with the declared
    // `tblInd` INERT (the g_ind200 probe on the 013749590 letter:
    // LibreOffice does not move) and the cell text one cellMar right
    // of the border, once. The legacy subtraction is the L2-025
    // falsification (a mode-14 float moved to mode 15 shifts by
    // exactly the cellMar). This REPLACES the C3c L-TFFLOATX
    // reading at the top level: L2-035, its carrier, is a MODE-15
    // document whose border at the filo the unified law explains
    // without the resolved-reference condition (errata of
    // `c3c_float_border.rs`, repinned). A NESTED float (a host
    // cell, the `floating` param set by the T28h walk) keeps its
    // own measured laws below.
    let left_offset_tw = if table.props.floating.is_some() && host.is_none() && floating.is_none() {
        if legacy_cellmar
            && table
                .props
                .floating
                .as_ref()
                .is_some_and(|f| !names_its_place(f))
        {
            -first_left
        } else {
            0
        }
    } else if table.props.floating.is_some() && resolution.style_resolves {
        resolution.indent.map(|tw| tw.get()).unwrap_or(0)
    } else {
        left_offset_tw
    };
    // DOCX-NEW causa 12 (law L-TBLJC, measured on the L2-18 and
    // L4-92 goldens): a declared alignment shifts the border
    // inside the flow box - CENTER by half the slack, RIGHT
    // flushing the right edges. The box is the section's COLUMN
    // for a top-level table (`jc_box_tw` - the wrap width, so a
    // table in a two-column section reads its own column: the
    // 07533/31041 goldens carry W = column and do not move) and
    // the HOST CELL border-to-border for a nested one (`width +
    // bt`; the L4-92 probe: border 66.3 + (9586 - 6958)/2 =
    // 132.0pt = golden). The pct base (`available_tw`, law T28n
    // W2) stays the full filo - a separate, measured notion. The
    // extra ADDS to the existing offset, so the unaligned
    // left/start base never moves; a floating table ignores the
    // alignment (its geometry is the tblpPr pair, zero jc
    // instances on the measured floats) and a table without a
    // known box stays put - a declared gap.
    let table_width_tw: i32 = grid.iter().map(|g| g.get()).sum();
    let align_extra_tw = if floating.is_some() {
        0
    } else {
        match table.props.alignment {
            None | Some(docx_model::TableAlignment::Left) => 0,
            Some(docx_model::TableAlignment::Center) => match host {
                Some((_, host_width, host_bt, host_mar_left)) => {
                    (host_width + host_bt - table_width_tw) / 2 - host_mar_left
                }
                None => jc_box_tw
                    .or(available_tw)
                    .map(|a| (a - table_width_tw) / 2)
                    .unwrap_or(0),
            },
            Some(docx_model::TableAlignment::Right) => match host {
                Some((_, host_width, host_bt, host_mar_left)) => {
                    host_width + host_bt - table_width_tw - host_mar_left
                }
                None => jc_box_tw
                    .or(available_tw)
                    .map(|a| a - table_width_tw)
                    .unwrap_or(0),
            },
        }
    };
    // L-HALFPEN (R-39): the whole table - text, fills and strokes - moves
    // by half its first left border.
    let half_tw = half_first_border_tw(table, &resolution.borders.left);
    let half_right_tw = half_first_right_border_tw(table, &resolution.borders.right);
    let aligned = matches!(
        table.props.alignment,
        Some(docx_model::TableAlignment::Center) | Some(docx_model::TableAlignment::Right)
    );
    let align_extra_tw = if floating.is_some() {
        align_extra_tw
    } else if let Some(props) = table.props.floating.as_ref().filter(|_| host.is_none()) {
        // A float ignores `w:jc`; the centred one stands on its centre and
        // the one of a side on its border.
        if names_its_place(props) { 0 } else { -half_tw }
    } else if aligned {
        align_extra_tw
    } else if host.is_some() || !legacy_cellmar {
        half_tw
    } else if resolution.indent.is_none() {
        -half_tw
    } else {
        // The text keeps the indent: a pen past the margin moves the border.
        (first_left - half_tw).min(0)
    };
    // G3 (law L-TORIG-CENTER, the L4-135 jc matrix
    // `TMP\g3\torig\sonda\sonda_matrix.txt`): a DECLARED center or
    // right alignment on a TOP-LEVEL in-flow table REPLACES the
    // indent anchor - the border places at the alignment position
    // alone (filo + (box - W)/2, filo + box - W) and `tblInd` and
    // the cellMar_left are inert under it: the border does not move
    // when tblInd varies -432/0/+432, in EITHER compatibility mode
    // (934 tw on the overwide 10373-in-9360 carrier, 1607 tw exact
    // on the fitting 9026 one; the L4-135 residual was exactly the
    // tblInd - cm term). The left/absent anchor keeps
    // L-TBLIND-UNIFIED; a NESTED table keeps the measured L-TBLJC
    // host-box formula (declared gap: the ind-under-center question
    // was never measured inside a host cell); a floating table
    // ignores the alignment (its geometry is the tblpPr pair - the
    // guard keeps the tblpX anchor even under a declared jc, zero
    // instances in the parks, census_float_jc.txt).
    let left_offset_tw =
        if host.is_none() && floating.is_none() && table.props.floating.is_none() && aligned {
            align_extra_tw
        } else {
            left_offset_tw + align_extra_tw
        };
    let row_count = table.rows.len();
    // DOCX-NEW2 causa C5a (laws L-BAND1..3) + G3 (law L-SHD-SET,
    // `TMP\g3\shdset\verbale-passo0.md` - the 20-variant tblLook x
    // shd matrix measured on the LO golden headless): the
    // conditional fill ONE CELL receives, in precedence order:
    //   1. firstRow (row 0, look-selected) - the row condition owns
    //      the row above everything conditional;
    //   2. lastRow (the last row, look-selected and declared);
    //   3. the column conditions (firstCol/lastCol, look-selected
    //      and declared) own their column in EVERY phase - bands on
    //      or off (matrix T13/T14/T16/T17);
    //   4. with the v-band enabled (`noVBand=0`) the VERTICAL bands
    //      REPLACE the horz ones (T2/T20): the vert index counts the
    //      columns no declared column condition owns, band1Vert on
    //      the first such column (T2 raw parity; T13/T17 exempt
    //      column 0);
    //   5. else the horz bands of L-BAND1..3 (band index = row minus
    //      the firstRow exemption, band1 first) on the columns no
    //      column condition owns (T14);
    //   6. nothing when both bands are off (T3/T16 keep the column
    //      conditions).
    // The cell's own `w:shd` - `solid` (L-SOLIDSHD), a hex fill (L6)
    // or even an explicit `clear/auto` (T18, the L7-244 form) -
    // declares the cell's background and never receives a band: the
    // caller filters this closure through `shd_declared`.
    // L-BAND4: the band is always one row - LibreOffice ignores
    // `w:tblStyleRowBandSize`. L-BAND5: vMerge continuation rows
    // count (they are grid rows).
    let look = table.props.look;
    let conditional = resolution.conditional.clone();
    let first_col_active = look.first_col && conditional.first_col.shd.is_some();
    let cell_band_shd =
        |ri: usize, row_last: bool, start: usize, col_first: bool, col_last: bool| {
            if look.first_row && ri == 0 {
                return conditional.first_row.shd;
            }
            if look.last_row && row_last && conditional.last_row.shd.is_some() {
                return conditional.last_row.shd;
            }
            let col_shd = if look.first_col && col_first && conditional.first_col.shd.is_some() {
                conditional.first_col.shd
            } else if look.last_col && col_last && conditional.last_col.shd.is_some() {
                conditional.last_col.shd
            } else {
                None
            };
            if !look.no_v_band {
                // L-SHD-SET (T2): the vert phase - the column conditions
                // keep their columns and a column whose vert band the
                // style DECLARES takes it (the horz bands never render
                // there); a column with no declared vert block falls
                // back to the horz band of its row (T20: col1 of a
                // band1Vert+band1Horz style paints band1Horz on the
                // band1 rows - the vert block owns the column only
                // when it exists).
                if col_shd.is_some() {
                    return col_shd;
                }
                let band = start - usize::from(first_col_active);
                let vert = if band.is_multiple_of(2) {
                    conditional.band1_vert.shd
                } else {
                    conditional.band2_vert.shd
                };
                if vert.is_some() {
                    return vert;
                }
                let band = ri - usize::from(look.first_row);
                if band.is_multiple_of(2) {
                    conditional.band1_horz.shd
                } else {
                    conditional.band2_horz.shd
                }
            } else if look.no_h_band {
                // L-SHD-SET (T16): both bands off - the column
                // conditions survive them.
                col_shd
            } else {
                if col_shd.is_some() {
                    return col_shd;
                }
                let band = ri - usize::from(look.first_row);
                if band.is_multiple_of(2) {
                    conditional.band1_horz.shd
                } else {
                    conditional.band2_horz.shd
                }
            }
        };
    let mut rows = Vec::with_capacity(row_count);
    // C5c/C5c-bis (laws L-BT-SUPPRESS and the boundary law): the
    // per-row conditions (firstRow, lastRow or the band the look
    // selects) and the BOUNDARY filetti - boundary[i] separates
    // row i-1 from row i (boundary[0] = the table top, boundary[n]
    // = the table bottom). The DEPARTING row's conditional bottom
    // owns its boundary (the firstRow law: the personnel replica
    // measures the first step at the content plus the firstRow's
    // own `bottom sz8`); else the arriving row's conditional
    // insideH; else the table's - a declared `nil` suppressing.
    let row_conds: Vec<docx_styles::TableCondProps> = (0..row_count)
        .map(|ri| {
            let row_last = ri + 1 == row_count;
            if look.first_row && ri == 0 {
                conditional.first_row.clone()
            } else if look.last_row && row_last {
                conditional.last_row.clone()
            } else if !look.no_h_band {
                let band = ri - usize::from(look.first_row);
                if band.is_multiple_of(2) {
                    conditional.band1_horz.clone()
                } else {
                    conditional.band2_horz.clone()
                }
            } else {
                docx_styles::TableCondProps::default()
            }
        })
        .collect();
    let mut boundaries: Vec<Option<docx_model::Border>> = Vec::with_capacity(row_count + 1);
    boundaries.push(resolution.borders.top.clone());
    for ri in 0..row_count {
        let boundary = if ri + 1 == row_count {
            resolution.borders.bottom.clone()
        } else {
            row_conds[ri].bottom.clone().or_else(|| {
                row_conds[ri + 1]
                    .inside_h
                    .clone()
                    .or_else(|| resolution.borders.inside_h.clone())
            })
        };
        boundaries.push(boundary);
    }
    // G3 (lotto 33, law L-ANCSHAPE-CELL): this table's own
    // collected in-cell anchored shapes - a fresh vec per table (the
    // nested tables carry their own, their seats reference THEIR
    // cells).
    let mut cell_shapes: Vec<CellAnchorShape> = Vec::new();
    let mut upward_seats: Vec<UpwardSeat> = Vec::new();
    for (ri, row) in table.rows.iter().enumerate() {
        let row_last = ri + 1 == row_count;
        let row_cond = row_conds[ri].clone();
        let mut cells = Vec::with_capacity(row.cells.len());
        let mut column = 0usize;
        let mut height_tw = 0;
        for (ci, cell) in row.cells.iter().enumerate() {
            let start = column.min(table.grid.len());
            let end = (start + cell.grid_span.max(1) as usize).min(table.grid.len());
            // L-SHORTROW: beside a column the row leaves out a cell is an
            // outer one.
            let col_first = start == 0 || ci.checked_sub(1).is_some_and(|i| row.cells[i].absent);
            let col_last =
                end >= table.grid.len() || row.cells.get(ci + 1).is_some_and(|c| c.absent);
            // T28k law L1: the cell sides resolve against the
            // table sides their position faces - a declared side
            // carries verbatim (`nil` included), an absent side
            // inherits. C5c-bis: the inner horizontal sides read
            // the BOUNDARY filetti (the departing condition's
            // bottom owning its boundary, `nil` suppressing).
            let mut borders = ResolvedCellBorders {
                top: cell.borders.top.clone().or_else(|| boundaries[ri].clone()),
                bottom: cell
                    .borders
                    .bottom
                    .clone()
                    .or_else(|| boundaries[ri + 1].clone()),
                left: cell.borders.left.clone().or_else(|| {
                    if col_first {
                        resolution.borders.left.clone()
                    } else {
                        resolution.borders.inside_v.clone()
                    }
                }),
                right: cell.borders.right.clone().or_else(|| {
                    if col_last {
                        resolution.borders.right.clone()
                    } else {
                        resolution.borders.inside_v.clone()
                    }
                }),
            };
            if cell.absent {
                borders = ResolvedCellBorders::default();
            }
            // T28k law L5: the cell's effective margins - the
            // declared sides replace the table values.
            let cell_margins = docx_styles::CellMargins {
                top: cell.cell_margins.top.unwrap_or(margins.top),
                bottom: cell.cell_margins.bottom.unwrap_or(margins.bottom),
                left: cell.cell_margins.left.unwrap_or(margins.left),
                right: cell.cell_margins.right.unwrap_or(margins.right),
            };
            let turned = turned_direction(cell, &mut numbering.reasons, &numbering.location);
            let left_pad_tw = cell_margins.left.get().max(half_tw);
            // L-CELLROOM (R-39): what the margins and the first cell's
            // borders take from the width of the text.
            let inset_tw = (cell_margins.left.get() + cell_margins.right.get().max(half_right_tw))
                .max(half_tw + half_right_tw);
            let start_tw: i32 = grid[..start].iter().map(|tw| tw.get()).sum();
            let width_tw: i32 = grid[start..end].iter().map(|tw| tw.get()).sum();
            // G3 (law L-SHD-SET): the conditional fill this cell
            // receives - per cell (the column conditions and the
            // vert bands are per column), suppressed entirely by an
            // explicit `w:shd` on the cell (matrix T18).
            let band_shd = if cell.shd_declared {
                None
            } else {
                cell_band_shd(ri, row_last, start, col_first, col_last)
            };
            let composed = if cell.absent || cell.v_merge == VMerge::Continue {
                // Law L5: the continued region belongs to its
                // restart row - no text, no height contribution.
                // The resolved borders stay (T28k law L8: continue
                // cells draw).
                ComposedTableCell {
                    span: cell.grid_span,
                    v_merge: cell.v_merge,
                    absent: cell.absent,
                    // G3 (law L-SOLIDSHD): the solid band wins over the fill
                    // and the conditional band (the w:fill never
                    // participates under solid).
                    shd: cell.solid_shd.or(cell.shd).or(band_shd),
                    borders,
                    v_align: cell.v_align,
                    rotated: turned.is_some(),
                    upward: None,
                    paragraphs: Vec::new(),
                    blocks: Vec::new(),
                }
            } else {
                // C5b: the paragraph props of the ROW condition come
                // before those of the COLUMN one; the text props
                // follow L-CONDORDER.
                let col_cond = if look.first_col && col_first {
                    conditional.first_col.clone()
                } else if look.last_col && col_last {
                    conditional.last_col.clone()
                } else {
                    docx_styles::TableCondProps::default()
                };
                let mut cond_run =
                    text_condition(look, &conditional, (ri, row_count), (start, col_last));
                cond_run.keep_next = row_cond.keep_next.or(col_cond.keep_next);
                // G3 (law L-AUTOCONTRAST): the effective background
                // the render fills - the same precedence the cell's
                // `shd` field carries below - decides the dark-cell
                // inversion of the `auto` runs.
                let dark_cell = cell
                    .solid_shd
                    .or(cell.shd)
                    .or(band_shd)
                    .is_some_and(background_is_dark);
                // L-BTLR-BOX: the text of a rotated cell waits for the
                // height of its rows, and never gives one.
                let upward = turned.is_some()
                    && (cell.content.iter()).all(|block| matches!(block, Block::Paragraph(_)));
                if upward {
                    upward_seats.push(UpwardSeat {
                        row: ri,
                        cell: ci,
                        left_tw: start_tw + left_pad_tw,
                        width_tw: (width_tw - left_pad_tw - cell_margins.right.get()).max(0),
                        margins: cell_margins,
                        down: turned == Some(docx_model::TextDirection::TopToBottom),
                        cond_run: cond_run.clone(),
                        dark_cell,
                    });
                }
                let waiting = TableCell {
                    content: Vec::new(),
                    ..cell.clone()
                };
                let (paragraphs, blocks) = compose_cell_blocks(
                    table,
                    if upward { &waiting } else { cell },
                    &mut CellContext {
                        styles,
                        store,
                        shaper,
                        fonts,
                        tables,
                        values,
                        // L-NOTETBL: the note numbers ride the context
                        // into the cell compositions.
                        notes,
                        math_names,
                        images,
                        // G3 (lotto 33, law L-ANCSHAPE-CELL): the
                        // shape services and the host seat of THIS
                        // cell - the collected shapes carry the
                        // seat's column origin (the geometric
                        // content-box left, not the text pad).
                        shapes: &mut cell_shapes,
                        seat: CellShapeSeat {
                            row: ri,
                            cell: ci,
                            column_left_rel_tw: start_tw + cell_margins.left.get(),
                            content_width_tw: width_tw - cell_margins.left.get(),
                        },
                        cond_run,
                        // C3c (law L-BTLR): the rotated cell flag.
                        rotated: turned.is_some(),
                        unleaded: false,
                        // G3 (L-TBLIND-UNIFIED): the mode gate rides
                        // the context into the nested compositions.
                        legacy_cellmar,
                        // L-NBSPGLUE (re-diagnosis): the modern-mode
                        // gate for the cell paragraphs' tails.
                        glue_modern,
                        // L-CELL-COMPRESS (T31x): the explicit >= 15 gate.
                        cell_compression,
                        numbering,
                        // G3 (law L-AUTOCONTRAST).
                        dark_cell,
                    },
                    section,
                    start_tw,
                    width_tw,
                    bt,
                    cell_margins,
                    // L-HALFPEN (R-39): the text stands at the cell margin
                    // from the border, or past half a thicker first one.
                    left_pad_tw,
                    inset_tw - left_pad_tw,
                    left_offset_tw,
                    page_right_rel,
                )?;
                let composed = ComposedTableCell {
                    span: cell.grid_span,
                    v_merge: cell.v_merge,
                    absent: cell.absent,
                    // G3 (law L-SOLIDSHD): the solid band wins over the fill
                    // and the conditional band (the w:fill never
                    // participates under solid).
                    shd: cell.solid_shd.or(cell.shd).or(band_shd),
                    borders,
                    v_align: cell.v_align,
                    rotated: turned.is_some(),
                    upward: None,
                    paragraphs,
                    blocks,
                };
                // C3c (G3, law L-VMERGE-HEIGHT, the L2-054
                // calibration probe): a restart cell whose region
                // continues below never grows the row's declared
                // height - LibreOffice keeps the table rows at the
                // plain cells' pitch (the probe: uniform 11.6 pt
                // rows under a two-paragraph host).
                let vmerge_host = cell.v_merge == VMerge::Restart
                    && table.rows.get(ri + 1).is_some_and(|below| {
                        let cells = below.cells.iter().map(|c| (c.grid_span, c.v_merge));
                        continues_at(cells, start)
                    });
                if !vmerge_host {
                    // G3 (laws L-CELL-EXIT-LEAD + L-TBLROW-STACK-bis):
                    // the mirror reads the same per-paragraph S lead
                    // as the layout twin, on every row.
                    height_tw = height_tw.max(cell_height(tables, &composed));
                }
                composed
            };
            cells.push(composed);
            column = end;
        }
        rows.push(ComposedTableRow {
            height_tw,
            cells,
            tr_height: row.tr_height,
            // G3 (law L-TBLHEADER-STYLE, verbale
            // `TMP\g3\wt-wrapcella\verbale.md` RED-2): the style's
            // firstRow condition can declare `w:trPr/w:tblHeader`
            // - row 0 of a table whose look selects firstRow gets
            // the flag exactly like a direct declaration (the T28c
            // repetition machine downstream is unchanged). The
            // L4-161 measurement: DHSCtable, 11 tripletta tables,
            // zero direct flags.
            tbl_header: row.tbl_header
                || (ri == 0 && look.first_row && conditional.first_row.tbl_header == Some(true)),
            cant_split: row.cant_split,
            border_top_tw: 0,
            cells_top_tw: 0,
            cells_own_top_tw: 0,
            own_border_top_tw: 0,
            border_bottom_tw: 0,
            cells_bottom_tw: 0,
            margin_top_tw: 0,
            margin_bottom_tw: 0,
        });
    }
    // T28k laws L3/L4/L6 + L-EMPTYROW-H: the per-row aggregates -
    // the top filetto is the max of the table side the row faces and
    // the row's boundary resolutions (for the rows below the first,
    // the conflict with the row above's bottoms - the
    // int_above_single probe); the OWN top drops that conflict (a
    // `nil` own top is 0) and feeds the atLeast declared box; the
    // margins are the max of the table values and the cells'
    // declared `w:tcMar` sides.
    let mut aggregates: Vec<RowAggregates> = Vec::with_capacity(rows.len());
    for (ri, row) in rows.iter().enumerate() {
        // C5c-bis: the boundary filetti computed before the cell
        // loop - the row's top reads its own boundary, the bottom
        // the next one (the departing condition's bottom owning
        // it, `nil` suppressing).
        let mut border_top_tw = side_pitch_tw(&boundaries[ri]);
        // G3 (law L-ENTRY-BT-BIS): the CELLS-only conflict max -
        // the same per-column conflicts the aggregate merges, with
        // NO unconditional table-side seed (the style's insideH
        // enters only through the per-cell inheritance the resolved
        // borders already carry; the L4-169 float: declared sz2
        // cells under an insideH sz4 - LibreOffice consumes 5, the
        // aggregate reads 10).
        let mut cells_top_tw = 0;
        // G3 (law L-ENTRY-BT-BIS, second seat): the cells' OWN top
        // max - conflict-less and seed-less (the atLeast box's own
        // term; the L4-169 residual below the first row).
        let mut cells_own_top_tw = 0;
        // L-EMPTYROW-H: the own top starts from the same table
        // side but never merges the row above's bottoms.
        let mut own_border_top_tw = side_pitch_tw(&boundaries[ri]);
        // T28s-bis stadio 2b: the row's effective bottom band - the
        // table side the row faces (`bottom` for the last row,
        // `insideH` otherwise) max the cells' direct bottoms. The
        // table-exit step of a following paragraph reserves this
        // band instead of the table-level pile (the REN3 outer
        // shape: table `none` + cell sz-4 filets).
        let mut border_bottom_tw = side_pitch_tw(&boundaries[ri + 1]);
        // G3 (law L-FLOAT-Y-ENTRY): the CELLS-only bottom max - no
        // table-side seed (the L4-169 `nil`+`nil` mutation: LO's
        // float-entry band reads 0 there, the aggregate keeps the
        // seeded side).
        let mut cells_bottom_tw = 0;
        let mut column = 0usize;
        for cell in &row.cells {
            let end = (column + cell.span.max(1) as usize).min(table.grid.len());
            own_border_top_tw = own_border_top_tw.max(side_pitch_tw(&cell.borders.top));
            let top = if ri == 0 {
                cell.borders.top.clone()
            } else {
                // The boundary conflict with the cell above
                // covering these columns.
                let above = rows[ri - 1]
                    .cells
                    .iter()
                    .scan(0usize, |ac, c| {
                        let s = (*ac).min(table.grid.len());
                        let e = (s + c.span.max(1) as usize).min(table.grid.len());
                        *ac = e;
                        Some((s, e, c))
                    })
                    .find(|(s, e, _)| *s < end && *e > column)
                    .and_then(|(s, _, c)| shown_bottom(&rows, ri - 1, s, c));
                stronger(&above, &cell.borders.top)
            };
            border_top_tw = border_top_tw.max(side_pitch_tw(&top));
            cells_top_tw = cells_top_tw.max(side_pitch_tw(&top));
            cells_own_top_tw = cells_own_top_tw.max(side_pitch_tw(&cell.borders.top));
            border_bottom_tw = border_bottom_tw.max(side_pitch_tw(&cell.borders.bottom));
            cells_bottom_tw = cells_bottom_tw.max(side_pitch_tw(&cell.borders.bottom));
            column = end;
        }
        let model = &table.rows[ri];
        // L-ROWMARGIN: a cell's own margin replaces the table's.
        let (margin_top, margin_bottom) = model
            .cells
            .iter()
            .map(|cell| {
                (
                    cell.cell_margins.top.unwrap_or(margins.top).get(),
                    cell.cell_margins.bottom.unwrap_or(margins.bottom).get(),
                )
            })
            .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
            .unwrap_or((margins.top.get(), margins.bottom.get()));
        aggregates.push(RowAggregates {
            border_top_tw,
            cells_top_tw,
            cells_own_top_tw,
            own_border_top_tw,
            border_bottom_tw,
            cells_bottom_tw,
            margin_top,
            margin_bottom,
        });
    }
    // A row with content carries the margins, an all-continue row
    // stays at zero (the region belongs to its restart row).
    for (ri, row) in rows.iter_mut().enumerate() {
        let agg = &aggregates[ri];
        row.border_top_tw = agg.border_top_tw;
        row.cells_top_tw = agg.cells_top_tw;
        row.cells_own_top_tw = agg.cells_own_top_tw;
        row.own_border_top_tw = agg.own_border_top_tw;
        row.border_bottom_tw = agg.border_bottom_tw;
        row.cells_bottom_tw = agg.cells_bottom_tw;
        row.margin_top_tw = agg.margin_top;
        row.margin_bottom_tw = agg.margin_bottom;
        if row.height_tw > 0 {
            row.height_tw += agg.margin_top + agg.margin_bottom;
        }
    }
    grow_regions(tables, &mut rows);
    for seat in upward_seats {
        let (ri, ci) = (seat.row, seat.cell);
        let last = ri + region_rows(&rows, ri, ci);
        let region: i32 = (ri..=last).map(|at| row_pitch(tables, &rows, at)).sum();
        let edges = rows[ri].border_top_tw + rows[ri].margin_top_tw + rows[last].margin_bottom_tw;
        // A row of rotated cells alone keeps one line of room.
        let bare = region <= edges;
        let along_tw = if bare { BARE_ROW_TW } else { region - edges };
        let shapes_before = cell_shapes.len();
        let (paragraphs, _) = compose_cell_blocks(
            table,
            &table.rows[ri].cells[ci],
            &mut CellContext {
                styles,
                store,
                shaper,
                fonts,
                tables,
                values,
                notes,
                math_names,
                images,
                shapes: &mut cell_shapes,
                seat: CellShapeSeat {
                    row: ri,
                    cell: ci,
                    column_left_rel_tw: seat.left_tw,
                    content_width_tw: seat.width_tw,
                },
                cond_run: seat.cond_run.clone(),
                // The box is the height already: nothing to widen.
                rotated: false,
                unleaded: seat.down,
                legacy_cellmar,
                glue_modern,
                cell_compression,
                numbering,
                dark_cell: seat.dark_cell,
            },
            section,
            0,
            along_tw,
            bt,
            seat.margins,
            0,
            0,
            left_offset_tw,
            page_right_rel,
        )?;
        for shape in &mut cell_shapes[shapes_before..] {
            shape.paragraph = 0;
        }
        let cell = &mut rows[ri].cells[ci];
        cell.paragraphs = upward_anchor(&paragraphs, &seat, bare)
            .into_iter()
            .collect();
        cell.blocks = (0..cell.paragraphs.len())
            .map(CellBlock::Paragraph)
            .collect();
        cell.upward = Some(UpwardText {
            width_tw: seat.width_tw,
            down: seat.down,
            paragraphs,
        });
    }
    // T22b: the host-cell geometry of a nested table, in the
    // HOST's border-edge coordinates (the host's grid origin):
    // the content-box left (`start + the cell's own left margin`,
    // law L1) and the right border edge of the cell (`start +
    // width + bt`, law LN2). `table_flow` folds the nested
    // table's own indent into the LN1 left edge. T28h: a FLOATING
    // nested table carries no host clip - its geometry is the
    // `floating` pair (the clamped cell-box left and `tblpY`).
    let host_cell_rel = if floating.is_some() {
        None
    } else {
        host.map(|(start_tw, width_tw, host_bt, host_left)| {
            (start_tw + host_left, start_tw + width_tw + host_bt)
        })
    };
    let composed = ComposedTable {
        section,
        grid,
        resolution,
        rows,
        host_cell_rel,
        left_offset_tw,
        align_extra_tw,
        floating,
        top_float: None,
        cell_shapes,
    };
    let index = tables.len();
    tables.push(composed);
    Ok(Some(index))
}

/// Scales a declared grid to a percentage of the text column (T28n,
/// laws W1-W3 measured on the golden master): the 50ths value
/// FLOORS to whole percent (LO quantizes: 4929 == 4900, 4875 ==
/// 4850), the width is that share of `available` rounded to the
/// twip, and the columns scale proportionally (see
/// [`scale_grid_to`]).
fn scale_grid(grid: &[Twips], raw: u32, available: i32) -> Vec<Twips> {
    let sum: i64 = grid.iter().map(|g| i64::from(g.get())).sum();
    if sum <= 0 {
        return grid.to_vec();
    }
    // W1: whole percent, floor.
    let eff = i64::from(raw / 50);
    // W2: eff% of the text column, rounded down (R-41). C3c (G3, law
    // L-PCTCAP, L3-072): a declaration ABOVE 100% does not grow
    // the table past the text column - the width CAPS at the
    // filo (the probe: a half-width grid at 105% and a full-width
    // grid at 105% both land at the filo; 50% scales normally).
    // L3-072 declares 5273 pct (105.46%) over a grid that already
    // sums to the filo - the uncapped scaling drifted every
    // column by +5.4%.
    let width = (eff * i64::from(available) / 100).min(i64::from(available));
    // W3: proportional boundaries.
    scale_grid_to(grid, width)
}

/// The automatic spacing terms a list item brings to its lower boundary
/// (R-04 par. 4.8, law L-LISTAUTO).
#[derive(Debug, Clone, Copy)]
struct ListAuto {
    before: bool,
    after: bool,
}

/// What an automatic space is worth in this document (R-04 par. 4.7).
#[derive(Debug, Clone, Copy)]
struct HtmlSpace {
    tw: i32,
    /// `w:doNotUseHTMLParagraphAutoSpacing`: the two spaces of a
    /// boundary add up (L-SPACINGSUM).
    sum: bool,
}

impl HtmlSpace {
    fn of(document: &Document) -> Self {
        let sum = document.do_not_use_html_paragraph_auto_spacing;
        let tw = if sum {
            100
        } else if document.web_view {
            49
        } else {
            280
        };
        Self { tw, sum }
    }
}

/// The spacing of one paragraph while its automatic terms settle.
#[derive(Debug, Clone)]
pub struct AutoTerms {
    num_id: Option<u32>,
    before_auto: Option<bool>,
    after_auto: Option<bool>,
    before_tw: i32,
    after_tw: i32,
}

/// Decides which spacing terms die between two items of one list (R-04
/// par. 4.8, law L-LISTAUTO). The upper item rules: its automatic
/// attributes count where it declares one itself, else in its style. Its
/// `after` dies with an automatic after, the next `before` with an
/// automatic before when the two share the style. A term whose attribute
/// is present dies later, so a kept one stays as a plain declared space.
/// `upper` holds the list, the attributes and whether the style is the
/// same.
fn settle_list_terms(
    terms: &mut AutoTerms,
    direct: &ParagraphProps,
    resolved: &ParagraphProps,
    html_space_tw: i32,
    upper: Option<(Option<u32>, ListAuto, bool)>,
) -> ListAuto {
    let source = if direct.before_autospacing.is_some() || direct.after_autospacing.is_some() {
        direct
    } else {
        resolved
    };
    let own = ListAuto {
        before: source.before_autospacing.is_some(),
        after: source.after_autospacing.is_some(),
    };
    let Some(list) = terms.num_id.filter(|id| *id != 0) else {
        return own;
    };
    if !own.after && terms.after_auto.take() == Some(true) && direct.spacing_after.is_none() {
        terms.after_tw = html_space_tw;
    }
    if let Some((num_id, auto, same_style)) = upper
        && num_id == Some(list)
    {
        let declared = direct.spacing_before.is_some() || resolved.before_autospacing.is_some();
        if (auto.before && declared && same_style) || direct.before_autospacing == Some(true) {
            terms.before_auto.get_or_insert(false);
        } else if terms.before_auto.take() == Some(true) {
            terms.before_tw = html_space_tw;
        }
    }
    own
}

/// [`settle_list_terms`] for a paragraph of the body.
fn settle_list_autospacing(
    flow: &mut ParagraphFlow,
    direct: &ParagraphProps,
    resolved: &ParagraphProps,
    html_space_tw: i32,
    previous: Option<(&ParagraphFlow, ListAuto)>,
) -> ListAuto {
    let mut terms = AutoTerms {
        num_id: flow.num_id,
        before_auto: flow.before_autospacing,
        after_auto: flow.after_autospacing,
        before_tw: flow.spacing_before_tw,
        after_tw: flow.spacing_after_tw,
    };
    let upper = previous
        .filter(|(upper, _)| upper.section == flow.section)
        .map(|(upper, auto)| (upper.num_id, auto, upper.style_key == flow.style_key));
    let own = settle_list_terms(&mut terms, direct, resolved, html_space_tw, upper);
    flow.before_autospacing = terms.before_auto;
    flow.after_autospacing = terms.after_auto;
    flow.spacing_before_tw = terms.before_tw;
    flow.spacing_after_tw = terms.after_tw;
    own
}

/// The spacing between the paragraphs of a cell (L-CELLAUTO, R-04 par.
/// 4.9): the laws of the body, on top of which an automatic space
/// vanishes against the edges of the cell - below a list item it stays.
fn settle_cell_spacing(
    paragraphs: &mut [ComposedCellParagraph],
    blocks: &[CellBlock],
    html: HtmlSpace,
) {
    let settled = |auto: Option<bool>, tw: i32| if auto == Some(true) { html.tw } else { tw };
    for (at, block) in blocks.iter().enumerate() {
        let CellBlock::Paragraph(index) = *block else {
            continue;
        };
        let terms = paragraphs[index].auto.clone();
        let mut before = settled(terms.before_auto, terms.before_tw);
        let mut after = settled(terms.after_auto, terms.after_tw);
        if at == 0 && terms.before_auto == Some(true) && !html.sum {
            before = 0;
        }
        let in_list = terms.num_id.is_some_and(|id| id != 0);
        if at + 1 == blocks.len() && terms.after_auto == Some(true) && !html.sum && !in_list {
            after = 0;
        }
        let same_list = |other: usize| match blocks.get(other) {
            Some(CellBlock::Paragraph(other)) => {
                in_list && paragraphs[*other].auto.num_id == terms.num_id
            }
            _ => false,
        };
        if at > 0 && same_list(at - 1) && terms.before_auto.is_some() {
            before = 0;
        }
        if same_list(at + 1) && terms.after_auto.is_some() {
            after = 0;
        }
        paragraphs[index].spacing_before_tw = before;
        paragraphs[index].spacing_after_tw = after;
    }
    if !html.sum {
        return;
    }
    // The boundary of a cell takes the larger space: under the sum the
    // upper paragraph carries both.
    for pair in blocks.windows(2) {
        let (CellBlock::Paragraph(upper), CellBlock::Paragraph(lower)) = (&pair[0], &pair[1])
        else {
            continue;
        };
        let (upper, lower) = (*upper, *lower);
        let contextual = paragraphs[upper].contextual_spacing
            && paragraphs[upper].style_id == paragraphs[lower].style_id;
        if !contextual {
            let before = std::mem::take(&mut paragraphs[lower].spacing_before_tw);
            paragraphs[upper].spacing_after_tw += before;
        }
    }
}

/// The width of a table that declares none (law L-COLREL, R-41): the
/// sum of its grid goes up to a whole hundredth of a millimetre (127 of
/// them are 72 twips) and comes back to the nearest twip.
fn automatic_width_tw(sum: i64) -> i64 {
    let hundredths = (sum * 127 + 71) / 72;
    (hundredths * 72 * 2 + 127) / (127 * 2)
}

/// Lays a declared grid on an absolute width: its own sum, or the
/// `tblW` of a dxa declaration below it (G3 L-TBLW-SCALE), or the
/// percentage of T28n W3. The boundaries are kept in ten-thousandths of
/// the table, rounded, and come back to twips rounding down (law
/// L-COLREL, R-41).
fn scale_grid_to(grid: &[Twips], width: i64) -> Vec<Twips> {
    let sum: i64 = grid.iter().map(|g| i64::from(g.get())).sum();
    if sum <= 0 {
        return grid.to_vec();
    }
    let mut out = Vec::with_capacity(grid.len());
    let mut cum: i64 = 0;
    let mut prev: i64 = 0;
    for g in grid {
        cum += i64::from(g.get());
        let relative = (2 * cum * 10_000 + sum) / (2 * sum);
        let bound = relative * width / 10_000;
        out.push(Twips::new((bound - prev) as i32));
        prev = bound;
    }
    out
}

/// Reshapes one composed table into the paginator's flow input
/// (I-06 amendment, T17d; T28k: the per-row laws). The rows carry
/// their own top filetto (law L3/L4: the max of the table side and
/// the row's resolved cell tops) and their aggregated margins (law
/// L6), the left offset places the border edge at `tblInd` minus
/// the FIRST cell's left margin (law L7), and the cell paragraphs
/// travel with their flow lines only - the placement lines stay
/// with `ComposedTable` for the render (T17e).
fn table_flow(composed: &ComposedTable) -> TableFlow {
    // T28j law L3: the bottom band reads the `bottom` border (the
    // exit pile law).
    let border_bottom_tw = side_border_tw(&composed.resolution.borders.bottom);
    // T22b (laws LN1/LN2): the nested geometry travels host-edge
    // relative - the LN1 left edge is the host cell's content-box
    // left shifted by the nested table's own indent, the LN2 clip
    // is the host cell's right border edge as composed. T28h: a
    // floating nested table carries the CLAMPED cell-box left
    // (law L3) - its clip is a placeholder the placement branch
    // never reads (law L3b: unclipped).
    let nested = match (composed.host_cell_rel, composed.floating) {
        (_, Some((left_rel, _))) => Some(NestedGeometry {
            left_rel_tw: left_rel,
            clip_rel_tw: 0,
        }),
        (Some((content_left, right_edge)), None) => Some(NestedGeometry {
            left_rel_tw: content_left
                + composed.resolution.indent.map(|tw| tw.get()).unwrap_or(0)
                + composed.align_extra_tw,
            clip_rel_tw: right_edge,
        }),
        (None, None) => None,
    };
    let floating_y_tw = composed.floating.map(|(_, tblp_y)| tblp_y);
    // T28x-f: the top-level floating offsets travel to the layout
    // (laws TF1/TF2).
    let top_float = composed.top_float;
    // G3 (law L-ENTRY-BT): the opening anchor's filetto - the row-0
    // cells' effective top max (a declared side verbatim, an absent
    // side inherits the table top); the table-side top alone never
    // consumes vertical room in LibreOffice, so it stays out of
    // this term whenever every row-0 cell declares below it.
    let entry_bt_tw = composed
        .rows
        .first()
        .map(|row| {
            row.cells
                .iter()
                .map(|cell| side_pitch_tw(&cell.borders.top))
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0);
    // T28k law L6: the row margins aggregate per row (filled by
    // `compose_table`, which sees the model-side declarations).
    let _margins = composed.resolution.cell_margins;
    TableFlow {
        section: composed.section,
        border_bottom_tw,
        left_offset_tw: composed.left_offset_tw,
        grid: composed.grid.iter().map(|tw| tw.get()).collect(),
        floating_y_tw,
        top_float,
        entry_bt_tw,
        rows: composed
            .rows
            .iter()
            .enumerate()
            .map(|(ri, row)| TableRowFlow {
                tr_height: row.tr_height,
                tbl_header: row.tbl_header,
                cant_split: row.cant_split,
                // L-ROWCHAIN: measured on tables in the flow only.
                keep_with_next: top_float.is_none()
                    && row
                        .cells
                        .first()
                        .and_then(|cell| cell.paragraphs.first())
                        .is_some_and(|paragraph| paragraph.keep_with_next),
                border_top_tw: row.border_top_tw,
                cells_top_tw: row.cells_top_tw,
                cells_own_top_tw: row.cells_own_top_tw,
                own_border_top_tw: row.own_border_top_tw,
                border_bottom_tw: row.border_bottom_tw,
                cells_bottom_tw: row.cells_bottom_tw,
                margin_top_tw: row.margin_top_tw,
                margin_bottom_tw: row.margin_bottom_tw,
                // L-EMPTYSPLIT (R-32): a cell with marks only; the one a
                // vertical merge covers has no paragraphs at all.
                has_empty_cell: row.cells.iter().any(is_blank),
                // L-TBLROW-112 (G-1 anchor footprint): the margin-relative
                // in-cell anchors of this row carry their box - the row
                // measures at least posOffsetV + extent. Paragraph-relative
                // anchors are a declared gap (unmeasured definition).
                anchor_footprint_tw: composed
                    .cell_shapes
                    .iter()
                    .filter(|shape| shape.row == ri)
                    .filter(|shape| {
                        shape.position.v_relative == docx_model::TextboxRelative::Margin
                    })
                    .map(|shape| shape.position.top_tw + shape.position.height_tw)
                    .max(),
                cells: row
                    .cells
                    .iter()
                    .enumerate()
                    .map(|(ci, cell)| TableCellFlow {
                        paragraphs: cell
                            .paragraphs
                            .iter()
                            .map(|paragraph| CellParagraphFlow {
                                ink_exceed_tw: paragraph.ink_exceed_tw,
                                widow_control: paragraph.widow_control,
                                line_rule: paragraph.line_rule,
                                spacing_before_tw: paragraph.spacing_before_tw,
                                spacing_after_tw: paragraph.spacing_after_tw,
                                border_bottom: paragraph.border_bottom.clone(),
                                lines: paragraph.flow_lines.clone(),
                                // L-NOTETBL: the cell lines' note
                                // flows ride the layout input.
                                note_flows: paragraph.note_flows.clone(),
                                // G3 (law L-TBLROW-STACK-bis): the
                                // paragraph's own style-chain single.
                                lead_single_tw: paragraph.lead_single_tw,
                                contextual_spacing: paragraph.contextual_spacing,
                                style_id: paragraph.style_id.clone(),
                            })
                            .collect(),
                        blocks: cell.blocks.clone(),
                        v_align: cell.v_align,
                        // C3c (L-VMERGE-VALIGN): the restart owns a
                        // region when the row immediately below
                        // continues it (regions are contiguous).
                        vmerge_host: cell.v_merge == VMerge::Restart
                            && composed
                                .rows
                                .get(ri + 1)
                                .is_some_and(|below| row_continues(&row.cells, ci, below)),
                        vmerge_rows: covered_rows(&composed.rows, ri, ci),
                        blank: is_blank(cell),
                        opens_blank: opens_blank(cell),
                    })
                    .collect(),
            })
            .collect(),
        nested,
    }
}

/// Composes one cell's content blocks (T22b, laws LN3/LN4): the
/// paragraphs and the nested tables in document order. A nested
/// table composes on its declared grid (LN1) and interns BEFORE
/// its host; the empty paragraph immediately after an interned
/// table collapses to zero height (LN4, the measured Word
/// behavior on leg-10 - the discriminator is the interned table
/// block, so a grid-less nested keeps the following paragraph).
/// A `gridSpan` cell composes at the spanned width.
// T28j: the resolved cell margins join the signature (law L5) -
// the `place_row_lines` precedent: the bundle would hide the
// geometry laws the tests pin one by one.
#[allow(clippy::too_many_arguments)]
fn compose_cell_blocks(
    table: &Table,
    cell: &TableCell,
    ctx: &mut CellContext<'_, '_, '_>,
    section: usize,
    start_tw: i32,
    width_tw: i32,
    host_bt: i32,
    margins: docx_styles::CellMargins,
    // L-HALFPEN (R-39): the effective LEFT padding of the content box,
    // `max(cm, f/2)`, `f` the table's first left border.
    left_pad_tw: i32,
    // G3 (law L-FILETTO-RSIDE): the effective RIGHT padding of the
    // wrap room - `cm_l + cm_r - left_pad` in legacy mode and for
    // floats; from mode 15 on in-flow
    // `max(cm_l + cm_r, f_l/2 + 5) - left_pad` (the left
    // pad shifts the pen without narrowing the room, herm10/herm11 -
    // a fat left filetto with small cellMar drives it NEGATIVE: the
    // room then extends past the border box, as measured).
    right_pad_tw: i32,
    host_left_offset: i32,
    page_right_rel: i32,
) -> Result<(Vec<ComposedCellParagraph>, Vec<layout::CellBlock>), EngineError> {
    // T28j law L5: the cell content box reads the resolved margins
    // (the old hardcoded 108/216 was the corpus-specialized case -
    // the corpus chain carries exactly 0/108/0/108, so the bytes
    // there do not move).
    let box_left_tw = start_tw + left_pad_tw;
    let box_width_tw = (width_tw - left_pad_tw - right_pad_tw).max(0);
    let width_pt = box_width_tw as f64 / 20.0;
    let mut paragraphs = Vec::new();
    let mut blocks = Vec::new();
    // LN4: whether the previous content block was an interned
    // nested table - the empty paragraph that follows collapses.
    let mut after_table = false;
    let mut list_auto: Option<ListAuto> = None;
    for (at, block) in cell.content.iter().enumerate() {
        if let Block::Paragraph(paragraph) = block {
            if after_table && paragraph_collapses(paragraph, ctx.values) {
                // LN4: the paragraph disappears from both the
                // paragraphs and the blocks - it owns no line.
                after_table = false;
                continue;
            }
            after_table = false;
            let upper = match blocks.last() {
                Some(CellBlock::Paragraph(_)) => paragraphs.last().zip(list_auto),
                _ => None,
            };
            let (composed, list) = compose_cell_paragraph(
                table,
                paragraph,
                // G3 (lotto 33, law L-ANCSHAPE-CELL): the paragraph's
                // index into the cell's composed paragraphs - the
                // collected anchored shapes carry it as their host
                // seat.
                paragraphs.len(),
                ctx,
                box_left_tw,
                box_width_tw,
                width_pt,
                upper,
                at + 1 == cell.content.len(),
            )?;
            list_auto = Some(list);
            blocks.push(layout::CellBlock::Paragraph(paragraphs.len()));
            paragraphs.push(composed);
        } else if let Block::Table(nested) = block {
            // T28h: a nested table with an in-vocabulary `w:tblpPr`
            // FLOATS - it composes without the host clip, at the
            // host cell's BOX left clamped to the page's right edge
            // (law L3), and the trailing paragraph does NOT collapse
            // (law L4: the push predicate is the layout's).
            if let Some(floating_props) = &nested.props.floating {
                let tblp_y = floating_props.tblp_y.get();
                let width: i32 = nested.grid.iter().map(|g| g.get()).sum();
                // Law L3: the cell's grid-column start (the box
                // left); a table that would pass the page's right
                // edge shifts left to touch it.
                let mut left_rel = start_tw;
                if host_left_offset + left_rel + width > page_right_rel {
                    left_rel = page_right_rel - width - host_left_offset;
                }
                if let Some(index) = compose_table(
                    nested,
                    section,
                    ctx.styles,
                    ctx.store,
                    ctx.shaper,
                    &mut *ctx.fonts,
                    None,
                    page_right_rel,
                    Some((left_rel, tblp_y)),
                    None,
                    None,
                    ctx.values,
                    // L-NOTETBL: the nested compositions carry the
                    // note numbers through.
                    ctx.notes,
                    ctx.legacy_cellmar,
                    ctx.glue_modern,
                    ctx.cell_compression,
                    &mut *ctx.tables,
                    &mut *ctx.math_names,
                    &mut *ctx.images,
                    &mut *ctx.numbering,
                )? {
                    blocks.push(layout::CellBlock::Table(index));
                    // T28o law O1 (errata of the T28m M3c): the
                    // EMPTY trailing paragraph collapses only when
                    // the BESIDE LANE is positive - the cell content
                    // width past the float and its fromText band
                    // (`cell - right margin - float - rightFromText`).
                    // Without a lane (the acts: float 5666 +
                    // fromText 180 in a 5781 cell) the paragraph
                    // pushes below the footprint and reserves its
                    // stack - the T28h L4 push of the layout. A
                    // trailing paragraph WITH TEXT always pushes
                    // (M3a beside-wrap stays a declared lacuna).
                    let float_width: i32 = nested.grid.iter().map(|g| g.get()).sum();
                    let lane = width_tw
                        - margins.right.get()
                        - float_width
                        - floating_props
                            .right_from_text
                            .map(|tw| tw.get())
                            .unwrap_or(0);
                    after_table = lane > 0;
                } else {
                    // A float that did not intern (the honest
                    // reason stays) collapses nothing after it.
                    after_table = false;
                }
            } else {
                // T22b: the nested table composes on the declared
                // grid and interns before this table - the host
                // reserves its own index only after the
                // composition returns. A grid-less nested composes
                // nothing (the parser's honest reason stays) and
                // the paragraph that follows does not collapse. T28j:
                // the host tuple carries this table's own left margin
                // (law L1: the LN1 content-box left).
                let host = Some((start_tw, width_tw, host_bt, margins.left.get()));
                match compose_table(
                    nested,
                    section,
                    ctx.styles,
                    ctx.store,
                    ctx.shaper,
                    &mut *ctx.fonts,
                    host,
                    page_right_rel,
                    None,
                    None,
                    None,
                    ctx.values,
                    // L-NOTETBL: the nested compositions carry the
                    // note numbers through.
                    ctx.notes,
                    ctx.legacy_cellmar,
                    ctx.glue_modern,
                    ctx.cell_compression,
                    &mut *ctx.tables,
                    &mut *ctx.math_names,
                    &mut *ctx.images,
                    &mut *ctx.numbering,
                )? {
                    Some(index) => {
                        blocks.push(layout::CellBlock::Table(index));
                        // L-NESTTAIL: only the paragraph that closes
                        // the cell collapses.
                        after_table = at + 2 == cell.content.len();
                    }
                    None => after_table = false,
                }
            }
        }
    }
    settle_cell_spacing(&mut paragraphs, &blocks, ctx.numbering.html_space);
    crate::cell_box::settle_boxes(&mut paragraphs, &blocks);
    Ok((paragraphs, blocks))
}

/// Whether a paragraph would compose to pilcrow lines only (the
/// LN4 emptiness discriminator): every chunk empty and no image -
/// the same condition that routes the walk to the pilcrow path.
/// DOCX-NEW causa 16: a placeholder that resolves to live text (a
/// part PAGE cell) is NOT empty - the values the caller carries
/// decide, mirroring `compose_cell_paragraph`. A tab or a line break is
/// content too (L-NESTTAIL).
fn paragraph_collapses(paragraph: &Paragraph, values: Option<FieldValues>) -> bool {
    let filled = |run: &docx_model::Run| {
        run.content
            .iter()
            .any(|content| matches!(content, RunContent::Tab | RunContent::Break(_)))
    };
    if paragraph.runs.iter().any(filled) {
        return false;
    }
    segments_with(paragraph, values.as_ref(), None, false, true)
        .iter()
        .all(|segment| {
            segment.image.is_none()
                && segment.math.is_none()
                && segment
                    .chunks
                    .iter()
                    // G3 (law L-FORMCHECK): a checkbox chunk is visible
                    // content - the atom owns a line of its own.
                    .all(|chunk| chunk.text.is_empty() && chunk.checkbox.is_none())
        })
}

/// The tab stops of a cell paragraph (law L-CELLTAB, R-34), at the
/// absolute x the cell lines carry.
struct CellStops {
    left: Vec<TabStop>,
    center: Vec<TabStop>,
    right: Vec<TabStop>,
    /// How many tabs surely land inside the cell: `None` when no declared
    /// stop falls past it.
    limit: Option<usize>,
}

impl CellStops {
    /// The declared stops measured from the content edge, the paragraph's
    /// own indent, then the default grid.
    fn new(tabs: &[TabStop], left_tw: i32, width_tw: i32, indent_tw: i32, grid_tw: i32) -> Self {
        let inside: Vec<TabStop> = tabs
            .iter()
            .filter(|stop| stop.position.get() <= width_tw)
            .copied()
            .collect();
        let limit = (inside.len() < tabs.len()).then_some(inside.len());
        let tabs = inside;
        let of = |alignment: TabAlignment| -> Vec<TabStop> {
            tabs.iter()
                .filter(|stop| stop.alignment == alignment)
                .map(|stop| TabStop {
                    position: Twips::new(left_tw + stop.position.get()),
                    ..*stop
                })
                .collect()
        };
        let mut left = of(TabAlignment::Left);
        let stop_at = |pos: i32| TabStop {
            position: Twips::new(left_tw + pos),
            alignment: TabAlignment::Left,
            leader: None,
        };
        if indent_tw > 0 {
            left.push(stop_at(indent_tw));
        }
        if limit.is_none() {
            let last_tw = tabs.iter().map(|stop| stop.position.get()).max();
            let last_tw = last_tw.unwrap_or(indent_tw.max(0));
            left.extend(
                (1..)
                    .map(|k| k * grid_tw)
                    .take_while(|pos| *pos <= width_tw + grid_tw)
                    .filter(|pos| *pos > last_tw)
                    .map(stop_at),
            );
        }
        Self {
            limit,
            left,
            center: of(TabAlignment::Center),
            right: of(TabAlignment::Right),
        }
    }

    /// Whether every tab of the segment stays inside the cell.
    fn hold(&self, chunks: &[Chunk<'_>]) -> bool {
        self.limit
            .is_none_or(|limit| chunks.iter().filter(|chunk| chunk.tab).count() <= limit)
    }
}

/// Whether a tab of the segment moves some text (no note, no positional
/// tab: those keep their own path).
fn tabs_before_text(chunks: &[Chunk<'_>]) -> bool {
    chunks
        .iter()
        .all(|chunk| chunk.note.is_none() && chunk.ptab.is_none())
        && chunks
            .iter()
            .skip_while(|chunk| !chunk.tab)
            .any(|chunk| !chunk.tab && (!chunk.text.trim().is_empty() || chunk.checkbox.is_some()))
}

/// The boxes of a page from the lowest to the highest (L-ZORDER, R-17);
/// equal heights keep the order of the document.
fn stacked(textboxes: &[layout::Textbox]) -> Vec<&layout::Textbox> {
    let mut order: Vec<_> = textboxes.iter().collect();
    order.sort_by_key(|textbox| textbox.position.z_index);
    order
}

/// A box after a quarter turn (L-BOXTURN, R-17): the outline turns around
/// its centre, the text stays upright on the width it had and starts from
/// the corner of the turned outline. Any other angle is a declared lacuna.
fn turned(mut shape: pdf_out::RenderTextbox, rotation: i64) -> Vec<pdf_out::RenderTextbox> {
    const QUARTER: i64 = 90 * 60_000;
    if !matches!(rotation.rem_euclid(4 * QUARTER), q if q == QUARTER || q == 3 * QUARTER) {
        return vec![shape];
    }
    let shift = (shape.width_tw.get() - shape.height_tw.get()) / 2;
    shape.x_tw = Twips::new(shape.x_tw.get() + shift);
    shape.y_tw = Twips::new(shape.y_tw.get() - shift);
    let outline = pdf_out::RenderTextbox {
        width_tw: shape.height_tw,
        height_tw: shape.width_tw,
        lines: Vec::new(),
        ..shape.clone()
    };
    shape.fill = None;
    shape.stroke = None;
    vec![outline, shape]
}

/// The start of a numbered paragraph outside the body: the number, the
/// box its first line breaks against and the x of the number.
struct NumberStart {
    marker: Option<MarkerRun>,
    first: Option<FirstLineBox>,
    marker_x_tw: i32,
}

/// The numbering of a paragraph of a text box or of a note. `mark` is the
/// mark of a note, which takes the place of the number (L-NOTENUM, R-27):
/// the number counts, the text starts at the indent or behind the mark.
fn number_start(
    walk: &Walk<'_>,
    resolved: &ParagraphProps,
    thread: &Thread,
    mark: Option<MarkerRun>,
    numbering: &mut CellNumbering<'_>,
    table: &mut FontTable,
) -> Result<NumberStart, EngineError> {
    // L-TXBX-MARK (G3, the A4 half of L-TXBX-PAR): the numbering of
    // this box paragraph - the counter update and the marker of its
    // first line, the body walk's T16c/T28i machinery mirrored
    // verbatim (the cell precedent L-CELLMARK). The counters are the
    // BOX's own (the part precedent, declared unmeasured on the
    // golden): a fresh map per textbox, the body's document-wide
    // sequence never leaks in. A DECIMAL (or letter/roman) level
    // counts; a BULLET level renders its literal lvlText; everything
    // else - any other format, an empty bullet lvlText, a level the
    // abstract does not define - keeps the honest reason at the
    // textbox's location. A dangling numId (T12f) touches nothing
    // here.
    let mut marker: Option<MarkerRun> = None;
    // The synthetic first-line box of the numbered paragraph (the
    // tab pen, L-NUMTAB mirrored) and the marker's x in walk
    // coordinates.
    let mut numbering_first: Option<FirstLineBox> = None;
    let mut marker_x_tw: i32 = 0;
    let mut numbering_suffix = NumberSuffix::Tab;
    let mut numbering_tab_stop: Option<i32> = None;
    if let Some(num) = resolved.numbering.filter(|n| n.num_id != 0)
        && let Some(instance) = walk.styles.numbering_instance(num.num_id)
    {
        let ilvl = num.level;
        let format = instance.levels.get(&ilvl).map(|level| &level.num_fmt);
        let counts = format.is_some_and(NumberingFormat::is_counter);
        let bullet = matches!(format, Some(NumberingFormat::Bullet))
            && instance
                .levels
                .get(&ilvl)
                .is_some_and(|level| !level.lvl_text.is_empty());
        let literal = matches!(format, Some(NumberingFormat::Literal));
        if counts || bullet || literal {
            let level = &instance.levels[&ilvl];
            // Law L-SHAREDCOUNTER on the box's own map: the counters
            // live on the abstract, the box's paragraphs continue
            // one sequence; a startOverride resets it at its numId's
            // first use of the level.
            let counters = numbering.counters.entry(instance.abstract_id).or_default();
            let value = next_number(counters, numbering.fired_resets, instance, num.num_id, ilvl);
            marker = walk.marker(instance, ilvl, value, counters, table)?;
            numbering_suffix = level.suffix;
            numbering_tab_stop = level.tab_stop_tw.map(|stop| stop.get());
            // Use-then-increment, the levels below start again (law L2);
            // a `none` level and a bullet do the same (L-NONE-RESET,
            // L-SKIPLVL, R-05).
            advance_number(counters, ilvl, value);
            if marker.is_none() && !level.lvl_text.is_empty() {
                // The level text references a level the instance
                // does not define: honest. An EMPTY lvlText (law
                // L-EMPTYMARK) shapes to nothing by design.
                push_reason_once(
                    &mut numbering.reasons,
                    Feature::Other("numbering: marker".to_string()),
                    &numbering.location,
                );
            }
        } else {
            let name = match format {
                Some(NumberingFormat::Bullet) => "bullet".to_string(),
                Some(NumberingFormat::Other(raw)) => raw.clone(),
                _ => "none".to_string(),
            };
            push_reason_once(
                &mut numbering.reasons,
                Feature::Other(format!("numbering: {name}")),
                &numbering.location,
            );
        }
    }
    // L-NUMTAB mirrored (the body law, thread-relative coordinates -
    // the wrap origin is the box's content border): the tab pen of
    // the numbered first line - where the text after the marker
    // starts and what it wraps against. The pen is the FIRST STOP
    // past the marker's pen end: the implicit stop at `left` when
    // the marker fits its zone, else the first stop of the default
    // grid `k * defaultTabStop` (the document's declaration, the
    // 709 tw LibreOffice metric fallback when absent). `w:suff`
    // decides the separator (the body law).
    let is_mark = mark.is_some();
    if let Some(mark) = mark {
        let x_offset_tw = marker.map_or(0, |number| number.x_offset_tw);
        marker = Some(MarkerRun {
            x_offset_tw,
            ..mark
        });
    }
    let label = walk.number_label(marker.as_ref(), numbering_suffix, resolved.numbering, table)?;
    if let Some(label) = label {
        let left = thread.left_tw;
        marker_x_tw = left + label.offset_tw;
        let dts = numbering.default_tab_stop.filter(|v| *v > 0).unwrap_or(709) as i32;
        let pen = if is_mark {
            (marker_x_tw + label.advance_tw).max(left)
        } else {
            label.text_start_tw(resolved, left, numbering_tab_stop, dts)
        };
        // The pen never leaves the thread box (declared edge, zero
        // measured instances).
        let pen = pen.min(left + thread.width_tw);
        let first_width_tw = thread.width_tw - (pen - left);
        numbering_first = Some(FirstLineBox {
            left_tw: pen,
            width_tw: first_width_tw,
            width_pt: first_width_tw as f64 / 20.0,
        });
    }
    Ok(NumberStart {
        marker,
        first: numbering_first,
        marker_x_tw,
    })
}

/// Puts the lines of the sections with a document grid on it (law
/// L-GRIDBOX, R-37), and turns the grid off for the paginator.
fn snap_to_grid(mut layout: LayoutDocument) -> LayoutDocument {
    let pitches: Vec<Option<i32>> = layout
        .sections
        .iter_mut()
        .map(|section| section.grid_line_pitch_tw.take().filter(|pitch| *pitch > 0))
        .collect();
    let pitch_of = |section: usize| pitches.get(section).copied().flatten();
    for paragraph in &mut layout.paragraphs {
        if let Some(pitch) = pitch_of(paragraph.section) {
            snap_lines(&mut paragraph.lines, &mut paragraph.line_rule, pitch);
        }
    }
    for table in &mut layout.tables {
        if let Some(pitch) = pitch_of(table.section) {
            for row in &mut table.rows {
                for paragraph in row.cells.iter_mut().flat_map(|cell| &mut cell.paragraphs) {
                    snap_lines(&mut paragraph.lines, &mut paragraph.line_rule, pitch);
                }
            }
        }
    }
    layout
}

/// Each line grows to whole grid cells, its text in the middle.
fn snap_lines(lines: &mut [LineFlow], line_rule: &mut LineRule, pitch_tw: i32) {
    // On the grid less than the single is the single (`sonda497.py`).
    let below_single = matches!(*line_rule, LineRule::Auto { line } if (0..240).contains(&line));
    if below_single {
        *line_rule = LineRule::Auto { line: 240 };
    }
    let rule = *line_rule;
    let floor_tw = match rule {
        LineRule::Auto { line } if line >= 240 => 0,
        // A minimum of zero leaves the grid (`sonda496.py`).
        LineRule::AtLeast { twips } if twips > 0 => twips,
        _ => return,
    };
    for line in lines {
        let starts_with_image = line.image_height_tw.is_some();
        let metrics = &mut line.metrics;
        if starts_with_image {
            if below_single {
                // The height the rule would have scaled.
                metrics.single_tw = 0;
            }
            snap_image_line(metrics, rule, pitch_tw, floor_tw);
            continue;
        }
        let natural_tw = round_twips(metrics.ascent_pt + metrics.descent_pt);
        let cells = natural_tw.saturating_add(pitch_tw - 1) / pitch_tw;
        let box_tw = cells.max(1).saturating_mul(pitch_tw).max(floor_tw);
        // Whole twips: the odd one goes below (`sonda271.py`).
        let spare_tw = box_tw - natural_tw;
        let above_tw = spare_tw.div_euclid(2);
        let above_pt = f64::from(above_tw) / 20.0;
        metrics.ascent_pt += above_pt;
        metrics.ambient_ascent_pt += above_pt;
        metrics.descent_pt += f64::from(spare_tw - above_tw) / 20.0;
        metrics.single_tw = metrics.single_tw.max(floor_tw);
    }
}

/// A line that starts with an image grows to whole grid cells with the
/// image at the top (`sonda494.py`); only the room a minimum height leaves
/// is halved.
fn snap_image_line(metrics: &mut LineMetrics, rule: LineRule, pitch_tw: i32, floor_tw: i32) {
    // Without text the share of the multiple is in the descent already.
    let shared = metrics.single_tw == 0 && matches!(rule, LineRule::Auto { line } if line > 240);
    let below_pt = if shared { 0.0 } else { metrics.descent_pt };
    let own_tw = round_twips(metrics.ascent_pt + below_pt);
    let natural_tw = own_tw.max(floor_tw).max(1);
    let cells = natural_tw.saturating_add(pitch_tw - 1) / pitch_tw;
    let box_tw = cells.saturating_mul(pitch_tw);
    let above_tw = if floor_tw > own_tw {
        (box_tw - floor_tw) / 2
    } else {
        0
    };
    metrics.ascent_pt += f64::from(above_tw) / 20.0;
    metrics.descent_pt += f64::from(box_tw - own_tw - above_tw) / 20.0;
    if floor_tw > 0 {
        metrics.single_tw = box_tw;
    }
}

/// Composes one cell paragraph (T17c) on the cell box (law
/// L1: `left = column start + 108`, `width = column - 216`):
/// resolves on the L7 underlay (docDefaults -> the table style
/// chain's pPr -> the paragraph style chain -> the direct
/// properties) and shapes through the same walk the body text
/// uses, on the caller's dedicated font table. A hard page break
/// inside a cell splits the segments but closes no page - the
/// row-granular split is T17d (declared gap).
#[allow(clippy::too_many_arguments)]
fn compose_cell_paragraph(
    table: &Table,
    paragraph: &Paragraph,
    // G3 (lotto 33, law L-ANCSHAPE-CELL): this paragraph's index
    // into the cell's composed paragraphs - the host seat of the
    // anchored shapes it carries.
    paragraph_index: usize,
    ctx: &mut CellContext<'_, '_, '_>,
    box_left_tw: i32,
    box_width_tw: i32,
    width_pt: f64,
    // The paragraph right above, for the spacing of a list.
    upper: Option<(&ComposedCellParagraph, ListAuto)>,
    // Whether the paragraph is the last block of its cell.
    closes_cell: bool,
) -> Result<(ComposedCellParagraph, ListAuto), EngineError> {
    // C3c (G3, law L-BTLR, stage 2): the ROTATED cell (`btLr` -
    // the L5-219 matrix headers) breaks its text against the
    // cell's HEIGHT, never its width: the paragraph rides ONE
    // line (the measured 158 G3 instances fit their tall merged
    // headers; the overflow past the height is a declared
    // lacuna). The narrow 23 pt box would otherwise shred the
    // text one letter per line through the emergency cut.
    let (box_width_tw, width_pt) = if ctx.rotated {
        (1_000_000, f64::INFINITY)
    } else {
        (box_width_tw, width_pt)
    };
    let resolved = ctx
        .styles
        .resolve_conditional_paragraph(&ctx.cond_run, table, paragraph);
    // T28l (laws CI1-CI4): a cell paragraph threads through the SAME
    // indent law as the body - the content box minus the left/right
    // indents, the first line in its own firstLine/hanging box (the
    // cellind probes; the T18a point 4 amendment "the corpus carries
    // no w:ind inside a cell" held only for the corpus). The box left
    // is absolute here (start_tw + margins), so the first-line box
    // re-anchors onto it.
    let thread = thread(&resolved, box_width_tw, width_pt);
    // L-BLOCKARROW: the drawings of the paragraph take the seat of the
    // anchored shapes; an alignment keyword keeps its honest reason.
    let mut drawings = Vec::new();
    collect_freeforms(
        &paragraph.runs,
        paragraph_index,
        0,
        ctx.styles,
        thread.left_tw,
        &mut drawings,
    );
    for drawing in drawings {
        let position = drawing.position.clone();
        if position.h_align.is_some() || position.v_align.is_some() {
            ctx.images.reasons.push(FallbackReason {
                feature: Feature::Other("drawing in table cell: align".to_string()),
                location: ctx.images.location.clone(),
            });
            continue;
        }
        ctx.shapes.push(CellAnchorShape {
            row: ctx.seat.row,
            cell: ctx.seat.cell,
            paragraph: paragraph_index,
            column_left_rel_tw: ctx.seat.column_left_rel_tw,
            content_width_tw: ctx.seat.content_width_tw,
            position,
            fill: None,
            stroke: None,
            stroke_width_tw: 0,
            image: None,
            freeform: Some(drawing),
        });
    }
    let numbered = resolved
        .numbering
        .filter(|numbering| numbering.num_id != 0)
        .and_then(|numbering| ctx.styles.numbering_instance(numbering.num_id))
        .is_some();
    let walk = Walk {
        paragraph,
        styles: ctx.styles,
        shaper: ctx.shaper,
        store: ctx.store,
        alignment: resolved.alignment.unwrap_or_default(),
        box_left_tw: box_left_tw + thread.left_tw,
        box_width_tw: thread.width_tw,
        width_pt: thread.width_pt,
        justify_compression: ctx.cell_compression && resolved.alignment == Some(Alignment::Justify),
        cond_run: ctx.cond_run.clone(),
        // G3 (law L-AUTOCONTRAST)
        // - the effective background the caller resolved.
        // L-CELLBOX: the fill of the paragraph covers the one of the cell.
        dark_cell: box_sides(&resolved, 0)
            .fill
            .map_or(ctx.dark_cell, background_is_dark),
        // L-TRAILSPACE-C: a table-cell paragraph breaks in cell mode.
        in_cell: true,
        // L-NBSPGLUE (re-diagnosis): the document's mode gate.
        glue_modern: ctx.glue_modern,
        italic_room: ctx.cell_compression,
    };

    let fonts = &mut *ctx.fonts;
    let math_names = &mut *ctx.math_names;
    let mut flow_lines: Vec<LineFlow> = Vec::new();
    let mut placed_lines: Vec<ComposedLine> = Vec::new();
    // L-CELLMARK (G3, the wrap verbale law 6): the numbering of
    // this cell paragraph - the counter update and the marker of
    // its first line, the body walk's T16c/T28i machinery mirrored
    // verbatim. A DECIMAL (or letter/roman) level counts in the
    // SHARED document sequence; a BULLET level renders its literal
    // lvlText; everything else keeps the honest reason at the
    // table's location. A dangling numId (T12f) touches nothing
    // here.
    let mut marker: Option<MarkerRun> = None;
    // The synthetic first-line box of the numbered paragraph (the
    // tab pen, L-NUMTAB mirrored) and the marker's absolute x.
    let mut numbering_first: Option<FirstLineBox> = None;
    let mut level_hanging_tw = 0;
    let mut marker_x_tw: i32 = 0;
    let mut numbering_suffix = NumberSuffix::Tab;
    let mut numbering_tab_stop: Option<i32> = None;
    if let Some(numbering) = resolved.numbering.filter(|n| n.num_id != 0)
        && let Some(instance) = ctx.styles.numbering_instance(numbering.num_id)
    {
        let ilvl = numbering.level;
        let format = instance.levels.get(&ilvl).map(|level| &level.num_fmt);
        let counts = format.is_some_and(NumberingFormat::is_counter);
        let bullet = matches!(format, Some(NumberingFormat::Bullet))
            && instance
                .levels
                .get(&ilvl)
                .is_some_and(|level| !level.lvl_text.is_empty());
        let literal = matches!(format, Some(NumberingFormat::Literal));
        if counts || bullet || literal {
            let level = &instance.levels[&ilvl];
            // Law L-SHAREDCOUNTER: the counters live on the
            // abstract, shared with the body walk (document order).
            let counters = ctx
                .numbering
                .counters
                .entry(instance.abstract_id)
                .or_default();
            let value = next_number(
                counters,
                ctx.numbering.fired_resets,
                instance,
                numbering.num_id,
                ilvl,
            );
            marker = walk.marker(instance, ilvl, value, counters, &mut *fonts)?;
            numbering_suffix = level.suffix;
            level_hanging_tw = level.hanging_tw.get();
            numbering_tab_stop = level.tab_stop_tw.map(|stop| stop.get());
            // Use-then-increment, the levels below start again (law L2);
            // a `none` level and a bullet do the same (L-NONE-RESET,
            // L-SKIPLVL, R-05).
            advance_number(counters, ilvl, value);
            if marker.is_none() && !level.lvl_text.is_empty() {
                // The level text references a level the instance
                // does not define: honest. An EMPTY lvlText (law
                // L-EMPTYMARK) shapes to nothing by design.
                push_reason_once(
                    &mut ctx.numbering.reasons,
                    Feature::Other("numbering: marker".to_string()),
                    &ctx.numbering.location,
                );
            }
        } else {
            let name = match format {
                Some(NumberingFormat::Bullet) => "bullet".to_string(),
                Some(NumberingFormat::Other(raw)) => raw.clone(),
                _ => "none".to_string(),
            };
            push_reason_once(
                &mut ctx.numbering.reasons,
                Feature::Other(format!("numbering: {name}")),
                &ctx.numbering.location,
            );
        }
    }
    // L-NUMTAB mirrored: the tab pen of the numbered first line -
    // where the text after the marker starts and what it wraps
    // against. The pen arithmetic stays in the thread-relative
    // coordinates of the body law (the wrap origin 0 = the cell's
    // content box), the synthetic box re-anchors absolutely.
    let label = walk.number_label(
        marker.as_ref(),
        numbering_suffix,
        resolved.numbering,
        &mut *fonts,
    )?;
    if let Some(label) = label {
        let left = thread.left_tw;
        marker_x_tw = box_left_tw + left + label.offset_tw;
        let dts = ctx
            .numbering
            .default_tab_stop
            .filter(|v| *v > 0)
            .unwrap_or(709) as i32;
        let pen = label.text_start_tw(&resolved, left, numbering_tab_stop, dts);
        // The pen never leaves the thread box (declared edge, zero
        // measured instances).
        let pen = pen.min(left + thread.width_tw);
        let first_width_tw = thread.width_tw - (pen - left);
        numbering_first = Some(FirstLineBox {
            left_tw: box_left_tw + pen,
            width_tw: first_width_tw,
            width_pt: first_width_tw as f64 / 20.0,
        });
    }
    // T18a (I-08 amendment) mirrored: the numbered paragraph takes
    // the synthetic pen box when its marker composed, the resolved
    // first-line box otherwise (a dangling numId keeps the T12f
    // behavior).
    let first_box = if numbered {
        numbering_first
    } else {
        thread.first.as_ref().map(|first| FirstLineBox {
            left_tw: box_left_tw + first.left_tw,
            width_tw: first.width_tw,
            width_pt: first.width_pt,
        })
    };
    // T31c: the cell composes its math zones with the body's own
    // inline-flow law (T27b display form + the T29c graft) - the
    // papers carry dozens of them (06399: 22 zones in cells, 30231:
    // 21). A zone the guard probe rejects keeps the honest pilcrow
    // and its name in `math_names` (the table-level reason); a zone
    // that composes discharges the zone-element name, its
    // out-of-perimeter constructs stay.
    // L-NOTETBL: the note numbers ride the segment walk - a cell
    // reference that resolves becomes its sequence-number chunk (the
    // body law of T21b, mirrored), and the placed lines record the
    // note flows they carry for the layout's note areas.
    let mut segment_list = segments_with(paragraph, ctx.values.as_ref(), ctx.notes, false, true);
    anchors_first(&mut segment_list);
    let cell_stops = (!ctx.rotated
        && matches!(walk.alignment, Alignment::Left | Alignment::Justify))
    .then(|| {
        let grid_tw = ctx
            .numbering
            .default_tab_stop
            .filter(|v| *v > 0)
            .unwrap_or(709) as i32;
        // Only a first line that hangs starts before the indent.
        let hangs = first_box
            .as_ref()
            .is_some_and(|first| first.left_tw < walk.box_left_tw);
        let hanging_tw = if hangs { thread.left_tw } else { 0 };
        CellStops::new(
            &resolved.tabs,
            box_left_tw,
            box_width_tw,
            hanging_tw,
            grid_tw,
        )
    });
    let mut graft: Option<(usize, i32)> = None;
    // L-IMGLINE, L-IMGROW (R-30): the line of images the next image or the
    // next text joins, and the blanks between two images.
    let mut img_graft: Option<(usize, i32)> = None;
    let mut blank_tw = 0;
    let mut math_seats = MathSeats::default();
    let mut produced = false;
    // L-NOTETBL: the (line, flows) pairs of this paragraph's placed
    // lines - the cell twin of the body's `LineNoteRef` push.
    let mut note_flows: Vec<(usize, Vec<usize>)> = Vec::new();
    // T31o: whether the PREVIOUS segment was an image that produced
    // a line (its own image line, or the rejection pilcrow) - the
    // trailing-empty skip below fires only then. A non-inline wrap
    // produces nothing, so the empty segment that follows stays and
    // keeps the paragraph in the layout (the T22f pattern).
    let mut image_produced = false;
    let mut prev_image_produced;
    for (number, segment) in segment_list.iter().enumerate() {
        let seg_final = ends_flow(&segment_list, number);
        // L-BRCELL (G3, the diag-c6 verbale family F1): a unit a
        // hard break opened starts a fresh line - no inline graft
        // may cross it, the body's own T29c reset mirrored. Without
        // this the segment after a `w:br` textWrapping grafted onto
        // the previous line whenever it fit, rendering the two runs
        // FUSED (the L2-019 `Frequency:Weekly,` shape: LibreOffice
        // closes the line at the break, one line lower the block
        // below).
        if segment.after_line_break || segment.after_page_break {
            graft = None;
            img_graft = None;
        }
        prev_image_produced = image_produced;
        image_produced = false;
        // T28r law L-A: the empty segment a LEADING hard page break
        // opens costs no line - when the row lands whole on the page
        // the break opens (the real DDS1 INTERESSI shape, the fit
        // moving it there) a phantom pilcrow would ride along and
        // push the text one full line down (LibreOffice anchors the
        // row identically with and without the break). The break
        // itself still closes no page in a cell - a declared gap:
        // the fit coincided on the only real instance.
        if number == 0 && segment.chunks.is_empty() && segment.closes_page && segment_list.len() > 1
        {
            continue;
        }
        // The body's trailing-empty-segment law, mirrored to the
        // cell: an empty segment after a COMPOSED ZONE or a PLACED
        // IMAGE owns no line (the pilcrow would ride below the
        // content). (T31c narrowed this to zones only because a
        // cell image placed no line; T31o abrogates that narrowing -
        // the image now owns its line. A non-inline wrap produces
        // nothing: its trailing segment stays, keeping the paragraph
        // in the layout - the T22f pattern.)
        if (segment.chunks.is_empty() || segment.is_space_only() || segment.is_tab_only())
            && segment.image.is_none()
            && segment.math.is_none()
            && !segment.closes_page
            && number > 0
            && (segment_list[number - 1].math.is_some()
                || (segment_list[number - 1].image.is_some() && prev_image_produced))
        {
            // L-IMGFLOW: before another image the blanks keep their width.
            let next = segment_list.get(number + 1);
            let next = next.and_then(|next| next.image.as_ref());
            if img_graft.is_some()
                && segment.is_space_only()
                && !segment.chunks.is_empty()
                && next.is_some_and(|image| !image.group_member)
            {
                let blanks = compose_segment(&walk, &segment.chunks, 1, None, fonts, false)?;
                let widths = blanks.iter().map(|(_, line)| round_twips(line.width_pt));
                blank_tw = widths.sum();
            }
            continue;
        }
        if let Some(zone) = &segment.math {
            img_graft = None;
            // The T27b/T29c composition, mirrored from the body walk.
            let first = if number == 0 {
                first_box.as_ref()
            } else {
                None
            };
            match fonts.compose_math(ctx.store, zone)? {
                Some(composed) => {
                    let mut render = composed.render;
                    let zone_w_pt = f64::from(render.width_tw.get()) / 20.0;
                    let fits = match graft {
                        Some((index, box_w)) => {
                            let fill_pt = placed_lines[index].width_pt;
                            fill_pt + zone_w_pt <= f64::from(box_w) / 20.0
                        }
                        None => false,
                    };
                    if fits {
                        let (index, box_w) = graft.expect("checked above");
                        let fill_pt = placed_lines[index].width_pt;
                        let origin_rel = 2 + round_twips(fill_pt);
                        let after = placed_lines[index].glyphs.len();
                        for atom in &mut render.atoms {
                            atom.x_tw = Twips::new(atom.x_tw.get() + origin_rel);
                        }
                        for bar in &mut render.bars {
                            bar.x0_tw = Twips::new(bar.x0_tw.get() + origin_rel);
                            bar.x1_tw = Twips::new(bar.x1_tw.get() + origin_rel);
                        }
                        render.graft = Some(MathGraft {
                            after,
                            origin_rel_tw: origin_rel,
                            width_tw: render.width_tw.get(),
                        });
                        let text = (!placed_lines[index].glyphs.is_empty()).then(|| {
                            let metrics = flow_lines[index].metrics;
                            (metrics.ascent_pt, metrics.descent_pt)
                        });
                        let (ascent_pt, descent_pt) = math_seats.push(
                            index,
                            text,
                            (composed.box_ascent_pt, composed.box_descent_pt),
                            &mut render,
                        );
                        placed_lines[index].math.push(render);
                        placed_lines[index].width_pt += zone_w_pt;
                        flow_lines[index].metrics = merge_metrics(
                            flow_lines[index].metrics,
                            LineMetrics {
                                ascent_pt,
                                ambient_ascent_pt: 0.0,
                                descent_pt,
                                single_tw: 0,
                                blank_single_tw: 0,
                            },
                        );
                        graft = Some((index, box_w));
                    } else {
                        math_seats.push(
                            flow_lines.len(),
                            None,
                            (composed.box_ascent_pt, composed.box_descent_pt),
                            &mut render,
                        );
                        let (flow, placed) = walk.math_line(
                            render,
                            composed.box_ascent_pt,
                            composed.box_descent_pt,
                            first,
                            zone.display_jc,
                            fonts,
                        )?;
                        // T31i-c-3 (law L-CELLMATH-ROOM): the cell
                        // math line's room floors at 290 tw -
                        // LibreOffice renders the zone as its own
                        // formula object whose line height at the
                        // base size is FIXED (the dd20/dd28/msz20
                        // probes on the real 2608.30231v1: the
                        // transition-table rows keep the 18.1 pt
                        // pitch at every ambient and run size; the
                        // synthetic s24/s48 pair is
                        // byte-identical). The ascent carries the
                        // difference; the body zone lines keep
                        // their own T31f/g calibration.
                        let mut flow = flow;
                        let total = round_twips(flow.metrics.ascent_pt)
                            + round_twips(flow.metrics.descent_pt);
                        if total < CELL_MATH_ROOM_FLOOR_TW {
                            flow.metrics.ascent_pt +=
                                f64::from(CELL_MATH_ROOM_FLOOR_TW - total) / 20.0;
                        }
                        let box_w = flow.box_width_tw;
                        flow_lines.push(flow);
                        placed_lines.push(placed);
                        graft = Some((flow_lines.len() - 1, box_w));
                    }
                    produced = true;
                    // The discharge: only the out-of-perimeter
                    // constructs of a composed zone stay honest.
                    merge_math_names(math_names, &zone.unsupported);
                }
                None => {
                    // The guard probe failed (the hermetic fixtures
                    // without the math faces): the pilcrow line and
                    // the full honest list, exactly the T27a shape.
                    graft = None;
                    let (flow, placed) = walk.pilcrow(fonts)?;
                    flow_lines.push(flow);
                    placed_lines.push(placed);
                    produced = true;
                    push_math_name(math_names, "m:oMath");
                    merge_math_names(math_names, &zone.unsupported);
                }
            }
            continue;
        }
        // T31o (law L-CELLIMG, the arXiv figure tables): an INLINE
        // image inside a cell composes its own line - the body's own
        // T19 law verbatim (the unbreakable box, bottom on the
        // baseline, the pilcrow's descent, single 0), the first line
        // honoring the first-line box. The interning goes to the
        // WALK's XObject table (the dedup law). A non-inline wrap
        // (floating, textbox) keeps the honest cell reason - the
        // anchored-shape laws are body-only, a declared lacuna with
        // zero real instances. A rejected channel keeps the pilcrow
        // line and the intern's typed reason (the body law).
        if let Some(image_ref) = &segment.image {
            match &image_ref.wrap {
                WrapKind::Inline => {
                    let width_tw = emu_to_twips(image_ref.dimensions.width.get());
                    let height_tw = emu_to_twips(image_ref.dimensions.height.get());
                    let first = if number == 0 {
                        first_box.as_ref()
                    } else {
                        None
                    };
                    let found = ctx.images.table.intern(
                        ctx.images.package,
                        image_ref,
                        &ctx.images.location,
                        &mut ctx.images.reasons,
                    )?;
                    match found {
                        Some(index) => {
                            let dist_left_tw = emu_to_twips(image_ref.dist_left.get());
                            let dist_right_tw = emu_to_twips(image_ref.dist_right.get());
                            let (flow, placed) = walk.image_line(
                                index,
                                width_tw,
                                height_tw,
                                dist_left_tw,
                                dist_right_tw,
                                image_ref.src_rect,
                                resolved.line_spacing,
                                first,
                                fonts,
                            )?;
                            image_produced = true;
                            // L-IMGROW (R-30): the next image joins the
                            // line while it fits.
                            if let Some((line, box_width_tw)) = img_graft
                                && line + 1 == flow_lines.len()
                                && join_image_row(
                                    &mut flow_lines[line],
                                    &mut placed_lines[line],
                                    &flow,
                                    &placed,
                                    box_width_tw,
                                    std::mem::take(&mut blank_tw),
                                )
                            {
                                continue;
                            }
                            // L-IMGAFTER (R-30): an image that fits right
                            // of the text before it stays on that line.
                            if let Some((line, box_width_tw)) = graft.take()
                                && !image_ref.group_member
                                && line + 1 == flow_lines.len()
                                && join_image_after_text(
                                    &mut flow_lines[line],
                                    &mut placed_lines[line],
                                    &flow,
                                    &placed,
                                    box_width_tw,
                                    false,
                                )
                            {
                                img_graft = Some((line, box_width_tw));
                                continue;
                            }
                            img_graft = Some((flow_lines.len(), flow.box_width_tw));
                            flow_lines.push(flow);
                            placed_lines.push(placed);
                        }
                        None => {
                            let (flow, placed) = walk.pilcrow(fonts)?;
                            flow_lines.push(flow);
                            placed_lines.push(placed);
                            image_produced = true;
                        }
                    }
                }
                // G3 (lotto 33, law L-ANCSHAPE-CELL, verbale
                // `TMP/g3/wt-ancshape-in-cell/`): an ANCHORED wps
                // shape inside the cell is no blind reason - the
                // golden places it page-absolute off the HOST CELL
                // PARAGRAPH (the V twin's geometry, the Choice's
                // paint), zero flow consumption. A `rect` preset
                // (or a VML twin, `prst_geom` None) collects for the
                // assembly; every other preset keeps an HONEST,
                // typed reason (the L5-230 arrows). An anchored
                // IMAGE stays the blind reason's territory (the
                // declared lacuna of the L-CELLIMG law).
                WrapKind::Textbox(textbox) if !textbox.position.inline => {
                    let rect = textbox
                        .prst_geom
                        .as_deref()
                        .is_none_or(|prst| prst == "rect");
                    // An alignment keyword (the `wp:align` axis
                    // alternative) or a `line` relative stays outside
                    // the measured vocabulary - the honest reason.
                    let aligned =
                        textbox.position.h_align.is_some() || textbox.position.v_align.is_some();
                    if rect && !aligned {
                        let mut position = textbox.position.clone();
                        if position.horizontal_rule {
                            position.width_tw = ctx.seat.content_width_tw;
                        }
                        ctx.shapes.push(CellAnchorShape {
                            row: ctx.seat.row,
                            cell: ctx.seat.cell,
                            paragraph: paragraph_index,
                            column_left_rel_tw: ctx.seat.column_left_rel_tw,
                            content_width_tw: ctx.seat.content_width_tw,
                            position,
                            fill: textbox.fill,
                            stroke: textbox.stroke,
                            stroke_width_tw: textbox.stroke_width_tw,
                            image: None,
                            freeform: None,
                        });
                    } else {
                        let why = if rect && aligned {
                            "wps shape in table cell: align".to_string()
                        } else {
                            format!(
                                "wps shape in table cell: {}",
                                textbox.prst_geom.as_deref().unwrap_or("?")
                            )
                        };
                        ctx.images.reasons.push(FallbackReason {
                            feature: Feature::Other(why),
                            location: ctx.images.location.clone(),
                        });
                    }
                }
                WrapKind::Floating(position) => {
                    let width_tw = emu_to_twips(image_ref.dimensions.width.get());
                    let height_tw = emu_to_twips(image_ref.dimensions.height.get());
                    let offset = |axis: &docx_model::AnchorAxis| match axis.pos_or_align {
                        docx_model::PosOrAlign::Offset(tw) => Some(tw),
                        docx_model::PosOrAlign::Align(_) => None,
                    };
                    let relative = |from: docx_model::RelativeFrom| match from {
                        docx_model::RelativeFrom::Margin => docx_model::TextboxRelative::Margin,
                        docx_model::RelativeFrom::Page => docx_model::TextboxRelative::Page,
                        _ => docx_model::TextboxRelative::Text,
                    };
                    let (Some(left_tw), Some(top_tw)) =
                        (offset(&position.horizontal), offset(&position.vertical))
                    else {
                        ctx.images.reasons.push(FallbackReason {
                            feature: Feature::Other("image in table cell: align".to_string()),
                            location: ctx.images.location.clone(),
                        });
                        continue;
                    };
                    if let Some(index) = ctx.images.table.intern(
                        ctx.images.package,
                        image_ref,
                        &ctx.images.location,
                        &mut ctx.images.reasons,
                    )? {
                        ctx.shapes.push(CellAnchorShape {
                            row: ctx.seat.row,
                            cell: ctx.seat.cell,
                            paragraph: paragraph_index,
                            column_left_rel_tw: ctx.seat.column_left_rel_tw,
                            content_width_tw: ctx.seat.content_width_tw,
                            position: docx_model::TextboxPosition {
                                left_tw,
                                top_tw,
                                width_tw,
                                height_tw,
                                h_relative: relative(position.horizontal.relative_from),
                                v_relative: relative(position.vertical.relative_from),
                                ..Default::default()
                            },
                            fill: None,
                            stroke: None,
                            stroke_width_tw: 0,
                            image: Some(index),
                            freeform: None,
                        });
                    }
                }
                _ => {
                    ctx.images.reasons.push(FallbackReason {
                        feature: Feature::Other("image in table cell".to_string()),
                        location: ctx.images.location.clone(),
                    });
                }
            }
            continue;
        }
        // L-CELLTAB (R-34): the tabs serve as in the body; the other
        // segments keep the space mirror.
        if let Some(stops) = &cell_stops
            && graft.is_none()
            && stops.hold(&segment.chunks)
            && tabs_before_text(&segment.chunks)
        {
            let pairs = tab_segment(
                &walk,
                0,
                &stops.right,
                &stops.left,
                &stops.center,
                None,
                &segment.chunks,
                number,
                first_box.as_ref(),
                walk.box_left_tw,
                walk.box_width_tw,
                Some(box_width_tw),
                fonts,
            )?;
            for (flow, placed) in pairs {
                flow_lines.push(flow);
                placed_lines.push(placed);
            }
            produced = true;
            continue;
        }
        let mirrored = mirror_tabs(&segment.chunks);
        // L-NOTETBL: the note chunks of this segment by shape-run
        // index (the body walk's mechanism, verbatim): `runs` skips
        // the empty chunks on both sides - a checkbox chunk owns a
        // run of its own (L-FORMCHECK) - so the indices stay aligned.
        let mut note_runs: Vec<Option<NoteMark>> = Vec::new();
        for chunk in &mirrored {
            if chunk.text.is_empty() && chunk.checkbox.is_none() {
                continue;
            }
            note_runs.push(chunk.note);
        }
        // T29c mirrored: a plain text segment after a grafted zone
        // (or a zone's own line) continues on that line - its first
        // line breaks against the remaining width and merges into
        // the graft line when it fits. L-NOTETBL: a segment carrying
        // a note chunk never grafts (the body's declared lacuna of
        // the graft path, mirrored - the reference line arithmetic
        // owns its line).
        let can_graft = (graft.is_some() || img_graft.is_some())
            && !segment.chunks.is_empty()
            && segment.chunks.iter().all(|chunk| chunk.note.is_none());
        let pairs = if can_graft {
            let from_image = graft.is_none();
            let (index, box_w) = graft.or(img_graft).expect("checked above");
            if from_image {
                drop_image_distances(&mut placed_lines[index]);
            }
            let fill_pt = placed_lines[index].width_pt;
            let remaining_pt = (f64::from(box_w) / 20.0 - fill_pt).max(0.0);
            let compression = if from_image { walk.compression() } else { 0.0 };
            let (mut grafted, first_fits, merged_compressed) = compose_beside(
                &walk,
                &mirrored,
                &placed_lines[index],
                remaining_pt,
                compression,
                fonts,
                seg_final,
            )?;
            if first_fits {
                let (add_flow, add) = grafted.remove(0);
                join_text(
                    &mut flow_lines[index],
                    &mut placed_lines[index],
                    add,
                    box_w,
                    merged_compressed,
                    from_image,
                );
                if let Some((ascent_pt, descent_pt)) = math_seats.join_text(
                    index,
                    (add_flow.metrics.ascent_pt, add_flow.metrics.descent_pt),
                    &mut placed_lines[index].math,
                ) {
                    let metrics = &mut flow_lines[index].metrics;
                    metrics.ascent_pt = ascent_pt;
                    metrics.descent_pt = descent_pt;
                }
                flow_lines[index].metrics =
                    merge_metrics(flow_lines[index].metrics, add_flow.metrics);
                if segment.closes_page && grafted.is_empty() {
                    flow_lines[index].page_break_after = true;
                }
            } else {
                // The first line does not fit the room after the
                // zone: re-break at the full width, the post starts
                // its own line (and the graft line justifies).
                grafted = compose_segment(
                    &walk,
                    &mirrored,
                    number,
                    first_box.as_ref(),
                    fonts,
                    seg_final,
                )?;
                if !grafted.is_empty() {
                    placed_lines[index].last_line = false;
                }
            }
            grafted
        } else {
            let mut pairs = compose_segment(
                &walk,
                &mirrored,
                number,
                first_box.as_ref(),
                fonts,
                seg_final,
            )?;
            walk.settle_blank_tail(number + 1 == segment_list.len(), &mut pairs, fonts)?;
            if let Some(metrics) = walk.blank_break_metrics(segment, fonts)? {
                for (flow, _) in &mut pairs {
                    flow.metrics = metrics;
                }
            } else if segment.is_space_only()
                && segment.break_run.is_none()
                && segment.image.is_none()
                && segment.math.is_none()
            {
                let mark = walk.pilcrow_metrics(fonts)?;
                for (flow, _) in &mut pairs {
                    flow.metrics = merge_metrics(flow.metrics, mark);
                }
            }
            pairs
        };
        // L-NOTETBL: the line-level footnote references of this
        // segment - the body's NoteMark walk, mirrored (a number is
        // one unbreakable chunk, so every glyph of the reference
        // lands on one line; a line may bring more than one note,
        // each once). The (line, flows) pairs land on the paragraph's
        // `note_flows` for the layout.
        let base_line = flow_lines.len();
        for (local, (_, placed)) in pairs.iter().enumerate() {
            let mut flows: Vec<usize> = Vec::new();
            for glyph in &placed.glyphs {
                if let Some(Some(NoteMark::Footnote(flow))) = note_runs.get(glyph.run)
                    && !flows.contains(flow)
                {
                    flows.push(*flow);
                }
            }
            if !flows.is_empty() {
                note_flows.push((base_line + local, flows));
            }
        }
        for (flow, placed) in pairs {
            flow_lines.push(flow);
            placed_lines.push(placed);
            produced = true;
        }
        img_graft = None;
        // The body's graft-update law, mirrored: the last line of a
        // plain text segment can receive a following zone, unless it
        // closes the page or carries tab anchors (cells have no tab
        // path - the mirror law of T18c).
        graft = if let (Some(flow), Some(placed)) = (flow_lines.last(), placed_lines.last()) {
            let in_row = placed.images.iter().any(|image| image.in_row.is_some());
            if flow.page_break_after || !placed.anchors.is_empty() && !in_row {
                None
            } else {
                Some((flow_lines.len() - 1, flow.box_width_tw))
            }
        } else {
            None
        };
    }
    // The old `kept.is_empty()` pilcrow law, carried over: the final
    // pilcrow fires only when every segment was a math segment (the
    // guard-failure branch has already pushed its own; a composed
    // zone produced its line). An image-only paragraph keeps the
    // pre-T31c shape of zero lines.
    if !produced && segment_list.iter().all(|segment| segment.math.is_some()) {
        let (flow, placed) = walk.pilcrow(fonts)?;
        flow_lines.push(flow);
        placed_lines.push(placed);
    }
    // L-CELLMARK: the marker belongs to the paragraph's first line
    // (T16c), whatever segment produced it - the T28v metrics merge
    // (the marker is a real run on the line it leads) and the box
    // rebase onto the receiving line (the synthetic numbering box
    // carries the tab pen), mirrored from the body walk.
    // L-EMPTYCELL-BOX: captured before the merge moves the value -
    // a numbered paragraph is never mark-only (the marker is ink).
    if placed_lines.iter().any(carries_inline_image) {
        settle_image_lines(
            &mut flow_lines,
            &placed_lines,
            resolved.line_spacing,
            walk.style_single_tw(fonts)?,
        );
    }
    let has_marker = marker.is_some();
    if let Some(mut marker) = marker
        && let (Some(flow), Some(composed)) = (flow_lines.first_mut(), placed_lines.first_mut())
    {
        flow.metrics = merge_metrics(flow.metrics, marker.marker_metrics);
        marker.x_offset_tw = marker_x_tw - flow.box_left_tw;
        composed.marker = Some(marker);
    }
    if ctx.unleaded {
        for (flow, placed) in flow_lines.iter_mut().zip(&placed_lines) {
            let gap_tw = walk.line_gap_tw(placed, &mut *fonts)?;
            flow.metrics = without_gap(flow.metrics, gap_tw);
        }
    }
    // C3c (G3, law L-INKSTACK, `TMP\g3\verbale-c3c-l3072.md`): the
    // vertAlign runs' raised ink poking ABOVE the line box top.
    // The L3-072 dagger - a sz-less superscript inheriting a size
    // bigger than the ambient - raises its box past the line's
    // ascent, and the vAlign-center stack grows by the exceed (the
    // probe: exceed 2.66 pt, centering shift 1.6 pt; the sibling
    // cell without the run stays put). The line METRICS stay
    // untouched (T12d holds - only the centering reads this).
    let mut ink_exceed_tw = 0;
    for (flow, placed) in flow_lines.iter().zip(&placed_lines) {
        let ascent_tw = round_twips(flow.metrics.ambient_ascent_pt);
        for run in &placed.runs {
            if run.baseline_offset_tw > 0 {
                let metrics = fonts.face_metrics(run.font);
                let em = f64::from(metrics.units_per_em);
                let va_ascent_tw = round_twips(
                    run.size_pt * f64::from(metrics.hhea.ascender + metrics.hhea.line_gap) / em,
                );
                ink_exceed_tw =
                    ink_exceed_tw.max(run.baseline_offset_tw + va_ascent_tw - ascent_tw);
            }
        }
    }
    // L-NOTETBL: the (line, flows) pairs become the per-line map,
    // index-aligned with the placed lines.
    let mut line_note_flows: Vec<Vec<usize>> = vec![Vec::new(); placed_lines.len()];
    for (line, flows) in note_flows {
        if let Some(slot) = line_note_flows.get_mut(line) {
            slot.extend(flows);
        }
    }
    // G3 (law L-EMPTYCELL-BOX, `TMP\g3\emptycell\verbale-passo0.md`):
    // a cell paragraph whose content is ONLY the paragraph mark (no
    // text chunk, no image, no math zone, no numbering marker, no
    // break - a mark-only line) reads the FULL proportional box
    // `trunc(N x single(mark) / 240)` for `auto N > 240`, with the
    // exact-box 80/20 split and ZERO rule extra, on EVERY row, the
    // table's LAST included. The LO matrix (border-gap channel):
    // a mark-only TNR-12 cell reads 276/414/552/690/828 at N
    // 240/360/480/600/720 while a text cell reads single+S there
    // (the exitbis law, untouched); the box scales with the MARK's
    // own single (24 pt mark -> 1104) and is invariant on the
    // document default - the opposite of the exit lead's S. The
    // measured defect this closes: the LAST row read
    // `single + exit_lead` (the probe: -23 tw at N=480, -44 at
    // N=720 with S=253); the interior rows were already right by
    // arithmetic (A+D ink + the full departing extra = the box),
    // so every multi-paragraph redistribution is height-neutral -
    // the box merely re-distributes the ascent, descent and extra
    // internally (the docM probes). N = 240 degenerates to the
    // single (the transform never fires - the certified park's 43
    // mark-only cell paragraphs all sit there, byte-immune by
    // census); `atLeast`, `exact` and the auto percent box keep
    // their own laws (measured boundaries, verbale section 2).
    // The transform rides the existing Exact machinery - the box
    // split in the metrics, the zero extra in every downstream
    // seat (cell_height, the layout content bottom, the outgoing
    // boundary, the exit slack) - one branch, no per-seat surgery.
    let mut rule = line_rule(resolved.line_spacing);
    let mark_only = !has_marker
        && segment_list.iter().all(|segment| {
            segment.chunks.is_empty()
                && segment.image.is_none()
                && segment.math.is_none()
                && !segment.closes_page
                && !segment.after_line_break
        });
    if mark_only
        && let LineRule::Auto { line } = rule
        && line > 240
        && let Some(first) = flow_lines.first()
    {
        // The multiple grows the last paragraph of the cell by its share of
        // the standard line at the size of the mark, whatever the face
        // (`sonda271.py`), the ones above by their own (`sonda275.py`).
        let single_tw = first.metrics.single_tw;
        let grown_tw = if closes_cell {
            let mark = paragraph.mark.clone().unwrap_or_default();
            standard_single_tw(ctx.styles, &ctx.cond_run, paragraph, &mark)
        } else {
            single_tw
        };
        let share_tw = (f64::from(line - 240) * f64::from(grown_tw) / 240.0).trunc() as i32;
        let box_tw = single_tw + share_tw;
        // The exact-box convention (the layout's
        // `effective_metrics` reads the same split from the rule).
        let ascent_tw = (f64::from(box_tw) * 0.8).round() as i32;
        for flow in &mut flow_lines {
            flow.metrics.ascent_pt = f64::from(ascent_tw) / 20.0;
            flow.metrics.descent_pt = f64::from(box_tw - ascent_tw) / 20.0;
        }
        rule = LineRule::Exact { twips: box_tw };
    }
    let mut auto = AutoTerms {
        num_id: ctx.styles.effective_num_id(&resolved),
        before_auto: resolved.before_autospacing,
        after_auto: resolved.after_autospacing,
        before_tw: resolved.spacing_before.map_or(0, |tw| tw.get()),
        after_tw: resolved.spacing_after.map_or(0, |tw| tw.get()),
    };
    let upper = upper.map(|(above, list)| {
        let same_style = above.style_id == paragraph.style_id;
        (above.auto.num_id, list, same_style)
    });
    let html_tw = ctx.numbering.html_space.tw;
    let list = settle_list_terms(&mut auto, &paragraph.props, &resolved, html_tw, upper);
    let composed = ComposedCellParagraph {
        keep_with_next: resolved.keep_with_next,
        line_rule: rule,
        spacing_before_tw: resolved.spacing_before.map(|tw| tw.get()).unwrap_or(0),
        spacing_after_tw: resolved.spacing_after.map(|tw| tw.get()).unwrap_or(0),
        border_bottom: drawn_rule(&resolved.border_bottom),
        frame: crate::cell_box::CellBox::of(
            drawn_rule(&resolved.border_top),
            drawn_rule(&resolved.border_bottom),
            box_sides(&resolved, level_hanging_tw),
            box_left_tw,
        ),
        ink_exceed_tw,
        widow_control: resolved.widow_control.unwrap_or(true),
        flow_lines,
        lines: placed_lines,
        note_flows: line_note_flows,
        lead_single_tw: paragraph_lead_single_tw(ctx.styles, &ctx.cond_run, paragraph),
        contextual_spacing: resolved.contextual_spacing.unwrap_or(false),
        style_id: paragraph.style_id.clone(),
        auto,
    };
    Ok((composed, list))
}

/// G3 (laws L-TBLROW-STACK-bis + L-DEF-11, `TMP\g3\wt-tblrow\`): the
/// single a cell paragraph's `auto N > 240` trailing lead reads -
/// the standard-metrics (2355/2048 em, the Liberation-Serif
/// signature) single at the paragraph's STYLE-CHAIN size. The chain
/// resolves a STYLELESS run against the paragraph (its `w:pStyle`
/// chain, docDefaults and the default character style): the runs'
/// DIRECT size never enters (the probe matrix: sz44 marks and
/// direct sz24 runs are inert), only the chain's size moves it
/// (pStyle sz24 doubles the lead over an 11 pt default - the
/// L4-082 regression). The fallback when no `w:sz` survives the
/// cascade is ELEVEN points - the S seat's own measured constant
/// (the sz-less sonda: LibreOffice pitches single + 37 + bt with
/// 12 pt cells at `auto 276`, i.e. S = 253), NOT the 10 pt render
/// default of `ldef_size` (the five no-size goldens' dominant `Tf`
/// - the L2-051 regression read it and lost 3 tw per row).
fn paragraph_lead_single_tw(
    styles: &Styles,
    cond_run: &docx_styles::TableCondProps,
    paragraph: &Paragraph,
) -> i32 {
    standard_single_tw(styles, cond_run, paragraph, &docx_model::Run::default())
}

/// One run in its paragraph; in a cell, over the text of the table style
/// and its conditions (C5b, L-TBLSTYLETEXT).
fn cell_run_props(
    styles: &Styles,
    cond_run: &docx_styles::TableCondProps,
    paragraph: &Paragraph,
    run: &docx_model::Run,
) -> RunProps {
    if cond_run.formats_text() {
        styles.resolve_cell_run(cond_run, paragraph, run)
    } else {
        styles.resolve_run(paragraph, run)
    }
}

/// The standard-metrics single line at the size `run` resolves to.
fn standard_single_tw(
    styles: &Styles,
    cond_run: &docx_styles::TableCondProps,
    paragraph: &Paragraph,
    run: &docx_model::Run,
) -> i32 {
    let props = cell_run_props(styles, cond_run, paragraph, run);
    let size_pt = props.font_size.map_or(11.0, |size| size.to_points());
    (2355.0 / 2048.0 * size_pt * 20.0).round() as i32
}

/// L-CELL-CONTEXT (T16a twin of the body rule, `layout/document.rs`):
/// the boundary between two paragraphs of one cell carries
/// `max(after, before)`, but the `after` dies when both share a style
/// and the departing paragraph is contextual, and the `before` dies
/// when both are contextual too. The body applies the same AND gate.
pub(crate) fn cell_boundary_spacing_tw(
    prev: &ComposedCellParagraph,
    next: &ComposedCellParagraph,
) -> i32 {
    let same_style = prev.style_id == next.style_id;
    let after = if same_style && prev.contextual_spacing {
        0
    } else {
        prev.spacing_after_tw.max(0)
    };
    let before = if same_style && prev.contextual_spacing && next.contextual_spacing {
        0
    } else {
        next.spacing_before_tw.max(0)
    };
    after.max(before)
}

/// The height of one cell's content (law L2): `ascent(first) +
/// steps + descent(last)` with the same R-02/R-04 arithmetic the
/// paginator places body text with - within a paragraph
/// `line_advance_tw`, across paragraphs `boundary_advance_tw +
/// max(after, before) + the bottom border`. A cell without
/// paragraphs (a Continue cell) has no height.
///
/// With blocks present (T22b, law LN3) the walk is anchored: a
/// paragraph block steps like the cell rhythm, a nested table
/// block contributes `after + (rows+1)·bt + Σ row heights` after
/// the previous paragraph and anchors the paragraph that follows
/// one ascent below its footprint end (the first block opens at
/// the content top - declared, zero measured instances). The raw
/// flow-line metrics stay (the exact-rule box law is T17d
/// territory, the frozen pre-existing divergence).
fn cell_height(tables: &[ComposedTable], cell: &ComposedTableCell) -> i32 {
    if cell.blocks.is_empty() {
        let mut lines: Vec<(usize, &LineFlow)> = Vec::new();
        for (index, paragraph) in cell.paragraphs.iter().enumerate() {
            for line in &paragraph.flow_lines {
                lines.push((index, line));
            }
        }
        let Some((_, first)) = lines.first() else {
            return 0;
        };
        // T28s-bis law L-BEFORE 2: the leading before of the cell's
        // first paragraph joins the natural stack (the hermetic
        // probe: the paragraph after an auto-height table moves by
        // B; the atLeast floor then sits above the before-inclusive
        // stack).
        let mut total =
            ascent_tw(&first.metrics) + cell.paragraphs[lines[0].0].spacing_before_tw.max(0);
        for pair in lines.windows(2) {
            let (prev_index, prev_line) = pair[0];
            let (next_index, next_line) = pair[1];
            if prev_index == next_index {
                let rule = &cell.paragraphs[prev_index].line_rule;
                total += shaping::line_advance_tw(&prev_line.metrics, &next_line.metrics, rule);
            } else {
                let prev_para = &cell.paragraphs[prev_index];
                let next_para = &cell.paragraphs[next_index];
                total += shaping::boundary_advance_tw(
                    &prev_line.metrics,
                    &next_line.metrics,
                    &prev_para.line_rule,
                ) + cell_boundary_spacing_tw(prev_para, next_para)
                    + border_bottom_tw(prev_para.border_bottom.as_ref());
            }
        }
        if let Some((last_index, last)) = lines.last() {
            total += descent_tw(&last.metrics);
            // C3c (G3, law L-LINEXIT-CELL): the last paragraph's
            // line-rule extra joins the stack below its last
            // line's descent - the same seat as the trailing
            // `after` (a single-line `auto 480` cell paragraph
            // doubles the row pitch, the real L2-035).
            // G3 (laws L-CELL-EXIT-LEAD + L-TBLROW-STACK-bis):
            // EVERY row carries the reduced S trailing lead (the
            // L2-047 bisection for the last row, the L4-121 matrix
            // for the interior ones) - the paragraph's OWN
            // style-chain single, never the full cell extra.
            total += exit_lead_tw(
                &cell.paragraphs[*last_index].line_rule,
                last.metrics.single_tw,
                cell.paragraphs[*last_index].lead_single_tw,
            );
        }
        // T31i-c-1 (law L-CELL-AFTER): the LAST paragraph's
        // trailing `after` joins the natural stack - the twin of
        // the T28s-bis L-BEFORE 2 leading-before law. Measured on
        // the real 2608.30231v1 transition table (the Compact
        // style, before/after 36: LibreOffice's 18.1 pt pitch
        // against our 15.6); the corpus is immune by census (zero
        // cell paragraphs with a nonzero after).
        total += cell.paragraphs[lines.last().expect("checked above").0]
            .spacing_after_tw
            .max(0);
        return total;
    }
    // The block walk (T22b): `bottom` is the last block's content
    // bottom, relative to the cell content top; `last_baseline`
    // and the previous block kind carry the step laws.
    let mut bottom = 0i32;
    let mut last_baseline = 0i32;
    let mut prev: Option<CellBlock> = None;
    // T31i-c-1: the trailing `after` of the cell's LAST paragraph
    // (a nested table as the final block owns none).
    let mut trailing_after = 0i32;
    for block in &cell.blocks {
        match *block {
            CellBlock::Paragraph(pp) => {
                let para = &cell.paragraphs[pp];
                let first = &para.flow_lines[0];
                // T28s-bis law L-BEFORE 2: the leading before of
                // the cell's first paragraph joins the natural
                // stack (the flat-branch twin above).
                let mut baseline = match prev {
                    None => para.spacing_before_tw.max(0) + ascent_tw(&first.metrics),
                    Some(CellBlock::Paragraph(prev_pp)) => {
                        let prev_para = &cell.paragraphs[prev_pp];
                        let prev_line = prev_para
                            .flow_lines
                            .last()
                            .expect("a cell paragraph has lines");
                        last_baseline
                            + shaping::boundary_advance_tw(
                                &prev_line.metrics,
                                &first.metrics,
                                &prev_para.line_rule,
                            )
                            + cell_boundary_spacing_tw(prev_para, para)
                            + border_bottom_tw(prev_para.border_bottom.as_ref())
                    }
                    // LN3: the paragraph anchors one ascent below
                    // the nested footprint end plus its own before
                    // (`sonda526.py`).
                    Some(CellBlock::Table(_)) => {
                        bottom + para.spacing_before_tw.max(0) + ascent_tw(&first.metrics)
                    }
                };
                let mut prev_line = &first.metrics;
                let prev_rule = &para.line_rule;
                for line in para.flow_lines.iter().skip(1) {
                    baseline += shaping::line_advance_tw(prev_line, &line.metrics, prev_rule);
                    prev_line = &line.metrics;
                }
                last_baseline = baseline;
                bottom = baseline
                    + descent_tw(
                        &para
                            .flow_lines
                            .last()
                            .expect("a cell paragraph has lines")
                            .metrics,
                    )
                    // C3c (G3, law L-LINEXIT-CELL): the block
                    // branch's paragraph bottom carries the same
                    // trailing rule extra as the flat branch.
                    // G3 (laws L-CELL-EXIT-LEAD + L-TBLROW-STACK-bis):
                    // EVERY row carries the reduced S trailing lead -
                    // the paragraph's own style-chain single (only the
                    // surviving last paragraph's term matters - the
                    // intermediate bottoms are overwritten by the next
                    // block).
                    + exit_lead_tw(
                        &para.line_rule,
                        para.flow_lines
                            .last()
                            .expect("a cell paragraph has lines")
                            .metrics
                            .single_tw,
                        para.lead_single_tw,
                    );
                trailing_after = para.spacing_after_tw.max(0);
            }
            CellBlock::Table(t) => {
                trailing_after = 0;
                let nested = &tables[t];
                let bt = table_border_tw(nested);
                let rows_sum: i32 = nested.rows.iter().map(declared_row_height).sum();
                let b = match prev {
                    None => 0,
                    Some(CellBlock::Paragraph(prev_pp)) => {
                        let prev_para = &cell.paragraphs[prev_pp];
                        let prev_line = prev_para
                            .flow_lines
                            .last()
                            .expect("a cell paragraph has lines");
                        last_baseline
                            + descent_tw(&prev_line.metrics)
                            + prev_para.spacing_after_tw.max(0)
                            + border_bottom_tw(prev_para.border_bottom.as_ref())
                    }
                    // Adjacent tables share one stroke.
                    Some(CellBlock::Table(_)) => bottom,
                };
                // LN3: the footprint end - (rows+1)·bt + Σ content,
                // counted from the boundary.
                bottom = b + bt + rows_sum + bt;
            }
        }
        prev = Some(*block);
    }
    bottom + trailing_after
}

/// `round_twips` (R-02 par. 4.3, R-06): nearest twip, half away
/// from zero. Declared duplication of `layout` and `shaping` - the
/// crates pin the rule independently (the T11a precedent).
pub(crate) fn round_twips(points: f64) -> i32 {
    (points * 20.0).round() as i32
}

pub(crate) fn ascent_tw(metrics: &LineMetrics) -> i32 {
    round_twips(metrics.ascent_pt)
}

pub(crate) fn descent_tw(metrics: &LineMetrics) -> i32 {
    round_twips(metrics.descent_pt)
}

/// C3c (G3, law L-LINEXIT-CELL): the line-rule extra below a
/// paragraph's LAST line - the layout's `departing_extra` twin
/// (the table-exit boundary term). `auto L >= 240` adds
/// `trunc((L - 240) / 240 * single)`; `atLeast` adds
/// `max(0, N - single)`; the percent box (`auto < 240`) and
/// `exact` carry their law inside their boxes and add nothing.
/// Measured on the hermetic 2x2 probe and the real L2-035 (the
/// doubled 27.6 pt rows); the corpus and the campaign carry zero
/// cell line-spacing declarations (byte-immune by census).
fn departing_extra_tw(rule: &LineRule, single_tw: i32) -> i32 {
    match *rule {
        LineRule::Auto { line } if line < 240 => 0,
        LineRule::Auto { line } => {
            (((line - 240) as f64 / 240.0) * single_tw as f64).trunc() as i32
        }
        LineRule::AtLeast { twips } => (twips - single_tw).max(0),
        LineRule::Exact { .. } => 0,
    }
}

/// How far below the seat of its font a line of a box stands under its
/// line rule, and what it takes below the baseline (law L-BOXLINE, R-29).
/// The steps between the lines are the ones of the fonts.
fn box_line_seat(rule: &LineRule, metrics: &LineMetrics) -> (i32, i32) {
    if let LineRule::AtLeast { twips } = *rule {
        let extra_tw = twips - ascent_tw(metrics) - descent_tw(metrics);
        return (extra_tw.max(0), descent_tw(metrics));
    }
    let own = band_effective(rule, metrics);
    (ascent_tw(&own) - ascent_tw(metrics), descent_tw(&own))
}

/// L-TXBX-PARAFTER (G3 lotto 33, the measured L5-199 golden p13):
/// the inter-block line step of a textbox paragraph - the departing
/// paragraph's own rule read on the MARK probe's single. `atLeast`
/// floors at `max(single, N)` (the carrier: the 280 floor over the
/// 230 single of the Arial mark, golden pitch 450 = 280 + 170);
/// `exact` pins N; the auto multiple folds the single like the box's
/// own T22f step law (the mkt-10 calibration `276/240 x single`),
/// the sub-single percent box truncating like `auto_box_tw`.
/// L-BOXSTEP (R-29): under the auto multiple the arriving line brings
/// its own ascent, the one of the departing line stays above.
fn box_boundary_step_tw(prev: &BoxBoundary, arriving: &LineMetrics) -> i32 {
    let single_tw = prev.metrics.single_tw;
    match prev.rule {
        LineRule::Auto { line } if line < 240 => {
            let (ascent_tw, descent_tw) = shaping::auto_box_tw(single_tw, line);
            ascent_tw + descent_tw
        }
        LineRule::Auto { line } => {
            single_tw
                + (((line - 240) as f64 / 240.0) * single_tw as f64).trunc() as i32
                + ascent_tw(arriving)
                - ascent_tw(&prev.metrics)
        }
        LineRule::AtLeast { twips } => single_tw.max(twips),
        LineRule::Exact { twips } => twips,
    }
}

/// G3 (law L-CELL-EXIT-LEAD, errata L-EXIT-bis, `TMP\g3\exitbis\
/// \verbale-passo0.md`): the trailing lead below the ink of a
/// table row - an `auto N > 240` cell paragraph contributes
/// `trunc((N - 240)/240 * S)` where S is the PARAGRAPH'S OWN
/// style-chain single (`lead_single_tw`, the L-TBLROW-STACK-bis
/// refinement of the former document-level seat), not the full
/// font-proportional extra (the interior pitch law above) and not
/// a flat twip count. The layout twin of `exit_lead_tw`; the probe
/// matrix measured the lead font-free (only the style chain's size
/// moves it). Every other rule keeps the `departing_extra_tw`
/// reading (declared lacuna, see the verbale).
fn exit_lead_tw(rule: &LineRule, single_tw: i32, exit_single_tw: i32) -> i32 {
    match *rule {
        LineRule::Auto { line } if line > 240 => shaping::cell_tail_lead_tw(line, exit_single_tw),
        _ => departing_extra_tw(rule, single_tw),
    }
}

/// The bottom-border term of the boundary step (R-04 section 4.1
/// errata): `space + width/8` points; absence and `Nil` contribute
/// nothing. Declared duplication of `layout` (the T12c precedent).
pub(crate) fn border_bottom_tw(border: Option<&BorderBottom>) -> i32 {
    match border {
        Some(border) if border.style != docx_model::BorderStyle::Nil => {
            let pens = if is_double(&border.style) { 3.0 } else { 1.0 };
            round_twips(border.space_pt as f64 + pens * border.width_eighths as f64 / 8.0)
        }
        _ => 0,
    }
}

/// The per-paragraph context of the walk: the resolved geometry and
/// the services the segment passes need. Exists to keep the walk
/// readable - the alternative is a dozen loose arguments.
struct Walk<'a> {
    paragraph: &'a Paragraph,
    styles: &'a Styles,
    shaper: &'a Shaper,
    store: &'a FontStore,
    alignment: Alignment,
    box_left_tw: i32,
    box_width_tw: i32,
    width_pt: f64,
    /// T28x-e: whether this paragraph's breaks read the
    /// justified-compression budget - a justified body paragraph of
    /// a compatibilityMode >= 15 document. The note, header/footer
    /// and cell threads stay natural (declared scope: the measured
    /// letters' law; zero instances elsewhere).
    justify_compression: bool,
    /// C5b: the conditional run props of the table-style condition
    /// the cell's position selects (`w:tblLook` + the row/column
    /// conditions). All-empty on every non-cell paragraph - the
    /// ordinary resolution. `Copy`, no extra lifetime.
    cond_run: docx_styles::TableCondProps,
    /// G3 (law L-AUTOCONTRAST): this paragraph sits in a table cell
    /// whose EFFECTIVE background is dark (the cell's own solid/fill
    /// shading or the table-style band, resolved by the caller) - an
    /// `auto`-colored run (a `None` through the whole cascade) fills
    /// WHITE here. `false` on every non-cell paragraph.
    dark_cell: bool,
    /// L-TRAILSPACE-C (G3 lotto 20, additive I-05 amendment): this
    /// paragraph sits in a table cell - its breaks read
    /// `break_lines_in_cell_tail_glue_with`, where a remainder of
    /// spaces alone never opens a line of its own. `false` on every
    /// other paragraph.
    in_cell: bool,
    /// L-NBSPGLUE (G3 batch 12 re-diagnosis): the document runs a
    /// MODERN compatibility mode (`compatibilityMode` absent or >=
    /// 15) - the paragraph-end NBSP tail machine may fire in a cell. A
    /// legacy mode (< 15, the L4-121 mode-14 A/B) keeps it off there: no
    /// break, no ghost, the tail invisible. The body does not read it.
    glue_modern: bool,
    /// L-SLANTFIT (R-03): an explicit compatibility mode of 15 or more -
    /// a line that ends in italic keeps its room.
    italic_room: bool,
}

/// Whether the run draws an underline: `none` is declared off (R-01 D8).
fn draws_underline(props: &RunProps) -> bool {
    !matches!(
        props.underline,
        None | Some(docx_model::UnderlineStyle::None)
    )
}

impl Walk<'_> {
    /// Shapes the runs of a segment whose lines break at a real width.
    fn shape(
        &self,
        runs: &[ShapeRun],
        blank_blocked: &[bool],
        flags: &[RunFlags],
    ) -> Result<ShapedText, EngineError> {
        let no_break: Vec<bool> = flags.iter().map(|flag| flag.no_break).collect();
        let opens: Vec<bool> = flags.iter().map(|flag| flag.opens).collect();
        let shaped = self.shaper.shape_no_break(runs, blank_blocked, &no_break)?;
        let shaped = shaped
            .with_italic_room(self.italic_room)
            .with_portions(&opens);
        let Some((rule, _)) = flags.iter().find_map(|flag| flag.hyphen) else {
            return Ok(shaped);
        };
        let marks: Vec<_> = flags
            .iter()
            .map(|flag| flag.hyphen.map(|(_, mark)| mark))
            .collect();
        Ok(shaped.with_hyphenation(rule, &marks))
    }

    /// The hyphen `run` divides its words with, when the document asks for
    /// it and the paragraph and the language of the run allow it (law
    /// L-HYPHENATE, R-47). A run in `w:caps` keeps its words whole.
    fn hyphen_of(
        &self,
        props: &RunProps,
        run: &ShapeRun,
        table: &FontTable,
    ) -> Result<Option<(shaping::Hyphenation, shaping::HyphenMark)>, EngineError> {
        let language = props.language.as_deref();
        let Some(language) = language.and_then(shaping::HyphenLanguage::of_tag) else {
            return Ok(None);
        };
        if props.caps.unwrap_or(false) {
            return Ok(None);
        }
        let resolved = self.styles.resolve_paragraph(self.paragraph);
        let asked = resolved.suppress_auto_hyphens == Some(false);
        // A paragraph that asks for its divisions gets them without a word
        // of the document (`sonda461.py`).
        let rule = match (table.hyphenation, resolved.suppress_auto_hyphens) {
            (_, Some(true)) | (None, None) => return Ok(None),
            (Some(rule), _) => rule,
            (None, Some(false)) => docx_model::AutoHyphenation {
                zone_tw: 0,
                consecutive_limit: 0,
                keep_capitals: false,
            },
        };
        let shaped = self.shaper.shape(&[ShapeRun {
            text: "-".to_string(),
            ..run.clone()
        }])?;
        if shaped.glyph_count() != 1 {
            return Ok(None);
        }
        let hyphen = shaped.glyph(0);
        Ok(Some((
            shaping::Hyphenation {
                // A paragraph that asks for its divisions knows neither
                // the zone nor the limit of the document.
                zone_pt: match asked {
                    true => 0.0,
                    false => f64::from(rule.zone_tw) / 20.0,
                },
                limit: (rule.consecutive_limit > 0 && !asked).then_some(rule.consecutive_limit),
                capitals: !rule.keep_capitals,
            },
            shaping::HyphenMark {
                language,
                glyph: hyphen.id,
                advance_pt: hyphen.advance_pt,
                advance_units: hyphen.advance_units,
            },
        )))
    }

    /// L-NBSPGLUE (re-diagnosis): the paragraph-end tail machine's
    /// regime for this paragraph - the full law on a modern
    /// left-aligned paragraph, `BreakOnly` on a justified one (the
    /// structural break fires, the tail renders inline, no ghost -
    /// the mw-ust raw dump), `Off` when the machine is off (a cell in a
    /// legacy compatibility mode) or the flow does not end here (a math
    /// zone, an image after the tail - the L6-236 census artifact).
    fn tail_glue(&self, final_flow: bool) -> shaping::TailGlue {
        if !final_flow || (self.in_cell && !self.glue_modern) {
            shaping::TailGlue::Off
        } else if self.alignment == Alignment::Justify {
            shaping::TailGlue::BreakOnly
        } else {
            shaping::TailGlue::Full
        }
    }
}

/// L-TRAILSPACE-C: the paragraph's break entry point - the table-cell
/// machine when the walk sits in a cell, the ordinary body law
/// otherwise.
fn break_cell_or_body(
    shaped: &shaping::ShapedText,
    walk: &Walk<'_>,
    first_width_pt: f64,
    rest_width_pt: f64,
    glue: shaping::TailGlue,
) -> Vec<shaping::Line> {
    if walk.in_cell {
        shaped.break_lines_in_cell_tail_glue_with(
            first_width_pt,
            rest_width_pt,
            walk.compression(),
            glue,
        )
    } else {
        shaped.break_lines_tail_glue_with(first_width_pt, rest_width_pt, walk.compression(), glue)
    }
}

/// L-PALETTE (DOCX-NEW causa 19): the tracked-change mark of a run -
/// the stroke pattern by wrapper kind and the color by author (the
/// palette in order of first appearance, measured on the LO streams;
/// the moves take the pure green (0,128,0), law L-MOVES).
fn revision_mark(revision: docx_model::Revision) -> pdf_out::RevisionMark {
    const PALETTE: [(f64, f64, f64); 6] = [
        (198.0 / 255.0, 146.0 / 255.0, 0.0),
        (6.0 / 255.0, 70.0 / 255.0, 162.0 / 255.0),
        (87.0 / 255.0, 157.0 / 255.0, 28.0 / 255.0),
        (105.0 / 255.0, 43.0 / 255.0, 157.0 / 255.0),
        (197.0 / 255.0, 0.0, 11.0 / 255.0),
        (0.0, 128.0 / 255.0, 128.0 / 255.0),
    ];
    const MOVE_GREEN: (f64, f64, f64) = (0.0, 128.0 / 255.0, 0.0);
    let palette = PALETTE[revision.author as usize % PALETTE.len()];
    let (kind, color) = match revision.kind {
        docx_model::RevisionKind::Delete => (pdf_out::RevisionMarkKind::Strike, palette),
        docx_model::RevisionKind::Insert => (pdf_out::RevisionMarkKind::Underline, palette),
        docx_model::RevisionKind::MoveFrom => (pdf_out::RevisionMarkKind::DoubleStrike, MOVE_GREEN),
        docx_model::RevisionKind::MoveTo => {
            (pdf_out::RevisionMarkKind::DoubleUnderline, MOVE_GREEN)
        }
    };
    pdf_out::RevisionMark {
        kind,
        color: pdf_out::Color {
            r: color.0,
            g: color.1,
            b: color.2,
        },
    }
}

/// L-DEF (campaign DOCX-NEW, causa 1 DOCDEFAULTS-COMPOSE): the
/// emergency family of a resolved run whose whole cascade -
/// docDefaults included - carries none: Times New Roman, whatever the
/// theme says; Calibri without a styles part (L-NODEFAULTS, R-04).
fn ldef_family(props: &RunProps, styles: &Styles) -> String {
    props.font_family.clone().unwrap_or_else(|| {
        let bare = lacks_styles_part(styles);
        if bare { "Calibri" } else { "Times New Roman" }.to_string()
    })
}

/// L-DEF size: 10 pt, the default LibreOffice renders when
/// docDefaults carries no `w:sz` (measured on five no-size goldens:
/// the dominant `Tf` operator, e.g. 810 of 868 on L2-25); 11 pt
/// without a styles part (L-NODEFAULTS, R-04).
fn ldef_size(props: &RunProps, styles: &Styles) -> f64 {
    match props.font_size {
        Some(size) => size.to_points(),
        None if lacks_styles_part(styles) => 11.0,
        None => 10.0,
    }
}

/// The resolver reports a missing styles part and declares nothing for it
/// (I-03): the engine owns its defaults.
fn lacks_styles_part(styles: &Styles) -> bool {
    let notes = &styles.report().notes;
    notes.contains(&docx_styles::StyleNote::StylesPartMissing)
}

/// L-OPENSYMBOL-MARKERFALLBACK (G3 lotto 21): a marker text is SYMBOLIC
/// when it carries at least one character and none of them is
/// alphanumeric - the shape of the bullet levels the law covers ('●'
/// U+25CF, '▪' U+25AA, '♦' U+2666). The text markers ("1.") are
/// excluded on measured evidence: LibreOffice answers a missing family
/// on them with family matching, not the symbol fallback ('Arial Bold'
/// -> ArialMT on the L3-071/L4-105 goldens, `TMP\g3\diag-c10` step5b
/// falsification).
fn symbolic_marker_text(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|character| !character.is_alphanumeric())
}

/// G3 (law LNNUM-DRIFT, `TMP\g3\lnnumdrift\verbale-passo0.md`
/// section 3): the font the line-number column shapes on - the
/// DOCUMENT-DEFAULT run (`w:rPrDefault` resolved alone: family
/// through the theme with the L-DEF fallbacks, never the numbered
/// line's own; the size with the 10pt spec default), selected once
/// per document through the walk's font table before it closes.
/// Returns the render font index and the size.
pub(crate) fn number_column_font(
    styles: &Styles,
    store: &FontStore,
    table: &mut FontTable,
) -> Result<(usize, f64), EngineError> {
    let props = styles.default_run();
    let family = ldef_family(&props, styles);
    let size_pt = ldef_size(&props, styles);
    let (_face, index) = table.select(
        store,
        &family,
        props.bold.unwrap_or(false),
        props.italic.unwrap_or(false),
    )?;
    Ok((index, size_pt))
}

impl Walk<'_> {
    /// T28x-e: the compression factor this paragraph's breaks read -
    /// the public constant when the justified-compression budget is
    /// on, zero otherwise.
    fn compression(&self) -> f64 {
        if self.justify_compression {
            shaping::K_JUSTIFY_COMPRESSION
        } else {
            0.0
        }
    }

    /// G3 (law L-AUTOCONTRAST): the fill of one run of this
    /// paragraph - the ordinary [`fill_color`] with the dark-cell
    /// inversion: a run whose color is `auto` through the whole
    /// cascade (`None`, the Word default) fills WHITE when the
    /// effective cell background is dark. An explicit color never
    /// inverts (the verbale's v2 probe: explicit black on black stays
    /// black). Every Walk consumption of the run color reads this -
    /// the text runs, the small-caps segments, the tab leader and
    /// the numbering marker: one law, one predicate.
    fn run_fill(&self, props: &RunProps) -> pdf_out::Color {
        if props.color.is_none() && self.dark_cell {
            pdf_out::Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
            }
        } else {
            fill_color(props.color)
        }
    }

    /// The runs of one segment: the shaper input, the L-SDT-ROOM
    /// blank-blocked flags (parallel to the shape runs), the
    /// placement data in the same order and the checkbox geometry,
    /// keyed by run index (empty chunks skipped on every side, so
    /// the indices stay aligned).
    fn runs(&self, chunks: &[Chunk<'_>], table: &mut FontTable) -> Result<RunsOutput, EngineError> {
        let mut shape_runs = Vec::new();
        let mut blank_blocked = Vec::new();
        let mut no_break = Vec::new();
        let mut line_runs = Vec::new();
        let mut marks = RunMarks::default();
        let mut last_run: Option<&Run> = None;
        let mut last_class = None;
        for chunk in chunks {
            // L-PORTIONFIT: only the first piece of a run opens one.
            let mut opens = chunk.run.opens_portion
                && !last_run.is_some_and(|run| std::ptr::eq(run, chunk.run));
            last_run = Some(chunk.run);
            // G3 (law L-FORMCHECK): the checkbox chunk - the atom is a
            // synthetic NBSP of the CONTROL font (the run that closed
            // the field, the chunk's own run) with its advance
            // overridden to the font's lineHeight, never emitting ink
            // (the L-ZEROINK placement path advances the pen, notes
            // nothing and places nothing). The square geometry rides
            // the run-keyed vector the line assembly reads back.
            if let Some(checked) = chunk.checkbox {
                let props = self.run_props(chunk.run);
                let family = ldef_family(&props, self.styles);
                let size_pt = ldef_size(&props, self.styles);
                let (face, font_index) = table.select(
                    self.store,
                    &family,
                    props.bold.unwrap_or(false),
                    props.italic.unwrap_or(false),
                )?;
                let metrics = table.face_metrics(font_index);
                let em = f64::from(metrics.units_per_em);
                // The law (sonda matrix): W = lineHeight = (asc + gap +
                // |desc|) x S, the square W - 50 tw, its top
                // round((asc + gap) x S x 20) - 25 tw above the
                // baseline, inset 25 tw from the pen.
                let ascent_gap = f64::from(metrics.hhea.ascender + metrics.hhea.line_gap);
                let descent = f64::from(-metrics.hhea.descender);
                let line_height_tw = ((ascent_gap + descent) / em * size_pt * 20.0).round() as i32;
                shape_runs.push(ShapeRun {
                    text: "\u{a0}".to_string(),
                    face,
                    size_pt,
                    // The control's metrics own the atom: no kern, no
                    // tracking, no scale (the measured law reads the
                    // font's box alone).
                    kern: false,
                    tracking_pt: 0.0,
                    scale_percent: 100,
                    advance_tw: Some(line_height_tw),
                    raise_tw: 0,
                    box_size_pt: None,
                    space_advance_em: None,
                    compression_space_pt: None,
                });
                blank_blocked.push(false);
                no_break.push(RunFlags {
                    no_break: false,
                    opens,
                    hyphen: None,
                });
                line_runs.push(LineRun {
                    font: font_index,
                    size_pt,
                    color: self.run_fill(&props),
                    underline: false,
                    highlight: None,
                    baseline_offset_tw: 0,
                    units_per_em: metrics.units_per_em,
                    tracking_tw: 0,
                    revision: None,
                    scale: 1.0,
                    zero_ink: true,
                    glyph_scale: 1.0,
                });
                marks.checkboxes.push((
                    line_runs.len() - 1,
                    CheckBoxGeom {
                        dx_tw: 25,
                        top_tw: (ascent_gap / em * size_pt * 20.0).round() as i32 - 25,
                        side_tw: line_height_tw - 50,
                        checked,
                    },
                ));
                continue;
            }
            if chunk.text.is_empty() {
                continue;
            }
            let props = self.run_props(chunk.run);
            // Causa 19 (REVISIONI-MARCHE): a run parsed inside a
            // tracked-change wrapper paints in the mark color and
            // carries its stroke pattern.
            let revision = chunk.run.revision.map(revision_mark);
            // DOCX-NEW causa 8 (law L-CAPS): the all-caps run
            // uppercases before shaping - the glyphs, the widths
            // and the text layer all read the uppercase form (the
            // golden master renders it that way).
            let text = if props.caps.unwrap_or(false) {
                chunk.text.to_uppercase()
            } else {
                chunk.text.clone()
            };
            // G3 SCRIPT-COMPLESSI (law L-SIZCS): the run splits into
            // script segments - the CTL text of the chunk shapes at
            // `w:szCs` and bolds/italicizes at `w:bCs`/`w:iCs`, the
            // Latin text keeps the plain properties, and the
            // whitespace attaches to the preceding strong segment
            // (the `lo-ctl3` per-glyph probe). The kerning across a
            // segment boundary is lost (the small-caps lacuna's
            // shape).
            let mut pieces: VecDeque<(script::ScriptClass, SymbolPiece)> =
                script::segments_after(&text, props.font_hint, last_class)
                    .into_iter()
                    .flat_map(|(class, text)| {
                        let balanced = table.balanced_spaces && class == script::ScriptClass::Latin;
                        let parts = if balanced {
                            balanced_parts(&text)
                        } else {
                            vec![(text, false)]
                        };
                        parts.into_iter().map(move |(text, wide)| match wide {
                            true => (class, SymbolPiece::WideSpaces(text)),
                            false => (class, SymbolPiece::Whole(text)),
                        })
                    })
                    .collect();
            last_class = pieces.back().map(|(class, _)| *class).or(last_class);
            while let Some((class, piece)) = pieces.pop_front() {
                // DOCX-NEW causa 8 (law L-SYM): a symbol chunk shapes
                // in its declared family - the `w:sym` font, not the
                // resolved run family. The run's own size and style
                // props still apply (the golden scales the symbol with
                // the carrying run). G3 L-SCRIPTSLOT: the script
                // classes resolve their own slots - the CTL text
                // through `w:cs` (the default CTL family when nothing
                // resolves), the CJK text through `w:eastAsia`, the
                // Latin text through the ascii slot as before.
                let family = match (&piece, &chunk.sym) {
                    (SymbolPiece::Borrowed(_, family), _) => (*family).to_string(),
                    (_, Some(declared)) => declared.clone(),
                    (_, None) => match class {
                        script::ScriptClass::Ctl => match &props.font_family_cs {
                            Some(family)
                                if !props.bold_cs.unwrap_or(false)
                                    && !props.italic_cs.unwrap_or(false) =>
                            {
                                table.complex_family(self.store, family)
                            }
                            Some(family) => family.clone(),
                            None => script::CTL_DEFAULT_FAMILY.to_string(),
                        },
                        script::ScriptClass::EastAsia => match &props.font_family_east_asia {
                            Some(family) => table.east_asian_family(self.store, family),
                            None => ldef_family(&props, self.styles),
                        },
                        _ => ldef_family(&props, self.styles),
                    },
                };
                let size_pt = match class {
                    script::ScriptClass::Ctl => props
                        .font_size_cs
                        .map_or_else(|| ldef_size(&props, self.styles), |size| size.to_points()),
                    _ => ldef_size(&props, self.styles),
                };
                // The measured matrix: `w:b` alone never bolds the
                // CTL text, `w:bCs` does - and only the CTL segment.
                let bold = match class {
                    script::ScriptClass::Ctl => props.bold_cs.unwrap_or(false),
                    _ => props.bold.unwrap_or(false),
                };
                let italic = match class {
                    script::ScriptClass::Ctl => props.italic_cs.unwrap_or(false),
                    _ => props.italic.unwrap_or(false),
                };
                let (mut face, mut font_index) = table.select(self.store, &family, bold, italic)?;
                // L-SYMFALL (R-38): the symbols the face lacks leave the
                // segment for the ladder.
                let borrowed = matches!(piece, SymbolPiece::Borrowed(..));
                let anchor = matches!(piece, SymbolPiece::Anchor);
                let wide = matches!(piece, SymbolPiece::WideSpaces(_));
                let text = match piece {
                    SymbolPiece::Whole(text) => {
                        let split = table.symbol_pieces(self.store, &face, &text, bold, italic)?;
                        if !split.is_empty() {
                            for piece in split.into_iter().rev() {
                                pieces.push_front((class, piece));
                            }
                            continue;
                        }
                        text
                    }
                    SymbolPiece::Own(text)
                    | SymbolPiece::WideSpaces(text)
                    | SymbolPiece::Borrowed(text, _) => text,
                    SymbolPiece::Anchor => "\u{a0}".to_string(),
                };
                // G3 L-SCRIPTSLOT: the coverage ladder of the CTL
                // segment - a face that cannot map the segment's
                // characters (the bench's italic Arial carries no
                // Arabic) retries the measured families, Tahoma
                // first. The style carries over (the ladder faces
                // without an italic variant degrade through the
                // store's approximation, exactly like the reference's
                // Tahoma). Latin and CJK segments never ladder.
                if class == script::ScriptClass::Ctl && !script::covered(&face, &text) {
                    for ladder in script::CTL_FALLBACK_LADDER {
                        let (try_face, try_index) =
                            table.select(self.store, ladder, bold, italic)?;
                        if script::covered(&try_face, &text) {
                            face = try_face;
                            font_index = try_index;
                            break;
                        }
                    }
                }
                // The vertAlign law (T12d): the reduced size shapes the
                // glyphs and widths, the offset shifts the baseline at
                // emission. The line box is untouched by construction.
                // L-POSITION (R-04): `w:position` wins over it and moves
                // the line box too.
                let metrics = table.face_metrics(font_index);
                let raise_tw = raise_tw(&props, size_pt, metrics.hhea, metrics.units_per_em);
                let placement = props
                    .vert_align
                    .filter(|_| raise_tw == 0)
                    .map(|kind| vert_align_run(size_pt, metrics.hhea, metrics.units_per_em, kind));
                let run_size_pt = placement.map_or(size_pt, |placed| placed.size_pt);
                // T12e (K1/T1): the kern consumption is boolean on
                // val > 0 (the golden ignores the ECMA half-point
                // threshold); the tracking law is val/20 pt per glyph.
                // DOCX-NEW causa 10 (law L-SMALLCAPS): the small-caps run
                // uppercases with the originally-lowercase letters at
                // 0.8x the run size and the originally-uppercase letters
                // (and the non-letters) at full size (measured on the LO
                // probe: Tf 9.6 on a 12 pt run, 14.4 on 18 pt). The chunk
                // splits into same-case segments, each its own
                // ShapeRun/LineRun pair - the kerning across a segment
                // boundary is lost (declared lacuna, the letter-case
                // boundaries). The interplay with `w:caps` (both on) is
                // unmeasured: `w:caps` wins, the small-caps transform
                // only fires alone.
                if props.small_caps.unwrap_or(false) && !props.caps.unwrap_or(false) {
                    let mut segments: Vec<(String, bool)> = Vec::new();
                    for character in text.chars() {
                        let full = !character.is_lowercase();
                        let upper = character.to_uppercase().next().unwrap_or(character);
                        match segments.last_mut() {
                            Some((segment, segment_full)) if *segment_full == full => {
                                segment.push(upper);
                            }
                            _ => segments.push((upper.to_string(), full)),
                        }
                    }
                    // Every stretch of one size balances its own spaces.
                    let balanced = table.balanced_spaces && class == script::ScriptClass::Latin;
                    let segments = segments.into_iter().flat_map(|(segment, full)| {
                        let parts = if balanced {
                            balanced_parts(&segment)
                        } else {
                            vec![(segment, false)]
                        };
                        parts
                            .into_iter()
                            .map(move |(part, wide)| (part, full, wide))
                    });
                    for (segment, full, wide) in segments {
                        let segment_size = if full { run_size_pt } else { run_size_pt * 0.8 };
                        // L-ZEROINK: a spaces-only SEGMENT (the small-caps
                        // transform keeps spaces at full size) stays zero
                        // ink like the plain branch below - never a
                        // synthetic mirror chunk.
                        let zero_ink = !chunk.mirror && segment.bytes().all(|byte| byte == b' ');
                        let scale = shaping::text_scale(
                            &face,
                            segment_size,
                            props.text_scale.unwrap_or(100),
                        );
                        let glyph_scale = shaping::glyph_scale(
                            &face,
                            segment_size,
                            props.text_scale.unwrap_or(100),
                        );
                        shape_runs.push(ShapeRun {
                            text: segment,
                            face: face.clone(),
                            size_pt: segment_size,
                            kern: props.kern.is_some_and(|value| value > 0),
                            tracking_pt: f64::from(tracking_tw(&props, segment_size)) / 20.0,
                            scale_percent: props.text_scale.unwrap_or(100),
                            advance_tw: None,
                            raise_tw,
                            box_size_pt: Some(if borrowed { 0.0 } else { run_size_pt }),
                            space_advance_em: wide.then_some(0.5 / scale),
                            compression_space_pt: None,
                        });
                        // L-SDT-ROOM: the small-caps transform keeps the
                        // spaces at full size - a blocked spaces segment
                        // counts its metrics like the plain branch below.
                        blank_blocked.push(chunk.sdt_blocked);
                        // L-NOBREAKHYPHEN: the element's '-' is not
                        // lowercase - the flag survives the small-caps
                        // split whole (one segment).
                        no_break.push(RunFlags {
                            no_break: chunk.no_break_hyphen,
                            opens: std::mem::take(&mut opens),
                            hyphen: None,
                        });
                        if chunk.field {
                            marks.fields.push(line_runs.len());
                        }
                        line_runs.push(LineRun {
                            font: font_index,
                            size_pt: segment_size,
                            color: revision.map_or(self.run_fill(&props), |mark| mark.color),
                            underline: draws_underline(&props),
                            highlight: highlight_color(props.highlight),
                            baseline_offset_tw: placement
                                .map_or(raise_tw, |placed| placed.baseline_offset_tw),
                            units_per_em: table.face_metrics(font_index).units_per_em,
                            tracking_tw: tracking_tw(&props, segment_size),
                            revision,
                            scale,
                            zero_ink,
                            glyph_scale,
                        });
                    }
                    continue;
                }
                // L-ZEROINK (G3): the run's whole text is ASCII spaces -
                // the rsid separator shape, never a synthetic mirror
                // chunk (the column-break and tab mirrors keep their
                // T10/T18c emission). Computed BEFORE the text moves
                // into the shaper input - on the CHUNK's text, never
                // the segment's: a whitespace segment of a mixed chunk
                // (the L-SCRIPTSLOT split) renders like the reference
                // does (the `lo-ctl3` case 08 spaces).
                let zero_ink =
                    anchor || (!chunk.mirror && chunk.text.bytes().all(|byte| byte == b' '));
                // L-SSIM-037-QUATER: the eastAsia space of a `w:hint`
                // run with the eastAsia slot absent advances 0.5 em of
                // the body (the bench lacks the golden's NSimSun).
                // L-BALANCESPACE (R-10): any of them, with the switch.
                let space_advance_em = if wide {
                    let scale = props.text_scale.unwrap_or(100);
                    // The text scale leaves the half em alone.
                    Some(0.5 / shaping::text_scale(&face, run_size_pt, scale))
                } else {
                    (class == script::ScriptClass::EastAsia
                        && (table.balanced_spaces
                            || props.font_hint == Some(docx_model::FontHint::EastAsia)
                                && props.font_family_east_asia.is_none()))
                    .then_some(0.5)
                };
                // L-JUSTLATIN (R-03): the justified compression reads the
                // space of the Latin font, whatever font sets it.
                let compression_space_pt = if self.justify_compression
                    && class == script::ScriptClass::EastAsia
                    && text.contains(' ')
                {
                    let latin = ldef_family(&props, self.styles);
                    let (face, _) = table.select(self.store, &latin, bold, italic)?;
                    let space = self.shaper.shape(&[ShapeRun {
                        text: " ".to_string(),
                        face,
                        size_pt: run_size_pt,
                        kern: false,
                        tracking_pt: 0.0,
                        scale_percent: 100,
                        advance_tw: None,
                        raise_tw: 0,
                        box_size_pt: None,
                        space_advance_em: None,
                        compression_space_pt: None,
                    }])?;
                    let line = space.break_lines(f64::INFINITY).into_iter().next();
                    line.map(|line| line.width_pt)
                } else {
                    None
                };
                let scale =
                    shaping::text_scale(&face, run_size_pt, props.text_scale.unwrap_or(100));
                let glyph_scale =
                    shaping::glyph_scale(&face, run_size_pt, props.text_scale.unwrap_or(100));
                shape_runs.push(ShapeRun {
                    text,
                    face,
                    size_pt: run_size_pt,
                    kern: props.kern.is_some_and(|value| value > 0),
                    tracking_pt: f64::from(tracking_tw(&props, run_size_pt)) / 20.0,
                    scale_percent: props.text_scale.unwrap_or(100),
                    advance_tw: anchor.then_some(0),
                    raise_tw,
                    box_size_pt: if borrowed {
                        Some(0.0)
                    } else {
                        placement.map(|_| size_pt)
                    },
                    space_advance_em,
                    compression_space_pt,
                });
                let hyphen = match shape_runs.last() {
                    Some(run) if !anchor => self.hyphen_of(&props, run, table)?,
                    _ => None,
                };
                no_break.push(RunFlags {
                    no_break: chunk.no_break_hyphen,
                    opens: std::mem::take(&mut opens),
                    hyphen,
                });
                if chunk.field {
                    marks.fields.push(line_runs.len());
                }
                line_runs.push(LineRun {
                    font: font_index,
                    size_pt: run_size_pt,
                    color: revision.map_or(self.run_fill(&props), |mark| mark.color),
                    underline: draws_underline(&props),
                    highlight: highlight_color(props.highlight),
                    baseline_offset_tw: placement
                        .map_or(raise_tw, |placed| placed.baseline_offset_tw),
                    units_per_em: table.face_metrics(font_index).units_per_em,
                    tracking_tw: tracking_tw(&props, run_size_pt),
                    revision,
                    scale,
                    zero_ink,
                    glyph_scale,
                });
            }
        }
        Ok((shape_runs, blank_blocked, no_break, line_runs, marks))
    }

    /// The resolved placement of the tab run (T18c): the face that
    /// owns the leader - the dot glyph and its pitch (probe-tabs
    /// p2) - and its `LineRun`. Declared duplication of the
    /// resolution half of [`Walk::runs`]: extracting a shared
    /// helper would rewrite the frozen path, so the tab path pins
    /// its own copy (GREEN minimality; a future refactor may
    /// unify them).
    fn tab_run(
        &self,
        run: &Run,
        table: &mut FontTable,
    ) -> Result<(FontFace, LineRun), EngineError> {
        let props = self.run_props(run);
        let family = ldef_family(&props, self.styles);
        let size_pt = ldef_size(&props, self.styles);
        let (face, font_index) = table.select(
            self.store,
            &family,
            props.bold.unwrap_or(false),
            props.italic.unwrap_or(false),
        )?;
        let metrics = table.face_metrics(font_index);
        let raise_tw = raise_tw(&props, size_pt, metrics.hhea, metrics.units_per_em);
        let placement = props
            .vert_align
            .filter(|_| raise_tw == 0)
            .map(|kind| vert_align_run(size_pt, metrics.hhea, metrics.units_per_em, kind));
        let run_size_pt = placement.map_or(size_pt, |placed| placed.size_pt);
        let scale = shaping::text_scale(&face, run_size_pt, props.text_scale.unwrap_or(100));
        let glyph_scale = shaping::glyph_scale(&face, run_size_pt, props.text_scale.unwrap_or(100));
        Ok((
            face,
            LineRun {
                font: font_index,
                size_pt: run_size_pt,
                color: self.run_fill(&props),
                underline: draws_underline(&props),
                highlight: highlight_color(props.highlight),
                baseline_offset_tw: placement.map_or(raise_tw, |placed| placed.baseline_offset_tw),
                units_per_em: table.face_metrics(font_index).units_per_em,
                tracking_tw: tracking_tw(&props, run_size_pt),
                // The tab leader never carries a tracked change (the
                // runs it mirrors may; the leader itself is synthetic).
                revision: None,
                scale,
                zero_ink: false,
                glyph_scale,
            },
        ))
    }

    /// One broken line as a flow/placement pair: the glyphs read
    /// back from the shaper (I-05 amendment) with their clusters
    /// noted into the font's ToUnicode map. `first_box` overrides
    /// the thread box of the paragraph's first line only (T18a,
    /// R-05 par. 4.3).
    ///
    /// The justify exemption follows the reference: the line that
    /// closes a segment - the paragraph's last line, or the line
    /// before an embedded page break - is not stretched.
    fn line(
        &self,
        shaped: &ShapedText,
        broken_line: &shaping::Line,
        line_runs: &[LineRun],
        marks: &RunMarks,
        first_box: Option<&FirstLineBox>,
        table: &mut FontTable,
    ) -> Result<(LineFlow, ComposedLine), EngineError> {
        let line_runs = drawn_runs(shaped, broken_line, line_runs);
        let (glyphs, actual, uses) = collect_glyphs(shaped, broken_line, 0, &line_runs, table)?;
        // G3 (law L-FORMCHECK): the checkbox atoms of this line - one
        // mark per glyph of a checkbox run (the run owns exactly one
        // synthetic NBSP), carrying the square geometry the placement
        // reads back at the atom's pen.
        let boxes = checkbox_marks(&glyphs, 0, 0, marks);
        let (box_left_tw, box_width_tw) = match first_box {
            Some(first) => (first.left_tw, first.width_tw),
            None => (self.box_left_tw, self.box_width_tw),
        };
        let metrics = if self.only_blanks() {
            self.pilcrow_metrics(table)?
        } else {
            broken_line.metrics
        };
        Ok((
            LineFlow {
                metrics,
                box_left_tw,
                box_width_tw,
                page_break_after: false,
                column_break_after: false,
                image_height_tw: None,
            },
            ComposedLine {
                alignment: self.alignment,
                last_line: matches!(
                    broken_line.break_kind,
                    // T30d: the compressed close is NOT exempt - the
                    // placement squeezes the line to the filo (the
                    // golden master's razor last line).
                    BreakKind::ParagraphEnd
                ),
                // L-COMPR-LAST + MODE-15 (errata T28x-e): the
                // overfull admission through the budget carries the
                // squeeze flag - the negative e-rule of the
                // placement (the p7a law). The T30d compressed close
                // AND the mid-paragraph space admission ride it: the
                // golden master squeezes both to the filo, never
                // natural past the margin.
                compressed: broken_line.compressed,
                marker: None,
                anchors: Vec::new(),
                runs: line_runs,
                glyphs,
                actual,
                uses,
                images: Vec::new(),
                math: Vec::new(),
                checkboxes: boxes,
                width_pt: broken_line.width_pt,
                centre_pt: Some(line_end_pt(shaped, broken_line, marks)),
            },
        ))
    }

    /// The flow/placement pair of one image line (T19, the image
    /// line metrics law): the image is an unbreakable inline box
    /// whose bottom sits on the baseline - the line ascent grows
    /// to `max(pilcrow ascent, image height)`, the descent keeps
    /// the pilcrow's (the image adds no descent) and the single
    /// step is zero, so the boundary arithmetic of R-04 reads a
    /// pure font step below an image line (the image -> image and
    /// image -> caption boundaries of the passo-0 measures).
    #[allow(clippy::too_many_arguments)]
    // T31q-A2: the wrap distances join the signature - the padded
    // object law reads them at the placement.
    fn image_line(
        &self,
        image: usize,
        width_tw: i32,
        height_tw: i32,
        dist_left_tw: i32,
        dist_right_tw: i32,
        src_rect: Option<docx_model::SrcRect>,
        // The resolved rule of the paragraph: a cell adds its table style.
        line_spacing: Option<LineSpacing>,
        first_box: Option<&FirstLineBox>,
        table: &mut FontTable,
    ) -> Result<(LineFlow, ComposedLine), EngineError> {
        // L-IMGSTRUT (R-43): the paragraph STYLE's own line, never the
        // mark's, is the least height of the line. A shorter image sits
        // at the top of it.
        let strut_tw = self.style_single_tw(table)?;
        // G3 (law L-IMGLINE, `TMP\g3\diag-geom\verbale.md` legge 3):
        // the image line OWNS the box - the image is pure ascent and
        // the descent is ZERO under single and atLeast spacing (the
        // mark, its `w:pPr/w:rPr` size and the trailing space-only
        // runs are inert); an AUTO multiple leaves its excess BELOW
        // the image, `(ratio - 1) x single(style)` twips (the
        // line-rule sweep: TNR 10 pt at 276/360/480 gains
        // 34/115/231 tw; the mkt-06 corpus golden measures
        // 0.15 x the Cambria single, NOT the mark's descent - the
        // T19 "pilcrow descent" reading was a misattribution the
        // raster gate's tolerance never falsified).
        let (excess_pt, single_tw) = match line_spacing {
            Some(LineSpacing::Multiple(ratio)) if ratio > 1.0 => {
                (f64::from(ratio - 1.0) * f64::from(strut_tw) / 20.0, 0)
            }
            // Below the single the whole line shrinks by the ratio, the
            // image included: the rule needs the height to scale.
            Some(LineSpacing::Multiple(ratio)) if ratio < 1.0 => (0.0, height_tw.max(strut_tw)),
            _ => (0.0, 0),
        };
        let metrics = LineMetrics {
            ascent_pt: f64::from(height_tw) / 20.0,
            ambient_ascent_pt: 0.0,
            descent_pt: excess_pt + image_strut_pt(height_tw, strut_tw),
            single_tw,
            blank_single_tw: 0,
        };
        let (box_left_tw, box_width_tw) = match first_box {
            Some(first) => (first.left_tw, first.width_tw),
            None => (self.box_left_tw, self.box_width_tw),
        };
        Ok((
            LineFlow {
                metrics,
                box_left_tw,
                box_width_tw,
                page_break_after: false,
                column_break_after: false,
                image_height_tw: Some(height_tw),
            },
            ComposedLine {
                centre_pt: None,
                alignment: self.alignment,
                last_line: true,
                compressed: false,
                marker: None,
                anchors: Vec::new(),
                runs: Vec::new(),
                images: vec![LineImage {
                    image,
                    width_tw,
                    height_tw,
                    x_offset_tw: None,
                    in_row: None,
                    dist_left_tw,
                    dist_right_tw,
                    // L-SRCRECT (G3, law 4): the crop is render-only
                    // - the metrics above read the extent (the
                    // visible region), never the enlarged frame.
                    crop: src_rect
                        .and_then(|src| crate::align::crop_extents(src, width_tw, height_tw)),
                }],
                math: Vec::new(),
                glyphs: Vec::new(),
                actual: Vec::new(),
                uses: Vec::new(),
                // T31q-A2: the line's own width is the padded
                // object (extent + distL + distR) - what the flow
                // and the justification arithmetic see.
                width_pt: f64::from(width_tw + dist_left_tw + dist_right_tw) / 20.0,
                checkboxes: Vec::new(),
            },
        ))
    }

    /// The width of a run of blanks, in twips: a no-break space is as wide
    /// as a blank and never hangs at the line end.
    fn blanks_width_tw(&self, chunks: &[Chunk], table: &mut FontTable) -> Result<i32, EngineError> {
        let solid: Vec<Chunk> = chunks
            .iter()
            .cloned()
            .map(|mut chunk| {
                chunk.text = chunk.text.replace(' ', "\u{a0}");
                chunk
            })
            .collect();
        let (runs, blocked, no_break, _, _) = self.runs(&solid, table)?;
        if runs.is_empty() {
            return Ok(0);
        }
        let shaped = self.shape(&runs, &blocked, &no_break)?;
        let line = shaped.break_lines(f64::INFINITY).into_iter().next();
        Ok(line.map_or(0, |line| round_twips(line.width_pt)))
    }

    /// The flow/placement pair of a header/footer line carrying
    /// several adjacent inline images (L4-074, golden master): the
    /// images share ONE baseline, the line owns the tallest ascent,
    /// the widths sum across the line. One image is the
    /// [`part_image_line`](Self::part_image_line) shape exactly.
    #[allow(clippy::type_complexity)]
    fn part_image_group_line(
        &self,
        images: &[(usize, i32, i32, i32, i32, Option<docx_model::SrcRect>)],
        table: &mut FontTable,
    ) -> Result<(LineFlow, ComposedLine), EngineError> {
        let pilcrow = self.pilcrow_metrics(table)?;
        let tallest_tw = images.iter().map(|image| image.2).max().unwrap_or(0);
        // L-HFTRAIL (R-33): the multiple's share of the style's standard
        // line stays below the image.
        let excess_tw = match self.styles.resolve_paragraph(self.paragraph).line_spacing {
            Some(LineSpacing::Multiple(ratio)) if ratio > 1.0 => {
                let single_tw =
                    paragraph_lead_single_tw(self.styles, &self.cond_run, self.paragraph);
                (f64::from(ratio - 1.0) * f64::from(single_tw)).trunc()
            }
            _ => 0.0,
        };
        let metrics = LineMetrics {
            ascent_pt: pilcrow.ascent_pt.max(f64::from(tallest_tw) / 20.0),
            ambient_ascent_pt: 0.0,
            descent_pt: excess_tw / 20.0,
            single_tw: 0,
            blank_single_tw: 0,
        };
        let width_tw: i32 = images.iter().map(|image| image.1 + image.3 + image.4).sum();
        Ok((
            LineFlow {
                metrics,
                box_left_tw: self.box_left_tw,
                box_width_tw: self.box_width_tw,
                page_break_after: false,
                column_break_after: false,
                image_height_tw: Some(tallest_tw),
            },
            ComposedLine {
                centre_pt: None,
                alignment: self.alignment,
                last_line: true,
                compressed: false,
                marker: None,
                anchors: Vec::new(),
                runs: Vec::new(),
                images: images
                    .iter()
                    .map(
                        |&(image, width_tw, height_tw, dist_left_tw, dist_right_tw, src_rect)| {
                            LineImage {
                                image,
                                width_tw,
                                height_tw,
                                x_offset_tw: None,
                                in_row: None,
                                dist_left_tw,
                                dist_right_tw,
                                crop: src_rect.and_then(|src| {
                                    crate::align::crop_extents(src, width_tw, height_tw)
                                }),
                            }
                        },
                    )
                    .collect(),
                math: Vec::new(),
                glyphs: Vec::new(),
                actual: Vec::new(),
                uses: Vec::new(),
                width_pt: f64::from(width_tw) / 20.0,
                checkboxes: Vec::new(),
            },
        ))
    }

    /// The flow/placement pair of one math zone's OWN line (T27b,
    /// R-16 Q2; T29c: the caller composes the zone and owns the
    /// guard, this builds the line the sci-10 display form froze):
    /// the zone is an unbreakable inline box and gives the line its
    /// own ascent and descent, whatever the size of the pilcrow
    /// (L-MATHSEAT, `sonda241.py`) - but the paragraph's
    /// line rule keeps its boundary extra: the line carries the
    /// pilcrow's `single_tw`, so a 276-auto paragraph adds
    /// `trunc(0.15 x single)` at the boundary exactly like a text
    /// line (probe2 on the golden master: 1.90 pt on Cambria 11 -
    /// the sci-10 departures were 0.90 pt short with the extra
    /// missing).
    fn math_line(
        &self,
        render: RenderMath,
        box_ascent_pt: f64,
        box_descent_pt: f64,
        first_box: Option<&FirstLineBox>,
        zone_jc: Option<docx_model::Alignment>,
        table: &mut FontTable,
    ) -> Result<(LineFlow, ComposedLine), EngineError> {
        let pilcrow = self.pilcrow_metrics(table)?;
        let metrics = LineMetrics {
            // L-MATHSEAT: the object alone gives the line its box.
            ascent_pt: box_ascent_pt,
            ambient_ascent_pt: 0.0,
            descent_pt: box_descent_pt,
            single_tw: pilcrow.single_tw,
            blank_single_tw: 0,
        };
        let (box_left_tw, box_width_tw) = match first_box {
            Some(first) => (first.left_tw, first.width_tw),
            None => (self.box_left_tw, self.box_width_tw),
        };
        let width_pt = f64::from(render.width_tw.get()) / 20.0;
        Ok((
            LineFlow {
                metrics,
                box_left_tw,
                box_width_tw,
                page_break_after: false,
                column_break_after: false,
                image_height_tw: None,
            },
            ComposedLine {
                centre_pt: None,
                // DOCX-NEW causa 17 (law L-DISPLAYJC): a display
                // zone's justification OVERRIDES the paragraph's -
                // the ECMA default of `m:oMathPara` is center (the
                // L6-79 golden), the wrapper's `m:jc` when declared
                // (the papers, all 363 zones). A bare inline zone
                // keeps the paragraph's own alignment.
                alignment: zone_jc.unwrap_or(self.alignment),
                last_line: true,
                compressed: false,
                marker: None,
                anchors: Vec::new(),
                runs: Vec::new(),
                glyphs: Vec::new(),
                actual: Vec::new(),
                uses: Vec::new(),
                images: Vec::new(),
                math: vec![render],
                width_pt,
                checkboxes: Vec::new(),
            },
        ))
    }

    /// L-BLANKMARK (R-04): the paragraph holds spaces and tabs and nothing
    /// else - its line is as tall as the mark.
    fn only_blanks(&self) -> bool {
        self.paragraph.runs.iter().all(|run| {
            run.content.iter().all(|content| match content {
                RunContent::Text(text) => text.chars().all(|c| c == ' '),
                RunContent::Tab => true,
                _ => false,
            })
        })
    }

    /// The flow/placement pair of an empty paragraph or segment
    /// (R-04 D3: one pilcrow step, no visible glyph).
    fn pilcrow(&self, table: &mut FontTable) -> Result<(LineFlow, ComposedLine), EngineError> {
        let metrics = self.pilcrow_metrics(table)?;
        Ok((
            LineFlow {
                metrics,
                box_left_tw: self.box_left_tw,
                box_width_tw: self.box_width_tw,
                page_break_after: false,
                column_break_after: false,
                image_height_tw: None,
            },
            ComposedLine {
                centre_pt: None,
                alignment: self.alignment,
                last_line: true,
                compressed: false,
                marker: None,
                anchors: Vec::new(),
                runs: Vec::new(),
                glyphs: Vec::new(),
                actual: Vec::new(),
                uses: Vec::new(),
                images: Vec::new(),
                math: Vec::new(),
                width_pt: 0.0,
                checkboxes: Vec::new(),
            },
        ))
    }

    /// The vertical metrics of an empty paragraph's single line
    /// (R-04 D3): the paragraph's default run - the paragraph MARK
    /// when its `w:pPr/w:rPr` declares one (T28m law M1: the mark
    /// wins over docDefaults and the style chain, like any direct
    /// run formatting), else `Run::default()` - resolved through
    /// the style cascade and shaped on a probe glyph.
    fn pilcrow_metrics(&self, table: &mut FontTable) -> Result<LineMetrics, EngineError> {
        // L-HRULE (R-17): the horizontal line of Word stands on a line of
        // the text size of the paragraph, not of its mark.
        let mut contents = self.paragraph.runs.iter().flat_map(|run| &run.content);
        let ruled = contents.any(|content| {
            matches!(content, RunContent::Textbox(shape) if shape.position.horizontal_rule)
        });
        // L-C2 (R-04): the mark of a heading a contents field names reads
        // its style alone.
        let plain = ruled || self.paragraph.after_toc_field;
        let probe = self.paragraph.mark.clone().filter(|_| !plain);
        self.pilcrow_metrics_of(&probe.unwrap_or_default(), table)
    }

    /// The line gap the metrics of a line hold: the one of its tallest
    /// run, of the paragraph mark when it has no text.
    fn line_gap_tw(&self, line: &ComposedLine, table: &mut FontTable) -> Result<i32, EngineError> {
        let share = |metrics: FontMetrics, units: i16, size_pt: f64| {
            f64::from(units) / f64::from(metrics.units_per_em) * size_pt
        };
        let mut tallest = (f64::NEG_INFINITY, 0.0);
        for run in &line.runs {
            let metrics = table.face_metrics(run.font);
            let gap_pt = share(metrics, metrics.hhea.line_gap, run.size_pt);
            let ascent_pt = share(metrics, metrics.hhea.ascender, run.size_pt) + gap_pt;
            if ascent_pt > tallest.0 {
                tallest = (ascent_pt, gap_pt);
            }
        }
        if line.runs.is_empty() {
            let props = self.run_props(&self.paragraph.mark.clone().unwrap_or_default());
            let (_, font) = table.select(
                self.store,
                &ldef_family(&props, self.styles),
                props.bold.unwrap_or(false),
                props.italic.unwrap_or(false),
            )?;
            let metrics = table.face_metrics(font);
            let size_pt = ldef_size(&props, self.styles);
            tallest.1 = share(metrics, metrics.hhea.line_gap, size_pt);
        }
        // Through sixths of a twip, as the metrics took it in.
        let sixths = (tallest.1 * 120.0).round();
        Ok((sixths / 6.0).round() as i32)
    }

    /// L-SSIM-002: the pilcrow line of an empty unit a hard line break
    /// opened - sized from the run that carries the break (its own
    /// size, inherited through the cascade), not from the paragraph
    /// mark.
    fn break_pilcrow(
        &self,
        run: &Run,
        table: &mut FontTable,
    ) -> Result<(LineFlow, ComposedLine), EngineError> {
        let metrics = self.pilcrow_metrics_of(run, table)?;
        let (mut flow, placed) = self.pilcrow(table)?;
        flow.metrics = metrics;
        Ok((flow, placed))
    }

    /// The metrics of a line around a hard break that shows no text (law
    /// L-BLANKBREAK, R-28): the run of the break that closes it, the mark
    /// behind the last one. `None` when the line reads its own content.
    fn blank_break_metrics(
        &self,
        segment: &Segment<'_>,
        table: &mut FontTable,
    ) -> Result<Option<LineMetrics>, EngineError> {
        if segment.image.is_some() || segment.math.is_some() {
            return Ok(None);
        }
        if let Some(run) = segment.break_run {
            let bare = segment.chunks.is_empty();
            return bare
                .then(|| self.pilcrow_metrics_of(run, table))
                .transpose();
        }
        let blank = segment.chunks.is_empty() || segment.is_space_only();
        (segment.after_line_break && blank)
            .then(|| self.pilcrow_metrics(table))
            .transpose()
    }

    /// The blank line behind the last NBSP of a paragraph (L-NBSPGLUE) is as
    /// tall as the paragraph mark (`sonda508.py`).
    fn settle_blank_tail(
        &self,
        closes_paragraph: bool,
        pairs: &mut [(LineFlow, ComposedLine)],
        table: &mut FontTable,
    ) -> Result<(), EngineError> {
        if closes_paragraph
            && pairs.len() > 1
            && let Some((flow, line)) = pairs.last_mut()
            && !line.glyphs.is_empty()
            && line.glyphs.iter().all(|glyph| glyph.stretchable)
        {
            flow.metrics = self.pilcrow_metrics(table)?;
        }
        Ok(())
    }

    /// The run in its paragraph; in a cell, over the text of the table
    /// style and its conditions (C5b, L-TBLSTYLETEXT).
    fn run_props(&self, run: &Run) -> RunProps {
        cell_run_props(self.styles, &self.cond_run, self.paragraph, run)
    }

    /// The single line of the paragraph's STYLE: its face and its size,
    /// without the paragraph mark and without the runs.
    fn style_single_tw(&self, table: &mut FontTable) -> Result<i32, EngineError> {
        Ok(self.pilcrow_metrics_of(&Run::default(), table)?.single_tw)
    }

    fn pilcrow_metrics_of(
        &self,
        probe: &Run,
        table: &mut FontTable,
    ) -> Result<LineMetrics, EngineError> {
        let props = self.run_props(probe);
        let family = ldef_family(&props, self.styles);
        let size_pt = ldef_size(&props, self.styles);
        let (face, font) = table.select(
            self.store,
            &family,
            props.bold.unwrap_or(false),
            props.italic.unwrap_or(false),
        )?;
        let metrics = table.face_metrics(font);
        let raise_tw = raise_tw(
            &self.style_lowering(),
            size_pt,
            metrics.hhea,
            metrics.units_per_em,
        );
        let shaped = self.shaper.shape(&[ShapeRun {
            text: "x".to_string(),
            face,
            size_pt,
            // The pilcrow probe keeps the T10/T11 calibration: one
            // untracked, un-kerned reference glyph measures the line
            // metrics of an empty paragraph. The corpus carries no
            // empty paragraphs (T11 census), so this is a declared
            // simplification, not a regression.
            kern: false,
            tracking_pt: 0.0,
            scale_percent: props.text_scale.unwrap_or(100),
            advance_tw: None,
            raise_tw,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])?;
        shaped
            .break_lines(self.width_pt)
            .into_iter()
            .next()
            .map(|line| line.metrics)
            .ok_or_else(|| {
                EngineError::Incoherent("the pilcrow probe glyph produced no line".to_string())
            })
    }

    /// The `w:position` the paragraph style gives to its mark and to its
    /// numbering marker (L-POSITION): a negative one only. The mark's own
    /// never counts.
    fn style_lowering(&self) -> RunProps {
        let mut props = self.run_props(&Run::default());
        props.position = props.position.filter(|steps| *steps < 0);
        props
    }

    /// The line box of one glyph of `face`.
    fn own_metrics(
        &self,
        face: FontFace,
        size_pt: f64,
    ) -> Result<Option<LineMetrics>, EngineError> {
        let shaped = self.shaper.shape(&[ShapeRun {
            text: "x".to_string(),
            face,
            size_pt,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])?;
        let line = shaped.break_lines(f64::INFINITY).into_iter().next();
        Ok(line.map(|line| line.metrics))
    }

    /// Where the label of a list level starts, from the left indent.
    fn label_offset_tw(&self, level: &docx_styles::NumberingLevel) -> i32 {
        let indent = self.styles.resolve_paragraph(self.paragraph).indent;
        let indent = indent.unwrap_or_default();
        match (indent.first_line, indent.hanging) {
            (Some(first_line), _) => first_line.get(),
            (None, hanging) => -hanging.unwrap_or(level.hanging_tw).get(),
        }
    }

    /// One space of a face, in whole twips.
    fn space_width_tw(&self, face: FontFace, size_pt: f64) -> Result<i32, EngineError> {
        let space = self.shaper.shape(&[ShapeRun {
            text: " ".to_string(),
            face,
            size_pt,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])?;
        let line = space.break_lines(f64::INFINITY).into_iter().next();
        Ok(line.map_or(0, |line| round_twips(line.width_pt)))
    }

    /// The label that opens the first line of a list paragraph: the
    /// marker, or the empty label of a level without text (law
    /// L-EMPTYLABEL, R-05 par. 4.9).
    fn number_label(
        &self,
        marker: Option<&MarkerRun>,
        suffix: NumberSuffix,
        numbering: Option<docx_model::NumberingRef>,
        table: &mut FontTable,
    ) -> Result<Option<NumberLabel>, EngineError> {
        if let Some(marker) = marker {
            let advances = marker
                .glyphs
                .iter()
                .map(|glyph| round_twips(glyph.advance_pt));
            return Ok(Some(NumberLabel {
                offset_tw: marker.x_offset_tw,
                advance_tw: advances.sum::<i32>()
                    + marker
                        .picture
                        .map_or(0, |(_, width_tw)| width_tw + 2 * PICTURE_ROOM_TW),
                space_tw: marker.space_tw,
                suffix,
                empty: false,
            }));
        }
        let level = numbering
            .filter(|numbering| numbering.num_id != 0)
            .and_then(|numbering| {
                let instance = self.styles.numbering_instance(numbering.num_id)?;
                instance.levels.get(&numbering.level)
            });
        let Some(level) = level.filter(|level| label_is_empty(level)) else {
            return Ok(None);
        };
        // A bullet without text has no separator.
        let suffix = match level.num_fmt {
            NumberingFormat::Bullet => NumberSuffix::Nothing,
            _ => level.suffix,
        };
        let space_tw = if suffix == NumberSuffix::Space {
            let mark = self.paragraph.mark.clone().unwrap_or_default();
            let props = self.run_props(&mark);
            let family = level.marker_font.clone();
            let family = family.unwrap_or_else(|| ldef_family(&props, self.styles));
            let size_pt = level
                .marker_size
                .map_or_else(|| ldef_size(&props, self.styles), |size| size.to_points());
            let bold = level.marker_bold.or(props.bold).unwrap_or(false);
            let italic = level.marker_italic.or(props.italic).unwrap_or(false);
            let (face, _) = table.select(self.store, &family, bold, italic)?;
            self.space_width_tw(face, size_pt)?
        } else {
            0
        };
        Ok(Some(NumberLabel {
            offset_tw: self.label_offset_tw(level),
            advance_tw: 0,
            space_tw,
            suffix,
            empty: true,
        }))
    }

    /// The marker of a level with a picture bullet (law L-PICBULLET, R-05):
    /// neither the text of the level nor its size counts.
    fn picture_marker(
        &self,
        level: &docx_styles::NumberingLevel,
        picture: &docx_styles::PictureBullet,
        image: usize,
        table: &mut FontTable,
    ) -> Result<MarkerRun, EngineError> {
        let props = self.run_props(&self.paragraph.mark.clone().unwrap_or_default());
        let size_pt = ldef_size(&props, self.styles);
        let (face, font) = table.select(
            self.store,
            &ldef_family(&props, self.styles),
            props.bold.unwrap_or(false),
            props.italic.unwrap_or(false),
        )?;
        let space_tw = if level.suffix == NumberSuffix::Space {
            self.space_width_tw(face, size_pt)?
        } else {
            0
        };
        let ratio = f64::from(picture.width.get()) / f64::from(picture.height.get());
        // The height is 278 hundredths of a millimetre.
        let width_tw = (278.0 * ratio * 1440.0 / 2540.0).round().min(31_680.0) as i32;
        let room_tw = width_tw + 2 * PICTURE_ROOM_TW + space_tw;
        let x_offset_tw = self.label_offset_tw(level)
            - match level.number_side {
                NumberSide::Start => 0,
                NumberSide::Center => room_tw / 2,
                NumberSide::End => room_tw,
            };
        let ascent_pt = f64::from(PICTURE_BULLET_TW + PICTURE_ROOM_TW) / 20.0;
        Ok(MarkerRun {
            run: LineRun {
                font,
                size_pt,
                color: self.run_fill(&props),
                underline: false,
                highlight: None,
                baseline_offset_tw: 0,
                units_per_em: table.face_metrics(font).units_per_em,
                tracking_tw: 0,
                revision: None,
                scale: 1.0,
                zero_ink: false,
                glyph_scale: 1.0,
            },
            glyphs: Vec::new(),
            actual: Vec::new(),
            marker_metrics: LineMetrics {
                ascent_pt,
                ambient_ascent_pt: ascent_pt,
                descent_pt: 0.0,
                single_tw: 0,
                blank_single_tw: 0,
            },
            x_offset_tw,
            space_tw,
            picture: Some((image, width_tw)),
        })
    }

    /// The numbering marker of this paragraph's first line (T16c):
    /// the level text expanded with the counters, shaped with the
    /// default run's face (the pilcrow pattern - the corpus levels
    /// carry no dedicated `rPr`, a declared lacuna) and offset into
    /// the hanging zone. `None` when the level text references a
    /// level the instance does not define: the marker is not
    /// representable and the caller reports the reason.
    fn marker(
        &self,
        instance: &NumberingInstance,
        ilvl: u32,
        value: u32,
        counters: &BTreeMap<u32, u32>,
        table: &mut FontTable,
    ) -> Result<Option<MarkerRun>, EngineError> {
        let level = &instance.levels[&ilvl];
        if let Some(picture) = &level.picture
            && let Some(&index) = table.pictures.get(&picture.part)
        {
            return self.picture_marker(level, picture, index, table).map(Some);
        }
        // DOCX-NEW causa 9 (law L-NONE-FMT): an explicit `none`
        // format renders the lvlText literal with the `%N`
        // placeholders dropped (probe G4: "%1." -> ".") - no counter
        // expansion.
        let text = if matches!(level.num_fmt, NumberingFormat::Literal) {
            strip_placeholders(&level.lvl_text)
        } else {
            match expand_level_text(&level.lvl_text, instance, ilvl, value, counters) {
                Some(text) => text,
                None => return Ok(None),
            }
        };
        // G3 (law L-MARKER-CHAIN, `TMP\g3\diag-render\verbale.md`
        // legge L5 - the T28i/T28m joint amendment): when the level
        // declares no rPr, the marker inherits from the paragraph
        // MARK chain - `w:pPr/w:rPr` > the paragraph style >
        // docDefaults, the same chain as the pilcrow (T28m M1: the
        // mark run feeds the resolution, not the bare default). The
        // L5-223 probe: the mark's Arial + bold renders the marker
        // "1." as Arial-BoldMT; the L1-013 probe: the mark's sz 22
        // renders the Symbol bullet at 11.0 (we fell to the default,
        // ignoring the direct pPr/rPr).
        let mut props = self.run_props(&self.paragraph.mark.clone().unwrap_or_default());
        // L-MARKSTYLE: level > paragraph mark > style.
        props.bold = level.marker_bold.or(props.bold);
        props.italic = level.marker_italic.or(props.italic);
        if let Some(color) = level.marker_color {
            props.color = color;
        }
        // T28i laws B2/B3: the level's rPr overrides the marker's
        // family and size; the paragraph default chain answers
        // whatever it leaves open (the runs never count - probe3).
        let family = level
            .marker_font
            .clone()
            .unwrap_or_else(|| ldef_family(&props, self.styles));
        let size_pt = match level.marker_size {
            Some(size) => size.to_points(),
            None => ldef_size(&props, self.styles),
        };
        let bold = props.bold.unwrap_or(false);
        let italic = props.italic.unwrap_or(false);
        let (face, font_index) = table.select(self.store, &family, bold, italic)?;
        // L-OPENSYMBOL-MARKERFALLBACK (G3 lotto 21, verbale
        // `TMP\g3\wt-osmf\verbale-passo0.md`): a marker whose resolved
        // family is absent from every source (LastResort) renders from
        // the product's symbol face - OpenSymbol, the T31a bundle -
        // when its cmap carries every character of the level text.
        // Measured on the goldens: the 'Noto Sans Symbols' bullets of
        // L3-068/L4-076 embed EAAAAA+OpenSymbol in LibreOffice while
        // the ordinary cascade answers Carlito, at identical x/y (only
        // the marker's ink and font move). The law fires only on
        // SYMBOL texts - the text markers of a missing family ("1.",
        // 'Arial Bold' on L3-071/L4-105) keep the ordinary resolution
        // because LibreOffice answers those with family matching
        // ('Arial Bold' -> ArialMT), a different law - and never over a
        // family that resolves (the step5b falsification: the level
        // mutated to 'Arial' embeds ArialMT). A character OpenSymbol
        // lacks (the L4-090 U+25FB, LibreOffice's system fallback to
        // YuGothicUI) keeps the ordinary resolution too: the chain
        // past the bundle is a declared lacuna. The face caches on the
        // math fallback's slot (T30b) - the same bundle face, resolved
        // once per document.
        let (face, font_index) =
            if self.store.resolves_to_last_resort(&family) && symbolic_marker_text(&text) {
                let (symbol, available) = FontTable::resolve_fallback(
                    self.store,
                    &mut table.symbol_face,
                    crate::math::FALLBACK_FAMILY,
                    &face,
                )?;
                if available
                    && text
                        .chars()
                        .all(|character| symbol.glyph_ink(character).is_some())
                {
                    table.select(self.store, crate::math::FALLBACK_FAMILY, bold, italic)?
                } else {
                    (face, font_index)
                }
            } else {
                (face, font_index)
            };
        // L-SYMFALL (R-38): a symbol the marker's face lacks comes from the
        // ladder, and the line keeps the box of the marker's own font.
        let own_face = face.clone();
        let (face, font_index) = match table
            .symbol_pieces(self.store, &face, &text, bold, italic)?
            .as_slice()
        {
            [SymbolPiece::Borrowed(_, family), ..] => {
                table.select(self.store, family, bold, italic)?
            }
            _ => (face, font_index),
        };
        let borrowed = !std::sync::Arc::ptr_eq(&own_face.bytes, &face.bytes);
        let metrics = table.face_metrics(font_index);
        let raise_tw = if level.marker_on_baseline {
            0
        } else {
            raise_tw(
                &self.style_lowering(),
                size_pt,
                metrics.hhea,
                metrics.units_per_em,
            )
        };
        let scale = shaping::text_scale(&face, size_pt, props.text_scale.unwrap_or(100));
        let glyph_scale = shaping::glyph_scale(&face, size_pt, props.text_scale.unwrap_or(100));
        let shaped = self.shaper.shape(&[ShapeRun {
            text,
            // Cloned: the `w:suff space` separator below shapes one
            // space with the same face (DOCX-NEW causa 13).
            face: face.clone(),
            size_pt,
            // The marker keeps the pilcrow calibration: one
            // untracked, un-kerned probe (the corpus levels declare
            // no kern or tracking).
            kern: false,
            tracking_pt: 0.0,
            scale_percent: props.text_scale.unwrap_or(100),
            advance_tw: None,
            raise_tw,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])?;
        // Every marker glyph on one line: the break has no room to
        // act on (an unbreakable prefix).
        let Some(broken) = shaped.break_lines(f64::INFINITY).into_iter().next() else {
            return Ok(None);
        };
        // T28v (measured black-box, ATT2 bullets): the marker is a
        // real run on the line it leads, so its face's metrics join
        // the R-02 line metrics of that first line - the caller
        // merges them field-wise into the line the marker attaches
        // to. The corpus decimal markers shape on the default face:
        // identical metrics, the merge is a no-op there.
        let marker_metrics = if borrowed {
            self.own_metrics(own_face, size_pt)?
                .unwrap_or(broken.metrics)
        } else {
            broken.metrics
        };
        let marker_upem = table.face_metrics(font_index).units_per_em;
        let marker_run = LineRun {
            font: font_index,
            size_pt,
            color: self.run_fill(&props),
            underline: false,
            // Declared simplification (T23): the numbering marker
            // never highlights - no corpus or campaign carrier, the
            // honest lacuna of the marker walk.
            highlight: None,
            baseline_offset_tw: raise_tw,
            units_per_em: marker_upem,
            tracking_tw: 0,
            // The synthetic marker never carries a tracked change.
            revision: None,
            scale,
            // The marker is real text ("1."), never zero ink.
            zero_ink: false,
            glyph_scale,
        };
        // The marker never joins the label race (fix4, declared
        // lacuna: a custom `lvlText` can carry precomposed letters,
        // but the marker glyphs sit on their own line walk - the
        // race only feeds the placed body/hf/note lines).
        let (glyphs, actual, _uses) = collect_glyphs(
            &shaped,
            &broken,
            0,
            std::slice::from_ref(&marker_run),
            table,
        )?;
        if glyphs.is_empty() {
            return Ok(None);
        }
        // DOCX-NEW causa 13 (law L-FIRSTLINE-NUM, golden L2-16 to
        // the twip): a level whose `w:ind` carries `w:firstLine`
        // renders its marker at `left + firstLine` - the hanging
        // zone does not exist. The paragraph's DIRECT firstLine wins
        // over the level's (the T16b slot precedent); the style
        // chain's is replaced by the level (probe
        // `probe_c13b_left_absent.py`).
        // L-MARKPOS (G3 diag-c3 3.1, the T28i follow-up): the pen
        // reads the paragraph's EFFECTIVE hanging - the DIRECT
        // `w:ind` wins over the level's (L4-084: direct 567/567 over
        // a 360-hanging level -> the marker at the margin, +10.35pt
        // measured; the p4 carrier 1134/425 -> +3.25pt; the text
        // stays on the L-NUMTAB pen at `left` in both engines). The
        // level hanging owns the pen only when neither the paragraph
        // nor the style that carries the list (L-LISTIND, R-05 par.
        // 4.7) declares one: the resolver answers for both.
        let x_offset_tw = self.label_offset_tw(level);
        // Law L-NUMTAB, `w:suff space` (golden L5-60): the separator
        // is one space of the marker's own face and size.
        let space_tw = if level.suffix == NumberSuffix::Space {
            self.space_width_tw(face, size_pt)?
        } else {
            0
        };
        // L-LVLJC (R-05): the number ends on its position or straddles
        // it, the glued space included.
        let width_tw: i32 = glyphs
            .iter()
            .map(|glyph| round_twips(glyph.advance_pt))
            .sum::<i32>()
            + space_tw;
        let x_offset_tw = x_offset_tw
            - match level.number_side {
                NumberSide::Start => 0,
                NumberSide::Center => width_tw / 2,
                NumberSide::End => width_tw,
            };
        Ok(Some(MarkerRun {
            run: marker_run,
            glyphs,
            actual,
            x_offset_tw,
            space_tw,
            marker_metrics,
            picture: None,
        }))
    }
}

/// The lvlText of a `none`-format level (DOCX-NEW causa 9, law
/// L-NONE-FMT): the `%N` placeholders drop out, every other `%`
/// stays literal (the measured golden probe renders "%1." as ".").
fn strip_placeholders(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] == '%' {
            let mut scan = index + 1;
            while scan < chars.len() && chars[scan].is_ascii_digit() {
                scan += 1;
            }
            if scan > index + 1 {
                index = scan;
                continue;
            }
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

/// Whether a list level writes nothing before its text.
fn label_is_empty(level: &docx_styles::NumberingLevel) -> bool {
    match level.num_fmt {
        NumberingFormat::Literal => strip_placeholders(&level.lvl_text).is_empty(),
        _ => level.lvl_text.is_empty(),
    }
}

/// The number a list paragraph takes at `ilvl` (R-05, L-SKIPLVL). The first
/// paragraph of a `num_id` at a level it overrides restarts that level; the
/// other overrides of the instance never apply. The levels above that no
/// paragraph used yet count as used once, at their own start.
fn next_number(
    counters: &mut BTreeMap<u32, u32>,
    fired_resets: &mut std::collections::HashSet<u32>,
    instance: &NumberingInstance,
    num_id: u32,
    ilvl: u32,
) -> u32 {
    for (level, above) in instance.levels.range(..ilvl) {
        counters
            .entry(*level)
            .or_insert(above.start.saturating_add(1));
    }
    if let Some(reset) = instance.start_overrides.get(&ilvl)
        && fired_resets.insert(num_id)
    {
        counters.insert(ilvl, *reset);
    }
    let start = instance.levels.get(&ilvl).map_or(1, |level| level.start);
    *counters.entry(ilvl).or_insert(start)
}

/// Moves the counter past the number just used and restarts the levels below.
fn advance_number(counters: &mut BTreeMap<u32, u32>, ilvl: u32, value: u32) {
    counters.insert(ilvl, value.saturating_add(1));
    counters.retain(|&level, _| level <= ilvl);
}

/// Expands a level text (T16c): every `%N` becomes the counter of
/// level N-1 - the own level reads the value in use, every other
/// level its current counter or, when never touched, its start (the
/// startOverride of the instance wins). A `%` not followed by a
/// digit stays literal. `None` when the text references a level the
/// instance does not define.
fn expand_level_text(
    text: &str,
    instance: &NumberingInstance,
    own_level: u32,
    own_value: u32,
    counters: &BTreeMap<u32, u32>,
) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 4);
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] == '%' {
            let mut digits = String::new();
            let mut scan = index + 1;
            while scan < chars.len() && chars[scan].is_ascii_digit() {
                digits.push(chars[scan]);
                scan += 1;
            }
            if !digits.is_empty() {
                let level = digits.parse::<u32>().ok()?.checked_sub(1)?;
                let value = if level == own_level {
                    own_value
                } else {
                    match counters.get(&level) {
                        // DOCX-NEW causa 4: the counter stores the
                        // NEXT value (use-then-increment) - a
                        // template referencing another level reads
                        // the value that level last DISPLAYED (the
                        // golden L2-14 "1.1.": the child shows the
                        // parent's number, never the one after it).
                        // A level never touched reads its start.
                        Some(next) => next.saturating_sub(1),
                        None => {
                            let referenced = instance.levels.get(&level)?;
                            referenced.start
                        }
                    }
                };
                // DOCX-NEW causa 4 (law L-LETTERMARK): every `%N`
                // renders in the format of the level it references
                // - the letters and romans of the real documents'
                // mixed templates ("%1.%2." with a decimal level 0
                // and a lowerLetter level 1). A referenced level
                // that does not count (a bullet, an unknown format)
                // keeps today's decimal rendering - the corpus
                // templates reference decimals only, so this is a
                // no-op there. A counting level whose value has no
                // canonical form (a roman above 3999) renders
                // nothing: the marker walk reports its honest
                // reason.
                let rendered = match instance.levels.get(&level) {
                    // A bullet leaves no text in the levels below it.
                    Some(referenced) if matches!(referenced.num_fmt, NumberingFormat::Bullet) => {
                        String::new()
                    }
                    Some(referenced) => match referenced.num_fmt.render_counter(value) {
                        Some(text) => text,
                        None if referenced.num_fmt.is_counter() => return None,
                        None => value.to_string(),
                    },
                    None => value.to_string(),
                };
                out.push_str(&rendered);
                index = scan;
                continue;
            }
        }
        out.push(chars[index]);
        index += 1;
    }
    Some(out)
}

/// The render font table under construction: selections memoized by
/// (family, style) request - the corpus repeats a handful of
/// families over thousands of paragraphs and loading re-parses the
/// face - faces deduplicated by (effective family, subfamily), the
/// ToUnicode maps and the /W width maps accumulated per face.
/// The per-document embedded font slots (N2-2, laws L-EMB2..L-EMB4,
/// `TMP\docx-new2\verbale-n2-2.md`): the four style declarations of
/// one family, de-obfuscated and parsed in memory. The composition
/// consults them BEFORE the store cascade (L-EMB3: the embedded
/// face wins); the shared store is never touched - the map lives in
/// the per-document `FontTable`, so nothing leaks across the batch
/// (L-EMB4).
#[derive(Default)]
struct EmbeddedFaces {
    regular: Option<fonts::EmbeddedFont>,
    bold: Option<fonts::EmbeddedFont>,
    italic: Option<fonts::EmbeddedFont>,
    bold_italic: Option<fonts::EmbeddedFont>,
}

/// One piece of a text segment on its way to the shaper (law L-SYMFALL,
/// R-38).
enum SymbolPiece {
    /// Not yet checked against its font.
    Whole(String),
    /// Text the run's own font draws.
    Own(String),
    /// Latin spaces half an em wide (L-BALANCESPACE, R-10).
    WideSpaces(String),
    /// Symbols of this other family.
    Borrowed(String, &'static str),
    /// No ink and no width: the line box of the run's own font.
    Anchor,
}

pub(crate) struct FontTable {
    /// The ladder family of each missing symbol (law L-SYMFALL).
    symbol_families: HashMap<(char, bool, bool), Option<&'static str>>,
    /// The effective family of each eastAsia slot (law L-EASTASIASUB).
    east_asian_families: HashMap<String, String>,
    by_request: HashMap<(String, bool, bool), usize>,
    by_face: HashMap<(String, String, bool, bool), usize>,
    faces: Vec<FontFace>,
    /// The vertical metrics of every face (T12d): the vertAlign law
    /// reads the hhea of the run's face.
    metrics: Vec<FontMetrics>,
    fonts: Vec<RenderFont>,
    builders: Vec<ToUnicodeBuilder>,
    /// Per-glyph widths in the 1000-unit glyph space (I-07
    /// amendment), accumulated per face.
    widths: Vec<BTreeMap<u16, u16>>,
    /// The document's embedded fonts (N2-2): declared family ->
    /// the four style slots. Empty for a document without
    /// `word/fontTable.xml` embeds.
    embedded: HashMap<String, EmbeddedFaces>,
    /// The spaces of an East Asian font are half an em wide in this
    /// document (L-BALANCESPACE).
    balanced_spaces: bool,
    /// The automatic division of words the document asks for
    /// (L-HYPHENATE).
    hyphenation: Option<docx_model::AutoHyphenation>,
    /// The parsed OpenSymbol face of the math fallback (T30b),
    /// loaded once on the first math zone. The render font registers
    /// ONLY when a fallback atom actually occurs (the determinism
    /// law: documents without the fallback characters stay
    /// byte-identical). `None` until the first zone resolves it.
    symbol_face: Option<(FontFace, bool)>,
    /// The XObject of each picture bullet (L-PICBULLET, R-05).
    pictures: HashMap<String, usize>,
    /// The parsed Lucida Sans Unicode face of the second math
    /// fallback (T31b), the twin law of `symbol_face`.
    lucida_face: Option<(FontFace, bool)>,
}

impl FontTable {
    pub(crate) fn new() -> Self {
        Self {
            east_asian_families: HashMap::new(),
            by_request: HashMap::new(),
            by_face: HashMap::new(),
            faces: Vec::new(),
            metrics: Vec::new(),
            fonts: Vec::new(),
            builders: Vec::new(),
            widths: Vec::new(),
            embedded: HashMap::new(),
            balanced_spaces: false,
            hyphenation: None,
            symbol_face: None,
            pictures: HashMap::new(),
            symbol_families: HashMap::new(),
            lucida_face: None,
        }
    }

    /// Loads the document's embedded fonts (N2-2): reads the
    /// `word/fontTable.xml` declarations, resolves each `.odttf`
    /// part and de-obfuscates it (L-EMB1). A declaration whose part
    /// does not read, de-obfuscate or parse degrades to the
    /// ordinary cascade for that family (the verbale's v1 scope) -
    /// the embedded fonts are the document's own carry, never a
    /// failure of the conversion.
    fn load_embedded(&mut self, package: &Package) {
        let Ok(entries) = package.font_table_entries() else {
            return;
        };
        for entry in entries {
            let Some(target) = package.font_table_target(&entry.id) else {
                continue;
            };
            let Ok(bytes) = package.read_part(&target) else {
                continue;
            };
            let Ok(deobfuscated) = fonts::deobfuscate_odttf(&bytes, &entry.font_key) else {
                continue;
            };
            let Ok(face) = fonts::embedded_face(&deobfuscated) else {
                continue;
            };
            let slots = self.embedded.entry(entry.family).or_default();
            let slot = match entry.kind {
                ooxml_pkg::EmbeddedFontKind::Regular => &mut slots.regular,
                ooxml_pkg::EmbeddedFontKind::Bold => &mut slots.bold,
                ooxml_pkg::EmbeddedFontKind::Italic => &mut slots.italic,
                ooxml_pkg::EmbeddedFontKind::BoldItalic => &mut slots.bold_italic,
            };
            *slot = Some(face);
        }
    }

    /// The vertical metrics of the face behind a render font index.
    pub(crate) fn face_metrics(&self, index: usize) -> FontMetrics {
        self.metrics[index]
    }

    /// The family that renders an eastAsia slot: the declared one when the
    /// document embeds it or the machine has it, else its substitute (law
    /// L-EASTASIASUB). The store records the missing family.
    fn east_asian_family(&mut self, store: &FontStore, family: &str) -> String {
        if let Some(effective) = self.east_asian_families.get(family) {
            return effective.clone();
        }
        let mut effective = family;
        if !self.embedded.contains_key(family) {
            let resolved = store.resolve(family);
            let missing = script::always_substituted(family)
                || resolved.class.is_some()
                || resolved.origin == fonts::FontOrigin::LastResort;
            let substitute = script::east_asian_substitute(family);
            if missing && !store.resolves_to_last_resort(substitute) {
                effective = substitute;
            }
        }
        self.east_asian_families
            .insert(family.to_string(), effective.to_string());
        effective.to_string()
    }

    /// The effective family of an upright cs slot: a missing one has its
    /// own substitutes (law L-CTLSUB, R-10).
    fn complex_family(&self, store: &FontStore, family: &str) -> String {
        let missing = !self.embedded.contains_key(family) && {
            let resolved = store.resolve(family);
            resolved.class.is_some() || resolved.origin == fonts::FontOrigin::LastResort
        };
        if missing && !store.resolves_to_last_resort(script::CTL_DEFAULT_FAMILY) {
            script::CTL_DEFAULT_FAMILY.to_string()
        } else {
            family.to_string()
        }
    }

    /// Selects and loads the face for one (family, style) request,
    /// creating its render font on first sight. Returns the face
    /// for the shaper and the render font index for placement.
    pub(crate) fn select(
        &mut self,
        store: &FontStore,
        family: &str,
        bold: bool,
        italic: bool,
    ) -> Result<(FontFace, usize), EngineError> {
        // L-NAMEDFONT: the mark counts for a missing family only.
        let family = match crate::named_font::plain_name(family) {
            Some(name) if self.embedded.contains_key(name) || is_present(store, name) => name,
            _ => family,
        };
        let request = (family.to_string(), bold, italic);
        if let Some(&index) = self.by_request.get(&request) {
            return Ok((self.faces[index].clone(), index));
        }
        // N2-2 (law L-EMB3): the document's embedded fonts are
        // consulted FIRST - the declared family's own slot serves
        // the request, the store cascade never runs for it (the
        // basic-text defect: Source Code Pro is not installed, the
        // document carries the face).
        if let Some(slots) = self.embedded.get(family) {
            let face = match (bold, italic) {
                (true, true) => slots.bold_italic.as_ref(),
                (true, false) => slots.bold.as_ref(),
                (false, true) => slots.italic.as_ref(),
                (false, false) => slots.regular.as_ref(),
            };
            if let Some(embedded) = face {
                let index = self.fonts.len();
                self.fonts.push(RenderFont {
                    // Law L-PSNAME: the embedded font carries the
                    // face's REAL PostScript name (nameID 6).
                    name: embedded
                        .postscript_name
                        .clone()
                        .unwrap_or_else(|| postscript_name(family, &embedded.subfamily)),
                    bytes: embedded.face.bytes.clone(),
                    face_index: embedded.face.face_index,
                    units_per_em: embedded.metrics.units_per_em,
                    underline: PostUnderline {
                        position_units: embedded.metrics.post.underline_position,
                        thickness_units: embedded.metrics.post.underline_thickness,
                    },
                    // T23: the win box of the highlight law, from the
                    // OS/2 pair the embedded parse read (I-04).
                    win: pdf_out::WinBox {
                        ascent_units: embedded.metrics.os2_win.ascent,
                        descent_units: embedded.metrics.os2_win.descent,
                    },
                    to_unicode: BTreeMap::new(),
                    widths: BTreeMap::new(),
                    synthetic: pdf_out::SyntheticStyle::default(),
                });
                self.builders.push(ToUnicodeBuilder::new());
                self.widths.push(BTreeMap::new());
                self.faces.push(embedded.face.clone());
                self.metrics.push(embedded.metrics);
                self.by_request.insert(request, index);
                return Ok((self.faces[index].clone(), index));
            }
        }
        let selected = store.select(family, FontStyle { bold, italic });
        // L-SYNTHSTYLE (R-10): a simulated style is a font of its own.
        let mut synthetic = pdf_out::SyntheticStyle::default();
        if selected.approximated {
            synthetic.italic = italic && !selected.style.italic;
            synthetic.bold =
                bold && !selected.style.bold && !store.load(&selected)?.is_bold_enough();
        }
        let face_key = (
            selected.family.clone(),
            selected.subfamily.clone(),
            synthetic.bold,
            synthetic.italic,
        );
        let index = match self.by_face.get(&face_key) {
            Some(&index) => index,
            None => {
                let face = store.load(&selected)?;
                let index = self.fonts.len();
                self.fonts.push(RenderFont {
                    // Law L-PSNAME (DOCX-NEW causa 14): the embedded
                    // font carries the face's REAL PostScript name
                    // (nameID 6), as LibreOffice emits it; the
                    // construction stays only as the fallback for
                    // faces that declare no nameID 6.
                    name: selected
                        .postscript_name
                        .clone()
                        .unwrap_or_else(|| postscript_name(&selected.family, &selected.subfamily)),
                    bytes: face.bytes.clone(),
                    face_index: face.face_index,
                    units_per_em: selected.metrics.units_per_em,
                    underline: PostUnderline {
                        position_units: selected.metrics.post.underline_position,
                        thickness_units: selected.metrics.post.underline_thickness,
                    },
                    // T23: the win box of the highlight law, from the
                    // OS/2 pair the store already parsed (I-04).
                    win: pdf_out::WinBox {
                        ascent_units: selected.metrics.os2_win.ascent,
                        descent_units: selected.metrics.os2_win.descent,
                    },
                    to_unicode: BTreeMap::new(),
                    widths: BTreeMap::new(),
                    synthetic,
                });
                self.builders.push(ToUnicodeBuilder::new());
                self.widths.push(BTreeMap::new());
                self.faces.push(face);
                self.metrics.push(selected.metrics);
                self.by_face.insert(face_key, index);
                index
            }
        };
        self.by_request.insert(request, index);
        Ok((self.faces[index].clone(), index))
    }

    /// Splits `text` where `face` lacks a symbol the ladder has (law
    /// L-SYMFALL, R-38); empty when it lacks none. The line box stays the
    /// run's own: without a piece of its own, an anchor of no width keeps
    /// it.
    fn symbol_pieces(
        &mut self,
        store: &FontStore,
        face: &FontFace,
        text: &str,
        bold: bool,
        italic: bool,
    ) -> Result<Vec<SymbolPiece>, EngineError> {
        let mut pieces: Vec<SymbolPiece> = Vec::new();
        let mut borrows = false;
        for character in text.chars() {
            let family = if script::is_borrowable(character) && !script::carries(face, character) {
                self.symbol_family(store, character, bold, italic)?
            } else {
                None
            };
            borrows |= family.is_some();
            match (pieces.last_mut(), family) {
                (Some(SymbolPiece::Own(own)), None) => own.push(character),
                (Some(SymbolPiece::Borrowed(symbols, last)), Some(family)) if *last == family => {
                    symbols.push(character);
                }
                (_, None) => pieces.push(SymbolPiece::Own(character.to_string())),
                (_, Some(family)) => {
                    pieces.push(SymbolPiece::Borrowed(character.to_string(), family));
                }
            }
        }
        if !borrows {
            return Ok(Vec::new());
        }
        let boxed =
            |piece: &SymbolPiece| matches!(piece, SymbolPiece::Own(own) if !own.trim().is_empty());
        if !pieces.iter().any(boxed) {
            pieces.push(SymbolPiece::Anchor);
        }
        Ok(pieces)
    }

    /// The first family of the symbol ladder that carries `character`.
    fn symbol_family(
        &mut self,
        store: &FontStore,
        character: char,
        bold: bool,
        italic: bool,
    ) -> Result<Option<&'static str>, EngineError> {
        let request = (character, bold, italic);
        if let Some(&family) = self.symbol_families.get(&request) {
            return Ok(family);
        }
        let mut found = None;
        for family in script::SYMBOL_FALLBACK_LADDER {
            if matches!(store.resolve(family).origin, FontOrigin::LastResort) {
                continue;
            }
            let selected = store.select(family, fonts::FontStyle { bold, italic });
            if store.load(&selected)?.glyph_ink(character).is_some() {
                found = Some(family);
                break;
            }
        }
        self.symbol_families.insert(request, found);
        Ok(found)
    }

    /// Resolves and caches a math fallback face (T30b, T31b): the
    /// real face of `family` through the cascade, or the `regular`
    /// stand-in when the family is absent (LastResort — its lookups
    /// then miss and the characters stay transparent, the
    /// pre-fallback behavior). Returns the face and whether the real
    /// family was found.
    fn resolve_fallback(
        store: &FontStore,
        cache: &mut Option<(FontFace, bool)>,
        family: &str,
        regular: &FontFace,
    ) -> Result<(FontFace, bool), EngineError> {
        if let Some(cached) = cache {
            return Ok(cached.clone());
        }
        let cached = if matches!(store.resolve(family).origin, FontOrigin::LastResort) {
            (regular.clone(), false)
        } else {
            let selected = store.select(
                family,
                fonts::FontStyle {
                    bold: false,
                    italic: false,
                },
            );
            (store.load(&selected)?, true)
        };
        *cache = Some(cached.clone());
        Ok(cached)
    }

    /// Composes one math zone (T27b, R-16): the guard probe first -
    /// the store must resolve a real `Liberation Serif` through the
    /// R-10 cascade (LastResort means the hermetic fixtures without
    /// the math faces, the zone does not compose) - then the two L1
    /// map faces and the pure box law of [`crate::math`]. Every
    /// placed atom lands in its font's ToUnicode/widths maps, like
    /// the text walk's glyphs.
    fn compose_math(
        &mut self,
        store: &FontStore,
        zone: &MathZone,
    ) -> Result<Option<ComposedMath>, EngineError> {
        if matches!(
            store.resolve(crate::math::FAMILY).origin,
            FontOrigin::LastResort
        ) {
            return Ok(None);
        }
        let (italic, italic_font) = self.select(store, crate::math::FAMILY, false, true)?;
        let (regular, regular_font) = self.select(store, crate::math::FAMILY, false, false)?;
        let metrics = self.face_metrics(italic_font);
        // T30b (L1-bis) + T31b: the fallback faces - the golden
        // master's carriers for the characters off the two L1 faces
        // (`∈`/`∥`/`⋅` from OpenSymbol, then `↦`/`⋃`/`⋄`/`⋆` from
        // Lucida Sans Unicode). Each loads once and caches; the
        // render fonts register ONLY when a fallback atom of that
        // face actually occurs (the determinism law: a document
        // without the fallback characters stays byte-identical).
        let (symbol, symbol_available) = Self::resolve_fallback(
            store,
            &mut self.symbol_face,
            crate::math::FALLBACK_FAMILY,
            &regular,
        )?;
        let (lucida, lucida_available) = Self::resolve_fallback(
            store,
            &mut self.lucida_face,
            crate::math::FALLBACK2_FAMILY,
            &regular,
        )?;
        let faces = crate::math::MathFaces {
            italic,
            italic_font,
            regular,
            regular_font,
            symbol,
            symbol_font: crate::math::FALLBACK_FONT,
            lucida,
            lucida_font: crate::math::FALLBACK2_FONT,
            symbol_available,
            lucida_available,
            // T31f: the line rooms of a math zone read the hhea
            // ascent WITH the line gap - the R-02 convention the
            // text lines use (the parametric probe: LibreOffice's
            // flat zone line box is 2355/2048 x 12, gap included).
            // T31g-4: the bare ascent on its own (the fraction's
            // den attach; T31r: also the off-main row rooms).
            bare_ascent_em: f64::from(metrics.hhea.ascender) / f64::from(metrics.units_per_em),
            descent_em: f64::from(-metrics.hhea.descender) / f64::from(metrics.units_per_em),
        };
        let mut composed = crate::math::compose_zone(zone, &faces);
        if symbol_available
            && composed
                .notes
                .iter()
                .any(|note| note.0 == crate::math::FALLBACK_FONT)
        {
            // A fallback atom occurred: register the render font and
            // rewrite the sentinel indices.
            let (_, symbol_font) =
                self.select(store, crate::math::FALLBACK_FAMILY, false, false)?;
            for atom in &mut composed.render.atoms {
                if atom.font == crate::math::FALLBACK_FONT {
                    atom.font = symbol_font;
                }
            }
            for note in &mut composed.notes {
                if note.0 == crate::math::FALLBACK_FONT {
                    note.0 = symbol_font;
                }
            }
        }
        if lucida_available
            && composed
                .notes
                .iter()
                .any(|note| note.0 == crate::math::FALLBACK2_FONT)
        {
            // The T31b twin: a second-fallback atom occurred.
            let (_, lucida_font) =
                self.select(store, crate::math::FALLBACK2_FAMILY, false, false)?;
            for atom in &mut composed.render.atoms {
                if atom.font == crate::math::FALLBACK2_FONT {
                    atom.font = lucida_font;
                }
            }
            for note in &mut composed.notes {
                if note.0 == crate::math::FALLBACK2_FONT {
                    note.0 = lucida_font;
                }
            }
        }
        for (font, glyph, text, advance_em) in &composed.notes {
            let upem = self.face_metrics(*font).units_per_em;
            let advance_units = (advance_em * f64::from(upem)).round() as i32;
            self.note(*font, *glyph, &text.to_string(), advance_units, upem);
        }
        Ok(Some(composed))
    }

    /// Notes a placed glyph into its font's maps: the Unicode
    /// cluster and the natural width in the 1000-unit glyph space,
    /// floored from the font units (first write wins - the same
    /// glyph always carries the same font data).
    pub(crate) fn note(
        &mut self,
        font: usize,
        id: u16,
        cluster: &str,
        advance_units: i32,
        units_per_em: u16,
    ) {
        self.builders[font].note(id, cluster);
        let faces = &self.faces;
        self.widths[font]
            .entry(id)
            .or_insert_with(|| w_entry(faces, font, id, advance_units, units_per_em));
    }

    /// Notes only the natural width (T22g): the glyph of a
    /// decomposition group carries no Unicode of its own - the
    /// ActualText span owns its extraction, so the CMap leaves the
    /// cid unmapped like the golden master's.
    fn note_width(&mut self, font: usize, id: u16, advance_units: i32, units_per_em: u16) {
        let faces = &self.faces;
        self.widths[font]
            .entry(id)
            .or_insert_with(|| w_entry(faces, font, id, advance_units, units_per_em));
    }

    /// Finishes the render fonts with their Unicode maps and their
    /// per-glyph widths. Pub(crate) since T20b: the engine calls it
    /// at assembly time, after the per-page header/footer values
    /// have joined the table.
    pub(crate) fn finish(self) -> Vec<RenderFont> {
        self.fonts
            .into_iter()
            .zip(self.builders)
            .zip(self.widths)
            .map(|((mut font, builder), widths)| {
                font.to_unicode = builder.finish();
                font.widths = widths;
                font
            })
            .collect()
    }
}

/// The breaking thread of a paragraph (R-05): the line box in
/// integer twips (left edge and width) plus the same width in pt -
/// computed with the exact arithmetic the T10/T11 gates froze the
/// breaks with, so the lines here are the lines the gates measured.
/// The first line's own box (R-05 par. 4.3, T18a): `firstLine` wins
/// over `hanging` (D3) - the former narrows the thread, the latter
/// widens it into the hanging zone.
struct FirstLineBox {
    left_tw: i32,
    width_tw: i32,
    width_pt: f64,
}

impl Clone for FirstLineBox {
    fn clone(&self) -> Self {
        FirstLineBox {
            left_tw: self.left_tw,
            width_tw: self.width_tw,
            width_pt: self.width_pt,
        }
    }
}

/// The R-05 thread boxes of a paragraph: the box every line owns
/// (the column minus the left/right indents) and, when the resolved
/// indent carries `hanging` or `firstLine`, the first line's own
/// box. The caller gates `first` on the numbering discriminator
/// (an effective numbering owns its first line, I-08 amendment).
struct Thread {
    left_tw: i32,
    width_tw: i32,
    width_pt: f64,
    first: Option<FirstLineBox>,
}

/// The section whose page every section is laid out on (law L-CONTPAGE,
/// R-12). A continuous section keeps the page it finds; one that brings
/// headers or footers of its own turns to its page at a hard page break.
fn page_owners(document: &Document, styles: &Styles) -> Vec<usize> {
    let mut owners: Vec<usize> = Vec::with_capacity(document.sections.len());
    for (index, section) in document.sections.iter().enumerate() {
        let keeps = index > 0
            && section.break_kind == docx_model::SectionBreakKind::Continuous
            && section.page.width == document.sections[index - 1].page.width
            && section.page.height == document.sections[index - 1].page.height
            && (section.headers_footers.part_names().is_empty()
                || !section.body.iter().any(|block| breaks_page(block, styles)));
        owners.push(if keeps { owners[index - 1] } else { index });
    }
    owners
}

/// Gives every section the side margins of the page it stands on (law
/// L-CONTPAGE, R-12, `sonda456.py`).
pub(crate) fn keep_side_margins(document: &mut Document, styles: &Styles) {
    for (index, owner) in page_owners(document, styles).into_iter().enumerate() {
        let page = document.sections[owner].page.margins;
        let margins = &mut document.sections[index].page.margins;
        margins.left = page.left;
        margins.right = page.right;
    }
}

/// The first block of every section that stands on a page of its own: the
/// ones before it wrap on the page of the section before (law L-CONTPAGE,
/// `sonda457.py`).
fn turning_blocks(document: &Document, styles: &Styles, owners: &[usize]) -> Vec<usize> {
    let sections = document.sections.iter().enumerate();
    sections
        .map(|(index, section)| {
            let continues = index > 0
                && owners[index] == index
                && section.break_kind == docx_model::SectionBreakKind::Continuous
                && section.page.width == document.sections[index - 1].page.width
                && section.page.height == document.sections[index - 1].page.height;
            if !continues {
                return 0;
            }
            let mut body = section.body.iter();
            let at = body.position(|block| breaks_page(block, styles));
            at.map_or(0, |at| {
                at + usize::from(!opens_page(&section.body[at], styles))
            })
        })
        .collect()
}

/// Whether a block that breaks the page does it before its text.
fn opens_page(block: &Block, styles: &Styles) -> bool {
    let Block::Paragraph(paragraph) = block else {
        return false;
    };
    let page_break = RunContent::Break(docx_model::BreakKind::Page);
    let mut content = paragraph.runs.iter().flat_map(|run| &run.content);
    styles.resolve_paragraph(paragraph).page_break_before == Some(true)
        || content.next() == Some(&page_break)
}

/// Whether a body paragraph opens or closes a page by itself.
fn breaks_page(block: &Block, styles: &Styles) -> bool {
    let Block::Paragraph(paragraph) = block else {
        return false;
    };
    let page_break = RunContent::Break(docx_model::BreakKind::Page);
    styles.resolve_paragraph(paragraph).page_break_before == Some(true)
        || paragraph
            .runs
            .iter()
            .any(|run| run.content.contains(&page_break))
}

/// The full text width of a section (the filo): the wrap box of the
/// note and header/footer threads, which never thread through
/// columns (T22a declared gap).
fn filo(section: &Section) -> (i32, f64) {
    let page = &section.page;
    (
        page.width.get() - page.margins.left.get() - page.margins.right.get(),
        page.width.to_points() - page.margins.left.to_points() - page.margins.right.to_points(),
    )
}

fn thread(resolved: &ParagraphProps, wrap_width_tw: i32, wrap_width_pt: f64) -> Thread {
    // T22a: the wrap width arrives from the caller - the per-column
    // box for the body walk, the full filo for the note and
    // header/footer threads.
    let mut width_tw = wrap_width_tw;
    let mut width_pt = wrap_width_pt;
    let mut left_tw = 0;
    let mut first: Option<FirstLineBox> = None;
    if let Some(indent) = resolved.indent {
        if let Some(left) = indent.left {
            left_tw = left.get();
            width_tw -= left.get();
            width_pt -= left.to_points();
        }
        if let Some(right) = indent.right {
            width_tw -= right.get();
            width_pt -= right.to_points();
        }
        // T18a: the first-line shift. `firstLine` wins over `hanging`
        // (R-05 D3); a positive shift narrows the first line's
        // thread, a negative one (hanging) widens it into the zone.
        let shift_tw = match (indent.first_line, indent.hanging) {
            (Some(first_line), _) => first_line.get(),
            (None, Some(hanging)) => -hanging.get(),
            (None, None) => 0,
        };
        if shift_tw != 0 {
            let box_width_tw = (width_tw - shift_tw).max(0);
            first = Some(FirstLineBox {
                left_tw: left_tw + shift_tw,
                width_tw: box_width_tw,
                // Derived from the clamped twips so the breaker and
                // the `w:jc` placement read the very same box.
                width_pt: box_width_tw as f64 / 20.0,
            });
        }
    }
    Thread {
        left_tw,
        width_tw,
        width_pt,
        first,
    }
}

/// Whether a paragraph's resolved frame takes the paragraph out of the
/// flow (L-DIAG-210, perimeter c): `notBeside` wrap with PAGE anchors.
/// Margin anchors and every other wrap stay in the flow.
fn frame_leaves_flow(frame: Option<&docx_model::FrameProps>) -> bool {
    frame.is_some_and(|f| {
        f.wrap.as_deref() == Some("notBeside")
            && f.h_anchor.as_deref() == Some("page")
            && f.v_anchor.as_deref() == Some("page")
    })
}

/// The absolute position of an out-of-flow frame (L-DIAG-210): the
/// page-anchored x and y in twips. `None` for every paragraph that
/// stays in the flow.
fn frame_position(frame: Option<&docx_model::FrameProps>) -> Option<layout::FramePosition> {
    if !frame_leaves_flow(frame) {
        return None;
    }
    let f = frame?;
    Some(layout::FramePosition {
        x_tw: f.x?.get(),
        y_tw: f.y?.get(),
    })
}

/// The line-spacing rule of a paragraph (R-02): the resolved I-02
/// spacing mapped onto the I-05 rule. `Multiple` is the auto rule -
/// the 240ths line of the XML comes back as a ratio and returns to
/// the 240th multiple here; absence is single spacing.
fn line_rule(spacing: Option<LineSpacing>) -> LineRule {
    match spacing {
        Some(LineSpacing::Multiple(ratio)) => LineRule::Auto {
            line: (ratio as f64 * 240.0).round() as i32,
        },
        Some(LineSpacing::AtLeast(twips)) => LineRule::AtLeast { twips: twips.get() },
        Some(LineSpacing::Exact(twips)) => LineRule::Exact { twips: twips.get() },
        None => LineRule::Auto { line: 240 },
    }
}

/// The note mark of one chunk (T21b, law L6): the reference resolved
/// to a real note - the flow it brings and, in the chunk's text, the
/// sequence number that renders at the reference and heads the note.
#[derive(Debug, Clone, Copy)]
enum NoteMark {
    /// A footnote reference, carrying its flow index (the layout
    /// binds the page's area to it, law L1).
    Footnote(usize),
    /// An endnote reference: the flow places in flow after the body
    /// (law L7), so the mark carries no index.
    Endnote,
}

/// One text chunk of a segment: the run it comes from (for the
/// style resolution), its visible text and - T18c - whether it is
/// a tab. A tab chunk carries no text: the tab path consumes it,
/// every other path mirrors it as one space of the tab run's face
/// ([`mirror_tabs`]). T21b: a resolved fn/en reference is a chunk
/// too, carrying its note mark. T30e: a chunk may carry the inline
/// image of a tab flow - the paragraph that takes the tab path
/// keeps its images in the chunks (the letter's signature shape:
/// the image rides the tab line at the stop).
#[derive(Debug, Clone)]
struct Chunk<'a> {
    run: &'a Run,
    text: String,
    tab: bool,
    /// DOCX-NEW causa 3a (law L-PTAB): the positional tab the chunk
    /// carries - `None` on every text chunk. The ptab chunk holds
    /// no text: it only marks where the line's next segment starts.
    ptab: Option<docx_model::PositionalTab>,
    /// DOCX-NEW causa 8 (law L-SYM): the symbol family the chunk
    /// overrides the resolved run family with - `None` on every
    /// ordinary text chunk. The `w:sym` glyph shapes in its
    /// declared family at the run's own size.
    sym: Option<String>,
    note: Option<NoteMark>,
    image: Option<ImageRef>,
    /// T30e: the interned image of a tab flow - `(XObject index,
    /// width, height)` in twips, filled by the body walk before the
    /// tab machinery runs (`None` until then, or when the channel
    /// is rejected - the honest reason owns it).
    image_slot: Option<(usize, i32, i32)>,
    /// L-ZEROINK (G3): the chunk is one of the SYNTHETIC space
    /// mirrors - the column-break mirror and the un-honored tab
    /// mirror of [`mirror_tabs`] - not a run the document wrote.
    /// The zero-ink law targets real spaces-only runs (the rsid
    /// separators); a mirror keeps its T10/T18c emission (one
    /// placed space of the carrying run's face), so it never marks
    /// its `LineRun` zero-ink.
    mirror: bool,
    /// G3 (law L-FORMCHECK): the chunk is a legacy form checkbox -
    /// the checked state of the `w:checkBox` field whose closing run
    /// carries this chunk. The chunk holds no text: the atom is a
    /// synthetic NBSP the walk shapes with an overridden advance
    /// (`Walk::runs`), and the square geometry rides the line's
    /// checkbox marks.
    checkbox: Option<bool>,
    /// G3 (law L-SDT-ROOM): the chunk is one sdt boundary marker -
    /// `Some(true)` an opening `w:sdt` tag, `Some(false)` a closing
    /// one, `None` an ordinary chunk. The marker carries no text and
    /// no layout of its own: only the blocked-blank scan reads it.
    sdt_edge: Option<bool>,
    /// G3 (law L-SDT-ROOM): this whitespace-only chunk is BLOCKED by
    /// an sdt boundary - it sits inside a `w:sdt`, or an edge lies
    /// between it and the next non-blank chunk of the segment (or
    /// the segment end). A blocked blank counts its own R-02 metrics
    /// in the line box (`Walk::runs` un-exempts it) while its
    /// advance stays its own. Computed by [`mark_sdt_blocked`] on
    /// the whole segment, before the tab machinery splits the
    /// chunks.
    sdt_blocked: bool,
    /// G3 (lotto 19, law L-NOBREAKHYPHEN): the chunk is the
    /// non-breaking hyphen - a plain '-' (U+002D, the same glyph
    /// and width as the literal one) that never offers a division
    /// point of R-03. `Walk::runs` passes the flag to the shaper
    /// parallel to the shape runs (the `blank_blocked` pattern).
    no_break_hyphen: bool,
    /// The chunk is the value of a field of a part (L-ENDFIELD, R-05).
    field: bool,
}

/// The square geometry of one checkbox run (G3, law L-FORMCHECK):
/// keyed by the run index of [`Walk::runs`]'s output, consumed by
/// [`Walk::line`] when the line's glyphs are collected (the mark
/// needs the line-glyph index of the atom).
struct CheckBoxGeom {
    /// The square's left edge from the atom's pen, in twips.
    dx_tw: i32,
    /// The square's top above the line baseline, in twips.
    top_tw: i32,
    /// The square side in twips.
    side_tw: i32,
    /// Whether the checked X rides the square.
    checked: bool,
}

impl Chunk<'_> {
    /// Whether the chunk is ordinary text and nothing else.
    fn is_plain_text(&self) -> bool {
        !self.tab
            && !self.mirror
            && !self.no_break_hyphen
            && self.ptab.is_none()
            && self.sym.is_none()
            && self.note.is_none()
            && self.image.is_none()
            && self.image_slot.is_none()
            && self.checkbox.is_none()
            && self.sdt_edge.is_none()
            && !self.field
    }
}

/// The marked runs of one walk, by the run index of [`Walk::runs`]'s
/// output: the geometry of the checkboxes (G3, law L-FORMCHECK).
#[derive(Default)]
struct RunMarks {
    checkboxes: Vec<(usize, CheckBoxGeom)>,
    /// The runs that hold the value of a field (L-ENDFIELD, R-05).
    fields: Vec<usize>,
}

/// The width an alignment reads of a line that ends the paragraph: the
/// blanks at its end hang (L-ENDHANG), but the first one right after a
/// field counts, without the room of an italic end (L-ENDFIELD, R-05).
fn line_end_pt(shaped: &ShapedText, line: &shaping::Line, marks: &RunMarks) -> f64 {
    if line.break_kind != BreakKind::ParagraphEnd {
        return line.centre_pt;
    }
    let blank = |index: &usize| {
        let cluster = shaped.glyph(*index).cluster;
        !cluster.is_empty() && cluster.chars().all(|c| c == ' ')
    };
    let glyphs = line.glyph_start..line.glyph_end;
    let blanks = glyphs.clone().rev().take_while(blank).count();
    let end = glyphs.end - blanks;
    if blanks == 0 || end == glyphs.start || !marks.fields.contains(&shaped.glyph(end - 1).run) {
        return line.centre_pt;
    }
    let hanging = end + 1..glyphs.end;
    line.width_pt
        - hanging
            .map(|index| shaped.glyph(index).advance_pt)
            .sum::<f64>()
}

/// The marks of the checkbox atoms among `glyphs`, which start at
/// `glyph_base` of their line and whose run indices start at `run_base`
/// (law L-TABCHECK, R-31: the text after a tab carries them too).
fn checkbox_marks(
    glyphs: &[LineGlyph],
    glyph_base: usize,
    run_base: usize,
    marks: &RunMarks,
) -> Vec<CheckBoxMark> {
    glyphs
        .iter()
        .enumerate()
        .filter_map(|(index, glyph)| {
            marks
                .checkboxes
                .iter()
                .find(|(run, _)| *run + run_base == glyph.run)
                .map(|(_, geom)| CheckBoxMark {
                    glyph_index: glyph_base + index,
                    dx_tw: geom.dx_tw,
                    top_tw: geom.top_tw,
                    side_tw: geom.side_tw,
                    checked: geom.checked,
                })
        })
        .collect()
}

/// Joins the text of neighbours of equal formatting (law L-RUNMERGE,
/// R-03): LibreOffice shapes them as one stretch, so kerning and
/// ligatures cross the boundary between their runs.
fn merge_equal_runs(chunks: &mut Vec<Chunk<'_>>) {
    chunks.dedup_by(|chunk, last| {
        let equal = last.is_plain_text()
            && chunk.is_plain_text()
            && !chunk.run.opens_portion
            && !std::ptr::eq(last.run, chunk.run)
            && last.run.props == chunk.run.props
            && last.run.style_id == chunk.run.style_id
            && last.run.revision == chunk.run.revision
            && last.sdt_blocked == chunk.sdt_blocked;
        if equal {
            last.text.push_str(&chunk.text);
        }
        equal
    });
}

/// Splits the text of a run where the balanced width widens its spaces
/// (L-BALANCESPACE, R-10): the ones that open or close it and the ones
/// beside another space. The flag marks those.
fn balanced_parts(text: &str) -> Vec<(String, bool)> {
    let characters: Vec<char> = text.chars().collect();
    let space = |at: usize| characters.get(at).is_none_or(|&c| c == ' ');
    let mut parts: Vec<(String, bool)> = Vec::new();
    for (at, &character) in characters.iter().enumerate() {
        let wide = character == ' ' && (at == 0 || space(at - 1) || space(at + 1));
        match parts.last_mut() {
            Some((part, kind)) if *kind == wide => part.push(character),
            _ => parts.push((character.to_string(), wide)),
        }
    }
    parts
}

/// The tracking of a run of `size_pt` points: a negative one takes a sixth
/// of the size at most (law L-TRACKEND, R-03, `sonda431.py`).
fn tracking_tw(props: &RunProps, size_pt: f64) -> i32 {
    let most_tw = (size_pt * 20.0 / 6.0) as i32;
    props.tracking.unwrap_or(0).max(-most_tw)
}

/// What the breaker needs to know of a shaped run: whether its hyphen
/// never divides (L-NOBREAKHYPHEN) and whether it opens a new stretch
/// of equal formatting (L-PORTIONFIT).
#[derive(Clone, Copy)]
struct RunFlags {
    no_break: bool,
    opens: bool,
    /// The hyphen that divides the words of the run, when it may
    /// (L-HYPHENATE).
    hyphen: Option<(shaping::Hyphenation, shaping::HyphenMark)>,
}

/// The output of [`Walk::runs`] (G3, law L-SDT-ROOM): the shaper
/// input, the blank-blocked flags (parallel to it), the
/// non-breaking-hyphen flags (parallel to it, lotto 19
/// L-NOBREAKHYPHEN), the placement data in the same order and the
/// checkbox geometry - empty chunks skipped on every side, so the
/// indices stay aligned.
type RunsOutput = (
    Vec<ShapeRun>,
    Vec<bool>,
    Vec<RunFlags>,
    Vec<LineRun>,
    RunMarks,
);

/// One breaking unit of a paragraph: the chunks shaped and broken
/// together (the run each chunk comes from, for the style
/// resolution, and its visible text). A unit ends at a hard page
/// break (`closes_page`, R-12 D8) or at a hard line break (T18b:
/// the line just closes); within a unit a column break mirrors as
/// one space (the R-13 channel lacuna of T10) and a tab becomes a
/// tab chunk the T18c path places (or mirrors). Hyperlink runs
/// walk like top-level runs (R-13 par. 5). The first unit is always
/// present, possibly empty.
struct Segment<'a> {
    chunks: Vec<Chunk<'a>>,
    /// The unit's last line closes the page after it (a hard page
    /// break ends the unit).
    closes_page: bool,
    /// A hard page break opened this unit: a trailing such unit is
    /// dropped (the phantom-line law of R-12 D8), while a trailing
    /// unit a line break opened renders its empty closing line.
    after_page_break: bool,
    /// T18b/T29c: a hard LINE break opened this unit - the line
    /// closes at the break, so no inline math graft (and no post
    /// graft) may pull this unit's first line onto the previous
    /// one.
    after_line_break: bool,
    /// T19: the unit carries one inline image, always alone on its
    /// own line. A unit with an image carries no chunks.
    image: Option<ImageRef>,
    /// T27b (R-16 Q2): the unit carries one math zone, always alone
    /// on its own line - the unbreakable inline box. A unit with a
    /// zone carries no chunks.
    math: Option<MathZone>,
    /// L-COLW (I-06 amendment): the unit ends at an explicit column
    /// break - its last line carries `column_break_after`, the layout
    /// opens the next column at its top.
    column_break_after: bool,
    /// L-SSIM-002: the run that carries the hard line break opening
    /// this unit. An empty unit's pilcrow is sized from this run's
    /// own formatting (the golden sizes the bare break line by the
    /// run it sits in, not by the paragraph mark).
    break_run: Option<&'a Run>,
}

impl<'a> Segment<'a> {
    fn new(after_page_break: bool) -> Self {
        Segment {
            chunks: Vec::new(),
            closes_page: false,
            after_page_break,
            after_line_break: false,
            image: None,
            math: None,
            column_break_after: false,
            break_run: None,
        }
    }

    /// The unit carries only ASCII space text: a trailing such unit after
    /// a cell image owns no line.
    fn is_space_only(&self) -> bool {
        !self.chunks.is_empty()
            && self.chunks.iter().all(|c| {
                c.text.chars().all(|ch| ch == ' ')
                    && !c.tab
                    && c.ptab.is_none()
                    && c.note.is_none()
                    && c.image.is_none()
            })
    }

    /// Nothing was put in the unit yet.
    fn is_empty(&self) -> bool {
        self.chunks.is_empty() && self.image.is_none() && self.math.is_none()
    }

    /// L-BREAK-FIRSTLINE: nothing but a page or column break.
    fn is_bare_break(&self) -> bool {
        (self.closes_page || self.column_break_after)
            && !self.after_line_break
            && self.chunks.iter().all(|c| {
                c.text.is_empty()
                    && !c.tab
                    && c.ptab.is_none()
                    && c.note.is_none()
                    && c.image.is_none()
                    && c.checkbox.is_none()
            })
            && self.image.is_none()
            && self.math.is_none()
    }

    /// L-SSIM-077: a segment of bare tabs with no post text (the
    /// trailing tab after an inline image) - LibreOffice ignores it.
    fn is_tab_only(&self) -> bool {
        self.chunks.iter().any(|c| c.tab)
            && self.chunks.iter().all(|c| {
                (c.tab || c.text.is_empty())
                    && c.ptab.is_none()
                    && c.note.is_none()
                    && c.image.is_none()
            })
    }
}

/// G3 (lotto 30, law L-VMFREEFORM): the painted freeforms of one
/// part paragraph's runs (the body collector's twin, borrowing the
/// shapes for the part-level placement).
fn collect_part_freeforms(
    paragraph: &docx_model::Paragraph,
    out: &mut Vec<docx_model::VmlFreeform>,
) {
    fn walk_runs(runs: &[docx_model::Run], out: &mut Vec<docx_model::VmlFreeform>) {
        for run in runs {
            for content in &run.content {
                match content {
                    docx_model::RunContent::VmlFreeform(freeform) => out.push(freeform.clone()),
                    docx_model::RunContent::Hyperlink(hyperlink) => {
                        walk_runs(&hyperlink.runs, out);
                    }
                    _ => {}
                }
            }
        }
    }
    walk_runs(&paragraph.runs, out);
}

/// G3 (lotto 30, law L-VMFREEFORM): collect the painted freeforms
/// of one paragraph's runs - the recursive scan mirrors the barrier
/// twin's hyperlink descent (the run content itself is transparent
/// to the segment walk: no chunk, no segment, no line - the measured
/// zero-flow-consumption law). Each shape normalizes onto its
/// ANCHOR-RELATIVE box: the group members through the measured
/// transform chain, the path points into box-relative integer twip
/// offsets.
fn collect_freeforms(
    runs: &[docx_model::Run],
    paragraph_index: usize,
    section_index: usize,
    styles: &Styles,
    host_indent_tw: i32,
    out: &mut Vec<layout::Freeform>,
) {
    for run in runs {
        for content in &run.content {
            match content {
                docx_model::RunContent::VmlFreeform(freeform) => {
                    out.push(normalize_freeform(
                        freeform,
                        paragraph_index,
                        section_index,
                        host_indent_tw,
                    ));
                }
                docx_model::RunContent::VmlStroke(stroke) => {
                    out.push(normalize_stroke(
                        stroke,
                        paragraph_index,
                        section_index,
                        host_indent_tw,
                    ));
                }
                docx_model::RunContent::Hyperlink(hyperlink) => {
                    collect_freeforms(
                        &hyperlink.runs,
                        paragraph_index,
                        section_index,
                        styles,
                        host_indent_tw,
                        out,
                    );
                }
                docx_model::RunContent::Connector(connector) => {
                    collect_connector(
                        connector,
                        paragraph_index,
                        section_index,
                        styles,
                        host_indent_tw,
                        out,
                    );
                }
                // G3 (law L-WPG-LINES): the group's line members paint
                // as stroked freeforms - the parser already folded the
                // group transform into the points (anchor twips,
                // relative to the line's own box), so this is a pure
                // pass-through on the connector's channel.
                docx_model::RunContent::WpgLine(line) => {
                    out.push(layout::Freeform {
                        position: line.position.clone(),
                        paragraph_index,
                        section_index,
                        host_indent_tw,
                        subpaths: line.subpaths.clone(),
                        subpaths_closed: vec![false; line.subpaths.len()],
                        fill: None,
                        stroke: Some(
                            line.stroke_hex
                                .as_deref()
                                .and_then(parse_hex_color)
                                .unwrap_or(docx_model::Color { r: 0, g: 0, b: 0 }),
                        ),
                        stroke_width_tw: line.stroke_width_tw,
                        x_tw: 0,
                        y_tw: 0,
                        width_tw: line.position.width_tw,
                        height_tw: line.position.height_tw,
                        shadow: None,
                    });
                }
                _ => {}
            }
        }
    }
}

/// L-CONNECTOR-PAINT: a served `wps:wsp` connector paints as two
/// freeforms of the painted channel - the segment (one open
/// two-point subpath along the box diagonal, stroked in the `a:ln`
/// ink) and, when the `a:tailEnd` draws a head, a closed triangle
/// filled in the same ink at the end point. The measured law
/// (verbale `TMP\l-connector-map2\verbale-round2.md`): accent1 solid
/// (79,129,189), the body at the quantized `a:ln` width, the head a
/// 5.9 pt base. An unparseable ink falls back to black (the `a:ln`
/// default), never a silent drop.
fn collect_connector(
    connector: &docx_model::Connector,
    paragraph_index: usize,
    section_index: usize,
    styles: &Styles,
    host_indent_tw: i32,
    out: &mut Vec<layout::Freeform>,
) {
    // G3 (law L-CONNECTOR-INK): the ink precedence - the explicit
    // `a:ln` solidFill first, then the `wps:style/a:lnRef` theme
    // reference (`accent1`, the only scheme the park carries), then
    // the black Word default. A scheme the law does not consult, or
    // a theme without the slot, falls back to black (a declared
    // approximation, zero instances).
    let ink = connector
        .stroke_hex
        .as_deref()
        .and_then(parse_hex_color)
        .or_else(|| {
            if connector.style_scheme.as_deref() == Some("accent1") {
                styles
                    .theme_accent1()
                    .map(|[r, g, b]| docx_model::Color { r, g, b })
            } else {
                None
            }
        })
        .unwrap_or(docx_model::Color { r: 0, g: 0, b: 0 });
    // The width precedence: the explicit `a:ln/@w`, then the lnRef
    // lane - the measured idx-2 lane of the L5-201 carriers
    // (2.5 pt, verbale round 2).
    let stroke_width_tw = if connector.stroke_width_tw > 0 {
        connector.stroke_width_tw
    } else if connector.style_scheme.is_some() {
        connector
            .style_line
            .and_then(|index| styles.theme_line_width(index))
            .and_then(|emu| i32::try_from(emu / 635).ok())
            .unwrap_or(LNREF_LANE_TW)
    } else {
        connector.stroke_width_tw
    };
    let width = connector.position.width_tw;
    let height = connector.position.height_tw;
    // L-LINEEND: the flips choose the diagonal and its direction.
    let across = |flip: bool, size: i32| if flip { (size, 0) } else { (0, size) };
    let (from_x, to_x) = across(connector.flip_h, width);
    let (from_y, to_y) = across(connector.flip_v, height);
    // L-LINETURN (R-29): the line turns clockwise around the centre.
    let centre = (f64::from(width) / 2.0, f64::from(height) / 2.0);
    let (sin, cos) = (connector.position.rotation_60000 as f64 / 60_000.0)
        .to_radians()
        .sin_cos();
    let turned = |x: i32, y: i32| {
        let (x, y) = (f64::from(x) - centre.0, f64::from(y) - centre.1);
        (centre.0 + x * cos - y * sin, centre.1 + x * sin + y * cos)
    };
    let (start, stop) = (turned(from_x, from_y), turned(to_x, to_y));
    let thickness = f64::from(stroke_width_tw);
    let first = line_end(connector.start, start, stop, thickness);
    let last = line_end(connector.end, stop, start, thickness);
    let shadow = connector
        .shadow
        .or_else(|| styles.theme_shadow(connector.style_effect?));
    let part = |points: Vec<(i32, i32)>,
                fill,
                stroke: Option<docx_model::Color>,
                stroke_width_tw| layout::Freeform {
        position: connector.position.clone(),
        paragraph_index,
        section_index,
        host_indent_tw,
        subpaths: vec![points],
        subpaths_closed: vec![stroke.is_none()],
        fill,
        stroke,
        stroke_width_tw,
        x_tw: 0,
        y_tw: 0,
        width_tw: width,
        height_tw: height,
        shadow: None,
    };
    let seat = |end: &Option<LineEndInk>, bare: (f64, f64)| match end {
        Some((_, joint)) => *joint,
        None => (bare.0.round() as i32, bare.1.round() as i32),
    };
    let line = vec![seat(&first, start), seat(&last, stop)];
    if shadow.is_some() {
        let mut cast = part(line.clone(), None, Some(ink), stroke_width_tw);
        cast.shadow = shadow;
        for (outline, _) in [&first, &last].into_iter().flatten() {
            cast.subpaths.push(outline.clone());
            cast.subpaths_closed.push(true);
        }
        out.push(cast);
    }
    out.push(part(line, None, Some(ink), stroke_width_tw));
    for (outline, _) in [first, last].into_iter().flatten() {
        out.push(part(outline, Some(ink), None, 0));
    }
}

/// The outline of a line end and the point where its line stops.
type LineEndInk = (Vec<(i32, i32)>, (i32, i32));

/// L-LINEEND (R-29, `sonda164.py`): the filled outline of a line end
/// that points at `tip` coming from `tail`, and the point where the
/// line stops inside it. Medium is 3 line widths, small 2, large 5; a
/// line under 1.98 pt counts as that. A triangle ends at the tip, a
/// diamond and an oval are centered on it.
fn line_end(
    end: Option<docx_model::LineEnd>,
    tip: (f64, f64),
    tail: (f64, f64),
    thickness_tw: f64,
) -> Option<LineEndInk> {
    use docx_model::{LineEndShape, LineEndSize};
    let end = end?;
    let run = (tip.0 - tail.0, tip.1 - tail.1);
    let whole = run.0.hypot(run.1);
    if whole <= 0.0 {
        return None;
    }
    let ahead = (run.0 / whole, run.1 / whole);
    let scale = |size| {
        let factor = match size {
            LineEndSize::Small => 2.0,
            LineEndSize::Medium => 3.0,
            LineEndSize::Large => 5.0,
        };
        factor * thickness_tw.max(THIN_LINE_TW)
    };
    let (length, half) = (scale(end.length), scale(end.width) / 2.0);
    // `back` along the line from the tip, `side` across it.
    let at = |back: f64, side: f64| {
        (
            (tip.0 - ahead.0 * back - ahead.1 * side).round() as i32,
            (tip.1 - ahead.1 * back + ahead.0 * side).round() as i32,
        )
    };
    let middle = length / 2.0;
    let (outline, joint) = match end.shape {
        LineEndShape::Triangle => (
            vec![at(0.0, 0.0), at(length, half), at(length, -half)],
            length - half * 2.0 / 15.0,
        ),
        LineEndShape::Stealth => (
            vec![
                at(0.0, 0.0),
                at(length, half),
                at(length * 0.6, 0.0),
                at(length, -half),
            ],
            length - half * 2.0 / 15.0,
        ),
        LineEndShape::Diamond => (
            vec![
                at(middle, 0.0),
                at(0.0, half),
                at(-middle, 0.0),
                at(0.0, -half),
            ],
            length * 0.43,
        ),
        LineEndShape::Oval => (
            (0..12)
                .map(|step| {
                    let angle = f64::from(step) * std::f64::consts::TAU / 12.0;
                    at(middle * angle.cos(), half * angle.sin())
                })
                .collect(),
            length * 0.43,
        ),
    };
    Some((outline, at(joint.min(whole), 0.0)))
}

/// The thinnest line a line end is scaled on, twips (0.7 mm).
const THIN_LINE_TW: f64 = 39.685;

/// The width of a styled connector whose theme declares no line
/// styles, twips.
const LNREF_LANE_TW: i32 = 50;

/// Parse a six-digit `RRGGBB` hex colour verbatim (the `a:ln`
/// solidFill of a connector), `None` when malformed.
fn parse_hex_color(hex: &str) -> Option<docx_model::Color> {
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(docx_model::Color {
        r: channel(0)?,
        g: channel(2)?,
        b: channel(4)?,
    })
}

/// L-VLINE-EMIT (the render half of L-VLINE-WRAP): a plain stroked
/// `v:line` paints as one OPEN stroked path (no fill, no closepath)
/// on its anchor-relative box - the golden draws the filet as the
/// horizontal `m`/`l` at the from-y, weight `strokeweight`, color
/// `strokecolor`, from the from-x to the to-x.
fn normalize_stroke(
    stroke: &docx_model::VmlStroke,
    paragraph_index: usize,
    section_index: usize,
    host_indent_tw: i32,
) -> layout::Freeform {
    let length = stroke.to_x_tw - stroke.from_x_tw;
    let mut position = stroke.position.clone();
    position.left_tw = stroke.from_x_tw;
    position.top_tw = stroke.from_y_tw;
    position.width_tw = length;
    position.height_tw = 0;
    layout::Freeform {
        position,
        paragraph_index,
        section_index,
        host_indent_tw,
        subpaths: vec![vec![(0, 0), (length, 0)]],
        subpaths_closed: vec![false],
        fill: None,
        stroke: stroke.stroke,
        stroke_width_tw: stroke.weight_tw,
        x_tw: 0,
        y_tw: 0,
        width_tw: 0,
        height_tw: 0,
        shadow: None,
    }
}

/// Normalize one painted freeform onto its anchor-relative box (G3,
/// lotto 30, law L-VMFREEFORM): the member geometry passes through
/// the group transform (the measured L5-200 chain - the purple
/// circle's box lands at page x 945, its path at 945..1619 tw), the
/// path points normalize against the shape's own coordinate window
/// into box-relative offsets, rounded once at the end.
fn normalize_freeform(
    freeform: &docx_model::VmlFreeform,
    paragraph_index: usize,
    section_index: usize,
    host_indent_tw: i32,
) -> layout::Freeform {
    let mut position = freeform.position.clone();
    let (scale_x, scale_y) = match &freeform.group {
        Some(group) => {
            position.left_tw = (f64::from(group.left_tw)
                + (f64::from(position.left_tw) - group.origin_x) * group.scale_x)
                .round() as i32;
            position.top_tw = (f64::from(group.top_tw)
                + (f64::from(position.top_tw) - group.origin_y) * group.scale_y)
                .round() as i32;
            position.width_tw = (f64::from(position.width_tw) * group.scale_x).round() as i32;
            position.height_tw = (f64::from(position.height_tw) * group.scale_y).round() as i32;
            (group.scale_x, group.scale_y)
        }
        None => (1.0, 1.0),
    };
    // The path points: the shape's coordinate window maps onto the
    // box (the RAW member width for a member - the group scale then
    // carries it into anchor twips), one rounding at the end.
    let raw_width = f64::from(freeform.position.width_tw);
    let raw_height = f64::from(freeform.position.height_tw);
    let subpaths = freeform
        .subpaths
        .iter()
        .map(|subpath| {
            subpath
                .iter()
                .map(|&(x, y)| {
                    let dx =
                        (x - freeform.coord_origin.0) / freeform.coord_size.0 * raw_width * scale_x;
                    let dy = (y - freeform.coord_origin.1) / freeform.coord_size.1
                        * raw_height
                        * scale_y;
                    (dx.round() as i32, dy.round() as i32)
                })
                .collect()
        })
        .collect();
    layout::Freeform {
        host_indent_tw,
        position,
        paragraph_index,
        section_index,
        subpaths,
        subpaths_closed: freeform.subpaths_closed.clone(),
        fill: freeform.fill,
        stroke: freeform.stroke,
        stroke_width_tw: freeform.stroke_width_tw,
        x_tw: 0,
        y_tw: 0,
        width_tw: 0,
        height_tw: 0,
        shadow: None,
    }
}

/// G3 (law L-VLINE-WRAP, lotto 25, verbale
/// `TMP\g3\wt-vline-anchor\verbale.md`): collect the wrapped
/// `v:line` stroke-box barriers of one paragraph's runs - the
/// recursive scan mirrors the segment walk's hyperlink descent (the
/// run content itself is transparent to the walk: no chunk, no
/// segment, no line). Only the WRAPPED lines arm the barrier (the
/// IMGWRAP boundary twin); the parse already keeps every other
/// shape outside the vocabulary, so no honest reason fires here.
fn collect_vml_line_barriers(
    runs: &[docx_model::Run],
    paragraph_index: usize,
    out: &mut Vec<layout::VmlLineBarrier>,
) {
    for run in runs {
        for content in &run.content {
            match content {
                docx_model::RunContent::VmlLine(line) if line.wrap => {
                    out.push(layout::VmlLineBarrier {
                        paragraph_index,
                        region_top_tw: line.region_top_tw,
                        region_height_tw: line.region_height_tw,
                    });
                }
                docx_model::RunContent::Hyperlink(hyperlink) => {
                    collect_vml_line_barriers(&hyperlink.runs, paragraph_index, out);
                }
                _ => {}
            }
        }
    }
}

/// T27b: the segments a math-free context composes (cells, notes,
/// header/footer parts, textboxes - the T27a perimeter: a zone
/// there does not compose, its honest `Feature::Math` reason owns
/// it). The zone units and the empty units they open drop out; a
/// paragraph left with nothing still composes its pilcrow line
/// (the T27a shape), which the caller sees as the empty list.
fn segments_without_math<'a>(list: &'a [Segment<'a>]) -> Vec<&'a Segment<'a>> {
    let mut kept: Vec<&Segment<'_>> = Vec::new();
    for (number, segment) in list.iter().enumerate() {
        if segment.math.is_some() {
            continue;
        }
        if segment.chunks.is_empty()
            && !segment.closes_page
            && number > 0
            && list[number - 1].math.is_some()
        {
            continue;
        }
        kept.push(segment);
    }
    kept
}

/// Move the anchored objects of a paragraph before its text, on the page
/// they stand on, and join the text around them (law L-ANCHORFIRST, R-29):
/// where in the sentence an object is anchored does not count.
fn anchors_first(list: &mut Vec<Segment<'_>>) {
    let plain = |segment: &Segment<'_>| segment.image.is_none() && segment.math.is_none();
    let mut head = 0;
    let mut at = 0;
    while at < list.len() {
        let opens = list[at].after_page_break
            || (at > 0 && (list[at - 1].closes_page || list[at - 1].column_break_after));
        if opens {
            head = at;
        }
        let anchored = list[at]
            .image
            .as_ref()
            .is_some_and(|image| match &image.wrap {
                WrapKind::Floating(_) => !image.group_member,
                WrapKind::Textbox(shape) => {
                    !shape.position.inline && !shape.position.horizontal_rule
                }
                _ => false,
            });
        if !anchored {
            at += 1;
            continue;
        }
        if at > head {
            let mut object = list.remove(at);
            if let Some(next) = list.get_mut(at) {
                next.after_line_break |= std::mem::take(&mut object.after_line_break);
            }
            let joins = list
                .get(at)
                .is_some_and(|next| plain(next) && plain(&list[at - 1]) && !next.after_line_break);
            if joins {
                let next = list.remove(at);
                let text = &mut list[at - 1];
                text.chunks.extend(next.chunks);
                text.closes_page = next.closes_page;
                text.column_break_after = next.column_break_after;
                text.break_run = next.break_run;
                mark_sdt_blocked(&mut text.chunks);
                merge_equal_runs(&mut text.chunks);
            }
            list.insert(head, object);
        }
        head += 1;
        at += 1;
    }
}

/// The paragraph split into breaking units, with the field values
/// of the page being composed (T20b, law L6) and the note numbers of
/// the document (T21b, law L6): a PAGE/NUMPAGES placeholder becomes
/// the resolved text chunk, borrowed from the run that carries it
/// (the run of the closing `fldChar end`), and a fn/en reference
/// that resolves to a real note becomes its sequence number, shaped
/// with the reference run's own props (the vertAlign law included).
/// Anything else - any other field, every field when `values` is
/// `None` (the note walk), a dangling note reference, every
/// reference when `notes` is `None` (the parts and the note walk) -
/// renders nothing, as ever.
/// T30e: `tabs_flow` marks a paragraph that takes the tab path (its
/// tabs read declared or default stops) - its inline images stay in
/// the chunks as image chunks (the letter's signature shape: the
/// image rides the tab line at the stop) instead of opening their
/// own segments.
fn segments_with<'a>(
    paragraph: &'a Paragraph,
    values: Option<&FieldValues>,
    notes: Option<&NoteNumbers>,
    tabs_flow: bool,
    in_cell: bool,
) -> Vec<Segment<'a>> {
    fn walk<'a>(
        run: &'a Run,
        out: &mut Vec<Segment<'a>>,
        values: Option<&FieldValues>,
        notes: Option<&NoteNumbers>,
        tabs_flow: bool,
        in_cell: bool,
    ) {
        for content in &run.content {
            match content {
                RunContent::Text(value) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .chunks
                        .push(Chunk {
                            run,
                            text: value.clone(),
                            mirror: false,
                            tab: false,
                            note: None,
                            image: None,
                            image_slot: None,
                            sym: None,
                            ptab: None,
                            checkbox: None,
                            sdt_edge: None,
                            sdt_blocked: false,
                            no_break_hyphen: false,
                            field: false,
                        });
                }
                // L-CELLBREAK (R-40): a cell knows no page break.
                RunContent::Break(WordBreak::Page) if in_cell => {}
                RunContent::Break(WordBreak::Page) => {
                    let closed = out.last_mut().expect("the first segment opens the list");
                    // L-TWOBREAKS (R-40): breaks in a row open one page.
                    if !(closed.after_page_break && closed.is_empty()) {
                        closed.closes_page = true;
                        out.push(Segment::new(true));
                    }
                }
                // T18b: a textWrapping break closes the line - the
                // next unit breaks and boxes at the thread (the
                // first-line box belongs to the paragraph's first
                // line only, T18a). T29c: the unit the break opens
                // carries the marker - no inline graft may cross a
                // hard line break.
                RunContent::Break(WordBreak::Line | WordBreak::LineClear) => {
                    let closed = out.last_mut().expect("the first segment opens the list");
                    closed.break_run = Some(run);
                    out.push(Segment::new(false));
                    out.last_mut().expect("just pushed").after_line_break = true;
                }
                // T18c: the tab is a chunk of its own - the tab
                // path places it by the stop law, every other
                // consumer mirrors it ([`mirror_tabs`]).
                RunContent::Tab => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .chunks
                        .push(Chunk {
                            run,
                            text: String::new(),
                            tab: true,
                            mirror: false,
                            note: None,
                            image: None,
                            image_slot: None,
                            sym: None,
                            ptab: None,
                            checkbox: None,
                            sdt_edge: None,
                            sdt_blocked: false,
                            no_break_hyphen: false,
                            field: false,
                        });
                }
                // G3 (lotto 19, law L-NOBREAKHYPHEN): the element is
                // a text chunk of its own - a plain '-' that keeps
                // its place between the surrounding text pieces and
                // rides the run's own props, flagged so the shaper
                // never offers the division after it (probe S2).
                RunContent::NoBreakHyphen => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .chunks
                        .push(Chunk {
                            run,
                            text: "-".to_string(),
                            tab: false,
                            mirror: false,
                            note: None,
                            image: None,
                            image_slot: None,
                            sym: None,
                            ptab: None,
                            checkbox: None,
                            sdt_edge: None,
                            sdt_blocked: false,
                            no_break_hyphen: true,
                            field: false,
                        });
                }
                // G3 (law L-SDT-ROOM): the boundary marker is a
                // chunk of its own - no text, no placement, only
                // the edge the blocked-blank scan reads.
                RunContent::SdtEdge { open } => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .chunks
                        .push(Chunk {
                            run,
                            text: String::new(),
                            tab: false,
                            mirror: false,
                            note: None,
                            image: None,
                            image_slot: None,
                            sym: None,
                            ptab: None,
                            checkbox: None,
                            sdt_edge: Some(*open),
                            sdt_blocked: false,
                            no_break_hyphen: false,
                            field: false,
                        });
                }
                // DOCX-NEW causa 3a (law L-PTAB): the positional
                // tab is a chunk of its own - it closes no line
                // (unlike a break) and renders nothing; the part
                // composition reads it to place the next segment.
                RunContent::PositionalTab(spec) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .chunks
                        .push(Chunk {
                            run,
                            text: String::new(),
                            tab: false,
                            ptab: Some(*spec),
                            mirror: false,
                            note: None,
                            image: None,
                            image_slot: None,
                            sym: None,
                            checkbox: None,
                            sdt_edge: None,
                            sdt_blocked: false,
                            no_break_hyphen: false,
                            field: false,
                        });
                }
                // DOCX-NEW causa 8 (law L-SYM): the symbol character
                // is a text chunk of its own - one codepoint shaped
                // in the declared family (the override travels on
                // the chunk, the run's own props still size it). A
                // codepoint that is not a Unicode scalar renders
                // nothing (the parse kept the honest reason).
                RunContent::Symbol { family, codepoint } => {
                    if let Some(character) = char::from_u32(*codepoint) {
                        out.last_mut()
                            .expect("the first segment opens the list")
                            .chunks
                            .push(Chunk {
                                run,
                                text: character.to_string(),
                                tab: false,
                                ptab: None,
                                sym: Some(family.clone()),
                                mirror: false,
                                note: None,
                                image: None,
                                image_slot: None,
                                checkbox: None,
                                sdt_edge: None,
                                sdt_blocked: false,
                                no_break_hyphen: false,
                                field: false,
                            });
                    }
                }
                // G3 (law L-FORMCHECK): the checkbox field's atom -
                // the chunk carries the checked state on the run that
                // closed the field (the control-font owner, sonda 3);
                // the text stays empty, `Walk::runs` shapes the
                // synthetic NBSP with the overridden advance.
                RunContent::CheckBox(checkbox) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .chunks
                        .push(Chunk {
                            run,
                            text: String::new(),
                            tab: false,
                            ptab: None,
                            sym: None,
                            mirror: false,
                            note: None,
                            image: None,
                            image_slot: None,
                            checkbox: Some(checkbox.checked),
                            sdt_edge: None,
                            sdt_blocked: false,
                            no_break_hyphen: false,
                            field: false,
                        });
                }
                // L-COLW: an explicit column break ends the column - the
                // unit it closes carries the flag onto its last line, the
                // layout opens the next column at its top (no mirror space:
                // the break is structure, not text).
                // L-BRCELL-COL: inside a table cell the column break
                // is no structure at all (the cell has no columns):
                // it adds no line, measured on L5-189 against LO.
                RunContent::Break(WordBreak::Column) if in_cell => {}
                RunContent::Break(WordBreak::Column) => {
                    out.last_mut()
                        .expect("the first segment opens the list")
                        .column_break_after = true;
                    out.push(Segment::new(false));
                    out.last_mut().expect("just pushed").after_line_break = true;
                }
                RunContent::Hyperlink(hyperlink) => {
                    for nested in &hyperlink.runs {
                        walk(nested, out, values, notes, tabs_flow, in_cell);
                    }
                }
                // T20b (law L6): with the page's field values, the
                // placeholder becomes the resolved text chunk of
                // the run that carries it; without values (the body
                // walk) the field renders nothing, as ever.
                RunContent::Field(field) => {
                    let body_value = if values.is_none() {
                        let token = field.instruction.split_whitespace().next();
                        token
                            .filter(|token| token.eq_ignore_ascii_case("filename"))
                            .and_then(|_| source_file_name())
                    } else {
                        None
                    };
                    let resolved = values
                        .and_then(|values| values.resolve(&field.instruction))
                        .or(body_value);
                    if let Some(text) = resolved {
                        out.last_mut()
                            .expect("the first segment opens the list")
                            .chunks
                            .push(Chunk {
                                run,
                                text,
                                tab: false,
                                mirror: false,
                                note: None,
                                image: None,
                                image_slot: None,
                                sym: None,
                                ptab: None,
                                checkbox: None,
                                sdt_edge: None,
                                sdt_blocked: false,
                                no_break_hyphen: false,
                                field: true,
                            });
                    }
                }
                // T21b (law L6): a reference that resolves to a real
                // note becomes its sequence number, a chunk of the
                // reference run - the run's own props shape it (the
                // campaign superscript). A dangling reference, and
                // every reference outside the body walk (the parts
                // and the notes themselves), renders nothing: the
                // honest reasons own those.
                RunContent::FootnoteRef(id) => {
                    if let Some(number) = notes.and_then(|notes| notes.footnote.get(&id.0)) {
                        out.last_mut()
                            .expect("the first segment opens the list")
                            .chunks
                            .push(Chunk {
                                run,
                                text: number.text.clone(),
                                tab: false,
                                note: Some(NoteMark::Footnote(number.flow)),
                                mirror: false,
                                image: None,
                                image_slot: None,
                                sym: None,
                                ptab: None,
                                checkbox: None,
                                sdt_edge: None,
                                sdt_blocked: false,
                                no_break_hyphen: false,
                                field: false,
                            });
                    }
                }
                RunContent::EndnoteRef(id) => {
                    if let Some(number) = notes.and_then(|notes| notes.endnote.get(&id.0)) {
                        out.last_mut()
                            .expect("the first segment opens the list")
                            .chunks
                            .push(Chunk {
                                run,
                                text: number.text.clone(),
                                tab: false,
                                note: Some(NoteMark::Endnote),
                                mirror: false,
                                image: None,
                                image_slot: None,
                                sym: None,
                                ptab: None,
                                checkbox: None,
                                sdt_edge: None,
                                sdt_blocked: false,
                                no_break_hyphen: false,
                                field: false,
                            });
                    }
                }
                // T19: the image always composes its own line. An
                // empty unit in progress becomes the image unit;
                // a unit with content closes first. The unit the
                // image opens stays empty - the walk skips it when
                // it never receives content (no pilcrow after the
                // image line). T30e: a paragraph that takes the tab
                // path keeps the image in its chunks instead (the
                // letter's signature shape) - the tab machinery
                // places it at the stop. G3 (lotto 30, law
                // HF-FOOTER-IMG companion): a unit whose only
                // chunks are sdt-edge markers counts as empty -
                // the flow-transparent shell edge must not strand
                // alone before the image unit (the L5-202 banner
                // carrier: the marker composed a PHANTOM LINE above
                // the field text, one line taller than LO's stack).
                RunContent::Image(image) => {
                    if tabs_flow && !matches!(image.wrap, WrapKind::Floating(_)) {
                        out.last_mut()
                            .expect("the first segment opens the list")
                            .chunks
                            .push(Chunk {
                                run,
                                text: String::new(),
                                tab: false,
                                note: None,
                                image: Some(image.clone()),
                                mirror: false,
                                image_slot: None,
                                sym: None,
                                ptab: None,
                                checkbox: None,
                                sdt_edge: None,
                                sdt_blocked: false,
                                no_break_hyphen: false,
                                field: false,
                            });
                        continue;
                    }
                    let current = out.last_mut().expect("the first segment opens the list");
                    let flow_empty = current.chunks.is_empty()
                        || current.chunks.iter().all(|chunk| chunk.sdt_edge.is_some());
                    if flow_empty && current.image.is_none() {
                        current.image = Some(image.clone());
                    } else {
                        out.push(Segment {
                            chunks: Vec::new(),
                            closes_page: false,
                            after_page_break: false,
                            after_line_break: false,
                            image: Some(image.clone()),
                            math: None,
                            column_break_after: false,
                            break_run: None,
                        });
                    }
                    out.push(Segment::new(false));
                }
                // T27b (R-16 Q2): the math zone composes its own
                // line, exactly like an image - the unit carrying it
                // holds no chunks and the unit after it collects any
                // text that follows the zone.
                RunContent::Math(zone) => {
                    let current = out.last_mut().expect("the first segment opens the list");
                    if current.chunks.is_empty()
                        && current.image.is_none()
                        && current.math.is_none()
                    {
                        current.math = Some(zone.clone());
                    } else {
                        out.push(Segment {
                            chunks: Vec::new(),
                            closes_page: false,
                            after_page_break: false,
                            after_line_break: false,
                            image: None,
                            math: Some(zone.clone()),
                            column_break_after: false,
                            break_run: None,
                        });
                    }
                    out.push(Segment::new(false));
                }
                RunContent::Textbox(textbox) => {
                    // Create an image reference for the textbox with WrapKind::Textbox
                    let image_ref = docx_model::ImageRef {
                        part: String::new(), // No image part for textbox
                        dimensions: docx_model::Dimensions::default(),
                        wrap: docx_model::WrapKind::Textbox(textbox.clone()),
                        // T31q-A2: unused for the textbox (no inline
                        // placement); the fields carry the default.
                        dist_left: mantoconvert_units::Emu::new(114_300),
                        dist_right: mantoconvert_units::Emu::new(114_300),
                        src_rect: None,
                        group_member: false,
                    };
                    let current = out.last_mut().expect("the first segment opens the list");
                    if current.chunks.is_empty() && current.image.is_none() {
                        current.image = Some(image_ref);
                    } else {
                        out.push(Segment {
                            chunks: Vec::new(),
                            closes_page: false,
                            after_page_break: false,
                            after_line_break: false,
                            image: Some(image_ref),
                            math: None,
                            column_break_after: false,
                            break_run: None,
                        });
                    }
                    out.push(Segment::new(false));
                }
                _ => {}
            }
        }
    }
    let mut out = vec![Segment::new(false)];
    for run in &paragraph.runs {
        walk(run, &mut out, values, notes, tabs_flow, in_cell);
    }
    // G3 (law L-SDT-ROOM): the blocked-blank flags are computed on
    // the WHOLE segment chunk list, before any consumer splits it
    // (the tab machinery's pre/posts) - the forward scan must see
    // past the split points.
    for segment in &mut out {
        mark_sdt_blocked(&mut segment.chunks);
        // L-RUNMERGE: here, before any consumer counts the chunks (the
        // note references are found by their index).
        merge_equal_runs(&mut segment.chunks);
    }
    out
}

/// G3 (law L-SDT-ROOM, `TMP\g3\sdtroom\`): mark the whitespace-only
/// chunks an sdt boundary BLOCKS. A blank is blocked when it sits
/// inside a `w:sdt` (its cumulative edge depth is positive) or when
/// an edge lies between it and the next non-blank chunk of the
/// segment - the measured LibreOffice geometry: the blank-portion
/// merge looks forward, an edge between the blank and the next
/// non-blank run kills it (probe 1 S1/B2/B10), a plain text run
/// first keeps it (probe 2 C1), the paragraph end without an edge
/// keeps it (probe 1 sdtsingle), and an edge with nothing but
/// blanks after it still blocks (probe 2 G1/H1).
fn mark_sdt_blocked(chunks: &mut [Chunk<'_>]) {
    // The cumulative sdt depth at each chunk (markers included up to
    // and including their own position: a blank right after an
    // opening tag is inside).
    let mut depth = 0i32;
    let mut depths = vec![0i32; chunks.len()];
    for (index, chunk) in chunks.iter().enumerate() {
        if let Some(open) = chunk.sdt_edge {
            depth += i32::from(open) * 2 - 1;
        }
        depths[index] = depth;
    }
    let blank = |chunk: &Chunk<'_>| {
        chunk.note.is_none()
            && chunk.image.is_none()
            && chunk.checkbox.is_none()
            && chunk.sym.is_none()
            && (chunk.tab || chunk.ptab.is_some() || chunk.text.bytes().all(|byte| byte == b' '))
    };
    for index in 0..chunks.len() {
        if chunks[index].sdt_edge.is_some() || !blank(&chunks[index]) {
            continue;
        }
        let mut blocked = depths[index] > 0;
        if !blocked {
            for chunk in &chunks[index + 1..] {
                if chunk.sdt_edge.is_some() {
                    blocked = true;
                    break;
                }
                if !blank(chunk) {
                    break;
                }
            }
        }
        chunks[index].sdt_blocked = blocked;
    }
}

/// The space-mirror normalization (T18c): a tab the law does not
/// honor - no right stop in the paragraph, the cell path, a tab at
/// line start - keeps the T10 behavior of one space shaped with the
/// tab run's face.
fn mirror_tabs<'a>(chunks: &[Chunk<'a>]) -> Vec<Chunk<'a>> {
    chunks
        .iter()
        .map(|chunk| {
            if chunk.tab {
                Chunk {
                    run: chunk.run,
                    text: " ".to_string(),
                    tab: false,
                    ptab: None,
                    note: None,
                    image: None,
                    image_slot: None,
                    sym: None,
                    mirror: true,
                    checkbox: None,
                    sdt_edge: None,
                    // L-SDT-ROOM: the mirrored space of a BLOCKED tab
                    // counts the tab run's metrics like the golden's
                    // tab portion does (probe 1 S4).
                    sdt_blocked: chunk.sdt_blocked,
                    no_break_hyphen: false,
                    field: false,
                }
            } else {
                chunk.clone()
            }
        })
        .collect()
}

/// The anchor position of a WPS textbox (N2-5 stage B, law
/// L-WPS3): the `TextboxPosition` re-expressed in the image
/// anchor vocabulary - the wrap machine (`wrap_region_of`, the
/// N2-1 laws L-W1..L-W6) consumes the same axes. The extent
/// returns to EMU (twips * 635); the `Text` origin is the image
/// `Paragraph` one (the VML textboxes never carry a wrap, so the
/// adapter only ever serves the DrawingML shapes).
fn anchor_position_of_textbox(
    position: &docx_model::TextboxPosition,
) -> docx_model::AnchorPosition {
    let origin = |relative: docx_model::TextboxRelative| match relative {
        docx_model::TextboxRelative::Text | docx_model::TextboxRelative::Line => {
            RelativeFrom::Paragraph
        }
        docx_model::TextboxRelative::Margin => RelativeFrom::Margin,
        docx_model::TextboxRelative::Page => RelativeFrom::Page,
    };
    let axis = |offset: i32, align: &Option<String>| match align {
        Some(keyword) => PosOrAlign::Align(keyword.clone()),
        None => PosOrAlign::Offset(offset),
    };
    let widened = |dist: mantoconvert_units::Emu, side: usize| {
        mantoconvert_units::Emu::new(
            dist.get()
                .saturating_add(position.effect_extent[side].get()),
        )
    };
    docx_model::AnchorPosition {
        horizontal: docx_model::AnchorAxis {
            relative_from: origin(position.h_relative),
            pos_or_align: axis(position.left_tw, &position.h_align),
        },
        vertical: docx_model::AnchorAxis {
            relative_from: origin(position.v_relative),
            pos_or_align: axis(position.top_tw, &position.v_align),
        },
        extent_cx: position.width_tw as i64 * 635,
        extent_cy: position.height_tw as i64 * 635,
        behind_doc: false,
        allow_overlap: true,
        wrap: position.wrap.clone(),
        // L-BOXEFFECT (R-29): the effect extent widens the distances.
        dist_top: widened(position.dist_top, 1),
        dist_bottom: widened(position.dist_bottom, 3),
        dist_left: widened(position.dist_left, 0),
        dist_right: widened(position.dist_right, 2),
        // A textbox carries no image crop.
        src_rect: None,
    }
}

/// Law L-IMGSTRUT (R-43): what a short image leaves empty below itself on
/// a line at least as tall as the paragraph style's.
fn image_strut_pt(height_tw: i32, strut_tw: i32) -> f64 {
    f64::from((strut_tw - height_tw).max(0)) / 20.0
}

/// The line holds an image that stands in the text.
fn carries_inline_image(line: &ComposedLine) -> bool {
    !line.images.is_empty()
}

/// Settle the lines of one paragraph that hold inline images, once all of
/// them are known (law L-IMGNEXT, R-43): a multiple stands above every line but
/// the first, the least height reads the whole line with its images, and
/// below the single the line shrinks as a whole when it opens the paragraph,
/// by the share of the style's line after that.
fn settle_image_lines(
    lines: &mut [LineFlow],
    placed: &[ComposedLine],
    spacing: Option<LineSpacing>,
    strut_tw: i32,
) {
    let holds_text = |line: &ComposedLine| line.glyphs.iter().any(|glyph| !glyph.stretchable);
    let count = lines.len().min(placed.len());
    for index in 0..count {
        if !carries_inline_image(&placed[index]) {
            continue;
        }
        let bare = lines[index].image_height_tw.is_some() && !holds_text(&placed[index]);
        let metrics = &mut lines[index].metrics;
        let box_tw = round_twips(metrics.ascent_pt + metrics.descent_pt);
        match spacing {
            Some(LineSpacing::Multiple(ratio)) if ratio > 1.0 => {
                if bare && count > 1 {
                    let excess_pt = f64::from(ratio - 1.0) * f64::from(strut_tw) / 20.0;
                    metrics.descent_pt = (metrics.descent_pt - excess_pt).max(0.0);
                    metrics.single_tw = if index == 0 { 0 } else { strut_tw };
                }
            }
            Some(LineSpacing::Multiple(ratio)) if ratio > 0.0 && ratio < 1.0 => {
                let ratio = f64::from(ratio);
                let strut = f64::from(strut_tw);
                let image_tw = f64::from(lines[index].image_height_tw.unwrap_or(box_tw));
                let single = if bare && image_tw < strut {
                    image_tw.max(ratio * strut)
                } else if index == 0 {
                    f64::from(box_tw)
                } else {
                    (f64::from(box_tw) - (1.0 - ratio) * strut) / ratio
                };
                lines[index].metrics.single_tw = single.round() as i32;
            }
            Some(LineSpacing::AtLeast(_)) => metrics.single_tw = box_tw,
            _ => {}
        }
    }
}

/// The composed lines of one segment.
type SegmentLines = Vec<(LineFlow, ComposedLine)>;

/// Whether the text of a segment ends the paragraph or stands before a line
/// break (L-NBSPGLUE): its blank tail keeps lines of its own there. An image
/// or a formula after the text keeps the flow open.
fn ends_flow(segments: &[Segment<'_>], number: usize) -> bool {
    let segment = &segments[number];
    let closed = match segments.get(number + 1) {
        Some(next) => next.after_line_break,
        None => true,
    };
    closed && !segment.chunks.is_empty() && segment.image.is_none() && segment.math.is_none()
}

/// The lines of a text that continues `line`, whether the first one fits the
/// `remaining_pt` of its room, and whether it does so through the budget of
/// the justified compression (L-COMPR-LAST, L-DIAG-166): the spaces of the
/// line count together with those of the text. Past the budget the text
/// breaks again against the natural room.
fn compose_beside(
    walk: &Walk<'_>,
    chunks: &[Chunk],
    line: &ComposedLine,
    remaining_pt: f64,
    compression: f64,
    table: &mut FontTable,
    seg_final: bool,
) -> Result<(SegmentLines, bool, bool), EngineError> {
    let stretchable_pt = crate::align::stretchable_advance_sum_pt;
    let room = |width_pt: f64| FirstLineBox {
        left_tw: walk.box_left_tw,
        width_tw: round_twips(width_pt),
        width_pt,
    };
    let effective_pt = remaining_pt + compression * stretchable_pt(line);
    let mut lines = compose_segment(walk, chunks, 0, Some(&room(effective_pt)), table, seg_final)?;
    let within = |lines: &[(LineFlow, ComposedLine)], limit: &dyn Fn(&ComposedLine) -> f64| {
        lines.first().is_some_and(|(_, placed)| {
            !placed.glyphs.is_empty() && placed.width_pt <= limit(placed) + 1e-9
        })
    };
    let squeezed = compression > 0.0
        && within(&lines, &|placed| {
            effective_pt + compression * stretchable_pt(placed)
        });
    if compression > 0.0 && !squeezed && lines.len() > 1 {
        lines = compose_segment(walk, chunks, 0, Some(&room(remaining_pt)), table, seg_final)?;
    }
    let fits = squeezed || within(&lines, &|_| remaining_pt);
    Ok((lines, fits, squeezed))
}

/// Give every image of a line of images its place in the row (law
/// L-IMGFLOW, R-30), so that the alignment moves it with the line.
fn stand_in_row(line: &mut ComposedLine) {
    let padded = !matches!(line.alignment, Alignment::Left | Alignment::Justify);
    let mut pen_tw = 0;
    for image in &mut line.images {
        if image.x_offset_tw.is_none() {
            let dist_tw = if padded { image.dist_left_tw } else { 0 };
            image.x_offset_tw = Some(pen_tw + dist_tw);
            image.in_row = Some(0);
        }
        pen_tw += image.dist_left_tw + image.width_tw + image.dist_right_tw;
    }
}

/// Take the side distances off the image of a line that text may join: they
/// take no room there (law L-IMGDIST, R-30).
fn drop_image_distances(line: &mut ComposedLine) {
    for image in &mut line.images {
        if image.x_offset_tw.is_none() {
            let sides_tw = image.dist_left_tw + image.dist_right_tw;
            line.width_pt -= f64::from(sides_tw) / 20.0;
            image.dist_left_tw = 0;
            image.dist_right_tw = 0;
        }
    }
}

/// Append the text of `add` to a line that ends with a zone, or with an
/// image when `from_image`; the caller merges the metrics.
fn join_text(
    flow: &mut LineFlow,
    line: &mut ComposedLine,
    add: ComposedLine,
    box_width_tw: i32,
    compressed: bool,
    from_image: bool,
) {
    let fill_pt = line.width_pt;
    let run_base = line.runs.len();
    let glyph_base = line.glyphs.len();
    line.runs.extend(add.runs);
    for mut glyph in add.glyphs {
        glyph.run += run_base;
        line.glyphs.push(glyph);
    }
    for mut span in add.actual {
        span.start += glyph_base;
        span.end += glyph_base;
        line.actual.push(span);
    }
    for mut used in add.uses {
        used.index += glyph_base;
        line.uses.push(used);
    }
    // G3 (law L-FORMCHECK): the merged line keeps the checkbox marks, on
    // the glyphs of the receiving line.
    for mut mark in add.checkboxes {
        mark.glyph_index += glyph_base;
        line.checkboxes.push(mark);
    }
    line.width_pt += add.width_pt;
    if compressed && line.width_pt > f64::from(box_width_tw) / 20.0 + 1e-9 {
        line.compressed = true;
    }
    if from_image {
        // L-IMGLINE: the text starts at the edge of the image.
        stand_in_row(line);
        line.anchors.push(LineAnchor {
            glyph_index: glyph_base,
            x_offset_tw: round_twips(fill_pt),
        });
        // L-IMGSTRUT (R-43): no room is left below the image.
        if flow.image_height_tw.is_some() {
            flow.metrics.descent_pt = 0.0;
            flow.metrics.single_tw = 0;
        }
    }
    line.last_line = add.last_line;
}

/// Whether the images of a run are all inline ones, which stand at the tab
/// stops of a part (law L-HFTABIMG, R-30); a positional tab has its own path.
fn images_follow_the_tabs(run: &Run) -> bool {
    run.content.iter().all(|content| match content {
        RunContent::Image(image) => matches!(image.wrap, WrapKind::Inline) && !image.group_member,
        RunContent::PositionalTab(_) => false,
        RunContent::Hyperlink(link) => link.runs.iter().all(images_follow_the_tabs),
        _ => true,
    })
}

/// The stops of a part paragraph, from the left margin.
struct PartStops<'a> {
    declared: &'a [TabStop],
    grid_tw: i32,
    box_left_tw: i32,
    /// Whether a tab with no room left goes on below (mode 15).
    wraps: bool,
}

impl PartStops<'_> {
    /// The first stop after `pen_tw`, both from the left of the box.
    fn after(&self, pen_tw: i32) -> (i32, TabAlignment) {
        let pen_tw = pen_tw + self.box_left_tw;
        let served = |stop: &&TabStop| {
            use TabAlignment::{Center, Left, Right};
            stop.position.get() > pen_tw && matches!(stop.alignment, Left | Center | Right)
        };
        let next = self.declared.iter().filter(served);
        let (stop_tw, alignment) = next
            .map(|stop| (stop.position.get(), stop.alignment))
            .min_by_key(|(stop_tw, _)| *stop_tw)
            .unwrap_or((
                (pen_tw.max(0) / self.grid_tw + 1) * self.grid_tw,
                TabAlignment::Left,
            ));
        (stop_tw - self.box_left_tw, alignment)
    }
}

/// The lines of a part paragraph with images and tabs (law L-HFTABIMG,
/// R-30): between two tabs texts and images make one block, which stands at
/// its stop like a word. No line when the paragraph has another shape, or a
/// block does not fit its line.
fn part_tab_images(
    walk: &Walk<'_>,
    segments: &[Segment<'_>],
    stops: &PartStops<'_>,
    spacing: Option<LineSpacing>,
    table: &mut FontTable,
    intern: &mut dyn FnMut(&ImageRef) -> Result<Option<usize>, EngineError>,
) -> Result<SegmentLines, EngineError> {
    let [segment] = segments else {
        return Ok(Vec::new());
    };
    let chunks = &segment.chunks;
    let plain = matches!(walk.alignment, Alignment::Left | Alignment::Justify)
        && segment.math.is_none()
        && chunks.iter().any(|chunk| chunk.image.is_some())
        && chunks.iter().all(|chunk| chunk.note.is_none());
    if !plain {
        return Ok(Vec::new());
    }
    let (mut flow, mut line) = walk.pilcrow(table)?;
    let mut filled = false;
    let mut pen_tw = 0;
    let mut above: SegmentLines = Vec::new();
    for (number, block) in chunks.split(|chunk| chunk.tab).enumerate() {
        // The pieces of the block: an image each, and the texts between them.
        let mut pieces: SegmentLines = Vec::new();
        for piece in block.chunk_by(|a, b| a.image.is_none() && b.image.is_none()) {
            if let Some(image) = &piece[0].image {
                let Some(index) = intern(image)? else {
                    return Ok(Vec::new());
                };
                pieces.push(walk.image_line(
                    index,
                    emu_to_twips(image.dimensions.width.get()),
                    emu_to_twips(image.dimensions.height.get()),
                    0,
                    0,
                    image.src_rect,
                    spacing,
                    None,
                    table,
                )?);
            } else {
                let mut text = compose_segment(walk, piece, 1, None, table, false)?;
                if text.len() != 1 {
                    return Ok(Vec::new());
                }
                pieces.append(&mut text);
            }
        }
        let width_tw: i32 = pieces
            .iter()
            .map(|(_, piece)| round_twips(piece.width_pt))
            .sum();
        // A right stop may stand past the margin.
        let mut end_tw = walk.box_width_tw;
        if number > 0 {
            let (mut stop_tw, mut alignment) = stops.after(pen_tw);
            let past = stop_tw > walk.box_width_tw && alignment == TabAlignment::Left;
            if past && stops.wraps {
                line.width_pt = f64::from(pen_tw) / 20.0;
                line.last_line = false;
                let below = walk.pilcrow(table)?;
                above.push((
                    std::mem::replace(&mut flow, below.0),
                    std::mem::replace(&mut line, below.1),
                ));
                filled = false;
                pen_tw = 0;
                (stop_tw, alignment) = stops.after(pen_tw);
            }
            let start_tw = match alignment {
                TabAlignment::Center => stop_tw - width_tw / 2,
                TabAlignment::Right => stop_tw - width_tw,
                _ => stop_tw,
            };
            if alignment == TabAlignment::Right {
                end_tw = end_tw.max(stop_tw);
            } else if past && !stops.wraps {
                end_tw = i32::MAX;
            }
            pen_tw = start_tw.max(pen_tw);
        }
        if pen_tw + width_tw > end_tw {
            return Ok(Vec::new());
        }
        for (add_flow, mut add) in pieces {
            let add_tw = round_twips(add.width_pt);
            if let Some(mut image) = add.images.pop() {
                image.x_offset_tw = Some(pen_tw);
                line.images.push(image);
                if !filled {
                    flow = add_flow;
                } else if flow.image_height_tw.is_none() {
                    let ascent_pt = add_flow.metrics.ascent_pt;
                    flow.metrics.ascent_pt = flow.metrics.ascent_pt.max(ascent_pt);
                } else {
                    flow.metrics = merge_metrics(flow.metrics, add_flow.metrics);
                    flow.image_height_tw = flow.image_height_tw.max(add_flow.image_height_tw);
                }
            } else {
                line.anchors.push(LineAnchor {
                    glyph_index: line.glyphs.len(),
                    x_offset_tw: pen_tw,
                });
                if flow.image_height_tw.is_some() {
                    flow.metrics.descent_pt = 0.0;
                    flow.metrics.single_tw = 0;
                }
                flow.metrics = if filled {
                    merge_metrics(flow.metrics, add_flow.metrics)
                } else {
                    add_flow.metrics
                };
                let box_tw = walk.box_width_tw;
                join_text(&mut flow, &mut line, add, box_tw, false, false);
            }
            filled = true;
            pen_tw += add_tw;
        }
    }
    line.width_pt = f64::from(pen_tw) / 20.0;
    above.push((flow, line));
    let (mut flows, lines): (Vec<_>, Vec<_>) = above.into_iter().unzip();
    settle_image_lines(&mut flows, &lines, spacing, walk.style_single_tw(table)?);
    Ok(flows.into_iter().zip(lines).collect())
}

/// Whether the inline images and the text of a part paragraph share their
/// lines (law L-HFIMGTEXT, R-30). Tabs, notes and anchored objects keep the
/// lines of their own.
fn mixes_images_and_text(segments: &[&Segment<'_>]) -> bool {
    let plain = |chunk: &Chunk<'_>| !chunk.tab && chunk.ptab.is_none() && chunk.note.is_none();
    let inline = |image: &ImageRef| matches!(image.wrap, WrapKind::Inline) && !image.group_member;
    segments.iter().any(|segment| segment.image.is_some())
        && segments.iter().any(|segment| {
            segment
                .chunks
                .iter()
                .any(|chunk| !chunk.text.trim().is_empty())
        })
        && segments.iter().all(|segment| {
            segment.image.as_ref().is_none_or(inline) && segment.chunks.iter().all(plain)
        })
}

/// The lines of such a paragraph, by the laws of the cells (R-30). `intern`
/// gives the picture of an image, `None` when it cannot be drawn.
fn part_image_rows(
    walk: &Walk<'_>,
    segments: &[&Segment<'_>],
    spacing: Option<LineSpacing>,
    glue_final: bool,
    table: &mut FontTable,
    intern: &mut dyn FnMut(&ImageRef) -> Result<Option<usize>, EngineError>,
) -> Result<SegmentLines, EngineError> {
    let mut flows: Vec<LineFlow> = Vec::new();
    let mut lines: Vec<ComposedLine> = Vec::new();
    let mut after_text: Option<(usize, i32)> = None;
    let mut after_image: Option<(usize, i32)> = None;
    let mut blank_tw = 0;
    for (number, segment) in segments.iter().enumerate() {
        if segment.after_line_break || segment.after_page_break {
            after_text = None;
            after_image = None;
        }
        if let Some(image) = &segment.image {
            let Some(index) = intern(image)? else {
                let (flow, line) = walk.pilcrow(table)?;
                flows.push(flow);
                lines.push(line);
                (after_text, after_image) = (None, None);
                continue;
            };
            let (flow, line) = walk.image_line(
                index,
                emu_to_twips(image.dimensions.width.get()),
                emu_to_twips(image.dimensions.height.get()),
                emu_to_twips(image.dist_left.get()),
                emu_to_twips(image.dist_right.get()),
                image.src_rect,
                spacing,
                None,
                table,
            )?;
            let blanks = std::mem::take(&mut blank_tw);
            let joined = if let Some((at, width_tw)) = after_image {
                join_image_row(
                    &mut flows[at],
                    &mut lines[at],
                    &flow,
                    &line,
                    width_tw,
                    blanks,
                )
            } else if let Some((at, width_tw)) = after_text.take() {
                let joined = join_image_after_text(
                    &mut flows[at],
                    &mut lines[at],
                    &flow,
                    &line,
                    width_tw,
                    false,
                );
                after_image = joined.then_some((at, width_tw));
                joined
            } else {
                false
            };
            if !joined {
                after_image = Some((flows.len(), flow.box_width_tw));
                flows.push(flow);
                lines.push(line);
            }
            continue;
        }
        let blank = segment.chunks.is_empty() || segment.is_space_only();
        if blank && !segment.closes_page && number > 0 && segments[number - 1].image.is_some() {
            // L-IMGFLOW: before another image the blanks keep their width.
            let next = segments.get(number + 1);
            if segment.is_space_only() && next.is_some_and(|next| next.image.is_some()) {
                blank_tw = walk.blanks_width_tw(&segment.chunks, table)?;
            }
            continue;
        }
        let last = glue_final && number + 1 == segments.len();
        let mut texts = None;
        if let Some((at, width_tw)) = after_image.take() {
            drop_image_distances(&mut lines[at]);
            let room_pt = (f64::from(width_tw) / 20.0 - lines[at].width_pt).max(0.0);
            let (mut beside, fits, compressed) = compose_beside(
                walk,
                &segment.chunks,
                &lines[at],
                room_pt,
                walk.compression(),
                table,
                last,
            )?;
            if fits {
                let (flow, line) = beside.remove(0);
                join_text(
                    &mut flows[at],
                    &mut lines[at],
                    line,
                    width_tw,
                    compressed,
                    true,
                );
                flows[at].metrics = merge_metrics(flows[at].metrics, flow.metrics);
                texts = Some(beside);
            } else {
                lines[at].last_line = false;
            }
        }
        let texts = match texts {
            Some(texts) => texts,
            None => compose_segment(walk, &segment.chunks, number, None, table, last)?,
        };
        for (flow, line) in texts {
            flows.push(flow);
            lines.push(line);
        }
        after_text = flows
            .last()
            .map(|flow| (flows.len() - 1, flow.box_width_tw));
    }
    settle_image_lines(&mut flows, &lines, spacing, walk.style_single_tw(table)?);
    Ok(flows.into_iter().zip(lines).collect())
}

/// Join the image of `add` to a line of images (law L-IMGROW, R-30), behind
/// `blank_tw` of blanks: `false`, with nothing changed, when the widths do
/// not fit the box. The wrap distances of an inline image take no room in a
/// row.
fn join_image_row(
    line_flow: &mut LineFlow,
    line: &mut ComposedLine,
    add_flow: &LineFlow,
    add: &ComposedLine,
    box_width_tw: i32,
    blank_tw: i32,
) -> bool {
    let sum_tw = |images: &[LineImage]| images.iter().map(|image| image.width_tw).sum::<i32>();
    let in_row = line.images.iter().any(|image| image.in_row.is_some());
    let start_tw = blank_tw
        + if in_row {
            round_twips(line.width_pt)
        } else {
            sum_tw(&line.images)
        };
    let width_tw = start_tw + sum_tw(&add.images);
    if width_tw > box_width_tw {
        return false;
    }
    let bare = |image: &LineImage| LineImage {
        dist_left_tw: 0,
        dist_right_tw: 0,
        ..image.clone()
    };
    line.images = line.images.iter().map(bare).collect();
    if in_row || blank_tw > 0 {
        stand_in_row(line);
        let mut pen_tw = start_tw;
        for image in &add.images {
            line.images.push(LineImage {
                x_offset_tw: Some(pen_tw),
                in_row: Some(line.glyphs.len()),
                ..bare(image)
            });
            pen_tw += image.width_tw;
        }
    } else {
        line.images.extend(add.images.iter().map(bare));
    }
    line.width_pt = f64::from(width_tw) / 20.0;
    if line_flow.image_height_tw.is_none() {
        // The line has the height of its text already.
        let metrics = &mut line_flow.metrics;
        metrics.ascent_pt = metrics.ascent_pt.max(add_flow.metrics.ascent_pt);
        return true;
    }
    // L-IMGSTRUT (R-43): the taller box wins, not the deeper descent.
    let box_pt = |metrics: LineMetrics| metrics.ascent_pt + metrics.descent_pt;
    let height_pt = box_pt(line_flow.metrics).max(box_pt(add_flow.metrics));
    line_flow.metrics = merge_metrics(line_flow.metrics, add_flow.metrics);
    line_flow.metrics.descent_pt = height_pt - line_flow.metrics.ascent_pt;
    line_flow.image_height_tw = line_flow.image_height_tw.max(add_flow.image_height_tw);
    true
}

/// Put the image of `add` after the text of a line, on its baseline (law
/// L-IMGAFTER, R-30): `false`, with nothing changed, when it does not fit
/// the box. Behind nothing but `blanks` the line is as tall as with the
/// image alone.
fn join_image_after_text(
    line_flow: &mut LineFlow,
    line: &mut ComposedLine,
    add_flow: &LineFlow,
    add: &ComposedLine,
    box_width_tw: i32,
    blanks: bool,
) -> bool {
    let [image] = add.images.as_slice() else {
        return false;
    };
    // The blanks after the text are part of its width.
    let start_tw = round_twips(line.width_pt);
    if line.glyphs.is_empty() || !line.math.is_empty() || start_tw + image.width_tw > box_width_tw {
        return false;
    }
    let mut image = image.clone();
    image.x_offset_tw = Some(start_tw);
    image.in_row = Some(line.glyphs.len());
    line.width_pt = f64::from(start_tw + image.width_tw) / 20.0;
    line.images.push(image);
    // The blanks count before the image: the line centres as a whole.
    line.centre_pt = None;
    if blanks {
        line_flow.metrics = add_flow.metrics;
        line_flow.image_height_tw = add_flow.image_height_tw;
        return true;
    }
    let metrics = &mut line_flow.metrics;
    metrics.ascent_pt = metrics.ascent_pt.max(add_flow.metrics.ascent_pt);
    true
}

/// The wider room at the sides of an anchored box for a first line that
/// starts at `first_left_tw` (law L-ANCBOX): the right side applies the
/// indent again. `None` off the measured axes.
fn side_room_tw(
    position: &docx_model::AnchorPosition,
    first_left_tw: i32,
    right_tw: i32,
) -> Option<i32> {
    let PosOrAlign::Offset(left_tw) = position.horizontal.pos_or_align else {
        return None;
    };
    if position.horizontal.relative_from == RelativeFrom::Page {
        return None;
    }
    let beside_left = left_tw - emu_to_twips(position.dist_left.get()) - first_left_tw;
    let box_right_tw =
        left_tw + emu_to_twips(position.extent_cx) + emu_to_twips(position.dist_right.get());
    Some(beside_left.max(right_tw - box_right_tw - first_left_tw))
}

/// Whether nothing but the anchor of `segments[anchor]` is in its paragraph.
fn empty_host(segments: &[Segment<'_>], anchor: usize) -> bool {
    segments
        .iter()
        .enumerate()
        .all(|(number, segment)| number == anchor || segment.is_empty())
}

/// Whether the paragraph of an anchor goes below it for want of room at its
/// sides (law L-ANCBOX, R-29).
fn lacks_side_room(
    position: &docx_model::AnchorPosition,
    region: &WrapBands,
    walk: &Walk<'_>,
    first_box: Option<&FirstLineBox>,
    empty_host: bool,
) -> bool {
    let right_tw = walk.box_left_tw + walk.box_width_tw;
    let first_left_tw = first_box.map_or(walk.box_left_tw, |first| first.left_tw);
    let room_tw = side_room_tw(position, first_left_tw, right_tw)
        .unwrap_or_else(|| region.side.bounds(walk.box_left_tw, right_tw).1);
    room_tw
        < if empty_host {
            MIN_BOX_LANE_TW
        } else {
            MIN_BOX_TEXT_LANE_TW
        }
}

/// The wrap region of an anchor (N2-1 laws L-W1..L-W3,
/// `TMP\docx-new2\verbale-n2-1.md`; G3 L-IMGWRAP extends the axes,
/// `TMP\g3\diag-wrap\verbale.md` legge 1): the image rect from the
/// position axes - H margin/column (align right at the filo, left
/// at the left edge, center, or an offset from it; one column is
/// the margin frame of the walk box, a multi-column section
/// approximates to the current column - declared), H page counts
/// the offset from the page's LEFT EDGE (the L5-210 golden: the
/// textbox pen at 349.95 = posH 349.85 + inset, not text_left +
/// 349.85), V paragraph/margin/page - the paragraph offset is
/// verbatim, the margin origin is the text area top (which the
/// page-top assumption maps to the anchor paragraph's first line
/// top - the L2-019 golden: the DWP logo band [-200, 1800] flow
/// narrows the title at img right + distR), the page origin is
/// the page top edge (flow = offset - text_top, the L5-210
/// golden) - inflated by the four `wp:anchor` distances, and the
/// narrowed thread on the side the image sits (the side with less
/// room). Flow coordinates are twips from the anchor paragraph's
/// first line top. `None` = an axis outside the measured law, the
/// honest reason stays.
#[allow(clippy::too_many_arguments)]
fn wrap_region_of(
    position: &docx_model::AnchorPosition,
    // L-PAGEWRAP: where the first line stands below the top of the text.
    above_tw: i32,
    rule: LineRule,
    box_left_tw: i32,
    box_width_tw: i32,
    text_top_tw: i32,
    text_left_tw: i32,
    column_width_tw: i32,
) -> Option<WrapBands> {
    // N2-6: only the tight wrap interpolates the frontier edge (L-W-TSTRAD).
    let tight = matches!(position.wrap, docx_model::AnchorWrap::Tight { .. });
    let PosOrAlign::Offset(v_off) = &position.vertical.pos_or_align else {
        return None;
    };
    let v_off = match position.vertical.relative_from {
        RelativeFrom::Paragraph => *v_off,
        RelativeFrom::Margin => *v_off - above_tw,
        RelativeFrom::Page => *v_off - text_top_tw - above_tw,
        RelativeFrom::Column => return None,
    };
    let img_width_tw = emu_to_twips(position.extent_cx);
    let img_height_tw = emu_to_twips(position.extent_cy);
    let box_right_tw = box_left_tw + box_width_tw;
    let img_x0 = match (
        &position.horizontal.relative_from,
        &position.horizontal.pos_or_align,
    ) {
        // L-IMGWRAP: a page-relative H offset counts from the
        // page's left edge (the L5-210 golden: the textbox pen at
        // 349.95 = posH 349.85 + inset, not text_left + 349.85) -
        // translated into the walk's column-relative coordinates
        // by the section's text left (a multi-column section
        // approximates to the first column - declared, the
        // single-column reading of the whole band driver).
        (RelativeFrom::Page, PosOrAlign::Offset(h_off)) => *h_off - text_left_tw,
        (axis, pos_or_align) => match pos_or_align {
            // An alignment on the margins ignores the indents, one on the
            // column does not (`sonda194.py`).
            PosOrAlign::Align(keyword) => {
                let (left_tw, right_tw) = if *axis == RelativeFrom::Margin {
                    (0, column_width_tw)
                } else {
                    (box_left_tw, box_right_tw)
                };
                match keyword.as_str() {
                    "left" => left_tw,
                    "right" => right_tw - img_width_tw,
                    "center" => left_tw + (right_tw - left_tw - img_width_tw) / 2,
                    _ => return None,
                }
            }
            // L-ANCBOX (R-29): from the column, not from the indent.
            PosOrAlign::Offset(h_off) => *h_off,
        },
    };
    let img_x1 = img_x0 + img_width_tw;
    let dist_l = emu_to_twips(position.dist_left.get());
    let dist_r = emu_to_twips(position.dist_right.get());
    let dist_t = emu_to_twips(position.dist_top.get());
    let dist_b = emu_to_twips(position.dist_bottom.get());
    // L-W4: the side with more room hosts the text; the boundary
    // is the image edge inflated by its own distance.
    let room_left = img_x0 - dist_l - box_left_tw;
    let room_right = box_right_tw - (img_x1 + dist_r);
    let side = if room_left >= room_right {
        Side {
            start_tw: 0,
            end_tw: Some(img_x0 - dist_l),
            indented: true,
        }
    } else {
        Side {
            start_tw: img_x1 + dist_r,
            end_tw: None,
            indented: true,
        }
    };
    // N2-6 (law L-W-TSTRAD): only a TIGHT wrap interpolates the
    // band edge at the distB frontier - the one line whose box
    // top falls inside the zone below the image breaks at the
    // relaxed edge; a SQUARE wrap stays binary (the bisect A on
    // the campaign document). A degenerate frontier (distB 0)
    // never opens.
    let tight_frontier = if tight && dist_b > 0 {
        let (img_edge_tw, dist_tw, text_right) = if room_left >= room_right {
            (img_x0, dist_l, false)
        } else {
            (img_x1, dist_r, true)
        };
        Some(TightFrontier {
            img_edge_tw,
            dist_tw,
            img_bottom_tw: v_off + img_height_tw,
            dist_b_tw: dist_b,
            text_right,
        })
    } else {
        None
    };
    Some(WrapBands {
        side,
        zone: Some(Zone {
            left_tw: img_x0,
            right_tw: img_x1,
            dist_left_tw: dist_l,
            dist_right_tw: dist_r,
        }),
        region_top_tw: v_off - dist_t,
        region_bottom_tw: v_off + img_height_tw + dist_b,
        tight_frontier,
        last: None,
        baseline: None,
        new_paragraph: true,
        prev_after_tw: 0,
        prev_border_tw: 0,
        curr_before_tw: 0,
        prev_style: None,
        anchor: None,
        closes_in: None,
        curr_rule: rule,
        below: Some(if tight { Below::Steps } else { Below::Bottom }),
        drop_tw: 0,
    })
}

/// A row's height with its `w:trHeight` applied.
fn declared_row_height(row: &ComposedTableRow) -> i32 {
    match &row.tr_height {
        Some(declared) => {
            let height_tw = row.border_top_tw + declared.val.get();
            match declared.rule {
                docx_model::HeightRule::Exact => height_tw,
                docx_model::HeightRule::AtLeast => row.height_tw.max(height_tw),
                docx_model::HeightRule::Auto => row.height_tw,
            }
        }
        None => row.height_tw,
    }
}

/// The clearance below a floating table (law L-FLOATEXIT).
fn bottom_gap_tw(props: &docx_model::FloatingTableProps) -> i32 {
    props.bottom_from_text.map_or(0, |gap| gap.get().max(0))
}

/// Whether `w:tblpXSpec` places a floating table, not `w:tblpX`.
fn names_its_place(props: &docx_model::FloatingTableProps) -> bool {
    props.tblp_x_spec_center || props.tblp_x_spec_side.is_some()
}

/// The left border of a floating table that names its place, from the text
/// column: the centre (L-TBLPXSPEC) or a side, off by the clearance from
/// the text there (L-FLOATSIDE).
fn named_left_tw(
    props: &docx_model::FloatingTableProps,
    column_tw: i32,
    grid_tw: i32,
) -> Option<i32> {
    let gap = |gap: Option<Twips>| gap.map_or(0, |gap| gap.get());
    match props.tblp_x_spec_side {
        Some(docx_model::FloatSide::Left) => Some(gap(props.left_from_text)),
        Some(docx_model::FloatSide::Right) => {
            Some(column_tw - grid_tw - gap(props.right_from_text))
        }
        None => (props.tblp_x_spec_center).then_some((column_tw - grid_tw) / 2),
    }
}

/// Whether a floating table stands outside the text column with its
/// clearance (law L-FLOATCLEAR). The column starts `column_left_tw` after
/// the page edge.
fn clears_column(
    table: &ComposedTable,
    props: &docx_model::FloatingTableProps,
    column_tw: i32,
    column_left_tw: i32,
) -> bool {
    if names_its_place(props) {
        return false;
    }
    let Some(x_tw) = props.tblp_x.map(|x| x.get()) else {
        return false;
    };
    let origin_tw = match props.horz_anchor {
        docx_model::HorzAnchor::Page => column_left_tw,
        _ => 0,
    };
    let left_tw = x_tw + table.left_offset_tw - origin_tw;
    let right_tw = left_tw + table.grid.iter().map(|column| column.get()).sum::<i32>();
    let left_gap_tw = props.left_from_text.map_or(0, |gap| gap.get());
    let right_gap_tw = props.right_from_text.map_or(0, |gap| gap.get());
    left_tw - left_gap_tw >= column_tw || right_tw + right_gap_tw <= 0
}

/// Whether a line fits on either side of a floating table (law
/// L-FLOATBARRIER). Only the column-anchored tables are measured.
fn has_side_room(
    table: &ComposedTable,
    props: &docx_model::FloatingTableProps,
    column_tw: i32,
) -> bool {
    let Some(float) = &table.top_float else {
        return true;
    };
    if float.x_page || float.y_page {
        return true;
    }
    let left_tw = float.x_tw + table.left_offset_tw;
    let right_tw = left_tw + table.grid.iter().map(|column| column.get()).sum::<i32>();
    let left_gap_tw = props.left_from_text.map_or(0, |gap| gap.get());
    let right_gap_tw = props.right_from_text.map_or(0, |gap| gap.get());
    left_tw - left_gap_tw >= MIN_LANE_TW || column_tw - right_tw - right_gap_tw >= MIN_LANE_TW
}

/// The first paragraph of the table's first cell.
fn opening_paragraph(table: &Table) -> Option<&Paragraph> {
    match table.rows.first()?.cells.first()?.content.first()? {
        Block::Paragraph(paragraph) => Some(paragraph),
        _ => None,
    }
}

/// The table a page break precedes: its opening paragraph has no space
/// before (R-40, law L-BREAKTABLE). `None` when it opens on no paragraph.
fn without_opening_space(table: &Table) -> Option<Table> {
    opening_paragraph(table)?;
    let mut table = table.clone();
    if let Some(Block::Paragraph(first)) = table.rows[0].cells[0].content.first_mut() {
        first.props.spacing_before = Some(Twips::new(0));
        first.props.before_autospacing = None;
        first.props.before_declared_directly = true;
    }
    Some(table)
}

/// Whether a body table floats without declaring `w:horzAnchor`.
pub(crate) fn is_column_float(table: &Table) -> bool {
    table
        .props
        .floating
        .as_ref()
        .is_some_and(|props| props.horz_anchor == docx_model::HorzAnchor::AnchorText)
}

/// Whether the table floats at its place in the text.
pub(crate) fn is_text_float(table: &Table) -> bool {
    (table.props.floating.as_ref())
        .is_some_and(|props| props.vert_anchor == docx_model::VertAnchor::Text)
}

/// The room beside a floating table of the body (law L-FLOATBESIDE), as
/// (left, width) in twips from the column's left edge.
struct FloatLanes {
    left: (i32, i32),
    right: (i32, i32),
}

/// Where a paragraph behind a floating table goes.
enum LaneFit {
    /// No line of it meets the table.
    Clear,
    /// Beside the table, in this room.
    Beside { left_tw: i32, width_tw: i32 },
    /// Below the table.
    Below,
}

/// The least room an empty paragraph takes beside a floating table
/// (measured between 297 and 300, whatever the font size).
const MIN_LANE_TW: i32 = 300;

/// How far above the bottom of a tight region a line may land.
const STEP_SLACK_TW: i32 = 4;

/// The least room an empty host of a square text box takes beside it (law
/// L-ANCBOX: 30 serves and 20 does not).
const MIN_BOX_LANE_TW: i32 = 30;

/// The same for a host with a text (law L-ANCBOX): no word fits less.
const MIN_BOX_TEXT_LANE_TW: i32 = 200;

impl FloatLanes {
    /// `None` when neither side of the table has room for a line, or the
    /// table is not of the measured shape.
    ///
    /// L-FLOATPAGEX: a table placed on the page counts from its edge,
    /// `column_left_tw` before the single text column.
    fn of(
        table: &Table,
        column_tw: i32,
        column_left_tw: Option<i32>,
        styles: &Styles,
        legacy_cellmar: bool,
    ) -> Option<Self> {
        let props = table.props.floating.as_ref()?;
        let origin_tw = match props.horz_anchor {
            docx_model::HorzAnchor::Page => column_left_tw.filter(|_| !names_its_place(props))?,
            _ => 0,
        };
        let in_text = is_column_float(table)
            || (is_text_float(table)
                && props.horz_anchor != docx_model::HorzAnchor::AnchorText
                && !props.horz_anchor_absent);
        if !in_text {
            return None;
        }
        let shift_tw = if legacy_cellmar {
            styles.resolve_table(table).cell_margins.left.get()
        } else {
            0
        };
        let grid_tw: i32 = table.grid.iter().map(|column| column.get()).sum();
        let table_left_tw = named_left_tw(props, column_tw, grid_tw)
            .unwrap_or_else(|| props.tblp_x.map_or(0, |x| x.get()) - shift_tw - origin_tw);
        let left_gap_tw = props.left_from_text.map_or(0, |gap| gap.get());
        let right_gap_tw = props.right_from_text.map_or(0, |gap| gap.get());
        let right_tw = table_left_tw + grid_tw + right_gap_tw;
        let lanes = FloatLanes {
            left: (0, table_left_tw - left_gap_tw),
            right: (right_tw, column_tw - right_tw),
        };
        (lanes.left.1.max(lanes.right.1) >= MIN_LANE_TW).then_some(lanes)
    }

    /// The room two floating tables of the same height leave, the first
    /// two lanes of it (law L-FLOATSIDE).
    fn between(&self, other: &Self) -> Option<Self> {
        let mut lanes: Vec<(i32, i32)> = Vec::new();
        for (left_tw, width_tw) in [self.left, self.right] {
            for (other_left_tw, other_width_tw) in [other.left, other.right] {
                let start_tw = left_tw.max(other_left_tw);
                let end_tw = (left_tw + width_tw).min(other_left_tw + other_width_tw);
                if end_tw - start_tw >= MIN_LANE_TW {
                    lanes.push((start_tw, end_tw - start_tw));
                }
            }
        }
        lanes.sort_unstable();
        let left = *lanes.first()?;
        let right = lanes.get(1).copied().unwrap_or((left.0 + left.1, 0));
        Some(FloatLanes { left, right })
    }

    /// The region the table covers, from the first line top of the
    /// paragraph behind it.
    fn region(&self, top_tw: i32, height_tw: i32) -> WrapBands {
        WrapBands {
            side: Side::lane(self.right.0, self.right.1),
            zone: None,
            region_top_tw: top_tw,
            region_bottom_tw: top_tw + height_tw,
            tight_frontier: None,
            last: None,
            baseline: None,
            new_paragraph: true,
            prev_after_tw: 0,
            prev_border_tw: 0,
            curr_before_tw: 0,
            prev_style: None,
            anchor: None,
            closes_in: None,
            curr_rule: LineRule::Auto { line: 240 },
            below: None,
            drop_tw: 0,
        }
    }

    /// Chooses the side of one paragraph: the left one first, when the
    /// words fit in it without a cut. A paragraph with anything but
    /// plain text goes below (not measured).
    fn fit(
        &self,
        walk: &Walk<'_>,
        segments: &[Segment<'_>],
        tabs: bool,
        first_box: Option<&FirstLineBox>,
        bands: &WrapBands,
        table: &mut FontTable,
    ) -> Result<LaneFit, EngineError> {
        let mut cursor = bands.clone();
        let mut meets = false;
        let mut texts = Vec::new();
        for segment in segments {
            let (runs, blocked, no_break, _, _) =
                walk.runs(&mirror_tabs(&segment.chunks), table)?;
            if runs.is_empty() {
                let (flow, _) = walk.pilcrow(table)?;
                let eff = band_effective(&cursor.curr_rule, &flow.metrics);
                meets |= cursor.intersects(cursor.landing(&eff), &eff);
                cursor.land(eff);
                continue;
            }
            let shaped = walk.shape(&runs, &blocked, &no_break)?;
            for line in shaped.break_lines(walk.width_pt) {
                let eff = band_effective(&cursor.curr_rule, &line.metrics);
                meets |= cursor.intersects(cursor.landing(&eff), &eff);
                cursor.land(eff);
            }
            texts.push(shaped);
        }
        if !meets {
            return Ok(LaneFit::Clear);
        }
        let plain = !tabs
            && segments.iter().all(|segment| {
                segment.image.is_none()
                    && segment.math.is_none()
                    && segment
                        .chunks
                        .iter()
                        .all(|chunk| chunk.image_slot.is_none() && chunk.note.is_none())
            });
        if !plain {
            return Ok(LaneFit::Below);
        }
        let first_left_tw = first_box.map_or(walk.box_left_tw, |first| first.left_tw);
        for (lane_left_tw, lane_width_tw) in [self.left, self.right] {
            let left_tw = lane_left_tw.max(walk.box_left_tw);
            let right_tw = (lane_left_tw + lane_width_tw).min(walk.box_left_tw + walk.box_width_tw);
            let width_tw = right_tw - left_tw.max(first_left_tw);
            let fits = width_tw > 0
                && if texts.is_empty() {
                    width_tw >= MIN_LANE_TW
                } else {
                    texts.iter().all(|text| {
                        text.break_lines(f64::from(width_tw) / 20.0)
                            .iter()
                            .all(|line| line.break_kind != shaping::BreakKind::EmergencyCut)
                    })
                };
            if fits {
                return Ok(LaneFit::Beside {
                    left_tw,
                    width_tw: right_tw - left_tw,
                });
            }
        }
        Ok(LaneFit::Below)
    }
}

/// The distB frontier of a TIGHT wrap (N2-6, law L-W-TSTRAD,
/// `TMP\docx-new2\verbale-n2-6.md`, black-box evidence on the
/// sample-files.com image-document and the on-document cy sweep -
/// no LibreOffice source read): the one line whose box top falls
/// inside the zone below the image breaks at the interpolated
/// edge `img_edge + dist * (1 - f)` with
/// `f = (box_top - img_bottom) / distB` - the measured LibreOffice
/// law (the real p3 straddling line at the 238.4 edge, f = 0.49).
/// A SQUARE wrap stays binary (the full edge or none - the bisect
/// A: tight->square turns LibreOffice's 238.4 edge into the full
/// 243.1 and its layout into ours).
#[derive(Debug, Clone, Copy)]
struct TightFrontier {
    /// The image edge facing the narrowed thread: `img_x1` when
    /// the text runs right of the image, `img_x0` otherwise.
    img_edge_tw: i32,
    /// The edge's own distance (distR or distL).
    dist_tw: i32,
    /// The image bottom in flow twips.
    img_bottom_tw: i32,
    /// distB: the frontier zone's height.
    dist_b_tw: i32,
    /// Whether the narrowed thread sits RIGHT of the image.
    text_right: bool,
}

/// The thread a wrap line breaks against: the binary band of
/// L-W4 plus the N2-6 tight-straddle interpolation.
#[derive(Debug, Clone, Copy, PartialEq)]
enum BandThread {
    /// The paragraph's full thread.
    Full,
    /// Beside the region, or at the relaxed edge of the interpolated
    /// tight-straddle frontier.
    Beside(Side),
}

impl BandThread {
    /// The bounds (left, width) in twips of a line of the paragraph that
    /// starts at `left_tw` and ends at `right_tw` in the full thread.
    fn bounds(self, left_tw: i32, right_tw: i32) -> (i32, i32) {
        match self {
            BandThread::Full => (left_tw, right_tw - left_tw),
            BandThread::Beside(side) => side.bounds(left_tw, right_tw),
        }
    }
}

/// The width an object with text at both sides takes, in twips from the
/// column's left edge, with its distances from the text (law L-BOTHSIDES).
#[derive(Debug, Clone, Copy)]
struct Zone {
    left_tw: i32,
    right_tw: i32,
    dist_left_tw: i32,
    dist_right_tw: i32,
}

/// The room at one side of an obstacle, in twips from the column's left
/// edge.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Side {
    start_tw: i32,
    /// `None` at the right of the obstacle: the paragraph ends the line.
    end_tw: Option<i32>,
    /// Whether a line adds its indent to the start (law L-BESIDEINDENT,
    /// the anchors) or only stays inside its paragraph (L-FLOATBESIDE).
    indented: bool,
}

impl Side {
    /// The room beside a floating table.
    fn lane(left_tw: i32, width_tw: i32) -> Self {
        Side {
            start_tw: left_tw,
            end_tw: Some(left_tw + width_tw),
            indented: false,
        }
    }

    /// The (left, width) of a line whose full thread is given.
    fn bounds(self, left_tw: i32, right_tw: i32) -> (i32, i32) {
        let right_tw = self.end_tw.map_or(right_tw, |end| end.min(right_tw));
        let inside_tw = self.start_tw.max(left_tw);
        let mut start_tw = inside_tw;
        if self.indented {
            // Without room for a word the indent does not apply twice:
            // the line would go below the obstacle (declared lacuna).
            let again_tw = self.start_tw + left_tw.max(0);
            if right_tw - again_tw >= MIN_BOX_TEXT_LANE_TW {
                start_tw = again_tw;
            }
        }
        (start_tw, (right_tw - start_tw).max(0))
    }
}

/// How far below the top of the text the first lines of the given
/// paragraphs stand, the ones at the top left out (law L-PAGEWRAP, R-29).
pub(crate) fn first_lines_down(
    paragraphs: &[(usize, i32)],
    pages: &[Page],
) -> std::collections::BTreeMap<usize, i32> {
    let mut lines = pages.iter().flat_map(|page| &page.lines);
    let mut above = std::collections::BTreeMap::new();
    for &(paragraph, text_top_tw) in paragraphs {
        // The paragraphs come in document order, as the lines do.
        if above.contains_key(&paragraph) {
            continue;
        }
        let Some(first) = lines.find(|line| line.paragraph == paragraph && line.line == 0) else {
            break;
        };
        above.insert(paragraph, first.box_tw.y0_tw - text_top_tw);
    }
    above.retain(|_, above_tw| *above_tw > 0);
    above
}

/// The paragraphs that reach a later page than the object they were
/// composed beside, given as (anchor, paragraph), with their first line
/// there (law L-BANDPAGE, R-29).
pub(crate) fn parted_from_anchor(
    beside: &[(usize, usize)],
    pages: &[Page],
) -> std::collections::BTreeMap<usize, usize> {
    let mut parted = std::collections::BTreeMap::new();
    for &(anchor, paragraph) in beside {
        let holds = |page: &Page| page.lines.iter().any(|line| line.paragraph == anchor);
        let Some(page) = pages.iter().position(holds) else {
            continue;
        };
        let later = pages[page + 1..].iter().flat_map(|page| &page.lines);
        let first = later
            .filter(|line| line.paragraph == paragraph)
            .map(|line| line.line)
            .min();
        if let Some(line) = first {
            parted.insert(paragraph, line);
        }
    }
    parted
}

/// The beside-wrap band state (N2-1 stage B, laws L-W2/L-W4/L-W6,
/// `TMP\docx-new2\verbale-n2-1.md`): one active region, its
/// narrowed thread and the flow cursor. Flow coordinates are twips
/// from the anchor paragraph's first line top; the cursor advances
/// with the same arithmetic the paginator places the body lines
/// with (`line_advance_tw` within a paragraph, the R-04 errata
/// boundary across two) - a declared duplication, the wrap-active
/// span only. The paginator's retraction and page moves stay
/// outside (a region crossing a page break is a declared lacuna).
#[derive(Clone)]
struct WrapBands {
    /// The room beside the region.
    side: Side,
    /// The object of an anchor, `None` for a floating table.
    zone: Option<Zone>,
    /// The region in flow twips: a line whose box intersects it
    /// breaks against the narrowed thread (L-W4).
    region_top_tw: i32,
    region_bottom_tw: i32,
    /// The tight-straddle frontier of a TIGHT wrap (N2-6
    /// L-W-TSTRAD); `None` on a square wrap or a degenerate
    /// frontier.
    tight_frontier: Option<TightFrontier>,
    /// The last landed line: baseline, effective metrics, rule.
    last: Option<(i32, LineMetrics, LineRule)>,
    /// The baseline of the last landed line (`None` only before
    /// the anchor paragraph's first line).
    baseline: Option<i32>,
    /// Whether the next line opens a new paragraph (the boundary
    /// step applies instead of the line step).
    new_paragraph: bool,
    /// The departing paragraph's spacing after and border (the
    /// R-04 errata terms) and the arriving one's before.
    prev_after_tw: i32,
    prev_border_tw: i32,
    curr_before_tw: i32,
    /// The paragraph of the object, once it is composed; `None` behind a
    /// floating table.
    anchor: Option<usize>,
    /// How many lines are left before the page of the object ends, when
    /// the paragraph passes it (law L-BANDPAGE).
    closes_in: Option<usize>,
    /// The style of the departing paragraph and whether it asks for
    /// `w:contextualSpacing`.
    prev_style: Option<(Option<String>, bool)>,
    /// The current paragraph's line rule.
    curr_rule: LineRule,
    /// How a line goes below the region when its word does not fit beside
    /// it (L-WORDBELOW); `None` keeps every line beside.
    below: Option<Below>,
    /// The drop of the next line.
    drop_tw: i32,
}

/// Where a line that goes below an object lands (L-WORDBELOW, R-29,
/// `sonda342.py`).
#[derive(Clone, Copy)]
enum Below {
    /// On the bottom of a square region.
    Bottom,
    /// Below a tight region, by steps of one line.
    Steps,
}

impl WrapBands {
    /// Loads what the arriving paragraph brings to the boundary: between
    /// two paragraphs of one style `w:contextualSpacing` leaves out the
    /// spacing, as on the page (R-04).
    fn begin_paragraph(
        &mut self,
        before_tw: i32,
        style: &Option<String>,
        contextual: bool,
        rule: LineRule,
    ) {
        let departing = self.prev_style.take().filter(|(prev, _)| prev == style);
        let same_style = departing.is_some();
        if departing.is_some_and(|(_, contextual)| contextual) {
            self.prev_after_tw = 0;
        }
        self.curr_before_tw = if same_style && contextual {
            0
        } else {
            before_tw
        };
        self.curr_rule = rule;
        self.new_paragraph = true;
    }

    /// Whether the last line ends above the bottom of the region.
    fn is_open(&self) -> bool {
        self.baseline
            .is_none_or(|baseline| baseline < self.region_bottom_tw)
    }

    /// Keeps what the departing paragraph leaves to the next boundary.
    fn end_paragraph(
        &mut self,
        after_tw: i32,
        border_tw: i32,
        style: &Option<String>,
        contextual: bool,
    ) {
        self.prev_after_tw = after_tw;
        self.prev_border_tw = border_tw;
        self.prev_style = Some((style.clone(), contextual));
    }

    /// The baseline a line with the given effective metrics lands
    /// at (pure): the ascent from the anchor paragraph's top for
    /// the very first line, the R-04 errata boundary across a
    /// paragraph, the R-02 line step within one.
    fn landing(&self, eff: &LineMetrics) -> i32 {
        let ascent_tw = (eff.ascent_pt * 20.0).round() as i32;
        let natural = match (&self.last, self.new_paragraph) {
            (None, _) => ascent_tw,
            (Some((baseline, prev_eff, prev_rule)), true) => {
                baseline
                    + shaping::boundary_advance_tw(prev_eff, eff, prev_rule)
                    + self.prev_after_tw.max(self.curr_before_tw)
                    + self.prev_border_tw
            }
            (Some((baseline, prev_eff, _)), false) => {
                baseline + line_advance_tw(prev_eff, eff, &self.curr_rule)
            }
        };
        natural + self.drop_tw
    }

    /// Sends the next line below the region, whose word does not fit
    /// beside it, and returns the drop (L-WORDBELOW, R-29). The region is
    /// over.
    fn drop_below(&mut self, below: Below, eff: &LineMetrics) -> i32 {
        let height_tw = (ascent_tw(eff) + descent_tw(eff)).max(1);
        let top_tw = self.landing(eff) - ascent_tw(eff);
        let extra_tw = trailing_extra_tw(self.curr_rule, eff).max(0);
        // The cursor leaves out the room `atLeast` adds above the ink: on
        // the page the line sits that much lower.
        let floor_tw = match self.curr_rule {
            LineRule::AtLeast { .. } => self.region_bottom_tw - extra_tw,
            _ => self.region_bottom_tw,
        };
        let drop_tw = match below {
            Below::Bottom => floor_tw - top_tw,
            Below::Steps => {
                // The first line of a paragraph steps from the line above,
                // without the lead of a multiple.
                let lead_tw = match self.curr_rule {
                    LineRule::Auto { .. } if self.new_paragraph && self.last.is_some() => extra_tw,
                    _ => 0,
                };
                let room_tw = floor_tw - STEP_SLACK_TW - (top_tw - lead_tw);
                let steps = (room_tw + height_tw - 1).div_euclid(height_tw);
                steps * height_tw - lead_tw
            }
        };
        self.drop_tw = drop_tw.max(0);
        self.region_bottom_tw = self.region_top_tw;
        self.drop_tw
    }

    /// Lands the line: the cursor moves.
    fn land(&mut self, eff: LineMetrics) {
        let baseline = self.landing(&eff);
        self.baseline = Some(baseline);
        self.last = Some((baseline, eff, self.curr_rule));
        self.new_paragraph = false;
        self.drop_tw = 0;
        if let Some(left) = self.closes_in.as_mut() {
            *left = left.saturating_sub(1);
            if *left == 0 {
                (self.region_top_tw, self.region_bottom_tw) = (i32::MIN, i32::MIN);
            }
        }
    }

    /// The cursor below an image line that stays clear of the region
    /// (L-WRAPIMAGELINE, R-29). A picture beside it is not measured: the
    /// region closes.
    fn past(mut self, metrics: &LineMetrics) -> Option<Self> {
        let eff = band_effective(&self.curr_rule, metrics);
        let clear = !self.intersects(self.landing(&eff), &eff);
        self.land(eff);
        clear.then_some(self)
    }

    /// Whether a line landing at `baseline` with `eff` intersects
    /// the region (the R-02 box: one ascent above, one descent
    /// below the baseline).
    fn intersects(&self, baseline: i32, eff: &LineMetrics) -> bool {
        let ascent_tw = (eff.ascent_pt * 20.0).round() as i32;
        let descent_tw = (eff.descent_pt * 20.0).round() as i32;
        let top = baseline - ascent_tw;
        let bottom = baseline + descent_tw;
        top < self.region_bottom_tw && bottom > self.region_top_tw
    }

    /// Where the left side of the object ends and the right one starts for
    /// a line of a paragraph with the given edges, when it has both (law
    /// L-BOTHSIDES, R-29).
    fn both_sides(
        &self,
        baseline: i32,
        eff: &LineMetrics,
        edges_tw: (i32, i32),
    ) -> Option<(i32, i32)> {
        let zone = self.zone?;
        let (mut left_tw, mut right_tw) = (zone.dist_left_tw, zone.dist_right_tw);
        if let Some(frontier) = &self.tight_frontier {
            // L-W-TSTRAD: the distances shrink below the image.
            let past_tw = baseline - ascent_tw(eff) - frontier.img_bottom_tw;
            let left = 1.0 - (f64::from(past_tw) / f64::from(frontier.dist_b_tw)).clamp(0.0, 1.0);
            left_tw = (f64::from(left_tw) * left).round() as i32;
            right_tw = (f64::from(right_tw) * left).round() as i32;
        }
        let (from_tw, to_tw) = (zone.left_tw - left_tw, zone.right_tw + right_tw);
        (from_tw > edges_tw.0 && to_tw < edges_tw.1).then_some((from_tw, to_tw))
    }

    /// The thread a line landing at `baseline` with `eff` breaks
    /// against (L-W4): the binary narrowed band, plus the N2-6
    /// L-W-TSTRAD interpolation - a TIGHT wrap relaxes the edge
    /// for the one line whose box top falls inside the distB
    /// frontier zone (the window is narrower than a line pitch,
    /// so at most one line lands in it per region).
    fn thread_of(&self, baseline: i32, eff: &LineMetrics) -> BandThread {
        if !self.intersects(baseline, eff) {
            return BandThread::Full;
        }
        if let Some(frontier) = &self.tight_frontier {
            let box_top_tw = baseline - (eff.ascent_pt * 20.0).round() as i32;
            if box_top_tw > frontier.img_bottom_tw {
                // `intersects` already bounded the box top below
                // the region bottom (img_bottom + distB), so f < 1
                // here; the clamp only guards a degenerate
                // frontier.
                let f = ((box_top_tw - frontier.img_bottom_tw) as f64 / frontier.dist_b_tw as f64)
                    .clamp(0.0, 1.0);
                let relax_tw = ((frontier.dist_tw as f64) * (1.0 - f)).round() as i32;
                return BandThread::Beside(if frontier.text_right {
                    Side {
                        start_tw: frontier.img_edge_tw + relax_tw,
                        ..self.side
                    }
                } else {
                    Side {
                        end_tw: Some(frontier.img_edge_tw - relax_tw),
                        ..self.side
                    }
                });
            }
        }
        BandThread::Beside(self.side)
    }
}

/// What the last line of a header or footer adds below its natural box
/// (laws L-FOOTER-AFTER, L-HEADER-FLOOR and L-HFTRAIL).
fn trailing_extra_tw(rule: LineRule, metrics: &LineMetrics) -> i32 {
    let natural_tw = ascent_tw(metrics) + descent_tw(metrics);
    match rule {
        LineRule::Auto { line } if line >= 240 => {
            (f64::from(line - 240) / 240.0 * f64::from(metrics.single_tw)).trunc() as i32
        }
        LineRule::AtLeast { twips } => (twips - natural_tw).max(0),
        LineRule::Exact { twips } if metrics.single_tw > 0 => twips - natural_tw,
        _ => 0,
    }
}

/// [`trailing_extra_tw`] in a header or footer: a multiple spacing adds its
/// share of a standard line, not of the text (law L-PARTEXTRA, R-33). An
/// image line already holds its own (L-HFTRAIL).
fn part_extra_tw(rule: LineRule, metrics: &LineMetrics, lead_single_tw: i32) -> i32 {
    match rule {
        LineRule::Auto { line } if line >= 240 && metrics.single_tw > 0 => {
            (f64::from(line - 240) / 240.0 * f64::from(lead_single_tw)).trunc() as i32
        }
        _ => trailing_extra_tw(rule, metrics),
    }
}

/// The standard line of a header or footer paragraph: at the size of its
/// style, or of its mark when it holds no text (law L-PARTEXTRA, R-33).
fn part_lead_single_tw(styles: &Styles, paragraph: &Paragraph) -> i32 {
    let empty = paragraph.runs.iter().all(|run| run.content.is_empty());
    let mark = paragraph.mark.as_ref().filter(|_| empty);
    let probe = mark.cloned().unwrap_or_default();
    standard_single_tw(styles, &Default::default(), paragraph, &probe)
}

/// Where a line of `next` metrics starts below the ones a paragraph has
/// already, from the top of the paragraph (law L-HRULE, R-17).
fn rule_line_top_tw(lines: &[LineFlow], next: &LineMetrics, rule: &LineRule) -> i32 {
    let mut boxes = lines.iter().map(|line| band_effective(rule, &line.metrics));
    let Some(mut above) = boxes.next() else {
        return 0;
    };
    let mut baseline = ascent_part_tw(&above);
    for metrics in boxes.chain([band_effective(rule, next)]) {
        baseline += shaping::line_advance_tw(&above, &metrics, rule);
        above = metrics;
    }
    baseline - ascent_part_tw(&above)
}

fn ascent_part_tw(metrics: &LineMetrics) -> i32 {
    (metrics.ascent_pt * 20.0).round() as i32
}

/// The effective metrics twin of the paginator's law for the wrap
/// cursor (the T12a/T28s box laws - `exact` and the
/// auto-below-single percent box replace the font parts): the same
/// declared duplication as `hf_effective_metrics`, on the raw line
/// metrics.
pub(crate) fn band_effective(rule: &LineRule, metrics: &LineMetrics) -> LineMetrics {
    match *rule {
        LineRule::Exact { twips } => {
            let ascent_tw = (twips as f64 * 0.8).round() as i32;
            LineMetrics {
                ascent_pt: ascent_tw as f64 / 20.0,
                ambient_ascent_pt: 0.0,
                descent_pt: (twips - ascent_tw) as f64 / 20.0,
                single_tw: metrics.single_tw,
                blank_single_tw: 0,
            }
        }
        LineRule::Auto { line: n } if n < 240 => {
            let (ascent_tw, descent_tw) = shaping::auto_box_tw(metrics.single_tw, n);
            LineMetrics {
                ascent_pt: ascent_tw as f64 / 20.0,
                ambient_ascent_pt: 0.0,
                descent_pt: descent_tw as f64 / 20.0,
                single_tw: metrics.single_tw,
                blank_single_tw: 0,
            }
        }
        _ => *metrics,
    }
}

/// The beside-wrap band driver (N2-1 stage B, law L-W4): breaks
/// the plain text segments of a paragraph against the active wrap
/// region. The band of a line is decided by its landing position -
/// the lines whose R-02 box intersects the region break at the
/// narrowed thread, the others at the full one; a band change
/// mid-segment re-breaks the remainder from the switching line's
/// first glyph (`break_lines_from`). The narrow lines carry their
/// own box (the `first_box` mechanism generalized per line), so
/// the `w:jc` placement and the E-rule stretch read the narrowed
/// thread. Declared lacunae (v1): tabs, note chunks and grafts
/// close the region; the first-line indent intersects the band
/// box.
#[allow(clippy::too_many_arguments)]
fn compose_segment_bands(
    walk: &Walk<'_>,
    chunks: &[Chunk<'_>],
    number: usize,
    first_box: Option<&FirstLineBox>,
    bands: &mut WrapBands,
    table: &mut FontTable,
    final_flow: bool,
    drops: &mut Vec<(usize, i32)>,
) -> Result<Vec<(LineFlow, ComposedLine)>, EngineError> {
    let tail_glue = walk.tail_glue(final_flow);
    let (shape_runs, blank_blocked, no_break, line_runs, marks) = walk.runs(chunks, table)?;
    let Some(shaped) = (if shape_runs.is_empty() {
        None
    } else {
        Some(walk.shape(&shape_runs, &blank_blocked, &no_break)?)
    }) else {
        let (flow, placed) = walk.pilcrow(table)?;
        let eff = band_effective(&bands.curr_rule, &flow.metrics);
        bands.land(eff);
        return Ok(vec![(flow, placed)]);
    };
    let mut pairs: Vec<(LineFlow, ComposedLine)> = Vec::new();
    // The band the next line breaks at. The walk starts full and
    // switches on the first line whose landing changes the band -
    // one extra break pass per switch, self-correcting. The
    // straddle band (N2-6) carries its own interpolated thread:
    // the frontier window is narrower than a line pitch, so at
    // most one line lands in it per region (the band sequence
    // down a paragraph is monotone: full, narrow, straddle,
    // full).
    let mut band = BandThread::Full;
    let mut cursor = 0usize;
    let mut guard = 0;
    loop {
        guard += 1;
        if guard > 6 {
            // A degenerate oscillation cannot happen by
            // construction (the switch point is monotone); the
            // guard only bounds a bug.
            break;
        }
        let first = (number == 0 && pairs.is_empty())
            .then_some(first_box)
            .flatten();
        // L-BOTHSIDES (R-29): the line fills the left side of the object,
        // then the right one, each in its own box.
        if matches!(band, BandThread::Beside(_)) {
            let full = shaped.break_lines_from_tail_glue(
                cursor,
                walk.width_pt,
                walk.compression(),
                tail_glue,
            );
            let Some(line) = full.first() else {
                break;
            };
            let eff = band_effective(&bands.curr_rule, &line.metrics);
            let landing = bands.landing(&eff);
            let edges_tw = (walk.box_left_tw, walk.box_left_tw + walk.box_width_tw);
            let sides = bands.both_sides(landing, &eff, edges_tw);
            if bands.thread_of(landing, &eff) != BandThread::Full
                && let Some((from_tw, to_tw)) = sides
            {
                guard = 0;
                let (left_tw, right_tw) = first.map_or(edges_tw, |first| {
                    (first.left_tw, first.left_tw + first.width_tw)
                });
                let mut next = Some(cursor);
                let mut line_pairs = Vec::new();
                for (start_tw, end_tw) in [
                    (left_tw, from_tw.min(right_tw)),
                    (to_tw.max(left_tw), right_tw),
                ] {
                    let Some(start) = next.filter(|_| end_tw > start_tw) else {
                        continue;
                    };
                    let width_tw = end_tw - start_tw;
                    let side_box = FirstLineBox {
                        left_tw: start_tw,
                        width_tw,
                        width_pt: f64::from(width_tw) / 20.0,
                    };
                    let broken = shaped.break_lines_from_tail_glue(
                        start,
                        side_box.width_pt,
                        walk.compression(),
                        tail_glue,
                    );
                    match broken.first() {
                        // No word fits this side.
                        Some(line) if line.break_kind == shaping::BreakKind::EmergencyCut => {}
                        Some(line) => {
                            line_pairs.push(walk.line(
                                &shaped,
                                line,
                                &line_runs,
                                &marks,
                                Some(&side_box),
                                table,
                            )?);
                            next = broken.get(1).map(|line| line.glyph_start);
                        }
                        None => next = None,
                    }
                }
                let sizes = line_pairs.iter().map(|(flow, _)| flow.metrics);
                if let Some(metrics) = sizes.reduce(merge_metrics) {
                    for (index, (mut flow, placed)) in line_pairs.into_iter().enumerate() {
                        flow.metrics = metrics;
                        if index > 0 {
                            drops.push((pairs.len(), layout::SAME_LINE));
                            bands.closes_in = bands.closes_in.map(|left| left.saturating_sub(1));
                        }
                        pairs.push((flow, placed));
                    }
                    bands.land(band_effective(&bands.curr_rule, &metrics));
                } else {
                    // L-WORDBELOW (R-29).
                    let below = bands.below.unwrap_or(Below::Bottom);
                    drops.push((pairs.len(), bands.drop_below(below, &eff)));
                    band = BandThread::Full;
                }
                match next {
                    Some(start) => cursor = start,
                    None => break,
                }
                continue;
            }
        }
        let rest_bounds = band.bounds(walk.box_left_tw, walk.box_left_tw + walk.box_width_tw);
        let first_bounds =
            first.map(|first| band.bounds(first.left_tw, first.left_tw + first.width_tw));
        let width_pt = match band {
            BandThread::Full => walk.width_pt,
            BandThread::Beside(_) => f64::from(rest_bounds.1) / 20.0,
        };
        let broken = match (first, first_bounds) {
            // The cursor is still at the start of the text.
            (Some(first), Some(bounds)) => shaped.break_lines_tail_glue_with(
                match band {
                    BandThread::Full => first.width_pt,
                    BandThread::Beside(_) => f64::from(bounds.1) / 20.0,
                },
                width_pt,
                walk.compression(),
                tail_glue,
            ),
            _ => shaped.break_lines_from_tail_glue(cursor, width_pt, walk.compression(), tail_glue),
        };
        if broken.is_empty() {
            break;
        }
        let mut switched: Option<(usize, BandThread)> = None;
        for line in &broken {
            let eff = band_effective(&bands.curr_rule, &line.metrics);
            let landing = bands.landing(&eff);
            let line_band = match bands.zone {
                // The object stands left of the whole paragraph.
                Some(zone) if zone.right_tw + zone.dist_right_tw <= walk.box_left_tw => {
                    BandThread::Full
                }
                _ => bands.thread_of(landing, &eff),
            };
            if line_band != band {
                switched = Some((line.glyph_start, line_band));
                break;
            }
            // L-WORDBELOW (R-29): the word does not fit beside the object.
            if let Some(below) = bands.below
                && matches!(band, BandThread::Beside(_))
                && line.break_kind == shaping::BreakKind::EmergencyCut
            {
                drops.push((pairs.len(), bands.drop_below(below, &eff)));
                switched = Some((line.glyph_start, BandThread::Full));
                break;
            }
            // The box of this line: the band's, with the first-line box
            // of the paragraph on its own first line.
            let opening = number == 0 && pairs.is_empty();
            let line_box = match (band, first.filter(|_| opening)) {
                (BandThread::Full, first) => first.cloned(),
                (BandThread::Beside(_), _) => {
                    let (left_tw, width_tw) =
                        first_bounds.filter(|_| opening).unwrap_or(rest_bounds);
                    Some(FirstLineBox {
                        left_tw,
                        width_tw,
                        width_pt: f64::from(width_tw) / 20.0,
                    })
                }
            };
            pairs.push(walk.line(&shaped, line, &line_runs, &marks, line_box.as_ref(), table)?);
            bands.land(eff);
        }
        match switched {
            Some((glyph_start, to)) => {
                cursor = glyph_start;
                band = to;
            }
            None => break,
        }
    }
    Ok(pairs)
}

/// The plain segment path (T18c extraction of the former inline
/// body): shape, break and compose the lines of one segment whose
/// tabs are already mirrored. The first line of the first segment
/// breaks against the first-line box when the paragraph owns one.
/// `final_flow` (L-NBSPGLUE re-diagnosis): this segment is the
/// paragraph's last flow content - the paragraph-end tail machine
/// may fire on its trailing whitespace (gated by the walk's mode and
/// alignment).
fn compose_segment(
    walk: &Walk<'_>,
    chunks: &[Chunk<'_>],
    number: usize,
    first_box: Option<&FirstLineBox>,
    table: &mut FontTable,
    final_flow: bool,
) -> Result<Vec<(LineFlow, ComposedLine)>, EngineError> {
    compose_turning_segment(walk, chunks, number, first_box, table, final_flow, &[], 0)
}

/// `compose_segment` for a paragraph that goes on in columns of another
/// width (law L-COLFLOW, R-24): `turns` gives the line each of them opens
/// with and how much wider it is, `opened` the lines above the segment.
#[allow(clippy::too_many_arguments)]
fn compose_turning_segment(
    walk: &Walk<'_>,
    chunks: &[Chunk<'_>],
    number: usize,
    first_box: Option<&FirstLineBox>,
    table: &mut FontTable,
    final_flow: bool,
    turns: &[(usize, i32)],
    opened: usize,
) -> Result<Vec<(LineFlow, ComposedLine)>, EngineError> {
    let turned_box = |wider_tw: i32| {
        let width_tw = (walk.box_width_tw + wider_tw).max(1);
        FirstLineBox {
            left_tw: walk.box_left_tw,
            width_tw,
            width_pt: f64::from(width_tw) / 20.0,
        }
    };
    let tail_glue = walk.tail_glue(final_flow);
    let (shape_runs, blank_blocked, no_break, line_runs, marks) = walk.runs(chunks, table)?;
    let shaped = if shape_runs.is_empty() {
        None
    } else {
        Some(walk.shape(&shape_runs, &blank_blocked, &no_break)?)
    };
    let mut pairs: Vec<(LineFlow, ComposedLine)> = Vec::new();
    match &shaped {
        None => pairs.push(walk.pilcrow(table)?),
        Some(shaped) => {
            // T18a: the first line of the FIRST segment breaks
            // against its own width when the paragraph owns a
            // first-line box; the lines after an embedded page
            // break (R-12 D8) or a hard line break (T18b) resume
            // the thread.
            let mut broken = if number == 0
                && let Some(first) = first_box
            {
                break_cell_or_body(shaped, walk, first.width_pt, walk.width_pt, tail_glue)
            } else {
                break_cell_or_body(shaped, walk, walk.width_pt, walk.width_pt, tail_glue)
            };
            let mut boxes: Vec<(usize, FirstLineBox)> = Vec::new();
            for &(line, wider_tw) in turns {
                let at = line.saturating_sub(opened);
                let Some(start) = broken.get(at).map(|line| line.glyph_start) else {
                    break;
                };
                let turned = turned_box(wider_tw);
                broken.truncate(at);
                broken.extend(shaped.break_lines_from_tail_glue(
                    start,
                    turned.width_pt,
                    walk.compression(),
                    tail_glue,
                ));
                boxes.push((at, turned));
            }
            if broken.is_empty() {
                pairs.push(walk.pilcrow(table)?);
            } else {
                for (index, line) in broken.iter().enumerate() {
                    // The first-line box belongs to the paragraph's
                    // first line only.
                    let turned = boxes.iter().rfind(|(at, _)| *at <= index);
                    let first = if number == 0 && index == 0 {
                        first_box
                    } else {
                        turned.map(|(_, turned)| turned)
                    };
                    pairs.push(walk.line(shaped, line, &line_runs, &marks, first, table)?);
                }
            }
        }
    }
    Ok(pairs)
}

/// The single line of the default paragraph style (L-SEPLINE, R-27).
fn default_line_tw(
    styles: &Styles,
    shaper: &Shaper,
    store: &FontStore,
    table: &mut FontTable,
) -> Result<i32, EngineError> {
    let walk = Walk {
        paragraph: &Paragraph::default(),
        styles,
        shaper,
        store,
        alignment: Alignment::default(),
        box_left_tw: 0,
        box_width_tw: 0,
        width_pt: 0.0,
        justify_compression: false,
        cond_run: Default::default(),
        dark_cell: false,
        in_cell: false,
        glue_modern: false,
        italic_room: false,
    };
    walk.style_single_tw(table)
}

/// The field-wise max of two line metric sets (R-02 par. 4.2/4.4):
/// the tab line carries the pre text plus its leader and post, so
/// its box grows to the tallest ink.
fn merge_metrics(a: LineMetrics, b: LineMetrics) -> LineMetrics {
    let ascent_pt = a.ascent_pt.max(b.ascent_pt);
    let descent_pt = a.descent_pt.max(b.descent_pt);
    // L-MIXBOX (R-02): two boxes of text make one; an image or a grid
    // keeps a single of its own.
    let height_tw = |ascent: f64, descent: f64| ((ascent + descent) * 20.0).round() as i32;
    let text = |line: &LineMetrics| line.single_tw == height_tw(line.ascent_pt, line.descent_pt);
    let single_tw = if text(&a) && text(&b) {
        height_tw(ascent_pt, descent_pt)
    } else {
        a.single_tw.max(b.single_tw)
    };
    LineMetrics {
        ascent_pt,
        ambient_ascent_pt: 0.0,
        descent_pt,
        single_tw,
        blank_single_tw: a.blank_single_tw.max(b.blank_single_tw),
    }
}

/// Whether the line still holds the paragraph mark alone, whatever its
/// tabs count in the lead (L-TABLEAD).
fn is_mark(mark: LineMetrics, line: LineMetrics) -> bool {
    mark == LineMetrics {
        blank_single_tw: mark.blank_single_tw,
        ..line
    }
}

/// Law L-TABMARK: the first text of a line that opened with tabs
/// REPLACES the paragraph mark's metrics instead of joining them - the
/// mark gives the height only to a line without text. A line an image
/// already grew keeps the mark (the T30e signature shape).
fn merge_ink(mark: &mut Option<LineMetrics>, line: LineMetrics, ink: LineMetrics) -> LineMetrics {
    match mark.take() {
        Some(mark) if is_mark(mark, line) => LineMetrics {
            ambient_ascent_pt: 0.0,
            blank_single_tw: line.blank_single_tw.max(ink.blank_single_tw),
            ..ink
        },
        _ => merge_metrics(line, ink),
    }
}

/// The lines of a text behind a tab after its first one, on the thread box
/// of the paragraph (its left edge and its width), never on the box of the
/// line that carries the tab (L-TABWRAP).
fn continuation_lines(
    shaped: &ShapedText,
    rest: &[shaping::Line],
    alignment: Alignment,
    (line_runs, line_marks): (&[LineRun], &RunMarks),
    (left_tw, width_tw): (i32, i32),
    table: &mut FontTable,
) -> Result<Vec<(LineFlow, ComposedLine)>, EngineError> {
    let mut lines = Vec::with_capacity(rest.len());
    for (index, line) in rest.iter().enumerate() {
        let runs = drawn_runs(shaped, line, line_runs);
        let (glyphs, actual, uses) = collect_glyphs(shaped, line, 0, &runs, table)?;
        let composed = ComposedLine {
            centre_pt: Some(line_end_pt(shaped, line, line_marks)),
            alignment,
            last_line: index + 1 == rest.len(),
            compressed: line.compressed,
            marker: None,
            anchors: Vec::new(),
            runs,
            checkboxes: checkbox_marks(&glyphs, 0, 0, line_marks),
            glyphs,
            actual,
            uses,
            images: Vec::new(),
            math: Vec::new(),
            width_pt: line.width_pt,
        };
        let flow = LineFlow {
            metrics: line.metrics,
            box_left_tw: left_tw,
            box_width_tw: width_tw,
            page_break_after: false,
            column_break_after: false,
            image_height_tw: None,
        };
        lines.push((flow, composed));
    }
    Ok(lines)
}

/// Breaks the text after a tab (law L-TABSQUEEZE, R-03): the line of the
/// tab keeps its natural spaces, the following ones read the justified
/// budget of the paragraph.
fn break_after_tab(
    walk: &Walk<'_>,
    shaped: &ShapedText,
    first_width_pt: f64,
    rest_width_pt: f64,
) -> Vec<shaping::Line> {
    let glue = walk.tail_glue(true);
    let compression = walk.compression();
    let lines = shaped.break_lines_tail_glue_with(first_width_pt, rest_width_pt, 0.0, glue);
    let second = lines.get(1).map(|line| line.glyph_start);
    match second {
        Some(second) if compression > 0.0 => lines
            .into_iter()
            .take(1)
            .chain(shaped.break_lines_from_tail_glue(second, rest_width_pt, compression, glue))
            .collect(),
        _ => lines,
    }
}

/// The tab path of T18c (campaign «50 uguali», cause C3 of the T18
/// diagnosis - the signature lines and the price lists; black-box
/// law in `TMP\t18\t18c\passo0\verbale-passo0.md`, no LibreOffice
/// source read): a segment of a paragraph owning right stops places
/// each tab at the next stop right of the pen -
///
/// - the stop x is the LEFT PAGE MARGIN of the paragraph's own
///   section plus `w:pos` - a paragraph indent does not shift it;
/// - the post text is unbreakable and right-aligns with its right
///   edge at the stop;
/// - a dot leader fills from the pen (the pre-text ink end,
///   trailing spaces included) forward with real '.' glyphs at the
///   pitch of the TAB RUN's resolved face. The stop law (T25,
///   black-box probes `TMP\t25\passo0\`): LibreOffice accepts the
///   k-th dot iff `k*g <= W - 2`, with `W` the pen-to-post-start
///   distance in whole twips and `g` the dot pitch floored to whole
///   twips - integer products only, never float division against
///   the exact pitch (a fractional pitch like 55.44 tw makes the
///   float floor drop the dot LO draws). The fill law (L-LEADGAP,
///   G3, `TMP\g3\leadgap\`): the pitch is an integer per-mille of
///   the run size relative to the floored natural advance, with a
///   kern that keeps the last-dot-to-post gap within
///   `(LEADER_FILL_OFFSET_PM - 1, LEADER_FILL_OFFSET_PM + 1]`
///   per-mille per dot - a two-wide plateau holds the natural
///   floored pitch, compression below, stretch above (see
///   [`LEADER_FILL_OFFSET_PM`]);
/// - a pen past post_start - or past every stop - degenerates to a
///   ZERO advance: no leader, the post glued right after the pre
///   ink (it may overflow past the stop);
/// - a wrapped pre carries the leader and the post on its LAST
///   line.
///
/// The leader and the post become anchored spans of the last pre
/// line ([`LineAnchor`]). Declared lacunae (zero instances in the
/// corpus and the campaign, passo-0 census): a tab at line start,
/// stops of a style, non-right vals (the space mirror keeps them),
/// leaders other than dots, a post that would itself wrap, an empty
/// post (aligned as width zero), tabs inside table cells (the cell
/// path mirrors).
/// T28x-e note: the left_stops parameter joins the right ones; the
/// eight-argument shape mirrors the frozen tab pipeline (the T28h
/// `place_row_lines` precedent - a justified exception).
/// G3 (batch 13, law L-HFTAB): the CENTER stops join the vocabulary
/// (a center stop CENTERS its post on the stop - the Footer/Header
/// style pairs' first half; sonda u01) and `grid_tw` serves a tab
/// that passes every declared stop: the pen advances to the next
/// DEFAULT-GRID multiple and the post BEGINS there (the T30e left
/// semantics; sonda u03/u04 and the L4-081 golden, 18 x 720). The
/// body and textbox call sites pass the frozen shape (no centers,
/// no grid) - byte-identical.
#[allow(clippy::too_many_arguments)]
fn tab_segment(
    walk: &Walk<'_>,
    margin_left_tw: i32,
    right_stops: &[TabStop],
    left_stops: &[TabStop],
    center_stops: &[TabStop],
    grid_tw: Option<i32>,
    chunks: &[Chunk<'_>],
    number: usize,
    first_box: Option<&FirstLineBox>,
    cont_left_tw: i32,
    cont_width_tw: i32,
    // L-TABROW: the page's text-area width when the paragraph has left
    // stops only (declared or of the default grid), `None` where a tab never opens a line of its own.
    grid_row_tw: Option<i32>,
    table: &mut FontTable,
) -> Result<Vec<(LineFlow, ComposedLine)>, EngineError> {
    // Split at the tabs: the pre text, then one (tab, post) group
    // per tab - a post runs up to the next tab.
    let mut pre: Vec<Chunk<'_>> = Vec::new();
    let mut groups: Vec<(&Chunk<'_>, Vec<Chunk<'_>>)> = Vec::new();
    for chunk in chunks {
        if chunk.tab {
            groups.push((chunk, Vec::new()));
        } else if let Some((_, post)) = groups.last_mut() {
            post.push(chunk.clone());
        } else {
            pre.push(chunk.clone());
        }
    }
    // L-NBSPGLUE: the pre never ends the flow (a tab always follows
    // it by construction), the machine stays off on it.
    let mut pairs = compose_segment(walk, &pre, number, first_box, table, false)?;
    // T30e: a tab at line start (an empty pre) no longer mirrors -
    // the DEFAULT grid gives every tab its stop, so the machinery
    // runs from the pilcrow line (the letter's signature shape:
    // ten tabs, the image, the pilcrow's own metrics).
    let (flow, composed) = pairs
        .last_mut()
        .expect("compose_segment returns at least the pilcrow");
    // The line box is indent-relative in the flow; the anchors and
    // the stops live on the absolute page the paginator places the
    // line at (the section's left margin plus the box).
    let box_left_tw = margin_left_tw + flow.box_left_tw;
    // The pen: the ink end of the pre's last line from the box -
    // its width, trailing spaces included (the last line carries
    // no breaking space).
    let mut pen_pt = composed.width_pt;
    let mut metrics = flow.metrics;
    // L-TABMARK: the mark's metrics while no ink shares the line.
    let mut mark = (composed.glyphs.is_empty()
        && composed.images.is_empty()
        && composed.checkboxes.is_empty()
        && composed.math.is_empty())
    .then_some(metrics);
    // L-TABIMG-DROP (G3, verbale diag-c7 §2.1 with the passo-0
    // errata, `TMP\g3\tabimg\`): the PRE image rides the line's
    // last pre line - the T30e post law mirrored. The measured
    // golden law (probe0i, the L4-077/082 porters): the image's
    // left at the pen, its bottom on the line baseline (the T19
    // placement), the line box grown to the image height, and the
    // pen past its width BEFORE the stop selection - the leader
    // and the post measure from the image's right edge. The prior
    // state dropped the pre image silently: the tab machinery
    // placed only the post chunks, so an image before the first
    // tab never reached the PDF (no honest reason; the verbale's
    // "knife-edge" was a dims false positive - the drop is
    // unconditional).
    for chunk in &pre {
        if let Some((index, width_tw, height_tw)) = chunk.image_slot {
            // L-SRCRECT: the crop rides the placed image like the
            // ordinary T19 path (the L4-082 logo's `a:srcRect`
            // measures golden-identical through it).
            let crop = chunk
                .image
                .as_ref()
                .and_then(|image| image.src_rect)
                .and_then(|src| crate::align::crop_extents(src, width_tw, height_tw));
            composed.images.push(LineImage {
                image: index,
                width_tw,
                height_tw,
                x_offset_tw: Some(round_twips(pen_pt)),
                in_row: None,
                dist_left_tw: 0,
                dist_right_tw: 0,
                crop,
            });
            metrics = merge_metrics(
                metrics,
                LineMetrics {
                    ascent_pt: f64::from(height_tw) / 20.0,
                    ambient_ascent_pt: 0.0,
                    descent_pt: 0.0,
                    single_tw: 0,
                    blank_single_tw: 0,
                },
            );
            // L-IMGLINE (the image_line twin, measured FALSIFIED on
            // the L4-082 carrier): when the pre is image-ONLY the
            // line is the pilcrow and the mark is INERT - its
            // descent never enters the line box, and neither does
            // the AUTO-multiple excess of the image_line formula
            // (the L4-082 measurement: ratio 1.2 through the Normal
            // chain, LO keeps the whole page under the logo at
            // image-height + ~0, our formula's 2.88 pt excess was
            // the entire residual +2.75). A pre with TEXT keeps its
            // glyphs' real descent (the L4-077 CIV line, -0.05).
            // Declared lacuna: an AUTO-multiple image-only tab line
            // where LO truly applies the excess (zero carriers).
            if pre
                .iter()
                .all(|chunk| chunk.text.is_empty() && chunk.checkbox.is_none())
            {
                metrics.descent_pt = 0.0;
            }
            pen_pt += f64::from(width_tw) / 20.0;
        }
    }
    // C3c (G3, law L-TABWRAP): the continuation lines of a
    // wrapped LEFT-stop post - collected here (the `flow` and
    // `composed` borrows own `pairs` for the whole loop) and
    // appended after the loop, in document order.
    let mut wrapped_conts: Vec<(LineFlow, ComposedLine)> = Vec::new();
    // L-TOC-LASTLINE: the last continuation line of the current
    // group's wrapped post (its ink width, its box left) - the tab
    // that follows the wrapped post serves on that line.
    let mut wrapped_last: Option<(f64, i32)> = None;
    // L-TAB-EOFL (G3 lotto 29): the line the tab machine writes -
    // the pre's last line until an end-of-line tab moves the flow to
    // its continuation lines (the double-EOFL shape of the declared
    // probe d1: every following group serves on the new last line).
    // `box_left_tw` follows the cursor (the stop arithmetic stays
    // absolute); the pre line's metrics flush before the move.
    let mut box_left_tw = box_left_tw;
    let mut metrics_flushed = false;
    // L-TABROW: the metrics of the current line's tabs: its height when
    // it carries no text and another line follows.
    let mut tab_row: Option<LineMetrics> = None;
    // L-ENDHANG (R-05): what the end of the line leaves out of the width
    // its alignment reads.
    let mut hang_pt = 0.0;
    let mut group_index = 0;
    while group_index < groups.len() {
        let (tab_chunk, post_chunks) = &groups[group_index];
        if let Some((width_pt, cont_box_left)) = wrapped_last.take() {
            // L-TOC-LASTLINE: the wrapped post's continuation lines join
            // the flow now, and the pen resumes on the last of them.
            if let Some((_, line)) = pairs.last_mut() {
                line.last_line = false;
            }
            pairs.append(&mut wrapped_conts);
            let (cur_flow, cur_composed) = pairs
                .last_mut()
                .expect("compose_segment returns at least the pilcrow");
            cur_composed.last_line = true;
            cur_flow.metrics = metrics;
            mark = None;
            box_left_tw = margin_left_tw + cont_box_left;
            pen_pt = width_pt;
            metrics_flushed = true;
        }
        let (cur_flow, cur_composed) = pairs
            .last_mut()
            .expect("compose_segment returns at least the pilcrow");
        let mut line_metrics = if metrics_flushed {
            cur_flow.metrics
        } else {
            metrics
        };
        // The EOFL move of this group: the continuation lines land in
        // `pending` and join `pairs` after the borrows close.
        let mut pending: Vec<(LineFlow, ComposedLine)> = Vec::new();
        let mut moved = false;
        // The tab run's resolved face owns the leader: the dot
        // glyph and its pitch (probe-tabs p2 - a Cambria bold tab
        // run draws Cambria bold dots).
        let (face, tab_line_run) = walk.tab_run(tab_chunk.run, table)?;
        // L-TABLEAD (R-02): the face of the tab never raises the line,
        // but it counts in the lead a proportional rule adds below it.
        let tab_single_tw = walk.pilcrow_metrics_of(tab_chunk.run, table)?.single_tw;
        line_metrics.blank_single_tw = line_metrics.blank_single_tw.max(tab_single_tw);
        // G3 (law L-SDT-ROOM): a BLOCKED tab chunk counts its own
        // R-02 metrics in the combined line's box (probe 1 S4: a
        // tabs-only sz-44 run between sdt boxes raises the line
        // exactly like the tab+space shape). The one-space probe
        // with the merge flag off reads the run's own metrics - the
        // same numbers a text chunk of the run would contribute.
        if tab_chunk.sdt_blocked {
            let probe = walk.shaper.shape_marked(
                &[ShapeRun {
                    text: " ".to_string(),
                    face: face.clone(),
                    size_pt: tab_line_run.size_pt,
                    kern: false,
                    tracking_pt: 0.0,
                    scale_percent: 100,
                    advance_tw: None,
                    raise_tw: 0,
                    box_size_pt: None,
                    space_advance_em: None,
                    compression_space_pt: None,
                }],
                &[true],
            )?;
            if let Some(line) = probe.break_lines(f64::INFINITY).into_iter().next() {
                line_metrics = merge_metrics(line_metrics, line.metrics);
            }
        }
        let dot = walk.shaper.shape(&[ShapeRun {
            text: ".".to_string(),
            face,
            size_pt: tab_line_run.size_pt,
            // The leader probe keeps the pilcrow calibration: one
            // untracked, un-kerned glyph.
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])?;
        let dot_line = dot
            .break_lines(f64::INFINITY)
            .into_iter()
            .next()
            .ok_or_else(|| {
                EngineError::Incoherent("the leader probe glyph produced no line".to_string())
            })?;
        let dot_data = dot.glyph(dot_line.glyph_start);
        let dot_id = u16::try_from(dot_data.id).map_err(|_| {
            EngineError::Incoherent(format!(
                "glyph id {} exceeds the u16 face range",
                dot_data.id
            ))
        })?;
        let pitch_pt = dot_data.advance_pt;
        table.note(
            tab_line_run.font,
            dot_id,
            dot_data.cluster,
            dot_data.advance_units,
            tab_line_run.units_per_em,
        );

        // The post: shaped unbreakable (the marker pattern). The
        // glyphs push after the leader - the ink order is pre,
        // leader, post.
        let (post_shape_runs, post_blank_blocked, post_no_break, post_line_runs, post_marks) =
            walk.runs(post_chunks, table)?;
        let mut post: Option<(ShapedText, shaping::Line)> = None;
        if !post_shape_runs.is_empty() {
            let shaped = walk.shape(&post_shape_runs, &post_blank_blocked, &post_no_break)?;
            let broken = shaped
                .break_lines(f64::INFINITY)
                .into_iter()
                .next()
                .ok_or_else(|| {
                    EngineError::Incoherent("the tab post produced no line".to_string())
                })?;
            post = Some((shaped, broken));
        }
        let post_width_pt = post.as_ref().map_or(0.0, |(_, line)| line.width_pt);

        // The stop: the next right stop right of the pen, at the
        // paragraph's own section margin plus its position.
        let pen_tw = box_left_tw + round_twips(pen_pt);
        // T28x-e: a LEFT stop takes precedence - the pen advances to
        // the stop and the post BEGINS there (the letters' Oggetto
        // shape: `w:tab w:val="left"` with a hanging indent; the
        // stop measures from the TEXT MARGIN like the right ones).
        // No leader ink: a left leader is a declared lacuna (zero
        // instances - the letters' tabs declare none). A mixed
        // paragraph (left and right stops) reads left-first, a
        // declared approximation (zero instances).
        // L-TAB-HANGING: the implicit left stop of a hanging paragraph
        // serves a leading tab (nothing before it) when the pen sits on
        // it - the >= applies to that case only; the grid, the declared
        // stops and the later tabs keep the strict >.
        let leading_tab = pre.is_empty() && group_index == 0 && center_stops.is_empty();
        let left_stop = left_stops
            .iter()
            .filter(|stop| {
                let at = margin_left_tw + stop.position.get();
                let implicit_leading =
                    leading_tab && stop.position.get() == cont_left_tw && at >= pen_tw;
                at > pen_tw || implicit_leading
            })
            .min_by_key(|stop| stop.position.get())
            .copied();
        // L-TABROW: a tab without text whose stop reaches the right edge
        // opens a new line and starts again from there. The paragraph's
        // last tab stays when its stop lies farther from the line's left
        // edge than the text area is wide.
        if let (Some(area_tw), Some(stop)) = (grid_row_tw, left_stop) {
            let blank = post_chunks.iter().all(|chunk| {
                chunk.text.trim().is_empty()
                    && chunk.image_slot.is_none()
                    && chunk.checkbox.is_none()
            });
            let last = group_index + 1 == groups.len()
                && post_chunks.iter().all(|chunk| chunk.text.is_empty());
            let reach_tw = margin_left_tw + stop.position.get() - box_left_tw;
            let own = walk.pilcrow_metrics_of(tab_chunk.run, table)?;
            if blank && reach_tw >= cur_flow.box_width_tw && !(last && reach_tw > area_tw) {
                cur_flow.metrics = match mark {
                    Some(mark) if is_mark(mark, line_metrics) => tab_row.unwrap_or(own),
                    _ => line_metrics,
                };
                if !metrics_flushed {
                    cur_composed.width_pt = pen_pt;
                    cur_composed.centre_pt = Some(pen_pt);
                }
                metrics_flushed = true;
                tab_row = Some(own);
                let (mut flow, line) = walk.pilcrow(table)?;
                flow.box_left_tw = cont_left_tw;
                flow.box_width_tw = cont_width_tw;
                mark = Some(flow.metrics);
                for (_, line) in pairs.iter_mut().chain(&mut wrapped_conts) {
                    line.last_line = false;
                }
                pairs.append(&mut wrapped_conts);
                pairs.push((flow, line));
                box_left_tw = margin_left_tw + cont_left_tw;
                let first_stop_tw = left_stops
                    .iter()
                    .map(|stop| stop.position.get() - cont_left_tw)
                    .filter(|reach_tw| *reach_tw > 0)
                    .min()
                    .unwrap_or(0);
                pen_pt = f64::from(first_stop_tw) / 20.0;
                group_index += 1;
                continue;
            }
            tab_row = Some(tab_row.map_or(own, |tabs| merge_metrics(tabs, own)));
        }
        // The center and right candidates compute ahead of the chain
        // (pure lookups - the original short-circuit order kept them
        // behind the left branch's `continue`, the while-form hoists
        // them; identical selection).
        let center_stop = center_stops
            .iter()
            .filter(|stop| margin_left_tw + stop.position.get() > pen_tw)
            .min_by_key(|stop| stop.position.get())
            .copied();
        let right_stop = right_stops
            .iter()
            .filter(|stop| margin_left_tw + stop.position.get() > pen_tw)
            .min_by_key(|stop| stop.position.get())
            .copied();
        // The aligned placement needs a stop right of the pen whose
        // post start the pen has not passed; everything else
        // degenerates to the zero-advance glue.
        // L-ENDHANG (R-05): the blanks that end the paragraph hang.
        let ends = group_index + 1 == groups.len() && walk.alignment != Alignment::Justify;
        let end_width_pt = match &post {
            Some((shaped, line)) if ends => line_end_pt(shaped, line, &post_marks),
            _ => post_width_pt,
        };
        let aligned = right_stop.and_then(|stop| {
            let stop_x_tw = margin_left_tw + stop.position.get();
            let post_start_tw = stop_x_tw - round_twips(end_width_pt);
            (pen_tw <= post_start_tw).then_some((stop_x_tw, post_start_tw, stop))
        });
        // L-CELLTAB (R-34): a nearer center or right stop serves first.
        let center_stop = center_stop.filter(|center| {
            !aligned.is_some_and(|(_, _, stop)| stop.position.get() < center.position.get())
        });
        let left_stop = left_stop.filter(|left| {
            let nearer = |stop: TabStop| stop.position.get() < left.position.get();
            !center_stop.is_some_and(nearer) && !aligned.is_some_and(|(_, _, stop)| nearer(stop))
        });
        let by_right = left_stop.is_none() && center_stop.is_none() && aligned.is_some();
        if let Some(stop) = left_stop {
            let stop_x_tw = margin_left_tw + stop.position.get();
            if let Some((shaped, _unbroken)) = &post {
                let stop_rel_tw = stop_x_tw - box_left_tw;
                let avail_first_pt =
                    (f64::from(cur_flow.box_width_tw) - f64::from(stop_rel_tw)) / 20.0;
                // L-NBSPGLUE (re-diagnosis): the tab post may end the
                // paragraph's flow - the tail machine follows the
                // walk's gates (zero census carriers take the tab
                // path; the C3c wrapped post is the only break here).
                // L-TABSQUEEZE (R-03): the line of the tab keeps its
                // natural spaces, the following ones squeeze.
                let broken = break_after_tab(
                    walk,
                    shaped,
                    avail_first_pt.max(1.0),
                    f64::from(cont_width_tw) / 20.0,
                );
                let (first, rest) = broken
                    .split_first()
                    .expect("break_lines returns at least one line");
                if first.break_kind == shaping::BreakKind::EmergencyCut {
                    // L-TAB-EOFL (G3 lotto 29, `TMP\g3\workbook\verbale.md`
                    // §8 + the probes `TMP\g3\wt-ltabeofl\probe_eofl*.py`):
                    // a stop that leaves the post's first word no room
                    // SPEAKS THE LINE BREAK. LibreOffice closes the line
                    // BEFORE the tab - never an emergency cut into the
                    // remainder, never a narrowed continuation thread
                    // (the workbook's 94-vs-73-page defect: the 138-tw
                    // thread wrapped every later line at one to two
                    // characters). The pre line keeps its own ink width
                    // and metrics; the tab RE-SERVES at caporiga on the
                    // continuation lines.
                    cur_composed.last_line = false;
                    cur_flow.metrics = line_metrics;
                    cur_composed.width_pt = pen_pt;
                    cur_composed.centre_pt = Some(pen_pt);
                    metrics_flushed = true;
                    mark = None;
                    moved = true;
                    // The re-serve: the nearest left stop ahead of the
                    // thread box left (the grid's 720 - the golden
                    // 'children' at x 92.8); a stop that STILL cannot
                    // host the first word drops the tab (the
                    // zero-advance degeneration of T18c - probe d1: the
                    // declared 9000 leaves 'Know' flowing at caporiga,
                    // x 56.8). The stop positions and the thread box
                    // are margin-relative (the LineFlow convention);
                    // the anchor offset reads in the served line's own
                    // box space.
                    let reserve_pos_tw = left_stops
                        .iter()
                        .filter(|stop| stop.position.get() > cont_left_tw)
                        .min_by_key(|stop| stop.position.get())
                        .map(|stop| stop.position.get());
                    let stop_rel_cont_tw = reserve_pos_tw.map_or(0, |pos| pos - cont_left_tw);
                    let reserve_room_pt =
                        (f64::from(cont_width_tw) - f64::from(stop_rel_cont_tw)) / 20.0;
                    let reserved = break_after_tab(
                        walk,
                        shaped,
                        reserve_room_pt.max(1.0),
                        f64::from(cont_width_tw) / 20.0,
                    );
                    let anchored = reserve_pos_tw.is_some()
                        && reserved.first().is_some_and(|line| {
                            line.break_kind != shaping::BreakKind::EmergencyCut
                        });
                    let served = if anchored {
                        reserved
                    } else {
                        shaped.break_lines_tail_glue_with(
                            f64::from(cont_width_tw) / 20.0,
                            f64::from(cont_width_tw) / 20.0,
                            walk.compression(),
                            walk.tail_glue(true),
                        )
                    };
                    // Every served line flows at the paragraph's own
                    // thread box - the wrap box of EVERY line stays the
                    // filo (the measured law); the anchored first line
                    // begins at the re-served stop.
                    let last_index = served.len() - 1;
                    for (index, line) in served.iter().enumerate() {
                        let post_runs = drawn_runs(shaped, line, &post_line_runs);
                        let mut cont = ComposedLine {
                            centre_pt: None,
                            alignment: cur_composed.alignment,
                            last_line: index == last_index,
                            compressed: line.compressed,
                            marker: None,
                            anchors: Vec::new(),
                            runs: post_runs.clone(),
                            glyphs: Vec::new(),
                            actual: Vec::new(),
                            uses: Vec::new(),
                            images: Vec::new(),
                            math: Vec::new(),
                            width_pt: line.width_pt,
                            checkboxes: Vec::new(),
                        };
                        let (glyphs, spans, uses) =
                            collect_glyphs(shaped, line, 0, &post_runs, table)?;
                        cont.checkboxes = checkbox_marks(&glyphs, 0, 0, &post_marks);
                        cont.glyphs = glyphs;
                        cont.actual = spans;
                        cont.uses = uses;
                        if index == 0 && anchored {
                            cont.anchors.push(LineAnchor {
                                glyph_index: 0,
                                x_offset_tw: stop_rel_cont_tw,
                            });
                        }
                        pending.push((
                            LineFlow {
                                metrics: line.metrics,
                                box_left_tw: cont_left_tw,
                                box_width_tw: cont_width_tw,
                                page_break_after: false,
                                column_break_after: false,
                                image_height_tw: None,
                            },
                            cont,
                        ));
                    }
                    // The pen resumes at the last served line's ink end
                    // (relative to the cursor's box - a following group
                    // serves on that line, the probe d1 shape). The
                    // pre line's metrics are already flushed above; the
                    // served lines carry their own, so this iteration
                    // skips the metrics write-back below.
                    let origin_tw = if anchored && served.len() == 1 {
                        stop_rel_cont_tw
                    } else {
                        0
                    };
                    pen_pt = f64::from(origin_tw) / 20.0
                        + served.last().map_or(0.0, |line| line.width_pt);
                } else {
                    // C3c (G3, law L-TABWRAP, measured on the
                    // CSL-BIBLIOGRAPHY references of L2-035 p2 and the
                    // plain tab probe): the post of a LEFT stop WRAPS.
                    // The first line fits from the stop to the
                    // thread's right edge (the anchor keeps the stop
                    // law), the continuation lines flow as ordinary
                    // paragraph lines at the paragraph's own box (the
                    // probe: continuation at the filo; L2-035's
                    // Bibliography style: continuation at the
                    // `w:ind left`). A post that fits entirely stays
                    // on ONE line - the letters' short Oggetto posts
                    // keep the frozen behavior byte-identically.
                    let start = push_post(
                        cur_composed,
                        table,
                        shaped,
                        first,
                        &post_line_runs,
                        &post_marks,
                    )?;
                    cur_composed.anchors.push(LineAnchor {
                        glyph_index: start,
                        x_offset_tw: stop_rel_tw,
                    });
                    line_metrics = merge_ink(&mut mark, line_metrics, first.metrics);
                    // C3c (G3, law L-STYLETABS - the L4-149 TOC shape):
                    // the pen resumes at the post's INK END. A following
                    // tab in the same paragraph (the toc entry's right
                    // leader after the left stop) must fill from after
                    // the text, never from the stop itself - the
                    // measured LO geometry: the dots start at the ink
                    // end of "manual" (x185.2), not at the 440 stop
                    // (x92.8). The single-tab frozen shapes never read
                    // the pen after the post (byte-immune).
                    pen_pt = f64::from(stop_rel_tw) / 20.0 + first.width_pt;
                    if !rest.is_empty() {
                        // The wrapped line's width covers the first
                        // post line's ink; the frozen single-line path
                        // keeps the legacy pen (the stop edge).
                        // The pre line is no longer the paragraph's
                        // last: the justify exemption moves to the
                        // final continuation.
                        cur_composed.last_line = false;
                        let conts = continuation_lines(
                            shaped,
                            rest,
                            cur_composed.alignment,
                            (&post_line_runs, &post_marks),
                            (cont_left_tw, cont_width_tw),
                            table,
                        )?;
                        wrapped_last = conts.last().map(|(_, line)| (line.width_pt, cont_left_tw));
                        wrapped_conts.extend(conts);
                    }
                }
            }
            // T30e: the image chunk of the post rides the line AT
            // the stop (the letter's signature shape) - the bottom
            // on the baseline, the ascent grown to the image height
            // (the T19 law), the pen past its width. L-TAB-EOFL: an
            // end-of-line tab owns its post chunks on the served
            // lines (a declared lacuna - zero image posts measured
            // under the law; the census owns the count).
            if !moved {
                for chunk in post_chunks {
                    if let Some((index, width_tw, height_tw)) = chunk.image_slot {
                        cur_composed.images.push(LineImage {
                            image: index,
                            width_tw,
                            height_tw,
                            x_offset_tw: Some(stop_x_tw - box_left_tw),
                            in_row: None,
                            // T31q-A2 declared lacuna: the tab-flow
                            // placement measures AT the stop (T30e,
                            // golden-identical on the letter); the wrap
                            // distance does not shift it.
                            dist_left_tw: 0,
                            dist_right_tw: 0,
                            // L-SRCRECT declared lacuna: the tab-flow
                            // image slot carries no crop (zero measured
                            // instances in the park).
                            crop: None,
                        });
                        line_metrics = merge_metrics(
                            line_metrics,
                            LineMetrics {
                                ascent_pt: f64::from(height_tw) / 20.0,
                                ambient_ascent_pt: 0.0,
                                descent_pt: 0.0,
                                single_tw: 0,
                                blank_single_tw: 0,
                            },
                        );
                        pen_pt = f64::from(stop_x_tw - box_left_tw + width_tw) / 20.0;
                    }
                }
                // The pen resumes at the stop.
                pen_pt = pen_pt.max(f64::from(stop_x_tw - box_left_tw) / 20.0);
            }
        } else if let Some(stop) = center_stop {
            // L-CENTERTAB (R-05): the text gives way to what stands before
            // the tab, and wraps when the rest of the line cannot hold it.
            let stop_x_tw = margin_left_tw + stop.position.get();
            let start_of = |width_pt: f64| (stop_x_tw - round_twips(width_pt / 2.0)).max(pen_tw);
            let mut end_pt =
                f64::from(start_of(post_width_pt) - box_left_tw) / 20.0 + post_width_pt;
            if let Some((shaped, whole)) = &post {
                let room_pt = f64::from(cur_flow.box_width_tw - (pen_tw - box_left_tw)) / 20.0;
                let cont_pt = f64::from(cont_width_tw) / 20.0;
                let broken = if post_width_pt > room_pt {
                    break_after_tab(walk, shaped, room_pt.max(1.0), cont_pt)
                } else {
                    Vec::new()
                };
                let (line, rest) = match broken.split_first() {
                    Some((first, rest)) if first.break_kind != shaping::BreakKind::EmergencyCut => {
                        (first, rest)
                    }
                    _ => (whole, &[][..]),
                };
                // The blanks that end the paragraph hang, unless justified.
                let ends =
                    group_index + 1 == groups.len() && cur_composed.alignment != Alignment::Justify;
                let start_tw = start_of(if ends {
                    line_end_pt(shaped, line, &post_marks)
                } else {
                    line.width_pt
                });
                let start = push_post(
                    cur_composed,
                    table,
                    shaped,
                    line,
                    &post_line_runs,
                    &post_marks,
                )?;
                cur_composed.anchors.push(LineAnchor {
                    glyph_index: start,
                    x_offset_tw: start_tw - box_left_tw,
                });
                line_metrics = merge_ink(&mut mark, line_metrics, line.metrics);
                end_pt = f64::from(start_tw - box_left_tw) / 20.0 + line.width_pt;
                if !rest.is_empty() {
                    cur_composed.last_line = false;
                    let conts = continuation_lines(
                        shaped,
                        rest,
                        cur_composed.alignment,
                        (&post_line_runs, &post_marks),
                        (cont_left_tw, cont_width_tw),
                        table,
                    )?;
                    wrapped_last = conts.last().map(|(_, line)| (line.width_pt, cont_left_tw));
                    wrapped_conts.extend(conts);
                }
            }
            // The pen resumes at the end of the text.
            pen_pt = end_pt;
        } else {
            match aligned {
                Some((stop_x_tw, post_start_tw, stop)) => {
                    // The leader: real '.' glyphs in the tab run's
                    // face, from the pen forward - only the dot leader
                    // (every other variety is a declared lacuna that
                    // aligns without ink). Two T25 laws share the same
                    // span: the COUNT `n = (W - 2) div g` with g the
                    // natural pitch floored to whole twips (a float
                    // floor against the exact pitch, e.g. 55.44 tw,
                    // systematically drops the dot LibreOffice draws),
                    // and the FILL pitch below.
                    let w_tw = post_start_tw - pen_tw;
                    let g_tw = (pitch_pt * 20.0) as i32;
                    let n = if g_tw > 0 {
                        w_tw.checked_sub(2).map_or(0, |span| (span / g_tw) as usize)
                    } else {
                        0
                    };
                    if stop.leader == Some(docx_model::TabLeader::Dots) && n > 0 {
                        // The fill law (T25 sonde 10y/10z/10z2, refined by
                        // L-LEADGAP on the G3 TOC docs): the dots advance
                        // an integer per-mille of the run size relative to
                        // the floored natural width W_int - the kern s
                        // keeps the last-dot-to-post gap within
                        // (c - 1, c + 1] per-mille per dot (c = 0.578, the
                        // measured plateau offset): a two-per-mille plateau
                        // holds the natural floored pitch, compression
                        // below it (the Calibri TOCs measure s = -1/-2),
                        // stretch above it (the G3 TOC fonts, gap up to
                        // ~1.6 pt). The T25 round fill closed the gap to
                        // ~0.1 pt and crossed pdftotext's space threshold
                        // against LibreOffice on every TOC-heavy doc.
                        let size_pt = tab_line_run.size_pt;
                        // The floored natural width W_int in per-mille,
                        // from the integer font units - never from the
                        // float advance (252 units at 11 pt floor to
                        // 251.999...9 and drop a per-mille; the T25
                        // count-law lesson applied to the fill).
                        let w_int = f64::from(glyph_width_units(
                            dot_data.advance_units,
                            tab_line_run.units_per_em,
                        ));
                        let d = w_tw as f64 * 50.0 / (size_pt * n as f64) - w_int;
                        let u = d - LEADER_FILL_OFFSET_PM;
                        let mut kern = u.ceil();
                        if u > 0.0 {
                            kern -= 1.0;
                        }
                        let pitch_pm = w_int + kern;
                        let fill_pt = pitch_pm * size_pt / 1000.0;
                        let leader_run = cur_composed.runs.len();
                        cur_composed.runs.push(tab_line_run);
                        cur_composed.anchors.push(LineAnchor {
                            glyph_index: cur_composed.glyphs.len(),
                            x_offset_tw: pen_tw - box_left_tw,
                        });
                        for _ in 0..n {
                            cur_composed.glyphs.push(LineGlyph {
                                id: dot_id,
                                advance_pt: fill_pt,
                                run: leader_run,
                                stretchable: false,
                                advance_units: dot_data.advance_units,
                                x_offset_pt: 0.0,
                                gap_tw: 0,
                                east_asian: false,
                            });
                        }
                    }
                    // The post, right-aligned with its right edge at
                    // the stop.
                    if let Some((shaped, line)) = &post {
                        let start = push_post(
                            cur_composed,
                            table,
                            shaped,
                            line,
                            &post_line_runs,
                            &post_marks,
                        )?;
                        cur_composed.anchors.push(LineAnchor {
                            glyph_index: start,
                            x_offset_tw: post_start_tw - box_left_tw,
                        });
                        line_metrics = merge_ink(&mut mark, line_metrics, line.metrics);
                    }
                    // The pen resumes at the stop - the post's right
                    // edge.
                    pen_pt = f64::from(stop_x_tw - box_left_tw) / 20.0;
                }
                None => {
                    // G3 (batch 13, law L-HFTAB): a tab that passes every
                    // declared stop (no left, center or right stop right
                    // of the pen) reads the DEFAULT GRID - the pen
                    // advances to the next `defaultTabStop` multiple and
                    // the post BEGINS there (the T30e left semantics;
                    // sonda u03/u04 and the L4-081 golden: center, right,
                    // then six 720 steps to 12960). The frozen body and
                    // textbox shapes pass `None` and keep the
                    // degeneration below.
                    if let Some(step) = grid_tw.filter(|_| right_stop.is_none()) {
                        let k = (pen_tw - margin_left_tw).div_euclid(step) + 1;
                        let stop_x_tw = margin_left_tw + k * step;
                        if let Some((shaped, line)) = &post {
                            let start = push_post(
                                cur_composed,
                                table,
                                shaped,
                                line,
                                &post_line_runs,
                                &post_marks,
                            )?;
                            cur_composed.anchors.push(LineAnchor {
                                glyph_index: start,
                                x_offset_tw: stop_x_tw - box_left_tw,
                            });
                            line_metrics = merge_ink(&mut mark, line_metrics, line.metrics);
                            pen_pt = f64::from(stop_x_tw - box_left_tw) / 20.0 + post_width_pt;
                        } else {
                            pen_pt = f64::from(stop_x_tw - box_left_tw) / 20.0;
                        }
                    } else {
                        // The zero-advance degeneration: no leader, the
                        // post glued right after the pre ink. T30e: an
                        // image post glues at the pen the same way.
                        if let Some((shaped, line)) = &post {
                            let start = push_post(
                                cur_composed,
                                table,
                                shaped,
                                line,
                                &post_line_runs,
                                &post_marks,
                            )?;
                            cur_composed.anchors.push(LineAnchor {
                                glyph_index: start,
                                x_offset_tw: pen_tw - box_left_tw,
                            });
                            line_metrics = merge_ink(&mut mark, line_metrics, line.metrics);
                        }
                        for chunk in post_chunks {
                            if let Some((index, width_tw, height_tw)) = chunk.image_slot {
                                cur_composed.images.push(LineImage {
                                    image: index,
                                    width_tw,
                                    height_tw,
                                    x_offset_tw: Some(pen_tw - box_left_tw),
                                    in_row: None,
                                    // T31q-A2 declared lacuna: see the
                                    // left-stop site above.
                                    dist_left_tw: 0,
                                    dist_right_tw: 0,
                                    // L-SRCRECT declared lacuna: see the
                                    // left-stop site above.
                                    crop: None,
                                });
                                line_metrics = merge_metrics(
                                    line_metrics,
                                    LineMetrics {
                                        ascent_pt: f64::from(height_tw) / 20.0,
                                        ambient_ascent_pt: 0.0,
                                        descent_pt: 0.0,
                                        single_tw: 0,
                                        blank_single_tw: 0,
                                    },
                                );
                                pen_pt += f64::from(width_tw) / 20.0;
                            }
                        }
                        pen_pt += post_width_pt;
                    }
                }
            }
        }
        // A right stop leaves the pen at the end of the ink already; the
        // blanks after a tab count when nothing else follows it.
        let blank = post_chunks.iter().all(|chunk| chunk.text.trim().is_empty());
        hang_pt = if by_right || blank || !wrapped_conts.is_empty() {
            0.0
        } else {
            post_width_pt - end_width_pt
        };
        // The line's metrics write-back: the pre line's accumulator
        // until the flow moves, the cursor line's own afterwards
        // (the moved iteration flushed the pre line inside the EOFL
        // branch - its served lines carry their own metrics).
        if !moved {
            if metrics_flushed {
                cur_flow.metrics = line_metrics;
            } else {
                metrics = line_metrics;
            }
        }
        // L-TAB-EOFL: the move appends the pending continuation
        // lines to the flow - after this iteration's borrows close.
        // Any C3c wrapped continuations of EARLIER groups join first
        // (document order), and the previous last line loses the
        // justify exemption to the incoming lines.
        if moved {
            if let Some((_, line)) = pairs.last_mut() {
                line.last_line = false;
            }
            pairs.append(&mut wrapped_conts);
            if let Some((_, line)) = pairs.last_mut() {
                line.last_line = false;
            }
            pairs.append(&mut pending);
            // The cursor follows (page coordinates - the stop
            // arithmetic of a following group serves on the new last
            // line, probe d1's second tab measured mid-continuation):
            // the thread box left is margin-relative, the group
            // arithmetic page.
            box_left_tw = margin_left_tw + cont_left_tw;
        }
        group_index += 1;
    }
    if !metrics_flushed {
        let (flow, composed) = pairs
            .last_mut()
            .expect("compose_segment returns at least the pilcrow");
        flow.metrics = metrics;
        composed.width_pt = pen_pt;
        // The tabs count, whatever the text before them measured.
        if !groups.is_empty() {
            composed.centre_pt = Some(pen_pt - hang_pt);
        }
    }
    // C3c (L-TABWRAP): the wrapped continuations join the flow in
    // document order (a multi-tab paragraph whose FIRST tab wraps
    // places its continuations after the whole tab group - a
    // declared lacuna, zero instances in the park).
    pairs.append(&mut wrapped_conts);
    Ok(pairs)
}

/// Appends one unbreakable tab post onto the line under decoration
/// (T18c): the run indices remap onto the line's run table, the
/// clusters keep their stretchable flag (the anchored span never
/// stretches - the place law guards it) and the glyphs note into
/// the font maps like every placed glyph. Returns the glyph index
/// the post starts at - the caller's anchor.
fn push_post(
    composed: &mut ComposedLine,
    table: &mut FontTable,
    shaped: &ShapedText,
    line: &shaping::Line,
    line_runs: &[LineRun],
    marks: &RunMarks,
) -> Result<usize, EngineError> {
    let run_offset = composed.runs.len();
    let line_runs = drawn_runs(shaped, line, line_runs);
    let start = composed.glyphs.len();
    let (glyphs, spans, uses) = collect_glyphs(shaped, line, run_offset, &line_runs, table)?;
    composed.runs.extend(line_runs);
    composed
        .checkboxes
        .extend(checkbox_marks(&glyphs, start, run_offset, marks));
    composed.glyphs.extend(glyphs);
    // The post's spans address the post's own glyphs: shift them
    // onto the line's index space.
    for mut span in spans {
        span.start += start;
        span.end += start;
        composed.actual.push(span);
    }
    // The post's label uses address the post's own glyphs too
    // (fix4): same shift.
    for mut used in uses {
        used.index += start;
        composed.uses.push(used);
    }
    Ok(start)
}

/// The shared glyph walk of every composed line (T22g): collects
/// the `LineGlyph`s of one broken line, notes the font maps and
/// returns the ActualText spans of the `ccmp` decompositions plus
/// the label uses of the line (fix4: every naked glyph and every
/// group, the input of the label race).
///
/// The decomposition law: a group - a base plus its combining marks
/// sharing one cluster - carries NO ToUnicode entry; the render
/// wraps it in a `/Span<</ActualText<cluster>>>` instead, the mirror
/// of the golden master (probe `TMP\t22\fix3\loprobe.py`: the
/// reference CMaps leave the mark cid unmapped and poppler extracts
/// the NFC cluster from the span). In the byte-range walk the base
/// of a group carries an empty cluster and the final member carries
/// the whole cluster text. A group never splits across lines: the
/// R-03 par. 4.4 emergency cut advances while the piece fits and a
/// zero-advance mark always fits after its base.
///
/// `run_base` offsets the glyph run indices (the tab post appends
/// onto a line that already owns runs); `runs` resolves the font of
/// `data.run`.
/// The collected half of one composed line (T22g): the glyphs, the
/// ActualText spans of the `ccmp` decompositions and the label uses
/// (fix4).
type CollectedLine = (Vec<LineGlyph>, Vec<LineActualSpan>, Vec<LineUse>);

/// The runs of one line, where a run of spaces with text after it draws
/// like any other (law L-INNERSPACE, R-03).
fn drawn_runs(shaped: &ShapedText, broken: &shaping::Line, runs: &[LineRun]) -> Vec<LineRun> {
    let mut runs = runs.to_vec();
    let glyphs = || (broken.glyph_start..broken.glyph_end).map(|index| shaped.glyph(index));
    let last_ink = glyphs()
        .filter(|glyph| !runs[glyph.run].zero_ink && !is_space_cluster(glyph.cluster))
        .map(|glyph| glyph.run)
        .next_back();
    for glyph in glyphs() {
        if is_space_cluster(glyph.cluster) && last_ink.is_some_and(|last| glyph.run < last) {
            runs[glyph.run].zero_ink = false;
        }
    }
    runs
}

fn collect_glyphs(
    shaped: &ShapedText,
    broken: &shaping::Line,
    run_base: usize,
    runs: &[LineRun],
    table: &mut FontTable,
) -> Result<CollectedLine, EngineError> {
    let mut glyphs = Vec::with_capacity(broken.glyph_end - broken.glyph_start);
    let mut actual = Vec::new();
    let mut uses = Vec::new();
    // The line-glyph index where the open decomposition group
    // started, if one is open.
    let mut group_start: Option<usize> = None;
    for index in broken.glyph_start..broken.glyph_end {
        let data = shaped.glyph(index);
        let id = u16::try_from(data.id).map_err(|_| {
            EngineError::Incoherent(format!("glyph id {} exceeds the u16 face range", data.id))
        })?;
        let run = &runs[data.run];
        glyphs.push(LineGlyph {
            id,
            advance_pt: data.advance_pt,
            run: run_base + data.run,
            stretchable: is_space_cluster(data.cluster),
            advance_units: data.advance_units,
            x_offset_pt: data.x_offset_pt,
            gap_tw: if index + 1 < broken.glyph_end {
                round_twips(data.script_gap_pt)
            } else {
                0
            } - if data.tracking_held {
                run.tracking_tw
            } else {
                0
            },
            east_asian: data
                .cluster
                .chars()
                .next()
                .is_some_and(shaping::is_justified_east_asian),
        });
        // L-ZEROINK (G3, `TMP\g3\diag-geom\verbale.md` LEGGE 2): the
        // spaces-only run draws no ink. Its glyph keeps its line slot
        // (the placement pen reads the advance) but carries no
        // ToUnicode entry, no /W width and no label use - the race
        // walks painted uses only, and the reference emits no text
        // op for the lone spaces.
        if run.zero_ink {
            continue;
        }
        if data.cluster.is_empty() {
            // A non-final member of a decomposition group: the next
            // glyph shares this cluster, so the group opens here (or
            // continues - several marks can follow one base).
            group_start.get_or_insert(glyphs.len() - 1);
            table.note_width(run.font, id, data.advance_units, run.units_per_em);
        } else if let Some(start) = group_start.take() {
            // The final member carries the cluster text: the span
            // owns the group's text channel, no ToUnicode entry. The
            // group is one label use (fix4): its base carries the
            // cluster text.
            actual.push(LineActualSpan {
                start,
                end: glyphs.len(),
                text: data.cluster.to_string(),
            });
            uses.push(LineUse {
                index: start,
                text: data.cluster.to_string(),
            });
            table.note_width(run.font, id, data.advance_units, run.units_per_em);
        } else {
            // A naked glyph: one label use of its own (fix4).
            uses.push(LineUse {
                index: glyphs.len() - 1,
                text: data.cluster.to_string(),
            });
            table.note(
                run.font,
                id,
                data.cluster,
                data.advance_units,
                run.units_per_em,
            );
        }
    }
    if let (Some(hyphen), Some(last)) = (broken.hyphen, glyphs.last().cloned()) {
        let id = u16::try_from(hyphen.glyph).map_err(|_| {
            EngineError::Incoherent(format!(
                "glyph id {} exceeds the u16 face range",
                hyphen.glyph
            ))
        })?;
        let run = &runs[last.run - run_base];
        table.note(run.font, id, "-", hyphen.advance_units, run.units_per_em);
        uses.push(LineUse {
            index: glyphs.len(),
            text: "-".to_string(),
        });
        glyphs.push(LineGlyph {
            id,
            advance_pt: hyphen.advance_pt,
            advance_units: hyphen.advance_units,
            stretchable: false,
            x_offset_pt: 0.0,
            gap_tw: 0,
            east_asian: false,
            ..last
        });
    }
    Ok((glyphs, actual, uses))
}

/// Whether a cluster is plain spaces (U+0020): the justify stretch
/// target. NBSP is kept in the line but never stretched.
fn is_space_cluster(cluster: &str) -> bool {
    !cluster.is_empty() && cluster.chars().all(|c| c == ' ')
}

/// The inter-paragraph boundary state of a textbox walk (G3 lotto 33,
/// the L-TXBX-BOUNDARY + L-TXBX-PARAFTER semantic merge): the
/// departing paragraph's exit - its last line's real metrics (the
/// break's pilcrow for a break-only paragraph, the mark-probed
/// pilcrow for an empty one), its resolved line rule and after, its
/// contextualSpacing flag and style id. The arriving paragraph's
/// first line steps through the unified boundary law:
/// `box_boundary_step_tw(rule, single) + max(after, before)` with
/// the body's contextualSpacing suppressions (T16a + L-CTX-BEFORE).
#[derive(Debug, Clone)]
struct BoxBoundary {
    metrics: LineMetrics,
    rule: LineRule,
    after_tw: i32,
    contextual: bool,
    style_id: Option<String>,
}

/// Compose a VML textbox (T22e): shape and break its paragraphs into
/// lines within the textbox width. Returns composed lines with glyphs
/// for rendering (baselines relative to textbox top, top-down, in twips).
/// L-ROUNDRECT-INSET (famiglia Y, verbale `TMP\yconst\`): a roundRect
/// box insets its first baseline by the corner radius, measured on the
/// L5-196 minimal as `r * (1 - sqrt(1/2))`, `r = min(w,h) * adj / 100000`.
/// The rect preset (no adj) keeps the zero inset.
fn corner_inset_tw(position: &docx_model::TextboxPosition) -> i32 {
    (corner_radius(position) * (1.0 - 0.5_f64.sqrt())).round() as i32
}

/// L-ROUNDBOX (R-29): the corner radius of a round box, in twips: the
/// adj share of the short side, at most half of it; 0 for a rect.
fn corner_radius(position: &docx_model::TextboxPosition) -> f64 {
    let adj = position.round_adj.unwrap_or(0).min(50_000);
    let short = position.width_tw.min(position.height_tw).max(0) as f64;
    short * f64::from(adj) / 100_000.0
}

fn corner_radius_tw(position: &docx_model::TextboxPosition) -> i32 {
    corner_radius(position).round() as i32
}

/// Whether every run of a box is text the box measures: a picture or a
/// nested shape it skips would make the box too short (L-BOXGROW).
fn holds_only_text(textbox: &docx_model::Textbox) -> bool {
    textbox.blocks.iter().all(|block| match block {
        docx_model::Block::Paragraph(para) => para.runs.iter().all(|run| {
            !run.content.iter().any(|content| {
                matches!(
                    content,
                    RunContent::Image(_) | RunContent::Textbox(_) | RunContent::Math(_)
                )
            })
        }),
        _ => false,
    })
}

/// The lines of a box, and the height they need when the box fits its
/// text (0 for a fixed box).
#[allow(clippy::too_many_arguments)]
fn compose_textbox(
    textbox: &docx_model::Textbox,
    section: usize,
    styles: &Styles,
    shaper: &Shaper,
    store: &FontStore,
    table: &mut FontTable,
    package: &Package,
    images: &mut ImageTable,
    fallback_reasons: &mut Vec<FallbackReason>,
    // G3 (law L-TBLIND-UNIFIED): the document's legacy
    // compatibility gate - the textbox tables follow it like the
    // body ones.
    legacy_cellmar: bool,
    // L-NBSPGLUE (re-diagnosis): the document's modern-mode gate -
    // the box paragraphs' end-of-flow tails may take the glue
    // machine.
    glue_modern: bool,
    // L-CELL-COMPRESS (T31x): the explicit >= 15 gate for the cell budget.
    cell_compression: bool,
    // L-TXBX-MARK (G3): the document's default tab stop - the
    // numbering pen law (L-NUMTAB) reads it like the body walk's.
    default_tab_stop: Option<u32>,
    // The page's field values when a header or footer part carries the
    // box.
    values: Option<&FieldValues>,
    // The width of the page text: a box that does not wrap stops there.
    area_tw: i32,
) -> Result<(Vec<TextboxLine>, i32), EngineError> {
    // L-BOXNOWRAP (R-29): the box takes the width of its text, laid out in
    // the page text first.
    let mut widened = None;
    if textbox.position.no_wrap && holds_only_text(textbox) {
        let mut roomy = textbox.clone();
        let position = &mut roomy.position;
        let insets_tw = position.inset_left_tw + position.inset_right_tw;
        position.no_wrap = false;
        position.fits_text = true;
        position.width_tw = position.width_tw.max(area_tw + insets_tw);
        let (lines, _) = compose_textbox(
            &roomy,
            section,
            styles,
            shaper,
            store,
            table,
            package,
            images,
            &mut Vec::new(),
            legacy_cellmar,
            glue_modern,
            cell_compression,
            default_tab_stop,
            values,
            area_tw,
        )?;
        let longest_tw = lines
            .iter()
            .map(|line| line.box_left_tw + (line.line.width_pt * 20.0).ceil() as i32)
            .max()
            .unwrap_or(0);
        roomy.position = textbox.position.clone();
        roomy.position.width_tw = (longest_tw + insets_tw).max(textbox.position.width_tw);
        widened = Some(roomy);
    }
    let textbox = widened.as_ref().unwrap_or(textbox);
    // The content box (T22f second cycle, mkt-10 geometry
    // diagnosis): the text wraps at the box width minus the VML
    // insets (LO wraps at 200 - 5.85 - 5.85 = 188.3 pt) and the
    // first baseline sits at the top inset. A round corner narrows
    // the room on every side (L-ROUNDBOX).
    let corner_tw = corner_inset_tw(&textbox.position);
    let wrap_width_tw = (textbox.position.width_tw
        - textbox.position.inset_left_tw
        - textbox.position.inset_right_tw
        - 2 * corner_tw)
        .max(1);
    let wrap_width_pt = wrap_width_tw as f64 / 20.0;
    let top_inset_tw = textbox.position.inset_top_tw + corner_tw;

    let mut composed_lines = Vec::new();
    let mut current_baseline_tw = top_inset_tw;
    // G3 (law L-ANCHOR-TXBX): the box's first line still owes its
    // seat - one effective ascent below the top inset, a normal
    // first line (the golden's L5-186 title box: tIns 3.6 + the
    // 45.04 pt ascent of its own 48 pt first line; the mkt-10
    // carrier measured the old "baseline at the inset" reading only
    // because its host pilcrow and its box first line share the
    // metrics, the two errors cancelling on the text).
    let mut box_first_line = true;
    // G3 (law L-TXBX-TBL): the running content bottom of the box -
    // a table block anchors its top there (the fondo inchiostro law
    // the part tables follow, `HfTableGroup` ascent 0), the first
    // block at the top inset.
    let mut flow_bottom_tw = top_inset_tw;
    // The exit of a table block: the first line after it anchors at
    // the table bottom plus its own ascent (the body's exit law).
    let mut table_bottom: Option<i32> = None;

    // L-TXBX-MARK (G3, the A4 lacuna L-TXBX-PAR declared): the
    // BOX's own numbering services - one local counter map per
    // textbox (the part precedent: a box's sequences never join the
    // body's document-wide counters, declared unmeasured on the
    // golden), shared by the box's paragraphs AND its tables. The
    // default tab stop arrives from the document (the body's L-NUMTAB
    // law reads the same value).
    let mut box_counters: HashMap<u32, BTreeMap<u32, u32>> = HashMap::new();
    let mut box_resets: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut box_numbering = CellNumbering {
        counters: &mut box_counters,
        fired_resets: &mut box_resets,
        reasons: Vec::new(),
        location: "textbox".to_string(),
        default_tab_stop,
        // Declared gap: the settings do not reach the text boxes.
        html_space: HtmlSpace {
            tw: 280,
            sum: false,
        },
    };
    // G3 (lotto 33, laws L-TXBX-BOUNDARY + L-TXBX-PARAFTER unified -
    // the semantic merge of the two parallel developments of the same
    // mechanism): the inter-paragraph boundary state - the departing
    // paragraph's exit (last-line metrics, rule, after,
    // contextualSpacing flag, style id). The arriving paragraph's
    // first line reads the unified boundary law through it; `None`
    // at the box's start and after a table block (the table-exit
    // anchor is absolute).
    let mut boundary: Option<BoxBoundary> = None;

    for block in textbox.blocks.iter() {
        // G3 (law L-TXBX-TBL): the table block composes with the
        // body's own machine (the part-table precedent, law
        // L-HFTBL) - the local table vector keeps it out of the
        // document flow (a textbox never paginates), the cell lines
        // flatten at an unlimited bottom with their own cell boxes.
        let docx_table = match block {
            docx_model::Block::Table(docx_table) => docx_table,
            docx_model::Block::Paragraph(para) => {
                compose_textbox_paragraph(
                    para,
                    styles,
                    shaper,
                    store,
                    table,
                    wrap_width_tw,
                    wrap_width_pt,
                    &mut current_baseline_tw,
                    &mut flow_bottom_tw,
                    &mut table_bottom,
                    &mut boundary,
                    &mut composed_lines,
                    &mut box_first_line,
                    &mut box_numbering,
                    glue_modern,
                    cell_compression,
                    textbox.fill.is_some_and(background_is_dark),
                    values,
                )?;
                // L-TXBX-MARK: the honest reasons of the box's
                // paragraphs surface once composed (the table branch
                // drains the same shared service below).
                fallback_reasons.append(&mut box_numbering.reasons);
                continue;
            }
            // The enum is non-exhaustive (I-02 style): a future
            // block carries no textbox line by construction.
            _ => continue,
        };
        let mut box_tables: Vec<ComposedTable> = Vec::new();
        // T31c mirror: the math the cell composition could not
        // resolve keeps its honest reason, once per name.
        let mut cell_math: Vec<String> = Vec::new();
        // L-TXBX-MARK: the table composes on the SAME box map - a
        // short-lived view over the hoisted counters (the invariant
        // `&mut` fields of `CellNumbering` would otherwise pin the
        // walk's region for the whole box, the two-lifetime lesson
        // of `CellContext`). The view's own reasons drain per
        // table, the `part` precedent.
        let mut table_numbering = CellNumbering {
            counters: &mut *box_numbering.counters,
            fired_resets: &mut *box_numbering.fired_resets,
            reasons: Vec::new(),
            location: "textbox".to_string(),
            default_tab_stop,
            html_space: box_numbering.html_space,
        };
        // T31o mirror: the cell-image services - the interning joins
        // the caller's XObject table, the rejections surface once.
        let mut cell_images = CellImages {
            package,
            table: images,
            reasons: Vec::new(),
            location: "textbox".to_string(),
        };
        // The box is the wrap width: the pct base (T28n law W2), the
        // alignment box (law L-TBLJC) and the nested-float clamp all
        // read the content width.
        let index = compose_table(
            docx_table,
            section,
            styles,
            store,
            shaper,
            table,
            None,
            wrap_width_tw,
            None,
            Some(wrap_width_tw),
            Some(wrap_width_tw),
            values.copied(),
            // L-NOTETBL: the textbox tables never place note
            // references (the box's own declared lacuna, the part
            // precedent).
            None,
            // G3 (law L-TBLIND-UNIFIED): the textbox tables follow
            // the document's compatibility gate like the body ones.
            legacy_cellmar,
            glue_modern,
            cell_compression,
            &mut box_tables,
            &mut cell_math,
            &mut cell_images,
            &mut table_numbering,
        )?;
        for math_name in cell_math {
            push_reason_once(fallback_reasons, Feature::Math(math_name), "textbox");
        }
        fallback_reasons.append(&mut cell_images.reasons);
        fallback_reasons.append(&mut table_numbering.reasons);
        let Some(index) = index else {
            // A gridless table composes nothing: the honest
            // `Feature::Table` reason at the textbox location (the
            // part-table law).
            push_reason_once(fallback_reasons, Feature::Table, "textbox");
            continue;
        };
        let (entries, height_tw, _) =
            flatten_hf_table(&box_tables[index], fallback_reasons, "textbox");
        let table_top_tw = flow_bottom_tw;
        for entry in entries {
            let mut line = entry.line;
            // The box-relative baseline rides the T12d run-offset
            // channel (the paragraph lines' law) - additive, so a
            // vert-align run keeps its own offset.
            let baseline = table_top_tw + entry.baseline_rel_tw;
            for run in &mut line.runs {
                run.baseline_offset_tw += baseline;
            }
            composed_lines.push(TextboxLine {
                line,
                box_left_tw: entry.flow.box_left_tw,
                box_width_tw: entry.flow.box_width_tw.max(1),
                top_tw: table_top_tw,
            });
        }
        flow_bottom_tw = table_top_tw + height_tw;
        table_bottom = Some(flow_bottom_tw);
    }

    // L-WPS-BOTTOM: a bottom-anchored shape hangs its stack from the
    // box bottom - the running flow bottom (the last baseline plus its
    // descent) rides `height - bIns`, every line moves by the same
    // delta, so the first baseline rises one line advance per extra
    // line.
    // L-BOXANCHOR (R-29): a middle anchor takes half of that room, and a
    // text taller than the box starts at the top inset.
    let anchored = textbox.position.text_bottom_anchored || textbox.position.text_middle_anchored;
    if anchored && !composed_lines.is_empty() {
        let bottom_tw = textbox.position.height_tw - textbox.position.inset_bottom_tw - corner_tw;
        let room = bottom_tw - flow_bottom_tw;
        let delta = if textbox.position.text_middle_anchored {
            room.max(0) / 2
        } else {
            room.max(0)
        };
        for entry in &mut composed_lines {
            entry.top_tw += delta;
            for run in &mut entry.line.runs {
                run.baseline_offset_tw += delta;
            }
        }
    }

    // L-BOXCLIP (R-29): LibreOffice does not write a line that starts
    // below the text area of a fixed box.
    let position = &textbox.position;
    let upright = position.rotation_60000 == 0 || !position.inline;
    if !position.fits_text && position.height_tw > 0 && upright {
        let bottom_tw = position.height_tw - position.inset_bottom_tw - corner_tw;
        composed_lines.retain(|line| line.top_tw < bottom_tw);
    }

    for line in &mut composed_lines {
        line.box_left_tw += corner_tw;
    }
    // L-BOXGROW (R-29): the height a box that fits its text needs.
    let needed_tw = if position.fits_text && upright {
        flow_bottom_tw + position.inset_bottom_tw + corner_tw
    } else {
        0
    };
    Ok((composed_lines, needed_tw))
}

/// Composes one textbox paragraph (T22f; L-TXBX-PAR, G3 fila A): a
/// thin wrapper around the BODY's own composition machine - the
/// T28l cell pattern. The resolved thread (R-05: the direct `w:ind`
/// and the style cascade's), the first-line box, the run resolution
/// and the tab-stop vocabulary (the declared stops, the T30e default
/// grid) all read the body's laws; the vertical seat stays the box's
/// own (the first baseline at the top inset, the T22f step law, the
/// simplified inter-block advance) and the box-relative baseline
/// rides the T12d run-offset channel. The table-exit anchor
/// (L-TXBX-TBL): the first line after a table block anchors at the
/// table bottom plus its own ascent; the running flow bottom feeds
/// the next table's top anchor.
///
/// Declared lacunae (the pre-existing simplifications): an inline
/// image or a math zone keeps its honest skip; the inter-block
/// advance stays the simplified one-line step. L-TXBX-MARK (G3)
/// closed the verbale's A4 half: the numbering marker now renders
/// through the body's own T16c/T28i machinery (the L-CELLMARK
/// precedent), on the box's local counters.
// The signature carries the box state the blocks walk shares with
// the paragraph law (the `compose_cell_blocks` precedent: bundling
// would hide the geometry the tests pin one by one).
#[allow(clippy::too_many_arguments)]
fn compose_textbox_paragraph(
    para: &Paragraph,
    styles: &Styles,
    shaper: &Shaper,
    store: &FontStore,
    table: &mut FontTable,
    wrap_width_tw: i32,
    wrap_width_pt: f64,
    current_baseline_tw: &mut i32,
    flow_bottom_tw: &mut i32,
    table_bottom: &mut Option<i32>,
    // G3 (lotto 33, L-TXBX-BOUNDARY + L-TXBX-PARAFTER unified): the
    // departing paragraph's exit state - this paragraph's first line
    // reads the unified boundary law through it (the step formula of
    // L-TXBX-PARAFTER, the contextualSpacing mirror included) and its
    // own exit refills it for the next block.
    boundary: &mut Option<BoxBoundary>,
    composed_lines: &mut Vec<TextboxLine>,
    // G3 (law L-ANCHOR-TXBX): the box's first-line seat is still
    // owed - the first pushed line sits one effective ascent below
    // the top inset.
    first_line: &mut bool,
    // L-TXBX-MARK (G3): the box's own numbering service - the local
    // counters and the honest reasons (the part precedent).
    numbering: &mut CellNumbering<'_>,
    // L-NBSPGLUE (re-diagnosis): the document's modern-mode gate.
    glue_modern: bool,
    // L-SLANTFIT: the explicit >= 15 gate.
    italic_room: bool,
    // L-AUTOCONTRAST: the box is dark, its text without color is white.
    dark_box: bool,
    values: Option<&FieldValues>,
) -> Result<(), EngineError> {
    use shaping::ShapeRun;

    // L-TXBX-PAR (G3, fila A of `TMP/g3/diag-hftxbx/verbale.md`):
    // the paragraph composes with the body's own machine - the
    // T28l cell pattern. The resolved thread (R-05: the direct
    // `w:ind` AND the style cascade's, the verbale's A1), the
    // first-line box and the tab vocabulary (A2/A3) read the same
    // laws the body walk reads; only the vertical seat stays the
    // box's own (the T22f step law and the simplified inter-block
    // advance below).
    let resolved = styles.resolve_paragraph(para);
    let thread = thread(&resolved, wrap_width_tw, wrap_width_pt);
    // The numbering discriminator mirrors the cell (I-08 T18a): an
    // effective numbering owns the first line. The level geometry
    // threads through `resolve_paragraph` (T16b).
    let numbered = resolved
        .numbering
        .filter(|numbering| numbering.num_id != 0)
        .and_then(|numbering| styles.numbering_instance(numbering.num_id))
        .is_some();
    let walk = Walk {
        paragraph: para,
        styles,
        shaper,
        store,
        alignment: resolved.alignment.unwrap_or_default(),
        box_left_tw: thread.left_tw,
        box_width_tw: thread.width_tw,
        width_pt: thread.width_pt,
        // L-SQUEEZEALL (R-03): the budget of the body.
        justify_compression: italic_room && resolved.alignment == Some(Alignment::Justify),
        cond_run: Default::default(),
        dark_cell: dark_box,
        in_cell: false,
        glue_modern,
        italic_room,
    };

    let NumberStart {
        mut marker,
        first: numbering_first,
        marker_x_tw,
    } = number_start(&walk, &resolved, &thread, None, numbering, table)?;
    // T18a (I-08 amendment) mirrored: the numbered paragraph takes
    // the synthetic pen box when its marker composed, the resolved
    // first-line box otherwise (a dangling numId keeps the T12f
    // behavior).
    let first_box = if numbered {
        numbering_first
    } else {
        thread.first.clone()
    };

    // The stop vocabulary of the paragraph (T18c/T28x-e): its
    // declared right and left stops, resolved direct-plus-style.
    // T30e: a paragraph with tabs and NO declared stop reads the
    // DEFAULT grid - a left stop every 720 tw (the verbale's A3,
    // the v5-notab mutant), measured from the content border like
    // every stop.
    let right_stops: Vec<TabStop> = resolved
        .tabs
        .iter()
        .filter(|stop| stop.alignment == TabAlignment::Right)
        .copied()
        .collect();
    let mut left_stops: Vec<TabStop> = resolved
        .tabs
        .iter()
        .filter(|stop| stop.alignment == TabAlignment::Left)
        .copied()
        .collect();
    let has_tabs = para.runs.iter().any(|run| {
        run.content
            .iter()
            .any(|content| matches!(content, RunContent::Tab))
    });
    if has_tabs && resolved.tabs.is_empty() {
        left_stops = (1..)
            .map(|k| k * 720)
            .take_while(|pos| *pos <= wrap_width_tw + 720)
            .map(|pos| TabStop {
                position: Twips::new(pos),
                alignment: TabAlignment::Left,
                leader: None,
            })
            .collect();
    }
    // T30e: the tabs_flow flag of the segmentation - the paragraph
    // that takes the tab path keeps its images in the chunks.
    let tabs_flow = has_tabs && (!right_stops.is_empty() || !left_stops.is_empty());
    // Split paragraph into segments (hard breaks, etc.)
    let segment_list = segments_with(para, values, None, tabs_flow, false);

    // The step law of the box (T22f second cycle, R-02/I-05): the
    // resolved spacing of the content paragraph - the auto multiple
    // folds from the docDefaults pPrDefault like the body paragraphs
    // (the mkt-10 carrier steps 276/240 x single = 14.80 pt, not the
    // bare single). The chain spans the whole paragraph: a unit a
    // hard break opens starts a fresh line (T18b, the body law - the
    // reduced path overlapped them).
    let rule = line_rule(resolved.line_spacing);
    // G3 (lotto 33, law L-TXBX-BOUNDARY): the paragraph's own
    // resolved spacing terms - the boundary reads
    // max(departing after, arriving before), the body's R-04 4.1.
    let before_tw = resolved.spacing_before.map(|tw| tw.get()).unwrap_or(0);
    let after_tw = resolved.spacing_after.map(|tw| tw.get()).unwrap_or(0);
    // G3 (lotto 33, L-TXBX-PARAFTER second errata - the T16a mirror):
    // this paragraph's own contextualSpacing flag, the AND term of
    // the before suppression.
    let before_ctx = resolved.contextual_spacing.unwrap_or(false);
    let mut prev_metrics: Option<LineMetrics> = None;
    // G3 (lotto 33, law L-TXBX-BOUNDARY): the exit metrics of a
    // paragraph that landed no line but advanced a hard break.
    let mut break_exit: Option<LineMetrics> = None;
    // The lines this paragraph landed (the empty-paragraph exit
    // below discriminates on it).
    let mut landed = 0usize;
    for (number, segment) in segment_list.iter().enumerate() {
        if let Some(_image_ref) = &segment.image {
            // Inline image in textbox - not supported in MVP
            continue;
        }
        // T27b: a math zone in a textbox stays uncomposed (the
        // honest reason of T27a owns it, zero instances).
        if segment.math.is_some() {
            continue;
        }

        // The visible chunks of the segment (a tab chunk carries no
        // text - it rides the tab path below; a checkbox chunk is
        // visible content, L-FORMCHECK).
        let has_visible = segment
            .chunks
            .iter()
            .any(|chunk| !chunk.text.is_empty() || chunk.checkbox.is_some());
        let has_tab_chunks = segment.chunks.iter().any(|chunk| chunk.tab);
        let blank = walk.blank_break_metrics(segment, table)?;
        if blank.is_none()
            && !has_visible
            && !has_tab_chunks
            && !segment.closes_page
            && !segment.after_page_break
        {
            // Empty segment - skip unless it's a hard break
            continue;
        }

        if blank.is_none() && !has_visible && !has_tab_chunks {
            // Hard break or page break - advance baseline
            // Use default line metrics for the step
            let props = styles.resolve_run(para, &Run::default());
            let family = ldef_family(&props, styles);
            let size_pt = ldef_size(&props, styles);
            let (face, _) = table.select(
                store,
                &family,
                props.bold.unwrap_or(false),
                props.italic.unwrap_or(false),
            )?;
            let shaped = shaper.shape(&[ShapeRun {
                text: "x".to_string(),
                face,
                size_pt,
                kern: false,
                tracking_pt: 0.0,
                scale_percent: props.text_scale.unwrap_or(100),
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            }])?;
            let metrics = shaped
                .break_lines(wrap_width_pt)
                .into_iter()
                .next()
                .ok_or_else(|| {
                    EngineError::Incoherent("pilcrow probe produced no line".to_string())
                })?
                .metrics;

            *current_baseline_tw += metrics.single_tw;
            *flow_bottom_tw = *current_baseline_tw + descent_tw(&metrics);
            // G3 (lotto 33, law L-TXBX-BOUNDARY): the break's own
            // line is this paragraph's exit - the pilcrow metrics.
            break_exit = Some(metrics);
            continue;
        }

        // T18c: a segment carrying tabs in a paragraph that owns
        // stops takes the tab path (the note-chunk and ptab
        // exclusions mirror the body); every other segment mirrors
        // its tabs as spaces.
        let takes_tab_path = has_tab_chunks
            && !segment.chunks.iter().any(|chunk| chunk.ptab.is_some())
            && (!right_stops.is_empty() || !left_stops.is_empty())
            && segment.chunks.iter().all(|chunk| chunk.note.is_none());
        let pairs = if takes_tab_path {
            // The stops measure from the CONTENT BORDER of the box
            // (the verbale's A2: the wrap origin is the content
            // origin and the paragraph's own `w:ind` never shifts
            // it) - the body's `margin_left_tw` parameter is 0
            // here, every coordinate stays content-relative like
            // the `TextboxLine` contract.
            tab_segment(
                &walk,
                0,
                &right_stops,
                &left_stops,
                // G3 (law L-HFTAB): the textbox keeps the frozen
                // vocabulary (the L-TXBX-PAR law measured no centers).
                &[],
                None,
                &segment.chunks,
                number,
                first_box.as_ref(),
                thread.left_tw,
                thread.width_tw,
                None,
                table,
            )?
        } else {
            let mirrored = mirror_tabs(&segment.chunks);
            let mut pairs = compose_segment(
                &walk,
                &mirrored,
                number,
                first_box.as_ref(),
                table,
                ends_flow(&segment_list, number),
            )?;
            walk.settle_blank_tail(number + 1 == segment_list.len(), &mut pairs, table)?;
            if let Some(metrics) = blank {
                for (flow, _) in &mut pairs {
                    flow.metrics = metrics;
                }
            }
            pairs
        };

        // The table-exit anchor (L-TXBX-TBL): the first line
        // after a table block anchors at the table bottom plus
        // its own ascent (the body's exit law); the paragraphs
        // of a table-free box never enter here.
        if let Some(bottom) = table_bottom.take()
            && let Some((flow, _)) = pairs.first()
        {
            *current_baseline_tw = bottom + ascent_tw(&flow.metrics);
            prev_metrics = None;
            // The exit anchor already seats the line at its own
            // ascent (L-ANCHOR-TXBX): the first-line seat is spent
            // and the paragraph boundary is ABSOLUTE here (the
            // table's exit law, never the R-04 4.1 step).
            *first_line = false;
            *boundary = None;
        }
        for (mut flow, mut placed) in pairs {
            // L-TXBX-MARK: the marker belongs to the paragraph's
            // first line (T16c), whatever segment produced it - the
            // T28v metrics merge (the marker is a real run on the
            // line it leads) and the x rebase onto the receiving
            // line's box (the synthetic numbering box carries the
            // tab pen), mirrored from the body walk.
            if let Some(mut marker) = marker.take() {
                flow.metrics = merge_metrics(flow.metrics, marker.marker_metrics);
                marker.x_offset_tw = marker_x_tw - flow.box_left_tw;
                placed.marker = Some(marker);
            }
            if let Some(prev) = prev_metrics {
                *current_baseline_tw += line_advance_tw(&prev, &flow.metrics, &rule);
            } else if *first_line {
                // G3 (law L-ANCHOR-TXBX): the box's first line is a
                // normal first line - one effective ascent below the
                // top inset, not a baseline glued to it. The paragraph's
                // own `before` offsets it (L-TXBX-FIRST-BEFORE, L5-170).
                *current_baseline_tw += before_tw.max(0) + ascent_tw(&flow.metrics);
                *first_line = false;
            } else if let Some(prev) = boundary.take() {
                // G3 (lotto 33, L-TXBX-BOUNDARY + L-TXBX-PARAFTER
                // unified): the first line of a non-first paragraph
                // steps through the unified boundary law - the
                // departing paragraph's line rule read on its exit
                // line's single (`box_boundary_step_tw`, the
                // L-TXBX-PARAFTER measurement: the atLeast floor
                // `max(single, N)` reproduces the golden L5-199
                // 450 tw exactly where the body's
                // `boundary_advance_tw` reads 7 tw short - the hhea
                // gap term the box layout does not carry) plus
                // `max(departing after, this before)` with the
                // contextualSpacing mirror of the body (T16a +
                // L-CTX-BEFORE: the departing after dies at a
                // same-style boundary when its paragraph carried the
                // flag, this before only when BOTH carry it).
                let same_style = prev.style_id == para.style_id;
                let after_term = if same_style && prev.contextual {
                    0
                } else {
                    prev.after_tw
                };
                let before_term = if same_style && prev.contextual && before_ctx {
                    0
                } else {
                    before_tw
                };
                *current_baseline_tw +=
                    box_boundary_step_tw(&prev, &flow.metrics) + after_term.max(before_term);
            }
            // The box-relative baseline rides the T12d run-offset
            // channel, ADDITIVE - a vert-align run keeps its own
            // offset (the table-branch law).
            let (shift_tw, below_tw) = box_line_seat(&rule, &flow.metrics);
            for run in &mut placed.runs {
                run.baseline_offset_tw += *current_baseline_tw + shift_tw;
            }
            // The line's box is its own thread box (the first
            // line's firstLine/hanging box included) - the table's
            // cell lines carry their own, L-TXBX-TBL.
            composed_lines.push(TextboxLine {
                line: placed,
                box_left_tw: flow.box_left_tw,
                box_width_tw: flow.box_width_tw.max(1),
                top_tw: *current_baseline_tw - ascent_tw(&flow.metrics),
            });
            landed += 1;
            *flow_bottom_tw = *current_baseline_tw + shift_tw + below_tw;
            prev_metrics = Some(flow.metrics);
        }
    }

    // G3 (lotto 33, L-TXBX-BOUNDARY + L-TXBX-PARAFTER unified): the
    // paragraph's exit - the state the NEXT block's first line steps
    // through. The old simplified tail (one probe single at every
    // non-final block) is gone: the boundary advance moved to the
    // arriving line, where the real metrics and the max(after,
    // before) live. The exit is three-way (the L-TXBX-BOUNDARY
    // structure): a landed paragraph exits on its last line's real
    // metrics, a break-only paragraph on the break's pilcrow, and
    // the EMPTY paragraph (the body's law mirrored) consumes one
    // pilcrow line of its own - probed through the paragraph MARK's
    // run (the T28m M1 mirror, the L-TXBX-PARAFTER measurement: the
    // carrier's Arial mark, not the style's default declaration).
    let contextual = resolved.contextual_spacing.unwrap_or(false);
    if landed > 0 {
        if let Some(last) = prev_metrics {
            *boundary = Some(BoxBoundary {
                metrics: last,
                rule,
                after_tw,
                contextual,
                style_id: para.style_id.clone(),
            });
        }
    } else if let Some(break_metrics) = break_exit {
        // A paragraph that only advanced a hard break exits on the
        // break's own pilcrow line.
        *boundary = Some(BoxBoundary {
            metrics: break_metrics,
            rule,
            after_tw,
            contextual,
            style_id: para.style_id.clone(),
        });
    } else {
        // The empty paragraph (the body's law mirrored): one
        // pilcrow line of its own resolved mark run, seated through
        // the same boundary law, then the exit.
        let probe = para.mark.clone().unwrap_or_default();
        let props = styles.resolve_run(para, &probe);
        let family = props.font_family.clone().ok_or_else(|| {
            EngineError::Incoherent(
                "a resolved run carries no font family (docDefaults, R-01)".to_string(),
            )
        })?;
        // C1 (G3, L5-205): the 10 pt last resort, the twin of
        // the run loop above.
        let size_pt = props.font_size.map_or(10.0, |s| s.to_points());
        let (face, _) = table.select(
            store,
            &family,
            props.bold.unwrap_or(false),
            props.italic.unwrap_or(false),
        )?;
        let shaped = shaper.shape(&[ShapeRun {
            text: "x".to_string(),
            face,
            size_pt,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: props.text_scale.unwrap_or(100),
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])?;
        let metrics = shaped
            .break_lines(wrap_width_pt)
            .into_iter()
            .next()
            .ok_or_else(|| EngineError::Incoherent("pilcrow probe produced no line".to_string()))?
            .metrics;
        if let Some(prev) = boundary.take() {
            let same_style = prev.style_id == para.style_id;
            let after_term = if same_style && prev.contextual {
                0
            } else {
                prev.after_tw
            };
            let before_term = if same_style && prev.contextual && contextual {
                0
            } else {
                before_tw
            };
            *current_baseline_tw +=
                box_boundary_step_tw(&prev, &metrics) + after_term.max(before_term);
        } else if *first_line {
            *current_baseline_tw += ascent_tw(&metrics);
            *first_line = false;
        }
        *flow_bottom_tw = *current_baseline_tw + descent_tw(&metrics);
        *boundary = Some(BoxBoundary {
            metrics,
            rule,
            after_tw,
            contextual,
            style_id: para.style_id.clone(),
        });
    }

    Ok(())
}

/// Whether a cell holds paragraph marks only (L-EMPTYSPLIT, R-32).
fn is_blank(cell: &ComposedTableCell) -> bool {
    let mut paragraphs = cell.paragraphs.iter();
    !cell.paragraphs.is_empty()
        && paragraphs.all(|p| p.lines.iter().all(|line| line.glyphs.is_empty()))
}

/// Whether an empty paragraph opens a cell with more text below it
/// (L-EMPTYHEAD, R-32). A cell that holds a table is not measured.
fn opens_blank(cell: &ComposedTableCell) -> bool {
    let table = |block: &CellBlock| matches!(block, CellBlock::Table(_));
    !is_blank(cell)
        && !cell.blocks.iter().any(table)
        && cell.paragraphs.first().is_some_and(|p| {
            p.lines.iter().all(|line| line.glyphs.is_empty())
                && p.flow_lines
                    .iter()
                    .all(|line| line.image_height_tw.is_none())
        })
}

#[cfg(test)]
mod cut_region_top_tests {
    use super::cut_region_top;

    #[test]
    fn a_zero_height_last_row_anchors_the_region_at_its_restart() {
        let natural_top = 12777;
        let top = cut_region_top(true, Some((14213, 0)), 10, 0, natural_top);
        assert_eq!(top, natural_top);
    }
}
