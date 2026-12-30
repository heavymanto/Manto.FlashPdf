// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-HIDDENMARK (L-DIAG-215): a paragraph whose paragraph mark is hidden
//! (`w:pPr/w:rPr/w:vanish`) and that carries text joins the NEXT
//! paragraph on one line. The merged paragraph keeps the properties of
//! the hidden one, unless `w:specVanish` makes it a run-in: then the
//! next one rules (law L-RUNIN, R-48). With no text that shows the
//! paragraph is gone, its spaces and its box included (law
//! L-HIDDENEMPTY); an item of a counting list still takes its number (law
//! L-HIDDENCOUNT).

use std::collections::{BTreeMap, BTreeSet};

use docx_model::{Block, BreakKind, Document, LineSpacing, NumberingRef, Paragraph, RunContent};
use docx_styles::{NumberingFormat, Styles};

/// The numbers hidden items take before a body block, by (section, block).
pub(crate) type HiddenNumbers = BTreeMap<(usize, usize), Vec<NumberingRef>>;

/// Joins every hidden-mark paragraph that carries content onto the
/// following paragraph of the same block list. Pure: the input is
/// consumed and a new block list returned. Table blocks are left as they
/// are and so are the empty hidden marks, see [`drop_empty_marks`].
pub fn join_hidden_marks(blocks: Vec<Block>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::with_capacity(blocks.len());
    let mut pending: Option<Paragraph> = None;
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => {
                let merged = match pending.take() {
                    Some(lead) if stands_apart(&lead, &paragraph) => {
                        out.push(Block::Paragraph(lead));
                        paragraph
                    }
                    Some(lead) => {
                        if is_run_in(&lead) {
                            drop_closing_page_break(&mut out);
                        }
                        merge(lead, paragraph)
                    }
                    None => paragraph,
                };
                if is_hidden_with_content(&merged) {
                    pending = Some(merged);
                } else {
                    out.push(Block::Paragraph(merged));
                }
            }
            other => {
                if let Some(lead) = pending.take() {
                    out.push(Block::Paragraph(lead));
                }
                out.push(other);
            }
        }
    }
    if let Some(lead) = pending.take() {
        out.push(Block::Paragraph(lead));
    }
    out
}

fn is_hidden_with_content(paragraph: &Paragraph) -> bool {
    let mark = paragraph.mark.as_ref();
    mark.is_some_and(|mark| mark.hidden && (mark.run_in || shows(paragraph)))
        && !paragraph.runs.is_empty()
}

/// Whether something of the paragraph is left to draw: the parser drops
/// the hidden text.
fn shows(paragraph: &Paragraph) -> bool {
    paragraph
        .runs
        .iter()
        .flat_map(|run| &run.content)
        .any(|content| match content {
            RunContent::Hyperlink(link) => link.runs.iter().any(|run| !run.content.is_empty()),
            _ => true,
        })
}

/// Whether the paragraph has hidden text.
fn hides_text(paragraph: &Paragraph) -> bool {
    paragraph.runs.iter().any(|run| {
        let mut content = run.content.iter();
        run.hidden
            || content.any(|content| match content {
                RunContent::Hyperlink(link) => link.runs.iter().any(|run| run.hidden),
                _ => false,
            })
    })
}

/// L-HIDDENPITCH (R-48): a paragraph with hidden text and nothing more than
/// blanks to show takes the natural line in place of a fixed pitch.
fn read_natural_pitch(paragraph: &mut Paragraph, styles: &Styles) {
    let mut content = paragraph.runs.iter().flat_map(|run| &run.content);
    let blank = content.all(|content| match content {
        RunContent::Text(text) => text.trim_matches(' ').is_empty(),
        RunContent::Hyperlink(link) => link.runs.iter().all(|run| run.content.is_empty()),
        _ => false,
    });
    if blank
        && !matches!(
            styles.resolve_paragraph(paragraph).line_spacing,
            None | Some(LineSpacing::Multiple(_))
        )
    {
        paragraph.props.line_spacing = Some(LineSpacing::Multiple(1.0));
    }
}

/// What a paragraph that goes leaves to the one below: its page break and
/// its hidden text.
fn hand_on(gone: &Paragraph, turns: bool, next: &mut Paragraph, styles: &Styles) {
    if turns {
        next.props.page_break_before = Some(true);
    }
    if hides_text(gone) {
        read_natural_pitch(next, styles);
    }
}

fn is_run_in(paragraph: &Paragraph) -> bool {
    paragraph.mark.as_ref().is_some_and(|mark| mark.run_in)
}

/// A page break before the second paragraph keeps the two apart; a
/// run-in goes along with it.
fn stands_apart(lead: &Paragraph, successor: &Paragraph) -> bool {
    !is_run_in(lead) && successor.props.page_break_before == Some(true)
}

fn merge(lead: Paragraph, mut successor: Paragraph) -> Paragraph {
    if is_run_in(&lead) {
        let mut runs = lead.runs;
        runs.append(&mut successor.runs);
        Paragraph { runs, ..successor }
    } else {
        let mut merged = lead;
        merged.runs.append(&mut successor.runs);
        merged.mark = successor.mark;
        merged
    }
}

/// The page break that ends the paragraph above a run-in does not turn
/// the page.
fn drop_closing_page_break(out: &mut [Block]) {
    let Some(Block::Paragraph(above)) = out.last_mut() else {
        return;
    };
    let Some(run) = above
        .runs
        .iter_mut()
        .rev()
        .find(|run| !run.content.is_empty())
    else {
        return;
    };
    if matches!(run.content.last(), Some(RunContent::Break(BreakKind::Page))) {
        run.content.pop();
    }
}

