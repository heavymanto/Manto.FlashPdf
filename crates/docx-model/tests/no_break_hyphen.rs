// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! L1 tests of the non-breaking hyphen (G3, lotto 19, law
//! L-NOBREAKHYPHEN, verbale `TMP\g3\nobreakhyphen\`): the
//! `<w:noBreakHyphen/>` element renders a plain U+002D hyphen - the
//! same glyph, the same width as the literal one (probe S1: the LO
//! token `non-FAS/FGF` reads 69.29 pt literal vs 69.26 pt element,
//! the channel hex 002D) - and the R-13 extract reads it. The break
//! suppression is the SHAPING half of the law (see the engine test);
//! this suite pins the parse and the text channel.
//!
//! RED stage: today the element falls in the generic run-content
//! skip, reports the honest `Other(w:noBreakHyphen)` reason and the
//! channel reads `nonFAS` (the dropped hyphen of the L4-087
//! carrier).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, Document, Feature, RunContent, parse};
use ooxml_pkg::Package;

/// Parse a body fragment wrapped into a full document.
fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The L4-087 carrier shape: one run carrying text, the element and
/// more text (the counsel's fee-notes cell).
#[test]
fn no_break_hyphen_parses_and_flows_in_the_channel() {
    let document = parse_body(concat!(
        r#"<w:p><w:r><w:t>non</w:t>"#,
        r#"<w:noBreakHyphen/>"#,
        r#"<w:t>FAS/FGF</w:t></w:r></w:p>"#,
    ));
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    // The element keeps its place between the text pieces.
    assert_eq!(
        paragraph.runs[0].content,
        vec![
            RunContent::Text("non".to_string()),
            RunContent::NoBreakHyphen,
            RunContent::Text("FAS/FGF".to_string()),
        ],
        "the element is one run-content piece between the texts"
    );
    // The R-13 channel reads the hyphen the reference renders
    // (U+002D, probe S1).
    assert_eq!(
        document.text_paragraphs()[0].text,
        "non-FAS/FGF",
        "the channel reads the hyphen"
    );
    // The honest reason of the generic skip is discharged.
    assert!(
        document
            .unsupported_features()
            .iter()
            .all(|found| found.feature != Feature::Other("w:noBreakHyphen".to_string())),
        "the element reports no reason: {:?}",
        document.unsupported_features()
    );
}
