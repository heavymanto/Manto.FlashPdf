// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-SDTEMPTY (R-02, `sonda482.py`): the end of a content control before an
//! empty paragraph leaves it empty, so its mark keeps giving the height.
//! Carrier L5-232, the cells that close with an empty line.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, Paragraph, parse};
use ooxml_pkg::Package;

fn last_paragraph(inner: &str) -> Paragraph {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    let mut document = parse(&package).expect("parse succeeds");
    match document.sections[0].body.pop() {
        Some(Block::Paragraph(paragraph)) => paragraph,
        other => panic!("a paragraph closes the body, not {other:?}"),
    }
}

const TEXT: &str = "<w:p><w:r><w:t>x</w:t></w:r></w:p>";
const EMPTY: &str = r#"<w:p><w:pPr><w:rPr><w:sz w:val="20"/></w:rPr></w:pPr></w:p>"#;

fn control(content: &str) -> String {
    format!(
        r#"<w:sdt><w:sdtPr><w:id w:val="7"/></w:sdtPr><w:sdtContent>{content}</w:sdtContent></w:sdt>"#
    )
}

#[test]
fn a_control_that_ends_above_leaves_the_paragraph_empty() {
    let after = last_paragraph(&(control(TEXT) + EMPTY));
    assert_eq!(after.runs, []);
    assert!(after.mark.is_some(), "the mark stays");
    let nested = control(&(control(TEXT) + EMPTY));
    assert_eq!(last_paragraph(&nested).runs, []);
}

#[test]
fn a_control_that_opens_in_the_paragraph_still_shows() {
    assert_ne!(
        last_paragraph(&(TEXT.to_owned() + &control(EMPTY))).runs,
        []
    );
}

#[test]
fn a_paragraph_with_text_keeps_the_edge() {
    let after = last_paragraph(&(control(TEXT) + TEXT));
    assert_eq!(after.runs.len(), 2);
}
