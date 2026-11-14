// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layout input (I-06) and the paginator: the composed
//! document - section geometry, paragraphs with resolved
//! properties, broken lines, tables as flow blocks (T17d) - and
//! `paginate`, the pure function that turns it into pages.

use docx_model::{BorderBottom, BorderStyle};
use shaping::LineMetrics;

use crate::error::LayoutError;
use crate::page::{Box, Page, PageCellLine, PageLine, PageRule, PageTable, PageTableRow};
use crate::table::{FlowBlock, TableCellFlow, TableFlow};

/// The geometry of one section (I-06, R-12 D1): the text area and
/// the single column, in twips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionFrame {
    /// Top of the text area (below the top margin and the
    /// header).
    pub text_top_tw: i32,
    /// Bottom limit of the text area: a line fits when
    /// `baseline + descent <= text_bottom_tw` (R-12 D2).
    pub text_bottom_tw: i32,
    /// Left edge of the column.
    pub text_left_tw: i32,
    /// Width of the single column; multiple columns are post-MVP
    /// (R-12 section 6).
    pub column_width_tw: i32,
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
}

/// The effective text area of one page of the section (T20a, law
/// L5): the header extent pushes the top down, the footer extent
/// pulls the bottom up - `max` and `min`, never a sum. Both
/// clamps lift on the section's first page when `title_page` is
/// set (law L2: the default header/footer is suppressed there),
/// and a degenerate clamp (an extent beyond the opposite margin)
/// is the progress rule's business, not an error.
fn effective_area(frame: &SectionFrame, first_page_of_section: bool) -> (i32, i32) {
    let lift = first_page_of_section && frame.title_page;
    let top = match (lift, frame.header_extent_bottom_tw) {
        (false, Some(bottom)) => frame.text_top_tw.max(bottom),
        _ => frame.text_top_tw,
    };
    let bottom = match (lift, frame.footer_extent_top_tw) {
        (false, Some(top)) => frame.text_bottom_tw.min(top),
        _ => frame.text_bottom_tw,
    };
    (top, bottom)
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
    /// T16a): the flag of THIS paragraph - it suppresses its own
    /// `spacing_after` before a same-style successor and its own
    /// `spacing_before` after a same-style predecessor.
    pub contextual_spacing: bool,
    /// Interning key of the paragraph style (T16a): paragraphs of
    /// the same style share the key; `None` is the default style
    /// and equals only itself. The style identity contextual
    /// suppression is tested against.
    pub style_key: Option<u32>,
    /// `w:widowControl` resolved: on unless explicitly turned
    /// off (R-12 D5 default on).
    pub widow_control: bool,
    /// The paragraph bottom border (R-04 section 4.1 errata):
    /// `None` and `Nil` contribute nothing.
    pub border_bottom: Option<BorderBottom>,
    /// The broken lines, in order. Never empty: the composition
    /// synthesizes one line for an empty paragraph (R-04 D3).
    pub lines: Vec<LineFlow>,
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
    /// in vector order - the pre-T17d convention.
    pub blocks: Vec<FlowBlock>,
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
    },
}

/// One unit of placed content on the page under construction:
/// a paragraph line or a table row fragment (I-06 amendment,
/// T17d). Table fragments merge into the trailing `PageTable`
/// entry of the same table on push - a table's rows are
/// contiguous on a page because the keepNext chain never
/// crosses a table.
enum Placed {
    Line(PageLine),
    Table(PageTable),
}

