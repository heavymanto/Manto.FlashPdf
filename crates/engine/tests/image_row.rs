// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-IMGROW (R-30): the inline images of one paragraph stand side by side
//! on one baseline while the sum of their widths fits the line, and the
//! alignment moves the row as a whole. LibreOffice probe
//! `TMP\\confronto\\sonde\\sonda60.py`; carriers L5-202, L5-203.
//!
//! The text area starts at 1000 tw and is 9906 tw wide.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// One inline image, sizes in twips.
fn image(width: i32, height: i32) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="{0}" cy="{1}"/><wp:docPr id="1" name="I"/><a:graphic>"#,
            r#"<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="i.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="rIdMedia1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{0}" cy="{1}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        ),
        width * 635,
        height * 635
    )
}

/// The `(left, baseline)` of every image of one paragraph, in twips, the
/// baselines from the first one.
fn row(alignment: &str, sizes: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let dir = TempDir::new("image-row");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles).with_sectpr(concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
    ));
    let images: String = sizes.iter().map(|&(w, h)| image(w, h)).collect();
    spec.extra_body = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="{alignment}"/></w:pPr>{images}</w:p>"#
    );
    spec.media = vec![("word/media/image1.png".to_string(), flat_png(2, 2, 2, 200))];
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let placed: Vec<(i32, i32)> = composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| {
            line.images
                .iter()
                .map(|image| (image.x_tw.get(), line.baseline_tw.get()))
        })
        .collect();
    let first = placed[0].1;
    placed.into_iter().map(|(x, y)| (x, y - first)).collect()
}

const THREE: [(i32, i32); 3] = [(2000, 900), (3000, 600), (1500, 1200)];

#[test]
fn the_images_share_one_line() {
    assert_eq!(row("left", &THREE), [(1000, 0), (3000, 0), (6000, 0)]);
}

#[test]
fn the_alignment_moves_the_whole_row() {
    assert_eq!(row("center", &THREE), [(2703, 0), (4703, 0), (7703, 0)]);
    assert_eq!(row("right", &THREE), [(4406, 0), (6406, 0), (9406, 0)]);
}

#[test]
fn the_row_ends_where_the_line_is_full() {
    assert_eq!(
        row("left", &[(5000, 900), (4906, 900)]),
        [(1000, 0), (6000, 0)]
    );
    assert_eq!(
        row("left", &[(5000, 900), (4920, 900)]),
        [(1000, 0), (1000, 900)]
    );
    // Two rows of two, each centred.
    let four = [(4000, 900), (4000, 700), (4000, 500), (4000, 300)];
    assert_eq!(
        row("center", &four),
        [(1953, 0), (5953, 0), (1953, 500), (5953, 500)]
    );
}

#[test]
fn the_blanks_between_two_header_images_keep_their_width() {
    // L4-074: 68 blanks push the second logo to the right. Ten blanks at
    // 11 pt measure 10 x 55 tw; the ones after the last image count nothing.
    let dir = TempDir::new("image-row-blanks");
    dir.write(
        "Probe.ttf",
        &ttf(&FaceSpec::probe().with_glyph('\u{a0}', 250)),
    );
    let blanks = |count: usize| {
        format!(
            concat!(
                r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/></w:rPr>"#,
                r#"<w:t xml:space="preserve">{}</w:t></w:r>"#
            ),
            " ".repeat(count)
        )
    };
    let mut spec = DocxSpec::a4(&["AB"]).with_sectpr(concat!(
        r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/>"#,
        r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="2000" w:right="1000""#,
        r#" w:bottom="1000" w:left="1000" w:header="400" w:footer="400"/></w:sectPr>"#
    ));
    spec.hf_parts.push((
        "word/header1.xml".to_string(),
        format!(
            concat!(
                r#"<w:hdr xmlns:w="{}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#,
                r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
                r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
                r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
                r#"<w:p>{}{}{}{}</w:p></w:hdr>"#
            ),
            support::W_NS,
            image(2000, 900),
            blanks(10),
            image(1500, 600),
            blanks(3)
        ),
    ));
    spec.header_refs.push("header1.xml".to_string());
    spec.part_rels.push((
        "word/header1.xml".to_string(),
        concat!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
            r#"<Relationship Id="rIdMedia1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>"#,
            r#"</Relationships>"#
        )
        .to_string(),
    ));
    spec.media = vec![("word/media/image1.png".to_string(), flat_png(2, 2, 2, 200))];
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lefts: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| line.images.iter().map(|image| image.x_tw.get()))
        .collect();
    assert_eq!(lefts, [1000, 3550]);
}

