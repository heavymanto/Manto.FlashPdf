// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The text extract of R-13 par. 3: every body paragraph in
//! document order, with its style id and its serialized text.
//! This is the visible behavior the T07 gate compares against the
//! golden references, and the base of the T10/T11 diagnostics
//! (Sacra 2.5).

use crate::document::{Block, Document};
use crate::paragraph::Paragraph;
use crate::run::{Run, RunContent};

/// One paragraph of the R-13 extract: the style id as written
/// (`w:pStyle`, verbatim - resolution belongs to `docx-styles`,
/// I-03) and the serialized text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParagraphText {
    /// Style id, or `None` when the paragraph has none.
    pub style_id: Option<String>,
    /// The paragraph text, R-13 par. 3: `w:t` verbatim with
    /// `xml:space` honored, `w:tab`/`w:br`/`w:cr` as one space,
    /// hyperlink text in the flow, fields and footnote/endnote
    /// references silent.
    pub text: String,
}

impl Document {
    /// The R-13 text extract: every paragraph of every section's
    /// body, in document order. Tables are not paragraphs: their
    /// text is not in the flow (I-02 decision 2).
    pub fn text_paragraphs(&self) -> Vec<ParagraphText> {
        let mut paragraphs = Vec::new();
        for section in &self.sections {
            for block in &section.body {
                if let Block::Paragraph(paragraph) = block {
                    paragraphs.push(ParagraphText {
                        style_id: paragraph.style_id.clone(),
                        text: paragraph_text(paragraph),
                    });
                }
            }
        }
        paragraphs
    }
}

/// Serialize one paragraph: the concatenation of its run content.
fn paragraph_text(paragraph: &Paragraph) -> String {
    let mut text = String::new();
    for run in &paragraph.runs {
        run_text(run, &mut text);
    }
    text
}

/// Serialize one run, hyperlink runs included (their text is
/// visible in the reference PDF, R-13 par. 5).
fn run_text(run: &Run, text: &mut String) {
    for content in &run.content {
        match content {
            RunContent::Text(value) => text.push_str(value),
            RunContent::Tab | RunContent::Break(_) => text.push(' '),
            RunContent::Hyperlink(hyperlink) => {
                for run in &hyperlink.runs {
                    run_text(run, text);
                }
            }
            RunContent::Field(_)
            | RunContent::FootnoteRef(_)
            | RunContent::EndnoteRef(_)
            | RunContent::Image(_)
            | RunContent::Textbox(_) => {}
            // T27a: the math zone text stays out of the R-13 channel
            // until T27c (Q5: the mirror golden extension and the
            // deliberate re-freeze belong to that stage).
            RunContent::Math(_) => {}
        }
    }
}
