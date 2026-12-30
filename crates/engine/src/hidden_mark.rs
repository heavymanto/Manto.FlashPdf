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
//! next one rules (law L-RUNIN, R-48). With no text at all the paragraph
//! is gone, its spaces and its box included (law L-HIDDENEMPTY).

use docx_model::{Block, BreakKind, Document, Paragraph, RunContent};
use docx_styles::{NumberingFormat, Styles};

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
    paragraph.mark.as_ref().is_some_and(|mark| mark.hidden) && !paragraph.runs.is_empty()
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
            // A floating table hangs from the paragraph below it, which
            // keeps its line.
            Block::Paragraph(_) if matches!(out.last(), Some(Block::Table(table)) if table.props.floating.is_some()) =>
                {}
            Block::Paragraph(paragraph) if is_gone(paragraph, styles) => {
                let turns = styles.resolve_paragraph(paragraph).page_break_before == Some(true);
                match pending.peek_mut() {
                    // The paragraph below takes the page break over.
                    Some(Block::Paragraph(next)) => {
                        if turns {
                            next.props.page_break_before = Some(true);
                        }
                        continue;
                    }
                    Some(_) if !turns => continue,
                    // A list ends with a paragraph and is never empty.
                    None if !turns && matches!(out.last(), Some(Block::Paragraph(_))) => continue,
                    _ => {}
                }
            }
            _ => {}
        }
        out.push(block);
    }
    *blocks = out;
}

/// An item of a list that counts stays: its number is taken (declared gap).
fn is_gone(paragraph: &Paragraph, styles: &Styles) -> bool {
    let mark = paragraph.mark.as_ref();
    paragraph.runs.is_empty()
        && mark.is_some_and(|mark| mark.hidden && !mark.run_in)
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
