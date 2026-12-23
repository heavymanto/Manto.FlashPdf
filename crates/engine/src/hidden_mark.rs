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
//! paragraph on one line. The merged paragraph takes the successor's
//! properties; the hidden paragraph's own spacing is discarded.

use docx_model::{Block, Document, Paragraph};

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
                let lead = pending.take();
                let merged = match lead {
                    Some(lead) => merge(lead, paragraph),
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
    paragraph.mark.as_ref().is_some_and(|mark| mark.hidden)
        && !paragraph.runs.is_empty()
}

fn merge(lead: Paragraph, successor: Paragraph) -> Paragraph {
    let mut merged = successor;
    let mut runs = lead.runs;
    runs.append(&mut merged.runs);
    merged.runs = runs;
    merged
}

/// Applies the join to every section body of the document.
pub fn join_document(document: &mut Document) {
    for section in &mut document.sections {
        let body = std::mem::take(&mut section.body);
        section.body = join_hidden_marks(body);
    }
}
