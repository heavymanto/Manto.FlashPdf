// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-DIAG-136 (G3, law L-VMLINSET-UNITS): the VML `v:textbox inset`
//! attribute carries millimetre and inch measures as well as points
//! and pixels. Word writes `inset="2.53958mm,..."` (the default
//! 144 tw) in the Fallback branch of an `mc:AlternateContent` whose
//! Choice is a `wps` shape. The parser read those measures as EMU
//! integers, `parse::<i64>` failed and the inset collapsed to 0.
//! The Choice's `lIns`/`rIns` must reach the box as well.

mod common;

use common::docx_bytes;
use docx_model::{Block, RunContent};
use ooxml_pkg::Package;

fn anchored_alternate(inset: &str, choice_lr: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>0</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="635000"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Shape1"/>"#,
            r#"<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
            r#"<wps:txbx><w:txbxContent><w:p><w:r><w:t>Choice text</w:t></w:r></w:p></w:txbxContent></wps:txbx>"#,
            r#"<wps:bodyPr {choice_lr}/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice>"#,
            r#"<mc:Fallback><w:pict><v:shape style="position:absolute;margin-left:0;width:100pt;height:50pt"><v:textbox inset="{inset}"><w:txbxContent><w:p><w:r><w:t>Fallback text</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback>"#,
            r#"</mc:AlternateContent></w:r></w:p>"#,
        ),
        inset = inset,
        choice_lr = choice_lr,
    )
}

fn wrap_body(inner: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" "#,
            r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
            r#"xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" "#,
            r#"xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" "#,
            r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" "#,
            r#"xmlns:v="urn:schemas-microsoft-com:vml" mc:Ignorable="wps">"#,
            r#"<w:body>{inner}<w:sectPr/></w:body></w:document>"#,
        ),
        inner = inner,
    )
}

fn inset_left_of_first_textbox(inset: &str, choice_lr: &str) -> i32 {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(&anchored_alternate(
        inset, choice_lr,
    ))))
    .expect("package opens");
    let document = docx_model::parse(&package).expect("parse succeeds");
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("block 0 is a paragraph");
    };
    for run in &paragraph.runs {
        for content in &run.content {
            if let RunContent::Textbox(textbox) = content {
                return textbox.position.inset_left_tw;
            }
        }
    }
    panic!("no textbox parsed");
}

#[test]
fn vml_inset_in_millimetres_reads_the_word_default_144_tw() {
    assert_eq!(
        inset_left_of_first_textbox("2.53958mm,2.53958mm,2.53958mm,2.53958mm", ""),
        144
    );
}

#[test]
fn vml_inset_in_inches_reads_one_inch_as_1440_tw() {
    assert_eq!(inset_left_of_first_textbox("1in,1in,1in,1in", ""), 1440);
}

#[test]
fn choice_lins_reaches_the_box_when_the_fallback_carries_the_text() {
    assert_eq!(
        inset_left_of_first_textbox("0,0,0,0", r#"lIns="91440""#),
        144
    );
}
