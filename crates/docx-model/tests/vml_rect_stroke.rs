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

//! L1 tests of the law L-VMLRECT-STROKE (DIAG-282, L4-113 consent form):
//! an unfilled, empty `v:rect` whose `strokecolor` carries the CSS
//! keyword plus a theme index (`black [3213]`) is a painted outline.
//! The keyword was read by the hex-only colour parser, so the stroke
//! fell to `None` and `finish_shape` dropped the frame - the golden
//! draws the box (a 1 pt black rectangle at the body), we drew nothing.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, RunContent};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> docx_model::Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    docx_model::parse(&package).expect("parse succeeds")
}

const EMPTY_OUTLINE_PICT: &str = concat!(
    r#"<w:p><w:r><w:pict><v:rect id="Rectangle 1" "#,
    r#"style="position:absolute;margin-left:0;margin-top:25.3pt;width:457.85pt;height:213.3pt;"#,
    r#"mso-position-vertical-relative:text" filled="f" strokecolor="black [3213]" strokeweight="1pt"/>"#,
    r#"</w:pict></w:r></w:p>"#
);

fn body_textbox(document: &docx_model::Document) -> Option<&docx_model::Textbox> {
    let Block::Paragraph(paragraph) = document.sections[0].body.first()? else {
        return None;
    };
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .find_map(|content| match content {
            RunContent::Textbox(textbox) => Some(textbox),
            _ => None,
        })
}

/// The empty outlined rect is painted: a `Textbox` carries the black
/// stroke and the 1 pt weight, the keyword resolved without its theme
/// index.
#[test]
fn empty_rect_with_keyword_stroke_is_painted_black() {
    let document = parse_body(EMPTY_OUTLINE_PICT);
    let textbox = body_textbox(&document).expect("the outlined rect must paint a box");
    let stroke = textbox.stroke.expect("the keyword stroke must resolve");
    assert_eq!((stroke.r, stroke.g, stroke.b), (0, 0, 0));
    assert_eq!(textbox.stroke_width_tw, 20);
}
