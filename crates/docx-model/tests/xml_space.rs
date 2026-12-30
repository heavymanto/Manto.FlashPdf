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

//! L-XMLSPACE (R-13, `sonda591.py`; carriers L4-48, L5-200): without
//! `xml:space="preserve"` the blanks at the ends of a `w:t` do not count.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, RunContent, parse};
use ooxml_pkg::Package;

/// What the runs of the first paragraph hold: "|" for a tab.
fn held(body: &str) -> String {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(body))).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("first block is not a paragraph");
    };
    let contents = paragraph.runs.iter().flat_map(|run| &run.content);
    contents
        .map(|content| match content {
            RunContent::Text(text) => text.as_str(),
            RunContent::Tab => "|",
            other => panic!("unexpected {other:?}"),
        })
        .collect()
}

fn between(attribute: &str, text: &str) -> String {
    held(&format!(
        "<w:p><w:r><w:t>A</w:t></w:r><w:r><w:t{attribute}>{text}</w:t></w:r><w:r><w:t>C</w:t></w:r></w:p>"
    ))
}

const PRESERVE: &str = r#" xml:space="preserve""#;

#[test]
fn the_blanks_at_the_ends_go_unless_preserved() {
    for text in ["  B ", "\tB\t", "\nB\r\n", "&#32;B&#32;", "<![CDATA[ B ]]>"] {
        assert_eq!(between("", text), "ABC", "{text:?}");
        assert_eq!(between(r#" xml:space="default""#, text), "ABC", "{text:?}");
    }
    assert_eq!(between("", "  "), "AC");
    assert_eq!(between(PRESERVE, "  B "), "A  B C");
    // Only the plain blanks: a space of another kind stays.
    assert_eq!(between("", "\u{a0} B\u{2003}"), "A\u{a0} B\u{2003}C");
}

#[test]
fn the_blanks_inside_read_as_spaces() {
    assert_eq!(between("", "B   B"), "AB   BC");
    assert_eq!(between("", "B\nB\tB"), "AB B BC");
    assert_eq!(between(PRESERVE, "\nB\n"), "A B C");
    assert_eq!(between(PRESERVE, "\tB\tB"), "A|B|BC");
}

#[test]
fn an_element_above_speaks_for_its_texts() {
    let run = "<w:r><w:t> B </w:t></w:r>";
    let end = "<w:r><w:t>C</w:t></w:r>";
    assert_eq!(held(&format!("<w:p{PRESERVE}>{run}{end}</w:p>")), " B C");
    let above = run.replace("<w:r>", &format!("<w:r{PRESERVE}>"));
    // What it says ends with it.
    assert_eq!(held(&format!("<w:p>{above}{run}{end}</w:p>")), " B BC");
    let inner = run.replace("<w:t>", r#"<w:t xml:space="default">"#);
    assert_eq!(held(&format!("<w:p{PRESERVE}>{inner}{end}</w:p>")), "BC");
}