/// The result of placing one row's lines (I-06 amendment, T17d):
/// the placed fragment, its running content bottom and the
/// remaining cursor (`None` when the row completed).
struct RowPlacement {
    lines: Vec<PageCellLine>,
    content_bottom: i32,
    remaining: Option<(usize, usize, usize)>,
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

/// The bottom-border term of the boundary step (R-04 section 4.1
/// errata): `space + width/8` points; absence and `Nil`
/// contribute nothing.
fn border_bottom_tw(border: Option<&BorderBottom>) -> i32 {
    match border {
        Some(border) if border.style != BorderStyle::Nil => {
            round_twips(border.space_pt as f64 + border.width_eighths as f64 / 8.0)
        }
        _ => 0,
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
fn effective_metrics(rule: &shaping::LineRule, line: &LineFlow) -> LineMetrics {
    match *rule {
        shaping::LineRule::Exact { twips } => {
            let ascent_tw = (twips as f64 * 0.8).round() as i32;
            LineMetrics {
                ascent_pt: ascent_tw as f64 / 20.0,
                descent_pt: (twips - ascent_tw) as f64 / 20.0,
                single_tw: line.metrics.single_tw,
            }
        }
        _ => line.metrics,
    }
}

/// The rule extra a departing line carries into a block boundary
/// (R-04 section 4.1 errata; the table incoming law of the I-06
/// amendment reads it without the arriving ascent). Declared
/// duplication of the extra law inside `shaping::
/// boundary_advance_tw` - the crates pin it independently.
fn departing_extra(rule: &shaping::LineRule, single_tw: i32) -> i32 {
    match *rule {
        shaping::LineRule::Auto { line } => {
            (((line - 240) as f64 / 240.0) * single_tw as f64).trunc() as i32
        }
        shaping::LineRule::AtLeast { twips } => (twips - single_tw).max(0),
        shaping::LineRule::Exact { .. } => 0,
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
        shaping::line_advance_tw(&prev_eff, &next_eff, &prev_para.line_rule)
    } else {
        // R-04 section 4.1 errata (T16a): `w:contextualSpacing`
        // suppresses the spacing terms the flagged paragraph owns,
        // but only between two paragraphs of the same style
        // (golden probes C/D/F/G', contextual2-report.txt). The
        // extra, the border and the max-vs-sum rule are untouched.
        let same_style = prev_para.style_key == next_para.style_key;
        let after = if same_style && prev_para.contextual_spacing {
            0
        } else {
            prev_para.spacing_after_tw
        };
        let before = if same_style && next_para.contextual_spacing {
            0
        } else {
            next_para.spacing_before_tw
        };
        shaping::boundary_advance_tw(&prev_eff, &next_eff, &prev_para.line_rule)
            + after.max(before)
            + border_bottom_tw(prev_para.border_bottom.as_ref())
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
        shaping::boundary_advance_tw(&prev_eff, next_eff, &prev_para.line_rule)
            + prev_para.spacing_after_tw.max(next_para.spacing_before_tw)
            + border_bottom_tw(prev_para.border_bottom.as_ref())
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

/// Whether the moved block - the lines already placed at `placed`
/// plus the pending and remaining lines of paragraph `pi` from
/// `li` on - fits a fresh page of its section (the whole-move and
/// keepNext guard of R-12 D6/D7: a block that fits no page would
/// stall the paginator, so the move reverts to the geometric
/// break). `fresh_first` (T20a): the fresh page is the section's
/// first page - the clamp lifts under `title_page` - only when
/// the page under construction is the section's first AND the
/// whole of it moves; otherwise the moved block lands on a later
/// page, where the clamp applies.
fn block_fits_fresh_page(
    doc: &Document,
    placed: &[(usize, usize)],
    pi: usize,
    li: usize,
    fresh_first: bool,
) -> bool {
    let para = &doc.paragraphs[pi];
    let frame = &doc.sections[para.section];
    let (top, bottom) = effective_area(frame, fresh_first);

    let mut run: Vec<(usize, usize)> = placed.to_vec();
    run.extend((li..para.lines.len()).map(|j| (pi, j)));

    let first = &doc.paragraphs[run[0].0].lines[run[0].1];
    let first_eff = effective_metrics(&doc.paragraphs[run[0].0].line_rule, first);
    let mut baseline = top + ascent_tw(&first_eff);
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
fn page_rules(doc: &Document, lines: &[PageLine]) -> Vec<PageRule> {
    let mut rules = Vec::new();
    for placed in lines {
        let para = &doc.paragraphs[placed.paragraph];
        if placed.line != para.lines.len() - 1 {
            continue;
        }
        let Some(border) = para.border_bottom.as_ref() else {
            continue;
        };
        if border.style == BorderStyle::Nil {
            continue;
        }
        let eff = effective_metrics(&para.line_rule, &para.lines[placed.line]);
        rules.push(PageRule {
            x0_tw: placed.box_tw.x0_tw,
            x1_tw: placed.box_tw.x0_tw + placed.box_tw.width_tw,
            top_tw: placed.baseline_tw + descent_tw(&eff) + round_twips(border.space_pt as f64),
            thickness_tw: round_twips(border.width_eighths as f64 / 8.0),
            color: border.color,
        });
    }
    rules
}

/// Appends one row fragment to the page under construction,
/// merging into the trailing table entry when it is the same
/// table (contiguity: the walk places a table's rows before any
/// later block, so a page carries one entry per table stint).
fn push_row(current: &mut Vec<Placed>, table: usize, left_tw: i32, row: PageTableRow) {
    match current.last_mut() {
        Some(Placed::Table(entry)) if entry.table == table => entry.rows.push(row),
        _ => current.push(Placed::Table(PageTable {
            table,
            left_tw,
            rows: vec![row],
        })),
    }
}

/// Close the page under construction (I-06): pages only
/// materialize with content - a paragraph line or a placed table
/// row. `first_page_of_section` (T20a): a page that materializes
/// is never its section's first anymore - the clamp of the pages
/// that follow applies in full.
fn close_page(
    pages: &mut Vec<Page>,
    current: &mut Vec<Placed>,
    section: usize,
    doc: &Document,
    first_page_of_section: &mut bool,
) {
    if current.is_empty() {
        return;
    }
    let placed = std::mem::take(current);
    let mut lines = Vec::new();
    let mut tables: Vec<PageTable> = Vec::new();
    for item in placed {
        match item {
            Placed::Line(line) => lines.push(line),
            Placed::Table(mut table) => match tables.last_mut() {
                Some(entry) if entry.table == table.table => {
                    entry.rows.append(&mut table.rows);
                }
                _ => tables.push(table),
            },
        }
    }
    let rules = page_rules(doc, &lines);
    pages.push(Page {
        index: pages.len(),
        section,
        lines,
        rules,
        tables,
    });
    *first_page_of_section = false;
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
        let para = &table.rows[row].cells[placed.cell].paragraphs[placed.paragraph];
        let line = &para.lines[placed.line];
        let eff = effective_metrics(&para.line_rule, line);
        placed.baseline_tw + descent_tw(&eff)
    })
}

/// Places as many lines of one row as fit below `content_top`
/// (I-06 amendment, T17d): the cells walk left to right, each
/// cell's first remaining line anchoring one effective ascent
/// below the content top, the following lines stepping with the
/// cell's own R-02/R-04 rhythm. The fit test is
/// `baseline + D_eff <= bottom` on the content only (the strokes
/// are T17e render output); the progress rule places a line on a
/// page that is completely empty - `page_empty` AND an empty
/// fragment: mid-fragment the empty page buffer alone is not the
/// progress condition, or a row taller than a page would never
/// split.
fn place_row_lines(
    table: &TableFlow,
    ri: usize,
    left_tw: i32,
    content_top: i32,
    bottom: i32,
    page_empty: bool,
    cursor: (usize, usize, usize),
) -> RowPlacement {
    let row = &table.rows[ri];
    let mut lines = Vec::new();
    // The running content bottom starts at the row boundary.
    let mut content_bottom = content_top - table.border_tw;
    let (mut ci, mut cp, mut cl) = cursor;
    while ci < row.cells.len() {
        let cell = &row.cells[ci];
        // The previous line placed in THIS cell (None: the next
        // line is the cell's first remaining one and anchors at
        // the content top - the per-cell re-anchor of the split
        // law).
        let mut prev: Option<(usize, usize, i32)> = None;
        while cp < cell.paragraphs.len() {
            let para = &cell.paragraphs[cp];
            while cl < para.lines.len() {
                let line = &para.lines[cl];
                let eff = effective_metrics(&para.line_rule, line);
                let baseline = match prev {
                    None => content_top + ascent_tw(&eff),
                    Some((pp, pl, pb)) => pb + cell_step(cell, (pp, pl), (cp, cl), &eff),
                };
                if baseline + descent_tw(&eff) > bottom && !(page_empty && lines.is_empty()) {
                    return RowPlacement {
                        lines,
                        content_bottom,
                        remaining: Some((ci, cp, cl)),
                    };
                }
                lines.push(PageCellLine {
                    cell: ci,
                    paragraph: cp,
                    line: cl,
                    baseline_tw: baseline,
                    box_tw: Box {
                        x0_tw: left_tw + line.box_left_tw,
                        y0_tw: baseline - ascent_tw(&eff),
                        width_tw: line.box_width_tw,
                        height_tw: ascent_tw(&eff) + descent_tw(&eff),
                    },
                });
                content_bottom = content_bottom.max(baseline + descent_tw(&eff));
                prev = Some((cp, cl, baseline));
                cl += 1;
            }
            cp += 1;
            cl = 0;
        }
        ci += 1;
        cp = 0;
        cl = 0;
    }
    RowPlacement {
        lines,
        content_bottom,
        remaining: None,
    }
}

/// Reject incoherent composition (I-06 errors): a section without
/// a usable text area, a paragraph citing a missing section, a
/// paragraph without lines, a table citing a missing section, a
/// cell paragraph without lines, and - with `blocks` non-empty -
/// a block out of range or a paragraph never referenced or
/// referenced twice. Zero paragraphs is valid - zero pages, no
/// error.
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
                }
            }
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
                }
            }
        }
        if let Some(i) = seen.iter().position(|referenced| !referenced) {
            return Err(LayoutError::InvalidDocument(format!(
                "paragraph {i} is referenced by no block"
            )));
        }
    }
    Ok(())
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

    // The block sequence: the document's own, or the pre-T17d
    // convention - the paragraphs in vector order.
    let blocks: Vec<FlowBlock> = if doc.blocks.is_empty() {
        (0..doc.paragraphs.len())
            .map(FlowBlock::Paragraph)
            .collect()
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

    let mut pages: Vec<Page> = Vec::new();
    let mut current: Vec<Placed> = Vec::new();
    // The section of the page under construction. The initial 0
    // is never observable: no line is placed before the first
    // paragraph sets its own section (and a page with no lines
    // never materializes).
    let mut current_section = 0usize;
    let mut last: Option<LastUnit> = None;
    // R-04 D5: `before` applies exactly once, at the document
    // start - never again, not even when a paragraph restarts
    // from the top of a fresh page.
    let mut at_document_start = true;
    // T20a, law L5: the page under construction is the first
    // page of `current_section` - the clamp lifts there under
    // `title_page` (law L2). True at the start (section 0's
    // first page), set on every section change, cleared by every
    // `close_page` that materializes a page.
    let mut first_page_of_section = true;

    let mut bi = 0usize;
    // The line a re-entered paragraph block resumes from (the
    // keepNext retreat); 0 for a fresh block.
    let mut resume_line = 0usize;
    while bi < blocks.len() {
        match blocks[bi] {
            FlowBlock::Paragraph(pi) => {
                let mut li = resume_line;
                resume_line = 0;
                let mut moved: Option<(usize, usize)> = None;
                while li < doc.paragraphs[pi].lines.len() {
                    let para = &doc.paragraphs[pi];
                    let frame = &doc.sections[para.section];

                    // Section change (R-12 D9: nextPage default).
                    if li == 0 && current_section != para.section {
                        close_page(
                            &mut pages,
                            &mut current,
                            current_section,
                            doc,
                            &mut first_page_of_section,
                        );
                        current_section = para.section;
                        first_page_of_section = true;
                        last = None;
                    }

                    // Hard break (R-12 D8): the previous line closed
                    // the page; the next one restarts at the text
                    // top, with no step and no `before`.
                    if last_closes_page(last, doc) {
                        close_page(
                            &mut pages,
                            &mut current,
                            current_section,
                            doc,
                            &mut first_page_of_section,
                        );
                        last = None;
                    }

                    let line = &para.lines[li];
                    // The effective parts of the line under
                    // placement (R-02 section 4.7 errata): the
                    // exact box replaces the font parts in the
                    // anchor, the fit test and the render box.
                    let eff = effective_metrics(&para.line_rule, line);

                    // The effective text area of the page under
                    // construction (T20a, law L5).
                    let (area_top, area_bottom) = effective_area(frame, first_page_of_section);

                    // Candidate baseline (R-12 D3 for a page top,
                    // R-02 within the paragraph, R-04 section 4.1
                    // errata at a boundary, the outgoing table law
                    // after a table block).
                    let baseline = match last {
                        None => {
                            let mut baseline = area_top + ascent_tw(&eff);
                            if at_document_start {
                                baseline += para.spacing_before_tw;
                            }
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
                                shaping::line_advance_tw(
                                    &effective_metrics(
                                        &doc.paragraphs[paragraph].line_rule,
                                        walked,
                                    ),
                                    &eff,
                                    &para.line_rule,
                                )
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
                        }) => {
                            // Outgoing table boundary (I-06
                            // amendment, T17d): the departing cell
                            // line's rhythm plus the next `before`
                            // and the border. The cell paragraph's
                            // own bottom border does not concur
                            // (declared gap).
                            let cell_para =
                                &doc.tables[table].rows[row].cells[cell].paragraphs[paragraph];
                            let dep_line = &cell_para.lines[prev_line];
                            let dep_eff = effective_metrics(&cell_para.line_rule, dep_line);
                            let step =
                                shaping::boundary_advance_tw(&dep_eff, &eff, &cell_para.line_rule)
                                    + para.spacing_before_tw.max(0)
                                    + doc.tables[table].border_tw;
                            baseline_tw + step
                        }
                    };

                    // The fit test (R-12 D2): `baseline + descent
                    // <= bottom`, on the effective area (T20a,
                    // law L5). An empty page places the line
                    // anyway - the progress rule.
                    if baseline + descent_tw(&eff) <= area_bottom || current.is_empty() {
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
                        at_document_start = false;
                        li += 1;
                        continue;
                    }

                    // The line does not fit: decide what moves
                    // (R-12 D5-D7).
                    let n = para.lines.len();
                    let first_on_page = current
                        .iter()
                        .position(|item| matches!(item, Placed::Line(l) if l.paragraph == pi));
                    // Lines of this paragraph already on the current
                    // page (a paragraph split across pages counts
                    // only this page's portion - a declared
                    // simplification, R-12 does not cover re-splits).
                    let k = match first_on_page {
                        Some(pos) => match &current[pos] {
                            Placed::Line(first) => li - first.line,
                            Placed::Table(_) => 0,
                        },
                        None => 0,
                    };

                    // How many lines of the paragraph stay on this
                    // page.
                    let mut keep = k;
                    if k > 0 && para.keep_lines {
                        // D7: never split.
                        keep = 0;
                    } else if k > 0 && para.widow_control {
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
                    let mut split = match first_on_page {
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
                    // keepNext barriers).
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
                            if !block_fits_fresh_page(
                                doc,
                                &line_pairs(&current[prev_first..]),
                                pi,
                                li,
                                first_page_of_section && prev_first == 0,
                            ) {
                                break;
                            }
                            split = prev_first;
                        }
                    }

                    // Progress guard: a whole move that cannot fit a
                    // fresh page reverts to the geometric break
                    // (nothing placed moves) - the paginator must
                    // never stall.
                    if keep < k
                        && !block_fits_fresh_page(
                            doc,
                            &line_pairs(&current[split..]),
                            pi,
                            li,
                            first_page_of_section && split == 0,
                        )
                    {
                        split = current.len();
                    }

                    // Move the block: drop the moved lines from the
                    // current page, close it and restart from the
                    // first moved line - the main loop re-places
                    // them from the page top.
                    let moved_start = match current.get(split) {
                        Some(Placed::Line(line)) => (line.paragraph, line.line),
                        _ => (pi, li),
                    };
                    current.truncate(split);
                    close_page(
                        &mut pages,
                        &mut current,
                        current_section,
                        doc,
                        &mut first_page_of_section,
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
            FlowBlock::Table(ti) => {
                let table = &doc.tables[ti];
                let frame = &doc.sections[table.section];

                // Section change (R-12 D9: nextPage default).
                if current_section != table.section {
                    close_page(
                        &mut pages,
                        &mut current,
                        current_section,
                        doc,
                        &mut first_page_of_section,
                    );
                    current_section = table.section;
                    first_page_of_section = true;
                    last = None;
                }

                // Hard break (R-12 D8): the paragraph line before
                // the table closed the page; the table restarts at
                // the text top.
                if last_closes_page(last, doc) {
                    close_page(
                        &mut pages,
                        &mut current,
                        current_section,
                        doc,
                        &mut first_page_of_section,
                    );
                    last = None;
                }

                let bt = table.border_tw;
                let left_tw = frame.text_left_tw + table.left_offset_tw;
                let mut ri = 0usize;
                // The content bottom of the previous row placed on
                // this page (None: the table opens on this page).
                let mut e_prev: Option<i32> = None;
                // Whether the table placed any row on any page yet
                // (the `continuation` flag of a re-opened
                // fragment).
                let mut table_started = false;
                // The remaining cursor of a split row: (cell,
                // paragraph, line).
                let mut resume: Option<(usize, usize, usize)> = None;

                while ri < table.rows.len() {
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
                                None => effective_area(frame, first_page_of_section).0,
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
                                    let para = &doc.paragraphs[paragraph];
                                    let dep_line = &para.lines[line];
                                    let dep_eff = effective_metrics(&para.line_rule, dep_line);
                                    baseline_tw
                                        + descent_tw(&dep_eff)
                                        + departing_extra(&para.line_rule, dep_eff.single_tw)
                                        + para.spacing_after_tw.max(0)
                                        + border_bottom_tw(para.border_bottom.as_ref())
                                }
                                Some(LastUnit::Cell {
                                    table: dt,
                                    row: dr,
                                    cell: dc,
                                    paragraph: dp,
                                    line: dl,
                                    baseline_tw,
                                }) => {
                                    // Adjacent tables: one shared
                                    // stroke - the arrival boundary
                                    // is the departure's content
                                    // bottom.
                                    let dep_cell =
                                        &doc.tables[dt].rows[dr].cells[dc].paragraphs[dp];
                                    let dep_line = &dep_cell.lines[dl];
                                    let dep_eff = effective_metrics(&dep_cell.line_rule, dep_line);
                                    baseline_tw + descent_tw(&dep_eff)
                                }
                            };
                            (top, table_started)
                        }
                    };
                    let content_top = b + bt;

                    let cursor = resume.unwrap_or((0, 0, 0));
                    let placement = place_row_lines(
                        table,
                        ri,
                        left_tw,
                        content_top,
                        effective_area(frame, first_page_of_section).1,
                        current.is_empty(),
                        cursor,
                    );

                    match placement.remaining {
                        None => {
                            // The row (fragment) is complete.
                            let dep = departing_line(table, ri, &placement.lines).map(|line| {
                                (line.cell, line.paragraph, line.line, line.baseline_tw)
                            });
                            let RowPlacement {
                                lines,
                                content_bottom,
                                ..
                            } = placement;
                            let height = content_bottom - b;
                            // An all-continue row places no line and
                            // never materializes a page: it is
                            // recorded only when the page already
                            // carries content (L5: the merged region
                            // belongs to its restart row).
                            if !lines.is_empty() || !current.is_empty() {
                                push_row(
                                    &mut current,
                                    ti,
                                    left_tw,
                                    PageTableRow {
                                        row: ri,
                                        top_tw: b,
                                        height_tw: height,
                                        lines,
                                        split: false,
                                        continuation,
                                    },
                                );
                            }
                            if let Some((cell, paragraph, line, baseline_tw)) = dep {
                                last = Some(LastUnit::Cell {
                                    table: ti,
                                    row: ri,
                                    cell,
                                    paragraph,
                                    line,
                                    baseline_tw,
                                });
                                table_started = true;
                                at_document_start = false;
                            }
                            e_prev = Some(content_bottom);
                            resume = None;
                            ri += 1;
                        }
                        Some(remaining) => {
                            if placement.lines.is_empty() {
                                // Whole-row move (L4): no line of the
                                // row placed and the page has content
                                // (the progress rule would have
                                // placed the first line otherwise);
                                // the row re-opens on the next page.
                                close_page(
                                    &mut pages,
                                    &mut current,
                                    current_section,
                                    doc,
                                    &mut first_page_of_section,
                                );
                                last = None;
                                e_prev = None;
                                resume = None;
                                // `ri` unchanged: the row restarts
                                // from its top at the page-top
                                // anchor.
                            } else {
                                // Line-granular split (L4): the
                                // placed lines stay as a split
                                // fragment, the rest re-anchors on
                                // the next page as a continuation.
                                let height = placement.content_bottom - b;
                                push_row(
                                    &mut current,
                                    ti,
                                    left_tw,
                                    PageTableRow {
                                        row: ri,
                                        top_tw: b,
                                        height_tw: height,
                                        lines: placement.lines,
                                        split: true,
                                        continuation,
                                    },
                                );
                                table_started = true;
                                close_page(
                                    &mut pages,
                                    &mut current,
                                    current_section,
                                    doc,
                                    &mut first_page_of_section,
                                );
                                last = None;
                                e_prev = None;
                                resume = Some(remaining);
                            }
                        }
                    }
                }
                bi += 1;
            }
        }
    }
    close_page(
        &mut pages,
        &mut current,
        current_section,
        doc,
        &mut first_page_of_section,
    );
    Ok(pages)
}
