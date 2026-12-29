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
use crate::math::{MathNode, MathZone};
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
            // G3 (lotto 19, law L-NOBREAKHYPHEN): the channel reads
            // the hyphen the reference renders (U+002D, probe S1).
            RunContent::NoBreakHyphen => text.push('-'),
            // DOCX-NEW causa 3a: the positional tab mirrors as one
            // space, like the plain tab - the segments of the part
            // line stay separated words in the text channel.
            RunContent::PositionalTab(_) => text.push(' '),
            RunContent::Hyperlink(hyperlink) => {
                for run in &hyperlink.runs {
                    run_text(run, text);
                }
            }
            RunContent::Field(_)
            | RunContent::FootnoteRef(_)
            | RunContent::EndnoteRef(_)
            | RunContent::Image(_)
            | RunContent::Textbox(_)
            | RunContent::WpgLine(_) => {}
            // G3 (law L-FORMCHECK): the checkbox is pure drawing - the
            // reference emits no text op for the field (the square is
            // `re S`), so the channel reads nothing.
            RunContent::CheckBox(_) => {}
            // DOCX-NEW causa 8 (law L-SYM): the symbol character
            // flows in the channel as its codepoint - the golden's
            // pdftotext reads the private-use scalar (U+F0BC).
            RunContent::Symbol { codepoint, .. } => {
                if let Some(character) = char::from_u32(*codepoint) {
                    text.push(character);
                }
            }
            // T27c (R-16 Q5): every `m:t` of the zone flows in the
            // R-13 channel in document order - num before den, base
            // before script - the same walk the golden mirror
            // extends (pattern T22c). The renderer draws the same
            // text through its ToUnicode voices.
            RunContent::Math(zone) => math_text(zone, text),
            // G3 (law L-SDT-ROOM): the boundary marker carries no
            // text - it only records the sdt edge in the run stream.
            RunContent::SdtEdge { .. } => {}
            // G3 (law L-VLINE-WRAP, lotto 25): the stroke is pure
            // drawing (and never renders, the wt-txbxfp lacuna 5) -
            // the channel reads nothing.
            RunContent::VmlLine(_) => {}
            RunContent::VmlStroke(_) => {}
            // G3 (lotto 30, law L-VMFREEFORM): the painted shape is
            // pure drawing (the `f*`/`S` statements carry no text op)
            // - the channel reads nothing.
            RunContent::VmlFreeform(_) | RunContent::WordArt(_) => {}
            // L-CONNECTOR-MAP2: a connector is pure drawing - no text.
            RunContent::Connector(_) => {}
        }
    }
}

/// The zone text in document order (T27c, R-16 Q5): every text run
/// of the typed tree, numerator before denominator, base before
/// script - the reading order the reference's own extraction
/// channel produces on the stacked fragments.
fn math_text(zone: &MathZone, text: &mut String) {
    fn node_text(nodes: &[MathNode], text: &mut String) {
        for node in nodes {
            match node {
                MathNode::TextRun(value) => text.push_str(value),
                // L-SCR-DOUBLESTRUCK: the model channel keeps the
                // BASE letters verbatim (the literal `m:t` text -
                // the R-13 mirror convention); the mapped atom's
                // ToUnicode owns the PDF channel. The mirror errata
                // for a scr-carrying corpus is declared in the law
                // report.
                MathNode::DoubleStruckRun(value) => text.push_str(value),
                MathNode::Fraction { num, den } => {
                    node_text(num, text);
                    node_text(den, text);
                }
                MathNode::Sup { base, sup } => {
                    node_text(base, text);
                    node_text(sup, text);
                }
                MathNode::Sub { base, sub } => {
                    node_text(base, text);
                    node_text(sub, text);
                }
                MathNode::SubSup { base, sub, sup } => {
                    node_text(base, text);
                    node_text(sub, text);
                    node_text(sup, text);
                }
                MathNode::Delim {
                    elems,
                    beg,
                    end,
                    sep,
                } => {
                    text.push_str(beg);
                    // L-DMULTIE: every element flows in order with
                    // the separator between consecutive ones (the
                    // golden's channel carries the '|' of the
                    // conditionals - 64 missing tokens on L6-239).
                    for (index, elem) in elems.iter().enumerate() {
                        if index > 0 {
                            text.push_str(sep);
                        }
                        node_text(elem, text);
                    }
                    text.push_str(end);
                }
                MathNode::Nary { op, sub, sup, base } => {
                    text.push_str(op);
                    node_text(sub, text);
                    node_text(sup, text);
                    node_text(base, text);
                }
                MathNode::Matrix { rows } => {
                    for row in rows {
                        for cell in row {
                            node_text(cell, text);
                        }
                    }
                }
                MathNode::EqArr { rows } => {
                    for row in rows {
                        node_text(row, text);
                    }
                }
                MathNode::LimLow { base, lim } => {
                    node_text(base, text);
                    node_text(lim, text);
                }
                MathNode::LimUpp { base, lim } => {
                    node_text(base, text);
                    node_text(lim, text);
                }
                MathNode::Acc { base, chr } => {
                    node_text(base, text);
                    text.push_str(chr);
                }
                // DOCX-NEW causa 17: the reading order the reference's
                // own channel produces (the synthetic probe): the
                // radical sign, the degree, the base ('√3z'); the
                // function name before its argument; the group before
                // its character ('a⏞'); the pre-scripts before the
                // base (the sub at the leftmost x, then the sup, then
                // the base).
                MathNode::Radical { deg, base } => {
                    text.push('\u{221a}');
                    if let Some(deg) = deg {
                        node_text(deg, text);
                    }
                    node_text(base, text);
                }
                MathNode::Func { name, base } => {
                    node_text(name, text);
                    node_text(base, text);
                }
                MathNode::GroupChr { base, chr, .. } => {
                    node_text(base, text);
                    text.push_str(chr);
                }
                MathNode::SPre { base, sub, sup } => {
                    node_text(sub, text);
                    node_text(sup, text);
                    node_text(base, text);
                }
            }
        }
    }
    node_text(&zone.nodes, text);
}
