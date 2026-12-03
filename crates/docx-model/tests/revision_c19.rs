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
// <https://www.gnu.org/licenses/>.

//! L1 tests of the causa-19 vocabulary (DOCX-NEW campaign,
//! REVISIONI-MARCHE): the tracked-change wrappers carry their marks
//! into the model. The runs inside `w:del`/`w:ins`/`w:moveFrom`/
//! `w:moveTo` are stamped with a [`Revision`] (kind + author index
//! into the document registry, ordered by FIRST APPEARANCE - the
//! palette law L-PALETTE measured on the LO streams: the first
//! author always takes (198,146,0) whatever the name); the
//! paragraph-mark deletion/insertion (`w:pPr/w:rPr/w:del`) raises
//! the change-bar flag (L-CHANGE-BAR: the golden L4-70 draws one
//! 0.1 pt bar per changed paragraph, pilcrow deletions included).
//! The honest `Feature::Other` reasons of causa 18 are discharged:
//! the marks are now rendered.
//!
//! The measured laws live in `verbale-c19-passo0.md`.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Feature, RevisionKind};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn first_paragraph(document: &Document) -> &docx_model::Paragraph {
    for section in &document.sections {
        for block in &section.body {
            if let Block::Paragraph(paragraph) = block {
                return paragraph;
            }
        }
    }
    panic!("no paragraph in the document");
}

fn has_unsupported(document: &Document, name: &str) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|found| matches!(&found.feature, Feature::Other(other) if other == name))
}

fn skipped_count(document: &Document, element: &str) -> usize {
    document
        .skipped_elements()
        .iter()
        .find(|skipped| skipped.element == element)
        .map(|skipped| skipped.count)
        .unwrap_or(0)
}

#[test]
fn revision_wrappers_stamp_runs_and_register_authors_in_order() {
    // L-PALETTE: the author color follows the order of FIRST
    // APPEARANCE, not the name - the registry must record "beta"
    // before "alpha" because its wrapper comes first in the body.
    let document = parse_body(
        r#"<w:p><w:r><w:t xml:space="preserve">resta </w:t></w:r><w:del w:id="1" w:author="beta" w:date="2020-01-01T00:00:00Z"><w:r><w:delText>cancellato</w:delText></w:r></w:del><w:ins w:id="2" w:author="alpha" w:date="2020-01-01T00:00:00Z"><w:r><w:t>inserito</w:t></w:r></w:ins></w:p>"#,
    );
    let paragraph = first_paragraph(&document);
    assert_eq!(paragraph.runs.len(), 3);
    assert_eq!(
        paragraph.runs[1]
            .revision
            .as_ref()
            .map(|r| (r.kind.clone(), r.author)),
        Some((RevisionKind::Delete, 0)),
        "the del run is stamped Delete with the first-appearing author"
    );
    assert_eq!(
        paragraph.runs[2]
            .revision
            .as_ref()
            .map(|r| (r.kind.clone(), r.author)),
        Some((RevisionKind::Insert, 1)),
        "the ins run is stamped Insert with the second author"
    );
    assert_eq!(paragraph.runs[0].revision, None);
    assert_eq!(
        document.revision_authors,
        ["beta", "alpha"],
        "the registry follows the order of first appearance"
    );
}

