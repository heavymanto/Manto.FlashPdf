// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-PICBULLET (R-05): the picture bullets a document draws. A numbering
//! declares pictures no paragraph uses; they stay out of the PDF.

use std::collections::BTreeSet;

use docx_model::{Block, Document, Paragraph, Run, RunContent};
use docx_styles::Styles;

/// The media parts of the picture bullets the paragraphs of the document
/// use, sorted.
pub(crate) fn used(document: &Document, styles: &Styles) -> BTreeSet<String> {
    let mut walk = Walk {
        styles,
        parts: BTreeSet::new(),
    };
    if styles.picture_bullets().is_empty() {
        return walk.parts;
    }
    for section in &document.sections {
        walk.blocks(&section.body);
    }
    for part in document.header_footer_parts.values() {
        walk.blocks(&part.blocks);
    }
    for note in document.footnotes.iter().chain(&document.endnotes) {
        for paragraph in &note.paragraphs {
            walk.paragraph(paragraph);
        }
    }
    walk.parts
}

struct Walk<'a> {
    styles: &'a Styles,
    parts: BTreeSet<String>,
}

impl Walk<'_> {
    fn blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => self.paragraph(paragraph),
                Block::Table(table) => {
                    for cell in table.rows.iter().flat_map(|row| &row.cells) {
                        self.blocks(&cell.content);
                    }
                }
                _ => {}
            }
        }
    }

    fn paragraph(&mut self, paragraph: &Paragraph) {
        let picture = self
            .styles
            .resolve_paragraph(paragraph)
            .numbering
            .and_then(|numbering| {
                let instance = self.styles.numbering_instance(numbering.num_id)?;
                instance.levels.get(&numbering.level)?.picture.as_ref()
            });
        if let Some(picture) = picture {
            self.parts.insert(picture.part.clone());
        }
        self.runs(&paragraph.runs);
    }

    fn runs(&mut self, runs: &[Run]) {
        for content in runs.iter().flat_map(|run| &run.content) {
            match content {
                RunContent::Hyperlink(link) => self.runs(&link.runs),
                RunContent::Textbox(textbox) => self.blocks(&textbox.blocks),
                _ => {}
            }
        }
    }
}
