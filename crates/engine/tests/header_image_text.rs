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
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L-HFIMGTEXT (R-30, `sonda527.py`, L4-129): in a header or a footer
//! the inline images and the text of one paragraph share the line.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// The corpus styles of the T20a fixture (docDefaults Probe 11 pt,
/// after=0).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One `wp:inline` drawing run, extent 720 x 360 tw.
fn inline_run() -> &'static str {
    concat!(
        r#"<w:r><w:drawing>"#,
        r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
        r#"<wp:extent cx="457200" cy="228600"/>"#,
        r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
        r#"<wp:docPr id="3" name="logo"/>"#,
        r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
        r#"<pic:pic>"#,
        r#"<pic:nvPicPr><pic:cNvPr id="3" name="l.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
        r#"<pic:blipFill><a:blip r:embed="rIdL"/>"#,
        r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
        r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="457200" cy="228600"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
        r#"</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#,
    )
}

/// A header of one paragraph with these runs.
fn header_xml(ppr: &str, runs: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:hdr xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<w:p><w:pPr>{}</w:pPr>{}</w:p></w:hdr>"#,
        ),
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        ppr,
        runs,
    )
}

/// The header image relationship (rIdL -> media/image1.png).
fn header_rels() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rIdL" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>"#,
        r#"</Relationships>"#,
    )
    .to_string()
}

fn text(word: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{word}</w:t></w:r>"#)
}

/// Page 1 of a document whose header holds these runs, over one body line.
fn compose(dir: &TempDir, mode: u32, ppr: &str, runs: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec::a4(&["corpo"])
        .with_styles(&styles())
        .with_settings(&format!(
            concat!(
                r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting w:name="compatibilityMode" "#,
                r#"w:uri="http://schemas.microsoft.com/office/word" w:val="{}"/>"#,
                r#"</w:compat></w:settings>"#
            ),
            support::W_NS,
            mode
        ))
        .with_sectpr(concat!(
            r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/>"#,
            r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="100" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
        ));
    spec.hf_parts
        .push(("word/header1.xml".to_string(), header_xml(ppr, runs)));
    spec.header_refs.push("header1.xml".to_string());
    spec.part_rels
        .push(("word/header1.xml".to_string(), header_rels()));
    spec.media.push((
        "word/media/image1.png".to_string(),
        flat_png(10, 5, 2, 0x42),
    ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
}

/// The baselines of the page, the left edges of the texts of the header
/// and the ones of its images.
fn seats(ppr: &str, runs: &str) -> (Vec<i32>, Vec<i32>, Vec<i32>) {
    seats_in(14, ppr, runs)
}

fn seats_in(mode: u32, ppr: &str, runs: &str) -> (Vec<i32>, Vec<i32>, Vec<i32>) {
    let dir = TempDir::new("header-image-text");
    let composed = compose(&dir, mode, ppr, runs);
    let page = &composed.document.pages[0];
    let lines: Vec<_> = page
        .lines
        .iter()
        .filter(|l| !l.runs.is_empty() || !l.images.is_empty())
        .collect();
    let header = &lines[..lines.len() - 1];
    (
        lines.iter().map(|line| line.baseline_tw.get()).collect(),
        header
            .iter()
            .flat_map(|line| line.runs.iter().map(|run| run.x_tw.get()))
            .collect(),
        page.lines
            .iter()
            .flat_map(|line| line.images.iter().map(|image| image.x_tw.get()))
            .collect(),
    )
}

#[test]
fn the_text_stands_beside_the_image() {
    // The image, 720 by 360, stands on the baseline of the text.
    let (baselines, texts, images) = seats("", &(inline_run().to_string() + &text("word")));
    assert_eq!(baselines.len(), 2, "one line in the header, one below");
    assert_eq!(baselines[0], 720);
    assert_eq!(images, [720]);
    assert!((texts[0] - 1440).abs() <= 2, "{texts:?}");
}

#[test]
fn an_image_follows_the_text_and_the_text_goes_on() {
    let runs = text("word") + inline_run() + &text("word");
    let (baselines, texts, images) = seats("", &runs);
    assert_eq!(baselines.len(), 2);
    let width = images[0] - 720;
    assert!(width > 200, "the image stands after the word: {images:?}");
    assert!((texts[1] - 1440 - width).abs() <= 2, "{texts:?}");
}

#[test]
fn the_alignment_moves_the_whole_row() {
    let runs = inline_run().to_string() + &text("word");
    let (_, texts, images) = seats(r#"<w:jc w:val="right"/>"#, &runs);
    assert!(images[0] > 8000, "{images:?}");
    assert!((texts[0] - images[0] - 720).abs() <= 2, "{texts:?}");
}

#[test]
fn the_side_distances_take_no_room_beside_the_text() {
    // L-IMGDIST (R-30, probe 529).
    let near = inline_run().to_string() + &text("word");
    let far = near.replace(r#"distL="0" distR="0""#, r#"distL="114300" distR="228600""#);
    assert_ne!(far, near);
    let ppr = r#"<w:jc w:val="center"/>"#;
    assert_eq!(seats(ppr, &far), seats(ppr, &near));
}

#[test]
fn the_images_of_a_header_stand_at_the_tab_stops() {
    // L-HFTABIMG (R-30, probe 530, L4-71): the images, 720 wide, start at
    // the margin, sit across the center stop and end at the right one, all
    // on one line.
    let ppr = concat!(
        r#"<w:tabs><w:tab w:val="center" w:pos="4536"/>"#,
        r#"<w:tab w:val="right" w:pos="9072"/></w:tabs>"#
    );
    let tab = "<w:r><w:tab/></w:r>";
    let image = inline_run();
    let (baselines, _, images) = seats(ppr, &[image, tab, image, tab, image].concat());
    assert_eq!(baselines.len(), 2, "one line in the header, one below");
    assert_eq!(images, [720, 720 + 4536 - 360, 720 + 9072 - 720]);
    // Texts and images take the stops alike.
    let word = text("word");
    let (baselines, texts, images) = seats(ppr, &[&word, tab, image, tab, &word].concat());
    assert_eq!(baselines.len(), 2);
    assert_eq!(images, [720 + 4536 - 360]);
    assert!(texts.iter().any(|x| (9300..9792).contains(x)), "{texts:?}");
}

#[test]
fn a_tab_past_the_margin_goes_on_below_in_mode_15_only() {
    // L-HFTABIMG (R-30, probe 532): the text box is 10466 wide, the last
    // image ends at 10400 and no default stop is left before the margin.
    let ppr = r#"<w:tabs><w:tab w:val="right" w:pos="10400"/></w:tabs>"#;
    let tab = "<w:r><w:tab/></w:r>";
    let image = inline_run();
    let plain = [image, tab, image].concat();
    let tail = [image, tab, image, tab].concat();
    let word = [&tail, text("word").as_str()].concat();
    let body = |mode: u32, runs: &str| *seats_in(mode, ppr, runs).0.last().unwrap();
    assert_eq!(body(14, &tail), body(14, &plain));
    assert!(body(15, &tail) > body(15, &plain));
    let (_, texts, images) = seats_in(15, ppr, &word);
    assert_eq!(images, [720, 720 + 10400 - 720]);
    assert!(
        texts[0] < 11120,
        "the word is below, at the right stop: {texts:?}"
    );
    let (baselines, texts, _) = seats_in(14, ppr, &word);
    assert_eq!(baselines.len(), 2);
    assert!(
        texts[0] > 11120,
        "the word stays past the margin: {texts:?}"
    );
}
