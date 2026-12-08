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

//! L1 tests of the law L-VMLRECT (G3, verbale
//! `TMP/g3/diag-tbl/verbale.md` sezione B1): the typed VML shapes
//! `v:rect`/`v:roundrect` carry textboxes exactly like the `v:shape`
//! of T22f - the L5-204 PRISMA diagram and the L5-201 flow boxes
//! lose their whole text today (`Other(w:pict)`). A `v:group` nests
//! its members: each member textbox parses with its own geometry,
//! transformed from the group coordinate space (coordsize) into the
//! anchor space, inheriting the group's relative origins.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, Feature, RunContent, TextboxRelative};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> docx_model::Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    docx_model::parse(&package).expect("parse succeeds")
}

/// The L5-204 carrier shape (verbatim measures): a `v:rect` with an
/// absolute style, `filled="f"`, a stroke, and one content paragraph.
const RECT_PICT: &str = concat!(
    r##"<w:p><w:r><w:pict>"##,
    r#"<v:rect id="Rectangle 60" style="position:absolute;margin-left:44.05pt;margin-top:162.1pt;width:148.6pt;height:41.45pt;z-index:251658242;visibility:visible;v-text-anchor:middle" filled="f" strokecolor="black [3213]" strokeweight="1pt">"#,
    r#"<v:textbox><w:txbxContent><w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
    r#"<w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="18"/></w:rPr><w:t>Records screened</w:t></w:r></w:p></w:txbxContent>"#,
    r#"</v:textbox></v:rect></w:pict></w:r></w:p>"#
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

/// A `v:rect` with a textbox parses with the T22f law: the content
/// paragraph, the box geometry from the VML style, and no `w:pict`
/// fallback reason (the text no longer disappears).
#[test]
fn a_vml_rect_textbox_parses_with_content_and_geometry() {
    let document = parse_body(RECT_PICT);

    let Some(textbox) = body_textbox(&document) else {
        panic!("the v:rect pict must carry a Textbox, not lose its text");
    };

    // The content paragraph, with its direct props.
    assert_eq!(textbox.paragraphs.len(), 1, "one content paragraph");
    let content = &textbox.paragraphs[0];
    assert_eq!(content.runs.len(), 1);
    assert!(matches!(&content.runs[0].content[0],
        RunContent::Text(text) if text == "Records screened"));

    // The box geometry from the VML style (pt -> twips: x 20).
    assert_eq!(textbox.position.left_tw, 881, "margin-left 44.05pt");
    assert_eq!(textbox.position.top_tw, 3242, "margin-top 162.1pt");
    assert_eq!(textbox.position.width_tw, 2972, "width 148.6pt");
    assert_eq!(textbox.position.height_tw, 829, "height 41.45pt");

    // A modeled pict is no fallback reason.
    assert!(
        !document
            .unsupported_features()
            .iter()
            .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:pict")),
        "the v:rect textbox must not land in the unsupported list"
    );
}

/// The L5-201 carrier: a `v:roundrect` is a textbox under the same
/// law (the flow-diagram boxes carry the same content and style
/// shape as the rects).
#[test]
fn b_vml_roundrect_textbox_parses_like_a_rect() {
    let roundrect = RECT_PICT.replace("<v:rect ", "<v:roundrect ");
    let roundrect = roundrect.replace("</v:rect>", "</v:roundrect>");
    assert!(roundrect.contains("<v:roundrect "), "the tag is swapped");
    let document = parse_body(&roundrect);

    let Some(textbox) = body_textbox(&document) else {
        panic!("the v:roundrect pict must carry a Textbox");
    };
    assert_eq!(textbox.paragraphs.len(), 1, "one content paragraph");
    assert_eq!(textbox.position.width_tw, 2972, "width 148.6pt");
}

/// The L5-187 carrier: a `v:group` nests its members - each member
/// textbox parses with its own geometry, transformed from the group
/// coordinate space (`coordsize`) into the anchor space, inheriting
/// the group's relative origins (the members carry none of their
/// own). A member without a textbox contributes nothing.
#[test]
fn c_vml_group_collects_the_member_textboxes_with_transformed_geometry() {
    let group_pict = concat!(
        r##"<w:p><w:r><w:pict>"##,
        r##"<v:group id="Group 1" style="position:absolute;margin-left:100pt;margin-top:50pt;width:200pt;height:100pt;z-index:251658242;mso-position-horizontal-relative:text;mso-position-vertical-relative:page" coordsize="10000,5000">"##,
        r##"<v:rect id="Rectangle A" style="position:absolute;left:2500;top:1250;width:5000;height:2500" filled="f">"##,
        r#"<v:textbox><w:txbxContent><w:p><w:r><w:t>Four</w:t></w:r></w:p></w:txbxContent></v:textbox>"#,
        r#"</v:rect>"#,
        r##"<v:shape id="Graphic 2" style="position:absolute;top:10;width:9999;height:2520" fillcolor="#28285d" stroked="f"/>"##,
        r#"</v:group></w:pict></w:r></w:p>"#
    );
    let document = parse_body(group_pict);

    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("block 0 is a paragraph");
    };
    let textboxes: Vec<&docx_model::Textbox> = paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::Textbox(textbox) => Some(textbox),
            _ => None,
        })
        .collect();
    assert_eq!(
        textboxes.len(),
        1,
        "the one member with a textbox emits one Textbox, the bare graphic none"
    );
    let textbox = textboxes[0];

    // The group geometry: left 100pt = 2000tw, top 50pt = 1000tw,
    // size 4000x2000tw over a 10000x5000 coordsize - the member
    // scales at 0.4.
    assert_eq!(
        textbox.position.left_tw,
        3000,
        "group left 2000 + member 2500 x 0.4"
    );
    assert_eq!(
        textbox.position.top_tw,
        1500,
        "group top 1000 + member 1250 x 0.4"
    );
    assert_eq!(textbox.position.width_tw, 2000, "member 5000 x 0.4");
    assert_eq!(textbox.position.height_tw, 1000, "member 2500 x 0.4");

    // The member inherits the group's relative origins (it declares
    // none of its own).
    assert_eq!(textbox.position.h_relative, TextboxRelative::Text);
    assert_eq!(textbox.position.v_relative, TextboxRelative::Page);

    // The member's own text.
    assert_eq!(textbox.paragraphs.len(), 1);
    assert!(matches!(&textbox.paragraphs[0].runs[0].content[0],
        RunContent::Text(text) if text == "Four"));

    assert!(
        !document
            .unsupported_features()
            .iter()
            .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:pict")),
        "a group with a member textbox is no fallback reason"
    );
}
