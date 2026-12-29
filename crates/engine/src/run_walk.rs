// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! One visit to every run of a document.

use docx_model::{Block, Document, Paragraph, Run, RunContent};

/// Calls `visit` on the paragraph marks and on the runs of the bodies, the
/// headers, the footers and the notes, the ones inside a cell, a link or a
/// box included. A run comes after the runs it holds.
pub(crate) fn each_run(document: &mut Document, visit: &mut impl FnMut(&mut Run)) {
    for section in &mut document.sections {
        blocks(&mut section.body, visit);
    }
    for part in document.header_footer_parts.values_mut() {
        blocks(&mut part.blocks, visit);
    }
    for note in document.footnotes.iter_mut().chain(&mut document.endnotes) {
        for host in &mut note.paragraphs {
            paragraph(host, visit);
        }
    }
}

fn blocks(content: &mut [Block], visit: &mut impl FnMut(&mut Run)) {
    for block in content {
        match block {
            Block::Paragraph(host) => paragraph(host, visit),
            Block::Table(table) => {
                for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
                    blocks(&mut cell.content, visit);
                }
            }
            _ => {}
        }
    }
}

fn paragraph(host: &mut Paragraph, visit: &mut impl FnMut(&mut Run)) {
    for run in host.mark.iter_mut().chain(&mut host.runs) {
        one(run, visit);
    }
}

fn one(run: &mut Run, visit: &mut impl FnMut(&mut Run)) {
    for content in &mut run.content {
        match content {
            RunContent::Hyperlink(link) => link.runs.iter_mut().for_each(|run| one(run, visit)),
            RunContent::Textbox(shape) => blocks(&mut shape.blocks, visit),
            _ => {}
        }
    }
    visit(run);
}