/// Applies the join to every section body of the document.
pub fn join_document(document: &mut Document) {
    for section in &mut document.sections {
        let body = std::mem::take(&mut section.body);
        section.body = join_hidden_marks(body);
    }
}

/// L-HIDDENEMPTY (R-48): takes the empty paragraphs with a hidden mark out
/// of the document, the cells and the header and footer parts included.
pub(crate) fn drop_empty_marks(document: &mut Document, styles: &Styles) {
    for section in &mut document.sections {
        drop_from(&mut section.body, styles);
    }
    for part in document.header_footer_parts.values_mut() {
        drop_from(&mut part.blocks, styles);
        let mut index = 0;
        while index < part.paragraphs.len() && part.paragraphs.len() > 1 {
            if is_gone(&part.paragraphs[index], styles) {
                part.paragraphs.remove(index);
            } else {
                index += 1;
            }
        }
    }
}

fn drop_from(blocks: &mut Vec<Block>, styles: &Styles) {
    let mut out: Vec<Block> = Vec::with_capacity(blocks.len());
    let mut pending = std::mem::take(blocks).into_iter().peekable();
    while let Some(mut block) = pending.next() {
        match &mut block {
            Block::Table(table) => {
                let cells = table.rows.iter_mut().flat_map(|row| &mut row.cells);
                cells.for_each(|cell| drop_from(&mut cell.content, styles));
            }
            Block::Paragraph(_) if holds_float(out.last()) => {}
            Block::Paragraph(paragraph) if is_gone(paragraph, styles) => {
                let turns = styles.resolve_paragraph(paragraph).page_break_before == Some(true);
                match pending.peek_mut() {
                    // The paragraph below takes the page break over.
                    Some(Block::Paragraph(next)) => {
                        hand_on(paragraph, turns, next, styles);
                        continue;
                    }
                    Some(_) if !turns => continue,
                    // A list ends with a paragraph and is never empty.
                    None if !turns && matches!(out.last(), Some(Block::Paragraph(_))) => continue,
                    _ => {}
                }
            }
            Block::Paragraph(paragraph) if hides_text(paragraph) => {
                read_natural_pitch(paragraph, styles);
            }
            _ => {}
        }
        out.push(block);
    }
    *blocks = out;
}

/// A floating table hangs from the paragraph below it, which keeps its line.
fn holds_float(above: Option<&Block>) -> bool {
    matches!(above, Some(Block::Table(table)) if table.props.floating.is_some())
}

/// L-HIDDENCOUNT (R-48): takes the hidden items of the counting lists out of
/// the bodies and tells which numbers they take before which block. `cleared`
/// holds (section, block) indices and follows. In a cell and in a part they
/// keep their line (declared gap).
pub(crate) fn take_counted(
    document: &mut Document,
    styles: &Styles,
    cleared: &mut BTreeSet<(usize, usize)>,
) -> HiddenNumbers {
    let mut taken = HiddenNumbers::new();
    let mut moved = BTreeSet::new();
    // What ends a section counts for the next one.
    let mut numbers: Vec<NumberingRef> = Vec::new();
    for (section_index, section) in document.sections.iter_mut().enumerate() {
        let mut out: Vec<Block> = Vec::with_capacity(section.body.len());
        let blocks = std::mem::take(&mut section.body);
        let mut blocks = blocks.into_iter().enumerate().peekable();
        while let Some((index, block)) = blocks.next() {
            if let Block::Paragraph(paragraph) = &block
                && is_hidden_whole(paragraph)
                && !holds_float(out.last())
            {
                let resolved = styles.resolve_paragraph(paragraph);
                let turns = resolved.page_break_before == Some(true);
                let goes = match blocks.peek_mut() {
                    Some((_, Block::Paragraph(next))) => {
                        hand_on(paragraph, turns, next, styles);
                        true
                    }
                    Some(_) => !turns,
                    None => !turns && matches!(out.last(), Some(Block::Paragraph(_))),
                };
                if goes {
                    numbers.extend(resolved.numbering);
                    continue;
                }
            }
            let place = (section_index, out.len());
            if !numbers.is_empty() {
                taken.insert(place, std::mem::take(&mut numbers));
            }
            if cleared.contains(&(section_index, index)) {
                moved.insert(place);
            }
            out.push(block);
        }
        section.body = out;
    }
    *cleared = moved;
    taken
}

/// Whether the paragraph and its mark are hidden, and it is no run-in.
fn is_hidden_whole(paragraph: &Paragraph) -> bool {
    let mark = paragraph.mark.as_ref();
    !shows(paragraph) && mark.is_some_and(|mark| mark.hidden && !mark.run_in)
}

/// An item of a list that counts waits for [`take_counted`].
fn is_gone(paragraph: &Paragraph, styles: &Styles) -> bool {
    is_hidden_whole(paragraph)
        && styles
            .resolve_paragraph(paragraph)
            .numbering
            .is_none_or(|numbering| numbering.num_id == 0 || !counts(numbering.num_id, styles))
}

/// Whether some level of the list writes a number.
fn counts(num_id: u32, styles: &Styles) -> bool {
    styles.numbering_instance(num_id).is_none_or(|instance| {
        let mut levels = instance.levels.values();
        levels.any(|level| {
            !matches!(
                level.num_fmt,
                NumberingFormat::Bullet | NumberingFormat::Literal
            )
        })
    })
}
