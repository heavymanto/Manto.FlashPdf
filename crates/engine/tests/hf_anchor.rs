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

//! L1 tests of the anchored (wrapNone) image inside a header part
//! (task T28x-g, the 7 commercial letters: the 4 that lose their
//! letterhead logo carry it as `wp:anchor` while the 3 that keep it
//! carry `wp:inline`; laws measured black-box on the LO golden
//! master, `TMP\t28\t28x\anchorlaw*_probe` - ratifica differita):
//!
//! - H `relativeFrom="margin"`: x = page left margin + posOffset
//!   (`wp:align left` reads as offset 0);
//! - V `relativeFrom="paragraph"`: y = the ANCHOR PARAGRAPH's top +
//!   posOffset, where the first paragraph's top is the header
//!   anchor (`w:header`) and every preceding paragraph contributes
//!   its line step (empty paragraphs count);
//! - the image renders on EVERY page carrying that header, in front
//!   of the text unless `behindDoc`;
//! - a footer anchor follows the SAME placement laws (G3 lotto 30,
//!   law HF-FOOTER-IMG - errata of this suite's old "footer keeps
//!   the honest reason" pin: the L4-118/L5-202 goldens measure the
//!   footer twin, see `hf_footer_img.rs`); any other relative
//!   origin keeps the honest `image in header/footer` reason
//!   (unmeasured, declared lacuna).

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::RenderImage;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// The corpus styles of the T20a fixture (docDefaults Probe 11 pt,
/// after=0, an empty default paragraph style).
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

/// One `wp:anchor` + `wrapNone` drawing run: H margin + `off_h` tw,
/// V paragraph + `off_v` tw, extent 720 x 360 tw.
fn anchor_run(off_h: i32, off_v: i32) -> String {
    const CX: i64 = 457200; // 720 tw
    const CY: i64 = 228600; // 360 tw
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="margin"><wp:posOffset>{}</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>{}</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="{}" cy="{}"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:wrapNone/>"#,
            r#"<wp:docPr id="1" name="logo"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="l.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="rIdL"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{}" cy="{}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#,
        ),
        off_h * 635,
        off_v * 635,
        CX,
        CY,
        CX,
        CY,
    )
}

/// A header part whose first paragraph carries "HH" and (optionally)
/// the anchor; `second_paragraph_anchor` moves the drawing to its
/// own second paragraph.
fn header_xml(anchor: Option<&str>, second_paragraph_anchor: bool) -> String {
    let drawing = anchor.unwrap_or("");
    let (p1, p2) = if second_paragraph_anchor {
        (
            r#"<w:p><w:r><w:t>HH</w:t></w:r></w:p>"#.to_string(),
            format!("<w:p>{drawing}</w:p>"),
        )
    } else {
        (
            format!(r#"<w:p><w:r><w:t>HH</w:t></w:r>{drawing}</w:p>"#),
            String::new(),
        )
    };
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:hdr xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            "{}{}</w:hdr>",
        ),
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        p1,
        p2,
    )
}

/// The header's image relationship (rIdL -> media/image1.png).
fn header_rels() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rIdL" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>"#,
        r#"</Relationships>"#,
    )
    .to_string()
}

/// A footer part carrying the same anchor (the unmeasured half).
fn footer_xml(anchor: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:ftr xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<w:p><w:r><w:t>FF</w:t></w:r>{}</w:p></w:ftr>"#,
        ),
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        anchor,
    )
}

fn sectpr(header: bool) -> String {
    let reference = if header {
        r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#
    } else {
        r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#
    };
    format!(
        concat!(
            r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1440" w:right="720" w:bottom="1440" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
        ),
        reference,
    )
}