#[test]
fn a_cell_image_reads_the_line_spacing_of_the_table_style() {
    // L2-039: the defaults say 1.15, the table style says single. The text
    // below the image opens right under it: its ascent is 176.
    let dir = TempDir::new("image-row-cell");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults><w:style w:type="table" w:styleId="Grid"><w:name w:val="Grid"/>"#,
            r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:style></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles);
    spec.extra_body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grid"/><w:tblW w:w="5000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="5000" w:type="dxa"/></w:tcPr><w:p>{}</w:p>"#,
            r#"<w:p><w:r><w:t>AB</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/>"#
        ),
        image(2000, 900)
    );
    spec.media = vec![("word/media/image1.png".to_string(), flat_png(2, 2, 2, 200))];
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let image = lines.iter().find(|line| !line.images.is_empty());
    let text = lines.iter().find(|line| !line.runs.is_empty());
    let baseline = |line: Option<&pdf_out::RenderLine>| line.expect("placed").baseline_tw.get();
    assert_eq!(baseline(text) - baseline(image), 176);
}

/// One cell paragraph of `text` and an image `width` x 500 tw: the
/// `(left, baseline)` of the image and the baseline of every text line.
fn text_then_image(alignment: &str, text: &str, width: i32) -> ((i32, i32), Vec<i32>) {
    let dir = TempDir::new("image-row-text");
    dir.write(
        "Probe.ttf",
        &ttf(&FaceSpec::probe().with_glyph('\u{a0}', 250)),
    );
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles);
    spec.extra_body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="5000" w:type="dxa"/></w:tcPr><w:p><w:pPr>"#,
            r#"<w:jc w:val="{}"/></w:pPr><w:r><w:t xml:space="preserve">{}</w:t></w:r>{}</w:p>"#,
            r#"</w:tc></w:tr></w:tbl><w:p/>"#
        ),
        alignment,
        text,
        image(width, 500)
    );
    spec.media = vec![("word/media/image1.png".to_string(), flat_png(2, 2, 2, 200))];
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let picture = lines
        .iter()
        .find_map(|line| Some((line.images.first()?.x_tw.get(), line.baseline_tw.get())));
    let texts = lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get())
        .collect();
    (picture.expect("the image is placed"), texts)
}

#[test]
fn an_image_after_the_text_of_a_cell_stays_on_its_line() {
    // L-IMGAFTER (R-30, the real L4-086): the image stands on the baseline
    // of the text, right after it; the blanks before it keep their width.
    let (near, text) = text_then_image("left", "AB", 1000);
    assert_eq!(text.len(), 1);
    assert_eq!(near.1, text[0], "one baseline");
    let (spaced, _) = text_then_image("left", "AB  ", 1000);
    assert_eq!(spaced.0 - near.0, 110, "two blanks of 55 tw");
    // An image wider than the room left opens its own line.
    let (wide, text) = text_then_image("left", "AB", 4780);
    assert!(wide.0 < near.0, "back to the left edge");
    assert!(wide.1 > text[0]);
}

/// The pictures (x, baseline) and the texts (x, baseline) of a paragraph of
/// the body and of the one behind it.
type Placed = (Vec<(i32, i32)>, Vec<(i32, i32)>);

fn body(alignment: &str, runs: &str) -> Placed {
    let dir = TempDir::new("image-body-text");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles).with_sectpr(concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
    ));
    spec.extra_body = format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="{}"/></w:pPr>{}</w:p>"#,
            r#"<w:p><w:r><w:t>BB</w:t></w:r></w:p>"#
        ),
        alignment, runs
    );
    spec.media = vec![("word/media/image1.png".to_string(), flat_png(2, 2, 2, 200))];
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let pictures = lines.iter().flat_map(|line| {
        let images = line.images.iter();
        images.map(|image| (image.x_tw.get(), line.baseline_tw.get()))
    });
    let texts = lines.iter().filter(|line| !line.runs.is_empty());
    (
        pictures.collect(),
        texts
            .map(|l| (l.runs[0].x_tw.get(), l.baseline_tw.get()))
            .collect(),
    )
}

