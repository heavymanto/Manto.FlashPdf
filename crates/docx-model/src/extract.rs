// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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
        }
    }
}
