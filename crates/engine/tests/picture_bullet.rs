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

//! L1 tests of the law L-PICBULLET (R-05): a level with a picture bullet
//! draws the picture, 278 hundredths of a millimetre tall whatever the size
//! of the text, on the baseline and ten twips behind its position
//! (`TMP\confronto\sonde\sonda492.py`).

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// A bullet level whose picture is `width` x `height` points.
fn numbering(width: u32, height: u32, side: &str) -> String {
    format!(
        concat!(
            r#"<w:numbering xmlns:w="{}" xmlns:v="urn:schemas-microsoft-com:vml" "#,
            r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#,
            r#"<w:numPicBullet w:numPicBulletId="3"><w:pict>"#,
            r#"<v:shape style="width:{}pt;height:{}pt"><v:imagedata r:id="rId7"/></v:shape>"#,
            r#"</w:pict></w:numPicBullet>"#,
            r#"<w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:start w:val="1"/>"#,
            r#"<w:numFmt w:val="bullet"/><w:lvlText w:val="l"/><w:lvlPicBulletId w:val="3"/>"#,
            r#"<w:lvlJc w:val="{}"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"<w:rPr><w:sz w:val="60"/></w:rPr></w:lvl></w:abstractNum>"#,
            r#"<w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num></w:numbering>"#,
        ),
        support::W_NS,
        width,
        height,
        side
    )
}

const PPR: &str = r#"<w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>"#;

fn compose(numbering: &str, body: &str, media: Vec<u8>) -> Composed {
    let dir = TempDir::new("picture-bullet");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec::a4(&["Body text"])
        .with_extra_body(body)
        .with_numbering(numbering)
        .with_settings(&format!(
            r#"<w:settings xmlns:w="{}"><w:defaultTabStop w:val="720"/></w:settings>"#,
            support::W_NS
        ))
        .with_media("word/media/bullet.png", media);
    spec.part_rels.push((
        "word/numbering.xml".to_string(),
        concat!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
            r#"<Relationship Id="rId7" Target="media/bullet.png" "#,
            r#"Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"/>"#,
            r#"</Relationships>"#
        )
        .to_string(),
    ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn item(text: &str) -> String {
    format!(r#"<w:p>{PPR}<w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

/// Left edge, width and height of every picture, and the pens of its line.
fn bullets(composed: &Composed) -> Vec<([i32; 3], Vec<i32>)> {
    let lines = composed.document.pages.iter().flat_map(|page| &page.lines);
    lines
        .filter(|line| !line.images.is_empty())
        .map(|line| {
            let image = &line.images[0];
            (
                [image.x_tw, image.width_tw, image.height_tw].map(|length| length.get()),
                line.runs.iter().map(|run| run.x_tw.get()).collect(),
            )
        })
        .collect()
}

#[test]
fn the_picture_takes_the_place_of_the_sign() {
    // The margin is 720: the position 1080, the text 1440 plus the 2 twips
    // of every line.
    let png = || flat_png(6, 3, 2, 0x7B);
    for (width, height, side, expected) in [
        (11, 11, "left", [1090, 158, 158]),
        (20, 10, "left", [1090, 315, 158]),
        (255, 255, "left", [1090, 158, 158]),
        (11, 11, "center", [1001, 158, 158]),
        (11, 11, "right", [912, 158, 158]),
    ] {
        let composed = compose(&numbering(width, height, side), &item("Item"), png());
        assert_eq!(composed.decision, FallbackDecision::Convert);
        assert_eq!(bullets(&composed), vec![(expected, vec![1442])], "{side}");
    }
    // A picture wider than its zone pushes the text to the next stop.
    let wide = compose(&numbering(40, 10, "left"), &item("Item"), png());
    assert_eq!(bullets(&wide), vec![([1090, 630, 158], vec![2162])]);
}

#[test]
fn a_picture_bullet_works_in_a_cell() {
    let cell = format!(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc>{}</w:tc></w:tr></w:tbl><w:p/>"#,
        item("Item")
    );
    let composed = compose(&numbering(11, 11, "left"), &cell, flat_png(6, 3, 2, 0x7B));
    let found = bullets(&composed);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0[1..], [158, 158]);
}

#[test]
fn an_unreadable_picture_keeps_the_sign() {
    let composed = compose(
        &numbering(11, 11, "left"),
        &item("Item"),
        b"nothing".to_vec(),
    );
    assert!(bullets(&composed).is_empty());
    let FallbackDecision::Fallback(reasons) = &composed.decision else {
        panic!("the lost picture keeps its reason");
    };
    assert!(format!("{reasons:?}").contains("numbering"), "{reasons:?}");
    let item = composed.document.pages[0].lines.last().expect("the item");
    assert_eq!(item.runs.len(), 2, "the sign and the text");
}

#[test]
fn an_unused_picture_stays_out_of_the_document() {
    let plain = "<w:p><w:r><w:t>Plain</w:t></w:r></w:p>";
    for media in [flat_png(6, 3, 2, 0x7B), b"nothing".to_vec()] {
        let composed = compose(&numbering(11, 11, "left"), plain, media);
        assert!(composed.document.images.is_empty());
        assert_eq!(composed.decision, FallbackDecision::Convert);
    }
}
