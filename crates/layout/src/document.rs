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

//! The layout input (I-06) and the paginator: the composed
//! document - section geometry, paragraphs with resolved
//! properties, broken lines, tables as flow blocks (T17d) - and
//! `paginate`, the pure function that turns it into pages.

use docx_model::{BorderBottom, BorderStyle, Color, HeightRule, TrHeight, VAlign};
use shaping::LineMetrics;

use crate::error::LayoutError;
use crate::page::{Box, Page, PageCellLine, PageLine, PageRule, PageTable, PageTableRow};
use crate::table::{CellBlock, FlowBlock, TableCellFlow, TableFlow, TableRowFlow};

/// The geometry of one section (I-06, R-12 D1): the text area and
/// its column grid, in twips.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionFrame {
    /// Top of the text area (below the top margin and the
    /// header).
    pub text_top_tw: i32,
    /// Bottom limit of the text area: a line fits when
    /// `baseline + descent <= text_bottom_tw` (R-12 D2).
    pub text_bottom_tw: i32,
    /// Left edge of the first column.
    pub text_left_tw: i32,
    /// Width of ONE column (T22a, law L1): the full filo when the
    /// section has a single column, `(filo - (N-1)*gap)/N` for
    /// the equal grid.
    pub column_width_tw: i32,
    /// The number of equal columns (T22a): 1 is the pre-T22a
    /// shape.
    pub column_count: u32,
    /// The gap between adjacent columns (T22a, law L1: `w:space`).
    pub column_gap_tw: i32,
    /// L-COLW (I-06 amendment): the explicit column widths of an
    /// unequal `w:cols` grid, one per column. Empty for the equal
    /// grid, where every column is `column_width_tw` wide.
    pub column_widths_tw: Vec<i32>,
    /// L-COLWIDTH: the gap AFTER each explicit column (the `w:space`
    /// of its `w:col`). Empty keeps the uniform `column_gap_tw`.
    pub column_gaps_tw: Vec<i32>,
    /// The content bottom of the default header, when the
    /// section carries one (T20a, law L5): the text area of a
    /// page with a header starts at `max(text_top, this)`.
    /// `None` keeps the raw margin - the header lives in the
    /// margin and never collides (R-12 D1, the no-collision
    /// shape of com-03).
    pub header_extent_bottom_tw: Option<i32>,
    /// The content top of the default footer, when the section
    /// carries one (T20a, law L5): the text area of a page with
    /// a footer ends at `min(text_bottom, this)`. `None` keeps
    /// the raw margin.
    pub footer_extent_top_tw: Option<i32>,
    /// `w:titlePg` (T20a, law L2): suppresses the default
    /// header/footer - and with them BOTH clamps - on the
    /// section's first page only.
    pub title_page: bool,
    /// The variant clamps (T28d, laws HF-L1/HF-L2): the first-page
    /// clamp pair a `w:titlePg` section applies instead of lifting,
    /// the even-page pair the `w:evenAndOddHeaders` flag activates -
    /// and the flag itself. All `None`/`false` (the pre-T28d
    /// document) keeps the default clamps everywhere except the
    /// lifted title page: byte-identical arithmetic.
    pub hf_variants: HfVariantClamps,
    /// N2-4 (laws L-WT1..L-WT5): how this section BEGINS (the
    /// `w:type` of its own sectPr, measured on the wtype probes -
    /// the alternative reading, a closing break, is refuted by the
    /// wtype2 footer map). `Continuous` keeps the flow on the page
    /// the previous section opened: the columns restart from the
    /// current content bottom (L-WT2) and the page keeps the
    /// opening section's header/footer (L-WT5). The next-page
    /// family (the ECMA default and the golden master's `oddPage`,
    /// L-WT6) is the pre-N2-4 behavior. Section 0's value is inert
    /// (nothing precedes it).
    pub break_kind: docx_model::SectionBreakKind,
    /// L-GRIDLAW (I-06 amendment): the document-grid line pitch in
    /// twips of an active `lines` grid; `None` leaves the lines
    /// unsnapped. The pitch belongs to the section.
    pub grid_line_pitch_tw: Option<i32>,
}

/// The per-page-variant header/footer clamps of one section (T28d,
/// laws HF-L1/HF-L2): which clamp pair a page uses when the
/// first/even reference variants replace the default one. A missing
/// variant clamp means the blank slot - the raw margin, never the
/// default fallback (the suppression law, ECMA-376 title page).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HfVariantClamps {
    /// The content bottom of the FIRST header variant (the clamp a
    /// `w:titlePg` first page applies; `None` = blank, lifted).
    pub first_header_bottom_tw: Option<i32>,
    /// The content top of the FIRST footer variant.
    pub first_footer_top_tw: Option<i32>,
    /// The content bottom of the EVEN header variant (physical even
    /// pages under the settings flag; `None` = blank, lifted).
    pub even_header_bottom_tw: Option<i32>,
    /// The content top of the EVEN footer variant.
    pub even_footer_top_tw: Option<i32>,
    /// `w:evenAndOddHeaders` from the document settings: without
    /// the flag the even references stay inert (ECMA-376) and every
    /// page uses the default (or first) clamps.
    pub even_active: bool,
}

impl SectionFrame {
    /// The left edge of column `column` (0-based, T22a law L1):
    /// `text_left + k * (col_width + gap)` - pinned on both the
    /// portrait and the landscape campaign references.
    pub fn column_left_tw(&self, column: u32) -> i32 {
        if self.column_widths_tw.is_empty() {
            return self.text_left_tw + column as i32 * (self.column_width_tw + self.column_gap_tw);
        }
        let before: i32 = (0..column as usize)
            .map(|j| self.column_widths_tw[j] + self.column_gap_after_tw(j))
            .sum();
        self.text_left_tw + before
    }

    /// The gap after explicit column `j` (L-COLWIDTH): its own
    /// `w:space` when declared, else the uniform gap.
    fn column_gap_after_tw(&self, j: usize) -> i32 {
        self.column_gaps_tw
            .get(j)
            .copied()
            .unwrap_or(self.column_gap_tw)
    }

    /// The width of column `column` (L-COLW): the explicit width of an
    /// unequal grid, else the equal-grid `column_width_tw`.
    pub fn column_width_of_tw(&self, column: u32) -> i32 {
        self.column_widths_tw
            .get(column as usize)
            .copied()
            .unwrap_or(self.column_width_tw)
    }
}

/// The column cursor of the page under construction (T22a): which
/// column receives the next line, and where that column's content
/// starts in the `current` vector. Every `close_page` resets it - a
/// new page opens at column 1.
#[derive(Debug, Clone, Copy, Default)]
struct ColumnCursor {
    current: u32,
    start: usize,
    /// N2-4 (law L-WT2): the column top of a mid-page continuous
    /// section - the content bottom where its columns began. `None`
    /// on a fresh page (the area top anchors, R-12 D4); every
    /// `close_page` resets the cursor and with it this override.
    top_override: Option<i32>,
    /// L-COLDEEP: the lowest content bottom of the columns already
    /// filled - a continuous section starts below it.
    deepest: Option<i32>,
}

impl ColumnCursor {
    /// Opens the next column at item `start`; `bottom` is where the
    /// content of the column left behind ends.
    fn advance(&mut self, start: usize, bottom: Option<i32>) {
        self.current += 1;
        self.start = start;
        self.deepest = self.deepest.max(bottom);
    }
}

/// L-COLDEEP: the last unit as the section behind the columns sees it,
/// lowered to the bottom of the deepest column. The spacing around the
/// boundary stays that of the last paragraph.
fn below_columns(last: &mut Option<LastUnit>, doc: &Document, deepest: Option<i32>) {
    let (Some(deepest), Some(bottom)) = (deepest, content_bottom_tw(last, doc)) else {
        return;
    };
    if let Some(LastUnit::Para { baseline_tw, .. } | LastUnit::Cell { baseline_tw, .. }) = last {
        *baseline_tw += (deepest - bottom).max(0);
    }
}

/// Where the next block would start without a float: the content bottom
/// plus the spacing between the two (law L-FLOATGAP, R-22).
fn natural_top_tw(last: &Option<LastUnit>, doc: &Document, before_tw: i32) -> Option<i32> {
    let after_tw = match last {
        Some(LastUnit::Para { paragraph, .. }) => doc.paragraphs[*paragraph].spacing_after_tw,
        _ => 0,
    };
    content_bottom_tw(last, doc).map(|bottom_tw| bottom_tw + after_tw.max(before_tw).max(0))
}

/// The content bottom of the flow under construction (N2-4, law
/// L-WT2): the bottom of the last placed unit - a paragraph line's
/// descent, a table row's full box (the departing line's descent
/// plus the row's slack and bottom margin). `None` when nothing is
/// placed yet (the continuous branch never runs on an empty page).
fn content_bottom_tw(last: &Option<LastUnit>, doc: &Document) -> Option<i32> {
    match last {
        Some(LastUnit::Para {
            paragraph,
            line,
            baseline_tw,
        }) => {
            let para = &doc.paragraphs[*paragraph];
            let eff = effective_metrics(&para.line_rule, &para.lines[*line]);
            Some(baseline_tw + descent_tw(&eff))
        }
        Some(LastUnit::Cell {
            table,
            row,
            cell,
            paragraph,
            line,
            baseline_tw,
            slack_tw,
        }) => {
            let cell_para = &doc.tables[*table].rows[*row].cells[*cell].paragraphs[*paragraph];
            let eff = effective_metrics(&cell_para.line_rule, &cell_para.lines[*line]);
            Some(
                baseline_tw
                    + descent_tw(&eff)
                    + slack_tw
                    + doc.tables[*table].rows[*row].margin_bottom_tw,
            )
        }
        None => None,
    }
}

/// The spacing after of a cell's last line, below its table (law
/// L-TBLEXIT). An exact row (L-EXACT-AFTER) and an at-least row taller
/// than its content (L-ATLEAST-AFTER) already hold it.
fn trailing_after_tw(doc: &Document, last: &LastUnit) -> i32 {
    let LastUnit::Cell {
        table,
        row,
        cell,
        paragraph,
        line,
        slack_tw,
        ..
    } = *last
    else {
        return 0;
    };
    let row = &doc.tables[table].rows[row];
    let para = &row.cells[cell].paragraphs[paragraph];
    let held = row.tr_height.is_some_and(|height| {
        height.rule == HeightRule::Exact || (height.rule == HeightRule::AtLeast && slack_tw > 0)
    });
    if line + 1 == para.lines.len() && !held {
        para.spacing_after_tw.max(0)
    } else {
        0
    }
}

/// Where the text pushed below a floating table starts (law L-FLOATEXIT,
/// R-21): the content bottom plus the rules, the spacing after and the
/// proportional lead below the last cell, as behind a table in the flow.
fn float_exit_tw(doc: &Document, host_of: &[Option<usize>], last: &LastUnit) -> Option<i32> {
    let bottom_tw = content_bottom_tw(&Some(*last), doc)?;
    let LastUnit::Cell {
        table,
        row,
        cell,
        paragraph,
        line,
        ..
    } = *last
    else {
        return Some(bottom_tw);
    };
    let para = &doc.tables[table].rows[row].cells[cell].paragraphs[paragraph];
    let lead_tw = match para.line_rule {
        shaping::LineRule::Auto { line: rule } if rule > 240 => exit_lead_tw(
            &para.line_rule,
            &effective_metrics(&para.line_rule, &para.lines[line]),
            para.lead_single_tw,
        ),
        _ => 0,
    };
    Some(
        bottom_tw
            + exit_border_pile_tw(doc, host_of, table, row)
            + trailing_after_tw(doc, last)
            + lead_tw,
    )
}

/// The departing unit as a table pushed below the float sees it: the rules
/// and the lead of the exit do not merge with the table's own (L-FLOATTBL).
/// The spacing after stays with the boundary between the two.
fn lowered_to_exit(doc: &Document, host_of: &[Option<usize>], dep: LastUnit) -> LastUnit {
    let mut dep = dep;
    let exit_tw = float_exit_tw(doc, host_of, &dep).map(|tw| tw - trailing_after_tw(doc, &dep));
    let drop_tw = exit_tw
        .zip(content_bottom_tw(&Some(dep), doc))
        .map_or(0, |(exit_tw, bottom_tw)| exit_tw - bottom_tw);
    if let LastUnit::Cell { baseline_tw, .. } = &mut dep {
        *baseline_tw += drop_tw;
    }
    dep
}

/// The height of a whole table laid without a page bottom, its rules
/// included (L-FLOATTBL).
fn table_height_tw(doc: &Document, ti: usize) -> i32 {
    let table = &doc.tables[ti];
    let mut bottom_tw = 0;
    for (ri, row) in table.rows.iter().enumerate() {
        let rule_tw = if ri == 0 {
            table.entry_bt_tw
        } else {
            row.cells_top_tw
        };
        let content_top = bottom_tw + rule_tw + row.margin_top_tw;
        let placed = place_row_lines(&doc.tables, ti, ri, 0, content_top, i32::MAX, true, &[]);
        let declared_tw = row.tr_height.map_or(0, |height| match height.rule {
            HeightRule::Exact => height.val.get() + row.margin_bottom_tw,
            _ => height.val.get(),
        });
        bottom_tw = (placed.content_bottom + row.margin_bottom_tw)
            .max(bottom_tw.saturating_add(declared_tw));
    }
    bottom_tw + table.rows.last().map_or(0, |row| row.border_bottom_tw)
}

/// The note-aggregation state of the walk (T31l, law L-NOTECONT;
/// ratifica differita): the DEFERRED flows of the page under
/// construction (they do not fit the aggregated stack and continue
/// on the next page - committed only when the line that decided
/// them places), the CARRY (the previous page's deferrals, riding
/// at the top of this page's first column's stack), and the JOINED
/// prefix per column (the aggregated notes whose stack renders
/// there). One struct so `close_page` stays under the argument
/// budget.
#[derive(Debug, Clone, Default)]
struct NoteState {
    deferred: Vec<usize>,
    carry: Vec<usize>,
    joined: Vec<Vec<usize>>,
    printed: Vec<usize>,
    part: NotePart,
}

/// The part of a footnote stack one page shows (L-NOTESPLIT, R-27): a
/// note without room for all its lines goes on at the next page.
#[derive(Debug, Clone, Copy, Default)]
struct NotePart {
    /// The note the page before began: its flow and the lines gone.
    from: Option<(usize, usize)>,
    /// The note this page cuts: its flow and the end of its lines here.
    to: Option<(usize, usize)>,
}

impl NotePart {
    /// The lines of `flow` on the page, out of `count`.
    fn lines(&self, flow: usize, count: usize) -> std::ops::Range<usize> {
        let of = |edge: Option<(usize, usize)>| edge.filter(|&(cut, _)| cut == flow);
        let start = of(self.from).map_or(0, |(_, line)| line.min(count));
        let end = of(self.to).map_or(count, |(_, line)| line.min(count));
        start..end.max(start)
    }
}

/// The effective text area of one page of the section (T20a, law
/// L5; the variant selection T28d, laws HF-L1/HF-L2): the header
/// extent pushes the top down, the footer extent pulls the bottom
/// up - `max` and `min`, never a sum. The clamp pair comes from the
/// page's variant: the FIRST pair on the section's first page under
/// `title_page` (a missing first pair stays lifted - the blank
/// slot, never the default fallback), the EVEN pair on a physical
/// even page under the settings flag (blank when absent), the
/// default pair everywhere else. A degenerate clamp (an extent
/// beyond the opposite margin) is the progress rule's business, not
/// an error. `page_number` is 1-based, physical, whole-document.
fn effective_area(
    frame: &SectionFrame,
    first_page_of_section: bool,
    page_number: u32,
) -> (i32, i32) {
    let (header_bottom, footer_top) = if first_page_of_section && frame.title_page {
        (
            frame.hf_variants.first_header_bottom_tw,
            frame.hf_variants.first_footer_top_tw,
        )
    } else if frame.hf_variants.even_active && page_number.is_multiple_of(2) {
        (
            frame.hf_variants.even_header_bottom_tw,
            frame.hf_variants.even_footer_top_tw,
        )
    } else {
        (frame.header_extent_bottom_tw, frame.footer_extent_top_tw)
    };
    let top = match header_bottom {
        Some(bottom) => frame.text_top_tw.max(bottom),
        None => frame.text_top_tw,
    };
    let bottom = match footer_top {
        Some(top) => frame.text_bottom_tw.min(top),
        None => frame.text_bottom_tw,
    };
    (top, bottom)
}

/// The frame of a finished page with the text area it really has: the
/// margins of a tall header or footer (law L-TALLMARGIN, R-29).
fn page_frame(pages: &[Page], index: usize, doc: &Document) -> SectionFrame {
    let section = pages[index].section;
    let opens = index == 0 || pages[index - 1].section != section;
    let mut frame = doc.sections[section].clone();
    (frame.text_top_tw, frame.text_bottom_tw) = effective_area(&frame, opens, index as u32 + 1);
    frame
}

/// One composed paragraph (I-06): properties resolved by the
/// style layer plus its broken lines (I-05). No `PartialEq`:
/// `shaping::LineRule` (I-05) carries none and T11 never compares
/// paragraphs - `Page` is the comparable output.
#[derive(Debug, Clone)]
pub struct ParagraphFlow {
    /// Section the paragraph belongs to.
    pub section: usize,
    /// `w:spacing w:before` in twips (resolved, R-04).
    pub spacing_before_tw: i32,
    /// `w:spacing w:after` in twips (resolved, R-04).
    pub spacing_after_tw: i32,
    /// Line spacing rule of the paragraph (R-02).
    pub line_rule: shaping::LineRule,
    /// `w:keepNext` (R-12 D6).
    pub keep_with_next: bool,
    /// `w:keepLines` (R-12 D7).
    pub keep_lines: bool,
    /// `w:contextualSpacing` resolved (R-04 section 4.1 errata,
    /// T16a + L-CTX-BEFORE): the flag of THIS paragraph - it
    /// suppresses its own `spacing_after` before a same-style
    /// successor (own-flag) and joins the predecessor's flag to
    /// suppress its own `spacing_before` after one (AND of both
    /// sides for the before term).
    pub contextual_spacing: bool,
    /// Interning key of the paragraph style (T16a): paragraphs of
    /// the same style share the key; `None` is the default style
    /// and equals only itself. The style identity contextual
    /// suppression is tested against.
    pub style_key: Option<u32>,
    /// G3 (law L-LISTSPACING, `TMP\g3\diag-c2\verbale.md` law 2):
    /// the effective list numId of the paragraph - direct or from
    /// the style chain, non-zero and defined in
    /// `word/numbering.xml` (the T16c marker discriminator, fed by
    /// the engine through `Styles::effective_num_id`). Two adjacent
    /// paragraphs that share it belong to the same list; with the
    /// ERRATA of batch 10 (`TMP\g3\lsp-errata\verbale-passo0.md`)
    /// the shared id alone no longer drops the spacing terms - each
    /// term drops only when its owning paragraph carries an
    /// effective autospacing attribute (the flags below).
    /// `None` or `Some(0)` never match.
    pub num_id: Option<u32>,
    /// ERRATA L-LISTSPACING (batch 10, `TMP\g3\lsp-errata\
    /// verbale-passo0.md`) + L-AUTOSPACE (batch DOCX-NEW,
    /// `TMP\g3\autospace\verbale-passo0.md`): this paragraph's
    /// effective `w:afterAutospacing` - `None` without the attribute,
    /// `Some(value)` with it (direct declaration or style cascade,
    /// direct wins). PRESENCE alone (any value, "0" counts - the
    /// intra matrix auto0-both == auto1-both) zeroes the after term
    /// at a boundary toward a same-numId successor and keeps the
    /// declared value everywhere else (the exit measurement:
    /// auto0-after exit delta 23.4 == ctrl). The ACTIVE value
    /// `Some(true)` additionally REPLACES the declared term with the
    /// HTML constant at every non-same-list boundary (280 tw, 100 tw
    /// under `doNotUseHTMLParagraphAutoSpacing`) and zeroes the
    /// before at the document start - the L-AUTOSPACE law. Without
    /// the attribute the declared terms apply normally even between
    /// same-numId paragraphs (L4-096: LO ctrl 259.8 vs after=0
    /// mutant 251.8, and the old engine sat exactly at the mutant
    /// position).
    pub after_autospacing: Option<bool>,
    /// The `w:beforeAutospacing` twin of
    /// [`ParagraphFlow::after_autospacing`]: the before term is zero
    /// at a boundary after a same-numId predecessor (the auto0-before
    /// matrix cell: max(160, auto 0) = 160), keeps its declared value
    /// elsewhere under `Some(false)`, and takes the HTML constant
    /// under `Some(true)` (L-AUTOSPACE).
    pub before_autospacing: Option<bool>,
    /// `w:widowControl` resolved: on unless explicitly turned
    /// off (R-12 D5 default on).
    pub widow_control: bool,
    /// The paragraph bottom border (R-04 section 4.1 errata):
    /// `None` and `Nil` contribute nothing.
    pub border_bottom: Option<BorderBottom>,
    /// The paragraph top border (L-SSIM-136-P41, law L-BORDERTOP):
    /// the arriving-side term of the boundary, same contract.
    pub border_top: Option<BorderBottom>,
    /// The side borders and the fill (laws L-PBDRSIDE and L-PARASHD,
    /// R-26): drawing only, except that one box needs equal sides.
    pub sides: BoxSides,
    /// Out-of-flow frame (L-DIAG-210, I-06 additive): a paragraph
    /// whose frame is `notBeside` with PAGE anchors is taken out of
    /// the flow - it reserves no height and its lines sit at the
    /// absolute frame position. `false` for every other paragraph,
    /// so the certified corpus is unchanged.
    pub out_of_flow: bool,
    /// The absolute position of the out-of-flow frame (L-DIAG-210,
    /// I-06 additive): `None` unless `out_of_flow`.
    pub frame_at: Option<FramePosition>,
    /// I-06 additive (L-DIAG-173, errata R-12 D4): the hard page break
    /// is the paragraph's FIRST run (lowered to `page_break_before`).
    /// Its before survives the fresh page top; `false` keeps the
    /// break-in-own-paragraph law (the before is dropped there).
    pub begins_with_page_break: bool,
    /// The change-bar flag (DOCX-NEW causa 19, law L-CHANGE-BAR):
    /// this paragraph carries a tracked change - the assembly
    /// draws one 0.1 pt vertical bar per changed paragraph.
    pub mark_revision: bool,
    /// `w:pageBreakBefore` resolved (G3, law L-PBB): the paragraph
    /// opens a fresh page - direct or inherited through the style
    /// chain. Inert on a paragraph that starts a fresh page anyway
    /// (the document start, a page opened by a previous break).
    pub page_break_before: bool,
    /// The broken lines, in order. Never empty: the composition
    /// synthesizes one line for an empty paragraph (R-04 D3).
    pub lines: Vec<LineFlow>,
}

/// The absolute position of an out-of-flow frame (L-DIAG-210, I-06
/// additive): the frame's left edge and its top, both from the page
/// origin, in twips. The frame's lines stack down from `y_tw`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FramePosition {
    /// Left edge of the frame box from the page left, twips.
    pub x_tw: i32,
    /// Top edge of the frame box from the page top, twips.
    pub y_tw: i32,
}

/// One broken line ready for pagination (I-06): vertical metrics,
/// thread box and the explicit page break.
#[derive(Debug, Clone, PartialEq)]
pub struct LineFlow {
    /// Vertical metrics of the line (R-02).
    pub metrics: LineMetrics,
    /// Left offset of the line box from the column origin
    /// (R-05: the indent thread the line was broken to).
    pub box_left_tw: i32,
    /// Width of the line box (R-05).
    pub box_width_tw: i32,
    /// The line closes the page after it (`w:br type=page`,
    /// R-12 D8).
    pub page_break_after: bool,
    /// L-COLW stage c (I-06 amendment): an explicit `w:br type="column"`
    /// ends the column - the next line opens the next column at its top.
    pub column_break_after: bool,
    /// L-RIGHE-242 (I-06 amendment): the height of the inline image
    /// this line carries, `None` for a text line. An image line
    /// clears the page-anchored float reserve as a whole box.
    pub image_height_tw: Option<i32>,
}

/// An anchored (floating) image with its position data (T22d):
/// passed from engine to layout for absolute positioning.
/// After layout, `x_tw`/`y_tw`/`width_tw`/`height_tw` contain the resolved
/// absolute coordinates and size (top-down from page top).
#[derive(Debug, Clone, PartialEq)]
pub struct AnchoredImage {
    /// The interned image index (into `WalkOutput::images`).
    pub image_index: usize,
    /// The anchor position data from the parsed `wp:anchor`.
    pub position: docx_model::AnchorPosition,
    /// The paragraph index this anchor belongs to (for vertical
    /// positioning relative to the paragraph baseline).
    pub paragraph_index: usize,
    /// The section index (for page geometry).
    pub section_index: usize,
    /// Resolved absolute X coordinate (from page left, in twips).
    /// Set by `position_anchored_image` during pagination.
    pub x_tw: i32,
    /// Resolved absolute Y coordinate (top-down from page top, in twips).
    /// Set by `position_anchored_image` during pagination.
    pub y_tw: i32,
    /// Resolved width in twips (from `wp:extent` cx, EMU / 635).
    pub width_tw: i32,
    /// Resolved height in twips (from `wp:extent` cy, EMU / 635).
    pub height_tw: i32,
}

/// A VML textbox with resolved position and content (T22e).
#[derive(Debug, Clone, PartialEq)]
pub struct Textbox {
    /// The interned image index (into `WalkOutput::images`) for the
    /// background image if any (usually None for pure text boxes).
    pub image_index: Option<usize>,
    /// The original position data from the parsed `w:pict`.
    pub position: docx_model::TextboxPosition,
    /// The paragraph index this textbox belongs to (for vertical
    /// positioning relative to the paragraph baseline).
    pub paragraph_index: usize,
    /// The section index (for page geometry).
    pub section_index: usize,
    /// The walk index of this textbox (C3b, G3): the position in
    /// the engine's parallel `textbox_lines` vector - the composed
    /// lines of a textbox are its OWN. The L5-198 carrier keeps
    /// all 66 shapes in ONE host paragraph: matching by
    /// `(paragraph_index, section_index)` gave every textbox the
    /// first one's lines (its text ~45 times on the page, the
    /// other 65 lost).
    pub source_index: usize,
    /// Resolved absolute X coordinate (from page left, in twips).
    pub x_tw: i32,
    /// Resolved absolute Y coordinate (top-down from page top, in twips).
    pub y_tw: i32,
    /// Width in twips.
    pub width_tw: i32,
    /// Height in twips.
    pub height_tw: i32,
    /// Background fill color.
    pub fill: Option<docx_model::Color>,
    /// Border stroke color.
    pub stroke: Option<docx_model::Color>,
    /// Border stroke width in twips.
    pub stroke_width_tw: i32,
    /// The text lines inside the textbox, positioned relative to
    /// the textbox top-left (x_tw, y_tw = 0,0 at textbox origin).
    pub lines: Vec<LineFlow>,
}

/// A `v:line` stroke-box barrier (G3, law L-VLINE-WRAP, lotto 25,
/// verbale `TMP\g3\wt-vline-anchor\verbale.md`): the `v:line` half
/// of the topAndBottom wrap, the L-WPS3 textbox's twin in the
/// N2-1/L-W5 barrier machine. The region is the STROKE BOX
/// `[host_top + y - w/2, host_top + y + w/2]` (the from-y, the
/// strokeweight, the wrap distances 0 on every censused instance);
/// the engine collects one entry per wrapped, paragraph-relative
/// line and the layout arms it on the anchor paragraph's flow. The
/// stroke itself never renders (the wt-txbxfp lacuna 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VmlLineBarrier {
    /// The anchor paragraph's index into `Document::paragraphs`.
    pub paragraph_index: usize,
    /// The stroke box top, twips from the anchor paragraph's
    /// line-box top: the from-y minus half the strokeweight.
    pub region_top_tw: i32,
    /// The stroke box height, twips: the strokeweight.
    pub region_height_tw: i32,
}

/// A painted VML freeform with resolved position (G3, lotto 30, law
/// L-VMFREEFORM): the anchored polygon the engine normalized - the
/// box is ANCHOR-relative (the L-VMLRECT chain), the subpaths are
/// box-relative integer twip offsets, and the paginator places them
/// page-absolute exactly like the textboxes (the same
/// `resolve_horizontal`/`resolve_vertical` law). Pure output: a
/// freeform never concurs to the fit (zero flow consumption, the
/// measured law).
#[derive(Debug, Clone, PartialEq)]
pub struct Freeform {
    /// The anchor-relative box (the relatives, the offsets and the
    /// size, already through the group transform when a member).
    pub position: docx_model::TextboxPosition,
    /// The anchor paragraph's index into `Document::paragraphs`.
    pub paragraph_index: usize,
    /// The section index (for the page geometry).
    pub section_index: usize,
    /// The subpaths, points as (x, y) offsets from the box top-left
    /// in twips, in path order.
    pub subpaths: Vec<Vec<(i32, i32)>>,
    /// Whether each subpath closed with `x`.
    pub subpaths_closed: Vec<bool>,
    /// The fill color; `None` when the fill dropped or the shape is
    /// unfilled.
    pub fill: Option<docx_model::Color>,
    /// The stroke color; `None` when unstroked.
    pub stroke: Option<docx_model::Color>,
    /// The stroke width in twips (the quantized strokeweight).
    pub stroke_width_tw: i32,
    /// Resolved absolute X coordinate (from page left, in twips).
    /// Set by `assign_freeforms` during pagination.
    pub x_tw: i32,
    /// The HOST paragraph's resolved left indent (G3 law L-VML-M28):
    /// a Text-relative freeform rides the host's pen - the indent
    /// joins the horizontal origin. Filled by the engine walk; `0`
    /// for the freeforms the walk does not own.
    pub host_indent_tw: i32,
    /// Resolved absolute Y coordinate (top-down from page top, in
    /// twips). Set by `assign_freeforms` during pagination.
    pub y_tw: i32,
    /// The box width in twips.
    pub width_tw: i32,
    /// The box height in twips.
    pub height_tw: i32,
    /// Set on a freeform that is the shadow of its outlines (L-SHADOW,
    /// R-29): it draws that instead of a fill and a stroke.
    pub shadow: Option<docx_model::Shadow>,
}

/// The layout input (I-06): sections, paragraphs and tables,
/// already composed from I-02/I-03/I-05.
#[derive(Debug, Clone)]
pub struct Document {
    /// Section geometry, by index.
    pub sections: Vec<SectionFrame>,
    /// Paragraphs, by index (referenced by the blocks).
    pub paragraphs: Vec<ParagraphFlow>,
    /// Tables, by index (I-06 amendment, T17d).
    pub tables: Vec<TableFlow>,
    /// The document flow: paragraphs and tables in document
    /// order (I-06 amendment, T17d). Empty reads the paragraphs
    /// in vector order - the pre-T17d convention, body paragraphs
    /// only (T21b: the note tail never enters the fallback).
    pub blocks: Vec<FlowBlock>,
    /// The note vocabulary (I-06 amendment, T21b): the footnote
    /// and endnote flows - whose paragraphs live at the tail of
    /// `paragraphs`, never in `blocks` - and the line-level
    /// references that bind a body line to a footnote.
    pub notes: Notes,
    /// Anchored (floating) images from `wp:anchor` + `wrapNone`
    /// (T22d): collected by engine, positioned by paginate.
    pub anchored_images: Vec<AnchoredImage>,
    /// VML textboxes from `w:pict` (T22e): collected by engine,
    /// positioned by paginate.
    pub textboxes: Vec<Textbox>,
    /// The `v:line` stroke-box barriers (G3, law L-VLINE-WRAP):
    /// collected by the engine from the wrapped, paragraph-relative
    /// `v:line` shapes, armed by the paginator's N2-1 barrier
    /// machine (the L-WPS3 textbox's twin). Empty keeps the
    /// pre-law behavior.
    pub vml_lines: Vec<VmlLineBarrier>,
    /// The painted VML freeforms (G3, lotto 30, law L-VMFREEFORM):
    /// collected by the engine (the anchor-relative boxes and the
    /// box-relative polygons, z-sorted stably), placed by the
    /// paginator exactly like the textboxes. Pure output: they
    /// never concur to the fit.
    pub freeforms: Vec<Freeform>,
    /// The paragraphs that anchor BELOW a preceding top-level
    /// float's footprint (C3c, G3, law L-TFPUSH): the engine marks
    /// the FIRST paragraph with content after a floating table -
    /// its first line anchors at the float's exit boundary instead
    /// of the pre-table confine. The EMPTY paragraphs after the
    /// float keep the natural position (the 013749590 pin: they
    /// flow under the overlay).
    pub float_push: Vec<usize>,
    /// G3 (law L-SECTMARK-COALESCE, I-06 amendment): the MARK-ONLY
    /// paragraph indices - every placed line empty of content (the
    /// R-04 D3 pilcrow) and no anchored shape collected. When such a
    /// paragraph hosts an inline `w:sectPr` and its single line does
    /// not fit the last column of a page with content, the section
    /// break absorbs the mark: the next section starts directly on
    /// the following page and the mark never opens a page of its own
    /// (`TMP\g3\sectmark\step0_probes_v2.txt`, the w-coalesce probe).
    /// Fed by the engine; empty keeps the pre-law behavior.
    pub mark_only: Vec<usize>,
    /// L-BOXHOST (I-06 amendment): the paragraphs whose whole content is
    /// an anchored text box. When the box fits the page the host stays
    /// with it, even without room for its own mark below the box.
    /// A paragraph with nothing but its anchored picture counts too
    /// (L-SEATUP, R-45).
    pub empty_box_hosts: Vec<usize>,
    /// L-WORDBELOW (I-06 amendment, R-29): the lines that go below the
    /// object beside them, as (paragraph, line, twips), in order. A line
    /// that opens a page does not drop. [`SAME_LINE`] keeps the line on
    /// the baseline of the one before it (L-BOTHSIDES, R-29).
    pub line_drops: Vec<(usize, usize, i32)>,
    /// Whether `w:doNotUseHTMLParagraphAutoSpacing` is switched on
    /// (G3, law L-SPACINGSUM, I-06 amendment): the paragraph
    /// boundary sums `after + before` instead of the max. Fed by
    /// the engine from the model's settings flag.
    pub spacing_sum: bool,
    /// Whether the document was saved in the web view (law L-WEBSPACE,
    /// I-06 amendment): an automatic space is 49 twips there, unless
    /// `spacing_sum` sets it.
    pub web_view: bool,
}

/// The note vocabulary of the layout input (I-06 amendment,
/// T21b): the footnote and endnote flows and the references. The
/// note paragraphs live at the tail of `Document::paragraphs` -
/// from `start` on - and never in `blocks`: the paginator walks
/// the body blocks, then places the endnote flows after the last
/// one (law L7) and lays the footnotes bottom-anchored on the
/// page of their reference (laws L1/L2).
#[derive(Debug, Clone)]
pub struct Notes {
    /// Index of the first note paragraph in
    /// `Document::paragraphs`: every paragraph from here on is
    /// note content - exempt from the block-reference check and
    /// never read by the empty-blocks fallback.
    pub start: usize,
    /// The footnote flows, in sequence order (law L6).
    pub footnotes: Vec<NoteFlow>,
    /// The endnote flows, in sequence order: one area in flow
    /// after the last body block (law L7).
    pub endnotes: Vec<NoteFlow>,
    /// The line-level references, in walk order. A body line may
    /// carry more than one; a page renders a flow once, on the
    /// page of its first surviving reference.
    pub refs: Vec<LineNoteRef>,
    /// L-SEPLINE (I-06 amendment, R-27): the height of the separator
    /// above the notes - one line of the default paragraph style.
    pub separator_tw: i32,
}

impl Notes {
    /// The notes of a document without any: no flows, no
    /// references, the tail starting past the last paragraph.
    pub fn none(paragraph_count: usize) -> Self {
        Notes {
            start: paragraph_count,
            footnotes: Vec::new(),
            endnotes: Vec::new(),
            refs: Vec::new(),
            separator_tw: 0,
        }
    }
}

/// One note as the paginator sees it (I-06 amendment, T21b): the
/// indices of its paragraphs in `Document::paragraphs`, in order.
#[derive(Debug, Clone)]
pub struct NoteFlow {
    /// The note's paragraphs, top to bottom.
    pub paragraphs: Vec<usize>,
}

/// A line-level footnote reference (I-06 amendment, T21b): the
/// body line that carries it and the footnote flow it brings
/// (law L1: the flow renders on this line's page).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineNoteRef {
    /// Index of the body paragraph in `Document::paragraphs`
    /// (never a note paragraph: `validate` rejects it).
    pub paragraph: usize,
    /// Index of the line in that paragraph.
    pub line: usize,
    /// Index into `Notes::footnotes`.
    pub footnote: usize,
}

/// The last placed unit the next step builds on (private state
/// of `paginate`): a paragraph line or a table cell line.
#[derive(Clone, Copy)]
enum LastUnit {
    Para {
        paragraph: usize,
        line: usize,
        baseline_tw: i32,
    },
    Cell {
        table: usize,
        row: usize,
        cell: usize,
        paragraph: usize,
        line: usize,
        baseline_tw: i32,
        /// The declared-row box's slack at the exit (T28p): how far
        /// the row's box bottom sits below the departing line's
        /// bottom BEYOND the row's bottom margin - the atLeast
        /// floor above the stack, the exact box below the lines.
        /// The outgoing paragraph boundary adds it (the measured
        /// law); the adjacent-table arrival does not (unmeasured,
        /// declared lacuna).
        slack_tw: i32,
    },
}

/// One unit of placed content on the page under construction:
/// a paragraph line or a table row fragment (I-06 amendment,
/// T17d). Table fragments merge into the trailing `PageTable`
/// entry of the same table on push - a table's rows are
/// contiguous on a page because the keepNext chain never
/// crosses a table.
#[derive(Clone)]
enum Placed {
    Line(PageLine),
    Table(PageTable),
}

/// One topAndBottom barrier (N2-1 stage C, law L-W5; N2-5 stage B
/// extends it to the WPS shapes, law L-WPS3): the region geometry
/// of an anchored image or shape, in the anchor paragraph's flow
/// coordinates.
struct Barrier {
    /// The index into `Document::anchored_images` when the barrier
    /// renders an image.
    image_index: Option<usize>,
    /// The index into `Document::textboxes` when the barrier
    /// renders a WPS shape (N2-5).
    textbox_index: Option<usize>,
    /// The vertical origin of `offset_tw` (L-IMGWRAP, G3: the
    /// margin and page axes join the paragraph-relative law - the
    /// L5-202/203/208 golden carriers; the region is page-absolute
    /// there, the anchor paragraph's top never enters it).
    v_origin: BarrierOrigin,
    /// The posV offset (twips from the vertical origin).
    offset_tw: i32,
    /// The image height (twips).
    height_tw: i32,
    /// The top and bottom wrap distances (twips).
    dist_t_tw: i32,
    dist_b_tw: i32,
}

/// The region of an object the next columns of its page meet (L-WIDEOBJECT).
struct WideRegion {
    /// The index of the page.
    page: usize,
    /// The left and the right edge of the object.
    span: (i32, i32),
    /// The top and the bottom of the region.
    region: (i32, i32),
}

/// L-KEEPPICTURE (R-45): where the paragraph before the anchor starts in
/// `current`, when the seat its picture could not take cuts the first line
/// of that paragraph and a paragraph kept with it stands above.
fn cut_paragraph_start(
    doc: &Document,
    current: &[Placed],
    column_start: usize,
    seat_tw: i32,
) -> Option<usize> {
    let Placed::Line(tail) = current.last()? else {
        return None;
    };
    let start = current
        .iter()
        .position(|item| matches!(item, Placed::Line(l) if l.paragraph == tail.paragraph))?;
    if start <= column_start {
        return None;
    }
    let (Placed::Line(above), Placed::Line(first)) = (&current[start - 1], &current[start]) else {
        return None;
    };
    (doc.paragraphs[above.paragraph].keep_with_next
        && above.box_tw.y0_tw + above.box_tw.height_tw <= seat_tw
        && seat_tw < first.box_tw.y0_tw + first.box_tw.height_tw)
        .then_some(start)
}

/// The vertical origin of a barrier region (L-IMGWRAP).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BarrierOrigin {
    /// The anchor paragraph's first line top (N2-1, the measured
    /// law).
    Paragraph,
    /// The text area top of the anchor's section.
    Margin,
    /// The page top edge.
    Page,
}

/// L-BOXEFFECT (R-29): a wrap distance with its effect extent, in twips.
fn widened_tw(dist_emu: i64, effect_emu: i64) -> i32 {
    (dist_emu.saturating_add(effect_emu) / 635) as i32
}

/// The barrier origin of a vertical axis, `None` when the axis is
/// outside the law (the column axis is unmeasured).
fn barrier_origin(relative: docx_model::RelativeFrom) -> Option<BarrierOrigin> {
    match relative {
        docx_model::RelativeFrom::Paragraph => Some(BarrierOrigin::Paragraph),
        docx_model::RelativeFrom::Margin => Some(BarrierOrigin::Margin),
        docx_model::RelativeFrom::Page => Some(BarrierOrigin::Page),
        docx_model::RelativeFrom::Column => None,
    }
}

/// Where one cell of a split row resumes: the block, its line (the row,
/// for a nested table) and, inside a nested row, the cursors of its own
/// cells (L-NESTSPLIT).
#[derive(Debug, Clone, Default)]
struct CellCursor {
    cell: usize,
    block: usize,
    line: usize,
    inner: Vec<CellCursor>,
    /// The block already stands on the last page and only takes its room
    /// again (L-AFTERROOM).
    ghost: bool,
}

impl CellCursor {
    fn at(cell: usize, block: usize, line: usize) -> Self {
        Self {
            cell,
            block,
            line,
            inner: Vec::new(),
            ghost: false,
        }
    }
}

/// The cursor of a row that goes on only for the merged text beside it
/// (L-VMERGE-PAGES): no cell of the row resumes.
const BESIDE: usize = usize::MAX - 1;

/// Whether the text of a merged cell runs beside the rows it covers
/// (L-VMERGE-PAGES, R-18). A cell hosting a table keeps it in its row.
fn flows_beside(cell: &TableCellFlow) -> bool {
    cell.vmerge_rows > 0
        && cell
            .blocks
            .iter()
            .all(|b| !matches!(b, CellBlock::Table(_)))
}

/// The text of a merged cell on its way down the rows it covers
/// (L-VMERGE-PAGES, R-18, `sonda250.py`).
struct MergedText {
    row: usize,
    cell: usize,
    /// The last row the region covers.
    last_row: usize,
    /// Where the text resumes on the next page.
    rest: Option<CellCursor>,
    /// The last line on the open page and the bottom the text needs
    /// there; `None` when the page holds none of it yet.
    seat: Option<(PageCellLine, i32)>,
    /// A page boundary already cut the region.
    cut: bool,
}

impl MergedText {
    fn covers(&self, row: usize) -> bool {
        (self.row..=self.last_row).contains(&row)
    }
}

/// The seat of the merged text after `lines` placed: its last line and
/// the bottom it needs, with the trailing spacing once it is over.
fn merged_seat(
    row: &TableRowFlow,
    line: &PageCellLine,
    complete: bool,
) -> Option<(PageCellLine, i32)> {
    let para = &row.cells[line.cell].paragraphs[line.paragraph];
    let eff = effective_metrics(&para.line_rule, &para.lines[line.line]);
    let after = if complete {
        exit_lead_tw(&para.line_rule, &eff, para.lead_single_tw) + para.spacing_after_tw.max(0)
    } else {
        0
    };
    Some((line.clone(), line.baseline_tw + descent_tw(&eff) + after))
}

/// Cuts every region that goes on after the page: the merged lines below
/// `limit_tw`, where the rows of the page stop, resume on the next one.
/// The first line of a page always stays.
fn cut_merged_texts(
    merged: &mut Vec<MergedText>,
    current: &mut [Placed],
    table: &TableFlow,
    ti: usize,
    pending: usize,
    limit_tw: i32,
) {
    merged.retain(|text| text.covers(pending));
    for text in merged {
        text.cut = true;
        if text.seat.take().is_none() {
            continue;
        }
        let mut seen = false;
        let mut first_cut: Option<(usize, usize)> = None;
        for item in current.iter_mut() {
            let Placed::Table(entry) = item else { continue };
            if entry.table != ti {
                continue;
            }
            for fragment in &mut entry.rows {
                let row = fragment.row;
                fragment.lines.retain(|line| {
                    if line.host_row.unwrap_or(row) != text.row || line.cell != text.cell {
                        return true;
                    }
                    let stays = !seen
                        || (first_cut.is_none()
                            && line.box_tw.y0_tw + line.box_tw.height_tw <= limit_tw);
                    seen = true;
                    if !stays {
                        first_cut.get_or_insert((line.paragraph, line.line));
                    }
                    stays
                });
            }
        }
        if let Some((paragraph, line)) = first_cut {
            let blocks = &table.rows[text.row].cells[text.cell].blocks;
            let block = blocks
                .iter()
                .position(|b| matches!(b, CellBlock::Paragraph(p) if *p == paragraph))
                .unwrap_or(paragraph);
            text.rest = Some(CellCursor::at(text.cell, block, line));
        }
    }
}

/// The result of placing one row's lines (I-06 amendment, T17d):
/// the placed fragment, its running content bottom, the nested
/// fragments the row's cell blocks placed (T22b) and the per-cell
/// remaining cursors (L-ROWSPLIT-CUT: one `(cell, block, line)`
/// entry per cell whose stack crossed the cut, in cell order;
/// empty when the row completed).
struct RowPlacement {
    lines: Vec<PageCellLine>,
    nested: Vec<NestedRow>,
    content_bottom: i32,
    remaining: Vec<CellCursor>,
    /// LARGE (law L-SPLIT-CONT, verbale-large par. 23): the row's
    /// lines all placed but its full box (the lines plus the cell's
    /// trailing `w:spacing w:after`) does not fit the page - the
    /// row SPLITS: the lines stay as a fragment and the row's
    /// continuation re-opens the next page as an EMPTY slot (the
    /// walk's `usize::MAX` resume cursor).
    trailing_split: bool,
    /// The after that does not fit is lost: the minimum height of the
    /// row holds its text on the page (law L-ONECELL, R-32).
    after_falls: bool,
}

/// One nested-table row fragment placed inside a host cell (T22b):
/// the table it belongs to, its absolute left edge and clip, and
/// the row geometry itself. The caller pushes the host row first,
/// then the nested fragments in placement order.
struct NestedRow {
    table: usize,
    left_tw: i32,
    clip_right_tw: i32,
    row: PageTableRow,
}

/// The anchor of the next cell block within one cell (T22b): the
/// last placed line's cell-paragraph coordinates and baseline, or
/// the nested table's footprint end. `None` re-anchors at the
/// fragment's content top (the fresh-fragment law). `FloatTop` is
/// the T28q Q1 refinement: the tail after a floating table that
/// does not push re-anchors at the content top BARE - the
/// continuation's before law (L-ROWSPLIT-CUT 2) does not reach a
/// same-fragment float reset (the measured DDS1 flip pins it).
enum CellAnchor {
    Line((usize, usize, i32)),
    TableFootprint(i32),
    FloatTop,
}

/// `round_twips` (R-02 par. 4.3, R-06): nearest twip, half away
/// from zero. Declared duplication of `shaping`: the two crates
/// pin the rule independently (T11a precedent for the parse side).
fn round_twips(points: f64) -> i32 {
    (points * 20.0).round() as i32
}

fn ascent_tw(metrics: &LineMetrics) -> i32 {
    round_twips(metrics.ascent_pt)
}

fn descent_tw(metrics: &LineMetrics) -> i32 {
    round_twips(metrics.descent_pt)
}

/// The room of a paragraph rule (R-04 section 4.1 errata; L-BSTYLE, R-19
/// par. 7): `space + width/8` points, three widths for a double; absence
/// and `Nil` contribute nothing.
fn border_tw(border: Option<&BorderBottom>) -> i32 {
    match border {
        Some(border) if border.style != BorderStyle::Nil => {
            let pens = if border.style == BorderStyle::Double {
                3.0
            } else {
                1.0
            };
            round_twips(border.space_pt as f64 + pens * border.width_eighths as f64 / 8.0)
        }
        _ => 0,
    }
}

/// The sides and the fill of a paragraph box (I-06 amendment, laws
/// L-PBDRSIDE and L-PARASHD, R-26).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoxSides {
    /// The left edge of the box from the column left: the smaller of the
    /// indent and the first line. `None` reads it from the lines.
    pub left_tw: Option<i32>,
    /// The left border.
    pub left: Option<BorderBottom>,
    /// The right border.
    pub right: Option<BorderBottom>,
    /// `w:between` is declared (law L-PBDRBETWEEN, R-26): the paragraph
    /// keeps the room of its bottom border inside the box.
    pub between: bool,
    /// A style or the defaults declare it: it only counts for the
    /// paragraph above.
    pub between_inherited: bool,
    /// The fill behind the box.
    pub fill: Option<Color>,
}

impl BoxSides {
    /// L-PBDRBETWEEN (R-26): the paragraph parts its box from the next one,
    /// which stays open only when it declares `w:between` itself.
    fn parts_below(&self) -> bool {
        self.between || self.between_inherited
    }
}

/// Whether two paragraphs stand in one border box (law L-PBDRBOX,
/// R-26): neighbours in the flow, the same borders - the space apart -
/// and the same extents. The box then has no rule and no room between
/// them. The extents come from the lines: a one-line paragraph with a
/// `firstLine` indent reads narrower than its box (declared gap).
fn shares_box(doc: &Document, prev: usize, next: usize) -> bool {
    let (a, b) = (&doc.paragraphs[prev], &doc.paragraphs[next]);
    let ink = |border: &Option<BorderBottom>| {
        border
            .as_ref()
            .filter(|side| side.style != BorderStyle::Nil)
            .map(|side| (side.style.clone(), side.width_eighths, side.color))
    };
    let sides = |para: &ParagraphFlow| {
        [
            ink(&para.border_top),
            ink(&para.border_bottom),
            ink(&para.sides.left),
            ink(&para.sides.right),
        ]
    };
    let borders = sides(a);
    if borders.iter().all(Option::is_none)
        || borders != sides(b)
        || a.sides.parts_below() != b.sides.between
        || a.section != b.section
        || a.out_of_flow
        || b.out_of_flow
    {
        return false;
    }
    let extents = |para: &ParagraphFlow| {
        let lines = para.lines.iter().map(|line| line.box_left_tw).min();
        let left = para.sides.left_tw.or(lines);
        let right = para
            .lines
            .iter()
            .map(|line| line.box_left_tw + line.box_width_tw)
            .max();
        (left, right)
    };
    extents(a) == extents(b) && follows(doc, prev, next)
}

/// L-PBDRBETWEEN (R-26): two neighbours that both declare `w:between` leave
/// only the `w:space` of the upper one's bottom border, even when their
/// borders differ.
fn between_room_tw(para: &ParagraphFlow) -> i32 {
    para.border_bottom
        .as_ref()
        .filter(|side| side.style != BorderStyle::Nil)
        .map_or(0, |side| round_twips(f64::from(side.space_pt)))
}

/// Whether the two paragraphs are neighbours in the flow.
fn follows(doc: &Document, prev: usize, next: usize) -> bool {
    if doc.blocks.is_empty() {
        next == prev + 1
    } else {
        doc.blocks.windows(2).any(|pair| {
            matches!(pair, [FlowBlock::Paragraph(p), FlowBlock::Paragraph(n)]
                    if *p == prev && *n == next)
        })
    }
}

/// The effective vertical metrics of a line (R-02 section 4.7
/// errata, task T12a): under `exact { twips: N }` the line box is
/// N tall with the baseline at 80% - `a = round(0.8 * N)` and
/// `d = N - a` in twips (0.8N and 0.2N never land on a rounding
/// tie, so the parts sum to exactly N) - and those box parts
/// replace the font parts in every vertical use: the page-top
/// anchor, the boundary natural term (R-04 section 4.1 second
/// errata), the fit test and the rendering box. `single_tw` stays
/// font-based: the exact rule reads no single. The T17d cell
/// paragraphs read the same law (I-06 amendment, gap 3 of T17c
/// closed).
/// Under `auto { line: N }` with N < 240 the line reads the
/// T28s/T28s-bis percent box (`shaping::auto_box_tw`): the golden
/// master quantizes the proportion to an integer percent, truncates
/// the height and places the baseline at 80% of the box - the same
/// substitution pattern as `exact`, measured on the DDS1 nota
/// (verbale T28s) with the T28s-bis refinement that the INTRA step
/// rounds the fractional parts (the real wobble, the regression of
/// the trunc-only reading). N >= 240, `single` and `atLeast` keep
/// the font parts (the extra law lives in `shaping`).
fn effective_metrics(rule: &shaping::LineRule, line: &LineFlow) -> LineMetrics {
    match *rule {
        shaping::LineRule::Exact { twips } => {
            let ascent_tw = (twips as f64 * 0.8).round() as i32;
            LineMetrics {
                ascent_pt: ascent_tw as f64 / 20.0,
                ambient_ascent_pt: 0.0,
                descent_pt: (twips - ascent_tw) as f64 / 20.0,
                single_tw: line.metrics.single_tw,
                blank_single_tw: 0,
            }
        }
        shaping::LineRule::Auto { line: n } if n < 240 => {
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

/// What the multiple of a paragraph leaves below a line of images
/// (L-SEPLINE, R-27): part of the descent, but not of the text. The
/// descent is `(ratio - 1) * strut` plus what an image shorter than the
/// strut, the line of the style, leaves empty; no other line has a zero
/// single.
fn image_excess_tw(rule: &shaping::LineRule, line: &LineFlow) -> i32 {
    match (rule, line.image_height_tw) {
        (&shaping::LineRule::Auto { line: n }, Some(_))
            if n > 240 && line.metrics.single_tw == 0 =>
        {
            let (height_tw, descent_tw) = (ascent_tw(&line.metrics), descent_tw(&line.metrics));
            let strut_tw = f64::from(height_tw + descent_tw) * 240.0 / f64::from(n);
            let empty_tw = (strut_tw.round() as i32 - height_tw).max(0);
            descent_tw - empty_tw
        }
        _ => 0,
    }
}

/// G3 (law L-ATLEAST-ANCHOR, `TMP\g3\diag-c10\verbale.md` section 1,
/// probes `TMP\g3\wt-atleast\step0_leggi.py`): under
/// `atLeast { twips: N }` with N beyond the line's NATURAL box
/// (A + D), LibreOffice puts the extra ABOVE the ink - the line
/// lives in the stride box
/// `[baseline - A - shift, baseline + D + extra - shift]` (height
/// A + D + extra, the unchanged advance) with the ink at the
/// BOTTOM, so the anchor baseline is `anchor + A + shift` with
/// `shift = max(0, N - natural)`. We used to anchor the ink at the
/// TOP of the stride (every atLeast block sat `shift` too high -
/// the L1-009 constant dy). `auto` never moves the anchor (probe
/// step6h) and `exact` keeps its own 80% box (T12a). The boundary
/// composition keeps the downstream invariant: the departing box
/// ends `extra - shift` below the ink and the arriving line's box
/// TOP anchors at the boundary - see `departing_extra` and the
/// three `boundary_advance_tw` seats.
fn at_least_shift_tw(rule: &shaping::LineRule, metrics: &LineMetrics) -> i32 {
    if let shaping::LineRule::AtLeast { twips } = *rule {
        (twips - ascent_tw(metrics) - descent_tw(metrics)).max(0)
    } else {
        0
    }
}

/// The rule extra a departing line carries into a block boundary
/// (R-04 section 4.1 errata; the table incoming law of the I-06
/// amendment reads it without the arriving ascent). Declared
/// duplication of the extra law inside `shaping::
/// boundary_advance_tw` - the crates pin it independently.
/// G3 (law L-ATLEAST-ANCHOR): under `atLeast` the departing
/// contribution is `extra - shift` - the shift moved the ink to
/// the box bottom, so the box ends only `extra - shift` below the
/// ink (probe P1: the exit gap stays at the bare natural step for
/// every N when single == natural). Below the natural box the
/// shift is zero and the pre-law extra survives untouched (the
/// probe5b corpus regime).
fn departing_extra(rule: &shaping::LineRule, metrics: &LineMetrics) -> i32 {
    match *rule {
        // T28s-bis: the percent box carries the rule - an
        // auto-below-single departing line contributes no extra
        // (the font law's negative extra was the measured defect).
        shaping::LineRule::Auto { line } if line < 240 => 0,
        shaping::LineRule::Auto { line } => {
            let single = metrics.single_tw.max(metrics.blank_single_tw);
            (((line - 240) as f64 / 240.0) * single as f64).trunc() as i32
        }
        shaping::LineRule::AtLeast { twips } => {
            let box_tw = if metrics.single_tw == 0 {
                ascent_tw(metrics) + descent_tw(metrics)
            } else {
                metrics.single_tw
            };
            (twips - box_tw).max(0) - at_least_shift_tw(rule, metrics)
        }
        shaping::LineRule::Exact { .. } => 0,
    }
}

/// G3 (law L-CELL-EXIT-LEAD, errata L-EXIT-bis, `TMP\g3\exitbis\
/// \verbale-passo0.md`): the trailing lead below the ink of a
/// table row - an `auto N > 240` cell paragraph contributes
/// `trunc((N - 240)/240 * S)` where S is the PARAGRAPH'S OWN
/// style-chain single (`CellParagraphFlow::lead_single_tw`, the
/// L-TBLROW-STACK-bis refinement - the standard-metrics single at
/// the paragraph's pStyle-chain size, the L-DEF-11 fallback when
/// no `w:sz` survives), NOT the full font-proportional extra
/// (that is the INTERIOR pitch law, L-LINEXIT-CELL) and NOT a
/// flat twip count. The probe matrix: the lead is font-free
/// (Arial 10/11/22, TNR 12 and Calibri cells all measure the
/// same S at one chain size) and scales only with the chain's
/// size (12.60 pt at 11 pt, 25.25 at 22 pt - the
/// standard-metrics reading 2355/2048 em, LO's own value 1 tw
/// below its mm100 quantization). The original flat
/// `(N - 240)/20` calibration was an artifact of the L2-047
/// bisection (the trHeight-288-lifted mutant baseline; the
/// golden's real F: row measures a 12.60 pt lead). Every other
/// rule keeps the `departing_extra` reading (declared lacuna:
/// `atLeast`, `exact` and the percent box are unmeasured in this
/// seat; a multi-line cell carries the same trailing ONCE below
/// its last line).
fn exit_lead_tw(rule: &shaping::LineRule, metrics: &LineMetrics, exit_single_tw: i32) -> i32 {
    match *rule {
        shaping::LineRule::Auto { line } if line > 240 => {
            shaping::cell_tail_lead_tw(line, exit_single_tw)
        }
        _ => departing_extra(rule, metrics),
    }
}

/// G3 (law L-AUTOSPACE, `TMP\g3\autospace\verbale-passo0.md`): the
/// HTML auto-spacing constant LibreOffice renders for an ACTIVE
/// `w:beforeAutospacing`/`w:afterAutospacing` (="1") in place of the
/// declared term - 14 pt measured flat on the parametric matrix
/// (X = 0/160/400 all render 14.0: a REPLACEMENT, not a max with the
/// declared value; font-size independent at 10/12/20 pt; both term
/// sides; every boundary that is not same-numId, the non-list exit
/// measurement x-auto1-after 291.4 -> 297.4 included).
const AUTOSPACING_HTML_TW: i32 = 280;
/// The same constant under `w:doNotUseHTMLParagraphAutoSpacing`
/// (L-SPACINGSUM, `Document::spacing_sum`): 5 pt measured flat
/// (`compat2.txt`, X- and size-independent). The boundary composition
/// rule is untouched by both laws - the constant takes the term slot
/// and the ordinary max (sum under the flag) composes it
/// (`compose.txt`: max(280, D) without, 100 + D with the flag).
const AUTOSPACING_FLAG_TW: i32 = 100;
/// The same constant in the web view (law L-WEBSPACE, R-04 par. 4.7,
/// `sonda259.py` to `sonda261.py`).
const AUTOSPACING_WEB_TW: i32 = 49;

/// The effective value of one spacing term under L-AUTOSPACE: an
/// ACTIVE autospacing attribute replaces the declared term with the
/// HTML constant (flag-scaled); the inactive value ="0" and the
/// absent attribute keep the declared value (the errata's exit pin).
fn autospacing_term_tw(doc: &Document, attr: Option<bool>, declared: i32) -> i32 {
    if attr == Some(true) {
        if doc.spacing_sum {
            AUTOSPACING_FLAG_TW
        } else if doc.web_view {
            AUTOSPACING_WEB_TW
        } else {
            AUTOSPACING_HTML_TW
        }
    } else {
        declared
    }
}

/// The space a paragraph opens with below a table (L-TABLEAUTO, R-04).
fn opening_space_tw(doc: &Document, para: &ParagraphFlow) -> i32 {
    autospacing_term_tw(doc, para.before_autospacing, para.spacing_before_tw).max(0)
}

/// The font-metric part of a paragraph boundary: the R-04 errata step
/// when the section has no line pitch, the docGrid quantized step
/// (L-GRIDLAW, `ceil(natural / pitch) * pitch`) when it does.
fn boundary_font_step(
    doc: &Document,
    prev_section: usize,
    line_rule: &shaping::LineRule,
    prev_eff: &LineMetrics,
    next_eff: &LineMetrics,
) -> i32 {
    match doc.sections[prev_section].grid_line_pitch_tw {
        Some(pitch) => shaping::grid_line_advance_tw(prev_eff, next_eff, pitch),
        None => shaping::boundary_advance_tw(prev_eff, next_eff, line_rule),
    }
}

/// The spacing terms two consecutive paragraphs put at their boundary:
/// the `after` of the first and the `before` of the second.
fn boundary_terms_tw(
    doc: &Document,
    prev_para: &ParagraphFlow,
    next_para: &ParagraphFlow,
) -> (i32, i32) {
    // R-04 section 4.1 errata (T16a) + G3 (law L-CTX-BEFORE,
    // batch 16, `TMP\g3\consentement\verbale.md` sections 3-5):
    // `w:contextualSpacing` suppresses the spacing terms at a
    // same-style boundary - the `after` of A when A carries the
    // flag, the `before` of B when B does (law L-CTXOWN). Under
    // `doNotUseHTMLParagraphAutoSpacing` (L-SPACINGSUM) the `before`
    // of B needs the flag of both: the L5-178 form applies the
    // before=465 below an explicit w:val="0". The extra, the border
    // and the max-vs-sum rule are untouched.
    let same_style = prev_para.style_key == next_para.style_key;
    // G3 (law L-LISTSPACING, ERRATA of batch 10,
    // `TMP\g3\lsp-errata\verbale-passo0.md`): two adjacent
    // paragraphs of the same EFFECTIVE list drop a spacing term
    // only when the term's OWNING paragraph carries an effective
    // autospacing attribute - the implicit list-continuity
    // contextualSpacing exists only in the auto mode, and it is
    // per-term (the b160 matrix cell: afterAutospacing with a
    // declared before=160 keeps max(0, 160) = 160). The value of
    // the attribute is inert: LibreOffice ignores it, "0"
    // activates the mode too (auto0-both == auto1-both intra);
    // toward a NON-list neighbour the declared value survives
    // (the exit measurement). Without the attribute the terms
    // apply normally even between same-numId paragraphs (L4-096:
    // LO applies after=160, our old engine sat at the after=0
    // position). A separate predicate from T16a's same_style on
    // purpose: the list law is relation-owned (both terms die
    // regardless of flags and styles only in the auto mode), the
    // T16a flag owns only its own term; the two suppressions OR
    // together.
    let same_list = matches!(
        (prev_para.num_id, next_para.num_id),
        (Some(id), Some(other)) if id == other && id != 0
    );
    let after = if (same_list && prev_para.after_autospacing.is_some())
        || (same_style && prev_para.contextual_spacing)
    {
        0
    } else {
        autospacing_term_tw(doc, prev_para.after_autospacing, prev_para.spacing_after_tw)
    };
    let before = if (same_list && next_para.before_autospacing.is_some())
        || (same_style
            && next_para.contextual_spacing
            && (prev_para.contextual_spacing || !doc.spacing_sum))
    {
        0
    } else {
        autospacing_term_tw(
            doc,
            next_para.before_autospacing,
            next_para.spacing_before_tw,
        )
    };
    (after, before)
}

/// What the terms become (law L-SPACINGSUM).
fn boundary_gap_tw(doc: &Document, (after, before): (i32, i32)) -> i32 {
    if doc.spacing_sum {
        after + before
    } else {
        after.max(before)
    }
}

/// The space a paragraph with its own page break keeps at the top of the
/// page it opens (R-40, law L-BREAKSPACE): what its `before` adds to the
/// `after` that stays behind.
fn kept_before_tw(doc: &Document, last: Option<LastUnit>, para: &ParagraphFlow) -> i32 {
    match last {
        Some(LastUnit::Para { paragraph, .. }) => {
            let terms = boundary_terms_tw(doc, &doc.paragraphs[paragraph], para);
            boundary_gap_tw(doc, terms) - terms.0
        }
        Some(_) => autospacing_term_tw(doc, para.before_autospacing, para.spacing_before_tw),
        None => 0,
    }
}

/// The space the first paragraph of a new section keeps at the top of its
/// page (R-40, law L-BREAKSPACE): the same as after its own page break,
/// but the empty section mark below a table takes nothing away. An
/// automatic space stays out (L-AUTOSPACE).
fn section_before_tw(
    doc: &Document,
    done: &[FlowBlock],
    last: Option<LastUnit>,
    para: &ParagraphFlow,
) -> i32 {
    if para.before_autospacing == Some(true) {
        return if doc.spacing_sum {
            AUTOSPACING_FLAG_TW
        } else {
            0
        };
    }
    let bare_mark = matches!(done, [.., FlowBlock::Table(_), FlowBlock::Paragraph(mark)]
        if doc.mark_only.contains(mark));
    match last {
        Some(_) if !bare_mark => kept_before_tw(doc, last, para),
        _ => para.spacing_before_tw,
    }
}

/// The vertical step between two consecutive lines of a run
/// (R-02 within a paragraph, R-04 section 4.1 errata across the
/// boundary: the extra and the border belong to the departing
/// paragraph).
fn step_between(doc: &Document, prev: (usize, usize), next: (usize, usize)) -> i32 {
    let prev_para = &doc.paragraphs[prev.0];
    let next_para = &doc.paragraphs[next.0];
    let prev_line = &prev_para.lines[prev.1];
    let next_line = &next_para.lines[next.1];
    let prev_eff = effective_metrics(&prev_para.line_rule, prev_line);
    let next_eff = effective_metrics(&next_para.line_rule, next_line);
    if prev.0 == next.0 {
        match doc.sections[prev_para.section].grid_line_pitch_tw {
            Some(pitch) => shaping::grid_line_advance_tw(&prev_eff, &next_eff, pitch),
            None => shaping::line_advance_tw(&prev_eff, &next_eff, &prev_para.line_rule),
        }
    } else {
        let terms = boundary_terms_tw(doc, prev_para, next_para);
        // G3 (law L-ATLEAST-ANCHOR): the boundary composition reads
        // the stride boxes - the departing box ends `extra - shift`
        // below the ink (the shift moved the ink to its box bottom)
        // and the arriving line's box TOP anchors at the boundary,
        // its ink sitting `shift` lower. The correction keeps every
        // downstream position invariant: only the atLeast block's
        // own ink moves. The shaping mirror keeps the pre-law
        // reading (declared duplication drift, the I-05 mirror
        // realigns at the next shaping window - the two crates pin
        // the boundary independently, T11a precedent).
        boundary_font_step(doc, prev_para.section, &prev_para.line_rule, &prev_eff, &next_eff)
            + at_least_shift_tw(&next_para.line_rule, &next_line.metrics)
            - at_least_shift_tw(&prev_para.line_rule, &prev_line.metrics)
            // G3 (law L-SPACINGSUM): `w:doNotUseHTMLParagraphAutoSpacing`
            // sums the two spacing terms instead of taking the max
            // (R-04 D1 without the flag; the L4-160 pitch probes:
            // after=284 + before=120 = 404 tw with it, 284 without).
            + boundary_gap_tw(doc, terms)
            + if prev_para.sides.parts_below() && next_para.sides.between {
                between_room_tw(prev_para)
            } else if shares_box(doc, prev.0, next.0) {
                0
            } else {
                border_tw(prev_para.border_bottom.as_ref())
                    + border_tw(next_para.border_top.as_ref())
            }
    }
}

/// The vertical step between two consecutive lines of one cell
/// (I-06 amendment, T17d): the cell twin of the body rhythm -
/// `line_advance_tw` within a cell paragraph, the R-04 section
/// 4.1 errata boundary across two (the mirror of the T17c
/// `cell_height` arithmetic in the engine). No widow or keep
/// rules exist inside cells (L4).
fn cell_step(
    cell: &TableCellFlow,
    prev: (usize, usize),
    next: (usize, usize),
    next_eff: &LineMetrics,
) -> i32 {
    let prev_para = &cell.paragraphs[prev.0];
    let prev_line = &prev_para.lines[prev.1];
    let prev_eff = effective_metrics(&prev_para.line_rule, prev_line);
    if prev.0 == next.0 {
        shaping::line_advance_tw(&prev_eff, next_eff, &prev_para.line_rule)
    } else {
        let next_para = &cell.paragraphs[next.0];
        // G3 (law L-ATLEAST-ANCHOR): the same box-bottom departing
        // and box-top arriving correction of `step_between` - the
        // cell twin of the boundary.
        // L-CELL-CONTEXT: the body's same-style contextualSpacing
        // AND gate, mirrored from `cell_boundary_spacing_tw`.
        let same_style = prev_para.style_id == next_para.style_id;
        let after = if same_style && prev_para.contextual_spacing {
            0
        } else {
            prev_para.spacing_after_tw.max(0)
        };
        let before = if same_style && prev_para.contextual_spacing && next_para.contextual_spacing {
            0
        } else {
            next_para.spacing_before_tw.max(0)
        };
        shaping::boundary_advance_tw(&prev_eff, next_eff, &prev_para.line_rule)
            + at_least_shift_tw(
                &next_para.line_rule,
                &cell.paragraphs[next.0].lines[next.1].metrics,
            )
            - at_least_shift_tw(&prev_para.line_rule, &prev_line.metrics)
            + after.max(before)
            + border_tw(prev_para.border_bottom.as_ref())
    }
}

/// Whether the last placed unit closes the page after itself
/// (R-12 D8): only a paragraph line can carry the explicit break.
/// A cell line never does (T17c: a hard break inside a cell
/// splits the segments but closes no page).
fn last_closes_page(last: Option<LastUnit>, doc: &Document) -> bool {
    matches!(
        last,
        Some(LastUnit::Para { paragraph, line, .. })
            if doc.paragraphs[paragraph].lines[line].page_break_after
    )
}

/// The (paragraph, line) pairs of the placed lines in a page
/// suffix (the `block_fits_fresh_page` input): the suffix of a
/// keepNext retreat never crosses a table - the chain breaks
/// there, a table is a barrier - so table fragments drop out
/// only defensively.
fn line_pairs(placed: &[Placed]) -> Vec<(usize, usize)> {
    placed
        .iter()
        .filter_map(|item| match item {
            Placed::Line(line) => Some((line.paragraph, line.line)),
            Placed::Table(_) => None,
        })
        .collect()
}

/// The note separator geometry (T21b, laws L3/L4): the band
/// starts 2 tw left of the column, runs 2880 tw (144 pt) long and
/// 10 tw (0.5 pt) thick. L-SEPLINE (R-27, `sonda347.py`): the separator
/// takes one line of the default paragraph style above the notes, and the
/// band tops this share of that line over the first note.
const SEPARATOR_LEFT_OFFSET_TW: i32 = 2;
const SEPARATOR_WIDTH_TW: i32 = 2880;
const SEPARATOR_THICKNESS_TW: i32 = 10;
const SEPARATOR_GAP_PER_MILLE: i32 = 407;

/// The page-count backstop (the 6 dic 2026 incident): see the guard
/// at the top of the pagination walk.
const MAX_PAGES: usize = 100_000;

/// The footnote flows a set of placed body lines brings (T21b,
/// law L1): the references whose line is among `pairs`, in walk
/// order, each flow once (a page renders a note once however many
/// references on it point there).
fn page_footnotes(doc: &Document, pairs: &[(usize, usize)]) -> Vec<usize> {
    let mut flows = Vec::new();
    for r in &doc.notes.refs {
        if pairs.contains(&(r.paragraph, r.line)) && !flows.contains(&r.footnote) {
            flows.push(r.footnote);
        }
    }
    flows
}

/// L-NOTECARRY (G3, the L4-162 lost notes): the left membership
/// bound of one column - column 0 owns everything to its left
/// (nothing stands there), any other column tolerates one gap of
/// negative indent on the left. The note machinery decides which
/// column a placed line belongs to from this bound plus the
/// column's right edge: a paragraph with a negative effective
/// indent (the real shape: `w:ind w:left="-5"`, and a `hanging`
/// larger than the resolved `left`) places its lines a few twips
/// LEFT of the column edge, and the former half-open left-edge
/// test (`x0 >= col_lo`) assigned them to NO column - the
/// footnote reference never entered any page's flows, the
/// superscript number rendered while the note vanished from every
/// page (bodies 1, 2 and 9 of the L4-162 walk). The left EDGE
/// stays the anchor (a line wider than its column still lands in
/// its own column - its left edge never moves right with the
/// width); a negative indent deeper than the gap in a non-first
/// column is a declared gap (zero instances - the Word quirk is
/// -5 tw).
/// L-RIGHE-242: the bottom of the page-anchored table fragments already
/// placed in the current column - the reserve an image line must clear
/// as a whole box (the float's footprint, read from the placed rows).
fn float_reserve_bottom(current: &[Placed], column_start: usize) -> i32 {
    current[column_start..]
        .iter()
        .filter_map(|item| match item {
            Placed::Table(table) => Some(table),
            _ => None,
        })
        .flat_map(|table| table.rows.iter())
        .map(|row| row.top_tw + row.height_tw)
        .fold(i32::MIN, i32::max)
}

fn column_left_bound(frame: &SectionFrame, column: u32) -> i32 {
    if column == 0 {
        i32::MIN
    } else {
        frame.column_left_tw(column) - frame.column_gap_after_tw((column - 1) as usize)
    }
}

/// L-NOTECARRY: the membership test itself - the line's left edge
/// against the column's [left bound, right edge).
fn line_in_column(x0_tw: i32, left_bound: i32, col_hi: i32) -> bool {
    x0_tw < col_hi && x0_tw >= left_bound
}

/// L-NOTETBL (G3, family D5 of `TMP\g3\diag-d2\verbale.md`): the
/// footnote flows the placed table cell lines carry - the cell twin
/// of the `Placed::Line` pairs the body sites read. One lookup per
/// placed cell line (the engine recorded the flows per line,
/// index-aligned), deduplicated, column-filtered like the body
/// lines.
fn placed_cell_note_flows<'a>(
    doc: &Document,
    tables: impl Iterator<Item = &'a PageTable>,
    left_bound: i32,
    col_hi: i32,
) -> Vec<usize> {
    let mut flows = Vec::new();
    for table in tables {
        let Some(model) = doc.tables.get(table.table) else {
            continue;
        };
        for row in &table.rows {
            for line in &row.lines {
                let Some(cells) = model.rows.get(row.owner(line)) else {
                    continue;
                };
                if !line_in_column(line.box_tw.x0_tw, left_bound, col_hi) {
                    continue;
                }
                let Some(line_flows) = cells
                    .cells
                    .get(line.cell)
                    .and_then(|cell| cell.paragraphs.get(line.paragraph))
                    .and_then(|paragraph| paragraph.note_flows.get(line.line))
                else {
                    continue;
                };
                for &flow in line_flows {
                    if !flows.contains(&flow) {
                        flows.push(flow);
                    }
                }
            }
        }
    }
    flows
}

/// L-NOTETBL: the placed cell lines' flows join the body ones in
/// WALK ORDER - the flow index IS the sequence (the numbers count
/// the references in document order), so the ascending sort
/// interleaves the two sources exactly and is a no-op on a body-only
/// list (already ascending).
fn merge_cell_flows(flows: &mut Vec<usize>, cell_flows: Vec<usize>) {
    for flow in cell_flows {
        if !flows.contains(&flow) {
            flows.push(flow);
        }
    }
    flows.sort_unstable();
}

/// The (paragraph, line) pairs of a set of footnote flows (T21b):
/// the flows' paragraphs concatenated, in sequence order.
fn footnote_pairs(doc: &Document, flows: &[usize], part: NotePart) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    for &flow in flows {
        let note = note_lines(doc, flow);
        pairs.extend_from_slice(&note[part.lines(flow, note.len())]);
    }
    pairs
}

/// The (paragraph, line) pairs of one whole footnote.
fn note_lines(doc: &Document, flow: usize) -> Vec<(usize, usize)> {
    doc.notes.footnotes[flow]
        .paragraphs
        .iter()
        .flat_map(|&pi| (0..doc.paragraphs[pi].lines.len()).map(move |li| (pi, li)))
        .collect()
}

/// Lays a note stack from a virtual top of 0 (T21b, law L5): the
/// first line anchors one effective ascent below the top, the
/// following lines step with the body rhythm - `line_advance_tw`
/// within a note paragraph, the R-04 section 4.1 errata boundary
/// across two (the measured between-notes step: boundary plus
/// `max(after, before)`). Returns the baselines and the content
/// bottom of the last line. The caller guarantees a non-empty
/// `pairs` (the flows own paragraphs, the paragraphs own lines).
fn note_baselines(doc: &Document, pairs: &[(usize, usize)]) -> (Vec<i32>, i32) {
    let mut baselines = Vec::with_capacity(pairs.len());
    for (i, &(pi, li)) in pairs.iter().enumerate() {
        let para = &doc.paragraphs[pi];
        let eff = effective_metrics(&para.line_rule, &para.lines[li]);
        let baseline = if i == 0 {
            ascent_tw(&eff)
        } else {
            baselines[i - 1] + step_between(doc, pairs[i - 1], (pi, li))
        };
        baselines.push(baseline);
    }
    let (lp, ll) = pairs[pairs.len() - 1];
    let last_para = &doc.paragraphs[lp];
    let last_eff = effective_metrics(&last_para.line_rule, &last_para.lines[ll]);
    let bottom = baselines[baselines.len() - 1] + descent_tw(&last_eff);
    (baselines, bottom)
}

/// The note-area floor of a page (T21b, lacuna 1 of the T21
/// verbale): when the placed lines bring footnotes, the body fit
/// bottom pulls up above the separator. The stack is bottom-
/// anchored first (law L2), so the geometry follows from the stack
/// height alone: the separator rule tops `area_bottom - height -
/// gap`, and the rule is itself a line of the note font - its line
/// box lifts the floor one note ascent above the rule (T21c law,
/// leg-10 p6: LO stops the body a note ascent above the rule and
/// pushes the block MCP let slide under it). A collision the floor
/// cannot resolve stays a declared gap.
/// The note-area floor over an explicit flow list (T31l, law
/// L-NOTECONT): the same geometry as [`note_floor`], on the
/// aggregated stack the caller hands in - the walk computes which
/// notes join the page (a note that does not fit defers to the
/// next page instead of raising the floor).
fn note_floor_flows(
    doc: &Document,
    flows: &[usize],
    part: NotePart,
    area_bottom: i32,
) -> Option<i32> {
    let stack = footnote_pairs(doc, flows, part);
    if stack.is_empty() {
        return None;
    }
    let (_, bottom) = note_baselines(doc, &stack);
    Some(area_bottom - bottom - doc.notes.separator_tw)
}

/// The note separator as a page rule (T21b, laws L3/L4): a black
/// band (`None` color: the Word default at draw time) from
/// `text_left - 2`, 2880 tw long, 10 tw thick, topping 104 tw
/// above the first note line top.
fn note_separator(doc: &Document, first_line_top: i32, text_left: i32) -> PageRule {
    let gap_tw = (doc.notes.separator_tw * SEPARATOR_GAP_PER_MILLE + 500) / 1000;
    PageRule {
        x0_tw: text_left - SEPARATOR_LEFT_OFFSET_TW,
        x1_tw: text_left - SEPARATOR_LEFT_OFFSET_TW + SEPARATOR_WIDTH_TW,
        top_tw: first_line_top - gap_tw,
        thickness_tw: SEPARATOR_THICKNESS_TW,
        color: None,
    }
}

/// The footnote area of one page (T21b, laws L1-L4): the stack of
/// the notes the page's surviving references bring, bottom-
/// anchored so the last line's content bottom sits on the
/// effective area bottom (L2), plus the separator above it.
/// The footnote areas of one page (T21b laws L1-L4, the T31j
/// per-column amendment): the notes grouped by the COLUMN that
/// carries their reference, each stack bottom-anchored in its own
/// column so the last line's content bottom sits on that column's
/// effective area bottom (L2), plus one separator per noting
/// column above its stack. Single-column sections have one column
/// - the pre-T31j behavior unchanged.
fn footnote_area(
    doc: &Document,
    flows_per_column: &[Vec<usize>],
    part: NotePart,
    area_bottom: i32,
    frame: &SectionFrame,
) -> (Vec<PageLine>, Vec<PageRule>) {
    let mut notes = Vec::new();
    let mut separators = Vec::new();
    for (column, flows) in flows_per_column.iter().enumerate() {
        let pairs = footnote_pairs(doc, flows, part);
        if pairs.is_empty() {
            continue;
        }
        let column_left = frame.column_left_tw(column as u32);
        let (baselines, bottom) = note_baselines(doc, &pairs);
        let shift = area_bottom - bottom;
        for (&(pi, li), &relative) in pairs.iter().zip(&baselines) {
            let para = &doc.paragraphs[pi];
            let line = &para.lines[li];
            let eff = effective_metrics(&para.line_rule, line);
            let baseline = relative + shift;
            notes.push(PageLine {
                paragraph: pi,
                line: li,
                baseline_tw: baseline,
                box_tw: Box {
                    x0_tw: column_left + line.box_left_tw,
                    y0_tw: baseline - ascent_tw(&eff),
                    width_tw: line.box_width_tw,
                    height_tw: ascent_tw(&eff) + descent_tw(&eff),
                },
            });
        }
        let (fp, fl) = pairs[0];
        let first_para = &doc.paragraphs[fp];
        let first_eff = effective_metrics(&first_para.line_rule, &first_para.lines[fl]);
        let first_top = baselines[0] + shift - ascent_tw(&first_eff);
        separators.push(note_separator(doc, first_top, column_left));
    }
    (notes, separators)
}

/// The physical number of the fresh page a retreated block lands
/// on (T28d): the page under construction is `pages.len() + 1`; a
/// partial retreat keeps it alive (the moved block starts the one
/// after), a whole-page move empties it (`close_page` materializes
/// nothing) and the block takes its number.
fn fresh_page_number(pages: &[Page], split: usize) -> u32 {
    pages.len() as u32 + 1 + u32::from(split > 0)
}

/// The physical 1-based number of the page under construction
/// (T28d): the pages already materialized plus one.
fn page_number(pages: &[Page]) -> u32 {
    pages.len() as u32 + 1
}

/// Whether the moved block fits a fresh page of its section (the
/// whole-move and keepNext guard of R-12 D6/D7: a block that cannot
/// make progress on a fresh page would stall the paginator, so the
/// move reverts to the geometric break). `fresh_first` (T20a): the
/// fresh page is the section's first page - the clamp lifts under
/// `title_page` - only when the page under construction is the
/// section's first AND the whole of it moves; otherwise the moved
/// block lands on a later page, where the clamp applies.
///
/// ADV1-C (errata, papers of 26-27 Nov 2026): the check is
/// PROGRESS-bounded - the run extends through `through` (exclusive)
/// lines of paragraph `pi`; the callers pass `li + 1`, so the block
/// is its already-placed lines plus THE FAILING LINE. The
/// pre-ADV1 conservative run (the whole remaining paragraph) stopped
/// the keepNext chain whenever the trailing paragraph was taller
/// than a column; LibreOffice moves the block anyway (the paper
/// title stays alone in column 1 while the whole author block with
/// the abstract moves to column 2) and the failing line placing on
/// the fresh column IS the progress the guard needs.
fn block_fits_fresh_page(
    doc: &Document,
    placed: &[(usize, usize)],
    pi: usize,
    li: usize,
    through: usize,
    fresh_first: bool,
    page_number: u32,
) -> bool {
    let para = &doc.paragraphs[pi];
    let frame = &doc.sections[para.section];
    let (top, bottom) = effective_area(frame, fresh_first, page_number);

    let mut run: Vec<(usize, usize)> = placed.to_vec();
    run.extend((li..through).map(|j| (pi, j)));

    let first = &doc.paragraphs[run[0].0].lines[run[0].1];
    let first_eff = effective_metrics(&doc.paragraphs[run[0].0].line_rule, first);
    // G3 (law L-ATLEAST-ANCHOR): the fresh-page prediction mirrors
    // the walk's anchor - the atLeast line's box tops at the area
    // top, its ink `shift` lower.
    let mut baseline = top
        + ascent_tw(&first_eff)
        + at_least_shift_tw(&doc.paragraphs[run[0].0].line_rule, &first.metrics);
    for (&prev, &next) in run.iter().zip(run.iter().skip(1)) {
        baseline += step_between(doc, prev, next);
    }
    let (last_par, last_line) = run[run.len() - 1];
    let last = &doc.paragraphs[last_par].lines[last_line];
    let last_eff = effective_metrics(&doc.paragraphs[last_par].line_rule, last);
    baseline + descent_tw(&last_eff) <= bottom
}

/// The pBdr bottom rules of one page (I-06 amendment, 12 Nov
/// 2026): a rule fires under the last placed line of a bordered
/// paragraph - only the page where the paragraph ends carries it.
/// The law (probe `TMP\t12c\passo0\rule-law.txt`, 20 rules on the
/// refs) in page coordinates - measured from the page top like
/// `baseline_tw`, so "below the baseline" adds: top edge =
/// baseline + D_eff + `w:space`, thickness = `w:sz / 8` points
/// downward, extents = the line box of that last line (the R-05
/// thread; a single-line firstLine indent narrows the box, a
/// declared gap of the ratified law).
fn page_rules(doc: &Document, lines: &[PageLine]) -> (Vec<PageRule>, Vec<PageRule>) {
    let mut rules = Vec::new();
    // L-PBDRBOX: the rules open and close a box, not its paragraphs;
    // a box cut by the page or the column closes and opens again.
    let joined = |above: Option<&PageLine>, below: Option<&PageLine>| {
        above.zip(below).is_some_and(|(above, below)| {
            above.baseline_tw < below.baseline_tw
                && shares_box(doc, above.paragraph, below.paragraph)
        })
    };
    for (index, placed) in lines.iter().enumerate() {
        let para = &doc.paragraphs[placed.paragraph];
        let line = &para.lines[placed.line];
        let eff = effective_metrics(&para.line_rule, line);
        let mut rule = |border: &BorderBottom, top_tw: i32| {
            let thickness_tw = round_twips(border.width_eighths as f64 / 8.0);
            let (x0_tw, x1_tw) = box_edges(para, placed);
            let first = PageRule {
                x0_tw: x0_tw - border_tw(para.sides.left.as_ref()),
                x1_tw: x1_tw + border_tw(para.sides.right.as_ref()),
                top_tw,
                thickness_tw,
                color: border.color,
            };
            let second = (border.style == BorderStyle::Double).then(|| PageRule {
                top_tw: top_tw + 2 * thickness_tw,
                ..first.clone()
            });
            rules.push(first);
            rules.extend(second);
        };
        let before = index.checked_sub(1).and_then(|i| lines.get(i));
        if let Some(border) = para.border_top.as_ref()
            && border.style != BorderStyle::Nil
            && placed.line == 0
            && !joined(before, Some(placed))
        {
            let box_top = placed.baseline_tw
                - ascent_tw(&eff)
                - at_least_shift_tw(&para.line_rule, &line.metrics);
            rule(border, box_top - border_tw(Some(border)));
        }
        if let Some(border) = para.border_bottom.as_ref()
            && border.style != BorderStyle::Nil
            && placed.line == para.lines.len() - 1
            && !joined(Some(placed), lines.get(index + 1))
        {
            let space = round_twips(border.space_pt as f64);
            rule(border, placed.baseline_tw + descent_tw(&eff) + space);
        }
    }
    let mut fills = Vec::new();
    let mut above: Option<BoxPart> = None;
    let mut start = 0;
    while start < lines.len() {
        let first = &lines[start];
        let mut end = start + 1;
        while lines.get(end).is_some_and(|line| {
            line.paragraph == first.paragraph && line.baseline_tw > lines[end - 1].baseline_tw
        }) {
            end += 1;
        }
        let part = box_part(doc, lines, start, end, joined);
        let para = &doc.paragraphs[first.paragraph];
        let (x0_tw, x1_tw) = box_edges(para, first);
        let (left, right) = (
            border_tw(para.sides.left.as_ref()),
            border_tw(para.sides.right.as_ref()),
        );
        // The room between two paragraphs of one box, or of one fill,
        // belongs to the lower one.
        let above_bottom = above
            .as_ref()
            .filter(|above| above.bottom_tw <= part.top_tw)
            .filter(|above| {
                let same_fill = para.sides.fill.is_some()
                    && doc.paragraphs[above.paragraph].sides.fill == para.sides.fill;
                part.joined_above || same_fill && follows(doc, above.paragraph, first.paragraph)
            })
            .map_or(part.top_tw, |above| above.bottom_tw);
        for (border, x0_tw) in [
            (&para.sides.left, x0_tw - left),
            (&para.sides.right, x1_tw + right - pen_tw(&para.sides.right)),
        ] {
            let Some(border) = border.as_ref().filter(|_| border_tw(border.as_ref()) > 0) else {
                continue;
            };
            let top_tw = if part.joined_above {
                above_bottom
            } else {
                part.top_tw
            };
            rules.push(PageRule {
                x0_tw,
                x1_tw: x0_tw + pen_tw(&Some(border.clone())),
                top_tw,
                thickness_tw: part.bottom_tw - top_tw,
                color: border.color,
            });
        }
        if let Some(color) = para.sides.fill {
            // A side alone, with no rule above or below, stays out of it.
            let framed = part.joined_above
                || part.joined_below
                || border_tw(para.border_top.as_ref()) + border_tw(para.border_bottom.as_ref()) > 0;
            fills.push(PageRule {
                x0_tw: x0_tw - if framed { left } else { 0 },
                x1_tw: x1_tw + if framed { right } else { 0 },
                top_tw: above_bottom,
                thickness_tw: part.bottom_tw - above_bottom,
                color: Some(color),
            });
        }
        above = Some(part);
        start = end;
    }
    (rules, fills)
}

/// The part of a paragraph box one page or column holds (R-26).
struct BoxPart {
    paragraph: usize,
    top_tw: i32,
    bottom_tw: i32,
    joined_above: bool,
    joined_below: bool,
}

/// The part the placed lines `start..end` of one paragraph make, its
/// horizontal rules included.
fn box_part(
    doc: &Document,
    lines: &[PageLine],
    start: usize,
    end: usize,
    joined: impl Fn(Option<&PageLine>, Option<&PageLine>) -> bool,
) -> BoxPart {
    let (first, last) = (&lines[start], &lines[end - 1]);
    let para = &doc.paragraphs[first.paragraph];
    let before = start.checked_sub(1).and_then(|index| lines.get(index));
    let joined_above = joined(before, Some(first));
    let joined_below = joined(Some(last), lines.get(end));
    let line = &para.lines[first.line];
    let mut top_tw = first.baseline_tw
        - ascent_tw(&effective_metrics(&para.line_rule, line))
        - at_least_shift_tw(&para.line_rule, &line.metrics);
    if first.line == 0 && !joined_above {
        top_tw -= border_tw(para.border_top.as_ref());
    }
    let line = &para.lines[last.line];
    let mut bottom_tw = last.baseline_tw + descent_tw(&effective_metrics(&para.line_rule, line));
    if last.line == para.lines.len() - 1 && !joined_below {
        bottom_tw += border_tw(para.border_bottom.as_ref());
    }
    BoxPart {
        paragraph: first.paragraph,
        top_tw,
        bottom_tw,
        joined_above,
        joined_below,
    }
}

/// The edges of the paragraph box in the page, its sides excluded.
fn box_edges(para: &ParagraphFlow, placed: &PageLine) -> (i32, i32) {
    let column_left = placed.box_tw.x0_tw - para.lines[placed.line].box_left_tw;
    (
        para.sides
            .left_tw
            .map_or(placed.box_tw.x0_tw, |left| column_left + left),
        placed.box_tw.x0_tw + placed.box_tw.width_tw,
    )
}

/// The ink of one side, without its room.
fn pen_tw(border: &Option<BorderBottom>) -> i32 {
    border.as_ref().map_or(0, |side| {
        border_tw(Some(side)) - round_twips(side.space_pt as f64)
    })
}

/// Appends one row fragment to the page under construction,
/// merging into the trailing table entry when it is the same
/// table (contiguity: the walk places a table's rows before any
/// later block, so a page carries one entry per table stint).
/// T22b: the search scans from the END - a nested table's entry
/// intervenes between two host-row pushes, and the host rows must
/// still land in one entry.
/// ADV1: the merge also requires the same LEFT - a table stint
/// that continues in another column opens its own entry (the
/// column fragments draw their strokes at their own origin).
fn push_row(
    current: &mut Vec<Placed>,
    table: usize,
    left_tw: i32,
    clip_right_tw: Option<i32>,
    row: PageTableRow,
) {
    if let Some(Placed::Table(entry)) = current
        .iter_mut()
        .rev()
        .find(|item| {
            matches!(item, Placed::Table(entry) if entry.table == table && entry.left_tw == left_tw)
        })
    {
        entry.rows.push(row);
        return;
    }
    current.push(Placed::Table(PageTable {
        table,
        left_tw,
        rows: vec![row],
        clip_right_tw,
    }));
}

/// The first line of the `w:keepNext` paragraphs that end the open
/// column (law L-KEEPTBL): they follow the table behind them to the
/// next page. `None` when nothing moves - as between paragraphs, the
/// chain never empties the page or the column.
fn titles_before_table(
    current: &[Placed],
    doc: &Document,
    section: usize,
    column_start: usize,
) -> Option<usize> {
    let mut split = current.len();
    while split > column_start
        && let Placed::Line(trailing) = &current[split - 1]
    {
        let para = &doc.paragraphs[trailing.paragraph];
        if !para.keep_with_next
            || para.section != section
            || para.lines.last().is_some_and(|l| l.page_break_after)
        {
            break;
        }
        let first = current.iter().position(
            |item| matches!(item, Placed::Line(l) if l.paragraph == trailing.paragraph),
        )?;
        if first <= column_start {
            if column_start > 0 {
                return None;
            }
            break;
        }
        split = first;
    }
    (split < current.len()).then_some(split)
}

/// Below this width no text stands beside a table placed on the page: the
/// table gap and a short word.
const WALL_LANE_TW: i32 = 500;

/// A table placed on the page (`vertAnchor="page"`) without room beside it:
/// every line of its page that meets it goes below (law L-PAGEWALL, R-21).
#[derive(Debug, Clone, Copy)]
struct PageWall {
    table: usize,
    top_tw: i32,
    bottom_tw: i32,
    page: usize,
    column: u32,
}

/// Whether a line fits on either side of a floating table: 300 twips
/// (law L-FLOATBARRIER).
fn float_leaves_room(table: &TableFlow, frame: &SectionFrame) -> bool {
    const MIN_LANE_TW: i32 = 300;
    let Some(float) = table.top_float.filter(|float| !float.x_page) else {
        return true;
    };
    let left_tw = table.left_offset_tw + float.x_tw;
    let right_tw = left_tw + table.grid.iter().sum::<i32>();
    left_tw >= MIN_LANE_TW || frame.column_width_tw - right_tw >= MIN_LANE_TW
}

/// The first line before the floating table `ti` that reaches below its
/// top (law L-FLOATUP), when it can be placed again: a line with notes
/// keeps its seat.
fn lines_under_float(
    current: &[Placed],
    doc: &Document,
    ti: usize,
    top_tw: i32,
    column_start: usize,
) -> Option<usize> {
    let has_note = |line: &PageLine| {
        doc.notes
            .refs
            .iter()
            .any(|note| note.paragraph == line.paragraph && note.line == line.line)
    };
    let end = current
        .iter()
        .position(|item| matches!(item, Placed::Table(table) if table.table == ti))?;
    let mut split = end;
    while split > column_start
        && let Placed::Line(line) = &current[split - 1]
        && line.box_tw.y0_tw + line.box_tw.height_tw > top_tw
    {
        let para = &doc.paragraphs[line.paragraph];
        if para.section != doc.tables[ti].section || has_note(line) {
            return None;
        }
        split -= 1;
    }
    (split < end).then_some(split)
}

/// The page as it stood where a chain of `w:keepNext` rows opened
/// (law L-ROWCHAIN): a chain that does not fit goes back to it and
/// moves whole.
struct RowChain {
    start: usize,
    page: usize,
    column: u32,
    current: Vec<Placed>,
    notes: NoteState,
    last: Option<LastUnit>,
}

/// T28u law L-B: remove the opening table's placed rows from the
/// page under construction - the header chain moves the whole table
/// start to the next page. The table places contiguously at the end
/// of the page, so its single `PageTable` entry goes whole; the
/// caller only asks after verifying every placed row sits inside
/// the leading `tblHeader` run.
fn retract_table_rows(current: &mut Vec<Placed>, table: usize) {
    if let Some(pos) = current
        .iter()
        .rposition(|item| matches!(item, Placed::Table(entry) if entry.table == table))
    {
        current.remove(pos);
    }
}

/// Close the page under construction (I-06): pages only
/// materialize with content - a paragraph line, an endnote line
/// or a placed table row. `first_page_of_section` (T20a): a page
/// that materializes is never its section's first anymore - the
/// clamp of the pages that follow applies in full. T21b: the
/// endnote lines placed in flow route to their own output and the
/// footnote area (with its separator) lays bottom-anchored on the
/// page of the surviving references.
// N2-4: the page_section state (who opened the page, who is live
// now) is one law (L-WT5), not two parameters of design.
// L-SECTFIRST (G3): page_section is the section whose PAGE STYLE an
// EXPLICIT boundary established (the document start, a nextPage
// section break, a hard page break, a pageBreakBefore) - a natural
// boundary NEVER changes it and a continuous section never claims
// it. The explicit callers update the state after their close; the
// natural fit-failure closes leave it alone (the next page inherits
// the closing page's style).
#[allow(clippy::too_many_arguments)]
fn close_page(
    pages: &mut Vec<Page>,
    current: &mut Vec<Placed>,
    page_section: &mut usize,
    doc: &Document,
    first_page_of_section: &mut bool,
    column: &mut ColumnCursor,
    notes: &mut NoteState,
) {
    // N2-4 (law L-WT5): the page being closed belongs to the
    // section whose page style is live (`page_section`) - a
    // mid-page continuous section never claims it - and L-SECTFIRST
    // extends the same reading to every natural boundary.
    let section = *page_section;
    if current.is_empty() {
        return;
    }
    // The clamp state of the page being closed, read before the
    // flag clears. T28d: the physical number of the page being
    // closed - `pages` does not carry it yet.
    let page_first = *first_page_of_section;
    let page_number = pages.len() as u32 + 1;
    let placed = std::mem::take(current);
    let mut lines = Vec::new();
    let mut endnotes = Vec::new();
    let mut tables: Vec<PageTable> = Vec::new();
    for item in placed {
        match item {
            Placed::Line(line) => {
                if line.paragraph >= doc.notes.start {
                    endnotes.push(line);
                } else {
                    lines.push(line);
                }
            }
            Placed::Table(mut table) => match tables.last_mut() {
                // ADV1: the same table's column stints stay separate
                // entries (a different left draws its own strokes).
                Some(entry) if entry.table == table.table && entry.left_tw == table.left_tw => {
                    entry.rows.append(&mut table.rows);
                }
                _ => tables.push(table),
            },
        }
    }
    let (rules, fills) = page_rules(doc, &lines);
    let frame = &doc.sections[section];
    let (_, area_bottom) = effective_area(frame, page_first, page_number);
    // T31l (law L-NOTECONT): each column renders the notes its own
    // placed references bring, minus the deferred ones (they
    // continue on the next page); the previous page's deferrals
    // (the carry) ride at the top of the FIRST column's stack.
    let mut flows_per_column: Vec<Vec<usize>> = Vec::new();
    let mut part = notes.part;
    for col in 0..frame.column_count {
        let column_left = frame.column_left_tw(col);
        let column_right = column_left + frame.column_width_tw;
        let left_bound = column_left_bound(frame, col);
        let pairs: Vec<(usize, usize)> = lines
            .iter()
            .filter(|line| line_in_column(line.box_tw.x0_tw, left_bound, column_right))
            .map(|line| (line.paragraph, line.line))
            .collect();
        let mut flows = page_footnotes(doc, &pairs);
        // L-NOTETBL: the placed cell lines' notes join the column's
        // stack, in walk order (the flow index is the sequence).
        let cell_notes: Vec<usize> =
            placed_cell_note_flows(doc, tables.iter(), left_bound, column_right)
                .into_iter()
                .filter(|flow| !notes.printed.contains(flow))
                .collect();
        // L-NOTEFOLLOW (ratifica differita): a placed cell note the
        // note area cannot hold follows to the next page's area; the
        // reference stays on its line. Only cell flows defer here -
        // body notes keep the T31l/T31m path untouched.
        let mut admitted = flows.clone();
        let mut carried_cell = Vec::new();
        for flow in cell_notes {
            let mut probe = admitted.clone();
            probe.push(flow);
            let body_bottom = lines
                .iter()
                .filter(|line| line_in_column(line.box_tw.x0_tw, left_bound, column_right))
                .map(|line| line.baseline_tw)
                .max()
                .unwrap_or(i32::MIN);
            let fits = note_floor_flows(doc, &probe, part, area_bottom)
                .is_none_or(|floor| floor >= body_bottom);
            if fits {
                admitted.push(flow);
            } else {
                carried_cell.push(flow);
            }
        }
        flows = admitted;
        notes.deferred.extend(carried_cell);
        flows.retain(|flow| !notes.deferred.contains(flow));
        if col == 0 && !notes.carry.is_empty() {
            let mut with_carry = notes.carry.clone();
            for flow in flows {
                if !with_carry.contains(&flow) {
                    with_carry.push(flow);
                }
            }
            flows = with_carry;
        }
        flows_per_column.push(flows);
    }
    // L-NOTESPLIT: the line of a cut note may have left the page.
    part.to = part
        .to
        .filter(|(flow, _)| flows_per_column.iter().any(|flows| flows.contains(flow)));
    let (footnotes, footnote_separators) =
        footnote_area(doc, &flows_per_column, part, area_bottom, frame);
    // The deferrals of THIS page become the next page's carry, and
    // the next page's column 0 seeds its joined stack with them.
    notes
        .printed
        .extend(flows_per_column.iter().flatten().copied());
    notes.carry = part.to.map(|(flow, _)| flow).into_iter().collect();
    for flow in std::mem::take(&mut notes.deferred) {
        if !notes.carry.contains(&flow) {
            notes.carry.push(flow);
        }
    }
    notes.part = NotePart {
        from: part.to,
        to: None,
    };
    notes.joined = vec![notes.carry.clone()];
    // The endnote separator (laws L3/L4): only the page where the
    // endnote area opens carries it - the page whose first
    // endnote line is the first line of the first endnote flow.
    // Continuation pages carry none (the continuation-separator
    // voice is a declared gap, lacuna 2 of the verbale).
    let endnote_separator = if !endnotes.is_empty()
        && endnotes[0].paragraph == doc.notes.endnotes[0].paragraphs[0]
        && endnotes[0].line == 0
    {
        let para = &doc.paragraphs[endnotes[0].paragraph];
        let line = &para.lines[endnotes[0].line];
        let eff = effective_metrics(&para.line_rule, line);
        Some(note_separator(
            doc,
            endnotes[0].baseline_tw - ascent_tw(&eff),
            frame.text_left_tw,
        ))
    } else {
        None
    };
    pages.push(Page {
        index: pages.len(),
        section,
        lines,
        rules,
        fills,
        tables,
        footnotes,
        footnote_separators,
        endnotes,
        endnote_separator,
        anchored_images: Vec::new(),
        textboxes: Vec::new(),
        freeforms: Vec::new(),
    });
    *first_page_of_section = false;
    // T22a: the next page opens at column 1.
    *column = ColumnCursor::default();
}

/// The departing cell line of a placed row fragment (I-06
/// amendment, T17d): the line whose content bottom is deepest -
/// the argmax of `baseline + D_eff` - the line the outgoing
/// boundary step reads.
fn departing_line<'a>(
    table: &TableFlow,
    row: usize,
    lines: &'a [PageCellLine],
) -> Option<&'a PageCellLine> {
    lines.iter().max_by_key(|placed| {
        // C3c (L-VMERGE-HEIGHT): a host cell's lines ride the
        // region - they never depart the row (the next row anchors
        // at the plain cells' bottom).
        if table.rows[row].cells[placed.cell].vmerge_host {
            return i32::MIN;
        }
        let para = &table.rows[row].cells[placed.cell].paragraphs[placed.paragraph];
        let line = &para.lines[placed.line];
        let eff = effective_metrics(&para.line_rule, line);
        placed.baseline_tw + descent_tw(&eff)
    })
}

/// The exit border pile (T22i law LN6, T28s-bis stadio 2b, G3 law
/// L-EXIT-CELLS): the outgoing table->paragraph step stacks the
/// border of the departing table plus every ancestor's, up to the
/// top-level table - LibreOffice draws each level's bottom border
/// below the departing line (the leg-10 p6 measurement: natural 258
/// plus nested 10 and host 10 vs the former single 10, the
/// post-table body 11 tw high). A flat departing table degenerates
/// to the T17d single border. T28s-bis: the DEPARTING table
/// contributes its row's effective bottom band. L-EXIT-CELLS: that
/// seed reads the departing row's CELLS' effective bottom sides
/// (`TableRowFlow.cells_bottom_tw` - the per-column max of the
/// resolved cell bottoms: a declared side verbatim with `nil`
/// suppressing and a weaker `single` REPLACING the table side, an
/// absent side inheriting the boundary the row faces; the E-matrix
/// `TMP\g3\wt-l5rhythm27\probe_exit_band.txt`, the L5-200 carrier
/// where every last-row cell nils under a table-side sz 8 and LO
/// reserves 0) plus the last-row bands of the IN-FLOW nested tables
/// its departing row hosts (the T28s-bis aggregate reading, declared
/// lacuna: the E-matrix measured only the departing row's own band);
/// the ancestors keep their table-level bands (declared, zero
/// measured instances). A FLOATING hosted table never joins the pile
/// (T28h law L3b: its geometry escapes the row's flow - the blanket
/// reading regressed DDS1 p1 by 0.058 while gaining REN3/ATT2, the
/// T28s-bis probes). `host_of` is the parenthood map derived from
/// the cell blocks (see `paginate`).
fn exit_border_pile_tw(doc: &Document, host_of: &[Option<usize>], table: usize, row: usize) -> i32 {
    let mut pile = doc.tables[table].rows[row].cells_bottom_tw;
    for cell in &doc.tables[table].rows[row].cells {
        // L-NESTEXIT: only the table that closes its cell.
        if let Some(CellBlock::Table(nested)) = cell.blocks.last()
            && doc.tables[*nested].floating_y_tw.is_none()
            && let Some(last) = doc.tables[*nested].rows.last()
        {
            pile += last.border_bottom_tw;
        }
    }
    let mut current = table;
    while let Some(host) = host_of[current] {
        pile += doc.tables[host].border_bottom_tw;
        current = host;
    }
    pile
}

/// The border thickness of one row's top filetto (T28k laws
/// L3/L4): the row's own aggregate - the max of the table side it
/// faces and its resolved cell tops. The departing row owns the
/// step (the pitchdisc probe).
fn row_bt(table: &TableFlow, ri: usize) -> i32 {
    table.rows[ri].border_top_tw
}

/// The departing unit of a placed row fragment (T22b, law LN5):
/// the argmax of `baseline + D_eff` over the host row's lines and
/// the nested fragments in placement order - the host wins ties,
/// a nested fragment replaces it only when strictly deeper (the
/// frozen `max_by_key` behavior within one fragment is kept). The
/// unit points at the winning LINE: a nested winner is a
/// `LastUnit::Cell` into the nested table, so the outgoing law
/// reads it through the ordinary table->paragraph arithmetic.
fn departing_unit(
    tables: &[TableFlow],
    ti: usize,
    ri: usize,
    lines: &[PageCellLine],
    nested: &[NestedRow],
    slack_tw: i32,
) -> Option<(i32, LastUnit)> {
    let mut best: Option<(i32, LastUnit)> = None;
    if let Some(line) = departing_line(&tables[ti], ri, lines) {
        let para = &tables[ti].rows[ri].cells[line.cell].paragraphs[line.paragraph];
        let l = &para.lines[line.line];
        let eff = effective_metrics(&para.line_rule, l);
        best = Some((
            line.baseline_tw + descent_tw(&eff),
            LastUnit::Cell {
                table: ti,
                row: ri,
                cell: line.cell,
                paragraph: line.paragraph,
                line: line.line,
                baseline_tw: line.baseline_tw,
                slack_tw,
            },
        ));
    }
    for fragment in nested {
        let table = &tables[fragment.table];
        let Some(line) = departing_line(table, fragment.row.row, &fragment.row.lines) else {
            continue;
        };
        let para = &table.rows[fragment.row.row].cells[line.cell].paragraphs[line.paragraph];
        let l = &para.lines[line.line];
        let eff = effective_metrics(&para.line_rule, l);
        let bottom = line.baseline_tw + descent_tw(&eff);
        if best.as_ref().is_none_or(|(cb, _)| bottom > *cb) {
            best = Some((
                bottom,
                LastUnit::Cell {
                    table: fragment.table,
                    row: fragment.row.row,
                    cell: line.cell,
                    paragraph: line.paragraph,
                    line: line.line,
                    baseline_tw: line.baseline_tw,
                    slack_tw,
                },
            ));
        }
    }
    best
}

/// The maximal leading run of `tblHeader` rows starting at row 0
/// (T28c laws L5/L6): only that run repeats at the top of every
/// continuation page - a `tblHeader` flag outside the run never
/// repeats (probe hdrmid/hdrrun). A run covering the WHOLE table
/// is inert (probe allhdr: the golden master continues plainly
/// with the pending row, nothing repeats) - a table made only of
/// header rows has no body to carry below a repeated run.
fn header_run_len(table: &TableFlow) -> usize {
    let run = table.rows.iter().take_while(|row| row.tbl_header).count();
    if run == table.rows.len() { 0 } else { run }
}

/// The inflated box height of a declared row (T28c laws L1-L4 +
/// L-EMPTYROW-H): `own + m_top + max(stack, H) + m_bot` under
/// atLeast (law L1; the OWN top filetto, without the shared-edge
/// conflict with the row above - a `nil` own top is 0, the L3-066
/// pitch law; below the stack the box degenerates to the natural
/// one, law L2), exactly `H` under exact (law L3). `None` without a
/// declaration and under `auto` (the value is ignored, ECMA-376 -
/// verbale lacuna 1). The atLeast stack comes from a dry run of the
/// placement at an unlimited bottom, from the same cursor start and
/// content top the real placement uses.
fn declared_box_tw(
    tables: &[TableFlow],
    ti: usize,
    ri: usize,
    left_tw: i32,
    content_top: i32,
    bt: i32,
    own_bt: i32,
) -> Option<i32> {
    let tr = tables[ti].rows[ri].tr_height?;
    match tr.rule {
        HeightRule::Auto => None,
        // L-EXACTMARGIN (R-32): the exact height holds the border and the
        // top margin, the bottom margin of the cells adds to it.
        HeightRule::Exact => Some(tr.val.get() + tables[ti].rows[ri].margin_bottom_tw),
        HeightRule::AtLeast => {
            let h = tr.val.get();
            let dry = place_row_lines(tables, ti, ri, left_tw, content_top, i32::MAX, true, &[]);
            // T28k law L6: the margins wrap the content box - the
            // top below the filetto, the bottom below the stack
            // (per row now, the aggregate of the cells).
            let footprint = tables[ti].rows[ri].anchor_footprint_tw.unwrap_or(0);
            // The own top belongs to the floor; the text hangs from the
            // border it really has above (`sonda447.py`).
            let floor = own_bt + h.max(footprint);
            let text = bt + dry.content_bottom - content_top;
            let margins = tables[ti].rows[ri].margin_top_tw + tables[ti].rows[ri].margin_bottom_tw;
            Some(floor.max(text) + margins)
        }
    }
}

/// Places as many lines of one row as fit below `content_top`
/// (I-06 amendment, T17d): the cells walk left to right, each
/// cell's blocks in document order (T22b - the pre-T22b convention
/// reads the paragraphs in vector order), a paragraph line
/// anchoring per the cell rhythm, a nested table placing all its
/// rows atomically (laws LN1-LN5). The fit test is
/// `baseline + D_eff <= bottom` on the content only (the strokes
/// are T17e render output); the progress rule places a line on a
/// page that is completely empty - `page_empty` AND an empty
/// fragment: mid-fragment the empty page buffer alone is not the
/// progress condition, or a row taller than a page would never
/// split. G3 (law L-ROWSPLIT-CUT): the split is ONE horizontal
/// cut (a cell whose line overflows records its residual cursor
/// and the LATER cells keep walking, so every cell keeps the
/// lines that fit; the continuation re-anchors each residual cell
/// at the fragment's content top, see the `remaining` per-cell
/// cursors).
/// A nested table that does not fit defers whole (atomic for the
/// row split): the placed fragments before it survive in the split
/// fragment, the failing table's rows are discarded.
#[allow(clippy::too_many_arguments)]
// T22b: the slice+index pair
// replaces the borrowed table so the nested recursion can reach
// the sibling tables; the signature grows by exactly that pair
// (the engine precedent on `assemble_document`).
fn place_row_lines(
    tables: &[TableFlow],
    ti: usize,
    ri: usize,
    left_tw: i32,
    content_top: i32,
    bottom: i32,
    page_empty: bool,
    cursor: &[CellCursor],
) -> RowPlacement {
    let place = |loose| {
        place_row_piece(
            tables,
            ti,
            ri,
            left_tw,
            content_top,
            bottom,
            page_empty,
            cursor,
            loose,
        )
    };
    let placed = place(None);
    // L-CLEANCUT (R-32, `sonda388.py`): behind them a cell that stops
    // between two paragraphs and goes on frees the cells from their after,
    // down from where it stops.
    let clean = placed.remaining.last().and_then(|last| {
        let own = placed.lines.iter().filter(|line| line.cell == last.cell);
        let stop = own.map(|line| line.baseline_tw).max()?;
        let clean = last.line == 0 && !last.ghost && last.inner.is_empty();
        (clean && placed.remaining.len() > 1).then_some((last.cell, stop))
    });
    match clean {
        Some(_) => place(clean),
        None => placed,
    }
}

/// One walk of [`place_row_lines`]: the cells before the one of `loose`
/// read no after on a line that stands no higher than its baseline.
#[allow(clippy::too_many_arguments)]
fn place_row_piece(
    tables: &[TableFlow],
    ti: usize,
    ri: usize,
    left_tw: i32,
    content_top: i32,
    bottom: i32,
    page_empty: bool,
    cursor: &[CellCursor],
    loose: Option<(usize, i32)>,
) -> RowPlacement {
    let table = &tables[ti];
    let row = &table.rows[ri];
    // G3 (law L-ROWSPLIT-CUT): the cursor is per-cell - a row split
    // cuts every cell at its own depth, so the continuation holds
    // one resume point per cell with a residual. An EMPTY slice is a
    // fresh row (every cell walks from its first block); a slice
    // whose first entry carries `usize::MAX` is the LARGE
    // empty-slot continuation (below).
    // G3 (law L-TBLROW-STACK): EVERY row carries the reduced
    // S-formula trailing lead in its content bottom - the
    // supplementary-tables cluster's measured shape (the L2-047 F:
    // row) extended to the interior rows by the L4-121 matrix (the
    // pre-law "interior keeps the full departing extra" reading of
    // L-LINEXIT-CELL was an S~single artifact of its founding
    // documents; see the lead seat below).
    // LARGE (law L-SPLIT-CONT): the `usize::MAX` cursor is the
    // EMPTY-SLOT continuation - the pass that re-anchors a row
    // whose lines all placed on the previous page while its
    // trailing `w:after` did not. The slot walk recomputes the
    // row's natural stack (the baselines chain, L-ROWSPLIT-CUT law 2
    // anchoring) but places nothing: no fit tests, no nested tables
    // (a declared lacuna - zero instances), the lines are virtual
    // (only the departing unit reads them).
    let slot = cursor.first().is_some_and(|c| c.cell == usize::MAX);
    let (mut ci, mut cb, mut cl) = (0, 0, 0);
    let mut remaining: Vec<CellCursor> = Vec::new();
    let mut lines = Vec::new();
    let mut nested: Vec<NestedRow> = Vec::new();
    // The running content bottom starts at the row boundary.
    let mut content_bottom = content_top - row_bt(table, ri);
    // LARGE (law L-SPLIT-CONT): the fragment bottom WITHOUT the
    // cells' trailing afters - the split fragment's geometry ends
    // at the deepest line (the measured p10 filetto sits at the
    // line bottom, the after lives in the slot).
    let mut line_bottom = content_bottom;
    // LARGE (law L-SPLIT-CONT): whether any line or nested table
    // placed through the progress-rule bypass (over the fit
    // bottom on an empty page) - such a row completed by the
    // progress rule, exempt from the trailing split.
    let mut bypassed = false;
    // The exit of every cell that placed its last line: the cell and its
    // bottom with the trailing after.
    let mut exits: Vec<(usize, i32)> = Vec::new();
    // A minimum height that runs over the page fills the piece down to the
    // bottom (L-SPLITFLOOR): no after counts there.
    let fills_page = row.tr_height.is_some_and(|height| {
        height.rule == HeightRule::AtLeast && content_top.saturating_add(height.val.get()) > bottom
    });
    // L-ONECELL (R-32, `sonda387.py`): in a row of a single cell a minimum
    // height that runs past the line before the last one keeps the text.
    let one_cell = row.cells.len() == 1 && table.nested.is_none() && table.top_float.is_none();
    let held_past = |line_bottom: i32| {
        row.tr_height.is_some_and(|height| {
            height.rule == HeightRule::AtLeast
                && content_top.saturating_add(height.val.get()) > line_bottom
        })
    };
    // L-OPENWHOLE (R-32, `sonda459.py`, `sonda460.py`): a cell without room
    // for its first line moves the whole row.
    let opens = |cell: &TableCellFlow, block: usize, line: usize| {
        cursor.is_empty() && !page_empty && !cell.vmerge_host && (block, line) == (0, 0)
    };
    if cursor.is_empty()
        && !page_empty
        && empty_cell_overflows(row, content_top, bottom, fills_page)
    {
        return whole_row(row, content_bottom);
    }
    while ci < row.cells.len() {
        // G3 (law L-ROWSPLIT-CUT law 2): on a continuation only the
        // cells with a recorded residual walk, each from its own
        // cursor - the cells that completed on the previous page
        // contribute nothing to the fragment (no duplication). A
        // fresh row (empty cursor) and the slot pass walk every
        // cell from its first block.
        let mut inner: &[CellCursor] = &[];
        let mut ghost = false;
        if !slot && !cursor.is_empty() {
            match cursor.iter().find(|c| c.cell == ci) {
                Some(resumed) => {
                    cb = resumed.block;
                    cl = resumed.line;
                    inner = &resumed.inner;
                    ghost = resumed.ghost;
                }
                None => {
                    ci += 1;
                    continue;
                }
            }
        }
        let cell = &row.cells[ci];
        // The cell's effective block list (T22b): the declared
        // blocks, or the paragraphs in vector order - the
        // pre-T22b convention, where the block index IS the
        // paragraph index (the cursor keeps its legacy shape).
        let block_list: Vec<CellBlock> = if cell.blocks.is_empty() {
            (0..cell.paragraphs.len())
                .map(CellBlock::Paragraph)
                .collect()
        } else {
            cell.blocks.to_vec()
        };
        // The anchor of the next block in this cell (None: the
        // next line is the cell's first remaining one and anchors
        // at the content top - the per-cell re-anchor of the split
        // law).
        let mut prev: Option<CellAnchor> = None;
        'blocks: while cb < block_list.len() {
            match block_list[cb] {
                CellBlock::Paragraph(pp) => {
                    let para = &cell.paragraphs[pp];
                    while cl < para.lines.len() {
                        let line = &para.lines[cl];
                        let eff = effective_metrics(&para.line_rule, line);
                        let baseline = match prev {
                            // T28s-bis law L-BEFORE 1: the cell's
                            // first paragraph carries its
                            // `w:spacing w:before` at the content
                            // top (the hermetic matrix
                            // `TMP\t28\t28s-bis\before-law.txt`:
                            // the LO delta is exactly -B under
                            // every trHeight rule and both vAlign
                            // readings; the real DDS1 p1 attributes
                            // -32 tw of its -40 tw table-top
                            // deficit to the dropped before). G3
                            // (law L-ROWSPLIT-CUT law 2, errata of
                            // the L-BEFORE 5 conservative reading -
                            // probes p1_gap/p5_mpara): the anchor
                            // of a cell's first placed line in a
                            // fragment carries its paragraph's
                            // before on a resumed fragment too, a
                            // mid-paragraph resume included - the
                            // continuation re-anchors the remaining
                            // stack (the before re-applies: LO puts
                            // the residual line at fragment top +
                            // exactly its before), it does not
                            // continue the consumed spacing. The
                            // LARGE empty-slot pass keeps the bare
                            // anchor (the before-in-slot case is
                            // unmeasured, declared lacuna - the
                            // pinned L-SPLIT-CONT geometry).
                            None => {
                                let before = if slot {
                                    0
                                } else {
                                    para.spacing_before_tw.max(0)
                                };
                                // G3 (law L-ATLEAST-ANCHOR): the cell
                                // content top anchors the line's BOX -
                                // the ink sits `shift` lower (probe
                                // P2: the vAlign stacks are box-based
                                // and stay invariant, only the ink
                                // moves).
                                content_top
                                    + before
                                    + ascent_tw(&eff)
                                    + at_least_shift_tw(&para.line_rule, &line.metrics)
                            }
                            Some(CellAnchor::Line((pp2, pl2, pb))) => {
                                pb + cell_step(cell, (pp2, pl2), (pp, cl), &eff)
                            }
                            // LN3: the paragraph follows a nested
                            // table - one ascent below the
                            // footprint end, like a normal cell
                            // paragraph. T28o law O1b: the arriving
                            // paragraph's `w:spacing w:before`
                            // joins the anchor (the pushed tail of
                            // the acts carries before 68; the bare
                            // formula was measured on before-less
                            // fixtures).
                            Some(CellAnchor::TableFootprint(fp)) => {
                                fp + para.spacing_before_tw.max(0)
                                    + ascent_tw(&eff)
                                    + at_least_shift_tw(&para.line_rule, &line.metrics)
                            }
                            // T28q law Q1: the tail after a
                            // non-pushing float re-anchors at the
                            // content top BARE - the before belongs
                            // to the continuation law
                            // (L-ROWSPLIT-CUT 2), not to the
                            // same-fragment float reset.
                            Some(CellAnchor::FloatTop) => {
                                content_top
                                    + ascent_tw(&eff)
                                    + at_least_shift_tw(&para.line_rule, &line.metrics)
                            }
                        };
                        // LARGE (errata of L-SPLIT-THRESHOLD, law
                        // L-SPLIT-CONT - measured with a 2-tw sweep
                        // on the 4.5 replica: LibreOffice's line
                        // threshold sits exactly one trailing after
                        // above its full-box threshold, both of
                        // which our engine matches): the trailing
                        // `w:spacing w:after` NEVER gates the line
                        // placement - it gates the SPLIT decision
                        // (the `trailing_split` return at the end).
                        let host_line = cell.vmerge_host
                            && !flows_beside(cell)
                            && cb + 1 == block_list.len()
                            && cl + 1 == para.lines.len();
                        // C3c (L-VMERGE-HEIGHT): the host's lines
                        // ride the region - they never gate the
                        // row's fit nor grow its content bottom.
                        // L-SPLITLAST (R-32, `sonda300.py`): the last
                        // line of every paragraph, and the first of the
                        // last one, fits with its lead and after, as long as another line of the cell
                        // stays. A row of a single cell keeps it: the
                        // 26.2.7.3 reference of L4-163 (declared lacuna).
                        let opens_last = cl == 0 && cb + 1 == block_list.len();
                        // L-CLEANCUT; a floating table moves whole the
                        // paragraph that would leave no line behind.
                        let leaves_whole = table.top_float.is_some()
                            && para.widow_control
                            && two_line_split(cl, para.lines.len()) == 0;
                        let freed = loose.is_some_and(|(cell, stop)| {
                            ci < cell && baseline >= stop && !leaves_whole
                        });
                        let after = if (opens_last || cl + 1 == para.lines.len())
                            && (row.cells.len() > 1 || one_cell && !held_past(line_bottom))
                            && !fills_page
                            && !freed
                            && lines.iter().any(|l: &PageCellLine| l.cell == ci)
                        {
                            let next = match block_list.get(cb + 1) {
                                Some(&CellBlock::Paragraph(next)) => cell.paragraphs.get(next),
                                _ => None,
                            };
                            let joined = para.contextual_spacing
                                && next.is_some_and(|next| next.style_id == para.style_id);
                            exit_lead_tw(&para.line_rule, &eff, para.lead_single_tw)
                                + if joined {
                                    0
                                } else {
                                    para.spacing_after_tw.max(0)
                                }
                        } else {
                            0
                        };
                        if std::mem::take(&mut ghost) {
                            prev = Some(CellAnchor::Line((pp, cl, baseline)));
                            cl += 1;
                            continue;
                        }
                        let fit_bottom_line = baseline + descent_tw(&eff) + after;
                        if !slot
                            && !host_line
                            && fit_bottom_line > bottom
                            && !(page_empty && lines.is_empty() && nested.is_empty())
                        {
                            // G3 (law L-ROWSPLIT-CUT law 1): the
                            // row split is ONE horizontal cut at the
                            // fit bottom - this cell's residual is
                            // recorded and the LATER cells keep
                            // walking (their own fitting lines stay
                            // on the page; the probes p3_ctl/p4_mid
                            // and the real L7-243 Shkoder row). The
                            // break skips this cell's trailing
                            // after: an incomplete cell's exit terms
                            // belong to the continuation.
                            //
                            // L-ROWSPLIT-WHOLE (probe rowsplit, real
                            // L4-085 row 9): when the FIRST line of
                            // the row's first content, carrying its
                            // `w:before`, overflows before any line
                            // placed, the whole row moves - the
                            // per-cell cut would keep the later
                            // cells' lines on the page, LibreOffice
                            // does not.
                            if lines.is_empty()
                                && nested.is_empty()
                                && cb == 0
                                && cl == 0
                                && para.spacing_before_tw > 0
                            {
                                return RowPlacement {
                                    lines: Vec::new(),
                                    nested: Vec::new(),
                                    content_bottom,
                                    remaining: vec![CellCursor::at(ci, cb, cl)],
                                    trailing_split: false,
                                    after_falls: false,
                                };
                            }
                            if opens(cell, cb, cl) {
                                return whole_row(row, content_top - row_bt(table, ri));
                            }
                            // L-FLOATWIDOW (R-32, `sonda304.py`): in a
                            // floating table a paragraph leaves two lines
                            // on each page; the others split anywhere.
                            if table.top_float.is_some() && para.widow_control {
                                let kept = two_line_split(cl, para.lines.len());
                                // An empty page always takes a line.
                                let floor = usize::from(page_empty);
                                let mut own = lines.iter().filter(|l| l.cell == ci).count();
                                while cl > kept
                                    && own > floor
                                    && lines.last().is_some_and(|l| l.cell == ci)
                                {
                                    lines.pop();
                                    own -= 1;
                                    cl -= 1;
                                }
                                let empty = !page_empty
                                    && !cell.vmerge_host
                                    && cursor.is_empty()
                                    && nested.is_empty()
                                    && lines.last().is_none_or(|l| l.cell != ci);
                                if empty {
                                    return whole_row(row, content_top - row_bt(table, ri));
                                }
                            }
                            // L-AFTERROOM (R-32, `sonda337.py`): without
                            // a height of the row, a paragraph alone in
                            // the piece whose after does not fit takes
                            // its room again on the next page.
                            let mut own = lines.iter().filter(|l| l.cell == ci);
                            let alone = own.next().filter(|_| own.next().is_none());
                            let above = alone.filter(|above| {
                                let para = &cell.paragraphs[above.paragraph];
                                let eff =
                                    effective_metrics(&para.line_rule, &para.lines[above.line]);
                                let exit = above.baseline_tw
                                    + descent_tw(&eff)
                                    + exit_lead_tw(&para.line_rule, &eff, para.lead_single_tw)
                                    + para.spacing_after_tw.max(0);
                                cl == 0
                                    && row.tr_height.is_none()
                                    && para.lines.len() == 1
                                    && !para.contextual_spacing
                                    && matches!(cb.checked_sub(1).map(|b| block_list[b]),
                                        Some(CellBlock::Paragraph(p)) if p == above.paragraph)
                                    && exit > bottom
                            });
                            remaining.push(match above {
                                Some(_) => CellCursor {
                                    ghost: true,
                                    ..CellCursor::at(ci, cb - 1, 0)
                                },
                                None => CellCursor::at(ci, cb, cl),
                            });
                            break 'blocks;
                        }
                        // LARGE (law L-SPLIT-CONT): a line the
                        // progress rule placed DESPITE the overflow
                        // exempts the row from the trailing split -
                        // the row completed by the progress rule,
                        // not by fit (the huge-line convention, the
                        // pinned progress-rule test).
                        bypassed = bypassed || fit_bottom_line > bottom;
                        lines.push(PageCellLine {
                            cell: ci,
                            paragraph: pp,
                            line: cl,
                            baseline_tw: baseline,
                            box_tw: Box {
                                x0_tw: left_tw + line.box_left_tw,
                                y0_tw: baseline - ascent_tw(&eff),
                                width_tw: line.box_width_tw,
                                height_tw: ascent_tw(&eff) + descent_tw(&eff),
                            },
                            host_row: None,
                        });
                        // C3c (L-VMERGE-HEIGHT): a host cell's lines
                        // never grow the row's bottoms (the region
                        // absorbs the stack).
                        if !cell.vmerge_host {
                            content_bottom = content_bottom.max(baseline + descent_tw(&eff));
                            line_bottom = line_bottom.max(baseline + descent_tw(&eff));
                        }
                        prev = Some(CellAnchor::Line((pp, cl, baseline)));
                        cl += 1;
                    }
                    cb += 1;
                    cl = 0;
                }
                CellBlock::Table(t) => {
                    // LARGE (law L-SPLIT-CONT): the empty-slot pass
                    // skips the nested tables - the slot reserves
                    // only the paragraph stack (a declared lacuna:
                    // zero measured instances of a row hosting a
                    // nested table in the trailing-after split).
                    if slot {
                        cb += 1;
                        cl = 0;
                        continue;
                    }
                    // T22b (laws LN1-LN5): the nested table stacks
                    // its rows. T28h: a FLOATING
                    // nested table anchors at the host row's
                    // content top plus `tblpY` (laws L1/L2) - the
                    // in-flow LN3 boundary does not apply.
                    let geometry = tables[t]
                        .nested
                        .as_ref()
                        .expect("validated: a cell table carries its geometry");
                    let nested_left = left_tw + geometry.left_rel_tw;
                    let floating_y = tables[t].floating_y_tw;
                    let boundary = match (floating_y, prev) {
                        // T28h laws L1/L2: the row content top is
                        // the anchor, `tblpY` shifts down.
                        (Some(tblp_y), _) => content_top + tblp_y,
                        // LN3, the opening law: the cell content
                        // top (declared, zero measured instances).
                        (None, None) => content_top,
                        (None, Some(CellAnchor::Line((pp, pl, pb)))) => {
                            let prev_para = &cell.paragraphs[pp];
                            let prev_line = &prev_para.lines[pl];
                            let prev_eff = effective_metrics(&prev_para.line_rule, prev_line);
                            // LN3: the previous line's content
                            // bottom plus its paragraph's `after`
                            // (the bottom border rides along, the
                            // R-04 errata term of the cell
                            // rhythm).
                            pb + descent_tw(&prev_eff)
                                + prev_para.spacing_after_tw.max(0)
                                + border_tw(prev_para.border_bottom.as_ref())
                        }
                        // Adjacent tables share one stroke.
                        (None, Some(CellAnchor::TableFootprint(fp))) => fp,
                        // T28q Q1: a table following a non-pushing
                        // float opens at the content top (the bare
                        // tail anchor, the pre-FloatTop `None`
                        // reading).
                        (None, Some(CellAnchor::FloatTop)) => content_top,
                    };
                    // L-NESTSPLIT (`sonda235.py`): the table splits
                    // by rows, a row by lines; the first row of an
                    // empty page always places.
                    let progress = page_empty && lines.is_empty() && nested.is_empty();
                    let NestedPlacement {
                        rows,
                        deepest,
                        footprint_end,
                        rest,
                    } = place_nested_rows(
                        tables,
                        t,
                        nested_left,
                        boundary,
                        bottom,
                        progress,
                        (cl, std::mem::take(&mut inner)),
                    );
                    if let Some((next, inner)) = rest {
                        if rows.is_empty() && opens(cell, cb, cl) {
                            return whole_row(row, content_top - row_bt(table, ri));
                        }
                        if !rows.is_empty() {
                            nested.extend(rows);
                            content_bottom = content_bottom.max(footprint_end);
                            line_bottom = line_bottom.max(footprint_end);
                        }
                        remaining.push(CellCursor {
                            cell: ci,
                            block: cb,
                            line: next,
                            inner,
                            ghost: false,
                        });
                        break 'blocks;
                    }
                    // LARGE (law L-SPLIT-CONT): a nested table the
                    // progress rule placed despite the overflow
                    // exempts the row too.
                    bypassed = bypassed || deepest > bottom;
                    nested.extend(rows);
                    content_bottom = content_bottom.max(footprint_end);
                    line_bottom = line_bottom.max(footprint_end);
                    // T28h law L4 (errata Q1 of T28q): a floating
                    // table pushes the trailing paragraph below its
                    // footprint only while the float's top is above
                    // the paragraph's natural block bottom (its
                    // `before` plus the first line's full advance) -
                    // otherwise the paragraph re-anchors at the row
                    // content top. The in-flow LN3 anchor always
                    // carries the footprint.
                    prev = if floating_y.is_some_and(|tblp_y| {
                        floating_pushes_trailing(
                            &block_list,
                            cb,
                            cell,
                            content_top,
                            content_top + tblp_y,
                        )
                    }) {
                        Some(CellAnchor::TableFootprint(footprint_end))
                    } else if floating_y.is_some() {
                        Some(CellAnchor::FloatTop)
                    } else {
                        Some(CellAnchor::TableFootprint(footprint_end))
                    };
                    cb += 1;
                    cl = 0;
                }
            }
            // T31i-c-1 (law L-CELL-AFTER, the layout twin of the
            // engine's cell_height fix): a cell whose blocks all
            // placed in this fragment carries its LAST paragraph's
            // trailing `after` into the row height - the next
            // row's border rides below it. A nested table as the
            // final block owns no after (the LN3 boundary already
            // reads the previous paragraph's after at its
            // footprint). Measured on the real 2608.30231v1
            // transition table (the Compact style, before/after
            // 36: LibreOffice's 18.1 pt pitch against our 15.6).
            //
            // C3c (G3, law L-LINEXIT-CELL): the LAST paragraph's
            // line-rule extra rides the same seat - a single-line
            // `auto 480` cell paragraph grows the row to double
            // the natural pitch (the hermetic 2x2 probe and the
            // real L2-035: LibreOffice's 27.6 pt rows, our 13.8 -
            // eleven rows lost to page 2). The term is the
            // departing extra the table-exit boundary already
            // reserves; the percent box and exact rules carry
            // their law in the box and add nothing here.
            // C3c (L-VMERGE-HEIGHT): the host's trailing after/extra
            // rides the region too - it never grows the row.
            // G3 (law L-CELL-EXIT-LEAD): the table's LAST row
            // carries the REDUCED trailing lead instead - the
            // `(N - 240)/20` pt formula, not the full extra (the
            // L2-047 bisection: the F: row grows +12.0 pt at
            // `auto 480`, not +single; the exit below adds zero,
            // see the outgoing boundary).
            // G3 (law L-TBLROW-STACK, `TMP\g3\wt-tblrow\` - the
            // diag-c10 law 5): EVERY row carries the reduced lead,
            // interior and last alike - the S formula
            // `trunc((N - 240)/240 * exit_single_tw)`, never the
            // cell-single extra. The L4-121 matrix: TNR@10 cells
            // at `auto 360` pitch 357 tw in LibreOffice against
            // our 346 (the +11 tw per row, the +5.65 pt drift on
            // p1); the N sweep 240..480 fits the S reading within
            // LO's own +-2 tw quantization at every point and is
            // font-free (the lead moves only with the paragraph
            // STYLE chain's size - the passo0g/i/j/k falsification
            // battery; the vmergefix adjudication had already
            // measured `single + S` on every text row and declared
            // this seat out of its scope). The interior-full-extra
            // reading of L-LINEXIT-CELL was an S~single artifact
            // of its founding documents; the intra-paragraph and
            // paragraph-to-paragraph steps inside the cell KEEP
            // the cell-single extra (the v15/r1 probes), and a
            // mark-only cell keeps the EMPTYCELL-BOX law (r2b).
            if !cell.vmerge_host
                && let Some(CellAnchor::Line((pp, _pl, pb))) = prev
            {
                let para = &cell.paragraphs[pp];
                let last_line = para.lines.last().expect("the cell placed lines");
                let eff = effective_metrics(&para.line_rule, last_line);
                let lead_tw = exit_lead_tw(&para.line_rule, &eff, para.lead_single_tw);

                let exit = pb + descent_tw(&eff) + lead_tw + para.spacing_after_tw.max(0);
                content_bottom = content_bottom.max(exit);
                if !slot && cb == block_list.len() {
                    exits.push((ci, exit));
                }
            }
        }
        ci += 1;
        cb = 0;
        cl = 0;
    }
    // LARGE (law L-SPLIT-CONT, measured with a 2-tw sweep on the
    // 4.5 replica - raster-confirmed on the real ref: the p10
    // filetto sits at the line bottom, the p11 continuation is a
    // shaded EMPTY band one full row height): a row whose lines
    // all placed while its full box (the lines plus the cells'
    // trailing `w:spacing w:after`) exceeds the fit bottom
    // SPLITS - the lines stay as a fragment whose geometry ends
    // at the deepest line (the after does not ride the fragment:
    // it lives in the empty-slot continuation the walk opens on
    // the next page).
    // L-EMPTYSPLIT (R-32): an empty cell alone has nothing to split.
    let over = |blank: bool| {
        let mut exits = exits.iter();
        exits.any(|&(cell, exit)| exit > bottom && row.cells[cell].blank == blank)
    };
    let cut = !slot && !lines.is_empty() && !bypassed;
    // The text of a merged cell runs beside the row and does not count.
    let beside = |c: &CellCursor| flows_beside(&row.cells[c.cell]);
    let trailing_split = cut
        && remaining.iter().all(beside)
        && content_bottom > bottom
        && (over(false) || !over(true) || !nested.is_empty());
    let last = lines.len().checked_sub(2).map(|at| &lines[at].box_tw);
    let after_falls = trailing_split
        && one_cell
        && !row.cant_split
        && cursor.is_empty()
        && nested.is_empty()
        && match last {
            Some(above) => held_past(above.y0_tw + above.height_tw),
            // A line alone needs the whole minimum on the page.
            None => held_past(line_bottom) && !fills_page,
        };
    // A cell with a single line keeps it and its after stays behind: the
    // piece ends at the deepest line, or at an exit that fits.
    // The text of a merged cell runs beside the row and does not count.
    let own = |cell: usize| !row.cells[cell].vmerge_host;
    let goes_on = remaining.iter().any(|c| own(c.cell));
    if cut && goes_on && nested.is_empty() && (row.cells.len() > 1 || table.top_float.is_some()) {
        let ends = lines
            .iter()
            .filter(|l| own(l.cell))
            .map(|l| l.box_tw.y0_tw + l.box_tw.height_tw)
            .chain(exits.iter().map(|e| e.1).filter(|&exit| exit <= bottom));
        content_bottom = ends.fold(content_top - row_bt(table, ri), i32::max);
    }
    RowPlacement {
        lines,
        nested,
        content_bottom: if trailing_split {
            line_bottom
        } else {
            content_bottom
        },
        remaining,
        trailing_split,
        after_falls,
    }
}

/// The placement of a row that leaves nothing on the page.
fn whole_row(row: &TableRowFlow, content_bottom: i32) -> RowPlacement {
    RowPlacement {
        lines: Vec::new(),
        nested: Vec::new(),
        content_bottom,
        remaining: (0..row.cells.len())
            .map(|cell| CellCursor::at(cell, 0, 0))
            .collect(),
        trailing_split: false,
        after_falls: false,
    }
}

/// How many of the `fitting` lines of a paragraph of `count` stay on the
/// page when both sides want two lines (L-FLOATWIDOW, R-32).
fn two_line_split(fitting: usize, count: usize) -> usize {
    match fitting.min(count.saturating_sub(2)) {
        1 => 0,
        kept => kept,
    }
}

/// L-EMPTYSPLIT (R-32, `sonda298.py`): a row moves whole while the first
/// mark of a cell without text, with its own spacing, does not fit.
/// L-EMPTYHEAD (`sonda337.py`): so does the mark that opens a cell with
/// text, unless the minimum height of the row runs over the page.
fn empty_cell_overflows(
    row: &TableRowFlow,
    content_top: i32,
    bottom: i32,
    fills_page: bool,
) -> bool {
    let opens_blank = !fills_page && row.cells.iter().any(|cell| cell.opens_blank);
    (row.has_empty_cell || opens_blank)
        && row.cells.iter().any(|cell| {
            let blank = (cell.blank || (cell.opens_blank && !fills_page)) && !cell.vmerge_host;
            let Some(para) = cell.paragraphs.first().filter(|_| blank) else {
                return false;
            };
            let Some(line) = para.lines.first() else {
                return false;
            };
            let eff = effective_metrics(&para.line_rule, line);
            let height = ascent_tw(&eff)
                + at_least_shift_tw(&para.line_rule, &line.metrics)
                + descent_tw(&eff);
            let spacing = para.spacing_before_tw.max(0) + para.spacing_after_tw.max(0);
            content_top + height + spacing > bottom
        })
}

/// The vAlign shift of a COMPLETED row's cell lines (T28f, laws
/// VF1-VF3): each centered/bottom cell's stack moves inside the
/// row's content box - `floor((box - stack) / 2)` under center
/// (continuous, not line-quantized), `box - stack` under bottom.
/// A cell hosting a nested table never centers (VF3, the measured
/// float-host quirk); a cell whose stack fills or overflows the
/// box keeps its natural anchors (the T28c exact-overflow law).
/// Split fragments never shift (VF4, lacuna 1 - the pinned
/// convention).
/// L-VALIGN-EACHPIECE (R-18): on a split row `box_tw` is the piece of
/// this page, and the lines a cell takes there align in it, whether the
/// cell goes on or not.
fn apply_valign(
    tables: &[TableFlow],
    ti: usize,
    ri: usize,
    content_top: i32,
    box_tw: i32,
    lines: &mut [PageCellLine],
) {
    let row = &tables[ti].rows[ri];
    for (ci, cell) in row.cells.iter().enumerate() {
        if cell.v_align == VAlign::Top {
            continue;
        }
        // C3c (G3, law L-VMERGE-VALIGN): a restart cell whose
        // region continues below never shifts here - the assembly
        // centers it on the WHOLE region (the L2-054 measured
        // geometry: the label lands on the middle row).
        if cell.vmerge_host {
            continue;
        }
        // VF3: the host cell of a nested table keeps its natural
        // anchors (probe1: float_center == float_top).
        if cell
            .blocks
            .iter()
            .any(|block| matches!(block, CellBlock::Table(_)))
        {
            continue;
        }
        // The cell's stack: its deepest placed line bottom.
        let mut stack_bottom: Option<i32> = None;
        let mut trailing = 0i32;
        for line in lines.iter().filter(|line| line.cell == ci) {
            let para = &cell.paragraphs[line.paragraph];
            let l = &para.lines[line.line];
            let eff = effective_metrics(&para.line_rule, l);
            stack_bottom = stack_bottom.max(Some(line.baseline_tw + descent_tw(&eff)));
            // G3 (laws L-EXIT-bis + L-VALIGN-AUTOBOX, adjudicated
            // `TMP\g3\vmergefix\`): the CENTERING stack carries the
            // cell's trailing terms - the last placed paragraph's
            // rule lead plus its `after` - the same floor the row's
            // content bottom reads. The LEAD is the S-formula
            // `trunc((N-240)/240 * S)` on EVERY row (interior and
            // last alike): the sonda7 P1/P2 probes measured a
            // text-bearing line's vAlign stack at `single + S` in
            // both the minimal and the real environment (TNR 24pt
            // cells over an 11pt default: the declared-box P1 offset
            // 1598tw = (4000-552-253)/2, the full-line reading 1448
            // refuted; the P2 region cat==sb with 814tw text rows =
            // single+S). The pre-merge vmerge law read the FULL box
            // (the line's single) - an S~single artifact of the
            // valigma matrix; the pre-merge exitbis branch read the
            // full extra on interior rows - an artifact of the real
            // docs' EMPTY cells (a mark-only paragraph carries the
            // full proportional N/240 box in LibreOffice, so the
            // empty-cell rows measured `full` - sonda6h; declared
            // finding for the row-height seat, out of this law's
            // scope). The ink-only stack pushed every vAlign-centered
            // line DOWN by half the trailing (the real L2-047 F:
            // row: +120/+126 tw - the atLeast box rides the content
            // bottom WITH the lead while the stack read the bare
            // ink), a latent T28f defect the pre-law exit's slack
            // used to mask.
            if line.paragraph + 1 == cell.paragraphs.len() {
                let after_tw = if line.line + 1 == para.lines.len() {
                    para.spacing_after_tw.max(0)
                } else {
                    0
                };
                trailing = trailing
                    .max(exit_lead_tw(&para.line_rule, &eff, para.lead_single_tw) + after_tw);
            }
        }
        let Some(bottom) = stack_bottom else {
            continue;
        };
        // G3 (laws L-EXIT-bis + L-VALIGN-AUTOBOX, adjudicated): the
        // vAlign stack carries the trailing ONCE - the S-lead above.
        // The merged-tree double addition of the same term (this
        // seat's `trailing` PLUS the vmerge `autoline_stack_extra`)
        // was the merge defect this fix removes; the vmerge term
        // itself was the S~single artifact (see the trailing
        // comment) - subsumed by the S-lead, no separate full-box
        // term survives.
        let stack = bottom + trailing - content_top;
        // C3c (G3, law L-INKSTACK): the vertAlign runs' raised ink
        // grows the cell's box UPWARD - the dagger of L3-072 pokes
        // above the line box top (the probe: exceed 2.66 pt, the
        // centered text 1.6 pt LOWER, the plain sibling still).
        // Centering the grown box [top - exceed, bottom] lands the
        // baseline at (box - stack + exceed) / 2 - the plain
        // offset plus HALF the exceed (BOTTOM keeps its reading:
        // the exceed grows upward only, the bottom edge stays).
        let mut exceed_tw = 0;
        for line in lines.iter().filter(|line| line.cell == ci) {
            let para = &cell.paragraphs[line.paragraph];
            exceed_tw = exceed_tw.max(para.ink_exceed_tw);
        }
        // T28w errata of the T28s-bis L-BEFORE point 4: the
        // CENTERING stack INCLUDES the leading before - offset =
        // floor((box - before - lines)/2), the stack-fills-box guard
        // clamping at zero. Measured on the real REN3 boundary
        // replica (20+ points, H 239..400 and 2000, before 0..100,
        // `TMP\t28\t28w\arrival*.txt`); the T28s-bis "excluded"
        // reading came from a probe typo (`w:val="cen"`, not a
        // valid ST_VerticalJc value - LO dropped it, every "center"
        // variant rendered as top). BOTTOM keeps the same
        // before-inclusive stack (the VF2 floor attestation).
        if stack >= box_tw {
            continue;
        }
        let offset = if cell.v_align == VAlign::Bottom {
            box_tw - stack
        } else {
            (box_tw - stack + exceed_tw) / 2
        };
        for line in lines.iter_mut().filter(|line| line.cell == ci) {
            line.baseline_tw += offset;
            line.box_tw.y0_tw += offset;
        }
    }
}

/// Whether a floating nested table pushes the cell's trailing
/// paragraph below its footprint (T28h law L4, errata Q1 of T28q):
/// the float's top must be above the natural block bottom of the
/// next paragraph's first line - its `w:spacing w:before` plus the
/// line's FULL advance (the measured flip on the real DDS1 c2 sits
/// at before 68 + line 207 = 275, not at the bare ascent 169: a
/// float anchored between the two still overlaps the tail's natural
/// block and pushes it). A cell without a following paragraph block
/// reserves the float alone.
fn floating_pushes_trailing(
    block_list: &[CellBlock],
    after: usize,
    cell: &TableCellFlow,
    content_top: i32,
    float_top: i32,
) -> bool {
    for &block in block_list.iter().skip(after + 1) {
        if let CellBlock::Paragraph(pp) = block {
            let para = &cell.paragraphs[pp];
            if let Some(line) = para.lines.first() {
                let eff = effective_metrics(&para.line_rule, line);
                return float_top
                    < content_top
                        + para.spacing_before_tw.max(0)
                        + shaping::line_advance_tw(&eff, &eff, &para.line_rule);
            }
        }
    }
    false
}

/// The rows of one nested table a page takes.
struct NestedPlacement {
    /// The fragments in placement order (deeper nested tables interleave).
    rows: Vec<NestedRow>,
    /// The deepest content bottom of the subtree.
    deepest: i32,
    /// The last content bottom plus the bottom border band.
    footprint_end: i32,
    /// The row the next page resumes from, with the cursors of its cells.
    rest: Option<(usize, Vec<CellCursor>)>,
}

/// Places the rows of one nested table from `start` (T22b, laws LN1-LN3):
/// the rows stack on one shared stroke. L-NESTSPLIT: the row that crosses
/// `bottom` splits between its lines, or moves whole under `cantSplit`;
/// `progress` forces the first row, so an empty page always advances. A
/// floating table never splits (declared lacuna: not measured).
fn place_nested_rows(
    tables: &[TableFlow],
    ti: usize,
    left_tw: i32,
    boundary: i32,
    bottom: i32,
    progress: bool,
    start: (usize, &[CellCursor]),
) -> NestedPlacement {
    let table = &tables[ti];
    let geometry = table
        .nested
        .as_ref()
        .expect("validated: a cell table carries its geometry");
    // T28h law L3b: a floating table renders unclipped - the LN2
    // host-cell clip is for in-flow nesting only. The sentinel is
    // far beyond any page coordinate.
    let clip_right_tw = if table.floating_y_tw.is_some() {
        i32::MAX / 2
    } else {
        // LN2: the clip is the HOST cell's right border edge - the
        // host's left border edge is the nested left minus the LN1
        // relative.
        left_tw - geometry.left_rel_tw + geometry.clip_rel_tw
    };
    let mut out: Vec<NestedRow> = Vec::new();
    let mut deepest = boundary;
    // The content bottom of the previous row (None: the table
    // opens at the boundary).
    let mut e_prev: Option<i32> = None;
    let (first, resumed) = start;
    let floating = table.floating_y_tw.is_some();
    let mut rest = None;
    for ri in first..table.rows.len() {
        // T28j law L2: the row's own top filetto; law L5: the
        // content anchor sits one top margin below it.
        // G3 (law L-ENTRY-BT): the nested table's OPENING row
        // anchors on the cells' effective top max (the mirror of
        // the top-level opening law; the T28k floaters' filets come
        // from the cells, so the acts read entry == own there -
        // the census).
        // G3 (law L-ENTRY-BT-BIS): the INTERIOR advance consumes
        // the CELLS' shared-edge conflict max - the seed-less twin
        // of the boundary aggregate.
        let bt = match e_prev {
            Some(_) => table.rows[ri].cells_top_tw,
            None => table.entry_bt_tw,
        };
        let b = match e_prev {
            Some(e) => e,
            None => boundary,
        };
        let content_top = b + bt + table.rows[ri].margin_top_tw;
        let cursor = if ri == first { resumed } else { &[] };
        let forced = progress && e_prev.is_none();
        let RowPlacement {
            mut lines,
            nested: deeper,
            content_bottom,
            remaining,
            trailing_split,
            after_falls: _,
        } = place_row_lines(
            tables,
            ti,
            ri,
            left_tw,
            content_top,
            if floating {
                i32::MAX
            } else {
                // The fragment closes with the table's own bottom border.
                bottom.saturating_sub(table.rows[ri].margin_bottom_tw + table.border_bottom_tw)
            },
            forced,
            cursor,
        );
        let split = !remaining.is_empty();
        let stuck = split && lines.is_empty() && deeper.is_empty();
        // L-NESTHEIGHT: a whole row takes its declared height, as in a
        // table of the body.
        let own_bt = match e_prev {
            Some(_) => table.rows[ri].cells_own_top_tw,
            None => table.entry_bt_tw,
        };
        let declared_box = (!split && cursor.is_empty())
            .then(|| declared_box_tw(tables, ti, ri, left_tw, content_top, bt, own_bt))
            .flatten();
        let overflows = !floating
            && declared_box.is_some_and(|box_tw| {
                b.saturating_add(box_tw)
                    .saturating_add(table.border_bottom_tw)
                    > bottom
            });
        if stuck
            || (!forced && (overflows || trailing_split || (split && table.rows[ri].cant_split)))
        {
            rest = Some((ri, cursor.to_vec()));
            break;
        }
        // T28j law L5: the row's content bottom includes its
        // bottom margin.
        let content_bottom = match declared_box {
            Some(box_tw) => b + box_tw,
            None => content_bottom + table.rows[ri].margin_bottom_tw,
        };
        // T28f laws VF1/VF2: the text aligns in the row without its
        // border and margins (probe4).
        let centering_box = content_bottom - table.rows[ri].margin_bottom_tw - content_top;
        apply_valign(tables, ti, ri, content_top, centering_box, &mut lines);
        let height = content_bottom - b;
        out.push(NestedRow {
            table: ti,
            left_tw,
            clip_right_tw,
            row: PageTableRow {
                row: ri,
                top_tw: b,
                height_tw: height,
                lines,
                split,
                continuation: !cursor.is_empty(),
            },
        });
        out.extend(deeper);
        deepest = deepest.max(content_bottom);
        e_prev = Some(content_bottom);
        if split {
            rest = Some((ri, remaining));
            break;
        }
    }
    // T28j law L3: the bottom band reads the `bottom` border.
    // T28s-ter law L-INK: a FLOATING table's footprint reads its
    // own LAST-ROW band - the 2b effective aggregate, the table
    // side max the cells' direct `w:tcBorders` bottoms - because
    // the float's ink extends through those filets even under
    // `none` table borders, and the pushed trailing paragraph of
    // the host cell (T28o law O1: no beside lane) anchors the
    // table exit at that ink (the REN3/ATT2 outer-exit fixtures
    // measured the table-level reading 10 tw short; DDS1's lowest
    // float is filet-less and stays exact - the max over the
    // hosted floats is per float, never additive). The IN-FLOW
    // footprint keeps the table-level band: its exit reads the
    // row band through the 2b pile instead (a changed in-flow
    // footprint would double the band under a pushed trailing
    // paragraph - declared lacuna, zero measured instances).
    let band_tw = if table.floating_y_tw.is_some() {
        table.rows.last().map_or(0, |row| row.border_bottom_tw)
    } else {
        table.border_bottom_tw
    };
    let footprint_end = e_prev.map_or(boundary, |e| e + band_tw);
    if floating && deepest > bottom && !progress {
        return NestedPlacement {
            rows: Vec::new(),
            deepest: boundary,
            footprint_end: boundary,
            rest: Some((0, Vec::new())),
        };
    }
    NestedPlacement {
        rows: out,
        deepest,
        footprint_end,
        rest,
    }
}

/// Reject incoherent composition (I-06 errors): a section without
/// a usable text area, a paragraph citing a missing section, a
/// paragraph without lines, a table citing a missing section, a
/// cell paragraph without lines, an incoherent note vocabulary
/// (T21b: a tail start beyond the paragraphs, an empty note flow,
/// a flow paragraph outside the tail, a note paragraph in two
/// flows, a reference into the tail, at a missing line or
/// bringing a missing footnote) and - with `blocks` non-empty - a
/// block out of range, a block citing note content, a paragraph
/// never referenced or referenced twice. Zero paragraphs is valid
/// - zero pages, no error.
///
/// The note paragraphs are exempt from
/// the block-reference check: they belong to their flows.
fn validate(doc: &Document) -> Result<(), LayoutError> {
    for (i, frame) in doc.sections.iter().enumerate() {
        if frame.text_bottom_tw <= frame.text_top_tw {
            return Err(LayoutError::InvalidDocument(format!(
                "section {i} has a non-positive text area"
            )));
        }
    }
    for (i, para) in doc.paragraphs.iter().enumerate() {
        if para.section >= doc.sections.len() {
            return Err(LayoutError::InvalidDocument(format!(
                "paragraph {i} references section {}, which does not exist",
                para.section
            )));
        }
        if para.lines.is_empty() {
            return Err(LayoutError::InvalidDocument(format!(
                "paragraph {i} has no lines"
            )));
        }
    }
    // T22b: the tables a cell block references (each exactly once)
    // and the nesting graph the walk recurses through - a cycle
    // would hang the paginator, so `validate` rejects it up front.
    let mut cell_seen = vec![false; doc.tables.len()];
    let mut cell_refs: Vec<Vec<usize>> = vec![Vec::new(); doc.tables.len()];
    for (i, table) in doc.tables.iter().enumerate() {
        if table.section >= doc.sections.len() {
            return Err(LayoutError::InvalidDocument(format!(
                "table {i} references section {}, which does not exist",
                table.section
            )));
        }
        for row in &table.rows {
            for cell in &row.cells {
                for para in &cell.paragraphs {
                    if para.lines.is_empty() {
                        return Err(LayoutError::InvalidDocument(format!(
                            "table {i} has a cell paragraph with no lines"
                        )));
                    }
                    // L-NOTETBL: the cell lines' note flows point at
                    // real footnotes (forward validation, the
                    // LineNoteRef precedent).
                    for line_flows in &para.note_flows {
                        for &flow in line_flows {
                            if flow >= doc.notes.footnotes.len() {
                                return Err(LayoutError::InvalidDocument(format!(
                                    "table {i} has a cell line referencing footnote flow \
                                     {flow}, which does not exist"
                                )));
                            }
                        }
                    }
                }
                // T22b: the cell's blocks - in range, each
                // paragraph referenced exactly once (with blocks
                // present), each table referenced once across the
                // document, and the referenced table a nested one
                // (the placement laws read its geometry).
                if cell.blocks.is_empty() {
                    continue;
                }
                let mut para_seen = vec![false; cell.paragraphs.len()];
                for block in &cell.blocks {
                    match *block {
                        CellBlock::Paragraph(pp) => {
                            if pp >= cell.paragraphs.len() {
                                return Err(LayoutError::InvalidDocument(format!(
                                    "table {i} has a cell block referencing paragraph {pp}, \
                                     which does not exist"
                                )));
                            }
                            if para_seen[pp] {
                                return Err(LayoutError::InvalidDocument(format!(
                                    "table {i} has a cell paragraph {pp} referenced by two blocks"
                                )));
                            }
                            para_seen[pp] = true;
                        }
                        CellBlock::Table(t) => {
                            if t >= doc.tables.len() {
                                return Err(LayoutError::InvalidDocument(format!(
                                    "table {i} has a cell block referencing table {t}, \
                                     which does not exist"
                                )));
                            }
                            if doc.tables[t].nested.is_none() {
                                return Err(LayoutError::InvalidDocument(format!(
                                    "table {i} references table {t} from a cell, \
                                     which carries no nested geometry"
                                )));
                            }
                            if cell_seen[t] {
                                return Err(LayoutError::InvalidDocument(format!(
                                    "table {t} is referenced by two cells"
                                )));
                            }
                            cell_seen[t] = true;
                            cell_refs[i].push(t);
                        }
                    }
                }
                if let Some(pp) = para_seen.iter().position(|referenced| !referenced) {
                    return Err(LayoutError::InvalidDocument(format!(
                        "table {i} has a cell paragraph {pp} referenced by no block"
                    )));
                }
            }
        }
    }
    // The nesting graph must be acyclic: the walk recurses through
    // the cell blocks, and a cycle (a table nested inside itself,
    // two tables mutually nested) would hang it.
    let mut state = vec![0u8; doc.tables.len()];
    for start in 0..doc.tables.len() {
        if state[start] != 0 {
            continue;
        }
        state[start] = 1;
        let mut stack = vec![(start, 0usize)];
        while let Some((node, index)) = stack.pop() {
            if index < cell_refs[node].len() {
                stack.push((node, index + 1));
                let next = cell_refs[node][index];
                match state[next] {
                    0 => {
                        state[next] = 1;
                        stack.push((next, 0));
                    }
                    1 => {
                        return Err(LayoutError::InvalidDocument(format!(
                            "table {next} is nested inside itself (a cycle)"
                        )));
                    }
                    _ => {}
                }
            } else {
                state[node] = 2;
            }
        }
    }
    if doc.notes.start > doc.paragraphs.len() {
        return Err(LayoutError::InvalidDocument(format!(
            "the note tail starts at paragraph {}, which does not exist",
            doc.notes.start
        )));
    }
    let mut note_seen = vec![false; doc.paragraphs.len()];
    for (kind, flows) in [
        ("footnote", &doc.notes.footnotes),
        ("endnote", &doc.notes.endnotes),
    ] {
        for (i, flow) in flows.iter().enumerate() {
            if flow.paragraphs.is_empty() {
                return Err(LayoutError::InvalidDocument(format!(
                    "{kind} flow {i} has no paragraphs"
                )));
            }
            for &pi in &flow.paragraphs {
                if pi < doc.notes.start || pi >= doc.paragraphs.len() {
                    return Err(LayoutError::InvalidDocument(format!(
                        "{kind} flow {i} references paragraph {pi}, which is not in the note tail"
                    )));
                }
                if note_seen[pi] {
                    return Err(LayoutError::InvalidDocument(format!(
                        "paragraph {pi} belongs to two note flows"
                    )));
                }
                note_seen[pi] = true;
            }
        }
    }
    for (i, r) in doc.notes.refs.iter().enumerate() {
        if r.paragraph >= doc.notes.start {
            return Err(LayoutError::InvalidDocument(format!(
                "reference {i} points at paragraph {}, which is note content",
                r.paragraph
            )));
        }
        if r.line >= doc.paragraphs[r.paragraph].lines.len() {
            return Err(LayoutError::InvalidDocument(format!(
                "reference {i} points at line {}, which does not exist",
                r.line
            )));
        }
        if r.footnote >= doc.notes.footnotes.len() {
            return Err(LayoutError::InvalidDocument(format!(
                "reference {i} brings footnote {}, which does not exist",
                r.footnote
            )));
        }
    }
    if !doc.blocks.is_empty() {
        let mut seen = vec![false; doc.paragraphs.len()];
        for block in &doc.blocks {
            match *block {
                FlowBlock::Paragraph(i) => {
                    if i >= doc.paragraphs.len() {
                        return Err(LayoutError::InvalidDocument(format!(
                            "a block references paragraph {i}, which does not exist"
                        )));
                    }
                    if i >= doc.notes.start {
                        return Err(LayoutError::InvalidDocument(format!(
                            "a block references paragraph {i}, which is note content"
                        )));
                    }
                    if seen[i] {
                        return Err(LayoutError::InvalidDocument(format!(
                            "paragraph {i} is referenced by two blocks"
                        )));
                    }
                    seen[i] = true;
                }
                FlowBlock::Table(i) => {
                    if i >= doc.tables.len() {
                        return Err(LayoutError::InvalidDocument(format!(
                            "a block references table {i}, which does not exist"
                        )));
                    }
                    // T22b: a table belongs to either the body
                    // flow or one host cell, never both.
                    if cell_seen[i] {
                        return Err(LayoutError::InvalidDocument(format!(
                            "table {i} is referenced by both a block and a cell"
                        )));
                    }
                }
            }
        }
        // The note paragraphs (the tail from `notes.start` on) are
        // exempt: they belong to their flows, not to the blocks.
        if let Some(i) = seen
            .iter()
            .take(doc.notes.start)
            .enumerate()
            .position(|(i, referenced)| !referenced && !doc.paragraphs[i].out_of_flow)
        {
            return Err(LayoutError::InvalidDocument(format!(
                "paragraph {i} is referenced by no block"
            )));
        }
    }
    Ok(())
}

/// Assign anchored (floating) images to their pages (T22d).
/// For each anchored image, find the page containing its paragraph
/// and calculate its absolute position on that page.
fn assign_anchored_images(
    pages: &mut [Page],
    doc: &Document,
    barrier_tops: &std::collections::HashMap<usize, i32>,
    leads: &[i32],
) {
    // Build paragraph -> page index map
    let para_to_page = paragraph_start_pages(pages);

    // Group anchored images by target page
    let mut images_by_page: std::collections::HashMap<usize, Vec<(usize, AnchoredImage)>> =
        std::collections::HashMap::new();
    for (image_index, img) in doc.anchored_images.iter().enumerate() {
        if let Some(&page_idx) = para_to_page.get(&img.paragraph_index) {
            images_by_page
                .entry(page_idx)
                .or_default()
                .push((image_index, img.clone()));
        }
        // If paragraph not found (e.g., in a table cell not walked),
        // skip - the fallback reason already covers it
    }

    // Calculate absolute position for each image and add to page
    for (page_idx, images) in images_by_page {
        let margins = page_frame(pages, page_idx, doc);
        let page = &mut pages[page_idx];
        let frame = &doc.sections[page.section];
        for (image_index, img) in images {
            // N2-1 stage C (law L-W5): a barrier image stays at its
            // NATURAL anchor - the anchor paragraph's natural first
            // line top plus the posV offset - even when the barrier
            // pushed the paragraph's own lines below the region.
            let barrier_y = barrier_tops.get(&image_index).and_then(|&natural_top| {
                if let docx_model::PosOrAlign::Offset(offset) = img.position.vertical.pos_or_align {
                    Some(natural_top + offset)
                } else {
                    None
                }
            });
            let lead_tw = leads[img.paragraph_index];
            let mut positioned = position_anchored_image(img, frame, &margins, doc, page, lead_tw);
            if let Some(y_tw) = barrier_y {
                positioned.y_tw = y_tw;
            }
            page.anchored_images.push(positioned);
        }
    }
}

/// The paragraph's first line on this page: its baseline and its
/// R-02 line-box top (one effective ascent above it) - the shared
/// search of the two vertical anchor origins (the T22d baseline
/// and the N2-6 L-ANCH-V box top). The paragraph may be split
/// across pages; the line that's on this page wins.
fn find_paragraph_first_line_on_page(page: &Page, paragraph_index: usize) -> Option<(i32, i32)> {
    // Search body lines
    for line in &page.lines {
        if line.paragraph == paragraph_index {
            return Some((line.baseline_tw, line.box_tw.y0_tw));
        }
    }
    // Search footnote lines
    for line in &page.footnotes {
        if line.paragraph == paragraph_index {
            return Some((line.baseline_tw, line.box_tw.y0_tw));
        }
    }
    // Search endnote lines
    for line in &page.endnotes {
        if line.paragraph == paragraph_index {
            return Some((line.baseline_tw, line.box_tw.y0_tw));
        }
    }
    // Search table cell lines
    for table in &page.tables {
        for row in &table.rows {
            for cell_line in &row.lines {
                if cell_line.paragraph == paragraph_index {
                    return Some((cell_line.baseline_tw, cell_line.box_tw.y0_tw));
                }
            }
        }
    }
    None
}

/// Find the baseline of a paragraph's first line on a specific page (T22d).
fn find_paragraph_baseline_on_page(
    page: &Page,
    doc: &Document,
    paragraph_index: usize,
    frame: &SectionFrame,
) -> i32 {
    if let Some((baseline_tw, _)) = find_paragraph_first_line_on_page(page, paragraph_index) {
        return baseline_tw;
    }
    // Fallback: estimate from paragraph's first line metrics
    let para = &doc.paragraphs[paragraph_index];
    if let Some(first_line) = para.lines.first() {
        return frame.text_top_tw + ascent_tw(&first_line.metrics);
    }
    // Final fallback
    frame.text_top_tw + 280
}

/// The box top of a paragraph's first line on a specific page: one
/// effective ascent above the baseline (the R-02 line-box top),
/// the L-ANCH-V vertical origin of a paragraph-relative anchor
/// (N2-6, errata of the T22d reading).
fn find_paragraph_box_top_on_page(
    page: &Page,
    paragraph_index: usize,
    frame: &SectionFrame,
) -> i32 {
    if let Some((_, box_top_tw)) = find_paragraph_first_line_on_page(page, paragraph_index) {
        return box_top_tw;
    }
    // Fallback: the paragraph's first line box top estimate - the
    // page text top.
    frame.text_top_tw
}

/// The drop of a line that goes on beside the one before it, at the other
/// side of an object (law L-BOTHSIDES, R-29).
pub const SAME_LINE: i32 = i32::MIN;

/// The page each body-space paragraph STARTS on (G3, law
/// L-ANCHOR-TXBX): the FIRST page carrying one of its lines - an
/// anchor run rides the paragraph's first portion (the L5-186 cover
/// anchors sit BEFORE a mid-paragraph page break and stay on page 1).
/// Table CELL lines never enter the map: `PageCellLine.paragraph` is
/// a PER-CELL index (the cell walk's own counter), a different space
/// from the body walk indices every collected textbox or anchored
/// image carries - reading them let the last table on a later page
/// capture the family's boxes (the L5-186 cover jumped to p15).
fn paragraph_start_pages(pages: &[Page]) -> std::collections::HashMap<usize, usize> {
    let mut map = std::collections::HashMap::new();
    for page in pages.iter() {
        for line in &page.lines {
            map.entry(line.paragraph).or_insert(page.index);
        }
        for line in &page.footnotes {
            map.entry(line.paragraph).or_insert(page.index);
        }
        for line in &page.endnotes {
            map.entry(line.paragraph).or_insert(page.index);
        }
    }
    map
}

/// Assign VML textboxes to their pages (T22e).
/// For each textbox, find the page containing its paragraph
/// and calculate its absolute position on that page.
fn assign_textboxes(
    pages: &mut [Page],
    doc: &Document,
    textbox_tops: &std::collections::HashMap<usize, i32>,
    leads: &[i32],
) {
    // Build paragraph -> page index map (reuse the same logic as anchored images)
    let para_to_page = paragraph_start_pages(pages);

    // Group textboxes by target page (N2-5: the textbox index
    // rides along - the barrier natural-top map keys on it).
    let mut textboxes_by_page: std::collections::HashMap<usize, Vec<(usize, Textbox)>> =
        std::collections::HashMap::new();
    for (textbox_index, tb) in doc.textboxes.iter().enumerate() {
        if let Some(&page_idx) = para_to_page.get(&tb.paragraph_index) {
            textboxes_by_page
                .entry(page_idx)
                .or_default()
                .push((textbox_index, tb.clone()));
        }
    }

    // Calculate absolute position for each textbox and add to page
    for (page_idx, textboxes) in textboxes_by_page {
        let margins = page_frame(pages, page_idx, doc);
        let section = pages[page_idx].section;
        let frame = &doc.sections[section];
        for (textbox_index, mut tb) in textboxes {
            // Width and height are already in twips in TextboxPosition
            // (N2-5: they must be set BEFORE the x resolution - the
            // `right` alignment places the box's right edge at the
            // frame's edge, a zero width overflowed the filo; a
            // latent VML-path defect, the VML never aligned).
            tb.width_tw = tb.position.width_tw;
            tb.height_tw = tb.position.height_tw;
            // Convert TextboxPosition to AnchorAxis for horizontal resolution
            let h_axis = textbox_axis(&tb.position);
            let column = anchor_column(&pages[page_idx], doc, tb.paragraph_index);
            tb.x_tw = resolve_horizontal(&h_axis, frame, column, tb.width_tw);

            // Resolve vertical position. G3 (law L-ANCHOR-TXBX): a
            // Text-relative (paragraph) vertical origin is the host
            // paragraph's first line BOX TOP - the L-ANCH-V law of
            // the anchored images, not the first line's baseline
            // (L5-186: the host's first line is the 63.75 pt cover
            // image and the golden rect sits at text_top + posV).
            // The margin/page axes never read the paragraph position
            // (`resolve_vertical` reads the frame for them).
            let origin_tw = if matches!(
                tb.position.v_relative,
                docx_model::TextboxRelative::Text | docx_model::TextboxRelative::Line
            ) {
                // L-ANCHORLEAD (R-45).
                let lead_tw = match tb.position.v_relative {
                    docx_model::TextboxRelative::Text => leads[tb.paragraph_index],
                    _ => 0,
                };
                find_paragraph_box_top_on_page(&pages[page_idx], tb.paragraph_index, frame)
                    - lead_tw
            } else {
                find_paragraph_baseline_on_page(&pages[page_idx], doc, tb.paragraph_index, frame)
            };
            let v_axis = docx_model::AnchorAxis {
                relative_from: match tb.position.v_relative {
                    docx_model::TextboxRelative::Text => docx_model::RelativeFrom::Paragraph,
                    docx_model::TextboxRelative::Margin => docx_model::RelativeFrom::Margin,
                    docx_model::TextboxRelative::Page => docx_model::RelativeFrom::Page,
                    docx_model::TextboxRelative::Line => docx_model::RelativeFrom::Paragraph,
                },
                pos_or_align: match &tb.position.v_align {
                    Some(keyword) => docx_model::PosOrAlign::Align(keyword.clone()),
                    None => docx_model::PosOrAlign::Offset(tb.position.top_tw),
                },
            };
            tb.y_tw = resolve_vertical(&v_axis, origin_tw, &margins);

            // N2-5 stage B (law L-WPS3, the L-W5 mirror): a barrier
            // shape stays at its NATURAL anchor - the anchor
            // paragraph's natural first line top plus the posV
            // offset - even when the barrier pushed the paragraph's
            // own lines below the region.
            if let Some(&natural_top) = textbox_tops.get(&textbox_index) {
                tb.y_tw = natural_top + tb.position.top_tw;
            }

            pages[page_idx].textboxes.push(tb);
        }
    }
}

/// Place the out-of-flow frame paragraphs (L-DIAG-210, law of the
/// `w:framePr`): each line sits at the frame's absolute x and stacks
/// down from the frame's declared y. The paragraph reserves no height
/// in the flow, so its lines go on the first page of its section.
fn assign_frame_paragraphs(pages: &mut [Page], doc: &Document) {
    for (pi, para) in doc.paragraphs.iter().enumerate() {
        let Some(at) = para.frame_at else {
            continue;
        };
        let Some(first) = para.lines.first() else {
            continue;
        };
        let Some(page_idx) = pages.iter().position(|p| p.section == para.section) else {
            continue;
        };
        let mut baseline = at.y_tw + ascent_tw(&first.metrics);
        for (li, line) in para.lines.iter().enumerate() {
            if li > 0 {
                baseline += descent_tw(&para.lines[li - 1].metrics) + ascent_tw(&line.metrics);
            }
            pages[page_idx].lines.push(PageLine {
                paragraph: pi,
                line: li,
                baseline_tw: baseline,
                box_tw: Box {
                    x0_tw: at.x_tw,
                    y0_tw: baseline - ascent_tw(&line.metrics),
                    width_tw: line.box_width_tw,
                    height_tw: ascent_tw(&line.metrics) + descent_tw(&line.metrics),
                },
            });
        }
    }
}

/// Assign the painted VML freeforms to their pages (G3, lotto 30,
/// law L-VMFREEFORM): the textbox twin - the box resolves through
/// the same `resolve_horizontal`/`resolve_vertical` law, the
/// Text-relative vertical origin reads the anchor paragraph's first
/// line BOX TOP (L-ANCHOR-TXBX, the measured carrier shape).
fn assign_freeforms(pages: &mut [Page], doc: &Document, leads: &[i32]) {
    let para_to_page = paragraph_start_pages(pages);
    let mut by_page: std::collections::HashMap<usize, Vec<Freeform>> =
        std::collections::HashMap::new();
    for freeform in &doc.freeforms {
        if let Some(&page_idx) = para_to_page.get(&freeform.paragraph_index) {
            by_page.entry(page_idx).or_default().push(freeform.clone());
        }
        // A paragraph the walk never placed (a cell, a note) drops
        // its freeform - the engine walk owns the honest reason
        // there (the census: zero parseable instances in the park).
    }
    for (page_idx, freeforms) in by_page {
        let margins = page_frame(pages, page_idx, doc);
        let section = pages[page_idx].section;
        let frame = &doc.sections[section];
        for mut freeform in freeforms {
            freeform.width_tw = freeform.position.width_tw;
            freeform.height_tw = freeform.position.height_tw;
            let h_axis = docx_model::AnchorAxis {
                relative_from: match freeform.position.h_relative {
                    docx_model::TextboxRelative::Text => docx_model::RelativeFrom::Paragraph,
                    docx_model::TextboxRelative::Margin => docx_model::RelativeFrom::Margin,
                    docx_model::TextboxRelative::Page => docx_model::RelativeFrom::Page,
                    docx_model::TextboxRelative::Line => docx_model::RelativeFrom::Paragraph,
                },
                pos_or_align: match &freeform.position.h_align {
                    Some(keyword) => docx_model::PosOrAlign::Align(keyword.clone()),
                    None => docx_model::PosOrAlign::Offset(freeform.position.left_tw),
                },
            };
            let column = anchor_column(&pages[page_idx], doc, freeform.paragraph_index);
            freeform.x_tw = resolve_horizontal(&h_axis, frame, column, freeform.width_tw);
            // G3 (law L-VML-M28): a Text-relative freeform rides the
            // HOST paragraph's pen - the resolved left indent joins
            // the origin (the inline groups of L5-227: 561 tw + the
            // child offset = the golden's 28.35 pt rules).
            if matches!(
                freeform.position.h_relative,
                docx_model::TextboxRelative::Text
            ) {
                freeform.x_tw += freeform.host_indent_tw;
            }
            let origin_tw = if matches!(
                freeform.position.v_relative,
                docx_model::TextboxRelative::Text | docx_model::TextboxRelative::Line
            ) {
                // L-ANCHORLEAD (R-45).
                let lead_tw = match freeform.position.v_relative {
                    docx_model::TextboxRelative::Text => leads[freeform.paragraph_index],
                    _ => 0,
                };
                find_paragraph_box_top_on_page(&pages[page_idx], freeform.paragraph_index, frame)
                    - lead_tw
            } else {
                find_paragraph_baseline_on_page(
                    &pages[page_idx],
                    doc,
                    freeform.paragraph_index,
                    frame,
                )
            };
            let v_axis = docx_model::AnchorAxis {
                relative_from: match freeform.position.v_relative {
                    docx_model::TextboxRelative::Text => docx_model::RelativeFrom::Paragraph,
                    docx_model::TextboxRelative::Margin => docx_model::RelativeFrom::Margin,
                    docx_model::TextboxRelative::Page => docx_model::RelativeFrom::Page,
                    docx_model::TextboxRelative::Line => docx_model::RelativeFrom::Paragraph,
                },
                pos_or_align: match &freeform.position.v_align {
                    Some(keyword) => docx_model::PosOrAlign::Align(keyword.clone()),
                    None => docx_model::PosOrAlign::Offset(freeform.position.top_tw),
                },
            };
            freeform.y_tw = resolve_vertical(&v_axis, origin_tw, &margins);
            pages[page_idx].freeforms.push(freeform);
        }
    }
}

/// Calculate the absolute position of an anchored image on its page (T22d).
fn position_anchored_image(
    img: AnchoredImage,
    frame: &SectionFrame,
    margins: &SectionFrame,
    doc: &Document,
    page: &Page,
    lead_tw: i32,
) -> AnchoredImage {
    // L-ANCH-V (N2-6, errata of the T22d reading): the vertical
    // origin of a PARAGRAPH-relative anchor is the anchor
    // paragraph's first line BOX TOP - the R-02 line box, one
    // effective ascent above the baseline - not the baseline
    // itself. Measured on the campaign document: LibreOffice
    // rides the image on the paragraph's line-box top while the
    // baseline-anchored draw sat 10.5 pt lower, below the wrap
    // region the engine narrows the paragraph's own text against
    // (an internal inconsistency). The other axes keep the
    // baseline origin (the column-relative vertical axis is not
    // measured otherwise).
    let origin_tw = if img.position.vertical.relative_from == docx_model::RelativeFrom::Paragraph {
        // L-ANCHORLEAD (R-45): above its space before and its border.
        find_paragraph_box_top_on_page(page, img.paragraph_index, frame) - lead_tw
    } else {
        find_paragraph_baseline_on_page(page, doc, img.paragraph_index, frame)
    };

    // Resolve horizontal position
    let width_tw = (img.position.extent_cx / 635) as i32;
    let column = anchor_column(page, doc, img.paragraph_index);
    let x_tw = resolve_horizontal(&img.position.horizontal, frame, column, width_tw);
    // Resolve vertical position
    // Convert extent from EMU to twips (1 twip = 635 EMU)
    let height_tw = (img.position.extent_cy / 635) as i32;
    let y_tw = match &img.position.vertical {
        // L-IMGVALIGN (R-45): on the lines of its paragraph.
        docx_model::AnchorAxis {
            relative_from: docx_model::RelativeFrom::Paragraph,
            pos_or_align: docx_model::PosOrAlign::Align(keyword),
        } => {
            let lines = page.lines.iter();
            let bottom_tw = lines
                .filter(|line| line.paragraph == img.paragraph_index)
                .map(|line| line.box_tw.y0_tw + line.box_tw.height_tw)
                .max();
            let room_tw = bottom_tw.map_or(0, |bottom_tw| bottom_tw - origin_tw - height_tw);
            match keyword.as_str() {
                "center" => origin_tw + room_tw / 2,
                "bottom" => origin_tw + room_tw,
                _ => origin_tw,
            }
        }
        vertical => resolve_vertical(vertical, origin_tw, margins),
    };

    AnchoredImage {
        image_index: img.image_index,
        position: docx_model::AnchorPosition {
            horizontal: img.position.horizontal,
            vertical: img.position.vertical,
            extent_cx: img.position.extent_cx,
            extent_cy: img.position.extent_cy,
            behind_doc: img.position.behind_doc,
            allow_overlap: img.position.allow_overlap,
            wrap: img.position.wrap.clone(),
            dist_top: img.position.dist_top,
            dist_bottom: img.position.dist_bottom,
            dist_left: img.position.dist_left,
            dist_right: img.position.dist_right,
            // L-SRCRECT (G3, law 4): the crop rides the position
            // data untouched - the layout NEVER widens (measured).
            src_rect: img.position.src_rect,
        },
        paragraph_index: img.paragraph_index,
        section_index: img.section_index,
        x_tw,
        y_tw,
        width_tw,
        height_tw,
    }
}

/// Resolve horizontal position from AnchorAxis (T22d; N2-1 stage B
/// fix: `align=right` places the image's RIGHT edge at the frame's
/// right - the width leaves the origin, the former law overflowed
/// the page by the whole extent).
fn resolve_horizontal(
    axis: &docx_model::AnchorAxis,
    frame: &SectionFrame,
    (column_left_tw, column_width_tw): (i32, i32),
    width_tw: i32,
) -> i32 {
    use docx_model::{PosOrAlign, RelativeFrom};
    let last = frame.column_count.saturating_sub(1);
    let text_width_tw =
        frame.column_left_tw(last) + frame.column_width_of_tw(last) - frame.text_left_tw;
    let (origin, extent_tw) = match axis.relative_from {
        RelativeFrom::Column | RelativeFrom::Paragraph => (column_left_tw, column_width_tw),
        // The engine turns an alignment on the page into an offset.
        RelativeFrom::Page => (0, text_width_tw),
        RelativeFrom::Margin => (frame.text_left_tw, text_width_tw),
    };
    match &axis.pos_or_align {
        PosOrAlign::Offset(off) => origin + *off,
        PosOrAlign::Align(align) => match align.as_str() {
            "center" => origin + (extent_tw - width_tw) / 2,
            "right" => origin + extent_tw - width_tw,
            _ => origin,
        },
    }
}

/// The columns from `left_tw` to `right_tw` hold `column` (L-WIDEOBJECT).
fn stands_in(frame: &SectionFrame, column: u32, (left_tw, right_tw): (i32, i32)) -> bool {
    let start_tw = frame.column_left_tw(column);
    left_tw < start_tw + frame.column_width_of_tw(column) && right_tw > start_tw
}

/// The left and the right edge of the object of a barrier anchored in
/// `column`; a barrier without one spans the page.
fn barrier_span(
    doc: &Document,
    barrier: &Barrier,
    frame: &SectionFrame,
    column: u32,
) -> (i32, i32) {
    let own = (
        frame.column_left_tw(column),
        frame.column_width_of_tw(column),
    );
    let (axis, width_tw) = if let Some(index) = barrier.image_index {
        let position = &doc.anchored_images[index].position;
        (
            position.horizontal.clone(),
            (position.extent_cx / 635) as i32,
        )
    } else if let Some(index) = barrier.textbox_index {
        let position = &doc.textboxes[index].position;
        (textbox_axis(position), position.width_tw)
    } else {
        return (i32::MIN, i32::MAX);
    };
    let left_tw = resolve_horizontal(&axis, frame, own, width_tw);
    (left_tw, left_tw + width_tw)
}

/// The horizontal axis of a box.
fn textbox_axis(position: &docx_model::TextboxPosition) -> docx_model::AnchorAxis {
    docx_model::AnchorAxis {
        relative_from: match position.h_relative {
            docx_model::TextboxRelative::Text => docx_model::RelativeFrom::Paragraph,
            docx_model::TextboxRelative::Margin => docx_model::RelativeFrom::Margin,
            docx_model::TextboxRelative::Page => docx_model::RelativeFrom::Page,
            docx_model::TextboxRelative::Line => docx_model::RelativeFrom::Paragraph,
        },
        pos_or_align: match &position.h_align {
            // N2-5 stage B: the DrawingML `wp:align`
            // keyword - the axis alternative to posOffset.
            Some(keyword) => docx_model::PosOrAlign::Align(keyword.clone()),
            None => docx_model::PosOrAlign::Offset(position.left_tw),
        },
    }
}

/// The left edge and the width of the column an anchor stands in (law
/// L-ANCHORCOLUMN, R-29): that of the first line of its paragraph on the
/// page, in the section of the paragraph.
fn anchor_column(page: &Page, doc: &Document, paragraph_index: usize) -> (i32, i32) {
    let paragraph = &doc.paragraphs[paragraph_index];
    let frame = &doc.sections[paragraph.section];
    let line_left_tw = page
        .lines
        .iter()
        .find(|line| line.paragraph == paragraph_index)
        .map(|line| line.box_tw.x0_tw - paragraph.lines[line.line].box_left_tw);
    let column = line_left_tw
        .and_then(|left_tw| {
            (0..frame.column_count)
                .rev()
                .find(|&column| frame.column_left_tw(column) <= left_tw)
        })
        .unwrap_or(0);
    (
        frame.column_left_tw(column),
        frame.column_width_of_tw(column),
    )
}

/// Resolve vertical position from AnchorAxis (T22d).
fn resolve_vertical(axis: &docx_model::AnchorAxis, baseline_tw: i32, frame: &SectionFrame) -> i32 {
    use docx_model::{PosOrAlign, RelativeFrom};
    let origin = match axis.relative_from {
        RelativeFrom::Column | RelativeFrom::Paragraph => baseline_tw,
        // L-IMGWRAP (G3, the L5-210 golden): a page-relative V
        // offset counts from the PAGE TOP EDGE - the golden places
        // the V=page textbox pen at 210.4 (= posV 210.4), not at
        // text_top + 210.4. The former T22d reading (text_top)
        // shifted every page-anchored body image down by the whole
        // top margin; the certified corpus carries none (census
        // `TMP\g3\imgwrap\census_corpus.py`), so the law changes
        // no frozen byte.
        RelativeFrom::Page => 0,
        RelativeFrom::Margin => frame.text_top_tw,
    };
    match &axis.pos_or_align {
        PosOrAlign::Offset(off) => origin + *off,
        PosOrAlign::Align(align) => {
            // Simplified: center/bottom on page height
            let page_height = frame.text_bottom_tw - frame.text_top_tw;
            match align.as_str() {
                "center" => origin + page_height / 2,
                "bottom" => origin + page_height,
                _ => origin,
            }
        }
    }
}

/// Impaginate the composed document (I-06): pure computation, no
/// I/O, no shared state. Applies R-04 (the paragraph rhythm, the
/// section 4.1 errata boundary included), R-12 (the fit test
/// D2, the suppressed `before` at a page top D4, widows and
/// orphans D5, keepNext D6, keepLines D7, hard breaks D8 and
/// section breaks D9) and the table flow laws (I-06 amendment,
/// T17d: the block interleaving, the boundary anchors, the row
/// rhythm, the line-granular split). The content is never
/// reordered: reading the pages in order yields the input
/// sequence.
///
/// A line that fits no page of its section is placed anyway (the
/// progress rule: the paginator never stalls).
pub fn paginate(doc: &Document) -> Result<Vec<Page>, LayoutError> {
    validate(doc)?;
    let mut balance = Balance::default();
    for section in 0..doc.sections.len().saturating_sub(1) {
        if doc.sections[section].column_count > 1
            && doc.sections[section + 1].break_kind == docx_model::SectionBreakKind::Continuous
        {
            balance_columns(doc, section, &mut balance)?;
        }
    }
    match flow(doc, &balance)? {
        Flow::Pages(pages) => Ok(pages),
        Flow::SectionEnd(_) => Ok(Vec::new()),
    }
}

/// L-COLBALANCE (R-24): how deep the columns may reach on the page their
/// section ends on, and the section whose end a trial run looks for.
#[derive(Default)]
struct Balance {
    levels: Vec<Level>,
    probe: Option<usize>,
}

#[derive(Clone, Copy)]
struct Level {
    section: usize,
    page: usize,
    bottom_tw: i32,
}

impl Balance {
    fn probes(&self, section: usize) -> bool {
        self.probe == Some(section)
    }

    /// `area_bottom`, or the level of the balanced columns above it.
    fn bottom_tw(&self, section: usize, page: usize, area_bottom: i32) -> i32 {
        self.level(section, page)
            .map_or(area_bottom, |level| level.bottom_tw.min(area_bottom))
    }

    fn level(&self, section: usize, page: usize) -> Option<&Level> {
        self.levels
            .iter()
            .rev()
            .find(|level| level.section == section && level.page == page)
    }
}

/// Where the columns of a section end, in a trial run.
struct SectionEnd {
    page: usize,
    top_tw: Option<i32>,
    bottom_tw: Option<i32>,
    has_notes: bool,
}

impl SectionEnd {
    fn of(
        pages: &[Page],
        last: &Option<LastUnit>,
        column: &ColumnCursor,
        notes: &NoteState,
        doc: &Document,
    ) -> Self {
        SectionEnd {
            page: pages.len(),
            top_tw: column.top_override,
            bottom_tw: content_bottom_tw(last, doc).max(column.deepest),
            has_notes: !notes.carry.is_empty()
                || notes.joined.iter().any(|flows| !flows.is_empty()),
        }
    }
}

enum Flow {
    Pages(Vec<Page>),
    SectionEnd(SectionEnd),
}

/// L-COLBALANCE (R-24, `sonda485.py`, `sonda486.py`): the columns before a
/// continuous section are as short as their content allows on the page
/// where they end. Pages with footnotes keep the plain filling (gap).
fn balance_columns(
    doc: &Document,
    section: usize,
    balance: &mut Balance,
) -> Result<(), LayoutError> {
    balance.probe = Some(section);
    let end = flow(doc, balance)?;
    if let Flow::SectionEnd(SectionEnd {
        page,
        top_tw,
        bottom_tw: Some(bottom_tw),
        has_notes: false,
    }) = end
    {
        let mut low = top_tw.unwrap_or(doc.sections[section].text_top_tw);
        let mut high = bottom_tw;
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            balance.levels.push(Level {
                section,
                page,
                bottom_tw: middle,
            });
            let trial = flow(doc, balance)?;
            balance.levels.pop();
            let fits = matches!(trial, Flow::SectionEnd(end)
                if end.page == page && end.bottom_tw.is_some_and(|bottom| bottom <= middle));
            if fits {
                high = middle;
            } else {
                low = middle;
            }
        }
        if high < bottom_tw {
            balance.levels.push(Level {
                section,
                page,
                bottom_tw: high,
            });
        }
    }
    balance.probe = None;
    Ok(())
}

fn flow(doc: &Document, balance: &Balance) -> Result<Flow, LayoutError> {
    // The block sequence: the document's own, or the pre-T17d
    // convention - the body paragraphs in vector order (T21b: the
    // note tail never enters the fallback).
    let blocks: Vec<FlowBlock> = if doc.blocks.is_empty() {
        (0..doc.notes.start).map(FlowBlock::Paragraph).collect()
    } else {
        doc.blocks.clone()
    };
    // Paragraph index -> block index: the re-entry map of the
    // keepNext retreat (a moved block re-places from its own
    // block, at its moved line).
    let mut par_block = vec![usize::MAX; doc.paragraphs.len()];
    for (bi, block) in blocks.iter().enumerate() {
        if let FlowBlock::Paragraph(pi) = block {
            par_block[*pi] = bi;
        }
    }
    // G3 (law L-SECTMARK-COALESCE): the section of the block that
    // FOLLOWS each block, by block index - `None` past the last one.
    // A paragraph whose follower belongs to another section is the
    // host of an inline `w:sectPr` (the sectPr lives in the pPr of
    // the paragraph that ends its section); a paragraph with no
    // follower never coalesces (the w-endbody parity: the page a
    // trailing empty section opens belongs to the empty-section
    // family, not to the mark).
    let next_section: Vec<Option<usize>> = blocks
        .iter()
        .map(|block| match block {
            FlowBlock::Paragraph(pi) => doc.paragraphs[*pi].section,
            FlowBlock::Table(ti) => doc.tables[*ti].section,
        })
        .skip(1)
        .map(Some)
        .chain(std::iter::once(None))
        .collect();
    // G3 (law L-FINALSECT-EMPTY, `TMP\g3\finalsect\probes.txt`): the
    // FINAL section - the one the body-level `w:sectPr` defines -
    // can hold no block at all: the last body block is then the
    // inline host that ends the previous section. LibreOffice still
    // gives that empty final section a page of its own (the
    // r-endbody-fit probe: LO 2 pages where the pre-law engine gave
    // 1). Only the final section can be block-less - every other
    // section ends at its own host, which is a block.
    let last_section = doc.sections.len() - 1;
    let final_empty = !blocks.iter().any(|block| match block {
        FlowBlock::Paragraph(pi) => doc.paragraphs[*pi].section == last_section,
        FlowBlock::Table(ti) => doc.tables[*ti].section == last_section,
    });
    // T22i (law LN6): the parenthood map of the nested tables - a
    // table reached only through a host cell's walk parents to the
    // table whose cell blocks reference it. Validation (T22b)
    // guarantees each nested table exactly one cell reference and
    // the DFS anti-cycle check rules out loops, so the map is a
    // forest rooted at the top-level tables.
    let mut host_of: Vec<Option<usize>> = vec![None; doc.tables.len()];
    for (hi, table) in doc.tables.iter().enumerate() {
        for row in &table.rows {
            for cell in &row.cells {
                for block in &cell.blocks {
                    if let CellBlock::Table(nested) = block {
                        host_of[*nested] = Some(hi);
                    }
                }
            }
        }
    }

    let mut pages: Vec<Page> = Vec::new();
    let mut current: Vec<Placed> = Vec::new();
    // The section of the page under construction. The initial 0
    // is never observable: no line is placed before the first
    // paragraph sets its own section (and a page with no lines
    // never materializes).
    let mut current_section = 0usize;
    // N2-4 (law L-WT5): the section that OPENED the page under
    // construction - the page's header/footer owner. It follows the
    // live section on every page break and never follows a
    // mid-page continuous section change.
    let mut page_section = 0usize;
    let mut last: Option<LastUnit> = None;
    // G3 (law L-FINALSECT-EMPTY): the trailing mark-only host that
    // stays on a page WITH content counts as the final section's
    // continuation - a continuous final section never opens a page
    // behind it (the B1 probe).
    let mut trailing_mark_continued = false;
    // R-04 D5: `before` applies exactly once, at the document
    // start - never again, not even when a paragraph restarts
    // from the top of a fresh page.
    let mut at_document_start = true;
    // L-SSIM-229-TER: the page a section break opened applies the
    // first paragraph's before (LibreOffice honours it there; a
    // natural or explicit break suppresses it, R-12 D4).
    let mut section_page_top = false;
    // L-BREAKSPACE (R-40): the space its first paragraph keeps there.
    let mut section_before = 0;
    // The section mark that found no room and never places.
    let mut lost_mark: Option<LastUnit> = None;
    // T20a, law L5: the page under construction is the first
    // page of `current_section` - the clamp lifts there under
    // `title_page` (law L2). True at the start (section 0's
    // first page), set on every section change, cleared by every
    // `close_page` that materializes a page.
    let mut first_page_of_section = true;
    // T22a: the column cursor of the page under construction.
    let mut column = ColumnCursor::default();
    // T31l (law L-NOTECONT, ratifica differita): the note
    // deferrals of the page under construction - the flows that do
    // not fit the aggregated stack and continue on the NEXT page
    // (they commit only when the line that decided them places).
    // `note_carry` holds the previous page's deferrals: they ride
    // at the top of this page's first column's stack.
    // `note_joined` holds, per column, the committed joins (the
    // aggregated prefix whose stack renders there).
    let mut notes = NoteState::default();

    // N2-1 stage C (law L-W5): the topAndBottom barriers - one per
    // anchor paragraph carrying a topAndBottom image with a
    // paragraph-relative vertical axis (the measured law). The
    // natural-top map carries the anchor paragraph's natural first
    // line top for the image positioning (the pushed lines move,
    // the image does not).
    // N2-5 stage B (law L-WPS3): the WPS shapes join the same
    // machine - a topAndBottom shape is a barrier on its anchor
    // paragraph (the L5-104 law), and its own natural-top map
    // keeps the shape at the natural anchor while the text moves
    // below.
    // L-TWOREGIONS (R-45): the text clears every object of its anchor.
    let mut barriers: std::collections::HashMap<usize, Vec<Barrier>> =
        std::collections::HashMap::new();
    for (image_index, img) in doc.anchored_images.iter().enumerate() {
        if img.position.wrap == docx_model::AnchorWrap::TopAndBottom
            && let Some(v_origin) = barrier_origin(img.position.vertical.relative_from)
            && let docx_model::PosOrAlign::Offset(offset) = img.position.vertical.pos_or_align
        {
            barriers
                .entry(img.paragraph_index)
                .or_default()
                .push(Barrier {
                    image_index: Some(image_index),
                    textbox_index: None,
                    v_origin,
                    offset_tw: offset,
                    height_tw: (img.position.extent_cy / 635) as i32,
                    dist_t_tw: (img.position.dist_top.get() / 635) as i32,
                    dist_b_tw: (img.position.dist_bottom.get() / 635) as i32,
                });
        }
    }
    for (textbox_index, tb) in doc.textboxes.iter().enumerate() {
        // L-IMGWRAP: the margin and page vertical axes join the
        // barrier law (the image twin); a vertical ALIGN on the new
        // axes stays outside (the region reads top_tw).
        let v_origin = match tb.position.v_relative {
            docx_model::TextboxRelative::Text => Some(BarrierOrigin::Paragraph),
            docx_model::TextboxRelative::Margin => Some(BarrierOrigin::Margin),
            docx_model::TextboxRelative::Page => Some(BarrierOrigin::Page),
            docx_model::TextboxRelative::Line => None,
        };
        if tb.position.wrap == docx_model::AnchorWrap::TopAndBottom
            && let Some(v_origin) = v_origin
            && (tb.position.v_relative == docx_model::TextboxRelative::Text
                || tb.position.v_align.is_none())
        {
            // Half the outline stands outside the box.
            let outline_tw = tb.stroke.map_or(0, |_| (tb.stroke_width_tw + 1) / 2);
            barriers
                .entry(tb.paragraph_index)
                .or_default()
                .push(Barrier {
                    image_index: None,
                    textbox_index: Some(textbox_index),
                    v_origin,
                    offset_tw: tb.position.top_tw,
                    height_tw: tb.position.height_tw,
                    // L-BOXEFFECT, L-BOXOUTLINE (R-29).
                    dist_t_tw: widened_tw(
                        tb.position.dist_top.get(),
                        tb.position.effect_extent[1].get(),
                    )
                    .max(outline_tw),
                    dist_b_tw: widened_tw(
                        tb.position.dist_bottom.get(),
                        tb.position.effect_extent[3].get(),
                    )
                    .max(outline_tw),
                });
        }
    }
    // G3 (law L-VLINE-WRAP, lotto 25): the `v:line` half of the
    // topAndBottom barrier - the L-WPS3 textbox's twin. The region
    // is the STROKE BOX `[host_top + y - w/2, host_top + y + w/2]`
    // (the wrap distances 0 on every censused instance), the
    // vertical origin always the anchor paragraph (the parse keeps
    // every other axis outside the vocabulary); nothing of the line
    // renders, so no natural-top map entry follows the push.
    for line_barrier in &doc.vml_lines {
        // The first wrapped line of a paragraph wins (the image and
        // textbox loops' `!contains_key` guard, the entry form -
        // clippy::map_entry).
        barriers
            .entry(line_barrier.paragraph_index)
            .or_insert_with(|| {
                vec![Barrier {
                    image_index: None,
                    textbox_index: None,
                    v_origin: BarrierOrigin::Paragraph,
                    offset_tw: line_barrier.region_top_tw,
                    height_tw: line_barrier.region_height_tw,
                    dist_t_tw: 0,
                    dist_b_tw: 0,
                }]
            });
    }
    let mut active_barriers: Vec<(i32, i32)> = Vec::new();
    // L-WIDEOBJECT (R-29).
    let mut wide_regions: Vec<WideRegion> = Vec::new();
    let mut barrier_tops: std::collections::HashMap<usize, i32> = std::collections::HashMap::new();
    let mut textbox_tops: std::collections::HashMap<usize, i32> = std::collections::HashMap::new();
    // L-ANCHORLEAD (R-45): what stands between the origin of the objects
    // of a paragraph and its first line, by paragraph.
    let mut leads = vec![0; doc.paragraphs.len()];

    let mut bi = 0usize;
    // The line a re-entered paragraph block resumes from (the
    // keepNext retreat); 0 for a fresh block.
    let mut resume_line = 0usize;
    // L-KEEPTBL: the table whose titles already moved - never twice.
    let mut titles_moved: Option<usize> = None;
    // L-FLOATUP: the raised table already placed, whose lines the walk is
    // placing again below it.
    let mut raised_table: Option<usize> = None;
    // C3c (G3, law L-TFPUSH): the departing unit of a top-level
    // float - the barrier the first CONTENT paragraph after the
    // float anchors below (L2-035); the empty paragraphs keep the
    // pre-table confine (the 013749590 pin).
    let mut float_dep: Option<LastUnit> = None;
    // L-FLOATBESIDE: the page the barrier stands on - it never reaches
    // the content of a later page.
    let mut float_dep_page = 0usize;
    // L-FLOATBARRIER: the top of the float behind `float_dep`, and the
    // (top, bottom, page, column) no later line may cross.
    let mut float_top_tw: Option<i32> = None;
    let mut float_barrier: Option<(i32, i32, usize, u32)> = None;
    // L-PAGEWALL (R-21): the tables placed on the page without room beside.
    let mut page_walls: Vec<PageWall> = Vec::new();
    // L-FLOATLEAD (R-22): the last block was a floating table cut between
    // two pages, and the text goes on below its last part.
    let mut cut_float = false;
    // C3c (G3, law L-TFFLOW-TBL): the float's right edge - the
    // side lane of the following in-flow table (L4-120).
    let mut float_sides_tw: Option<(i32, i32, i32)> = None;
    while bi < blocks.len() {
        // The page-count backstop (the 6 dic 2026 incident: the
        // page-taller row loop grew a conversion to 72,7 GB of
        // pages): a pagination that never progresses must die as a
        // TYPED ERROR, never as a memory exhaustion. One hundred
        // thousand pages is beyond every document in the perimeter
        // (the incident itself measured 2100+ pages for a 7-page
        // document - the twins of that loop, whatever their shape,
        // stop here).
        if pages.len() >= MAX_PAGES {
            return Err(LayoutError::InvalidDocument(format!(
                "the document paginates beyond {MAX_PAGES} pages (a conversion may fail, never the machine)"
            )));
        }
        cut_float &= matches!(blocks[bi], FlowBlock::Paragraph(_));
        match blocks[bi] {
            FlowBlock::Paragraph(pi) => {
                let mut li = resume_line;
                resume_line = 0;
                if pages.len() != float_dep_page {
                    float_dep = None;
                }
                // G3 (law L-FINALSECT-EMPTY): per-entry state for the
                // final-section claim and the hard-break adjacency
                // (fresh on every entry, retreat re-entries included).
                let mut section_boundary_here = false;
                let mut hard_break_here = false;
                let trailing_mark_host = bi + 1 == blocks.len()
                    && final_empty
                    && doc.paragraphs[pi].lines.len() == 1
                    && doc.mark_only.contains(&pi);
                // C3c (G3, law L-TFPUSH): the first content
                // paragraph after a top-level float anchors below
                // the float's exit - the barrier replaces the
                // natural confine when it sits deeper (L2-035).
                // The empty paragraphs are never in `float_push`:
                // they keep the pre-table confine (013749590).
                let mut below_float = false;
                // L-FLOATGAP: the spacing between the two paragraphs counts,
                // a line that already falls below the float stays there.
                let natural_top_tw =
                    natural_top_tw(&last, doc, doc.paragraphs[pi].spacing_before_tw);
                if li == 0
                    && doc.float_push.contains(&pi)
                    && let Some(dep) = float_dep.take()
                    && content_bottom_tw(&Some(dep), doc) > natural_top_tw
                {
                    // L-FLOATBARRIER: the first line stays above the
                    // float when it fits there; the later ones meet
                    // the barrier.
                    let para = &doc.paragraphs[pi];
                    let above = float_top_tw.filter(|top_tw| {
                        let eff = effective_metrics(&para.line_rule, &para.lines[0]);
                        natural_top_tw.is_some_and(|line_top_tw| {
                            line_top_tw + ascent_tw(&eff) + descent_tw(&eff) <= *top_tw
                        })
                    });
                    match (above, float_exit_tw(doc, &host_of, &dep)) {
                        (Some(top_tw), Some(bottom_tw)) => {
                            float_barrier = Some((top_tw, bottom_tw, pages.len(), column.current));
                            // A table after the paragraph may still meet it.
                            float_dep = Some(dep);
                        }
                        _ => {
                            last = Some(dep);
                            below_float = true;
                        }
                    }
                }
                let mut below_table = below_float;
                let mut below_cut = std::mem::take(&mut cut_float)
                    && li == 0
                    && last.is_some()
                    && pages.len() == float_dep_page;
                let mut moved: Option<(usize, usize)> = None;
                while li < doc.paragraphs[pi].lines.len() {
                    let para = &doc.paragraphs[pi];
                    let frame = &doc.sections[para.section];

                    // Section change (R-12 D9: nextPage default).
                    if li == 0 && current_section != para.section {
                        section_boundary_here = true;
                        // N2-4 (laws L-WT1..L-WT5) + L-SECTFIRST: a
                        // section whose own break kind is
                        // `continuous` keeps the flow on the page the
                        // previous section opened AND never claims
                        // the page style (not at its start, not at
                        // the natural boundaries that follow - only
                        // an explicit break switches it). The columns
                        // restart from the current content bottom
                        // (L-WT2: the column cursor resets with the
                        // bottom as its top override - the first line
                        // anchors there through the natural R-04
                        // boundary, the two readings coincide); the
                        // page is NOT its first page (L-WT5: the
                        // opening section keeps the header/footer -
                        // the page_section state); the natural
                        // boundary with the previous unit stays. A
                        // mid-page `continuous` on an EMPTY page
                        // falls through to the next-page branch
                        // (nothing to continue: the fresh page top;
                        // the page style stays the previous one's -
                        // L-SECTFIRST, the sonda v2).
                        if balance.probes(current_section) {
                            return Ok(Flow::SectionEnd(SectionEnd::of(
                                &pages, &last, &column, &notes, doc,
                            )));
                        }
                        let continuous_bottom = if doc.sections[para.section].break_kind
                            == docx_model::SectionBreakKind::Continuous
                            && !current.is_empty()
                        {
                            below_columns(&mut last, doc, column.deepest);
                            content_bottom_tw(&last, doc)
                        } else {
                            None
                        };
                        if let Some(bottom) = continuous_bottom {
                            current_section = para.section;
                            first_page_of_section = false;
                            column = ColumnCursor {
                                current: 0,
                                start: current.len(),
                                top_override: Some(bottom),
                                deepest: None,
                            };
                        } else {
                            current_section = para.section;
                            close_page(
                                &mut pages,
                                &mut current,
                                &mut page_section,
                                doc,
                                &mut first_page_of_section,
                                &mut column,
                                &mut notes,
                            );
                            // L-SECTFIRST: the nextPage break is an
                            // EXPLICIT boundary - the next page
                            // carries the new section's style.
                            page_section = current_section;
                            first_page_of_section = true;
                            section_before = section_before_tw(
                                doc,
                                &blocks[..bi],
                                last.or(lost_mark.take()),
                                para,
                            );
                            last = None;
                            section_page_top = true;
                        }
                    }

                    // Hard break (R-12 D8): the previous line closed
                    // the page; the next one restarts at the text
                    // top, with no step and no `before`.
                    if last_closes_page(last, doc) {
                        hard_break_here = true;
                        close_page(
                            &mut pages,
                            &mut current,
                            &mut page_section,
                            doc,
                            &mut first_page_of_section,
                            &mut column,
                            &mut notes,
                        );
                        // L-SECTFIRST: the hard break is an EXPLICIT
                        // boundary - the next page carries the style
                        // of the section live at the break.
                        page_section = current_section;
                        last = None;
                    }

                    // G3 (law L-PBB): the paragraph's own
                    // `w:pageBreakBefore` opens a fresh page -
                    // direct or inherited through the style chain
                    // (the resolved flag). Inert when the page is
                    // already fresh: the document start, or a page
                    // a break just closed - the flag must not open
                    // an empty leading page.
                    let mut kept_before = 0;
                    if li == 0 && para.page_break_before && last.is_some() {
                        kept_before = kept_before_tw(doc, last, para);
                        close_page(
                            &mut pages,
                            &mut current,
                            &mut page_section,
                            doc,
                            &mut first_page_of_section,
                            &mut column,
                            &mut notes,
                        );
                        // L-SECTFIRST: the pageBreakBefore is an
                        // EXPLICIT boundary.
                        page_section = current_section;
                        last = None;
                    } else if li == 0
                        && para.begins_with_page_break
                        && last.is_none()
                        && pages.is_empty()
                        && current.is_empty()
                    {
                        // DIAG-204 (law L-DIAG-204): a leading hard break
                        // in the first paragraph of the body closes the
                        // page it opens - LibreOffice prints it blank and
                        // the content follows on the next page.
                        pages.push(Page {
                            index: pages.len(),
                            section: current_section,
                            lines: Vec::new(),
                            rules: Vec::new(),
                            fills: Vec::new(),
                            tables: Vec::new(),
                            footnotes: Vec::new(),
                            footnote_separators: Vec::new(),
                            endnotes: Vec::new(),
                            endnote_separator: None,
                            anchored_images: Vec::new(),
                            textboxes: Vec::new(),
                            freeforms: Vec::new(),
                        });
                        page_section = current_section;
                        first_page_of_section = false;
                    }

                    // G3 (law L-FINALSECT-EMPTY, rule C): a MARK-ONLY
                    // host whose line would be the FIRST of the page
                    // a HARD break just opened never claims the fresh
                    // page top - LibreOffice absorbs it and the
                    // follower lands at the page's first position
                    // (the e2j/e2k probes: QQQ at the fresh top, not
                    // below a ghost mark step). The trailing host is
                    // exempt (`next_section` is None): its fresh page
                    // belongs to the final-section claim below. A
                    // mark-only paragraph that hosts nothing keeps
                    // today's placement (the e2h probe).
                    if hard_break_here
                        && li == 0
                        && para.lines.len() == 1
                        && doc.mark_only.contains(&pi)
                        && let Some(next) = next_section[bi]
                        && next != para.section
                    {
                        break;
                    }

                    // G3 (law L-FINALSECT-EMPTY, the claim): when the
                    // TRAILING mark-only host's line opens the fresh
                    // page itself (its own retreat, or a hard break
                    // that just closed the page), that page belongs
                    // to the FINAL empty section - the break the host
                    // carries is the section boundary (the A2/E2
                    // probes: the page count keeps the w-endbody
                    // parity, only the ownership moves). A section
                    // boundary that already ran at this block (the
                    // E3 shape) keeps the page for the intermediate
                    // section: the final one opens its own behind it.
                    if li == 0 && trailing_mark_host && current.is_empty() && !section_boundary_here
                    {
                        page_section = last_section;
                        first_page_of_section = true;
                    }

                    // L-COLW stage c: the line after an explicit column break
                    // opens the next column at its top, the same cursor move
                    // as the fit retreat (a last column closes the page).
                    // A break that opens its paragraph sits on the last line of
                    // the paragraph before.
                    let after_column_break = if li > 0 {
                        para.lines[li - 1].column_break_after
                    } else {
                        matches!(last, Some(LastUnit::Para { paragraph, line, .. })
                            if paragraph + 1 == pi
                                && doc.paragraphs[paragraph].section == para.section
                                && line + 1 == doc.paragraphs[paragraph].lines.len()
                                && doc.paragraphs[paragraph].lines[line].column_break_after)
                    };
                    if after_column_break {
                        if column.current + 1 < frame.column_count {
                            let bottom = content_bottom_tw(&last, doc);
                            column.advance(current.len(), bottom);
                            last = None;
                        } else {
                            close_page(
                                &mut pages,
                                &mut current,
                                &mut page_section,
                                doc,
                                &mut first_page_of_section,
                                &mut column,
                                &mut notes,
                            );
                            page_section = current_section;
                            last = None;
                        }
                    }

                    let line = &para.lines[li];
                    // The effective parts of the line under
                    // placement (R-02 section 4.7 errata): the
                    // exact box replaces the font parts in the
                    // anchor, the fit test and the render box.
                    let eff = effective_metrics(&para.line_rule, line);

                    // The effective text area of the page under
                    // construction (T20a, law L5; the variant
                    // selection T28d).
                    let (area_top, area_bottom) =
                        effective_area(frame, first_page_of_section, page_number(&pages));
                    let area_bottom = balance.bottom_tw(para.section, pages.len(), area_bottom);

                    // Candidate baseline (R-12 D3 for a page top,
                    // R-02 within the paragraph, R-04 section 4.1
                    // errata at a boundary, the outgoing table law
                    // after a table block). N2-1 stage C: the
                    // topAndBottom barrier may move it below the
                    // region.
                    let mut opening_before = 0;
                    let mut baseline = match last {
                        None => {
                            // N2-4 (law L-WT2): a mid-page continuous
                            // section's column anchors at its content
                            // bottom instead of the area top.
                            let top = column.top_override.unwrap_or(area_top);
                            // G3 (law L-ATLEAST-ANCHOR): the page or
                            // column top anchors the line's BOX -
                            // the ink sits at the box bottom, `shift`
                            // below the natural anchor (probe P3: the
                            // page-top and document-start anchors
                            // grow linearly with N).
                            let mut baseline = top
                                + ascent_tw(&eff)
                                + at_least_shift_tw(&para.line_rule, &line.metrics);
                            // L-PBDRBOX: the top border takes its
                            // room at the top of a page too.
                            // Not under a neighbour with `w:between`
                            // (L-PBDRBETWEEN).
                            let above = bi.checked_sub(1).map(|above| blocks[above]);
                            let open = matches!(above, Some(FlowBlock::Paragraph(above))
                                if para.sides.between && doc.paragraphs[above].sides.parts_below());
                            if li == 0 && !open {
                                baseline += border_tw(para.border_top.as_ref());
                            }
                            baseline += kept_before;
                            if at_document_start || section_page_top {
                                // G3 (law L-AUTOSPACE,
                                // `TMP\g3\autospace\verbale-passo0.md`
                                // seat B): the OPENING paragraph's
                                // ACTIVE beforeAutospacing renders
                                // ZERO at the document start (not the
                                // constant, not the declared: the
                                // matrix measures +0.0 with X=160 and
                                // X=400, while the declared applies
                                // under ="0" and without the
                                // attribute - R-04 D); under the
                                // compat flag the entry renders the
                                // 100 tw flag constant instead
                                // (`compat.txt`, +5.0 measured).
                                opening_before = match para.before_autospacing {
                                    _ if section_page_top => section_before,
                                    Some(true) => {
                                        if doc.spacing_sum {
                                            AUTOSPACING_FLAG_TW
                                        } else {
                                            0
                                        }
                                    }
                                    _ => para.spacing_before_tw,
                                };
                                baseline += opening_before;
                            }
                            opening_before += kept_before;
                            baseline
                        }
                        Some(LastUnit::Para {
                            paragraph,
                            line: prev_line,
                            baseline_tw,
                        }) => {
                            let step = if li == 0 {
                                step_between(doc, (paragraph, prev_line), (pi, 0))
                            } else {
                                let walked = &doc.paragraphs[paragraph].lines[prev_line];
                                let walked_eff =
                                    effective_metrics(&doc.paragraphs[paragraph].line_rule, walked);
                                match doc.sections[para.section].grid_line_pitch_tw {
                                    Some(pitch) => {
                                        shaping::grid_line_advance_tw(&walked_eff, &eff, pitch)
                                    }
                                    None => {
                                        shaping::line_advance_tw(&walked_eff, &eff, &para.line_rule)
                                    }
                                }
                            };
                            baseline_tw + step
                        }
                        Some(LastUnit::Cell {
                            table,
                            row,
                            cell,
                            paragraph,
                            line: prev_line,
                            baseline_tw,
                            slack_tw,
                        }) => {
                            // Outgoing table boundary (I-06
                            // amendment, T17d; T22i law LN6): the
                            // departing cell line's rhythm plus the
                            // next `before` and the FULL border pile
                            // below the departing line - the
                            // departing table's border plus every
                            // ancestor's. The cell paragraph's own
                            // bottom border does not concur
                            // (declared gap). T28j law L5: the
                            // departing row's bottom margin rides
                            // along (a nested departing table's host
                            // margins are a declared lacuna - zero
                            // instances). T28p: the departing row's
                            // DECLARED box slack joins (the atLeast
                            // floor above the stack, the exact box
                            // below the lines - the measured exit
                            // reserves the full box).
                            let cell_para =
                                &doc.tables[table].rows[row].cells[cell].paragraphs[paragraph];
                            let dep_line = &cell_para.lines[prev_line];
                            let dep_eff = effective_metrics(&cell_para.line_rule, dep_line);
                            // L-TBLEXIT: the last line's spacing after stays
                            // below the table.
                            let trailing_after =
                                last.map_or(0, |last| trailing_after_tw(doc, &last));
                            // G3 (law L-EXIT-bis, errata of
                            // L-CELL-EXIT-LEAD's exit reading, the
                            // L2-060 regression): the exit keeps
                            // the departing row's TRAILING LEAD -
                            // `trunc((N - 240)/240 * S_default)` -
                            // instead of zero. The probe matrix
                            // (`probe8_faith.py`, the faithful
                            // replicas): LibreOffice anchors the
                            // paragraph after the table one LEAD
                            // below the natural boundary (the
                            // no-trHeight exit measured LO 31.05 pt
                            // vs our 29.15 pt = -38 tw at `auto
                            // 276`, the real document's -1.95 pt /
                            // 226 moved words); the zero-lead exit
                            // was the L2-047 bisection's reading of
                            // a trHeight context, where the T28p
                            // box slack already carries the lead
                            // (see the slack subtraction below -
                            // the two seats must not double count).
                            // The natural boundary term and every
                            // other exit term (before, pile,
                            // margins, slack, after) are untouched;
                            // the other rules keep their
                            // `boundary_advance_tw` reading
                            // (declared lacuna: atLeast and the
                            // percent box are unmeasured here).
                            // G3 (law L-ATLEAST-ANCHOR): the
                            // outgoing table boundary reads the
                            // stride boxes like every other
                            // boundary - the departing CELL line's
                            // box ends `extra - shift` below its
                            // ink and the arriving body line's box
                            // TOP anchors at the exit (its ink sits
                            // `shift` lower). The atLeast seat was
                            // a declared lacuna of L-EXIT-bis; the
                            // law now measures it (probe P1).
                            let mut step =
                                shaping::boundary_advance_tw(&dep_eff, &eff, &cell_para.line_rule)
                                    + at_least_shift_tw(&para.line_rule, &line.metrics)
                                    - at_least_shift_tw(&cell_para.line_rule, &dep_line.metrics);
                            if matches!(
                                cell_para.line_rule,
                                shaping::LineRule::Auto { line } if line > 240
                            ) {
                                let dbg_lead = exit_lead_tw(
                                    &cell_para.line_rule,
                                    &dep_eff,
                                    cell_para.lead_single_tw,
                                );

                                step -= departing_extra(&cell_para.line_rule, &dep_eff) - dbg_lead;
                            }
                            // L-TABLEAUTO (R-04): an automatic space holds
                            // below a table too.
                            let step = step
                                + opening_space_tw(doc, para)
                                + exit_border_pile_tw(doc, &host_of, table, row)
                                + doc.tables[table].rows[row].margin_bottom_tw
                                + slack_tw
                                + trailing_after
                                + border_tw(para.border_top.as_ref());
                            baseline_tw + step
                        }
                    };

                    // N2-1 stage C (law L-W5, `TMP\docx-new2\verbale-n2-1.md`):
                    // the topAndBottom barrier - the lines whose
                    // R-02 box intersects the region
                    // [img_top - distT, img_bottom + distB] place
                    // BELOW the region bottom, the already-placed
                    // trailing ones included (the probe S4: the
                    // heading above the anchor paragraph rides
                    // below, keeping its order). The image stays at
                    // the natural anchor (the natural-top map the
                    // assign reads). A fresh page (last == None)
                    // clears the barrier - the region never crosses
                    // a page break (declared lacuna).
                    if last.is_none() {
                        active_barriers.clear();
                        if column.current > 0 {
                            let here = wide_regions.iter().filter(|wide| {
                                wide.page == pages.len()
                                    && stands_in(frame, column.current, wide.span)
                            });
                            active_barriers.extend(here.map(|wide| wide.region));
                        }
                    } else if let Ok(at) = doc
                        .line_drops
                        .binary_search_by_key(&(pi, li), |&(para, line, _)| (para, line))
                    {
                        baseline = match (doc.line_drops[at].2, &last) {
                            (SAME_LINE, Some(LastUnit::Para { baseline_tw, .. })) => *baseline_tw,
                            (SAME_LINE, _) => baseline,
                            (drop_tw, _) => baseline + drop_tw,
                        };
                    }
                    // L-KEEPPICTURE: the seat an anchor sent to the next
                    // page could not take.
                    let mut refused_seat_tw: Option<i32> = None;
                    if li == 0 {
                        let above = bi.checked_sub(1).map(|above| blocks[above]);
                        let joined = matches!(above, Some(FlowBlock::Paragraph(above))
                            if (para.sides.between && doc.paragraphs[above].sides.parts_below())
                                || (last.is_some() && shares_box(doc, above, pi)));
                        let border = border_tw(para.border_top.as_ref());
                        leads[pi] = if joined { 0 } else { border }
                            + match last {
                                Some(LastUnit::Para { .. }) => kept_before_tw(doc, last, para),
                                Some(LastUnit::Cell { .. }) => opening_space_tw(doc, para),
                                None => opening_before,
                            };
                    }
                    let para_top = baseline - ascent_tw(&eff);
                    let anchored: &[Barrier] = match barriers.get(&pi) {
                        Some(list) if li == 0 => list,
                        _ => &[],
                    };
                    if !anchored.is_empty() {
                        active_barriers.clear();
                    }
                    for barrier in anchored {
                        // L-IMGWRAP: the region base reads the
                        // barrier's vertical origin - the anchor
                        // paragraph's top (N2-1), the text area top
                        // (margin) or the page top edge (page), the
                        // two page-absolute axes of the G3
                        // carriers.
                        let by_paragraph = barrier.v_origin == BarrierOrigin::Paragraph;
                        let object = barrier.image_index.or(barrier.textbox_index).is_some();
                        let mut region_base = match barrier.v_origin {
                            BarrierOrigin::Paragraph => para_top - leads[pi] + barrier.offset_tw,
                            BarrierOrigin::Margin => area_top + barrier.offset_tw,
                            BarrierOrigin::Page => barrier.offset_tw,
                        };
                        // L-SEATUP (R-45): an object past the page end
                        // climbs to its lowest seat, when the anchor's
                        // first line (or its bare mark) stays above it.
                        let seat_tw = area_bottom - barrier.height_tw;
                        let line_floor_tw = if doc.empty_box_hosts.contains(&pi) {
                            para_top + 1
                        } else {
                            baseline + descent_tw(&eff)
                        };
                        if by_paragraph
                            && object
                            && region_base > seat_tw
                            && seat_tw >= line_floor_tw
                        {
                            region_base = seat_tw;
                        }
                        // L-ANCHORNEXT (R-45): a picture or a shape placed by its
                        // paragraph. On a fresh page it never climbs
                        // above the text area; elsewhere, without room
                        // below, it takes the paragraph to the next page.
                        let paragraph_picture = object && by_paragraph;
                        if paragraph_picture && last.is_none() {
                            region_base = region_base.max(area_top);
                        }
                        let may_move = paragraph_picture
                            && last.is_some()
                            && current.len() > column.start
                            && barrier.height_tw <= area_bottom - area_top;
                        let mut moves = may_move && region_base > seat_tw;
                        let region_top = region_base - barrier.dist_t_tw;
                        let region_bottom = region_base + barrier.height_tw + barrier.dist_b_tw;
                        // L-WIDEOBJECT: an object beside the column of its
                        // paragraph leaves the text of that column alone.
                        let span = barrier_span(doc, barrier, frame, column.current);
                        let columns = frame.column_count;
                        if !moves && columns > 1 {
                            wide_regions.push(WideRegion {
                                page: pages.len(),
                                span,
                                region: (region_top, region_bottom),
                            });
                            if !stands_in(frame, column.current, span)
                                && (column.current + 1..columns)
                                    .any(|next| stands_in(frame, next, span))
                            {
                                continue;
                            }
                        }
                        // The retro-push: the trailing placed lines
                        // of the flow that intersect the region
                        // re-place below its bottom, in order, with
                        // their own rhythm.
                        let mut popped: Vec<PageLine> = Vec::new();
                        while !moves && let Some(Placed::Line(tail)) = current.last() {
                            let l_top = tail.box_tw.y0_tw;
                            // L-BOXPREV (R-29): an empty paragraph reaches
                            // the region with its whole space after.
                            let after_tw = if barrier.textbox_index.is_some()
                                && doc.mark_only.contains(&tail.paragraph)
                            {
                                doc.paragraphs[tail.paragraph].spacing_after_tw.max(0)
                            } else {
                                0
                            };
                            let l_bottom = l_top + tail.box_tw.height_tw + after_tw;
                            if l_top < region_bottom && l_bottom > region_top {
                                if let Some(Placed::Line(line)) = current.pop() {
                                    popped.insert(0, line);
                                }
                            } else {
                                break;
                            }
                        }
                        if !popped.is_empty() {
                            let kept = popped.clone();
                            let mut prev: Option<((usize, usize), i32)> = None;
                            for mut line in popped {
                                let line_para = &doc.paragraphs[line.paragraph];
                                let line_eff = effective_metrics(
                                    &line_para.line_rule,
                                    &line_para.lines[line.line],
                                );
                                let new_baseline = match prev {
                                    None => region_bottom + ascent_tw(&line_eff),
                                    Some((prev_pair, prev_b)) => {
                                        prev_b
                                            + step_between(
                                                doc,
                                                prev_pair,
                                                (line.paragraph, line.line),
                                            )
                                    }
                                };
                                line.baseline_tw = new_baseline;
                                line.box_tw.y0_tw = new_baseline - ascent_tw(&line_eff);
                                prev = Some(((line.paragraph, line.line), new_baseline));
                                current.push(Placed::Line(line));
                            }
                            // The anchor paragraph's first line
                            // re-anchors after the re-placed tail
                            // (the walk's `last` is rewritten when
                            // this line itself places).
                            if let Some(Placed::Line(tail)) = current.last() {
                                baseline = tail.baseline_tw
                                    + step_between(doc, (tail.paragraph, tail.line), (pi, 0));
                            }
                            // L-ANCHORNEXT: the pushed lines leave the
                            // anchor no room - they stay, it moves.
                            if may_move && baseline + descent_tw(&eff) > area_bottom {
                                moves = true;
                                current.truncate(current.len() - kept.len());
                                current.extend(kept.into_iter().map(Placed::Line));
                            }
                        }
                        // The natural-top map feeds the image/shape
                        // re-anchoring - a PARAGRAPH-origin barrier
                        // only: the margin/page axes place the
                        // object page-absolutely, the pushed lines
                        // never move it.
                        if barrier.v_origin == BarrierOrigin::Paragraph {
                            if let Some(image_index) = barrier.image_index {
                                barrier_tops.insert(image_index, region_base - barrier.offset_tw);
                            }
                            if let Some(textbox_index) = barrier.textbox_index {
                                textbox_tops.insert(textbox_index, region_base - barrier.offset_tw);
                            }
                        }
                        if moves {
                            active_barriers.clear();
                            baseline = area_bottom + 1 + ascent_tw(&eff);
                            refused_seat_tw = Some(seat_tw);
                            break;
                        }
                        active_barriers.push((region_top, region_bottom));
                    }
                    active_barriers.sort_unstable();
                    let own_region = anchored
                        .iter()
                        .any(|barrier| barrier.v_origin == BarrierOrigin::Paragraph);
                    let mut jumps = 0;
                    active_barriers.retain(|&(region_top, region_bottom)| {
                        let top = baseline - ascent_tw(&eff);
                        let bottom = baseline + descent_tw(&eff);
                        if top < region_bottom && bottom > region_top {
                            // L-BESIDEBEFORE (R-29): below the region the
                            // paragraph keeps the space before that its
                            // neighbour's space after does not cover; the
                            // region already hangs below the host's own.
                            let before_tw = match &last {
                                Some(LastUnit::Para { paragraph, .. })
                                    if li == 0 && !barriers.contains_key(&pi) =>
                                {
                                    para.spacing_before_tw
                                        - doc.paragraphs[*paragraph].spacing_after_tw.max(0)
                                }
                                // L-ANCHORLEAD: the host keeps its own.
                                _ if li == 0 && own_region => leads[pi],
                                _ => 0,
                            };
                            baseline = region_bottom + before_tw.max(0) + ascent_tw(&eff);
                            // A line inside a paragraph takes no leading
                            // there (`sonda207.py`), nor does a line
                            // pushed twice (L-TWOREGIONS).
                            jumps += 1;
                            below_float = li == 0 && jumps == 1;
                            // L-BOXHOST: the mark needs no room.
                            if region_bottom <= area_bottom && doc.empty_box_hosts.contains(&pi) {
                                let lowest = area_bottom - descent_tw(&eff);
                                if baseline >= lowest {
                                    baseline = lowest;
                                    below_float = false;
                                }
                            }
                            true
                        } else {
                            top < region_bottom
                        }
                    });

                    if let Some((top_tw, bottom_tw, page, at_column)) = float_barrier {
                        let line_top_tw = baseline - ascent_tw(&eff);
                        if page != pages.len()
                            || at_column != column.current
                            || line_top_tw >= bottom_tw
                        {
                            float_barrier = None;
                        } else if baseline + descent_tw(&eff) > top_tw {
                            let before_tw = match &last {
                                Some(LastUnit::Para { paragraph, .. }) if li == 0 => {
                                    para.spacing_before_tw
                                        - doc.paragraphs[*paragraph].spacing_after_tw.max(0)
                                }
                                _ => 0,
                            };
                            baseline = bottom_tw + before_tw.max(0) + ascent_tw(&eff);
                            float_barrier = None;
                            below_float = true;
                            below_table = true;
                        }
                    }
                    // L-PAGEWALL: from the top down, a line may meet the
                    // next wall right below the one it cleared.
                    for wall in page_walls
                        .iter()
                        .filter(|wall| wall.page == pages.len() && wall.column == column.current)
                    {
                        if baseline - ascent_tw(&eff) < wall.bottom_tw
                            && baseline + descent_tw(&eff) > wall.top_tw
                        {
                            let before_tw = match &last {
                                _ if li > 0 => 0,
                                Some(LastUnit::Para { paragraph, .. }) => {
                                    para.spacing_before_tw
                                        - doc.paragraphs[*paragraph].spacing_after_tw.max(0)
                                }
                                _ => para.spacing_before_tw,
                            };
                            baseline = wall.bottom_tw + before_tw.max(0) + ascent_tw(&eff);
                            // The later lines of a paragraph leave the lead
                            // of its spacing on the other side.
                            below_float = li == 0;
                        }
                    }
                    // L-FLOATLEAD: the first line below the float keeps its
                    // proportional spacing and ignores a minimum height;
                    // below a cut one it loses the space before.
                    let cut = std::mem::take(&mut below_cut) && last.is_some();
                    if cut {
                        baseline -= para.spacing_before_tw.max(0);
                    }
                    let under_table = std::mem::take(&mut below_table) || cut;
                    if std::mem::take(&mut below_float) || cut {
                        match para.line_rule {
                            shaping::LineRule::Auto { line } if line > 240 => {
                                let single_tw = ascent_tw(&eff) + descent_tw(&eff);
                                baseline += single_tw * (line - 240) / 240;
                            }
                            shaping::LineRule::AtLeast { .. } if under_table => {
                                baseline -=
                                    at_least_shift_tw(&para.line_rule, &para.lines[li].metrics);
                            }
                            _ => {}
                        }
                    }

                    // The fit test (R-12 D2): `baseline + descent
                    // <= bottom`, on the effective area (T20a,
                    // law L5). An empty page places the line
                    // anyway - the progress rule. T21b (lacuna
                    // 1): the notes the lines placed so far - and
                    // the candidate itself - bring pull the fit
                    // bottom up to the note-area separator.
                    // T21b fix: include refs from the current paragraph
                    // at or before the current line (fixes leg-10 late
                    // [S9] jump without breaking early-line floor).
                    // T31j (law L-NOTECOL): the floor is per COLUMN -
                    // only the references whose line sits in the
                    // current column raise it (the note area anchors
                    // to the column of the reference; a range match,
                    // because indented lines carry their own
                    // box_left_tw).
                    let fit_bottom = area_bottom;
                    let mut note_floor_tw: Option<i32> = None;
                    let mut note_blocked = false;
                    let mut tentative_defers: Vec<usize> = Vec::new();
                    let mut tentative_joins: Vec<usize> = Vec::new();
                    let mut tentative_cut = None;
                    if frame.column_count == 1 && !doc.notes.refs.is_empty() {
                        // L-NOTESPLIT (R-27): the line needs room for its
                        // notes, one line at least of the last one.
                        let mut stack = notes.joined.first().cloned().unwrap_or_default();
                        merge_cell_flows(
                            &mut stack,
                            placed_cell_note_flows(
                                doc,
                                current.iter().filter_map(|item| match item {
                                    Placed::Table(table) => Some(table),
                                    Placed::Line(_) => None,
                                }),
                                i32::MIN,
                                i32::MAX,
                            ),
                        );
                        stack.retain(|flow| !notes.deferred.contains(flow));
                        let mut part = notes.part;
                        for flow in page_footnotes(doc, &[(pi, li)]) {
                            if stack.contains(&flow) {
                                continue;
                            }
                            if part.to.is_some() || !tentative_defers.is_empty() {
                                tentative_defers.push(flow);
                                continue;
                            }
                            stack.push(flow);
                            let count = note_lines(doc, flow).len();
                            let room = (1..=count).rev().find(|&lines| {
                                part.to = (lines < count).then_some((flow, lines));
                                note_floor_flows(doc, &stack, part, area_bottom)
                                    .is_none_or(|floor| baseline + descent_tw(&eff) <= floor)
                            });
                            if room.is_some() {
                                tentative_joins.push(flow);
                                tentative_cut = part.to;
                            } else {
                                stack.pop();
                                part.to = None;
                                tentative_defers.push(flow);
                            }
                        }
                        // A page that cuts or defers a note is full.
                        note_blocked = !tentative_defers.is_empty()
                            || notes.part.to.is_some()
                            || !notes.deferred.is_empty();
                        note_floor_tw = note_floor_flows(doc, &stack, part, area_bottom);
                    } else if !doc.notes.refs.is_empty() {
                        let mut pairs: Vec<(usize, usize)> = Vec::new();
                        let col_lo = frame.column_left_tw(column.current);
                        let col_hi = col_lo + frame.column_width_tw;
                        let left_bound = column_left_bound(frame, column.current);
                        // Refs from the lines already placed in THIS
                        // column of the page.
                        for placed in &current {
                            if let Placed::Line(line) = placed {
                                if !line_in_column(line.box_tw.x0_tw, left_bound, col_hi) {
                                    continue;
                                }
                                for r in &doc.notes.refs {
                                    if r.paragraph == line.paragraph && r.line == line.line {
                                        pairs.push((r.paragraph, r.line));
                                    }
                                }
                            }
                        }
                        // Refs of the current paragraph. Single-column
                        // (T21b): the lookahead - if this is the first
                        // line (li == 0), ALL the paragraph's refs
                        // count (host paragraph law, leg-10 [S9]);
                        // otherwise the refs up to the current line
                        // (incremental within paragraph). Multi-column
                        // (T31j): only the candidate's own line counts
                        // here - the paragraph's earlier lines of THIS
                        // column are collected above, and the lines of
                        // the other columns own their own floor.
                        for r in &doc.notes.refs {
                            if r.paragraph != pi {
                                continue;
                            }
                            let counts = if frame.column_count == 1 {
                                li == 0 || r.line <= li
                            } else {
                                r.line == li
                            };
                            if counts && !pairs.contains(&(r.paragraph, r.line)) {
                                pairs.push((r.paragraph, r.line));
                            }
                        }
                        // T31l (law L-NOTECONT, ratifica differita):
                        // the floor counts only the AGGREGATED notes.
                        // The stack starts from the column's committed
                        // joins (column 0 seeds with the previous
                        // page's deferrals - the carry); each note of
                        // the pairs joins while the floor with it
                        // still admits the candidate's baseline. The
                        // first note that does not admit DEFERS to
                        // the next page - with every note after it
                        // (the stack is a prefix in reference order)
                        // - and the floor stays at the aggregated
                        // value, so the line whose reference is
                        // deferred can still place. Joins and
                        // deferrals commit only when the line places
                        // (and only for notes whose reference is
                        // placed or rides the candidate - the
                        // single-column lookahead notes raise the
                        // floor, never the render).
                        let mut flows_all = page_footnotes(doc, &pairs);
                        // L-NOTETBL: the notes the placed CELL lines
                        // of this column carry join the aggregation -
                        // the same stack the floor reads (they never
                        // commit: a cell reference's note renders on
                        // the page its line lands on, the join/defer
                        // machinery is the body lines' own).
                        merge_cell_flows(
                            &mut flows_all,
                            placed_cell_note_flows(
                                doc,
                                current.iter().filter_map(|item| match item {
                                    Placed::Table(table) => Some(table),
                                    _ => None,
                                }),
                                left_bound,
                                col_hi,
                            ),
                        );
                        let mut pairs_own: Vec<(usize, usize)> = Vec::new();
                        for placed in &current {
                            if let Placed::Line(line) = placed {
                                if !line_in_column(line.box_tw.x0_tw, left_bound, col_hi) {
                                    continue;
                                }
                                for r in &doc.notes.refs {
                                    if r.paragraph == line.paragraph && r.line == line.line {
                                        pairs_own.push((r.paragraph, r.line));
                                    }
                                }
                            }
                        }
                        for r in &doc.notes.refs {
                            if r.paragraph == pi && r.line == li {
                                pairs_own.push((r.paragraph, r.line));
                            }
                        }
                        let flows_own: Vec<usize> = page_footnotes(doc, &pairs_own);
                        while notes.joined.len() <= column.current as usize {
                            notes.joined.push(Vec::new());
                        }
                        let mut stack = notes.joined[column.current as usize].clone();
                        // The body extent the note area must not
                        // collide with: the bottom of the last line
                        // placed in THIS column (an empty column
                        // admits everything).
                        let body_bottom = current[column.start..]
                            .iter()
                            .rev()
                            .find_map(|item| match item {
                                Placed::Line(line)
                                    if line_in_column(line.box_tw.x0_tw, left_bound, col_hi) =>
                                {
                                    Some(
                                        line.baseline_tw + line.box_tw.height_tw
                                            - (line.baseline_tw - line.box_tw.y0_tw),
                                    )
                                }
                                _ => None,
                            })
                            .unwrap_or(area_top);
                        // L-NOTETBL: a placed table's fragments extend
                        // the body extent the note area must not
                        // collide with - a table carrying cell
                        // references is often the last placed content
                        // of the column (the line-only reading predates
                        // cell references entirely).
                        let body_bottom = current[column.start..]
                            .iter()
                            .filter_map(|item| match item {
                                Placed::Table(table) => Some(table),
                                _ => None,
                            })
                            .flat_map(|table| table.rows.iter())
                            .map(|row| row.top_tw + row.height_tw)
                            .fold(body_bottom, i32::max);
                        let mut blocked = false;
                        for flow in flows_all {
                            if stack.contains(&flow) {
                                continue;
                            }
                            if notes.deferred.contains(&flow) {
                                blocked = true;
                                continue;
                            }
                            let commitable = flows_own.contains(&flow);
                            if blocked {
                                if commitable {
                                    tentative_defers.push(flow);
                                }
                                continue;
                            }
                            let mut trial = stack.clone();
                            trial.push(flow);
                            // T31l (law L-NOTECONT): a note joins the
                            // page's stack while its area fits under
                            // the body placed so far - the collision
                            // test reads the body's extent, not the
                            // candidate (a note that fits never
                            // defers, however tight the line's own
                            // fit).
                            let admits = note_floor_flows(doc, &trial, notes.part, area_bottom)
                                .is_none_or(|floor| body_bottom <= floor);
                            if admits {
                                stack = trial;
                                if commitable {
                                    tentative_joins.push(flow);
                                }
                            } else {
                                blocked = true;
                                if commitable {
                                    tentative_defers.push(flow);
                                }
                            }
                        }
                        note_floor_tw = note_floor_flows(doc, &stack, notes.part, area_bottom);
                        // T31v (law L-NOTEPAIR, ratifica
                        // differita): a note whose reference rides
                        // the candidate travels WITH the line - if
                        // it defers here (cannot fit under the body
                        // placed in this column, or an earlier note
                        // in reference order already deferred on
                        // this page), the line defers too. The
                        // refinement (the 07725 p5c2 measurement):
                        // the pairing fires ONLY while the column
                        // has no committed note - the FIRST note
                        // opens the column's note area and its
                        // reference may not land on a page whose
                        // area could not open; once an area exists
                        // (a committed note or the carry seed),
                        // later notes overflow silently to the next
                        // page (T31l) and their lines place against
                        // the committed floor. Lookahead notes
                        // (single-column, refs on later lines of
                        // the paragraph) never block: they are not
                        // in flows_own.
                        let committed = !notes.joined[column.current as usize].is_empty();
                        if !committed {
                            note_blocked = flows_own.iter().any(|f| {
                                notes.deferred.contains(f) || tentative_defers.contains(f)
                            });
                        }
                        // T31w law 1 (the 07725 p5c2 surgery, ratifica
                        // differita): a MID-PARAGRAPH noting line
                        // tests only against the COMMITTED floor -
                        // its own notes never raise its own fit
                        // (the surgery: the "Proton Lumo" line stays
                        // at y665 in ctrl/nodia/nolumo while its
                        // note admits the join). MULTI-COLUMN ONLY:
                        // the single-column T21b law (the note's
                        // floor stops its own line, measured on
                        // leg-10 [S9]) keeps holding - leg-10's
                        // golden has the note on its own page and
                        // the first cut moved 353 words 54.4pt away
                        // from it. The paragraph-lead line (li == 0)
                        // keeps the admitting-stack floor (the T21b
                        // lookahead; the all-own extension is a
                        // declared follow-up).
                        if li > 0 && frame.column_count > 1 {
                            note_floor_tw = note_floor_flows(
                                doc,
                                &notes.joined[column.current as usize].clone(),
                                notes.part,
                                area_bottom,
                            );
                        }
                    }
                    // T31k stage 2a (law L-NOTEFLOOR, ratifica
                    // differita): the note-area floor tests the
                    // BASELINE - LO places a line whose bottom
                    // crosses the floor while its baseline stays
                    // under it (the real 07725 p3 evidence: the
                    // 44-twip miss was exactly one body descent,
                    // amplified by the widow rule into two moved
                    // lines). The raw area bottom keeps the R-12
                    // D2 bottom form.
                    // L-DIAG-143: the auto-multiple excess of an image
                    // line is ink-free space below the picture and
                    // does not enter the fit (the L3-073 probe: the
                    // 13.8 pt excess pushed a fitting picture to p2).
                    let fits_area = baseline
                        + if line.image_height_tw.is_some() {
                            0
                        } else {
                            descent_tw(&eff)
                        }
                        <= fit_bottom
                        && line.image_height_tw.is_none_or(|_| {
                            baseline - ascent_tw(&eff)
                                >= float_reserve_bottom(&current, column.start)
                        });
                    let fits_notes = !note_blocked
                        && note_floor_tw.is_none_or(|floor| baseline + descent_tw(&eff) <= floor);
                    // L-FIX-195 follow-up: the unconditional
                    // first-line anchor belongs to a REAL column top
                    // (a fresh page or a column break, top_override
                    // None). A mid-page continuous section's phantom
                    // column (L-WT2, top_override = content bottom)
                    // must respect the fit floor: before this guard
                    // its first line placed PAST the text-area bottom
                    // (probe: baseline 5100 with bottom 5000) once
                    // L-FIX-195 absorbed the host mark.
                    if li == 0
                        && para.lines.len() == 1
                        && doc.mark_only.contains(&pi)
                        && let Some(next) = next_section[bi]
                        && next != para.section
                        && doc.sections[next].break_kind == docx_model::SectionBreakKind::Continuous
                        && !current.is_empty()
                    {
                        // L-FIX-195: a continuous section break absorbs
                        // the host mark - LibreOffice gives it no
                        // height, the continuous flow starts where the
                        // mark would have stood.
                        break;
                    }
                    if (fits_area && fits_notes)
                        || (current.len() == column.start && column.top_override.is_none())
                    {
                        // T31w law 3 (the re-test, ratifica
                        // differita): the tentative joins commit
                        // only if they still fit under the body
                        // AFTER the candidate - a note that cannot
                        // fit under the grown body defers silently
                        // (the surgery: lumo admits the join at the
                        // y665 candidate but lands on p6 because
                        // 678.2 > floor_12). The joins are in
                        // reference order, so the commit keeps the
                        // fitting prefix.
                        let body_after = baseline + descent_tw(&eff);
                        if !tentative_joins.is_empty() && frame.column_count > 1 {
                            let mut join_base = notes.joined[column.current as usize].clone();
                            tentative_joins.retain(|&flow| {
                                join_base.push(flow);
                                let fits =
                                    note_floor_flows(doc, &join_base, notes.part, area_bottom)
                                        .is_none_or(|floor| body_after <= floor);
                                if !fits {
                                    join_base.pop();
                                    tentative_defers.push(flow);
                                }
                                fits
                            });
                        }
                        if !tentative_joins.is_empty() {
                            while notes.joined.len() <= column.current as usize {
                                notes.joined.push(Vec::new());
                            }
                            notes.joined[column.current as usize].extend(tentative_joins);
                        }
                        if tentative_cut.is_some() {
                            notes.part.to = tentative_cut;
                        }
                        if !tentative_defers.is_empty() {
                            notes.deferred.extend(tentative_defers);
                        }
                        // G3 (law L-FINALSECT-EMPTY): the trailing
                        // mark that places on a page WITH content
                        // counts as the final section's continuation
                        // (the B1 probe: a continuous final section
                        // never opens a page behind it).
                        if trailing_mark_host && !current.is_empty() {
                            trailing_mark_continued = true;
                        }
                        // L-COLTOP (R-24): the space above the first
                        // paragraph stands above every column.
                        if frame.column_count > 1
                            && column.current == 0
                            && column.start == current.len()
                            && column.top_override.is_some()
                        {
                            column.top_override = Some(
                                baseline
                                    - ascent_tw(&eff)
                                    - at_least_shift_tw(&para.line_rule, &line.metrics),
                            );
                        }
                        current.push(Placed::Line(PageLine {
                            paragraph: pi,
                            line: li,
                            baseline_tw: baseline,
                            box_tw: Box {
                                // T22a law L1: the line places in the
                                // current column. L4-160 law: a single-
                                // column line on a page opened by another
                                // section keeps that section's frame.
                                x0_tw: if frame.column_count == 1 {
                                    doc.sections[page_section].column_left_tw(column.current)
                                } else {
                                    frame.column_left_tw(column.current)
                                } + line.box_left_tw,
                                y0_tw: baseline - ascent_tw(&eff),
                                width_tw: line.box_width_tw,
                                height_tw: ascent_tw(&eff) + descent_tw(&eff),
                            },
                        }));
                        last = Some(LastUnit::Para {
                            paragraph: pi,
                            line: li,
                            baseline_tw: baseline,
                        });
                        at_document_start = false;
                        section_page_top = false;
                        li += 1;
                        continue;
                    }

                    // G3 (law L-SECTMARK-COALESCE,
                    // `TMP\g3\sectmark\step0_probes_v2.txt`): a
                    // MARK-ONLY paragraph hosting an inline sectPr
                    // whose single line does not fit the LAST column
                    // of a page with content never opens a page of
                    // its own - the section break absorbs the mark
                    // and the next section starts directly on the
                    // following page (LibreOffice renders the
                    // w-coalesce probe at 2 pages with AFTER on the
                    // next page's first line, no ghost step; the
                    // host's own spacing does not save the mark - the
                    // w-spacing probe; the real carriers L6-233 and
                    // L4-161 lose a fully blank page each). The
                    // boundaries the probes pin: a host carrying
                    // content keeps its page (w-mutz), a mark that
                    // FITS consumes its step mid-page (w-fit, the
                    // certified corpus behavior), a trailing host
                    // keeps today's page (w-endbody), and the law
                    // only fires when a follower exists, that
                    // follower opens another section, and that
                    // section's break kind is the next-page family -
                    // a `continuous` follower and the intermediate
                    // columns of a multi-column section keep today's
                    // behavior (declared lacunae, unmeasured: the
                    // step14 import quirk promoted every continuous
                    // probe to a page break).
                    if li == 0
                        && para.lines.len() == 1
                        && doc.mark_only.contains(&pi)
                        && let Some(next) = next_section[bi]
                        && next != para.section
                        && doc.sections[next].break_kind == docx_model::SectionBreakKind::Continuous
                        && !current.is_empty()
                    {
                        // L-FIX-195: a continuous section break absorbs
                        // the host mark - LibreOffice gives it no
                        // height, the continuous flow starts where the
                        // mark would have stood.
                        break;
                    }
                    if li == 0
                        && para.lines.len() == 1
                        && doc.mark_only.contains(&pi)
                        && let Some(next) = next_section[bi]
                        && next != para.section
                        && doc.sections[next].break_kind == docx_model::SectionBreakKind::NextPage
                        && column.current + 1 >= frame.column_count
                    {
                        close_page(
                            &mut pages,
                            &mut current,
                            &mut page_section,
                            doc,
                            &mut first_page_of_section,
                            &mut column,
                            &mut notes,
                        );
                        last = None;
                        // Its space after still counts for the next section.
                        lost_mark = Some(LastUnit::Para {
                            paragraph: pi,
                            line: 0,
                            baseline_tw: 0,
                        });
                        // The mark never places: `moved` stays None,
                        // the walk advances past this block and the
                        // section change owns the page break.
                        break;
                    }

                    // The line does not fit: decide what moves
                    // (R-12 D5-D7).
                    let n = para.lines.len();
                    // Lines of this paragraph already on the current
                    // column (T22a: the widow/keep decisions are
                    // per-column; a paragraph split across columns
                    // counts this column's portion only).
                    let first_on_column = current[column.start..]
                        .iter()
                        .position(|item| matches!(item, Placed::Line(l) if l.paragraph == pi))
                        .map(|position| position + column.start);
                    let k = match first_on_column {
                        Some(pos) => match &current[pos] {
                            Placed::Line(first) => li - first.line,
                            Placed::Table(_) => 0,
                        },
                        None => 0,
                    };

                    // How many lines of the paragraph stay on this
                    // page.
                    let mut keep = k;
                    // L-CHAINTOP (R-12): a keepNext paragraph is not split
                    // either, unless it opens the page.
                    let chained = para.keep_with_next
                        && frame.column_count == 1
                        && first_on_column.is_some_and(|position| position > 0);
                    if k > 0 && (para.keep_lines || chained) {
                        // D7: never split.
                        keep = 0;
                    } else if k > 0
                        && para.widow_control
                        // L-COLBALANCE: balanced columns split anywhere.
                        && balance.level(para.section, pages.len()).is_none()
                    {
                        if k == 1 {
                            // D5 orphan (and the only possible split
                            // of a 2-line paragraph, which never goes
                            // 1+1).
                            keep = 0;
                        } else if n - k == 1 {
                            // D5 widow: retreat one line; if that
                            // would leave a single line behind, move
                            // the whole paragraph.
                            keep = k - 1;
                            if keep == 1 {
                                keep = 0;
                            }
                        }
                    }

                    // Index in `current` where the moved block
                    // starts (`current.len()` when nothing placed
                    // moves: the plain geometric break).
                    let mut split = match first_on_column {
                        Some(pos) => pos + keep,
                        None => current.len(),
                    };

                    // keepNext chain (D6): when the whole paragraph
                    // moves, the keepNext paragraphs before it on
                    // this page move too - while the chain holds and
                    // the block fits a fresh page. The chain breaks
                    // at a paragraph whose last line carries a hard
                    // break (it already separates the pages), never
                    // crosses a section change, and never crosses a
                    // table (I-06 amendment, T17d: tables are
                    // keepNext barriers). ADV1 law: the chain never
                    // pulls the page's first paragraph - a retreat
                    // that would empty the page stops one step
                    // earlier (a broken keepNext beats an empty
                    // page; before the fix the loop underflowed
                    // `current[split - 1]` and panicked, the
                    // 2608.30231v1 production crash).
                    let refused = refused_seat_tw.filter(|_| k == 0).and_then(|seat_tw| {
                        cut_paragraph_start(doc, &current, column.start, seat_tw)
                    });
                    if let Some(start) = refused {
                        split = start;
                    }
                    // The block of the paragraph alone, without its chain.
                    let alone = split;
                    if keep == 0 && split > 0 {
                        while let Placed::Line(trailing) = &current[split - 1] {
                            let prev_para = &doc.paragraphs[trailing.paragraph];
                            if !prev_para.keep_with_next
                                || prev_para.section != para.section
                                || prev_para.lines.last().is_some_and(|l| l.page_break_after)
                            {
                                break;
                            }
                            let Some(prev_first) = current.iter().position(
                                |item| matches!(item, Placed::Line(l) if l.paragraph == trailing.paragraph),
                            ) else {
                                break;
                            };
                            if prev_first == 0 {
                                // ADV1: the next step would start at the
                                // page's first item. L-CHAINTOP: a chain
                                // that opens the page stays there; between
                                // columns it stops one step earlier.
                                if frame.column_count == 1 {
                                    split = alone;
                                }
                                break;
                            }
                            if prev_first == column.start && column.start > 0 {
                                // T31i (law L-KEEPCOL, the real
                                // 2608.30231v1 title page): the
                                // retreat never empties a
                                // non-first column. LibreOffice
                                // abandons the keep when the chain
                                // sits at the column top - the
                                // failing line moves on alone, the
                                // chain stays (measured: the
                                // author/abstract chain keeps the
                                // top of column 2 while the
                                // Introduction opens the next
                                // page). The whole retreat is
                                // abandoned, not trimmed one step:
                                // a chain head left alone would
                                // strand a keepNext paragraph.
                                split = current.len();
                                break;
                            }
                            if !block_fits_fresh_page(
                                doc,
                                &line_pairs(&current[prev_first..]),
                                pi,
                                li,
                                li + 1,
                                first_page_of_section && prev_first == 0,
                                // T28d: the moved block lands on the
                                // page after the current one when the
                                // current page keeps content (the
                                // column retreat keeps the same page -
                                // a parity lacuna, zero instances,
                                // hermetic choice declared).
                                fresh_page_number(&pages, prev_first),
                            ) {
                                break;
                            }
                            split = prev_first;
                        }
                    }

                    // L-KEEPPICTURE: without the heading nothing follows.
                    if refused == Some(split) {
                        split = current.len();
                    }

                    // Progress guard: a whole move that cannot fit a
                    // fresh page reverts to the geometric break
                    // (nothing placed moves) - the paginator must
                    // never stall. ADV1-C: the guard only fires for
                    // k > 0 (a paragraph with placed lines of its
                    // own in the block) and stays CONSERVATIVE - the
                    // whole remaining paragraph must fit, else the
                    // keepLines/widow honor is impossible and the
                    // geometric split applies; a k = 0 failure (the
                    // chain alone moves, the paragraph follows) never
                    // reaches this check.
                    if keep < k
                        && !(chained && split < alone)
                        && !block_fits_fresh_page(
                            doc,
                            &line_pairs(&current[split..]),
                            pi,
                            li,
                            doc.paragraphs[pi].lines.len(),
                            first_page_of_section && split == 0,
                            fresh_page_number(&pages, split),
                        )
                    {
                        split = current.len();
                    }

                    // Move the block: drop the moved lines from the
                    // current column. T22a (law L2): when the
                    // section still has a column to the right, the
                    // block restarts at the TOP OF THAT COLUMN -
                    // the retreat machinery is identical, only the
                    // destination changes (the column top
                    // re-anchors like a page top, law L4). The
                    // last column closes the page instead.
                    let moved_start = match current.get(split) {
                        Some(Placed::Line(line)) => (line.paragraph, line.line),
                        _ => (pi, li),
                    };
                    let whole = split == current.len();
                    current.truncate(split);
                    if column.current + 1 < frame.column_count {
                        let bottom = if whole {
                            content_bottom_tw(&last, doc)
                        } else {
                            None
                        };
                        column.advance(current.len(), bottom);
                        last = None;
                        moved = Some(moved_start);
                        break;
                    }
                    close_page(
                        &mut pages,
                        &mut current,
                        &mut page_section,
                        doc,
                        &mut first_page_of_section,
                        &mut column,
                        &mut notes,
                    );
                    last = None;
                    moved = Some(moved_start);
                    break;
                }
                match moved {
                    Some((mp, ml)) => {
                        bi = par_block[mp];
                        resume_line = ml;
                    }
                    None => bi += 1,
                }
            }
            FlowBlock::Table(ti) if raised_table == Some(ti) => {
                raised_table = None;
                bi += 1;
            }
            FlowBlock::Table(ti) => {
                let table = &doc.tables[ti];
                let frame = &doc.sections[table.section];

                // Section change (R-12 D9: nextPage default).
                if current_section != table.section {
                    // N2-4: the table follows the section's own
                    // break kind - a continuous section keeps the
                    // flow on the open page (L-WT1/L-WT2), a
                    // next-page one breaks (L-SECTFIRST: only the
                    // explicit boundary hands the page style over,
                    // after the close).
                    if balance.probes(current_section) {
                        return Ok(Flow::SectionEnd(SectionEnd::of(
                            &pages, &last, &column, &notes, doc,
                        )));
                    }
                    let continuous_bottom = if doc.sections[table.section].break_kind
                        == docx_model::SectionBreakKind::Continuous
                        && !current.is_empty()
                    {
                        below_columns(&mut last, doc, column.deepest);
                        content_bottom_tw(&last, doc)
                    } else {
                        None
                    };
                    if let Some(bottom) = continuous_bottom {
                        current_section = table.section;
                        first_page_of_section = false;
                        column = ColumnCursor {
                            current: 0,
                            start: current.len(),
                            top_override: Some(bottom),
                            deepest: None,
                        };
                    } else {
                        current_section = table.section;
                        close_page(
                            &mut pages,
                            &mut current,
                            &mut page_section,
                            doc,
                            &mut first_page_of_section,
                            &mut column,
                            &mut notes,
                        );
                        // L-SECTFIRST: the nextPage break is an
                        // EXPLICIT boundary.
                        page_section = current_section;
                        first_page_of_section = true;
                        last = None;
                    }
                }

                // Hard break (R-12 D8): the paragraph line before
                // the table closed the page; the table restarts at
                // the text top.
                if last_closes_page(last, doc) {
                    close_page(
                        &mut pages,
                        &mut current,
                        &mut page_section,
                        doc,
                        &mut first_page_of_section,
                        &mut column,
                        &mut notes,
                    );
                    // L-SECTFIRST: the hard break is an EXPLICIT
                    // boundary.
                    page_section = current_section;
                    last = None;
                }

                // T28x-f (laws TF1-TF3, the letter 013749590
                // probes): a TOP-LEVEL floating table renders at
                // the ordinary in-flow position plus the declared
                // `tblpX`/`tblpY` offsets, and the flow after it
                // ignores its footprint - the trailing blocks
                // anchor where they would anchor without the table
                // (the pre-table boundary, or the page top when the
                // float's own placement closed a page).
                // C3c (G3, law L-TFFLOW-TBL, the L4-120 release
                // note): an in-flow TABLE following the float
                // anchors BELOW the float's exit when its right
                // edge does not fit the side lane; the paragraphs
                // keep the beside flow.
                // L-FLOATTBL (R-21): a table that meets the float
                // slides to its right when it fits there, the gap
                // aside.
                let mut slide_tw = 0;
                if table.top_float.is_none()
                    && pages.len() == float_dep_page
                    && let Some(dep) = float_dep
                    && let Some((float_left, float_right, gap)) = float_sides_tw
                    && let own_left = frame.column_left_tw(column.current) + table.left_offset_tw
                    && let width = table.grid.iter().sum::<i32>()
                    && own_left < float_right + gap
                    && own_left + width > float_left
                    // L-FLOATGAP: as for a paragraph, the spacing counts.
                    && let natural_tw = natural_top_tw(&last, doc, 0)
                    && content_bottom_tw(&Some(dep), doc) > natural_tw
                    // It keeps its place when all of it fits above the float.
                    && !float_top_tw.zip(natural_tw).is_some_and(|(top_tw, natural_tw)| {
                        natural_tw + table_height_tw(doc, ti) <= top_tw
                    })
                {
                    let column_right = frame.column_left_tw(column.current) + frame.column_width_tw;
                    if float_right + width <= column_right {
                        slide_tw = float_right + gap - own_left;
                    } else {
                        last = Some(lowered_to_exit(doc, &host_of, dep));
                        float_dep = None;
                        float_sides_tw = None;
                    }
                }
                let top_float = table.top_float;
                let pages_before = pages.len();
                let last_before = last;
                let column_before = column.current;
                let float_top_before = float_top_tw;
                // L-PAGEWALL: the lines before the table that meet it, and
                // what they go below.
                let mut met_wall: Option<usize> = None;
                let mut wall_exit: Option<LastUnit> = None;
                let opening_before = (at_document_start, section_page_top);

                // ADV1 (errata of the T22a degradation, papers of
                // 26-27 Nov 2026): the table THREADS through the
                // section's columns like the paragraphs - a row that
                // does not fit the current column continues at the
                // top of the next one, the last column closes the
                // page. The measured law is the LibreOffice render of
                // the real papers (`lo_thread_law.py`: the TikZ cell
                // text flows from column 1 straight into column 2 on
                // the same page); the pre-ADV1 degradation pinned
                // every table to the column-1 origin and emptied the
                // right column of the page.

                // ADV1: the stint left is computed inside the row
                // loop - the threading advances the column cursor
                // mid-table.
                let mut left_tw: i32;
                let mut ri = 0usize;
                // The content bottom of the previous row placed on
                // this page (None: the table opens on this page).
                let mut e_prev: Option<i32> = None;
                // Whether the table placed any row on any page yet
                // (the `continuation` flag of a re-opened
                // fragment).
                let mut table_started = false;
                // The per-cell remaining cursors of a split row (G3,
                // law L-ROWSPLIT-CUT): one `(cell, block, line)`
                // entry per cell with a residual; the `usize::MAX`
                // first entry is the LARGE empty-slot continuation.
                let mut resume: Option<Vec<CellCursor>> = None;
                // L-ATSPLIT (probe m2bigH): the declared box left
                // to the resumed fragment of a split declared row -
                // the atLeast floor applies to the row's TOTAL
                // height, distributed over the fragments (H=6000:
                // fragments 580 + 5260). `None` on every fresh row
                // and after the completion consumes it.
                let mut resume_box: Option<i32> = None;
                // L-ONECELL (R-32): the piece to come holds only what is
                // left of the minimum height, not the after.
                let mut bare_piece = false;
                // C1 (G3, L4-081): the keep-move whole-move loop guard - the
                // retract never fires TWICE for the same pending row. A second
                // consecutive whole-move of the same row proves the retract
                // useless (the identical table geometry repeats), so the row
                // moves ALONE to the fresh page instead - the pagination
                // always progresses.
                let mut keep_move_row: Option<usize> = None;
                // L-VMERGE-PAGES (R-18): the merged cells whose region
                // the walk is crossing.
                let mut merged: Vec<MergedText> = Vec::new();
                // T28c law L5: the leading header run of a
                // top-level table repeats at the top of every
                // continuation page (nested tables never repeat -
                // verbale lacuna 6). The queue holds the rows still
                // to repeat on the open page.
                let header_run = if table.nested.is_none() {
                    header_run_len(table)
                } else {
                    0
                };
                // T28u law L-B: the RAW leading `tblHeader` run (no
                // inertness cap - the TASSI shape is all-header and
                // still keeps together) chains every header row to
                // the row after it; when the rows placed on the page
                // all sit inside the run and the table opened BELOW
                // the page top, the failing row drags them along.
                let keep_run = if table.nested.is_none() {
                    table.rows.iter().take_while(|row| row.tbl_header).count()
                } else {
                    0
                };
                // The boundary at which the table's first ORIGINAL
                // row opened on the open page (None until then): the
                // L-B move needs it strictly below the page's area
                // top, else it would place the same rows again (the
                // plain split of the T28c allhdr probe and of the
                // 14-row all-header RIEPILOGO).
                let mut open_b: Option<i32> = None;
                // L-ROWFIT-BOTTOM: the page-absolute anchor of the
                // stint's GENUINE y_page open (None on continuations)
                // - the translated-body limit below reads it.
                let mut y_page_anchor: Option<i32> = None;
                let mut header_queue: std::collections::VecDeque<usize> = Default::default();
                // Whether everything placed on the open page
                // belongs to the repeated header run: the pending
                // row must then place regardless of its fit (the
                // progress rule governs, verbale lacuna 4).
                let mut page_only_header = false;

                let mut titles: Option<(usize, usize)> = None;
                let mut chain: Option<RowChain> = None;
                // A chain moves once: longer than a page, it splits
                // on the next one.
                let mut chain_moved: Option<usize> = None;
                while ri < table.rows.len() {
                    // ADV1: the stint's left tracks the column
                    // cursor - the threading advances it mid-table,
                    // and every stint opens its own page entry.
                    // T28x-f law TF1: the float's border left adds
                    // the declared `tblpX`. G3 L-PGFLOAT: a
                    // page-anchored X drops the column base - the
                    // offset reads the PAGE EDGE (the multi-column
                    // page float is a declared approximation, the
                    // park's floats never cross a column).
                    left_tw = match top_float {
                        Some(f) if f.x_page => f.x_tw + table.left_offset_tw,
                        Some(f) => {
                            frame.column_left_tw(column.current) + table.left_offset_tw + f.x_tw
                        }
                        None => {
                            let beside = pages.len() == pages_before;
                            frame.column_left_tw(column.current)
                                + table.left_offset_tw
                                + if beside { slide_tw } else { 0 }
                        }
                    };
                    // T28c law L5: a continuation page of the table
                    // re-opens with the leading header run before
                    // the pending row; law L6 keeps every other
                    // `tblHeader` row out of the repetition. The
                    // queue fills once per page opening - a
                    // whole-moved header row re-fills it on the
                    // next page, the full run repeating anew.
                    if table_started
                        && e_prev.is_none()
                        && header_run > 0
                        && header_queue.is_empty()
                    {
                        header_queue.extend(0..header_run);
                        // ADV1: the flag reads the COLUMN (a
                        // mid-page column continuation opens empty
                        // even when the page carries column 1).
                        page_only_header = current.len() == column.start;
                    }
                    // The row this iteration places: a repeated
                    // header row (a fresh copy - identical internal
                    // geometry, never a fragment) or the walk
                    // cursor with its resume.
                    let (active, header_copy, cursor) = match header_queue.pop_front() {
                        Some(h) => (h, true, &[][..]),
                        None => (ri, false, resume.as_deref().unwrap_or(&[])),
                    };
                    if !header_copy && (ri == 0 || !table.rows[ri - 1].keep_with_next) {
                        chain = (table.rows[ri].keep_with_next
                            && resume.is_none()
                            && current.len() > column.start
                            && !page_only_header
                            && chain_moved != Some(ri)
                            && !(ri == 0 && titles_moved == Some(ti)))
                        .then(|| RowChain {
                            start: ri,
                            page: pages.len(),
                            column: column.current,
                            current: current.clone(),
                            notes: notes.clone(),
                            last,
                        });
                    }
                    // LARGE (law L-SPLIT-CONT): the `usize::MAX`
                    // cursor is the EMPTY-SLOT continuation pass -
                    // the row re-anchors, places no line and
                    // reserves its natural stack (see
                    // `place_row_lines`).
                    let slot_pass =
                        !header_copy && cursor.first().is_some_and(|c| c.cell == usize::MAX);
                    // The continuation flag of the row this
                    // iteration places (I-06): a re-opened
                    // fragment follows the same table on a
                    // previous page; a repeated header copy is row
                    // 0 placed anew.
                    let reopened = table_started && e_prev.is_none() && !header_copy;
                    // The row's top boundary and the continuation
                    // flag (I-06 amendment, T17d): a row following
                    // another on the page starts at the previous
                    // content bottom (`b_{k+1} = e_k`, one shared
                    // stroke); an opening row anchors at the
                    // incoming boundary - the page top, the
                    // departing paragraph's errata terms, or the
                    // departing table's content bottom (adjacent
                    // tables share one stroke).
                    let (b, continuation) = match e_prev {
                        Some(e) => (e, false),
                        None => {
                            let top = match last {
                                // L-COLTOP (R-24): a later column starts
                                // where its section does.
                                None => column.top_override.unwrap_or_else(|| {
                                    effective_area(
                                        frame,
                                        first_page_of_section,
                                        page_number(&pages),
                                    )
                                    .0
                                }),
                                Some(LastUnit::Para {
                                    paragraph,
                                    line,
                                    baseline_tw,
                                }) => {
                                    // Incoming paragraph boundary:
                                    // the departing line's content
                                    // bottom plus its extra, its
                                    // `after` and its bottom border
                                    // (the table itself contributes
                                    // no spacing).
                                    // G3 (law L-ENTRY-AFTER): the
                                    // `after` term is the
                                    // autospacing-RESOLVED effective
                                    // value - the paragraph-to-
                                    // paragraph boundary's own law
                                    // (L-AUTOSPACE) carried to the
                                    // table entry: an ACTIVE
                                    // `w:afterAutospacing` REPLACES
                                    // the declared value with the
                                    // HTML constant (280 tw, 100 tw
                                    // under the compat flag), flat
                                    // and X-independent (the probe
                                    // matrix B: LO 100.31 for X =
                                    // 0/100/400; the raw declared
                                    // read was the L2-049 +10 pt
                                    // constant dy). Declared
                                    // lacunae: the cell twin of the
                                    // nested-table boundary (the
                                    // cell mirror carries no
                                    // autospacing field) and the
                                    // textbox twin keep the raw
                                    // reading.
                                    let para = &doc.paragraphs[paragraph];
                                    let dep_line = &para.lines[line];
                                    let dep_eff = effective_metrics(&para.line_rule, dep_line);
                                    baseline_tw
                                        + descent_tw(&dep_eff)
                                        + departing_extra(&para.line_rule, &dep_eff)
                                        + autospacing_term_tw(
                                            doc,
                                            para.after_autospacing,
                                            para.spacing_after_tw,
                                        )
                                        .max(0)
                                        + border_tw(para.border_bottom.as_ref())
                                }
                                Some(LastUnit::Cell {
                                    table: dt,
                                    row: dr,
                                    cell: dc,
                                    paragraph: dp,
                                    line: dl,
                                    baseline_tw,
                                    slack_tw,
                                }) => {
                                    // Adjacent tables: one shared
                                    // stroke - the arrival boundary
                                    // is the departure's content
                                    // bottom (T28j law L5: the
                                    // departing row's bottom margin
                                    // included; a nested departing
                                    // table's host margins are a
                                    // declared lacuna - zero
                                    // instances).
                                    let dep_cell =
                                        &doc.tables[dt].rows[dr].cells[dc].paragraphs[dp];
                                    let dep_line = &dep_cell.lines[dl];
                                    let dep_eff = effective_metrics(&dep_cell.line_rule, dep_line);
                                    // LARGE (law L-TBLEXIT, measured
                                    // on the minimal package): the
                                    // departing cell's LAST line
                                    // carries its paragraph's
                                    // `w:spacing w:after` BELOW the
                                    // table - the exit reserves it
                                    // (the inner boundaries absorb
                                    // it equivalently, T31i-c1; the
                                    // corpus cells carry after=0 by
                                    // style, byte-immune).
                                    let trailing_after = if dl + 1 == dep_cell.lines.len() {
                                        dep_cell.spacing_after_tw.max(0)
                                    } else {
                                        0
                                    };
                                    // L-TBLADJ-SLACK: the row's box
                                    // bottom, as for a paragraph.
                                    let slack_tw = if slack_tw == 0 {
                                        0
                                    } else {
                                        slack_tw
                                            + exit_lead_tw(
                                                &dep_cell.line_rule,
                                                &dep_eff,
                                                dep_cell.lead_single_tw,
                                            )
                                    };
                                    // L-TBLADJ-PEN: the opening row brings its
                                    // own top border; a thicker one above it
                                    // keeps the rest of its room. A float
                                    // counts the whole band below.
                                    let pen_tw = if top_float.is_some() {
                                        0
                                    } else {
                                        let above = doc.tables[dt].rows[dr].cells_bottom_tw;
                                        (above - table.entry_bt_tw).max(0)
                                    };
                                    baseline_tw
                                        + descent_tw(&dep_eff)
                                        + doc.tables[dt].rows[dr].margin_bottom_tw
                                        + trailing_after
                                        + slack_tw
                                        + pen_tw
                                }
                            };
                            (top, reopened)
                        }
                    };
                    // T28u law L-B: remember the boundary of the
                    // table's genuine opening on this page (row 0,
                    // no fragment, the table's first row ever) - the
                    // header-keep move needs it strictly below the
                    // page's area top, else the move would place the
                    // same rows again (progress rule).
                    if e_prev.is_none()
                        && !header_copy
                        && ri == 0
                        && resume.is_none()
                        && !table_started
                        && open_b.is_none()
                    {
                        open_b = Some(b);
                    }
                    // T28x-f law TF2: the float's OPENING boundary
                    // shifts down by `tblpY` (every fresh open - the
                    // page top included); the rows after the first
                    // anchor at the placed content as usual. The
                    // keep-move boundary above reads the pre-shift
                    // value (a float at the page top + tblpY is NOT
                    // a below-top opening). G3 L-PGFLOAT
                    // (`vertAnchor="page"`): the offset reads the
                    // PAGE TOP - the opening boundary IS `tblpY`
                    // (page absolute), not the in-flow boundary
                    // plus the offset.
                    // G3 (law L-TBLROW-CONT, `TMP\g3\wt-tblrow\` -
                    // the diag-c10 law 5): the shift belongs to the
                    // OPENING only - a CONTINUED fragment of a split
                    // floating table anchors at the plain area top,
                    // `tblpY` never re-applies on the resumed pages.
                    // The L4-121 bisect: tbl1 carries
                    // `w:tblpPr ... w:tblpY="76"` and every
                    // continuation page sat exactly 76 tw (3.80 pt)
                    // lower in our render; the same table with the
                    // tblpPr removed matches to 0.00, the vMerge /
                    // vAlign / trHeight mutations are inert.
                    // G3 (law L-TBLROW-CONT y_page, the rowfit-bottom
                    // follow-up 1, `TMP\g3\wt-ypage\`): the guard
                    // covers EVERY anchor frame and EVERY resumed
                    // stint - the fragment AND the repeated header
                    // copy (`table_started` below; a copy always
                    // leads a resumed stint). The passo 0 probes: a
                    // page-anchored float's continuations anchor at
                    // the TEXT AREA TOP (74.45, following the margin
                    // at pgMar top 2000 -> 102.45, never the
                    // physical page top), the same for `margin`, and
                    // the header copy of a split float reads the same
                    // area top for page and text anchors alike. The
                    // pre-law comment claiming the L2-042 golden's
                    // continuations keep the page-absolute re-anchor
                    // was CONTRADICTED by the golden itself (its p2
                    // rows sit at 72.18 while our render sat at
                    // 171.23 = tblpY; `wt-tblrow\l2042_pitch.py`).
                    // G3 (law L-FLOAT-Y-ENTRY, `TMP\g3\wt-floaty\` -
                    // the ENTRY-BT lotto 22 unmasking on L4-169): a
                    // fresh text-anchored open ALSO consumes the
                    // departing row's CELLS-bottom band - the max of
                    // the row's cells' effective bottom borders (a
                    // declared side verbatim with `nil` suppressing,
                    // an absent side inheriting the boundary the row
                    // faces). The L4-169 falsification matrix: the
                    // float's first row sat exactly the band above
                    // the golden (10 tw on the document, linear on
                    // the nil/sz8 mutations, the absent declaration
                    // inheriting); the aggregate `border_bottom_tw`
                    // is NOT the quantity - its table-side seed
                    // reads 10 where LibreOffice reads 0 on the
                    // nil+nil shape. A paragraph departure carries
                    // its own bottom border in the exit already (the
                    // R-04 errata term) - only a departing table row
                    // brings the band. A resumed stint (fragment or
                    // header copy, any anchor frame) never reads the
                    // band - it anchors at the plain in-flow boundary
                    // (L-TBLROW-CONT y_page).
                    let entry_band_tw = match &last {
                        Some(LastUnit::Cell { table, row, .. }) => {
                            doc.tables[*table].rows[*row].cells_bottom_tw
                        }
                        _ => 0,
                    };
                    let b = match (top_float, e_prev) {
                        // L-TBLROW-CONT (incl. the y_page extension):
                        // `table_started` marks every resumed stint -
                        // a continued fragment or a repeated header
                        // copy (the queue only fills once the table
                        // has placed rows, so a copy never reaches
                        // this arm on the genuine opening page). The
                        // stint anchors at the plain in-flow boundary
                        // `b` whatever the anchor frame - the
                        // `tblpY` shift and its page frame belong to
                        // the genuine opening alone.
                        (Some(_), None) if table_started => b,
                        (Some(f), None) if f.y_page => f.y_tw,
                        (Some(f), None) => b + f.y_tw + entry_band_tw,
                        _ => b,
                    };
                    // L-FLOATBARRIER: measured on the text-anchored floats; a
                    // page-anchored one keeps the whole push (L4-142).
                    if let Some(f) = top_float
                        && e_prev.is_none()
                    {
                        float_top_tw = (!table_started && !f.y_page).then_some(b);
                    }
                    // G3 (law L-ROWFIT-BOTTOM): mark the stint that
                    // opened at the page-absolute anchor - its rows
                    // fit against the TRANSLATED body area (the fit
                    // override below); a reopened continuation or a
                    // repeated header copy never marks (the plain
                    // area-top stint, L-TBLROW-CONT).
                    if let Some(f) = top_float
                        && f.y_page
                        && e_prev.is_none()
                        && !reopened
                        && !header_copy
                    {
                        y_page_anchor = Some(f.y_tw);
                    }
                    // G3 (law L-TXBX-FOOTPRINT, lotto 18, verbale
                    // `TMP\g3\wt-txbxfp\verbale-passo0.md`): a table
                    // whose OPENING row would cross an active
                    // topAndBottom barrier region moves WHOLE below
                    // the region bottom - LibreOffice pushes the
                    // entire table (the T2/T3 probes: a table
                    // starting inside the region or crossing its top
                    // lands below the bottom with its natural
                    // leading, no row split, no row-by-row push).
                    // The clamp reads the row's natural box from the
                    // T28c dry run at an unlimited bottom; the
                    // deeper mid-table crossing (the T4 probe, first
                    // row above the region) is a declared lacuna -
                    // zero standalone instances in the park. The
                    // fresh-page and column-continuation openings
                    // stay out (a stale barrier never crosses a page
                    // break, the L-W5 lacuna; a floating table's
                    // opening is the T28x-f territory, unmeasured
                    // against a barrier).
                    let b = if e_prev.is_none()
                        && top_float.is_none()
                        && !table_started
                        && last.is_some()
                        && let Some(&(region_top, region_bottom)) = active_barriers.first()
                        && b < region_bottom
                        && {
                            // G3 (law L-ENTRY-BT): the clamp probe
                            // mirrors the opening anchor - the cells'
                            // effective top max, not the boundary
                            // aggregate (this branch only ever runs
                            // on a genuine opening: `!table_started`
                            // and `e_prev` none keep the fragments
                            // and the header copies out).
                            let probe_top =
                                b + table.entry_bt_tw + table.rows[active].margin_top_tw;
                            let dry = place_row_lines(
                                &doc.tables,
                                ti,
                                active,
                                left_tw,
                                probe_top,
                                i32::MAX,
                                true,
                                &[],
                            );
                            dry.content_bottom + table.rows[active].margin_bottom_tw > region_top
                        } {
                        region_bottom
                    } else {
                        b
                    };
                    // T28j law L2: the row's own top filetto (row 0
                    // reads the `top` border, a repeated header
                    // copy keeps its model row's value).
                    // G3 (law L-ENTRY-BT): the table's GENUINE
                    // opening (row 0, fresh, no fragment, no header
                    // copy) anchors on the CELLS' effective top max
                    // instead - the table-side top border alone
                    // never consumes vertical room in LibreOffice
                    // (the p1/p6 probes: only the cells push, an
                    // absent cell inheriting the side included).
                    // The reopened fragments, the resumed row-0
                    // splits and the repeated header copies keep the
                    // boundary aggregate (declared lacunae -
                    // unmeasured, zero instances in the census).
                    // G3 (law L-ENTRY-BT-BIS): a genuine INTERIOR
                    // advance (the previous row of this table
                    // placed on this page, no header copy, no
                    // resumed split) consumes the CELLS' shared-edge
                    // conflict max instead - the seed-less twin of
                    // the aggregate (the L4-169 float: declared sz2
                    // cells under an insideH sz4, LibreOffice
                    // consumes 5, the aggregate reads 10); the
                    // reopened fragments, the resumed splits and
                    // the header copies keep the aggregate (the
                    // ENTRY-BT lacunae, pinned in entry_bt_bis.rs).
                    let entry_open =
                        active == 0 && !table_started && resume.is_none() && !header_copy;
                    let interior_advance =
                        !continuation && !header_copy && resume.is_none() && !entry_open;
                    let bt = if entry_open {
                        table.entry_bt_tw
                    } else if interior_advance {
                        table.rows[active].cells_top_tw
                    } else {
                        row_bt(table, active)
                    };
                    let content_top = b + bt + table.rows[active].margin_top_tw;

                    let (_, area_bottom) =
                        effective_area(frame, first_page_of_section, page_number(&pages));
                    let area_bottom = balance.bottom_tw(table.section, pages.len(), area_bottom);
                    // T21b (lacuna 1): the notes the page's body
                    // lines bring pull the row fit bottom up to
                    // the note-area separator. T21b fix: incremental
                    // floor from refs on this page.
                    // `note_floor` answers None for an empty pair list.
                    // L-NOTETBL (the declared T21b cell lacuna
                    // closed): the cell references of the placed
                    // fragments AND of the candidate row join the
                    // floor's stack - the row's notes render on the
                    // page its lines land on (a split row's deferred
                    // lines own their own floor on the next page -
                    // declared conservative, the bottom-form
                    // table-site gap of T31l).
                    let cell_flows = {
                        let col_lo = frame.column_left_tw(column.current);
                        let col_hi = col_lo + frame.column_width_tw;
                        let left_bound = column_left_bound(frame, column.current);
                        placed_cell_note_flows(
                            doc,
                            current.iter().filter_map(|item| match item {
                                Placed::Table(table) => Some(table),
                                _ => None,
                            }),
                            left_bound,
                            col_hi,
                        )
                    };
                    // L-FLOATDEPTH (R-32), errata of L-ROWFIT-BOTTOM: a
                    // table placed on the page of an old document reaches
                    // down for a whole text area from its `tblpY`, to the
                    // page bottom at most: rows, lines and nested tables
                    // alike. A row and its bottom band stay strictly
                    // above that limit. The rest on the next page keeps
                    // the ordinary bottom, and so does a table that starts
                    // above the text.
                    let mut fit_bottom = match (top_float, y_page_anchor) {
                        (Some(f), Some(anchor)) => {
                            let body_tw = frame.text_bottom_tw - frame.text_top_tw;
                            let capped = (anchor + body_tw).min(f.page_height_tw);
                            if capped > area_bottom {
                                capped - 1
                            } else {
                                area_bottom
                            }
                        }
                        _ => area_bottom,
                    };
                    if !doc.notes.refs.is_empty() || !cell_flows.is_empty() {
                        let mut pairs: Vec<(usize, usize)> = Vec::new();
                        // T31j (law L-NOTECOL): only the current
                        // column's references raise this column's
                        // floor (a range match - indented lines carry
                        // their own box_left_tw).
                        let col_lo = frame.column_left_tw(column.current);
                        let col_hi = col_lo + frame.column_width_tw;
                        let left_bound = column_left_bound(frame, column.current);
                        for placed in &current {
                            if let Placed::Line(line) = placed {
                                if !line_in_column(line.box_tw.x0_tw, left_bound, col_hi) {
                                    continue;
                                }
                                for r in &doc.notes.refs {
                                    if r.paragraph == line.paragraph && r.line == line.line {
                                        pairs.push((r.paragraph, r.line));
                                    }
                                }
                            }
                        }
                        // T31l (law L-NOTECONT): the table row fit
                        // reads the aggregated stack (the carry of
                        // column 0 plus the placed references'
                        // flows, minus the deferred ones) - bottom
                        // form, the declared table-site gap.
                        let mut flows = page_footnotes(doc, &pairs);
                        merge_cell_flows(&mut flows, cell_flows);
                        flows.retain(|flow| !notes.deferred.contains(flow));
                        if column.current == 0 && !notes.carry.is_empty() {
                            let mut with_carry = notes.carry.clone();
                            for flow in flows {
                                if !with_carry.contains(&flow) {
                                    with_carry.push(flow);
                                }
                            }
                            flows = with_carry;
                        }
                        if let Some(floor) = note_floor_flows(doc, &flows, notes.part, area_bottom)
                        {
                            fit_bottom = fit_bottom.min(floor);
                        }
                    }
                    // T28c law L4 (L-ATSPLIT errata, G3 verbale
                    // section A): the fit test of a declared row
                    // height reads the inflated box - a row whose
                    // box does not fit moves WHOLE to the next page
                    // under the FOUR atomicity conditions only:
                    // (1) `w:cantSplit` (probe m4cantsp);
                    // (2) `w:hRule="exact"` (probe m3exact);
                    // (3) no line of the content fits the residual
                    // space (probe m6b - the progress rule, handled
                    // by the empty-fragment whole-move below);
                    // (4) ALL the content fits but the inflated box
                    // does not (probes atlfit, atl4split - the
                    // T28c reading, which was measured only on
                    // this floor case). Otherwise an atLeast row
                    // whose content OVERFLOWS the residual space
                    // splits line-granularly (probe m0ctrl/m6a:
                    // every cell places its own lines while
                    // `baseline + D <= bottom`, one line per cell
                    // is enough, the first row of a table splits
                    // too - probe m7tallfirst). A resumed fragment
                    // keeps the line-granular law (the split
                    // predates the declaration, verbale lacuna 3);
                    // a fresh page places the box regardless (the
                    // progress rule). L-EMPTYROW-H: the box's top
                    // term is the row's OWN filetto, not the
                    // boundary `bt`. G3 (law L-ENTRY-BT): the
                    // GENUINE opening's box reads the cells'
                    // effective top max (the p3 probe: the LO box
                    // bottom stayed fixed for top sz 0..32 under
                    // atLeast 500) - coherent with the entry anchor,
                    // so the vAlign centering subtraction below uses
                    // the same term. G3 (law L-ENTRY-BT-BIS, second
                    // seat): a genuine INTERIOR row's box reads the
                    // CELLS' own effective top max - the seed-less
                    // twin of the own aggregate (the L4-169 residual
                    // below the first row: the seeded own inflated
                    // every box by the side-minus-cells gap; the
                    // synprobe atLeast matrix, pitch `own + H +
                    // delta-bt`); the reopened fragments and the
                    // header copies keep the aggregate (the
                    // ENTRY-BT lacunae).
                    let box_own_bt = if entry_open {
                        table.entry_bt_tw
                    } else if interior_advance {
                        table.rows[active].cells_own_top_tw
                    } else {
                        table.rows[active].own_border_top_tw
                    };
                    let mut declared_box = if resume.is_none() || header_copy {
                        declared_box_tw(
                            &doc.tables,
                            ti,
                            active,
                            left_tw,
                            content_top,
                            bt,
                            box_own_bt,
                        )
                    } else {
                        None
                    };
                    // LARGE (laws L-SPLIT-BAND, measured with a
                    // 2-tw sweep on the LO golden): EVERY row's
                    // fit includes its own bottom band - the
                    // filetto the cells draw below the row must
                    // fit on the page too (the real p9 split is a
                    // MIDDLE row: its band is the conditional
                    // `bottom sz8` of the band rows; the last row
                    // carries the table's bottom). The corpus
                    // tables carry sz-4 bands (10 tw): the gates
                    // will tell.
                    let row_fit_bottom = if header_copy {
                        fit_bottom
                    } else {
                        fit_bottom - doc.tables[ti].rows[active].border_bottom_tw
                    };
                    // L-SPLITFLOOR (R-32): the atLeast height a split
                    // row spreads over its fragments - each one runs
                    // down to the page bottom while some is left.
                    let split_floor = match table.rows[active].tr_height {
                        Some(TrHeight {
                            val,
                            rule: HeightRule::AtLeast,
                        }) => Some(
                            box_own_bt
                                + table.rows[active].margin_top_tw
                                + val.get()
                                + table.rows[active].margin_bottom_tw,
                        ),
                        _ => None,
                    };
                    // The placement runs BEFORE the whole-move
                    // decision: its outcome decides the L-ATSPLIT
                    // conditions (all-placed vs overflowing), and
                    // `place_row_lines` is pure - a whole-moved
                    // row simply discards it.
                    let mut placement = place_row_lines(
                        &doc.tables,
                        ti,
                        active,
                        left_tw,
                        content_top,
                        // A repeated header copy places at an
                        // unlimited bottom: identical internal
                        // geometry, never a fragment (law L5).
                        // L-SPLITMARGIN (R-32): the piece a split
                        // leaves on the page ends with the bottom
                        // cell margin, so the lines leave room for it.
                        if header_copy {
                            i32::MAX
                        } else {
                            row_fit_bottom - table.rows[active].margin_bottom_tw
                        },
                        current.len() == column.start || page_only_header,
                        cursor,
                    );
                    if placement.after_falls
                        && let Some(floor) = split_floor
                    {
                        let text =
                            placement.content_bottom + table.rows[active].margin_bottom_tw - b;
                        if b + floor <= row_fit_bottom {
                            placement.trailing_split = false;
                            declared_box = Some(floor.max(text));
                        } else {
                            bare_piece = true;
                        }
                    }
                    // L-VMERGE-PAGES (R-18): the text of a merged cell
                    // never holds back its own row - what is left goes
                    // on beside the next ones.
                    let walks = !header_copy && table.nested.is_none();
                    let mut opening: Vec<MergedText> = Vec::new();
                    if walks
                        && resume.is_none()
                        && !(placement.lines.is_empty() && placement.nested.is_empty())
                    {
                        let row = &table.rows[active];
                        for (ci, cell) in row.cells.iter().enumerate() {
                            if !flows_beside(cell) {
                                continue;
                            }
                            let at = placement.remaining.iter().position(|c| c.cell == ci);
                            let rest = at.map(|at| placement.remaining.remove(at));
                            let last_line = placement.lines.iter().rfind(|l| l.cell == ci);
                            opening.push(MergedText {
                                row: active,
                                cell: ci,
                                last_row: active + cell.vmerge_rows,
                                seat: last_line.and_then(|l| merged_seat(row, l, rest.is_none())),
                                rest,
                                cut: false,
                            });
                        }
                    }
                    // The first row of the region on a new page takes
                    // the text from where the last page left it.
                    let mut beside: Vec<PageCellLine> = Vec::new();
                    let mut resumed: Vec<Option<RowPlacement>> = Vec::new();
                    if walks {
                        for text in &merged {
                            let rest = text
                                .rest
                                .as_ref()
                                .filter(|_| text.covers(active) && text.seat.is_none());
                            resumed.push(rest.map(|rest| {
                                place_row_lines(
                                    &doc.tables,
                                    ti,
                                    text.row,
                                    left_tw,
                                    content_top,
                                    row_fit_bottom - table.rows[active].margin_bottom_tw,
                                    current.len() == column.start || page_only_header,
                                    std::slice::from_ref(rest),
                                )
                            }));
                        }
                    }
                    // What the region's text asks of this row: its bottom
                    // on the page and whether it goes on after it.
                    let mut beside_bottom: Option<i32> = None;
                    let mut beside_open = false;
                    let mut region_cut = false;
                    if walks {
                        for (text, piece) in merged.iter().zip(&resumed) {
                            if !text.covers(active) {
                                continue;
                            }
                            let (seat, open) = match piece {
                                Some(piece) => (
                                    piece.lines.last().and_then(|l| {
                                        let row = &table.rows[text.row];
                                        merged_seat(row, l, piece.remaining.is_empty())
                                    }),
                                    !piece.remaining.is_empty(),
                                ),
                                None => (text.seat.clone(), text.rest.is_some()),
                            };
                            region_cut |= text.cut || open;
                            beside_open |= open;
                            if (text.cut || open) && text.last_row == active {
                                beside_bottom = beside_bottom.max(seat.map(|(_, bottom)| bottom));
                            }
                        }
                    }
                    if let Some(bottom) = beside_bottom {
                        placement.content_bottom = placement.content_bottom.max(bottom);
                    }
                    let ends_region = merged.iter().any(|text| text.last_row == active);
                    // L-ROWBORDER-FIT (R-32): a minimum height fits with
                    // the border below it; an exact one lets it hang.
                    let exact_row = table.rows[active]
                        .tr_height
                        .is_some_and(|tr| tr.rule == HeightRule::Exact);
                    let border_tw = if header_copy || exact_row {
                        0
                    } else {
                        table.rows[active].border_bottom_tw
                    };
                    let box_overflows =
                        declared_box.is_some_and(|box_h| b + box_h + border_tw > fit_bottom);
                    let overflows =
                        box_overflows || resume_box.is_some_and(|left| b + left > fit_bottom);
                    let mut only_beside = false;
                    if beside_open
                        && (ends_region || overflows)
                        && placement.remaining.is_empty()
                        && !placement.trailing_split
                    {
                        placement.remaining.push(CellCursor::at(BESIDE, 0, 0));
                        only_beside = true;
                    }
                    // L-ATSPLIT: the row is atomic under cantSplit
                    // or exact; an atLeast row whole-moves only
                    // when everything placed (condition 4) - the
                    // placement's own empty outcome is condition 3
                    // (the empty-fragment whole-move below). A
                    // cantSplit row that would split moves whole
                    // even without a declaration (the natural-box
                    // reading of the m4cantsp law).
                    // L-ROWCHAIN: a chained row is atomic as long as
                    // its chain can still move from this page.
                    let cant_split_row = table.rows[active].cant_split
                        || (table.rows[active].keep_with_next
                            && chain.as_ref().is_some_and(|c| {
                                c.page == pages.len() && c.column == column.current
                            }));
                    // L-FLOATMIN (R-32): in a floating table a row splits
                    // only when its minimum height fits.
                    let floating_minimum = top_float.is_some()
                        && !region_cut
                        && table.rows[active].tr_height.is_some_and(|tr| {
                            tr.rule == HeightRule::AtLeast && b + tr.val.get() > fit_bottom
                        });
                    let would_split = !only_beside
                        && (!placement.remaining.is_empty() || placement.trailing_split);
                    if ((box_overflows
                        && ((cant_split_row && !(only_beside && ends_region))
                            || exact_row
                            || floating_minimum
                            || (placement.remaining.is_empty() && !placement.trailing_split)))
                        || (cant_split_row && would_split))
                        && current.len() > column.start
                        && !page_only_header
                    {
                        if !header_copy
                            && let Some(chain) = chain
                                .take()
                                .filter(|c| c.page == pages.len() && c.column == column.current)
                        {
                            ri = chain.start;
                            current = chain.current;
                            notes = chain.notes;
                            last = chain.last;
                            table_started = ri > 0;
                            chain_moved = Some(ri);
                            merged.retain(|text| text.row < ri);
                        }
                        cut_merged_texts(
                            &mut merged,
                            &mut current[column.start..],
                            table,
                            ti,
                            ri,
                            b,
                        );
                        // T28u law L-B: when only the leading
                        // `tblHeader` run placed (the walk cursor
                        // still inside the run) and the table opened
                        // below the page top, the failing row drags
                        // the whole table start to the next page -
                        // the header rows never stay alone at a page
                        // bottom (REN3 TASSI). A table that opened
                        // AT the page top splits plainly: the move
                        // would place the same rows (the T28c allhdr
                        // probe, the 14-row RIEPILOGO).
                        let area_top =
                            effective_area(frame, first_page_of_section, page_number(&pages)).0;
                        let keep_move = keep_run > 0
                            && ri <= keep_run
                            && open_b.is_some_and(|b0| b0 > area_top)
                            // C1: the progress rule - never twice for
                            // the same pending row.
                            && keep_move_row != Some(ri);
                        if keep_move {
                            retract_table_rows(&mut current, ti);
                        }
                        if (keep_move || !table_started)
                            && top_float.is_none()
                            && titles_moved != Some(ti)
                            && let Some(split) =
                                titles_before_table(&current, doc, table.section, column.start)
                            && let Placed::Line(line) = &current[split]
                        {
                            titles = Some((line.paragraph, line.line));
                            titles_moved = Some(ti);
                            current.truncate(split);
                        }
                        // ADV1: the column threads before the page
                        // closes (see the degradation errata above).
                        if column.current + 1 < frame.column_count {
                            let bottom = if keep_move || titles.is_some() {
                                None
                            } else {
                                content_bottom_tw(&last, doc)
                            };
                            column.advance(current.len(), bottom);
                        } else {
                            close_page(
                                &mut pages,
                                &mut current,
                                &mut page_section,
                                doc,
                                &mut first_page_of_section,
                                &mut column,
                                &mut notes,
                            );
                        }
                        last = None;
                        if titles.is_some() {
                            break;
                        }
                        e_prev = None;
                        resume = None;
                        resume_box = None;
                        open_b = None;
                        y_page_anchor = None;
                        if keep_move {
                            let moved_row = ri;
                            merged.clear();
                            ri = 0;
                            table_started = false;
                            header_queue.clear();
                            page_only_header = false;
                            // C1: the guard state (the declared-box
                            // twin of the whole-move path).
                            keep_move_row = Some(moved_row);
                        }
                        continue;
                    }

                    // The row places: the text beside it is settled.
                    for (text, piece) in merged.iter_mut().zip(resumed) {
                        let Some(piece) = piece else { continue };
                        let row = &table.rows[text.row];
                        text.rest = piece.remaining.into_iter().next();
                        text.seat = piece
                            .lines
                            .last()
                            .and_then(|l| merged_seat(row, l, text.rest.is_none()));
                        beside.extend(piece.lines.into_iter().map(|line| PageCellLine {
                            host_row: Some(text.row),
                            ..line
                        }));
                    }
                    merged.append(&mut opening);

                    if placement.remaining.is_empty() {
                        // LARGE (law L-SPLIT-CONT): the row's
                        // lines all placed but its full box
                        // (with the cells' trailing after) did
                        // not fit - the row SPLITS. The placed
                        // lines stay as a split fragment (the
                        // geometry ends at the deepest line -
                        // the measured p10 filetto), the
                        // continuation re-opens the next page
                        // as an EMPTY slot (the `usize::MAX`
                        // resume cursor), and the row does not
                        // advance: the slot pass completes it.
                        if placement.trailing_split {
                            // L-ATSPLIT (probe m2bigH): the
                            // declared box left rides the slot
                            // continuation - a first split
                            // inherits the whole box minus this
                            // fragment, a later one consumes
                            // what it placed.
                            let natural = placement.content_bottom - b;
                            let floor = resume_box.or(split_floor);
                            let height = floor.map_or(natural, |floor| {
                                natural.max(floor.min(row_fit_bottom - b))
                            });
                            resume_box = floor.map(|floor| floor - height);
                            let fragment_bottom_tw = b + height;
                            push_row(
                                &mut current,
                                ti,
                                left_tw,
                                None,
                                PageTableRow {
                                    row: active,
                                    top_tw: b,
                                    height_tw: height,
                                    lines: [placement.lines, beside].concat(),
                                    split: true,
                                    continuation,
                                },
                            );
                            for fragment in placement.nested {
                                push_row(
                                    &mut current,
                                    fragment.table,
                                    fragment.left_tw,
                                    Some(fragment.clip_right_tw),
                                    fragment.row,
                                );
                            }
                            table_started = true;
                            page_only_header = false;
                            cut_merged_texts(
                                &mut merged,
                                &mut current[column.start..],
                                table,
                                ti,
                                ri,
                                fragment_bottom_tw,
                            );
                            // ADV1: the column threads before the
                            // page closes.
                            if column.current + 1 < frame.column_count {
                                let bottom = content_bottom_tw(&last, doc);
                                column.advance(current.len(), bottom);
                            } else {
                                close_page(
                                    &mut pages,
                                    &mut current,
                                    &mut page_section,
                                    doc,
                                    &mut first_page_of_section,
                                    &mut column,
                                    &mut notes,
                                );
                            }
                            last = None;
                            e_prev = None;
                            open_b = None;
                            y_page_anchor = None;
                            resume = Some(vec![CellCursor::at(usize::MAX, 0, 0)]);
                            continue;
                        }
                        // T28c laws L1/L3: a declared height
                        // inflates the completed row's box -
                        // the content bottom the next row
                        // anchors below (`b + own +
                        // m_top + max(stack, H) + m_bot` under
                        // atLeast (L-EMPTYROW-H: the OWN top),
                        // `b + H` under exact); the placed
                        // lines keep their natural anchors
                        // (top-anchored, law L1; overflow
                        // painted, law L3).
                        let mut floor_extended = false;
                        let content_bottom = match declared_box {
                            Some(box_h) => b + box_h,
                            // T28j law L5: the completed row's
                            // content bottom includes its bottom
                            // margin (a split fragment does not -
                            // the margin belongs to the row's
                            // end).
                            None => {
                                let natural =
                                    placement.content_bottom + table.rows[active].margin_bottom_tw;
                                // L-ATSPLIT (probe m2bigH): a
                                // resumed fragment inherits the
                                // declared floor - its
                                // completion extends to the box
                                // left when that exceeds the
                                // natural stack (the floor is
                                // empty space, never re-tested
                                // against the fit - the probe's
                                // second fragment carried
                                // 5260 tw of it). A repeated
                                // header copy NEVER consumes
                                // the pending row's box (the
                                // floor belongs to the row the
                                // walk is resuming, not to the
                                // header that repeats above
                                // it).
                                if header_copy {
                                    natural
                                } else {
                                    match resume_box {
                                        Some(left) => {
                                            resume_box = None;
                                            floor_extended = true;
                                            if std::mem::take(&mut bare_piece) {
                                                b + left
                                            } else {
                                                natural.max(b + left)
                                            }
                                        }
                                        None => natural,
                                    }
                                }
                            }
                        };
                        // T28f laws VF1/VF2: the vAlign shift
                        // reads the completed row's CONTENT box -
                        // the declared area without the filetto
                        // and the margins, the natural stack
                        // height without the bottom margin (the
                        // margins never enter the centering
                        // arithmetic, probe4). The filetto
                        // subtracted is the one the text really
                        // hangs from, not the own top of the floor
                        // (`sonda449.py`); at a genuine opening it
                        // is the entry's (law L-ENTRY-BT).
                        let centering_box = match declared_box {
                            Some(box_h) => {
                                box_h
                                    - bt
                                    - table.rows[active].margin_top_tw
                                    - table.rows[active].margin_bottom_tw
                            }
                            // The last piece of a split row keeps what is
                            // left of the declared height.
                            None if floor_extended => {
                                content_bottom - table.rows[active].margin_bottom_tw - content_top
                            }
                            None => placement.content_bottom - content_top,
                        };
                        // LARGE (law L-SPLIT-CONT): the slot's
                        // virtual lines never shift - they are
                        // not rendered (the slot draws its band
                        // and nothing else).
                        if !slot_pass {
                            apply_valign(
                                &doc.tables,
                                ti,
                                active,
                                content_top,
                                centering_box,
                                &mut placement.lines,
                            );
                        }
                        // The row (fragment) is complete. LN5:
                        // the departing unit is the deepest
                        // line, nested fragments included.
                        let dep = departing_unit(
                            &doc.tables,
                            ti,
                            active,
                            &placement.lines,
                            &placement.nested,
                            0,
                        );
                        // L-VMERGE-PAGES: the text of a cut region
                        // departs when it ends below the row.
                        let host = merged
                            .iter()
                            .filter(|text| text.cut && text.last_row == active)
                            .filter_map(|text| {
                                let line = std::slice::from_ref(&text.seat.as_ref()?.0);
                                departing_unit(&doc.tables, ti, text.row, line, &[], 0)
                            })
                            .max_by_key(|(bottom, _)| *bottom);
                        let dep = match (dep, host) {
                            (Some(dep), Some(host)) if host.0 <= dep.0 => Some(dep),
                            (dep, host) => host.or(dep),
                        };
                        // T28p: the declared-row box's slack
                        // rides along - how far the row's box
                        // bottom sits below the departing line's
                        // bottom beyond the row's bottom margin
                        // (the atLeast floor, the exact box).
                        // Zero without a declaration (the
                        // content bottom is the line bottom);
                        // L-ATSPLIT: an extended resumed
                        // fragment reads the same law (the
                        // floor left is box slack too).
                        // G3 (law L-EXIT-bis): the departing
                        // row's TRAILING LEAD is not box slack -
                        // the exit step carries it once now, so
                        // the slack subtracts it (the trHeight
                        // context's double count: the faithful
                        // L2-047 replica `f047h480` must keep
                        // its pre-law exit, -13 tw, not gain the
                        // lead twice). Only the table's LAST
                        // row carries the lead in its content
                        // bottom (the interior rows keep the
                        // full extra there).
                        let dep_lead_tw = dep
                            .as_ref()
                            .and_then(|(_, unit)| match unit {
                                LastUnit::Cell {
                                    table: dep_table,
                                    row: dep_row,
                                    cell: dep_cell,
                                    paragraph: dep_para,
                                    ..
                                } => {
                                    let t = &doc.tables[*dep_table];
                                    if *dep_row + 1 != t.rows.len() {
                                        return None;
                                    }
                                    let para =
                                        &t.rows[*dep_row].cells[*dep_cell].paragraphs[*dep_para];
                                    Some(para)
                                }
                                _ => None,
                            })
                            .map_or(0, |para| {
                                para.lines.last().map_or(0, |l| {
                                    exit_lead_tw(&para.line_rule, &l.metrics, para.lead_single_tw)
                                })
                            });
                        // The borders and the margin between the text of a
                        // nested departing row and the bottom of this one:
                        // the exit adds them.
                        let nested_bands_tw = match &dep {
                            Some((
                                _,
                                LastUnit::Cell {
                                    table: inner, row, ..
                                },
                            )) if *inner != ti => {
                                exit_border_pile_tw(doc, &host_of, *inner, *row)
                                    - table.border_bottom_tw
                                    + doc.tables[*inner].rows[*row].margin_bottom_tw
                            }
                            _ => 0,
                        };
                        // L-TBLADJ-SLACK: an exact box below the
                        // text's own height cuts it, for what
                        // follows the table too.
                        let exact_cut = table.rows[active]
                            .tr_height
                            .as_ref()
                            .is_some_and(|height| height.rule == docx_model::HeightRule::Exact)
                            && declared_box.is_some();
                        let row_slack = if exact_cut && let Some((bottom, _)) = &dep {
                            content_bottom
                                - table.rows[active].margin_bottom_tw
                                - *bottom
                                - dep_lead_tw
                        } else if declared_box.is_some() || floor_extended {
                            (content_bottom
                                .wrapping_sub(table.rows[active].margin_bottom_tw)
                                .wrapping_sub(dep.as_ref().map_or(i32::MIN, |(bottom, _)| *bottom))
                                .wrapping_sub(dep_lead_tw)
                                .wrapping_sub(nested_bands_tw))
                            .max(0)
                        } else {
                            // G3 (law L-EXIT-AUTOBOX,
                            // `TMP\g3\exitautobox\`): a NATURAL
                            // row's exit anchors at the row's
                            // content bottom too - the same floor
                            // the declared-box rows read (T28p).
                            // The sonda falsification (LO headless,
                            // dedicated profile): LibreOffice
                            // keeps the marker at the row-box
                            // bottom when the departing line is a
                            // vAlign-CENTERED small cell (T3, the
                            // shift +6.30 pt below our reading) or
                            // a tie-winning zero-lead cell (T2,
                            // the missing lead +12.60 pt); the
                            // controls (single cell, same-rule
                            // bottom - the healed vmerge section
                            // 10 portatore) agree with both
                            // readings. The slack subtracts
                            // exactly the terms the exit step
                            // re-adds - the host row's bottom
                            // margin, the departing line's PLACED
                            // bottom, its rule lead and its
                            // L-TBLEXIT after - so every
                            // no-defect row (the departing cell
                            // guiding, the vAlign shifts zero)
                            // keeps slack 0 and the measured
                            // exitbis/T17d/T28p exits stay put.
                            // L-NESTHEIGHT: a nested departing row
                            // reads it too, less the borders the
                            // exit adds below it; a floating table
                            // escapes the row.
                            dep.as_ref().map_or(0, |(bottom, unit)| match unit {
                                LastUnit::Cell {
                                    table: dep_table,
                                    row: dep_row,
                                    cell: dep_cell,
                                    paragraph: dep_para,
                                    line: dep_line,
                                    ..
                                } if doc.tables[*dep_table].floating_y_tw.is_none() => {
                                    let t = &doc.tables[*dep_table];
                                    let para =
                                        &t.rows[*dep_row].cells[*dep_cell].paragraphs[*dep_para];
                                    let l = &para.lines[*dep_line];
                                    let eff = effective_metrics(&para.line_rule, l);
                                    let lead =
                                        exit_lead_tw(&para.line_rule, &eff, para.lead_single_tw);
                                    let after = if *dep_line + 1 == para.lines.len() {
                                        para.spacing_after_tw.max(0)
                                    } else {
                                        0
                                    };
                                    (content_bottom
                                        - table.rows[active].margin_bottom_tw
                                        - *bottom
                                        - lead
                                        - after
                                        - nested_bands_tw)
                                        .max(0)
                                }
                                _ => 0,
                            })
                        };
                        let dep = dep.map(|(bottom, mut unit)| {
                            if let LastUnit::Cell { slack_tw, .. } = &mut unit {
                                *slack_tw = row_slack;
                            }
                            (bottom, unit)
                        });
                        let RowPlacement { lines, nested, .. } = placement;
                        let height = content_bottom - b;
                        // LARGE (law L-SPLIT-CONT): the slot
                        // pass places no line but ALWAYS
                        // materializes - the empty continuation
                        // band renders (the measured shaded
                        // slot); its lines are the virtual
                        // chain, dropped here.
                        let mut lines = if slot_pass { Vec::new() } else { lines };
                        lines.append(&mut beside);
                        // An all-continue row places no line and
                        // never materializes a page: it is
                        // recorded only when the page already
                        // carries content (L5: the merged region
                        // belongs to its restart row). T22b: a
                        // row that placed a nested table
                        // materializes even without its own
                        // line.
                        if !lines.is_empty()
                            || !nested.is_empty()
                            || !current.is_empty()
                            || slot_pass
                        {
                            push_row(
                                &mut current,
                                ti,
                                left_tw,
                                None,
                                PageTableRow {
                                    row: active,
                                    top_tw: b,
                                    height_tw: height,
                                    lines,
                                    split: false,
                                    continuation,
                                },
                            );
                            // T22b: the host row first, then the
                            // nested fragments in placement
                            // order - the page tables order
                            // [host, nested].
                            for fragment in nested {
                                push_row(
                                    &mut current,
                                    fragment.table,
                                    fragment.left_tw,
                                    Some(fragment.clip_right_tw),
                                    fragment.row,
                                );
                            }
                        }
                        if let Some((_, unit)) = dep {
                            last = Some(unit);
                            table_started = true;
                            at_document_start = false;
                            section_page_top = false;
                        }
                        e_prev = Some(content_bottom);
                        // C1 (G3, L4-081): a HEADER COPY never
                        // clears the pending row's resume - the
                        // continuation cursor of the row the walk
                        // is waiting for (the split's `remaining`)
                        // belongs to IT, not to the repeated
                        // header. Clearing it here restarted a
                        // page-taller row from its top on every
                        // continuation page: the infinite
                        // header+split cycle (the measure: 2100+
                        // pages for a 7-page document, the 7.8 GB
                        // allocation on the L4-101 twin).
                        if !header_copy {
                            resume = None;
                            // C1: a placed row clears the
                            // keep-move guard too.
                            keep_move_row = None;
                        }
                        // T28c: a repeated header copy never
                        // advances the walk cursor, and the
                        // page stops being header-only once the
                        // pending row places.
                        if !header_copy {
                            page_only_header = false;
                            ri += 1;
                            merged.retain(|text| text.covers(ri));
                        }
                    } else {
                        if placement.lines.is_empty()
                            && placement.nested.is_empty()
                            && beside.is_empty()
                        {
                            // Whole-row move (L4): no line of the
                            // row placed and the page has content
                            // (the progress rule would have
                            // placed the first line otherwise);
                            // the row re-opens on the next page.
                            if !header_copy
                                && let Some(chain) = chain
                                    .take()
                                    .filter(|c| c.page == pages.len() && c.column == column.current)
                            {
                                ri = chain.start;
                                current = chain.current;
                                notes = chain.notes;
                                last = chain.last;
                                table_started = ri > 0;
                                chain_moved = Some(ri);
                                merged.retain(|text| text.row < ri);
                            }
                            cut_merged_texts(
                                &mut merged,
                                &mut current[column.start..],
                                table,
                                ti,
                                ri,
                                b,
                            );
                            // T28u law L-B: the header-keep move
                            // (see the declared-box branch).
                            let area_top =
                                effective_area(frame, first_page_of_section, page_number(&pages)).0;
                            let keep_move = keep_run > 0
                                    && ri <= keep_run
                                    && open_b.is_some_and(|b0| b0 > area_top)
                                    // C1: the progress rule - never
                                    // twice for the same pending row.
                                    && keep_move_row != Some(ri);
                            if keep_move {
                                retract_table_rows(&mut current, ti);
                            }
                            if (keep_move || !table_started)
                                && top_float.is_none()
                                && titles_moved != Some(ti)
                                && let Some(split) =
                                    titles_before_table(&current, doc, table.section, column.start)
                                && let Placed::Line(line) = &current[split]
                            {
                                titles = Some((line.paragraph, line.line));
                                titles_moved = Some(ti);
                                current.truncate(split);
                            }
                            // ADV1: the column threads before the
                            // page closes.
                            if column.current + 1 < frame.column_count {
                                let bottom = if keep_move || titles.is_some() {
                                    None
                                } else {
                                    content_bottom_tw(&last, doc)
                                };
                                column.advance(current.len(), bottom);
                            } else {
                                close_page(
                                    &mut pages,
                                    &mut current,
                                    &mut page_section,
                                    doc,
                                    &mut first_page_of_section,
                                    &mut column,
                                    &mut notes,
                                );
                            }
                            last = None;
                            if titles.is_some() {
                                break;
                            }
                            e_prev = None;
                            resume = None;
                            resume_box = None;
                            open_b = None;
                            y_page_anchor = None;
                            if keep_move {
                                let moved_row = ri;
                                merged.clear();
                                ri = 0;
                                table_started = false;
                                header_queue.clear();
                                page_only_header = false;
                                // C1: the guard state - this row
                                // has now been whole-moved WITH a
                                // retract; a second consecutive
                                // whole-move of the same row will
                                // not retract again.
                                keep_move_row = Some(moved_row);
                            }
                            // `ri` unchanged (no keep move): the
                            // row restarts from its top at the
                            // page-top anchor.
                        } else {
                            // Line-granular split (L4): the
                            // placed lines stay as a split
                            // fragment, the rest re-anchors on
                            // the next page as a continuation.
                            // T22b: the nested fragments placed
                            // before the deferral survive into
                            // the split fragment (the failing
                            // table's rows were discarded
                            // inside `place_row_lines`).
                            // L-ATSPLIT: this is the declared
                            // row's law too - an atLeast row
                            // whose content overflows the
                            // residual space splits here
                            // (probes m0ctrl/m6a), the box
                            // left riding the continuation.
                            // G3 (law L-VALIGN-SPLITFRAG,
                            // `TMP\g3\hdranchor-bis\`): the
                            // fragment's vAlign cells whose
                            // stack COMPLETES here shift against
                            // the fragment's own content box -
                            // the placed stack, EXTENDED to the
                            // raw atLeast value clamped at the
                            // fit bottom (the step20-22 LO
                            // sweep: the real L4-145 Minke row
                            // measures the max() floor - trHeight
                            // 301 under a 440-tw fragment keeps
                            // the fragment box; atl20000/30000
                            // clamp at the page bottom;
                            // 13900/13920/13950 land at exactly
                            // min(H, room)). The whole-row-box
                            // reading is refuted (+11 vs the
                            // measured +5.5); the old VF4
                            // "never shift" convention was the
                            // never-measured lacuna this law
                            // re-pins. The raw `val` (not the
                            // dry-stack max of `declared_box`)
                            // is the measured term; `exact`
                            // keeps the natural fragment (the
                            // unmeasured corner, declared
                            // lacuna); the continuation already
                            // centers through the completion
                            // branch (cont65, both engines).
                            let frag_box = placement.content_bottom - content_top;
                            let frag_box = match table.rows[active].tr_height {
                                Some(TrHeight {
                                    val,
                                    rule: HeightRule::AtLeast,
                                }) => {
                                    let room = row_fit_bottom - content_top;
                                    // The floor starts from the own top, the
                                    // text from its border (`sonda452.py`).
                                    let floor = val.get() + box_own_bt - bt;
                                    frag_box.max(floor.min(room))
                                }
                                _ => frag_box,
                            };
                            apply_valign(
                                &doc.tables,
                                ti,
                                active,
                                content_top,
                                frag_box,
                                &mut placement.lines,
                            );
                            let natural =
                                placement.content_bottom + table.rows[active].margin_bottom_tw - b;
                            let floor = resume_box.or(split_floor);
                            let height = floor.map_or(natural, |floor| {
                                natural.max(floor.min(row_fit_bottom - b))
                            });
                            resume_box = floor.map(|floor| floor - height);
                            // L-VMERGE-PAGES: the row the region grew
                            // closes under the merged text.
                            let height = if only_beside && ends_region {
                                natural
                            } else {
                                height
                            };
                            let fragment_bottom_tw = b + height;
                            push_row(
                                &mut current,
                                ti,
                                left_tw,
                                None,
                                PageTableRow {
                                    row: active,
                                    top_tw: b,
                                    height_tw: height,
                                    lines: [placement.lines, beside].concat(),
                                    split: true,
                                    continuation,
                                },
                            );
                            for fragment in placement.nested {
                                push_row(
                                    &mut current,
                                    fragment.table,
                                    fragment.left_tw,
                                    Some(fragment.clip_right_tw),
                                    fragment.row,
                                );
                            }
                            table_started = true;
                            page_only_header = false;
                            cut_merged_texts(
                                &mut merged,
                                &mut current[column.start..],
                                table,
                                ti,
                                ri,
                                fragment_bottom_tw,
                            );
                            // ADV1: the column threads before the
                            // page closes.
                            if column.current + 1 < frame.column_count {
                                let bottom = content_bottom_tw(&last, doc);
                                column.advance(current.len(), bottom);
                            } else {
                                close_page(
                                    &mut pages,
                                    &mut current,
                                    &mut page_section,
                                    doc,
                                    &mut first_page_of_section,
                                    &mut column,
                                    &mut notes,
                                );
                            }
                            last = None;
                            e_prev = None;
                            open_b = None;
                            y_page_anchor = None;
                            resume = Some(placement.remaining);
                        }
                    }
                    // T28x-f law TF3 + C3c (G3, law L-TFPUSH): the
                    // float reserves no flow space for the EMPTY
                    // paragraphs - they continue at the pre-table
                    // boundary (the letter: the five empty marks
                    // flow under the overlay). The FIRST paragraph
                    // WITH CONTENT anchors BELOW the float's exit
                    // instead (L2-035: the legend never climbs over
                    // the table) - the walker keeps the float's
                    // departing unit as the barrier.
                    // G3 (law L-TFPUSH spill, the m64 diagnosis,
                    // `TMP\g3\m64-diag\verbale.md` - the L2-042
                    // measure-64 regression): when the float SPILLS
                    // onto the next page, the resumed stint owns the
                    // top of that page - the flow after the table
                    // resumes BELOW the stint's footprint, the EMPTY
                    // paragraphs included (the markempty probe: the
                    // empty mark renders at 115.2, the caption chains
                    // at 136.3 = last_row_box_bottom + 44.4 pt,
                    // linear on the del1row/addrow/trh400 mutations).
                    // The pre-law spill arm cleared BOTH `float_dep`
                    // and `last`, so the trailing flow kept the
                    // page-top anchor and overlapped the rows the
                    // L-TBLROW-CONT y_page law had moved to the area
                    // top (the L2-042 "missing V" - a pure
                    // text-channel artifact of the overlap). The
                    // departing barrier survives the spill: the walk
                    // always ends with the table's last row on the
                    // current page (close_page fires on a row's fit
                    // failure only), so `last` is the resumed
                    // stint's own departing unit. The "page top when
                    // the float closed a page" reading of the letter
                    // is the NON-spill arm's alone (the 013749590
                    // overlay flow, pinned in tfpush_spill.rs).
                    if top_float.is_some() {
                        // L-PAGINE-DRIFT: a page-anchored float that
                        // does not spill does not own the flow after
                        // it (golden L6-242) - no departing barrier.
                        let page_anchored_no_spill = top_float
                            .is_some_and(|f| f.y_page && !f.x_page)
                            && pages.len() == pages_before;
                        // L-FLOATCLEAR (R-21): outside the column the table
                        // is no barrier, the one of an earlier float stays.
                        let sides_tw = top_float.map(|f| {
                            let left = if f.x_page {
                                f.x_tw + table.left_offset_tw
                            } else {
                                frame.column_left_tw(column.current) + table.left_offset_tw + f.x_tw
                            };
                            (left, left + table.grid.iter().sum::<i32>())
                        });
                        let column_left = frame.column_left_tw(column.current);
                        let outside = pages.len() == pages_before
                            && sides_tw.is_some_and(|(left, right)| {
                                left >= column_left + frame.column_width_tw || right <= column_left
                            });
                        let wall = top_float
                            .filter(|float| {
                                float.y_page
                                    && !outside
                                    && pages.len() == pages_before
                                    && column.current == column_before
                                    && sides_tw.is_some_and(|(left, right)| {
                                        let room = (left - column_left)
                                            .max(column_left + frame.column_width_tw - right);
                                        room < WALL_LANE_TW
                                    })
                            })
                            .zip(last.as_ref())
                            .and_then(|(float, last)| {
                                Some(PageWall {
                                    table: ti,
                                    top_tw: float.y_tw,
                                    bottom_tw: float_exit_tw(doc, &host_of, last)?
                                        + float.bottom_gap_tw,
                                    page: pages.len(),
                                    column: column.current,
                                })
                            });
                        if let Some(wall) = wall {
                            met_wall =
                                lines_under_float(&current, doc, ti, wall.top_tw, column.start)
                                    .filter(|&split| match &current[split] {
                                        Placed::Line(line) => line.box_tw.y0_tw < wall.bottom_tw,
                                        Placed::Table(_) => false,
                                    });
                            wall_exit = met_wall.and_then(|split| {
                                match split.checked_sub(1).map(|above| &current[above]) {
                                    Some(Placed::Line(line)) if split > column.start => {
                                        Some(LastUnit::Para {
                                            paragraph: line.paragraph,
                                            line: line.line,
                                            baseline_tw: line.baseline_tw,
                                        })
                                    }
                                    _ => last,
                                }
                            });
                            page_walls.retain(|other| other.table != ti);
                            page_walls.push(wall);
                            page_walls.sort_by_key(|wall| wall.top_tw);
                            // The text behind it still opens the page.
                            if last_before.is_none() {
                                (at_document_start, section_page_top) = opening_before;
                            }
                        }
                        if outside {
                            float_top_tw = float_top_before;
                        } else if !page_anchored_no_spill && wall.is_none() {
                            // L-FLOATEXIT: `w:bottomFromText` lowers it all.
                            if let Some(float) = top_float
                                && let Some(LastUnit::Cell { baseline_tw, .. }) = &mut last
                            {
                                *baseline_tw += float.bottom_gap_tw;
                            }
                            // L-FLOATROW (R-21): of the floats side by side
                            // the deepest one holds the text.
                            let deeper = float_dep.filter(|above| {
                                float_dep_page == pages.len()
                                    && pages.len() == pages_before
                                    && float_exit_tw(doc, &host_of, above)
                                        > last
                                            .as_ref()
                                            .and_then(|own| float_exit_tw(doc, &host_of, own))
                            });
                            float_dep = deeper.or(last);
                            float_dep_page = pages.len();
                        }
                        last = if pages.len() > pages_before {
                            // L-FLOATCONT (R-21): with room beside the rest
                            // of the table the text starts at the page top.
                            let beside = top_float.is_some_and(|f| !f.y_page)
                                && float_leaves_room(table, frame);
                            cut_float = !beside;
                            last.filter(|_| !beside)
                        } else {
                            last_before
                        };
                        // C3c (L-TFFLOW-TBL): the float's left edge
                        // and the start of the lane on its right
                        // place the next in-flow table (the opening column's geometry -
                        // declared approximation, the floats of the
                        // park never cross a column; G3 L-PGFLOAT:
                        // a page-anchored X reads the page edge
                        // here too).
                        if !outside {
                            float_sides_tw = sides_tw.and_then(|(left, right)| {
                                Some((left, right, top_float?.table_gap_tw?))
                            });
                        }
                    }
                }
                // L-FLOATUP (R-22): the lines a raised table meets go below it.
                if let Some(split) = float_top_tw
                    .filter(|_| {
                        table.top_float.is_some_and(|f| !f.y_page && f.y_tw < 0)
                            && pages.len() == pages_before
                            && column.current == column_before
                            && !float_leaves_room(table, frame)
                    })
                    .and_then(|top_tw| lines_under_float(&current, doc, ti, top_tw, column.start))
                    .or(met_wall)
                    && let Placed::Line(first) = &current[split]
                {
                    let (paragraph, line) = (first.paragraph, first.line);
                    current.retain({
                        let mut index = 0;
                        move |item| {
                            index += 1;
                            index <= split || matches!(item, Placed::Table(_))
                        }
                    });
                    last = wall_exit.or_else(|| float_dep.take());
                    raised_table = Some(ti);
                    bi = par_block[paragraph];
                    resume_line = line;
                    continue;
                }
                // L-KEEPTBL: the walk resumes from the first title.
                if let Some((paragraph, line)) = titles {
                    bi = par_block[paragraph];
                    resume_line = line;
                    continue;
                }
                bi += 1;
            }
        }
    }

    // Law L7: the FIRST endnote line anchors one separator line below
    // the body content bottom - `last` still carries the last body unit
    // for the anchor calculation in the endnote loop below.

    // T21b (law L7): the endnote area follows the last body
    // block in flow. The endnote lines place like body lines -
    // the fit test, the page-top anchor on a fresh page, the
    // R-04 rhythm between them, the footnote floor of lacuna 1 -
    // with two note-specific laws: the FIRST endnote line anchors
    // one line of the default paragraph style below the body
    // content bottom (L-SEPLINE, `sonda348.py`), and the area
    // opens with its separator (laws L3/L4, emitted by
    // `close_page`). A page that carries endnote lines only still
    // materializes.
    let en_pairs: Vec<(usize, usize)> = doc
        .notes
        .endnotes
        .iter()
        .flat_map(|flow| {
            flow.paragraphs
                .iter()
                .flat_map(|&pi| (0..doc.paragraphs[pi].lines.len()).map(move |li| (pi, li)))
        })
        .collect();
    let mut ei = 0usize;
    while ei < en_pairs.len() {
        let (pi, li) = en_pairs[ei];
        let para = &doc.paragraphs[pi];
        let frame = &doc.sections[para.section];

        // Hard break (R-12 D8): the previous line closed the
        // page; the endnote restarts at the text top.
        if last_closes_page(last, doc) {
            close_page(
                &mut pages,
                &mut current,
                &mut page_section,
                doc,
                &mut first_page_of_section,
                &mut column,
                &mut notes,
            );
            // L-SECTFIRST: the hard break is an EXPLICIT boundary -
            // the endnote walk closes it with the live section.
            page_section = current_section;
            last = None;
        }

        let line = &para.lines[li];
        let eff = effective_metrics(&para.line_rule, line);
        let (area_top, area_bottom) =
            effective_area(frame, first_page_of_section, page_number(&pages));

        // Candidate baseline: the L7 anchor after the body, the
        // note rhythm afterwards, the page-top anchor on a fresh
        // page.
        let baseline = match last {
            None => area_top + ascent_tw(&eff),
            Some(LastUnit::Para {
                paragraph,
                line: prev_line,
                baseline_tw,
            }) => {
                let step = if ei == 0 {
                    // L-SEPLINE (R-27): the line of the separator
                    // between the body content bottom and the
                    // endnote top, then the ascent.
                    let dep_para = &doc.paragraphs[paragraph];
                    let dep_eff =
                        effective_metrics(&dep_para.line_rule, &dep_para.lines[prev_line]);
                    descent_tw(&dep_eff)
                        - image_excess_tw(&dep_para.line_rule, &dep_para.lines[prev_line])
                        + doc.notes.separator_tw
                        + ascent_tw(&eff)
                } else {
                    step_between(doc, (paragraph, prev_line), (pi, li))
                };
                baseline_tw + step
            }
            Some(LastUnit::Cell {
                table,
                row,
                cell,
                paragraph,
                line: prev_line,
                baseline_tw,
                slack_tw: _,
            }) => {
                // A table can only precede the FIRST endnote line
                // (the endnote lines follow endnote lines): the L7
                // anchor on the departing cell line. T22i declared
                // lacuna: no exit border pile here - zero measured
                // instances in corpus and campaign.
                let cell_para = &doc.tables[table].rows[row].cells[cell].paragraphs[paragraph];
                let dep_eff = effective_metrics(&cell_para.line_rule, &cell_para.lines[prev_line]);
                baseline_tw + descent_tw(&dep_eff) + doc.notes.separator_tw + ascent_tw(&eff)
            }
        };

        // The fit test (R-12 D2) with the footnote floor of
        // lacuna 1; an empty page places the line anyway - the
        // progress rule.
        // Endnotes (law L7): follow body in flow as a separate area.
        // They do NOT respect the footnote floor (law L2) - that applies
        // only to footnotes bottom-anchored on their reference's page.
        // Endnotes simply fit within the page's text area bottom.
        let fit_bottom = area_bottom;
        if baseline + descent_tw(&eff) <= fit_bottom || current.is_empty() {
            current.push(Placed::Line(PageLine {
                paragraph: pi,
                line: li,
                baseline_tw: baseline,
                box_tw: Box {
                    x0_tw: frame.text_left_tw + line.box_left_tw,
                    y0_tw: baseline - ascent_tw(&eff),
                    width_tw: line.box_width_tw,
                    height_tw: ascent_tw(&eff) + descent_tw(&eff),
                },
            }));
            last = Some(LastUnit::Para {
                paragraph: pi,
                line: li,
                baseline_tw: baseline,
            });
            ei += 1;
        } else {
            close_page(
                &mut pages,
                &mut current,
                &mut page_section,
                doc,
                &mut first_page_of_section,
                &mut column,
                &mut notes,
            );
            last = None;
        }
    }
    // G3 (law L-FINALSECT-EMPTY, rule B): capture the room state of
    // the page under construction BEFORE the final close - a
    // continuous final section opens a page only when the flow left
    // it no room (the E6/E6b probes).
    let cont_bottom = content_bottom_tw(&last, doc);
    let cont_phantom = match &last {
        Some(LastUnit::Para {
            paragraph, line, ..
        }) => {
            let para = &doc.paragraphs[*paragraph];
            let eff = effective_metrics(&para.line_rule, &para.lines[*line]);
            ascent_tw(&eff) + descent_tw(&eff)
        }
        Some(LastUnit::Cell {
            table,
            row,
            cell,
            paragraph,
            line,
            ..
        }) => {
            let cell_para = &doc.tables[*table].rows[*row].cells[*cell].paragraphs[*paragraph];
            let eff = effective_metrics(&cell_para.line_rule, &cell_para.lines[*line]);
            ascent_tw(&eff) + descent_tw(&eff)
        }
        None => 0,
    };
    let cont_area_bottom = if current.is_empty() {
        None
    } else {
        Some(
            effective_area(
                &doc.sections[page_section],
                first_page_of_section,
                page_number(&pages),
            )
            .1,
        )
    };
    close_page(
        &mut pages,
        &mut current,
        &mut page_section,
        doc,
        &mut first_page_of_section,
        &mut column,
        &mut notes,
    );
    // L-NOTEFOLLOW (ratifica differita): a cell note deferred past the
    // last placed page must still print. One trailing page carries the
    // pending notes in its note area, printed in full - no further
    // deferral, so the loop cannot repeat (the guard against empty
    // page chains).
    if !notes.deferred.is_empty() || !notes.carry.is_empty() {
        let mut carried = std::mem::take(&mut notes.carry);
        carried.append(&mut notes.deferred);
        let section = page_section;
        let frame = &doc.sections[section];
        let (_, area_bottom) = effective_area(frame, first_page_of_section, page_number(&pages));
        let flows_per_column: Vec<Vec<usize>> = vec![carried];
        let (footnotes, footnote_separators) =
            footnote_area(doc, &flows_per_column, notes.part, area_bottom, frame);
        pages.push(Page {
            index: pages.len(),
            section,
            lines: Vec::new(),
            rules: Vec::new(),
            fills: Vec::new(),
            tables: Vec::new(),
            footnotes,
            footnote_separators,
            endnotes: Vec::new(),
            endnote_separator: None,
            anchored_images: Vec::new(),
            textboxes: Vec::new(),
            freeforms: Vec::new(),
        });
    }
    // G3 (law L-FINALSECT-EMPTY, rule B): every next-page section
    // owns a page, even when nothing of it ever placed -
    // LibreOffice materializes the page the section's break opens:
    // the empty final section behind a trailing host (A1/D2/E1/E3:
    // LO opens one more page than the flow needs), and the empty
    // document's single blank page (F2: the pre-law engine emitted a
    // zero-page PDF). A continuous final section opens one only when
    // the flow left it no room (E6: the page exactly full opens one,
    // E6b: a line of room keeps the section on the page) and the
    // trailing mark that stayed on the page counts as the
    // continuation (B1).
    for s in 0..doc.sections.len() {
        let opens = if s == 0 {
            pages.is_empty()
        } else if doc.sections[s].break_kind == docx_model::SectionBreakKind::NextPage {
            !pages.iter().any(|p| p.section == s)
        } else {
            s == last_section
                && final_empty
                && !pages.iter().any(|p| p.section == s)
                && !trailing_mark_continued
                && match (cont_bottom, cont_area_bottom) {
                    // A fresh page under construction (or no placed
                    // unit): the section continues on it.
                    (_, None) | (None, _) => false,
                    (Some(bottom_now), Some(area_bottom)) => {
                        bottom_now + cont_phantom > area_bottom
                    }
                }
        };
        if opens {
            pages.push(Page {
                index: pages.len(),
                section: s,
                lines: Vec::new(),
                rules: Vec::new(),
                fills: Vec::new(),
                tables: Vec::new(),
                footnotes: Vec::new(),
                footnote_separators: Vec::new(),
                endnotes: Vec::new(),
                endnote_separator: None,
                anchored_images: Vec::new(),
                textboxes: Vec::new(),
                freeforms: Vec::new(),
            });
        }
    }
    // T22d: assign anchored images to their pages
    assign_anchored_images(&mut pages, doc, &barrier_tops, &leads);
    // T22e: assign VML textboxes to their pages
    assign_textboxes(&mut pages, doc, &textbox_tops, &leads);
    // L-DIAG-210 (iii): the out-of-flow frame paragraphs sit at their
    // absolute frame position.
    assign_frame_paragraphs(&mut pages, doc);
    // G3 (lotto 30, law L-VMFREEFORM): place the painted freeforms
    // on their anchor paragraphs' pages - the textbox twin law.
    assign_freeforms(&mut pages, doc, &leads);
    Ok(Flow::Pages(pages))
}
