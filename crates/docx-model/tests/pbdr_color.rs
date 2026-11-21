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

//! L1 tests of the bottom-border color channel (task T12c, I-02
//! amendment ratified 12 Nov 2026): the `w:color` attribute of
//! `w:pBdr/w:bottom`, parsed with the run-color law D7 (R-01
//! par. 4.5): `w:val` wins, `auto` and a bare `w:themeColor` leave
//! the color undeclared - counted, never silent. The corpus
//! declares `w:color="4F81BD" w:themeColor="accent1"` on every
//! Title border (census `TMP\t12c\passo0\pbdr-census.txt`: 78/78
//! documents, zero direct pBdr).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Block, BorderBottom, Color, Document};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn border(document: &Document) -> &BorderBottom {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("block 0 is not a paragraph");
    };
    paragraph
        .props
        .border_bottom
        .as_ref()
        .expect("the bottom border parses")
}

fn skipped_color_count(document: &Document) -> Option<usize> {
    document
        .skipped_elements()
        .iter()
        .find(|element| element.element == "w:pBdr/w:bottom/w:color")
        .map(|element| element.count)
}

#[test]
fn border_color_val_wins_over_the_theme_color() {
    // D7: an explicit `w:val` wins even when `w:themeColor` sits
    // next to it - the shape every corpus Title border has.
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4" w:color="4F81BD" w:themeColor="accent1"/></w:pBdr></w:pPr></w:p>"#,
    );
    assert_eq!(
        border(&document).color,
        Some(Color {
            r: 0x4F,
            g: 0x81,
            b: 0xBD
        })
    );
    assert_eq!(skipped_color_count(&document), None);
}

#[test]
fn border_color_auto_is_undeclared() {
    // D7: `auto` is the Word default (black), not a color to carry.
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4" w:color="auto"/></w:pBdr></w:pPr></w:p>"#,
    );
    assert_eq!(border(&document).color, None);
    assert_eq!(skipped_color_count(&document), Some(1));
}

#[test]
fn border_color_theme_without_val_is_undeclared() {
    // D7: a color declared only through `w:themeColor` leaves the
    // color undeclared - the border still parses (it feeds the
    // vertical geometry), only the color stays `None`.
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4" w:themeColor="accent1"/></w:pBdr></w:pPr></w:p>"#,
    );
    let parsed = border(&document);
    assert_eq!(parsed.style, docx_model::BorderStyle::Single);
    assert_eq!(parsed.color, None);
    assert_eq!(skipped_color_count(&document), Some(1));
}

#[test]
fn border_color_invalid_hex_is_undeclared() {
    // Same law as the run colors: an unparsable value is counted,
    // never silent - the border itself survives.
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4" w:color="NOTHEX"/></w:pBdr></w:pPr></w:p>"#,
    );
    assert_eq!(border(&document).color, None);
    assert_eq!(skipped_color_count(&document), Some(1));
}

#[test]
fn border_without_color_attribute_is_simply_none() {
    // No `w:color` and no `w:themeColor`: the Word default (black)
    // applies - nothing to count, the border is just colorless.
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4"/></w:pBdr></w:pPr></w:p>"#,
    );
    assert_eq!(border(&document).color, None);
    assert_eq!(skipped_color_count(&document), None);
}
