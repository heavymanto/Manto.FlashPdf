// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The layout input (I-06) and the paginator: the composed
//! document - section geometry, paragraphs with resolved
//! properties, broken lines - and `paginate`, the pure function
//! that turns it into pages.

use docx_model::{BorderBottom, BorderStyle};
use shaping::LineMetrics;

use crate::error::LayoutError;
use crate::page::{Box, Page, PageLine, PageRule};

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

/// The layout input (I-06): sections and paragraphs, already
/// composed from I-02/I-03/I-05.
#[derive(Debug, Clone)]
pub struct Document {
    /// Section geometry, by index.
    pub sections: Vec<SectionFrame>,
    /// Paragraphs in document order.
    pub paragraphs: Vec<ParagraphFlow>,
}

/// The last placed line the next step builds on (private state of
/// `paginate`).
#[derive(Clone, Copy)]
struct LastPlaced {
    paragraph: usize,
    line: usize,
    baseline_tw: i32,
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
/// errata, task T12a): under `exact { twips: N }` the line box is N
/// tall with the baseline at 80% - `a = round(0.8 * N)` and
/// `d = N - a` in twips (0.8N and 0.2N never land on a rounding
/// tie, so the parts sum to exactly N) - and those box parts
/// replace the font parts in every vertical use: the page-top
/// anchor, the boundary natural term (R-04 section 4.1 second
/// errata), the fit test and the rendering box. `single_tw` stays
/// font-based: the exact rule reads no single.
fn effective_metrics(para: &ParagraphFlow, line: &LineFlow) -> LineMetrics {
    match para.line_rule {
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

/// The vertical step between two consecutive lines of a run
/// (R-02 within a paragraph, R-04 section 4.1 errata across the
/// boundary: the extra and the border belong to the departing
/// paragraph).
fn step_between(doc: &Document, prev: (usize, usize), next: (usize, usize)) -> i32 {
    let prev_para = &doc.paragraphs[prev.0];
    let next_para = &doc.paragraphs[next.0];
    let prev_line = &prev_para.lines[prev.1];
    let next_line = &next_para.lines[next.1];
    let prev_eff = effective_metrics(prev_para, prev_line);
    let next_eff = effective_metrics(next_para, next_line);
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

/// Whether the moved block - the lines already placed at `placed`
/// plus the pending and remaining lines of paragraph `pi` from
/// `li` on - fits a fresh page of its section (the whole-move and
/// keepNext guard of R-12 D6/D7: a block that fits no page would
/// stall the paginator, so the move reverts to the geometric
/// break).
fn block_fits_fresh_page(doc: &Document, placed: &[PageLine], pi: usize, li: usize) -> bool {
    let para = &doc.paragraphs[pi];
    let frame = &doc.sections[para.section];

    let mut run: Vec<(usize, usize)> = placed.iter().map(|l| (l.paragraph, l.line)).collect();
    run.extend((li..para.lines.len()).map(|j| (pi, j)));

    let first = &doc.paragraphs[run[0].0].lines[run[0].1];
    let first_eff = effective_metrics(&doc.paragraphs[run[0].0], first);
    let mut baseline = frame.text_top_tw + ascent_tw(&first_eff);
    for (&prev, &next) in run.iter().zip(run.iter().skip(1)) {
        baseline += step_between(doc, prev, next);
    }
    let (last_par, last_line) = run[run.len() - 1];
    let last = &doc.paragraphs[last_par].lines[last_line];
    let last_eff = effective_metrics(&doc.paragraphs[last_par], last);
    baseline + descent_tw(&last_eff) <= frame.text_bottom_tw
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
        let eff = effective_metrics(para, &para.lines[placed.line]);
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

/// Close the page under construction (I-06): pages only
/// materialize with content.
fn close_page(pages: &mut Vec<Page>, current: &mut Vec<PageLine>, section: usize, doc: &Document) {
    if current.is_empty() {
        return;
    }
    let rules = page_rules(doc, current);
    pages.push(Page {
        index: pages.len(),
        section,
        lines: std::mem::take(current),
        rules,
    });
}

/// Reject incoherent composition (I-06 errors): a section without
/// a usable text area, a paragraph citing a missing section, a
/// paragraph without lines. Zero paragraphs is valid - zero
/// pages, no error.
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
    Ok(())
}

/// Impaginate the composed document (I-06): pure computation, no
/// I/O, no shared state. Applies R-04 (the paragraph rhythm, the
/// section 4.1 errata boundary included) and R-12 (the fit test
/// D2, the suppressed `before` at a page top D4, widows and
/// orphans D5, keepNext D6, keepLines D7, hard breaks D8 and
/// section breaks D9). The lines are never reordered: reading the
/// pages in order yields the input (paragraph, line) sequence.
///
/// A line that fits no page of its section is placed anyway (the
/// progress rule: the paginator never stalls).
pub fn paginate(doc: &Document) -> Result<Vec<Page>, LayoutError> {
    validate(doc)?;

    let mut pages: Vec<Page> = Vec::new();
    let mut current: Vec<PageLine> = Vec::new();
    // The section of the page under construction. The initial 0
    // is never observable: no line is placed before the first
    // paragraph sets its own section (and a page with no lines
    // never materializes).
    let mut current_section = 0usize;
    let mut last: Option<LastPlaced> = None;
    // R-04 D5: `before` applies exactly once, at the document
    // start - never again, not even when a paragraph restarts
    // from the top of a fresh page.
    let mut at_document_start = true;

    let mut pi = 0usize;
    let mut li = 0usize;
    while pi < doc.paragraphs.len() {
        let para = &doc.paragraphs[pi];
        let frame = &doc.sections[para.section];

        // Section change (R-12 D9: nextPage default).
        if li == 0 && current_section != para.section {
            close_page(&mut pages, &mut current, current_section, doc);
            current_section = para.section;
            last = None;
        }

        // Hard break (R-12 D8): the previous line closed the
        // page; the next one restarts at the text top, with no
        // step and no `before`.
        if last.is_some_and(|l| doc.paragraphs[l.paragraph].lines[l.line].page_break_after) {
            close_page(&mut pages, &mut current, current_section, doc);
            last = None;
        }

        let line = &para.lines[li];
        // The effective parts of the line under placement (R-02
        // section 4.7 errata): the exact box replaces the font
        // parts in the anchor, the fit test and the render box.
        let eff = effective_metrics(para, line);

        // Candidate baseline (R-12 D3 for a page top, R-02 within
        // the paragraph, R-04 section 4.1 errata at a boundary).
        let baseline = match last {
            None => {
                let mut baseline = frame.text_top_tw + ascent_tw(&eff);
                if at_document_start {
                    baseline += para.spacing_before_tw;
                }
                baseline
            }
            Some(prev) => {
                let step = if li == 0 {
                    step_between(doc, (prev.paragraph, prev.line), (pi, 0))
                } else {
                    let prev_line = &doc.paragraphs[prev.paragraph].lines[prev.line];
                    shaping::line_advance_tw(
                        &effective_metrics(para, prev_line),
                        &eff,
                        &para.line_rule,
                    )
                };
                prev.baseline_tw + step
            }
        };

        // The fit test (R-12 D2): `baseline + descent <= bottom`.
        // An empty page places the line anyway - the progress
        // rule.
        if baseline + descent_tw(&eff) <= frame.text_bottom_tw || current.is_empty() {
            current.push(PageLine {
                paragraph: pi,
                line: li,
                baseline_tw: baseline,
                box_tw: Box {
                    x0_tw: frame.text_left_tw + line.box_left_tw,
                    y0_tw: baseline - ascent_tw(&eff),
                    width_tw: line.box_width_tw,
                    height_tw: ascent_tw(&eff) + descent_tw(&eff),
                },
            });
            last = Some(LastPlaced {
                paragraph: pi,
                line: li,
                baseline_tw: baseline,
            });
            at_document_start = false;
            li += 1;
            if li == para.lines.len() {
                pi += 1;
                li = 0;
            }
            continue;
        }

        // The line does not fit: decide what moves (R-12 D5-D7).
        let n = para.lines.len();
        let first_on_page = current.iter().position(|placed| placed.paragraph == pi);
        // Lines of this paragraph already on the current page (a
        // paragraph split across pages counts only this page's
        // portion - a declared simplification, R-12 does not
        // cover re-splits).
        let k = match first_on_page {
            Some(pos) => li - current[pos].line,
            None => 0,
        };

        // How many lines of the paragraph stay on this page.
        let mut keep = k;
        if k > 0 && para.keep_lines {
            // D7: never split.
            keep = 0;
        } else if k > 0 && para.widow_control {
            if k == 1 {
                // D5 orphan (and the only possible split of a
                // 2-line paragraph, which never goes 1+1).
                keep = 0;
            } else if n - k == 1 {
                // D5 widow: retreat one line; if that would leave
                // a single line behind, move the whole paragraph.
                keep = k - 1;
                if keep == 1 {
                    keep = 0;
                }
            }
        }

        // Index in `current` where the moved block starts
        // (`current.len()` when nothing placed moves: the plain
        // geometric break).
        let mut split = match first_on_page {
            Some(pos) => pos + keep,
            None => current.len(),
        };

        // keepNext chain (D6): when the whole paragraph moves, the
        // keepNext paragraphs before it on this page move too -
        // while the chain holds and the block fits a fresh page.
        // The chain breaks at a paragraph whose last line carries
        // a hard break (it already separates the pages) and never
        // crosses a section change.
        if keep == 0 && split > 0 {
            loop {
                let prev_par = current[split - 1].paragraph;
                let prev_para = &doc.paragraphs[prev_par];
                if !prev_para.keep_with_next
                    || prev_para.section != para.section
                    || prev_para.lines.last().is_some_and(|l| l.page_break_after)
                {
                    break;
                }
                let Some(prev_first) = current
                    .iter()
                    .position(|placed| placed.paragraph == prev_par)
                else {
                    break;
                };
                if !block_fits_fresh_page(doc, &current[prev_first..], pi, li) {
                    break;
                }
                split = prev_first;
            }
        }

        // Progress guard: a whole move that cannot fit a fresh
        // page reverts to the geometric break (nothing placed
        // moves) - the paginator must never stall.
        if keep < k && !block_fits_fresh_page(doc, &current[split..], pi, li) {
            split = current.len();
        }

        // Move the block: drop the moved lines from the current
        // page, close it and restart from the first moved line -
        // the main loop re-places them from the page top.
        let moved_start = match current.get(split) {
            Some(placed) => (placed.paragraph, placed.line),
            None => (pi, li),
        };
        current.truncate(split);
        close_page(&mut pages, &mut current, current_section, doc);
        last = None;
        (pi, li) = moved_start;
    }
    close_page(&mut pages, &mut current, current_section, doc);
    Ok(pages)
}
