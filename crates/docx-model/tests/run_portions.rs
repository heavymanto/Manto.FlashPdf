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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-PORTIONFIT (R-03, `sonda175.py`): which run boundaries open a new
//! stretch of text in LibreOffice.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, parse};
use ooxml_pkg::Package;

/// Whether each run of the paragraph opens a portion.
fn opens(body: &str) -> Vec<bool> {
    let xml = wrap_body(&format!("<w:p>{body}</w:p>"));
    let package = Package::from_bytes(&docx_bytes(&xml)).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("a paragraph");
    };
    paragraph
        .runs
        .iter()
        .filter(|run| !run.content.is_empty())
        .map(|run| run.opens_portion)
        .collect()
}

#[test]
fn a_declared_difference_opens_a_portion() {
    let text = "<w:t>a</w:t>";
    for props in [
        r#"<w:lang w:val="en-GB"/>"#,
        r#"<w:color w:val="010101"/>"#,
        r#"<w:spacing w:val="0"/>"#,
        "<w:bCs/>",
    ] {
        let body = format!("<w:r>{text}</w:r><w:r><w:rPr>{props}</w:rPr>{text}</w:r>");
        assert_eq!(opens(&body), [true, true], "{props}");
    }
}

#[test]
fn equal_runs_stay_together() {
    let body = concat!(
        r#"<w:r w:rsidR="00A11234"><w:rPr><w:b/></w:rPr><w:t>a</w:t></w:r>"#,
        r#"<w:proofErr w:type="spellStart"/>"#,
        r#"<w:r w:rsidR="00B11234"><w:rPr><w:b/><w:noProof/></w:rPr><w:t>b</w:t></w:r>"#,
        // A run without text does not divide its neighbours.
        "<w:r><w:rPr><w:i/></w:rPr></w:r>",
        "<w:r><w:rPr><w:b/></w:rPr><w:t>c</w:t></w:r>",
    );
    assert_eq!(opens(body), [true, false, false]);
}

#[test]
fn bookmarks_and_fields_open_a_portion() {
    let bookmark = concat!(
        "<w:r><w:t>a</w:t></w:r>",
        r#"<w:bookmarkStart w:id="1" w:name="x"/><w:bookmarkEnd w:id="1"/>"#,
        "<w:r><w:t>b</w:t></w:r>",
    );
    assert_eq!(opens(bookmark), [true, true]);
    let field = concat!(
        "<w:r><w:t>a</w:t></w:r>",
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
        "<w:r><w:instrText> ADDIN X </w:instrText></w:r>",
        r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
        "<w:r><w:t>b</w:t></w:r>",
        r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        "<w:r><w:t>c</w:t></w:r><w:r><w:t>d</w:t></w:r>",
    );
    assert_eq!(opens(field), [true, true, true, false]);
}

#[test]
fn a_tab_divides_only_what_it_stands_between() {
    // L-PORTIONFIT erratum (`sonda626.py`): the text after a tab goes on into
    // the next run; a tab at the end of a run divides them.
    let run = |inner: &str| format!("<w:r>{inner}</w:r>");
    let text = "<w:t>a</w:t>";
    assert_eq!(
        opens(&(run(&format!("<w:tab/>{text}")) + &run(text))),
        [true, false]
    );
    assert_eq!(
        opens(&(run(&format!("{text}<w:tab/>")) + &run(text))),
        [true, true]
    );
}
