// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-BRCLEAR (R-28): the line after a `w:br w:clear="all"` starts below
//! the floating table the paragraph runs beside. The paragraph is cut at
//! the break and its second half goes below the table as a whole.

use std::collections::BTreeSet;

use docx_model::{Block, BreakKind, Document, Indent, LineSpacing, Paragraph, Run, RunContent};
use docx_styles::Styles;
use mantoconvert_units::Twips;

/// Cuts the body paragraphs behind a floating table at their clearing
/// breaks; returns the (section, block) indices of the second halves.
pub(crate) fn split_document(model: &mut Document, styles: &Styles) -> BTreeSet<(usize, usize)> {
    let mut cleared = BTreeSet::new();
    for (section_index, section) in model.sections.iter_mut().enumerate() {
        for block in &mut section.body {
            if let Block::Paragraph(paragraph) = block {
                paragraph.runs.iter_mut().for_each(strip_bare_clear);
            }
        }
        let mut behind_float = false;
        let mut index = 0;
        while index < section.body.len() {
            match &mut section.body[index] {
                Block::Table(table) => behind_float = crate::compose::is_column_float(table),
                Block::Paragraph(paragraph) if behind_float => {
                    if let Some(rest) = split(paragraph, styles) {
                        section.body.insert(index + 1, Block::Paragraph(rest));
                        cleared.insert((section_index, index + 1));
                    }
                }
                _ => {}
            }
            index += 1;
        }
    }
    cleared
}

/// A clearing break alone in its run ignores the formatting of the run.
fn strip_bare_clear(run: &mut Run) {
    if matches!(
        run.content.as_slice(),
        [RunContent::Break(BreakKind::LineClear)]
    ) {
        run.props = Default::default();
    }
}

/// Cuts a paragraph at its first clearing break and returns what follows
/// it. An exact line height keeps the break plain (measured); a list
/// item, a frame and a paragraph after a TOC stay whole (declared gap).
fn split(paragraph: &mut Paragraph, styles: &Styles) -> Option<Paragraph> {
    let (run_index, at) = paragraph.runs.iter().enumerate().find_map(|(index, run)| {
        run.content
            .iter()
            .position(|item| matches!(item, RunContent::Break(BreakKind::LineClear)))
            .map(|at| (index, at))
    })?;
    let resolved = styles.resolve_paragraph(paragraph);
    if matches!(resolved.line_spacing, Some(LineSpacing::Exact(_)))
        || resolved
            .numbering
            .is_some_and(|numbering| numbering.num_id != 0)
        || resolved.frame.is_some()
        || paragraph.after_toc_field
    {
        return None;
    }
    let mut rest = paragraph.clone();
    rest.runs.drain(..run_index);
    rest.runs[0].content.drain(..=at);
    paragraph.runs.truncate(run_index + 1);
    paragraph.runs[run_index].content.truncate(at);
    // The line of a bare break takes the height of the break's run; an
    // empty line after it stays with the mark of the paragraph.
    if paragraph.runs.iter().all(|run| run.content.is_empty()) {
        paragraph.mark = Some(Run {
            content: Vec::new(),
            ..paragraph.runs[run_index].clone()
        });
    }
    paragraph.props.spacing_after = Some(Twips::new(0));
    paragraph.props.after_autospacing = Some(false);
    let props = &mut rest.props;
    props.spacing_before = Some(Twips::new(0));
    props.before_autospacing = Some(false);
    props.page_break_before = Some(false);
    let indent = resolved.indent.unwrap_or_default();
    props.indent = Some(Indent {
        first_line: Some(Twips::new(0)),
        hanging: Some(Twips::new(0)),
        ..indent
    });
    Some(rest)
}
