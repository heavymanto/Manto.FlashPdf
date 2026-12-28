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
//! next one rules (law L-RUNIN, R-48).

use docx_model::{Block, BreakKind, Document, Paragraph, RunContent};

/// Joins every hidden-mark paragraph that carries content onto the
/// following paragraph of the same block list. Pure: the input is
/// consumed and a new block list returned. Table blocks and empty
/// hidden marks are left as they are.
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