/// Two pages of body ("HH" words), the given part, its rels and the
/// anchor placement.
fn compose_fixture(dir: &TempDir, header: bool, part_xml: &str, part_rels: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body: Vec<&str> = (0..150).map(|_| "corpo").collect();
    let mut spec = DocxSpec::a4(&body)
        .with_styles(&styles())
        .with_sectpr(&sectpr(header));
    spec.hf_parts.push((
        if header {
            "word/header1.xml"
        } else {
            "word/footer1.xml"
        }
        .to_string(),
        part_xml.to_string(),
    ));
    if header {
        spec.header_refs.push("header1.xml".to_string());
    } else {
        spec.footer_refs.push("footer1.xml".to_string());
    }
    spec.part_rels.push((
        if header {
            "word/header1.xml"
        } else {
            "word/footer1.xml"
        }
        .to_string(),
        part_rels.to_string(),
    ));
    spec.media.push((
        "word/media/image1.png".to_string(),
        flat_png(10, 5, 2, 0x42),
    ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn anchored_header_image_renders_on_every_page_at_the_margin_law() {
    // The laws: H = left margin (720) + 144 = 864; the anchor sits
    // in the FIRST paragraph, whose top is the header anchor (360),
    // so V = 360 - 144 = 216. Every page of the section carries the
    // image; the document converts (no honest reason).
    let dir = TempDir::new("hf-anchor-p1");
    let composed = compose_fixture(
        &dir,
        true,
        &header_xml(Some(&anchor_run(144, -144)), false),
        &header_rels(),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a wrapNone header anchor is no reason"
    );
    assert!(composed.document.pages.len() >= 2, "two body pages");
    let expected = RenderImage {
        image: 0,
        x_tw: mantoconvert_units::Twips::new(864),
        width_tw: mantoconvert_units::Twips::new(720),
        height_tw: mantoconvert_units::Twips::new(360),
        y_tw: mantoconvert_units::Twips::new(216),
        floating: true,
        behind_doc: false,
        crop: None,
    };
    for page in &composed.document.pages {
        assert_eq!(
            page.anchored_images,
            vec![expected.clone()],
            "every page carries the header logo at the law position"
        );
    }
}

#[test]
fn the_anchor_paragraph_top_moves_with_the_preceding_lines() {
    // The anchor in the SECOND paragraph: its top = the header
    // anchor + the first paragraph's line step, so the image sits
    // one line lower than the first-paragraph twin.
    let dir = TempDir::new("hf-anchor-p2");
    let composed = compose_fixture(
        &dir,
        true,
        &header_xml(Some(&anchor_run(144, -144)), true),
        &header_rels(),
    );
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let p1 = {
        let dir = TempDir::new("hf-anchor-p1-ctrl");
        compose_fixture(
            &dir,
            true,
            &header_xml(Some(&anchor_run(144, -144)), false),
            &header_rels(),
        )
    };
    let y2 = composed.document.pages[0].anchored_images[0].y_tw.get();
    let y1 = p1.document.pages[0].anchored_images[0].y_tw.get();
    assert!(
        y2 > y1,
        "the second-paragraph anchor sits below the first (y2={y2}, y1={y1})"
    );
    assert_eq!(
        y2 - y1,
        220,
        "the R-04 boundary step between the paragraphs (D_HH + A_pilcrow, after=before=0)"
    );
}

#[test]
fn a_footer_anchor_renders_at_the_footer_paragraph_law() {
    // ERRATA (G3 lotto 30, law HF-FOOTER-IMG): this test pinned the
    // old honest-reason shape ("the measured law covers headers
    // only"). The L4-118 golden (footer2: H column + 374.9 ->
    // 445.8 exact, V paragraph - 0.45 -> the image top at the
    // anchor paragraph's first-line top of the BOTTOM-ANCHORED
    // stack) and the L5-202 banner twin measure the footer law -
    // the footer anchor renders with the header twin's placement,
    // the twin suite `hf_footer_img.rs` owns the numbers. This
    // re-pin keeps the fixture alive as the Convert twin.
    let dir = TempDir::new("hf-anchor-footer");
    let composed = compose_fixture(
        &dir,
        false,
        &footer_xml(&anchor_run(144, -144)),
        &header_rels(),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a footer anchor renders (the HF-FOOTER-IMG law): {composed:?}"
    );
    assert!(
        !composed.document.pages[0].anchored_images.is_empty(),
        "the footer anchor places its image"
    );
}

#[test]
fn square_column_anchor_in_header_renders() {
    // DOCX-NEW causa 5 (law L-HFANCHOR extension, measured on the
    // L0-01 golden at the tenth: H = filo 1134 + 460 = 79.7 pt,
    // V = paragraph top - 655): the anchored image of a part with
    // `relativeFrom="column"` (H) and a NON-wrapNone wrap renders
    // with the same floating law - the part's text column is the
    // page left margin for a single-column part (the L0-01 probe),
    // and the wrap (square/tight/...) never engages in a part whose
    // only content is the anchor (the wrap-around-text behavior is
    // a declared lacuna, zero instances with text to wrap).
    // Fixture: H column + 144 -> 720 + 144 = 864, V paragraph
    // - 144 -> 360 - 144 = 216 (the same placement as the wrapNone
    // twin, through the new vocabulary).
    let dir = TempDir::new("hf-anchor-square");
    let run = anchor_run(144, -144)
        .replace(
            r#"<wp:positionH relativeFrom="margin">"#,
            r#"<wp:positionH relativeFrom="column">"#,
        )
        .replace(
            r#"<wp:wrapNone/>"#,
            r#"<wp:wrapSquare wrapText="largest"/>"#,
        );
    let composed = compose_fixture(&dir, true, &header_xml(Some(&run), false), &header_rels());
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a column/square header anchor is no reason: {composed:?}"
    );
    let expected = RenderImage {
        image: 0,
        x_tw: mantoconvert_units::Twips::new(864),
        width_tw: mantoconvert_units::Twips::new(720),
        height_tw: mantoconvert_units::Twips::new(360),
        y_tw: mantoconvert_units::Twips::new(216),
        floating: true,
        behind_doc: false,
        crop: None,
    };
    for page in &composed.document.pages {
        assert_eq!(
            page.anchored_images,
            vec![expected.clone()],
            "the column/square anchor places at the same law position"
        );
    }
}

/// The baseline of the "HH" that follows a header paragraph of `drawings`.
fn baseline_below(drawings: &str) -> i32 {
    let dir = TempDir::new("hf-anchor-below");
    let part = header_xml(None, false).replace("<w:p>", &format!("<w:p>{drawings}</w:p><w:p>"));
    let composed = compose_fixture(&dir, true, &part, &header_rels());
    composed.document.pages[0].lines[..]
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get())
        .min()
        .expect("the header text")
}

#[test]
fn an_anchor_opens_no_line_in_a_paragraph_that_has_one() {
    // L-HFANCHORLINE (R-33, carrier L4-089): the paragraph gets the line of
    // its mark only when nothing else gives it one, and once.
    let anchor = anchor_run(144, 0);
    let (from, to) = (
        anchor.find("<wp:extent").expect("the extent"),
        anchor.find("</wp:anchor>").expect("the end"),
    );
    let inline = format!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">{}</wp:inline></w:drawing></w:r>"#,
        anchor[from..to].replace("<wp:wrapNone/>", "")
    );
    let alone = baseline_below(&inline);
    assert_eq!(baseline_below(&format!("{inline}{anchor}")), alone);
    assert_eq!(baseline_below(&format!("{anchor}{inline}")), alone);
    let one = baseline_below(&anchor);
    assert_eq!(baseline_below(&anchor.repeat(2)), one);
}