#[test]
fn an_image_after_the_text_of_the_body_stays_on_its_line() {
    // L-IMGAFTER (R-30, `sonda392.py`).
    let run = |text: &str| format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let (alone, behind) = body("left", &image(1000, 2000));
    let (spaced, after) = body("left", &(run(" ") + &image(1000, 2000)));
    assert_eq!(spaced[0].1, alone[0].1, "the blank opens no line");
    assert_eq!(spaced[0].0 - alone[0].0, 55, "and keeps its width");
    assert_eq!(after.last(), behind.last(), "nor makes the line taller");

    let (near, text) = body("left", &(run("AB") + &image(1000, 2000)));
    assert_eq!((text.len(), text[0].1), (2, near[0].1), "one baseline");
    // The two share the shift of the paragraph.
    let gap = near[0].0 - text[0].0;
    for alignment in ["center", "right"] {
        let (moved, text) = body(alignment, &(run("AB") + &image(1000, 2000)));
        assert_eq!((text.len(), text[0].1), (2, moved[0].1));
        assert!(
            (moved[0].0 - text[0].0 - gap).abs() <= 2,
            "{moved:?} {text:?}"
        );
        assert!(text[0].0 > 5000, "{text:?}");
    }
    // A member of a VML group stays where it was: the line belongs to the
    // whole group (the real L5-187, declared lacuna).
    let member = concat!(
        r##"<w:r><w:pict><v:group style="width:50pt;height:100pt" coordsize="1000,2000">"##,
        r##"<v:shape style="left:0;top:0;width:1000;height:2000">"##,
        r##"<v:imagedata r:id="IMAGE"/></v:shape></v:group></w:pict></w:r>"##
    );
    let id = image(1, 1);
    let id = id
        .split("r:embed=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next());
    let member = member.replace("IMAGE", id.expect("the picture has a relationship"));
    let (grouped, _) = body("left", &(run(" ") + &member));
    assert!(grouped[0].1 > alone[0].1, "{grouped:?}");
    // Without room the image opens its own line, as before.
    let (wide, text) = body("left", &(run("AB") + &image(9800, 2000)));
    assert!(wide[0].1 > text[0].1);
    assert_eq!(wide[0].0, alone[0].0);
}

#[test]
fn text_blanks_and_images_stand_in_a_row() {
    // L-IMGFLOW (R-30, `sonda410.py`, the real L6-234): everything keeps its
    // width and the alignment moves the whole row.
    let run = |text: &str| format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let small = image(1000, 800);
    let large = image(2000, 1500);
    let near = |a: i32, b: i32| (a - b).abs() <= 3;
    let (alone, _) = body("left", &small);
    let left = alone[0].0;
    // Blanks between two images.
    let (pair, _) = body("left", &format!("{small}{}{large}", run("   ")));
    assert_eq!(pair[0].1, pair[1].1, "one line");
    assert!(near(pair[1].0 - left, 1000 + 165), "{pair:?}");
    // Text, image, blanks, image, text.
    let mixed = format!("{}{small}{}{large}{}", run("AB "), run("   "), run(" AB"));
    let (first, texts) = body("left", &mixed);
    let text_tw = first[0].0 - left;
    assert!(text_tw > 55, "{first:?}");
    assert!(near(first[1].0 - first[0].0, 1000 + 165), "{first:?}");
    assert_eq!(first[0].1, first[1].1, "one line");
    assert_eq!(texts[0].1, first[0].1, "one baseline");
    let width_tw = 2 * text_tw + 1000 + 165 + 2000;
    for (alignment, share) in [("center", 2), ("right", 1)] {
        let (moved, _) = body(alignment, &mixed);
        let shift_tw = (9906 - width_tw) / share;
        assert!(near(moved[0].0 - first[0].0, shift_tw), "{moved:?}");
        assert!(near(moved[1].0 - first[1].0, shift_tw), "{moved:?}");
        // An image with the text behind it moves by the whole line too.
        let (led, _) = body(alignment, &format!("{small}{}", run(" AB")));
        let shift_tw = (9906 - 1000 - text_tw) / share;
        assert!(near(led[0].0 - left, shift_tw), "{led:?}");
    }
    // An image behind the text that follows another one.
    let (three, _) = body("left", &format!("{small}{}{large}", run("AB ")));
    assert_eq!(three[0].1, three[1].1, "{three:?}");
    assert!(near(three[1].0 - left, 1000 + text_tw), "{three:?}");
}
