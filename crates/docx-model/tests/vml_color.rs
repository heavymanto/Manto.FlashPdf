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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the VML colour suffix (L-SSIM-191): Word writes a
//! theme-colour hint after the hex value (`#1d70b8 [3204]`). The
//! parser must read the hex and ignore the bracketed index.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, RunContent};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> docx_model::Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    docx_model::parse(&package).expect("parse succeeds")
}

const SUFFIXED_STROKE_RECT: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r##"<v:rect id="Rectangle 3" style="position:absolute;margin-left:397.5pt;margin-top:2.05pt;width:448.7pt;height:708.45pt;visibility:visible;v-text-anchor:top" strokecolor="#1d70b8 [3204]">"##,
    r#"<v:textbox><w:txbxContent><w:p><w:r><w:t>Sidebar</w:t></w:r></w:p></w:txbxContent></v:textbox>"#,
    r#"</v:rect></w:pict></w:r></w:p>"#
);

/// The sidebar stroke keeps its declared blue: `#1d70b8` with the
/// `[3204]` hint dropped, not the black default.
#[test]
fn a_suffixed_strokecolor_keeps_its_declared_hex() {
    let document = parse_body(SUFFIXED_STROKE_RECT);
    let Block::Paragraph(paragraph) = document.sections[0].body.first().expect("one block") else {
        panic!("body starts with a paragraph");
    };
    let textbox = paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .find_map(|content| match content {
            RunContent::Textbox(textbox) => Some(textbox),
            _ => None,
        })
        .expect("the v:rect must carry a Textbox");

    let stroke = textbox.stroke.expect("the textbox must keep its stroke");
    assert_eq!((stroke.r, stroke.g, stroke.b), (0x1d, 0x70, 0xb8));
}