#[test]
fn move_wrappers_flow_and_stamp() {
    // L-MOVES: the moved text renders at BOTH source and destination
    // (green double marks) - the content flows and the runs carry
    // the MoveFrom/MoveTo kinds. The range markers are benign.
    let document = parse_body(
        r#"<w:p><w:r><w:t xml:space="preserve">prima </w:t></w:r><w:moveFromRangeStart w:id="10" w:author="m" w:date="2020-01-01T00:00:00Z" w:name="mv"/><w:moveFrom w:id="11" w:author="m" w:date="2020-01-01T00:00:00Z"><w:r><w:t>mosso</w:t></w:r></w:moveFrom><w:moveFromRangeEnd w:id="12"/><w:r><w:t xml:space="preserve"> dopo</w:t></w:r></w:p><w:p><w:moveToRangeStart w:id="13" w:author="m" w:date="2020-01-01T00:00:00Z" w:name="mv2"/><w:moveTo w:id="14" w:author="m" w:date="2020-01-01T00:00:00Z"><w:r><w:t>mosso</w:t></w:r></w:moveTo><w:moveToRangeEnd w:id="15"/></w:p>"#,
    );
    let moved: Vec<(usize, &docx_model::Run)> = document
        .sections
        .iter()
        .flat_map(|s| s.body.iter())
        .filter_map(|b| {
            if let Block::Paragraph(p) = b {
                Some(p)
            } else {
                None
            }
        })
        .flat_map(|p| p.runs.iter().enumerate())
        .collect();
    assert_eq!(moved.len(), 4, "all four runs flow");
    assert_eq!(
        moved[1].1.revision.as_ref().map(|r| r.kind.clone()),
        Some(RevisionKind::MoveFrom)
    );
    assert_eq!(
        moved[3].1.revision.as_ref().map(|r| r.kind.clone()),
        Some(RevisionKind::MoveTo)
    );
    assert_eq!(skipped_count(&document, "w:moveFromRangeStart"), 1);
    assert_eq!(skipped_count(&document, "w:moveFromRangeEnd"), 1);
    assert_eq!(skipped_count(&document, "w:moveToRangeStart"), 1);
    assert_eq!(skipped_count(&document, "w:moveToRangeEnd"), 1);
    assert_eq!(document.revision_authors, ["m"]);
}

#[test]
fn pilcrow_deletion_and_insertion_raise_the_bar_flag() {
    // L-CHANGE-BAR: the golden L4-70 draws one bar per changed
    // paragraph, and four of its five changed paragraphs carry only
    // the rPr pilcrow deletion - the flag must rise for both del and
    // ins of the paragraph mark, and stay down without them.
    let deleted = parse_body(
        r#"<w:p><w:pPr><w:rPr><w:del w:id="9" w:author="a" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr><w:r><w:t>resta</w:t></w:r></w:p>"#,
    );
    assert!(
        first_paragraph(&deleted).mark_revision,
        "a deleted pilcrow raises the change-bar flag"
    );
    let inserted = parse_body(
        r#"<w:p><w:pPr><w:rPr><w:ins w:id="9" w:author="a" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr><w:r><w:t>resta</w:t></w:r></w:p>"#,
    );
    assert!(first_paragraph(&inserted).mark_revision);
    let plain = parse_body(r#"<w:p><w:r><w:t>resta</w:t></w:r></w:p>"#);
    assert!(!first_paragraph(&plain).mark_revision);
}

#[test]
fn revision_reasons_are_discharged() {
    // Causa 18 kept the del/ins reasons honest while the marks were
    // not rendered; causa 19 renders them, so no revision element
    // may appear in the unsupported list anymore.
    let document = parse_body(
        r#"<w:p><w:del w:id="1" w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:delText>x</w:delText></w:r></w:del><w:ins w:id="2" w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:t>y</w:t></w:r></w:ins><w:moveFrom w:id="3" w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:t>z</w:t></w:r></w:moveFrom><w:moveTo w:id="4" w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:t>w</w:t></w:r></w:moveTo></w:p>"#,
    );
    for element in [
        "w:del",
        "w:ins",
        "w:moveFrom",
        "w:moveTo",
        "w:moveFromRangeStart",
        "w:moveToRangeStart",
    ] {
        assert!(
            !has_unsupported(&document, element),
            "{element} is rendered by the revision marks - no honest reason stays"
        );
    }
}

#[test]
fn body_revision_also_raises_the_bar_flag() {
    // A paragraph carrying any run-level revision raises the bar
    // flag too (the bar covers del, ins and moves alike).
    let document = parse_body(
        r#"<w:p><w:r><w:t>a </w:t></w:r><w:ins w:id="1" w:author="a" w:date="2020-01-01T00:00:00Z"><w:r><w:t>b</w:t></w:r></w:ins></w:p>"#,
    );
    assert!(first_paragraph(&document).mark_revision);
}
