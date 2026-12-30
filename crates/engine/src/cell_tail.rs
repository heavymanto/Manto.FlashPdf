// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-CELLTAIL (R-03): in the table cells of a document whose
//! `compatibilityMode` is under 15, the blanks that close a paragraph are
//! not there: no width, no height, no line and no decoration.

use docx_model::{Block, Document, Paragraph, Run, RunContent};

/// Drops the closing blanks of every cell paragraph of a legacy document,
/// the tables of the headers and of the footers included.
pub(crate) fn drop_cell_tails(model: &mut Document) {
    if model.compatibility_mode.is_none_or(|mode| mode >= 15) {
        return;
    }
    for section in &mut model.sections {
        tables(&mut section.body);
    }
    for part in model.header_footer_parts.values_mut() {
        tables(&mut part.blocks);
    }
}

fn tables(blocks: &mut [Block]) {
    for block in blocks {
        let Block::Table(table) = block else { continue };
        for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
            tables(&mut cell.content);
            for block in &mut cell.content {
                if let Block::Paragraph(paragraph) = block {
                    drop_tail(paragraph);
                }
            }
        }
    }
}

fn is_blank(letter: char) -> bool {
    matches!(letter, ' ' | '\u{a0}')
}

/// What stands in the closing blanks of a paragraph.
#[derive(Default)]
struct Tail {
    no_break_space: bool,
    /// The blanks run back to the start of the paragraph.
    whole: bool,
}

fn drop_tail(paragraph: &mut Paragraph) {
    let mut tail = Tail::default();
    tail.whole = paragraph
        .runs
        .iter()
        .rev()
        .all(|run| only_blanks(&run.content, &mut tail.no_break_space));
    // Spaces and tabs alone already weigh nothing at the end of a line.
    if !tail.no_break_space {
        return;
    }
    if tail.whole {
        // The first blank alone gives the line its height.
        let mut kept = false;
        for run in &mut paragraph.runs {
            keep_first(run, &mut kept);
        }
    } else {
        for run in paragraph.runs.iter_mut().rev() {
            if !strip(&mut run.content) {
                break;
            }
        }
    }
}

/// Whether the content holds blanks only, read from its end; `found` tells
/// whether a no-break space came up on the way.
fn only_blanks(content: &[RunContent], found: &mut bool) -> bool {
    content.iter().rev().all(|item| match item {
        RunContent::Text(text) => {
            let words = text.trim_end_matches(is_blank);
            *found |= text[words.len()..].contains('\u{a0}');
            words.is_empty()
        }
        RunContent::Tab => true,
        RunContent::Hyperlink(link) => {
            let mut runs = link.runs.iter().rev();
            runs.all(|run| only_blanks(&run.content, found))
        }
        _ => false,
    })
}

/// Drops the blanks at the end; true when nothing else was there.
fn strip(content: &mut Vec<RunContent>) -> bool {
    while let Some(item) = content.last_mut() {
        match item {
            RunContent::Text(text) => {
                text.truncate(text.trim_end_matches(is_blank).len());
                if !text.is_empty() {
                    return false;
                }
            }
            RunContent::Tab => {}
            RunContent::Hyperlink(link) => {
                if !link
                    .runs
                    .iter_mut()
                    .rev()
                    .all(|run| strip(&mut run.content))
                {
                    return false;
                }
            }
            _ => return false,
        }
        content.pop();
    }
    true
}

/// Leaves the first blank of the paragraph, undecorated, and nothing else.
fn keep_first(run: &mut Run, kept: &mut bool) {
    run.content.retain_mut(|item| {
        if *kept {
            return false;
        }
        match item {
            RunContent::Text(text) => {
                let first = text.chars().next().map_or(0, char::len_utf8);
                text.truncate(first);
                *kept = first > 0;
            }
            RunContent::Hyperlink(link) => {
                for run in &mut link.runs {
                    keep_first(run, kept);
                }
            }
            _ => *kept = true,
        }
        *kept
    });
    if !run.content.is_empty() {
        run.props.underline = Some(docx_model::UnderlineStyle::None);
        run.props.highlight = None;
    }
}
