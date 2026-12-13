// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the paragraph-mark run properties (task T28m, law
//! M1 - DOCK-ADV series, ratifica differita alla revisione di
//! serie). The law comes from the T28m passo 0 probes
//! (`TMP\t28\t28m\passo0\verbale-passo0.md`, black-box on the
//! golden master): the single line of an EMPTY paragraph takes the
//! metrics of the paragraph MARK - the `w:pPr/w:rPr` direct run
//! formatting - which wins over docDefaults and the style chain
//! (mark > style > docDefaults). The old R-01 D10 convention
//! ("not representable, skipped and counted") is abrogated here,
//! the `w:keepLines` (T11b) precedent.
//!
//! The mark is DIRECT-only: a style-declared `w:pPr/w:rPr` inside
//! `w:style` does not join the cascade (declared lacuna - the acts
//! declare the mark directly in the document part).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document};
use mantoconvert_units::HalfPoints;
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn paragraph(document: &Document, index: usize) -> &docx_model::Paragraph {
    let Block::Paragraph(paragraph) = &document.sections[0].body[index] else {
        panic!("block {index} is not a paragraph");
    };
    paragraph
}

fn skipped_count(document: &Document, name: &str) -> Option<usize> {
    document
        .skipped_elements()
        .iter()
        .find(|element| element.element == name)
        .map(|element| element.count)
}

#[test]
fn paragraph_mark_rpr_parses_into_the_mark_run() {
    // M1: the `w:pPr/w:rPr` subtree parses with the run-properties
    // parser into the paragraph's mark run (the ATT2 row-0 cells:
    // rFonts + bold + sz 18, the 9 pt mark that LO honors for the
    // empty paragraph's line).
    let document = parse_body(
        r#"<w:p><w:pPr><w:jc w:val="center"/><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:b/><w:sz w:val="18"/></w:rPr></w:pPr></w:p>"#,
    );
    let paragraph = paragraph(&document, 0);
    let mark = paragraph
        .mark
        .as_ref()
        .expect("the paragraph-mark rPr parses into the mark run");
    assert_eq!(mark.style_id, None);
    assert_eq!(mark.props.font_family.as_deref(), Some("Arial"));
    assert_eq!(mark.props.bold, Some(true));
    assert_eq!(mark.props.font_size, Some(HalfPoints::new(18)));
    // The mark is run formatting: it never touches the paragraph
    // properties it lives among.
    assert_eq!(
        paragraph.props.alignment,
        Some(docx_model::Alignment::Center)
    );
}

#[test]
fn paragraph_mark_rpr_carries_the_style_reference() {
    // The mark run keeps `w:rStyle` (the mark's character style)
    // for the resolver, like any run.
    let document = parse_body(
        r#"<w:p><w:pPr><w:rPr><w:rStyle w:val="TestoCarattere"/><w:sz w:val="18"/></w:rPr></w:pPr></w:p>"#,
    );
    let mark = paragraph(&document, 0)
        .mark
        .as_ref()
        .expect("the mark run parses");
    assert_eq!(mark.style_id.as_deref(), Some("TestoCarattere"));
    assert_eq!(mark.props.font_size, Some(HalfPoints::new(18)));
}

#[test]
fn paragraph_without_mark_rpr_has_no_mark() {
    // No pPr, a pPr without rPr, and an EMPTY `<w:rPr/>` element
    // (a declaration of nothing): the mark stays None.
    let document = parse_body(
        r#"<w:p/><w:p><w:pPr><w:jc w:val="left"/></w:pPr></w:p><w:p><w:pPr><w:rPr/></w:pPr></w:p>"#,
    );
    for index in 0..3 {
        assert!(
            paragraph(&document, index).mark.is_none(),
            "paragraph {index} declares no mark"
        );
    }
}

#[test]
fn mark_rpr_keeps_the_transparency_counts() {
    // R-01 D9 inside the mark subtree: known-but-unrepresented
    // children are counted, never silent, exactly like a run's
    // rPr; the mark still parses. G3 SCRIPT-COMPLESSI (law
    // L-SIZCS): `w:szCs` left the skipped epilogue for
    // `RunProps.font_size_cs` - the kern precedent's shape - so the
    // count moved to the parsed field.
    let document = parse_body(
        r#"<w:p><w:pPr><w:rPr><w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr></w:pPr></w:p>"#,
    );
    let mark = paragraph(&document, 0)
        .mark
        .as_ref()
        .expect("the mark run parses");
    assert_eq!(mark.props.font_size, Some(HalfPoints::new(18)));
    assert_eq!(mark.props.font_size_cs, Some(HalfPoints::new(18)));
    assert_eq!(skipped_count(&document, "w:szCs"), None);
    assert_eq!(skipped_count(&document, "w:pPr/w:rPr"), None);
}
